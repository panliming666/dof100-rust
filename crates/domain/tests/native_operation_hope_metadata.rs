use dof100_domain::native_operation_hope_metadata::{
    HOPE_SOURCE_DUNGEON, HOPE_SOURCE_END_MARKERS, HOPE_SOURCE_RESERVED_MARKER, HOPE_SOURCE_START,
    HopeSourceCell, HopeSourceRoom, hope_source_grid,
};
use std::collections::BTreeSet;

// Independent full original grid rows, including each variant substitution.
const GRIDS: [[u32; 23]; 5] = [
    [
        550041, 550040, 550042, 550044, 550043, 550045, 550047, 550046, 550049, 550050, 550053,
        550052, 550054, 550056, 550055, 550057, 550058, 550059, 550060, 550061, 550062, 550063,
        550025,
    ],
    [
        550064, 550040, 550065, 550044, 550043, 550045, 550047, 550046, 550049, 550050, 550053,
        550052, 550054, 550056, 550055, 550057, 550058, 550059, 550060, 550061, 550062, 550063,
        550025,
    ],
    [
        550041, 550040, 550042, 550044, 550066, 550045, 550067, 550046, 550049, 550050, 550053,
        550052, 550054, 550056, 550055, 550057, 550058, 550059, 550060, 550061, 550062, 550063,
        550025,
    ],
    [
        550041, 550040, 550042, 550044, 550043, 550045, 550047, 550046, 550068, 550050, 550069,
        550052, 550070, 550056, 550021, 550057, 550058, 550059, 550060, 550061, 550062, 550063,
        550025,
    ],
    [
        550041, 550040, 550042, 550044, 550043, 550045, 550047, 550046, 550049, 550050, 550053,
        550052, 550054, 550056, 550055, 550057, 550022, 550059, 550060, 550023, 550062, 550024,
        550025,
    ],
];

type OriginalCell = (u32, u8, u8, u8, bool, &'static [u8]);
const CELLS: [OriginalCell; 33] = [
    (550021, 5, 1, 5, false, &[7, 8]),
    (550022, 6, 0, 6, false, &[]),
    (550023, 7, 1, 7, true, &[]),
    (550024, 7, 2, 8, true, &[]),
    (550040, 0, 1, 0, false, &[1, 2]),
    (550041, 0, 0, 0, true, &[1]),
    (550042, 0, 2, 0, true, &[2]),
    (550043, 1, 1, 1, false, &[3, 4]),
    (550044, 1, 0, 1, true, &[3]),
    (550045, 1, 2, 1, true, &[4]),
    (550046, 2, 1, 2, false, &[4, 5]),
    (550047, 2, 0, 2, true, &[4, 5]),
    (550049, 3, 1, 3, false, &[6, 7]),
    (550050, 3, 0, 3, true, &[6, 7]),
    (550052, 4, 1, 4, false, &[6, 8]),
    (550053, 4, 0, 4, true, &[6]),
    (550054, 4, 2, 4, true, &[8]),
    (550055, 5, 1, 5, false, &[7, 8]),
    (550056, 5, 0, 5, true, &[7]),
    (550057, 5, 2, 5, true, &[8]),
    (550058, 6, 0, 6, false, &[]),
    (550059, 7, 0, 6, true, &[]),
    (550060, 6, 1, 7, false, &[]),
    (550061, 7, 1, 7, true, &[]),
    (550062, 6, 2, 8, false, &[]),
    (550063, 7, 2, 8, true, &[]),
    (550064, 0, 0, 0, true, &[1]),
    (550065, 0, 2, 0, true, &[2]),
    (550066, 1, 1, 1, false, &[3, 4]),
    (550067, 2, 0, 2, true, &[4, 5]),
    (550068, 3, 1, 3, false, &[6, 7]),
    (550069, 4, 0, 4, true, &[6]),
    (550070, 4, 2, 4, true, &[8]),
];

#[test]
fn original_five_grid_variants_and_33_distinct_room_records() {
    assert_eq!(HOPE_SOURCE_DUNGEON, 8523);
    assert_eq!(HOPE_SOURCE_START, 550040);
    assert_eq!(HOPE_SOURCE_RESERVED_MARKER, 550025);
    let mut all = BTreeSet::new();
    for (maze, maps) in (0u8..5).zip(GRIDS) {
        let grid = hope_source_grid(8523, maze).unwrap();
        assert_eq!(grid.maze, maze);
        assert_eq!(grid.maps(), &maps);
        assert!(grid.source_cell(550040).is_some());
        let mut coords = BTreeSet::new();
        let mut room_count = 0;
        for map in maps {
            let observed = grid.source_cell(map).unwrap();
            let (x, y) = if map == 550025 {
                assert_eq!(observed, HopeSourceCell::ReservedMarker { map, x: 8, y: 1 });
                (8, 1)
            } else {
                let &(_, x, y, area, marker, dest) = CELLS.iter().find(|row| row.0 == map).unwrap();
                assert_eq!(
                    observed,
                    HopeSourceCell::Room(HopeSourceRoom {
                        map,
                        x,
                        y,
                        area,
                        source_use_fatigue_marker: marker,
                        source_destination_areas: dest,
                    })
                );
                all.insert(map);
                room_count += 1;
                (x, y)
            };
            assert!(coords.insert((x, y)));
        }
        assert_eq!(coords.len(), 23);
        assert_eq!(room_count, 22);
        for &(map, _, _, _, _, _) in &CELLS {
            assert_eq!(grid.source_cell(map).is_some(), maps.contains(&map));
        }
    }
    assert_eq!(all.len(), 33);
    assert_eq!(all, CELLS.iter().map(|row| row.0).collect::<BTreeSet<_>>());
}

#[test]
fn original_end_markers_are_not_the_reserved_display_marker() {
    assert_eq!(
        HOPE_SOURCE_END_MARKERS,
        [550023, 550024, 550059, 550061, 550063]
    );
    for maze in 0..5 {
        let grid = hope_source_grid(8523, maze).unwrap();
        let actual: Vec<_> = grid
            .maps()
            .iter()
            .copied()
            .filter(|&map| grid.has_source_end_marker(map))
            .collect();
        if maze == 4 {
            assert_eq!(actual, [550059, 550023, 550024]);
        } else {
            assert_eq!(actual, [550059, 550061, 550063]);
        }
        assert!(!grid.has_source_end_marker(550025));
        assert!(!grid.has_source_end_marker(550040));
    }
}

#[test]
fn unknown_dungeon_maze_and_cross_variant_cells_do_not_gain_source_metadata() {
    for dungeon in [0, 8522, 8524, u32::MAX] {
        for maze in 0..=u8::MAX {
            assert!(hope_source_grid(dungeon, maze).is_none());
        }
    }
    for maze in 5..=u8::MAX {
        assert!(hope_source_grid(8523, maze).is_none());
    }
    let base = hope_source_grid(8523, 0).unwrap();
    let variant = hope_source_grid(8523, 1).unwrap();
    assert!(base.source_cell(550064).is_none());
    assert!(variant.source_cell(550041).is_none());
    for unknown in [0, 550020, 550026, 550048, 550051, 550071, u32::MAX] {
        assert!(base.source_cell(unknown).is_none());
        assert!(!base.has_source_end_marker(unknown));
    }
}
