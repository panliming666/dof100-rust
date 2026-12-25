use dof100_domain::native_ghost_train_metadata::*;

#[test]
fn exact_original_quest_route_retains_base_and_layer_cells() {
    assert_eq!(
        (QUEST, PREVIOUS_QUEST, MINIMUM_LEVEL, DUNGEON, MAZE),
        (3581, 3580, 73, 91, 0)
    );
    assert_eq!((HUNT_TEMPLATE, HUNT_COUNT), (70136, 1));
    assert_eq!(
        (FIRST_MAP, RAW_BOSS_MAP, RESOLVED_BOSS_MAP, RAW_TARGET_MAP),
        (70072, 70077, 70078, 0)
    );
    assert_eq!((ENDING_LAYER_CUE, ENDING_ACTOR_CUE), (2447, 2448));
    let expected = [
        (70072, 0, 0, false),
        (70074, 1, 0, false),
        (70075, 2, 0, false),
        (70076, 3, 0, false),
        (70077, 4, 0, false),
        (70073, 0, 0, true),
        (70078, 4, 0, true),
    ];
    assert_eq!(rooms().len(), expected.len());
    for (&r, (map, x, y, layer)) in rooms().iter().zip(expected) {
        assert_eq!((r.map, r.x, r.y, r.layer), (map, x, y, layer));
        assert_eq!(room_at(x, y, layer), Some(r));
        assert_eq!(room_by_map(map), Some(r));
    }
    assert_eq!(room_at(4, 0, false).unwrap().map, 70077);
    assert_eq!(room_at(4, 0, true).unwrap().map, 70078);
    assert_eq!(room_at(1, 0, true), None);
    assert_eq!(room_at(4, 1, true), None);
    assert_eq!(room_at(5, 0, false), None);
    assert_eq!(room_by_map(70079), None);
}

#[test]
fn exact_effective_source_actors_preserve_placement_team_and_index() {
    let base = ending_room_actor_metadata(70077).unwrap();
    let layer = ending_room_actor_metadata(70078).unwrap();
    assert_eq!(base.len(), 1);
    assert_eq!(layer.len(), 3);
    let expected = [
        (414, 70136, 76, [3, 0, 255], true, None, None),
        (415, 70136, 76, [3, 0, 255], true, Some(100), None),
        (416, 65478, 76, [0, 0, 255], false, Some(0), None),
        (418, 10710, 76, [5, 0, 255], false, None, Some(0)),
    ];
    for (r, row) in base.iter().chain(layer).zip(expected) {
        assert_eq!(
            (
                r.placement,
                r.template,
                r.level,
                r.raw_tail,
                r.enemy,
                r.explicit_team,
                r.explicit_native_index
            ),
            row
        );
    }
    assert_eq!(
        base.iter()
            .filter(|r| r.enemy)
            .map(|r| r.placement)
            .collect::<Vec<_>>(),
        vec![414]
    );
    assert_eq!(
        layer
            .iter()
            .filter(|r| r.enemy)
            .map(|r| r.placement)
            .collect::<Vec<_>>(),
        vec![415]
    );
    assert_eq!(ending_room_actor_metadata(70072), None);
    assert_eq!(ending_room_actor_metadata(70079), None);
}
