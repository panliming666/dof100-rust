use dof100_content_reference::{
    REFERENCE_SOURCE_VERSION,
    guild_dungeon_summary::{
        GuildDungeonSummary, ReferenceRoomMarker, guild_dungeon_source_rows,
        guild_dungeon_source_summary,
    },
};
use std::collections::BTreeSet;

#[test]
fn exact_eight_source_summaries() {
    assert_eq!(REFERENCE_SOURCE_VERSION, "100CN 1.2");
    let expected = [
        (8500, 0, 10, (33900, 1, 5), (33907, 1, 0)),
        (8500, 1, 7, (33911, 4, 2), (33910, 0, 0)),
        (8500, 2, 7, (33918, 0, 2), (33917, 4, 0)),
        (8503, 0, 5, (33930, 4, 0), (33934, 0, 0)),
        (8504, 0, 5, (33940, 0, 0), (33944, 4, 0)),
        (8505, 0, 6, (33950, 0, 5), (33954, 0, 0)),
        (8507, 0, 5, (33970, 3, 1), (33974, 0, 0)),
        (8508, 0, 10, (33980, 1, 3), (33981, 1, 0)),
    ];
    let rows = guild_dungeon_source_rows();
    assert_eq!(rows.len(), expected.len());
    for (&actual, (dungeon, maze, room_count, first, boss)) in rows.iter().zip(expected) {
        let (map, x, y) = first;
        let first_marker = ReferenceRoomMarker { map, x, y };
        let (map, x, y) = boss;
        let boss_marker = ReferenceRoomMarker { map, x, y };
        let wanted = GuildDungeonSummary {
            dungeon,
            maze,
            room_count,
            first_marker,
            boss_marker,
        };
        assert_eq!(actual, wanted);
        assert_eq!(guild_dungeon_source_summary(dungeon, maze), Some(wanted));
    }
}

#[test]
fn unique_source_keys_and_aggregate_counts() {
    let rows = guild_dungeon_source_rows();
    let keys: BTreeSet<_> = rows.iter().map(|row| (row.dungeon, row.maze)).collect();
    let dungeons: BTreeSet<_> = rows.iter().map(|row| row.dungeon).collect();
    assert_eq!(keys.len(), 8);
    assert_eq!(dungeons.len(), 6);
    assert_eq!(
        rows.iter()
            .map(|row| u16::from(row.room_count))
            .sum::<u16>(),
        55
    );
}

#[test]
fn unknown_or_wrong_maze_does_not_fall_back() {
    for (dungeon, maze) in [
        (0, 0),
        (8499, 0),
        (8500, 3),
        (8501, 0),
        (8502, 0),
        (8503, 1),
        (8508, 1),
        (8509, 0),
        (u16::MAX, u8::MAX),
    ] {
        assert_eq!(guild_dungeon_source_summary(dungeon, maze), None);
    }
}
