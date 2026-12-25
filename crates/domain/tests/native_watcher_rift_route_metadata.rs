use dof100_domain::native_watcher_rift_route_metadata::{
    WATCHER_RIFT_SOURCE_DUNGEON, WATCHER_RIFT_SOURCE_MAZES, WatcherRiftSourceRoom,
    watcher_rift_source_layout,
};
use std::collections::BTreeSet;

type SourceRoom = (u32, u8, u8);
type SourceRow = (u8, u32, u32, &'static [SourceRoom]);

const EXPECTED: [SourceRow; 4] = [
    (
        0,
        100003442,
        100003443,
        &[(100003442, 0, 0), (100003443, 1, 0)],
    ),
    (
        1,
        100003442,
        100003444,
        &[(100003442, 0, 0), (100003444, 1, 0)],
    ),
    (
        2,
        100003442,
        100003445,
        &[(100003442, 0, 0), (100003445, 1, 0)],
    ),
    (
        3,
        100003449,
        100003452,
        &[
            (100003449, 0, 0),
            (100003450, 0, 1),
            (100003451, 0, 2),
            (100003452, 0, 3),
        ],
    ),
];

#[test]
fn original_four_rift_layouts_have_ten_room_records_and_eight_map_ids() {
    assert_eq!(WATCHER_RIFT_SOURCE_DUNGEON, 100002511);
    assert_eq!(WATCHER_RIFT_SOURCE_MAZES, [0, 1, 2, 3]);
    let mut all = BTreeSet::new();
    let mut total = 0;
    for (maze, start, end, original) in EXPECTED {
        let layout = watcher_rift_source_layout(100002511, maze).unwrap();
        assert_eq!((layout.dungeon, layout.maze), (100002511, maze));
        assert_eq!((layout.start, layout.end), (start, end));
        assert_eq!(layout.rooms.len(), original.len());
        let mut coordinates = BTreeSet::new();
        for (&room, &(map, x, y)) in layout.rooms.iter().zip(original) {
            let expected = WatcherRiftSourceRoom {
                map,
                x,
                y,
                layer: false,
            };
            assert_eq!(room, expected);
            assert_eq!(layout.source_room(map), Some(expected));
            all.insert(map);
            assert!(coordinates.insert((x, y)));
            total += 1;
        }
    }
    assert_eq!(total, 10);
    assert_eq!(all.len(), 8);
}

#[test]
fn short_variants_keep_their_distinct_terminal_and_vertical_variant_geometry() {
    for (maze, _, end, rows) in EXPECTED {
        let layout = watcher_rift_source_layout(100002511, maze).unwrap();
        for map in 100003441..=100003454 {
            assert_eq!(
                layout.source_room(map).is_some(),
                rows.iter().any(|r| r.0 == map)
            );
        }
        if maze < 3 {
            assert_eq!(layout.source_room(end).map(|r| (r.x, r.y)), Some((1, 0)));
            assert!(layout.source_room(100003449).is_none());
        } else {
            assert_eq!(layout.source_room(end).map(|r| (r.x, r.y)), Some((0, 3)));
            assert!(layout.source_room(100003442).is_none());
        }
    }
}

#[test]
fn exact_dungeon_and_maze_only_no_sibling_layout_inference() {
    for dungeon in [0, 100002510, 100002512, 100002513, u32::MAX] {
        for maze in 0..=u8::MAX {
            assert!(watcher_rift_source_layout(dungeon, maze).is_none());
        }
    }
    for maze in 4..=u8::MAX {
        assert!(watcher_rift_source_layout(100002511, maze).is_none());
    }
}
