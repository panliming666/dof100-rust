use dof100_domain::native_palace_002_route_metadata::{
    PALACE_002_SOURCE_DUNGEON, PALACE_002_SOURCE_MAZES, Palace002SourceRoom,
    palace_002_source_layout,
};
use std::collections::BTreeSet;

type SourceRoom = (u32, u8, u8);
type SourceRow = (u8, u32, u32, &'static [SourceRoom], &'static [&'static str]);

const EXPECTED: [SourceRow; 4] = [
    (
        0,
        100000030,
        100000042,
        &[
            (100000030, 1, 0),
            (100000029, 0, 0),
            (100000031, 2, 0),
            (100000038, 0, 1),
            (100000040, 2, 1),
            (100000035, 0, 2),
            (100000036, 1, 2),
            (100000037, 2, 2),
            (100000041, 0, 3),
            (100000042, 1, 3),
            (100000043, 2, 3),
        ],
        &["JJFFMM", "KKAAKK", "LLFFOO", "DDFFGG"],
    ),
    (
        1,
        100000057,
        100000045,
        &[
            (100000057, 1, 3),
            (100000044, 0, 0),
            (100000045, 1, 0),
            (100000046, 2, 0),
            (100000050, 0, 1),
            (100000051, 1, 1),
            (100000052, 2, 1),
            (100000047, 0, 2),
            (100000049, 2, 2),
            (100000056, 0, 3),
            (100000058, 2, 3),
        ],
        &["JJFFMM", "LLFFOO", "KKAAKK", "DDFFGG"],
    ),
    (
        2,
        100000066,
        100000069,
        &[
            (100000066, 1, 2),
            (100000059, 0, 0),
            (100000060, 1, 0),
            (100000062, 2, 0),
            (100000063, 0, 1),
            (100000064, 1, 1),
            (100000065, 2, 1),
            (100000068, 2, 2),
            (100000069, 3, 2),
        ],
        &["JJNNMMAA", "DDOOKKAA", "AACCDDEE"],
    ),
    (
        3,
        100000077,
        100000074,
        &[
            (100000077, 2, 0),
            (100000074, 0, 0),
            (100000075, 1, 0),
            (100000078, 1, 1),
            (100000079, 2, 1),
            (100000080, 3, 1),
            (100000081, 1, 2),
            (100000083, 2, 2),
            (100000084, 3, 2),
        ],
        &["BBMMIIAA", "AAKKLLMM", "AADDHHGG"],
    ),
];

#[test]
fn original_four_exact_sparse_layouts_with_40_distinct_rooms() {
    assert_eq!(PALACE_002_SOURCE_DUNGEON, 100000002);
    assert_eq!(PALACE_002_SOURCE_MAZES, [0, 1, 2, 3]);
    let mut all = BTreeSet::new();
    for (maze, start, end, original, doors) in EXPECTED {
        let actual = palace_002_source_layout(100000002, maze).unwrap();
        assert_eq!((actual.dungeon, actual.maze), (100000002, maze));
        assert_eq!((actual.start, actual.end), (start, end));
        assert_eq!(actual.raw_door_rows, doors);
        assert_eq!(actual.rooms.len(), original.len());
        assert_eq!(actual.rooms.first().unwrap().map, start);
        assert!(actual.source_room(end).is_some());
        let mut coords = BTreeSet::new();
        for (&room, &(map, x, y)) in actual.rooms.iter().zip(original) {
            let e = Palace002SourceRoom {
                map,
                x,
                y,
                layer: false,
            };
            assert_eq!(room, e);
            assert_eq!(actual.source_room(map), Some(e));
            assert_eq!(actual.source_room_at(x, y), Some(e));
            assert!(coords.insert((x, y)));
            assert!(all.insert(map));
        }
    }
    assert_eq!(all.len(), 40);
}

#[test]
fn raw_rectangular_door_grids_keep_sparse_room_membership_distinct_from_cells() {
    for (maze, _, _, original, doors) in EXPECTED {
        let layout = palace_002_source_layout(100000002, maze).unwrap();
        for (y, row) in doors.iter().enumerate() {
            assert_eq!(layout.raw_door_rows[y], *row);
            assert_eq!(row.len() % 2, 0);
            assert!(
                row.as_bytes()
                    .chunks_exact(2)
                    .all(|pair| pair[0] == pair[1])
            );
        }
        for x in 0..=5u8 {
            for y in 0..=5u8 {
                let expected = original.iter().find(|r| (r.1, r.2) == (x, y));
                assert_eq!(
                    layout.source_room_at(x, y).map(|room| room.map),
                    expected.map(|r| r.0)
                );
            }
        }
    }
    let first = palace_002_source_layout(100000002, 0).unwrap();
    assert!(first.source_room_at(1, 1).is_none());
    let second = palace_002_source_layout(100000002, 1).unwrap();
    assert!(second.source_room_at(1, 2).is_none());
    let third = palace_002_source_layout(100000002, 2).unwrap();
    assert!(third.source_room_at(3, 0).is_none());
}

#[test]
fn unknown_maze_dungeon_and_cross_variant_map_ids_remain_absent() {
    for dungeon in [0, 100000001, 100000003, 100000176, 100000214, u32::MAX] {
        assert!(palace_002_source_layout(dungeon, 0).is_none());
    }
    for maze in 4..=u8::MAX {
        assert!(palace_002_source_layout(100000002, maze).is_none());
    }
    for (maze, _, _, original, _) in EXPECTED {
        let layout = palace_002_source_layout(100000002, maze).unwrap();
        for (_, _, _, other, _) in EXPECTED {
            for &(map, _, _) in other {
                assert_eq!(
                    layout.source_room(map).is_some(),
                    original.iter().any(|r| r.0 == map)
                );
            }
        }
    }
}
