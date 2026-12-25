use dof100_domain::native_lost_land_route_metadata::{
    LOST_LAND_SOURCE_CELLS, LOST_LAND_SOURCE_DOCTOR, LOST_LAND_SOURCE_DUNGEON,
    LOST_LAND_SOURCE_START, LOST_LAND_SOURCE_TOWERS, LOST_LAND_SOURCE_WARPS,
    LostLandSourceCoordinate, lost_land_source_door_symbol, lost_land_source_layout,
};
use std::collections::BTreeSet;

// Independent original (map,x,y) rows; no placements/monsters retained.
const CELLS: [(u32, u8, u8); 88] = [
    (11230, 0, 0),
    (11229, 1, 0),
    (11224, 2, 0),
    (11223, 3, 0),
    (11222, 4, 0),
    (11247, 7, 0),
    (11248, 7, 0),
    (11249, 7, 0),
    (11231, 0, 1),
    (11232, 1, 1),
    (11225, 2, 1),
    (11228, 3, 1),
    (11221, 4, 1),
    (38000, 6, 1),
    (38001, 7, 1),
    (38004, 8, 1),
    (38003, 9, 1),
    (11250, 0, 2),
    (38062, 1, 2),
    (11226, 2, 2),
    (11227, 3, 2),
    (11220, 4, 2),
    (38005, 5, 2),
    (38006, 6, 2),
    (38015, 7, 2),
    (38008, 8, 2),
    (38009, 9, 2),
    (38050, 1, 3),
    (38051, 2, 3),
    (38052, 3, 3),
    (38053, 4, 3),
    (38010, 6, 3),
    (38011, 7, 3),
    (38012, 8, 3),
    (38054, 1, 4),
    (38055, 2, 4),
    (38056, 3, 4),
    (38057, 4, 4),
    (38013, 5, 4),
    (38014, 6, 4),
    (38007, 7, 4),
    (38016, 8, 4),
    (38017, 9, 4),
    (38058, 1, 5),
    (38059, 2, 5),
    (38060, 3, 5),
    (38061, 4, 5),
    (38018, 5, 5),
    (38019, 6, 5),
    (38020, 7, 5),
    (38021, 8, 5),
    (11252, 0, 6),
    (11205, 1, 6),
    (38030, 2, 6),
    (38031, 3, 6),
    (38032, 4, 6),
    (38033, 5, 6),
    (38034, 6, 6),
    (11251, 8, 6),
    (11200, 9, 6),
    (11207, 0, 7),
    (11206, 1, 7),
    (38035, 2, 7),
    (38036, 3, 7),
    (38037, 4, 7),
    (11204, 5, 7),
    (38039, 6, 7),
    (11203, 7, 7),
    (11202, 8, 7),
    (11212, 0, 8),
    (11213, 1, 8),
    (38040, 2, 8),
    (38041, 3, 8),
    (38042, 4, 8),
    (38043, 5, 8),
    (38044, 6, 8),
    (11219, 7, 8),
    (11218, 8, 8),
    (11217, 9, 8),
    (11209, 0, 9),
    (11211, 1, 9),
    (38045, 2, 9),
    (38046, 3, 9),
    (38048, 5, 9),
    (38047, 6, 9),
    (11214, 7, 9),
    (11215, 8, 9),
    (11216, 9, 9),
];
const DOORS: [&str; 10] = [
    "JFNNMAAIAI",
    "DELPOAJFNE",
    "IBDHOBHFOA",
    "ABJNOABMKA",
    "ABLPOBNHHE",
    "ABDHHNGBEA",
    "IIBNFHMAJE",
    "BEBPFFPFGA",
    "JMBHFFGBFM",
    "CCBEABEBFG",
];
const WARPS: [(u8, u8, u8, u8); 45] = [
    (3, 9, 2, 6),
    (5, 9, 2, 8),
    (8, 6, 1, 6),
    (8, 1, 9, 2),
    (9, 2, 9, 1),
    (0, 6, 8, 6),
    (1, 9, 9, 6),
    (8, 5, 9, 1),
    (2, 3, 1, 3),
    (2, 4, 1, 4),
    (2, 5, 1, 5),
    (3, 4, 1, 2),
    (1, 3, 2, 3),
    (1, 4, 2, 4),
    (1, 5, 2, 5),
    (1, 2, 3, 4),
    (8, 7, 0, 9),
    (0, 2, 1, 2),
    (1, 7, 8, 6),
    (1, 6, 8, 6),
    (0, 9, 8, 7),
    (2, 6, 3, 9),
    (2, 8, 5, 9),
    (9, 6, 9, 6),
    (7, 0, 7, 8),
    (7, 0, 2, 9),
    (7, 0, 6, 1),
    (7, 0, 1, 2),
    (7, 0, 1, 1),
    (7, 0, 6, 9),
    (7, 8, 7, 0),
    (2, 9, 7, 0),
    (6, 1, 7, 0),
    (1, 2, 7, 0),
    (1, 1, 7, 0),
    (6, 9, 7, 0),
    (9, 2, 8, 1),
    (9, 1, 9, 2),
    (8, 6, 0, 6),
    (9, 6, 1, 9),
    (1, 2, 0, 2),
    (8, 6, 1, 7),
    (9, 6, 7, 9),
    (7, 9, 9, 6),
    (6, 2, 7, 5),
];

#[test]
fn exact_original_88_maps_and_86_coordinate_cells() {
    assert_eq!(LOST_LAND_SOURCE_DUNGEON, 4000);
    assert_eq!(LOST_LAND_SOURCE_START, 11200);
    assert_eq!(LOST_LAND_SOURCE_DOCTOR, 11250);
    assert_eq!(LOST_LAND_SOURCE_TOWERS, [11247, 11248, 11249]);
    let observed =
        LOST_LAND_SOURCE_CELLS.map(|cell| (cell.map, cell.coordinate.x, cell.coordinate.y));
    assert_eq!(observed, CELLS);
    assert_eq!(
        observed
            .iter()
            .map(|row| row.0)
            .collect::<BTreeSet<_>>()
            .len(),
        88
    );
    assert_eq!(
        observed
            .iter()
            .map(|row| (row.1, row.2))
            .collect::<BTreeSet<_>>()
            .len(),
        86
    );
    assert_eq!(
        observed
            .iter()
            .filter(|row| (row.1, row.2) == (7, 0))
            .map(|row| row.0)
            .collect::<Vec<_>>(),
        [11247, 11248, 11249]
    );
    assert!(observed.contains(&(11200, 9, 6)));
    assert!(observed.contains(&(11250, 0, 2)));
}

#[test]
fn exactly_one_tower_variant_preserves_original_stable_layout_order() {
    for tower in LOST_LAND_SOURCE_TOWERS {
        let layout = lost_land_source_layout(4000, 0, tower).unwrap();
        assert_eq!(layout.tower(), tower);
        let observed: Vec<_> = layout
            .cells()
            .map(|c| (c.map, c.coordinate.x, c.coordinate.y))
            .collect();
        let mut expected = vec![(11200, 9, 6)];
        expected.extend(CELLS.into_iter().filter(|&(map, _, _)| {
            map != 11200 && (!(11247..=11249).contains(&map) || map == tower)
        }));
        assert_eq!(observed, expected);
        assert_eq!(observed.len(), 86);
        assert_eq!(
            observed
                .iter()
                .map(|r| (r.1, r.2))
                .collect::<BTreeSet<_>>()
                .len(),
            86
        );
        for &(map, x, y) in &observed {
            let cell = layout.source_cell(map).unwrap();
            assert_eq!(
                layout.source_cell_at(LostLandSourceCoordinate { x, y }),
                Some(cell)
            );
        }
        assert_eq!(
            layout
                .source_cell_at(LostLandSourceCoordinate { x: 7, y: 0 })
                .unwrap()
                .map,
            tower
        );
        for other in LOST_LAND_SOURCE_TOWERS {
            assert_eq!(layout.source_cell(other).is_some(), other == tower);
        }
    }
}

#[test]
fn original_raw_door_grid_and_directed_warp_declarations_are_data_only() {
    for y in 0..=11 {
        for x in 0..=11 {
            assert_eq!(
                lost_land_source_door_symbol(x, y),
                DOORS
                    .get(usize::from(y))
                    .and_then(|row| row.as_bytes().get(usize::from(x)))
                    .copied()
            );
        }
    }
    let actual: BTreeSet<_> = LOST_LAND_SOURCE_WARPS
        .iter()
        .map(|warp| (warp.from.x, warp.from.y, warp.to.x, warp.to.y))
        .collect();
    assert_eq!(actual, WARPS.into_iter().collect::<BTreeSet<_>>());
    assert_eq!(actual.len(), 45);
    // Preserve the self-reference as source data, not an allowed transition.
    assert!(actual.contains(&(9, 6, 9, 6)));
    // Every declared endpoint appears in the original table.
    for (x, y, to_x, to_y) in actual {
        assert!(CELLS.iter().any(|row| (row.1, row.2) == (x, y)));
        assert!(CELLS.iter().any(|row| (row.1, row.2) == (to_x, to_y)));
    }
}

#[test]
fn unknown_dungeons_variants_and_room_coordinates_remain_unknown() {
    for dungeon in [0, 3999, 4001, u32::MAX] {
        assert!(lost_land_source_layout(dungeon, 0, 11247).is_none());
    }
    for maze in 1..=u8::MAX {
        assert!(lost_land_source_layout(4000, maze, 11247).is_none());
    }
    for tower in [0, 11246, 11250, u32::MAX] {
        assert!(lost_land_source_layout(4000, 0, tower).is_none());
    }
    let layout = lost_land_source_layout(4000, 0, 11247).unwrap();
    assert!(layout.source_cell(0).is_none());
    assert!(
        layout
            .source_cell_at(LostLandSourceCoordinate { x: 10, y: 0 })
            .is_none()
    );
    assert!(
        layout
            .source_cell_at(LostLandSourceCoordinate { x: 9, y: 255 })
            .is_none()
    );
}
