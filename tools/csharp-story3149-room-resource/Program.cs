// Only the fixed public-source ordinary 3149 room resource. The original
// source serializer runs in-process; no role, session, transport, database
// or gameplay event is created. The complete output goes only to the
// explicitly selected private file, never stdout.
using System.Security.Cryptography;
using System.Text.Json;
using FreshRoot;

internal static class StoryRoomResource
{
    private const string Pin = "68d38fbd5e2a26e6cbef6a500325a27299ddac1f";
    private const string CombatPin = "74b428e4dd4c4e9aa97231ff51c25aacd25532331c3e09efdf97b61f54b11cf1";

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
            Need(args.Length == 2 && Environment.GetEnvironmentVariable("SOURCE_COMMIT") == Pin);
            phase = "source-observations";
            using var combatDoc = ReadPinned(args[0],CombatPin,26429);
            var combat = combatDoc.RootElement;
            Need(combat.GetProperty("SourceCommit").GetString() == Pin &&
                combat.GetProperty("Quest").GetUInt32() == 3149 &&
                combat.GetProperty("Dungeon").GetUInt32() == 7);
            phase = "source-route";
            var route = SirocoQuestChain.ForQuest(3149)!;
            Need(route.Quest == 3149 && route.Dungeon == 7 && route.Maze == 1 &&
                route.Target == route.Boss && route.Rooms.Length == 6 &&
                route.Rooms.All(r => !r.Layer) &&
                JsonElement.DeepEquals(JsonSerializer.SerializeToElement(route),combat.GetProperty("Layout")));
            var observedRooms = combat.GetProperty("RoomObservations").EnumerateArray().ToArray();
            Need(observedRooms.Length == route.Rooms.Length);
            var originalEnemyPlacements = combat.GetProperty("Placements").EnumerateArray().Select(p => (
                Map:p.GetProperty("Map").GetUInt32(), Actor:p.GetProperty("Actor").GetUInt16(),
                Monster:p.GetProperty("Monster").GetUInt32(), Level:p.GetProperty("Level").GetByte(),
                Kind:p.GetProperty("Kind").GetByte()
            )).ToHashSet();
            Need(originalEnemyPlacements.Count == 31);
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
                // Original target contains one non-enemy display friend in addition
                // to the actual target enemy. No event or gameplay is constructed.
                Need(enemyCount>0 && actors.Length==enemyCount+(room.Id==route.Target?1:0));
                if(room.Id==route.Target)Need(actors.Count(a=>a.Special==1||a.Friend)==1);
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
            using var target = new FileStream(Path.GetFullPath(args[1]),FileMode.CreateNew,FileAccess.Write,FileShare.None);
            JsonSerializer.Serialize(target,new {
                Schema=1,SourceCommit=Pin,Dungeon=7,Quest=3149,Maze=route.Maze,
                CombatCatalogSha256=CombatPin,
                Layout=route,Grid=combat.GetProperty("Grid").Clone(),Maps=maps
            });
            Console.WriteLine("CSHARP_STORY3149_ROOM_RESOURCE_PASS rooms=6 actors=31 target-passive=1");
            return 0;
        }
        catch
        {
            Console.Error.WriteLine("CSHARP_STORY3149_ROOM_RESOURCE_FAIL phase="+phase);
            return 1;
        }
    }
}
