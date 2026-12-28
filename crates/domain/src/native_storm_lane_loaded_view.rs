//! Read-only observation of a loaded room in an existing Storm Lane run.
//!
//! Frozen C# GameServer.StormCleanup.cs, source commit
//! 68d38fbd5e2a26e6cbef6a500325a27299ddac1f, lines 22–23.
//! The existing caller establishes current ownership and a current run;
//! this component never establishes either, admits a route or handles events.

use crate::native_storm_lane_route_metadata::storm_lane_source_layout;

/// Independently established observations from a current run. No actor or
/// client report, reward, eligibility mutation, or persistent state is used.
#[derive(Clone, Copy, Debug)]
pub struct StormLoadedFacts<'a> {
    pub dungeon: u32,
    pub map: u32,
    pub current_owner: bool,
    pub current_run: bool,
    pub phase: &'a str,
    pub player_dead: bool,
    pub settlement_started: bool,
    pub settlement_published: bool,
    pub pending_room: bool,
    pub loaded_map_values: &'a [u32],
}

/// Only a registered route's current loaded map may be observed. The phase,
/// life, settlement, pending-room and loaded-map predicates match the source's
/// Loaded observation. Ownership, run identity and route provenance remain
/// independent prerequisites supplied by the existing trusted caller.
pub fn observes_loaded_room(facts: &StormLoadedFacts<'_>) -> bool {
    facts.current_owner
        && facts.current_run
        && storm_lane_source_layout(facts.dungeon)
            .is_some_and(|layout| layout.source_room(facts.map).is_some())
        && facts.phase == "Dungeon"
        && !facts.player_dead
        && !facts.settlement_started
        && !facts.settlement_published
        && !facts.pending_room
        && facts.loaded_map_values.contains(&facts.map)
}
