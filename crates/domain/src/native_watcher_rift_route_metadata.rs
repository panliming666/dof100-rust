//! Static current CN100 Watcher rift 100002511 source layouts.
//! Original WatcherDungeons.Pvf.cs (a8b59da7), not a random route selection.

pub const WATCHER_RIFT_SOURCE_DUNGEON: u32 = 100002511;
pub const WATCHER_RIFT_SOURCE_MAZES: [u8; 4] = [0, 1, 2, 3];

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct WatcherRiftSourceRoom {
    pub map: u32,
    pub x: u8,
    pub y: u8,
    pub layer: bool,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct WatcherRiftSourceLayout {
    pub dungeon: u32,
    pub maze: u8,
    pub start: u32,
    pub end: u32,
    pub rooms: &'static [WatcherRiftSourceRoom],
}

const fn room(map: u32, x: u8, y: u8) -> WatcherRiftSourceRoom {
    WatcherRiftSourceRoom {
        map,
        x,
        y,
        layer: false,
    }
}

static MAZE_0: [WatcherRiftSourceRoom; 2] = [room(100003442, 0, 0), room(100003443, 1, 0)];
static MAZE_1: [WatcherRiftSourceRoom; 2] = [room(100003442, 0, 0), room(100003444, 1, 0)];
static MAZE_2: [WatcherRiftSourceRoom; 2] = [room(100003442, 0, 0), room(100003445, 1, 0)];
static MAZE_3: [WatcherRiftSourceRoom; 4] = [
    room(100003449, 0, 0),
    room(100003450, 0, 1),
    room(100003451, 0, 2),
    room(100003452, 0, 3),
];

/// Explicit source layout only. This does not choose an outcome, authorize
/// entrance, movement, combat or completion.
pub const fn watcher_rift_source_layout(dungeon: u32, maze: u8) -> Option<WatcherRiftSourceLayout> {
    if dungeon != WATCHER_RIFT_SOURCE_DUNGEON {
        return None;
    }
    let rooms: &[WatcherRiftSourceRoom] = match maze {
        0 => &MAZE_0,
        1 => &MAZE_1,
        2 => &MAZE_2,
        3 => &MAZE_3,
        _ => return None,
    };
    Some(WatcherRiftSourceLayout {
        dungeon,
        maze,
        start: rooms[0].map,
        end: rooms[rooms.len() - 1].map,
        rooms,
    })
}

impl WatcherRiftSourceLayout {
    pub fn source_room(&self, map: u32) -> Option<WatcherRiftSourceRoom> {
        self.rooms.iter().copied().find(|room| room.map == map)
    }
}
