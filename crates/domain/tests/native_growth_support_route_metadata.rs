use dof100_domain::native_growth_support_route_metadata::{
    GROWTH_SUPPORT_SOURCE_DUNGEONS, GROWTH_SUPPORT_SOURCE_KEYS,
    GrowthSupportRoomSourceRole::{Middle, Start, Terminal},
    GrowthSupportSourceRoom, growth_support_source_layout,
};
use std::collections::BTreeSet;

type SourceRoom = (u32, u8, u8);
type SourceRow = ((u32, u8), [SourceRoom; 3]);

const EXPECTED: [SourceRow; 5] = [
    (
        (400002101, 0),
        [(400006463, 0, 0), (400006462, 1, 0), (400006461, 2, 0)],
    ),
    (
        (400002102, 0),
        [(400006460, 0, 0), (400006459, 1, 0), (400006458, 2, 0)],
    ),
    (
        (400002102, 1),
        [(400006457, 0, 0), (400006456, 1, 0), (400006455, 2, 0)],
    ),
    (
        (400002103, 0),
        [(400006454, 0, 0), (400006453, 0, 1), (400006452, 0, 2)],
    ),
    (
        (400002104, 0),
        [(400006451, 2, 0), (400006450, 1, 0), (400006449, 0, 0)],
    ),
];

#[test]
fn original_four_growth_support_dungeons_five_layouts_fifteen_rooms() {
    assert_eq!(
        GROWTH_SUPPORT_SOURCE_DUNGEONS,
        [400002101, 400002102, 400002103, 400002104]
    );
    assert_eq!(GROWTH_SUPPORT_SOURCE_KEYS, EXPECTED.map(|(key, _)| key));
    let mut all_maps = BTreeSet::new();
    for ((dungeon, maze), original) in EXPECTED {
        let layout = growth_support_source_layout(dungeon, maze).unwrap();
        assert_eq!((layout.dungeon, layout.maze), (dungeon, maze));
        for ((actual, (map, x, y)), source_role) in layout
            .rooms
            .into_iter()
            .zip(original)
            .zip([Start, Middle, Terminal])
        {
            let expected = GrowthSupportSourceRoom {
                map,
                x,
                y,
                source_role,
            };
            assert_eq!(actual, expected);
            assert_eq!(layout.source_room(map), Some(expected));
            assert!(all_maps.insert(map));
        }
    }
    assert_eq!(all_maps.len(), 15);
    assert_eq!(
        all_maps.into_iter().collect::<Vec<_>>(),
        (400006449..=400006463).collect::<Vec<_>>()
    );
}

#[test]
fn horizontal_vertical_and_reverse_layouts_are_not_normalized() {
    let horizontal = growth_support_source_layout(400002102, 0).unwrap();
    let alternate = growth_support_source_layout(400002102, 1).unwrap();
    let vertical = growth_support_source_layout(400002103, 0).unwrap();
    let reverse = growth_support_source_layout(400002104, 0).unwrap();
    assert_eq!(
        horizontal.rooms.map(|r| (r.x, r.y)),
        [(0, 0), (1, 0), (2, 0)]
    );
    assert_eq!(
        alternate.rooms.map(|r| (r.x, r.y)),
        [(0, 0), (1, 0), (2, 0)]
    );
    assert_eq!(vertical.rooms.map(|r| (r.x, r.y)), [(0, 0), (0, 1), (0, 2)]);
    assert_eq!(reverse.rooms.map(|r| (r.x, r.y)), [(2, 0), (1, 0), (0, 0)]);
    for room in alternate.rooms {
        assert!(horizontal.source_room(room.map).is_none());
    }
    for ((dungeon, maze), row) in EXPECTED {
        let layout = growth_support_source_layout(dungeon, maze).unwrap();
        for map in 400006448..=400006464 {
            assert_eq!(
                layout.source_room(map).is_some(),
                row.iter().any(|r| r.0 == map)
            );
        }
    }
}

#[test]
fn unknown_dungeons_and_maze_variants_are_not_inferred() {
    for dungeon in [0, 400002100, 400002105, 400002112, u32::MAX] {
        for maze in 0..=u8::MAX {
            assert!(growth_support_source_layout(dungeon, maze).is_none());
        }
    }
    for dungeon in GROWTH_SUPPORT_SOURCE_DUNGEONS {
        for maze in 0..=u8::MAX {
            assert_eq!(
                growth_support_source_layout(dungeon, maze).is_some(),
                GROWTH_SUPPORT_SOURCE_KEYS.contains(&(dungeon, maze))
            );
        }
    }
}
