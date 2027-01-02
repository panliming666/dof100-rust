//! Original ordinary-three C46 boundaries. Revive delivery precedes drawing;
//! its SendToSession failure is caught, so round freeze and EXP still commit
//! before the next direct result send aborts on the failed transport.
use crate::{
    ordinary3_combat::{LootRandom, TrustedLootRandom, combat_supported},
    ordinary3_session::{
        OrdinaryCommandContext, OrdinaryPublication, OrdinaryServiceFault, OrdinarySessionResult,
        OrdinarySessionState, OrdinaryStage, finish_core,
    },
    ordinary3_settlement::{
        CardUiContext, ClearBoosts, OrdinaryCardRound, OrdinarySettlementContext, draw_round,
        plan_ui, plan46,
    },
    store::{NativeMysqlStore, StoreError},
    town_entry::EntryPacket,
    tutorial_combat::character_mastery,
};

#[derive(Clone, Copy)]
pub struct SettlementClock {
    pub now: i64,
    pub ticks: i64,
}
pub struct SettlementServiceContext<'a> {
    pub command: &'a OrdinaryCommandContext<'a>,
    pub boosts: ClearBoosts,
    pub activities_master_enabled: bool,
    pub guild_present: bool,
    pub guild_solo: bool,
    pub opal_active: bool,
    pub remaining_fatigue: u16,
    pub fatigue_limit: u16,
    pub free_fatigue: bool,
}
fn fault(stage: OrdinaryStage, error: StoreError) -> OrdinaryServiceFault {
    OrdinaryServiceFault { stage, error }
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
    .map_err(|error| fault(stage, error))
}

pub fn execute<P, C>(
    store: &NativeMysqlStore,
    state: OrdinarySessionState,
    context: &SettlementServiceContext<'_>,
    clock: C,
    publisher: P,
) -> OrdinarySessionResult
where
    P: FnMut(OrdinaryPublication) -> Result<(), StoreError>,
    C: FnMut() -> SettlementClock,
{
    execute_inner(
        store,
        state,
        context,
        &mut TrustedLootRandom,
        clock,
        publisher,
        true,
    )
}
pub fn execute_core<P, C>(
    store: &NativeMysqlStore,
    state: OrdinarySessionState,
    context: &SettlementServiceContext<'_>,
    clock: C,
    publisher: P,
) -> OrdinarySessionResult
where
    P: FnMut(OrdinaryPublication) -> Result<(), StoreError>,
    C: FnMut() -> SettlementClock,
{
    execute_inner(
        store,
        state,
        context,
        &mut TrustedLootRandom,
        clock,
        publisher,
        false,
    )
}
/// The original standalone Core oracle does not run common post hooks. This
/// trusted adapter verifies those exact 32 core results without inventing a
/// second HUD cache. Production execute() always runs the shared suffix.
pub fn execute_core_with_random<P, C, R>(
    store: &NativeMysqlStore,
    state: OrdinarySessionState,
    context: &SettlementServiceContext<'_>,
    random: &mut R,
    clock: C,
    publisher: P,
) -> OrdinarySessionResult
where
    P: FnMut(OrdinaryPublication) -> Result<(), StoreError>,
    C: FnMut() -> SettlementClock,
    R: LootRandom,
{
    execute_inner(store, state, context, random, clock, publisher, false)
}
pub fn execute_with_random<P, C, R>(
    store: &NativeMysqlStore,
    state: OrdinarySessionState,
    context: &SettlementServiceContext<'_>,
    random: &mut R,
    clock: C,
    publisher: P,
) -> OrdinarySessionResult
where
    P: FnMut(OrdinaryPublication) -> Result<(), StoreError>,
    C: FnMut() -> SettlementClock,
    R: LootRandom,
{
    execute_inner(store, state, context, random, clock, publisher, true)
}
fn execute_inner<P, C, R>(
    store: &NativeMysqlStore,
    state: OrdinarySessionState,
    context: &SettlementServiceContext<'_>,
    random: &mut R,
    mut clock: C,
    mut publisher: P,
    full: bool,
) -> OrdinarySessionResult
where
    P: FnMut(OrdinaryPublication) -> Result<(), StoreError>,
    C: FnMut() -> SettlementClock,
    R: LootRandom,
{
    let before = state.character.clone();
    let mut result = OrdinarySessionResult {
        state,
        close_transport: false,
        failure: None,
        caught: Vec::new(),
    };
    let core = if context.command.opcode == 46 {
        core46(
            store,
            &mut result,
            context,
            random,
            &mut clock,
            &mut publisher,
        )
    } else if matches!(context.command.opcode, 69 | 70) {
        ui(&mut result, context, random, &mut clock, &mut publisher)
    } else {
        Err(fault(OrdinaryStage::Guard, StoreError::InvalidRecord))
    };
    let completed = match core {
        Ok(()) if full && context.command.current_owner => finish_core(
            store,
            &mut result,
            &before,
            context.command,
            &mut || clock().now,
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
// A commit with an unknown result must never be replayed. The pet ledger
// has a separate commit and cannot be retried as part of the EXP transaction.
fn retryable_story_save(campaign: bool, pet_resolved: bool, error: StoreError) -> bool {
    campaign
        && !pet_resolved
        && matches!(
            error,
            StoreError::RevisionConflict | StoreError::Unavailable
        )
}

fn core46<P, C, R>(
    store: &NativeMysqlStore,
    result: &mut OrdinarySessionResult,
    context: &SettlementServiceContext<'_>,
    random: &mut R,
    clock: &mut C,
    publisher: &mut P,
) -> Result<(), OrdinaryServiceFault>
where
    P: FnMut(OrdinaryPublication) -> Result<(), StoreError>,
    C: FnMut() -> SettlementClock,
    R: LootRandom,
{
    let mut before = result.state.character.clone();
    let mut old_snapshot = result.state.snapshot.clone();
    let mut base = result.state.runtime.clone();
    if !context.command.current_owner {
        return publish(
            result,
            OrdinaryStage::SettlementResult,
            vec![EntryPacket {
                class: 1,
                opcode: 46,
                body: vec![0, 20, 0],
                compressed: false,
            }],
            publisher,
        );
    }
    if !base.settlement_started || base.settlement_published {
        return Ok(());
    }
    // Scope is checked before admitting a source path with additional pet,
    // quest, service, activity, or guild writes that this service does not own.
    let persisted = old_snapshot
        .characters
        .iter()
        .find(|row| row.id == before.id && row.account_id == before.account_id)
        .ok_or_else(|| fault(OrdinaryStage::Guard, StoreError::InvalidRecord))?;
    if base.phase != "Dungeon"
        || !crate::campaign86::boss(&base).map_err(|error| fault(OrdinaryStage::Guard, error))?
        || context.activities_master_enabled
        || context.guild_present
        || context.opal_active
        || context.boosts.assault
        || context.boosts.joann
        || !combat_supported(&old_snapshot, &before, &base)
            .map_err(|error| fault(OrdinaryStage::Guard, error))?
        || (!base.campaign86
            && !crate::ordinary3_combat::ordinary_quest_scope(
                base.dungeon_id,
                &crate::quests::accepted_ids(
                    &persisted
                        .state()
                        .map_err(|error| fault(OrdinaryStage::Guard, error))?,
                )
                .map_err(|error| fault(OrdinaryStage::Guard, error))?,
            ))
    {
        return Err(fault(OrdinaryStage::Guard, StoreError::InvalidRecord));
    }
    let pending_pet = crate::pet_growth_ordinary::prepare(&old_snapshot, &before, &base)
        .map_err(|error| fault(OrdinaryStage::Guard, error))?;
    let mut failed_revive_transport = None;
    if base.player_dead {
        base.player_dead = false;
        result.state.runtime.player_dead = false;
        let mut life = before.id.to_le_bytes().to_vec();
        life.extend([1, 0]);
        if let Err(delivery) = publish(
            result,
            OrdinaryStage::SettlementRevive32,
            vec![EntryPacket {
                class: 0,
                opcode: 32,
                body: life,
                compressed: false,
            }],
            publisher,
        ) {
            // ReviveClearedParty uses SendToSessionAsync, which catches the
            // failed self delivery after WriteNative marked/disposed transport.
            // The source still freezes the round and saves EXP. Its next direct
            // result send then aborts on that already failed transport.
            failed_revive_transport = Some(delivery.error);
            result.caught.push(delivery);
        }
    }
    // Story N31 is only a terminal signal. Publish the result after the
    // experience transaction succeeds, keeping the frozen round on retry.
    result.state.runtime.settlement_published = !base.campaign86;
    // Original RecordSettlementProgress is its own source CAS before normal
    // character EXP and card publication. A null source save is observed once;
    // it never creates a second attempt from a repeated completed clear.
    let pet_resolved = if let Some(pending) = pending_pet {
        let pet_time = clock();
        let stage = crate::pet_growth_ordinary::apply(
            store,
            &old_snapshot,
            &before,
            pending,
            pet_time.now,
            context.command.guild,
        )
        .map_err(|error| fault(OrdinaryStage::SettlementPetSave, error))?;
        if let Some(error) = stage.save_failure {
            result
                .caught
                .push(fault(OrdinaryStage::SettlementPetSave, error));
        }
        result.state.snapshot = stage.snapshot;
        result.state.character = stage.row;
        before = result.state.character.clone();
        old_snapshot = result.state.snapshot.clone();
        if !stage.packets.is_empty() {
            publish(
                result,
                OrdinaryStage::SettlementPetPublish,
                stage.packets,
                publisher,
            )?;
        }
        Some(stage.token)
    } else {
        None
    };

    if !base.cards.suppress_annihilation_cards(base.dungeon_id) {
        if base.cards.round.is_none() {
            let draw = draw_round(before.level, base.cards.card_equipment, random)
                .map_err(|error| fault(OrdinaryStage::SettlementAdopted, error))?;
            base.cards.card_equipment = draw.free;
            base.cards.round = Some(OrdinaryCardRound::solo(before.id, draw));
        }
        base.cards
            .round
            .as_mut()
            .ok_or_else(|| fault(OrdinaryStage::SettlementAdopted, StoreError::InvalidRecord))?
            .rewards
            .insert(0, base.cards.card_equipment);
    }
    result.state.runtime.cards = base.cards.clone();
    publish(
        result,
        OrdinaryStage::SettlementAdopted,
        Vec::new(),
        publisher,
    )?;
    // The original elapsed sample is after EnsureCardRound and before AddExp.
    // Reuse this trusted sample after a slow commit; do not sample at N34.
    let at = clock();
    let make_context = |store_ok| OrdinarySettlementContext {
        runtime: &base,
        cards: &base.cards,
        current_owner: context.command.current_owner,
        now: at.now,
        now_ticks: at.ticks,
        adventure_level: i32::from(result.state.adventure.progress.level),
        remaining_fatigue: context.remaining_fatigue,
        fatigue_limit: context.fatigue_limit,
        boosts: context.boosts,
        opal_active: context.opal_active,
        activities_master_enabled: context.activities_master_enabled,
        guild_present: context.guild_present,
        guild_solo: context.guild_solo,
        store_ok,
    };
    let pending = if let Some(token) = &pet_resolved {
        crate::ordinary3_settlement::plan46_after_pet(
            &old_snapshot,
            &before,
            context.command.body,
            &make_context(false),
            random,
            token,
        )
    } else {
        plan46(
            &old_snapshot,
            &before,
            context.command.body,
            &make_context(false),
            random,
        )
    }
    .map_err(|error| fault(OrdinaryStage::SettlementExperienceSave, error))?;
    let candidate = pending.candidate.as_ref().ok_or_else(|| {
        fault(
            OrdinaryStage::SettlementExperienceSave,
            StoreError::InvalidRecord,
        )
    })?;
    let globals = pending.candidate_globals.as_ref().ok_or_else(|| {
        fault(
            OrdinaryStage::SettlementExperienceSave,
            StoreError::InvalidRecord,
        )
    })?;
    let saved = match store.save_ordinary3_experience(
        &old_snapshot,
        candidate,
        globals,
        pending.requires_save,
    ) {
        Ok(saved) => saved,
        Err(error) if retryable_story_save(base.campaign86, pet_resolved.is_some(), error) => {
            result
                .caught
                .push(fault(OrdinaryStage::SettlementExperienceSave, error));
            return Ok(());
        }
        Err(error) => return Err(fault(OrdinaryStage::SettlementExperienceSave, error)),
    };
    let complete = if let Some(token) = &pet_resolved {
        crate::ordinary3_settlement::plan46_after_pet(
            &old_snapshot,
            &before,
            context.command.body,
            &make_context(true),
            random,
            token,
        )
    } else {
        plan46(
            &old_snapshot,
            &before,
            context.command.body,
            &make_context(true),
            random,
        )
    }
    .map_err(|error| fault(OrdinaryStage::SettlementResult, error))?;
    result.state.snapshot = saved.snapshot;
    // ClearExp zero keeps Selected even if the physical file has a newer
    // independent row; positive AddExp refreshes it at the source Find point.
    result.state.character = if complete.character == before {
        before
    } else {
        crate::selection_switch::source_selected_runtime(&result.state.snapshot, &saved.character)
            .map_err(|error| fault(OrdinaryStage::SettlementResult, error))?
    };
    result.state.runtime = complete.runtime;
    for packet in complete.packets {
        if let Some(error) = failed_revive_transport {
            return Err(fault(OrdinaryStage::SettlementResult, error));
        }
        if packet.class == 0 && packet.opcode == 37 && complete.last_mastery_experience.is_some() {
            result.state.adventure.last_mastery_experience =
                character_mastery(&result.state.snapshot.globals, &result.state.character)
                    .map_err(|error| fault(OrdinaryStage::SettlementResult, error))?;
        }
        publish(
            result,
            OrdinaryStage::SettlementResult,
            vec![packet],
            publisher,
        )?;
    }
    Ok(())
}
fn ui<P, C, R>(
    result: &mut OrdinarySessionResult,
    context: &SettlementServiceContext<'_>,
    random: &mut R,
    clock: &mut C,
    publisher: &mut P,
) -> Result<(), OrdinaryServiceFault>
where
    P: FnMut(OrdinaryPublication) -> Result<(), StoreError>,
    C: FnMut() -> SettlementClock,
    R: LootRandom,
{
    let at = clock();
    let plan = plan_ui(
        &result.state.character,
        &result.state.runtime.cards,
        context.command.opcode,
        context.command.body,
        &CardUiContext {
            phase: &result.state.runtime.phase,
            settlement_published: result.state.runtime.settlement_published,
            current_owner: context.command.current_owner,
            now_ticks: at.ticks,
            remaining_fatigue: context.remaining_fatigue,
            free_fatigue: context.free_fatigue,
        },
        random,
    )
    .map_err(|error| fault(OrdinaryStage::CardUi, error))?;
    result.state.runtime.cards = plan.cards;
    publish(result, OrdinaryStage::CardUi, plan.packets, publisher)
}

#[cfg(test)]
mod campaign86_save_tests {
    use super::*;

    #[test]
    fn retry_only_known_uncommitted_single_stage_saves() {
        for error in [StoreError::RevisionConflict, StoreError::Unavailable] {
            assert!(retryable_story_save(true, false, error));
            assert!(!retryable_story_save(false, false, error));
            assert!(!retryable_story_save(true, true, error));
        }
        assert!(!retryable_story_save(
            true,
            false,
            StoreError::CommitOutcomeUnknown
        ));
        assert!(!retryable_story_save(
            true,
            false,
            StoreError::InvalidRecord
        ));
    }
}
