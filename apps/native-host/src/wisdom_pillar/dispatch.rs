//! The shared mail/205/adventure suffix follows a normally completed Wisdom
//! core. A throwing EXP save never reaches it; caught wear failures still do.
use super::{battle, session::State};
use crate::{
    ordinary3_session::{
        self, OrdinaryCommandContext, OrdinaryPublication, OrdinaryServiceFault,
        OrdinarySessionResult, OrdinarySessionState, OrdinaryStage,
    },
    store::{NativeMysqlStore, StoreError},
    tutorial_combat::CombatEntropy,
};
fn stage(stage: battle::Stage) -> OrdinaryStage {
    match stage {
        battle::Stage::Ground => OrdinaryStage::Ground38,
        battle::Stage::ExperienceSave => OrdinaryStage::ExperienceSave,
        battle::Stage::Experience => OrdinaryStage::Experience37,
        battle::Stage::Confirmed => OrdinaryStage::KilledAdopted,
        battle::Stage::WearSave => OrdinaryStage::WearSave,
        battle::Stage::Wear => OrdinaryStage::Wear14,
        battle::Stage::Clear => OrdinaryStage::RoomClear,
    }
}
pub fn execute_factory39(
    store: &NativeMysqlStore,
    state: OrdinarySessionState,
    context: &OrdinaryCommandContext<'_>,
    mut clock: impl FnMut() -> i64,
    wear: impl FnMut() -> Result<CombatEntropy, StoreError>,
    mut publisher: impl FnMut(OrdinaryPublication) -> Result<(), StoreError>,
) -> OrdinarySessionResult {
    let before = state.character.clone();
    let mut core = State {
        snapshot: state.snapshot.clone(),
        selected: state.character.clone(),
        runtime: state.runtime.clone(),
    };
    let mut result = OrdinarySessionResult {
        state,
        close_transport: false,
        failure: None,
        caught: vec![],
    };
    if context.opcode != 39 {
        result.close_transport = true;
        result.failure = Some(OrdinaryServiceFault {
            stage: OrdinaryStage::Guard,
            error: StoreError::InvalidRecord,
        });
        return result;
    }
    let progress = battle::execute_factory_core(
        store,
        &mut core,
        context.current_owner,
        context.body,
        clock(),
        wear,
        |publication| {
            result.state.snapshot = publication.state.snapshot.clone();
            result.state.character = publication.state.selected.clone();
            result.state.runtime = publication.state.runtime.clone();
            if let Some(total) = publication.progress.mastery {
                result.state.adventure.last_mastery_experience = total;
            }
            publisher(OrdinaryPublication {
                stage: stage(publication.stage),
                state: result.state.clone(),
                packets: publication.packet.into_iter().collect(),
            })
        },
    );
    result.state.snapshot = core.snapshot;
    result.state.character = core.selected;
    result.state.runtime = core.runtime;
    match progress {
        Err(failure) => {
            result.close_transport = true;
            result.failure = Some(OrdinaryServiceFault {
                stage: stage(failure.stage),
                error: failure.error,
            });
            return result;
        }
        Ok(progress) => {
            if let Some(total) = progress.mastery {
                result.state.adventure.last_mastery_experience = total;
            }
            if progress.caught_wear {
                result.caught.push(OrdinaryServiceFault {
                    stage: OrdinaryStage::WearSave,
                    error: StoreError::Unavailable,
                });
            }
        }
    }
    if context.current_owner
        && let Err(failure) = ordinary3_session::finish_core(
            store,
            &mut result,
            &before,
            context,
            &mut clock,
            &mut publisher,
        )
    {
        result.close_transport = true;
        result.failure = Some(failure);
    }
    result
}
