//! Source fd72 original manual past quest transaction. The client supplies
//! only the empty command; every newly completed quest and carry token is
//! derived from the current owner row. Original ordinary default metadata
//! for all 26 carry families was independently verified in #522.
//! Modified stack-limit catalogs and unsupported ambiguous legacy bags are
//! outside this native default-rule scope.
mod transfer_table;
use crate::{
    manual_past_preview,
    ordinary_kept_potion::{canonical_position_metadata, unchanged_commit_projection},
    personal_cargo_sort::{exact_triple, unmapped},
    quests::{accepted_ids, ids},
    store::{
        CharacterRecord, NativeAccountSnapshot, NativeMysqlStore, PreparedSessionCommand,
        StoreError,
    },
    town_entry::EntryPacket,
    tutorial_flags::{expansion, inventory, locked, write_received_untimed},
};
use serde_json::{Value, json};
use std::collections::BTreeSet;
use transfer_table::TRANSFERS;

const COMMUNICATOR: i64 = 10312154;
const CAP: i64 = i32::MAX as i64;
type Bag = Vec<(i32, i64, i64)>;

fn invalid() -> StoreError {
    StoreError::InvalidRecord
}

fn supported(item: i64) -> bool {
    item == COMMUNICATOR || TRANSFERS.iter().any(|r| r.1 == item)
}

pub(crate) fn canonical_bag(state: &Value, now: i64) -> Option<Bag> {
    if !canonical_position_metadata(state) || unmapped(state, false) {
        return None;
    }
    let bag = inventory(state, now);
    let raw = state.get("inventory").and_then(Value::as_array)?;
    let mut seen = BTreeSet::new();
    if raw.len() != bag.len()
        || bag.iter().any(|r| {
            !seen.insert(r.0)
                || !exact_triple(state, false, *r)
                || r.0 > i32::from(u16::MAX)
                || r.1 >= i64::from(u32::MAX)
                || r.2 > CAP
        })
    {
        return None;
    }
    Some(bag)
}

fn carry_forward(
    added: &BTreeSet<u32>,
    done: &BTreeSet<u32>,
    bag: &Bag,
) -> Option<Vec<(i64, i64)>> {
    let mut seen = BTreeSet::new();
    let mut result = Vec::new();
    // Original GroupBy preserves first occurrence of each item.
    for (_, item, _) in TRANSFERS {
        if !seen.insert(item) {
            continue;
        }
        let earned = TRANSFERS
            .iter()
            .filter(|r| r.1 == item && added.contains(&r.0))
            .map(|r| r.2)
            .sum::<i64>();
        if earned <= 0 {
            continue;
        }
        let due = TRANSFERS
            .iter()
            .filter(|r| r.1 == item && done.contains(&r.0))
            .map(|r| r.2)
            .sum::<i64>();
        let held = bag
            .iter()
            .filter(|r| r.1 == item)
            .try_fold(0i64, |n, r| n.checked_add(r.2))?;
        let count = earned.min(due.checked_sub(held)?);
        if count > 0 {
            result.push((item, count));
        }
    }
    if added.contains(&12121) && !bag.iter().any(|r| r.1 == COMMUNICATOR) {
        result.push((COMMUNICATOR, 1));
    }
    Some(result)
}

fn place(state: &Value, bag: &mut Bag, item: i64, count: i64) -> bool {
    if !supported(item)
        || !(1..=CAP).contains(&count)
        || crate::period_inventory::classify(item) != 0
        || crate::period_inventory::voucher_days(item) != 0
    {
        return false;
    }
    let first = if item == COMMUNICATOR { 65 } else { 177 };
    let last = first + 31 + expansion(state);
    let quick = first == 65;
    // Source ordinary default cap is exact (verified all 26), no multiple
    // partial stack splitting. First fitting stack in original row order.
    if let Some(stack) = bag.iter_mut().find(|r| {
        r.1 == item
            && r.2 <= CAP - count
            && !locked(state, r.0)
            && ((first..=last).contains(&r.0) || quick && (3..=8).contains(&r.0))
    }) {
        stack.2 += count;
        return true;
    }
    let free = |slot: i32| !locked(state, slot) && !bag.iter().any(|r| r.0 == slot);
    let Some(slot) = (first..=last)
        .find(|s| free(*s))
        .or_else(|| quick.then(|| (3..=8).find(|s| free(*s))).flatten())
    else {
        return false;
    };
    bag.push((slot, item, count));
    true
}

pub(crate) fn canonical_quests(state: &Value) -> bool {
    ["accepted_quests", "completed_quests"]
        .into_iter()
        .all(|key| {
            state.get(key).is_none_or(|v| {
                v.is_null()
                    || v.as_array().is_some_and(|a| {
                        a.iter()
                            .all(|x| x.as_u64().and_then(|v| u32::try_from(v).ok()).is_some())
                    })
            })
        })
}

fn plan(row: &CharacterRecord, now: i64) -> Result<Option<CharacterRecord>, StoreError> {
    let before = row.state()?;
    if !canonical_quests(&before) || before.get("blade_song").is_some_and(|v| !v.is_null()) {
        // Ordinary default-rule mutation only; read-only C1422 still follows
        // the original activity-specific planner, never enabling its lifecycle.
        return Ok(None);
    }
    let previous = ids(&before, "completed_quests")?
        .into_iter()
        .collect::<BTreeSet<_>>();
    let added = manual_past_preview::plan(row)?
        .into_iter()
        .filter(|id| !previous.contains(id))
        .collect::<BTreeSet<_>>();
    if added.is_empty() {
        return Ok(None);
    }
    let mut done = previous;
    done.extend(&added);
    for id in &added {
        match id {
            6211 => {
                done.insert(6218);
            }
            6308 => {
                done.insert(6315);
            }
            6352 => {
                done.insert(6380);
            }
            _ => {}
        }
    }
    let active = manual_past_preview::retained_active(row, &done)?;
    let Some(mut bag) = canonical_bag(&before, now) else {
        return Ok(None);
    };
    let Some(carry) = carry_forward(&added, &done, &bag) else {
        return Ok(None);
    };
    let mut next = before.clone();
    if !carry.is_empty() {
        for (item, count) in carry {
            if !place(&before, &mut bag, item, count) {
                return Ok(None);
            }
        }
        let Some(written) =
            write_received_untimed(row, next, &bag, now, |item| supported(item).then_some(0))?
        else {
            return Ok(None);
        };
        next = written.state()?;
    }
    let Some(root) = next.as_object_mut() else {
        return Err(invalid());
    };
    for name in [
        "npc_quest_ready",
        "epic_hunt_counts",
        "quest_hunt_ready",
        "wisdom_map_ready",
        "quest_clear_counts",
    ] {
        if let Some(values) = root.get_mut(name).and_then(Value::as_object_mut) {
            for id in &added {
                values.remove(&id.to_string());
            }
        }
    }
    if added.contains(&12122) {
        root.remove("quest_airship_used");
    }
    root.insert("accepted_quests".into(), json!(active));
    root.insert(
        "completed_quests".into(),
        json!(done.into_iter().collect::<Vec<_>>()),
    );
    let mut result = row.clone();
    result.state_json = next.to_string();
    Ok(Some(result))
}

pub(crate) struct Outcome {
    pub prepared: Option<PreparedSessionCommand>,
    pub packets: Vec<EntryPacket>,
    pub accepted: Option<Vec<u32>>,
}
fn silent() -> Outcome {
    Outcome {
        prepared: None,
        packets: Vec::new(),
        accepted: None,
    }
}

fn publication(
    snapshot: &NativeAccountSnapshot,
    before: &CharacterRecord,
    after: &CharacterRecord,
    now: i64,
) -> Result<Vec<EntryPacket>, StoreError> {
    let old = crate::selection_switch::source_selected_runtime(snapshot, before)?;
    let new = crate::selection_switch::source_selected_runtime(snapshot, after)?;
    let old = inventory(&old.state()?, now);
    let state = new.state()?;
    let bag = inventory(&state, now);
    let slots = old
        .iter()
        .chain(bag.iter())
        .map(|r| r.0)
        .collect::<BTreeSet<_>>();
    let mut packets = Vec::new();
    for slot in slots {
        let a = old.iter().find(|r| r.0 == slot);
        let b = bag.iter().find(|r| r.0 == slot);
        if a == b {
            continue;
        }
        let (item, count) = b.map_or((i64::from(u32::MAX), 0), |r| (r.1, r.2));
        packets.push(EntryPacket {
            class: 0,
            opcode: 14,
            body: crate::ordinary3_pickup::item_update(
                &state,
                slot,
                item,
                count,
                crate::repair_catalog::max_durability(item as u32)?,
            )?,
            compressed: false,
        });
    }
    packets.extend(
        crate::quest_accept::snapshot_packets(snapshot, after, now)?
            .into_iter()
            .filter(|p| p.opcode != 345),
    );
    Ok(packets)
}

fn unchanged(
    snapshot: &NativeAccountSnapshot,
    physical: &CharacterRecord,
    now: i64,
) -> Result<Outcome, StoreError> {
    let accepted = accepted_ids(&physical.state()?)?;
    Ok(Outcome {
        prepared: None,
        packets: publication(snapshot, physical, physical, now)?,
        accepted: Some(accepted),
    })
}

// Two original verified ordinary scopes only: initial owner and genuine
// single completed 3870 owner. No external or client task list is accepted;
// the actual current role must satisfy the original plan independently.
fn initial_actor_shape(row: &CharacterRecord, state: &Value, now: i64) -> bool {
    row.level == 96
        && row.job == 0
        && state.get("grow_type").map_or(Some(0), Value::as_u64) == Some(0)
        && state.get("blade_song").is_none_or(Value::is_null)
        && state
            .get("faction_choice")
            .is_none_or(|v| v.is_null() || v.as_u64() == Some(0))
        && state
            .get("faction_question_answers")
            .is_none_or(|v| v.is_null() || v.as_object().is_some_and(|m| m.is_empty()))
        && state.get("quest_airship_used").is_none_or(Value::is_null)
        && state.get("airship_used_at_ms").is_none_or(Value::is_null)
        && canonical_quests(state)
        && canonical_bag(state, now).is_some_and(|b| !b.iter().any(|r| r.1 == COMMUNICATOR))
        && accepted_ids(state).is_ok_and(|a| {
            !a.iter()
                .any(|id| (3868..=3874).contains(id) || matches!(id, 12121 | 12122))
        })
}

fn positive_first_scope(state: &Value, dynamic_plan: &[u32]) -> bool {
    !dynamic_plan.is_empty()
        && ids(state, "completed_quests").is_ok_and(|v| v.is_empty())
        && !dynamic_plan
            .iter()
            .any(|id| (3870..=3874).contains(id) || matches!(id, 12121 | 12122))
}

// The second positive scope uses the same ordinary actor and genuine saved
// 3870 completion from the source-proven C31/C33/C34 path. A missing/other
// faction, legacy answer, active branch, or held communicator is not
// authority for a further skip. Later boarding is a different operation.
fn completed_faction_actor(row: &CharacterRecord, state: &Value, now: i64) -> Option<Bag> {
    if row.level != 96
        || row.job != 0
        || state.get("grow_type").map_or(Some(0), Value::as_u64) != Some(0)
        || state.get("blade_song").is_some_and(|v| !v.is_null())
        || state.get("faction_choice").and_then(Value::as_u64) != Some(3870)
        || !state
            .get("faction_question_answers")
            .is_none_or(|v| v.is_null() || v.as_object().is_some_and(|m| m.is_empty()))
        || state
            .get("quest_airship_used")
            .is_some_and(|v| !v.is_null())
        || state
            .get("airship_used_at_ms")
            .is_some_and(|v| !v.is_null())
        || !canonical_quests(state)
        || !state.get("npc_quest_ready").is_none_or(|v| {
            v.is_null()
                || v.as_object().is_some_and(|m| {
                    m.get("3870").is_none()
                        && m.keys()
                            .all(|k| k.parse::<u32>().is_ok_and(|q| q.to_string() == *k))
                })
        })
    {
        return None;
    }
    let accepted = accepted_ids(state).ok()?;
    let completed = ids(state, "completed_quests").ok()?;
    if accepted
        .iter()
        .any(|id| (3868..=3874).contains(id) || matches!(id, 12121 | 12122))
        || !completed.contains(&3779)
        || !completed.contains(&3868)
        || completed.contains(&3869)
        || !completed
            .iter()
            .filter(|id| (3870..=3874).contains(*id))
            .copied()
            .eq([3870])
    {
        return None;
    }
    canonical_bag(state, now)
}

fn positive_second_scope(state: &Value, bag: &Bag, dynamic_plan: &[u32]) -> bool {
    ids(state, "completed_quests").is_ok_and(|v| !v.contains(&12121) && !v.contains(&12122))
        && !bag.iter().any(|r| r.1 == COMMUNICATOR)
        && dynamic_plan.contains(&12121)
        && dynamic_plan.contains(&12122)
        && !dynamic_plan.iter().any(|id| (3870..=3874).contains(id))
}

// Source after the actual second manual skip has both completed prior
// quests and one retained legal communicator, with no active boarding fact
// and no cooldown until actual item use. Only an empty original repeat
// plan is read-published under this shape, never another mutation.
fn completed_second_scope(state: &Value, bag: &Bag) -> bool {
    ids(state, "completed_quests").is_ok_and(|v| v.contains(&12121) && v.contains(&12122))
        && bag
            .iter()
            .filter(|r| r.1 == COMMUNICATOR)
            .map(|r| r.2)
            .eq([1])
        && bag.iter().all(|r| {
            r.1 != COMMUNICATOR
                || ((3..=8).contains(&r.0) || (65..=96 + expansion(state)).contains(&r.0))
                    && !locked(state, r.0)
        })
}

pub(crate) fn same_physical_authority(
    expected: &NativeAccountSnapshot,
    live: &NativeAccountSnapshot,
    cached: &CharacterRecord,
) -> bool {
    let owner = &cached.account_id;
    expected.account.id == *owner
        && live.account.id == *owner
        && expected.characters.iter().any(|r| r == cached)
        && live.characters.iter().any(|r| r == cached)
        && !crate::legacy_fixed::blocked(&expected.globals, owner)
        && !crate::legacy_fixed::blocked(&live.globals, owner)
        && expected.globals["AccountFixedMaterials"].get(owner)
            == live.globals["AccountFixedMaterials"].get(owner)
        && crate::selection_session::fixed_view_revision(expected, owner).is_ok_and(|a| {
            crate::selection_session::fixed_view_revision(live, owner).is_ok_and(|b| a == b)
        })
}

pub(crate) struct Scope<'a> {
    pub row: Option<&'a CharacterRecord>,
    pub expected: Option<&'a NativeAccountSnapshot>,
    pub current: bool,
    pub warm_ordinary: bool,
    pub phase: &'a str,
    pub body: &'a [u8],
    pub now: i64,
}

pub(crate) fn execute(store: &NativeMysqlStore, scope: Scope<'_>) -> Result<Outcome, StoreError> {
    let Some(row) = scope.row.filter(|r| {
        scope.current
            && scope.warm_ordinary
            && scope.phase == "Town"
            && scope.body.is_empty()
            && r.level >= 17
    }) else {
        return Ok(silent());
    };
    let Some(expected) = scope.expected.filter(|s| s.account.id == row.account_id) else {
        return Ok(silent());
    };
    let Some(cached) = expected
        .characters
        .iter()
        .find(|r| r.id == row.id && r.account_id == row.account_id)
    else {
        return Ok(silent());
    };
    if cached != row && crate::selection_switch::source_selected_runtime(expected, cached)? != *row
    {
        return Ok(silent());
    }
    let snapshot = match store.account_snapshot(&row.account_id) {
        Ok(v) => v,
        Err(StoreError::Unavailable | StoreError::RevisionConflict | StoreError::InvalidRecord) => {
            return Ok(silent());
        }
        Err(e) => return Err(e),
    };
    if !same_physical_authority(expected, &snapshot, cached) {
        return Ok(silent());
    }
    // Source current owner views are verified against physical and unchanged
    // hidden fixed material state. No client-supplied plan or grant.
    let logical = crate::selection_switch::source_selected_runtime(&snapshot, cached)?;
    let state = logical.state()?;
    let first = initial_actor_shape(&logical, &state, scope.now);
    let faction = completed_faction_actor(&logical, &state, scope.now);
    if !first && faction.is_none() {
        return Ok(silent());
    }
    let dynamic_plan = manual_past_preview::plan(&logical)?;
    if dynamic_plan.is_empty() {
        if first
            || faction
                .as_ref()
                .is_some_and(|bag| completed_second_scope(&state, bag))
        {
            return unchanged(&snapshot, cached, scope.now);
        }
        return Ok(silent());
    }
    let second = faction
        .as_ref()
        .is_some_and(|bag| positive_second_scope(&state, bag, &dynamic_plan));
    if !(first && positive_first_scope(&state, &dynamic_plan) || second) {
        return Ok(silent());
    }
    let planned = match plan(&logical, scope.now) {
        Ok(Some(v)) => v,
        Ok(None) | Err(StoreError::InvalidRecord) => {
            return unchanged(&snapshot, cached, scope.now);
        }
        Err(e) => return Err(e),
    };
    if second {
        let after = planned.state()?;
        let Some(bag) = completed_faction_actor(&planned, &after, scope.now) else {
            return Ok(silent());
        };
        if !completed_second_scope(&after, &bag) {
            return Ok(silent());
        }
    }
    let Some(next) = unchanged_commit_projection(&snapshot, cached, &planned, scope.now)? else {
        return unchanged(&snapshot, cached, scope.now);
    };
    let packets = publication(&snapshot, cached, &next, scope.now)?;
    let accepted = accepted_ids(&next.state()?)?;
    let saved = match store.save_native_character_no_cera_delta_stage(&snapshot, &next) {
        Ok(v) => v,
        Err(StoreError::RevisionConflict) => return Ok(silent()),
        Err(StoreError::Unavailable | StoreError::InvalidRecord) => {
            // A known failed save may refresh only after a fresh read proves
            // the exact same physical owner row and fixed revision are live.
            let current = match store.account_snapshot(&row.account_id) {
                Ok(v) => v,
                Err(
                    StoreError::Unavailable
                    | StoreError::RevisionConflict
                    | StoreError::InvalidRecord,
                ) => return Ok(silent()),
                Err(e) => return Err(e),
            };
            if !same_physical_authority(&snapshot, &current, cached) {
                return Ok(silent());
            }
            return unchanged(&current, cached, scope.now);
        }
        Err(e) => return Err(e),
    };
    Ok(Outcome {
        prepared: Some(saved),
        packets,
        accepted: Some(accepted),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn default_signed_carry_and_held_unique_communicator() {
        let unsupported=CharacterRecord{id:1,account_id:"synthetic-owner".into(),slot:0,name:"legacy".into(),level:96,job:0,state_json:json!({"level":96,"grow_type":0,"inventory":[],"accepted_quests":[],"completed_quests":[],"blade_song":{"converted":false}}).to_string(),favorite_slot:0,other:Default::default()};
        assert!(plan(&unsupported, 1).unwrap().is_none());
        let added = BTreeSet::from([3169, 3173, 3270, 12121]);
        let done = added.clone();
        let held = vec![(177, 10165046, 2)];
        assert_eq!(
            carry_forward(&added, &done, &held).unwrap(),
            vec![(10165046, 1), (COMMUNICATOR, 1)]
        );
        let held = vec![(177, 10165046, 3), (65, COMMUNICATOR, 1)];
        assert!(carry_forward(&added, &done, &held).unwrap().is_empty());
        assert_eq!(
            carry_forward(
                &BTreeSet::from([3173]),
                &BTreeSet::from([3169, 3173]),
                &vec![]
            )
            .unwrap(),
            vec![]
        );
    }
    #[test]
    fn original_tab_then_quickbar_and_locked_stack_order() {
        let state = json!({"inventory_locks":{"177":1}});
        let mut bag = vec![(177, 10164787, 1), (178, 10164787, CAP), (180, 10164787, 1)];
        assert!(place(&state, &mut bag, 10164787, 2));
        assert_eq!(bag[2].2, 3);
        assert!(place(&state, &mut bag, 10164789, 1));
        assert_eq!(bag.last().unwrap().0, 179);
        let mut bag = (65..=96).map(|s| (s, 8, 1)).collect::<Bag>();
        assert!(place(&json!({}), &mut bag, COMMUNICATOR, 1));
        assert_eq!(bag.last().unwrap().0, 3);
        let state = json!({"inventory_locks":{"3":1,"4":1,"5":1,"6":1,"7":1,"8":1}});
        assert!(!place(
            &state,
            &mut (65..=96).map(|s| (s, 8, 1)).collect(),
            COMMUNICATOR,
            1
        ));
        assert!(!place(&json!({}), &mut vec![], 1, 1));
    }
    #[test]
    fn stale_owner_or_fixed_revision_never_adopts_cache() {
        let row=CharacterRecord{id:1,account_id:"synthetic-owner".into(),slot:0,name:"initial".into(),level:96,job:0,state_json:json!({"level":96,"grow_type":0,"inventory":[],"accepted_quests":[],"completed_quests":[]}).to_string(),favorite_slot:0,other:Default::default()};
        let expected = NativeAccountSnapshot {
            revision: 1,
            globals: json!({"AccountFixedMaterials":{"synthetic-owner":{"Version":1,"Revision":0,"Counts":vec![0;12]}}}),
            account: crate::store::AccountRecord {
                id: row.account_id.clone(),
                created: 1,
                password_hash: None,
                other: Default::default(),
            },
            characters: vec![row.clone()],
        };
        assert!(same_physical_authority(&expected, &expected, &row));
        assert!(initial_actor_shape(&row, &row.state().unwrap(), 1));
        let before = row.state().unwrap();
        assert!(positive_first_scope(&before, &[3868]));
        assert!(!positive_first_scope(&before, &[]));
        assert!(!positive_first_scope(&before, &[12121]));
        assert!(!positive_first_scope(&before, &[3870]));
        let mut after = before.clone();
        after["completed_quests"] = json!([3868]);
        assert!(!positive_first_scope(&after, &[12121]));
        assert!(!positive_first_scope(&after, &[4868]));

        let mut changed = expected.clone();
        changed.globals["AccountFixedMaterials"]["synthetic-owner"]["Revision"] = json!(1);
        assert!(!same_physical_authority(&expected, &changed, &row));
        changed = expected.clone();
        changed.characters[0].favorite_slot = 1;
        assert!(!same_physical_authority(&expected, &changed, &row));
        changed = expected.clone();
        changed.account.id = "different-owner".into();
        assert!(!same_physical_authority(&expected, &changed, &row));
        let result = silent();
        assert!(
            result.prepared.is_none() && result.accepted.is_none() && result.packets.is_empty()
        );
        let mut denied = row.state().unwrap();
        denied["faction_choice"] = json!(3870);
        assert!(!initial_actor_shape(&row, &denied, 1));
        denied = row.state().unwrap();
        denied["inventory"] = json!([[65, COMMUNICATOR, 1]]);
        assert!(!initial_actor_shape(&row, &denied, 1));
    }
    #[test]
    fn later_scope_requires_actual_faction_and_held_unique_item() {
        // Pure admission negatives and source-derived plan-shape checks only.
        // The genuine positive actor and every reward come from actual TCP.
        let row = CharacterRecord {
            id: 1,
            account_id: "synthetic-owner".into(),
            slot: 0,
            name: "initial".into(),
            level: 96,
            job: 0,
            state_json: json!({
                "level":96, "grow_type":0, "inventory":[],
                "accepted_quests":[], "completed_quests":[]
            })
            .to_string(),
            favorite_slot: 0,
            other: Default::default(),
        };
        let mut state = row.state().unwrap();
        assert!(completed_faction_actor(&row, &state, 1).is_none());
        state["faction_choice"] = json!(3870);
        state["completed_quests"] = json!([3779, 3868]);
        assert!(completed_faction_actor(&row, &state, 1).is_none());
        state["completed_quests"] = json!([3779, 3868, 3870, 3871]);
        assert!(completed_faction_actor(&row, &state, 1).is_none());
        state["completed_quests"] = json!([3779, 3868, 3870]);
        state["accepted_quests"] = json!([3870]);
        assert!(completed_faction_actor(&row, &state, 1).is_none());
        state["accepted_quests"] = json!([]);
        state["faction_choice"] = json!(3871);
        assert!(completed_faction_actor(&row, &state, 1).is_none());
        assert!(!positive_second_scope(&state, &vec![], &[12121]));
        assert!(!positive_second_scope(
            &state,
            &vec![],
            &[12121, 12122, 3870]
        ));
        assert!(!positive_second_scope(
            &state,
            &vec![(65, COMMUNICATOR, 1)],
            &[12121, 12122]
        ));
        state["completed_quests"] = json!([3779, 3868, 3870, 12121, 12122]);
        assert!(!completed_second_scope(&state, &vec![]));
        assert!(!completed_second_scope(
            &state,
            &vec![(65, COMMUNICATOR, 2)]
        ));
        assert!(!completed_second_scope(
            &state,
            &vec![(177, COMMUNICATOR, 1)]
        ));
        state["inventory_locks"] = json!({"65": true});
        assert!(!completed_second_scope(
            &state,
            &vec![(65, COMMUNICATOR, 1)]
        ));
    }

    #[test]
    #[ignore = "exact private original #512 actual C1449 physical vectors; read-only native projection only"]
    fn source_existing_actual_skip_vectors() {
        let carry: Value = serde_json::from_slice(
            &std::fs::read(std::env::var("CSHARP_MANUAL_PAST_CARRY_JSON").unwrap()).unwrap(),
        )
        .unwrap();
        let source: Value = serde_json::from_slice(
            &std::fs::read(std::env::var("CSHARP_MIA_FACTION_JSON").unwrap()).unwrap(),
        )
        .unwrap();
        assert_eq!(
            source["SourceCommit"],
            "fd72e69992bcdf9cf46257469944832420df8a28"
        );
        assert_eq!(source["RustCommit"], std::env::var("RUST_COMMIT").unwrap());
        assert_eq!(source["Complete"], true);
        assert_eq!(carry["Complete"], true);
        assert_eq!(carry["SourceCommit"], source["SourceCommit"]);
        assert_eq!(carry["RustCommit"], source["RustCommit"]);
        assert_eq!(carry["Owner"], source["Owner"]);
        for label in ["partial-skip", "past-skip"] {
            let c = source["Cases"]
                .as_array()
                .unwrap()
                .iter()
                .find(|c| c["Label"] == label)
                .unwrap();
            let before: CharacterRecord =
                serde_json::from_str(c["Before"]["Characters"][0].as_str().unwrap()).unwrap();
            let after: CharacterRecord =
                serde_json::from_str(c["After"]["Characters"][0].as_str().unwrap()).unwrap();
            assert_eq!(before.account_id, source["Owner"].as_str().unwrap());
            assert_eq!(before.id, after.id);
            let planned = plan(&before, (c["Now"].as_u64().unwrap() / 1000) as i64)
                .unwrap()
                .expect("source original whole plan");
            assert!(
                planned.state().unwrap() == after.state().unwrap(),
                "source exact full role state"
            );
            let observation = carry["Observations"]
                .as_array()
                .unwrap()
                .iter()
                .find(|c| c["Label"] == label)
                .unwrap();
            let repeat: Vec<u32> =
                serde_json::from_value(observation["RepeatIds"].clone()).unwrap();
            assert!(
                manual_past_preview::plan(&planned).unwrap() == repeat,
                "source exact repeat plan"
            );
        }
        println!("MANUAL_PAST_SKIP_VECTOR_PASS exact-role=2 repeat=2 writes=0");
    }
}
