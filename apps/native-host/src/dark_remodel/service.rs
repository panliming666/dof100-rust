use super::{GiftPlan, opened, plan, received_candidate, template};
use crate::{
    store::{CharacterRecord, NativeMysqlStore, PreparedSessionCommand, StoreError},
    town_entry::EntryPacket,
};
use serde_json::Value;
use std::collections::BTreeSet;

pub struct Context<'a> {
    pub opcode: u16,
    pub current_owner: bool,
    pub phase: &'a str,
    pub now: i64,
    pub tick: i64,
    pub ready_at: Option<i64>,
    pub fixed_revision: Option<i64>,
}
pub struct Outcome {
    pub prepared: Option<PreparedSessionCommand>,
    opcode: u16,
    plan: Option<GiftPlan>,
    before: Vec<(i32, i64, i64)>,
    after: Option<CharacterRecord>,
}
pub(crate) fn rejected(opcode: u16) -> Outcome {
    Outcome {
        prepared: None,
        opcode,
        plan: None,
        before: Vec::new(),
        after: None,
    }
}
fn selected_product(body: &[u8]) -> Result<bool, StoreError> {
    Ok(body.len() == 14
        && super::templates()?.iter().any(|rule| {
            rule.item == i64::from(u32::from_le_bytes(body[8..12].try_into().unwrap()))
        }))
}
pub fn recognizes(selected: &CharacterRecord, body: &[u8]) -> Result<bool, StoreError> {
    if body.len() < 2 {
        return Ok(false);
    }
    let slot = i64::from(u16::from_le_bytes(body[..2].try_into().unwrap()));
    let state = selected.state()?;
    let held = state
        .get("inventory")
        .and_then(Value::as_array)
        .and_then(|rows| {
            rows.iter().find(|row| {
                row.as_array()
                    .is_some_and(|row| row.len() >= 3 && row[0].as_i64() == Some(slot))
            })
        });
    if let Some(held) = held {
        return Ok(template(held[1].as_i64().unwrap_or(0))?.is_some());
    }
    // A repeated already-spent choice has no source stack. Do not claim a
    // different currently held box merely because it lists the same product.
    selected_product(body)
}

/// Original C160 choice submission. C510 rejects this selection-only family.
/// Pure rejections do not read SQL or replace the original hidden authority.
pub fn execute(
    store: &NativeMysqlStore,
    selected: Option<&CharacterRecord>,
    body: &[u8],
    context: &Context<'_>,
) -> Result<Option<Outcome>, StoreError> {
    if !matches!(context.opcode, 160 | 510) {
        return Ok(None);
    }
    let Some(selected) = selected else {
        return Ok(selected_product(body)?.then(|| rejected(context.opcode)));
    };
    if !recognizes(selected, body)? {
        return Ok(None);
    }
    if context.opcode == 510
        || !context.current_owner
        || context.phase != "Town"
        || context.ready_at.is_some_and(|until| context.tick < until)
    {
        return Ok(Some(rejected(context.opcode)));
    }
    let before = crate::tutorial_flags::inventory(&selected.state()?, context.now);
    let Some(plan) = plan(selected, body, context.now)? else {
        return Ok(Some(rejected(context.opcode)));
    };
    // Receipt/typed getter exceptions are outside OpenGift's Build catch.
    let Some(candidate) = received_candidate(selected, &plan, context.now)? else {
        return Ok(Some(rejected(context.opcode)));
    };
    Ok(Some(commit_received(
        store, selected, plan, candidate, before, context,
    )?))
}

/// Shared ordinary CommitGift raw/hidden authority and single-save boundary.
/// Eligibility and the original plan/receipt are validated by the family first.
pub(crate) fn commit_received(
    store: &NativeMysqlStore,
    selected: &CharacterRecord,
    plan: GiftPlan,
    candidate: CharacterRecord,
    before: Vec<(i32, i64, i64)>,
    context: &Context<'_>,
) -> Result<Outcome, StoreError> {
    let saved = (|| {
        let snapshot = store.account_snapshot(&selected.account_id)?;
        if crate::selection_session::fixed_view_revision(&snapshot, &selected.account_id)?
            != context.fixed_revision
            || !crate::ordinary3_card_session::selected_matches_current(&snapshot, selected)?
        {
            return Err(StoreError::RevisionConflict);
        }
        let cached = snapshot
            .characters
            .iter()
            .find(|row| row.id == selected.id && row.account_id == selected.account_id)
            .ok_or(StoreError::RevisionConflict)?;
        let mut physical_before = selected.clone();
        physical_before.state_json = cached.state_json.clone();
        let physical = crate::selection_switch::source_selected_physical(&snapshot, &candidate)?;
        let mut physical = crate::selection_switch::commit_projection(
            &snapshot,
            &physical_before,
            &physical,
            context.now,
        )?;
        physical.state_json = crate::source_state_json::state(&physical.state()?)?;
        store.save_native_character_no_cera_delta_stage(&snapshot, &physical)
    })();
    match saved {
        Ok(prepared) => {
            let after = crate::selection_switch::source_selected_runtime(
                &prepared.snapshot,
                &prepared.character,
            )?;
            Ok(Outcome {
                prepared: Some(prepared),
                opcode: context.opcode,
                plan: Some(plan),
                before,
                after: Some(after),
            })
        }
        Err(StoreError::Unavailable | StoreError::RevisionConflict | StoreError::InvalidRecord) => {
            Ok(rejected(context.opcode))
        }
        Err(error) => Err(error),
    }
}
fn packet(class: u8, opcode: u16, body: Vec<u8>) -> EntryPacket {
    EntryPacket {
        class,
        opcode,
        body,
        compressed: false,
    }
}
fn display_state(state: &Value) -> Result<Value, StoreError> {
    let mut state = state.clone();
    if let Some(map) = state
        .get_mut("equipment_craft")
        .and_then(Value::as_object_mut)
    {
        let keys = map
            .iter()
            .filter(|(_, value)| value.is_null())
            .map(|(key, _)| key.clone())
            .collect::<Vec<_>>();
        for key in keys {
            map.shift_remove(&key);
        }
        for value in map.values_mut() {
            super::normalize_reference_strings(value)?;
        }
    }
    Ok(state)
}
/// Adopt prepared's current-ID row/token before entering this publisher. An
/// ACK write failure keeps the already committed stock and stops later reads.
pub fn publish<E: From<StoreError>>(
    outcome: Outcome,
    mut clock: impl FnMut() -> Result<i64, E>,
    mut send: impl FnMut(EntryPacket) -> Result<(), E>,
) -> Result<(), E> {
    let Some(plan) = outcome.plan else {
        return send(packet(1, outcome.opcode, vec![0, 4, 0]));
    };
    let ack = if outcome.opcode == 510 {
        let [lo, hi] = plan.slot.to_le_bytes();
        vec![1, lo, hi]
    } else {
        opened(&plan)
    };
    send(packet(1, outcome.opcode, ack))?;
    let after = outcome.after.ok_or(StoreError::InvalidRecord)?;
    let state = after.state()?;
    let now = clock()?;
    let final_inventory = crate::tutorial_flags::inventory(&state, now);
    let display = display_state(&state)?;
    for slot in outcome
        .before
        .iter()
        .chain(&final_inventory)
        .map(|item| item.0)
        .collect::<BTreeSet<_>>()
    {
        let old = outcome
            .before
            .iter()
            .filter(|item| item.0 == slot)
            .collect::<Vec<_>>();
        let next = final_inventory
            .iter()
            .filter(|item| item.0 == slot)
            .collect::<Vec<_>>();
        if old.len() > 1 || next.len() > 1 {
            return Err(StoreError::InvalidRecord.into());
        }
        if old == next {
            continue;
        }
        let (item, count) = next
            .first()
            .map_or((i64::from(u32::MAX), 0), |row| (row.1, row.2));
        let maximum = if item == i64::from(u32::MAX) {
            0
        } else {
            crate::repair_catalog::max_durability(
                u32::try_from(item).map_err(|_| StoreError::InvalidRecord)?,
            )?
        };
        send(packet(
            0,
            14,
            crate::ordinary3_pickup::item_update(&display, slot, item, count, maximum)?,
        ))?;
    }
    for packet in crate::starter86::selection::additions(&after, &plan, now)? {
        send(packet)?;
    }
    Ok(())
}

#[cfg(test)]
#[test]
#[ignore = "requires independent private stage starter index"]
fn starter_selection_ack_then_spent_slot_then_specialty_bag() {
    let now = 1798300000;
    for (source, tab, ids, extra) in [
        (
            498000101,
            3,
            vec![
                104550654u32,
                104560818,
                104570574,
                104520626,
                104500853,
                104511009,
                104530573,
                104540767,
            ],
            vec![916; 8],
        ),
        (498000102, 0, vec![400990077], vec![105, 13, 13, 14]),
    ] {
        let row = crate::ordinary_hell::tests::fixture(serde_json::json!([[65, source, 1]]))
            .characters
            .remove(0);
        let mut b = vec![65, 0, 1, 0, 0, 0, tab, 0];
        for id in ids {
            b.extend(id.to_le_bytes());
        }
        b.extend([0, 0]);
        let (plan, after) = crate::starter86::gift(&row, &b, 160, now).unwrap().unwrap();
        let outcome = Outcome {
            prepared: None,
            opcode: 160,
            plan: Some(plan),
            before: vec![(65, source, 1)],
            after: Some(after),
        };
        let mut received = vec![];
        publish::<StoreError>(
            outcome,
            || Ok(now),
            |p| {
                received.push((p.class, p.opcode));
                Ok(())
            },
        )
        .unwrap();
        let mut expected = vec![(1, 160), (0, 14)];
        expected.extend(extra.into_iter().map(|op| (0, op)));
        assert_eq!(received, expected);
    }
}
