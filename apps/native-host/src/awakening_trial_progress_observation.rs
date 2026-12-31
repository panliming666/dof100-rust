//! Source-defined awakening trial layer-progress observation.
//! Original fd72 GameServer.AwakeningTrial.cs (BattleEnded and layer
//! transition conditions). This is not a live room operation, actor
//! acceptance, current-player proof, quest-ready change, or settlement.
use crate::awakening_scene_room::{ActorUse, SceneRoom};
use std::collections::BTreeSet;

#[derive(Clone, Copy, Debug)]
pub struct TrialLayerObservation<'a> {
    pub room: SceneRoom,
    /// Already observed battle-room removals, not the current other room's
    /// actors. The source's dummy is separate from the trial opponents.
    pub observed_battle_deaths: &'a BTreeSet<u16>,
    pub in_dungeon: bool,
    pub observed_pending_from_battle: bool,
    pub player_dead: bool,
    pub settlement_started: bool,
    pub settlement_published: bool,
    pub terminal_sent: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SourceTrialLayerStatus {
    OutsideTrialLayer,
    LayerFrozen,
    BattleIncomplete {
        observed_opponents: u8,
        pending_observed: bool,
    },
    BattleComplete,
    BattleCompleteWithPendingLayer,
    MemoryWithoutCompleteBattle,
    MemoryAfterCompleteBattle,
}

/// Read-only source policy on observations only. The result is not a
/// transition command. Future current-scene handling still independently
/// establishes lawful ownership, quest, actual accepted battle facts and
/// publication; this projection never marks a quest or performs a move.
pub fn observe_source_trial_layer(
    observation: TrialLayerObservation<'_>,
) -> SourceTrialLayerStatus {
    use SceneRoom::{TrialBattle, TrialMemoryLayer};
    use SourceTrialLayerStatus::*;
    if !matches!(observation.room, TrialBattle | TrialMemoryLayer) {
        return OutsideTrialLayer;
    }
    if !observation.in_dungeon
        || observation.player_dead
        || observation.settlement_started
        || observation.settlement_published
        || observation.terminal_sent
    {
        return LayerFrozen;
    }
    let opponents = TrialBattle
        .actors()
        .iter()
        .filter(|a| a.usage == ActorUse::TrialOpponent);
    let count = opponents.clone().count();
    let observed = opponents
        .filter(|a| observation.observed_battle_deaths.contains(&a.id))
        .count();
    // Opponent membership is the already pinned source room catalog,
    // not a raw numeric count from the client or a terminal dummy.
    let complete = count == 3 && observed == count;
    match observation.room {
        TrialBattle if !complete => BattleIncomplete {
            observed_opponents: observed as u8,
            pending_observed: observation.observed_pending_from_battle,
        },
        TrialBattle if observation.observed_pending_from_battle => BattleCompleteWithPendingLayer,
        TrialBattle => BattleComplete,
        TrialMemoryLayer if complete => MemoryAfterCompleteBattle,
        TrialMemoryLayer => MemoryWithoutCompleteBattle,
        _ => OutsideTrialLayer,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn source_trial_pending_layer_distinguishes_three_opponents_from_dummy() {
        use SourceTrialLayerStatus::*;
        let actors = SceneRoom::TrialBattle.actors();
        let enemies: BTreeSet<_> = actors
            .iter()
            .filter(|a| a.usage == ActorUse::TrialOpponent)
            .map(|a| a.id)
            .collect();
        let dummy: BTreeSet<_> = actors
            .iter()
            .filter(|a| a.usage == ActorUse::SceneDummy)
            .map(|a| a.id)
            .collect();
        assert_eq!(enemies.len(), 3);
        assert_eq!(dummy.len(), 1);
        let base = TrialLayerObservation {
            room: SceneRoom::TrialBattle,
            observed_battle_deaths: &dummy,
            in_dungeon: true,
            observed_pending_from_battle: true,
            player_dead: false,
            settlement_started: false,
            settlement_published: false,
            terminal_sent: false,
        };
        assert_eq!(
            observe_source_trial_layer(base),
            BattleIncomplete {
                observed_opponents: 0,
                pending_observed: true,
            }
        );
        for omitted in &enemies {
            let mut incomplete = enemies.clone();
            incomplete.remove(omitted);
            incomplete.extend(dummy.iter().copied());
            assert_eq!(
                observe_source_trial_layer(TrialLayerObservation {
                    observed_battle_deaths: &incomplete,
                    ..base
                }),
                BattleIncomplete {
                    observed_opponents: 2,
                    pending_observed: true
                }
            );
        }
        let completed = TrialLayerObservation {
            observed_battle_deaths: &enemies,
            ..base
        };
        assert_eq!(
            observe_source_trial_layer(completed),
            BattleCompleteWithPendingLayer
        );
        assert_eq!(
            observe_source_trial_layer(TrialLayerObservation {
                observed_pending_from_battle: false,
                ..completed
            }),
            BattleComplete
        );
        assert_eq!(
            observe_source_trial_layer(TrialLayerObservation {
                room: SceneRoom::TrialMemoryLayer,
                ..completed
            }),
            MemoryAfterCompleteBattle
        );
        assert_eq!(
            observe_source_trial_layer(TrialLayerObservation {
                room: SceneRoom::TrialMemoryLayer,
                ..base
            }),
            MemoryWithoutCompleteBattle
        );
        for frozen in [
            TrialLayerObservation {
                in_dungeon: false,
                ..completed
            },
            TrialLayerObservation {
                player_dead: true,
                ..completed
            },
            TrialLayerObservation {
                settlement_started: true,
                ..completed
            },
            TrialLayerObservation {
                settlement_published: true,
                ..completed
            },
            TrialLayerObservation {
                terminal_sent: true,
                ..completed
            },
        ] {
            assert_eq!(observe_source_trial_layer(frozen), LayerFrozen);
        }
        for foreign in [SceneRoom::TrialEntry, SceneRoom::EnlightenmentMemory] {
            assert_eq!(
                observe_source_trial_layer(TrialLayerObservation {
                    room: foreign,
                    ..completed
                }),
                OutsideTrialLayer
            );
        }
    }
}
