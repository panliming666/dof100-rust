use dof100_domain::native_black_crow_522_route_metadata::{
    BLACK_CROW_522_SOURCE_DUNGEON, BLACK_CROW_522_SOURCE_VARIANTS, BlackCrow522SourceRoom,
    black_crow_522_source_layout,
};
use std::collections::BTreeSet;

const COORDS: [(u8, u8); 12] = [
    (0, 0),
    (1, 0),
    (2, 0),
    (2, 1),
    (3, 1),
    (4, 1),
    (5, 1),
    (1, 1),
    (1, 2),
    (2, 2),
    (3, 2),
    (6, 1),
];
const ORIGINAL_EXITS: [&[u8]; 12] = [
    &[1],
    &[0, 2],
    &[1, 3],
    &[2, 4, 7],
    &[3, 5, 10],
    &[4, 6],
    &[5, 11],
    &[3, 8],
    &[7, 9],
    &[8, 10],
    &[4, 9],
    &[6],
];
const ORIGINAL_MAPS: [[u32; 12]; 4] = [
    [
        100002691, 100002692, 100002693, 100002694, 100002695, 100002696, 100002697, 100002699,
        100002700, 100002701, 100002702, 100002698,
    ],
    [
        100002789, 100002790, 100002791, 100002792, 100002793, 100002794, 100002795, 100002797,
        100002798, 100002799, 100002800, 100002796,
    ],
    [
        100002801, 100002802, 100002803, 100002804, 100002805, 100002806, 100002807, 100002809,
        100002810, 100002811, 100002812, 100002808,
    ],
    [
        100002813, 100002814, 100002815, 100002816, 100002817, 100002818, 100002819, 100002821,
        100002822, 100002823, 100002824, 100002820,
    ],
];

#[test]
fn exact_four_source_map_rows_and_48_distinct_rooms() {
    assert_eq!(BLACK_CROW_522_SOURCE_DUNGEON, 100000522);
    assert_eq!(BLACK_CROW_522_SOURCE_VARIANTS, [0, 1, 2, 3]);
    let mut all = BTreeSet::new();
    for (variant, maps) in BLACK_CROW_522_SOURCE_VARIANTS
        .into_iter()
        .zip(ORIGINAL_MAPS)
    {
        let layout = black_crow_522_source_layout(100000522, variant).unwrap();
        assert_eq!((layout.dungeon, layout.variant), (100000522, variant));
        assert_eq!(layout.source_maps(), &maps);
        assert_eq!(layout.source_boss_index, 11);
        assert_eq!(layout.source_room_by_index(11).unwrap().map, maps[11]);
        let mut coords = BTreeSet::new();
        for (index, map) in (0u8..12).zip(maps) {
            let i = usize::from(index);
            let (x, y) = COORDS[i];
            let expected = BlackCrow522SourceRoom {
                index,
                map,
                x,
                y,
                source_exit_indices: ORIGINAL_EXITS[i],
            };
            assert_eq!(layout.source_room_by_index(index), Some(expected));
            assert_eq!(layout.source_room(map), Some(expected));
            assert!(coords.insert((x, y)));
            assert!(all.insert(map));
        }
        assert_eq!(coords.len(), 12);
    }
    assert_eq!(all.len(), 48);
}

#[test]
fn raw_exit_indices_remain_local_to_each_complete_source_map_row() {
    for variant in BLACK_CROW_522_SOURCE_VARIANTS {
        let layout = black_crow_522_source_layout(100000522, variant).unwrap();
        for index in 0..12u8 {
            let room = layout.source_room_by_index(index).unwrap();
            let expected = ORIGINAL_EXITS[usize::from(index)];
            assert_eq!(room.source_exit_indices, expected);
            for &to in expected {
                let target = layout.source_room_by_index(to).unwrap();
                assert_eq!(
                    target.map,
                    ORIGINAL_MAPS[usize::from(variant)][usize::from(to)]
                );
                // Source relationship only; no claim about moving a role.
                assert!(target.source_exit_indices.contains(&index));
            }
        }
        for (other, maps) in BLACK_CROW_522_SOURCE_VARIANTS
            .into_iter()
            .zip(ORIGINAL_MAPS)
        {
            for map in maps {
                assert_eq!(layout.source_room(map).is_some(), variant == other);
            }
        }
        for index in 12..=u8::MAX {
            assert!(layout.source_room_by_index(index).is_none());
        }
    }
}

#[test]
fn other_black_crow_and_challenge_dungeons_are_not_inferred() {
    for dungeon in [
        0,
        100000521,
        100000523,
        100000524,
        100000526,
        100002663,
        u32::MAX,
    ] {
        for variant in 0..=u8::MAX {
            assert!(black_crow_522_source_layout(dungeon, variant).is_none());
        }
    }
    for variant in 4..=u8::MAX {
        assert!(black_crow_522_source_layout(100000522, variant).is_none());
    }
    let actual = black_crow_522_source_layout(100000522, 0).unwrap();
    for unknown in [0, 100002690, 100002703, u32::MAX] {
        assert!(actual.source_room(unknown).is_none());
    }
}
