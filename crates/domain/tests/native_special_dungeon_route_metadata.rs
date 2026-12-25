use dof100_domain::native_special_dungeon_route_metadata::{LAYOUTS, layout};
use std::collections::BTreeSet;

#[test]
fn complete_source_rows_and_order() {
    let mut hash = 0xcbf29ce484222325u64;
    let mut feed = |value: u64| {
        hash = (hash ^ value).wrapping_mul(0x100000001b3);
    };
    let mut maps = BTreeSet::new();
    let mut count = 0;
    for row in &LAYOUTS {
        for value in [
            u64::from(row.dungeon),
            u64::from(row.first_map),
            u64::from(row.boss_map),
            row.rooms.len() as u64,
        ] {
            feed(value);
        }
        let mut coordinates = BTreeSet::new();
        for room in row.rooms {
            for value in [u64::from(room.map), u64::from(room.x), u64::from(room.y)] {
                feed(value);
            }
            assert!(maps.insert(room.map));
            assert!(coordinates.insert((room.x, room.y)));
            count += 1;
        }
        assert!(row.rooms.iter().any(|r| r.map == row.first_map));
        assert!(row.rooms.iter().any(|r| r.map == row.boss_map));
    }
    // Fingerprint over the source's ordered integer fields and coordinates.
    assert_eq!(hash, 0x30ffc84c9f03266a);
    assert_eq!(LAYOUTS.len(), 28);
    assert_eq!(maps.len(), 254);
    assert_eq!(count, 254);
}

#[test]
fn four_large_source_layouts_retain_non_endpoint_markers() {
    for (id, first, boss, low, high, count) in [
        (100000007, 100000162, 100000194, 100000158, 100000204, 47),
        (400000389, 400001039, 400001071, 400001035, 400001081, 47),
        (100000213, 100000667, 100000668, 100000658, 100000672, 17),
        (100002669, 100004047, 100004079, 100004043, 100004089, 47),
    ] {
        let row = layout(id).unwrap();
        assert_eq!((row.first_map, row.boss_map), (first, boss));
        assert_eq!(row.rooms[0].map, low);
        assert_eq!(row.rooms.last().unwrap().map, high);
        assert_eq!(row.rooms.len(), count);
    }
}

#[test]
fn smaller_layouts_and_unknown_ids() {
    for first in [5416, 5422, 5436, 100002670] {
        for (offset, count) in [6, 4, 4, 4, 4, 2].into_iter().enumerate() {
            let row = layout(first + offset as u32).unwrap();
            assert_eq!(row.rooms.len(), count);
        }
    }
    for id in [0, 5415, 5428, 5435, 5442, 100002676, 100000197] {
        assert!(layout(id).is_none());
    }
}
