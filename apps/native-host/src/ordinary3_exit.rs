//! Ordinary dungeon 3 C42: retreat rest, title-return action, and town restoration.
use crate::{
    entry_actor::ActorContext,
    room_loading::RoomRuntime,
    store::{CharacterRecord, NativeAccountSnapshot, StoreError},
    town_entry::EntryPacket,
    town_exit::{TownExitContext, TownExitRuntime},
};
use dof100_domain::native_level_progression::natural_points_for_level;
use serde_json::{Value, json};
fn invalid() -> StoreError {
    StoreError::InvalidRecord
}
pub struct Ordinary3ExitContext<'a, 'b> {
    pub selected: bool,
    pub current_owner: bool,
    pub now: i64,
    pub now_millis: i64,
    pub runtime: &'a RoomRuntime,
    pub actor: &'a ActorContext<'b>,
    /// Outcomes of the two original independent CommitCharacterState calls.
    pub rest_store_ok: bool,
    pub title_store_ok: bool,
    /// Pending settlement/card ownership belongs to its own original subsystem.
    pub pending_clear: bool,
    pub unclaimed_free_card: bool,
}
pub struct Ordinary3ExitPlan {
    pub character: CharacterRecord,
    pub runtime: RoomRuntime,
    pub packets: Vec<EntryPacket>,
    pub rest_candidate: Option<CharacterRecord>,
    pub title_candidate: Option<CharacterRecord>,
    pub town_rest_reset: Option<u16>,
}
fn committed(
    snapshot: &NativeAccountSnapshot,
    before: &CharacterRecord,
    mut state: Value,
    now: i64,
    source_selected: bool,
) -> Result<CharacterRecord, StoreError> {
    let mut next = before.clone();
    next.state_json = state.to_string();
    let projected = if source_selected {
        next.clone()
    } else {
        crate::inventory::runtime_row(snapshot, &next, now)?
    };
    let counts = &snapshot.globals["AccountFixedMaterials"][before.account_id.as_str()]["Counts"];
    let before_runtime = if !source_selected
        && counts
            .as_array()
            .is_some_and(|rows| rows.iter().any(|n| n.as_i64().is_some_and(|n| n > 0)))
    {
        crate::inventory::runtime_row(snapshot, before, now)?
    } else {
        before.clone()
    };
    let pruned = crate::skill_switch_projection::prune_missing_on_commit(
        &before_runtime,
        &projected.state()?,
        now,
    )?;
    if let Some(value) = pruned.get("skill_switch_cn") {
        state["skill_switch_cn"] = value.clone();
    } else {
        state
            .as_object_mut()
            .ok_or_else(invalid)?
            .remove("skill_switch_cn");
    }
    next.state_json = state.to_string();
    Ok(next)
}
fn rest_seconds(row: &CharacterRecord, state: &Value) -> i32 {
    if !row.state_json.contains("\"town_rest_seconds\"") {
        return 0;
    }
    state
        .get("town_rest_seconds")
        .and_then(Value::as_i64)
        .and_then(|n| i32::try_from(n).ok())
        .unwrap_or(0)
        .clamp(0, 600)
}
pub(crate) fn title_return(row: &CharacterRecord) -> Result<Option<Value>, StoreError> {
    if row.level < 70 {
        return Ok(None);
    }
    let mut state = row.state()?;
    let natural = i64::from(
        natural_points_for_level(row.level.min(100))
            .map_err(|_| invalid())?
            .sp,
    );
    let bonus = if row.state_json.contains("\"gm_sp\"") {
        state
            .get("gm_sp")
            .and_then(Value::as_i64)
            .and_then(|n| i32::try_from(n).ok())
            .unwrap_or(0)
    } else {
        0
    };
    let panel = (natural + i64::from(bonus)).clamp(0, 65535);
    let spent = state
        .get("sp_spent")
        .and_then(Value::as_i64)
        .unwrap_or(0)
        .max(0);
    if natural <= 0
        || spent != panel
        || crate::quests::ids(&state, "completed_quests")?.contains(&6539)
    {
        return Ok(None);
    }
    let total = state
        .get("title_actions")
        .and_then(Value::as_object)
        .and_then(|a| a.get("6539"))
        .and_then(Value::as_i64)
        .and_then(|n| i32::try_from(n).ok())
        .unwrap_or(0)
        .max(0);
    if total >= 1 {
        return Ok(None);
    }
    if state.get("title_actions").is_none_or(Value::is_null) {
        state["title_actions"] = json!({});
    }
    let Some(actions) = state
        .get_mut("title_actions")
        .and_then(Value::as_object_mut)
    else {
        return Ok(None);
    };
    actions.insert("6539".into(), json!(1));
    Ok(Some(state))
}
pub fn plan(
    snapshot: &NativeAccountSnapshot,
    row: &CharacterRecord,
    body: &[u8],
    context: &Ordinary3ExitContext<'_, '_>,
) -> Result<Ordinary3ExitPlan, StoreError> {
    plan_stage(snapshot, row, body, context, false, false)
}
/// Continue the original C42 after ClaimFreeCardOnExitAsync has run and its
/// actual partial outcomes have been adopted. A failed card save leaves the
/// card unclaimed; the original dispatcher still restores the town afterwards.
pub fn plan_after_card_attempt(
    snapshot: &NativeAccountSnapshot,
    row: &CharacterRecord,
    body: &[u8],
    context: &Ordinary3ExitContext<'_, '_>,
) -> Result<Ordinary3ExitPlan, StoreError> {
    plan_stage(snapshot, row, body, context, true, false)
}
/// A stale Selected still reaches the town scene after C72 ACK, while each
/// attempted character save fails its original raw-StateJson CAS. Its read
/// packets retain that old Selected inventory rather than a fresh pool view.
pub fn plan_stale_selected_after_card_attempt(
    snapshot: &NativeAccountSnapshot,
    row: &CharacterRecord,
    body: &[u8],
    context: &Ordinary3ExitContext<'_, '_>,
) -> Result<Ordinary3ExitPlan, StoreError> {
    if context.rest_store_ok || context.title_store_ok {
        return Err(invalid());
    }
    plan_stage(snapshot, row, body, context, true, true)
}
fn plan_stage(
    snapshot: &NativeAccountSnapshot,
    row: &CharacterRecord,
    body: &[u8],
    context: &Ordinary3ExitContext<'_, '_>,
    card_stage_complete: bool,
    source_selected: bool,
) -> Result<Ordinary3ExitPlan, StoreError> {
    let mut runtime = context.runtime.clone();
    // DispatchAsync consumes room-load timing even when C42 is denied.
    runtime.room_load = false;
    let mut character = row.clone();
    let mut result = Ordinary3ExitPlan {
        character: row.clone(),
        runtime: runtime.clone(),
        packets: vec![],
        rest_candidate: None,
        title_candidate: None,
        town_rest_reset: None,
    };
    if !context.selected
        || !context.current_owner
        || !matches!(runtime.phase.as_str(), "Town" | "DungeonSelect" | "Dungeon")
    {
        result.packets.push(EntryPacket {
            class: 1,
            opcode: 42,
            body: vec![0, 20, 0],
            compressed: false,
        });
        return Ok(result);
    }
    if (!runtime.campaign86 && !crate::ordinary_catalog::native_ordinary(runtime.dungeon_id))
        || context.pending_clear
        || context.unclaimed_free_card && !card_stage_complete
    {
        return Err(invalid());
    }
    let was_dungeon = runtime.phase == "Dungeon";
    let retreat = was_dungeon
        && runtime.dungeon_entered_at_ticks != 0
        && !runtime.settlement_started
        && !runtime.settlement_published
        && !runtime.op31_sent;
    let mut state = character.state()?;
    let protected = state
        .get("pc_rest_guard_until")
        .and_then(Value::as_i64)
        .is_some_and(|until| until > context.now_millis);
    if retreat && !protected {
        if rest_seconds(&character, &state) == 600 {
            result.town_rest_reset = Some(600);
        } else {
            state["town_rest_seconds"] = json!(600);
            let candidate = committed(snapshot, &character, state, context.now, source_selected)?;
            result.rest_candidate = Some(candidate.clone());
            if context.rest_store_ok {
                character = candidate;
                runtime.accepted_quests = crate::quests::accepted_ids(&character.state()?)?;
                result.town_rest_reset = Some(600);
            }
        }
    }
    if was_dungeon && let Some(state) = title_return(&character)? {
        let candidate = committed(snapshot, &character, state, context.now, source_selected)?;
        result.title_candidate = Some(candidate.clone());
        if context.title_store_ok {
            character = candidate;
            runtime.accepted_quests = crate::quests::accepted_ids(&character.state()?)?;
        }
    }
    // Reuse the exact town packet publishers with the same pre-dungeon return
    // location; preserve the original ordinary dungeon identity in the session.
    let mut location: TownExitRuntime =
        serde_json::from_value(serde_json::to_value(&runtime).map_err(|_| invalid())?)
            .map_err(|_| invalid())?;
    location.dungeon_id = 0;
    let publisher = if source_selected {
        crate::town_exit::plan_source_selected
    } else {
        crate::town_exit::plan
    };
    let restored = publisher(
        snapshot,
        &character,
        body,
        &TownExitContext {
            selected: true,
            current_owner: true,
            now: context.now,
            runtime: &location,
            actor: context.actor,
        },
    )?;
    let overlay = serde_json::to_value(&restored.runtime).map_err(|_| invalid())?;
    let mut full = serde_json::to_value(&runtime).map_err(|_| invalid())?;
    for (key, value) in overlay.as_object().ok_or_else(invalid)? {
        if key != "DungeonId" {
            full[key] = value.clone();
        }
    }
    result.runtime = serde_json::from_value(full).map_err(|_| invalid())?;
    result.character = restored.character;
    result.packets = restored.packets;
    // As in LocalRevivalModule, clear the native ghost overlay after N23/N24.
    // Keep the existing retreat stamina and rest policy; no coin is spent.
    if retreat
        && runtime.player_dead
        && crate::campaign86::k_profile()
        && crate::ordinary_catalog::native_ordinary(runtime.dungeon_id)
        && let Some(i) = result
            .packets
            .iter()
            .position(|p| p.class == 0 && p.opcode == 24)
    {
        result
            .packets
            .insert(i + 1, crate::tutorial_life::life(row, false));
    }
    // DispatchTestSerializedAsync calls UpdateTownRestAsync after the ACK.
    // A successful retreat reset starts at 600 seconds / native stamina 50.
    if result.town_rest_reset.is_some() {
        result.packets.push(EntryPacket {
            class: 0,
            opcode: 4,
            body: vec![50],
            compressed: false,
        });
    }
    Ok(result)
}
