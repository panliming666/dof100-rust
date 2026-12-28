// Only the fixed public-source ordinary 3147 room resource. The original
// source serializer runs in-process; no role, session, transport, database
// or gameplay event is created. The complete output goes only to the
// explicitly selected private file, never stdout.
using System.Security.Cryptography;
using System.Text.Json;
using FreshRoot;

internal static class StoryRoomResource
{
    private const string Pin = "68d38fbd5e2a26e6cbef6a500325a27299ddac1f";
    private const string ObservationPin = "d0b14409757a079305d3b1e7c26ed0dc4caccf8ea0ef046ecbf75639c03e9d03";
    private const string CombatPin = "cb82a2138d8ba1885fc6952329947cb4b7a81daf97ef7549ddb6d553816f1ee7";

    private static void Need(bool value)
    {
        if (!value) throw new InvalidDataException();
    }

    private static string Digest(byte[] bytes) =>
        Convert.ToHexString(SHA256.HashData(bytes)).ToLowerInvariant();

    private static JsonDocument ReadPinned(string path,string hash,int length)
    {
        byte[] bytes = File.ReadAllBytes(Path.GetFullPath(path));
        Need(bytes.Length == length && Digest(bytes) == hash);
        return JsonDocument.Parse(bytes);
    }

    public static int Main(string[] args)
    {
        string phase = "source-pin";
        try
        {
            Need(args.Length == 3 && Environment.GetEnvironmentVariable("SOURCE_COMMIT") == Pin);
            phase = "source-observations";
            using var observationDoc = ReadPinned(args[0],ObservationPin,1592);
            using var combatDoc = ReadPinned(args[1],CombatPin,19133);
            var observation = observationDoc.RootElement;
            var combat = combatDoc.RootElement;
            Need(observation.GetProperty("SourceCommit").GetString() == Pin &&
                combat.GetProperty("SourceCommit").GetString() == Pin &&
                observation.GetProperty("Quest").GetUInt32() == 3147 &&
                combat.GetProperty("Quest").GetUInt32() == 3147 &&
                observation.GetProperty("Dungeon").GetUInt32() == 6 &&
                combat.GetProperty("Dungeon").GetUInt32() == 6);
            phase = "source-route";
            var route = SirocoQuestChain.ForQuest(3147)!;
            Need(route.Quest == 3147 && route.Dungeon == 6 && route.Maze == 1 &&
                route.Target == route.Boss && route.Rooms.Length == 6 &&
                route.Rooms.All(r => !r.Layer) &&
                observation.GetProperty("First").GetUInt32() == route.First &&
                observation.GetProperty("Target").GetUInt32() == route.Target);
            var observedRooms = observation.GetProperty("Rooms").EnumerateArray().ToArray();
            Need(observedRooms.Length == route.Rooms.Length);
            var originalEnemyPlacements = combat.GetProperty("Placements").EnumerateArray().Select(p => (
                Map:p.GetProperty("Map").GetUInt32(), Actor:p.GetProperty("Actor").GetUInt16(),
                Monster:p.GetProperty("Monster").GetUInt32(), Level:p.GetProperty("Level").GetByte(),
                Kind:p.GetProperty("Kind").GetByte()
            )).ToHashSet();
            Need(originalEnemyPlacements.Count == 39);
            var verifiedEnemyPlacements = new HashSet<(uint Map,ushort Actor,uint Monster,byte Level,byte Kind)>();
            phase = "original-room-resource";
            var maps = route.Rooms.Select((room,index) => {
                var observed = observedRooms[index];
                Need(observed.GetProperty("Map").GetUInt32() == room.Id &&
                    observed.GetProperty("X").GetByte() == room.X &&
                    observed.GetProperty("Y").GetByte() == room.Y);
                var actors = Packets.BaseRoomMonsters(room.Id).Select(m => new {
                    Id=m.Item1, Code=m.Item2, Level=m.Item3, Kind=m.Item4, Special=m.Item5,
                    Friend=Packets.IsExtendedFriend(room.Id,m.Item1),
                    Boss=Packets.RoomBossPlacement(room.Id,m.Item1,m.Item2,m.Item4)
                }).ToArray();
                Need(actors.Select(a=>a.Id).Distinct().Count() == actors.Length);
                foreach (var actor in actors.Where(a=>a.Special!=1&&!a.Friend))
                    Need(verifiedEnemyPlacements.Add((room.Id,actor.Id,actor.Code,actor.Level,actor.Kind)));
                byte[] body = Packets.StartMap(room.Id,523124044);
                int enemyCount = Packets.RoomMonsterCount(room.Id);
                Need(observed.GetProperty("EnemyCount").GetInt32() == enemyCount &&
                    observed.GetProperty("SourceActorRows").GetInt32() == actors.Length &&
                    observed.GetProperty("SerializedRoomBytes").GetInt32() == body.Length &&
                    observed.GetProperty("SerializedActorRows").GetInt32() == body[18] &&
                    Digest(body) == observed.GetProperty("SerializedRoomSha256").GetString());
                return new {
                    Map=room.Id, Body29=body, RoomMonsterCount=enemyCount,
                    BossRoom=Packets.IsBossRoom(room.Id), Actors=actors
                };
            }).ToArray();
            Need(verifiedEnemyPlacements.SetEquals(originalEnemyPlacements));
            phase = "private-output";
            using var target = new FileStream(Path.GetFullPath(args[2]),FileMode.CreateNew,FileAccess.Write,FileShare.None);
            JsonSerializer.Serialize(target,new {
                Schema=1,SourceCommit=Pin,Dungeon=6,Quest=3147,Maze=route.Maze,
                RoomObservationSha256=ObservationPin,CombatCatalogSha256=CombatPin,
                Layout=route,Grid=observation.GetProperty("Grid").Clone(),Maps=maps
            });
            Console.WriteLine("CSHARP_STORY3147_ROOM_RESOURCE_PASS rooms=6 actors=39");
            return 0;
        }
        catch
        {
            Console.Error.WriteLine("CSHARP_STORY3147_ROOM_RESOURCE_FAIL phase="+phase);
            return 1;
        }
    }
}
