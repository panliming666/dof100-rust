//! Factory-profile Wisdom C39: N38, direct EXP save, N37, confirmed dead,
//! independent wear save, then clear. The caller owns the common dispatch
//! suffix; failure here must preserve every already published prefix.
use super::{
    combat::{self, Removal},
    invalid,
    session::State,
};
use crate::{
    store::{NativeMysqlStore, StoreError},
    town_entry::EntryPacket,
    tutorial_combat::CombatEntropy,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stage {
    Ground,
    ExperienceSave,
    Experience,
    Confirmed,
    WearSave,
    Wear,
    Clear,
}
#[derive(Clone, Copy, Debug)]
pub struct Fault {
    pub stage: Stage,
    pub error: StoreError,
}
#[derive(Clone, Copy, Default, Debug)]
pub struct Progress {
    /// Source has reached FindCharacter and refreshed its current roster row.
    pub read_current: bool,
    pub saved: bool,
    pub mastery: Option<u64>,
    pub caught_wear: bool,
}
pub struct Publication<'a> {
    pub stage: Stage,
    pub state: &'a State,
    pub progress: Progress,
    pub packet: Option<EntryPacket>,
}
fn fault(stage: Stage, error: StoreError) -> Fault {
    Fault { stage, error }
}

/// This profile excludes the separately switched jar/dust/jewel activities
/// and retains the compiled original null ModCoins catalog. The original
/// objective matchers are exhaustively empty for these base monster inputs.
pub fn execute_factory_core(
    store: &NativeMysqlStore,
    state: &mut State,
    current_owner: bool,
    body: &[u8],
    now: i64,
    mut wear: impl FnMut() -> Result<CombatEntropy, StoreError>,
    mut publish: impl FnMut(Publication<'_>) -> Result<(), StoreError>,
) -> Result<Progress, Fault> {
    let mut progress = Progress::default();
    let removal = combat::removal(&state.runtime, current_owner, body)
        .map_err(|e| fault(Stage::Ground, e))?;
    let mut emit = |stage, state: &State, progress, packet| {
        publish(Publication {
            stage,
            state,
            progress,
            packet,
        })
        .map_err(|e| fault(stage, e))
    };
    let (actor, scene, amount) = match removal {
        Removal::Ignore => return Ok(progress),
        Removal::Replay(packet) => {
            emit(Stage::Ground, state, progress, Some(packet))?;
            return Ok(progress);
        }
        Removal::Pillar(plan) => {
            let actor = u32::from_le_bytes(body[..4].try_into().expect("checked actor bytes"));
            state.runtime = plan.runtime_before_send;
            state.runtime.wisdom = Some(plan.run_before_send);
            emit(Stage::Ground, state, progress, Some(plan.packet))?;
            (actor, true, 0)
        }
        Removal::Enemy(monster) => {
            let premium = crate::premium_state::PremiumView::read(
                &state.snapshot.globals,
                &state.selected.account_id,
            )
            .map_err(|e| fault(Stage::Ground, e))?;
            let amount = combat::monster_experience(
                monster,
                &state.selected,
                state.runtime.dungeon_difficulty,
                premium.active(84, now),
            )
            .map_err(|e| fault(Stage::Ground, e))?;
            state.runtime.kills = state.runtime.kills.wrapping_add(1);
            emit(
                Stage::Ground,
                state,
                progress,
                Some(combat::empty_death(monster.actor)),
            )?;
            (u32::from(monster.actor), false, u64::from(amount))
        }
    };
    let previous = state.selected.clone();
    // AddExp and the following FindCharacter resolve the current store row,
    // after N38. A stale retained Selected supplied the earlier EXP formula.
    state.snapshot = store
        .account_snapshot(&previous.account_id)
        .map_err(|e| fault(Stage::ExperienceSave, e))?;
    let physical = state
        .snapshot
        .characters
        .iter()
        .find(|r| r.id == previous.id)
        .cloned()
        .ok_or_else(|| fault(Stage::ExperienceSave, invalid()))?;
    if !scene {
        if previous.level >= 100 {
            let globals = crate::tutorial_combat::credit_capped_experience(
                &state.snapshot,
                &previous,
                amount,
                now,
            )
            .map_err(|e| fault(Stage::ExperienceSave, e))?;
            if amount > 0 {
                let saved = store
                    .save_native_world_no_cera_delta_stage(
                        &state.snapshot,
                        &physical,
                        &globals,
                        true,
                    )
                    .map_err(|e| fault(Stage::ExperienceSave, e))?;
                state.snapshot = saved.snapshot;
                progress.saved = true;
            }
        } else {
            let next = combat::add_experience(&physical, amount)
                .map_err(|e| fault(Stage::ExperienceSave, e))?;
            if next != physical {
                let saved = store
                    .save_native_character_no_cera_delta_stage(&state.snapshot, &next)
                    .map_err(|e| fault(Stage::ExperienceSave, e))?;
                state.snapshot = saved.snapshot;
                progress.saved = true;
            }
        }
    }
    let physical = state
        .snapshot
        .characters
        .iter()
        .find(|r| r.id == previous.id)
        .cloned()
        .ok_or_else(|| fault(Stage::Experience, invalid()))?;
    state.selected = crate::selection_switch::source_selected_runtime(&state.snapshot, &physical)
        .map_err(|e| fault(Stage::Experience, e))?;
    progress.read_current = true;
    // FindCharacter/Roster adoption precedes building ExpBody itself. This
    // empty publication preserves that read boundary if body rendering fails.
    emit(Stage::Experience, state, progress, None)?;
    let mut experience_view = state.selected.clone();
    if scene || previous.level >= 100 {
        experience_view.level = previous.level;
    }
    let packet =
        crate::tutorial_combat::experience_packet(&experience_view, &state.snapshot.globals)
            .map_err(|e| fault(Stage::Experience, e))?;
    if experience_view.level >= 100 {
        progress.mastery = Some(
            crate::tutorial_combat::character_mastery(&state.snapshot.globals, &state.selected)
                .map_err(|e| fault(Stage::Experience, e))?,
        );
    }
    emit(Stage::Experience, state, progress, Some(packet))?;
    if !scene && previous.level < state.selected.level {
        let premium =
            crate::premium_state::PremiumView::read(&state.snapshot.globals, &previous.account_id)
                .map_err(|e| fault(Stage::Experience, e))?;
        let packet = EntryPacket {
            class: 0,
            opcode: 19,
            compressed: false,
            body: crate::skills::skill19_body(
                &state.selected,
                crate::skills::NativeTpCatalog::pinned()
                    .map_err(|e| fault(Stage::Experience, e))?,
                premium.skill_contract(now),
            )
            .map_err(|e| fault(Stage::Experience, e))?,
        };
        emit(Stage::Experience, state, progress, Some(packet))?;
    }
    state.runtime =
        combat::after_packets(&state.runtime, actor).map_err(|e| fault(Stage::Confirmed, e))?;
    emit(Stage::Confirmed, state, progress, None)?;
    let first = state
        .runtime
        .killed_by_map
        .get(&state.runtime.map_id)
        .is_some_and(|dead| dead.len() == 1);
    if first
        && !scene
        && current_owner
        && !state.runtime.player_dead
        && !state.runtime.settlement_started
        && !state.runtime.settlement_published
    {
        let entropy = wear().map_err(|e| fault(Stage::WearSave, e))?;
        match store.save_ordinary3_wear(&state.snapshot, &physical, entropy, now) {
            Ok((saved, packets)) => {
                state.snapshot = saved.snapshot;
                if !packets.is_empty() {
                    progress.saved = true;
                    state.selected = crate::selection_switch::source_selected_runtime(
                        &state.snapshot,
                        &saved.character,
                    )
                    .map_err(|e| fault(Stage::Wear, e))?;
                    for packet in packets {
                        emit(Stage::Wear, state, progress, Some(packet))?;
                    }
                }
            }
            Err(StoreError::Unavailable | StoreError::RevisionConflict) => {
                progress.caught_wear = true
            }
            Err(e) => return Err(fault(Stage::WearSave, e)),
        }
    }
    if combat::clear_after_hooks(&mut state.runtime).map_err(|e| fault(Stage::Clear, e))? {
        emit(
            Stage::Clear,
            state,
            progress,
            Some(EntryPacket {
                class: 0,
                opcode: 31,
                body: vec![0],
                compressed: false,
            }),
        )?;
    }
    Ok(progress)
}
