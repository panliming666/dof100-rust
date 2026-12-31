// Fixed public-source ordinary map10 base combat and pickup provider metadata.
// Only the original tracked story-drop resource and source metadata methods
// are read. ProbeRandom is a bounded provider-presence check, never a live
// game draw; no role, asset, database, transport, gate or grant is created.
using System.Collections;
using System.IO.Compression;
using System.Reflection;
using System.Security.Cryptography;
using System.Text.Json;
using FreshRoot;

internal static class SkyCastleBaseCombat
{
    private const string Pin = "fd72e69992bcdf9cf46257469944832420df8a28";
    private const string RoomPin = "7dd5e451dd517336eb2cab7a3ad1d34d7f09a08af42171879c3ab5bf045f6836";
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
        // Exact same source category/durability/stack/period metadata
        // used by the existing ordinary and story pickup consumers.
        var capacity=typeof(CharStore).GetMethod("StackCapacity",StaticPrivate)!;
        var voucher=typeof(CharStore).GetMethod("VoucherDays",StaticPrivate)!;
        var shared=typeof(CharStore).GetMethod("SharedStone",StaticPrivate)!;
        var items=ids.Select(item=>{
            var category=CharStore.CategoryRange(item);
            return new{
                Item=item,Equipment=DungeonRewards.IsEquipment(item),
                Start=category.Start,End=category.End,Rarity=EquipmentMetadata.Rarity(item),
                WornSlot=EquipmentMetadata.WornSlot(item),Durability=RepairCatalog.MaxDurability(checked((int)item)),
                StackCapacity=(long)capacity.Invoke(null,[item])!,SeparateCopies=CharStore.SeparateCopies(item),
                VoucherDays=(int)voucher.Invoke(null,[item])!,SharedStone=(bool)shared.Invoke(null,[item])!
            };
        }).ToArray();
        Need(items.All(item=>item.Durability is >=0 and <=ushort.MaxValue&&item.VoucherDays>=0&&item.StackCapacity>0&&item.Start>0&&item.Start<=item.End));
        var weight = typeof(DungeonRewards).GetMethod("CommonStackWeight", StaticPrivate)!;
        return new {
            Schema = 1, SourceCommit = Pin, Dungeon = dungeon, Level = level, Monsters = codes,
            StoryDropWithoutAccepted = true,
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
        string phase="source-pin";
        try{
            Need(args.Length==1&&Environment.GetEnvironmentVariable("SOURCE_COMMIT")==Pin);
            phase="existing-base-source";
            using var input=typeof(SkyCastleBaseCombat).Assembly.GetManifestResourceStream("FrozenSkyCastleBase")!;
            using var buffer=new MemoryStream();
            input.CopyTo(buffer);
            byte[] bytes=buffer.ToArray();
            Need(bytes.Length==7503&&Convert.ToHexString(SHA256.HashData(bytes)).ToLowerInvariant()==RoomPin);
            using var observed=JsonDocument.Parse(bytes);
            var root=observed.RootElement;
            Need(root.GetProperty("Schema").GetInt32()==1&&root.GetProperty("SourceCommit").GetString()=="68d38fbd5e2a26e6cbef6a500325a27299ddac1f"&&root.GetProperty("Dungeon").GetUInt32()==10);
            var maps=Packets.DungeonRooms(10);
            var rooms=root.GetProperty("Rooms").EnumerateArray().ToArray();
            Need(maps.SequenceEqual(new uint[]{58597,58598,58599,58601,58602,58603,58604,58605})&&rooms.Length==8&&Packets.DungeonFirstRoom(10)==maps[0]);
            Need(StoryEntry.ForSelection(null,10)==null&&SpecialDungeons.Find(10)==null&&!TutorialCatalog.IsTutorial(10)&&!StoryEntry.NoCombatExp(10)&&!StoryEntry.NoResultCard(10));
            var placements=new List<Placement>();
            phase="fixed-base-actors";
            for(int index=0;index<maps.Length;index++){
                uint map=maps[index];
                var frozen=rooms[index].GetProperty("Cell");
                Need(frozen.GetProperty("Map").GetUInt32()==map);
                var source=Packets.BaseRoomMonsters(map).Where(a=>a.Item5!=1&&!Packets.IsExtendedFriend(map,a.Item1))
                    .Select(a=>new Placement(map,a.Item1,a.Item2,a.Item3,a.Item4)).ToArray();
                var expect=frozen.GetProperty("Actors").EnumerateArray().Where(a=>!a.GetProperty("Friend").GetBoolean()&&a.GetProperty("Special").GetInt32()!=1)
                    .Select(a=>new Placement(map,a.GetProperty("Id").GetUInt16(),a.GetProperty("Code").GetUInt32(),a.GetProperty("Level").GetInt32(),a.GetProperty("Kind").GetInt32())).ToArray();
                Need(source.SequenceEqual(expect)&&source.Length==Packets.RoomMonsterCount(map));
                placements.AddRange(source);
            }
            var actors=placements.ToArray();
            Need(actors.Length==78&&actors.Select(p=>(p.Map,p.Actor)).Distinct().Count()==78&&actors.All(p=>p.Level==20&&p.Kind is 0 or 3&&p.Monster is not (0 or 109011603 or 56718)));
            phase="public-source-rules";
            // The original IsStoryDropRoom uses this tracked source set
            // independent of active quests, for ordinary non-special map10.
            var storyDungeons=(Lazy<HashSet<uint>>)typeof(GameServer).GetField("StoryDungeonIds",StaticPrivate)!.GetValue(null)!;
            Need(storyDungeons.Value.Contains(10)&&Packets.ExperienceDungeonLevel(10)==20&&GmPanelRates.World==100&&GmPanelRates.Equipment==100);
            using var raw=typeof(DungeonRewards).Assembly.GetManifestResourceStream("FreshRoot.story-drops.json.gz")!;
            using var gzip=new GZipStream(raw,CompressionMode.Decompress);
            using var data=JsonDocument.Parse(gzip);
            phase="unsupported-source-providers";
            // Do not infer or omit any active additional source provider.
            // The actual ordinary base route has SirocoChainQuest=0.
            foreach(var actor in actors){
                Need(!ActiveProvider((loot,rng)=>DungeonRewards.AppendIndependentMaterials(loot,actor.Monster,rng)));
                Need(!ActiveProvider((loot,rng)=>DungeonRewards.AppendStoryFragments(loot,actor.Map,actor.Monster,0,rng)));
                Need(!ActiveProvider((loot,rng)=>DungeonRewards.AppendStoryStones(loot,10,0,actor.Map,actor.Actor,actor.Monster,0,rng)));
            }
            phase="monster-and-book-source-eligibility";
            var monsterEnabled=new HashSet<uint>();
            var bookEnabled=new HashSet<uint>();
            foreach(var group in actors.GroupBy(p=>p.Monster)){
                var monsterActive=group.Select(actor=>ActiveProvider((loot,rng)=>DungeonRewards.AppendMonsterItems(loot,actor.Map,actor.Monster,0,rng))).Distinct().ToArray();
                Need(monsterActive.Length==1);
                if(monsterActive[0])monsterEnabled.Add(group.Key);
                var bookActive=group.Select(actor=>ActiveProvider((loot,rng)=>DungeonRewards.AppendStoryBooks(loot,actor.Map,actor.Monster,false,rng))).Distinct().ToArray();
                Need(bookActive.Length==1);
                if(bookActive[0])bookEnabled.Add(group.Key);
            }
            phase="source-loot-and-pickup-metadata";
            var level=Level(10,20,actors,data.RootElement,monsterEnabled,bookEnabled);
            var result=JsonSerializer.SerializeToNode(level)!.AsObject();
            result["RoomResourceSha256"]=RoomPin;
            result["AdditionalProviderChecks"]=JsonSerializer.SerializeToNode(actors.Select(a=>new{a.Map,a.Actor,a.Monster,Items=Array.Empty<int>(),RandomCalls=Array.Empty<int>()}).ToArray());
            phase="private-output";
            using var target=new FileStream(Path.GetFullPath(args[0]),FileMode.CreateNew,FileAccess.Write,FileShare.None);
            JsonSerializer.Serialize(target,result);
            Console.WriteLine($"CSHARP_SKY_CASTLE_BASE_COMBAT_PASS actors=78 levels=1 providers=234 items={result["Items"]!.AsArray().Count}");
            return 0;
        }catch{Console.Error.WriteLine("CSHARP_SKY_CASTLE_BASE_COMBAT_FAIL phase="+phase);return 1;}
    }
}
