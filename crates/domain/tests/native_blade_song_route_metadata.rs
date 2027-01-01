use dof100_domain::native_blade_song_route_metadata::{LAYOUTS, LayoutKind, layout};
use std::collections::BTreeSet;

#[test]
fn all_source_descriptors_and_coordinates() {
    let mut hash = 0xcbf29ce484222325u64;
    let mut feed = |value: u64| {
        hash = (hash ^ value).wrapping_mul(0x100000001b3);
    };
    let mut maps = BTreeSet::new();
    let mut dungeon_ids = BTreeSet::new();
    let mut count = 0;
    for row in &LAYOUTS {
        assert!(dungeon_ids.insert(row.dungeon));
        let kind = u64::from(row.kind == LayoutKind::Activity);
        for value in [
            u64::from(row.dungeon),
            u64::from(row.first_map),
            u64::from(row.boss_map),
            u64::from(row.source_stage),
            kind,
            row.rooms.len() as u64,
        ] {
            feed(value);
        }
        for room in row.rooms {
            for value in [u64::from(room.map), u64::from(room.x), u64::from(room.y)] {
                feed(value);
            }
            maps.insert(room.map);
            count += 1;
        }
        assert!(row.rooms.iter().any(|r| r.map == row.first_map));
        assert!(row.rooms.iter().any(|r| r.map == row.boss_map));
    }
    // Ordered integer fingerprint of source metadata including each coordinate.
    assert_eq!(hash, 0x66ea8e4113b012ad);
    assert_eq!(dungeon_ids.len(), 163);
    assert_eq!(maps.len(), 199);
    assert_eq!(count, 1468);
}

#[test]
fn repeated_stage_geometry_does_not_erase_distinct_source_ids() {
    for first in (400001401..=400001550).step_by(10) {
        let first_row = layout(first).unwrap();
        for index in 0..10u32 {
            let row = layout(first + index).unwrap();
            assert_eq!(row.dungeon, first + index);
            assert_eq!(row.kind, LayoutKind::Activity);
            assert_eq!(u32::from(row.source_stage), index + 1);
            assert_eq!(row.rooms, first_row.rooms);
        }
    }
    for id in 100002457..=100002469 {
        let row = layout(id).unwrap();
        assert_eq!(row.kind, LayoutKind::Scenario);
        assert_eq!(row.source_stage, 0);
    }
}

#[test]
fn source_first_and_boss_are_not_room_list_endpoints() {
    let row = layout(400001401).unwrap();
    assert_eq!((row.first_map, row.boss_map), (100002050, 100002055));
    assert_eq!(row.rooms[0].map, 100002056);
    assert_eq!(row.rooms.last().unwrap().map, 100002054);
    for id in [400001400, 400001551, 100002456, 100002470, 0] {
        assert!(layout(id).is_none());
    }
}

#[test]
fn source_blade_stage_levels_cover_only_actual_activity_catalog() {
    use dof100_domain::native_blade_song_route_metadata::{
        LAYOUTS, LayoutKind, source_stage_level_label,
    };
    let source = [
        (20, 17, 27),
        (35, 28, 36),
        (45, 37, 45),
        (55, 46, 53),
        (65, 54, 62),
        (75, 63, 71),
        (85, 72, 81),
        (95, 82, 91),
        (110, 92, 99),
        (120, 100, 100),
    ];
    let mut counted = [0; 10];
    let mut scenarios = 0;
    for row in &LAYOUTS {
        match row.kind {
            LayoutKind::Activity => {
                let index = usize::from(row.source_stage - 1);
                let label = source_stage_level_label(row.dungeon).unwrap();
                assert_eq!(label.stage, row.source_stage);
                assert_eq!(
                    (
                        label.basis_level,
                        label.recommended_min,
                        label.recommended_max
                    ),
                    source[index]
                );
                counted[index] += 1;
            }
            LayoutKind::Scenario => {
                scenarios += 1;
                assert_eq!(source_stage_level_label(row.dungeon), None);
            }
        }
    }
    assert_eq!(counted, [15; 10]);
    assert_eq!(scenarios, 13);
    assert_eq!(source_stage_level_label(0), None);
}

#[test]
fn source_blade_recommendation_boundaries_do_not_imply_player_cap_or_route() {
    use dof100_domain::native_blade_song_route_metadata::recommended_stage_label as label;
    let source = [
        (20, 17, 27),
        (35, 28, 36),
        (45, 37, 45),
        (55, 46, 53),
        (65, 54, 62),
        (75, 63, 71),
        (85, 72, 81),
        (95, 82, 91),
        (110, 92, 99),
        (120, 100, 100),
    ];
    for (index, (basis, lo, hi)) in source.into_iter().enumerate() {
        for level in lo..=hi {
            let row = label(level).unwrap();
            assert_eq!(row.stage, (index + 1) as u8);
            assert_eq!(
                (row.basis_level, row.recommended_min, row.recommended_max),
                (basis, lo, hi)
            );
        }
    }
    for outside in [0, 16, 101, 120, 255] {
        assert_eq!(label(outside), None);
    }
    assert_eq!(label(99).unwrap().basis_level, 110);
    assert_eq!(label(100).unwrap().basis_level, 120);
}
