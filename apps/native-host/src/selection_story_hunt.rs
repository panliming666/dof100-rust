//! Resume the original three already-earned story hunts at character selection.
use crate::{
    period_inventory::effective_inventory,
    quests::{NativeQuestCatalog, accepted_ids, ids},
    selection_switch::{commit_projection, commit_view},
    store::{CharacterRecord, NativeAccountSnapshot, StoreError},
    tutorial_flags::{expansion, locked, write_received_untimed},
};
use dof100_domain::native_shared_materials::SharedMaterialKind;
use serde::Deserialize;
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::OnceLock;
fn invalid() -> StoreError {
    StoreError::InvalidRecord
}
#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Catalog {
    commit: String,
    steps: Vec<Step>,
    rewards: BTreeMap<u32, Reward>,
    gold_table: Vec<i32>,
    items: Vec<Item>,
}
#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Step {
    quest: u32,
    parent: u32,
    event_step: bool,
    hunt: Hunt,
    required_subs: Vec<u32>,
    scene_flag: u32,
    equip_slot_bit: i32,
    awakening: i32,
    map_step: bool,
    shared: bool,
    costs: Vec<i32>,
}
#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Hunt {
    targets: Vec<Target>,
}
#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Target {
    count: i32,
}
#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Reward {
    lv: i32,
    exp: u32,
    epic: i32,
    ign: i32,
    gold: i64,
    fix: Vec<Vec<i64>>,
    sel: Vec<Vec<i64>>,
}
#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Item {
    item: i64,
    start: i32,
    end: i32,
    capacity: i64,
    separate: bool,
    equipment: bool,
    maximum: u16,
    rarity: i32,
    period_mask: u16,
}
#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Clear {
    quest: u32,
    sub_type: i32,
    required: Vec<u32>,
}
#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Chains {
    clears: Vec<Clear>,
}
fn catalog() -> Result<&'static Catalog, StoreError> {
    static DATA: OnceLock<Result<Catalog, StoreError>> = OnceLock::new();
    DATA.get_or_init(|| {
        let value: Catalog = serde_json::from_str(include_str!(
            "../resources/native-entry/story-hunt-catalog.json"
        ))
        .map_err(|_| invalid())?;
        if value.commit != "68d38fbd5e2a26e6cbef6a500325a27299ddac1f"
            || value.steps.len() != 3
            || value.items.len() != 2
            || value.steps.iter().any(|s| {
                !s.event_step
                    || s.scene_flag != 0
                    || s.equip_slot_bit != 0
                    || s.awakening != 0
                    || s.map_step
                    || s.shared
                    || !s.costs.is_empty()
            })
            || value
                .rewards
                .values()
                .any(|r| r.exp != 0 || r.epic != 0 || r.ign != 0 || !r.sel.is_empty())
            || value.items.iter().any(|i| {
                i.equipment
                    || i.maximum != 0
                    || i.rarity == 7
                    || i.period_mask != 0
                    || i.capacity <= 0
            })
        {
            return Err(invalid());
        }
        Ok(value)
    })
    .as_ref()
    .map_err(|e| *e)
}
pub fn metadata() -> Result<Value, StoreError> {
    serde_json::from_str(include_str!(
        "../resources/native-entry/story-hunt-catalog.json"
    ))
    .map_err(|_| invalid())
}
fn chains() -> Result<&'static Chains, StoreError> {
    static DATA: OnceLock<Result<Chains, StoreError>> = OnceLock::new();
    DATA.get_or_init(|| {
        serde_json::from_str(include_str!("../resources/native-entry/quest-catalog.json"))
            .map_err(|_| invalid())
    })
    .as_ref()
    .map_err(|e| *e)
}
pub fn reward(row: &CharacterRecord, step: u32) -> Result<(u32, Vec<(i64, i64)>), StoreError> {
    let data = catalog()?;
    let rule = data.rewards.get(&step).ok_or_else(invalid)?;
    let gold = if (1..=2000000).contains(&rule.gold) {
        rule.gold as u32
    } else if rule.gold == 0 {
        usize::try_from(rule.lv)
            .ok()
            .and_then(|n| data.gold_table.get(n))
            .copied()
            .unwrap_or(0)
            .max(0) as u32
    } else {
        0
    };
    let branch = row
        .state()?
        .get("grow_type")
        .and_then(Value::as_i64)
        .and_then(|v| u8::try_from(v).ok())
        .unwrap_or(0)
        & 15;
    let items = rule
        .fix
        .iter()
        .filter(|r| {
            r.len() >= 4
                && r[0] > 0
                && r[1] > 0
                && (r[2] < 0 || r[2] == i64::from(row.job))
                && (r[3] < 0 || r[3] == i64::from(branch))
        })
        .map(|r| (r[0], r[1]))
        .collect();
    Ok((gold, items))
}
/// PendingHunt never reads bag or pets; malformed unrelated inventories cannot
/// turn an unearned objective into a different selection failure.
pub fn pending_hunt(row: &CharacterRecord, parent: u32) -> Result<u32, StoreError> {
    let Some(step) = catalog()?.steps.iter().find(|s| s.parent == parent) else {
        return Ok(0);
    };
    let state = row.state()?;
    let accepted = accepted_ids(&state)?;
    let done = ids(&state, "completed_quests")?;
    if !accepted.contains(&parent)
        || !accepted.contains(&step.quest)
        || done.contains(&parent)
        || done.contains(&step.quest)
        || step.required_subs.iter().find(|q| !done.contains(q)) != Some(&step.quest)
    {
        return Ok(0);
    }
    let quests = NativeQuestCatalog::pinned()?;
    let completed = quests
        .effective_completed(row)?
        .into_iter()
        .collect::<BTreeSet<_>>();
    if !quests.character_eligible_state(row, &state, parent, &accepted, &completed)?
        || !quests.requirements_state(parent, &completed)
        || !quests.character_eligible_state(row, &state, step.quest, &accepted, &completed)?
    {
        return Ok(0);
    }
    let mut counts = vec![0_i32; step.hunt.targets.len()];
    if let Some(values) = state
        .get("epic_hunt_counts")
        .and_then(|v| v.get(step.quest.to_string()))
        .and_then(Value::as_array)
    {
        for (count, value) in counts.iter_mut().zip(values) {
            let value = if value.is_null() {
                0
            } else {
                let Some(value) = value.as_i64().and_then(|v| i32::try_from(v).ok()) else {
                    break;
                };
                value
            };
            *count = (*count).max(value);
        }
    }
    Ok(
        if step
            .hunt
            .targets
            .iter()
            .zip(counts)
            .all(|(target, have)| have >= target.count)
        {
            step.quest
        } else {
            0
        },
    )
}
fn add_next(accepted: &mut Vec<u32>, completed: &[u32]) -> Result<(), StoreError> {
    let definitions = &chains()?.clears;
    if accepted.contains(&8736)
        && !completed.contains(&8736)
        && let Some(rule) = definitions.iter().find(|r| r.quest == 8736)
    {
        for id in &rule.required {
            if !accepted.contains(id) && !completed.contains(id) {
                accepted.push(*id)
            }
        }
    }
    for parent in accepted.clone() {
        if completed.contains(&parent) {
            continue;
        }
        if let Some(rule) = definitions
            .iter()
            .find(|r| r.quest == parent && r.sub_type == 2)
            && let Some(next) = rule.required.iter().find(|q| !completed.contains(q))
            && *next != 0
            && !accepted.contains(next)
        {
            accepted.push(*next)
        }
    }
    Ok(())
}
fn place(state: &Value, bag: &mut Vec<(i32, i64, i64)>, item: &Item, amount: i64) -> bool {
    if amount <= 0 || (!item.separate && item.capacity != 1 && amount > item.capacity) {
        return false;
    }
    let end = if matches!(item.start, 9 | 65 | 121 | 177 | 233) {
        item.end.min(item.start + 31 + expansion(state))
    } else {
        item.end
    };
    let single = item.separate || item.capacity == 1;
    if !single
        && let Some(old) = bag.iter_mut().find(|r| {
            r.1 == item.item
                && r.2 <= item.capacity - amount
                && !locked(state, r.0)
                && ((item.start..=end).contains(&r.0) || item.start == 65 && (3..=8).contains(&r.0))
        })
    {
        old.2 += amount;
        return true;
    }
    let mut used = bag.iter().map(|r| r.0).collect::<BTreeSet<_>>();
    if used.len() != bag.len() {
        return false;
    }
    for slot in item.start..=end {
        if locked(state, slot) {
            used.insert(slot);
        }
    }
    if item.start == 65 {
        for slot in 3..=8 {
            if locked(state, slot) {
                used.insert(slot);
            }
        }
    }
    for _ in 0..if single { amount } else { 1 } {
        let slot = (item.start..=end)
            .chain((3..=8).filter(|_| item.start == 65))
            .find(|slot| !used.contains(slot));
        let Some(slot) = slot else { return false };
        used.insert(slot);
        bag.push((slot, item.item, if single { 1 } else { amount }));
    }
    true
}
fn physical(
    state: &mut Value,
    snapshot: &NativeAccountSnapshot,
    owner: &str,
) -> Result<(), StoreError> {
    let expected = snapshot
        .globals
        .get("AccountFixedMaterials")
        .and_then(|v| v.get(owner))
        .and_then(|v| v.get("Counts"))
        .and_then(Value::as_array)
        .ok_or_else(invalid)?;
    let mut actual = [0i64; 12];
    if let Some(rows) = state.get_mut("inventory").and_then(Value::as_array_mut) {
        for raw in rows.iter() {
            let Some(cells) = raw.as_array() else {
                continue;
            };
            let Some(item) = cells.get(1).and_then(Value::as_i64) else {
                continue;
            };
            if let Some(index) = SharedMaterialKind::ALL
                .iter()
                .position(|kind| i64::from(kind.item()) == item)
            {
                if cells.len() != 3
                    || cells[0].as_i64() != Some(363 + index as i64)
                    || actual[index] != 0
                {
                    return Err(invalid());
                }
                actual[index] = cells[2].as_i64().ok_or_else(invalid)?;
            }
        }
        if expected.len() != 12
            || actual
                .iter()
                .zip(expected)
                .any(|(&actual, expected)| expected.as_i64() != Some(actual))
        {
            return Err(invalid());
        }
        rows.retain(|raw| {
            !raw.as_array()
                .and_then(|r| r.get(1))
                .and_then(Value::as_i64)
                .is_some_and(|item| {
                    SharedMaterialKind::ALL
                        .iter()
                        .any(|kind| i64::from(kind.item()) == item)
                })
        });
    } else if expected.iter().any(|v| v.as_i64() != Some(0)) {
        return Err(invalid());
    }
    Ok(())
}
fn finish(
    snapshot: &NativeAccountSnapshot,
    row: &CharacterRecord,
    step: u32,
    now: i64,
) -> Result<Option<CharacterRecord>, StoreError> {
    let state = commit_view(snapshot, row)?;
    let mut projected = row.clone();
    projected.state_json = state.to_string();
    let (coins, rewards) = reward(row, step)?;
    let gold = state
        .get("gold")
        .and_then(Value::as_i64)
        .and_then(|n| i32::try_from(n).ok())
        .unwrap_or(0)
        .max(0);
    if coins > (i32::MAX - gold) as u32 {
        return Ok(None);
    }
    let mut next = state.clone();
    if !rewards.is_empty() {
        let mut bag = effective_inventory(&state, now);
        for (item, count) in rewards {
            let item = catalog()?
                .items
                .iter()
                .find(|i| i.item == item)
                .ok_or_else(invalid)?;
            if !place(&state, &mut bag, item, count) {
                return Ok(None);
            }
        }
        let Some(written) = write_received_untimed(&projected, next, &bag, now, |item| {
            catalog()
                .ok()?
                .items
                .iter()
                .find(|i| i.item == item)
                .map(|i| i.maximum)
        })?
        else {
            return Ok(None);
        };
        next = written.state()?;
    }
    if coins != 0 {
        next["gold"] = json!(gold + i32::try_from(coins).map_err(|_| invalid())?);
    }
    let mut completed = ids(&next, "completed_quests")?;
    let mut accepted = accepted_ids(&next)?;
    completed.push(step);
    let required = chains()?
        .clears
        .iter()
        .find(|r| r.quest == step)
        .map(|r| r.required.as_slice())
        .unwrap_or(&[]);
    accepted.retain(|q| *q != step && *q != 0 && !required.contains(q));
    add_next(&mut accepted, &completed)?;
    next["accepted_quests"] = json!(accepted);
    next["completed_quests"] = json!(completed);
    for key in [
        "npc_quest_ready",
        "epic_hunt_counts",
        "quest_hunt_ready",
        "wisdom_map_ready",
        "quest_clear_counts",
        "quest_last_clear_day",
    ] {
        if let Some(progress) = next.get_mut(key).and_then(Value::as_object_mut) {
            progress.remove(&step.to_string());
        }
    }
    physical(&mut next, snapshot, &row.account_id)?;
    let mut after = row.clone();
    after.state_json = next.to_string();
    commit_projection(snapshot, row, &after, now).map(Some)
}
pub struct StoryHuntPlan {
    pub character: CharacterRecord,
    pub completed: Vec<u32>,
}
pub fn resume_story_hunts(
    snapshot: &NativeAccountSnapshot,
    row: &CharacterRecord,
    now: i64,
) -> Result<StoryHuntPlan, StoreError> {
    if row.account_id != snapshot.account.id {
        return Err(invalid());
    }
    let mut current = row.clone();
    let mut completed = Vec::new();
    let mut seen = BTreeSet::new();
    for parent in accepted_ids(&row.state()?)?
        .into_iter()
        .filter(|q| seen.insert(*q))
    {
        let step = pending_hunt(&current, parent)?;
        if step == 0 {
            continue;
        }
        let Some(next) = finish(snapshot, &current, step, now)? else {
            break;
        };
        current = next;
        completed.push(step);
    }
    Ok(StoryHuntPlan {
        character: current,
        completed,
    })
}
