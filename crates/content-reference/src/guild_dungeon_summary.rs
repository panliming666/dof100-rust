//! Small numeric summary of the 1.2 source's guild dungeon layouts.
//! Source: GuildDungeonCN.Pvf.cs, lines 124–141; SHA-256
//! aa3e9ff278d6834742f3d58d93394679327458f603ac572a766ccebd6aceb65e.
//! Markers and counts describe source rows, not traversal or entry rules.

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ReferenceRoomMarker {
    pub map: u16,
    pub x: u8,
    pub y: u8,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct GuildDungeonSummary {
    pub dungeon: u16,
    pub maze: u8,
    pub room_count: u8,
    pub first_marker: ReferenceRoomMarker,
    pub boss_marker: ReferenceRoomMarker,
}

const fn marker((map, x, y): (u16, u8, u8)) -> ReferenceRoomMarker {
    ReferenceRoomMarker { map, x, y }
}

const fn summary(
    dungeon: u16,
    maze: u8,
    room_count: u8,
    first: (u16, u8, u8),
    boss: (u16, u8, u8),
) -> GuildDungeonSummary {
    GuildDungeonSummary {
        dungeon,
        maze,
        room_count,
        first_marker: marker(first),
        boss_marker: marker(boss),
    }
}

const ROWS: [GuildDungeonSummary; 8] = [
    summary(8500, 0, 10, (33900, 1, 5), (33907, 1, 0)),
    summary(8500, 1, 7, (33911, 4, 2), (33910, 0, 0)),
    summary(8500, 2, 7, (33918, 0, 2), (33917, 4, 0)),
    summary(8503, 0, 5, (33930, 4, 0), (33934, 0, 0)),
    summary(8504, 0, 5, (33940, 0, 0), (33944, 4, 0)),
    summary(8505, 0, 6, (33950, 0, 5), (33954, 0, 0)),
    summary(8507, 0, 5, (33970, 3, 1), (33974, 0, 0)),
    summary(8508, 0, 10, (33980, 1, 3), (33981, 1, 0)),
];

/// Returns the eight observed source rows, not an exhaustive runtime catalog.
pub fn guild_dungeon_source_rows() -> &'static [GuildDungeonSummary] {
    &ROWS
}

/// Exact composite key lookup; an absent source row is not a fallback.
pub fn guild_dungeon_source_summary(dungeon: u16, maze: u8) -> Option<GuildDungeonSummary> {
    ROWS.iter()
        .copied()
        .find(|row| row.dungeon == dungeon && row.maze == maze)
}
