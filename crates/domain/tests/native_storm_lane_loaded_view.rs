use dof100_domain::{
    native_storm_lane_loaded_view::{StormLoadedFacts, observes_loaded_room},
    native_storm_lane_route_metadata::storm_lane_source_layouts,
};

// A pure observation table over the existing immutable catalogue. These
// values are not a character, live run, admission witness or event.
#[test]
fn absent_or_inconsistent_loaded_observations_are_rejected() {
    let layout = &storm_lane_source_layouts()[0];
    let loaded = [layout.start];
    let facts = StormLoadedFacts {
        dungeon: layout.dungeon,
        map: layout.start,
        current_owner: true,
        current_run: true,
        phase: "Dungeon",
        player_dead: false,
        settlement_started: false,
        settlement_published: false,
        pending_room: false,
        loaded_map_values: &loaded,
    };
    // This boolean is only a model observation, never admission or proof
    // that a real run exists.
    assert!(observes_loaded_room(&facts));
    for denied in [
        StormLoadedFacts {
            current_owner: false,
            ..facts
        },
        StormLoadedFacts {
            current_run: false,
            ..facts
        },
        StormLoadedFacts {
            phase: "Town",
            ..facts
        },
        StormLoadedFacts {
            player_dead: true,
            ..facts
        },
        StormLoadedFacts {
            settlement_started: true,
            ..facts
        },
        StormLoadedFacts {
            settlement_published: true,
            ..facts
        },
        StormLoadedFacts {
            pending_room: true,
            ..facts
        },
        StormLoadedFacts {
            loaded_map_values: &[],
            ..facts
        },
        StormLoadedFacts {
            dungeon: u32::MAX,
            ..facts
        },
        StormLoadedFacts {
            map: u32::MAX,
            loaded_map_values: &[u32::MAX],
            ..facts
        },
    ] {
        assert!(!observes_loaded_room(&denied));
    }
}
