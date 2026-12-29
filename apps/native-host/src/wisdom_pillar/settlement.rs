//! Original Wisdom fragment receipt and ordinary clear bookkeeping. C42 is
//! intentionally absent: a direct return does not run any of these plans.
use super::{DUNGEON, cleared_enemy_count, enemy_count, invalid};
use crate::{
    adventure_account::{account_challenges, normalized_account},
    ordinary3_combat::{DrawKind, LootRandom},
    room_loading::RoomRuntime,
    store::{CharacterRecord, NativeAccountSnapshot, StoreError},
    town_entry::EntryPacket,
};
use serde_json::{Value, json};
use std::sync::OnceLock;
pub fn metadata() -> Result<&'static Value, StoreError> {
    static DATA: OnceLock<Result<Value, StoreError>> = OnceLock::new();
    DATA.get_or_init(|| {
        let data: Value = serde_json::from_slice(include_bytes!(
            "../../resources/native-entry/wisdom-settlement-catalog.json"
        ))
        .map_err(|_| invalid())?;
        if data["Schema"] != 1
            || data["SourceCommit"] != "fd72e69992bcdf9cf46257469944832420df8a28"
            || data["Dungeon"] != DUNGEON
            || data["Pieces"]
                .as_array()
                .is_none_or(|rows| rows.len() != 198)
            || data["PieceCounts"] != json!([1, 2])
            || data["ClearExp"] != json!([0, 0])
            || data["NoResultCard"] != true
            || data["NoPaidCard"] != true
            || data["Clears"].as_array().is_none_or(|rows| rows.len() != 1)
            || data["Clears"][0]["Definition"]["Quest"] != 9000
            || data["Clears"][0]["Definition"]["Count"] != 1
            || data["Clears"][0]["Parent"] != 0
            || data["Clears"][0]["Definition"]["OncePerDay"] != false
            || data["Clears"][0]["Definition"]["Raid"] != 0
        {
            return Err(invalid());
        }
        Ok(data)
    })
    .as_ref()
    .map_err(|e| *e)
}
pub fn can_settle(runtime: &RoomRuntime, current_owner: bool) -> Result<bool, StoreError> {
    let Some(run) = runtime.wisdom.as_ref() else {
        return Ok(false);
    };
    if !current_owner
        || runtime.dungeon_id != DUNGEON
        || runtime.phase != "Dungeon"
        || !runtime.settlement_started
        || runtime.settlement_published
        || !run.loot_granted
        || runtime.map_id != run.boss_map
        || super::reward_actor(runtime.map_id)? == 0
    {
        return Ok(false);
    }
    let count = enemy_count(runtime.map_id)?;
    let Some(dead) = runtime.killed_by_map.get(&runtime.map_id) else {
        return Ok(false);
    };
    Ok(count > 0 && cleared_enemy_count(runtime.map_id, dead)? >= count)
}
pub struct PiecePlan {
    pub character: CharacterRecord,
    pub globals: Value,
    pub piece: Option<u32>,
}
pub fn piece_packet(globals: &Value, owner: &str) -> Result<EntryPacket, StoreError> {
    Ok(EntryPacket {
        class: 0,
        opcode: 1140,
        body: crate::epic_catalog::view(globals, owner)?,
        compressed: false,
    })
}
/// A replay checks its existing marker before touching the account or drawing
/// another piece. The marker and positive balance belong to one source save.
pub fn piece_plan(
    snapshot: &NativeAccountSnapshot,
    row: &CharacterRecord,
    runtime: &RoomRuntime,
    current_owner: bool,
    now: i64,
    random: &mut impl LootRandom,
) -> Result<Option<PiecePlan>, StoreError> {
    if !can_settle(runtime, current_owner)?
        || runtime.dungeon_entered_at_ticks == 0
        || runtime.dungeon_difficulty > 1
    {
        return Ok(None);
    }
    let mut state = row.state()?;
    let root = state.as_object_mut().ok_or_else(invalid)?;
    if root
        .get("dungeon_reward_receipts")
        .is_none_or(Value::is_null)
    {
        root.insert("dungeon_reward_receipts".to_owned(), json!({}));
    }
    let receipts = root
        .get_mut("dungeon_reward_receipts")
        .and_then(Value::as_object_mut)
        .ok_or_else(invalid)?;
    let key = format!("wisdom-piece:{}", runtime.dungeon_entered_at_ticks);
    if receipts.contains_key(&key) {
        return Ok(Some(PiecePlan {
            character: row.clone(),
            globals: snapshot.globals.clone(),
            piece: None,
        }));
    }
    let prior = snapshot
        .globals
        .get("AdventureAccounts")
        .and_then(|a| a.get(&row.account_id));
    let mut account = normalized_account(prior, now)?;
    let pieces = metadata()?["Pieces"].as_array().ok_or_else(invalid)?;
    let draw = random.draw(DrawKind::NextMax, 0, pieces.len() as i64)?;
    let Some(piece) = usize::try_from(draw)
        .ok()
        .and_then(|i| pieces.get(i))
        .and_then(Value::as_u64)
        .and_then(|v| u32::try_from(v).ok())
        .filter(|v| *v > 0)
    else {
        return Err(invalid());
    };
    if account.get("EpicPieces").is_none_or(Value::is_null) {
        account["EpicPieces"] = json!({});
    }
    let balances = account["EpicPieces"].as_object_mut().ok_or_else(invalid)?;
    let old = balances
        .get(&piece.to_string())
        .map_or(Some(0), Value::as_i64)
        .ok_or_else(invalid)?;
    let count = i64::from(runtime.dungeon_difficulty) + 1;
    if old < 0 || old > i64::MAX - count {
        return Ok(None);
    }
    balances.insert(piece.to_string(), json!(old + count));
    receipts.insert(key, Value::Bool(true));
    let mut globals = snapshot.globals.clone();
    globals["AdventureAccounts"][&row.account_id] = account_challenges(prior, &account, now)?;
    let mut character = crate::ordinary3_pickup::commit_candidate(snapshot, row, state, now)?;
    character.state_json = crate::source_state_json::state(&character.state()?)?;
    Ok(Some(PiecePlan {
        character,
        globals,
        piece: Some(piece),
    }))
}
pub fn record_adventure(
    snapshot: &NativeAccountSnapshot,
    row: &CharacterRecord,
    runtime: &RoomRuntime,
    now: i64,
) -> Result<Value, StoreError> {
    if runtime.dungeon_id != DUNGEON
        || !runtime.settlement_started
        || !runtime.settlement_published
        || row.account_id != snapshot.account.id
    {
        return Err(invalid());
    }
    let prior = snapshot
        .globals
        .get("AdventureAccounts")
        .and_then(|a| a.get(&row.account_id));
    let account = normalized_account(prior, now)?;
    let next = crate::challenges::ChallengeCatalog::pinned()?.wisdom_clear(
        &account,
        runtime.dungeon_difficulty,
        row.level,
        now,
    )?;
    let mut globals = snapshot.globals.clone();
    if next != account {
        globals["AdventureAccounts"][&row.account_id] = account_challenges(prior, &next, now)?;
    }
    Ok(globals)
}
/// The actual fixed matcher has one applicable definition: independent quest
/// 9000. Qualification and raw completion are still checked for this role.
pub fn quest_progress_candidate(
    snapshot: &NativeAccountSnapshot,
    row: &CharacterRecord,
    now: i64,
) -> Result<Option<CharacterRecord>, StoreError> {
    let Some(state) = quest_progress_state(row)? else {
        return Ok(None);
    };
    let mut candidate = crate::ordinary3_pickup::commit_candidate(snapshot, row, state, now)?;
    candidate.state_json = crate::source_state_json::state(&candidate.state()?)?;
    Ok(Some(candidate))
}
fn quest_progress_state(row: &CharacterRecord) -> Result<Option<Value>, StoreError> {
    metadata()?;
    let mut state = row.state()?;
    let active = crate::quests::accepted_ids(&state)?;
    let done = crate::quests::ids(&state, "completed_quests")?
        .into_iter()
        .collect::<std::collections::BTreeSet<_>>();
    if !active.contains(&9000)
        || done.contains(&9000)
        || !crate::quests::NativeQuestCatalog::pinned()?
            .character_eligible_state(row, &state, 9000, &active, &done)?
    {
        return Ok(None);
    }
    let old = match state.get("quest_clear_counts") {
        None | Some(Value::Null) => 0,
        Some(Value::Object(values)) => values
            .get("9000")
            .filter(|v| !v.is_null())
            .map_or(Some(0), Value::as_i64)
            .and_then(|v| i32::try_from(v).ok())
            .ok_or_else(invalid)?,
        _ => return Err(invalid()),
    };
    if old.clamp(0, 1) == 1 {
        return Ok(None);
    }
    if state.get("quest_clear_counts").is_none_or(Value::is_null) {
        state["quest_clear_counts"] = json!({});
    }
    state["quest_clear_counts"]["9000"] = json!(1);
    Ok(Some(state))
}
/// Source plans quests first, then grows the same entry pet in that state,
/// and makes exactly one CommitCharacterState for both effects.
pub fn settlement_progress_candidate(
    snapshot: &NativeAccountSnapshot,
    row: &CharacterRecord,
    runtime: &RoomRuntime,
    now: i64,
) -> Result<Option<CharacterRecord>, StoreError> {
    let quest = quest_progress_state(row)?;
    let state = quest.clone().unwrap_or(row.state()?);
    let pet = super::pet_progress::grow(
        row,
        &state,
        runtime.entry_pet_serial,
        runtime.pet_fatigue_paid,
    )?;
    if quest.is_none() && pet.is_none() {
        return Ok(None);
    }
    let mut candidate =
        crate::ordinary3_pickup::commit_candidate(snapshot, row, pet.unwrap_or(state), now)?;
    candidate.state_json = crate::source_state_json::state(&candidate.state()?)?;
    Ok(Some(candidate))
}
