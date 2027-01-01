//! Account-fixed crystal deltas for ordinary and indexed story quests.
//! The native selected-view token is taken from the host's own cached
//! account snapshot, never from the request. SQL stores only physical rows.
use crate::store::{CharacterRecord, NativeAccountSnapshot, StoreError};
use serde_json::{Value, json};

pub(crate) const ITEM: i64 = 3037;
pub(crate) const SLOT: i32 = 367;
fn invalid() -> StoreError {
    StoreError::InvalidRecord
}
/// Fixed slots 363..367 hold four colours and colourless cubes. An NPC
/// meeting can settle all four colours, but advances the pool revision once.
pub(crate) fn delta(id: u32) -> Option<[i64; 5]> {
    match id {
        _ if crate::campaign86::cube_gate(id) => Some([0, 0, 0, 0, -1]),
        _ if crate::campaign86::awakening_cost(id) => Some([0, 0, 0, 0, -100]),
        12829 if crate::campaign86::anton_enabled() => Some([0, 0, 0, 0, -100]),
        3181 => Some([0, 0, 0, 0, 30]),
        3182 => Some([0, 0, 0, 0, -30]),
        3209 => Some([0, 0, 0, 0, -100]),
        3270 | 3346 | 3622 | 3763
            if crate::campaign86::configured()
                .ok()
                .flatten()?
                .nodes
                .contains_key(&id) =>
        {
            Some(match id {
                3270 => [0, 0, 0, 0, -20],
                3346 => [-30, 0, 0, 0, 0],
                3622 => [0, 0, 0, 0, -500],
                _ => [-200, -200, -200, -200, 0],
            })
        }
        _ => None,
    }
}
pub(crate) fn pays(id: u32, item: i64, slot: i32) -> bool {
    (363..=367).contains(&slot)
        && dof100_domain::native_shared_materials::SharedMaterialKind::from_slot(slot as u16)
            .is_some_and(|m| i64::from(m.item()) == item)
        && delta(id).is_some_and(|d| d[(slot - 363) as usize] < 0)
}
const PAID_CHILD: u32 = 3763;
pub(crate) fn paid_parent(id: u32) -> bool {
    id == 3729 && delta(PAID_CHILD).is_some()
}
/// A paid child can be settled on its NPC report or a later interaction
/// with the parent. Only the transition to completed owns the debit.
pub(crate) fn payment(
    before: &CharacterRecord,
    after: &CharacterRecord,
) -> Result<Option<u32>, StoreError> {
    let old = before.state()?;
    if !crate::quests::accepted_ids(&old)?.contains(&PAID_CHILD)
        || crate::quests::ids(&old, "completed_quests")?.contains(&PAID_CHILD)
        || !crate::quests::ids(&after.state()?, "completed_quests")?.contains(&PAID_CHILD)
    {
        return Ok(None);
    }
    delta(PAID_CHILD).ok_or_else(invalid)?;
    Ok(Some(PAID_CHILD))
}
pub(crate) fn save_event(
    store: &crate::store::NativeMysqlStore,
    snapshot: &NativeAccountSnapshot,
    before: &CharacterRecord,
    next: &CharacterRecord,
    mut changes: Vec<crate::town_entry::EntryPacket>,
    now: i64,
) -> Result<crate::store::PreparedSessionCommand, StoreError> {
    let mut saved = if let Some(q) = payment(before, next)? {
        let mut staged = snapshot.clone();
        staged.globals = updated_globals(snapshot, &next.account_id, q)?.ok_or_else(invalid)?;
        let old = crate::selection_switch::source_selected_runtime(snapshot, before)?;
        let new = crate::selection_switch::source_selected_runtime(&staged, next)?;
        let mut packets = crate::quest_complete::quest_item_changes(&old, &new, now)?;
        packets.extend(changes.into_iter().filter(|p| p.opcode != 14));
        changes = packets;
        store.save_native_quest_cube_stage(snapshot, next, q)?
    } else {
        store.save_native_character_no_cera_delta_stage(snapshot, next)?
    };
    saved.packets = changes;
    Ok(saved)
}
fn pool<'a>(snapshot: &'a NativeAccountSnapshot, owner: &str) -> Result<&'a Value, StoreError> {
    if snapshot.account.id != owner
        || snapshot
            .globals
            .get("AccountFixedMaterialBlocks")
            .and_then(|v| v.get(owner))
            .is_some()
    {
        return Err(invalid());
    }
    let pool = snapshot
        .globals
        .get("AccountFixedMaterials")
        .and_then(|v| v.get(owner))
        .ok_or_else(invalid)?;
    if pool.get("Version").and_then(Value::as_i64) != Some(1)
        || pool
            .get("Revision")
            .and_then(Value::as_i64)
            .is_none_or(|n| n < 0)
        || pool
            .get("Counts")
            .and_then(Value::as_array)
            .is_none_or(|a| {
                a.len() != 12
                    || a.iter().any(|n| {
                        n.as_i64()
                            .is_none_or(|x| !(0..=i64::from(i32::MAX)).contains(&x))
                    })
            })
    {
        return Err(invalid());
    }
    Ok(pool)
}
/// Protect both logical material revision and counts, even when physical
/// selected role bytes are equal after a sibling's two offsetting spends.
pub(crate) fn physical_selected(
    selected_snapshot: &NativeAccountSnapshot,
    live: &NativeAccountSnapshot,
    selected: &CharacterRecord,
) -> Result<CharacterRecord, StoreError> {
    if pool(selected_snapshot, &selected.account_id)? != pool(live, &selected.account_id)? {
        return Err(StoreError::RevisionConflict);
    }
    let cached = selected_snapshot
        .characters
        .iter()
        .find(|r| r.id == selected.id && r.account_id == selected.account_id)
        .ok_or_else(invalid)?;
    if cached != selected
        && crate::selection_switch::source_selected_runtime(selected_snapshot, cached)? != *selected
    {
        return Err(StoreError::RevisionConflict);
    }
    if !live.characters.iter().any(|r| r == cached) {
        return Err(StoreError::RevisionConflict);
    }
    // Verify every physical sibling has no duplicated fixed rows/attributes.
    for row in &live.characters {
        crate::selection_switch::commit_view(live, row)?;
    }
    Ok(cached.clone())
}
pub(crate) fn updated_globals(
    snapshot: &NativeAccountSnapshot,
    owner: &str,
    id: u32,
) -> Result<Option<Value>, StoreError> {
    let old = pool(snapshot, owner)?;
    let change = delta(id).ok_or_else(invalid)?;
    let Some(revision) = old["Revision"].as_i64().and_then(|n| n.checked_add(1)) else {
        return Ok(None);
    };
    let mut globals = snapshot.globals.clone();
    for (idx, amount) in change.into_iter().enumerate() {
        let Some(count) = old["Counts"][idx]
            .as_i64()
            .and_then(|n| n.checked_add(amount))
            .filter(|n| (0..=i64::from(i32::MAX)).contains(n))
        else {
            return Ok(None);
        };
        globals["AccountFixedMaterials"][owner]["Counts"][idx] = json!(count);
    }
    globals["AccountFixedMaterials"][owner]["Revision"] = json!(revision);
    Ok(Some(globals))
}
pub(crate) fn reward_cube(state: &Value, bag: &mut Vec<(i32, i64, i64)>, amount: i64) -> bool {
    if amount <= 0 || crate::tutorial_flags::locked(state, SLOT) {
        return false;
    }
    if let Some(row) = bag.iter_mut().find(|r| r.0 == SLOT) {
        if row.1 != ITEM || row.2 > i64::from(i32::MAX) - amount {
            return false;
        }
        row.2 += amount;
        return true;
    }
    bag.push((SLOT, ITEM, amount));
    true
}
/// DropMissingSwitchItems uses the old logical row's literal Has gate and
/// the new logical bag. Only afterward may FixedMaterialStorage strip rows.
pub(crate) fn physical_after(
    before: &CharacterRecord,
    logical: &CharacterRecord,
    old: &NativeAccountSnapshot,
    globals: &Value,
    now: i64,
) -> Result<CharacterRecord, StoreError> {
    let old_logical = crate::selection_switch::source_selected_runtime(old, before)?;
    let mut next = crate::skill_switch_projection::prune_missing_on_commit(
        &old_logical,
        &logical.state()?,
        now,
    )?;
    let mut after = old.clone();
    after.globals = globals.clone();
    crate::selection_story_hunt::physical(&mut next, &after, &before.account_id)?;
    let mut row = logical.clone();
    row.state_json = next.to_string();
    Ok(row)
}
pub(crate) fn feedback(
    id: u32,
    selected: &CharacterRecord,
    scope: &NativeAccountSnapshot,
    now: i64,
) -> Result<Option<String>, StoreError> {
    let label = match id {
        3182 => "「水晶净化」",
        3209 => "「艾丽丝的帮助」",
        _ => return Ok(None),
    };
    let cached = scope
        .characters
        .iter()
        .find(|r| r.id == selected.id && r.account_id == selected.account_id)
        .ok_or_else(invalid)?;
    let logical = crate::selection_switch::source_selected_runtime(scope, cached)?;
    let state = logical.state()?;
    if !crate::quests::accepted_ids(&state)?.contains(&id) {
        return Ok(None);
    }
    let bag = crate::tutorial_flags::inventory(&state, now);
    let held = |item: i64| {
        bag.iter()
            .filter(|r| r.1 == item && !crate::tutorial_flags::locked(&state, r.0))
            .map(|r| r.2)
            .fold(0, i64::saturating_add)
    };
    let mut missing = Vec::new();
    let cube = (if id == 3182 { 30 } else { 100 }) - held(ITEM);
    if cube > 0 {
        missing.push(format!("无色小晶块 ×{cube}"));
    }
    if id == 3182 && held(10165043) < 1 {
        missing.push("灰色结晶 ×1".to_owned());
    }
    if missing.is_empty() {
        Ok(Some(format!(
            "{label} · 材料已齐，请检查背包空位后再交付。"
        )))
    } else {
        Ok(Some(format!(
            "{label} · 还缺{}。锁定物品不计入。",
            missing.join("、")
        )))
    }
}
