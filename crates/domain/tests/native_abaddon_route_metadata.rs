use dof100_domain::native_abaddon_route_metadata::{LAYOUTS, layout};
use std::collections::BTreeSet;

#[test]
fn complete_source_layouts_preserve_sparse_map_ids_and_endpoints() {
    let expected = [
        (100000157, 100000229, 100000239, 100000229, 100000239),
        (100000158, 100000240, 100000250, 100000240, 100000250),
        (100000159, 100000251, 100000261, 100000251, 100000264),
        (100000160, 100000274, 100000284, 100000271, 100000284),
        (100000161, 100000291, 100000289, 100000285, 100000293),
    ];
    let mut all_maps = BTreeSet::new();
    for (dungeon, first, boss, low, high) in expected {
        let row = layout(dungeon).unwrap();
        assert_eq!((row.first_map, row.boss_map), (first, boss));
        assert_eq!(
            row.rooms.iter().map(|r| r.map).collect::<Vec<_>>(),
            (low..=high).collect::<Vec<_>>()
        );
        for room in row.rooms {
            assert!(all_maps.insert(room.map));
        }
    }
    assert_eq!(all_maps.len(), 59);
    assert_eq!(LAYOUTS.len(), 5);
}

#[test]
fn original_room_coordinates_and_links() {
    let expected: [&[(u8, u8, u8)]; 5] = [
        &[
            (0, 0, 1),
            (1, 0, 5),
            (2, 0, 5),
            (3, 0, 5),
            (4, 0, 5),
            (5, 0, 5),
            (6, 0, 5),
            (7, 0, 5),
            (8, 0, 5),
            (9, 0, 5),
            (10, 0, 4),
        ],
        &[
            (0, 0, 1),
            (1, 0, 5),
            (2, 0, 5),
            (3, 0, 5),
            (4, 0, 5),
            (5, 0, 5),
            (6, 0, 5),
            (7, 0, 5),
            (8, 0, 5),
            (9, 0, 5),
            (10, 0, 4),
        ],
        &[
            (0, 0, 1),
            (1, 0, 13),
            (2, 0, 5),
            (3, 0, 13),
            (4, 0, 5),
            (5, 0, 5),
            (6, 0, 5),
            (7, 0, 5),
            (8, 0, 5),
            (9, 0, 5),
            (10, 0, 4),
            (1, 1, 3),
            (2, 1, 5),
            (3, 1, 6),
        ],
        &[
            (0, 0, 9),
            (1, 0, 5),
            (2, 0, 4),
            (0, 1, 3),
            (1, 1, 5),
            (2, 1, 5),
            (3, 1, 5),
            (4, 1, 5),
            (5, 1, 5),
            (6, 1, 5),
            (7, 1, 5),
            (8, 1, 5),
            (9, 1, 5),
            (10, 1, 4),
        ],
        &[
            (0, 0, 9),
            (1, 0, 5),
            (2, 0, 12),
            (0, 1, 10),
            (1, 1, 8),
            (2, 1, 10),
            (0, 2, 3),
            (1, 2, 7),
            (2, 2, 6),
        ],
    ];
    for (row, cells) in LAYOUTS.iter().zip(expected) {
        assert_eq!(
            row.rooms
                .iter()
                .map(|r| (r.x, r.y, r.links))
                .collect::<Vec<_>>(),
            cells
        );
        let coords = cells.iter().map(|r| (r.0, r.1)).collect::<BTreeSet<_>>();
        assert_eq!(coords.len(), cells.len());
    }
}

#[test]
fn unknown_dungeons_are_not_inferred() {
    for id in [0, 100000156, 100000162, 100000265, 100000274] {
        assert!(layout(id).is_none());
    }
}
