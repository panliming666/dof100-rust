using System.Reflection;
using System.Text.Json;
using FreshRoot;

// Read-only source observations for the lawful Gate 32 ordinary maps.
// This does not admit a character to a dungeon or grant an item.
internal static class NativeGate32CatalogOracle
{
    private const string SourceCommit = "68d38fbd5e2a26e6cbef6a500325a27299ddac1f";
    private const uint Town = 22, Area = 2;
    private const uint GateQuest = 3779;

    private static object Check(uint dungeon, int level, bool completed, uint town, uint area, byte difficulty, bool owner)
    {
        var state = JsonSerializer.Serialize(new { completed_quests = completed ? new uint[] { GateQuest } : Array.Empty<uint>() });
        var row = new CharRow(1, "gate32-owner", 0, "gate32", level, 9, state);
        var session = new GameSession { Selected = row, Account = owner ? row.AccountId : "other-owner", Town = town, Area = area };
        var door = StoryEntry.ForSelection(row, dungeon) ?? throw new InvalidDataException("Gate 32 door missing.");
        string? denial = StoryEntry.Check(session, door, 1, difficulty);
        string? feedback = denial == null ? null : (string?)typeof(GameServer)
            .GetMethod("ExplainStoryGate", BindingFlags.Static | BindingFlags.NonPublic)!
            .Invoke(null,[session,door,denial]);
        return new { Dungeon = dungeon, Level = level, Completed = completed, Town = town, Area = area,
            Difficulty = difficulty, Owner = owner, Denial = denial, Feedback = feedback };
    }

    private static object Read(uint dungeon, uint[] powerCodes)
    {
        var gate = StoryEntry.At(Town, Area) ?? throw new InvalidDataException("Gate 32 missing.");
        var door = StoryEntry.ForSelection(null, dungeon) ?? throw new InvalidDataException("Gate 32 ordinary door missing.");
        if (gate.Id != 32 || gate.Finished != GateQuest || door.Gate != gate.Id)
            throw new InvalidDataException("Gate 32 source changed.");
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
        Console.WriteLine("CSHARP_GATE32_MAP " + JsonSerializer.Serialize(new {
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
        string directory=Path.GetDirectoryName(Path.GetFullPath(output))!;
        var activities=new ActivityControl(Path.Combine(directory,"gate32-eligibility"));
        var auto=new List<object>();
        foreach(uint dungeon in new uint[]{190,191,192,193,194})
        foreach(var (level,done,wanted) in new (int,uint[],uint[])[]{
            (84,[3779],[]),(85,[3779],[13053]),(86,[3779],[13053]),
            (87,[3779],[13053]),(87,[3779,3944],[])
        })
        {
            var state=JsonSerializer.Serialize(new{completed_quests=done,accepted_quests=Array.Empty<uint>()});
            var row=new CharRow(1,"gate32-owner",0,"gate32",level,9,state);
            var actual=EpicQuests.OnEntry(row,dungeon,4,activities).ToArray();
            if(!actual.SequenceEqual(wanted))
                throw new InvalidDataException($"Unexpected Gate32 automatic quest source {dungeon}/{level}.");
            auto.Add(new{Dungeon=dungeon,Level=level,Completed=done,Actual=actual});
        }
        var data=new { Schema=1,SourceCommit,Town,Area, AutoEntry=auto, Maps = new[] {
            Read(190,[68001u]),Read(191,[68002u]),Read(192,[68003u]),Read(193,[68004u]),Read(194,[68005u])
        }};
        File.WriteAllBytes(output,JsonSerializer.SerializeToUtf8Bytes(data));
        foreach(uint dungeon in new uint[]{190,191,192,193,194})
        {
            File.WriteAllBytes(Path.Combine(directory,$"ordinary{dungeon}-source-catalog.json"),
                JsonSerializer.SerializeToUtf8Bytes(NativeOrdinaryCatalogOracle.MapGate32(dungeon)));
            File.WriteAllBytes(Path.Combine(directory,$"ordinary{dungeon}-loot-tapes.json"),
                JsonSerializer.SerializeToUtf8Bytes(NativeOrdinaryThreeCombatOracle.Gate32LootTapes(dungeon)));
        }
        Console.WriteLine("CSHARP_GATE32_CATALOG_PASS maps=5 admission-checks=45 auto-entry-checks=25 original-source=true read-only=true");
    }
}
