//! The original network pre-command daily hook, before even C4 indexing.
//! Its old Selected, timer/HUD runtime and each successful send are distinct
//! from the role which an ensuing selection command might request.
use crate::{
    room_loading::RoomRuntime,
    selection_switch::{self, SelectionStage},
    store::{CharacterRecord, NativeAccountSnapshot, NativeMysqlStore, StoreError},
    town_entry::EntryPacket,
};

#[derive(Clone)]
pub struct DailySessionState {
    pub snapshot: NativeAccountSnapshot,
    pub selected: Option<CharacterRecord>,
    pub runtime: RoomRuntime,
}
pub struct DailyContext<'a> {
    pub account: &'a str,
    pub now: i64,
    pub room_type: u8,
    pub has_reward_grade: bool,
    pub epic: bool,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DailyStage {
    Guard,
    Save,
    Fatigue,
    RemovePcBuff,
    PcBuff,
    Grade,
    Rental,
    Bag,
    Completed,
    Available,
}
pub struct DailyPublication {
    pub stage: DailyStage,
    pub state: DailySessionState,
    pub packets: Vec<EntryPacket>,
    pub wrote: bool,
}
pub struct DailySessionResult {
    pub state: DailySessionState,
    pub attempted: bool,
    pub wrote: bool,
    pub close_transport: bool,
    pub failure: Option<(DailyStage, StoreError)>,
    pub caught: Option<StoreError>,
}
fn packet(opcode: u16, body: Vec<u8>, compressed: bool) -> EntryPacket {
    EntryPacket {
        class: 0,
        opcode,
        body,
        compressed,
    }
}
fn publish<P>(
    result: &DailySessionResult,
    stage: DailyStage,
    packets: Vec<EntryPacket>,
    wrote: bool,
    publisher: &mut P,
) -> Result<(), (DailyStage, StoreError)>
where
    P: FnMut(DailyPublication) -> Result<(), StoreError>,
{
    publisher(DailyPublication {
        stage,
        state: result.state.clone(),
        packets,
        wrote,
    })
    .map_err(|error| (stage, error))
}
fn invalid() -> (DailyStage, StoreError) {
    (DailyStage::Guard, StoreError::InvalidRecord)
}

/// FatiguePacketFor uses only the two tolerant original fatigue getters. It
/// does not require the creation timestamp or any selection ACK metadata.
pub fn fatigue_body(row: &CharacterRecord, now: i64) -> [u8; 10] {
    let state = row.state().ok();
    let number = |state: &serde_json::Value, key: &str| {
        state
            .get(key)
            .and_then(serde_json::Value::as_i64)
            .and_then(|value| i32::try_from(value).ok())
    };
    let limit = state
        .as_ref()
        .and_then(|state| number(state, "fatigue_limit"))
        .unwrap_or(156);
    let normalized = state
        .as_ref()
        .and_then(|state| crate::daily_fatigue::normalize_fatigue(state, now).ok());
    let remaining = normalized
        .as_ref()
        .and_then(|state| number(state, "fatigue"))
        .map(|remaining| remaining.clamp(0, limit.max(0)))
        .unwrap_or(156);
    let mut body = [0; 10];
    body[..2].copy_from_slice(&(limit.wrapping_sub(remaining) as u16).to_le_bytes());
    body[2..4].copy_from_slice(&(limit as u16).to_le_bytes());
    body
}

/// This edition's broader rental refresh has not entered this component's
/// admission. Reject before the daily save instead of omitting its worn N13.
pub fn validate(row: &CharacterRecord, runtime: &RoomRuntime, now: i64) -> Result<(), StoreError> {
    let before = row.state()?;
    let changed = crate::daily_fatigue::normalize_fatigue(&before, now)? != before;
    if changed
        && runtime.phase == "Town"
        && row.state_json.contains("\"GrowthUntil\"")
        && before
            .get("equipment_craft")
            .and_then(serde_json::Value::as_object)
            .is_some_and(|craft| {
                craft.values().any(|item| {
                    item.get("GrowthUntil")
                        .and_then(serde_json::Value::as_i64)
                        .is_some_and(|until| until > 0 && until <= now)
                })
            })
    {
        return Err(StoreError::InvalidRecord);
    }
    Ok(())
}
pub fn execute<P>(
    store: &NativeMysqlStore,
    state: DailySessionState,
    context: &DailyContext<'_>,
    mut publisher: P,
) -> DailySessionResult
where
    P: FnMut(DailyPublication) -> Result<(), StoreError>,
{
    let mut result = DailySessionResult {
        state,
        attempted: false,
        wrote: false,
        close_transport: false,
        failure: None,
        caught: None,
    };
    if let Err(fault) = run(store, &mut result, context, &mut publisher) {
        result.close_transport = true;
        result.failure = Some(fault);
    }
    result
}
fn run<P>(
    store: &NativeMysqlStore,
    result: &mut DailySessionResult,
    context: &DailyContext<'_>,
    publisher: &mut P,
) -> Result<(), (DailyStage, StoreError)>
where
    P: FnMut(DailyPublication) -> Result<(), StoreError>,
{
    let Some(before) = result
        .state
        .selected
        .clone()
        .filter(|row| row.account_id == context.account)
    else {
        return Ok(());
    };
    let original = before.state().map_err(|e| (DailyStage::Guard, e))?;
    if crate::daily_fatigue::normalize_fatigue(&original, context.now)
        .map_err(|e| (DailyStage::Guard, e))?
        == original
    {
        return Ok(());
    }
    validate(&before, &result.state.runtime, context.now).map_err(|e| (DailyStage::Guard, e))?;
    if result.state.snapshot.account.id != context.account {
        return Err(invalid());
    }
    let physical = selection_switch::source_selected_physical(&result.state.snapshot, &before)
        .map_err(|e| (DailyStage::Guard, e))?;
    let mut plan = selection_switch::plan_stage(
        &result.state.snapshot,
        &physical,
        SelectionStage::DailyFatigue,
        context.now,
    )
    .map_err(|e| (DailyStage::Save, e))?;
    result.attempted = plan.attempted;
    if !plan.attempted {
        return Ok(());
    }
    let cached = result.state.snapshot.characters.iter().find(|row| {
        row.id == physical.id
            && row.account_id == physical.account_id
            && row.state_json == physical.state_json
    });
    let Some(cached) = cached else {
        result.caught = Some(StoreError::RevisionConflict);
        return Ok(());
    };
    if cached.slot != plan.next.slot {
        return Err((DailyStage::Guard, StoreError::InvalidRecord));
    }
    // CommitCharacterState compares only id/account/raw StateJson. Preserve
    // old Selected's header in the candidate, but give the durable primitive
    // its actual full physical before-row instead of inventing a stale CAS.
    plan.before = cached.clone();
    let saved = match store.save_selection_stage(&result.state.snapshot, &plan) {
        Ok(saved) => saved,
        Err(error @ (StoreError::Unavailable | StoreError::RevisionConflict)) => {
            result.caught = Some(error);
            return Ok(());
        }
        Err(error) => return Err((DailyStage::Save, error)),
    };
    result.wrote = saved.attempted;
    result.state.snapshot = saved.snapshot;
    result.state.selected = Some(
        selection_switch::source_selected_runtime(&result.state.snapshot, &saved.character)
            .map_err(|e| (DailyStage::Save, e))?,
    );
    // RefreshDailyFatigue assigns Selected/Roster, not s.AcceptedQuests.
    publish(
        result,
        DailyStage::Save,
        Vec::new(),
        result.wrote,
        publisher,
    )?;
    let updated = result.state.selected.as_ref().ok_or_else(invalid)?.clone();
    if updated.state_json == before.state_json {
        return Ok(());
    }
    let fatigue = fatigue_body(&updated, context.now);
    publish(
        result,
        DailyStage::Fatigue,
        vec![packet(36, fatigue.to_vec(), false)],
        false,
        publisher,
    )?;
    if result.state.runtime.pc_room_buff != 0
        && matches!(result.state.runtime.phase.as_str(), "Town" | "Dungeon")
    {
        let buff = match context.room_type {
            128 => 1249,
            129 => 1250,
            _ => 0,
        };
        if result.state.runtime.pc_room_buff != buff {
            let mut body = vec![1];
            body.extend(result.state.runtime.pc_room_buff.to_le_bytes());
            publish(
                result,
                DailyStage::RemovePcBuff,
                vec![packet(474, body, false)],
                false,
                publisher,
            )?;
            result.state.runtime.pc_room_buff = 0;
        }
        if buff != 0 {
            let body = crate::entry_static::pc_room_buff_body(buff, context.now)
                .map_err(|e| (DailyStage::PcBuff, e))?;
            publish(
                result,
                DailyStage::PcBuff,
                vec![packet(473, body, false)],
                false,
                publisher,
            )?;
            result.state.runtime.pc_room_buff = buff;
        }
    }
    if result.state.runtime.phase != "Town" {
        return Ok(());
    }
    let claims = crate::premium_state::PcClaimView::read(
        &result.state.snapshot.globals,
        context.account,
        context.now,
    )
    .map_err(|e| (DailyStage::Grade, e))?;
    let (grade, rental) = claims.flags(Some(updated.id), context.has_reward_grade, context.epic);
    publish(
        result,
        DailyStage::Grade,
        vec![packet(1505, grade.to_vec(), false)],
        false,
        publisher,
    )?;
    publish(
        result,
        DailyStage::Rental,
        vec![packet(1627, rental.to_vec(), false)],
        false,
        publisher,
    )?;
    if updated.state_json.contains("\"pc_room_inventory_day\"")
        || updated
            .state_json
            .contains("\"special_item_inventory_week\"")
    {
        let body =
            crate::inventory::main_bag_body(&result.state.snapshot, &saved.character, context.now)
                .map_err(|e| (DailyStage::Bag, e))?;
        publish(
            result,
            DailyStage::Bag,
            vec![packet(13, body, false)],
            false,
            publisher,
        )?;
    }
    let state = updated.state().map_err(|e| (DailyStage::Completed, e))?;
    let count = |value: &serde_json::Value| {
        value
            .get("completed_quests")
            .and_then(serde_json::Value::as_array)
            .map_or(0, Vec::len)
    };
    if count(&original) != count(&state) {
        let catalog =
            crate::quests::NativeQuestCatalog::pinned().map_err(|e| (DailyStage::Completed, e))?;
        let body = catalog
            .completed342_body(&updated)
            .map_err(|e| (DailyStage::Completed, e))?;
        publish(
            result,
            DailyStage::Completed,
            vec![packet(342, body, true)],
            false,
            publisher,
        )?;
        let events = std::collections::BTreeSet::new();
        let environment = crate::quests::QuestEnvironment {
            visible_events: &events,
            sanctuary_week: -1,
        };
        let body = catalog
            .entry_view(&updated, &environment)
            .map_err(|e| (DailyStage::Available, e))?
            .available_quest21()
            .to_vec();
        publish(
            result,
            DailyStage::Available,
            vec![packet(21, body, false)],
            false,
            publisher,
        )?;
    }
    Ok(())
}
