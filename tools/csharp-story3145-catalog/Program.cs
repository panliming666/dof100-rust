// Read-only, fixed-source game metadata for the existing ordinary 3145
// and explicit 3146/3147 story placement sets. This executable never opens a runtime, SQL, a network
// listener or an account. It does not exercise auth or construct player state.
using System.Collections;
using System.IO.Compression;
using System.Reflection;
using System.Text.Json;
using FreshRoot;

internal static class Story3145Catalog
{
    private const string Pin = "68d38fbd5e2a26e6cbef6a500325a27299ddac1f";
    private const uint Dungeon = 3;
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

    // Verify the already-frozen ordinary 6 directory against the actual
    // fixed source. This is a metadata comparison, not an entry or player
    // eligibility check; the old ordinary directory cannot supply levels.
    private static void Check3147Directory(SirocoQuestChain.Layout route)
    {
        using var input = typeof(Story3145Catalog).Assembly.GetManifestResourceStream("FrozenOrdinary6")!;
        using var document = JsonDocument.Parse(input);
        var frozen = document.RootElement;
        Need(frozen.GetProperty("SourceCommit").GetString() == Pin &&
            frozen.GetProperty("Dungeon").GetUInt32() == route.Dungeon);
        var layout = frozen.GetProperty("Layouts").EnumerateArray()
            .Single(l => l.GetProperty("Quest").GetUInt32() == route.Quest);
        Need(JsonElement.DeepEquals(layout, JsonSerializer.SerializeToElement(route)));
        var door = typeof(StoryEntry).GetMethod("Find", StaticPrivate)!.Invoke(null, [route.Dungeon]);
        var gate = StoryEntry.At(38, 2);
        Need(door != null && gate != null &&
            JsonElement.DeepEquals(frozen.GetProperty("Door"), JsonSerializer.SerializeToElement(door)) &&
            JsonElement.DeepEquals(frozen.GetProperty("Gate"), JsonSerializer.SerializeToElement(gate)));
        // The frozen ordinary 6 Maps are base rooms; their actor tables
        // do not cover this distinct story layout. Never import their level
        // or actors for this route.
    }

    public static int Main(string[] args)
    {
        string phase = "source-pin";
        try
        {
            // Preserve both original output modes and add one explicitly
            // selected ordinary story metadata mode.
            Need((args.Length == 1 || args.Length == 2 &&
                args[1] is "--story-3146" or "--story-3147") &&
                Environment.GetEnvironmentVariable("SOURCE_COMMIT") == Pin);
            bool nextStory = args.Length == 2 && args[1] == "--story-3146";
            bool thirdStory = args.Length == 2 && args[1] == "--story-3147";
            uint dungeon = thirdStory ? 6u : Dungeon;
            uint quest = thirdStory ? 3147u : nextStory ? 3146u : 3145u;
            int[] expectedLevels = nextStory ? [5] : [3, 5];
            int expectedActors = nextStory ? 34 : 28;
            phase = "source-route";
            var route = SirocoQuestChain.ForQuest(quest)!;
            Need(route.Quest == quest && route.Dungeon == dungeon &&
                route.Maze == (nextStory ? 2 : 1) &&
                (thirdStory ? route.Target != 0 && route.Rooms.Any(r => r.Id == route.Target)
                    : nextStory ? route.Target == 0 : route.Target == route.Boss) &&
                route.Rooms.Count() == 6 && route.Rooms.All(r => !r.Layer));
            if (nextStory)
            {
                // The first room belongs to the separate original story
                // scene, not the ordinary enemy placement set. This export
                // observes its static empty-enemy count only.
                Need(route.Rooms.First().Id == route.First &&
                    Packets.RoomMonsterCount(route.First) == 0 &&
                    route.Rooms.Skip(1).All(room => Packets.RoomMonsterCount(room.Id) > 0));
            }
            var placements = route.Rooms.SelectMany(room =>
                Packets.BaseRoomMonsters(room.Id).Where(a => a.Item5 != 1 && !Packets.IsExtendedFriend(room.Id,a.Item1))
                    .Select(a => new Placement(room.Id, a.Item1, a.Item2, a.Item3, a.Item4))).ToArray();
            if (thirdStory)
            {
                // No base-dungeon level or hard-coded actor count is used.
                // Stop on unknown/empty or contradictory original placements.
                phase = "source-3147-directory";
                expectedLevels = placements.Select(p => p.Level).Distinct().Order().ToArray();
                expectedActors = placements.Length;
                Need(expectedActors > 0 && expectedLevels.Length > 0 &&
                    expectedLevels.All(level => level is >= 1 and <= 100) &&
                    placements.Any(p => p.Map == route.Target) &&
                    route.Rooms.Select(r => r.Id).Distinct().Count() == route.Rooms.Length &&
                    placements.Select(p => (p.Map, p.Actor)).Distinct().Count() == expectedActors &&
                    StoryScene.For(quest) == null && !StoryFullClear.Required(quest) &&
                    !EpicQuests.IsQuestClear(quest) && !EpicQuests.IsMapStep(quest));
                Check3147Directory(route);
            }
            Need(placements.Length == expectedActors && placements.Select(p => p.Level).Distinct().Order().SequenceEqual(expectedLevels) &&
                placements.All(p => p.Kind is 0 or 3 && p.Monster is not (0 or 109011603 or 56718)) &&
                route.Rooms.All(room => placements.Count(p => p.Map == room.Id) == Packets.RoomMonsterCount(room.Id)));
            phase = "unsupported-source-providers";
            foreach (var actor in placements)
            {
                Need(!ActiveProvider((loot,rng) => DungeonRewards.AppendIndependentMaterials(loot,actor.Monster,rng)));
                Need(!ActiveProvider((loot,rng) => DungeonRewards.AppendStoryFragments(loot,actor.Map,actor.Monster,0,rng)));
                Need(!ActiveProvider((loot,rng) => DungeonRewards.AppendStoryStones(loot,dungeon,quest,actor.Map,actor.Actor,actor.Monster,0,rng)));
            }
            phase = "monster-and-book-source-eligibility";
            var monsterEnabled = new HashSet<uint>();
            var bookEnabled = new HashSet<uint>();
            foreach (var group in placements.GroupBy(p => p.Monster))
            {
                var monsterActive = group.Select(actor => ActiveProvider((loot,rng) =>
                    DungeonRewards.AppendMonsterItems(loot,actor.Map,actor.Monster,0,rng))).Distinct().ToArray();
                Need(monsterActive.Length == 1);
                if (monsterActive[0]) monsterEnabled.Add(group.Key);
                var active = group.Select(actor => ActiveProvider((loot,rng) =>
                    DungeonRewards.AppendStoryBooks(loot,actor.Map,actor.Monster,false,rng))).Distinct().ToArray();
                // The existing ordinary model selects books by monster. If
                // this exact source story needs per-map rules, stop here.
                Need(active.Length == 1);
                if (active[0]) bookEnabled.Add(group.Key);
            }
            phase = "public-source-rules";
            var directory=(Lazy<HashSet<uint>>)typeof(GameServer).GetField("StoryDungeonIds",StaticPrivate)!.GetValue(null)!;
            Need(directory.Value.Contains(dungeon)&&GmPanelRates.World==100&&GmPanelRates.Equipment==100);
            using var raw = typeof(DungeonRewards).Assembly.GetManifestResourceStream("FreshRoot.story-drops.json.gz")!;
            using var gzip = new GZipStream(raw, CompressionMode.Decompress);
            using var document = JsonDocument.Parse(gzip);
            var levels = expectedLevels.Select(level =>
                Level(dungeon, level, placements.Where(p => p.Level == level).ToArray(), document.RootElement, monsterEnabled, bookEnabled)).ToArray();
            phase = "metadata-output";
            using var target = new FileStream(Path.GetFullPath(args[0]), FileMode.CreateNew, FileAccess.Write, FileShare.None);
            if (thirdStory)
            {
                // Actual ordinary placements are exported only for the new
                // explicit mode. No room/player state or protocol bytes.
                JsonSerializer.Serialize(target, new {
                    Schema = 1, SourceCommit = Pin, Dungeon = dungeon, Quest = quest,
                    StoryDropsAllowed = true, Levels = levels, Placements = placements
                });
            }
            else
            {
                JsonSerializer.Serialize(target, new {
                    Schema = 1, SourceCommit = Pin, Dungeon = dungeon, Quest = quest,
                    StoryDropsAllowed = true, Levels = levels
                });
            }
            Console.WriteLine(thirdStory
                ? $"CSHARP_STORY3147_CATALOG_PASS rooms=6 actors={expectedActors} levels={expectedLevels.Length}"
                : nextStory
                ? "CSHARP_STORY3146_CATALOG_PASS rooms=6 actors=34 levels=1"
                : "CSHARP_STORY3145_CATALOG_PASS rooms=6 actors=28 levels=2");
            return 0;
        }
        catch
        {
            Console.WriteLine("CSHARP_STORY3145_CATALOG_FAIL phase=" + phase);
            return 1;
        }
    }
}
