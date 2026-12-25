use dof100_domain::native_ordinary_hunt_route_metadata::{layout, LAYOUTS};
use std::collections::BTreeSet;

#[test]
fn complete_original_catalogue_counts_and_fingerprint() {
    let mut hash = 0xcbf29ce484222325u64;
    let mut feed = |value: u64| {
        hash = (hash ^ value).wrapping_mul(0x100000001b3);
    };
    let mut maps = BTreeSet::new();
    let mut count = 0;
    for row in &LAYOUTS {
        for value in [
            u64::from(row.dungeon),
            u64::from(row.source_level),
            u64::from(row.maze),
            u64::from(row.first_map),
            u64::from(row.boss_map),
            row.rooms.len() as u64,
        ] {
            feed(value);
        }
        for room in row.rooms {
            for value in [
                u64::from(room.map),
                u64::from(room.x),
                u64::from(room.y),
                u64::from(room.layer),
            ] {
                feed(value);
            }
            maps.insert(room.map);
            count += 1;
        }
        assert_eq!(row.rooms[0].map, row.first_map);
        assert_eq!(row.rooms.last().unwrap().map, row.boss_map);
    }
    // Source ordered integer fingerprint, including every raw coordinate.
    assert_eq!(hash, 0xeed36e998f6ea4ac);
    assert_eq!(LAYOUTS.len(), 24);
    assert_eq!(count, 137);
    assert_eq!(maps.len(), 117);
    assert_eq!(LAYOUTS.iter().filter(|r| r.source_level == 90).count(), 14);
    assert_eq!(LAYOUTS.iter().filter(|r| r.source_level == 85).count(), 10);
}

#[test]
fn shared_maps_do_not_merge_distinct_dungeon_ids() {
    for (a, b) in [(5054, 100000153), (5055, 100000154), (5056, 100000155)] {
        let first = layout(a, 0).unwrap();
        let second = layout(b, 0).unwrap();
        assert_ne!(first.dungeon, second.dungeon);
        assert_eq!(first.rooms, second.rooms);
    }
    let vertical = layout(9597, 0).unwrap();
    assert_eq!(
        vertical
            .rooms
            .iter()
            .map(|r| (r.x, r.y))
            .collect::<Vec<_>>(),
        vec![(0, 4), (0, 3), (0, 2), (0, 1), (0, 0)]
    );
}

#[test]
fn unsupported_dungeons_and_mazes_remain_unknown() {
    for (dungeon, maze) in [(5054, 1), (9597, 255), (9596, 0), (9598, 0), (5063, 0)] {
        assert!(layout(dungeon, maze).is_none());
    }
}
