// Read-only observations of the eight actual ordinary Sky Castle base rooms.
// No GameSession, character, transport, SQL, wire body or gameplay event is
// constructed. The 7984 secondary layout and both dungeon-11 story layouts
// are deliberately excluded. The result is a static resource, not entry proof.
using System.Text.Json;
using FreshRoot;

internal static class SkyCastleBaseRoomResource
{
    private const string Pin = "68d38fbd5e2a26e6cbef6a500325a27299ddac1f";
    private const uint Dungeon = 10;

    private static void Need(bool value)
    {
        if (!value) throw new InvalidDataException();
    }

    private sealed record Actor(uint Id,uint Code,int Level,int Kind,int Special,bool Friend,bool Boss);
    private sealed record Cell(uint Map,int Index,byte X,byte Y,int EnemyCount,bool BossRoom,Actor[] Actors);
    private sealed record Room(Cell Cell,uint[] Neighbors);

    public static int Main(string[] args)
    {
        string phase = "source-pin";
        try
        {
            Need(args.Length == 1 && Environment.GetEnvironmentVariable("SOURCE_COMMIT") == Pin);
            phase = "source-directory";
            using var original = typeof(SkyCastleBaseRoomResource).Assembly.GetManifestResourceStream("FrozenOrdinaryDirectory")!;
            using var observed = JsonDocument.Parse(original);
            var directory = observed.RootElement;
            Need(directory.GetProperty("Schema").GetInt32()==1 &&
                directory.GetProperty("SourceCommit").GetString()==Pin);
            var known = directory.GetProperty("Entries").EnumerateArray().Single(row=>row.GetProperty("Dungeon").GetUInt32()==Dungeon);
            var sourceGate = StoryEntry.At(40,7);
            var knownGate = directory.GetProperty("Gates").EnumerateArray().Single(row=>
                row.GetProperty("Town").GetUInt32()==40 && row.GetProperty("Area").GetUInt32()==7).GetProperty("Gate");
            Need(sourceGate!=null && JsonElement.DeepEquals(knownGate,JsonSerializer.SerializeToElement(sourceGate))
                && knownGate.GetProperty("Id").GetUInt32()==185 &&
                knownGate.GetProperty("Level").GetInt32()==17 &&
                knownGate.GetProperty("Finished").GetUInt32()==3161 &&
                StoryEntry.ForSelection(null,Dungeon)==null &&
                SpecialDungeons.Find(Dungeon)==null && !TutorialCatalog.IsTutorial(Dungeon) &&
                !StoryEntry.FreeEntry(Dungeon) && !StoryEntry.NoCombatExp(Dungeon) && !StoryEntry.NoResultCard(Dungeon));
            // The special SkyCastleEntryReason is a separate current-role
            // gate: this tool does not call it with an artificial role.
            phase = "base-scope";
            var sourceMaps = Packets.DungeonRooms(Dungeon);
            uint first = Packets.DungeonFirstRoom(Dungeon);
            var baseCells = known.GetProperty("BaseCells").EnumerateArray().ToArray();
            Need(sourceMaps.Length==8 && sourceMaps.Distinct().Count()==8 && baseCells.Length==8 &&
                first==known.GetProperty("FirstMap").GetUInt32());
            var story = SirocoQuestChain.Layouts.Value.Where(route=>route.Dungeon==Dungeon).ToArray();
            Need(story.Length==1 && story[0].Quest==7984 && story[0].Secondary &&
                !sourceMaps.Intersect(story[0].Rooms.Select(room=>room.Id)).Any());
            var otherStories = SirocoQuestChain.Layouts.Value.Where(route=>route.Dungeon==11&&route.Quest is 3163 or 3164).ToArray();
            Need(otherStories.Length==2 &&
                !sourceMaps.Intersect(otherStories.SelectMany(route=>route.Rooms.Select(room=>room.Id))).Any());
            phase = "source-actors";
            var cells = sourceMaps.Select((map,index)=>{
                var expected = baseCells[index];
                Need(Packets.TryOrdinaryRoomCoordinates(Dungeon,index,map,out byte x,out byte y));
                var resolved = Packets.RoomAt(Dungeon,x,y);
                Need(resolved.MapId==map && resolved.Index==index &&
                    expected.GetProperty("Id").GetUInt32()==map &&
                    expected.GetProperty("Index").GetInt32()==index &&
                    expected.GetProperty("X").GetByte()==x && expected.GetProperty("Y").GetByte()==y &&
                    expected.GetProperty("KnownCoordinates").GetBoolean() &&
                    expected.GetProperty("ResolvedMap").GetUInt32()==map &&
                    expected.GetProperty("ResolvedIndex").GetInt32()==index);
                var actors = Packets.BaseRoomMonsters(map).Select(m=>new Actor(m.Item1,m.Item2,m.Item3,m.Item4,m.Item5,
                    Packets.IsExtendedFriend(map,m.Item1),Packets.RoomBossPlacement(map,m.Item1,m.Item2,m.Item4))).ToArray();
                int enemies = Packets.RoomMonsterCount(map);
                bool boss = Packets.IsBossRoom(map);
                Need(actors.Select(actor=>actor.Id).Distinct().Count()==actors.Length &&
                    enemies==actors.Count(actor=>!actor.Friend&&actor.Special!=1) &&
                    enemies==expected.GetProperty("MonsterCount").GetInt32() &&
                    boss==expected.GetProperty("Boss").GetBoolean());
                return new Cell(map,index,x,y,enemies,boss,actors);
            }).ToArray();
            Need(cells.Select(cell=>(cell.X,cell.Y)).Distinct().Count()==cells.Length &&
                cells.Count(cell=>cell.BossRoom)==1 && cells.Any(cell=>cell.Map==first));
            phase = "source-adjacency";
            // Original GameServer.OrdinaryParty.cs OrdinaryAdjacent uses
            // these actual ordinary coordinates and Manhattan adjacency.
            // It does NOT use StoryRouteDoors for the base map.
            var rooms = cells.Select(here=>new Room(here,cells.Where(next=>
                Math.Abs(here.X-next.X)+Math.Abs(here.Y-next.Y)==1).Select(next=>next.Map).ToArray())).ToArray();
            var visited = new HashSet<uint>();
            var pending = new Queue<uint>();
            pending.Enqueue(first);
            while(pending.TryDequeue(out uint map))
            {
                if(!visited.Add(map))continue;
                foreach(uint next in rooms.Single(room=>room.Cell.Map==map).Neighbors)pending.Enqueue(next);
            }
            Need(visited.Count==rooms.Length && rooms.All(room=>room.Neighbors.All(next=>
                rooms.Single(other=>other.Cell.Map==next).Neighbors.Contains(room.Cell.Map))));
            phase = "source-experience";
            var experienceLevel=Packets.ExperienceDungeonLevel(Dungeon);
            var clear=Enumerable.Range(0,5).Select(difficulty=>Packets.ClearExpFor(Dungeon,1.0,difficulty)).ToArray();
            Need(JsonElement.DeepEquals(known.GetProperty("ExperienceLevel"),JsonSerializer.SerializeToElement(experienceLevel)) &&
                JsonElement.DeepEquals(known.GetProperty("ClearExperience"),JsonSerializer.SerializeToElement(clear)));
            phase="private-output";
            using var target = new FileStream(Path.GetFullPath(args[0]),FileMode.CreateNew,FileAccess.Write,FileShare.None);
            JsonSerializer.Serialize(target,new{
                Schema=1,SourceCommit=Pin,Dungeon,EntryKind="SkyCastleDedicatedOrdinary",
                Gate=sourceGate,FirstMap=first,ExperienceLevel=experienceLevel,ClearExperience=clear,
                Rooms=rooms
            });
            Console.WriteLine("CSHARP_SKY_CASTLE_BASE_ROOM_RESOURCE_PASS rooms=8");
            return 0;
        }
        catch
        {
            Console.Error.WriteLine("CSHARP_SKY_CASTLE_BASE_ROOM_RESOURCE_FAIL phase="+phase);
            return 1;
        }
    }
}
