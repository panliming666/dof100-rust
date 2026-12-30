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
pub struct SettlementPublication {
    pub ordinary: OrdinaryPublication,
    pub read_current: bool,
}
pub struct SettlementResult {
    pub ordinary: OrdinarySessionResult,
    pub read_current: bool,
}
/// Original self-revival commits before ACK41 and then uses the same common
/// mail/205/adventure suffix. C40 itself has no storage stage.
pub fn execute_factory_life(
    store: &NativeMysqlStore,
    state: OrdinarySessionState,
    context: &OrdinaryCommandContext<'_>,
    mut clock: impl FnMut() -> i64,
    mut publisher: impl FnMut(OrdinaryPublication) -> Result<(), StoreError>,
) -> OrdinarySessionResult {
    let before = state.character.clone();
    let mut result = OrdinarySessionResult {
        state,
        close_transport: false,
        failure: None,
        caught: vec![],
    };
    let core = super::life::execute(
        store,
        State {
            snapshot: result.state.snapshot.clone(),
            selected: result.state.character.clone(),
            runtime: result.state.runtime.clone(),
        },
        context.opcode,
        context.body,
        context.current_owner,
        clock(),
        |publication| {
            result.state.snapshot = publication.state.snapshot;
            result.state.character = publication.state.selected;
            result.state.runtime = publication.state.runtime;
            publisher(OrdinaryPublication {
                stage: OrdinaryStage::RoomClear,
                state: result.state.clone(),
                packets: vec![publication.packet],
            })
        },
    );
    result.state.snapshot = core.state.snapshot;
    result.state.character = core.state.selected;
    result.state.runtime = core.state.runtime;
    result.close_transport = core.transport_failed || core.error.is_some();
    if let Some(error) = core.error {
        result.failure = Some(OrdinaryServiceFault {
            stage: OrdinaryStage::RoomClear,
            error,
        });
    }
    if core.caught_save {
        result.caught.push(OrdinaryServiceFault {
            stage: OrdinaryStage::RoomClear,
            error: StoreError::Unavailable,
        });
    }
    finish_pickup(store, result, &before, context, &mut clock, &mut publisher)
}
/// Same common suffix as C39, after the three original explicit-clear stages.
/// The extra read marker is an adoption boundary, never an extra SQL request.
pub fn execute_factory46(
    store: &NativeMysqlStore,
    state: OrdinarySessionState,
    context: &OrdinaryCommandContext<'_>,
    random: &mut impl crate::ordinary3_combat::LootRandom,
    mut clock: impl FnMut() -> crate::ordinary3_settlement_session::SettlementClock,
    mut publisher: impl FnMut(SettlementPublication) -> Result<(), StoreError>,
) -> SettlementResult {
    use super::settlement_session::{self, Stage};
    let before = state.character.clone();
    let mut core = State {
        snapshot: state.snapshot.clone(),
        selected: before.clone(),
        runtime: state.runtime.clone(),
    };
    let mut result = OrdinarySessionResult {
        state,
        close_transport: false,
        failure: None,
        caught: vec![],
    };
    let mut read_current = false;
    let progress = settlement_session::execute_factory_core(
        store,
        &mut core,
        &settlement_session::Context {
            current_owner: context.current_owner,
            body: context.body,
            guild: context.guild,
        },
        random,
        &mut clock,
        |publication| {
            read_current = publication.progress.read_current;
            result.state.snapshot = publication.state.snapshot.clone();
            result.state.character = publication.state.selected.clone();
            result.state.runtime = publication.state.runtime.clone();
            if let Some(total) = publication.progress.mastery {
                result.state.adventure.last_mastery_experience = total;
            }
            let stage = match publication.stage {
                Stage::PieceSave | Stage::AdventureSave | Stage::QuestSave | Stage::GuildSave => {
                    OrdinaryStage::SettlementExperienceSave
                }
                Stage::Published | Stage::Cards => OrdinaryStage::SettlementAdopted,
                _ => OrdinaryStage::SettlementResult,
            };
            publisher(SettlementPublication {
                ordinary: OrdinaryPublication {
                    stage,
                    state: result.state.clone(),
                    packets: publication.packet.into_iter().collect(),
                },
                read_current,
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
                stage: OrdinaryStage::SettlementResult,
                error: failure.error,
            });
        }
        Ok(progress) => {
            read_current = progress.read_current;
            if progress.caught_piece || progress.caught_quest || progress.caught_guild {
                result.caught.push(OrdinaryServiceFault {
                    stage: OrdinaryStage::SettlementExperienceSave,
                    error: StoreError::Unavailable,
                });
            }
            if let Some(total) = progress.mastery {
                result.state.adventure.last_mastery_experience = total;
            }
            if context.current_owner
                && let Err(failure) = ordinary3_session::finish_core(
                    store,
                    &mut result,
                    &before,
                    context,
                    &mut || clock().now,
                    &mut |ordinary| {
                        publisher(SettlementPublication {
                            ordinary,
                            read_current,
                        })
                    },
                )
            {
                result.close_transport = true;
                result.failure = Some(failure);
            }
        }
    }
    SettlementResult {
        ordinary: result,
        read_current,
    }
}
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
/// Original ground receipt/Journey stages, followed by the common suffix only
/// when Source would run it. Wisdom has no ordinary reward cards to auto-claim.
pub fn execute_factory43(
    store: &NativeMysqlStore,
    state: OrdinarySessionState,
    context: &OrdinaryCommandContext<'_>,
    mut clock: impl FnMut() -> i64,
    mut publisher: impl FnMut(OrdinaryPublication) -> Result<(), StoreError>,
) -> OrdinarySessionResult {
    let before = state.character.clone();
    let result = ordinary3_session::execute_wisdom_pickup_core(
        store,
        state,
        context,
        &mut clock,
        &mut publisher,
    );
    finish_pickup(store, result, &before, context, &mut clock, &mut publisher)
}
/// Only a trusted actual-Source edge supplies the observed structured entropy;
/// production owns its draws through execute_factory43.
pub fn execute_factory43_observed(
    store: &NativeMysqlStore,
    state: OrdinarySessionState,
    context: &OrdinaryCommandContext<'_>,
    mut clock: impl FnMut() -> i64,
    mut publisher: impl FnMut(OrdinaryPublication) -> Result<(), StoreError>,
    options: &mut dyn FnMut(i64) -> Result<String, StoreError>,
) -> OrdinarySessionResult {
    let before = state.character.clone();
    let result = ordinary3_session::execute_wisdom_pickup_core_observed(
        store,
        state,
        context,
        &mut clock,
        &mut publisher,
        options,
    );
    finish_pickup(store, result, &before, context, &mut clock, &mut publisher)
}
fn finish_pickup(
    store: &NativeMysqlStore,
    mut result: OrdinarySessionResult,
    before: &crate::store::CharacterRecord,
    context: &OrdinaryCommandContext<'_>,
    clock: &mut impl FnMut() -> i64,
    publisher: &mut impl FnMut(OrdinaryPublication) -> Result<(), StoreError>,
) -> OrdinarySessionResult {
    if result.close_transport || !context.current_owner {
        return result;
    }
    let now = clock();
    let day = crate::journey::service_day(now);
    let needs = before.level != result.state.character.level
        || before.state_json != result.state.character.state_json
        || context.arad_refresh_at > 0 && now >= context.arad_refresh_at
        || day.is_ok_and(|day| result.state.adventure.day < day);
    if needs
        && let Err(error) =
            ordinary3_session::finish_core(store, &mut result, before, context, clock, publisher)
    {
        result.close_transport = true;
        result.failure = Some(error);
    }
    result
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
