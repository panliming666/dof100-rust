use dof100_domain::native_world_tree_town_metadata::{
    WORLD_TREE_SOURCE_AREA, WORLD_TREE_SOURCE_MAP_NAME, WORLD_TREE_SOURCE_NPCS,
    WORLD_TREE_SOURCE_TOWN, WorldTreeNpcSourcePosition, world_tree_npc_source_position,
};

const EXPECTED: [(u32, u16, u16); 4] = [
    (500000173, 697, 378),
    (500000175, 594, 237),
    (500000176, 845, 261),
    (500000177, 285, 268),
];

#[test]
fn exact_original_live_event_town_and_four_npc_coordinates() {
    assert_eq!(WORLD_TREE_SOURCE_MAP_NAME, "7th_ElvenTown.map");
    assert_eq!(WORLD_TREE_SOURCE_TOWN, 156);
    assert_eq!(WORLD_TREE_SOURCE_AREA, 0);
    assert_eq!(WORLD_TREE_SOURCE_NPCS, EXPECTED.map(|(npc, _, _)| npc));
    for (npc, x, y) in EXPECTED {
        assert_eq!(
            world_tree_npc_source_position(156, 0, npc),
            Some(WorldTreeNpcSourcePosition {
                town: 156,
                area: 0,
                npc,
                x,
                y,
            })
        );
    }
}

#[test]
fn source_positions_do_not_leak_to_other_towns_or_areas() {
    for (npc, _, _) in EXPECTED {
        for town in [0, 38, 155, 157, u32::MAX] {
            assert_eq!(world_tree_npc_source_position(town, 0, npc), None);
        }
        for area in 1..=u8::MAX {
            assert_eq!(world_tree_npc_source_position(156, area, npc), None);
        }
    }
}

#[test]
fn unlisted_npcs_are_not_assigned_neighboring_source_positions() {
    let known: Vec<_> = (500000170..=500000180)
        .filter(|&npc| world_tree_npc_source_position(156, 0, npc).is_some())
        .collect();
    assert_eq!(known, WORLD_TREE_SOURCE_NPCS);
    for npc in [0, 500000172, 500000174, 500000178, u32::MAX] {
        assert_eq!(world_tree_npc_source_position(156, 0, npc), None);
    }
}
