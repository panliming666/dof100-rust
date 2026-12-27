//! Verified ordinary C34 hand-in slice. No synthetic map, event, raid,
//! profession, pet, shared-account or max-level completion.
use crate::{
    quest_progress::{NativeQuestProgressCatalog, NativeQuestProgressView},
    quests::{NativeQuestCatalog, accepted_ids, ids},
    store::{
        CharacterRecord, NativeAccountSnapshot, NativeMysqlStore, PreparedSessionCommand,
        StoreError,
    },
    town_entry::EntryPacket,
};
use dof100_domain::native_level_progression::{
    experience_for_level, level_for_experience, natural_points_for_level,
};
use serde::Deserialize;
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, BTreeSet},
    sync::OnceLock,
};
fn invalid() -> StoreError {
    StoreError::InvalidRecord
}
#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Rewards {
    source_commit: String,
    quests: BTreeMap<u32, Option<Reward>>,
    exp_table: Vec<i64>,
    gold_table: Vec<i32>,
    item_cats: BTreeMap<i64, i32>,
}
#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Reward {
    lv: u8,
    exp: u32,
    diff: i64,
    epic: i32,
    ign: i32,
    gold: i64,
    fix: Vec<Vec<i64>>,
    sel: Vec<Vec<i64>>,
}
fn catalog() -> Result<&'static Rewards, StoreError> {
    static DATA: OnceLock<Result<Rewards, StoreError>> = OnceLock::new();
    DATA.get_or_init(|| {
        let mut data: Rewards = serde_json::from_slice(include_bytes!(
            "../resources/native-entry/quest-complete-rewards.json"
        ))
        .map_err(|_| invalid())?;
        if data.source_commit != "68d38fbd5e2a26e6cbef6a500325a27299ddac1f"
            || data.quests.len() != 22
        {
            return Err(invalid());
        }
        // Frozen C# quest-rewards.json.gz 6595 (Lv10, zero EXP/gold,
        // fixed title 26704 category1); no TitleBook section includes it.
        data.quests.insert(
            6595,
            Some(Reward {
                lv: 10,
                exp: 0,
                diff: 0,
                epic: 0,
                ign: 0,
                gold: -1,
                fix: vec![vec![26704, 1, -1, -1]],
                sel: Vec::new(),
            }),
        );
        data.item_cats.insert(26704, 1);
        Ok(data)
    })
    .as_ref()
    .map_err(|e| *e)
}
struct Award {
    exp: u32,
    gold: u32,
    items: Vec<(i64, i64)>,
}
fn resolve(
    data: &Rewards,
    row: &CharacterRecord,
    id: u32,
    choice: u16,
) -> Result<Option<Award>, StoreError> {
    let Some(q) = data.quests.get(&id) else {
        return Ok(None);
    };
    let Some(q) = q else {
        return Ok(Some(Award {
            exp: 0,
            gold: 0,
            items: Vec::new(),
        }));
    };
    let mut exp = q.exp;
    if exp > 0
        && q.ign != 0
        && let Some(base) = data.exp_table.get(usize::from(row.level - 1))
    {
        exp = (base * (1000 + q.diff) / 1000).max(0) as u32;
    }
    if row.level < 100 && q.epic != 0 && exp > 0 {
        exp = exp.saturating_mul(if q.lv <= 10 { 6 } else { 4 });
    }
    let gold = if q.gold > 0 && q.gold <= 2_000_000 {
        q.gold as u32
    } else if q.gold == 0 {
        data.gold_table
            .get(usize::from(if q.ign != 0 { row.level } else { q.lv }))
            .copied()
            .unwrap_or(0)
            .max(0) as u32
    } else {
        0
    };
    let raw = row
        .state()?
        .get("grow_type")
        .and_then(Value::as_u64)
        .unwrap_or(0)
        & 15;
    let branch = if matches!(row.job, 9 | 10) && raw == 1 {
        0
    } else {
        raw as i64
    };
    let matches = |r: &&Vec<i64>| {
        r.len() >= 4 && (r[2] < 0 || r[2] == i64::from(row.job)) && (r[3] < 0 || r[3] == branch)
    };
    let mut items = q
        .fix
        .iter()
        .filter(matches)
        .filter(|r| r[0] > 0 && r[1] > 0)
        .map(|r| (r[0], r[1]))
        .collect::<Vec<_>>();
    if !q.sel.is_empty() {
        let candidates = q.sel.iter().filter(matches).collect::<Vec<_>>();
        if candidates.is_empty() {
            if items.is_empty() {
                return Ok(None);
            }
        } else {
            let index = usize::from(choice);
            let chosen = candidates
                .get(index)
                .copied()
                .or_else(|| q.sel.get(index).filter(matches));
            let Some(chosen) = chosen.filter(|r| r[0] > 0 && r[1] > 0) else {
                return Ok(None);
            };
            items.push((chosen[0], chosen[1]));
        }
    }
    Ok(Some(Award { exp, gold, items }))
}
fn place(
    data: &Rewards,
    progress: &NativeQuestProgressCatalog,
    state: &Value,
    bag: &mut Vec<(i32, i64, i64)>,
    item: i64,
    count: i64,
) -> Result<bool, StoreError> {
    let cat = *data.item_cats.get(&item).ok_or_else(invalid)?;
    let (worn, rarity) = progress.reward_equipment(u32::try_from(item).map_err(|_| invalid())?);
    if rarity >= 7
        || !matches!(cat, 1 | 2 | 4)
        || count <= 0
        || count > i64::from(i32::MAX)
        || crate::period_inventory::classify(item) != 0
    {
        return Ok(false);
    }
    let gear = cat == 1 || worn >= 0;
    let start = if gear {
        9
    } else {
        match cat {
            2 => 65,
            4 => 177,
            _ => return Ok(false),
        }
    };
    let end = start + 31 + crate::tutorial_flags::expansion(state);
    if !gear
        && let Some(old) = bag.iter_mut().find(|b| {
            b.1 == item
                && b.2 <= i64::from(i32::MAX) - count
                && !crate::tutorial_flags::locked(state, b.0)
                && ((start..=end).contains(&b.0) || (start == 65 && (3..=8).contains(&b.0)))
        })
    {
        old.2 += count;
        return Ok(true);
    }
    let mut used = bag.iter().map(|b| b.0).collect::<BTreeSet<_>>();
    if used.len() != bag.len() {
        return Ok(false);
    }
    let copies = if gear { count } else { 1 };
    for _ in 0..copies {
        let Some(slot) = (start..=end)
            .chain((3..=8).filter(|_| start == 65))
            .find(|s| !used.contains(s) && !crate::tutorial_flags::locked(state, *s))
        else {
            return Ok(false);
        };
        used.insert(slot);
        bag.push((slot, item, if gear { 1 } else { count }));
    }
    Ok(true)
}
fn add_exp(row: &CharacterRecord, amount: u32) -> Result<CharacterRecord, StoreError> {
    let total = row
        .effective_experience()?
        .saturating_add(u64::from(amount));
    crate::premium_reconcile::grant_growth_experience(row, total, level_for_experience(total))
}
struct Candidate {
    next: CharacterRecord,
    exp: u32,
}
fn plan(
    snapshot: &NativeAccountSnapshot,
    row: &CharacterRecord,
    id: u32,
    choice: u16,
    phase: &str,
    now: i64,
    missing_equipment: &mut usize,
) -> Result<Option<Candidate>, StoreError> {
    let data = catalog()?;
    let quests = NativeQuestCatalog::pinned()?;
    let progress = NativeQuestProgressCatalog::pinned()?;
    if (row.level >= 100 && id != 6595)
        || !data.quests.contains_key(&id)
        || !quests.manual_acceptance_scope(id)
        || (progress.is_npc_objective(id) && phase != "Town")
    {
        return Ok(None);
    }
    // Only the native host's default-closed activity profile is implemented.
    // An account with an existing pass document must await atomic pass credit.
    if snapshot
        .globals
        .get("BattlePass")
        .and_then(|v| v.get(&row.account_id))
        .is_some_and(|v| !v.is_null())
    {
        return Ok(None);
    }
    let state = row.state()?;
    if state.get("blade_song").is_some_and(|v| !v.is_null()) {
        return Ok(None);
    }
    let mut active = accepted_ids(&state)?;
    let mut done = ids(&state, "completed_quests")?;
    let flags = done.iter().copied().collect::<BTreeSet<_>>();
    if !active.contains(&id)
        || flags.contains(&id)
        || !quests.acceptance_character_eligible(row, id)?
        || !quests.finish_step_allowed(id, &active.iter().copied().collect(), &flags)
        || (id == 6595 && !quests.requirements_state(id, &flags))
    {
        return Ok(None);
    }
    let runtime = crate::inventory::runtime_row(snapshot, row, now)?;
    let view = NativeQuestProgressView::new(&runtime, quests, progress, now)?;
    if view.remaining(id)? != 0 {
        return Ok(None);
    }
    let Some(mut award) = resolve(data, row, id, choice)? else {
        return Ok(None);
    };
    let base = award.exp;
    if row.level <= 94
        && state
            .get("adventure_quest_exp_until")
            .and_then(Value::as_i64)
            .is_some_and(|v| v > now)
    {
        award.exp = (u64::from(base) * 110 / 100).min(u64::from(u32::MAX)) as u32;
    }
    if crate::premium_state::PremiumView::read(&snapshot.globals, &row.account_id)?.active(84, now)
    {
        award.exp = award
            .exp
            .saturating_add((u64::from(base) * 20 / 100) as u32);
    }
    let original = crate::tutorial_flags::inventory(&runtime.state()?, now);
    let mut bag = original.clone();
    let mut gold = crate::ordinary3_pickup::wallet(&state, "gold");
    let prior_gold = gold;
    let costs = progress.ordinary_finish_costs(id);
    for pair in costs.chunks_exact(2) {
        let (item, mut owed) = (pair[0], pair[1]);
        if item < 0 || owed <= 0 {
            return Ok(None);
        }
        if item == 0 {
            let Ok(n) = i32::try_from(owed) else {
                return Ok(None);
            };
            let Some(next) = gold.checked_sub(n).filter(|x| *x >= 0) else {
                return Ok(None);
            };
            gold = next;
            continue;
        }
        // Shared material authority is intentionally not a physical bag cost.
        for index in (0..bag.len()).rev() {
            if owed == 0 {
                break;
            }
            if bag[index].1 != item || crate::tutorial_flags::locked(&state, bag[index].0) {
                continue;
            }
            if (363..=374).contains(&bag[index].0) {
                return Ok(None);
            }
            let used = bag[index].2.min(owed);
            owed -= used;
            bag[index].2 -= used;
            if bag[index].2 == 0 {
                bag.remove(index);
            }
        }
        if owed != 0 {
            return Ok(None);
        }
    }
    if !costs.len().is_multiple_of(2) {
        return Ok(None);
    }
    let Some(after_gold) = i32::try_from(award.gold)
        .ok()
        .and_then(|v| gold.checked_add(v))
    else {
        return Ok(None);
    };
    let mut next = state.clone();
    for &(slot, _, _) in &original {
        if !bag.iter().any(|b| b.0 == slot)
            && !crate::tutorial_flags::clear_position(&mut next, &state, slot, false, now)
        {
            return Ok(None);
        }
    }
    for (index, &(item, count)) in award.items.iter().enumerate() {
        if !place(data, progress, &state, &mut bag, item, count)? {
            let gear = |item: i64| {
                data.item_cats.get(&item) == Some(&1)
                    || progress.reward_equipment(item as u32).0 >= 0
            };
            let occupied = bag.iter().map(|b| b.0).collect::<BTreeSet<_>>();
            if gear(item)
                && award.items[index..].iter().all(|&(i, c)| c == 1 && gear(i))
                && occupied.len() == bag.len()
                && (9..=40 + crate::tutorial_flags::expansion(&state)).all(|slot| {
                    occupied.contains(&slot) || crate::tutorial_flags::locked(&state, slot)
                })
            {
                *missing_equipment = award.items.len() - index;
            }
            return Ok(None);
        }
    }
    if !costs.is_empty() || !award.items.is_empty() {
        if bag.iter().any(|b| (363..=374).contains(&b.0)) {
            return Ok(None);
        }
        if award.items.is_empty() {
            next = crate::period_inventory::write_remaining_inventory(&next, &bag, now)?;
        } else {
            let Some(received) =
                crate::tutorial_flags::write_received_untimed(row, next, &bag, now, |item| {
                    data.item_cats
                        .contains_key(&item)
                        .then(|| crate::repair_catalog::max_durability(item as u32).ok())
                        .flatten()
                })?
            else {
                return Ok(None);
            };
            next = received.state()?;
        }
    }
    if after_gold != prior_gold {
        next["gold"] = json!(after_gold);
    }
    done.push(id);
    let children = quests.finish_children(id);
    active.retain(|q| *q != id && !children.contains(q));
    quests.append_accept_steps(&mut active, &done.iter().copied().collect());
    next["accepted_quests"] = json!(active);
    next["completed_quests"] = json!(done);
    for key in [
        "npc_quest_ready",
        "epic_hunt_counts",
        "quest_hunt_ready",
        "wisdom_map_ready",
        "quest_clear_counts",
        "quest_last_clear_day",
    ] {
        if let Some(map) = next.get_mut(key).and_then(Value::as_object_mut) {
            map.shift_remove(&id.to_string());
        }
    }
    let mut candidate = row.clone();
    candidate.state_json = next.to_string();
    if award.exp > 0 {
        candidate = add_exp(&candidate, award.exp)?;
    }
    if award.exp != 0 || award.gold != 0 || !award.items.is_empty() {
        let floor = quests.story_catch_up_floor(&candidate, id)?;
        if floor > candidate.level {
            let total = experience_for_level(floor).map_err(|_| invalid())?;
            let current = candidate.effective_experience()?;
            if total > current {
                award.exp =
                    (u64::from(award.exp) + total - current).min(u64::from(u32::MAX)) as u32;
                candidate =
                    crate::premium_reconcile::grant_growth_experience(&candidate, total, floor)?;
            }
        }
    }
    if candidate.level >= 100
        && (id != 6595 || row.level != 100 || award.exp != 0 || award.gold != 0)
    {
        return Ok(None);
    }
    candidate = crate::selection_switch::commit_projection(snapshot, row, &candidate, now)?;
    Ok(Some(Candidate {
        next: candidate,
        exp: award.exp,
    }))
}

pub struct FinishResult {
    pub saved: Option<PreparedSessionCommand>,
    pub quest: u32,
    pub exp: u32,
    pub missing_equipment: usize,
    pub failure_code: u8,
}
pub fn execute(
    store: &NativeMysqlStore,
    row: Option<&CharacterRecord>,
    account: Option<&str>,
    current: bool,
    phase: &str,
    body: &[u8],
    now: i64,
) -> Result<FinishResult, StoreError> {
    let fail = || FinishResult {
        saved: None,
        quest: 0,
        exp: 0,
        missing_equipment: 0,
        failure_code: 7,
    };
    if row.is_some() && (!current || row.is_some_and(|r| Some(r.account_id.as_str()) != account)) {
        return Ok(FinishResult {
            failure_code: 20,
            ..fail()
        });
    }
    let (Some(row), Some(account), Some(raw)) = (row, account, body.get(2..4)) else {
        return Ok(fail());
    };
    if !current || row.account_id != account {
        return Ok(fail());
    }
    let id = u32::from(u16::from_le_bytes(raw.try_into().expect("two bytes")));
    let choice = body.get(4..6).map_or(u16::MAX, |v| {
        u16::from_le_bytes(v.try_into().expect("two bytes"))
    });
    let mut missing_equipment = 0;
    let attempt = (|| {
        let snapshot = store.account_snapshot(account)?;
        if !snapshot.characters.iter().any(|r| r == row) {
            return Err(StoreError::RevisionConflict);
        }
        let Some(candidate) = plan(
            &snapshot,
            row,
            id,
            choice,
            phase,
            now,
            &mut missing_equipment,
        )?
        else {
            return Ok(None);
        };
        let saved = store.save_native_character_no_cera_delta_stage(&snapshot, &candidate.next)?;
        Ok(Some(FinishResult {
            saved: Some(saved),
            quest: id,
            exp: candidate.exp,
            missing_equipment: 0,
            failure_code: 7,
        }))
    })();
    match attempt {
        Ok(Some(value)) => Ok(value),
        Ok(None) => Ok(FinishResult {
            quest: id,
            missing_equipment,
            ..fail()
        }),
        Err(StoreError::Unavailable | StoreError::RevisionConflict) => Ok(fail()),
        Err(error) => Err(error),
    }
}
pub fn packets(
    before: &CharacterRecord,
    snapshot: &NativeAccountSnapshot,
    row: &CharacterRecord,
    quest: u32,
    exp: u32,
    now: i64,
) -> Result<Vec<EntryPacket>, StoreError> {
    let packet = |class, opcode, body, compressed| EntryPacket {
        class,
        opcode,
        body,
        compressed,
    };
    let mut result = Vec::new();
    let old = crate::inventory::rows_at(&before.state()?, now)?;
    let state = row.state()?;
    let bag = crate::inventory::rows_at(&state, now)?;
    let slots = old
        .iter()
        .chain(bag.iter())
        .map(|i| i.0)
        .collect::<BTreeSet<_>>();
    for slot in slots {
        let a = old.iter().find(|i| i.0 == slot);
        let b = bag.iter().find(|i| i.0 == slot);
        if a == b {
            continue;
        }
        let (item, count) = b.map_or((i64::from(u32::MAX), 0), |v| (v.1, v.2));
        let durability = crate::repair_catalog::max_durability(item as u32)?;
        result.push(packet(
            0,
            14,
            crate::ordinary3_pickup::item_update(&state, slot, item, count, durability)?,
            false,
        ));
    }
    let gold = crate::ordinary3_pickup::wallet(&state, "gold");
    if gold != crate::ordinary3_pickup::wallet(&before.state()?, "gold") {
        result.push(packet(
            0,
            14,
            dof100_wire::GoldWallet14::new(gold as u32)
                .map_err(|_| invalid())?
                .encode()
                .to_vec(),
            false,
        ));
    }
    if exp > 0 {
        let bonus = state
            .get("gm_sp")
            .and_then(Value::as_i64)
            .and_then(|v| i32::try_from(v).ok())
            .map_or(0, i64::from);
        let spent = state
            .get("sp_spent")
            .and_then(Value::as_i64)
            .unwrap_or(0)
            .max(0);
        let sp = ((i64::from(
            natural_points_for_level(row.level)
                .map_err(|_| invalid())?
                .sp,
        ) + bonus)
            .clamp(0, 65535)
            - spent)
            .max(0) as u16;
        let body = dof100_wire::PreparedNativeExperience37::new(Some(
            dof100_wire::ObservedNativeExperience37 {
                level: row.level,
                stored_experience: row.effective_experience()?,
                available_sp: sp,
            },
        ))
        .map_err(|_| invalid())?
        .body()
        .to_vec();
        result.push(packet(0, 37, body, false));
    }
    if row.level > before.level {
        let contract = crate::premium_state::PremiumView::read(&snapshot.globals, &row.account_id)?
            .skill_contract(now);
        result.push(packet(
            0,
            19,
            crate::skills::skill19_body(row, crate::skills::NativeTpCatalog::pinned()?, contract)?,
            false,
        ));
    }
    let mut ack = vec![1];
    ack.extend((quest as u16).to_le_bytes());
    ack.push(0);
    ack.extend(exp.to_le_bytes());
    ack.extend([0; 3]);
    result.push(packet(1, 34, ack, false));
    result.extend(
        crate::quest_accept::snapshot_packets(snapshot, row, now)?
            .into_iter()
            .filter(|p| p.opcode != 345),
    );
    Ok(result)
}

pub fn failure_packets(result: &FinishResult) -> Result<Vec<EntryPacket>, StoreError> {
    let mut packets = vec![EntryPacket {
        class: 1,
        opcode: 34,
        body: vec![0, result.failure_code, 0],
        compressed: false,
    }];
    if result.missing_equipment > 0
        && matches!(result.quest, 3145 | 3146 | 3149 | 3150 | 3151 | 3169 | 3170)
    {
        crate::mailbox_commands::activity(
            &mut packets,
            &format!(
                "装备栏还差 {} 格。任务进度已保留，腾出空位后可再次交付。",
                result.missing_equipment
            ),
            true,
        )?;
    }
    Ok(packets)
}
