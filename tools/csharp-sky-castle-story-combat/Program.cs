// Fixed-source static provider observations for the two distinct route-11
// stories. The existing pure provider probes inspect only whether the source
// provider is relevant; they never act on a session, account, store, or real
// gameplay draw. No packet or raw player data is produced.
using System.Collections;
using System.IO.Compression;
using System.Reflection;
using System.Security.Cryptography;
using System.Text.Json;
using FreshRoot;

internal static class SkyCastleStoryCombat
{
    private const string Pin = "68d38fbd5e2a26e6cbef6a500325a27299ddac1f";
    private const string RoomPin = "af5f7acb85731414f385276fca6ade68a5f16bdb9feb09be585f94024974c1f1";
    private const BindingFlags StaticPrivate = BindingFlags.Static | BindingFlags.NonPublic;

    private static void Need(bool value)
    {
        if (!value) throw new InvalidDataException();
    }

    private sealed record Placement(uint Map, ushort Actor, uint Monster, int Level, int Kind);

    // Synthetic boundaries are only for read-only provider proof. A provider
    // that performs a draw or emits an item is NOT silently dropped.
    private sealed class ProbeRandom(bool upper) : Random
    {
        public int Calls { get; private set; }
        public override int Next() { Calls++; return upper ? int.MaxValue - 1 : 0; }
        public override int Next(int maxValue) { Calls++; return upper && maxValue > 0 ? maxValue - 1 : 0; }
        public override int Next(int minValue, int maxValue) { Calls++; return upper && maxValue > minValue ? maxValue - 1 : minValue; }
        public override long NextInt64() { Calls++; return upper ? long.MaxValue - 1 : 0; }
        public override long NextInt64(long maxValue) { Calls++; return upper && maxValue > 0 ? maxValue - 1 : 0; }
        public override long NextInt64(long minValue, long maxValue) { Calls++; return upper && maxValue > minValue ? maxValue - 1 : minValue; }
        public override double NextDouble() { Calls++; return upper ? Math.BitDecrement(1.0) : 0; }
        public override void NextBytes(byte[] buffer) { Calls++; Array.Fill(buffer, upper ? byte.MaxValue : (byte)0); }
        public override void NextBytes(Span<byte> buffer) { Calls++; buffer.Fill(upper ? byte.MaxValue : (byte)0); }
    }

    private static bool ActiveProvider(Action<List<(long Item,long Count)>, Random> provider)
    {
        bool active = false;
        foreach (bool upper in new[] { false, true })
        {
            var rng = new ProbeRandom(upper);
            var loot = new List<(long Item,long Count)>();
            provider(loot, rng);
            active |= rng.Calls != 0 || loot.Count != 0;
        }
        return active;
    }

    private static object Level(
        uint dungeon, int level, Placement[] placements, JsonElement data,
        HashSet<uint> monsterEnabled, HashSet<uint> bookEnabled)
    {
        int[][] Matrix(string key) => data.GetProperty(key).Deserialize<int[][]>()!;
        var rates = Matrix("Rates").Single(r => r[0] <= level && r[1] >= level);
        var range = Matrix("Ranges")[level - 1];
        int min = Math.Max(1, level - range[1]), end = level + range[2];
        var gear = Matrix("Gear").Where(r => r[1] >= min && r[1] < end).ToArray();
        var stacks = Matrix("Stacks").Where(r => r[1] >= min && r[1] < end).ToArray();
        var materials = ((int Item, int Min, int Max, int Rate)[])typeof(DungeonRewards)
            .GetField("StoryMaterials", StaticPrivate)!.GetValue(null)!;
        var world = materials.Where(r => r.Min <= level && r.Max >= level)
            .Select(r => new { r.Item, r.Min, r.Max, r.Rate }).ToArray();
        var independent = (IDictionary)typeof(DungeonRewards)
            .GetField("IndependentByMonster", StaticPrivate)!.GetValue(null)!;
        var codes = placements.Select(x => x.Monster).Distinct().Order().ToArray();
        Need(codes.Where(monsterEnabled.Contains).All(code => independent.Contains(code)));
        var cards = codes.Where(monsterEnabled.Contains)
            .Select(code => new { Monster = code, Rows = JsonSerializer.SerializeToElement(independent[code]) }).ToArray();
        var bookSources = (IDictionary)typeof(DungeonRewards)
            .GetField("StoryBookSources", StaticPrivate)!.GetValue(null)!;
        var books = new List<object>();
        var poolIds = new HashSet<int>();
        foreach (uint code in codes.Where(bookEnabled.Contains))
        {
            Need(bookSources.Contains((false, code)));
            var rows = JsonSerializer.SerializeToElement(bookSources[(false, code)]);
            books.Add(new { Monster = code, Rows = rows });
            foreach (var row in rows.EnumerateArray()) poolIds.Add(row.GetProperty("Pool").GetInt32());
        }
        var allPools = (Array)typeof(DungeonRewards)
            .GetField("StoryBookPools", StaticPrivate)!.GetValue(null)!;
        var pools = poolIds.Order().Select(id =>
        {
            var pool = allPools.GetValue(id)!;
            return new {
                Id = id,
                Total = (int)pool.GetType().GetField("Item1")!.GetValue(pool)!,
                Choices = JsonSerializer.SerializeToElement(pool.GetType().GetField("Item2")!.GetValue(pool))
            };
        }).ToArray();
        var ids = gear.Select(r => (long)r[0]).Concat(stacks.Select(r => (long)r[0]))
            .Concat(world.Select(r => (long)r.Item))
            .Concat(cards.SelectMany(c => c.Rows.EnumerateArray().Select(row => row.GetProperty("Id").GetInt64())))
            .Concat(pools.SelectMany(p => p.Choices.EnumerateArray().Select(c => c.GetProperty("Item").GetInt64())))
            .Distinct().Order().ToArray();
        Need(ids.All(item => item > 0 && item <= int.MaxValue));
        var items = ids.Select(item => new {
            Item = item, Durability = RepairCatalog.MaxDurability(checked((int)item))
        }).ToArray();
        Need(items.All(item => item.Durability is >= 0 and <= ushort.MaxValue));
        var weight = typeof(DungeonRewards).GetMethod("CommonStackWeight", StaticPrivate)!;
        return new {
            Schema = 1, SourceCommit = Pin, Dungeon = dungeon, Level = level, Monsters = codes,
            StoryDropWithoutAccepted = false,
            Rules = new {
                Rates = rates, Rarity = data.GetProperty("Rarity").Deserialize<int[]>(),
                Type = data.GetProperty("Type").Deserialize<double[]>(),
                Difficulty = data.GetProperty("Difficulty").Deserialize<double[]>(),
                Party = data.GetProperty("Party").Deserialize<double[]>(),
                Gold = Matrix("Gold")[level - 1], Range = range, Gear = gear, Stacks = stacks
            },
            StackWeights = stacks.Select(r => new {
                Item = r[0], Weight = (int)weight.Invoke(null, [r[0]])!
            }).ToArray(),
            WorldMaterials = world, Independent = cards,
            Books = new { Sources = books, Pools = pools },
            Items = items
        };
    }

    public static int Main(string[] args)
    {
        string phase = "source-pin";
        try
        {
            Need(args.Length == 1 && Environment.GetEnvironmentVariable("SOURCE_COMMIT") == Pin);
            phase = "source-observations";
            using var input = typeof(SkyCastleStoryCombat).Assembly.GetManifestResourceStream("FrozenSkyCastleStoryRoom")!;
            using var buffer = new MemoryStream();
            input.CopyTo(buffer);
            byte[] bytes = buffer.ToArray();
            Need(bytes.Length == 13331 &&
                Convert.ToHexString(SHA256.HashData(bytes)).ToLowerInvariant() == RoomPin);
            using var observed = JsonDocument.Parse(bytes);
            var root = observed.RootElement;
            Need(root.GetProperty("Schema").GetInt32() == 1 &&
                root.GetProperty("SourceCommit").GetString() == Pin &&
                root.GetProperty("Dungeon").GetUInt32() == 11);
            var observations = root.GetProperty("Layouts").EnumerateArray().ToArray();
            Need(observations.Length == 2);
            phase = "public-source-rules";
            var storyDungeons=(Lazy<HashSet<uint>>)typeof(GameServer).GetField("StoryDungeonIds",StaticPrivate)!.GetValue(null)!;
            Need(storyDungeons.Value.Contains(11) && GmPanelRates.World==100 && GmPanelRates.Equipment==100);
            using var raw = typeof(DungeonRewards).Assembly.GetManifestResourceStream("FreshRoot.story-drops.json.gz")!;
            using var gzip = new GZipStream(raw, CompressionMode.Decompress);
            using var data = JsonDocument.Parse(gzip);
            var results = new List<object>();
            var allMaps = new HashSet<uint>();
            foreach (var (quest,maze,rooms,expectedActors) in new (uint,byte,int,int)[] { (3163,2,9,78), (3164,3,7,59) })
            {
                phase = "source-route";
                var route = SirocoQuestChain.ForQuest(quest)!;
                var frozen = observations.Single(o=>o.GetProperty("Quest").GetUInt32()==quest);
                Need(route.Quest == quest && route.Dungeon == 11 && route.Maze == maze &&
                    !route.Secondary && route.Target == route.Boss && route.Rooms.Length == rooms &&
                    route.Rooms.First().Id == route.First && route.Rooms.All(r=>!r.Layer) &&
                    frozen.GetProperty("Dungeon").GetUInt32() == 11 &&
                    frozen.GetProperty("Maze").GetByte() == maze &&
                    frozen.GetProperty("First").GetUInt32() == route.First &&
                    frozen.GetProperty("Target").GetUInt32() == route.Target);
                var maps = frozen.GetProperty("Maps").EnumerateArray().ToArray();
                Need(maps.Length == rooms);
                var placements = new List<Placement>();
                foreach (var (room,index) in route.Rooms.Select((room,index)=>(room,index)))
                {
                    var map = maps[index];
                    Need(allMaps.Add(room.Id) && map.GetProperty("Map").GetUInt32() == room.Id &&
                        map.GetProperty("X").GetByte() == room.X && map.GetProperty("Y").GetByte() == room.Y);
                    var source = Packets.BaseRoomMonsters(room.Id).Where(a=>a.Item5!=1&&!Packets.IsExtendedFriend(room.Id,a.Item1))
                        .Select(a=>new Placement(room.Id,a.Item1,a.Item2,a.Item3,a.Item4)).ToArray();
                    var expect = map.GetProperty("Actors").EnumerateArray().Where(a=>!a.GetProperty("Friend").GetBoolean()&&a.GetProperty("Special").GetInt32()!=1)
                        .Select(a=>new Placement(room.Id,a.GetProperty("Id").GetUInt16(),a.GetProperty("Code").GetUInt32(),
                            a.GetProperty("Level").GetInt32(),a.GetProperty("Kind").GetInt32())).ToArray();
                    Need(source.SequenceEqual(expect) && source.Length == Packets.RoomMonsterCount(room.Id) &&
                        source.Length == map.GetProperty("EnemyCount").GetInt32());
                    placements.AddRange(source);
                }
                var actors = placements.ToArray();
                Need(actors.Length == expectedActors &&
                    actors.Select(p=>(p.Map,p.Actor)).Distinct().Count() == expectedActors &&
                    actors.All(p=>p.Level==20&&p.Kind is 0 or 3&&p.Monster is not (0 or 109011603 or 56718)));
                phase = "unsupported-source-providers";
                // Never silently omit an active provider. A different source
                // provider must receive a separate actual source observation.
                foreach (var actor in actors)
                {
                    Need(!ActiveProvider((loot,rng)=>DungeonRewards.AppendIndependentMaterials(loot,actor.Monster,rng)));
                    Need(!ActiveProvider((loot,rng)=>DungeonRewards.AppendStoryFragments(loot,actor.Map,actor.Monster,0,rng)));
                    Need(!ActiveProvider((loot,rng)=>DungeonRewards.AppendStoryStones(loot,11,quest,actor.Map,actor.Actor,actor.Monster,0,rng)));
                }
                phase = "monster-and-book-source-eligibility";
                // Separate original placement sets and independent source
                // observations. Never borrow the base or other quest's pool.
                var monsterEnabled=new HashSet<uint>();
                var bookEnabled=new HashSet<uint>();
                foreach (var group in actors.GroupBy(p=>p.Monster))
                {
                    var monsterActive=group.Select(actor=>ActiveProvider((loot,rng)=>
                        DungeonRewards.AppendMonsterItems(loot,actor.Map,actor.Monster,0,rng))).Distinct().ToArray();
                    Need(monsterActive.Length==1);
                    if(monsterActive[0])monsterEnabled.Add(group.Key);
                    var bookActive=group.Select(actor=>ActiveProvider((loot,rng)=>
                        DungeonRewards.AppendStoryBooks(loot,actor.Map,actor.Monster,false,rng))).Distinct().ToArray();
                    Need(bookActive.Length==1);
                    if(bookActive[0])bookEnabled.Add(group.Key);
                }
                var level=Level(11,20,actors,data.RootElement,monsterEnabled,bookEnabled);
                results.Add(new {
                    Quest=quest,Dungeon=11,Maze=maze,Level=20,Placements=actors,
                    StoryDropsAllowed=true,Levels=new[]{level},
                });
            }
            Need(results.Count==2&&allMaps.Count==16);
            phase = "private-output";
            using var target = new FileStream(Path.GetFullPath(args[0]),FileMode.CreateNew,FileAccess.Write,FileShare.None);
            JsonSerializer.Serialize(target,new { Schema=1,SourceCommit=Pin,Dungeon=11,RoomResourceSha256=RoomPin,Layouts=results });
            Console.WriteLine("CSHARP_SKY_CASTLE_STORY_COMBAT_PASS layouts=2 enemies=137 levels=1");
            return 0;
        }
        catch
        {
            Console.Error.WriteLine("CSHARP_SKY_CASTLE_STORY_COMBAT_FAIL phase="+phase);
            return 1;
        }
    }
}
