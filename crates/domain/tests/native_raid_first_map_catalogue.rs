//! Source cross-reference: C# dcaab226 RaidAdmission.Pvf.cs b8d397a7,
//! sirocco-raid-layouts.json 57707644 and ozma-raid-layouts.json 043696dd.
//! These are independent static lists and source map markers only.
//! Geometry and a source first-map label do not prove admission or progress.

use dof100_domain::{
    native_ozma_raid_route_metadata as ozma, native_sirocco_raid_route_metadata as sirocco,
    raid_admission::RaidMode,
};
use std::collections::BTreeSet;

const SOURCE_MODE_LISTS: [(RaidMode, &[u32]); 7] = [
    (
        RaidMode::OzmaNormal,
        &[
            100000592, 100000593, 100000594, 100000595, 100000602, 100000604, 100000605, 100000606,
        ],
    ),
    (
        RaidMode::OzmaGuide,
        &[
            100000593, 100000594, 100000595, 100000604, 100000605, 100000606, 400001551, 400001553,
        ],
    ),
    (
        RaidMode::OzmaSquad,
        &[
            100000593, 100000594, 100000595, 100000604, 100000605, 100000606, 400001556, 400001558,
        ],
    ),
    (
        RaidMode::SiroccoNormal,
        &[100000231, 100000232, 100000233, 100000234],
    ),
    (
        RaidMode::SiroccoHard,
        &[100000343, 100000344, 100000345, 100000346],
    ),
    (RaidMode::SiroccoGuide, &[100000387]),
    (RaidMode::SiroccoSquad, &[100000447]),
];

const SOURCE_OZMA_MARKERS: [(u32, u32, u32); 12] = [
    (100000592, 100002957, 100002964),
    (100000593, 100002217, 100002219),
    (100000594, 100002207, 100002211),
    (100000595, 100002227, 100002228),
    (100000602, 100002240, 100002243),
    (100000604, 100002887, 100002883),
    (100000605, 100002895, 100002893),
    (100000606, 100002904, 100002903),
    (400001551, 400004342, 400004348),
    (400001553, 400004355, 400004363),
    (400001556, 400004342, 400004348),
    (400001558, 400004355, 400004363),
];

const SOURCE_SIROCCO_MARKERS: [(u32, u32, u32); 10] = [
    (100000231, 100000709, 100000713),
    (100000232, 100000709, 100000773),
    (100000233, 100000709, 100000774),
    (100000234, 100000709, 100000775),
    (100000343, 100001337, 100001341),
    (100000344, 100001337, 100001345),
    (100000345, 100001337, 100001346),
    (100000346, 100001337, 100001347),
    (100000387, 100001530, 100001534),
    (100000447, 100001530, 100001534),
];

#[test]
fn static_mode_source_lists_match_exact_source_order_and_union() {
    let mut all = BTreeSet::new();
    let mut references = 0;
    for (mode, expected) in SOURCE_MODE_LISTS {
        assert_eq!(mode.first_maps(), expected);
        all.extend(mode.first_maps().iter().copied());
        references += expected.len();
    }
    let expected_union = SOURCE_OZMA_MARKERS
        .iter()
        .chain(SOURCE_SIROCCO_MARKERS.iter())
        .map(|row| row.0)
        .collect::<BTreeSet<_>>();
    assert_eq!(references, 34);
    assert_eq!(all.len(), 22);
    assert_eq!(all, expected_union);
}

#[test]
fn every_static_mode_dungeon_has_exact_original_catalogue_markers() {
    for (id, first, boss) in SOURCE_OZMA_MARKERS {
        let row = ozma::layout(id).unwrap();
        assert_eq!(
            (row.dungeon, row.first_map, row.boss_map),
            (id, first, boss)
        );
        assert!(row.rooms.iter().any(|room| room.map == first));
        assert!(row.rooms.iter().any(|room| room.map == boss));
        assert!(sirocco::layout(id).is_none());
    }
    for (id, first, boss) in SOURCE_SIROCCO_MARKERS {
        let row = sirocco::layout(id).unwrap();
        assert_eq!(
            (row.dungeon, row.first_map, row.boss_map),
            (id, first, boss)
        );
        assert!(row.rooms.iter().any(|room| room.map == first));
        assert!(row.rooms.iter().any(|room| room.map == boss));
        assert!(ozma::layout(id).is_none());
    }
}

#[test]
fn equal_static_geometry_does_not_merge_mode_dungeon_identifiers() {
    let guide = sirocco::layout(100000387).unwrap();
    let squad = sirocco::layout(100000447).unwrap();
    assert_ne!(guide.dungeon, squad.dungeon);
    assert_eq!(guide.rooms, squad.rooms);
    assert_eq!(
        (guide.first_map, guide.boss_map),
        (squad.first_map, squad.boss_map)
    );
    for (first, second) in [(400001551, 400001556), (400001553, 400001558)] {
        let left = ozma::layout(first).unwrap();
        let right = ozma::layout(second).unwrap();
        assert_ne!(left.dungeon, right.dungeon);
        assert_eq!(left.rooms, right.rooms);
        assert_eq!(
            (left.first_map, left.boss_map),
            (right.first_map, right.boss_map)
        );
    }
}
