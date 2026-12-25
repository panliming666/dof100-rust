use dof100_domain::{
    AccountId, CharacterId,
    native_dgn3_ground_roll::{
        NativeDgn3GroundError as E, NativeDgn3GroundFacts, NativeDgn3GroundKind as K,
        plan_native_dgn3_ground_roll,
    },
    native_early_story3145::{
        ActorObservation, CurrentRoomObservation, DUNGEON, MAZE, QUEST, room, route,
    },
    native_shared_materials::SharedMaterialKind,
    native_story::{RoomPhase, StoryEntry},
};
use std::num::NonZeroU64;
fn entry() -> StoryEntry {
    StoryEntry {
        account: AccountId::new(1).unwrap(),
        character: CharacterId::new(100).unwrap(),
        stamp: NonZeroU64::MIN,
    }
}
fn current(map: u32) -> CurrentRoomObservation {
    CurrentRoomObservation {
        entry: entry(),
        quest: QUEST,
        dungeon: DUNGEON,
        maze: MAZE,
        map,
        phase: RoomPhase::Loaded,
        selected: true,
        ordinary_story: true,
        active_eligible_quest: true,
        completed_quest: false,
    }
}
fn actor(map: u32, placement: u16) -> ActorObservation {
    let template = room(QUEST, DUNGEON, MAZE, map)
        .unwrap()
        .actors
        .iter()
        .find(|x| x.placement == placement)
        .unwrap()
        .template;
    ActorObservation {
        entry: entry(),
        map,
        placement,
        template,
    }
}
fn facts() -> NativeDgn3GroundFacts {
    NativeDgn3GroundFacts {
        entry: Some(entry()),
        job: Some(9),
        raw_grow: Some(0),
        character_level: Some(2),
        difficulty: Some(0),
        party_members: Some(1),
        world_rate_percent: Some(100),
        equipment_rate_percent: Some(100),
        first_death_observed: Some(true),
        ordinary_story_drop_enabled: Some(true),
        settlement_started: Some(false),
        settlement_published: Some(false),
        activity_drops_active: Some(false),
        mod_drops_active: Some(false),
        special_run_active: Some(false),
        opal_active: Some(false),
        growth_contract_active: Some(false),
    }
}
fn drops(map: u32, placement: u16, tape: &[u64]) -> Vec<(u32, u32, K)> {
    let p =
        plan_native_dgn3_ground_roll(current(map), actor(map, placement), facts(), tape).unwrap();
    assert_eq!(p.consumed_samples(), tape.len());
    p.drops()
        .iter()
        .map(|d| (d.item(), d.count(), d.kind()))
        .collect()
}
const MISS: [u64; 9] = [986, 60, 50, 850, 830, 830, 830, 830, 830];
#[test]
fn original_normal_level3_all_category_and_world_draw_order() {
    assert!(drops(76121, 402, &MISS).is_empty());
    let out = drops(76121, 402, &[0; 14]);
    assert_eq!(
        out,
        [
            (0, 26, K::Gold),
            (6002, 1, K::OrdinaryStack),
            (401000103, 1, K::Equipment),
            (3030, 1, K::StoryMaterial),
            (3028, 1, K::StoryMaterial),
            (3027, 1, K::StoryMaterial),
            (3142, 1, K::StoryMaterial),
            (3151, 1, K::StoryMaterial),
            (3156, 1, K::StoryMaterial)
        ]
    );
    assert!(
        out.iter()
            .all(|(id, _, _)| SharedMaterialKind::from_item(*id).is_none())
    );
    let out = drops(
        76121,
        402,
        &[
            985, 26, 59, 999999, 3699, 49, 964900, 850, 830, 830, 830, 830, 830,
        ],
    );
    assert_eq!(out, [(0, 35, K::Gold), (80006, 1, K::OrdinaryStack)]);
    // Exact rarity ceiling and weighted last legal item; rare/unique have
    // no reachable grade3/5 pool, so no fabricated fallback equipment.
    let white_last = drops(
        76121,
        402,
        &[986, 60, 0, 699999, 76499, 850, 830, 830, 830, 830, 830],
    );
    assert_eq!(white_last, [(24001, 1, K::Equipment)]);
    let blue_first = drops(
        76121,
        402,
        &[986, 60, 0, 700000, 0, 850, 830, 830, 830, 830, 830],
    );
    assert_eq!(blue_first, [(401000105, 1, K::Equipment)]);
    let blue_last = drops(
        76121,
        402,
        &[986, 60, 0, 964899, 31374, 850, 830, 830, 830, 830, 830],
    );
    assert_eq!(blue_last, [(24002, 1, K::Equipment)]);
    assert!(
        drops(
            76121,
            402,
            &[986, 60, 0, 989999, 850, 830, 830, 830, 830, 830]
        )
        .is_empty()
    );
}
#[test]
fn corrected_level5_and_boss_grade3_source_facts() {
    let max = drops(
        76125,
        427,
        &[0, 26, 0, 0, 1699, 0, 0, 60874, 850, 830, 830, 830, 830, 830],
    );
    assert_eq!(
        max,
        [
            (0, 49, K::Gold),
            (6004, 1, K::OrdinaryStack),
            (24001, 1, K::Equipment)
        ]
    );
    let min = drops(76125, 427, &[0, 0, 60, 50, 850, 830, 830, 830, 830, 830]);
    assert_eq!(min, [(0, 38, K::Gold)]);
    // Boss grade3 actual actor429 at corrected level3, item book list only
    // after ordinary gold/stack/equipment and six world rolls.
    let boss = drops(
        76126,
        429,
        &[
            6506, 26, 239, 0, 0, 4199, 700000, 0, 850, 830, 830, 830, 830, 830, 2299, 99999,
        ],
    );
    assert_eq!(
        boss,
        [
            (0, 35, K::Gold),
            (6002, 1, K::OrdinaryStack),
            (401000105, 1, K::Equipment),
            (10149052, 1, K::StoryBook)
        ]
    );
    assert!(
        drops(
            76126,
            429,
            &[6507, 240, 4200, 850, 830, 830, 830, 830, 830, 2300]
        )
        .is_empty()
    );
    assert_eq!(
        drops(
            76126,
            429,
            &[6507, 240, 4200, 850, 830, 830, 830, 830, 830, 0, 0]
        ),
        [(10149045, 1, K::StoryBook)]
    );
}
#[test]
fn unsupported_scope_missing_unused_or_wrong_range_never_mints_output() {
    for f in [
        NativeDgn3GroundFacts {
            activity_drops_active: None,
            ..facts()
        },
        NativeDgn3GroundFacts {
            mod_drops_active: Some(true),
            ..facts()
        },
        NativeDgn3GroundFacts {
            world_rate_percent: Some(101),
            ..facts()
        },
        NativeDgn3GroundFacts {
            equipment_rate_percent: None,
            ..facts()
        },
        NativeDgn3GroundFacts {
            party_members: Some(2),
            ..facts()
        },
        NativeDgn3GroundFacts {
            first_death_observed: Some(false),
            ..facts()
        },
        NativeDgn3GroundFacts {
            settlement_published: Some(true),
            ..facts()
        },
        NativeDgn3GroundFacts {
            character_level: Some(17),
            ..facts()
        },
    ] {
        assert_eq!(
            plan_native_dgn3_ground_roll(current(76121), actor(76121, 402), f, &MISS),
            Err(E::SourceFacts)
        );
    }
    let c = current(76121);
    let a = actor(76121, 402);
    assert_eq!(
        plan_native_dgn3_ground_roll(c, a, facts(), &MISS[..8]),
        Err(E::MissingSample)
    );
    let mut extra = MISS.to_vec();
    extra.push(0);
    assert_eq!(
        plan_native_dgn3_ground_roll(c, a, facts(), &extra),
        Err(E::UnusedSample)
    );
    assert_eq!(
        plan_native_dgn3_ground_roll(c, a, facts(), &[0; 17]),
        Err(E::TooManySamples)
    );
    assert_eq!(
        plan_native_dgn3_ground_roll(c, a, facts(), &[10000]),
        Err(E::SampleOutOfRange)
    );
    assert_eq!(
        plan_native_dgn3_ground_roll(c, a, facts(), &[0, 27]),
        Err(E::SampleOutOfRange)
    );
    assert_eq!(
        plan_native_dgn3_ground_roll(c, a, facts(), &[986, 60, 0, 699999, 76500]),
        Err(E::SampleOutOfRange)
    );
    assert!(
        plan_native_dgn3_ground_roll(current(76126), actor(76126, 430), facts(), &MISS).is_err()
    );
    assert!(
        plan_native_dgn3_ground_roll(
            CurrentRoomObservation {
                phase: RoomPhase::Loading,
                ..c
            },
            a,
            facts(),
            &MISS
        )
        .is_err()
    );
    assert!(
        plan_native_dgn3_ground_roll(c, ActorObservation { template: 2, ..a }, facts(), &MISS)
            .is_err()
    );
}
#[test]
fn all_actual_route_hostiles_and_reachable_maximum_not_shared_slots() {
    let mut count = 0;
    for r in route(QUEST, DUNGEON, MAZE).unwrap() {
        for a in r.actors.iter().filter(|a| a.hostile) {
            let tape = if a.boss { vec![0; 16] } else { vec![0; 14] };
            let out = drops(r.map, a.placement, &tape);
            assert!(
                out.iter()
                    .all(|(i, _, _)| SharedMaterialKind::from_item(*i).is_none())
            );
            count += 1;
        }
    }
    assert_eq!(count, 28);
}
