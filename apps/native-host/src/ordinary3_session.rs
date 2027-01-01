//! Sequential ordinary-three service. The caller holds the shared command/
//! world gate and the shared auction-cache gate. Every publication carries its actual
//! surviving state, including empty adoption events before an ancillary save.
use crate::{
    adventure_session::{
        AdventureCommandContext, AdventureProgress, AdventureSession, after_tutorial_command,
    },
    journey::{JourneyBook, JourneyContext, JourneyFact, JourneyView, NativeJourneyCatalog},
    mailbox::prepare_level100_mail,
    ordinary3_combat::{
        LootItem, OrdinaryCombatContext, TrustedLootRandom, plan39, plan39_with_outcome,
    },
    ordinary3_pickup::{OrdinaryPickupContext, plan43_grant},
    room_loading::RoomRuntime,
    store::{
        CharacterRecord, JourneyDocument, NativeAccountSnapshot, NativeMysqlStore,
        PreparedSessionCommand, StoreError,
    },
    town_entry::EntryPacket,
    tutorial_combat::{CombatEntropy, character_mastery, expert_level_packet},
};
use serde::Deserialize;
use serde_json::Value;

#[derive(Clone)]
pub struct OrdinarySessionState {
    pub snapshot: NativeAccountSnapshot,
    pub character: CharacterRecord,
    pub runtime: RoomRuntime,
    pub adventure: AdventureSession,
    /// None means not loaded. Some(revision=0, document=Some(default)) means
    /// the cache was loaded from an absent SQL row. JSON null stays invalid.
    pub auction: Option<JourneyDocument>,
    pub journey_shown: Option<JourneyView>,
}
/// A retained server-side selected roster token, not a client argument.
#[derive(Clone, Copy, Debug)]
pub struct ScenePowerAuthority {
    pub fixed_revision: Option<i64>,
}

pub struct OrdinaryCommandContext<'a> {
    pub opcode: u16,
    pub body: &'a [u8],
    pub current_owner: bool,
    /// Preserve legacy source pins unless the current host explicitly opts
    /// into fd72's response after a known ground instance becomes stale.
    pub fd72_stale_ground_feedback: bool,
    pub scene_power_authority: Option<ScenePowerAuthority>,
    pub battle_pass_open: bool,
    pub journey_visible: bool,
    pub pickup_rules: &'a Value,
    pub guild: (u32, u32),
    pub equipment_percent: i32,
    pub world_percent: i32,
    pub arad_refresh_at: i64,
}
impl<'a> OrdinaryCommandContext<'a> {
    /// The independently hosted source factory profile: no activities.json
    /// override (MasterEnabled=false) and GmPanelRates baseline percentages.
    /// This constructor does not pretend to parse an external activity file.
    pub fn source_factory_default(
        opcode: u16,
        body: &'a [u8],
        current_owner: bool,
        pickup_rules: &'a Value,
        guild: (u32, u32),
        arad_refresh_at: i64,
    ) -> Self {
        Self {
            opcode,
            body,
            current_owner,
            fd72_stale_ground_feedback: false,
            scene_power_authority: None,
            battle_pass_open: false,
            journey_visible: false,
            pickup_rules,
            guild,
            equipment_percent: 100,
            world_percent: 100,
            arad_refresh_at,
        }
    }
}
/// Original missing operating-settings-v1 is Empty. Nonempty pickup rules are
/// returned intact for the core's scope guard; configured offers stay outside
/// this factory-only profile instead of being silently cleared.
pub fn factory_pickup_rules(document: Option<&Value>) -> Result<Value, StoreError> {
    let Some(document) = document else {
        return Ok(serde_json::json!([]));
    };
    let object = document.as_object().ok_or(StoreError::InvalidRecord)?;
    let field = |name: &str| {
        object
            .iter()
            .filter(|(key, _)| key.eq_ignore_ascii_case(name))
            .next_back()
            .map(|(_, value)| value)
    };
    if field("revision")
        .map_or(Some(0), Value::as_i64)
        .is_none_or(|n| n < 0)
        || field("pickup")
            .and_then(Value::as_array)
            .is_none_or(|rows| rows.len() > 100)
        || !field("offers")
            .and_then(Value::as_array)
            .is_some_and(Vec::is_empty)
    {
        return Err(StoreError::InvalidRecord);
    }
    Ok(field("pickup").ok_or(StoreError::InvalidRecord)?.clone())
}
/// PlanAradRefresh's source clock is independent of AdventureSession HUD
/// state. Compute it from the actual prepared account view at C4/Arad publish.
pub fn plan_arad_refresh(snapshot: &NativeAccountSnapshot, now: i64) -> Result<i64, StoreError> {
    let account = snapshot
        .globals
        .get("AdventureAccounts")
        .and_then(|v| v.get(&snapshot.account.id));
    let stored = account
        .and_then(|v| v.get("AradState"))
        .filter(|v| !v.is_null())
        .map(|v| v.as_str().ok_or(StoreError::InvalidRecord))
        .transpose()?;
    let state = crate::arad_state::AradAccountState::read_native(stored)?;
    let catalog = crate::arad_catalog::AradCatalog::pinned()?;
    Ok(state
        .campaign
        .runs
        .iter()
        .filter(|run| {
            !run.ready
                && catalog
                    .campaign
                    .raids
                    .iter()
                    .any(|raid| raid.id == run.dungeon)
        })
        .map(|run| now.wrapping_add((run.ends_at.wrapping_sub(now).wrapping_add(1) / 2).max(1)))
        .chain(
            state
                .campaign
                .rest_until
                .values()
                .copied()
                .filter(|&end| end > now),
        )
        .min()
        .unwrap_or(0))
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OrdinaryStage {
    Guard,
    HuntSave,
    Hunt561,
    PowerSave,
    Power14,
    Ground38,
    ExperienceSave,
    Experience37,
    KilledAdopted,
    WearSave,
    Wear14,
    StoryReadySave,
    StoryReady561,
    RoomClear,
    PickupSave,
    PickedAdopted,
    JourneyLoad,
    JourneySave,
    Core43,
    MailLoad,
    MailDocument,
    MailMarker,
    Mail99,
    Expert205,
    AdventureSave,
    AdventureDay(crate::adventure_day::Stage),
    AdventurePublish,
    SettlementRevive32,
    SettlementPetSave,
    SettlementPetPublish,
    SettlementAdopted,
    SettlementExperienceSave,
    SettlementResult,
    CardUi,
}
#[derive(Clone, Copy, Debug)]
pub struct OrdinaryServiceFault {
    pub stage: OrdinaryStage,
    pub error: StoreError,
}
pub struct OrdinaryPublication {
    pub stage: OrdinaryStage,
    pub state: OrdinarySessionState,
    pub packets: Vec<EntryPacket>,
}
pub struct OrdinarySessionResult {
    pub state: OrdinarySessionState,
    pub close_transport: bool,
    pub failure: Option<OrdinaryServiceFault>,
    /// Source-caught null/false saves. These do not retract an earlier packet,
    /// role commit, or document commit and do not become a synthetic Fail39.
    pub caught: Vec<OrdinaryServiceFault>,
}
/// Only trusted test/catalog callers use captured structured loot and legal
/// entropy. The game route calls execute(), which always owns system draws.
pub struct OrdinaryObservedCombat<'a> {
    pub loot: &'a [LootItem],
    pub wear: CombatEntropy,
}
/// Invalid-phase ordinary commands retain the core's own guard order. Publish
/// this batch and run the host's common post hooks, including TownRest in Town.
/// None leaves the command to a normal staged/other dispatcher path.
pub fn guard_only(
    snapshot: &NativeAccountSnapshot,
    row: &CharacterRecord,
    runtime: &RoomRuntime,
    context: &OrdinaryCommandContext<'_>,
    now: i64,
) -> Result<Option<Vec<EntryPacket>>, StoreError> {
    if !crate::ordinary_catalog::native_ordinary(runtime.dungeon_id) || runtime.phase == "Dungeon" {
        return Ok(None);
    }
    let (globals, character, next_runtime, packets) = match context.opcode {
        39 => {
            let plan = plan39_with_outcome(
                snapshot,
                row,
                context.body,
                &OrdinaryCombatContext {
                    runtime,
                    current_owner: context.current_owner,
                    battle_pass_open: context.battle_pass_open,
                    now,
                    wear: CombatEntropy {
                        weapon_roll: 1,
                        armor_roll: 1,
                        armor_part_roll: 0,
                    },
                    equipment_percent: context.equipment_percent,
                    world_percent: context.world_percent,
                },
                &[],
            )?;
            (plan.globals, plan.character, plan.runtime, plan.packets)
        }
        43 => {
            let plan = plan43_grant(
                snapshot,
                row,
                context.body,
                &OrdinaryPickupContext {
                    runtime,
                    current_owner: context.current_owner,
                    now,
                    journey_visible: context.journey_visible,
                    pickup_rules: context.pickup_rules,
                    store_ok: true,
                },
            )?;
            if plan.candidate.is_some()
                || plan.candidate_globals.is_some()
                || plan.journey_item_trigger.is_some()
            {
                return Err(StoreError::InvalidRecord);
            }
            (plan.globals, plan.character, plan.runtime, plan.packets)
        }
        _ => return Ok(None),
    };
    if globals != snapshot.globals || character != *row || next_runtime != *runtime {
        return Err(StoreError::InvalidRecord);
    }
    Ok(Some(packets))
}
fn failure(stage: OrdinaryStage, error: StoreError) -> OrdinaryServiceFault {
    OrdinaryServiceFault { stage, error }
}
fn adopt(state: &mut OrdinarySessionState, saved: PreparedSessionCommand) {
    state.snapshot = saved.snapshot;
    state.character = saved.character;
}
/// A logical Selected may include the account fixed-material view, and a
/// wallet-only save can leave the source session snapshot stale. Other stale
/// combat inputs remain outside this service's admission until witnessed.
fn selected_authority(
    snapshot: &NativeAccountSnapshot,
    selected: &CharacterRecord,
    receipt_reader: bool,
) -> Result<CharacterRecord, StoreError> {
    let physical = snapshot
        .characters
        .iter()
        .find(|row| row.id == selected.id && row.account_id == selected.account_id)
        .ok_or(StoreError::InvalidRecord)?;
    let view = crate::selection_switch::source_selected_runtime(snapshot, physical)?;
    let mut identity = view.clone();
    identity.state_json = selected.state_json.clone();
    if identity != *selected {
        return Err(StoreError::InvalidRecord);
    }
    let (mut expected, mut actual) = (view.state()?, selected.state()?);
    expected
        .as_object_mut()
        .ok_or(StoreError::InvalidRecord)?
        .remove("gold");
    actual
        .as_object_mut()
        .ok_or(StoreError::InvalidRecord)?
        .remove("gold");
    if receipt_reader {
        expected
            .as_object_mut()
            .ok_or(StoreError::InvalidRecord)?
            .remove("dungeon_reward_receipts");
        expected
            .as_object_mut()
            .ok_or(StoreError::InvalidRecord)?
            .remove("inventory");
        actual
            .as_object_mut()
            .ok_or(StoreError::InvalidRecord)?
            .remove("inventory");
        actual
            .as_object_mut()
            .ok_or(StoreError::InvalidRecord)?
            .remove("dungeon_reward_receipts");
    }
    if expected != actual {
        // A peer may have made the pool positive while Selected still holds
        // the old physical bag. This is only formula admission: C43 still
        // checks the exact projected current string before any SQL save.
        let mut unprojected = physical.state()?;
        unprojected
            .as_object_mut()
            .ok_or(StoreError::InvalidRecord)?
            .remove("gold");
        if receipt_reader {
            unprojected
                .as_object_mut()
                .ok_or(StoreError::InvalidRecord)?
                .remove("dungeon_reward_receipts");
            unprojected
                .as_object_mut()
                .ok_or(StoreError::InvalidRecord)?
                .remove("inventory");
        }
        if unprojected != actual {
            return Err(StoreError::InvalidRecord);
        }
    }
    Ok(physical.clone())
}
fn publish<P>(
    result: &mut OrdinarySessionResult,
    stage: OrdinaryStage,
    packets: Vec<EntryPacket>,
    publisher: &mut P,
) -> Result<(), OrdinaryServiceFault>
where
    P: FnMut(OrdinaryPublication) -> Result<(), StoreError>,
{
    publisher(OrdinaryPublication {
        stage,
        state: result.state.clone(),
        packets,
    })
    .map_err(|error| failure(stage, error))
}
/// Load a previously uninitialized shared auction cache under the same command
/// gate used by cards and Journey. Reapply durable sidecar kill ranges only in
/// memory, exactly as original EnsureAuctionStateAsync; never save on a read.
pub fn initialize_auction_cache(
    store: &NativeMysqlStore,
    state: &mut OrdinarySessionState,
) -> Result<(), StoreError> {
    initialize_shared_auction_cache(store, &state.snapshot, &mut state.auction)
}
/// Selection has no new AdventureSession before its original publications.
/// Cache loading needs only the shared world and auction, never an invented
/// selected owner/runtime/HUD. RestoreJourneyKills visits all stored owners.
pub fn initialize_shared_auction_cache(
    store: &NativeMysqlStore,
    snapshot: &NativeAccountSnapshot,
    auction: &mut Option<JourneyDocument>,
) -> Result<(), StoreError> {
    if auction.is_none() {
        let mut loaded = store.load_journey_document()?;
        let mut source = loaded.document.clone();
        let null_festivals = source
            .as_ref()
            .is_some_and(|value| value.get("Festivals").is_some_and(Value::is_null));
        if null_festivals {
            // JsonSerializer accepts a null reference here. The Journey
            // writer later dereferences it; the unrelated highest-mail hook
            // does not. Do not turn it into an early global load rejection.
            source.as_mut().ok_or(StoreError::InvalidRecord)?["Festivals"] = serde_json::json!({});
        }
        let mut document = NativeJourneyCatalog::pinned()?.document(source.as_ref())?;
        if document.get("Pending").is_some_and(|v| !v.is_null()) {
            return Err(StoreError::InvalidRecord);
        }
        crate::mailbox_commands::mail_record::decode(&mut document)?;
        decode_auction_journeys(&mut document)?;
        if null_festivals {
            document["Festivals"] = Value::Null;
        }
        restore_journey_kills(&snapshot.globals, &mut document)?;
        loaded.document = Some(document);
        *auction = Some(loaded);
    }
    Ok(())
}
pub(crate) fn decode_auction_journeys(document: &mut Value) -> Result<(), StoreError> {
    // The original typed JSON reader also visits foreign owners' books.
    // Wrong Journey types must not hide behind current-owner isolation.
    for festival in document["Festivals"]
        .as_object_mut()
        .ok_or(StoreError::InvalidRecord)?
        .values_mut()
    {
        if festival.is_null() {
            continue;
        }
        let festival = festival.as_object_mut().ok_or(StoreError::InvalidRecord)?;
        if festival.get("Journey").is_some_and(Value::is_null) {
            continue;
        }
        let book: JourneyBook = match festival.get("Journey") {
            Some(value) => {
                serde_json::from_value(value.clone()).map_err(|_| StoreError::InvalidRecord)?
            }
            None => JourneyBook::default(),
        };
        festival.insert(
            "Journey".to_owned(),
            serde_json::to_value(book).map_err(|_| StoreError::InvalidRecord)?,
        );
    }
    Ok(())
}
pub(crate) fn restore_journey_kills(
    globals: &Value,
    document: &mut Value,
) -> Result<(), StoreError> {
    let Some(festivals) = document
        .get_mut("Festivals")
        .and_then(Value::as_object_mut)
        .filter(|v| !v.is_empty())
    else {
        return Ok(());
    };
    let Some(runs) = globals.get("JourneyKills").filter(|v| !v.is_null()) else {
        return Ok(());
    };
    let runs = runs.as_object().ok_or(StoreError::InvalidRecord)?;
    #[derive(Default, Deserialize)]
    #[serde(default, rename_all = "PascalCase")]
    struct SavedRun {
        day: i32,
        week: i32,
        from_version: i64,
        version: i64,
        today: i32,
        total: i64,
    }
    for (owner, run) in runs {
        if run.is_null() {
            continue;
        }
        let Some(festival) = festivals.get_mut(owner).filter(|v| !v.is_null()) else {
            continue;
        };
        let Some(book) = festival.get_mut("Journey").filter(|v| !v.is_null()) else {
            continue;
        };
        let mut decoded: JourneyBook =
            serde_json::from_value(book.clone()).map_err(|_| StoreError::InvalidRecord)?;
        let run: SavedRun =
            serde_json::from_value(run.clone()).map_err(|_| StoreError::InvalidRecord)?;
        if decoded.version >= run.version {
            continue;
        }
        let progress = decoded.progress.as_ref().filter(|v| v.len() == 12);
        let Some(progress) = progress else {
            continue;
        };
        let previous = progress[1];
        let previous_today = decoded.today_monsters;
        if decoded.day != run.day
            || decoded.week != run.week
            || run.from_version < 0
            || decoded.version < run.from_version
            || previous < 0
            || previous_today < 0
            || run.total < 0
            || run.today < 0
            || run.total - previous != run.version - decoded.version
            || i64::from(run.today) - i64::from(previous_today) != run.version - decoded.version
        {
            continue;
        }
        decoded.progress.as_mut().ok_or(StoreError::InvalidRecord)?[1] = run.total;
        decoded.today_monsters = run.today;
        decoded.version = run.version;
        *book = serde_json::to_value(decoded).map_err(|_| StoreError::InvalidRecord)?;
    }
    Ok(())
}

pub fn execute<P, C>(
    store: &NativeMysqlStore,
    state: OrdinarySessionState,
    context: &OrdinaryCommandContext<'_>,
    clock: C,
    publisher: P,
) -> OrdinarySessionResult
where
    P: FnMut(OrdinaryPublication) -> Result<(), StoreError>,
    C: FnMut() -> i64,
{
    execute_inner(store, state, context, None, clock, publisher, true)
}
/// Production core-only composition point. The game may run automatic cards
/// and the other real wrapper hooks before calling finish_core exactly once.
pub fn execute_core<P, C>(
    store: &NativeMysqlStore,
    state: OrdinarySessionState,
    context: &OrdinaryCommandContext<'_>,
    clock: C,
    publisher: P,
) -> OrdinarySessionResult
where
    P: FnMut(OrdinaryPublication) -> Result<(), StoreError>,
    C: FnMut() -> i64,
{
    execute_inner(store, state, context, None, clock, publisher, false)
}
pub fn execute_observed<P, C>(
    store: &NativeMysqlStore,
    state: OrdinarySessionState,
    context: &OrdinaryCommandContext<'_>,
    observed: &OrdinaryObservedCombat<'_>,
    clock: C,
    publisher: P,
) -> OrdinarySessionResult
where
    P: FnMut(OrdinaryPublication) -> Result<(), StoreError>,
    C: FnMut() -> i64,
{
    execute_inner(
        store,
        state,
        context,
        Some(observed),
        clock,
        publisher,
        true,
    )
}
/// Trusted Source/catalog edge only. Production dispatch uses execute_core;
/// this adapter retains early publications and stops before wrapper hooks.
pub fn execute_core_observed<P, C>(
    store: &NativeMysqlStore,
    state: OrdinarySessionState,
    context: &OrdinaryCommandContext<'_>,
    observed: &OrdinaryObservedCombat<'_>,
    clock: C,
    publisher: P,
) -> OrdinarySessionResult
where
    P: FnMut(OrdinaryPublication) -> Result<(), StoreError>,
    C: FnMut() -> i64,
{
    execute_inner(
        store,
        state,
        context,
        Some(observed),
        clock,
        publisher,
        false,
    )
}
fn execute_inner<P, C>(
    store: &NativeMysqlStore,
    state: OrdinarySessionState,
    context: &OrdinaryCommandContext<'_>,
    observed: Option<&OrdinaryObservedCombat<'_>>,
    mut clock: C,
    mut publisher: P,
    full: bool,
) -> OrdinarySessionResult
where
    P: FnMut(OrdinaryPublication) -> Result<(), StoreError>,
    C: FnMut() -> i64,
{
    let before = state.character.clone();
    let mut result = OrdinarySessionResult {
        state,
        close_transport: false,
        failure: None,
        caught: Vec::new(),
    };
    let story3146_pickup = context.opcode == 43 && result.state.runtime.legacy_story(3146);
    let story3147_pickup = context.opcode == 43 && result.state.runtime.legacy_story(3147);
    let story3148_pickup = context.opcode == 43 && result.state.runtime.legacy_story(3148);
    let story3149_pickup = context.opcode == 43 && result.state.runtime.legacy_story(3149);
    let receipt_reader = if context.opcode == 43
        && context.body.len() >= 4
        && !story3146_pickup
        && !story3147_pickup
        && !story3148_pickup
        && !story3149_pickup
    {
        let key = u32::from_le_bytes([
            context.body[0],
            context.body[1],
            context.body[2],
            context.body[3],
        ]);
        let receipt = format!(
            "pickup:{}:{key}",
            result.state.runtime.dungeon_entered_at_ticks
        );
        before.state().is_ok_and(|state| {
            state
                .get("dungeon_reward_receipts")
                .and_then(Value::as_object)
                .is_some_and(|receipts| receipts.contains_key(&receipt))
        })
    } else {
        false
    };
    let dead_replay = context.opcode == 39
        && context.body.len() == 4
        && result
            .state
            .runtime
            .killed_by_map
            .get(&result.state.runtime.map_id)
            .is_some_and(|dead| {
                dead.contains(&u32::from_le_bytes([
                    context.body[0],
                    context.body[1],
                    context.body[2],
                    context.body[3],
                ]))
            })
        && result.state.snapshot.characters.iter().any(|current| {
            let mut identity = current.clone();
            identity.state_json = before.state_json.clone();
            identity == before
        });
    let valid = result.state.snapshot.account.id == before.account_id
        && (dead_replay
            || selected_authority(&result.state.snapshot, &before, receipt_reader).is_ok())
        && crate::ordinary_catalog::native_ordinary(result.state.runtime.dungeon_id)
        && result.state.runtime.phase == "Dungeon";
    let story3150 = result.state.runtime.legacy_story(3150);
    let completed = if !valid || (story3150 && (context.opcode != 39 || observed.is_some() || full))
    {
        Err(failure(OrdinaryStage::Guard, StoreError::InvalidRecord))
    } else if story3150 {
        // No generic scene-power, pickup, post-dispatch, or observed
        // client/test loot path for this original one-event scope.
        combat(
            store,
            &mut result,
            context,
            None,
            &mut clock,
            &mut publisher,
        )
    } else if context.opcode == 39 {
        match crate::ordinary3_pickup::is_gate19_power_report(&result.state.runtime, context.body) {
            Ok(true) => scene_power(store, &mut result, context, &mut clock, &mut publisher),
            Ok(false) => combat(
                store,
                &mut result,
                context,
                observed,
                &mut clock,
                &mut publisher,
            ),
            Err(error) => Err(failure(OrdinaryStage::Guard, error)),
        }
    } else if story3149_pickup {
        pickup_story3149(store, &mut result, context, &mut clock, &mut publisher)
    } else if story3148_pickup {
        pickup_story3148(store, &mut result, context, &mut clock, &mut publisher)
    } else if story3147_pickup {
        pickup_story3147(store, &mut result, context, &mut clock, &mut publisher)
    } else if story3146_pickup {
        pickup_story3146(store, &mut result, context, &mut clock, &mut publisher)
    } else if context.opcode == 43 {
        pickup(
            store,
            &mut result,
            context,
            &mut clock,
            &mut publisher,
            None,
        )
    } else {
        Err(failure(OrdinaryStage::Guard, StoreError::InvalidRecord))
    };
    let completed = match completed {
        Ok(()) if context.current_owner && full => finish_core(
            store,
            &mut result,
            &before,
            context,
            &mut clock,
            &mut publisher,
        ),
        other => other,
    };
    if let Err(error) = completed {
        result.close_transport = true;
        result.failure = Some(error);
    }
    result
}

// A caught partial failure is not a committed consequence; even an
// already published XP frame never substitutes for the missing stage.
fn require_one_event_commit_complete(
    caught: &[OrdinaryServiceFault],
    pending: &[EntryPacket],
) -> Result<(), OrdinaryServiceFault> {
    if let Some(fault) = caught.first() {
        return Err(*fault);
    }
    if !pending.is_empty() {
        return Err(failure(OrdinaryStage::Guard, StoreError::InvalidRecord));
    }
    Ok(())
}

#[cfg(test)]
#[test]
fn one_event_partial_wear_failure_is_not_complete() {
    for error in [StoreError::Unavailable, StoreError::RevisionConflict] {
        let result =
            require_one_event_commit_complete(&[failure(OrdinaryStage::WearSave, error)], &[]);
        assert!(result.is_err());
    }
}

// Original C39's progress-only owner N1337; never run the mutable
// shared full-dispatch suffix for these verified second-cell events.
pub(crate) fn story3150_progress_only(
    snapshot: &NativeAccountSnapshot,
    row: &CharacterRecord,
    before: &CharacterRecord,
    runtime: &RoomRuntime,
    cache: &AdventureSession,
    context: &OrdinaryCommandContext<'_>,
    now: i64,
) -> Result<(AdventureProgress, Vec<EntryPacket>), StoreError> {
    if cache.owner != row.id
        || row.id != before.id
        || row.account_id != before.account_id
        || row.level >= 70
        || cache.day != crate::journey::service_day(now)?
        || (context.arad_refresh_at > 0 && now >= context.arad_refresh_at)
    {
        return Err(StoreError::InvalidRecord);
    }
    let post = after_tutorial_command(
        snapshot,
        row,
        &AdventureCommandContext {
            before,
            runtime,
            cache,
            now,
            guild: context.guild,
        },
    )?;
    let next = &post.cache;
    let progress = &next.progress;
    let unchanged = progress == &cache.progress;
    if post.globals != snapshot.globals
        || next.owner != cache.owner
        || next.day != cache.day
        || next.challenges != cache.challenges
        || next.mastery_level != cache.mastery_level
        || next.last_mastery_experience != cache.last_mastery_experience
        || next.challenge_award_pending != cache.challenge_award_pending
        || next.last_challenge_state != cache.last_challenge_state
        || progress.points != cache.progress.points
        || progress.level != cache.progress.level
        || progress.glory != cache.progress.glory
        || progress.coins != cache.progress.coins
        || progress.materials != cache.progress.materials
        || if unchanged {
            !post.packets.is_empty()
        } else {
            post.packets.len() != 1
                || post.packets[0].class != 0
                || post.packets[0].opcode != 1337
                || post.packets[0].compressed
                || post.packets[0].body != progress.update_body(row.id)
        }
    {
        return Err(StoreError::InvalidRecord);
    }
    Ok((next.progress.clone(), post.packets))
}

fn verify_scene_power_authority(
    snapshot: &NativeAccountSnapshot,
    selected: &CharacterRecord,
    authority: Option<ScenePowerAuthority>,
) -> Result<bool, StoreError> {
    let fixed_revision =
        crate::selection_session::fixed_view_revision(snapshot, &selected.account_id)?;
    Ok(
        authority.is_some_and(|token| token.fixed_revision == fixed_revision)
            && crate::ordinary3_card_session::selected_matches_current(snapshot, selected)?,
    )
}

/// A source scene material attempt belongs inside the authenticated ordinary
/// dispatcher, so its pre/post hooks and retained selected authority survive.
/// It is never routed through the monster experience or ground-drop stages.
fn scene_power<P, C>(
    store: &NativeMysqlStore,
    result: &mut OrdinarySessionResult,
    context: &OrdinaryCommandContext<'_>,
    clock: &mut C,
    publisher: &mut P,
) -> Result<(), OrdinaryServiceFault>
where
    P: FnMut(OrdinaryPublication) -> Result<(), StoreError>,
    C: FnMut() -> i64,
{
    let selected = result.state.character.clone();
    let physical = selected_authority(&result.state.snapshot, &selected, false)
        .map_err(|error| failure(OrdinaryStage::Guard, error))?;
    let store_ok = verify_scene_power_authority(
        &result.state.snapshot,
        &selected,
        context.scene_power_authority,
    )
    .map_err(|error| failure(OrdinaryStage::Guard, error))?;
    let original_runtime = result.state.runtime.clone();
    let now = clock();
    let Some(mut plan) = crate::ordinary3_pickup::plan_gate19_power(
        &result.state.snapshot,
        &physical,
        context.body,
        &crate::ordinary3_pickup::Gate19PowerContext {
            runtime: &original_runtime,
            current_owner: context.current_owner,
            store_ok,
            now,
        },
        &mut TrustedLootRandom,
    )
    .map_err(|error| failure(OrdinaryStage::Guard, error))?
    else {
        return Err(failure(OrdinaryStage::Guard, StoreError::InvalidRecord));
    };
    // A confirmed placement consumes its source budget before a draw or save.
    // The source does not restore the count if its independent asset save fails.
    result.state.runtime = plan.runtime;
    if let Some(candidate) = plan.candidate.as_ref() {
        match store.save_native_world_stage(
            &result.state.snapshot,
            candidate,
            &result.state.snapshot.globals,
            true,
        ) {
            Ok(saved) => {
                adopt(&mut result.state, saved);
                result.state.character = crate::selection_switch::source_selected_runtime(
                    &result.state.snapshot,
                    &result.state.character,
                )
                .map_err(|error| failure(OrdinaryStage::Power14, error))?;
            }
            Err(error @ (StoreError::RevisionConflict | StoreError::Unavailable)) => {
                result.caught.push(failure(OrdinaryStage::PowerSave, error));
                plan.packets = plan.failed_packets;
            }
            Err(error) => return Err(failure(OrdinaryStage::PowerSave, error)),
        }
    }
    publish(result, OrdinaryStage::Power14, plan.packets, publisher)
}

fn combat<P, C>(
    store: &NativeMysqlStore,
    result: &mut OrdinarySessionResult,
    context: &OrdinaryCommandContext<'_>,
    observed: Option<&OrdinaryObservedCombat<'_>>,
    clock: &mut C,
    publisher: &mut P,
) -> Result<(), OrdinaryServiceFault>
where
    P: FnMut(OrdinaryPublication) -> Result<(), StoreError>,
    C: FnMut() -> i64,
{
    let original_runtime = result.state.runtime.clone();
    let story3145 =
        original_runtime.legacy_story(3145) && original_runtime.active_dungeon_route.is_some();
    let story3146 =
        original_runtime.legacy_story(3146) && original_runtime.active_dungeon_route.is_some();
    let story3147 =
        original_runtime.legacy_story(3147) && original_runtime.active_dungeon_route.is_some();
    let story3148 =
        original_runtime.legacy_story(3148) && original_runtime.active_dungeon_route.is_some();
    let story3149 =
        original_runtime.legacy_story(3149) && original_runtime.active_dungeon_route.is_some();
    let story3150 =
        original_runtime.legacy_story(3150) && original_runtime.active_dungeon_route.is_some();
    let event_before = story3150.then(|| result.state.snapshot.clone());
    let before = if story3145 || story3146 || story3147 || story3148 || story3149 || story3150 {
        // Only the current physical selected role and real production entropy.
        if observed.is_some() {
            return Err(failure(OrdinaryStage::Guard, StoreError::InvalidRecord));
        }
        selected_authority(&result.state.snapshot, &result.state.character, false)
            .map_err(|error| failure(OrdinaryStage::Guard, error))?
    } else {
        result.state.character.clone()
    };
    let no_wear = OrdinaryCombatContext {
        runtime: &original_runtime,
        current_owner: context.current_owner,
        battle_pass_open: context.battle_pass_open,
        now: clock(),
        wear: CombatEntropy {
            weapon_roll: 1,
            armor_roll: 1,
            armor_part_roll: 0,
        },
        equipment_percent: context.equipment_percent,
        world_percent: context.world_percent,
    };
    let mut planned = match observed {
        Some(observed) => plan39_with_outcome(
            &result.state.snapshot,
            &before,
            context.body,
            &no_wear,
            observed.loot,
        ),
        None if story3145 => crate::ordinary3_combat::plan39_story3145(
            &result.state.snapshot,
            &before,
            context.body,
            &no_wear,
            &mut TrustedLootRandom,
        ),
        None if story3146 => crate::ordinary3_combat::plan39_story3146(
            &result.state.snapshot,
            &before,
            context.body,
            &no_wear,
            &mut TrustedLootRandom,
        ),
        None if story3147 => crate::ordinary3_combat::plan39_story3147(
            &result.state.snapshot,
            &before,
            context.body,
            &no_wear,
            &mut TrustedLootRandom,
        ),
        None if story3148 => crate::ordinary3_combat::plan39_story3148(
            &result.state.snapshot,
            &before,
            context.body,
            &no_wear,
            &mut TrustedLootRandom,
        ),
        None if story3149 => crate::ordinary3_combat::plan39_story3149(
            &result.state.snapshot,
            &before,
            context.body,
            &no_wear,
            &mut TrustedLootRandom,
        ),
        None if story3150 => crate::ordinary3_combat::plan39_story3150_one_event(
            &result.state.snapshot,
            &before,
            context.body,
            &no_wear,
            &mut TrustedLootRandom,
        ),
        None => plan39(
            &result.state.snapshot,
            &before,
            context.body,
            &no_wear,
            &mut TrustedLootRandom,
        ),
    }
    .map_err(|error| failure(OrdinaryStage::Guard, error))?;
    let Some(experience_at) = planned
        .packets
        .iter()
        .position(|p| p.class == 0 && p.opcode == 37)
    else {
        if crate::ordinary_hell::finished(&original_runtime, &planned.runtime) {
            let physical = selected_authority(&result.state.snapshot, &before, false)
                .map_err(|error| failure(OrdinaryStage::Guard, error))?;
            let credit = crate::ordinary_hell::credit(
                &result.state.snapshot,
                &physical,
                &planned.runtime,
                clock(),
                &mut TrustedLootRandom,
            )
            .map_err(|error| failure(OrdinaryStage::PickupSave, error))?;
            let saved = store
                .save_native_world_stage(
                    &result.state.snapshot,
                    &credit.character,
                    &credit.globals,
                    true,
                )
                .map_err(|error| failure(OrdinaryStage::PickupSave, error))?;
            adopt(&mut result.state, saved);
            result.state.character = crate::selection_switch::source_selected_runtime(
                &result.state.snapshot,
                &result.state.character,
            )
            .map_err(|error| failure(OrdinaryStage::Ground38, error))?;
            planned.packets.push(credit.packet);
        }
        result.state.runtime = planned.runtime;
        return publish(result, OrdinaryStage::Ground38, planned.packets, publisher);
    };
    // Preflight any adventure view effects before the actual event commits.
    // Only the source-observed owner progress-only suffix is supported.
    let event_progress = if story3150 {
        let mut projected = result.state.snapshot.clone();
        if projected.globals != planned.globals {
            return Err(failure(OrdinaryStage::Guard, StoreError::InvalidRecord));
        }
        let mut candidate = planned.character.clone();
        let mut projected_runtime = planned.runtime.clone();
        if projected_runtime.map_id == 76176 && projected_runtime.room_kills.contains(&429) {
            // Pure preflight of the source suffix only; no readiness witness,
            // server flag or persisted state is established by this clone.
            let mut state = candidate
                .state()
                .map_err(|e| failure(OrdinaryStage::Guard, e))?;
            if state["wisdom_map_ready"] != serde_json::json!({}) {
                return Err(failure(OrdinaryStage::Guard, StoreError::InvalidRecord));
            }
            state["wisdom_map_ready"] = serde_json::json!({"3150":true});
            candidate.state_json = state.to_string();
            projected_runtime.settlement_started = true;
        }
        let row = projected
            .characters
            .iter_mut()
            .find(|r| r.id == before.id)
            .ok_or_else(|| failure(OrdinaryStage::Guard, StoreError::InvalidRecord))?;
        *row = candidate.clone();
        Some(
            story3150_progress_only(
                &projected,
                &candidate,
                &before,
                &projected_runtime,
                &result.state.adventure,
                context,
                clock(),
            )
            .map_err(|error| failure(OrdinaryStage::AdventurePublish, error))?
            .0,
        )
    } else {
        None
    };
    // Original district hunt credit is committed before N38 and experience.
    // Only the full planner's newly confirmed enemy branch may reach here.
    result.state.runtime.kills = planned.runtime.kills;
    if !story3147
        && !story3148
        && !story3149
        && !story3150
        && let Some(district) = crate::ordinary_catalog::district(original_runtime.dungeon_id)
    {
        let actor = u32::from_le_bytes(
            context.body[..4]
                .try_into()
                .map_err(|_| failure(OrdinaryStage::HuntSave, StoreError::InvalidRecord))?,
        );
        if let Some((monster, boss)) =
            crate::ordinary3_combat::district_hunt_target(&original_runtime, actor)
                .map_err(|error| failure(OrdinaryStage::HuntSave, error))?
        {
            let physical = selected_authority(&result.state.snapshot, &before, false)
                .map_err(|error| failure(OrdinaryStage::HuntSave, error))?;
            let quests = crate::quests::NativeQuestCatalog::pinned()
                .map_err(|error| failure(OrdinaryStage::HuntSave, error))?;
            let updated = match district.auto_quest {
                13050 => quests.hunt_kill_13050(
                    &physical,
                    original_runtime.dungeon_id,
                    i32::from(original_runtime.dungeon_difficulty),
                    monster,
                    true,
                    boss,
                ),
                13053 => quests.hunt_kill_13053(
                    &physical,
                    original_runtime.dungeon_id,
                    i32::from(original_runtime.dungeon_difficulty),
                    monster,
                    true,
                    boss,
                ),
                _ => Err(StoreError::InvalidRecord),
            }
            .map_err(|error| failure(OrdinaryStage::HuntSave, error))?;
            if let Some(updated) = updated {
                let now = clock();
                let candidate = crate::ordinary3_pickup::commit_candidate(
                    &result.state.snapshot,
                    &physical,
                    updated
                        .state()
                        .map_err(|e| failure(OrdinaryStage::HuntSave, e))?,
                    now,
                )
                .map_err(|error| failure(OrdinaryStage::HuntSave, error))?;
                match store
                    .save_native_character_no_cera_delta_stage(&result.state.snapshot, &candidate)
                {
                    Ok(saved) => {
                        adopt(&mut result.state, saved);
                        result.state.character = crate::selection_switch::source_selected_runtime(
                            &result.state.snapshot,
                            &result.state.character,
                        )
                        .map_err(|error| failure(OrdinaryStage::Hunt561, error))?;
                        let catalog = crate::quest_progress::NativeQuestProgressCatalog::pinned()
                            .map_err(|error| failure(OrdinaryStage::Hunt561, error))?;
                        let body = crate::quest_progress::NativeQuestProgressView::new(
                            &result.state.character,
                            quests,
                            catalog,
                            now,
                        )
                        .and_then(|view| view.active561())
                        .map_err(|error| failure(OrdinaryStage::Hunt561, error))?;
                        publish(
                            result,
                            OrdinaryStage::Hunt561,
                            vec![EntryPacket {
                                class: 0,
                                opcode: 561,
                                body,
                                compressed: false,
                            }],
                            publisher,
                        )?;
                    }
                    Err(error @ (StoreError::Unavailable | StoreError::RevisionConflict)) => {
                        result.caught.push(failure(OrdinaryStage::HuntSave, error));
                    }
                    Err(error) => return Err(failure(OrdinaryStage::HuntSave, error)),
                }
            }
        }
    }
    // Kills and new ground objects exist when N38 is published. Confirmed dead
    // sets and settlement completion are still the old values at this point.
    result.state.runtime.ground_drops = planned.runtime.ground_drops.clone();
    let prefix = planned.packets.drain(..experience_at).collect();
    publish(result, OrdinaryStage::Ground38, prefix, publisher)?;

    // Source AddExp resolves the current file row after N38. Its stale
    // session still supplied the earlier kill formula and drop calculation.
    // Within the admitted wallet/fixed-view delta those formula inputs agree;
    // reusing the observed loot preserves both draw count and ground keys.
    let physical_before =
        selected_authority(&result.state.snapshot, &result.state.character, false)
            .map_err(|error| failure(OrdinaryStage::ExperienceSave, error))?;
    if physical_before != before {
        if story3145 || story3146 || story3147 || story3148 || story3149 || story3150 {
            return Err(failure(
                OrdinaryStage::ExperienceSave,
                StoreError::RevisionConflict,
            ));
        }
        let loot = planned
            .runtime
            .ground_drops
            .iter()
            .filter(|(key, _)| !original_runtime.ground_drops.contains_key(key))
            .map(|(_, drop)| crate::ordinary3_combat::LootItem {
                item: drop.item,
                count: drop.count,
            })
            .collect::<Vec<_>>();
        let mut refreshed = plan39_with_outcome(
            &result.state.snapshot,
            &physical_before,
            context.body,
            &no_wear,
            &loot,
        )
        .map_err(|error| failure(OrdinaryStage::ExperienceSave, error))?;
        let at = refreshed
            .packets
            .iter()
            .position(|packet| packet.class == 0 && packet.opcode == 37)
            .ok_or_else(|| failure(OrdinaryStage::ExperienceSave, StoreError::InvalidRecord))?;
        refreshed.packets.drain(..at);
        planned.character = refreshed.character;
        planned.globals = refreshed.globals;
        planned.packets = refreshed.packets;
        planned.last_mastery_experience = refreshed.last_mastery_experience;
    }

    let attempted = if before.level >= 100 {
        crate::tutorial_combat::monster_experience(
            5,
            before.level,
            original_runtime.dungeon_difficulty,
        )
        .map_err(|error| failure(OrdinaryStage::ExperienceSave, error))?
            > 0
    } else {
        planned.character != physical_before
    };
    let saved = store
        .save_ordinary3_experience(
            &result.state.snapshot,
            &planned.character,
            &planned.globals,
            attempted,
        )
        .map_err(|error| failure(OrdinaryStage::ExperienceSave, error))?;
    adopt(&mut result.state, saved);
    result.state.character = crate::selection_switch::source_selected_runtime(
        &result.state.snapshot,
        &result.state.character,
    )
    .map_err(|error| failure(OrdinaryStage::Experience37, error))?;
    if planned.last_mastery_experience.is_some() {
        result.state.adventure.last_mastery_experience =
            character_mastery(&result.state.snapshot.globals, &result.state.character)
                .map_err(|error| failure(OrdinaryStage::Experience37, error))?;
    }
    let experience_count = planned
        .packets
        .iter()
        .take_while(|p| p.class == 0 && matches!(p.opcode, 37 | 19))
        .count();
    let experience_packets = planned.packets.drain(..experience_count).collect();
    publish(
        result,
        OrdinaryStage::Experience37,
        experience_packets,
        publisher,
    )?;
    result.state.runtime.room_kills = planned.runtime.room_kills.clone();
    result.state.runtime.killed_by_map = planned.runtime.killed_by_map.clone();
    publish(result, OrdinaryStage::KilledAdopted, Vec::new(), publisher)?;

    let first = result
        .state
        .runtime
        .killed_by_map
        .get(&original_runtime.map_id)
        .is_some_and(|dead| dead.len() == 1);
    if first
        && context.current_owner
        && !original_runtime.player_dead
        && !original_runtime.settlement_started
        && !original_runtime.settlement_published
    {
        let entropy = match observed {
            Some(value) => value.wear,
            None => crate::room_session::combat_entropy()
                .map_err(|error| failure(OrdinaryStage::WearSave, error))?,
        };
        let physical = result
            .state
            .snapshot
            .characters
            .iter()
            .find(|row| row.id == result.state.character.id)
            .ok_or_else(|| failure(OrdinaryStage::WearSave, StoreError::InvalidRecord))?
            .clone();
        match store.save_ordinary3_wear(&result.state.snapshot, &physical, entropy, clock()) {
            Ok((saved, packets)) => {
                result.state.snapshot = saved.snapshot;
                if !packets.is_empty() {
                    result.state.character = crate::selection_switch::source_selected_runtime(
                        &result.state.snapshot,
                        &saved.character,
                    )
                    .map_err(|error| failure(OrdinaryStage::WearSave, error))?;
                    publish(result, OrdinaryStage::Wear14, packets, publisher)?;
                }
            }
            Err(error @ (StoreError::Unavailable | StoreError::RevisionConflict)) => {
                if story3150 {
                    // A failed wear save cannot establish a fully observed
                    // one-event consequence. The previous XP commit and
                    // published frames stand; terminate this connection.
                    return Err(failure(OrdinaryStage::WearSave, error));
                }
                result.caught.push(failure(OrdinaryStage::WearSave, error))
            }
            Err(error) => return Err(failure(OrdinaryStage::WearSave, error)),
        }
    }
    result.state.runtime = planned.runtime;
    if let Some(event_before) = event_before {
        require_one_event_commit_complete(&result.caught, &planned.packets)?;
        let physical = selected_authority(&result.state.snapshot, &result.state.character, false)
            .map_err(|error| failure(OrdinaryStage::Guard, error))?;
        crate::story3150_entry::record_event_after_commit(
            &event_before,
            &before,
            &original_runtime,
            &result.state.snapshot,
            &physical,
            &mut result.state.runtime,
            clock(),
        )
        .map_err(|error| failure(OrdinaryStage::Guard, error))?;
        let mut terminal = None;
        if let Some((candidate, ready_packet)) = crate::story3150_entry::plan_terminal_ready(
            &result.state.snapshot,
            &physical,
            &result.state.runtime,
            clock(),
            context.current_owner,
        )
        .map_err(|error| failure(OrdinaryStage::StoryReadySave, error))?
        {
            let prior = result.state.snapshot.clone();
            // A failed source-ready save cannot create a terminal witness.
            // Earlier committed XP/wear stand, rather than claim rollback.
            let saved = store
                .save_native_character_no_cera_delta_stage(&prior, &candidate)
                .map_err(|error| failure(OrdinaryStage::StoryReadySave, error))?;
            let proof = crate::story3150_entry::verify_terminal_saved(
                &prior,
                &physical,
                &result.state.runtime,
                &saved.snapshot,
                &saved.character,
                clock(),
                context.current_owner,
            )
            .map_err(|error| failure(OrdinaryStage::StoryReadySave, error))?;
            adopt(&mut result.state, saved);
            result.state.character = crate::selection_switch::source_selected_runtime(
                &result.state.snapshot,
                &result.state.character,
            )
            .map_err(|error| failure(OrdinaryStage::StoryReady561, error))?;
            publish(
                result,
                OrdinaryStage::StoryReady561,
                vec![ready_packet],
                publisher,
            )?;
            result.state.runtime.settlement_started = true;
            publish(
                result,
                OrdinaryStage::RoomClear,
                vec![EntryPacket {
                    class: 0,
                    opcode: 31,
                    body: vec![0],
                    compressed: false,
                }],
                publisher,
            )?;
            terminal = Some(proof);
        }
        let physical = selected_authority(&result.state.snapshot, &result.state.character, false)
            .map_err(|error| failure(OrdinaryStage::Guard, error))?;
        let (progress, packets) = story3150_progress_only(
            &result.state.snapshot,
            &physical,
            &before,
            &result.state.runtime,
            &result.state.adventure,
            context,
            clock(),
        )
        .map_err(|error| failure(OrdinaryStage::AdventurePublish, error))?;
        if event_progress.as_ref() != Some(&progress) {
            return Err(failure(
                OrdinaryStage::AdventurePublish,
                StoreError::InvalidRecord,
            ));
        }
        // The original N1337 exposes the old cache until after publication.
        if !packets.is_empty() {
            publish(result, OrdinaryStage::AdventurePublish, packets, publisher)?;
            result.state.adventure.progress = progress;
        }
        result.state.runtime.story3150_terminal = terminal;
        return Ok(());
    }
    if story3145 {
        let current = selected_authority(&result.state.snapshot, &result.state.character, false)
            .map_err(|error| failure(OrdinaryStage::StoryReadySave, error))?;
        if crate::story3145_combat::target_ready(
            &result.state.snapshot,
            &current,
            &result.state.runtime,
            context.current_owner,
        )
        .map_err(|error| failure(OrdinaryStage::StoryReadySave, error))?
        {
            let now = clock();
            if let Some((candidate, ready_packet)) = crate::story3145_ready::plan_ready(
                &result.state.snapshot,
                &current,
                &result.state.runtime,
                context.current_owner,
                now,
            )
            .map_err(|error| failure(OrdinaryStage::StoryReadySave, error))?
            {
                let saved = store
                    .save_native_character_no_cera_delta_stage(&result.state.snapshot, &candidate)
                    .map_err(|error| failure(OrdinaryStage::StoryReadySave, error))?;
                adopt(&mut result.state, saved);
                result.state.character = crate::selection_switch::source_selected_runtime(
                    &result.state.snapshot,
                    &result.state.character,
                )
                .map_err(|error| failure(OrdinaryStage::StoryReady561, error))?;
                publish(
                    result,
                    OrdinaryStage::StoryReady561,
                    vec![ready_packet],
                    publisher,
                )?;
            }
            let current =
                selected_authority(&result.state.snapshot, &result.state.character, false)
                    .map_err(|error| failure(OrdinaryStage::StoryReadySave, error))?;
            // Only after the actual independent persisted objective is ready
            // can the original target clear be opened; this is not hand-in.
            if current
                .state()
                .map_err(|error| failure(OrdinaryStage::StoryReadySave, error))?
                .get("wisdom_map_ready")
                .and_then(|value| value.get("3145"))
                .and_then(Value::as_bool)
                != Some(true)
            {
                return Err(failure(
                    OrdinaryStage::StoryReadySave,
                    StoreError::InvalidRecord,
                ));
            }
            result.state.runtime.settlement_started = true;
            publish(
                result,
                OrdinaryStage::RoomClear,
                vec![EntryPacket {
                    class: 0,
                    opcode: 31,
                    body: vec![0],
                    compressed: false,
                }],
                publisher,
            )?;
        }
    }
    if story3146 {
        let current = selected_authority(&result.state.snapshot, &result.state.character, false)
            .map_err(|error| failure(OrdinaryStage::StoryReadySave, error))?;
        if let Some(proof) = crate::story3146_combat::verify_target_clear(
            &result.state.snapshot,
            &current,
            &result.state.runtime,
            context.current_owner,
        )
        .map_err(|error| failure(OrdinaryStage::StoryReadySave, error))?
        {
            let now = clock();
            if let Some((candidate, ready_packets)) = crate::story3146_map_step::plan_3054(
                &proof,
                &result.state.snapshot,
                &current,
                &result.state.runtime,
                context.current_owner,
                now,
            )
            .map_err(|error| failure(OrdinaryStage::StoryReadySave, error))?
            {
                match store
                    .save_native_character_no_cera_delta_stage(&result.state.snapshot, &candidate)
                {
                    Ok(saved) => {
                        adopt(&mut result.state, saved);
                        result.state.character = crate::selection_switch::source_selected_runtime(
                            &result.state.snapshot,
                            &result.state.character,
                        )
                        .map_err(|error| failure(OrdinaryStage::StoryReady561, error))?;
                        let persisted = selected_authority(
                            &result.state.snapshot,
                            &result.state.character,
                            false,
                        )
                        .map_err(|error| failure(OrdinaryStage::StoryReadySave, error))?;
                        let state = persisted
                            .state()
                            .map_err(|error| failure(OrdinaryStage::StoryReadySave, error))?;
                        // Only the actually saved source child completion can
                        // publish the parent-ready notices and original clear.
                        // The parent remains active for its separate hand-in.
                        let previous = current
                            .state()
                            .map_err(|error| failure(OrdinaryStage::StoryReadySave, error))?;
                        if persisted != candidate
                            || state["accepted_quests"] != serde_json::json!([3146])
                            || state["completed_quests"]
                                != serde_json::json!([3145, 4873, 3157, 3054])
                            || state["story_clear_entry"] != previous["story_clear_entry"]
                            || state["dungeon_reward_receipts"]
                                != previous["dungeon_reward_receipts"]
                        {
                            return Err(failure(
                                OrdinaryStage::StoryReadySave,
                                StoreError::InvalidRecord,
                            ));
                        }
                        result.state.runtime.accepted_quests = vec![3146];
                        publish(
                            result,
                            OrdinaryStage::StoryReady561,
                            ready_packets,
                            publisher,
                        )?;
                        result.state.runtime.settlement_started = true;
                        publish(
                            result,
                            OrdinaryStage::RoomClear,
                            vec![EntryPacket {
                                class: 0,
                                opcode: 31,
                                body: vec![0],
                                compressed: false,
                            }],
                            publisher,
                        )?;
                        let terminal = proof
                            .into_post_terminal(
                                &result.state.snapshot,
                                &persisted,
                                &result.state.runtime,
                                context.current_owner,
                            )
                            .map_err(|error| failure(OrdinaryStage::StoryReadySave, error))?;
                        result.state.runtime.story3146_terminal = Some(terminal);
                    }
                    // The original FinishMapStep can fail without adopting
                    // its candidate. Preserve the already committed kill/XP
                    // and do not send task-ready or room-clear success.
                    Err(error @ (StoreError::RevisionConflict | StoreError::Unavailable)) => {
                        result
                            .caught
                            .push(failure(OrdinaryStage::StoryReadySave, error));
                    }
                    Err(error) => return Err(failure(OrdinaryStage::StoryReadySave, error)),
                }
            }
        }
    }
    if story3147 {
        let current = selected_authority(&result.state.snapshot, &result.state.character, false)
            .map_err(|error| failure(OrdinaryStage::StoryReadySave, error))?;
        if let Some(proof) = crate::story3147_combat::verify_target_clear(
            &result.state.snapshot,
            &current,
            &result.state.runtime,
            context.current_owner,
        )
        .map_err(|error| failure(OrdinaryStage::StoryReadySave, error))?
        {
            if let Some((candidate, ready_packet)) = crate::story3147_ready::plan_ready(
                &proof,
                &result.state.snapshot,
                &current,
                &result.state.runtime,
                context.current_owner,
                clock(),
            )
            .map_err(|error| failure(OrdinaryStage::StoryReadySave, error))?
            {
                let before_revision = result.state.snapshot.revision;
                match store
                    .save_native_character_no_cera_delta_stage(&result.state.snapshot, &candidate)
                {
                    Ok(saved) => {
                        adopt(&mut result.state, saved);
                        result.state.character = crate::selection_switch::source_selected_runtime(
                            &result.state.snapshot,
                            &result.state.character,
                        )
                        .map_err(|error| failure(OrdinaryStage::StoryReady561, error))?;
                        let persisted = selected_authority(
                            &result.state.snapshot,
                            &result.state.character,
                            false,
                        )
                        .map_err(|error| failure(OrdinaryStage::StoryReadySave, error))?;
                        if before_revision.checked_add(1) != Some(result.state.snapshot.revision)
                            || persisted != candidate
                            || !crate::story3147_ready::ready_transition_observed(
                                &current, &persisted,
                            )
                            .map_err(|error| failure(OrdinaryStage::StoryReadySave, error))?
                        {
                            return Err(failure(
                                OrdinaryStage::StoryReadySave,
                                StoreError::InvalidRecord,
                            ));
                        }
                        publish(
                            result,
                            OrdinaryStage::StoryReady561,
                            vec![ready_packet],
                            publisher,
                        )?;
                        result.state.runtime.settlement_started = true;
                        publish(
                            result,
                            OrdinaryStage::RoomClear,
                            vec![EntryPacket {
                                class: 0,
                                opcode: 31,
                                body: vec![0],
                                compressed: false,
                            }],
                            publisher,
                        )?;
                        let terminal = proof
                            .into_post_terminal(
                                &result.state.snapshot,
                                &persisted,
                                &result.state.runtime,
                                context.current_owner,
                            )
                            .map_err(|error| failure(OrdinaryStage::StoryReadySave, error))?;
                        result.state.runtime.story3147_terminal = Some(terminal);
                    }
                    Err(error @ (StoreError::Unavailable | StoreError::RevisionConflict)) => {
                        result
                            .caught
                            .push(failure(OrdinaryStage::StoryReadySave, error));
                    }
                    Err(error) => return Err(failure(OrdinaryStage::StoryReadySave, error)),
                }
            }
        }
    }
    if story3148 {
        let current = selected_authority(&result.state.snapshot, &result.state.character, false)
            .map_err(|error| failure(OrdinaryStage::StoryReadySave, error))?;
        if let Some(proof) = crate::story3148_combat::verify_target_clear(
            &result.state.snapshot,
            &current,
            &result.state.runtime,
            context.current_owner,
        )
        .map_err(|error| failure(OrdinaryStage::StoryReadySave, error))?
        {
            if let Some((candidate, ready_packet)) = crate::story3148_ready::plan_ready(
                &proof,
                &result.state.snapshot,
                &current,
                &result.state.runtime,
                context.current_owner,
                clock(),
            )
            .map_err(|error| failure(OrdinaryStage::StoryReadySave, error))?
            {
                let before_revision = result.state.snapshot.revision;
                match store
                    .save_native_character_no_cera_delta_stage(&result.state.snapshot, &candidate)
                {
                    Ok(saved) => {
                        adopt(&mut result.state, saved);
                        result.state.character = crate::selection_switch::source_selected_runtime(
                            &result.state.snapshot,
                            &result.state.character,
                        )
                        .map_err(|error| failure(OrdinaryStage::StoryReady561, error))?;
                        let persisted = selected_authority(
                            &result.state.snapshot,
                            &result.state.character,
                            false,
                        )
                        .map_err(|error| failure(OrdinaryStage::StoryReadySave, error))?;
                        if before_revision.checked_add(1) != Some(result.state.snapshot.revision)
                            || persisted != candidate
                            || !crate::story3148_ready::ready_transition_observed(
                                &current, &persisted,
                            )
                            .map_err(|error| failure(OrdinaryStage::StoryReadySave, error))?
                        {
                            return Err(failure(
                                OrdinaryStage::StoryReadySave,
                                StoreError::InvalidRecord,
                            ));
                        }
                        publish(
                            result,
                            OrdinaryStage::StoryReady561,
                            vec![ready_packet],
                            publisher,
                        )?;
                        result.state.runtime.settlement_started = true;
                        publish(
                            result,
                            OrdinaryStage::RoomClear,
                            vec![EntryPacket {
                                class: 0,
                                opcode: 31,
                                body: vec![0],
                                compressed: false,
                            }],
                            publisher,
                        )?;
                        let terminal = proof
                            .into_post_terminal(
                                &result.state.snapshot,
                                &persisted,
                                &result.state.runtime,
                                context.current_owner,
                            )
                            .map_err(|error| failure(OrdinaryStage::StoryReadySave, error))?;
                        result.state.runtime.story3148_terminal = Some(terminal);
                    }
                    Err(error @ (StoreError::Unavailable | StoreError::RevisionConflict)) => {
                        result
                            .caught
                            .push(failure(OrdinaryStage::StoryReadySave, error));
                    }
                    Err(error) => return Err(failure(OrdinaryStage::StoryReadySave, error)),
                }
            }
        }
    }
    if story3149 {
        let current = selected_authority(&result.state.snapshot, &result.state.character, false)
            .map_err(|error| failure(OrdinaryStage::StoryReadySave, error))?;
        if let Some(proof) = crate::story3149_combat::verify_target_clear(
            &result.state.snapshot,
            &current,
            &result.state.runtime,
            context.current_owner,
        )
        .map_err(|error| failure(OrdinaryStage::StoryReadySave, error))?
        {
            if let Some((candidate, ready_packet)) = crate::story3149_ready::plan_ready(
                &proof,
                &result.state.snapshot,
                &current,
                &result.state.runtime,
                context.current_owner,
                clock(),
            )
            .map_err(|error| failure(OrdinaryStage::StoryReadySave, error))?
            {
                let before_revision = result.state.snapshot.revision;
                match store
                    .save_native_character_no_cera_delta_stage(&result.state.snapshot, &candidate)
                {
                    Ok(saved) => {
                        adopt(&mut result.state, saved);
                        result.state.character = crate::selection_switch::source_selected_runtime(
                            &result.state.snapshot,
                            &result.state.character,
                        )
                        .map_err(|error| failure(OrdinaryStage::StoryReady561, error))?;
                        let persisted = selected_authority(
                            &result.state.snapshot,
                            &result.state.character,
                            false,
                        )
                        .map_err(|error| failure(OrdinaryStage::StoryReadySave, error))?;
                        if before_revision.checked_add(1) != Some(result.state.snapshot.revision)
                            || persisted != candidate
                            || !crate::story3149_ready::ready_transition_observed(
                                &current, &persisted,
                            )
                            .map_err(|error| failure(OrdinaryStage::StoryReadySave, error))?
                        {
                            return Err(failure(
                                OrdinaryStage::StoryReadySave,
                                StoreError::InvalidRecord,
                            ));
                        }
                        publish(
                            result,
                            OrdinaryStage::StoryReady561,
                            vec![ready_packet],
                            publisher,
                        )?;
                        result.state.runtime.settlement_started = true;
                        publish(
                            result,
                            OrdinaryStage::RoomClear,
                            vec![EntryPacket {
                                class: 0,
                                opcode: 31,
                                body: vec![0],
                                compressed: false,
                            }],
                            publisher,
                        )?;
                        let terminal = proof
                            .into_post_terminal(
                                &result.state.snapshot,
                                &persisted,
                                &result.state.runtime,
                                context.current_owner,
                            )
                            .map_err(|error| failure(OrdinaryStage::StoryReadySave, error))?;
                        result.state.runtime.story3149_terminal = Some(terminal);
                    }
                    Err(error @ (StoreError::Unavailable | StoreError::RevisionConflict)) => {
                        result
                            .caught
                            .push(failure(OrdinaryStage::StoryReadySave, error));
                    }
                    Err(error) => return Err(failure(OrdinaryStage::StoryReadySave, error)),
                }
            }
        }
    }
    if !planned.packets.is_empty() {
        publish(result, OrdinaryStage::RoomClear, planned.packets, publisher)?;
    }
    Ok(())
}

/// Existing source physical pickup pipeline, separately scoped so it never
/// reconstitutes a current ground flag from an untrusted historical receipt.
fn pickup_story3146<P, C>(
    store: &NativeMysqlStore,
    result: &mut OrdinarySessionResult,
    context: &OrdinaryCommandContext<'_>,
    clock: &mut C,
    publisher: &mut P,
) -> Result<(), OrdinaryServiceFault>
where
    P: FnMut(OrdinaryPublication) -> Result<(), StoreError>,
    C: FnMut() -> i64,
{
    let row = selected_authority(&result.state.snapshot, &result.state.character, false)
        .map_err(|error| failure(OrdinaryStage::Guard, error))?;
    let original = result.state.runtime.clone();
    let planning = OrdinaryPickupContext {
        runtime: &original,
        current_owner: context.current_owner,
        now: clock(),
        journey_visible: context.journey_visible,
        pickup_rules: context.pickup_rules,
        store_ok: true,
    };
    let mut plan = crate::ordinary3_pickup::plan43_story3146_grant(
        &result.state.snapshot,
        &row,
        context.body,
        &planning,
    )
    .map_err(|error| failure(OrdinaryStage::Guard, error))?;
    if let Some(candidate) = plan.candidate.as_ref() {
        let key = u32::from_le_bytes(
            context
                .body
                .get(..4)
                .ok_or_else(|| failure(OrdinaryStage::Guard, StoreError::InvalidRecord))?
                .try_into()
                .map_err(|_| failure(OrdinaryStage::Guard, StoreError::InvalidRecord))?,
        );
        if !plan
            .packets
            .iter()
            .any(|packet| packet.class == 1 && packet.opcode == 43 && packet.body == [1])
            || plan
                .packets
                .iter()
                .any(|packet| packet.class == 1 && packet.opcode == 43 && packet.body != [1])
        {
            return Err(failure(
                OrdinaryStage::PickupSave,
                StoreError::InvalidRecord,
            ));
        }
        crate::story3146_pickup::confirm_plan(
            &result.state.snapshot,
            &row,
            &original,
            context.current_owner,
            key,
            candidate,
            &plan.runtime,
        )
        .map_err(|error| failure(OrdinaryStage::PickupSave, error))?;
        let globals = plan
            .candidate_globals
            .as_ref()
            .ok_or_else(|| failure(OrdinaryStage::PickupSave, StoreError::InvalidRecord))?;
        match store.save_ordinary3_pickup(&result.state.snapshot, candidate, globals) {
            Ok(saved) => {
                let ledger = crate::story3146_pickup::confirm_saved(
                    &result.state.snapshot,
                    &row,
                    &original,
                    context.current_owner,
                    key,
                    &saved.snapshot,
                    candidate,
                    &plan.runtime,
                )
                .map_err(|error| failure(OrdinaryStage::PickupSave, error))?;
                adopt(&mut result.state, saved);
                result.state.character = crate::selection_switch::source_selected_runtime(
                    &result.state.snapshot,
                    &result.state.character,
                )
                .map_err(|error| failure(OrdinaryStage::PickupSave, error))?;
                plan.runtime.story3146_pickup_ledger = Some(ledger);
            }
            Err(error @ (StoreError::Unavailable | StoreError::RevisionConflict)) => {
                result
                    .caught
                    .push(failure(OrdinaryStage::PickupSave, error));
                plan = crate::ordinary3_pickup::plan43_story3146_grant(
                    &result.state.snapshot,
                    &row,
                    context.body,
                    &OrdinaryPickupContext {
                        store_ok: false,
                        ..planning
                    },
                )
                .map_err(|error| failure(OrdinaryStage::Guard, error))?;
            }
            Err(error) => return Err(failure(OrdinaryStage::PickupSave, error)),
        }
    }
    // The verified narrow original profile has no independently enabled
    // Journey pickup document. Do not enqueue a fact beyond this scope.
    result.state.runtime = plan.runtime;
    publish(result, OrdinaryStage::PickedAdopted, Vec::new(), publisher)?;
    publish(result, OrdinaryStage::Core43, plan.packets, publisher)
}

/// Separate original same-entry 3147 pickup stage; no historical replay restoration.
fn pickup_story3147<P, C>(
    store: &NativeMysqlStore,
    result: &mut OrdinarySessionResult,
    context: &OrdinaryCommandContext<'_>,
    clock: &mut C,
    publisher: &mut P,
) -> Result<(), OrdinaryServiceFault>
where
    P: FnMut(OrdinaryPublication) -> Result<(), StoreError>,
    C: FnMut() -> i64,
{
    let row = selected_authority(&result.state.snapshot, &result.state.character, false)
        .map_err(|error| failure(OrdinaryStage::Guard, error))?;
    let original = result.state.runtime.clone();
    let planning = OrdinaryPickupContext {
        runtime: &original,
        current_owner: context.current_owner,
        now: clock(),
        journey_visible: context.journey_visible,
        pickup_rules: context.pickup_rules,
        store_ok: true,
    };
    let mut plan = crate::ordinary3_pickup::plan43_story3147_grant(
        &result.state.snapshot,
        &row,
        context.body,
        &planning,
    )
    .map_err(|error| failure(OrdinaryStage::Guard, error))?;
    if let Some(candidate) = plan.candidate.as_ref() {
        let key = u32::from_le_bytes(
            context
                .body
                .get(..4)
                .ok_or_else(|| failure(OrdinaryStage::Guard, StoreError::InvalidRecord))?
                .try_into()
                .map_err(|_| failure(OrdinaryStage::Guard, StoreError::InvalidRecord))?,
        );
        if !plan
            .packets
            .iter()
            .any(|packet| packet.class == 1 && packet.opcode == 43 && packet.body == [1])
            || plan
                .packets
                .iter()
                .any(|packet| packet.class == 1 && packet.opcode == 43 && packet.body != [1])
        {
            return Err(failure(
                OrdinaryStage::PickupSave,
                StoreError::InvalidRecord,
            ));
        }
        crate::story3147_pickup::confirm_plan(
            &result.state.snapshot,
            &row,
            &original,
            context.current_owner,
            key,
            candidate,
            &plan.runtime,
        )
        .map_err(|error| failure(OrdinaryStage::PickupSave, error))?;
        let globals = plan
            .candidate_globals
            .as_ref()
            .ok_or_else(|| failure(OrdinaryStage::PickupSave, StoreError::InvalidRecord))?;
        match store.save_ordinary3_pickup(&result.state.snapshot, candidate, globals) {
            Ok(saved) => {
                let ledger = crate::story3147_pickup::confirm_saved(
                    &result.state.snapshot,
                    &row,
                    &original,
                    context.current_owner,
                    key,
                    &saved.snapshot,
                    candidate,
                    &plan.runtime,
                )
                .map_err(|error| failure(OrdinaryStage::PickupSave, error))?;
                adopt(&mut result.state, saved);
                result.state.character = crate::selection_switch::source_selected_runtime(
                    &result.state.snapshot,
                    &result.state.character,
                )
                .map_err(|error| failure(OrdinaryStage::PickupSave, error))?;
                plan.runtime.story3147_pickup_ledger = Some(ledger);
            }
            Err(error @ (StoreError::Unavailable | StoreError::RevisionConflict)) => {
                result
                    .caught
                    .push(failure(OrdinaryStage::PickupSave, error));
                plan = crate::ordinary3_pickup::plan43_story3147_grant(
                    &result.state.snapshot,
                    &row,
                    context.body,
                    &OrdinaryPickupContext {
                        store_ok: false,
                        ..planning
                    },
                )
                .map_err(|error| failure(OrdinaryStage::Guard, error))?;
            }
            Err(error) => return Err(failure(OrdinaryStage::PickupSave, error)),
        }
    }
    // The verified narrow original profile has no independently enabled
    // Journey pickup document. Do not enqueue a fact beyond this scope.
    result.state.runtime = plan.runtime;
    publish(result, OrdinaryStage::PickedAdopted, Vec::new(), publisher)?;
    publish(result, OrdinaryStage::Core43, plan.packets, publisher)
}

/// Separate original same-entry 3148 pickup stage; no historical replay restoration.
fn pickup_story3148<P, C>(
    store: &NativeMysqlStore,
    result: &mut OrdinarySessionResult,
    context: &OrdinaryCommandContext<'_>,
    clock: &mut C,
    publisher: &mut P,
) -> Result<(), OrdinaryServiceFault>
where
    P: FnMut(OrdinaryPublication) -> Result<(), StoreError>,
    C: FnMut() -> i64,
{
    let row = selected_authority(&result.state.snapshot, &result.state.character, false)
        .map_err(|error| failure(OrdinaryStage::Guard, error))?;
    let original = result.state.runtime.clone();
    let planning = OrdinaryPickupContext {
        runtime: &original,
        current_owner: context.current_owner,
        now: clock(),
        journey_visible: context.journey_visible,
        pickup_rules: context.pickup_rules,
        store_ok: true,
    };
    let mut plan = crate::ordinary3_pickup::plan43_story3148_grant(
        &result.state.snapshot,
        &row,
        context.body,
        &planning,
    )
    .map_err(|error| failure(OrdinaryStage::Guard, error))?;
    if let Some(candidate) = plan.candidate.as_ref() {
        let key = u32::from_le_bytes(
            context
                .body
                .get(..4)
                .ok_or_else(|| failure(OrdinaryStage::Guard, StoreError::InvalidRecord))?
                .try_into()
                .map_err(|_| failure(OrdinaryStage::Guard, StoreError::InvalidRecord))?,
        );
        if !plan
            .packets
            .iter()
            .any(|packet| packet.class == 1 && packet.opcode == 43 && packet.body == [1])
            || plan
                .packets
                .iter()
                .any(|packet| packet.class == 1 && packet.opcode == 43 && packet.body != [1])
        {
            return Err(failure(
                OrdinaryStage::PickupSave,
                StoreError::InvalidRecord,
            ));
        }
        crate::story3148_pickup::confirm_plan(
            &result.state.snapshot,
            &row,
            &original,
            context.current_owner,
            key,
            candidate,
            &plan.runtime,
        )
        .map_err(|error| failure(OrdinaryStage::PickupSave, error))?;
        let globals = plan
            .candidate_globals
            .as_ref()
            .ok_or_else(|| failure(OrdinaryStage::PickupSave, StoreError::InvalidRecord))?;
        match store.save_ordinary3_pickup(&result.state.snapshot, candidate, globals) {
            Ok(saved) => {
                let ledger = crate::story3148_pickup::confirm_saved(
                    &result.state.snapshot,
                    &row,
                    &original,
                    context.current_owner,
                    key,
                    &saved.snapshot,
                    candidate,
                    &plan.runtime,
                )
                .map_err(|error| failure(OrdinaryStage::PickupSave, error))?;
                adopt(&mut result.state, saved);
                result.state.character = crate::selection_switch::source_selected_runtime(
                    &result.state.snapshot,
                    &result.state.character,
                )
                .map_err(|error| failure(OrdinaryStage::PickupSave, error))?;
                plan.runtime.story3148_pickup_ledger = Some(ledger);
            }
            Err(error @ (StoreError::Unavailable | StoreError::RevisionConflict)) => {
                result
                    .caught
                    .push(failure(OrdinaryStage::PickupSave, error));
                plan = crate::ordinary3_pickup::plan43_story3148_grant(
                    &result.state.snapshot,
                    &row,
                    context.body,
                    &OrdinaryPickupContext {
                        store_ok: false,
                        ..planning
                    },
                )
                .map_err(|error| failure(OrdinaryStage::Guard, error))?;
            }
            Err(error) => return Err(failure(OrdinaryStage::PickupSave, error)),
        }
    }
    // The verified narrow original profile has no independently enabled
    // Journey pickup document. Do not enqueue a fact beyond this scope.
    result.state.runtime = plan.runtime;
    publish(result, OrdinaryStage::PickedAdopted, Vec::new(), publisher)?;
    publish(result, OrdinaryStage::Core43, plan.packets, publisher)
}

/// Separate original same-entry 3149 pickup stage; no historical replay restoration.
fn pickup_story3149<P, C>(
    store: &NativeMysqlStore,
    result: &mut OrdinarySessionResult,
    context: &OrdinaryCommandContext<'_>,
    clock: &mut C,
    publisher: &mut P,
) -> Result<(), OrdinaryServiceFault>
where
    P: FnMut(OrdinaryPublication) -> Result<(), StoreError>,
    C: FnMut() -> i64,
{
    let row = selected_authority(&result.state.snapshot, &result.state.character, false)
        .map_err(|error| failure(OrdinaryStage::Guard, error))?;
    let original = result.state.runtime.clone();
    let planning = OrdinaryPickupContext {
        runtime: &original,
        current_owner: context.current_owner,
        now: clock(),
        journey_visible: context.journey_visible,
        pickup_rules: context.pickup_rules,
        store_ok: true,
    };
    let mut plan = crate::ordinary3_pickup::plan43_story3149_grant(
        &result.state.snapshot,
        &row,
        context.body,
        &planning,
    )
    .map_err(|error| failure(OrdinaryStage::Guard, error))?;
    if let Some(candidate) = plan.candidate.as_ref() {
        let key = u32::from_le_bytes(
            context
                .body
                .get(..4)
                .ok_or_else(|| failure(OrdinaryStage::Guard, StoreError::InvalidRecord))?
                .try_into()
                .map_err(|_| failure(OrdinaryStage::Guard, StoreError::InvalidRecord))?,
        );
        if !plan
            .packets
            .iter()
            .any(|packet| packet.class == 1 && packet.opcode == 43 && packet.body == [1])
            || plan
                .packets
                .iter()
                .any(|packet| packet.class == 1 && packet.opcode == 43 && packet.body != [1])
        {
            return Err(failure(
                OrdinaryStage::PickupSave,
                StoreError::InvalidRecord,
            ));
        }
        crate::story3149_pickup::confirm_plan(
            &result.state.snapshot,
            &row,
            &original,
            context.current_owner,
            key,
            candidate,
            &plan.runtime,
        )
        .map_err(|error| failure(OrdinaryStage::PickupSave, error))?;
        let globals = plan
            .candidate_globals
            .as_ref()
            .ok_or_else(|| failure(OrdinaryStage::PickupSave, StoreError::InvalidRecord))?;
        match store.save_ordinary3_pickup(&result.state.snapshot, candidate, globals) {
            Ok(saved) => {
                let ledger = crate::story3149_pickup::confirm_saved(
                    &result.state.snapshot,
                    &row,
                    &original,
                    context.current_owner,
                    key,
                    &saved.snapshot,
                    candidate,
                    &plan.runtime,
                )
                .map_err(|error| failure(OrdinaryStage::PickupSave, error))?;
                adopt(&mut result.state, saved);
                result.state.character = crate::selection_switch::source_selected_runtime(
                    &result.state.snapshot,
                    &result.state.character,
                )
                .map_err(|error| failure(OrdinaryStage::PickupSave, error))?;
                plan.runtime.story3149_pickup_ledger = Some(ledger);
            }
            Err(error @ (StoreError::Unavailable | StoreError::RevisionConflict)) => {
                result
                    .caught
                    .push(failure(OrdinaryStage::PickupSave, error));
                plan = crate::ordinary3_pickup::plan43_story3149_grant(
                    &result.state.snapshot,
                    &row,
                    context.body,
                    &OrdinaryPickupContext {
                        store_ok: false,
                        ..planning
                    },
                )
                .map_err(|error| failure(OrdinaryStage::Guard, error))?;
            }
            Err(error) => return Err(failure(OrdinaryStage::PickupSave, error)),
        }
    }
    // The verified narrow original profile has no independently enabled
    // Journey pickup document. Do not enqueue a fact beyond this scope.
    result.state.runtime = plan.runtime;
    publish(result, OrdinaryStage::PickedAdopted, Vec::new(), publisher)?;
    publish(result, OrdinaryStage::Core43, plan.packets, publisher)
}

fn pickup<P, C>(
    store: &NativeMysqlStore,
    result: &mut OrdinarySessionResult,
    context: &OrdinaryCommandContext<'_>,
    clock: &mut C,
    publisher: &mut P,
    mut observed_options: Option<&mut dyn FnMut(i64) -> Result<String, StoreError>>,
) -> Result<(), OrdinaryServiceFault>
where
    P: FnMut(OrdinaryPublication) -> Result<(), StoreError>,
    C: FnMut() -> i64,
{
    let now = clock();
    let original_runtime = result.state.runtime.clone();
    let original_row = result.state.character.clone();
    // Commit's byte-string CAS is separate from combat formula admission.
    let selected_current = crate::ordinary3_card_session::selected_matches_current(
        &result.state.snapshot,
        &original_row,
    )
    .map_err(|error| failure(OrdinaryStage::Guard, error))?;
    let planning = OrdinaryPickupContext {
        runtime: &original_runtime,
        current_owner: context.current_owner,
        now,
        journey_visible: context.journey_visible,
        pickup_rules: context.pickup_rules,
        store_ok: selected_current,
    };
    let wisdom = original_runtime.dungeon_id == crate::wisdom_pillar::DUNGEON;
    let mut memo = std::collections::BTreeMap::<i64, String>::new();
    let mut entropy = |item| {
        if let Some(value) = memo.get(&item) {
            return Ok(value.clone());
        }
        let value = if let Some(source) = observed_options.as_mut() {
            source(item)?
        } else {
            crate::wisdom_pillar::pickup::myth_options(item, &mut TrustedLootRandom)?
        };
        memo.insert(item, value.clone());
        Ok(value)
    };
    let mut plan_for = |snapshot: &NativeAccountSnapshot,
                        row: &CharacterRecord,
                        body: &[u8],
                        planning: &OrdinaryPickupContext<'_>| {
        if wisdom {
            crate::ordinary3_pickup::plan43_wisdom_grant(
                snapshot,
                row,
                body,
                planning,
                &mut entropy,
            )
        } else {
            plan43_grant(snapshot, row, body, planning)
        }
    };
    let mut plan = plan_for(
        &result.state.snapshot,
        &original_row,
        context.body,
        &planning,
    )
    .map_err(|error| failure(OrdinaryStage::Guard, error))?;
    // GrantDungeonLoot's existing-receipt branch is a read of the current
    // authority, rather than a new grant guarded by the old StateJson CAS.
    if context.current_owner && context.body.len() >= 4 && original_runtime.phase == "Dungeon" {
        let key = u32::from_le_bytes(
            context.body[..4]
                .try_into()
                .map_err(|_| failure(OrdinaryStage::Guard, StoreError::InvalidRecord))?,
        );
        let receipt = format!("pickup:{}:{key}", original_runtime.dungeon_entered_at_ticks);
        let has_receipt = |row: &CharacterRecord| -> Result<bool, StoreError> {
            Ok(row
                .state()?
                .get("dungeon_reward_receipts")
                .and_then(Value::as_object)
                .is_some_and(|receipts| receipts.contains_key(&receipt)))
        };
        if let Some(drop) = original_runtime.ground_drops.get(&key)
            && !drop.picked
            && drop.map == original_runtime.map_id
            && has_receipt(&original_row).map_err(|error| failure(OrdinaryStage::Guard, error))?
        {
            let current = result
                .state
                .snapshot
                .characters
                .iter()
                .find(|row| row.id == original_row.id && row.account_id == original_row.account_id)
                .ok_or_else(|| failure(OrdinaryStage::Guard, StoreError::InvalidRecord))?;
            if !has_receipt(current).map_err(|error| failure(OrdinaryStage::Guard, error))? {
                plan.character = original_row.clone();
                plan.globals = result.state.snapshot.globals.clone();
                plan.runtime = original_runtime.clone();
                plan.candidate = None;
                plan.candidate_globals = None;
                plan.journey_item_trigger = None;
                plan.packets = vec![EntryPacket {
                    class: 1,
                    opcode: 43,
                    body: vec![0, 22, 0],
                    compressed: false,
                }];
            } else {
                let returned = crate::selection_switch::source_selected_runtime(
                    &result.state.snapshot,
                    current,
                )
                .map_err(|error| failure(OrdinaryStage::Guard, error))?;
                plan = plan_for(
                    &result.state.snapshot,
                    &returned,
                    context.body,
                    &OrdinaryPickupContext {
                        store_ok: true,
                        ..planning
                    },
                )
                .map_err(|error| failure(OrdinaryStage::Guard, error))?;
                if drop.item != 0 {
                    let previous = crate::period_inventory::effective_inventory(
                        &original_row
                            .state()
                            .map_err(|error| failure(OrdinaryStage::Guard, error))?,
                        now,
                    );
                    let returned_state = returned
                        .state()
                        .map_err(|error| failure(OrdinaryStage::Guard, error))?;
                    let granted =
                        crate::period_inventory::effective_inventory(&returned_state, now)
                            .into_iter()
                            .filter(|row| row.1 == drop.item && !previous.contains(row))
                            .collect::<Vec<_>>();
                    if let Some(first) = granted.first() {
                        let mut restored = original_runtime.clone();
                        let restored_drop =
                            restored.ground_drops.get_mut(&key).ok_or_else(|| {
                                failure(OrdinaryStage::Guard, StoreError::InvalidRecord)
                            })?;
                        restored_drop.picked = true;
                        restored_drop.slot = first.0;
                        plan = plan_for(
                            &result.state.snapshot,
                            &returned,
                            context.body,
                            &OrdinaryPickupContext {
                                runtime: &restored,
                                store_ok: true,
                                ..planning
                            },
                        )
                        .map_err(|error| failure(OrdinaryStage::Guard, error))?;
                        let at = plan
                            .packets
                            .iter()
                            .position(|p| p.class == 0 && p.opcode == 53)
                            .unwrap_or(plan.packets.len());
                        let mut tail = plan.packets.split_off(at);
                        for (slot, item, count) in granted {
                            let maximum = crate::repair_catalog::max_durability(
                                u32::try_from(item).map_err(|_| {
                                    failure(OrdinaryStage::Guard, StoreError::InvalidRecord)
                                })?,
                            )
                            .map_err(|error| failure(OrdinaryStage::Guard, error))?;
                            plan.packets.push(EntryPacket {
                                class: 0,
                                opcode: 14,
                                body: crate::ordinary3_pickup::item_update(
                                    &returned_state,
                                    slot,
                                    item,
                                    count,
                                    maximum,
                                )
                                .map_err(|error| failure(OrdinaryStage::Guard, error))?,
                                compressed: false,
                            });
                        }
                        plan.packets.append(&mut tail);
                        plan.journey_item_trigger = Some(drop.item);
                    }
                }
                if plan.candidate.is_some() {
                    return Err(failure(OrdinaryStage::Guard, StoreError::InvalidRecord));
                }
                if drop.item == 0
                    && drop.count > 0
                    && crate::ordinary3_pickup::wallet(
                        &returned
                            .state()
                            .map_err(|error| failure(OrdinaryStage::Guard, error))?,
                        "gold",
                    ) > crate::ordinary3_pickup::wallet(
                        &original_row
                            .state()
                            .map_err(|error| failure(OrdinaryStage::Guard, error))?,
                        "gold",
                    )
                {
                    plan.journey_item_trigger = Some(0);
                }
                result.state.character = returned;
            }
        }
    }
    if let Some(candidate) = plan.candidate.as_ref()
        && selected_current
    {
        match store.save_ordinary3_pickup(
            &result.state.snapshot,
            candidate,
            plan.candidate_globals
                .as_ref()
                .ok_or_else(|| failure(OrdinaryStage::PickupSave, StoreError::InvalidRecord))?,
        ) {
            Ok(saved) => {
                adopt(&mut result.state, saved);
                result.state.character = crate::selection_switch::source_selected_runtime(
                    &result.state.snapshot,
                    &result.state.character,
                )
                .map_err(|error| failure(OrdinaryStage::PickupSave, error))?;
            }
            Err(error @ (StoreError::Unavailable | StoreError::RevisionConflict)) => {
                result
                    .caught
                    .push(failure(OrdinaryStage::PickupSave, error));
                plan = plan_for(
                    &result.state.snapshot,
                    &original_row,
                    context.body,
                    &OrdinaryPickupContext {
                        store_ok: false,
                        ..planning
                    },
                )
                .map_err(|error| failure(OrdinaryStage::PickupSave, error))?;
            }
            Err(error) => return Err(failure(OrdinaryStage::PickupSave, error)),
        }
    }
    result.state.runtime = plan.runtime;
    publish(result, OrdinaryStage::PickedAdopted, Vec::new(), publisher)?;
    if let Some(item) = plan.journey_item_trigger
        && context.current_owner
        && context.journey_visible
        && result.state.runtime.dungeon_entered_at_ticks != 0
        && (item == 0
            || NativeJourneyCatalog::pinned()
                .map_err(|error| failure(OrdinaryStage::JourneyLoad, error))?
                .equipment(item)
                .0
                >= 0)
    {
        initialize_auction_cache(store, &mut result.state)
            .map_err(|error| failure(OrdinaryStage::JourneyLoad, error))?;
        let cached = result
            .state
            .auction
            .as_ref()
            .ok_or_else(|| failure(OrdinaryStage::JourneyLoad, StoreError::InvalidRecord))?;
        let ctx = JourneyContext {
            owner: &result.state.character.account_id,
            selected: true,
            current_owner: true,
            visible389: true,
            entered: true,
            forest: false,
            count: 1,
            shown: result.state.journey_shown.as_ref(),
        };
        let change = NativeJourneyCatalog::pinned()
            .map_err(|error| failure(OrdinaryStage::JourneyLoad, error))?
            .plan_fact(
                cached.document.as_ref(),
                &result.state.character,
                &ctx,
                JourneyFact::Pickup(item),
                clock(),
            )
            .map_err(|error| failure(OrdinaryStage::JourneyLoad, error))?;
        if let Some(change) = change {
            match store.commit_journey(cached, change) {
                Ok(saved) => {
                    result.state.auction = Some(saved.document);
                    result.state.journey_shown = saved.shown;
                }
                Err(error) => result
                    .caught
                    .push(failure(OrdinaryStage::JourneySave, error)),
            }
        }
    }
    publish(result, OrdinaryStage::Core43, plan.packets, publisher)
}

/// Wisdom's original ground grant uses the same receipt, raw CAS, independent
/// Journey document and publication stages. No ordinary-dungeon identity is
/// substituted. The caller owns the common full-Dispatch suffix.
pub fn execute_wisdom_pickup_core(
    store: &NativeMysqlStore,
    state: OrdinarySessionState,
    context: &OrdinaryCommandContext<'_>,
    mut clock: impl FnMut() -> i64,
    mut publisher: impl FnMut(OrdinaryPublication) -> Result<(), StoreError>,
) -> OrdinarySessionResult {
    wisdom_pickup_core(store, state, context, &mut clock, &mut publisher, None)
}
/// Trusted actual-Source entropy only; production always calls the function
/// above and owns the system draws. This cannot supply stored role/world data.
pub fn execute_wisdom_pickup_core_observed(
    store: &NativeMysqlStore,
    state: OrdinarySessionState,
    context: &OrdinaryCommandContext<'_>,
    mut clock: impl FnMut() -> i64,
    mut publisher: impl FnMut(OrdinaryPublication) -> Result<(), StoreError>,
    options: &mut dyn FnMut(i64) -> Result<String, StoreError>,
) -> OrdinarySessionResult {
    wisdom_pickup_core(
        store,
        state,
        context,
        &mut clock,
        &mut publisher,
        Some(options),
    )
}
fn wisdom_pickup_core(
    store: &NativeMysqlStore,
    state: OrdinarySessionState,
    context: &OrdinaryCommandContext<'_>,
    clock: &mut impl FnMut() -> i64,
    publisher: &mut impl FnMut(OrdinaryPublication) -> Result<(), StoreError>,
    options: Option<&mut dyn FnMut(i64) -> Result<String, StoreError>>,
) -> OrdinarySessionResult {
    let mut result = OrdinarySessionResult {
        state,
        close_transport: false,
        failure: None,
        caught: Vec::new(),
    };
    let outcome = if context.opcode != 43
        || result.state.runtime.dungeon_id != crate::wisdom_pillar::DUNGEON
        || result.state.runtime.wisdom.is_none()
    {
        Err(failure(OrdinaryStage::Guard, StoreError::InvalidRecord))
    } else {
        pickup(store, &mut result, context, clock, publisher, options)
    };
    if let Err(error) = outcome {
        result.close_transport = true;
        result.failure = Some(error);
    }
    result
}

/// Common original full-Dispatch suffix after a normally completed core. The
/// caller retains its own early publications and independent core SQL saves.
pub fn finish_core<P, C>(
    store: &NativeMysqlStore,
    result: &mut OrdinarySessionResult,
    before: &CharacterRecord,
    context: &OrdinaryCommandContext<'_>,
    clock: &mut C,
    publisher: &mut P,
) -> Result<(), OrdinaryServiceFault>
where
    P: FnMut(OrdinaryPublication) -> Result<(), StoreError>,
    C: FnMut() -> i64,
{
    if before.level < 100 && result.state.character.level >= 100 {
        mail(store, result, clock, publisher)?;
    }
    if let Some(packet) = expert_level_packet(before, &result.state.character)
        .map_err(|error| failure(OrdinaryStage::Expert205, error))?
    {
        publish(result, OrdinaryStage::Expert205, vec![packet], publisher)?;
    }
    let now = clock();
    if context.arad_refresh_at > 0 && now >= context.arad_refresh_at {
        return Err(failure(
            OrdinaryStage::AdventureSave,
            StoreError::InvalidRecord,
        ));
    }
    if result.state.adventure.day
        < crate::journey::service_day(now).map_err(|e| failure(OrdinaryStage::AdventureSave, e))?
        && result.state.adventure.owner == result.state.character.id
        && before.id == result.state.character.id
    {
        let row = result.state.character.clone();
        let mut day = crate::adventure_day::DayState {
            snapshot: result.state.snapshot.clone(),
            cache: result.state.adventure.clone(),
        };
        let outcome =
            crate::adventure_day::refresh(store, &mut day, &row, now, |stage, state, packets| {
                result.state.snapshot = state.snapshot.clone();
                result.state.adventure = state.cache.clone();
                publisher(OrdinaryPublication {
                    stage: OrdinaryStage::AdventureDay(stage),
                    state: result.state.clone(),
                    packets: packets
                        .iter()
                        .map(|p| EntryPacket {
                            class: p.class,
                            opcode: p.opcode,
                            body: p.body.clone(),
                            compressed: p.compressed,
                        })
                        .collect(),
                })
            });
        result.state.snapshot = day.snapshot;
        result.state.adventure = day.cache;
        outcome.map_err(|e| failure(OrdinaryStage::AdventureDay(e.stage), e.error))?;
        return Ok(());
    }
    if !crate::ordinary3_network::adventure_sync_needed(
        before,
        &result.state.character,
        &result.state.adventure,
        context.opcode,
        now,
    )
    .map_err(|error| failure(OrdinaryStage::AdventureSave, error))?
    {
        return Ok(());
    }
    let post = after_tutorial_command(
        &result.state.snapshot,
        &result.state.character,
        &AdventureCommandContext {
            before,
            runtime: &result.state.runtime,
            cache: &result.state.adventure,
            now,
            guild: context.guild,
        },
    )
    .map_err(|error| failure(OrdinaryStage::AdventureSave, error))?;
    let physical = result
        .state
        .snapshot
        .characters
        .iter()
        .find(|row| row.id == result.state.character.id)
        .ok_or_else(|| failure(OrdinaryStage::AdventureSave, StoreError::InvalidRecord))?;
    let saved = store
        .save_ordinary3_adventure(&result.state.snapshot, physical, &post.globals)
        .map_err(|error| failure(OrdinaryStage::AdventureSave, error))?;
    // Account refresh never ApplyTicketRow's an unrelated fresh physical row
    // into Selected. A Lv100 result can retain its older gold-only projection.
    result.state.snapshot = saved.snapshot;
    let mut packets = post.packets.into_iter().peekable();
    result.state.adventure.mastery_level = post.cache.mastery_level;
    let mut challenges = Vec::new();
    while packets
        .peek()
        .is_some_and(|p| p.class == 0 && matches!(p.opcode, 1763 | 1765))
    {
        challenges.push(
            packets.next().ok_or_else(|| {
                failure(OrdinaryStage::AdventurePublish, StoreError::InvalidRecord)
            })?,
        );
    }
    if !challenges.is_empty() {
        // SyncAdventureChallenges installs its new list only after sending
        // every delta; its mastery guard is set before those notifications.
        publish(
            result,
            OrdinaryStage::AdventurePublish,
            challenges,
            publisher,
        )?;
    }
    result.state.adventure.challenges = post.cache.challenges.clone();
    for packet in packets {
        let progress = packet.class == 0 && packet.opcode == 1337;
        if packet.class == 0 && packet.opcode == 1331 {
            // RememberAdventure precedes profile1331; a changed-material N13
            // and a progress-only N1337 both expose the previous cached view.
            result.state.adventure.progress = post.cache.progress.clone();
        }
        publish(
            result,
            OrdinaryStage::AdventurePublish,
            vec![packet],
            publisher,
        )?;
        if progress {
            result.state.adventure.progress = post.cache.progress.clone();
        }
    }
    result.state.adventure = post.cache;
    Ok(())
}

fn mail<P, C>(
    store: &NativeMysqlStore,
    result: &mut OrdinarySessionResult,
    clock: &mut C,
    publisher: &mut P,
) -> Result<(), OrdinaryServiceFault>
where
    P: FnMut(OrdinaryPublication) -> Result<(), StoreError>,
    C: FnMut() -> i64,
{
    if result
        .state
        .character
        .state()
        .map_err(|error| failure(OrdinaryStage::MailLoad, error))?["level100_highest_mail_sent"]
        == true
    {
        return Ok(());
    }
    match initialize_auction_cache(store, &mut result.state) {
        Ok(()) => {}
        Err(StoreError::InvalidRecord) => {
            result
                .caught
                .push(failure(OrdinaryStage::MailLoad, StoreError::InvalidRecord));
            return Ok(());
        }
        Err(error) => return Err(failure(OrdinaryStage::MailLoad, error)),
    }
    let cached = result
        .state
        .auction
        .as_ref()
        .ok_or_else(|| failure(OrdinaryStage::MailLoad, StoreError::InvalidRecord))?;
    let plan =
        match prepare_level100_mail(cached.document.as_ref(), &result.state.character, clock()) {
            Ok(plan) => plan,
            Err(StoreError::InvalidRecord) => {
                result
                    .caught
                    .push(failure(OrdinaryStage::MailLoad, StoreError::InvalidRecord));
                return Ok(());
            }
            Err(error) => return Err(failure(OrdinaryStage::MailLoad, error)),
        };
    if plan.document.as_ref() != cached.document.as_ref() {
        let document = plan
            .document
            .ok_or_else(|| failure(OrdinaryStage::MailDocument, StoreError::InvalidRecord))?;
        match store.save_ordinary3_mail_document(cached, document) {
            Ok(saved) => result.state.auction = Some(saved),
            Err(error) => {
                result
                    .caught
                    .push(failure(OrdinaryStage::MailDocument, error));
                return Ok(());
            }
        }
    }
    if plan.character != result.state.character {
        match store.save_ordinary3_mail_marker(
            &result.state.snapshot,
            &result.state.character,
            &plan.character,
            clock(),
        ) {
            Ok(saved) => {
                adopt(&mut result.state, saved);
                result.state.runtime.accepted_quests = crate::quests::accepted_ids(
                    &result
                        .state
                        .character
                        .state()
                        .map_err(|error| failure(OrdinaryStage::MailMarker, error))?,
                )
                .map_err(|error| failure(OrdinaryStage::MailMarker, error))?;
            }
            Err(error @ (StoreError::Unavailable | StoreError::RevisionConflict)) => result
                .caught
                .push(failure(OrdinaryStage::MailMarker, error)),
            Err(error) => return Err(failure(OrdinaryStage::MailMarker, error)),
        }
    }
    if plan.notifications.created {
        publish(
            result,
            OrdinaryStage::Mail99,
            vec![EntryPacket {
                class: 0,
                opcode: 99,
                body: plan.notifications.after.to_le_bytes().to_vec(),
                compressed: false,
            }],
            publisher,
        )?;
    }
    Ok(())
}

#[cfg(test)]
mod scene_power_authority_tests {
    use super::*;
    use crate::store::AccountRecord;
    use serde_json::json;
    use std::collections::BTreeMap;

    #[test]
    fn source_scene_power_requires_current_server_roster_authority() {
        let row = CharacterRecord {
            id: 1,
            account_id: "isolated-power".to_owned(),
            slot: 0,
            name: "isolated".to_owned(),
            level: 86,
            job: 9,
            state_json: json!({"level":86,"gold":100,"inventory":[]}).to_string(),
            favorite_slot: 0,
            other: BTreeMap::new(),
        };
        let snapshot = NativeAccountSnapshot {
            revision: 1,
            globals: json!({
                "AccountFixedMaterials": {
                    "isolated-power":{"Version":1,"Revision":7,"Counts":[0,0,0,0,0,0,0,0,0,0,0,0]}
                }
            }),
            account: AccountRecord {
                id: row.account_id.clone(),
                created: 0,
                password_hash: None,
                other: BTreeMap::new(),
            },
            characters: vec![row.clone()],
        };
        let roster =
            crate::selection_session::RequestedRoster::from_physical(&snapshot, &row).unwrap();
        let token = ScenePowerAuthority {
            fixed_revision: roster.fixed_revision,
        };
        assert!(verify_scene_power_authority(&snapshot, &roster.row, Some(token)).unwrap());
        assert!(!verify_scene_power_authority(&snapshot, &roster.row, None).unwrap());
        assert!(
            !verify_scene_power_authority(
                &snapshot,
                &roster.row,
                Some(ScenePowerAuthority {
                    fixed_revision: Some(8),
                }),
            )
            .unwrap()
        );
        let mut stale = roster.row.clone();
        let mut state = stale.state().unwrap();
        state["gold"] = json!(101);
        stale.state_json = state.to_string();
        assert!(!verify_scene_power_authority(&snapshot, &stale, Some(token)).unwrap());
        let mut other = roster.row;
        other.account_id = "unselected".to_owned();
        assert!(!verify_scene_power_authority(&snapshot, &other, Some(token)).unwrap());
    }
}

#[cfg(test)]
mod synthetic_journey_restore_test {
    use super::{JourneyBook, restore_journey_kills};
    use crate::store::StoreError;
    use serde_json::{Value, json};

    fn synthetic_book(version: i64, today: i32, total: i64) -> Value {
        let mut progress = vec![0; 12];
        progress[1] = total;
        serde_json::to_value(JourneyBook {
            version,
            day: 4,
            week: 2,
            today_monsters: today,
            progress: Some(progress),
            ..JourneyBook::default()
        })
        .unwrap()
    }

    fn synthetic_run() -> Value {
        json!({
            "Day": 4,
            "Week": 2,
            "FromVersion": 5,
            "Version": 7,
            "Today": 12,
            "Total": 22
        })
    }

    fn synthetic_document() -> Value {
        json!({
            "Festivals": {
                "synthetic-a": {"Journey": synthetic_book(5, 10, 20)},
                "synthetic-b": {"Journey": synthetic_book(8, 30, 50)}
            },
            "SyntheticMetadata": "unchanged"
        })
    }

    #[test]
    fn recovery_matches_existing_owner_and_replays_once() {
        let mut document = synthetic_document();
        let other_before = document["Festivals"]["synthetic-b"].clone();
        let globals = json!({
            "JourneyKills": {
                "synthetic-a": synthetic_run(),
                "synthetic-missing": synthetic_run()
            }
        });

        restore_journey_kills(&globals, &mut document).unwrap();
        let restored = &document["Festivals"]["synthetic-a"]["Journey"];
        assert_eq!(restored["Version"], json!(7));
        assert_eq!(restored["TodayMonsters"], json!(12));
        assert_eq!(restored["Progress"][1], json!(22));
        assert_eq!(document["Festivals"]["synthetic-b"], other_before);
        assert!(
            !document["Festivals"]
                .as_object()
                .unwrap()
                .contains_key("synthetic-missing")
        );
        assert_eq!(document["SyntheticMetadata"], json!("unchanged"));

        let once = document.clone();
        restore_journey_kills(&globals, &mut document).unwrap();
        assert_eq!(document, once);
    }

    #[test]
    fn recovery_rejects_period_version_and_count_discontinuity() {
        let initial = synthetic_document();
        for (field, replacement) in [
            ("Day", json!(3)),
            ("Week", json!(1)),
            ("FromVersion", json!(6)),
            ("FromVersion", json!(-1)),
            ("Version", json!(5)),
            ("Version", json!(8)),
            ("Today", json!(11)),
            ("Today", json!(-1)),
            ("Total", json!(21)),
            ("Total", json!(-1)),
        ] {
            let mut run = synthetic_run();
            run[field] = replacement;
            let globals = json!({"JourneyKills": {"synthetic-a": run}});
            let mut document = initial.clone();
            restore_journey_kills(&globals, &mut document).unwrap();
            assert_eq!(document, initial, "rejected {field}");
        }
    }

    #[test]
    fn recovery_does_not_create_missing_books_or_normalize_invalid_input() {
        let globals = json!({"JourneyKills": {"synthetic-a": synthetic_run()}});
        for mut document in [
            json!({"Festivals": {}}),
            json!({"Festivals": {"synthetic-a": {"Journey": null}}}),
            json!({"Festivals": {"synthetic-a": {}}}),
        ] {
            let before = document.clone();
            restore_journey_kills(&globals, &mut document).unwrap();
            assert_eq!(document, before);
        }

        let mut document = synthetic_document();
        document["Festivals"]["synthetic-a"]["Journey"]["Progress"] = json!([0, 20]);
        let before = document.clone();
        restore_journey_kills(&globals, &mut document).unwrap();
        assert_eq!(document, before);

        let mut malformed = synthetic_run();
        malformed["Version"] = json!("invalid");
        let globals = json!({"JourneyKills": {"synthetic-a": malformed}});
        let mut document = synthetic_document();
        let before = document.clone();
        assert!(matches!(
            restore_journey_kills(&globals, &mut document),
            Err(StoreError::InvalidRecord)
        ));
        assert_eq!(document, before);
    }
}
