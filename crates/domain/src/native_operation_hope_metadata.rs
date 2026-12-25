//! Static CN100 OP_hope.dgn and operationhopedungeoninfo.etc descriptions.
//! Original OperationHope.Pvf.cs (9f7abe69), OperationHope.cs (f0153c95),
//! CharStore.Hope.cs (9815af0). No entry, movement, cost, combat or awards.

pub const HOPE_SOURCE_DUNGEON: u32 = 8523;
pub const HOPE_SOURCE_START: u32 = 550040;
pub const HOPE_SOURCE_RESERVED_MARKER: u32 = 550025;
pub const HOPE_SOURCE_END_MARKERS: [u32; 5] = [550023, 550024, 550059, 550061, 550063];

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct HopeSourceRoom {
    pub map: u32,
    pub x: u8,
    pub y: u8,
    pub area: u8,
    /// Static source [Use Fatigue] marker only; not a debit or eligibility.
    pub source_use_fatigue_marker: bool,
    /// Raw destination area metadata, not permitted transitions.
    pub source_destination_areas: &'static [u8],
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum HopeSourceCell {
    Room(HopeSourceRoom),
    ReservedMarker { map: u32, x: u8, y: u8 },
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct HopeSourceGrid {
    pub maze: u8,
    maps: [u32; 23],
}

const BASE_GRID: [u32; 23] = [
    550041, 550040, 550042, 550044, 550043, 550045, 550047, 550046, 550049, 550050, 550053, 550052,
    550054, 550056, 550055, 550057, 550058, 550059, 550060, 550061, 550062, 550063, 550025,
];

/// Five explicitly listed source grids. Replacements are the source
/// variants at the same display coordinates, not generated routes.
pub const fn hope_source_grid(dungeon: u32, maze: u8) -> Option<HopeSourceGrid> {
    if dungeon != HOPE_SOURCE_DUNGEON {
        return None;
    }
    let mut maps = BASE_GRID;
    match maze {
        0 => {}
        1 => {
            maps[0] = 550064;
            maps[2] = 550065;
        }
        2 => {
            maps[4] = 550066;
            maps[6] = 550067;
        }
        3 => {
            maps[8] = 550068;
            maps[10] = 550069;
            maps[12] = 550070;
            maps[14] = 550021;
        }
        4 => {
            maps[16] = 550022;
            maps[19] = 550023;
            maps[21] = 550024;
        }
        _ => return None,
    }
    Some(HopeSourceGrid { maze, maps })
}

impl HopeSourceGrid {
    pub const fn maps(&self) -> &[u32; 23] {
        &self.maps
    }

    pub fn source_cell(&self, map: u32) -> Option<HopeSourceCell> {
        if !self.maps.contains(&map) {
            return None;
        }
        if map == HOPE_SOURCE_RESERVED_MARKER {
            return Some(HopeSourceCell::ReservedMarker { map, x: 8, y: 1 });
        }
        source_room_metadata(map).map(HopeSourceCell::Room)
    }

    /// Whether the original [clear condition] table names this grid member.
    /// This is not a completion decision; no live path or combat is inspected.
    pub fn has_source_end_marker(&self, map: u32) -> bool {
        self.maps.contains(&map) && HOPE_SOURCE_END_MARKERS.contains(&map)
    }
}

fn source_room_metadata(map: u32) -> Option<HopeSourceRoom> {
    let (x, y, area, source_use_fatigue_marker, source_destination_areas): (
        u8,
        u8,
        u8,
        bool,
        &'static [u8],
    ) = match map {
        550021 => (5, 1, 5, false, &[7, 8]),
        550022 => (6, 0, 6, false, &[]),
        550023 => (7, 1, 7, true, &[]),
        550024 => (7, 2, 8, true, &[]),
        550040 => (0, 1, 0, false, &[1, 2]),
        550041 => (0, 0, 0, true, &[1]),
        550042 => (0, 2, 0, true, &[2]),
        550043 => (1, 1, 1, false, &[3, 4]),
        550044 => (1, 0, 1, true, &[3]),
        550045 => (1, 2, 1, true, &[4]),
        550046 => (2, 1, 2, false, &[4, 5]),
        550047 => (2, 0, 2, true, &[4, 5]),
        550049 => (3, 1, 3, false, &[6, 7]),
        550050 => (3, 0, 3, true, &[6, 7]),
        550052 => (4, 1, 4, false, &[6, 8]),
        550053 => (4, 0, 4, true, &[6]),
        550054 => (4, 2, 4, true, &[8]),
        550055 => (5, 1, 5, false, &[7, 8]),
        550056 => (5, 0, 5, true, &[7]),
        550057 => (5, 2, 5, true, &[8]),
        550058 => (6, 0, 6, false, &[]),
        550059 => (7, 0, 6, true, &[]),
        550060 => (6, 1, 7, false, &[]),
        550061 => (7, 1, 7, true, &[]),
        550062 => (6, 2, 8, false, &[]),
        550063 => (7, 2, 8, true, &[]),
        550064 => (0, 0, 0, true, &[1]),
        550065 => (0, 2, 0, true, &[2]),
        550066 => (1, 1, 1, false, &[3, 4]),
        550067 => (2, 0, 2, true, &[4, 5]),
        550068 => (3, 1, 3, false, &[6, 7]),
        550069 => (4, 0, 4, true, &[6]),
        550070 => (4, 2, 4, true, &[8]),
        _ => return None,
    };
    Some(HopeSourceRoom {
        map,
        x,
        y,
        area,
        source_use_fatigue_marker,
        source_destination_areas,
    })
}
