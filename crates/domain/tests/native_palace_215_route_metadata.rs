use dof100_domain::native_palace_215_route_metadata::{
    PALACE_215_SOURCE_DOOR_ROW, PALACE_215_SOURCE_DUNGEON, PALACE_215_SOURCE_ORDINALS,
    Palace215SourceRoom, palace_215_source_layout,
};
use std::collections::BTreeSet;

type SourceRoom = (u32, u8, u8);

// Independent explicit original coordinates and map order.
const EXPECTED: [[SourceRoom; 9]; 4] = [
    [
        (100000622, 0, 0),
        (100000623, 1, 0),
        (100000624, 2, 0),
        (100000625, 3, 0),
        (100000626, 4, 0),
        (100000627, 5, 0),
        (100000628, 6, 0),
        (100000629, 7, 0),
        (100000651, 8, 0),
    ],
    [
        (100000622, 0, 0),
        (100000630, 1, 0),
        (100000631, 2, 0),
        (100000632, 3, 0),
        (100000633, 4, 0),
        (100000634, 5, 0),
        (100000635, 6, 0),
        (100000636, 7, 0),
        (100000651, 8, 0),
    ],
    [
        (100000622, 0, 0),
        (100000637, 1, 0),
        (100000638, 2, 0),
        (100000639, 3, 0),
        (100000640, 4, 0),
        (100000641, 5, 0),
        (100000642, 6, 0),
        (100000643, 7, 0),
        (100000651, 8, 0),
    ],
    [
        (100000622, 0, 0),
        (100000644, 1, 0),
        (100000645, 2, 0),
        (100000646, 3, 0),
        (100000647, 4, 0),
        (100000648, 5, 0),
        (100000649, 6, 0),
        (100000650, 7, 0),
        (100000651, 8, 0),
    ],
];

#[test]
fn original_four_source_rows_keep_36_coordinates_and_30_distinct_maps() {
    assert_eq!(PALACE_215_SOURCE_DUNGEON, 100000215);
    assert_eq!(PALACE_215_SOURCE_ORDINALS, [0, 1, 2, 3]);
    assert_eq!(PALACE_215_SOURCE_DOOR_ROW, "BBFFFFFFFFFFFFFFEE");
    let mut all = BTreeSet::new();
    let mut total = 0;
    for (ordinal, rows) in PALACE_215_SOURCE_ORDINALS.into_iter().zip(EXPECTED) {
        let layout = palace_215_source_layout(100000215, 0, ordinal).unwrap();
        assert_eq!(
            (layout.dungeon, layout.maze, layout.source_ordinal),
            (100000215, 0, ordinal)
        );
        assert_eq!((layout.start, layout.end), (100000622, 100000651));
        assert_eq!(layout.raw_door_row(), "BBFFFFFFFFFFFFFFEE");
        assert_eq!(layout.raw_door_row().len(), 18);
        let mut coords = BTreeSet::new();
        for (&actual, (map, x, y)) in layout.rooms.iter().zip(rows) {
            let original = Palace215SourceRoom {
                map,
                x,
                y,
                layer: false,
            };
            assert_eq!(actual, original);
            assert_eq!(layout.source_room(map), Some(original));
            all.insert(map);
            assert!(coords.insert((x, y)));
            total += 1;
        }
    }
    assert_eq!(total, 36);
    assert_eq!(all.len(), 30);
}

#[test]
fn same_maze_and_endpoints_do_not_alias_other_source_row_membership() {
    for ordinal in PALACE_215_SOURCE_ORDINALS {
        let layout = palace_215_source_layout(100000215, 0, ordinal).unwrap();
        let expected = EXPECTED[usize::from(ordinal)];
        for map in 100000621..=100000652 {
            assert_eq!(
                layout.source_room(map).is_some(),
                expected.iter().any(|r| r.0 == map)
            );
        }
        assert!(layout.source_room(100000622).is_some());
        assert!(layout.source_room(100000651).is_some());
        for other in PALACE_215_SOURCE_ORDINALS {
            if ordinal != other {
                let other = palace_215_source_layout(100000215, 0, other).unwrap();
                for room in &other.rooms[1..8] {
                    assert!(layout.source_room(room.map).is_none());
                }
            }
        }
    }
}

#[test]
fn unknown_dungeon_maze_and_source_ordinal_are_not_guessed() {
    for dungeon in [0, 100000176, 100000214, 100000216, u32::MAX] {
        assert!(palace_215_source_layout(dungeon, 0, 0).is_none());
    }
    for maze in 1..=u8::MAX {
        for ordinal in PALACE_215_SOURCE_ORDINALS {
            assert!(palace_215_source_layout(100000215, maze, ordinal).is_none());
        }
    }
    for ordinal in 4..=u8::MAX {
        assert!(palace_215_source_layout(100000215, 0, ordinal).is_none());
    }
}
