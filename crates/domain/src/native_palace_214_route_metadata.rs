//! Static source dungeon 100000214, CN100 PalaceAndMines.Pvf.cs (63a9719e).
//! Eight source layouts; four maze numbers each have two distinct terminal maps.
//! No route draw, entry, movement, combat, or settlement.

pub const PALACE_214_SOURCE_DUNGEON: u32 = 100000214;
pub const PALACE_214_SOURCE_KEYS: [(u8, u32); 8] = [
    (0, 100000573),
    (0, 100000652),
    (1, 100000586),
    (1, 100000653),
    (2, 100000610),
    (2, 100000654),
    (3, 100000611),
    (3, 100000655),
];

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Palace214SourceRoom {
    pub map: u32,
    pub x: u8,
    pub y: u8,
    pub layer: bool,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Palace214SourceLayout {
    maze: u8,
    start: u32,
    end: u32,
    base_end: u32,
    base_rooms: &'static [Palace214SourceRoom],
    raw_door_rows: &'static [&'static str],
}

const fn room(map: u32, x: u8, y: u8) -> Palace214SourceRoom {
    Palace214SourceRoom {
        map,
        x,
        y,
        layer: false,
    }
}

static ROOMS_0: [Palace214SourceRoom; 15] = [
    room(100000561, 1, 0),
    room(100000560, 0, 0),
    room(100000562, 2, 0),
    room(100000563, 0, 1),
    room(100000564, 1, 1),
    room(100000565, 2, 1),
    room(100000566, 0, 2),
    room(100000567, 1, 2),
    room(100000568, 2, 2),
    room(100000569, 0, 3),
    room(100000570, 1, 3),
    room(100000571, 2, 3),
    room(100000572, 0, 4),
    room(100000573, 1, 4),
    room(100000574, 2, 4),
];
const DOORS_0: &[&str] = &["JJNNMM", "LLHHOO", "LLFFOO", "LLFFOO", "DDFFGG"];

static ROOMS_1: [Palace214SourceRoom; 15] = [
    room(100000598, 1, 4),
    room(100000575, 0, 0),
    room(100000586, 1, 0),
    room(100000587, 2, 0),
    room(100000588, 0, 1),
    room(100000589, 1, 1),
    room(100000590, 2, 1),
    room(100000591, 0, 2),
    room(100000592, 1, 2),
    room(100000593, 2, 2),
    room(100000594, 0, 3),
    room(100000595, 1, 3),
    room(100000596, 2, 3),
    room(100000597, 0, 4),
    room(100000599, 2, 4),
];
const DOORS_1: &[&str] = &["JJFFMM", "LLFFOO", "LLFFOO", "LLNNOO", "DDHHGG"];

static ROOMS_2: [Palace214SourceRoom; 11] = [
    room(100000607, 0, 2),
    room(100000600, 0, 0),
    room(100000601, 1, 0),
    room(100000602, 2, 0),
    room(100000603, 3, 0),
    room(100000604, 0, 1),
    room(100000605, 1, 1),
    room(100000606, 3, 1),
    room(100000608, 1, 2),
    room(100000609, 3, 2),
    room(100000610, 4, 2),
];
const DOORS_2: &[&str] = &["JJNNFFMMAA", "LLOOAAKKAA", "DDGGAADDEE"];

static ROOMS_3: [Palace214SourceRoom; 11] = [
    room(100000614, 4, 0),
    room(100000611, 0, 0),
    room(100000612, 1, 0),
    room(100000613, 3, 0),
    room(100000615, 1, 1),
    room(100000616, 3, 1),
    room(100000617, 4, 1),
    room(100000618, 1, 2),
    room(100000619, 2, 2),
    room(100000620, 3, 2),
    room(100000621, 4, 2),
];
const DOORS_3: &[&str] = &["BBMMAAJJMM", "AAKKAALLOO", "AADDFFHHGG"];

/// Only an explicit source (maze, terminal map) choice identifies a
/// layout. Choosing one does not open it to any role or start a run.
pub const fn palace_214_source_layout(
    dungeon: u32,
    maze: u8,
    end: u32,
) -> Option<Palace214SourceLayout> {
    if dungeon != PALACE_214_SOURCE_DUNGEON {
        return None;
    }
    let (start, base_end, base_rooms, raw_door_rows): (u32, u32, &[Palace214SourceRoom], &[&str]) =
        match (maze, end) {
            (0, 100000573 | 100000652) => (100000561, 100000573, &ROOMS_0, DOORS_0),
            (1, 100000586 | 100000653) => (100000598, 100000586, &ROOMS_1, DOORS_1),
            (2, 100000610 | 100000654) => (100000607, 100000610, &ROOMS_2, DOORS_2),
            (3, 100000611 | 100000655) => (100000614, 100000611, &ROOMS_3, DOORS_3),
            _ => return None,
        };
    Some(Palace214SourceLayout {
        maze,
        start,
        end,
        base_end,
        base_rooms,
        raw_door_rows,
    })
}

impl Palace214SourceLayout {
    pub const fn maze(self) -> u8 {
        self.maze
    }

    pub const fn start(self) -> u32 {
        self.start
    }

    pub const fn end(self) -> u32 {
        self.end
    }

    /// Actual source order. The paired variant differs only in the
    /// terminal room map ID at the same coordinates.
    pub fn rooms(&self) -> impl Iterator<Item = Palace214SourceRoom> + '_ {
        self.base_rooms.iter().copied().map(|mut room| {
            if room.map == self.base_end {
                room.map = self.end;
            }
            room
        })
    }

    pub fn source_room(&self, map: u32) -> Option<Palace214SourceRoom> {
        self.rooms().find(|room| room.map == map)
    }

    /// Raw original two-character-per-cell rows, not door-open state
    /// or a decision that either room can be entered.
    pub const fn raw_door_rows(self) -> &'static [&'static str] {
        self.raw_door_rows
    }
}
