use dof100_domain::native_sanctuary_route_metadata::{
    SANCTUARY_SOURCE_KEYS, SanctuarySourceRoom, sanctuary_source_layout,
};
use std::collections::BTreeSet;

// Independent original (dungeon, variant, actual first/last map) data.
const EXPECTED: [((u32, u8), u32, u32); 9] = [
    ((400002112, 0), 400006466, 400006471),
    ((400002113, 0), 400006472, 400006477),
    ((400002114, 0), 400006478, 400006483),
    ((400002115, 0), 400006484, 400006489),
    ((400002115, 1), 400006502, 400006507),
    ((400002116, 0), 400006490, 400006495),
    ((400002116, 1), 400006508, 400006513),
    ((400002117, 0), 400006496, 400006501),
    ((400002117, 1), 400006514, 400006519),
];

#[test]
fn original_nine_static_layouts_and_54_distinct_room_coordinates() {
    assert_eq!(SANCTUARY_SOURCE_KEYS, EXPECTED.map(|(key, _, _)| key));
    let mut all = BTreeSet::new();
    for ((dungeon, maze), start, end) in EXPECTED {
        let layout = sanctuary_source_layout(dungeon, maze).unwrap();
        assert_eq!((layout.dungeon, layout.maze), (dungeon, maze));
        assert_eq!((layout.start, layout.end), (start, end));
        for (x, map) in (0u8..6).zip(start..=end) {
            let expected = SanctuarySourceRoom {
                map,
                x,
                y: 0,
                layer: false,
            };
            assert_eq!(layout.rooms[usize::from(x)], expected);
            assert_eq!(layout.room(map), Some(expected));
            assert!(all.insert(map));
        }
    }
    assert_eq!(all.len(), 54);
    assert_eq!(
        all.into_iter().collect::<Vec<_>>(),
        (400006466..=400006519).collect::<Vec<_>>()
    );
}

#[test]
fn corridor_geometry_is_local_to_exact_dungeon_and_variant() {
    for ((dungeon, maze), start, end) in EXPECTED {
        let layout = sanctuary_source_layout(dungeon, maze).unwrap();
        let mut edges = 0;
        // Check every room pair, including adjacent numeric IDs in
        // separate routes and hidden variants. No movement is performed.
        for a in 400006465u32..=400006520 {
            for b in 400006465u32..=400006520 {
                let actual = layout.source_coordinates_adjacent(a, b);
                let expected =
                    (start..=end).contains(&a) && (start..=end).contains(&b) && a.abs_diff(b) == 1;
                assert_eq!(actual, expected);
                edges += usize::from(actual);
            }
        }
        assert_eq!(edges, 10);
    }
}

#[test]
fn variant_zero_only_scenarios_and_unknown_pairs_do_not_invent_routes() {
    for dungeon in [0, 400002111, 400002118, u32::MAX] {
        for maze in 0..=u8::MAX {
            assert!(sanctuary_source_layout(dungeon, maze).is_none());
        }
    }
    for dungeon in 400002112..=400002117 {
        for maze in 0..=u8::MAX {
            let known = EXPECTED.iter().any(|entry| entry.0 == (dungeon, maze));
            assert_eq!(sanctuary_source_layout(dungeon, maze).is_some(), known);
        }
    }
    let normal = sanctuary_source_layout(400002115, 0).unwrap();
    let hidden = sanctuary_source_layout(400002115, 1).unwrap();
    assert!(normal.room(hidden.start).is_none());
    assert!(hidden.room(normal.end).is_none());
}
