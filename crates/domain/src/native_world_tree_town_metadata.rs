//! Static CN100 7th_ElvenTown.map NPC position observations.
//! Original WorldTreeStory.cs (f57bc3a3). No quest, dialogue, portal or proximity rule.

pub const WORLD_TREE_SOURCE_MAP_NAME: &str = "7th_ElvenTown.map";
pub const WORLD_TREE_SOURCE_TOWN: u32 = 156;
pub const WORLD_TREE_SOURCE_AREA: u8 = 0;
pub const WORLD_TREE_SOURCE_NPCS: [u32; 4] = [500000173, 500000175, 500000176, 500000177];

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct WorldTreeNpcSourcePosition {
    pub town: u32,
    pub area: u8,
    pub npc: u32,
    pub x: u16,
    pub y: u16,
}

/// Exact source position lookup only. The source names this live event
/// town, not the older WorldTree minigame. An observed coordinate does
/// not authorize speaking, entry, movement, or any quest action.
pub const fn world_tree_npc_source_position(
    town: u32,
    area: u8,
    npc: u32,
) -> Option<WorldTreeNpcSourcePosition> {
    if town != WORLD_TREE_SOURCE_TOWN || area != WORLD_TREE_SOURCE_AREA {
        return None;
    }
    let (x, y) = match npc {
        500000173 => (697, 378),
        500000175 => (594, 237),
        500000176 => (845, 261),
        500000177 => (285, 268),
        _ => return None,
    };
    Some(WorldTreeNpcSourcePosition {
        town,
        area,
        npc,
        x,
        y,
    })
}
