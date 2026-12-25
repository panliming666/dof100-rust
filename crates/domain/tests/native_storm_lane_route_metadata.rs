use dof100_domain::native_storm_lane_route_metadata::{
    STORM_LANE_SOURCE_CLEAR_QUEST, STORM_LANE_SOURCE_ROUTE_COUNT, STORM_LANE_SOURCE_WORLD_MAP,
    storm_lane_source_layout, storm_lane_source_layouts,
};
use std::collections::BTreeSet;

fn fnv64(hash: &mut u64, data: &[u8]) {
    for byte in data {
        *hash = (*hash ^ u64::from(*byte)).wrapping_mul(0x100000001b3);
    }
}

#[test]
fn all_144_original_routes_match_source_fingerprint() {
    assert_eq!(STORM_LANE_SOURCE_WORLD_MAP, 182);
    assert_eq!(STORM_LANE_SOURCE_CLEAR_QUEST, 12172);
    assert_eq!(STORM_LANE_SOURCE_ROUTE_COUNT, 144);
    let routes = storm_lane_source_layouts();
    assert_eq!(routes.len(), 144);
    let mut fingerprint = 0xcbf29ce484222325;
    let mut maps = BTreeSet::new();
    let mut boss_not_last = 0;
    for (route, expected_id) in routes
        .iter()
        .zip(std::iter::once(100000003).chain(100000008..=100000150))
    {
        assert_eq!(route.dungeon, expected_id);
        assert_eq!(storm_lane_source_layout(expected_id), Some(route));
        assert_eq!(route.rooms[0].map, route.start);
        assert!(route.source_room(route.boss).is_some());
        if route.rooms[5].map != route.boss {
            boss_not_last += 1;
        }
        let mut room_ids = BTreeSet::new();
        let mut cells = BTreeSet::new();
        for field in [route.dungeon, route.start, route.boss] {
            fnv64(&mut fingerprint, &field.to_le_bytes());
        }
        for room in route.rooms {
            assert!(room_ids.insert(room.map));
            assert!(cells.insert((room.x, room.y)));
            assert!(!room.layer);
            maps.insert(room.map);
            assert_eq!(route.source_room(room.map), Some(room));
            fnv64(&mut fingerprint, &room.map.to_le_bytes());
            fnv64(&mut fingerprint, &[room.x, room.y, u8::from(room.layer)]);
        }
    }
    assert_eq!(maps.len(), 75);
    assert_eq!(boss_not_last, 12);
    // Independently extracted from the pinned C# catalogue, ordered little-endian
    // dungeon/start/boss u32 and six (map u32, x/y/layer u8) cells per layout.
    assert_eq!(fingerprint, 0xa4ed02887ff1d671);
}

#[test]
fn shared_map_coordinates_are_route_specific_and_boss_is_not_always_last() {
    let first = storm_lane_source_layout(100000003).unwrap();
    let second = storm_lane_source_layout(100000018).unwrap();
    let a = first.source_room(100000097).unwrap();
    let b = second.source_room(100000097).unwrap();
    assert_eq!((a.x, a.y), (3, 1));
    assert_eq!((b.x, b.y), (1, 0));
    assert!(first.source_room(100000095).is_none());
    let last = storm_lane_source_layout(100000150).unwrap();
    assert_eq!((last.start, last.boss), (100000145, 100000218));
    assert_eq!(last.rooms[5].map, 100000220);
    let boss = last.source_room(last.boss).unwrap();
    assert_eq!((boss.x, boss.y), (2, 0));
}

#[test]
fn unknown_dungeon_keys_do_not_fall_back_to_nearby_routes() {
    for invalid in [
        0,
        100000002,
        100000004,
        100000005,
        100000006,
        100000007,
        100000151,
        u32::MAX,
    ] {
        assert!(storm_lane_source_layout(invalid).is_none());
    }
}
