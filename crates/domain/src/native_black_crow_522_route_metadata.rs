//! Static ordinary Black Crow dungeon 100000522 source grid.
//! Original BlackCrowRoutes.Pvf.cs (cb9fd39a): four exact map rows over
//! one coordinate and exit-index table. No draw, entry, move or settlement.

pub const BLACK_CROW_522_SOURCE_DUNGEON: u32 = 100000522;
pub const BLACK_CROW_522_SOURCE_VARIANTS: [u8; 4] = [0, 1, 2, 3];

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct BlackCrow522SourceRoom {
    pub index: u8,
    pub map: u32,
    pub x: u8,
    pub y: u8,
    /// Raw source zero-based exit list. Not actual move permission.
    pub source_exit_indices: &'static [u8],
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct BlackCrow522SourceLayout {
    pub dungeon: u32,
    pub variant: u8,
    /// Original layout marker, not actual completion or boss status.
    pub source_boss_index: u8,
    maps: [u32; 12],
}

const CELLS: [(u8, u8); 12] = [
    (0, 0),
    (1, 0),
    (2, 0),
    (2, 1),
    (3, 1),
    (4, 1),
    (5, 1),
    (1, 1),
    (1, 2),
    (2, 2),
    (3, 2),
    (6, 1),
];

const EXITS: [&[u8]; 12] = [
    &[1],
    &[0, 2],
    &[1, 3],
    &[2, 4, 7],
    &[3, 5, 10],
    &[4, 6],
    &[5, 11],
    &[3, 8],
    &[7, 9],
    &[8, 10],
    &[4, 9],
    &[6],
];

const MAPS: [[u32; 12]; 4] = [
    [
        100002691, 100002692, 100002693, 100002694, 100002695, 100002696, 100002697, 100002699,
        100002700, 100002701, 100002702, 100002698,
    ],
    [
        100002789, 100002790, 100002791, 100002792, 100002793, 100002794, 100002795, 100002797,
        100002798, 100002799, 100002800, 100002796,
    ],
    [
        100002801, 100002802, 100002803, 100002804, 100002805, 100002806, 100002807, 100002809,
        100002810, 100002811, 100002812, 100002808,
    ],
    [
        100002813, 100002814, 100002815, 100002816, 100002817, 100002818, 100002819, 100002821,
        100002822, 100002823, 100002824, 100002820,
    ],
];

/// Explicit static source variant, not native random selection or admission.
pub const fn black_crow_522_source_layout(
    dungeon: u32,
    variant: u8,
) -> Option<BlackCrow522SourceLayout> {
    if dungeon != BLACK_CROW_522_SOURCE_DUNGEON || variant > 3 {
        return None;
    }
    Some(BlackCrow522SourceLayout {
        dungeon,
        variant,
        source_boss_index: 11,
        maps: MAPS[variant as usize],
    })
}

impl BlackCrow522SourceLayout {
    pub const fn source_maps(&self) -> &[u32; 12] {
        &self.maps
    }

    pub fn source_room_by_index(&self, index: u8) -> Option<BlackCrow522SourceRoom> {
        let i = usize::from(index);
        let map = *self.maps.get(i)?;
        let (x, y) = CELLS[i];
        Some(BlackCrow522SourceRoom {
            index,
            map,
            x,
            y,
            source_exit_indices: EXITS[i],
        })
    }

    pub fn source_room(&self, map: u32) -> Option<BlackCrow522SourceRoom> {
        let index = self.maps.iter().position(|&m| m == map)?;
        self.source_room_by_index(u8::try_from(index).ok()?)
    }
}
