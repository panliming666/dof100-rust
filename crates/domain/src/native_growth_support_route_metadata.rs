//! Static CN100 0421_growth_booster source layouts (GrowthDungeons.cs, 86368bcc).
//! Four original dungeons, five exact layouts, no runtime activity or entry.

pub const GROWTH_SUPPORT_SOURCE_DUNGEONS: [u32; 4] = [400002101, 400002102, 400002103, 400002104];
pub const GROWTH_SUPPORT_SOURCE_KEYS: [(u32, u8); 5] = [
    (400002101, 0),
    (400002102, 0),
    (400002102, 1),
    (400002103, 0),
    (400002104, 0),
];

/// Source Start/Middle/Boss record designation, not live combat state.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum GrowthSupportRoomSourceRole {
    Start,
    Middle,
    Terminal,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct GrowthSupportSourceRoom {
    pub map: u32,
    pub x: u8,
    pub y: u8,
    pub source_role: GrowthSupportRoomSourceRole,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct GrowthSupportSourceLayout {
    pub dungeon: u32,
    pub maze: u8,
    pub rooms: [GrowthSupportSourceRoom; 3],
}

const fn room(
    (map, x, y): (u32, u8, u8),
    source_role: GrowthSupportRoomSourceRole,
) -> GrowthSupportSourceRoom {
    GrowthSupportSourceRoom {
        map,
        x,
        y,
        source_role,
    }
}

/// Exact original static source layout lookup only. Unknown variants
/// remain absent; no stage unlock, entry or movement is authorized.
pub const fn growth_support_source_layout(
    dungeon: u32,
    maze: u8,
) -> Option<GrowthSupportSourceLayout> {
    use GrowthSupportRoomSourceRole::{Middle, Start, Terminal};
    let (first, middle, terminal) = match (dungeon, maze) {
        (400002101, 0) => ((400006463, 0, 0), (400006462, 1, 0), (400006461, 2, 0)),
        (400002102, 0) => ((400006460, 0, 0), (400006459, 1, 0), (400006458, 2, 0)),
        (400002102, 1) => ((400006457, 0, 0), (400006456, 1, 0), (400006455, 2, 0)),
        (400002103, 0) => ((400006454, 0, 0), (400006453, 0, 1), (400006452, 0, 2)),
        (400002104, 0) => ((400006451, 2, 0), (400006450, 1, 0), (400006449, 0, 0)),
        _ => return None,
    };
    Some(GrowthSupportSourceLayout {
        dungeon,
        maze,
        rooms: [
            room(first, Start),
            room(middle, Middle),
            room(terminal, Terminal),
        ],
    })
}

impl GrowthSupportSourceLayout {
    pub fn source_room(&self, map: u32) -> Option<GrowthSupportSourceRoom> {
        self.rooms.iter().copied().find(|room| room.map == map)
    }
}
