// Fixed public-source ordinary 3147 room observations. No session, actor
// event, database, network or player state is created. The original pure
// server room serializer is inspected for shape only; no wire body is saved.
using System.Collections;
using System.Reflection;
using System.Security.Cryptography;
using System.Text.Json;
using FreshRoot;
using static FreshRoot.SirocoQuestChain;

internal static class StoryRoomObservations
{
    private const string Pin = "68d38fbd5e2a26e6cbef6a500325a27299ddac1f";
    private const BindingFlags StaticPrivate = BindingFlags.Static | BindingFlags.NonPublic;

    private static void Need(bool value)
    {
        if (!value) throw new InvalidDataException();
    }

    public static int Main(string[] args)
    {
        string phase = "source-pin";
        try
        {
            Need(args.Length == 1 && Environment.GetEnvironmentVariable("SOURCE_COMMIT") == Pin);
            phase = "source-route";
            var route = SirocoQuestChain.ForQuest(3147)!;
            Need(route.Quest == 3147 && route.Dungeon == 6 && route.Maze == 1
                && route.Target == route.Boss && route.Rooms.Count() == 6
                && route.Rooms.First().Id == route.First && route.Rooms.All(r => !r.Layer));
            var source = route.Rooms.ToArray();
            Need(source.Select(r => r.Id).Distinct().Count() == source.Length &&
                source.Select(r => (r.X,r.Y)).Distinct().Count() == source.Length);
            var doors = (IDictionary)typeof(StoryRouteDoors).GetField("Doors",StaticPrivate)!.GetValue(null)!;
            var layered = (IDictionary)typeof(StoryRouteDoors).GetField("LayeredDoors",StaticPrivate)!.GetValue(null)!;
            var key = (3147u,6u);
            Need(doors.Contains(key) && !layered.Contains(key));
            var grid = (string[])doors[key]!;
            Need(grid.Length > 0 && grid.All(line => line.Length > 0 &&
                line.All(value => value is >= 'A' and <= 'P')));
            int mask(Room r) => r.Y < grid.Length && r.X < grid[r.Y].Length
                ? grid[r.Y][r.X] - 'A' : 0;
            bool linked(Room here, Room next)
            {
                int outgoing = (next.X-here.X,next.Y-here.Y) switch
                {
                    (1,0) => 1, (0,-1) => 2, (-1,0) => 4, (0,1) => 8, _ => 0
                };
                int incoming = (outgoing >> 2) | ((outgoing & 3) << 2);
                return (mask(here) & outgoing) != 0 && (mask(next) & incoming) != 0;
            }
            phase = "source-room-shapes";
            var rooms = source.Select(room => {
                // Identical static pure observation input as the existing
                // original ordinary catalog exporter. Never output its body.
                byte[] body = Packets.StartMap(room.Id,523124044);
                int enemyCount = Packets.RoomMonsterCount(room.Id);
                int sourceActorRows = Packets.BaseRoomMonsters(room.Id).Count();
                Need(sourceActorRows >= enemyCount && enemyCount > 0 && body.Length >= 23 &&
                    body.Length == 23 + 22 * body[18]);
                return new {
                    Map = room.Id, X = room.X, Y = room.Y, DoorMask = mask(room),
                    Neighbors = source.Where(next => linked(room,next)).Select(next => next.Id).ToArray(),
                    EnemyCount = enemyCount, SourceActorRows = sourceActorRows,
                    SerializedActorRows = (int)body[18], SerializedRoomBytes = body.Length,
                    SerializedRoomSha256 = Convert.ToHexString(SHA256.HashData(body)).ToLowerInvariant()
                };
            }).ToArray();
            Need(rooms.Sum(r => r.EnemyCount) == 39 && rooms.Sum(r => r.Neighbors.Length) == 10 &&
                rooms.All(r => r.Neighbors.Length is 1 or 2));
            phase = "private-output";
            using var target = new FileStream(Path.GetFullPath(args[0]),FileMode.CreateNew,FileAccess.Write,FileShare.None);
            JsonSerializer.Serialize(target,new {
                Schema = 1, SourceCommit = Pin, Quest = 3147, Dungeon = 6, Maze = route.Maze,
                First = route.First, Target = route.Target, Grid = grid, Rooms = rooms
            });
            Console.WriteLine("CSHARP_STORY3147_ROOM_OBSERVATION_PASS rooms=6 actors=39 directed-links=10");
            return 0;
        }
        catch
        {
            Console.Error.WriteLine("CSHARP_STORY3147_ROOM_OBSERVATION_FAIL phase=" + phase);
            return 1;
        }
    }
}
