//! Source C4 saves and sends under the caller's command/world and auction
//! cache gates. Earlier commits/publications survive a later caught failure.
use crate::{
    adventure_session::AdventureSession,
    classic_jar::session::initialize_auction_cache as initialize_shared_auction_cache,
    guild::{GuildRuntime, NativeGuildEntry},
    mailbox::{TownMailbox, prepare_level100_mail, unread},
    room_loading::RoomRuntime,
    selection_packets::{self, SelectionPacketContext, SelectionPacketView, SelectionTailPart},
    selection_switch::{self, SelectionSaveFailure, SelectionStage, SelectionStagePlan},
    store::{
        CharacterRecord, JourneyDocument, NativeAccountSnapshot, NativeMysqlStore, StoreError,
    },
    town_entry::EntryPacket,
};
use serde_json::{Value, json};

#[derive(Clone)]
pub struct SelectionSessionState {
    pub snapshot: NativeAccountSnapshot,
    pub selected: Option<CharacterRecord>,
    pub runtime: RoomRuntime,
    pub adventure: Option<AdventureSession>,
    /// One server-wide auction cache. None alone permits the first SQL load.
    pub auction: Option<JourneyDocument>,
    pub guild_circles: Value,
    pub scene_guild: u32,
    pub scene_circle: u32,
    pub arad_refresh_at: i64,
    pub entry_quest_sync_pending: bool,
}
/// A native roster row includes the transient account-fixed-material view
/// revision. Keep it out of physical JSON and retain it across commands.
#[derive(Clone)]
pub struct RequestedRoster {
    pub row: CharacterRecord,
    pub fixed_revision: Option<i64>,
}
impl RequestedRoster {
    pub fn from_physical(
        snapshot: &NativeAccountSnapshot,
        row: &CharacterRecord,
    ) -> Result<Self, StoreError> {
        Ok(Self {
            row: source_selected_runtime(snapshot, row)?,
            fixed_revision: fixed_view_revision(snapshot, &row.account_id)?,
        })
    }
}
pub fn fixed_view_revision(
    snapshot: &NativeAccountSnapshot,
    account: &str,
) -> Result<Option<i64>, StoreError> {
    if snapshot.globals["AccountFixedMaterialBlocks"]
        .get(account)
        .is_some()
    {
        return Ok(None);
    }
    let Some(pool) = snapshot.globals["AccountFixedMaterials"].get(account) else {
        return Ok(None);
    };
    if pool["Version"].as_i64() != Some(1) {
        return Err(StoreError::InvalidRecord);
    }
    let revision = pool["Revision"]
        .as_i64()
        .filter(|value| *value >= 0)
        .ok_or(StoreError::InvalidRecord)?;
    let counts = pool["Counts"]
        .as_array()
        .filter(|values| values.len() == 12)
        .ok_or(StoreError::InvalidRecord)?;
    if counts.iter().any(|v| {
        v.as_i64()
            .is_none_or(|n| !(0..=i64::from(i32::MAX)).contains(&n))
    }) {
        return Err(StoreError::InvalidRecord);
    }
    Ok((revision != 0 || counts.iter().any(|v| v.as_i64() != Some(0))).then_some(revision))
}
pub struct SelectionContext<'a> {
    pub target: u16,
    pub legacy_room: bool,
    pub black_diamond: bool,
    pub account_options_due: bool,
    pub channel_reconnect: bool,
    pub room_type: u8,
    /// Actual complete roster for cross-account guild membership. Owner rows
    /// are replaced with each surviving source snapshot before guild planning.
    pub all_characters: &'a [CharacterRecord],
    pub guild_runtime: &'a GuildRuntime,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SelectionServiceStage {
    Guard,
    SharedLoad,
    Selected,
    Unregister,
    Save(SelectionStage),
    Ack,
    DailyReset,
    SelectBurst,
    TownAdopt,
    Ozma,
    Fragments,
    StoryCardMail(crate::ordinary3_card_session::CardStage),
    Story3150CardRecovery,
    Area,
    AdventureLogin,
    AdventurePublish,
    Details,
    MailDocument,
    MailMarker,
    Mail99,
    MainBag,
    BackpackAdopt,
    Inventory,
    AradSave,
    AradPublish,
    GuildSave,
    GuildPending,
    GuildPublish,
    TownSuffix,
    Complete,
    ChallengeRoster,
    ChallengeCapsuleEmotion57,
    GraveDocument,
    GravePublish,
}
#[derive(Clone, Copy, Debug)]
pub struct SelectionFault {
    pub stage: SelectionServiceStage,
    pub error: StoreError,
}
pub struct SelectionPublication {
    pub stage: SelectionServiceStage,
    pub state: SelectionSessionState,
    pub packets: Vec<EntryPacket>,
    pub wrote: bool,
}
pub struct SelectionSessionResult {
    pub state: SelectionSessionState,
    pub completed: bool,
    pub close_transport: bool,
    pub failure: Option<SelectionFault>,
    pub caught: Vec<SelectionFault>,
}
fn fault(stage: SelectionServiceStage, error: StoreError) -> SelectionFault {
    SelectionFault { stage, error }
}
fn selected(result: &SelectionSessionResult) -> Result<&CharacterRecord, SelectionFault> {
    result
        .state
        .selected
        .as_ref()
        .ok_or_else(|| fault(SelectionServiceStage::Guard, StoreError::InvalidRecord))
}
pub use crate::selection_switch::{source_selected_physical, source_selected_runtime};
/// C4 initially selects the actual session Roster row before Unregister can
/// save town rest. This service currently starts from its physical snapshot;
/// admit that substitution only when it is the exact source runtime row.
/// Compare literal StateJson as well: source CAS uses record/string equality.
/// A physical cached row must not be projected with a newer pool to make an
/// older session appear current. This compatibility check has no transient
/// FixedMaterialRevision argument, so only its null-view pool is provable.
/// New host C4 uses RequestedRoster and the independent Unregister boundary.
pub fn validate_requested_roster(
    snapshot: &NativeAccountSnapshot,
    requested: &CharacterRecord,
) -> Result<(), StoreError> {
    if requested.account_id != snapshot.account.id {
        return Err(StoreError::RevisionConflict);
    }
    if let Some(pool) = snapshot
        .globals
        .get("AccountFixedMaterials")
        .and_then(|pools| pools.get(&requested.account_id))
        && (pool["Revision"].as_i64() != Some(0)
            || !pool["Counts"].as_array().is_some_and(|counts| {
                counts.len() == 12 && counts.iter().all(|count| count.as_i64() == Some(0))
            }))
    {
        return Err(StoreError::RevisionConflict);
    }
    let physical = snapshot
        .characters
        .iter()
        .find(|row| row.id == requested.id && row.account_id == requested.account_id)
        .ok_or(StoreError::RevisionConflict)?;
    if source_selected_runtime(snapshot, physical)? != *requested {
        return Err(StoreError::RevisionConflict);
    }
    Ok(())
}
fn cached(result: &SelectionSessionResult) -> Result<&CharacterRecord, SelectionFault> {
    let row = selected(result)?;
    result
        .state
        .snapshot
        .characters
        .iter()
        .find(|stored| stored.id == row.id && stored.account_id == row.account_id)
        .ok_or_else(|| fault(SelectionServiceStage::Guard, StoreError::InvalidRecord))
}
fn physical_selected(result: &SelectionSessionResult) -> Result<CharacterRecord, SelectionFault> {
    source_selected_physical(&result.state.snapshot, selected(result)?)
        .map_err(|e| fault(SelectionServiceStage::Guard, e))
}
fn publish<P>(
    result: &mut SelectionSessionResult,
    stage: SelectionServiceStage,
    packets: Vec<EntryPacket>,
    wrote: bool,
    publisher: &mut P,
) -> Result<(), SelectionFault>
where
    P: FnMut(SelectionPublication, &mut SelectionSessionState) -> Result<(), StoreError>,
{
    let publication = SelectionPublication {
        stage,
        state: result.state.clone(),
        packets,
        wrote,
    };
    publisher(publication, &mut result.state).map_err(|error| fault(stage, error))
}
fn refresh_accepted(result: &mut SelectionSessionResult) -> Result<(), SelectionFault> {
    result.state.runtime.accepted_quests = crate::quests::accepted_ids(
        &selected(result)?
            .state()
            .map_err(|e| fault(SelectionServiceStage::Guard, e))?,
    )
    .map_err(|e| fault(SelectionServiceStage::Guard, e))?;
    Ok(())
}
fn reload_selected(result: &mut SelectionSessionResult) -> Result<(), SelectionFault> {
    let current = selected(result)?;
    let saved = result
        .state
        .snapshot
        .characters
        .iter()
        .find(|row| row.id == current.id && row.account_id == current.account_id)
        .cloned()
        .ok_or_else(|| fault(SelectionServiceStage::Guard, StoreError::InvalidRecord))?;
    result.state.selected = Some(
        source_selected_runtime(&result.state.snapshot, &saved)
            .map_err(|e| fault(SelectionServiceStage::Guard, e))?,
    );
    Ok(())
}
fn failed_save(
    result: &mut SelectionSessionResult,
    plan: &SelectionStagePlan,
    error: StoreError,
) -> Result<(), SelectionFault> {
    let stage = SelectionServiceStage::Save(plan.stage);
    if !matches!(
        error,
        StoreError::Unavailable | StoreError::RevisionConflict
    ) {
        return Err(fault(stage, error));
    }
    result.caught.push(fault(stage, error));
    match plan.failure {
        SelectionSaveFailure::Propagate | SelectionSaveFailure::AbortIo => Err(fault(stage, error)),
        SelectionSaveFailure::ReloadAndKeepSelected => {
            reload_selected(result)?;
            if plan.stage != SelectionStage::Starter {
                refresh_accepted(result)?;
            }
            Ok(())
        }
        SelectionSaveFailure::RestoreAcceptedAndContinue => refresh_accepted(result),
        SelectionSaveFailure::KeepSelected | SelectionSaveFailure::StopHuntAndContinue => Ok(()),
    }
}
/// Returns false only when the original hunt loop must stop. All later C4
/// phases still run. Planning exceptions precede CommitCharacterState's catch.
fn character_stage<P>(
    store: &NativeMysqlStore,
    result: &mut SelectionSessionResult,
    stage: SelectionStage,
    context: &SelectionContext<'_>,
    now: i64,
    publisher: &mut P,
) -> Result<bool, SelectionFault>
where
    P: FnMut(SelectionPublication, &mut SelectionSessionState) -> Result<(), StoreError>,
{
    let cache = cached(result)?.clone();
    let source_cache = matches!(stage, SelectionStage::Starter | SelectionStage::MailMarker);
    // EnsureStarterEquipment is a fresh-ID lookup after Unregister. An
    // older fixed-material view must not be reparsed against the new pool.
    let logical = if source_cache {
        cache.clone()
    } else {
        physical_selected(result)?
    };
    let level_reload = stage == SelectionStage::LevelDirect
        && selection_switch::reconcile_level_direct(&logical)
            .map_err(|e| fault(SelectionServiceStage::Save(stage), e))?
            != logical;
    let input = if source_cache || level_reload {
        &cache
    } else {
        &logical
    };
    let plan = selection_switch::plan_stage_with_perks(
        &result.state.snapshot,
        input,
        stage,
        now,
        context.legacy_room,
        context.black_diamond,
    )
    .map_err(|e| fault(SelectionServiceStage::Save(stage), e))?;
    let refresh = !matches!(stage, SelectionStage::Starter | SelectionStage::LevelDirect);
    let mut wrote = false;
    let mut continue_hunts = !plan.stop_hunts;
    if !plan.attempted {
        if source_cache || level_reload {
            reload_selected(result)?;
        }
        if refresh {
            refresh_accepted(result)?;
        }
        publish(
            result,
            SelectionServiceStage::Save(stage),
            Vec::new(),
            false,
            publisher,
        )?;
        return Ok(continue_hunts);
    }
    if !result
        .state
        .snapshot
        .characters
        .iter()
        .any(|row| row == &plan.before)
    {
        failed_save(result, &plan, StoreError::RevisionConflict)?;
        if plan.failure == SelectionSaveFailure::StopHuntAndContinue {
            continue_hunts = false;
        }
        publish(
            result,
            SelectionServiceStage::Save(stage),
            Vec::new(),
            false,
            publisher,
        )?;
        return Ok(continue_hunts);
    }
    match store.save_selection_stage(&result.state.snapshot, &plan) {
        Ok(saved) => {
            wrote = saved.attempted;
            result.state.snapshot = saved.snapshot;
            result.state.selected = Some(
                source_selected_runtime(&result.state.snapshot, &saved.character)
                    .map_err(|e| fault(SelectionServiceStage::Save(stage), e))?,
            );
            if refresh {
                refresh_accepted(result)?;
            }
        }
        Err(error) => {
            failed_save(result, &plan, error)?;
            if plan.failure == SelectionSaveFailure::KeepSelected
                && plan.stage != SelectionStage::DailyFatigue
            {
                refresh_accepted(result)?;
            }
            if plan.failure == SelectionSaveFailure::StopHuntAndContinue {
                continue_hunts = false;
            }
        }
    }
    publish(
        result,
        SelectionServiceStage::Save(stage),
        Vec::new(),
        wrote,
        publisher,
    )?;
    Ok(continue_hunts)
}
fn packet_context(context: &SelectionContext<'_>, now: i64) -> SelectionPacketContext {
    SelectionPacketContext {
        now,
        legacy_room: context.legacy_room,
        account_options_due: context.account_options_due,
    }
}
fn view<'a>(
    result: &'a SelectionSessionResult,
    context: &'a SelectionContext<'_>,
) -> Result<SelectionPacketView<'a>, SelectionFault> {
    if physical_selected(result)? != *cached(result)? {
        return Err(fault(
            SelectionServiceStage::Guard,
            StoreError::RevisionConflict,
        ));
    }
    Ok(SelectionPacketView {
        snapshot: &result.state.snapshot,
        row: cached(result)?,
        guild_roster: context.all_characters,
    })
}
fn world_save<P>(
    store: &NativeMysqlStore,
    result: &mut SelectionSessionResult,
    stage: SelectionServiceStage,
    next: &CharacterRecord,
    globals: &Value,
    attempted: bool,
    publisher: &mut P,
) -> Result<(), SelectionFault>
where
    P: FnMut(SelectionPublication, &mut SelectionSessionState) -> Result<(), StoreError>,
{
    let saved = store
        // Only the original SaveAdventureData/SaveFile callers below use this
        // helper: login day, challenge roster/emotion57 and Arad initialization.
        // They never spend or reward character/account Cera.
        .save_native_world_no_cera_delta_stage(&result.state.snapshot, next, globals, attempted)
        .map_err(|e| fault(stage, e))?;
    result.state.snapshot = saved.snapshot;
    publish(result, stage, Vec::new(), attempted, publisher)
}

/// Authentication, C4 request indexing and special-channel dispatch stay in
/// the host. This ordinary service receives the real requested roster id.
pub fn execute<P, C>(
    store: &NativeMysqlStore,
    state: SelectionSessionState,
    context: &SelectionContext<'_>,
    clock: C,
    publisher: P,
) -> SelectionSessionResult
where
    P: FnMut(SelectionPublication, &mut SelectionSessionState) -> Result<(), StoreError>,
    C: FnMut() -> i64,
{
    execute_inner(
        store,
        state,
        context,
        EntryAuthority::default(),
        clock,
        publisher,
    )
}
/// Trusted original campaign random observations; ordinary host execution
/// retains system entropy. No persisted or derived output is supplied here.
pub fn execute_observed<P, C>(
    store: &NativeMysqlStore,
    state: SelectionSessionState,
    context: &SelectionContext<'_>,
    entropy: &crate::arad_progress::ObservedAradCampaignEntropy,
    clock: C,
    publisher: P,
) -> SelectionSessionResult
where
    P: FnMut(SelectionPublication, &mut SelectionSessionState) -> Result<(), StoreError>,
    C: FnMut() -> i64,
{
    execute_inner(
        store,
        state,
        context,
        EntryAuthority {
            entropy: Some(entropy),
            ..EntryAuthority::default()
        },
        clock,
        publisher,
    )
}
/// Real host C4 starts from its actual cached roster; stale rows are
/// intentional until the original Unregister and Starter lookup boundaries.
pub fn execute_requested<P, C>(
    store: &NativeMysqlStore,
    state: SelectionSessionState,
    context: &SelectionContext<'_>,
    requested: &RequestedRoster,
    clock: C,
    publisher: P,
) -> SelectionSessionResult
where
    P: FnMut(SelectionPublication, &mut SelectionSessionState) -> Result<(), StoreError>,
    C: FnMut() -> i64,
{
    execute_inner(
        store,
        state,
        context,
        EntryAuthority {
            requested: Some(requested),
            ..EntryAuthority::default()
        },
        clock,
        publisher,
    )
}
pub fn execute_observed_requested<P, C>(
    store: &NativeMysqlStore,
    state: SelectionSessionState,
    context: &SelectionContext<'_>,
    requested: &RequestedRoster,
    entropy: &crate::arad_progress::ObservedAradCampaignEntropy,
    clock: C,
    publisher: P,
) -> SelectionSessionResult
where
    P: FnMut(SelectionPublication, &mut SelectionSessionState) -> Result<(), StoreError>,
    C: FnMut() -> i64,
{
    execute_inner(
        store,
        state,
        context,
        EntryAuthority {
            requested: Some(requested),
            entropy: Some(entropy),
            ..EntryAuthority::default()
        },
        clock,
        publisher,
    )
}
#[derive(Default)]
struct EntryAuthority<'a> {
    requested: Option<&'a RequestedRoster>,
    entropy: Option<&'a crate::arad_progress::ObservedAradCampaignEntropy>,
    retained_closed_pass: bool,
    growth_welcome: Option<&'a crate::growth_welcome_first::admission::Admission>,
}
/// The host must establish that configured event 2520 is disabled. This keeps
/// the ordinary APIs strict and retains every saved ledger byte on each save.
pub fn execute_retained_closed_pass_requested<P, C>(
    store: &NativeMysqlStore,
    state: SelectionSessionState,
    context: &SelectionContext<'_>,
    requested: &RequestedRoster,
    entropy: Option<&crate::arad_progress::ObservedAradCampaignEntropy>,
    clock: C,
    publisher: P,
) -> SelectionSessionResult
where
    P: FnMut(SelectionPublication, &mut SelectionSessionState) -> Result<(), StoreError>,
    C: FnMut() -> i64,
{
    execute_inner(
        store,
        state,
        context,
        EntryAuthority {
            requested: Some(requested),
            entropy,
            retained_closed_pass: true,
            growth_welcome: None,
        },
        clock,
        publisher,
    )
}
pub(crate) fn execute_growth_welcome_requested<P, C>(
    store: &NativeMysqlStore,
    state: SelectionSessionState,
    context: &SelectionContext<'_>,
    requested: &RequestedRoster,
    observed: (
        Option<&crate::arad_progress::ObservedAradCampaignEntropy>,
        &crate::growth_welcome_first::admission::Admission,
    ),
    clock: C,
    publisher: P,
) -> SelectionSessionResult
where
    P: FnMut(SelectionPublication, &mut SelectionSessionState) -> Result<(), StoreError>,
    C: FnMut() -> i64,
{
    let (entropy, admission) = observed;
    execute_inner(
        store,
        state,
        context,
        EntryAuthority {
            requested: Some(requested),
            entropy,
            retained_closed_pass: false,
            growth_welcome: Some(admission),
        },
        clock,
        publisher,
    )
}
fn execute_inner<P, C>(
    store: &NativeMysqlStore,
    state: SelectionSessionState,
    context: &SelectionContext<'_>,
    authority: EntryAuthority<'_>,
    mut clock: C,
    mut publisher: P,
) -> SelectionSessionResult
where
    P: FnMut(SelectionPublication, &mut SelectionSessionState) -> Result<(), StoreError>,
    C: FnMut() -> i64,
{
    let mut result = SelectionSessionResult {
        state,
        completed: false,
        close_transport: false,
        failure: None,
        caught: Vec::new(),
    };
    if let Err(error) = run(
        store,
        &mut result,
        context,
        authority,
        &mut clock,
        &mut publisher,
    ) {
        result.close_transport = true;
        result.failure = Some(error);
    }
    result
}
fn run<P, C>(
    store: &NativeMysqlStore,
    result: &mut SelectionSessionResult,
    context: &SelectionContext<'_>,
    authority: EntryAuthority<'_>,
    clock: &mut C,
    publisher: &mut P,
) -> Result<(), SelectionFault>
where
    P: FnMut(SelectionPublication, &mut SelectionSessionState) -> Result<(), StoreError>,
    C: FnMut() -> i64,
{
    let EntryAuthority {
        requested,
        entropy,
        retained_closed_pass,
        growth_welcome,
    } = authority;
    let target = result
        .state
        .snapshot
        .characters
        .iter()
        .find(|row| row.id == context.target && row.account_id == result.state.snapshot.account.id)
        .cloned()
        .ok_or_else(|| fault(SelectionServiceStage::Guard, StoreError::InvalidRecord))?;
    crate::town_entry::validate_ordinary_entry_character_with_switch(&target)
        .map_err(|e| fault(SelectionServiceStage::Guard, e))?;
    if let Some(growth) = growth_welcome {
        growth.validate_snapshot(&result.state.snapshot, &target, clock())
    } else if retained_closed_pass {
        crate::town_entry::retained_closed_pass_account(&result.state.snapshot)
    } else {
        crate::town_entry::pristine_account(&result.state.snapshot)
    }
    .map_err(|e| fault(SelectionServiceStage::Guard, e))?;
    if context.black_diamond || context.room_type != if context.legacy_room { 128 } else { 0 } {
        return Err(fault(
            SelectionServiceStage::Guard,
            StoreError::InvalidRecord,
        ));
    }
    validate_admission(&result.state, &target, context, clock())
        .map_err(|e| fault(SelectionServiceStage::Guard, e))?;
    result.state.runtime.room_load = false;
    result.state.runtime.seria_entry_town = 0;
    result.state.runtime.seria_door_sent_until = 0;
    if let Err(error) =
        initialize_shared_auction_cache(store, &result.state.snapshot, &mut result.state.auction)
    {
        if error == StoreError::CommitOutcomeUnknown {
            return Err(fault(SelectionServiceStage::SharedLoad, error));
        }
        result
            .caught
            .push(fault(SelectionServiceStage::SharedLoad, error));
        let text = "角色公共记录暂时无法读取，请稍后重新选择角色。原角色和邮件记录已保留。";
        let packets = vec![
            EntryPacket {
                class: 1,
                opcode: 4,
                body: vec![0, 20, 0],
                compressed: false,
            },
            activity(text, false)?,
            activity(text, true)?,
        ];
        publish(
            result,
            SelectionServiceStage::SharedLoad,
            packets,
            false,
            publisher,
        )?;
        return Ok(());
    }
    publish(
        result,
        SelectionServiceStage::SharedLoad,
        Vec::new(),
        false,
        publisher,
    )?;
    let previous = result.state.selected.as_ref().map(|row| row.id);
    result
        .state
        .runtime
        .cards
        .selection_changed(previous, Some(target.id))
        .map_err(|e| fault(SelectionServiceStage::Selected, e))?;
    result.state.selected = Some(if let Some(requested) = requested {
        if requested.row.id != target.id || requested.row.account_id != target.account_id {
            return Err(fault(
                SelectionServiceStage::Selected,
                StoreError::InvalidRecord,
            ));
        }
        requested.row.clone()
    } else {
        source_selected_runtime(&result.state.snapshot, &target)
            .map_err(|e| fault(SelectionServiceStage::Selected, e))?
    });
    result.state.entry_quest_sync_pending = false;
    result.state.runtime.seria_motion = None;
    result.state.runtime.potion_ready_at.clear();
    publish(
        result,
        SelectionServiceStage::Selected,
        Vec::new(),
        false,
        publisher,
    )?;
    publish(
        result,
        SelectionServiceStage::Unregister,
        Vec::new(),
        false,
        publisher,
    )?;
    for stage in selection_switch::C4_BEFORE_HUNTS {
        character_stage(store, result, stage, context, clock(), publisher)?;
    }
    let parents = crate::selection_story_hunt::pending_parent_order(selected(result)?)
        .map_err(|e| fault(SelectionServiceStage::Guard, e))?;
    for parent in parents {
        if !character_stage(
            store,
            result,
            SelectionStage::Hunt(parent),
            context,
            clock(),
            publisher,
        )? {
            break;
        }
    }
    character_stage(
        store,
        result,
        SelectionStage::Perks,
        context,
        clock(),
        publisher,
    )?;
    result.state.runtime.town = 38;
    result.state.runtime.area = 1;
    result.state.runtime.x = 450;
    result.state.runtime.y = 234;
    result.state.runtime.dir = 5;
    result.state.runtime.in_login_room = true;
    let packets =
        selection_packets::select_ack(selected(result)?, packet_context(context, clock()))
            .map_err(|e| fault(SelectionServiceStage::Ack, e))?;
    publish(
        result,
        SelectionServiceStage::Ack,
        packets,
        false,
        publisher,
    )?;
    character_stage(
        store,
        result,
        SelectionStage::Avatar,
        context,
        clock(),
        publisher,
    )?;
    // fd72 retains an independent character save between avatar normalization
    // and fatigue reset. An absent old row adds neither SQL nor publication.
    if crate::myth_light_fd72::needs_repair(selected(result)?, clock())
        .map_err(|e| fault(SelectionServiceStage::Save(SelectionStage::MythLight), e))?
    {
        character_stage(
            store,
            result,
            SelectionStage::MythLight,
            context,
            clock(),
            publisher,
        )?;
    }
    let daily_before = selected(result)?.clone();
    character_stage(
        store,
        result,
        SelectionStage::DailyFatigue,
        context,
        clock(),
        publisher,
    )?;
    if selected(result)?.state_json != daily_before.state_json {
        let body = crate::entry_selection::source_getter_selection_bodies(
            selected(result)?,
            clock(),
            context.legacy_room,
        )
        .map_err(|e| fault(SelectionServiceStage::DailyReset, e))?
        .fatigue36
        .to_vec();
        publish(
            result,
            SelectionServiceStage::DailyReset,
            vec![EntryPacket {
                class: 0,
                opcode: 36,
                body,
                compressed: false,
            }],
            false,
            publisher,
        )?;
        daily_suffix(result, &daily_before, context, clock(), publisher)?;
    }
    let mailbox = mailbox_snapshot(result, clock())?;
    let packets = selection_packets::select_burst_c1(
        view(result, context)?,
        packet_context(context, clock()),
        &mailbox,
    )
    .map_err(|e| fault(SelectionServiceStage::SelectBurst, e))?;
    publish(
        result,
        SelectionServiceStage::SelectBurst,
        packets,
        false,
        publisher,
    )?;
    result.state.runtime.phase = "Town".to_owned();
    result.state.runtime.channel_entry_area_pending = context.channel_reconnect;
    result.state.runtime.backpack_init_sent = false;
    result.state.runtime.town_avatar_refresh_pending = false;
    publish(
        result,
        SelectionServiceStage::TownAdopt,
        Vec::new(),
        false,
        publisher,
    )?;
    town_burst(store, result, context, entropy, clock, publisher, false)?;
    let completed = selected(result)?.clone();
    result
        .state
        .runtime
        .apply_ordinary_selection(
            previous,
            &completed,
            context.channel_reconnect,
            context.room_type,
        )
        .map_err(|e| fault(SelectionServiceStage::Complete, e))?;
    result.state.entry_quest_sync_pending = true;
    result.completed = true;
    publish(
        result,
        SelectionServiceStage::Complete,
        Vec::new(),
        false,
        publisher,
    )
}
/// Shared production TownBurst stages. An already selected current actor
/// reuses exactly the same staged persistence and framing, but keeps its
/// current destination and never enters the C4 registration/reset stages.
fn town_burst<P, C>(
    store: &NativeMysqlStore,
    result: &mut SelectionSessionResult,
    context: &SelectionContext<'_>,
    entropy: Option<&crate::arad_progress::ObservedAradCampaignEntropy>,
    clock: &mut C,
    publisher: &mut P,
    repeated: bool,
) -> Result<(), SelectionFault>
where
    P: FnMut(SelectionPublication, &mut SelectionSessionState) -> Result<(), StoreError>,
    C: FnMut() -> i64,
{
    let packets = selection_packets::town_prelude(selected(result)?)
        .map_err(|e| fault(SelectionServiceStage::Ozma, e))?;
    publish(
        result,
        SelectionServiceStage::Ozma,
        packets,
        false,
        publisher,
    )?;
    recover_story3150_pending(store, result, clock, publisher)?;
    resume_story_card_mail(store, result, clock, publisher)?;
    fragments(store, result, clock(), publisher)?;
    for stage in [
        SelectionStage::DenseOre,
        SelectionStage::Medals,
        SelectionStage::SharedQuests,
    ] {
        character_stage(store, result, stage, context, clock(), publisher)?;
    }
    let mut packets =
        selection_packets::town_area(view(result, context)?, packet_context(context, clock()))
            .map_err(|e| fault(SelectionServiceStage::Area, e))?;
    if repeated {
        let location = crate::town_exit::location_packets(
            selected(result)?,
            &result.state.runtime.movement_view().location,
        );
        if packets.len() < 2
            || location.len() != 2
            || packets[0].opcode != 23
            || packets[1].opcode != 24
        {
            return Err(fault(
                SelectionServiceStage::Area,
                StoreError::InvalidRecord,
            ));
        }
        drop(packets.splice(..2, location));
    }
    publish(
        result,
        SelectionServiceStage::Area,
        packets,
        false,
        publisher,
    )?;
    adventure_login(store, result, clock(), publisher)?;
    challenges(store, result, clock(), publisher)?;
    let now = clock();
    let packets = selection_packets::adventure_login_cached(
        view(result, context)?,
        packet_context(context, now),
        result.state.adventure.as_ref(),
    )
    .map_err(|e| fault(SelectionServiceStage::AdventurePublish, e))?;
    result.state.adventure = Some(
        AdventureSession::from_snapshot(&result.state.snapshot, selected(result)?.id, now)
            .map_err(|e| fault(SelectionServiceStage::AdventurePublish, e))?,
    );
    publish(
        result,
        SelectionServiceStage::AdventurePublish,
        packets,
        false,
        publisher,
    )?;
    let packets = selection_packets::town_details_c1(
        view(result, context)?,
        packet_context(context, clock()),
    )
    .map_err(|e| fault(SelectionServiceStage::Details, e))?;
    publish(
        result,
        SelectionServiceStage::Details,
        packets,
        false,
        publisher,
    )?;
    mail(store, result, context, clock, publisher)?;
    tail(store, result, context, entropy, clock, publisher)?;
    Ok(())
}

/// Reuse the TownBurst only for an already validated live ordinary solo
/// actor. The caller owns the location and success ACK boundary.
pub(crate) fn execute_repeat_town<P, C>(
    store: &NativeMysqlStore,
    state: SelectionSessionState,
    context: &SelectionContext<'_>,
    mut clock: C,
    mut publisher: P,
) -> SelectionSessionResult
where
    P: FnMut(SelectionPublication, &mut SelectionSessionState) -> Result<(), StoreError>,
    C: FnMut() -> i64,
{
    let mut result = SelectionSessionResult {
        state,
        completed: false,
        close_transport: false,
        failure: None,
        caught: Vec::new(),
    };
    let mut forward = |mut publication: SelectionPublication,
                       current: &mut SelectionSessionState| {
        // C4 alone sends channel-reconnect readiness after TownBurst.
        publication
            .packets
            .retain(|p| !(p.class == 0 && p.opcode == 1));
        publisher(publication, current)
    };
    let outcome = (|| {
        if result.state.runtime.phase != "Town"
            || selected(&result)?.id != context.target
            || physical_selected(&result)? != *cached(&result)?
        {
            return Err(fault(
                SelectionServiceStage::Guard,
                StoreError::InvalidRecord,
            ));
        }
        town_burst(
            store,
            &mut result,
            context,
            None,
            &mut clock,
            &mut forward,
            true,
        )?;
        result.state.runtime.town_avatar_refresh_pending = false;
        result.completed = true;
        publish(
            &mut result,
            SelectionServiceStage::Complete,
            Vec::new(),
            false,
            &mut forward,
        )
    })();
    if let Err(error) = outcome {
        result.close_transport = true;
        result.failure = Some(error);
    }
    result
}
/// The actual source TownBurst pending 3150 reservation recovery takes
/// place only for the currently registered selected owner. It never
/// creates another card, draw, or completed quest on re-selection.
fn recover_story3150_pending<P, C>(
    store: &NativeMysqlStore,
    result: &mut SelectionSessionResult,
    clock: &mut C,
    publisher: &mut P,
) -> Result<(), SelectionFault>
where
    P: FnMut(SelectionPublication, &mut SelectionSessionState) -> Result<(), StoreError>,
    C: FnMut() -> i64,
{
    let stage = SelectionServiceStage::Story3150CardRecovery;
    if selected(result)?
        .state()
        .map_err(|e| fault(stage, e))?
        .get("pending_story_cards")
        .is_none()
    {
        return Ok(());
    }
    let row = physical_selected(result)?;
    // Unsupported reservations remain outside the original narrow admission.
    if result.state.runtime.phase != "Town"
        || row != *cached(result)?
        || row.account_id != result.state.snapshot.account.id
        || !crate::story3150_settlement::valid_pending_card_archive(&row)
            .map_err(|e| fault(stage, e))?
    {
        return Err(fault(stage, StoreError::InvalidRecord));
    }
    let now = clock();
    let Some(plan) =
        crate::story3150_settlement::plan_pending_recovery(&result.state.snapshot, &row, now)
            .map_err(|e| fault(stage, e))?
    else {
        // No proven mail fallback: retain the exact pending card and allow
        // town selection so the current owner can free bag space and retry.
        return Ok(());
    };
    let saved = match store.save_native_world_no_cera_delta_stage(
        &result.state.snapshot,
        &plan.character,
        &plan.globals,
        true,
    ) {
        Ok(saved) => saved,
        Err(error @ (StoreError::Unavailable | StoreError::RevisionConflict)) => {
            result.caught.push(fault(stage, error));
            return Ok(());
        }
        Err(error) => return Err(fault(stage, error)),
    };
    if saved.character != plan.character
        || saved.snapshot.globals != plan.globals
        || !crate::story3150_settlement::verify_pending_recovered(
            &result.state.snapshot,
            &row,
            &saved.snapshot,
            &saved.character,
            now,
        )
        .map_err(|e| fault(stage, e))?
    {
        return Err(fault(stage, StoreError::InvalidRecord));
    }
    result.state.snapshot = saved.snapshot;
    result.state.selected = Some(
        source_selected_runtime(&result.state.snapshot, &saved.character)
            .map_err(|e| fault(stage, e))?,
    );
    publish(result, stage, plan.packets, true, publisher)
}

/// TownBurstAsync delivers reserved story card mail after Ozma and before
/// fragment recovery and town-area publication. Reuse the independent SQL
/// document/confirmation stages; never grant the original reward a second time.
fn resume_story_card_mail<P, C>(
    store: &NativeMysqlStore,
    result: &mut SelectionSessionResult,
    clock: &mut C,
    publisher: &mut P,
) -> Result<(), SelectionFault>
where
    P: FnMut(SelectionPublication, &mut SelectionSessionState) -> Result<(), StoreError>,
    C: FnMut() -> i64,
{
    use crate::ordinary3_card_session::{self, CardCommandAction, CardCommandContext, CardStage};
    let row = selected(result)?.clone();
    if !row.state_json.contains("pending_story_card_mail") {
        return Ok(());
    }
    let stage = SelectionServiceStage::StoryCardMail(CardStage::Guard);
    let adventure = AdventureSession::from_snapshot(&result.state.snapshot, row.id, clock())
        .map_err(|e| fault(stage, e))?;
    let state = crate::ordinary3_session::OrdinarySessionState {
        snapshot: result.state.snapshot.clone(),
        character: row,
        runtime: result.state.runtime.clone(),
        adventure,
        auction: result.state.auction.clone(),
        journey_shown: None,
    };
    let completed = ordinary3_card_session::execute(
        store,
        state,
        &CardCommandContext {
            action: CardCommandAction::ResumeMail,
            body: &[],
            current_owner: true,
        },
        || ordinary3_card_session::CardClock {
            unix_seconds: clock(),
            ticks: 0,
        },
        |event| {
            let wrote = result.state.snapshot.revision != event.state.snapshot.revision
                || result.state.auction.as_ref().map(|doc| doc.revision)
                    != event.state.auction.as_ref().map(|doc| doc.revision);
            result.state.snapshot = event.state.snapshot;
            result.state.selected = Some(event.state.character);
            result.state.runtime = event.state.runtime;
            result.state.auction = event.state.auction;
            publish(
                result,
                SelectionServiceStage::StoryCardMail(event.stage),
                event.packets,
                wrote,
                publisher,
            )
            .map_err(|failure| failure.error)
        },
    );
    result.state.snapshot = completed.state.snapshot;
    result.state.selected = Some(completed.state.character);
    result.state.runtime = completed.state.runtime;
    result.state.auction = completed.state.auction;
    for caught in completed.caught {
        result.caught.push(fault(
            SelectionServiceStage::StoryCardMail(caught.stage),
            caught.error,
        ));
    }
    if let Some(failure) = completed.failure {
        return Err(fault(
            SelectionServiceStage::StoryCardMail(failure.stage),
            failure.error,
        ));
    }
    Ok(())
}
fn mailbox_snapshot(
    result: &SelectionSessionResult,
    now: i64,
) -> Result<TownMailbox, SelectionFault> {
    let document = result
        .state
        .auction
        .as_ref()
        .and_then(|d| d.document.as_ref())
        .ok_or_else(|| fault(SelectionServiceStage::SharedLoad, StoreError::InvalidRecord))?;
    let count = unread(document, selected(result)?, now)
        .map_err(|e| fault(SelectionServiceStage::SelectBurst, e))?;
    Ok(TownMailbox {
        before: count,
        after: count,
        ..TownMailbox::default()
    })
}
fn daily_suffix<P>(
    result: &mut SelectionSessionResult,
    before: &CharacterRecord,
    context: &SelectionContext<'_>,
    now: i64,
    publisher: &mut P,
) -> Result<(), SelectionFault>
where
    P: FnMut(SelectionPublication, &mut SelectionSessionState) -> Result<(), StoreError>,
{
    let phase = result.state.runtime.phase.clone();
    if result.state.runtime.pc_room_buff != 0 && matches!(phase.as_str(), "Town" | "Dungeon") {
        let buff = if context.legacy_room { 1249u32 } else { 0 };
        if result.state.runtime.pc_room_buff != buff {
            let mut body = vec![1];
            body.extend(result.state.runtime.pc_room_buff.to_le_bytes());
            publish(
                result,
                SelectionServiceStage::DailyReset,
                vec![EntryPacket {
                    class: 0,
                    opcode: 474,
                    body,
                    compressed: false,
                }],
                false,
                publisher,
            )?;
            result.state.runtime.pc_room_buff = 0;
        }
        if buff != 0 {
            publish(
                result,
                SelectionServiceStage::DailyReset,
                vec![EntryPacket {
                    class: 0,
                    opcode: 473,
                    body: crate::entry_static::pc_room_buff_body(buff, now)
                        .map_err(|e| fault(SelectionServiceStage::DailyReset, e))?,
                    compressed: false,
                }],
                false,
                publisher,
            )?;
            result.state.runtime.pc_room_buff = buff;
        }
    }
    if phase != "Town" {
        return Ok(());
    }
    let claims = crate::premium_state::PcClaimView::read(
        &result.state.snapshot.globals,
        &result.state.snapshot.account.id,
        now,
    )
    .map_err(|e| fault(SelectionServiceStage::DailyReset, e))?;
    let (grade, rental) = claims.flags(
        Some(selected(result)?.id),
        context.legacy_room,
        context.legacy_room,
    );
    publish(
        result,
        SelectionServiceStage::DailyReset,
        vec![
            EntryPacket {
                class: 0,
                opcode: 1505,
                body: grade.to_vec(),
                compressed: false,
            },
            EntryPacket {
                class: 0,
                opcode: 1627,
                body: rental.to_vec(),
                compressed: false,
            },
        ],
        false,
        publisher,
    )?;
    let row = selected(result)?.clone();
    let refresh_rentals = crate::daily_session::rental_refresh_required(&row, now)
        .map_err(|e| fault(SelectionServiceStage::DailyReset, e))?;
    if refresh_rentals {
        let (worn, _) = crate::worn_inventory::ordinary_worn13_and_weapon14(&row, now)
            .map_err(|e| fault(SelectionServiceStage::DailyReset, e))?;
        publish(
            result,
            SelectionServiceStage::DailyReset,
            vec![EntryPacket {
                class: 0,
                opcode: 13,
                body: worn,
                compressed: false,
            }],
            false,
            publisher,
        )?;
    }
    if refresh_rentals
        || row.state_json.contains("\"pc_room_inventory_day\"")
        || row.state_json.contains("\"special_item_inventory_week\"")
    {
        let body = crate::inventory::main_bag_body(&result.state.snapshot, cached(result)?, now)
            .map_err(|e| fault(SelectionServiceStage::DailyReset, e))?;
        publish(
            result,
            SelectionServiceStage::DailyReset,
            vec![EntryPacket {
                class: 0,
                opcode: 13,
                body,
                compressed: false,
            }],
            false,
            publisher,
        )?;
    }
    let prior = before
        .state()
        .map_err(|e| fault(SelectionServiceStage::DailyReset, e))?;
    let current = selected(result)?
        .state()
        .map_err(|e| fault(SelectionServiceStage::DailyReset, e))?;
    if prior
        .get("completed_quests")
        .and_then(Value::as_array)
        .map_or(0, Vec::len)
        != current
            .get("completed_quests")
            .and_then(Value::as_array)
            .map_or(0, Vec::len)
    {
        let quests = crate::quests::NativeQuestCatalog::pinned()
            .map_err(|e| fault(SelectionServiceStage::DailyReset, e))?;
        let events = std::collections::BTreeSet::new();
        let environment = crate::quests::QuestEnvironment {
            visible_events: &events,
            sanctuary_week: -1,
        };
        let runtime = crate::inventory::runtime_row(&result.state.snapshot, cached(result)?, now)
            .map_err(|e| fault(SelectionServiceStage::DailyReset, e))?;
        let available = quests
            .entry_view(&runtime, &environment)
            .map_err(|e| fault(SelectionServiceStage::DailyReset, e))?
            .available_quest21()
            .to_vec();
        let completed = quests
            .completed342_body(selected(result)?)
            .map_err(|e| fault(SelectionServiceStage::DailyReset, e))?;
        publish(
            result,
            SelectionServiceStage::DailyReset,
            vec![
                EntryPacket {
                    class: 0,
                    opcode: 342,
                    body: completed,
                    compressed: true,
                },
                EntryPacket {
                    class: 0,
                    opcode: 21,
                    body: available,
                    compressed: false,
                },
            ],
            false,
            publisher,
        )?;
    }
    Ok(())
}
fn simulated_role(
    snapshot: &mut NativeAccountSnapshot,
    next: CharacterRecord,
) -> Result<(), StoreError> {
    let current = snapshot
        .characters
        .iter_mut()
        .find(|row| row.id == next.id && row.account_id == next.account_id)
        .ok_or(StoreError::InvalidRecord)?;
    crate::legacy_fixed::preserve_row(&snapshot.globals, current, &next)?;
    *current = next;
    Ok(())
}
/// Keep unsupported queued challenge grants and active Arad connection saves
/// outside admission before the first role write, rather than silently omit
/// them after a partially committed selection. Every simulated plan is pure.
pub fn validate_admission(
    state: &SelectionSessionState,
    target: &CharacterRecord,
    context: &SelectionContext<'_>,
    now: i64,
) -> Result<(), StoreError> {
    if crate::legacy_fixed::blocked(&state.snapshot.globals, &target.account_id)
        && !crate::legacy_fixed::eligible_row(&state.snapshot, target)?
    {
        return Err(StoreError::InvalidRecord);
    }
    let old = state
        .snapshot
        .globals
        .get("AdventureAccounts")
        .and_then(|v| v.get(&target.account_id));
    let normalized = crate::adventure_account::normalized_account(old, now)?;
    if !crate::arad_state::AradAccountState::read_native(normalized["AradState"].as_str())?
        .campaign
        .runs
        .is_empty()
    {
        return Err(StoreError::InvalidRecord);
    }
    let mut snapshot = state.snapshot.clone();
    let mut row = target.clone();
    for stage in selection_switch::C4_BEFORE_HUNTS {
        let plan = selection_switch::plan_stage_with_perks(
            &snapshot,
            &row,
            stage,
            now,
            context.legacy_room,
            context.black_diamond,
        )?;
        row = plan.next;
        simulated_role(&mut snapshot, row.clone())?;
    }
    for parent in crate::selection_story_hunt::pending_parent_order(&row)? {
        let plan =
            selection_switch::plan_stage(&snapshot, &row, SelectionStage::Hunt(parent), now)?;
        row = plan.next;
        simulated_role(&mut snapshot, row.clone())?;
        if plan.stop_hunts {
            break;
        }
    }
    for stage in [
        SelectionStage::Perks,
        SelectionStage::Avatar,
        SelectionStage::MythLight,
        SelectionStage::DailyFatigue,
    ] {
        let plan = selection_switch::plan_stage_with_perks(
            &snapshot,
            &row,
            stage,
            now,
            context.legacy_room,
            context.black_diamond,
        )?;
        row = plan.next;
        simulated_role(&mut snapshot, row.clone())?;
    }
    let fragments = crate::selection_fragments::collect_legacy_fragments(&snapshot, &row, now)?;
    row = fragments.character;
    crate::legacy_fixed::preserve_globals(&snapshot.globals, &fragments.globals)?;
    snapshot.globals = fragments.globals;
    simulated_role(&mut snapshot, row.clone())?;
    for stage in [
        SelectionStage::DenseOre,
        SelectionStage::Medals,
        SelectionStage::SharedQuests,
    ] {
        let plan = selection_switch::plan_stage(&snapshot, &row, stage, now)?;
        row = plan.next;
        simulated_role(&mut snapshot, row.clone())?;
    }
    let previous = snapshot
        .globals
        .get("AdventureAccounts")
        .and_then(|v| v.get(&target.account_id));
    let normalized = crate::adventure_account::normalized_account(previous, now)?;
    let today = dof100_domain::FatigueDay::from_unix_seconds(now).ordinal() + 719_162;
    if normalized["LoginDay"]
        .as_i64()
        .ok_or(StoreError::InvalidRecord)?
        < today
    {
        let account = crate::adventure_account::note_login(previous, now)?;
        if snapshot.globals.get("AdventureAccounts").is_none() {
            snapshot.globals["AdventureAccounts"] = json!({});
        }
        snapshot.globals["AdventureAccounts"][&target.account_id] = account;
    }
    let catalog = crate::challenges::ChallengeCatalog::pinned()?;
    let challenge =
        catalog.refresh_roster(&snapshot, now, crate::arad_catalog::AradCatalog::pinned()?)?;
    if catalog.has_unsupported_unclaimed_awards(&challenge.account)? {
        return Err(StoreError::InvalidRecord);
    }
    Ok(())
}
fn fragments<P>(
    store: &NativeMysqlStore,
    result: &mut SelectionSessionResult,
    now: i64,
    publisher: &mut P,
) -> Result<(), SelectionFault>
where
    P: FnMut(SelectionPublication, &mut SelectionSessionState) -> Result<(), StoreError>,
{
    let plan = crate::selection_fragments::collect_legacy_fragments(
        &result.state.snapshot,
        &physical_selected(result)?,
        now,
    )
    .map_err(|e| fault(SelectionServiceStage::Fragments, e))?;
    if !plan.attempted {
        refresh_accepted(result)?;
        return publish(
            result,
            SelectionServiceStage::Fragments,
            Vec::new(),
            false,
            publisher,
        );
    }
    if physical_selected(result)? != *cached(result)? {
        result.caught.push(fault(
            SelectionServiceStage::Fragments,
            StoreError::RevisionConflict,
        ));
        refresh_accepted(result)?;
        return publish(
            result,
            SelectionServiceStage::Fragments,
            Vec::new(),
            false,
            publisher,
        );
    }
    let mut wrote = false;
    match store.save_native_world_stage(
        &result.state.snapshot,
        &plan.character,
        &plan.globals,
        plan.attempted,
    ) {
        Ok(saved) => {
            wrote = plan.attempted;
            result.state.snapshot = saved.snapshot;
            result.state.selected = Some(
                source_selected_runtime(&result.state.snapshot, &saved.character)
                    .map_err(|e| fault(SelectionServiceStage::Fragments, e))?,
            );
            refresh_accepted(result)?;
        }
        Err(error @ (StoreError::Unavailable | StoreError::RevisionConflict)) => result
            .caught
            .push(fault(SelectionServiceStage::Fragments, error)),
        Err(error) => return Err(fault(SelectionServiceStage::Fragments, error)),
    }
    publish(
        result,
        SelectionServiceStage::Fragments,
        Vec::new(),
        wrote,
        publisher,
    )
}
fn adventure_login<P>(
    store: &NativeMysqlStore,
    result: &mut SelectionSessionResult,
    now: i64,
    publisher: &mut P,
) -> Result<(), SelectionFault>
where
    P: FnMut(SelectionPublication, &mut SelectionSessionState) -> Result<(), StoreError>,
{
    let row = cached(result)?.clone();
    let previous = result
        .state
        .snapshot
        .globals
        .get("AdventureAccounts")
        .and_then(|v| v.get(&row.account_id));
    let normalized = crate::adventure_account::normalized_account(previous, now)
        .map_err(|e| fault(SelectionServiceStage::AdventureLogin, e))?;
    let today = dof100_domain::FatigueDay::from_unix_seconds(now).ordinal() + 719_162;
    let attempted = normalized["LoginDay"].as_i64().ok_or_else(|| {
        fault(
            SelectionServiceStage::AdventureLogin,
            StoreError::InvalidRecord,
        )
    })? < today;
    let mut globals = result.state.snapshot.globals.clone();
    if attempted {
        let account = crate::adventure_account::note_login(previous, now)
            .map_err(|e| fault(SelectionServiceStage::AdventureLogin, e))?;
        if globals.get("AdventureAccounts").is_none() {
            globals["AdventureAccounts"] = json!({});
        }
        globals["AdventureAccounts"][&row.account_id] = account;
    }
    world_save(
        store,
        result,
        SelectionServiceStage::AdventureLogin,
        &row,
        &globals,
        attempted,
        publisher,
    )
}
fn mail<P, C>(
    store: &NativeMysqlStore,
    result: &mut SelectionSessionResult,
    context: &SelectionContext<'_>,
    clock: &mut C,
    publisher: &mut P,
) -> Result<(), SelectionFault>
where
    P: FnMut(SelectionPublication, &mut SelectionSessionState) -> Result<(), StoreError>,
    C: FnMut() -> i64,
{
    let row = source_selected_runtime(&result.state.snapshot, cached(result)?)
        .map_err(|e| fault(SelectionServiceStage::MailMarker, e))?;
    if row.level < 100
        || row
            .state()
            .map_err(|e| fault(SelectionServiceStage::MailMarker, e))?["level100_highest_mail_sent"]
            == true
    {
        return Ok(());
    }
    let cached = result.state.auction.as_ref().ok_or_else(|| {
        fault(
            SelectionServiceStage::MailDocument,
            StoreError::InvalidRecord,
        )
    })?;
    let plan = prepare_level100_mail(cached.document.as_ref(), &row, clock())
        .map_err(|e| fault(SelectionServiceStage::MailDocument, e))?;
    if plan.document.as_ref() != cached.document.as_ref() {
        let document = plan.document.ok_or_else(|| {
            fault(
                SelectionServiceStage::MailDocument,
                StoreError::InvalidRecord,
            )
        })?;
        match store.commit_auction_document(cached, document) {
            Ok(saved) => {
                result.state.auction = Some(saved);
                publish(
                    result,
                    SelectionServiceStage::MailDocument,
                    Vec::new(),
                    true,
                    publisher,
                )?;
            }
            Err(error @ (StoreError::Unavailable | StoreError::RevisionConflict)) => {
                result
                    .caught
                    .push(fault(SelectionServiceStage::MailDocument, error));
                return Ok(());
            }
            Err(error) => return Err(fault(SelectionServiceStage::MailDocument, error)),
        }
    }
    character_stage(
        store,
        result,
        SelectionStage::MailMarker,
        context,
        clock(),
        publisher,
    )?;
    if plan.notifications.created {
        publish(
            result,
            SelectionServiceStage::Mail99,
            vec![EntryPacket {
                class: 0,
                opcode: 99,
                body: plan.notifications.after.to_le_bytes().to_vec(),
                compressed: false,
            }],
            false,
            publisher,
        )?;
    }
    Ok(())
}
fn tail<P, C>(
    store: &NativeMysqlStore,
    result: &mut SelectionSessionResult,
    context: &SelectionContext<'_>,
    entropy: Option<&crate::arad_progress::ObservedAradCampaignEntropy>,
    clock: &mut C,
    publisher: &mut P,
) -> Result<(), SelectionFault>
where
    P: FnMut(SelectionPublication, &mut SelectionSessionState) -> Result<(), StoreError>,
    C: FnMut() -> i64,
{
    let mailbox = mailbox_snapshot(result, clock())?;
    let mut prefix = selection_packets::tail_part(
        view(result, context)?,
        packet_context(context, clock()),
        &mailbox,
        SelectionTailPart::BeforeAradC1,
    )
    .map_err(|e| fault(SelectionServiceStage::Inventory, e))?
    .into_iter();
    let main = prefix
        .next()
        .ok_or_else(|| fault(SelectionServiceStage::MainBag, StoreError::InvalidRecord))?;
    if main.class != 0 || main.opcode != 13 {
        return Err(fault(
            SelectionServiceStage::MainBag,
            StoreError::InvalidRecord,
        ));
    }
    publish(
        result,
        SelectionServiceStage::MainBag,
        vec![main],
        false,
        publisher,
    )?;
    result.state.runtime.backpack_init_sent = true;
    publish(
        result,
        SelectionServiceStage::BackpackAdopt,
        Vec::new(),
        false,
        publisher,
    )?;
    publish(
        result,
        SelectionServiceStage::Inventory,
        prefix.collect(),
        false,
        publisher,
    )?;
    initialize_arad(store, result, entropy, clock(), publisher)?;
    result.state.arad_refresh_at =
        crate::ordinary3_session::plan_arad_refresh(&result.state.snapshot, clock())
            .map_err(|e| fault(SelectionServiceStage::AradSave, e))?;
    let packets = selection_packets::tail_part(
        view(result, context)?,
        packet_context(context, clock()),
        &mailbox,
        SelectionTailPart::AradToGuild,
    )
    .map_err(|e| fault(SelectionServiceStage::AradPublish, e))?;
    for packet in packets {
        if packet.class == 0 && packet.opcode == 473 {
            result.state.runtime.pc_room_buff = if context.legacy_room { 1249 } else { 0 };
        }
        publish(
            result,
            SelectionServiceStage::AradPublish,
            vec![packet],
            false,
            publisher,
        )?;
    }
    guild_login(store, result, context, clock(), publisher)?;
    // Source PublishAbaddon reads the live server-wide auction cache before
    // PublishGrave performs any independent reward-delivery write. Do not
    // use the select-burst mailbox view, which contains only unread counts.
    let mut mailbox = mailbox;
    if selected(result)?.level >= 95 {
        let document = result
            .state
            .auction
            .as_ref()
            .and_then(|cached| cached.document.as_ref())
            .ok_or_else(|| fault(SelectionServiceStage::TownSuffix, StoreError::InvalidRecord))?;
        let account_id = &selected(result)?.account_id;
        mailbox.festival = Some(
            crate::festival::NativeFestivalCatalog::pinned()
                .and_then(|catalog| {
                    catalog.normalize_account(
                        document
                            .get("Festivals")
                            .and_then(|entries| entries.get(account_id))
                            .filter(|entry| !entry.is_null()),
                    )
                })
                .map_err(|e| fault(SelectionServiceStage::TownSuffix, e))?,
        );
    }
    let suffix = selection_packets::tail_part(
        view(result, context)?,
        packet_context(context, clock()),
        &mailbox,
        SelectionTailPart::AfterGuild,
    )
    .map_err(|e| fault(SelectionServiceStage::TownSuffix, e))?;
    if selected(result)?.level >= 100 {
        // A future-period Grave book can suppress N2052, but the original
        // still attempts recovery before testing the book's period and then
        // sends Dazzlement. Use its first packet as the fallback boundary.
        let grave_boundary = |packets: &[EntryPacket]| {
            packets
                .iter()
                .position(|p| p.class == 0 && p.opcode == 2052)
                .or_else(|| {
                    packets
                        .iter()
                        .position(|p| p.class == 0 && p.opcode == 1596)
                })
                .ok_or_else(|| fault(SelectionServiceStage::TownSuffix, StoreError::InvalidRecord))
        };
        let grave = grave_boundary(&suffix)?;
        publish(
            result,
            SelectionServiceStage::TownSuffix,
            suffix.into_iter().take(grave).collect(),
            false,
            publisher,
        )?;
        let mailbox = grave_mail(store, result, clock(), publisher)?;
        let suffix = selection_packets::tail_part(
            view(result, context)?,
            packet_context(context, clock()),
            &mailbox,
            SelectionTailPart::AfterGuild,
        )
        .map_err(|e| fault(SelectionServiceStage::TownSuffix, e))?;
        let skip = grave_boundary(&suffix)?
            .checked_sub(if mailbox.grave.is_some() { 2 } else { 0 })
            .ok_or_else(|| fault(SelectionServiceStage::TownSuffix, StoreError::InvalidRecord))?;
        publish(
            result,
            SelectionServiceStage::GravePublish,
            suffix.into_iter().skip(skip).collect(),
            false,
            publisher,
        )?;
    } else {
        publish(
            result,
            SelectionServiceStage::TownSuffix,
            suffix,
            false,
            publisher,
        )?;
    }
    Ok(())
}

fn activity(text: &str, short: bool) -> Result<EntryPacket, SelectionFault> {
    Ok(EntryPacket {
        class: 0,
        opcode: 488,
        body: crate::town_entry::activity_body(text, short)
            .map_err(|e| fault(SelectionServiceStage::TownSuffix, e))?,
        compressed: false,
    })
}
fn challenges<P>(
    store: &NativeMysqlStore,
    result: &mut SelectionSessionResult,
    now: i64,
    publisher: &mut P,
) -> Result<(), SelectionFault>
where
    P: FnMut(SelectionPublication, &mut SelectionSessionState) -> Result<(), StoreError>,
{
    let catalog = crate::challenges::ChallengeCatalog::pinned()
        .map_err(|e| fault(SelectionServiceStage::ChallengeRoster, e))?;
    let plan = catalog
        .refresh_roster(
            &result.state.snapshot,
            now,
            crate::arad_catalog::AradCatalog::pinned()
                .map_err(|e| fault(SelectionServiceStage::ChallengeRoster, e))?,
        )
        .map_err(|e| fault(SelectionServiceStage::ChallengeRoster, e))?;
    // Only the pinned capsule emotion57 branch can be committed by this
    // service. All remaining unimplemented item/emotion rewards retain the
    // original admission guard instead of being faked as empty awards.
    if catalog
        .has_unsupported_unclaimed_awards(&plan.account)
        .map_err(|e| fault(SelectionServiceStage::ChallengeRoster, e))?
    {
        return Err(fault(
            SelectionServiceStage::ChallengeRoster,
            StoreError::InvalidRecord,
        ));
    }
    let mut globals = result.state.snapshot.globals.clone();
    if plan.changed {
        if globals.get("AdventureAccounts").is_none() {
            globals["AdventureAccounts"] = json!({});
        }
        globals["AdventureAccounts"][&result.state.snapshot.account.id] = plan.account;
    }
    let row = cached(result)?.clone();
    world_save(
        store,
        result,
        SelectionServiceStage::ChallengeRoster,
        &row,
        &globals,
        plan.changed,
        publisher,
    )?;
    // Source RefreshChallengeRoster's SaveAdventureData is complete before
    // SyncAdventureChallenges attempts its independent town-only reward.
    // Emotion57 returns the same role, and a failed SaveAdventureData
    // unwinds before the adventure HUD/N1763 is published.
    let stage = SelectionServiceStage::ChallengeCapsuleEmotion57;
    let row = selected(result)?.clone();
    if result.state.runtime.phase != "Town"
        || !crate::ordinary3_card_session::selected_matches_current(&result.state.snapshot, &row)
            .map_err(|e| fault(stage, e))?
    {
        return Ok(());
    }
    let globals = &result.state.snapshot.globals;
    let Some(account) = globals
        .get("AdventureAccounts")
        .and_then(|accounts| accounts.get(&row.account_id))
    else {
        return Ok(());
    };
    let Some(claimed) = catalog
        .claim_capsule_emotion57(account)
        .map_err(|e| fault(stage, e))?
    else {
        return Ok(());
    };
    let mut next = globals.clone();
    next["AdventureAccounts"][&row.account_id] = claimed;
    let physical = cached(result)?.clone();
    world_save(store, result, stage, &physical, &next, true, publisher)
}
fn initialize_arad<P>(
    store: &NativeMysqlStore,
    result: &mut SelectionSessionResult,
    entropy: Option<&crate::arad_progress::ObservedAradCampaignEntropy>,
    now: i64,
    publisher: &mut P,
) -> Result<(), SelectionFault>
where
    P: FnMut(SelectionPublication, &mut SelectionSessionState) -> Result<(), StoreError>,
{
    let row = cached(result)?.clone();
    let snapshot = &result.state.snapshot;
    let globals = crate::adventure_day::arad_globals(snapshot, now, entropy)
        .map_err(|e| fault(SelectionServiceStage::AradSave, e))?;
    let attempted = globals != snapshot.globals;
    world_save(
        store,
        result,
        SelectionServiceStage::AradSave,
        &row,
        &globals,
        attempted,
        publisher,
    )
}
fn guild_login<P>(
    store: &NativeMysqlStore,
    result: &mut SelectionSessionResult,
    context: &SelectionContext<'_>,
    now: i64,
    publisher: &mut P,
) -> Result<(), SelectionFault>
where
    P: FnMut(SelectionPublication, &mut SelectionSessionState) -> Result<(), StoreError>,
{
    let mut roster = context.all_characters.to_vec();
    for role in &result.state.snapshot.characters {
        if let Some(existing) = roster.iter_mut().find(|old| old.id == role.id) {
            *existing = role.clone();
        } else {
            roster.push(role.clone());
        }
    }
    let plan = NativeGuildEntry::prepare(
        &result.state.snapshot.globals,
        &physical_selected(result)?,
        &roster,
        now,
        context.guild_runtime,
    )
    .map_err(|e| fault(SelectionServiceStage::GuildSave, e))?;
    result.state.scene_guild = plan.scene_guild;
    result.state.scene_circle = plan.scene_circle;
    let mut packets = plan.packets.into_iter();
    let pending = packets.next().ok_or_else(|| {
        fault(
            SelectionServiceStage::GuildPending,
            StoreError::InvalidRecord,
        )
    })?;
    if pending.class != 0 || pending.opcode != 308 {
        return Err(fault(
            SelectionServiceStage::GuildPending,
            StoreError::InvalidRecord,
        ));
    }
    publish(
        result,
        SelectionServiceStage::GuildPending,
        vec![pending],
        false,
        publisher,
    )?;
    let mut globals = result.state.snapshot.globals.clone();
    let attempted = plan.book.is_some();
    if let Some(book) = plan.book {
        globals["Guilds"] = book;
    }
    // GuildLogin is direct SaveFile: do not prune its spent-item references.
    // A definite storage rejection is a GuildDo failure reply, not a
    // selection abort. Publication failures and unknown commits remain fatal.
    match store.save_native_world_stage(&result.state.snapshot, &plan.row, &globals, attempted) {
        Ok(saved) => {
            result.state.snapshot = saved.snapshot;
            publish(
                result,
                SelectionServiceStage::GuildSave,
                Vec::new(),
                attempted,
                publisher,
            )?;
        }
        Err(error @ StoreError::Unavailable) if attempted => {
            result
                .caught
                .push(fault(SelectionServiceStage::GuildSave, error));
            let rejected = NativeGuildEntry::rejected_save(
                &result.state.snapshot.globals,
                &physical_selected(result)?,
                &roster,
                now,
                context.guild_runtime,
            )
            .map_err(|e| fault(SelectionServiceStage::GuildSave, e))?;
            let mut rejected_packets = rejected.packets.into_iter();
            if !rejected_packets
                .next()
                .is_some_and(|p| p.class == 0 && p.opcode == 308)
            {
                return Err(fault(
                    SelectionServiceStage::GuildPending,
                    StoreError::InvalidRecord,
                ));
            }
            publish(
                result,
                SelectionServiceStage::GuildSave,
                Vec::new(),
                false,
                publisher,
            )?;
            result.state.guild_circles = rejected.circles;
            return publish(
                result,
                SelectionServiceStage::GuildPublish,
                rejected_packets.collect(),
                false,
                publisher,
            );
        }
        Err(error) => return Err(fault(SelectionServiceStage::GuildSave, error)),
    }
    if attempted {
        reload_selected(result)?;
        refresh_accepted(result)?;
    }
    result.state.guild_circles = plan.circles;
    publish(
        result,
        SelectionServiceStage::GuildPublish,
        packets.collect(),
        false,
        publisher,
    )
}
fn grave_mail<P>(
    store: &NativeMysqlStore,
    result: &mut SelectionSessionResult,
    now: i64,
    publisher: &mut P,
) -> Result<TownMailbox, SelectionFault>
where
    P: FnMut(SelectionPublication, &mut SelectionSessionState) -> Result<(), StoreError>,
{
    let mut view = selected(result)?.clone();
    let mut state = view
        .state()
        .map_err(|e| fault(SelectionServiceStage::GraveDocument, e))?;
    // This is only the separate Grave delivery planner, not a second highest
    // mail retry when that earlier marker/document save was rejected.
    state["level100_highest_mail_sent"] = json!(true);
    view.state_json = state.to_string();
    let cached = result.state.auction.as_ref().ok_or_else(|| {
        fault(
            SelectionServiceStage::GraveDocument,
            StoreError::InvalidRecord,
        )
    })?;
    let plan = crate::mailbox::prepare_mail(cached.document.as_ref(), &view, now)
        .map_err(|e| fault(SelectionServiceStage::GraveDocument, e))?;
    let mut notices = plan.notifications;
    if plan.document.as_ref() != cached.document.as_ref() {
        let document = plan.document.ok_or_else(|| {
            fault(
                SelectionServiceStage::GraveDocument,
                StoreError::InvalidRecord,
            )
        })?;
        match store.commit_auction_document(cached, document) {
            Ok(saved) => {
                result.state.auction = Some(saved);
                publish(
                    result,
                    SelectionServiceStage::GraveDocument,
                    Vec::new(),
                    true,
                    publisher,
                )?;
            }
            Err(error @ (StoreError::Unavailable | StoreError::RevisionConflict)) => {
                result
                    .caught
                    .push(fault(SelectionServiceStage::GraveDocument, error));
                let original = result
                    .state
                    .auction
                    .as_ref()
                    .and_then(|d| d.document.as_ref())
                    .ok_or_else(|| {
                        fault(
                            SelectionServiceStage::GraveDocument,
                            StoreError::InvalidRecord,
                        )
                    })?;
                let current = crate::festival::NativeFestivalCatalog::pinned()
                    .map_err(|e| fault(SelectionServiceStage::GraveDocument, e))?
                    .normalize_account(
                        original
                            .get("Festivals")
                            .and_then(|v| v.get(&view.account_id)),
                    )
                    .map_err(|e| fault(SelectionServiceStage::GraveDocument, e))?;
                notices.festival = Some(current);
                notices.grave = Some(crate::mailbox::GraveNotice {
                    after: 0,
                    text: "冥灵之塔奖励已保留，重新进入角色时会再次投递。".to_owned(),
                    pending: true,
                });
            }
            Err(error) => return Err(fault(SelectionServiceStage::GraveDocument, error)),
        }
    }
    Ok(notices)
}
