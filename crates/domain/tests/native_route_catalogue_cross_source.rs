//! Cross-catalogue regression for the pinned C# dcaab226 source snapshot.
//! Source files: special-dungeon-layouts.json 354463f3, sirocco-raid-layouts.json
//! 57707644, ozma-raid-layouts.json 043696dd, blade-dungeon-layouts.json 51797844,
//! AbaddonCN.Pvf.cs ccb09aca and PalaceAndMines.Pvf.cs 63a9719e.
//! These intersections describe source identifiers, not admission or live routing.

use dof100_domain::{
    native_abaddon_route_metadata as abaddon, native_blade_song_route_metadata as blade,
    native_ozma_raid_route_metadata as ozma, native_palace_176_route_metadata as palace176,
    native_palace_177_route_metadata as palace177, native_sirocco_raid_route_metadata as sirocco,
    native_special_dungeon_route_metadata as special,
};
use std::collections::BTreeSet;

struct Census {
    dungeons: BTreeSet<u32>,
    maps: BTreeSet<u32>,
    room_rows: usize,
}

fn census(rows: impl Iterator<Item = (u32, u32, u32, Vec<u32>)>) -> Census {
    let mut result = Census {
        dungeons: BTreeSet::new(),
        maps: BTreeSet::new(),
        room_rows: 0,
    };
    for (dungeon, first, boss, rooms) in rows {
        assert!(result.dungeons.insert(dungeon));
        assert!(rooms.contains(&first));
        assert!(rooms.contains(&boss));
        result.room_rows += rooms.len();
        result.maps.extend(rooms);
    }
    result
}

#[test]
fn pinned_four_resource_census_and_pairwise_same_namespace_intersections() {
    // These are the four exact source resources, not an assertion that
    // all other catalogues must be disjoint.
    let special = census(special::LAYOUTS.iter().map(|row| {
        (
            row.dungeon,
            row.first_map,
            row.boss_map,
            row.rooms.iter().map(|r| r.map).collect(),
        )
    }));
    let sirocco = census(sirocco::LAYOUTS.iter().map(|row| {
        (
            row.dungeon,
            row.first_map,
            row.boss_map,
            row.rooms.iter().map(|r| r.map).collect(),
        )
    }));
    let ozma = census(ozma::LAYOUTS.iter().map(|row| {
        (
            row.dungeon,
            row.first_map,
            row.boss_map,
            row.rooms.iter().map(|r| r.map).collect(),
        )
    }));
    let blade = census(blade::LAYOUTS.iter().map(|row| {
        (
            row.dungeon,
            row.first_map,
            row.boss_map,
            row.rooms.iter().map(|r| r.map).collect(),
        )
    }));
    let catalogues = [special, sirocco, ozma, blade];
    let expected = [
        (28, 254, 254),
        (123, 327, 565),
        (31, 119, 236),
        (163, 199, 1468),
    ];
    for (i, catalogue) in catalogues.iter().enumerate() {
        assert_eq!(
            (
                catalogue.dungeons.len(),
                catalogue.maps.len(),
                catalogue.room_rows,
            ),
            expected[i]
        );
        for other in catalogues.iter().skip(i + 1) {
            assert!(catalogue.dungeons.is_disjoint(&other.dungeons));
            assert!(catalogue.maps.is_disjoint(&other.maps));
        }
    }
}

#[test]
fn original_numeric_ids_overlap_between_dungeon_and_map_namespaces() {
    let abaddon_dungeons = abaddon::LAYOUTS
        .iter()
        .map(|row| row.dungeon)
        .collect::<BTreeSet<_>>();
    let special_maps = special::LAYOUTS
        .iter()
        .flat_map(|row| row.rooms.iter().map(|r| r.map))
        .collect::<BTreeSet<_>>();
    assert_eq!(
        abaddon_dungeons
            .intersection(&special_maps)
            .copied()
            .collect::<Vec<_>>(),
        vec![100000158, 100000159, 100000160, 100000161]
    );

    let abaddon_maps = abaddon::LAYOUTS
        .iter()
        .flat_map(|row| row.rooms.iter().map(|r| r.map))
        .collect::<BTreeSet<_>>();
    let sirocco_dungeons = sirocco::LAYOUTS
        .iter()
        .map(|row| row.dungeon)
        .collect::<BTreeSet<_>>();
    let mut expected = (100000231..=100000246).collect::<Vec<_>>();
    expected.extend(100000261..=100000264);
    expected.extend(100000271..=100000274);
    assert_eq!(
        abaddon_maps
            .intersection(&sirocco_dungeons)
            .copied()
            .collect::<Vec<_>>(),
        expected
    );
}

#[test]
fn nearby_equal_numeric_ids_keep_independent_original_markers() {
    let special = special::layout(100000007).unwrap();
    let expected = [
        (100000158, 0, 0, 100000240, 100000250),
        (100000159, 1, 0, 100000251, 100000261),
        (100000160, 2, 0, 100000274, 100000284),
        (100000161, 3, 0, 100000291, 100000289),
    ];
    for (id, x, y, first, boss) in expected {
        let room = special.rooms.iter().find(|r| r.map == id).unwrap();
        assert_eq!((room.x, room.y), (x, y));
        let dungeon = abaddon::layout(id).unwrap();
        assert_eq!((dungeon.first_map, dungeon.boss_map), (first, boss));
    }
    let p176 = palace176::palace_176_source_layout(100000176, 0, 0).unwrap();
    let p177 = palace177::palace_177_source_layout(100000177, 0).unwrap();
    assert_eq!((p176.start, p176.end), (100000356, 100000364));
    assert_eq!((p177.start, p177.end), (100000384, 100000383));
    for (id, x) in [(p176.dungeon, 8), (p177.dungeon, 9)] {
        let room = special.rooms.iter().find(|r| r.map == id).unwrap();
        assert_eq!((room.x, room.y), (x, 1));
    }
}
