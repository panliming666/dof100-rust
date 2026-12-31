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
    Worn,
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

// Pinned C# source: PcRoomRental.Pvf.cs (96 box results),
// GameServer.PcRoomWeapon.cs (standalone rental weapons), and
// CharStore.GrowthGifts.cs (37 epic trial results), 68d38fbd5e2a26e6.
// The union is only a display predicate; it does not grant or delete gear.
const DAILY_RENTAL_OR_TRIAL_ITEMS: &[i64] = &[
    101000770, 101010914, 101020723, 101030784, 101040516, 102000538, 102010601, 102020507,
    102030507, 102040573, 104000573, 104010561, 104020557, 104030561, 104040577, 106000524,
    106010552, 106020598, 106030629, 106040497, 108000527, 108010515, 108020433, 108030536,
    108040484, 109000495, 109010452, 109030344, 109040327, 114000253, 114010235, 114020140,
    114030140, 116000149, 116010126, 116020126, 116030156, 400050183, 400050185, 400060177,
    400060179, 400070170, 400070172, 400080180, 400080182, 400090155, 400090157, 400100175,
    400100177, 400110172, 400110174, 400120165, 400120167, 400130177, 400130179, 400140154,
    400140156, 400150167, 400150169, 400160166, 400160168, 400170159, 400170161, 400180172,
    400180174, 400190149, 400190151, 400200167, 400200169, 400210167, 400210169, 400220159,
    400220161, 400230170, 400230172, 400240149, 400240151, 400250173, 400250175, 400260173,
    400260175, 400270163, 400270165, 400280177, 400280179, 400290155, 400290157, 400300480,
    400300481, 400310478, 400310479, 400320480, 400320481, 400340562, 400350478, 400390345,
    401000096, 401000097, 401010090, 401010091, 401020087, 401020088, 401030098, 401030099,
    401040087, 401040088, 402000085, 402000086, 402010086, 402010087, 402020086, 402020087,
    402030083, 402030084, 402040079, 402040080, 404000083, 404000084, 404010084, 404010085,
    404020079, 404020080, 404030083, 404030084, 404040081, 404040082, 406000078, 406000079,
    406010076, 406010077, 406020087, 406020088, 406030087, 406030088, 406040085, 406040086,
    408000083, 408000084, 408010081, 408010082, 408020077, 408020078, 408030081, 408030082,
    408040082, 408040083, 409000080, 409000081, 409010081, 409010082, 409030055, 409030056,
    409040098, 409040099, 414000088, 414000089, 414010084, 414010085, 414020068, 414020069,
    414030058, 414030059, 416000051, 416000052, 416010049, 416010050, 416020049, 416020050,
    416030049, 416030050,
];

/// The original daily hook checks the saved, normalized literal GrowthUntil
/// marker first, then reads stored craft values. An expired ordinary growth
/// item is not a daily rental unless its instance bears a privilege lease.
pub fn rental_refresh_required(row: &CharacterRecord, now: i64) -> Result<bool, StoreError> {
    if !row.state_json.contains("\"GrowthUntil\"") {
        return Ok(false);
    }
    let state = row.state()?;
    let craft: std::collections::BTreeMap<i32, crate::craft::CraftState> = state
        .get("equipment_craft")
        .filter(|value| !value.is_null())
        .map(|value| serde_json::from_value(value.clone()).map_err(|_| StoreError::InvalidRecord))
        .transpose()?
        .unwrap_or_default();
    Ok(craft.values().any(|item| {
        item.growth_until > 0
            && item.growth_until <= now
            && (item.privilege_lease != 0
                || DAILY_RENTAL_OR_TRIAL_ITEMS
                    .binary_search(&item.item)
                    .is_ok())
    }))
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
    let refresh_rentals =
        rental_refresh_required(&updated, context.now).map_err(|e| (DailyStage::Worn, e))?;
    if refresh_rentals {
        let (worn, _) = crate::worn_inventory::ordinary_worn13_and_weapon14(&updated, context.now)
            .map_err(|e| (DailyStage::Worn, e))?;
        publish(
            result,
            DailyStage::Worn,
            vec![packet(13, worn, false)],
            false,
            publisher,
        )?;
    }
    if refresh_rentals
        || updated.state_json.contains("\"pc_room_inventory_day\"")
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

#[cfg(test)]
mod rental_source_classification_tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn original_daily_rental_refresh_excludes_the_rental_box_itself() {
        // The fixed original IsRental/EpicTrialGear union contains 170
        // equipment IDs, not the 490018656 gift box. This detached numeric
        // display comparison does not create, consume or expire an item.
        assert_eq!(DAILY_RENTAL_OR_TRIAL_ITEMS.len(), 170);
        let at = 1_000;
        let row = |item, lease| CharacterRecord {
            id: 1,
            account_id: "detached-display".into(),
            slot: 0,
            name: "fixture".into(),
            level: 1,
            job: 2,
            state_json: json!({
                "equipment_craft":{"9":{"Item":item,"GrowthUntil":at,"PrivilegeLease":lease}}
            })
            .to_string(),
            favorite_slot: 0,
            other: std::collections::BTreeMap::new(),
        };
        assert!(!rental_refresh_required(&row(490018656, 0), at).unwrap());
        // Original trial, boxed rental and standalone rental.
        for item in [101000770, 401000097, 401000096] {
            assert!(rental_refresh_required(&row(item, 0), at).unwrap());
            assert!(!rental_refresh_required(&row(item, 0), at - 1).unwrap());
        }
        // The separate original instance flag remains independent of IDs.
        assert!(rental_refresh_required(&row(490018656, 1), at).unwrap());
    }
}
