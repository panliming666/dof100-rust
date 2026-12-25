use dof100_domain::native_ozma_raid_route_metadata::{LAYOUTS, layout};
use std::collections::BTreeSet;

#[test]
fn source_catalogue_count_and_ordered_fingerprint() {
    let mut hash = 0xcbf29ce484222325u64;
    let mut feed = |value: u64| {
        hash = (hash ^ value).wrapping_mul(0x100000001b3);
    };
    let mut dungeons = BTreeSet::new();
    let mut all_maps = BTreeSet::new();
    let mut count = 0;
    for row in &LAYOUTS {
        assert!(dungeons.insert(row.dungeon));
        for value in [
            u64::from(row.dungeon),
            u64::from(row.first_map),
            u64::from(row.boss_map),
            row.rooms.len() as u64,
        ] {
            feed(value);
        }
        let mut local_maps = BTreeSet::new();
        for room in row.rooms {
            for value in [u64::from(room.map), u64::from(room.x), u64::from(room.y)] {
                feed(value);
            }
            assert!(local_maps.insert(room.map));
            all_maps.insert(room.map);
            count += 1;
        }
        assert!(local_maps.contains(&row.first_map));
        assert!(local_maps.contains(&row.boss_map));
    }
    // Source ordered integer fingerprint includes all map coordinates.
    assert_eq!(hash, 0x9c82a1a312b3894f);
    assert_eq!(dungeons.len(), 31);
    assert_eq!(all_maps.len(), 119);
    assert_eq!(count, 236);
}

#[test]
fn preserve_source_markers_and_repeated_coordinates() {
    let row = layout(100000592).unwrap();
    assert_eq!((row.first_map, row.boss_map), (100002957, 100002964));
    assert_eq!(row.rooms[0].map, 100002958);
    assert_eq!(row.rooms.last().unwrap().map, 100002968);

    let mut duplicate_coordinate_layouts = Vec::new();
    for row in &LAYOUTS {
        let coords = row
            .rooms
            .iter()
            .map(|r| (r.x, r.y))
            .collect::<BTreeSet<_>>();
        if coords.len() != row.rooms.len() {
            duplicate_coordinate_layouts.push(row.dungeon);
        }
    }
    assert_eq!(duplicate_coordinate_layouts, vec![400001553, 400001558]);
    for id in duplicate_coordinate_layouts {
        let row = layout(id).unwrap();
        let at = row
            .rooms
            .iter()
            .filter(|r| (r.x, r.y) == (2, 0))
            .map(|r| r.map)
            .collect::<Vec<_>>();
        assert_eq!(at, vec![400004357, 400004360]);
    }
}

#[test]
fn duplicate_geometry_keeps_distinct_dungeons_and_unknown_is_absent() {
    for id in 400001551..=400001555 {
        let a = layout(id).unwrap();
        let b = layout(id + 5).unwrap();
        assert_ne!(a.dungeon, b.dungeon);
        assert_eq!(a.rooms, b.rooms);
    }
    for id in [0, 100000591, 100000613, 400001550, 400001561] {
        assert!(layout(id).is_none());
    }
}
