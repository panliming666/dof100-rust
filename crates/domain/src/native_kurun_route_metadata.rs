//! Static CN100 Dragon_Kurun_kor map geometry only.
//! Original KurunCN.cs (7c3375da): three exact ordinary Kurun dungeons.
//! No entry, combat, movement permission, loot, settlement or quest mutation.

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct KurunRoom {
    pub map: u32,
    pub x: u8,
    pub y: u8,
    pub layer: bool,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct KurunSourceLayout {
    pub dungeon: u32,
    pub maze: u8,
    pub start: u32,
    pub end: u32,
    pub rooms: &'static [KurunRoom],
}

const fn room(map: u32, x: u8, y: u8) -> KurunRoom {
    KurunRoom {
        map,
        x,
        y,
        layer: false,
    }
}

static ROOMS_3200: [KurunRoom; 5] = [
    room(38115, 0, 0),
    room(38116, 1, 0),
    room(38117, 2, 0),
    room(38118, 3, 0),
    room(38119, 4, 0),
];
static ROOMS_3201: [KurunRoom; 5] = [
    room(38120, 0, 1),
    room(38121, 1, 1),
    room(38122, 1, 0),
    room(38123, 1, 2),
    room(38124, 2, 2),
];
static ROOMS_3202: [KurunRoom; 4] = [
    room(38125, 0, 0),
    room(38126, 1, 0),
    room(38127, 2, 0),
    room(38128, 3, 0),
];

pub const KURUN_SOURCE_DUNGEONS: [u32; 3] = [3200, 3201, 3202];

pub const fn kurun_source_layout(dungeon: u32, maze: u8) -> Option<KurunSourceLayout> {
    if maze != 0 {
        return None;
    }
    let (start, end, rooms): (u32, u32, &[KurunRoom]) = match dungeon {
        3200 => (38115, 38119, &ROOMS_3200),
        3201 => (38120, 38124, &ROOMS_3201),
        3202 => (38125, 38128, &ROOMS_3202),
        _ => return None,
    };
    Some(KurunSourceLayout {
        dungeon,
        maze,
        start,
        end,
        rooms,
    })
}

impl KurunSourceLayout {
    pub fn room(self, map: u32) -> Option<KurunRoom> {
        self.rooms.iter().copied().find(|room| room.map == map)
    }

    /// The static Manhattan-distance component of original KurunCN.CanMove.
    /// Does not imply that a role can enter, leave or clear either room.
    pub fn source_coordinates_adjacent(self, from: u32, to: u32) -> bool {
        match (self.room(from), self.room(to)) {
            (Some(a), Some(b)) => u16::from(a.x.abs_diff(b.x)) + u16::from(a.y.abs_diff(b.y)) == 1,
            _ => false,
        }
    }
}
