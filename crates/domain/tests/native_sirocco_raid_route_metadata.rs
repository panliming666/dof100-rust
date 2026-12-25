use dof100_domain::native_sirocco_raid_route_metadata::{LAYOUTS, layout};
use std::collections::BTreeSet;

#[test]
fn complete_source_table_and_room_order() {
    let mut hash = 0xcbf29ce484222325u64;
    let mut feed = |value: u64| {
        hash = (hash ^ value).wrapping_mul(0x100000001b3);
    };
    let mut maps = BTreeSet::new();
    let mut dungeon_ids = BTreeSet::new();
    let mut count = 0;
    for row in &LAYOUTS {
        assert!(dungeon_ids.insert(row.dungeon));
        for value in [
            u64::from(row.dungeon),
            u64::from(row.first_map),
            u64::from(row.boss_map),
            row.rooms.len() as u64,
        ] {
            feed(value);
        }
        let mut local_maps = BTreeSet::new();
        let mut local_coordinates = BTreeSet::new();
        for room in row.rooms {
            for value in [u64::from(room.map), u64::from(room.x), u64::from(room.y)] {
                feed(value);
            }
            assert!(local_maps.insert(room.map));
            assert!(local_coordinates.insert((room.x, room.y)));
            maps.insert(room.map);
            count += 1;
        }
        assert!(row.rooms.iter().any(|r| r.map == row.first_map));
        assert!(row.rooms.iter().any(|r| r.map == row.boss_map));
    }
    // Fingerprint over the source's ordered integer fields and coordinates.
    assert_eq!(hash, 0xf00a0b1b6562dc66);
    assert_eq!(LAYOUTS.len(), 123);
    assert_eq!(dungeon_ids.len(), 123);
    assert_eq!(maps.len(), 327);
    assert_eq!(count, 565);
}

#[test]
fn source_marker_need_not_be_last_room_or_unique_across_dungeons() {
    let a = layout(100000231).unwrap();
    let b = layout(100000232).unwrap();
    assert_eq!(a.first_map, b.first_map);
    assert_ne!(a.boss_map, b.boss_map);
    assert_eq!(a.rooms[0], b.rooms[0]);
    let c = layout(100000272).unwrap();
    assert_eq!((c.first_map, c.boss_map), (100000776, 100000777));
    assert_eq!(c.rooms.last().unwrap().map, 100000856);
    assert_eq!(
        layout(100000414).unwrap().rooms,
        layout(100000474).unwrap().rooms
    );
}

#[test]
fn unlisted_dungeons_remain_unknown() {
    for id in [
        0, 100000230, 100000247, 100000260, 100000275, 100000531, 100000551,
    ] {
        assert!(layout(id).is_none());
    }
}
