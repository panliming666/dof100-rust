use super::{Read, Request, consume, finish, read};
use crate::{
    craft::NativeCraftView,
    gold_contract_purchase::Perks,
    premium_state::{PcClaimView, PremiumView},
    store::{CharacterRecord, NativeMysqlStore, PreparedSessionCommand, StoreError},
    town_entry::EntryPacket,
};
use std::collections::BTreeSet;

pub struct Context<'a> {
    pub current_owner: bool,
    pub phase: &'a str,
    pub now: i64,
    pub fixed_revision: Option<i64>,
    pub perks: Perks,
}
pub struct Outcome {
    pub prepared: Option<PreparedSessionCommand>,
    before: Option<CharacterRecord>,
    request: Option<Request>,
    original: Vec<u8>,
    feedback: bool,
    booster_count: Option<u32>,
}
fn rejected(body: &[u8], feedback: bool) -> Outcome {
    Outcome {
        prepared: None,
        before: None,
        request: None,
        original: body.to_vec(),
        feedback,
        booster_count: None,
    }
}

/// Only the held/identified jar contracts are owned by this branch.
/// Source generic/compact rejection precedes the dedicated Town feedback.
pub fn execute(
    store: &NativeMysqlStore,
    selected: Option<&CharacterRecord>,
    body: &[u8],
    context: &Context<'_>,
) -> Result<Option<Outcome>, StoreError> {
    let Some(parsed) = read(selected, body, context.current_owner, context.now)? else {
        return Ok(None);
    };
    let request = match parsed {
        Read::Rejected => return Ok(Some(rejected(body, false))),
        Read::Request(request) => request,
    };
    let row = selected.ok_or(StoreError::InvalidRecord)?;
    execute_owned(store, row, request, context, 1).map(Some)
}

// Only the fixed premium boosters are owned here. Selection payloads or
// supplied reward IDs must never determine either the contract or its term.
fn booster_count(body: &[u8]) -> Option<u32> {
    if !(body.len() == 6 || body.len() == 8 && body[6..] == [0, 0]) {
        return None;
    }
    let count = u32::from_le_bytes(body[2..6].try_into().ok()?);
    (1..=100).contains(&count).then_some(count)
}

pub(crate) fn execute_booster(
    store: &NativeMysqlStore,
    selected: Option<&CharacterRecord>,
    body: &[u8],
    context: &Context<'_>,
) -> Result<Option<Outcome>, StoreError> {
    let Some(row) = selected.filter(|_| body.len() >= 2 && crate::campaign86::k_profile()) else {
        return Ok(None);
    };
    let slot = i32::from(u16::from_le_bytes([body[0], body[1]]));
    let inventory = crate::period_inventory::effective_inventory(&row.state()?, context.now);
    let Some(&(_, item, _)) = inventory
        .iter()
        .find(|r| r.0 == slot && super::rule(r.1).is_some())
    else {
        return Ok(None);
    };
    let count = booster_count(body);
    let mut result = if let Some(count) = count.filter(|_| context.current_owner) {
        let request = Request {
            slot,
            item,
            instance: 0,
            compact: false,
            original: body.to_vec(),
        };
        execute_owned(store, row, request, context, count)?
    } else {
        rejected(body, false)
    };
    result.booster_count = Some(count.unwrap_or_default());
    Ok(Some(result))
}

fn execute_owned(
    store: &NativeMysqlStore,
    row: &CharacterRecord,
    request: Request,
    context: &Context<'_>,
    count: u32,
) -> Result<Outcome, StoreError> {
    if context.phase != "Town" {
        return Ok(rejected(&request.original, true));
    }
    let Some(character) = consume(row, &request, context.now, count)? else {
        return Ok(rejected(&request.original, true));
    };
    let attempt = (|| {
        let snapshot = store.account_snapshot(&row.account_id)?;
        if crate::selection_session::fixed_view_revision(&snapshot, &row.account_id)?
            != context.fixed_revision
            || !crate::ordinary3_card_session::selected_matches_current(&snapshot, row)?
        {
            return Err(StoreError::RevisionConflict);
        }
        let Some(planned) = finish(
            &snapshot.globals,
            row,
            &request,
            context.now,
            character,
            count,
        )?
        else {
            return Ok(None);
        };
        // CommitPremiumGift directly stages the row and deadlines. It never
        // invokes CommitCharacterState or prunes missing switch references.
        let mut physical =
            crate::selection_switch::source_selected_physical(&snapshot, &planned.character)?;
        physical.state_json = crate::source_state_json::state(&physical.state()?)?;
        store
            .save_native_world_stage(&snapshot, &physical, &planned.globals, true)
            .map(Some)
    })();
    match attempt {
        Ok(Some(saved)) => Ok(Outcome {
            prepared: Some(saved),
            before: Some(row.clone()),
            request: Some(request),
            original: Vec::new(),
            feedback: false,
            booster_count: None,
        }),
        Ok(None)
        | Err(StoreError::Unavailable | StoreError::RevisionConflict | StoreError::InvalidRecord) => {
            Ok(rejected(&request.original, true))
        }
        Err(error) => Err(error),
    }
}

// GiftCatalog.Opened displays the premium reward but does not grant another
// inventory item. Only CommitPremiumGift above extends the account deadline.
fn booster_ack(request: &Request, count: u32) -> Vec<u8> {
    crate::dark_remodel::opened(&crate::dark_remodel::GiftPlan {
        slot: request.slot as u16,
        source: request.item,
        open_count: count,
        inventory: vec![],
        rewards: vec![crate::dark_remodel::Reward {
            item: request.item,
            count: i64::from(count),
            kind: "premium".into(),
            model: 3,
            ability: 0,
            upgrade: 0,
            forge: 0,
        }],
        new_avatar_slots: vec![],
    })
}
fn packet(class: u8, opcode: u16, body: Vec<u8>) -> EntryPacket {
    EntryPacket {
        class,
        opcode,
        body,
        compressed: false,
    }
}

/// Caller adopts only a saved current-ID row/token before publication. Read
/// each later source component after its preceding frame has succeeded.
pub fn publish<E: From<StoreError>>(
    outcome: Outcome,
    perks: Perks,
    mut clock: impl FnMut() -> Result<i64, E>,
    mut send: impl FnMut(EntryPacket) -> Result<(), E>,
) -> Result<(), E> {
    let Some(saved) = outcome.prepared else {
        if outcome.booster_count.is_some() {
            return send(packet(1, 160, vec![0, 4, 0]));
        }
        send(packet(
            1,
            44,
            crate::pet_rename::item_use_rejection(&outcome.original),
        ))?;
        if outcome.feedback {
            for short in [false, true] {
                send(packet(
                    0,
                    488,
                    crate::town_entry::activity_body(
                        "请在城镇使用，并检查契约所在栏位和道具锁。",
                        short,
                    )?,
                ))?;
            }
        }
        return Ok(());
    };
    let before = outcome.before.ok_or(StoreError::InvalidRecord)?;
    let request = outcome.request.ok_or(StoreError::InvalidRecord)?;
    if let Some(count) = outcome.booster_count {
        send(packet(1, 160, booster_ack(&request, count)))?;
    } else {
        let mut ack = vec![1];
        ack.extend((request.slot as u16).to_le_bytes());
        ack.push(0);
        ack.extend(request.instance.to_le_bytes());
        ack.extend((request.item as u32).to_le_bytes());
        send(packet(1, 44, ack))?;
    }
    let after =
        crate::selection_switch::source_selected_runtime(&saved.snapshot, &saved.character)?;
    publish_craft_changes(&before, &after, &mut clock, &mut send)?;
    let now = clock()?;
    for premium in PremiumView::read(&saved.snapshot.globals, &after.account_id)?.packets(
        now,
        perks.room_type,
        perks.black_diamond,
    )? {
        send(packet(0, premium.opcode, premium.body))?;
    }
    let claims = PcClaimView::read(&saved.snapshot.globals, &after.account_id, clock()?)?;
    let (login, rental) = claims.flags(Some(after.id), perks.reward_grade, perks.epic);
    send(packet(0, 1505, login.to_vec()))?;
    send(packet(0, 1627, rental.to_vec()))?;
    send(packet(0, 1740, vec![u8::from(perks.epic)]))
}

/// Shared original SendCraftChanges loop. Keep getters lazy and per-slot so
/// an earlier ACK or item delta is not retracted by a later malformed row.
pub(crate) fn publish_craft_changes<E: From<StoreError>>(
    before: &CharacterRecord,
    after: &CharacterRecord,
    mut clock: impl FnMut() -> Result<i64, E>,
    mut send: impl FnMut(EntryPacket) -> Result<(), E>,
) -> Result<(), E> {
    let old = before.state()?;
    let next = after.state()?;
    let now = clock()?;
    let a = crate::period_inventory::effective_inventory(&old, now);
    let b = crate::period_inventory::effective_inventory(&next, now);
    let slots = a.iter().chain(&b).map(|row| row.0).collect::<BTreeSet<_>>();
    for slot in slots {
        let old_rows = a.iter().filter(|row| row.0 == slot).collect::<Vec<_>>();
        let next_rows = b.iter().filter(|row| row.0 == slot).collect::<Vec<_>>();
        // Source SingleOrDefault is evaluated before its craft getter at
        // each ordered position, including unchanged legacy duplicates.
        if old_rows.len() > 1 || next_rows.len() > 1 {
            return Err(StoreError::InvalidRecord.into());
        }
        let mut old_craft = old.clone();
        let mut next_craft = next.clone();
        old_craft
            .as_object_mut()
            .ok_or(StoreError::InvalidRecord)?
            .shift_remove("change_ability");
        next_craft
            .as_object_mut()
            .ok_or(StoreError::InvalidRecord)?
            .shift_remove("change_ability");
        let old_view = NativeCraftView::read(&old_craft)?;
        let next_view = NativeCraftView::read(&next_craft)?;
        if old_rows == next_rows && !next_view.changed_from(&old_view, slot) {
            continue;
        }
        let (item, count) = next_rows
            .first()
            .map_or((i64::from(u32::MAX), 0), |row| (row.1, row.2));
        let maximum = crate::repair_catalog::max_durability(
            u32::try_from(item).map_err(|_| StoreError::InvalidRecord)?,
        )?;
        send(packet(
            0,
            14,
            crate::ordinary3_pickup::item_update(&next, slot, item, count, maximum)?,
        ))?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn starter86_jar_contract_booster_packets() {
        assert_eq!(booster_count(&[67, 0, 1, 0, 0, 0]), Some(1));
        assert_eq!(booster_count(&[67, 0, 100, 0, 0, 0, 0, 0]), Some(100));
        for invalid in [
            &[67, 0, 0, 0, 0, 0][..],
            &[67, 0, 101, 0, 0, 0],
            &[67, 0, 1, 0, 0, 0, 1, 0],
            &[67, 0, 1, 0, 0, 0, 0],
            &[67, 0, 1, 0, 0, 0, 0, 0, 44, 0, 0, 0, 0, 0],
        ] {
            assert_eq!(booster_count(invalid), None);
        }
        let mut denied = rejected(&[], true);
        denied.booster_count = Some(0);
        let mut frames = vec![];
        publish::<StoreError>(
            denied,
            Perks {
                room_type: None,
                black_diamond: false,
                reward_grade: true,
                epic: true,
            },
            || unreachable!(),
            |packet| {
                frames.push((packet.class, packet.opcode, packet.body));
                Ok(())
            },
        )
        .unwrap();
        assert_eq!(frames, [(1, 160, vec![0, 4, 0])]);
    }

    #[test]
    fn starter86_jar_contract_booster_credits_exact_batch_once() {
        let now = 1_800_000_000;
        for item in [
            31, 44, 2660409, 10000388, 30, 43, 2660703, 10000391, 33, 45, 2660410, 2660411,
            10000389,
        ] {
            // The non-growth profile has no one-day rules.
            let Some(rule) = super::super::rule(item) else {
                continue;
            };
            let row = crate::ordinary_hell::tests::fixture(json!([[67, item, 2]]))
                .characters
                .remove(0);
            let req = Request {
                slot: 67,
                instance: 0,
                item,
                compact: false,
                original: vec![67, 0, 2, 0, 0, 0, 0, 0],
            };
            let count = booster_count(&req.original).unwrap();
            assert!(consume(&row, &req, now, 3).unwrap().is_none());
            let mut locked = row.clone();
            let mut state = locked.state().unwrap();
            state["sort_lock"] = json!({"67":false});
            locked.state_json = state.to_string();
            assert!(consume(&locked, &req, now, count).unwrap().is_none());
            let spent = consume(&row, &req, now, count).unwrap().unwrap();
            assert!(consume(&spent, &req, now, count).unwrap().is_none());
            let mut globals = json!({});
            let key = rule.kind.to_string();
            globals["PremiumExpirations"][&row.account_id][&key] = json!(now + 600);
            let planned = finish(&globals, &row, &req, now, spent, count)
                .unwrap()
                .unwrap();
            assert_eq!(
                planned.globals["PremiumExpirations"][&row.account_id][&key],
                now + 600 + 2 * rule.seconds
            );
            let ack = booster_ack(&req, count);
            assert_eq!(ack.len(), 28);
            assert_eq!(&ack[..2], &[1, 0]);
            assert_eq!(&ack[2..6], &(item as u32).to_le_bytes());
            assert_eq!(&ack[6..18], &[67, 0, 2, 0, 0, 0, 0, 0, 0, 0, 1, 0]);
            assert_eq!(&ack[18..22], &(item as u32).to_le_bytes());
            assert_eq!(&ack[22..], &[2, 0, 0, 0, 0, 1]);
        }
    }
}
