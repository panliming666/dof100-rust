use dof100_domain::native_end_rift_route_metadata::{
    END_RIFT_SOURCE_DUNGEON, END_RIFT_SOURCE_MAZES, EndRiftSourceRoom, end_rift_source_layout,
};
use std::collections::BTreeSet;

type SourceRoom = (u32, u8, u8);

// Independent complete original maze rows.
const EXPECTED: [[SourceRoom; 11]; 8] = [
    [
        (100003454, 0, 1),
        (100003464, 1, 0),
        (100003456, 2, 0),
        (100003457, 3, 0),
        (100003458, 1, 1),
        (100003459, 2, 1),
        (100003460, 3, 1),
        (100003461, 1, 2),
        (100003462, 2, 2),
        (100003472, 3, 2),
        (100003473, 4, 1),
    ],
    [
        (100003454, 0, 1),
        (100003455, 1, 0),
        (100003456, 2, 0),
        (100003466, 3, 0),
        (100003458, 1, 1),
        (100003459, 2, 1),
        (100003460, 3, 1),
        (100003470, 1, 2),
        (100003462, 2, 2),
        (100003463, 3, 2),
        (100003473, 4, 1),
    ],
    [
        (100003454, 0, 1),
        (100003455, 1, 0),
        (100003465, 2, 0),
        (100003457, 3, 0),
        (100003458, 1, 1),
        (100003459, 2, 1),
        (100003460, 3, 1),
        (100003461, 1, 2),
        (100003471, 2, 2),
        (100003463, 3, 2),
        (100003473, 4, 1),
    ],
    [
        (100003454, 0, 1),
        (100003455, 1, 0),
        (100003456, 2, 0),
        (100003457, 3, 0),
        (100003467, 1, 1),
        (100003459, 2, 1),
        (100003469, 3, 1),
        (100003461, 1, 2),
        (100003462, 2, 2),
        (100003463, 3, 2),
        (100003473, 4, 1),
    ],
    [
        (100003474, 1, 0),
        (100003494, 0, 1),
        (100003476, 1, 1),
        (100003487, 2, 1),
        (100003488, 0, 2),
        (100003489, 1, 2),
        (100003490, 2, 2),
        (100003491, 0, 3),
        (100003492, 1, 3),
        (100003502, 2, 3),
        (100003503, 1, 4),
    ],
    [
        (100003474, 1, 0),
        (100003475, 0, 1),
        (100003476, 1, 1),
        (100003496, 2, 1),
        (100003488, 0, 2),
        (100003489, 1, 2),
        (100003490, 2, 2),
        (100003500, 0, 3),
        (100003492, 1, 3),
        (100003493, 2, 3),
        (100003503, 1, 4),
    ],
    [
        (100003474, 1, 0),
        (100003475, 0, 1),
        (100003476, 1, 1),
        (100003487, 2, 1),
        (100003497, 0, 2),
        (100003489, 1, 2),
        (100003499, 2, 2),
        (100003491, 0, 3),
        (100003492, 1, 3),
        (100003493, 2, 3),
        (100003503, 1, 4),
    ],
    [
        (100003474, 1, 0),
        (100003475, 0, 1),
        (100003495, 1, 1),
        (100003487, 2, 1),
        (100003488, 0, 2),
        (100003489, 1, 2),
        (100003490, 2, 2),
        (100003491, 0, 3),
        (100003501, 1, 3),
        (100003493, 2, 3),
        (100003503, 1, 4),
    ],
];

#[test]
fn exact_eight_original_mazes_88_room_records_38_distinct_maps() {
    assert_eq!(END_RIFT_SOURCE_DUNGEON, 100002512);
    assert_eq!(END_RIFT_SOURCE_MAZES, [0, 1, 2, 3, 4, 5, 6, 7]);
    let mut all = BTreeSet::new();
    for (maze, original) in END_RIFT_SOURCE_MAZES.into_iter().zip(EXPECTED) {
        let actual = end_rift_source_layout(100002512, maze).unwrap();
        assert_eq!((actual.dungeon, actual.maze), (100002512, maze));
        assert_eq!(actual.start, original[0].0);
        assert_eq!(actual.end, original[10].0);
        let mut coords = BTreeSet::new();
        for (&row, (map, x, y)) in actual.rooms.iter().zip(original) {
            let expected = EndRiftSourceRoom {
                map,
                x,
                y,
                layer: false,
            };
            assert_eq!(row, expected);
            assert_eq!(actual.source_room(map), Some(expected));
            assert!(coords.insert((x, y)));
            all.insert(map);
        }
        assert_eq!(coords.len(), 11);
    }
    assert_eq!(all.len(), 38);
}

#[test]
fn original_two_geometry_families_preserve_variant_map_membership() {
    for start_maze in [0, 4] {
        let base = end_rift_source_layout(100002512, start_maze).unwrap();
        for maze in start_maze..start_maze + 4 {
            let variant = end_rift_source_layout(100002512, maze).unwrap();
            assert_eq!((base.start, base.end), (variant.start, variant.end));
            for (a, b) in base.rooms.iter().zip(variant.rooms) {
                assert_eq!((a.x, a.y, a.layer), (b.x, b.y, b.layer));
            }
            for map in 100003454..=100003503 {
                let source_has = EXPECTED[usize::from(maze)].iter().any(|row| row.0 == map);
                assert_eq!(variant.source_room(map).is_some(), source_has);
            }
        }
    }
    let front = end_rift_source_layout(100002512, 0).unwrap();
    let back = end_rift_source_layout(100002512, 4).unwrap();
    assert_eq!((front.start, front.end), (100003454, 100003473));
    assert_eq!((back.start, back.end), (100003474, 100003503));
    assert!(front.source_room(back.start).is_none());
    assert!(back.source_room(front.end).is_none());
}

#[test]
fn unknown_dungeon_and_maze_do_not_inherit_variant_geometry() {
    // The separate Watcher dungeon is intentionally not part of this description.
    for dungeon in [0, 100002510, 100002511, 100002513, u32::MAX] {
        for maze in 0..=u8::MAX {
            assert!(end_rift_source_layout(dungeon, maze).is_none());
        }
    }
    for maze in 8..=u8::MAX {
        assert!(end_rift_source_layout(100002512, maze).is_none());
    }
    let known = end_rift_source_layout(100002512, 0).unwrap();
    for map in [0, 100003442, 100003452, 100003453, 100003504, u32::MAX] {
        assert!(known.source_room(map).is_none());
    }
}
