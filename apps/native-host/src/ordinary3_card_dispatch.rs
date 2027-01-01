//! Ordinary solo card dispatch assembly. Every original store call remains an
//! independent stage; publisher failure stops later stages without undoing an
//! earlier asset, document, or confirmation commit.
use crate::{
    ordinary3_card_session::{self, CardClock, CardCommandAction, CardCommandContext, CardStage},
    ordinary3_combat::{LootRandom, TrustedLootRandom},
    ordinary3_exit::Ordinary3ExitContext,
    ordinary3_exit_session,
    ordinary3_session::{
        self, OrdinaryCommandContext, OrdinarySessionResult, OrdinarySessionState, OrdinaryStage,
    },
    ordinary3_settlement::{self, CardUiContext, ClearBoosts},
    ordinary3_settlement_session::{self, SettlementClock, SettlementServiceContext},
    store::{NativeMysqlStore, StoreError, TownRestOperation},
    town_entry::EntryPacket,
    town_rest::{TownRestCache, TownRestClock, TownRestContext},
};

#[derive(Clone)]
pub struct CardDispatchState {
    pub ordinary: OrdinarySessionState,
    pub rest: Option<TownRestCache>,
}
#[derive(Clone, Copy)]
pub struct CardDispatchClock {
    pub card: CardClock,
    pub monotonic: i64,
}
/// Runtime predicates for C46, including a story clear requested from C42/C72.
/// The factory host has no active events.
#[derive(Clone, Copy)]
pub struct CardSettlementInputs {
    pub boosts: ClearBoosts,
    pub activities_master_enabled: bool,
    pub guild_present: bool,
    pub guild_solo: bool,
    pub opal_active: bool,
    pub remaining_fatigue: u16,
    pub fatigue_limit: u16,
}
pub struct CardDispatchContext<'a> {
    pub command: OrdinaryCommandContext<'a>,
    pub free_fatigue: bool,
    pub settlement: Option<CardSettlementInputs>,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CardDispatchStage {
    Guard,
    Card(CardStage),
    Ui,
    ExitRest,
    ExitTitle,
    Exit,
    TownRest,
    Common(OrdinaryStage),
    Appearance,
}
#[derive(Clone, Copy, Debug)]
pub struct CardDispatchFault {
    pub stage: CardDispatchStage,
    pub error: StoreError,
}
pub struct CardDispatchPublication {
    pub stage: CardDispatchStage,
    pub state: CardDispatchState,
    pub packets: Vec<EntryPacket>,
}
pub struct CardDispatchResult {
    pub state: CardDispatchState,
    pub close_transport: bool,
    pub failure: Option<CardDispatchFault>,
    pub caught: Vec<CardDispatchFault>,
}
fn fault(stage: CardDispatchStage, error: StoreError) -> CardDispatchFault {
    CardDispatchFault { stage, error }
}
fn publish<P, C>(
    result: &mut CardDispatchResult,
    stage: CardDispatchStage,
    packets: Vec<EntryPacket>,
    clock: &mut C,
    publisher: &mut P,
) -> Result<(), CardDispatchFault>
where
    P: FnMut(CardDispatchPublication) -> Result<(), StoreError>,
    C: FnMut() -> CardDispatchClock,
{
    if packets.is_empty() {
        return publisher(CardDispatchPublication {
            stage,
            state: result.state.clone(),
            packets,
        })
        .map_err(|e| fault(stage, e));
    }
    for packet in packets {
        if packet.class == 0 && packet.opcode == 2 && packet.body.first() == Some(&1) {
            result.state.rest = crate::town_rest_session::profile(
                Some(&result.state.ordinary.character),
                &result.state.ordinary.runtime.phase,
                result.state.rest.as_ref(),
                clock().monotonic,
                true,
            )
            .map_err(|e| fault(stage, e))?;
        }
        publisher(CardDispatchPublication {
            stage,
            state: result.state.clone(),
            packets: vec![packet],
        })
        .map_err(|e| fault(stage, e))?;
    }
    Ok(())
}
fn cards<P, C, R>(
    store: &NativeMysqlStore,
    result: &mut CardDispatchResult,
    context: &CardCommandContext<'_>,
    random: &mut R,
    clock: &mut C,
    publisher: &mut P,
) -> Result<bool, CardDispatchFault>
where
    P: FnMut(CardDispatchPublication) -> Result<(), StoreError>,
    C: FnMut() -> CardDispatchClock,
    R: LootRandom,
{
    let old = result.state.ordinary.clone();
    let at = clock;
    let next = ordinary3_card_session::execute_observed(
        store,
        old,
        context,
        random,
        || at().card,
        |event| {
            result.state.ordinary = event.state;
            // Card core never emits N2, so a second clock borrow is unnecessary.
            publisher(CardDispatchPublication {
                stage: CardDispatchStage::Card(event.stage),
                state: result.state.clone(),
                packets: event.packets,
            })
        },
    );
    result.state.ordinary = next.state;
    result.caught.extend(
        next.caught
            .into_iter()
            .map(|e| fault(CardDispatchStage::Card(e.stage), e.error)),
    );
    if let Some(e) = next.failure {
        return Err(fault(CardDispatchStage::Card(e.stage), e.error));
    }
    Ok(next.town_exit_requested)
}
pub fn execute<P, C>(
    store: &NativeMysqlStore,
    state: CardDispatchState,
    context: &CardDispatchContext<'_>,
    clock: C,
    publisher: P,
) -> CardDispatchResult
where
    P: FnMut(CardDispatchPublication) -> Result<(), StoreError>,
    C: FnMut() -> CardDispatchClock,
{
    execute_observed(
        store,
        state,
        context,
        &mut TrustedLootRandom,
        clock,
        publisher,
    )
}
/// Captured legal free choices are restricted to the source/catalog edge.
pub fn execute_observed<P, C, R>(
    store: &NativeMysqlStore,
    state: CardDispatchState,
    context: &CardDispatchContext<'_>,
    random: &mut R,
    clock: C,
    publisher: P,
) -> CardDispatchResult
where
    P: FnMut(CardDispatchPublication) -> Result<(), StoreError>,
    C: FnMut() -> CardDispatchClock,
    R: LootRandom,
{
    execute_mode(store, state, context, random, clock, publisher, false)
}

/// Production c1 socket completes its appearance hook lazily after the same
/// core/rest/mail/Adventure wrapper. Historical component callers retain the
/// original 68 appearance producer through execute/execute_observed.
pub fn execute_without_appearance<P, C>(
    store: &NativeMysqlStore,
    state: CardDispatchState,
    context: &CardDispatchContext<'_>,
    clock: C,
    publisher: P,
) -> CardDispatchResult
where
    P: FnMut(CardDispatchPublication) -> Result<(), StoreError>,
    C: FnMut() -> CardDispatchClock,
{
    execute_mode(
        store,
        state,
        context,
        &mut TrustedLootRandom,
        clock,
        publisher,
        true,
    )
}

fn execute_mode<P, C, R>(
    store: &NativeMysqlStore,
    state: CardDispatchState,
    context: &CardDispatchContext<'_>,
    random: &mut R,
    mut clock: C,
    mut publisher: P,
    defer_appearance: bool,
) -> CardDispatchResult
where
    P: FnMut(CardDispatchPublication) -> Result<(), StoreError>,
    C: FnMut() -> CardDispatchClock,
    R: LootRandom,
{
    let mut result = CardDispatchResult {
        state,
        close_transport: false,
        failure: None,
        caught: Vec::new(),
    };
    if let Err(e) = dispatch(
        store,
        &mut result,
        context,
        random,
        &mut clock,
        &mut publisher,
        defer_appearance,
    ) {
        result.close_transport = true;
        result.failure = Some(e);
    }
    result
}
fn pending_story_clear(r: &crate::room_loading::RoomRuntime, opcode: u16) -> bool {
    matches!(opcode, 42 | 72)
        && r.campaign86
        && r.phase == "Dungeon"
        && r.settlement_started
        && !r.settlement_published
}

fn pending_clear_rejection(opcode: u16, body: &[u8]) -> EntryPacket {
    let mut reason = vec![0, 20, 0];
    if opcode == 72 {
        reason.push(body.get(1).copied().unwrap_or(0));
    }
    EntryPacket {
        class: 1,
        opcode,
        body: reason,
        compressed: false,
    }
}

fn dispatch<P, C, R>(
    store: &NativeMysqlStore,
    result: &mut CardDispatchResult,
    context: &CardDispatchContext<'_>,
    random: &mut R,
    clock: &mut C,
    publisher: &mut P,
    defer_appearance: bool,
) -> Result<(), CardDispatchFault>
where
    P: FnMut(CardDispatchPublication) -> Result<(), StoreError>,
    C: FnMut() -> CardDispatchClock,
    R: LootRandom,
{
    let ctx = &context.command;
    if !matches!(ctx.opcode, 39 | 42 | 43 | 46 | 69 | 70 | 71 | 72 | 1715)
        || ctx.opcode == 1715 && !ctx.body.is_empty()
        || ctx.battle_pass_open
    {
        return Err(fault(CardDispatchStage::Guard, StoreError::InvalidRecord));
    }
    let before = result.state.ordinary.character.clone();
    if !ctx.current_owner && ctx.opcode != 1715 {
        return publish(
            result,
            CardDispatchStage::Guard,
            vec![EntryPacket {
                class: 1,
                opcode: ctx.opcode,
                body: vec![0, 20, 0],
                compressed: false,
            }],
            clock,
            publisher,
        );
    }
    // DispatchCore's original automatic hook precedes the opcode switch.
    let poll = clock().card.ticks;
    cards(
        store,
        result,
        &CardCommandContext {
            action: CardCommandAction::Automatic { poll_ticks: poll },
            body: &[],
            current_owner: ctx.current_owner,
        },
        random,
        clock,
        publisher,
    )?;
    // Story clients may leave immediately after N31 without sending C46.
    // Use the same settlement core and keep the original exit body for C72.
    let pending = pending_story_clear(&result.state.ordinary.runtime, ctx.opcode);
    if pending || ctx.opcode == 46 {
        let command = OrdinaryCommandContext {
            opcode: 46,
            body: if pending { &[] } else { ctx.body },
            ..*ctx
        };
        let inputs = context
            .settlement
            .ok_or_else(|| fault(CardDispatchStage::Guard, StoreError::InvalidRecord))?;
        let next = ordinary3_settlement_session::execute_core_with_random(
            store,
            result.state.ordinary.clone(),
            &SettlementServiceContext {
                command: &command,
                boosts: inputs.boosts,
                activities_master_enabled: inputs.activities_master_enabled,
                guild_present: inputs.guild_present,
                guild_solo: inputs.guild_solo,
                opal_active: inputs.opal_active,
                remaining_fatigue: inputs.remaining_fatigue,
                fatigue_limit: inputs.fatigue_limit,
                free_fatigue: context.free_fatigue,
            },
            random,
            || {
                let at = clock().card;
                SettlementClock {
                    now: at.unix_seconds,
                    ticks: at.ticks,
                }
            },
            |event| {
                result.state.ordinary = event.state;
                publisher(CardDispatchPublication {
                    stage: CardDispatchStage::Common(event.stage),
                    state: result.state.clone(),
                    packets: event.packets,
                })
            },
        );
        adopt_common(result, next)?;
        if pending && !result.state.ordinary.runtime.settlement_published {
            return publish(
                result,
                CardDispatchStage::Guard,
                vec![pending_clear_rejection(ctx.opcode, ctx.body)],
                clock,
                publisher,
            );
        }
    }
    let exit = match ctx.opcode {
        71 | 72 => cards(
            store,
            result,
            &CardCommandContext {
                action: if ctx.opcode == 71 {
                    CardCommandAction::Claim
                } else {
                    CardCommandAction::Choice
                },
                body: ctx.body,
                current_owner: ctx.current_owner,
            },
            random,
            clock,
            publisher,
        )?,
        69 | 70 => {
            ui(result, context, random, clock, publisher)?;
            false
        }
        42 => {
            // Claim the free card before town teardown even without a C70.
            cards(
                store,
                result,
                &CardCommandContext {
                    action: CardCommandAction::ExitFree,
                    body: &[],
                    current_owner: ctx.current_owner,
                },
                random,
                clock,
                publisher,
            )?;
            true
        }
        46 => false,
        43 if ctx.fd72_stale_ground_feedback
            && crate::stale_ground_pickup::rejected(
                &result.state.ordinary.runtime,
                Some(&result.state.ordinary.character),
                Some(&result.state.ordinary.snapshot.account.id),
                ctx.body,
            )
            .is_some() =>
        {
            let packet = crate::stale_ground_pickup::rejected(
                &result.state.ordinary.runtime,
                Some(&result.state.ordinary.character),
                Some(&result.state.ordinary.snapshot.account.id),
                ctx.body,
            )
            .ok_or_else(|| fault(CardDispatchStage::Guard, StoreError::InvalidRecord))?;
            publish(
                result,
                CardDispatchStage::Common(OrdinaryStage::Core43),
                vec![packet],
                clock,
                publisher,
            )?;
            false
        }
        39 | 43 => {
            let next = ordinary3_session::execute_core(
                store,
                result.state.ordinary.clone(),
                ctx,
                || clock().card.unix_seconds,
                |event| {
                    result.state.ordinary = event.state;
                    publisher(CardDispatchPublication {
                        stage: CardDispatchStage::Common(event.stage),
                        state: result.state.clone(),
                        packets: event.packets,
                    })
                },
            );
            adopt_common(result, next)?;
            false
        }
        _ => false,
    };
    if exit {
        leave(store, result, context, false, clock, publisher)?;
    }
    // Original wrapper: town rest, recovery, post-auto, then mail/205/Adventure.
    rest(store, result, context, clock, publisher)?;
    if result.state.ordinary.runtime.phase == "Town"
        && (matches!(ctx.opcode, 42 | 72) || before != result.state.ordinary.character)
    {
        cards(
            store,
            result,
            &CardCommandContext {
                action: CardCommandAction::ResumeMail,
                body: &[],
                current_owner: ctx.current_owner,
            },
            random,
            clock,
            publisher,
        )?;
    }
    let poll = clock().card.ticks;
    cards(
        store,
        result,
        &CardCommandContext {
            action: CardCommandAction::Automatic { poll_ticks: poll },
            body: &[],
            current_owner: ctx.current_owner,
        },
        random,
        clock,
        publisher,
    )?;
    // Only 39/42/46 have the unconditional challenge hook. An unchanged
    // repeated card or empty heartbeat must not refresh another role's ledger.
    let now = clock().card.unix_seconds;
    let service_day =
        i32::try_from(dof100_domain::FatigueDay::from_unix_seconds(now).ordinal() + 719_162)
            .map_err(|_| fault(CardDispatchStage::Guard, StoreError::InvalidRecord))?;
    let needs_common = matches!(ctx.opcode, 39 | 42 | 46)
        || before.level != result.state.ordinary.character.level
        || before.state_json != result.state.ordinary.character.state_json
        || ctx.arad_refresh_at > 0 && now >= ctx.arad_refresh_at
        || result.state.ordinary.adventure.day < service_day;
    if !needs_common {
        return if defer_appearance {
            Ok(())
        } else {
            appearance(result, context, clock, publisher)
        };
    }
    let mut common = OrdinarySessionResult {
        state: result.state.ordinary.clone(),
        close_transport: false,
        failure: None,
        caught: Vec::new(),
    };
    let completed = ordinary3_session::finish_core(
        store,
        &mut common,
        &before,
        ctx,
        &mut || clock().card.unix_seconds,
        &mut |event| {
            result.state.ordinary = event.state;
            publisher(CardDispatchPublication {
                stage: CardDispatchStage::Common(event.stage),
                state: result.state.clone(),
                packets: event.packets,
            })
        },
    );
    adopt_common(result, common)?;
    completed.map_err(|e| fault(CardDispatchStage::Common(e.stage), e.error))?;
    if defer_appearance {
        Ok(())
    } else {
        appearance(result, context, clock, publisher)
    }
}
/// Independently admitted ordinary story clear/return. This entry never
/// invokes the legacy base-card guard, paid-card, auto timer or mail path.
pub(crate) fn execute_story3145<P, C>(
    store: &NativeMysqlStore,
    state: CardDispatchState,
    context: &CardDispatchContext<'_>,
    clock: C,
    publisher: P,
) -> CardDispatchResult
where
    P: FnMut(CardDispatchPublication) -> Result<(), StoreError>,
    C: FnMut() -> CardDispatchClock,
{
    execute_story(
        store,
        state,
        context,
        clock,
        publisher,
        (false, false, false, false),
    )
}

/// Same ordinary clear dispatcher, restricted to the separate real 3146 witness.
pub(crate) fn execute_story3146<P, C>(
    store: &NativeMysqlStore,
    state: CardDispatchState,
    context: &CardDispatchContext<'_>,
    clock: C,
    publisher: P,
) -> CardDispatchResult
where
    P: FnMut(CardDispatchPublication) -> Result<(), StoreError>,
    C: FnMut() -> CardDispatchClock,
{
    execute_story(
        store,
        state,
        context,
        clock,
        publisher,
        (true, false, false, false),
    )
}

/// Same original stages, restricted to the actual third story terminal.
pub(crate) fn execute_story3147<P, C>(
    store: &NativeMysqlStore,
    state: CardDispatchState,
    context: &CardDispatchContext<'_>,
    clock: C,
    publisher: P,
) -> CardDispatchResult
where
    P: FnMut(CardDispatchPublication) -> Result<(), StoreError>,
    C: FnMut() -> CardDispatchClock,
{
    execute_story(
        store,
        state,
        context,
        clock,
        publisher,
        (false, true, false, false),
    )
}

pub(crate) fn execute_story3148<P, C>(
    store: &NativeMysqlStore,
    state: CardDispatchState,
    context: &CardDispatchContext<'_>,
    clock: C,
    publisher: P,
) -> CardDispatchResult
where
    P: FnMut(CardDispatchPublication) -> Result<(), StoreError>,
    C: FnMut() -> CardDispatchClock,
{
    execute_story(
        store,
        state,
        context,
        clock,
        publisher,
        (false, false, true, false),
    )
}

pub(crate) fn execute_story3149<P, C>(
    store: &NativeMysqlStore,
    state: CardDispatchState,
    context: &CardDispatchContext<'_>,
    clock: C,
    publisher: P,
) -> CardDispatchResult
where
    P: FnMut(CardDispatchPublication) -> Result<(), StoreError>,
    C: FnMut() -> CardDispatchClock,
{
    execute_story(
        store,
        state,
        context,
        clock,
        publisher,
        (false, false, false, true),
    )
}

/// The verified 3150 current terminal path has its own actual clear and
/// card witnesses; no older route's receipt can authorize this execution.
pub(crate) fn execute_story3150<P, C>(
    store: &NativeMysqlStore,
    state: CardDispatchState,
    context: &CardDispatchContext<'_>,
    mut clock: C,
    mut publisher: P,
) -> CardDispatchResult
where
    P: FnMut(CardDispatchPublication) -> Result<(), StoreError>,
    C: FnMut() -> CardDispatchClock,
{
    let mut result = CardDispatchResult {
        state,
        close_transport: false,
        failure: None,
        caught: Vec::new(),
    };
    if let Err(error) = story3150_core(store, &mut result, context, &mut clock, &mut publisher) {
        result.close_transport = true;
        result.failure = Some(error);
    }
    result
}

// The fixed original C46/C42 suffix may publish owner progress and
// challenge changes, but this proven route has no second durable write.
// Check the projected actual candidate before any clear/card transaction.
fn source3150_suffix_preflight(
    state: &OrdinarySessionState,
    before: &crate::store::CharacterRecord,
    character: &crate::store::CharacterRecord,
    globals: &serde_json::Value,
    runtime: &crate::room_loading::RoomRuntime,
    ctx: &OrdinaryCommandContext<'_>,
    now: i64,
) -> Result<(), CardDispatchFault> {
    let mut projected = state.snapshot.clone();
    projected.globals = globals.clone();
    let row = projected
        .characters
        .iter_mut()
        .find(|r| r.id == character.id)
        .ok_or_else(|| fault(CardDispatchStage::Guard, StoreError::InvalidRecord))?;
    *row = character.clone();
    let logical = crate::selection_switch::source_selected_runtime(&projected, character)
        .map_err(|e| fault(CardDispatchStage::Guard, e))?;
    let post = crate::adventure_session::after_tutorial_command(
        &projected,
        &logical,
        &crate::adventure_session::AdventureCommandContext {
            before,
            runtime,
            cache: &state.adventure,
            now,
            guild: ctx.guild,
        },
    )
    .map_err(|e| fault(CardDispatchStage::Guard, e))?;
    if post.globals != projected.globals {
        return Err(fault(CardDispatchStage::Guard, StoreError::InvalidRecord));
    }
    Ok(())
}
fn settle3150<P, C>(
    store: &NativeMysqlStore,
    result: &mut CardDispatchResult,
    context: &CardDispatchContext<'_>,
    row: &crate::store::CharacterRecord,
    body: &[u8],
    clock: &mut C,
    publisher: &mut P,
) -> Result<bool, CardDispatchFault>
where
    P: FnMut(CardDispatchPublication) -> Result<(), StoreError>,
    C: FnMut() -> CardDispatchClock,
{
    let ctx = &context.command;
    let state = &result.state.ordinary;
    let inputs = context
        .settlement
        .ok_or_else(|| fault(CardDispatchStage::Guard, StoreError::InvalidRecord))?;
    let at = clock().card;
    let settlement_context = ordinary3_settlement::OrdinarySettlementContext {
        runtime: &state.runtime,
        cards: &state.runtime.cards,
        current_owner: ctx.current_owner,
        now: at.unix_seconds,
        now_ticks: at.ticks,
        adventure_level: i32::from(state.adventure.progress.level),
        remaining_fatigue: inputs.remaining_fatigue,
        fatigue_limit: inputs.fatigue_limit,
        boosts: inputs.boosts,
        opal_active: inputs.opal_active,
        activities_master_enabled: inputs.activities_master_enabled,
        guild_present: inputs.guild_present,
        guild_solo: inputs.guild_solo,
        store_ok: true,
    };
    let plan = crate::story3150_settlement::plan46(
        &state.snapshot,
        row,
        body,
        &settlement_context,
        &mut TrustedLootRandom,
    )
    .map_err(|e| {
        fault(
            CardDispatchStage::Common(OrdinaryStage::SettlementExperienceSave),
            e,
        )
    })?;
    let candidate = plan
        .candidate
        .as_ref()
        .ok_or_else(|| fault(CardDispatchStage::Guard, StoreError::InvalidRecord))?;
    let globals = plan
        .candidate_globals
        .as_ref()
        .ok_or_else(|| fault(CardDispatchStage::Guard, StoreError::InvalidRecord))?;
    if !plan.requires_save || !plan.runtime.settlement_published {
        return Err(fault(CardDispatchStage::Guard, StoreError::InvalidRecord));
    }
    source3150_suffix_preflight(
        state,
        &state.character,
        candidate,
        globals,
        &plan.runtime,
        ctx,
        at.unix_seconds,
    )?;
    // Retain actual frozen original draw, before attempting its independent
    // clear commit. A failed save never publishes a completed result.
    result.state.ordinary.runtime.cards = plan.cards.clone();
    publish(
        result,
        CardDispatchStage::Common(OrdinaryStage::SettlementAdopted),
        Vec::new(),
        clock,
        publisher,
    )?;
    let saved = match store.save_native_world_no_cera_delta_stage(
        &result.state.ordinary.snapshot,
        candidate,
        globals,
        true,
    ) {
        Ok(saved) => saved,
        Err(error @ (StoreError::Unavailable | StoreError::RevisionConflict)) => {
            result.caught.push(fault(
                CardDispatchStage::Common(OrdinaryStage::SettlementExperienceSave),
                error,
            ));
            return Ok(false);
        }
        Err(error) => {
            return Err(fault(
                CardDispatchStage::Common(OrdinaryStage::SettlementExperienceSave),
                error,
            ));
        }
    };
    if saved.character != *candidate || saved.snapshot.globals != *globals {
        return Err(fault(CardDispatchStage::Guard, StoreError::InvalidRecord));
    }
    let proof = crate::story3150_settlement::verify_clear_saved(
        &result.state.ordinary.snapshot,
        row,
        &result.state.ordinary.runtime,
        ctx.current_owner,
        &saved.snapshot,
        candidate,
        at.unix_seconds,
    )
    .map_err(|e| fault(CardDispatchStage::Guard, e))?;
    result.state.ordinary.snapshot = saved.snapshot;
    result.state.ordinary.character = crate::selection_switch::source_selected_runtime(
        &result.state.ordinary.snapshot,
        &saved.character,
    )
    .map_err(|e| fault(CardDispatchStage::Guard, e))?;
    result.state.ordinary.runtime = plan.runtime;
    result.state.ordinary.runtime.story3150_settled = Some(proof);
    publish(
        result,
        CardDispatchStage::Common(OrdinaryStage::SettlementResult),
        plan.packets,
        clock,
        publisher,
    )?;
    Ok(true)
}

fn claim3150<P, C>(
    store: &NativeMysqlStore,
    result: &mut CardDispatchResult,
    context: &CardDispatchContext<'_>,
    row: &crate::store::CharacterRecord,
    outer_before: &crate::store::CharacterRecord,
    clock: &mut C,
    publisher: &mut P,
) -> Result<(), CardDispatchFault>
where
    P: FnMut(CardDispatchPublication) -> Result<(), StoreError>,
    C: FnMut() -> CardDispatchClock,
{
    let at = clock().card;
    let state = &result.state.ordinary;
    let claim_context = crate::ordinary3_cards::CardClaimContext {
        runtime: &state.runtime,
        cards: &state.runtime.cards,
        current_owner: context.command.current_owner,
        now: at.unix_seconds,
        now_ticks: at.ticks,
        mailbox: None,
        persisted_mailbox: None,
        asset_store_ok: true,
        reserve_store_ok: false,
        mail_store_ok: false,
        confirm_store_ok: false,
    };
    let plan = crate::story3150_settlement::plan_free_card(
        &state.snapshot,
        row,
        &claim_context,
        &mut TrustedLootRandom,
    )
    .map_err(|e| fault(CardDispatchStage::Card(CardStage::AssetSave), e))?;
    let candidate = plan
        .asset_candidate
        .as_ref()
        .ok_or_else(|| fault(CardDispatchStage::Guard, StoreError::InvalidRecord))?;
    if !plan.runtime.cards.free_card_claimed
        || plan.reserve_candidate.is_some()
        || plan.mail_candidate.is_some()
        || plan.confirm_candidate.is_some()
    {
        return Err(fault(CardDispatchStage::Guard, StoreError::InvalidRecord));
    }
    source3150_suffix_preflight(
        state,
        outer_before,
        &candidate.character,
        &candidate.globals,
        &plan.runtime,
        &context.command,
        at.unix_seconds,
    )?;
    let saved = store
        .save_native_world_no_cera_delta_stage(
            &state.snapshot,
            &candidate.character,
            &candidate.globals,
            true,
        )
        .map_err(|e| fault(CardDispatchStage::Card(CardStage::AssetSave), e))?;
    if saved.character != candidate.character || saved.snapshot.globals != candidate.globals {
        return Err(fault(CardDispatchStage::Guard, StoreError::InvalidRecord));
    }
    let proof = crate::story3150_settlement::verify_card_saved(
        &state.snapshot,
        row,
        &state.runtime,
        context.command.current_owner,
        (&saved.snapshot, &saved.character, &plan.runtime),
        at.unix_seconds,
    )
    .map_err(|e| fault(CardDispatchStage::Guard, e))?;
    result.state.ordinary.snapshot = saved.snapshot;
    result.state.ordinary.character = crate::selection_switch::source_selected_runtime(
        &result.state.ordinary.snapshot,
        &saved.character,
    )
    .map_err(|e| fault(CardDispatchStage::Guard, e))?;
    result.state.ordinary.runtime = plan.runtime;
    result.state.ordinary.runtime.story3150_claimed = Some(proof);
    publish(
        result,
        CardDispatchStage::Card(CardStage::CorePacket),
        plan.packets,
        clock,
        publisher,
    )
}

fn story3150_core<P, C>(
    store: &NativeMysqlStore,
    result: &mut CardDispatchResult,
    context: &CardDispatchContext<'_>,
    clock: &mut C,
    publisher: &mut P,
) -> Result<(), CardDispatchFault>
where
    P: FnMut(CardDispatchPublication) -> Result<(), StoreError>,
    C: FnMut() -> CardDispatchClock,
{
    let ctx = &context.command;
    let before = result.state.ordinary.character.clone();
    let state = &result.state.ordinary;
    let mut row = physical(state).map_err(|e| fault(CardDispatchStage::Guard, e))?;
    let now = clock().card.unix_seconds;
    if !ctx.current_owner
        || !ordinary3_card_session::selected_matches_current(&state.snapshot, &before)
            .map_err(|e| fault(CardDispatchStage::Guard, e))?
        || state.runtime.story3150_terminal.is_none()
        || state.runtime.siroco_chain_quest != 3150
        || state.runtime.dungeon_id != 8
        || state.runtime.phase != "Dungeon"
        || state.adventure.owner != row.id
        || state.adventure.day
            != crate::journey::service_day(now).map_err(|e| fault(CardDispatchStage::Guard, e))?
        || (ctx.arad_refresh_at > 0 && now >= ctx.arad_refresh_at)
        || !matches!(ctx.opcode, 46 | 42)
        || (ctx.opcode == 46 && ctx.body.len() != 16)
        || (ctx.opcode == 42 && !ctx.body.is_empty())
    {
        return Err(fault(CardDispatchStage::Guard, StoreError::InvalidRecord));
    }
    if !state.runtime.settlement_published {
        let actual_body = if ctx.opcode == 42 {
            &[0; 16][..]
        } else {
            ctx.body
        };
        if !settle3150(store, result, context, &row, actual_body, clock, publisher)? {
            if ctx.opcode == 42 {
                publish(
                    result,
                    CardDispatchStage::Exit,
                    vec![EntryPacket {
                        class: 1,
                        opcode: 42,
                        body: vec![0, 20, 0],
                        compressed: false,
                    }],
                    clock,
                    publisher,
                )?;
            }
            return Ok(());
        }
        row = physical(&result.state.ordinary).map_err(|e| fault(CardDispatchStage::Guard, e))?;
    } else if ctx.opcode == 46 {
        // Source duplicate settlement is a no-write, no-result repeat.
        return Ok(());
    }
    if ctx.opcode == 42 {
        if !result.state.ordinary.runtime.cards.free_card_claimed {
            claim3150(store, result, context, &row, &before, clock, publisher)?;
        }
        let state = &result.state.ordinary;
        let row = physical(state).map_err(|e| fault(CardDispatchStage::Guard, e))?;
        if !state
            .runtime
            .story3150_claimed
            .as_ref()
            .ok_or_else(|| fault(CardDispatchStage::Guard, StoreError::InvalidRecord))?
            .matches_current(&state.snapshot, &row, &state.runtime, ctx.current_owner)
            .map_err(|e| fault(CardDispatchStage::Guard, e))?
        {
            return Err(fault(CardDispatchStage::Guard, StoreError::InvalidRecord));
        }
        if !leave(store, result, context, true, clock, publisher)? {
            return Ok(());
        }
        rest(store, result, context, clock, publisher)?;
    }
    let mut common = OrdinarySessionResult {
        state: result.state.ordinary.clone(),
        close_transport: false,
        failure: None,
        caught: Vec::new(),
    };
    let completed = ordinary3_session::finish_core(
        store,
        &mut common,
        &before,
        ctx,
        &mut || clock().card.unix_seconds,
        &mut |event| {
            result.state.ordinary = event.state;
            publisher(CardDispatchPublication {
                stage: CardDispatchStage::Common(event.stage),
                state: result.state.clone(),
                packets: event.packets,
            })
        },
    );
    adopt_common(result, common)?;
    completed.map_err(|e| fault(CardDispatchStage::Common(e.stage), e.error))?;
    appearance(result, context, clock, publisher)
}
fn execute_story<P, C>(
    store: &NativeMysqlStore,
    state: CardDispatchState,
    context: &CardDispatchContext<'_>,
    mut clock: C,
    mut publisher: P,
    route: (bool, bool, bool, bool),
) -> CardDispatchResult
where
    P: FnMut(CardDispatchPublication) -> Result<(), StoreError>,
    C: FnMut() -> CardDispatchClock,
{
    let mut result = CardDispatchResult {
        state,
        close_transport: false,
        failure: None,
        caught: Vec::new(),
    };
    if let Err(error) = story_core(
        store,
        &mut result,
        context,
        &mut clock,
        &mut publisher,
        route,
    ) {
        result.close_transport = true;
        result.failure = Some(error);
    }
    result
}
fn settle_story<P, C>(
    store: &NativeMysqlStore,
    result: &mut CardDispatchResult,
    context: &CardDispatchContext<'_>,
    selected: (&crate::store::CharacterRecord, &[u8]),
    clock: &mut C,
    publisher: &mut P,
    route: (bool, bool, bool, bool),
) -> Result<bool, CardDispatchFault>
where
    P: FnMut(CardDispatchPublication) -> Result<(), StoreError>,
    C: FnMut() -> CardDispatchClock,
{
    let ctx = &context.command;
    let (row, body) = selected;
    let (story3146, story3147, story3148, story3149) = route;
    let mut random = TrustedLootRandom;
    if !result.state.ordinary.runtime.settlement_started
        || result.state.ordinary.runtime.settlement_published
    {
        // Actual duplicate or premature C46 does not save or publish a result.
        return Ok(false);
    }
    let inputs = context
        .settlement
        .ok_or_else(|| fault(CardDispatchStage::Guard, StoreError::InvalidRecord))?;
    let at = clock().card;
    let state = &result.state.ordinary;
    let settlement_context = ordinary3_settlement::OrdinarySettlementContext {
        runtime: &state.runtime,
        cards: &state.runtime.cards,
        current_owner: ctx.current_owner,
        now: at.unix_seconds,
        now_ticks: at.ticks,
        adventure_level: i32::from(state.adventure.progress.level),
        remaining_fatigue: inputs.remaining_fatigue,
        fatigue_limit: inputs.fatigue_limit,
        boosts: inputs.boosts,
        opal_active: inputs.opal_active,
        activities_master_enabled: inputs.activities_master_enabled,
        guild_present: inputs.guild_present,
        guild_solo: inputs.guild_solo,
        store_ok: true,
    };
    let plan = if story3149 {
        crate::story3145_settlement::plan46_story3149(
            &state.snapshot,
            row,
            body,
            &settlement_context,
            &mut random,
        )
    } else if story3148 {
        crate::story3145_settlement::plan46_story3148(
            &state.snapshot,
            row,
            body,
            &settlement_context,
            &mut random,
        )
    } else if story3147 {
        crate::story3145_settlement::plan46_story3147(
            &state.snapshot,
            row,
            body,
            &settlement_context,
            &mut random,
        )
    } else if story3146 {
        crate::story3145_settlement::plan46_story3146(
            &state.snapshot,
            row,
            body,
            &settlement_context,
            &mut random,
        )
    } else {
        crate::story3145_settlement::plan46(
            &state.snapshot,
            row,
            body,
            &settlement_context,
            &mut random,
        )
    }
    .map_err(|e| {
        fault(
            CardDispatchStage::Common(OrdinaryStage::SettlementExperienceSave),
            e,
        )
    })?;
    let candidate = plan
        .candidate
        .as_ref()
        .ok_or_else(|| fault(CardDispatchStage::Guard, StoreError::InvalidRecord))?;
    let globals = plan
        .candidate_globals
        .as_ref()
        .ok_or_else(|| fault(CardDispatchStage::Guard, StoreError::InvalidRecord))?;
    if !plan.requires_save || !plan.runtime.settlement_published {
        return Err(fault(CardDispatchStage::Guard, StoreError::InvalidRecord));
    }
    // Preserve the original draw before attempting the independent story
    // clear commit, but do not adopt settlement publication or send N34/N35.
    result.state.ordinary.runtime.cards = plan.cards.clone();
    publish(
        result,
        CardDispatchStage::Common(OrdinaryStage::SettlementAdopted),
        Vec::new(),
        clock,
        publisher,
    )?;
    let saved = store
        .save_native_world_stage(&result.state.ordinary.snapshot, candidate, globals, true)
        .map_err(|e| {
            fault(
                CardDispatchStage::Common(OrdinaryStage::SettlementExperienceSave),
                e,
            )
        })?;
    let settled = if story3146 {
        Some(
            crate::story3145_settlement::verify_story3146_saved(
                &result.state.ordinary.snapshot,
                row,
                &result.state.ordinary.runtime,
                ctx.current_owner,
                &saved.snapshot,
                candidate,
                &plan.cards,
            )
            .map_err(|e| fault(CardDispatchStage::Guard, e))?
            .ok_or_else(|| fault(CardDispatchStage::Guard, StoreError::InvalidRecord))?,
        )
    } else {
        None
    };
    let settled_third = if story3147 {
        if saved.character != *candidate || saved.snapshot.globals != *globals {
            return Err(fault(CardDispatchStage::Guard, StoreError::InvalidRecord));
        }
        Some(
            crate::story3145_settlement::verify_story3147_saved(
                &result.state.ordinary.snapshot,
                row,
                &result.state.ordinary.runtime,
                ctx.current_owner,
                &saved.snapshot,
                candidate,
                &plan.cards,
            )
            .map_err(|e| fault(CardDispatchStage::Guard, e))?
            .ok_or_else(|| fault(CardDispatchStage::Guard, StoreError::InvalidRecord))?,
        )
    } else {
        None
    };
    let settled_fourth = if story3148 {
        if saved.character != *candidate || saved.snapshot.globals != *globals {
            return Err(fault(CardDispatchStage::Guard, StoreError::InvalidRecord));
        }
        Some(
            crate::story3145_settlement::verify_story3148_saved(
                &result.state.ordinary.snapshot,
                row,
                &result.state.ordinary.runtime,
                ctx.current_owner,
                &saved.snapshot,
                candidate,
                &plan.cards,
            )
            .map_err(|e| fault(CardDispatchStage::Guard, e))?
            .ok_or_else(|| fault(CardDispatchStage::Guard, StoreError::InvalidRecord))?,
        )
    } else {
        None
    };
    let settled_fifth = if story3149 {
        if saved.character != *candidate || saved.snapshot.globals != *globals {
            return Err(fault(CardDispatchStage::Guard, StoreError::InvalidRecord));
        }
        Some(
            crate::story3145_settlement::verify_story3149_saved(
                &result.state.ordinary.snapshot,
                row,
                &result.state.ordinary.runtime,
                ctx.current_owner,
                &saved.snapshot,
                candidate,
                &plan.cards,
            )
            .map_err(|e| fault(CardDispatchStage::Guard, e))?
            .ok_or_else(|| fault(CardDispatchStage::Guard, StoreError::InvalidRecord))?,
        )
    } else {
        None
    };
    result.state.ordinary.snapshot = saved.snapshot;
    result.state.ordinary.character = crate::selection_switch::source_selected_runtime(
        &result.state.ordinary.snapshot,
        &saved.character,
    )
    .map_err(|e| {
        fault(
            CardDispatchStage::Common(OrdinaryStage::SettlementResult),
            e,
        )
    })?;
    result.state.ordinary.runtime = plan.runtime;
    if let Some(settled) = settled {
        result.state.ordinary.runtime.story3146_settled = Some(settled);
    }
    if let Some(settled) = settled_third {
        result.state.ordinary.runtime.story3147_settled = Some(settled);
    }
    if let Some(settled) = settled_fourth {
        result.state.ordinary.runtime.story3148_settled = Some(settled);
    }
    if let Some(settled) = settled_fifth {
        result.state.ordinary.runtime.story3149_settled = Some(settled);
    }
    publish(
        result,
        CardDispatchStage::Common(OrdinaryStage::SettlementResult),
        plan.packets,
        clock,
        publisher,
    )?;

    Ok(true)
}
fn story_core<P, C>(
    store: &NativeMysqlStore,
    result: &mut CardDispatchResult,
    context: &CardDispatchContext<'_>,
    clock: &mut C,
    publisher: &mut P,
    route: (bool, bool, bool, bool),
) -> Result<(), CardDispatchFault>
where
    P: FnMut(CardDispatchPublication) -> Result<(), StoreError>,
    C: FnMut() -> CardDispatchClock,
{
    let (story3146, story3147, story3148, story3149) = route;
    let ctx = &context.command;
    let before = result.state.ordinary.character.clone();
    let mut row =
        physical(&result.state.ordinary).map_err(|e| fault(CardDispatchStage::Guard, e))?;
    let early3147 = story3147
        && ctx.opcode == 42
        && ctx.body.is_empty()
        && result.state.ordinary.runtime.story3147_terminal.is_none()
        && result.state.ordinary.runtime.story3147_settled.is_none()
        && result.state.ordinary.runtime.story3147_entry.is_some();
    let auto3147 = story3147
        && ctx.opcode == 42
        && ctx.body.is_empty()
        && result.state.ordinary.runtime.story3147_terminal.is_some()
        && result.state.ordinary.runtime.story3147_settled.is_none()
        && result.state.ordinary.runtime.settlement_started
        && !result.state.ordinary.runtime.settlement_published
        && result.state.ordinary.runtime.op31_sent;

    if !ordinary3_card_session::selected_matches_current(&result.state.ordinary.snapshot, &before)
        .map_err(|e| fault(CardDispatchStage::Guard, e))?
        || u8::from(story3146) + u8::from(story3147) + u8::from(story3148) + u8::from(story3149) > 1
        || (!story3146
            && !story3147
            && !story3148
            && !story3149
            && !crate::story3145_combat::route_supported(
                &result.state.ordinary.snapshot,
                &row,
                &result.state.ordinary.runtime,
                ctx.current_owner,
            )
            .map_err(|e| fault(CardDispatchStage::Guard, e))?)
        || (story3146
            && (!ctx.current_owner
                || !matches!(ctx.opcode, 46 | 42)
                || (ctx.opcode == 42 && result.state.ordinary.runtime.story3146_settled.is_none())
                || result.state.ordinary.runtime.siroco_chain_quest != 3146
                || result.state.ordinary.runtime.phase != "Dungeon"
                || result.state.ordinary.runtime.story3146_terminal.is_none()))
        || (story3148
            && (!ctx.current_owner
                || !matches!(ctx.opcode, 46 | 42)
                || (ctx.opcode == 42 && result.state.ordinary.runtime.story3148_settled.is_none())
                || result.state.ordinary.runtime.siroco_chain_quest != 3148
                || result.state.ordinary.runtime.dungeon_id != 9
                || result.state.ordinary.runtime.phase != "Dungeon"
                || result.state.ordinary.runtime.story3148_terminal.is_none()))
        || (story3149
            && (!ctx.current_owner
                || !matches!(ctx.opcode, 46 | 42)
                || (ctx.opcode == 42 && result.state.ordinary.runtime.story3149_settled.is_none())
                || result.state.ordinary.runtime.siroco_chain_quest != 3149
                || result.state.ordinary.runtime.dungeon_id != 7
                || result.state.ordinary.runtime.phase != "Dungeon"
                || result.state.ordinary.runtime.story3149_terminal.is_none()))
        || (story3147
            && (!ctx.current_owner
                || !matches!(ctx.opcode, 46 | 42)
                || result.state.ordinary.runtime.siroco_chain_quest != 3147
                || result.state.ordinary.runtime.dungeon_id != 6
                || (if early3147 {
                    !matches!(
                        result.state.ordinary.runtime.phase.as_str(),
                        "DungeonSelect" | "Dungeon"
                    )
                } else {
                    (ctx.opcode == 42
                        && !auto3147
                        && result.state.ordinary.runtime.story3147_settled.is_none())
                        || result.state.ordinary.runtime.phase != "Dungeon"
                        || result.state.ordinary.runtime.story3147_terminal.is_none()
                })))
    {
        return Err(fault(CardDispatchStage::Guard, StoreError::InvalidRecord));
    }
    let mut random = TrustedLootRandom;
    if auto3147 {
        // The original C42 retries the real C46 core before returning.
        // Reuse the actual terminal authority, save and original frozen draw;
        // do not invoke the outer command suffix a second time.
        // The original internal C46 call is empty and selects clearScore=0.
        // Adapt that internal semantic value to the existing narrow C46
        // planner's fixed-size normal input; no client input is accepted here.
        match settle_story(
            store,
            result,
            context,
            (&row, &[0; 16]),
            clock,
            publisher,
            (false, true, false, false),
        ) {
            Ok(true) => {
                row = physical(&result.state.ordinary)
                    .map_err(|e| fault(CardDispatchStage::Guard, e))?;
            }
            Ok(false) => return Err(fault(CardDispatchStage::Guard, StoreError::InvalidRecord)),
            Err(error)
                if error.stage
                    == CardDispatchStage::Common(OrdinaryStage::SettlementExperienceSave)
                    && matches!(
                        error.error,
                        StoreError::Unavailable | StoreError::RevisionConflict
                    ) =>
            {
                // The original pending clear stays live for a genuine retry.
                // The settlement core already retained its original draw.
                result.caught.push(error);
                publish(
                    result,
                    CardDispatchStage::Exit,
                    vec![EntryPacket {
                        class: 1,
                        opcode: 42,
                        body: vec![0, 20, 0],
                        compressed: false,
                    }],
                    clock,
                    publisher,
                )?;
                return Ok(());
            }
            Err(error) => return Err(error),
        }
    }
    match ctx.opcode {
        46 => {
            if !settle_story(
                store,
                result,
                context,
                (&row, ctx.body),
                clock,
                publisher,
                (story3146, story3147, story3148, story3149),
            )? {
                return Ok(());
            }
        }
        42 if ctx.body.is_empty() => {
            if early3147 {
                if !leave(store, result, context, true, clock, publisher)? {
                    return Ok(());
                }
                rest(store, result, context, clock, publisher)?;
            } else {
                if story3149 {
                    let state = &result.state.ordinary;
                    let witness =
                        state.runtime.story3149_settled.as_ref().ok_or_else(|| {
                            fault(CardDispatchStage::Exit, StoreError::InvalidRecord)
                        })?;
                    let entries = if state.runtime.cards.free_card_claimed {
                        witness.claimed_entries(
                            &state.snapshot,
                            &row,
                            &state.runtime,
                            ctx.current_owner,
                        )
                    } else {
                        witness.archive_entries(
                            &state.snapshot,
                            &row,
                            &state.runtime,
                            ctx.current_owner,
                        )
                    }
                    .map_err(|e| fault(CardDispatchStage::Exit, e))?;
                    if entries.is_none()
                        || !crate::story3145_exit::ordinary_story_return_location(
                            &row,
                            &state.runtime,
                        )
                    {
                        return Err(fault(CardDispatchStage::Exit, StoreError::InvalidRecord));
                    }
                } else if story3148 {
                    let state = &result.state.ordinary;
                    let witness =
                        state.runtime.story3148_settled.as_ref().ok_or_else(|| {
                            fault(CardDispatchStage::Exit, StoreError::InvalidRecord)
                        })?;
                    let entries = if state.runtime.cards.free_card_claimed {
                        witness.claimed_entries(
                            &state.snapshot,
                            &row,
                            &state.runtime,
                            ctx.current_owner,
                        )
                    } else {
                        witness.archive_entries(
                            &state.snapshot,
                            &row,
                            &state.runtime,
                            ctx.current_owner,
                        )
                    }
                    .map_err(|e| fault(CardDispatchStage::Exit, e))?;
                    if entries.is_none()
                        || !crate::story3145_exit::ordinary_story_return_location(
                            &row,
                            &state.runtime,
                        )
                    {
                        return Err(fault(CardDispatchStage::Exit, StoreError::InvalidRecord));
                    }
                } else if story3147 {
                    let state = &result.state.ordinary;
                    let witness =
                        state.runtime.story3147_settled.as_ref().ok_or_else(|| {
                            fault(CardDispatchStage::Exit, StoreError::InvalidRecord)
                        })?;
                    let entries = if state.runtime.cards.free_card_claimed {
                        witness.claimed_entries(
                            &state.snapshot,
                            &row,
                            &state.runtime,
                            ctx.current_owner,
                        )
                    } else {
                        witness.archive_entries(
                            &state.snapshot,
                            &row,
                            &state.runtime,
                            ctx.current_owner,
                        )
                    }
                    .map_err(|e| fault(CardDispatchStage::Exit, e))?;
                    if entries.is_none()
                        || !crate::story3145_exit::ordinary_story_return_location(
                            &row,
                            &state.runtime,
                        )
                    {
                        return Err(fault(CardDispatchStage::Exit, StoreError::InvalidRecord));
                    }
                } else if story3146 {
                    let state = &result.state.ordinary;
                    let witness =
                        state.runtime.story3146_settled.as_ref().ok_or_else(|| {
                            fault(CardDispatchStage::Exit, StoreError::InvalidRecord)
                        })?;
                    let entries = if state.runtime.cards.free_card_claimed {
                        witness.claimed_entries(
                            &state.snapshot,
                            &row,
                            &state.runtime,
                            ctx.current_owner,
                        )
                    } else {
                        witness.archive_entries(
                            &state.snapshot,
                            &row,
                            &state.runtime,
                            ctx.current_owner,
                        )
                    }
                    .map_err(|e| fault(CardDispatchStage::Exit, e))?;
                    if entries.is_none()
                        || !crate::story3145_exit::ordinary_story_return_location(
                            &row,
                            &state.runtime,
                        )
                    {
                        return Err(fault(CardDispatchStage::Exit, StoreError::InvalidRecord));
                    }
                } else if !crate::story3145_combat::exit_ready(
                    &result.state.ordinary.snapshot,
                    &row,
                    &result.state.ordinary.runtime,
                    ctx.current_owner,
                )
                .map_err(|e| fault(CardDispatchStage::Exit, e))?
                {
                    return Err(fault(CardDispatchStage::Exit, StoreError::InvalidRecord));
                }
                if !result.state.ordinary.runtime.cards.free_card_claimed {
                    let at = clock().card;
                    let state = &result.state.ordinary;
                    let claim_context = crate::ordinary3_cards::CardClaimContext {
                        runtime: &state.runtime,
                        cards: &state.runtime.cards,
                        current_owner: ctx.current_owner,
                        now: at.unix_seconds,
                        now_ticks: at.ticks,
                        mailbox: None,
                        persisted_mailbox: None,
                        asset_store_ok: true,
                        reserve_store_ok: false,
                        mail_store_ok: false,
                        confirm_store_ok: false,
                    };
                    let plan = if story3149 {
                        crate::story3145_settlement::plan_exit_free_story3149(
                            &state.snapshot,
                            &row,
                            &claim_context,
                            &mut random,
                        )
                    } else if story3148 {
                        crate::story3145_settlement::plan_exit_free_story3148(
                            &state.snapshot,
                            &row,
                            &claim_context,
                            &mut random,
                        )
                    } else if story3147 {
                        crate::story3145_settlement::plan_exit_free_story3147(
                            &state.snapshot,
                            &row,
                            &claim_context,
                            &mut random,
                        )
                    } else if story3146 {
                        crate::story3145_settlement::plan_exit_free_story3146(
                            &state.snapshot,
                            &row,
                            &claim_context,
                            &mut random,
                        )
                    } else {
                        crate::story3145_settlement::plan_exit_free(
                            &state.snapshot,
                            &row,
                            &claim_context,
                            &mut random,
                        )
                    }
                    .map_err(|e| fault(CardDispatchStage::Card(CardStage::AssetSave), e))?;
                    let candidate = plan.asset_candidate.as_ref().ok_or_else(|| {
                        fault(
                            CardDispatchStage::Card(CardStage::Guard),
                            StoreError::InvalidRecord,
                        )
                    })?;
                    if !plan.runtime.cards.free_card_claimed
                        || plan.reserve_candidate.is_some()
                        || plan.mail_candidate.is_some()
                        || plan.confirm_candidate.is_some()
                    {
                        return Err(fault(
                            CardDispatchStage::Card(CardStage::Guard),
                            StoreError::InvalidRecord,
                        ));
                    }
                    let saved = store
                        .save_native_world_stage(
                            &state.snapshot,
                            &candidate.character,
                            &candidate.globals,
                            true,
                        )
                        .map_err(|e| fault(CardDispatchStage::Card(CardStage::AssetSave), e))?;
                    if story3149 {
                        let witness = plan.runtime.story3149_settled.as_ref().ok_or_else(|| {
                            fault(
                                CardDispatchStage::Card(CardStage::Guard),
                                StoreError::InvalidRecord,
                            )
                        })?;
                        if state.snapshot.revision.checked_add(1) != Some(saved.snapshot.revision)
                            || saved.character != candidate.character
                            || saved.snapshot.globals != candidate.globals
                            || witness
                                .claimed_entries(
                                    &saved.snapshot,
                                    &saved.character,
                                    &plan.runtime,
                                    ctx.current_owner,
                                )
                                .map_err(|e| fault(CardDispatchStage::Card(CardStage::Guard), e))?
                                .is_none()
                        {
                            return Err(fault(
                                CardDispatchStage::Card(CardStage::Guard),
                                StoreError::InvalidRecord,
                            ));
                        }
                    } else if story3148 {
                        let witness = plan.runtime.story3148_settled.as_ref().ok_or_else(|| {
                            fault(
                                CardDispatchStage::Card(CardStage::Guard),
                                StoreError::InvalidRecord,
                            )
                        })?;
                        if state.snapshot.revision.checked_add(1) != Some(saved.snapshot.revision)
                            || saved.character != candidate.character
                            || saved.snapshot.globals != candidate.globals
                            || witness
                                .claimed_entries(
                                    &saved.snapshot,
                                    &saved.character,
                                    &plan.runtime,
                                    ctx.current_owner,
                                )
                                .map_err(|e| fault(CardDispatchStage::Card(CardStage::Guard), e))?
                                .is_none()
                        {
                            return Err(fault(
                                CardDispatchStage::Card(CardStage::Guard),
                                StoreError::InvalidRecord,
                            ));
                        }
                    } else if story3147 {
                        let witness = plan.runtime.story3147_settled.as_ref().ok_or_else(|| {
                            fault(
                                CardDispatchStage::Card(CardStage::Guard),
                                StoreError::InvalidRecord,
                            )
                        })?;
                        if state.snapshot.revision.checked_add(1) != Some(saved.snapshot.revision)
                            || saved.character != candidate.character
                            || saved.snapshot.globals != candidate.globals
                            || witness
                                .claimed_entries(
                                    &saved.snapshot,
                                    &saved.character,
                                    &plan.runtime,
                                    ctx.current_owner,
                                )
                                .map_err(|e| fault(CardDispatchStage::Card(CardStage::Guard), e))?
                                .is_none()
                        {
                            return Err(fault(
                                CardDispatchStage::Card(CardStage::Guard),
                                StoreError::InvalidRecord,
                            ));
                        }
                    } else if story3146 {
                        let witness = plan.runtime.story3146_settled.as_ref().ok_or_else(|| {
                            fault(
                                CardDispatchStage::Card(CardStage::Guard),
                                StoreError::InvalidRecord,
                            )
                        })?;
                        if saved.character != candidate.character
                            || saved.snapshot.globals != candidate.globals
                            || witness
                                .claimed_entries(
                                    &saved.snapshot,
                                    &saved.character,
                                    &plan.runtime,
                                    ctx.current_owner,
                                )
                                .map_err(|e| fault(CardDispatchStage::Card(CardStage::Guard), e))?
                                .is_none()
                        {
                            return Err(fault(
                                CardDispatchStage::Card(CardStage::Guard),
                                StoreError::InvalidRecord,
                            ));
                        }
                    }
                    result.state.ordinary.snapshot = saved.snapshot;
                    result.state.ordinary.character =
                        crate::selection_switch::source_selected_runtime(
                            &result.state.ordinary.snapshot,
                            &saved.character,
                        )
                        .map_err(|e| fault(CardDispatchStage::Card(CardStage::CorePacket), e))?;
                    result.state.ordinary.runtime = plan.runtime;
                    publish(
                        result,
                        CardDispatchStage::Card(CardStage::CorePacket),
                        plan.packets,
                        clock,
                        publisher,
                    )?;
                }
                leave(store, result, context, true, clock, publisher)?;
                rest(store, result, context, clock, publisher)?;
            }
        }
        _ => return Err(fault(CardDispatchStage::Guard, StoreError::InvalidRecord)),
    }
    let mut common = OrdinarySessionResult {
        state: result.state.ordinary.clone(),
        close_transport: false,
        failure: None,
        caught: Vec::new(),
    };
    let completed = ordinary3_session::finish_core(
        store,
        &mut common,
        &before,
        ctx,
        &mut || clock().card.unix_seconds,
        &mut |event| {
            result.state.ordinary = event.state;
            publisher(CardDispatchPublication {
                stage: CardDispatchStage::Common(event.stage),
                state: result.state.clone(),
                packets: event.packets,
            })
        },
    );
    adopt_common(result, common)?;
    completed.map_err(|e| fault(CardDispatchStage::Common(e.stage), e.error))?;
    appearance(result, context, clock, publisher)
}
fn adopt_common(
    result: &mut CardDispatchResult,
    next: OrdinarySessionResult,
) -> Result<(), CardDispatchFault> {
    result.state.ordinary = next.state;
    result.caught.extend(
        next.caught
            .into_iter()
            .map(|e| fault(CardDispatchStage::Common(e.stage), e.error)),
    );
    if let Some(e) = next.failure {
        return Err(fault(CardDispatchStage::Common(e.stage), e.error));
    }
    Ok(())
}
fn ui<P, C, R>(
    result: &mut CardDispatchResult,
    context: &CardDispatchContext<'_>,
    random: &mut R,
    clock: &mut C,
    publisher: &mut P,
) -> Result<(), CardDispatchFault>
where
    P: FnMut(CardDispatchPublication) -> Result<(), StoreError>,
    C: FnMut() -> CardDispatchClock,
    R: LootRandom,
{
    let state = &result.state.ordinary;
    let plan = ordinary3_settlement::plan_ui(
        &state.character,
        &state.runtime.cards,
        context.command.opcode,
        context.command.body,
        &CardUiContext {
            phase: &state.runtime.phase,
            settlement_published: state.runtime.settlement_published,
            current_owner: context.command.current_owner,
            now_ticks: clock().card.ticks,
            remaining_fatigue: state
                .character
                .state()
                .map_err(|e| fault(CardDispatchStage::Ui, e))?["fatigue"]
                .as_u64()
                .and_then(|v| u16::try_from(v).ok())
                .ok_or_else(|| fault(CardDispatchStage::Ui, StoreError::InvalidRecord))?,
            free_fatigue: context.free_fatigue,
        },
        random,
    )
    .map_err(|e| fault(CardDispatchStage::Ui, e))?;
    result.state.ordinary.runtime.cards = plan.cards;
    let published = result
        .state
        .ordinary
        .runtime
        .cards
        .round
        .as_mut()
        .map(|round| {
            let final_maps = (round.published_free.clone(), round.published_paid.clone());
            round
                .published_free
                .remove(&result.state.ordinary.character.id);
            round
                .published_paid
                .remove(&result.state.ordinary.character.id);
            final_maps
        });
    for packet in plan.packets {
        let owner = packet.class == 1 && packet.opcode == 71 && packet.body.first() == Some(&1);
        if owner && let Some(round) = result.state.ordinary.runtime.cards.round.as_mut() {
            round.begin_owner_publication(result.state.ordinary.character.id);
        }
        publish(
            result,
            CardDispatchStage::Ui,
            vec![packet],
            clock,
            publisher,
        )?;
        if owner
            && let Some((free, paid)) = published.as_ref()
            && let Some(round) = result.state.ordinary.runtime.cards.round.as_mut()
        {
            round.published_free = free.clone();
            round.published_paid = paid.clone();
            publish(result, CardDispatchStage::Ui, Vec::new(), clock, publisher)?;
        }
    }
    Ok(())
}
fn physical(state: &OrdinarySessionState) -> Result<crate::store::CharacterRecord, StoreError> {
    state
        .snapshot
        .characters
        .iter()
        .find(|r| r.id == state.character.id && r.account_id == state.character.account_id)
        .cloned()
        .ok_or(StoreError::InvalidRecord)
}
fn leave<P, C>(
    store: &NativeMysqlStore,
    result: &mut CardDispatchResult,
    context: &CardDispatchContext<'_>,
    story3145: bool,
    clock: &mut C,
    publisher: &mut P,
) -> Result<bool, CardDispatchFault>
where
    P: FnMut(CardDispatchPublication) -> Result<(), StoreError>,
    C: FnMut() -> CardDispatchClock,
{
    let state = &result.state.ordinary;
    let at = clock();
    let profile = crate::adventure::NativeAdventureProfile::from_snapshot(
        &state.snapshot,
        at.card.unix_seconds,
    )
    .map_err(|e| fault(CardDispatchStage::Exit, e))?;
    let actor = ordinary3_exit_session::actor(
        &state.snapshot,
        &state.character,
        &profile.name,
        profile.level,
        at.card.unix_seconds,
        context.command.guild,
    )
    .map_err(|e| fault(CardDispatchStage::Exit, e))?;
    let row = physical(state).map_err(|e| fault(CardDispatchStage::Exit, e))?;
    let source_current =
        ordinary3_card_session::selected_matches_current(&state.snapshot, &state.character)
            .map_err(|e| fault(CardDispatchStage::Exit, e))?;
    let selected_physical = if source_current {
        Some(
            crate::selection_switch::source_selected_physical(&state.snapshot, &state.character)
                .map_err(|e| fault(CardDispatchStage::Exit, e))?,
        )
    } else {
        None
    };
    let early3147 = story3145
        && state.runtime.siroco_chain_quest == 3147
        && state.runtime.story3147_terminal.is_none()
        && state.runtime.story3147_settled.is_none();
    if early3147 {
        let witness = state
            .runtime
            .story3147_entry
            .as_ref()
            .ok_or_else(|| fault(CardDispatchStage::Guard, StoreError::InvalidRecord))?;
        if !source_current
            || selected_physical.as_ref() != Some(&row)
            || witness
                .abandoned_record_candidate(
                    &state.snapshot,
                    &row,
                    &state.runtime,
                    context.command.current_owner,
                )
                .map_err(|e| fault(CardDispatchStage::Guard, e))?
                .is_none()
        {
            return Err(fault(CardDispatchStage::Guard, StoreError::InvalidRecord));
        }
    }
    let context = Ordinary3ExitContext {
        selected: true,
        current_owner: context.command.current_owner,
        now: at.card.unix_seconds,
        now_millis: at.card.unix_seconds.saturating_mul(1000),
        runtime: &state.runtime,
        actor: &actor,
        rest_store_ok: source_current,
        title_store_ok: source_current,
        pending_clear: false,
        unclaimed_free_card: !early3147 && !state.runtime.cards.free_card_claimed,
    };
    let mut next = if early3147 {
        ordinary3_exit_session::prepare_exit(
            store,
            &state.snapshot,
            &row,
            &[],
            &context,
            result.state.rest.as_ref(),
            || Ok(clock().monotonic),
        )
        .map_err(|e| fault(CardDispatchStage::Exit, e))?
    } else if story3145 {
        if !source_current || selected_physical.as_ref() != Some(&row) {
            return Err(fault(CardDispatchStage::Exit, StoreError::RevisionConflict));
        }
        if state.runtime.siroco_chain_quest == 3150 {
            crate::story3150_settlement::prepare_exit(
                store,
                &state.snapshot,
                &row,
                &context,
                result.state.rest.as_ref(),
                || Ok(clock().monotonic),
            )
        } else if state.runtime.siroco_chain_quest == 3149 {
            crate::story3145_exit::prepare_exit_after_card_story3149(
                store,
                &state.snapshot,
                &row,
                &[],
                &context,
                result.state.rest.as_ref(),
                || Ok(clock().monotonic),
            )
        } else if state.runtime.siroco_chain_quest == 3148 {
            crate::story3145_exit::prepare_exit_after_card_story3148(
                store,
                &state.snapshot,
                &row,
                &[],
                &context,
                result.state.rest.as_ref(),
                || Ok(clock().monotonic),
            )
        } else if state.runtime.siroco_chain_quest == 3147 {
            crate::story3145_exit::prepare_exit_after_card_story3147(
                store,
                &state.snapshot,
                &row,
                &[],
                &context,
                result.state.rest.as_ref(),
                || Ok(clock().monotonic),
            )
        } else if state.runtime.siroco_chain_quest == 3146 {
            crate::story3145_exit::prepare_exit_after_card_story3146(
                store,
                &state.snapshot,
                &row,
                &[],
                &context,
                result.state.rest.as_ref(),
                || Ok(clock().monotonic),
            )
        } else {
            crate::story3145_exit::prepare_exit_after_card(
                store,
                &state.snapshot,
                &row,
                &[],
                &context,
                result.state.rest.as_ref(),
                || Ok(clock().monotonic),
            )
        }
        .map_err(|e| fault(CardDispatchStage::Exit, e))?
    } else if let Some(selected) = selected_physical
        .as_ref()
        .filter(|selected| **selected != row)
    {
        metadata_exit(
            store,
            &state.snapshot,
            selected,
            &context,
            result.state.rest.as_ref(),
            clock,
        )?
    } else if source_current {
        ordinary3_exit_session::prepare_exit_after_card_attempt(
            store,
            &state.snapshot,
            &row,
            &[],
            &context,
            result.state.rest.as_ref(),
            || Ok(clock().monotonic),
        )
        .map_err(|e| fault(CardDispatchStage::Exit, e))?
    } else {
        let mut plan = crate::ordinary3_exit::plan_stale_selected_after_card_attempt(
            &state.snapshot,
            &state.character,
            &[],
            &context,
        )
        .map_err(|e| fault(CardDispatchStage::Exit, e))?;
        let reset_tick = plan.town_rest_reset.map(|_| clock().monotonic);
        let rest_cache = if let Some(tick) = reset_tick {
            let tail = plan
                .packets
                .pop()
                .ok_or_else(|| fault(CardDispatchStage::Exit, StoreError::InvalidRecord))?;
            if tail.class != 0 || tail.opcode != 4 || tail.body != [50] {
                return Err(fault(CardDispatchStage::Exit, StoreError::InvalidRecord));
            }
            Some(crate::town_rest::reset(&plan.character, 600, true, tick))
        } else {
            result.state.rest.clone()
        };
        ordinary3_exit_session::OrdinaryExitStep {
            snapshot: state.snapshot.clone(),
            character: plan.character,
            runtime: plan.runtime,
            packets: plan.packets,
            rest_cache,
            rest_failed: plan.rest_candidate.map(|_| StoreError::RevisionConflict),
            title_failed: plan.title_candidate.map(|_| StoreError::RevisionConflict),
            reset_tick,
        }
    };
    if early3147 {
        // The source rest prefix is an independent physical save. Retain
        // that actual state and the original live runtime until our own
        // durable historical exit CAS is verified. No card or task write.
        let witness = state
            .runtime
            .story3147_entry
            .as_ref()
            .ok_or_else(|| fault(CardDispatchStage::Guard, StoreError::InvalidRecord))?;
        if next.runtime.phase != "Town"
            || next.runtime.town != state.runtime.pre_dungeon_town
            || next.runtime.area != state.runtime.pre_dungeon_area
            || next.runtime.x != state.runtime.pre_dungeon_x
            || next.runtime.y != state.runtime.pre_dungeon_y
            || next.runtime.dir != state.runtime.pre_dungeon_dir
            || next.title_failed.is_some()
        {
            return Err(fault(CardDispatchStage::Exit, StoreError::InvalidRecord));
        }
        let candidate = witness
            .abandoned_record_candidate(
                &next.snapshot,
                &next.character,
                &state.runtime,
                context.current_owner,
            )
            .map_err(|e| fault(CardDispatchStage::Exit, e))?
            .ok_or_else(|| fault(CardDispatchStage::Exit, StoreError::InvalidRecord))?;
        let saved =
            store.save_native_world_stage(&next.snapshot, &candidate, &next.snapshot.globals, true);
        match saved {
            Ok(saved) => {
                let mut expected = next.snapshot.characters.clone();
                let index = expected
                    .iter()
                    .position(|r| r.id == candidate.id)
                    .ok_or_else(|| fault(CardDispatchStage::Exit, StoreError::InvalidRecord))?;
                expected[index] = candidate.clone();
                if next.snapshot.revision.checked_add(1) != Some(saved.snapshot.revision)
                    || saved.character != candidate
                    || saved.snapshot.characters != expected
                    || saved.snapshot.globals != next.snapshot.globals
                    || saved.snapshot.account.id != next.snapshot.account.id
                    || saved.snapshot.account.created != next.snapshot.account.created
                    || saved.snapshot.account.other != next.snapshot.account.other
                    || saved.snapshot.account.password_hash != next.snapshot.account.password_hash
                {
                    return Err(fault(CardDispatchStage::Exit, StoreError::InvalidRecord));
                }
                next.character = saved.character;
                next.snapshot = saved.snapshot;
            }
            Err(e @ (StoreError::Unavailable | StoreError::RevisionConflict)) => {
                result.state.ordinary.character = crate::selection_switch::source_selected_runtime(
                    &next.snapshot,
                    &next.character,
                )
                .map_err(|e| fault(CardDispatchStage::Exit, e))?;
                result.state.ordinary.snapshot = next.snapshot;
                result.state.rest = next.rest_cache;
                if let Some(e) = next.rest_failed {
                    result.caught.push(fault(CardDispatchStage::ExitRest, e));
                }
                result.caught.push(fault(CardDispatchStage::Exit, e));
                publish(
                    result,
                    CardDispatchStage::Exit,
                    vec![EntryPacket {
                        class: 1,
                        opcode: 42,
                        body: vec![0, 20, 0],
                        compressed: false,
                    }],
                    clock,
                    publisher,
                )?;
                return Ok(false);
            }
            Err(e) => return Err(fault(CardDispatchStage::Exit, e)),
        }
    }
    result.state.ordinary.snapshot = next.snapshot;
    result.state.ordinary.character = if source_current {
        crate::selection_switch::source_selected_runtime(
            &result.state.ordinary.snapshot,
            &next.character,
        )
        .map_err(|e| fault(CardDispatchStage::Exit, e))?
    } else {
        next.character
    };
    let story3150_return = story3145 && result.state.ordinary.runtime.siroco_chain_quest == 3150;
    let old_avatar = (
        result.state.ordinary.runtime.need_town_avatar_resend,
        result.state.ordinary.runtime.town_avatar_refresh_pending,
    );
    result.state.ordinary.runtime = next.runtime;
    let final_avatar = (
        result.state.ordinary.runtime.need_town_avatar_resend,
        result.state.ordinary.runtime.town_avatar_refresh_pending,
    );
    result.state.ordinary.runtime.need_town_avatar_resend = old_avatar.0;
    result.state.ordinary.runtime.town_avatar_refresh_pending = old_avatar.1;
    result.state.rest = next.rest_cache;
    if let Some(e) = next.rest_failed {
        result.caught.push(fault(CardDispatchStage::ExitRest, e));
    }
    if let Some(e) = next.title_failed {
        result.caught.push(fault(CardDispatchStage::ExitTitle, e));
    }
    for packet in next.packets {
        // The fixed fd72 3150 source return has no legacy N345.
        if story3150_return && packet.class == 0 && packet.opcode == 345 {
            continue;
        }
        // Source raises these flags after its detailed N2, immediately before
        // ACK42; earlier town scene frames still expose the prior flags.
        if packet.class == 1 && packet.opcode == 42 {
            result.state.ordinary.runtime.need_town_avatar_resend = final_avatar.0;
            result.state.ordinary.runtime.town_avatar_refresh_pending = final_avatar.1;
        }
        publish(
            result,
            CardDispatchStage::Exit,
            vec![packet],
            clock,
            publisher,
        )?;
    }
    Ok(true)
}
/// Source CAS never compares Name/Level metadata. When only that metadata is
/// stale, plan from the old Selected, but use the actual physical snapshot as
/// SQL authority for each independent save. No-save paths keep old metadata.
fn metadata_exit<C>(
    store: &NativeMysqlStore,
    snapshot: &crate::store::NativeAccountSnapshot,
    selected: &crate::store::CharacterRecord,
    context: &Ordinary3ExitContext<'_, '_>,
    cache: Option<&TownRestCache>,
    clock: &mut C,
) -> Result<ordinary3_exit_session::OrdinaryExitStep, CardDispatchFault>
where
    C: FnMut() -> CardDispatchClock,
{
    let plan = |rest_ok, title_ok| {
        crate::ordinary3_exit::plan_after_card_attempt(
            snapshot,
            selected,
            &[],
            &Ordinary3ExitContext {
                rest_store_ok: rest_ok,
                title_store_ok: title_ok,
                ..*context
            },
        )
        .map_err(|e| fault(CardDispatchStage::Exit, e))
    };
    let mut committed = snapshot.clone();
    let mut rest_failed = None;
    let mut title_failed = None;
    if let Some(candidate) = plan(true, true)?.rest_candidate {
        match store.save_native_world_stage(&committed, &candidate, &committed.globals, true) {
            Ok(next) => committed = next.snapshot,
            Err(e @ (StoreError::Unavailable | StoreError::RevisionConflict)) => {
                rest_failed = Some(e)
            }
            Err(e) => return Err(fault(CardDispatchStage::ExitRest, e)),
        }
    }
    let after_rest = plan(rest_failed.is_none(), true)?;
    let reset_tick = after_rest.town_rest_reset.map(|_| clock().monotonic);
    if let Some(candidate) = after_rest.title_candidate {
        match store.save_native_world_stage(&committed, &candidate, &committed.globals, true) {
            Ok(next) => committed = next.snapshot,
            Err(e @ (StoreError::Unavailable | StoreError::RevisionConflict)) => {
                title_failed = Some(e)
            }
            Err(e) => return Err(fault(CardDispatchStage::ExitTitle, e)),
        }
    }
    let mut final_plan = plan(rest_failed.is_none(), title_failed.is_none())?;
    let rest_cache = if let Some(tick) = reset_tick {
        let tail = final_plan
            .packets
            .pop()
            .ok_or_else(|| fault(CardDispatchStage::Exit, StoreError::InvalidRecord))?;
        if tail.class != 0 || tail.opcode != 4 || tail.body != [50] {
            return Err(fault(CardDispatchStage::Exit, StoreError::InvalidRecord));
        }
        Some(crate::town_rest::reset(
            &final_plan.character,
            600,
            true,
            tick,
        ))
    } else {
        cache.cloned()
    };
    Ok(ordinary3_exit_session::OrdinaryExitStep {
        snapshot: committed,
        character: final_plan.character,
        runtime: final_plan.runtime,
        packets: final_plan.packets,
        rest_cache,
        rest_failed,
        title_failed,
        reset_tick,
    })
}
fn rest<P, C>(
    store: &NativeMysqlStore,
    result: &mut CardDispatchResult,
    context: &CardDispatchContext<'_>,
    clock: &mut C,
    publisher: &mut P,
) -> Result<(), CardDispatchFault>
where
    P: FnMut(CardDispatchPublication) -> Result<(), StoreError>,
    C: FnMut() -> CardDispatchClock,
{
    let at = clock();
    let state = &result.state.ordinary;
    let source_current =
        ordinary3_card_session::selected_matches_current(&state.snapshot, &state.character)
            .map_err(|e| fault(CardDispatchStage::TownRest, e))?;
    let row = physical(state).map_err(|e| fault(CardDispatchStage::TownRest, e))?;
    let metadata_stale = source_current
        && crate::selection_switch::source_selected_physical(&state.snapshot, &state.character)
            .map_err(|e| fault(CardDispatchStage::TownRest, e))?
            != row;
    if !source_current || metadata_stale {
        return selected_rest(store, result, context, at, source_current, clock, publisher);
    }
    let rest_context = TownRestContext {
        phase: &state.runtime.phase,
        current_owner: context.command.current_owner,
        clock: TownRestClock {
            current_tick: at.monotonic,
            reset_tick: at.monotonic,
        },
        now: at.card.unix_seconds,
        store_ok: true,
    };
    let mut next = crate::town_rest_session::prepare_step(
        store,
        &state.snapshot,
        &row,
        result.state.rest.as_ref(),
        TownRestOperation::Update,
        &rest_context,
    )
    .map_err(|e| fault(CardDispatchStage::TownRest, e))?;
    next.before_publish(clock().monotonic);
    let publication_cache = next
        .cache_at_send(
            &row,
            result.state.rest.as_ref(),
            TownRestOperation::Update,
            &rest_context,
        )
        .map_err(|e| fault(CardDispatchStage::TownRest, e))?;
    if let Some(snapshot) = next.snapshot.take() {
        result.state.ordinary.snapshot = snapshot;
        result.state.ordinary.character = crate::selection_switch::source_selected_runtime(
            &result.state.ordinary.snapshot,
            &next.character,
        )
        .map_err(|e| fault(CardDispatchStage::TownRest, e))?;
    }
    if let Some(e) = next.failed_save {
        result.caught.push(fault(CardDispatchStage::TownRest, e));
    }
    result.state.rest = publication_cache;
    publish(
        result,
        CardDispatchStage::TownRest,
        std::mem::take(&mut next.packets),
        clock,
        publisher,
    )?;
    next.after_publish(clock().monotonic);
    result.state.rest = next.cache;
    publish(
        result,
        CardDispatchStage::TownRest,
        Vec::new(),
        clock,
        publisher,
    )
}
/// SaveTownRest has an original same-seconds shortcut before Commit/CAS. A
/// stale Selected can still pause/resume that cached duration, but cannot save
/// a different duration by borrowing the current physical row's authority.
fn selected_rest<P, C>(
    store: &NativeMysqlStore,
    result: &mut CardDispatchResult,
    context: &CardDispatchContext<'_>,
    at: CardDispatchClock,
    source_current: bool,
    clock: &mut C,
    publisher: &mut P,
) -> Result<(), CardDispatchFault>
where
    P: FnMut(CardDispatchPublication) -> Result<(), StoreError>,
    C: FnMut() -> CardDispatchClock,
{
    if !context.command.current_owner {
        return Ok(());
    }
    let state = result.state.ordinary.clone();
    let mut rest = crate::town_rest::restore(
        &state.character,
        &state.runtime.phase,
        result.state.rest.as_ref(),
        at.monotonic,
    )
    .map_err(|e| fault(CardDispatchStage::TownRest, e))?;
    result.state.rest = Some(rest.clone());
    if rest.left_ms <= 0 {
        return publish(
            result,
            CardDispatchStage::TownRest,
            Vec::new(),
            clock,
            publisher,
        );
    }
    let seconds = rest.current(at.monotonic);
    let town = state.runtime.phase == "Town";
    if rest.running != town || seconds == 0 {
        if crate::town_rest::rest_seconds(&state.character)
            .map_err(|e| fault(CardDispatchStage::TownRest, e))?
            != seconds
        {
            if !source_current {
                result.caught.push(fault(
                    CardDispatchStage::TownRest,
                    StoreError::RevisionConflict,
                ));
                return publish(
                    result,
                    CardDispatchStage::TownRest,
                    Vec::new(),
                    clock,
                    publisher,
                );
            }
            let selected = crate::selection_switch::source_selected_physical(
                &state.snapshot,
                &state.character,
            )
            .map_err(|e| fault(CardDispatchStage::TownRest, e))?;
            let plan = crate::town_rest::update(
                &state.snapshot,
                Some(&selected),
                result.state.rest.as_ref(),
                &TownRestContext {
                    phase: &state.runtime.phase,
                    current_owner: true,
                    clock: TownRestClock {
                        current_tick: at.monotonic,
                        reset_tick: at.monotonic,
                    },
                    now: at.card.unix_seconds,
                    store_ok: true,
                },
            )
            .map_err(|e| fault(CardDispatchStage::TownRest, e))?;
            let candidate = plan
                .candidate
                .ok_or_else(|| fault(CardDispatchStage::TownRest, StoreError::InvalidRecord))?;
            match store.save_native_world_stage(
                &state.snapshot,
                &candidate,
                &state.snapshot.globals,
                true,
            ) {
                Ok(saved) => {
                    result.state.ordinary.snapshot = saved.snapshot;
                    result.state.ordinary.character =
                        crate::selection_switch::source_selected_runtime(
                            &result.state.ordinary.snapshot,
                            &saved.character,
                        )
                        .map_err(|e| fault(CardDispatchStage::TownRest, e))?;
                }
                Err(e @ (StoreError::Unavailable | StoreError::RevisionConflict)) => {
                    result.caught.push(fault(CardDispatchStage::TownRest, e));
                    return publish(
                        result,
                        CardDispatchStage::TownRest,
                        Vec::new(),
                        clock,
                        publisher,
                    );
                }
                Err(e) => return Err(fault(CardDispatchStage::TownRest, e)),
            }
        }
        if seconds > 0 {
            rest.reset(seconds, town, clock().monotonic);
            result.state.rest = Some(rest.clone());
        }
    }
    let stamina = crate::town_rest::stamina(seconds);
    if town && rest.display != i32::from(stamina) {
        publish(
            result,
            CardDispatchStage::TownRest,
            vec![EntryPacket {
                class: 0,
                opcode: 4,
                body: vec![stamina],
                compressed: false,
            }],
            clock,
            publisher,
        )?;
        rest.display = i32::from(stamina);
    }
    if seconds == 0 {
        rest.reset(0, false, clock().monotonic);
    }
    result.state.rest = Some(rest);
    publish(
        result,
        CardDispatchStage::TownRest,
        Vec::new(),
        clock,
        publisher,
    )
}
fn appearance<P, C>(
    result: &mut CardDispatchResult,
    context: &CardDispatchContext<'_>,
    clock: &mut C,
    publisher: &mut P,
) -> Result<(), CardDispatchFault>
where
    P: FnMut(CardDispatchPublication) -> Result<(), StoreError>,
    C: FnMut() -> CardDispatchClock,
{
    if context.command.opcode != 1715 {
        return Ok(());
    }
    let state = &result.state.ordinary;
    let at = clock();
    let profile = crate::adventure::NativeAdventureProfile::from_snapshot(
        &state.snapshot,
        at.card.unix_seconds,
    )
    .map_err(|e| fault(CardDispatchStage::Appearance, e))?;
    let actor = ordinary3_exit_session::actor(
        &state.snapshot,
        &state.character,
        &profile.name,
        profile.level,
        at.card.unix_seconds,
        context.command.guild,
    )
    .map_err(|e| fault(CardDispatchStage::Appearance, e))?;
    let view = state.runtime.exit_view();
    let plan = crate::town_exit::appearance_after_readiness(
        &state.character,
        1715,
        context.command.body,
        &crate::town_exit::TownExitContext {
            selected: true,
            current_owner: context.command.current_owner,
            now: at.card.unix_seconds,
            runtime: &view,
            actor: &actor,
        },
    )
    .map_err(|e| fault(CardDispatchStage::Appearance, e))?;
    let final_runtime = plan.runtime;
    publish(
        result,
        CardDispatchStage::Appearance,
        plan.packets,
        clock,
        publisher,
    )?;
    // CompleteInitialTownAppearance clears the flags after every avatar/pet
    // frame was successfully written, rather than before the first N2.
    result.state.ordinary.runtime.apply_exit(final_runtime);
    publish(
        result,
        CardDispatchStage::Appearance,
        Vec::new(),
        clock,
        publisher,
    )
}

#[cfg(test)]
pub(crate) fn assert_story_exit_cards(
    snapshot: &crate::store::NativeAccountSnapshot,
    row: &crate::store::CharacterRecord,
    settlement: &ordinary3_settlement::OrdinarySettlementContext<'_>,
) {
    use crate::ordinary3_cards::{CardClaimContext, plan_exit_free, plan72};
    use ordinary3_settlement::{OrdinarySettlementContext, plan46};

    let mut random = TrustedLootRandom;
    assert!(pending_story_clear(settlement.runtime, 42));
    let failed = plan46(
        snapshot,
        row,
        &[],
        &OrdinarySettlementContext {
            store_ok: false,
            ..*settlement
        },
        &mut random,
    )
    .unwrap();
    assert!(failed.save_failed && failed.packets.is_empty());
    assert!(pending_story_clear(&failed.runtime, 72));
    let saved = plan46(
        snapshot,
        row,
        &[],
        &OrdinarySettlementContext {
            runtime: &failed.runtime,
            cards: &failed.cards,
            ..*settlement
        },
        &mut random,
    )
    .unwrap();
    assert_eq!(saved.cards.round, failed.cards.round);
    assert!(saved.runtime.settlement_published);
    assert!(saved.packets.iter().any(|p| p.opcode == 35));
    assert!(!pending_story_clear(&saved.runtime, 42));
    let mut committed = snapshot.clone();
    committed.characters[0] = saved.character.clone();
    committed.globals = saved.globals;
    let again = plan46(
        &committed,
        &saved.character,
        &[],
        &OrdinarySettlementContext {
            runtime: &saved.runtime,
            cards: &saved.cards,
            ..*settlement
        },
        &mut random,
    )
    .unwrap();
    assert!(again.packets.is_empty() && again.candidate.is_none());

    let claim = CardClaimContext {
        runtime: &saved.runtime,
        cards: &saved.cards,
        current_owner: true,
        now: settlement.now,
        now_ticks: settlement.now_ticks,
        mailbox: None,
        persisted_mailbox: None,
        asset_store_ok: true,
        reserve_store_ok: true,
        mail_store_ok: true,
        confirm_store_ok: true,
    };
    assert!(!saved.cards.card_layout_ready);
    let choice = plan72(&committed, &saved.character, &[1, 0], &claim, &mut random).unwrap();
    assert!(!choice.town_exit_requested && !choice.attempted);
    let free = plan_exit_free(&committed, &saved.character, &claim, &mut random).unwrap();
    assert!(free.claim_succeeded && free.grant.cards.free_card_claimed);
    committed.characters[0] = free.grant.character.clone();
    let replay = CardClaimContext {
        runtime: &free.grant.runtime,
        cards: &free.grant.cards,
        ..claim
    };
    let repeat = plan_exit_free(&committed, &free.grant.character, &replay, &mut random).unwrap();
    assert!(!repeat.attempted && repeat.grant.asset_candidate.is_none());
    let choice = plan72(
        &committed,
        &free.grant.character,
        &[1, 0],
        &replay,
        &mut random,
    )
    .unwrap();
    assert!(choice.town_exit_requested && !choice.attempted);
}

#[cfg(test)]
mod campaign86_exit_tests {
    use super::*;

    #[test]
    fn exits_only_settle_after_terminal_before_first_publication() {
        let mut r = crate::room_loading::RoomRuntime {
            campaign86: true,
            phase: "Dungeon".into(),
            ..Default::default()
        };
        for opcode in [42, 72] {
            assert!(!pending_story_clear(&r, opcode));
            r.settlement_started = true;
            assert!(pending_story_clear(&r, opcode));
            assert!(!pending_story_clear(&r, 71));
            r.settlement_published = true;
            assert!(!pending_story_clear(&r, opcode));
            r.settlement_published = false;
            r.campaign86 = false;
            assert!(!pending_story_clear(&r, opcode));
            r.campaign86 = true;
            r.settlement_started = false;
        }
        assert_eq!(pending_clear_rejection(42, &[]).body, [0, 20, 0]);
        assert_eq!(pending_clear_rejection(72, &[1, 2]).body, [0, 20, 0, 2]);
        assert_eq!(pending_clear_rejection(72, &[]).body, [0, 20, 0, 0]);
    }
}
