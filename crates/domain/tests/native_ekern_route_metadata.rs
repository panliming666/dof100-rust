use dof100_domain::native_ekern_route_metadata::{LAYOUTS, layout};

#[test]
fn complete_source_layouts_and_endpoints() {
    assert_eq!(LAYOUTS.len(), 3);
    for (dungeon, maze, expected) in [
        (
            5097,
            0,
            vec![74199, 74204, 74198, 74214, 74213, 74197, 74196, 74195],
        ),
        (
            5097,
            1,
            vec![74218, 74205, 74200, 74215, 74201, 74202, 74203],
        ),
        (
            5098,
            0,
            vec![300001, 300003, 300006, 300005, 300004, 300002],
        ),
    ] {
        let row = layout(dungeon, maze).unwrap();
        assert_eq!(row.first_map, expected[0]);
        assert_eq!(row.boss_map, *expected.last().unwrap());
        assert_eq!(
            row.rooms.iter().map(|r| r.map).collect::<Vec<_>>(),
            expected
        );
    }
}

#[test]
fn coordinates_and_layer_markers_match_source() {
    let expected = [
        vec![
            (4, 0, false),
            (4, 0, true),
            (3, 0, false),
            (3, 1, false),
            (2, 1, false),
            (2, 0, false),
            (1, 0, false),
            (0, 0, false),
        ],
        vec![
            (0, 0, false),
            (0, 0, true),
            (1, 0, false),
            (2, 0, false),
            (2, 1, false),
            (3, 1, false),
            (4, 1, false),
        ],
        vec![
            (0, 2, false),
            (1, 2, false),
            (2, 2, false),
            (2, 1, false),
            (1, 1, false),
            (1, 0, false),
        ],
    ];
    for (row, coords) in LAYOUTS.iter().zip(expected) {
        assert_eq!(
            row.rooms
                .iter()
                .map(|r| (r.x, r.y, r.layer))
                .collect::<Vec<_>>(),
            coords
        );
    }
}

#[test]
fn unknown_layouts_are_not_inferred() {
    for (dungeon, maze) in [(5097, 2), (5098, 1), (5098, 255), (5096, 0), (2942, 0)] {
        assert!(layout(dungeon, maze).is_none());
    }
}
