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
}
fn rejected(body: &[u8], feedback: bool) -> Outcome {
    Outcome {
        prepared: None,
        before: None,
        request: None,
        original: body.to_vec(),
        feedback,
    }
}

/// Only the four held/identified jar contracts are owned by this branch.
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
    if context.phase != "Town" {
        return Ok(Some(rejected(body, true)));
    }
    let row = selected.ok_or(StoreError::InvalidRecord)?;
    let Some(character) = consume(row, &request, context.now)? else {
        return Ok(Some(rejected(body, true)));
    };
    let attempt = (|| {
        let snapshot = store.account_snapshot(&row.account_id)?;
        if crate::selection_session::fixed_view_revision(&snapshot, &row.account_id)?
            != context.fixed_revision
            || !crate::ordinary3_card_session::selected_matches_current(&snapshot, row)?
        {
            return Err(StoreError::RevisionConflict);
        }
        let Some(planned) = finish(&snapshot.globals, row, &request, context.now, character)?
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
        Ok(Some(saved)) => Ok(Some(Outcome {
            prepared: Some(saved),
            before: Some(row.clone()),
            request: Some(request),
            original: body.to_vec(),
            feedback: false,
        })),
        Ok(None)
        | Err(StoreError::Unavailable | StoreError::RevisionConflict | StoreError::InvalidRecord) => {
            Ok(Some(rejected(body, true)))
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

/// Caller adopts only a saved current-ID row/token before publication. Read
/// each later source component after its preceding frame has succeeded.
pub fn publish<E: From<StoreError>>(
    outcome: Outcome,
    perks: Perks,
    mut clock: impl FnMut() -> Result<i64, E>,
    mut send: impl FnMut(EntryPacket) -> Result<(), E>,
) -> Result<(), E> {
    let Some(saved) = outcome.prepared else {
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
    let mut ack = vec![1];
    ack.extend((request.slot as u16).to_le_bytes());
    ack.push(0);
    ack.extend(request.instance.to_le_bytes());
    ack.extend((request.item as u32).to_le_bytes());
    send(packet(1, 44, ack))?;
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
