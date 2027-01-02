//! Native tutorial completion and C39 combat plans. Every caller commits the
//! returned character before publishing packets or replacing its room state.
use crate::{
    premium_reconcile::{ReconcileCatalog, grant_growth_experience},
    premium_state::PremiumView,
    repair_catalog::max_durability,
    room_loading::RoomRuntime,
    skills::{NativeTpCatalog, skill19_body},
    store::{CharacterRecord, NativeAccountSnapshot, StoreError},
    town_entry::EntryPacket,
    tutorial_bootstrap::NativeTutorialCatalog,
};
use base64::{Engine, engine::general_purpose::STANDARD};
use dof100_domain::native_adventure_progress::ADVENTURE_CAPSULE_CAP;
use dof100_domain::native_level_progression::{level_for_experience, natural_points_for_level};
use serde::Deserialize;
use serde_json::{Value, json};
use std::{collections::BTreeMap, sync::OnceLock};

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct CombatMonster {
    actor: u32,
    code: u32,
    level: u8,
    special: u8,
    friend: bool,
}
#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct CombatRoom {
    map: u32,
    monsters: Vec<CombatMonster>,
}
#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct CombatRoute {
    dungeon: u32,
    story_drops: bool,
    no_combat_exp: bool,
    blade_basis: i32,
}
#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct CombatCatalog {
    schema: u8,
    source_commit: String,
    routes: Vec<CombatRoute>,
    rooms: Vec<CombatRoom>,
    monster_experience: Vec<u32>,
    difficulty_rates: Vec<f64>,
    blade_bonus: Vec<f64>,
    blade_penalty: Vec<f64>,
    mod_coins: Option<Value>,
    templates: BTreeMap<String, String>,
}
impl CombatCatalog {
    fn pinned() -> Result<&'static Self, StoreError> {
        static DATA: OnceLock<Result<CombatCatalog, StoreError>> = OnceLock::new();
        DATA.get_or_init(|| {
            let data: Self = serde_json::from_slice(include_bytes!(
                "../resources/native-entry/tutorial-combat-catalog.json"
            ))
            .map_err(|_| invalid())?;
            if data.schema != 1
                || data.source_commit != "68d38fbd5e2a26e6cbef6a500325a27299ddac1f"
                || data.routes.len() != 18
                || data.rooms.len() != 85
                || data.monster_experience.len() != 301
                || data.difficulty_rates.len() != 5
                || data.blade_bonus.len() != 100
                || data.blade_penalty.len() != 124
                || data
                    .mod_coins
                    .as_ref()
                    .is_some_and(|coins| !coins.as_object().is_some_and(|coins| coins.is_empty()))
                || data
                    .routes
                    .iter()
                    .any(|route| route.story_drops || route.no_combat_exp)
            {
                return Err(invalid());
            }
            Ok(data)
        })
        .as_ref()
        .map_err(|error| *error)
    }
    fn template(&self, key: &str) -> Result<Vec<u8>, StoreError> {
        STANDARD
            .decode(self.templates.get(key).ok_or_else(invalid)?)
            .map_err(|_| invalid())
    }
}
pub fn combat_metadata() -> Result<Value, StoreError> {
    serde_json::from_slice(include_bytes!(
        "../resources/native-entry/tutorial-combat-catalog.json"
    ))
    .map_err(|_| invalid())
}

/// Original Random.Shared draw domains. A session owner supplies trusted RNG;
/// client packet bytes must never select these outcomes.
#[derive(Clone, Copy, Debug)]
pub struct CombatEntropy {
    pub weapon_roll: u8,
    pub armor_roll: u8,
    pub armor_part_roll: u8,
}
impl CombatEntropy {
    pub const WEAPON_ROOMS: u8 = 12;
    pub const ARMOR_ROOMS: u8 = 18;
    /// The finite legal outcomes are useful when comparing actual unseeded
    /// C# Random.Shared behavior without replaying captured response bytes.
    pub fn legal_outcomes() -> impl Iterator<Item = Self> {
        [false, true].into_iter().flat_map(|weapon| {
            (0..6).map(move |armor| Self {
                weapon_roll: u8::from(!weapon),
                armor_roll: u8::from(armor == 5),
                armor_part_roll: armor.min(4),
            })
        })
    }
}
pub struct TutorialCombatPlan {
    pub globals: Value,
    pub character: CharacterRecord,
    pub runtime: RoomRuntime,
    pub packets: Vec<EntryPacket>,
    /// Source ProjectMastery updates this cache when a standard N37 is sent.
    pub last_mastery_experience: Option<u64>,
}
pub fn character_mastery(globals: &Value, row: &CharacterRecord) -> Result<u64, StoreError> {
    if row.level < 100 {
        return Ok(0);
    }
    let state = row.state()?;
    let mut grow = state
        .get("grow_type")
        .map_or(Some(0), Value::as_u64)
        .and_then(|value| u8::try_from(value).ok())
        .ok_or_else(invalid)?;
    if matches!(row.job, 9 | 10) && grow & 15 == 1 {
        grow &= 0xf0;
    }
    let eligible = if matches!(row.job, 9 | 10) {
        (grow >> 4) & 7 >= 1
    } else {
        grow & 15 > 0 && ReconcileCatalog::pinned()?.has_branch(row.job, grow & 15)
    };
    if !eligible {
        return Ok(0);
    }
    globals
        .get("AdventureAccounts")
        .and_then(|accounts| accounts.get(&row.account_id))
        .and_then(|account| account.get("MasteryByCharacter"))
        .and_then(|totals| totals.get(row.id.to_string()))
        .map_or(Some(0), Value::as_u64)
        .ok_or_else(invalid)
}

/// DispatchTestSerializedAsync publishes this after the combat/level-up
/// packets and the level-100 mail hook, before adventure synchronization.
pub fn expert_level_packet(
    before: &CharacterRecord,
    after: &CharacterRecord,
) -> Result<Option<EntryPacket>, StoreError> {
    if before.id != after.id || before.account_id != after.account_id || after.level <= before.level
    {
        return Ok(None);
    }
    fn number(state: &Value, key: &str, default: i32) -> Result<i32, StoreError> {
        match state.get(key).filter(|value| !value.is_null()) {
            None => Ok(default),
            Some(value) => value
                .as_i64()
                .and_then(|v| i32::try_from(v).ok())
                .ok_or_else(invalid),
        }
    }
    let old = before.state()?;
    let old = old.get("expert_job").filter(|value| !value.is_null());
    let Some(old) = old else { return Ok(None) };
    if !old.is_object() {
        return Err(invalid());
    }
    if !(1..=4).contains(&number(old, "id", 0)?) {
        return Ok(None);
    }
    let next = after.state()?;
    let job = next.get("expert_job").filter(|value| !value.is_null());
    if job.is_some_and(|value| !value.is_object()) {
        return Err(invalid());
    }
    let level = |value: Option<&Value>| -> Result<Option<i32>, StoreError> {
        value
            .and_then(|v| v.get("level"))
            .filter(|v| !v.is_null())
            .map(|v| {
                v.as_i64()
                    .and_then(|v| i32::try_from(v).ok())
                    .ok_or_else(invalid)
            })
            .transpose()
    };
    if level(Some(old))? == level(job)? {
        return Ok(None);
    }
    let empty = json!({});
    let job = job.unwrap_or(&empty);
    let id = number(job, "id", 0)? as u8;
    let mut body = vec![number(job, "giveups", 0)? as u8, id];
    if matches!(id, 1 | 2 | 4) {
        let mut recipes = std::collections::BTreeSet::new();
        if let Some(values) = job.get("recipes").and_then(Value::as_array) {
            for value in values {
                recipes.insert(
                    value
                        .as_i64()
                        .and_then(|v| i32::try_from(v).ok())
                        .ok_or_else(invalid)?,
                );
            }
        }
        body.push(u8::try_from(recipes.len()).map_err(|_| invalid())?);
        for recipe in recipes {
            body.extend((recipe as u32).to_le_bytes());
        }
        if id == 1 {
            body.push(0);
        }
    }
    if matches!(id, 1 | 3) {
        body.extend((number(job, "machine_level", 1)? as u32).to_le_bytes());
        body.extend((number(job, "durability", 0)? as u32).to_le_bytes());
    }
    Ok(Some(packet(0, 205, body)))
}
pub(crate) fn credit_capped_experience(
    snapshot: &NativeAccountSnapshot,
    row: &CharacterRecord,
    amount: u64,
    now: i64,
) -> Result<Value, StoreError> {
    if row.level < 100 || amount == 0 || crate::campaign86::configured()?.is_some() {
        return Ok(snapshot.globals.clone());
    }
    let previous = snapshot
        .globals
        .get("AdventureAccounts")
        .and_then(|accounts| accounts.get(&row.account_id));
    let mut account = crate::adventure_account::normalized_account(previous, now)?;
    let unsigned = |field: &str| {
        account
            .get(field)
            .map_or(Some(0), Value::as_u64)
            .ok_or_else(invalid)
    };
    let extra = unsigned("Extra")?.saturating_add(amount);
    let capsule = unsigned("Capsule")?
        .saturating_add(amount)
        .min(ADVENTURE_CAPSULE_CAP);
    let state = row.state()?;
    let mut grow = state
        .get("grow_type")
        .map_or(Some(0), Value::as_u64)
        .and_then(|value| u8::try_from(value).ok())
        .ok_or_else(invalid)?;
    if matches!(row.job, 9 | 10) && grow & 15 == 1 {
        grow &= 0xf0;
    }
    let eligible = if matches!(row.job, 9 | 10) {
        (grow >> 4) & 7 >= 1
    } else {
        grow & 15 > 0 && ReconcileCatalog::pinned()?.has_branch(row.job, grow & 15)
    };
    if eligible {
        const MASTERY_LIMIT: u64 = 3_918_030_043_168; // Original AdventureMastery.Pvf threshold[305].
        let key = row.id.to_string();
        let total = account
            .get("MasteryByCharacter")
            .and_then(|totals| totals.get(&key))
            .map_or(Some(0), Value::as_u64)
            .ok_or_else(invalid)?;
        if total < MASTERY_LIMIT {
            if !account
                .get("MasteryByCharacter")
                .is_some_and(Value::is_object)
            {
                account["MasteryByCharacter"] = json!({});
            }
            account["MasteryByCharacter"][key] =
                json!(total.saturating_add(amount).min(MASTERY_LIMIT));
        }
    }
    account["Extra"] = json!(extra);
    account["Capsule"] = json!(capsule);
    account = crate::adventure_account::account_challenges(previous, &account, now)?;
    let mut globals = snapshot.globals.clone();
    if !globals
        .get("AdventureAccounts")
        .is_some_and(Value::is_object)
    {
        globals["AdventureAccounts"] = json!({});
    }
    globals["AdventureAccounts"][&row.account_id] = account;
    Ok(globals)
}
pub struct TutorialGoldPlan {
    pub globals: Value,
    pub character: CharacterRecord,
    pub runtime: RoomRuntime,
    pub packets: Vec<EntryPacket>,
}
fn gold(state: &Value) -> i32 {
    state
        .get("gold")
        .and_then(Value::as_i64)
        .and_then(|value| i32::try_from(value).ok())
        .unwrap_or(0)
        .max(0)
}
pub(crate) fn pickup_gold_body(key: u32, actor: u16, amount: u32) -> Vec<u8> {
    let mut body = key.to_le_bytes().to_vec();
    body.extend(actor.to_le_bytes());
    body.push(1);
    body.extend(amount.to_le_bytes());
    body.push(1);
    body.extend([0; 8]);
    for _ in 1..8 {
        body.push(0);
        body.extend([0; 4]);
    }
    body
}
/// C43 fallback for the two original 7115 fixed gold notifications. Ordinary
/// tutorial unknown keys take the same Fail22 path as the source dispatcher.
pub fn plan43(
    snapshot: &NativeAccountSnapshot,
    row: &CharacterRecord,
    runtime: &RoomRuntime,
    current_owner: bool,
    body: &[u8],
    now: i64,
) -> Result<TutorialGoldPlan, StoreError> {
    let mut result = TutorialGoldPlan {
        globals: snapshot.globals.clone(),
        character: row.clone(),
        runtime: runtime.clone(),
        packets: Vec::new(),
    };
    if !current_owner {
        result.packets.push(packet(1, 43, vec![0, 20, 0]));
        return Ok(result);
    }
    if snapshot.account.id != row.account_id {
        return Err(invalid());
    }
    if !runtime.ground_drops.is_empty() {
        return Err(invalid());
    }
    let key = body
        .get(..4)
        .map(|body| u32::from_le_bytes(body.try_into().expect("four bytes")))
        .unwrap_or(0);
    let amount = match key {
        415 if runtime.room == 2 && runtime.room_kills.contains(&412) => 18,
        421 if runtime.room == 3 && runtime.room_kills.contains(&416) => 17,
        _ => 0,
    };
    if runtime.phase != "Dungeon" || runtime.dungeon_id != 7115 || amount == 0 {
        result.packets.push(packet(1, 43, vec![0, 22, 0]));
        return Ok(result);
    }
    if !runtime.picked_drops.contains(&key) {
        let mut state = row.state()?;
        let receipt = format!("pickup:{}:{key}", runtime.dungeon_entered_at_ticks);
        if !state
            .get("dungeon_reward_receipts")
            .and_then(Value::as_object)
            .is_some_and(|receipts| receipts.contains_key(&receipt))
        {
            let Some(balance) = gold(&state).checked_add(amount) else {
                result.packets.push(packet(1, 43, vec![0, 20, 0]));
                return Ok(result);
            };
            state["gold"] = json!(balance);
            if !state
                .get("dungeon_reward_receipts")
                .is_some_and(Value::is_object)
            {
                state["dungeon_reward_receipts"] = json!({});
            }
            state["dungeon_reward_receipts"][receipt] = json!(true);
            result.character.state_json = state.to_string();
            let previous = snapshot
                .globals
                .get("AdventureAccounts")
                .and_then(|accounts| accounts.get(&row.account_id));
            let account = crate::adventure_account::normalized_account(previous, now)?;
            let credited =
                crate::challenges::ChallengeCatalog::pinned()?.gain_gold(&account, amount, now)?;
            let credited = crate::adventure_account::account_challenges(previous, &credited, now)?;
            if !result
                .globals
                .get("AdventureAccounts")
                .is_some_and(Value::is_object)
            {
                result.globals["AdventureAccounts"] = json!({});
            }
            result.globals["AdventureAccounts"][&row.account_id] = credited;
        }
        result.runtime.picked_drops.insert(key);
        result.runtime.op43_count = result.runtime.op43_count.wrapping_add(1);
    }
    result.packets.push(packet(1, 43, vec![1]));
    result
        .packets
        .push(packet(0, 39, pickup_gold_body(key, row.id, amount as u32)));
    let mut wallet = vec![0; 156];
    wallet[1] = 1;
    wallet[9..13].copy_from_slice(&(gold(&result.character.state()?) as u32).to_le_bytes());
    result.packets.push(packet(0, 14, wallet));
    Ok(result)
}

pub fn monster_experience(
    monster_level: u8,
    character_level: u8,
    difficulty: u8,
) -> Result<u32, StoreError> {
    if monster_level == 0 {
        return Ok(0);
    }
    let data = CombatCatalog::pinned()?;
    let base = *data
        .monster_experience
        .get(usize::from(monster_level))
        .ok_or_else(invalid)?;
    let rate = data.difficulty_rates[usize::from(if difficulty > 4 { 0 } else { difficulty })];
    let diff = i32::from(monster_level) - i32::from(character_level);
    let penalty = match diff {
        ..=-7 => 0.05,
        -6 => 0.2,
        -5 => 0.5,
        -4 => 0.75,
        -3..=0 => 1.0,
        1..=3 => 1.12,
        4..=5 => 1.0,
        6 => 0.75,
        7 => 0.7,
        8 => 0.6,
        9 => 0.5,
        _ => 0.05,
    };
    Ok(((f64::from(base).trunc() * rate).trunc() * penalty).trunc() as u32)
}
fn blade_experience(basis: i32, level: u8, difficulty: u8) -> Result<u32, StoreError> {
    if !(1..=300).contains(&basis) {
        return Ok(0);
    }
    let data = CombatCatalog::pinned()?;
    let bonus = if (1..=100).contains(&level) {
        data.blade_bonus[usize::from(level - 1)]
    } else {
        1.0
    };
    let penalty = data.blade_penalty[((basis - i32::from(level)).clamp(-20, 103) + 20) as usize];
    let multiplier = bonus * penalty;
    let first = (f64::from(data.monster_experience[basis as usize]) * multiplier).trunc();
    let experience = (first
        * data.difficulty_rates[usize::from(if difficulty > 4 { 0 } else { difficulty })])
    .trunc();
    Ok(if experience < 0.0 || experience > f64::from(u32::MAX) {
        0
    } else {
        experience as u32
    })
}
fn available_sp(row: &CharacterRecord) -> Result<u16, StoreError> {
    let state = row.state()?;
    let bonus = state
        .get("gm_sp")
        .and_then(Value::as_i64)
        .and_then(|v| i32::try_from(v).ok())
        .unwrap_or(0);
    let panel = (i64::from(
        natural_points_for_level(row.level)
            .map_err(|_| invalid())?
            .sp,
    ) + i64::from(bonus))
    .clamp(0, 65535);
    let spent = state
        .get("sp_spent")
        .and_then(Value::as_i64)
        .unwrap_or(0)
        .max(0);
    Ok(panel.saturating_sub(spent).max(0) as u16)
}
pub(crate) fn experience_packet(
    row: &CharacterRecord,
    globals: &Value,
) -> Result<EntryPacket, StoreError> {
    let mut body = CombatCatalog::pinned()?.template("Experience37")?;
    if body.len() < 17 {
        return Err(invalid());
    }
    body[0] = row.level;
    let experience = if row.level >= 100 {
        5_317_313_722
    } else {
        row.effective_experience()?
    };
    body[1..9].copy_from_slice(&experience.to_le_bytes());
    let sp = available_sp(row)?.to_le_bytes();
    body[13..15].copy_from_slice(&sp);
    body[15..17].copy_from_slice(&sp);
    if row.level >= 100 && body.len() == 91 && body[50] == 0 {
        let total = character_mastery(globals, row)?;
        if total > 0 {
            let level =
                dof100_domain::native_adventure_mastery_level_display::observe_mastery_level(Some(
                    total,
                ))
                .map_err(|_| invalid())?
                .displayed_level;
            body[59..63].copy_from_slice(&level.to_le_bytes());
            body[63..71].copy_from_slice(&total.to_le_bytes());
        }
    }
    Ok(packet(0, 37, body))
}
fn actor_slot(part: i32) -> i32 {
    match part {
        11 => 12,
        12 => 15,
        13 => 14,
        14 => 18,
        15 => 16,
        16 => 17,
        25 => 24,
        _ => part,
    }
}
fn durability(state: &Value, part: i32, maximum: u16) -> i32 {
    state
        .get("durability")
        .and_then(|map| map.get((65536 + part).to_string()))
        .and_then(Value::as_i64)
        .filter(|value| (0..=i64::from(i32::MAX)).contains(value))
        .unwrap_or(i64::from(maximum))
        .min(i64::from(maximum)) as i32
}
fn worn_update(state: &Value, part: i32, item: u32) -> Result<Vec<u8>, StoreError> {
    let mut row = dof100_wire::InventoryRow153 {
        slot: actor_slot(part).clamp(0, 65535) as u16,
        template: crate::starter86::client_template(i64::from(item)) as u32,
        quantity: 1,
        attributes: [0; 143],
    };
    if !crate::inventory::apply_seal(&mut row.attributes, state, 65536 + part) {
        crate::inventory::apply_seal(&mut row.attributes, state, part);
    }
    row.attributes[1..3]
        .copy_from_slice(&(durability(state, part, max_durability(item)?) as u16).to_le_bytes());
    let mut body = vec![3, 1, 0];
    body.extend(row.encode());
    Ok(body)
}
pub(crate) fn combat_wear(
    row: &CharacterRecord,
    entropy: CombatEntropy,
    now: i64,
) -> Result<(CharacterRecord, Vec<EntryPacket>), StoreError> {
    if entropy.weapon_roll >= CombatEntropy::WEAPON_ROOMS
        || entropy.armor_roll >= CombatEntropy::ARMOR_ROOMS
        || entropy.armor_part_roll >= 5
    {
        return Err(invalid());
    }
    let state = row.state()?;
    let weapon = entropy.weapon_roll == 0;
    let armor = if entropy.armor_roll == 0 {
        i32::from(entropy.armor_part_roll) + 12
    } else {
        -1
    };
    let mut changes = Vec::new();
    if let Some(equipment) = state.get("equipment").and_then(Value::as_array) {
        for entry in equipment {
            let Some(entry) = entry.as_array().filter(|entry| entry.len() >= 2) else {
                continue;
            };
            let Some(part) = entry[0].as_i64().and_then(|v| i32::try_from(v).ok()) else {
                continue;
            };
            let Some(item) = entry[1]
                .as_u64()
                .and_then(|v| u32::try_from(v).ok())
                .filter(|&item| item > 0 && item <= i32::MAX as u32)
            else {
                continue;
            };
            if if matches!(part, 11 | 25) {
                !weapon
            } else {
                part != armor || armor < 0
            } {
                continue;
            }
            let maximum = max_durability(item)?;
            if maximum == 0 {
                continue;
            }
            let current = durability(&state, part, maximum);
            if current > 0 {
                changes.push((part, item, current - 1));
            }
        }
    }
    if changes.is_empty()
        || state
            .get("durability")
            .is_some_and(|value| !value.is_null() && !value.is_object())
    {
        return Ok((row.clone(), Vec::new()));
    }
    let mut next = state.clone();
    if !next.get("durability").is_some_and(Value::is_object) {
        next["durability"] = json!({});
    }
    for &(part, _, value) in &changes {
        next["durability"][(65536 + part).to_string()] = json!(value);
    }
    let next = crate::skill_switch_projection::prune_missing_on_commit(row, &next, now)?;
    let mut after = row.clone();
    after.state_json = next.to_string();
    let packets = changes
        .into_iter()
        .map(|(part, item, _)| Ok(packet(0, 14, worn_update(&next, part, item)?)))
        .collect::<Result<Vec<_>, StoreError>>()?;
    Ok((after, packets))
}

/// First ordinary tutorial combat scope: current owner, original tutorial route,
/// default activity configuration and no devil service. Retained quests have
/// no matching objectives in these original tutorial placements.
/// The existing entry admission enforces the corresponding account boundary.
pub fn plan39(
    snapshot: &NativeAccountSnapshot,
    row: &CharacterRecord,
    runtime: &RoomRuntime,
    current_owner: bool,
    body: &[u8],
    now: i64,
    entropy: CombatEntropy,
) -> Result<TutorialCombatPlan, StoreError> {
    plan39_inner(
        TutorialCombatInvocation {
            snapshot,
            row,
            runtime,
            current_owner,
            body,
            now,
            entropy: Some(entropy),
        },
        None,
    )
}

/// Only this previously verified ordinary job-nine tutorial uses the
/// source's independent optional first-room wear and terminal save stages.
pub(crate) fn staged_job9_scope(
    row: &CharacterRecord,
    runtime: &RoomRuntime,
) -> Result<bool, StoreError> {
    if row.job != 9 || row.level >= 100 || runtime.phase != "Dungeon" {
        return Ok(false);
    }
    let route = NativeTutorialCatalog::pinned()?.route(row)?;
    Ok(!route.event_only && route.dungeon == runtime.dungeon_id && runtime.dungeon_id != 7115)
}

/// The new wear stage is limited to the natural source-proven starter kit.
/// An unfamiliar or timed equipment representation keeps its previous path.
/// This is only a restriction on staging, never an equipment grant.
pub(crate) fn natural_job9_wear_scope(row: &CharacterRecord) -> Result<bool, StoreError> {
    let state = row.state()?;
    // Source GetEquipment filters time-limited worn instances using the
    // canonical equipment_craft key. This natural starter path owns none of
    // those complex records; they retain their existing legacy behavior.
    if state
        .get("equipment_craft")
        .is_some_and(|value| !value.is_null() && !value.is_object())
    {
        return Ok(false);
    }
    let Some(equipment) = state.get("equipment").and_then(Value::as_array) else {
        return Ok(false);
    };
    if state
        .get("durability")
        .is_some_and(|value| !value.is_null() && !value.is_object())
    {
        return Ok(false);
    }
    let mut parts = std::collections::BTreeSet::new();
    for item in equipment {
        let Some(entry) = item.as_array() else {
            return Ok(false);
        };
        let Some(part) = entry.first().and_then(Value::as_i64) else {
            return Ok(false);
        };
        if part == 25 {
            return Ok(false);
        }
        if !(11..=16).contains(&part) {
            continue;
        }
        let Some(template) = entry
            .get(1)
            .and_then(Value::as_u64)
            .and_then(|value| u32::try_from(value).ok())
        else {
            return Ok(false);
        };
        let Ok(maximum) = max_durability(template) else {
            return Ok(false);
        };
        if entry.len() != 2 || !parts.insert(part) || !(20..=45).contains(&maximum) {
            return Ok(false);
        }
        let key = (65536 + part).to_string();
        if state
            .get("equipment_craft")
            .and_then(|values| values.get(&key))
            .is_some_and(|value| !value.is_null())
        {
            return Ok(false);
        }
        if state
            .get("durability")
            .and_then(|values| values.get(&key))
            .is_some_and(|value| {
                !value
                    .as_i64()
                    .is_some_and(|actual| (2..=i64::from(maximum)).contains(&actual))
            })
        {
            return Ok(false);
        }
    }
    Ok(parts == std::collections::BTreeSet::from([11, 12, 13, 14, 15, 16]))
}

pub(crate) struct DeferredTutorialCombat {
    pub wear_pending: bool,
    pub completion: Option<TutorialRoomCompletion>,
}

/// Production takes the source-matched trusted wear draw only once, after
/// the real experience prefix was committed and sent, and only for a
/// confirmed first enemy in the established normal tutorial route.
pub(crate) fn trusted_deferred_wear() -> Result<CombatEntropy, StoreError> {
    use crate::ordinary3_combat::{DrawKind, LootRandom, TrustedLootRandom};
    let mut random = TrustedLootRandom;
    let mut roll = |bound: u8| -> Result<u8, StoreError> {
        u8::try_from(random.draw(DrawKind::NextMax, 0, i64::from(bound))?).map_err(|_| invalid())
    };
    let weapon_roll = roll(CombatEntropy::WEAPON_ROOMS)?;
    let armor_roll = roll(CombatEntropy::ARMOR_ROOMS)?;
    let armor_part_roll = if armor_roll == 0 { roll(5)? } else { 0 };
    Ok(CombatEntropy {
        weapon_roll,
        armor_roll,
        armor_part_roll,
    })
}

pub(crate) fn plan39_staged(
    snapshot: &NativeAccountSnapshot,
    row: &CharacterRecord,
    runtime: &RoomRuntime,
    current_owner: bool,
    body: &[u8],
    now: i64,
    entropy: Option<CombatEntropy>,
) -> Result<(TutorialCombatPlan, Option<DeferredTutorialCombat>), StoreError> {
    let mut completion = None;
    let combat = plan39_inner(
        TutorialCombatInvocation {
            snapshot,
            row,
            runtime,
            current_owner,
            body,
            now,
            entropy,
        },
        Some(&mut completion),
    )?;
    Ok((combat, completion))
}

struct TutorialCombatInvocation<'a> {
    snapshot: &'a NativeAccountSnapshot,
    row: &'a CharacterRecord,
    runtime: &'a RoomRuntime,
    current_owner: bool,
    body: &'a [u8],
    now: i64,
    entropy: Option<CombatEntropy>,
}

fn plan39_inner(
    invocation: TutorialCombatInvocation<'_>,
    deferred: Option<&mut Option<DeferredTutorialCombat>>,
) -> Result<TutorialCombatPlan, StoreError> {
    let TutorialCombatInvocation {
        snapshot,
        row,
        runtime,
        current_owner,
        body,
        now,
        entropy,
    } = invocation;
    let mut result = TutorialCombatPlan {
        globals: snapshot.globals.clone(),
        character: row.clone(),
        runtime: runtime.clone(),
        packets: Vec::new(),
        last_mastery_experience: None,
    };
    if !current_owner {
        result.packets.push(packet(1, 39, vec![0, 20, 0]));
        return Ok(result);
    }
    if runtime.phase != "Dungeon" || body.len() < 4 {
        return Ok(result);
    }
    let actor = u32::from_le_bytes(body[..4].try_into().map_err(|_| invalid())?);
    if actor > u32::from(u16::MAX) {
        return Ok(result);
    }
    if runtime
        .killed_by_map
        .get(&runtime.map_id)
        .is_some_and(|dead| dead.contains(&actor))
    {
        let mut death = (actor as u16).to_le_bytes().to_vec();
        death.extend([0, 0, 0, 0, 255, 0, 0]);
        result.packets.push(packet(0, 38, death));
        return Ok(result);
    }
    let catalog = CombatCatalog::pinned()?;
    let route = catalog
        .routes
        .iter()
        .find(|route| route.dungeon == runtime.dungeon_id)
        .ok_or_else(invalid)?;
    if snapshot.account.id != row.account_id {
        return Err(invalid());
    }
    let room = catalog
        .rooms
        .iter()
        .find(|room| room.map == runtime.map_id)
        .ok_or_else(invalid)?;
    let monster = room.monsters.iter().find(|monster| monster.actor == actor);
    let sword_enemy = match runtime.room {
        0 => (402..=404).contains(&actor),
        1 => (405..=407).contains(&actor),
        2 => (408..=412).contains(&actor),
        3 => (416..=420).contains(&actor),
        _ => false,
    };
    if if runtime.dungeon_id == 7115 {
        !sword_enemy
    } else {
        monster.is_none()
    } {
        return Ok(result);
    }
    // The pinned 18 tutorial layouts have no source HuntTarget, collection
    // rule, or Siroco story-layout intersection. Retained accepted quests are
    // unchanged by these kills; the source oracle checks every placement and
    // difficulty through the original match methods before exercising C39.
    if snapshot
        .globals
        .get("DevilServices")
        .and_then(|owners| owners.get(&row.account_id))
        .is_some_and(|value| !value.is_null())
    {
        return Err(invalid());
    }
    result.runtime.kills = result.runtime.kills.wrapping_add(1);
    let mut amount = match monster {
        Some(monster) if monster.special == 1 || monster.code == 56718 || monster.friend => 0,
        Some(monster) => u64::from(monster_experience(
            monster.level,
            row.level,
            runtime.dungeon_difficulty,
        )?)
        .saturating_mul(2)
        .min(u64::from(u32::MAX)),
        None => 46,
    };
    if route.blade_basis > 0
        && monster
            .is_some_and(|monster| monster.special != 1 && monster.code != 56718 && !monster.friend)
    {
        amount = u64::from(blade_experience(
            route.blade_basis,
            row.level,
            runtime.dungeon_difficulty,
        )?);
    }
    let premium = PremiumView::read(&snapshot.globals, &row.account_id)?;
    if amount > 0
        && row.level < 100
        && monster.is_some_and(|monster| monster.code != 0)
        && premium.active(84, now)
    {
        amount = (amount + amount * 20 / 100).min(u64::from(u32::MAX));
    }
    let amount = crate::premium_reconcile::stage86_xp(row, amount)?;
    if row.level >= 100 {
        result.globals = credit_capped_experience(snapshot, row, amount, now)?;
    } else {
        let total = row.effective_experience()?.saturating_add(amount);
        let level = level_for_experience(total);
        result.character = grant_growth_experience(row, total, level)?;
    }
    let mut death = if runtime.dungeon_id == 7115 && matches!(actor, 412 | 416) {
        let mut body = catalog.template("Clear170")?;
        if body.len() != 170 {
            return Err(invalid());
        }
        let (echo, counter, gold) = if actor == 412 {
            (415u16, 1, 18)
        } else {
            (421u16, 2, 17)
        };
        body[0..2].copy_from_slice(&(actor as u16).to_le_bytes());
        body[4..6].copy_from_slice(&echo.to_le_bytes());
        body[8] = counter;
        body[14] = gold;
        body[163] = row.id as u8;
        body
    } else {
        let mut body = (actor as u16).to_le_bytes().to_vec();
        body.extend([0, 0, 0, 0, 255, 0, 0]);
        body
    };
    result
        .packets
        .push(packet(0, 38, std::mem::take(&mut death)));
    result
        .packets
        .push(experience_packet(&result.character, &result.globals)?);
    if result.character.level >= 100 {
        result.last_mastery_experience =
            Some(character_mastery(&result.globals, &result.character)?);
    }
    if result.character.level > row.level {
        result.packets.push(packet(
            0,
            19,
            skill19_body(
                &result.character,
                NativeTpCatalog::pinned()?,
                premium.skill_contract(now),
            )?,
        ));
    }
    result.runtime.room_kills.insert(actor);
    let dead = result
        .runtime
        .killed_by_map
        .entry(runtime.map_id)
        .or_default();
    dead.insert(actor);
    let first_wear = dead.len() == 1
        && runtime.dungeon_id != 7115
        && !runtime.player_dead
        && !runtime.settlement_started
        && !runtime.settlement_published;
    let staged =
        deferred.is_some() && staged_job9_scope(row, runtime)? && result.character.level < 100;
    let deferred_wear = staged && first_wear && natural_job9_wear_scope(&result.character)?;
    if first_wear && !deferred_wear {
        // Existing component and other tutorial paths retain their original
        // behavior and original supplied entropy.
        let entropy = match entropy {
            Some(entropy) => entropy,
            None => crate::room_session::combat_entropy()?,
        };
        let (after, packets) = combat_wear(&result.character, entropy, now)?;
        result.character = after;
        result.packets.extend(packets);
    }
    let completion = complete_native_room(&result.character, &result.runtime)?;
    let terminal_save = completion.completed && completion.character != result.character;
    if let Some(stage) = deferred.filter(|_| staged && (deferred_wear || terminal_save)) {
        // First physical row contains actual XP only. The actual killed set
        // is frozen from this real new actor, with no N14/N31 or post suffix.
        // The host draws optional wear only after this commit and prefix send.
        *stage = Some(DeferredTutorialCombat {
            wear_pending: deferred_wear,
            completion: terminal_save.then_some(completion),
        });
        return Ok(result);
    }
    result.character = completion.character;
    result.runtime = completion.runtime;
    result.packets.extend(completion.packets);
    if !result.runtime.op31_sent
        && runtime.dungeon_id == 7115
        && runtime.room == 3
        && (416..=420).all(|actor| {
            result
                .runtime
                .killed_by_map
                .get(&runtime.map_id)
                .is_some_and(|dead| dead.contains(&actor))
        })
    {
        result.runtime.op31_sent = true;
        result.packets.push(packet(0, 31, vec![0]));
    }
    Ok(result)
}

fn invalid() -> StoreError {
    StoreError::InvalidRecord
}
fn packet(class: u8, opcode: u16, body: Vec<u8>) -> EntryPacket {
    EntryPacket {
        class,
        opcode,
        body,
        compressed: false,
    }
}
pub struct TutorialRoomCompletion {
    pub character: CharacterRecord,
    pub runtime: RoomRuntime,
    pub packets: Vec<EntryPacket>,
    pub completed: bool,
}

/// Exact CompleteNativeTutorialRoomAsync predicate. This source hook itself
/// has no phase/owner check; C37 and C39 establish their own command boundary.
/// In particular, defeating every boss is sufficient while normal enemies
/// remain. Dungeon 7115 uses its separate final-room C39 notification.
fn completion_catalog() -> Result<&'static Value, StoreError> {
    static CATALOG: OnceLock<Result<Value, StoreError>> = OnceLock::new();
    CATALOG
        .get_or_init(NativeTutorialCatalog::metadata)
        .as_ref()
        .map_err(|error| *error)
}
pub fn complete_native_room(
    row: &CharacterRecord,
    runtime: &RoomRuntime,
) -> Result<TutorialRoomCompletion, StoreError> {
    let mut result = TutorialRoomCompletion {
        character: row.clone(),
        runtime: runtime.clone(),
        packets: Vec::new(),
        completed: false,
    };
    if runtime.dungeon_id == 7115 || runtime.op31_sent {
        return Ok(result);
    }
    let catalog = completion_catalog()?;
    let layouts = catalog["Layouts"].as_array().ok_or_else(invalid)?;
    if !layouts
        .iter()
        .any(|layout| layout["Id"].as_u64() == Some(u64::from(runtime.dungeon_id)))
    {
        return Ok(result);
    }
    let boss = layouts.iter().any(|layout| {
        layout["Rooms"].as_array().is_some_and(|rooms| {
            rooms.iter().any(|room| {
                room["Id"].as_u64() == Some(u64::from(runtime.map_id))
                    && room["X"] == layout["BossX"]
                    && room["Y"] == layout["BossY"]
            })
        })
    });
    if !boss {
        return Ok(result);
    }
    let Some(room) = catalog["Rooms"]
        .as_array()
        .ok_or_else(invalid)?
        .iter()
        .find(|room| room["Id"].as_u64() == Some(u64::from(runtime.map_id)))
    else {
        return Ok(result);
    };
    let enemies = room["Enemies"].as_array().ok_or_else(invalid)?;
    let all_enemies = enemies.iter().all(|actor| {
        actor
            .as_u64()
            .and_then(|actor| u32::try_from(actor).ok())
            .is_some_and(|actor| runtime.room_kills.contains(&actor))
    });
    let bosses = room["Monsters"]
        .as_array()
        .ok_or_else(invalid)?
        .iter()
        .filter_map(|monster| {
            let cells = monster.as_array().filter(|cells| cells.len() > 3)?;
            matches!(cells[3].as_i64(), Some(3 | 8))
                .then(|| {
                    cells[0]
                        .as_u64()
                        .and_then(|actor| u32::try_from(actor).ok())
                })
                .flatten()
        })
        .collect::<Vec<_>>();
    let all_bosses = !bosses.is_empty()
        && bosses
            .iter()
            .all(|actor| runtime.room_kills.contains(actor));
    if !all_enemies && !all_bosses {
        return Ok(result);
    }
    result.runtime.op31_sent = true;
    result.runtime.settlement_started = true;
    let mut state = row.state()?;
    if state.get("tutorial_finished").and_then(Value::as_bool) != Some(true) {
        state["tutorial_finished"] = json!(true);
        result.character.state_json = state.to_string();
    }
    result.packets.push(packet(0, 31, vec![0]));
    result.completed = true;
    Ok(result)
}

#[cfg(test)]
mod staged_terminal_tests {
    use super::*;

    #[test]
    fn invalid_owner_or_noncombat_never_creates_terminal_stage() {
        let row = CharacterRecord {
            id: 1,
            account_id: "synthetic".into(),
            slot: 0,
            name: "synthetic".into(),
            level: 1,
            job: 9,
            state_json: "{}".into(),
            favorite_slot: 0,
            other: BTreeMap::new(),
        };
        let snapshot = NativeAccountSnapshot {
            revision: 0,
            globals: json!({}),
            account: crate::store::AccountRecord {
                id: row.account_id.clone(),
                created: 0,
                password_hash: None,
                other: BTreeMap::new(),
            },
            characters: vec![row.clone()],
        };
        // No fabricated actors, active tutorial, eligibility, or completion.
        for (current_owner, phase) in [(false, "Dungeon"), (true, "Town"), (true, "Dungeon")] {
            let runtime = RoomRuntime {
                phase: phase.to_owned(),
                ..RoomRuntime::default()
            };
            let (plan, stage) = plan39_staged(
                &snapshot,
                &row,
                &runtime,
                current_owner,
                &[],
                0,
                Some(CombatEntropy::legal_outcomes().next().unwrap()),
            )
            .unwrap();
            assert!(stage.is_none());
            assert_eq!(plan.character, row);
            assert_eq!(plan.runtime, runtime);
            assert_eq!(plan.globals, snapshot.globals);
        }
    }
}
