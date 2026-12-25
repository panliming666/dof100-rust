use dof100_domain::native_palace_176_route_metadata::{
    PALACE_176_SOURCE_DOOR_ROW, PALACE_176_SOURCE_DUNGEON, PALACE_176_SOURCE_ORDINALS,
    Palace176SourceRoom, palace_176_source_layout,
};
use std::collections::BTreeSet;

const EXPECTED: [[u32; 7]; 4] = [
    [
        100000356, 100000357, 100000359, 100000361, 100000362, 100000363, 100000364,
    ],
    [
        100000356, 100000459, 100000461, 100000463, 100000464, 100000465, 100000364,
    ],
    [
        100000356, 100000466, 100000468, 100000470, 100000471, 100000472, 100000364,
    ],
    [
        100000356, 100000473, 100000475, 100000477, 100000478, 100000479, 100000364,
    ],
];

#[test]
fn original_four_rows_share_maze_zero_and_endpoints_but_keep_all_28_room_records() {
    assert_eq!(PALACE_176_SOURCE_DUNGEON, 100000176);
    assert_eq!(PALACE_176_SOURCE_ORDINALS, [0, 1, 2, 3]);
    assert_eq!(PALACE_176_SOURCE_DOOR_ROW, "BBFFFFFFFFFFEE");
    let mut all = BTreeSet::new();
    let mut total = 0;
    for (ordinal, expected) in PALACE_176_SOURCE_ORDINALS.into_iter().zip(EXPECTED) {
        let layout = palace_176_source_layout(100000176, 0, ordinal).unwrap();
        assert_eq!(
            (layout.dungeon, layout.maze, layout.source_ordinal),
            (100000176, 0, ordinal)
        );
        assert_eq!((layout.start, layout.end), (100000356, 100000364));
        assert_eq!(layout.raw_door_row(), "BBFFFFFFFFFFEE");
        assert_eq!(layout.raw_door_row().len(), 14);
        for (x, map) in (0u8..7).zip(expected) {
            let original = Palace176SourceRoom {
                map,
                x,
                y: 0,
                layer: false,
            };
            assert_eq!(layout.rooms[usize::from(x)], original);
            assert_eq!(layout.source_room(map), Some(original));
            all.insert(map);
            total += 1;
        }
    }
    assert_eq!(total, 28);
    assert_eq!(all.len(), 22);
}

#[test]
fn source_ordinal_distinguishes_exact_alternative_membership_not_client_maze() {
    for ordinal in PALACE_176_SOURCE_ORDINALS {
        let layout = palace_176_source_layout(100000176, 0, ordinal).unwrap();
        for map in 100000355..=100000480 {
            assert_eq!(
                layout.source_room(map).is_some(),
                EXPECTED[usize::from(ordinal)].contains(&map)
            );
        }
        for other in PALACE_176_SOURCE_ORDINALS {
            if ordinal != other {
                let alternative = palace_176_source_layout(100000176, 0, other).unwrap();
                for room in &alternative.rooms[1..6] {
                    assert!(layout.source_room(room.map).is_none());
                }
            }
        }
    }
}

#[test]
fn unknown_source_choices_do_not_invent_layouts() {
    for maze in 1..=u8::MAX {
        for ordinal in PALACE_176_SOURCE_ORDINALS {
            assert!(palace_176_source_layout(100000176, maze, ordinal).is_none());
        }
    }
    for ordinal in 4..=u8::MAX {
        assert!(palace_176_source_layout(100000176, 0, ordinal).is_none());
    }
    for dungeon in [0, 100000175, 100000177, 100000214, u32::MAX] {
        assert!(palace_176_source_layout(dungeon, 0, 0).is_none());
    }
}
