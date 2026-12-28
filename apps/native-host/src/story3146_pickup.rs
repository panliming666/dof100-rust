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
        Some(ledger)
            if ledger.account == row.account_id
                && ledger.character == row.id
                && ledger.entry == runtime.dungeon_entered_at_ticks =>
        {
            ledger.keys.clone()
        }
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

/// Validate the exact planned delta before any store call. The returned
/// candidate ledger never leaves this module without a successful actual
/// physical save; callers can only use the read-only preflight result.
fn planned_delta(
    before: &NativeAccountSnapshot,
    row: &CharacterRecord,
    original: &RoomRuntime,
    current_owner: bool,
    key: u32,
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
        || before_drop.item < 0
        || !after_drop.picked
        || (before_drop.item != 0 && after_drop.slot < 0)
        || !keys.insert(typed)
        || candidate.id != row.id
        || candidate.account_id != row.account_id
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
    let mut expected_receipts = old_state
        .get("dungeon_reward_receipts")
        .and_then(serde_json::Value::as_object)
        .ok_or(invalid)?
        .clone();
    let name = format!("pickup:{}:{key}", original.dungeon_entered_at_ticks);
    if expected_receipts
        .insert(name, serde_json::Value::Bool(true))
        .is_some()
        || new_state
            .get("dungeon_reward_receipts")
            .and_then(serde_json::Value::as_object)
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

/// Strict zero-write preflight, not a transferable authorization or grant.
pub(crate) fn confirm_plan(
    before: &NativeAccountSnapshot,
    row: &CharacterRecord,
    original: &RoomRuntime,
    current_owner: bool,
    key: u32,
    candidate: &CharacterRecord,
    planned: &RoomRuntime,
) -> Result<(), StoreError> {
    planned_delta(
        before,
        row,
        original,
        current_owner,
        key,
        candidate,
        planned,
    )
    .map(|_| ())
}

fn is_adjacent_revision(before: i64, after: i64) -> bool {
    before.checked_add(1) == Some(after)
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
    if !is_adjacent_revision(before.revision, saved.revision)
        || saved.account.id != row.account_id
        || !saved.characters.iter().any(|actual| actual == candidate)
    {
        return Err(StoreError::InvalidRecord);
    }
    planned_delta(
        before,
        row,
        original,
        current_owner,
        key,
        candidate,
        planned,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::AccountRecord;
    use std::collections::BTreeMap;

    // Detached values for negative/read-only checks only. No admitted
    // source route, actual actor, ground, save or reward is constructed.
    fn detached() -> (NativeAccountSnapshot, CharacterRecord, RoomRuntime) {
        let row = CharacterRecord {
            id: 7,
            account_id: "detached".into(),
            slot: 0,
            name: "detached".into(),
            level: 3,
            job: 9,
            favorite_slot: 0,
            state_json: serde_json::json!({"dungeon_reward_receipts":{"pickup:2:7":true}})
                .to_string(),
            other: BTreeMap::new(),
        };
        let snapshot = NativeAccountSnapshot {
            revision: 1,
            globals: serde_json::json!({}),
            account: AccountRecord {
                id: row.account_id.clone(),
                created: 0,
                password_hash: None,
                other: BTreeMap::new(),
            },
            characters: vec![row.clone()],
        };
        let runtime = RoomRuntime {
            phase: "Dungeon".into(),
            dungeon_id: 3,
            siroco_chain_quest: 3146,
            material_run_paid: true,
            dungeon_entered_at_ticks: 2,
            ..RoomRuntime::default()
        };
        (snapshot, row, runtime)
    }

    #[test]
    fn detached_raw_receipt_neither_reconstructs_ground_nor_live_commit() {
        let (snapshot, row, runtime) = detached();
        assert_eq!(
            confirmed_keys(&snapshot, &row, &runtime, true).unwrap(),
            Some(BTreeSet::new())
        );
        assert_eq!(
            confirmed_keys(&snapshot, &row, &runtime, false).unwrap(),
            None
        );
        let mut other = row.clone();
        other.id = 8;
        assert_eq!(
            confirmed_keys(&snapshot, &other, &runtime, true).unwrap(),
            None
        );
        assert!(confirm_plan(&snapshot, &row, &runtime, true, 7, &row, &runtime).is_err());
        assert!(
            confirm_saved(
                &snapshot, &row, &runtime, true, 7, &snapshot, &row, &runtime
            )
            .is_err()
        );
        assert!(runtime.story3146_pickup_ledger.is_none());
        assert!(runtime.ground_drops.is_empty());
    }

    #[test]
    fn physical_pickup_cas_revision_is_exactly_adjacent() {
        assert!(is_adjacent_revision(1, 2));
        assert!(!is_adjacent_revision(1, 1));
        assert!(!is_adjacent_revision(1, 3));
        assert!(!is_adjacent_revision(2, 1));
        assert!(!is_adjacent_revision(i64::MAX, i64::MIN));
    }

    #[test]
    fn serialized_receipt_ledger_cannot_be_restored_as_live_evidence() {
        let (_, _, runtime) = detached();
        let mut json = serde_json::to_value(runtime).unwrap();
        assert!(json.get("Story3146PickupLedger").is_none());
        json["Story3146PickupLedger"] = serde_json::json!({"untrusted":true});
        let restored: RoomRuntime = serde_json::from_value(json).unwrap();
        assert!(restored.story3146_pickup_ledger.is_none());
    }
}
