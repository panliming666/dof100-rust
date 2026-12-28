//! Read-only observation of the original 3352 loaded story room. The
//! source's object/actor handling is deliberately outside this module.
//! No entry, event, task progress, combat, reward, or persistence is exposed.

/// Actual admitted route observed from a current authenticated session.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ObservedElevatorRoute {
    pub quest: u32,
    pub dungeon: u32,
    pub maze: u8,
}

/// Actual current room from the already admitted source route.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ObservedElevatorRoom {
    pub map: u32,
    pub x: u8,
    pub y: u8,
    pub story_layer: bool,
}

/// Facts must come from an existing legitimate current run and role. Any
/// missing fact remains unknown, not a default entry or invented progress.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct ElevatorRoomObservation {
    pub current_owner: Option<bool>,
    pub ordinary_run: Option<bool>,
    pub chain_quest: Option<u32>,
    pub dungeon: Option<u32>,
    pub map: Option<u32>,
    pub route: Option<ObservedElevatorRoute>,
    pub current_room: Option<ObservedElevatorRoom>,
    pub dungeon_phase: Option<bool>,
    pub room_loaded: Option<bool>,
    pub current_entry_present: Option<bool>,
    pub quest_currently_accepted: Option<bool>,
    pub player_dead: Option<bool>,
    pub settlement_started: Option<bool>,
    pub settlement_published: Option<bool>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ElevatorRoomStatus {
    Mismatch,
    IncompleteObservation,
    LoadedRouteObserved,
}

/// Fixed native StoryElevator3352.LoadedRoute, with the already-valid
/// current owner and loaded-room checks from its calling context. A
/// matching observation reports only this source room condition, never an
/// eligible interaction, next step, or task completion.
pub fn observe_elevator_room(facts: &ElevatorRoomObservation) -> ElevatorRoomStatus {
    use ElevatorRoomStatus::*;
    if facts.current_owner == Some(false)
        || facts.ordinary_run == Some(false)
        || facts.chain_quest.is_some_and(|id| id != 3352)
        || facts.dungeon.is_some_and(|id| id != 53)
        || facts.map.is_some_and(|id| id != 76384)
        || facts
            .route
            .is_some_and(|r| r.quest != 3352 || r.dungeon != 53 || r.maze != 2)
        || facts
            .current_room
            .is_some_and(|r| r.map != 76384 || r.x != 1 || r.y != 2 || !r.story_layer)
        || facts.dungeon_phase == Some(false)
        || facts.room_loaded == Some(false)
        || facts.current_entry_present == Some(false)
        || facts.quest_currently_accepted == Some(false)
        || facts.player_dead == Some(true)
        || facts.settlement_started == Some(true)
        || facts.settlement_published == Some(true)
    {
        return Mismatch;
    }
    if facts.current_owner.is_none()
        || facts.ordinary_run.is_none()
        || facts.chain_quest.is_none()
        || facts.dungeon.is_none()
        || facts.map.is_none()
        || facts.route.is_none()
        || facts.current_room.is_none()
        || facts.dungeon_phase.is_none()
        || facts.room_loaded.is_none()
        || facts.current_entry_present.is_none()
        || facts.quest_currently_accepted.is_none()
        || facts.player_dead.is_none()
        || facts.settlement_started.is_none()
        || facts.settlement_published.is_none()
    {
        return IncompleteObservation;
    }
    LoadedRouteObserved
}

#[cfg(test)]
mod elevator_room_observation_tests {
    use super::*;

    #[test]
    fn absent_facts_are_not_assumed() {
        assert_eq!(
            observe_elevator_room(&ElevatorRoomObservation::default()),
            ElevatorRoomStatus::IncompleteObservation
        );
        let partial = ElevatorRoomObservation {
            current_owner: Some(true),
            ordinary_run: Some(true),
            ..ElevatorRoomObservation::default()
        };
        assert_eq!(
            observe_elevator_room(&partial),
            ElevatorRoomStatus::IncompleteObservation
        );
    }

    #[test]
    fn explicit_negative_facts_are_never_reported_as_this_loaded_room() {
        // Detached negative field values only, never an admitted route,
        // actual role, verified event, or combat action.
        let empty = ElevatorRoomObservation::default();
        for facts in [
            ElevatorRoomObservation {
                current_owner: Some(false),
                ..empty
            },
            ElevatorRoomObservation {
                ordinary_run: Some(false),
                ..empty
            },
            ElevatorRoomObservation {
                chain_quest: Some(1),
                ..empty
            },
            ElevatorRoomObservation {
                dungeon: Some(1),
                ..empty
            },
            ElevatorRoomObservation {
                map: Some(1),
                ..empty
            },
            ElevatorRoomObservation {
                route: Some(ObservedElevatorRoute {
                    quest: 3352,
                    dungeon: 53,
                    maze: 1,
                }),
                ..empty
            },
            ElevatorRoomObservation {
                current_room: Some(ObservedElevatorRoom {
                    map: 76384,
                    x: 1,
                    y: 2,
                    story_layer: false,
                }),
                ..empty
            },
            ElevatorRoomObservation {
                dungeon_phase: Some(false),
                ..empty
            },
            ElevatorRoomObservation {
                room_loaded: Some(false),
                ..empty
            },
            ElevatorRoomObservation {
                current_entry_present: Some(false),
                ..empty
            },
            ElevatorRoomObservation {
                quest_currently_accepted: Some(false),
                ..empty
            },
            ElevatorRoomObservation {
                player_dead: Some(true),
                ..empty
            },
            ElevatorRoomObservation {
                settlement_started: Some(true),
                ..empty
            },
            ElevatorRoomObservation {
                settlement_published: Some(true),
                ..empty
            },
        ] {
            assert_eq!(observe_elevator_room(&facts), ElevatorRoomStatus::Mismatch);
        }
    }
}
