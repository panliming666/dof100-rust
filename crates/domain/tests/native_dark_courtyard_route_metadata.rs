use dof100_domain::native_dark_courtyard_route_metadata::{
    DARK_COURTYARD_SOURCE_DUNGEONS, DARK_COURTYARD_SOURCE_VARIANTS, DarkCourtyardSourceTile,
    dark_courtyard_source_layout,
};
use std::collections::BTreeSet;

const EXPECTED: [[u32; 4]; 3] = [
    [400001632, 400001633, 400001634, 400001648],
    [400001632, 400001634, 400001635, 400001648],
    [400001632, 400001635, 400001633, 400001648],
];

#[test]
fn exact_five_original_dungeons_and_three_variants_preserve_all_source_geometry() {
    assert_eq!(
        DARK_COURTYARD_SOURCE_DUNGEONS,
        [400000897, 400000898, 400000899, 400000900, 400000901]
    );
    assert_eq!(DARK_COURTYARD_SOURCE_VARIANTS, [0, 1, 2]);
    let mut layout_count = 0;
    let mut all_maps = BTreeSet::new();
    for dungeon in [400000897, 400000898, 400000899, 400000900, 400000901] {
        for (variant, maps) in (0u8..3).zip(EXPECTED) {
            let layout = dark_courtyard_source_layout(dungeon, variant).unwrap();
            assert_eq!((layout.dungeon, layout.variant), (dungeon, variant));
            assert_eq!(layout.source_difficulty, 4);
            assert_eq!((layout.start, layout.end), (400001632, 400001648));
            for ((x, map), doors) in (0u8..4).zip(maps).zip([1, 5, 5, 4]) {
                let source = DarkCourtyardSourceTile {
                    map,
                    x,
                    y: 0,
                    raw_door_mask: doors,
                    source_terminal_marker: x == 3,
                };
                assert_eq!(layout.rooms[usize::from(x)], source);
                assert_eq!(layout.source_tile(map), Some(source));
                all_maps.insert(map);
            }
            layout_count += 1;
        }
    }
    assert_eq!(layout_count, 15);
    assert_eq!(all_maps.len(), 5);
}

#[test]
fn original_variant_order_and_coordinate_changes_are_not_inferred() {
    for dungeon in DARK_COURTYARD_SOURCE_DUNGEONS {
        for (variant, expected) in (0u8..3).zip(EXPECTED) {
            let layout = dark_courtyard_source_layout(dungeon, variant).unwrap();
            for map in 400001632..=400001649 {
                assert_eq!(layout.source_tile(map).is_some(), expected.contains(&map));
                if let Some(tile) = layout.source_tile(map) {
                    assert_eq!(expected[usize::from(tile.x)], map);
                }
            }
        }
    }
}

#[test]
fn adjacent_courtyard_groups_and_unknown_variants_are_not_extrapolated() {
    for dungeon in [0, 9650, 400000896, 400000902, 400000916, u32::MAX] {
        for variant in 0..=u8::MAX {
            assert!(dark_courtyard_source_layout(dungeon, variant).is_none());
        }
    }
    for dungeon in DARK_COURTYARD_SOURCE_DUNGEONS {
        for variant in 3..=u8::MAX {
            assert!(dark_courtyard_source_layout(dungeon, variant).is_none());
        }
    }
}
