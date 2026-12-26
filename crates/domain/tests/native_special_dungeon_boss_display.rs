use dof100_domain::native_special_dungeon_route_metadata::{
    LAYOUTS, layout, source_boss_display_coordinate,
};

#[test]
fn all_base_source_boss_markers_have_exact_display_coordinates() {
    // C# 246b876 special-dungeon-layouts.json, blob 354463f3.
    let expected = [
        (5416, 500073, (3, 0)),
        (5417, 500084, (3, 0)),
        (5418, 500094, (2, 0)),
        (5419, 500104, (3, 0)),
        (5420, 500114, (3, 0)),
        (5421, 500122, (1, 0)),
        (5422, 500079, (3, 0)),
        (5423, 500088, (3, 0)),
        (5424, 500098, (2, 0)),
        (5425, 500108, (3, 0)),
        (5426, 500118, (3, 0)),
        (5427, 500124, (1, 0)),
        (5436, 500253, (3, 0)),
        (5437, 500259, (3, 0)),
        (5438, 500263, (2, 0)),
        (5439, 500267, (3, 0)),
        (5440, 500271, (3, 0)),
        (5441, 500273, (1, 0)),
        (100002670, 100004103, (3, 0)),
        (100002671, 100004109, (3, 0)),
        (100002672, 100004113, (2, 0)),
        (100002673, 100004117, (3, 0)),
        (100002674, 100004121, (3, 0)),
        (100002675, 100004123, (1, 0)),
        (100000007, 100000194, (8, 4)),
        (400000389, 400001071, (8, 4)),
        (100000213, 100000668, (5, 1)),
        (100002669, 100004079, (8, 4)),
    ];
    assert_eq!(LAYOUTS.len(), expected.len());
    for (dungeon, boss_map, xy) in expected {
        let row = layout(dungeon).unwrap();
        assert_eq!(row.boss_map, boss_map);
        assert_eq!(source_boss_display_coordinate(dungeon), Some(xy));
    }
}

#[test]
fn display_uses_boss_id_not_last_room_and_does_not_search_other_catalogues() {
    for (id, actual, last) in [
        (5416, (3, 0), (3, 2)),
        (100000007, (8, 4), (4, 5)),
        (100000213, (5, 1), (4, 2)),
    ] {
        let row = layout(id).unwrap();
        let tail = row.rooms.last().unwrap();
        assert_eq!((tail.x, tail.y), last);
        assert_ne!(tail.map, row.boss_map);
        assert_eq!(source_boss_display_coordinate(id), Some(actual));
    }
    for unknown in [0, 5415, 100000197, 100000531, 400001401, u32::MAX] {
        assert_eq!(source_boss_display_coordinate(unknown), None);
    }
}
