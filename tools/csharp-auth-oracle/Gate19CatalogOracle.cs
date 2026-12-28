using System.Reflection;
using System.Text.Json;
using FreshRoot;

// Read-only source observations for the lawful Gate 19 ordinary maps.
// This does not admit a character to a dungeon or grant an item.
internal static class NativeGate19CatalogOracle
{
    private const string SourceCommit = "68d38fbd5e2a26e6cbef6a500325a27299ddac1f";
    private const uint Town = 14, Area = 2;
    private const uint GateQuest = 3697;

    private static object Check(uint dungeon, int level, bool completed, uint town, uint area, byte difficulty, bool owner)
    {
        var state = JsonSerializer.Serialize(new { completed_quests = completed ? new uint[] { GateQuest } : Array.Empty<uint>() });
        var row = new CharRow(1, "gate19-owner", 0, "gate19", level, 9, state);
        var session = new GameSession { Selected = row, Account = owner ? row.AccountId : "other-owner", Town = town, Area = area };
        var door = StoryEntry.ForSelection(row, dungeon) ?? throw new InvalidDataException("Gate 19 door missing.");
        string? denial = StoryEntry.Check(session, door, 1, difficulty);
        string? feedback = denial == null ? null : (string?)typeof(GameServer)
            .GetMethod("ExplainStoryGate", BindingFlags.Static | BindingFlags.NonPublic)!
            .Invoke(null,[session,door,denial]);
        return new { Dungeon = dungeon, Level = level, Completed = completed, Town = town, Area = area,
            Difficulty = difficulty, Owner = owner, Denial = denial, Feedback = feedback };
    }

    private static object Read(uint dungeon, uint[] powerCodes)
    {
        var gate = StoryEntry.At(Town, Area) ?? throw new InvalidDataException("Gate 19 missing.");
        var door = StoryEntry.ForSelection(null, dungeon) ?? throw new InvalidDataException("Gate 19 ordinary door missing.");
        if (gate.Id != 19 || gate.Finished != GateQuest || door.Gate != gate.Id)
            throw new InvalidDataException("Gate 19 source changed.");
        var powerCount = typeof(GameServer).GetMethod("PowerObjectCount", BindingFlags.Static | BindingFlags.NonPublic)
            ?? throw new InvalidDataException("Source object count missing.");
        var maps = Packets.DungeonRooms(dungeon).Select((map, index) =>
        {
            bool known = Packets.TryOrdinaryRoomCoordinates(dungeon, index, map, out var x, out var y);
            var resolved = known ? Packets.RoomAt(dungeon, x, y) : (0u, -1);
            var actors = Packets.BaseRoomMonsters(map).Select(actor => new {
                Id = actor.Item1, Code = actor.Item2, Level = actor.Item3, Kind = actor.Item4,
                Special = actor.Item5, Friend = Packets.IsExtendedFriend(map, actor.Item1),
                Boss = Packets.RoomBossPlacement(map, actor.Item1, actor.Item2, actor.Item4)
            }).ToArray();
            var power = powerCodes.Select(code => new {
                Code = code, Count = (int)(powerCount.Invoke(null, [dungeon, map, code])
                    ?? throw new InvalidDataException("Source power count missing."))
            }).Where(objectType => objectType.Count > 0).ToArray();
            return new { Map = map, Index = index, X = x, Y = y, KnownCoordinates = known,
                ResolvedMap = resolved.Item1, ResolvedIndex = resolved.Item2, MonsterCount = Packets.RoomMonsterCount(map),
                Boss = Packets.IsBossRoom(map), Actors = actors, Power = power };
        }).ToArray();
        int minimum = Math.Max(gate.Level, door.Level);
        var checks = new List<object> {
            Check(dungeon, minimum, true, Town, Area, 0, false),
            Check(dungeon, minimum, true, 38, 2, 0, true),
            Check(dungeon, minimum - 1, true, Town, Area, 0, true),
            Check(dungeon, minimum, false, Town, Area, 0, true)
        };
        for (byte difficulty = 0; difficulty <= 4; difficulty++)
            checks.Add(Check(dungeon, minimum, true, Town, Area, difficulty, true));

        var result = new { Dungeon = dungeon, Gate = gate, Door = door, EntryRule = EpicQuests.DungeonEntry(dungeon),
            FirstMap = Packets.DungeonFirstRoom(dungeon), ExperienceLevel = Packets.ExperienceDungeonLevel(dungeon),
            Rooms = maps, Checks = checks };
        Console.WriteLine("CSHARP_GATE19_MAP " + JsonSerializer.Serialize(new {
            Dungeon = dungeon, Gate = gate, Door = door, EntryRule = EpicQuests.DungeonEntry(dungeon),
            FirstMap = Packets.DungeonFirstRoom(dungeon), ExperienceLevel = Packets.ExperienceDungeonLevel(dungeon),
            Rooms = maps.Select(m => new { m.Map, m.Index, m.X, m.Y, m.KnownCoordinates, m.ResolvedMap, m.ResolvedIndex, m.MonsterCount, m.Boss,
                Levels = m.Actors.Select(a => a.Level).Distinct().Order().ToArray(),
                Kinds = m.Actors.Select(a => a.Kind).Distinct().Order().ToArray(),
                Special = m.Actors.Count(a => a.Special != 0), Friends = m.Actors.Count(a => a.Friend), m.Power }).ToArray(),
            Checks = checks
        }));
        return result;
    }

    internal static void Export(string output)
    {
        var data = new { Schema = 1, SourceCommit, Town, Area, Maps = new [] {
            Read(101, [11230u, 11231u]), Read(102, [16111u, 16112u])
        }};
        File.WriteAllBytes(output, JsonSerializer.SerializeToUtf8Bytes(data));
        string directory = Path.GetDirectoryName(Path.GetFullPath(output))!;
        foreach(uint dungeon in new uint[]{101,102})
        {
            File.WriteAllBytes(Path.Combine(directory,$"ordinary{dungeon}-source-catalog.json"),
                JsonSerializer.SerializeToUtf8Bytes(NativeOrdinaryCatalogOracle.MapGate19(dungeon)));
            File.WriteAllBytes(Path.Combine(directory,$"ordinary{dungeon}-loot-tapes.json"),
                JsonSerializer.SerializeToUtf8Bytes(NativeOrdinaryThreeCombatOracle.Gate19LootTapes(dungeon)));
        }
        Console.WriteLine("CSHARP_GATE19_CATALOG_PASS maps=2 admission-checks=18 original-source=true read-only=true");
    }

    internal static void ExportExtended(string output)
    {
        var data = new { Schema = 1, SourceCommit, Town, Area, Maps = new [] {
            Read(103, [15102u,15103u]), Read(104, [10673u,10674u])
        }};
        File.WriteAllBytes(output,JsonSerializer.SerializeToUtf8Bytes(data));
        string directory=Path.GetDirectoryName(Path.GetFullPath(output))!;
        foreach(uint dungeon in new uint[]{103,104})
        {
            File.WriteAllBytes(Path.Combine(directory,$"ordinary{dungeon}-source-catalog.json"),
                JsonSerializer.SerializeToUtf8Bytes(NativeOrdinaryCatalogOracle.MapGate19(dungeon)));
            File.WriteAllBytes(Path.Combine(directory,$"ordinary{dungeon}-loot-tapes.json"),
                JsonSerializer.SerializeToUtf8Bytes(NativeOrdinaryThreeCombatOracle.Gate19LootTapes(dungeon)));
        }
        Console.WriteLine("CSHARP_GATE19_EXTENDED_CATALOG_PASS maps=2 admission-checks=18 original-source=true read-only=true");
    }
}
