// Fixed public C# source metadata for the two distinct ordinary Sky Castle
// story layouts. No session, request, database, player state, or gameplay
// event. No wire bodies; the static resource goes only to a new private file.
using System.Collections;
using System.Reflection;
using System.Text.Json;
using FreshRoot;
using static FreshRoot.SirocoQuestChain;

internal static class SkyCastleStoryResource
{
    private const string Pin = "68d38fbd5e2a26e6cbef6a500325a27299ddac1f";
    private const BindingFlags StaticPrivate = BindingFlags.Static | BindingFlags.NonPublic;

    private static void Need(bool value)
    {
        if (!value) throw new InvalidDataException();
    }

    private static T Property<T>(object source, string name) =>
        (T)source.GetType().GetProperty(name)!.GetValue(source)!;

    private sealed record Actor(uint Id, uint Code, int Level, int Kind, int Special, bool Friend, bool Boss);
    private sealed record MapObservation(
        uint Map, byte X, byte Y, int DoorMask, uint[] Neighbors,
        int EnemyCount, bool BossRoom, Actor[] Actors);
    private sealed record LayoutObservation(
        uint Quest, uint Dungeon, int MinimumLevel, uint[] Previous,
        byte Maze, uint First, uint Boss, uint Target, MapObservation[] Maps);

    public static int Main(string[] args)
    {
        string phase = "source-pin";
        try
        {
            Need(args.Length == 1 && Environment.GetEnvironmentVariable("SOURCE_COMMIT") == Pin);
            phase = "source-catalog";
            // Read only the same original frozen public quest and door tables.
            var lazy = typeof(QuestCatalog).GetField("ById", StaticPrivate)!.GetValue(null)!;
            var quests = Property<IDictionary>(lazy, "Value");
            var doors = (IDictionary)typeof(StoryRouteDoors).GetField("Doors", StaticPrivate)!.GetValue(null)!;
            var layered = (IDictionary)typeof(StoryRouteDoors).GetField("LayeredDoors", StaticPrivate)!.GetValue(null)!;
            var result = new List<LayoutObservation>();
            foreach (var (quest, maze, count) in new (uint,byte,int)[] { (3163,2,9), (3164,3,7) })
            {
                phase = "source-route";
                var originalQuest = quests[quest]!;
                int min = Property<int>(originalQuest,"Min");
                uint[] previous = Property<uint[]>(originalQuest,"Previous");
                Need(min == 17 && previous.SequenceEqual(new uint[] { quest-1 }) &&
                    Property<string>(originalQuest,"Grade") == "`[epic]`" &&
                    !Property<bool>(originalQuest,"EventOnly") &&
                    !Property<bool>(originalQuest,"AccountWide") &&
                    Property<ushort>(originalQuest,"Event") == 0);
                var route = SirocoQuestChain.ForQuest(quest)!;
                Need(route.Quest == quest && route.Dungeon == 11 && route.Maze == maze &&
                    !route.Secondary && route.Target == route.Boss &&
                    route.Rooms.Length == count && route.Rooms[0].Id == route.First &&
                    route.Rooms.All(room => !room.Layer));
                var source = route.Rooms;
                Need(source.Select(room => room.Id).Distinct().Count() == count &&
                    source.Select(room => (room.X,room.Y)).Distinct().Count() == count);
                var key = (quest,11u);
                Need(doors.Contains(key) && !layered.Contains(key));
                var grid = (string[])doors[key]!;
                Need(grid.Length > 0 && grid.All(line => line.Length > 0 &&
                    line.All(value => value is >= 'A' and <= 'P')));
                int mask(Room room) => room.Y < grid.Length && room.X < grid[room.Y].Length
                    ? grid[room.Y][room.X]-'A' : 0;
                bool linked(Room here, Room next)
                {
                    int outgoing = (next.X-here.X,next.Y-here.Y) switch
                    {
                        (1,0) => 1, (0,-1) => 2, (-1,0) => 4, (0,1) => 8, _ => 0
                    };
                    int incoming = (outgoing >> 2) | ((outgoing & 3) << 2);
                    return (mask(here) & outgoing) != 0 && (mask(next) & incoming) != 0;
                }
                phase = "source-actors";
                var maps = source.Select(room =>
                {
                    var actors = Packets.BaseRoomMonsters(room.Id).Select(m => new Actor(
                        m.Item1,m.Item2,m.Item3,m.Item4,m.Item5,
                        Packets.IsExtendedFriend(room.Id,m.Item1),
                        Packets.RoomBossPlacement(room.Id,m.Item1,m.Item2,m.Item4)
                    )).ToArray();
                    int enemies = Packets.RoomMonsterCount(room.Id);
                    Need(actors.Select(actor=>actor.Id).Distinct().Count() == actors.Length &&
                        enemies >= 0 && enemies <= actors.Length);
                    return new MapObservation(room.Id,room.X,room.Y,mask(room),
                        source.Where(next=>linked(room,next)).Select(next=>next.Id).ToArray(),
                        enemies,Packets.IsBossRoom(room.Id),actors);
                }).ToArray();
                phase = "source-connectivity";
                var visited = new HashSet<uint>();
                var pending = new Queue<uint>();
                pending.Enqueue(route.First);
                while (pending.TryDequeue(out uint current))
                {
                    if (!visited.Add(current)) continue;
                    var room = maps.Single(map=>map.Map==current);
                    foreach (uint next in room.Neighbors) pending.Enqueue(next);
                }
                Need(visited.Count == count && visited.Contains(route.Target) &&
                    maps.Single(map=>map.Map==route.Target).EnemyCount > 0 &&
                    maps.All(map=>map.Neighbors.All(next=>maps.Single(other=>other.Map==next).Neighbors.Contains(map.Map))));
                result.Add(new LayoutObservation(quest,11,min,previous,maze,route.First,route.Boss,route.Target,maps));
            }
            phase = "distinct-layouts";
            Need(result.Count == 2 && result[0].First != result[1].First &&
                result[0].Target != result[1].Target &&
                result[0].Maps.Select(map=>map.Map).Intersect(result[1].Maps.Select(map=>map.Map)).Count()==0);
            phase = "private-output";
            using var target = new FileStream(Path.GetFullPath(args[0]),FileMode.CreateNew,FileAccess.Write,FileShare.None);
            JsonSerializer.Serialize(target,new { Schema=1, SourceCommit=Pin, Dungeon=11, Layouts=result });
            Console.WriteLine("CSHARP_SKY_CASTLE_STORY_RESOURCE_PASS layouts=2 rooms=16");
            return 0;
        }
        catch
        {
            Console.Error.WriteLine("CSHARP_SKY_CASTLE_STORY_RESOURCE_FAIL phase="+phase);
            return 1;
        }
    }
}
