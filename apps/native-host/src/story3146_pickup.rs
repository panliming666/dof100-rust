//! Connection-local observation of confirmed ordinary 3146 ground pickups.
//! This is not reconstructed from persisted receipt names or serialized
//! room state. Only the existing successful physical pickup stage records
//! a new member, after validating its exact original tracked ground.
use crate::{
    room_loading::RoomRuntime,
    store::{CharacterRecord, NativeAccountSnapshot, StoreError},
};
use dof100_domain::native_ordinary_pickup_receipt::GroundReceiptKey;
use std::collections::BTreeSet;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Story3146PickupLedger {
    account: String,
    character: u16,
    entry: i64,
    keys: BTreeSet<GroundReceiptKey>,
}

fn current_identity(
    snapshot: &NativeAccountSnapshot,
    row: &CharacterRecord,
    runtime: &RoomRuntime,
    current_owner: bool,
) -> bool {
    current_owner
        && row.account_id == snapshot.account.id
        && snapshot.characters.iter().any(|physical| physical == row)
        && row.job == 9
        && runtime.phase == "Dungeon"
        && runtime.dungeon_id == 3
        && runtime.siroco_chain_quest == 3146
        && runtime.material_run_paid
        && runtime.dungeon_entered_at_ticks > 0
        && !runtime.player_dead
}

/// The exact live set, never inferred from receipt names. The ground flags
/// must independently agree with the connection-local successful-CAS ledger.
pub(crate) fn confirmed_keys(
    snapshot: &NativeAccountSnapshot,
    row: &CharacterRecord,
    runtime: &RoomRuntime,
    current_owner: bool,
) -> Result<Option<BTreeSet<GroundReceiptKey>>, StoreError> {
    if !current_identity(snapshot, row, runtime, current_owner) {
        return Ok(None);
    }
    let expected = match runtime.story3146_pickup_ledger.as_ref() {
        None => BTreeSet::new(),
        Some(ledger) if ledger.account == row.account_id
            && ledger.character == row.id
            && ledger.entry == runtime.dungeon_entered_at_ticks => ledger.keys.clone(),
        Some(_) => return Ok(None),
    };
    let mut observed = BTreeSet::new();
    for (key, ground) in &runtime.ground_drops {
        if ground.key != *key {
            return Ok(None);
        }
        if ground.picked {
            let Some(key) = GroundReceiptKey::from_key(*key) else {
                return Ok(None);
            };
            if !observed.insert(key) {
                return Ok(None);
            }
        }
    }
    Ok((expected == observed).then_some(expected))
}

/// Reconcile only the real original store result, after the existing
/// independent physical pickup save succeeds. No failed or replayed save
/// can add to this live set; no reward is created by this helper.
#[allow(clippy::too_many_arguments)]
pub(crate) fn confirm_saved(
    before: &NativeAccountSnapshot,
    row: &CharacterRecord,
    original: &RoomRuntime,
    current_owner: bool,
    key: u32,
    saved: &NativeAccountSnapshot,
    candidate: &CharacterRecord,
    planned: &RoomRuntime,
) -> Result<Story3146PickupLedger, StoreError> {
    let invalid = StoreError::InvalidRecord;
    let mut keys = confirmed_keys(before, row, original, current_owner)?.ok_or(invalid)?;
    let typed = GroundReceiptKey::from_key(key).ok_or(invalid)?;
    let before_drop = original.ground_drops.get(&key).ok_or(invalid)?;
    let after_drop = planned.ground_drops.get(&key).ok_or(invalid)?;
    if original.pending_room.is_some()
        || original.room_load
        || before_drop.picked
        || before_drop.map != original.map_id
        || before_drop.count <= 0
        || !after_drop.picked
        || (before_drop.item != 0 && after_drop.slot < 0)
        || !keys.insert(typed)
        || saved.revision <= before.revision
        || saved.account.id != row.account_id
        || candidate.id != row.id
        || candidate.account_id != row.account_id
        || !saved.characters.iter().any(|actual| actual == candidate)
        || planned.dungeon_entered_at_ticks != original.dungeon_entered_at_ticks
        || planned.map_id != original.map_id
        || planned.active_dungeon_route != original.active_dungeon_route
        || planned.story3146_pickup_ledger != original.story3146_pickup_ledger
    {
        return Err(invalid);
    }
    let mut expected = original.ground_drops.clone();
    let expected_drop = expected.get_mut(&key).ok_or(invalid)?;
    expected_drop.picked = true;
    expected_drop.slot = after_drop.slot;
    if planned.ground_drops != expected {
        return Err(invalid);
    }
    let old_state = row.state()?;
    let new_state = candidate.state()?;
    let mut expected_receipts = old_state.get("dungeon_reward_receipts")
        .and_then(serde_json::Value::as_object).ok_or(invalid)?.clone();
    let name = format!("pickup:{}:{key}", original.dungeon_entered_at_ticks);
    if expected_receipts.insert(name, serde_json::Value::Bool(true)).is_some()
        || new_state.get("dungeon_reward_receipts").and_then(serde_json::Value::as_object)
            != Some(&expected_receipts)
    {
        return Err(invalid);
    }
    Ok(Story3146PickupLedger {
        account: row.account_id.clone(),
        character: row.id,
        entry: original.dungeon_entered_at_ticks,
        keys,
    })
}
