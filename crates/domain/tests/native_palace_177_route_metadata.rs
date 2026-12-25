use dof100_domain::native_palace_177_route_metadata::{
    PALACE_177_SOURCE_DUNGEON, Palace177SourceRoom, palace_177_source_layout,
};
use std::collections::BTreeSet;

const EXPECTED: [(u32, u8, u8); 11] = [
    (100000384, 0, 1),
    (100000383, 5, 0),
    (100000385, 1, 1),
    (100000386, 2, 1),
    (100000387, 3, 1),
    (100000388, 4, 1),
    (100000389, 5, 1),
    (100000390, 1, 2),
    (100000391, 2, 2),
    (100000392, 3, 2),
    (100000393, 4, 2),
];

#[test]
fn original_11_room_coordinates_and_order_keep_terminal_as_second_row() {
    assert_eq!(PALACE_177_SOURCE_DUNGEON, 100000177);
    let layout = palace_177_source_layout(100000177, 0).unwrap();
    assert_eq!((layout.dungeon, layout.maze), (100000177, 0));
    assert_eq!((layout.start, layout.end), (100000384, 100000383));
    assert_eq!(layout.rooms.len(), 11);
    assert_eq!(layout.rooms[0].map, layout.start);
    assert_eq!(layout.rooms[1].map, layout.end);
    assert_ne!(layout.rooms[10].map, layout.end);
    let mut maps = BTreeSet::new();
    let mut coords = BTreeSet::new();
    for (&actual, (map, x, y)) in layout.rooms.iter().zip(EXPECTED) {
        let original = Palace177SourceRoom {
            map,
            x,
            y,
            layer: false,
        };
        assert_eq!(actual, original);
        assert_eq!(layout.source_room(map), Some(original));
        assert_eq!(layout.source_room_at(x, y), Some(original));
        assert!(maps.insert(map));
        assert!(coords.insert((x, y)));
    }
    assert_eq!(maps.len(), 11);
}

#[test]
fn static_sparse_room_membership_does_not_fill_raw_door_cells() {
    let layout = palace_177_source_layout(100000177, 0).unwrap();
    assert_eq!(
        layout.raw_door_rows,
        ["AAAAAAAAAAII", "BBNNNNNNNNGG", "AADDHHHHGGAA"]
    );
    for row in layout.raw_door_rows {
        assert_eq!(row.len(), 12);
        assert!(
            row.as_bytes()
                .chunks_exact(2)
                .all(|pair| pair[0] == pair[1])
        );
    }
    for y in 0..=4u8 {
        for x in 0..=7u8 {
            let expected = EXPECTED.iter().find(|r| (r.1, r.2) == (x, y));
            assert_eq!(
                layout.source_room_at(x, y).map(|room| room.map),
                expected.map(|r| r.0)
            );
        }
    }
    assert!(layout.source_room_at(0, 0).is_none());
    assert!(layout.source_room_at(0, 2).is_none());
    assert!(layout.source_room_at(5, 2).is_none());
}

#[test]
fn unknown_dungeon_maze_and_room_ids_remain_absent() {
    for dungeon in [0, 100000176, 100000178, 100000212, u32::MAX] {
        assert!(palace_177_source_layout(dungeon, 0).is_none());
    }
    for maze in 1..=u8::MAX {
        assert!(palace_177_source_layout(100000177, maze).is_none());
    }
    let layout = palace_177_source_layout(100000177, 0).unwrap();
    for map in 100000382..=100000394 {
        assert_eq!(
            layout.source_room(map).is_some(),
            EXPECTED.iter().any(|r| r.0 == map)
        );
    }
}
