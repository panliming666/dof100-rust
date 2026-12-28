using System.Collections;
using System.IO.Compression;
using System.Reflection;
using System.Text.Json;
using System.Text.Json.Nodes;
using FreshRoot;

// Read-only immutable source authority. This directory is not an admission
// decision: entries can be quest-bound, special, or unsupported by native host.
internal static class NativeOrdinaryCatalogOracle
{
    private const BindingFlags StaticPrivate=BindingFlags.Static|BindingFlags.NonPublic;
    private const string SourceCommit="68d38fbd5e2a26e6cbef6a500325a27299ddac1f";
    private sealed class MinRandom:Random{
        internal readonly List<(long Min,long Max)> Calls=new();
        public override int Next(int max){Calls.Add((0,max));return 0;}
        public override int Next(int min,int max){Calls.Add((min,max));return min;}
        public override long NextInt64(long max){Calls.Add((0,max));return 0;}
    }
    private static object Cells(uint dungeon)=>Packets.DungeonRooms(dungeon).Select((id,index)=>{
        bool known=Packets.TryOrdinaryRoomCoordinates(dungeon,index,id,out var x,out var y);
        var resolved=known?Packets.RoomAt(dungeon,x,y):(0u,-1);
        return new{Id=id,Index=index,X=x,Y=y,KnownCoordinates=known,ResolvedMap=resolved.Item1,ResolvedIndex=resolved.Item2,MonsterCount=Packets.RoomMonsterCount(id),Boss=Packets.IsBossRoom(id)};
    }).ToArray();
    internal static object Directory(){
        var layouts=SirocoQuestChain.Layouts.Value;
        var circul=(IDictionary)typeof(Circulation).GetField("Entries",StaticPrivate)!.GetValue(null)!;
        var storyIds=layouts.Select(l=>l.Dungeon).Distinct().Order().ToArray();
        var circulationIds=circul.Keys.Cast<uint>().Order().ToArray();
        var ids=storyIds.Concat(circulationIds).Distinct().Order().ToArray();
        var storyDrop=typeof(GameServer).GetMethod("IsStoryDropRoom",StaticPrivate)!;
        var gates=new List<object>();
        for(uint town=0;town<=200;town++)for(uint area=0;area<=100;area++)if(StoryEntry.At(town,area) is {} gate)gates.Add(new{Town=town,Area=area,Gate=gate});
        var rows=ids.Select(dungeon=>new{Dungeon=dungeon,StoryLayoutAuthority=storyIds.Contains(dungeon),Circulation=Circulation.Find(dungeon),
            BaseStoryDrop=(bool)storyDrop.Invoke(null,[new GameSession{DungeonId=dungeon}])!,
            Tutorial=TutorialCatalog.IsTutorial(dungeon),Special=SpecialDungeons.Find(dungeon)!=null,
            Door=StoryEntry.ForSelection(null,dungeon),FreeEntry=StoryEntry.FreeEntry(dungeon),NoCombatExp=StoryEntry.NoCombatExp(dungeon),NoResultCard=StoryEntry.NoResultCard(dungeon),
            ExperienceLevel=Packets.ExperienceDungeonLevel(dungeon),ClearExperience=Enumerable.Range(0,5).Select(i=>Packets.ClearExpFor(dungeon,1.0,i)).ToArray(),
            FirstMap=Packets.DungeonFirstRoom(dungeon),BaseCells=Cells(dungeon),
            Layouts=layouts.Where(l=>l.Dungeon==dungeon).ToArray()}).ToArray();
        Console.WriteLine($"CSHARP_ORDINARY_CATALOG_SOURCE_PASS story-ids={storyIds.Length} circulation-ids={circulationIds.Length} union={ids.Length} quest-layouts={layouts.Length} gate-locations={gates.Count}");
        return new{Schema=1,SourceCommit,StoryIds=storyIds,CirculationIds=circulationIds,Gates=gates,Entries=rows};
    }
    internal static object MapFive()=>Map(5,6);
    internal static object MapSix()=>Map(6,8);
    internal static object MapSeven()=>Map(7,13);
    internal static object MapEight()=>Map(8,15);
    internal static object MapNine()=>Map(9,11);
    internal static object MapThousand()=>Map(1000,16);
    private static object Map(uint dungeon,int level,uint town=38,uint area=2){
        var rooms=Packets.DungeonRooms(dungeon);
        var layouts=SirocoQuestChain.Layouts.Value.Where(l=>l.Dungeon==dungeon).ToArray();
        var maps=rooms.Select(map=>new{Map=map,Body29=Packets.StartMap(map,523124044),RoomMonsterCount=Packets.RoomMonsterCount(map),BossRoom=Packets.IsBossRoom(map),Actors=Packets.BaseRoomMonsters(map).Select(m=>new{Id=m.Item1,Code=m.Item2,Level=m.Item3,Kind=m.Item4,Special=m.Item5,Friend=Packets.IsExtendedFriend(map,m.Item1),Boss=Packets.RoomBossPlacement(map,m.Item1,m.Item2,m.Item4)}).ToArray()}).ToArray();
        using var raw=typeof(DungeonRewards).Assembly.GetManifestResourceStream("FreshRoot.story-drops.json.gz")!;using var gzip=new GZipStream(raw,CompressionMode.Decompress);using var document=JsonDocument.Parse(gzip);var data=document.RootElement;
        int[][] Matrix(string key)=>data.GetProperty(key).Deserialize<int[][]>()!;
        var rates=Matrix("Rates").Single(r=>r[0]<=level&&r[1]>=level);var range=Matrix("Ranges")[level-1];int min=Math.Max(1,level-range[1]),end=level+range[2];var gear=Matrix("Gear").Where(r=>r[1]>=min&&r[1]<end).ToArray();var stacks=Matrix("Stacks").Where(r=>r[1]>=min&&r[1]<end).ToArray();
        var materials=((int Item,int Min,int Max,int Rate)[])typeof(DungeonRewards).GetField("StoryMaterials",StaticPrivate)!.GetValue(null)!;
        var world=materials.Where(r=>r.Min<=level&&r.Max>=level).Select(r=>new{r.Item,r.Min,r.Max,r.Rate}).ToArray();
        var codes=maps.SelectMany(m=>m.Actors).Select(m=>m.Code).Distinct().Order().ToArray();
        var independent=(IDictionary)typeof(DungeonRewards).GetField("IndependentByMonster",StaticPrivate)!.GetValue(null)!;
        var cards=codes.Where(code=>independent.Contains(code)).Select(code=>new{Monster=code,Rows=JsonSerializer.SerializeToElement(independent[code])}).ToArray();
        var booksSource=(IDictionary)typeof(DungeonRewards).GetField("StoryBookSources",StaticPrivate)!.GetValue(null)!;
        var books=codes.Where(code=>booksSource.Contains((false,code))).Select(code=>new{Monster=code,Rows=JsonSerializer.SerializeToElement(booksSource[(false,code)])}).ToArray();
        var poolIds=books.SelectMany(b=>b.Rows.EnumerateArray().Select(r=>r.GetProperty("Pool").GetInt32())).Distinct().Order().ToArray();
        var allPools=(Array)typeof(DungeonRewards).GetField("StoryBookPools",StaticPrivate)!.GetValue(null)!;
        var pools=poolIds.Select(id=>{var pool=allPools.GetValue(id)!;return new{Id=id,Total=(int)pool.GetType().GetField("Item1")!.GetValue(pool)!,Choices=JsonSerializer.SerializeToElement(pool.GetType().GetField("Item2")!.GetValue(pool))};}).ToArray();
        var extras=new List<object>();
        foreach(var map in maps)foreach(var actor in map.Actors){var rng=new MinRandom();var drops=new List<(long Item,long Count)>();DungeonRewards.AppendIndependentMaterials(drops,actor.Code,rng);DungeonRewards.AppendMonsterItems(drops,map.Map,actor.Code,0,rng);DungeonRewards.AppendStoryFragments(drops,map.Map,actor.Code,0,rng);DungeonRewards.AppendStoryStones(drops,dungeon,0,map.Map,checked((ushort)actor.Id),actor.Code,0,rng);DungeonRewards.AppendStoryBooks(drops,map.Map,actor.Code,actor.Kind==5,rng);extras.Add(new{Map=map.Map,Actor=actor.Id,Monster=actor.Code,Items=drops.Select(r=>new{r.Item,r.Count}).ToArray(),RandomCalls=rng.Calls.Select(r=>new{r.Min,r.Max}).ToArray()});}
        var ids=gear.Select(r=>(long)r[0]).Concat(stacks.Select(r=>(long)r[0])).Concat(world.Select(r=>(long)r.Item)).Concat(cards.SelectMany(c=>c.Rows.EnumerateArray().Select(r=>r.GetProperty("Id").GetInt64()))).Concat(pools.SelectMany(p=>p.Choices.EnumerateArray().Select(c=>c.GetProperty("Item").GetInt64()))).Distinct().Order().ToArray();
        var weight=typeof(DungeonRewards).GetMethod("CommonStackWeight",StaticPrivate)!;var capacity=typeof(CharStore).GetMethod("StackCapacity",StaticPrivate)!;var voucher=typeof(CharStore).GetMethod("VoucherDays",StaticPrivate)!;var shared=typeof(CharStore).GetMethod("SharedStone",StaticPrivate)!;
        var items=ids.Select(item=>{var category=CharStore.CategoryRange(item);return new{Item=item,Equipment=DungeonRewards.IsEquipment(item),Start=category.Start,End=category.End,Rarity=EquipmentMetadata.Rarity(item),WornSlot=EquipmentMetadata.WornSlot(item),Durability=RepairCatalog.MaxDurability(checked((int)item)),StackCapacity=(long)capacity.Invoke(null,[item])!,SeparateCopies=CharStore.SeparateCopies(item),VoucherDays=(int)voucher.Invoke(null,[item])!,SharedStone=(bool)shared.Invoke(null,[item])!};}).ToArray();
        var clearBasis=typeof(GameServer).GetMethod("OrdinaryClearBasis",StaticPrivate)!;var clear=Enumerable.Range(0,5).Select(i=>{var basis=(uint)clearBasis.Invoke(null,[new GameSession{DungeonId=dungeon,DungeonDifficulty=(byte)i}])!;return new{Difficulty=i,Base=Packets.ClearExpFor(dungeon,1,i),Basis=basis,Adventure=Enumerable.Range(0,101).Select(l=>new{Level=l,Experience=AdventureRules.ClearReward(basis,l)}).ToArray()};}).ToArray();
        var door=StoryEntry.ForSelection(null,dungeon);var gate=StoryEntry.At(town,area);
        if(door==null||gate==null||door.Gate!=gate.Id||rooms.Length==0||maps.Any(m=>m.Actors.Any(a=>a.Level!=level)))throw new InvalidDataException($"Source dungeon{dungeon} scope changed");
        Console.WriteLine($"CSHARP_ORDINARY_DUNGEON{dungeon}_METADATA_PASS rooms={rooms.Length} actors={maps.Sum(m=>m.Actors.Length)} level={level} gear={gear.Length} stacks={stacks.Length} independent={cards.Length} books={books.Length}");
        return new{Schema=1,SourceCommit,Dungeon=dungeon,Level=level,Door=door,Gate=gate,EntryRule=EpicQuests.DungeonEntry(dungeon),FirstMap=Packets.DungeonFirstRoom(dungeon),Body28=Packets.DungeonInfo(dungeon,0),Rooms=rooms,
            Ordinary=rooms.Select((id,index)=>{Packets.TryOrdinaryRoomCoordinates(dungeon,index,id,out var x,out var y);return new{Id=id,X=x,Y=y,Layer=false};}).ToArray(),Layouts=layouts,Maps=maps,
            StoryDropWithoutAccepted=(bool)typeof(GameServer).GetMethod("IsStoryDropRoom",StaticPrivate)!.Invoke(null,[new GameSession{DungeonId=dungeon}])!,Rules=new{Rates=rates,Rarity=data.GetProperty("Rarity").Deserialize<int[]>(),Type=data.GetProperty("Type").Deserialize<double[]>(),Difficulty=data.GetProperty("Difficulty").Deserialize<double[]>(),Party=data.GetProperty("Party").Deserialize<double[]>(),Gold=Matrix("Gold")[level-1],Range=range,Gear=gear,Stacks=stacks},StackWeights=stacks.Select(r=>new{Item=r[0],Weight=(int)weight.Invoke(null,[r[0]])!}).ToArray(),WorldMaterials=world,Independent=cards,Books=new{Sources=books,Pools=pools},AdditionalProviderChecks=extras,Items=items,Clear=clear};
    }
    // Boundary draws only exercise the repository's own original source
    // rule provider. Never used as runtime game entropy.
    private sealed class StoneBoundaryRandom(int target,int value):Random
    {
        internal int Calls;
        public override int Next(int max)
        {
            if(max!=1000000)throw new InvalidDataException("Unexpected stone random bound.");
            return Calls++==target?value:max-1;
        }
    }

    private static object[] DistrictStoneRows(uint dungeon,string region="GATE19")
    {
        var sources=new List<object>();
        foreach(uint map in Packets.DungeonRooms(dungeon))
        foreach(var actor in Packets.BaseRoomMonsters(map))
        for(int difficulty=0;difficulty<=4;difficulty++)
        {
            var rng=new MinRandom();
            var min=new List<(long Item,long Count)>();
            DungeonRewards.AppendStoryStones(min,dungeon,0,map,checked((ushort)actor.Item1),actor.Item2,difficulty,rng);
            if(min.Count==0)
            {
                if(rng.Calls.Count!=0)throw new InvalidDataException("Unexpected empty source stone draw.");
                continue;
            }
            if(min.Count!=2 || rng.Calls.Count!=2 || rng.Calls.Any(c=>c!=(0L,1000000L)))
                throw new InvalidDataException("Unexpected Gate19 original stone source.");
            var rows=min.Select((item,index)=>{
                bool Hits(int value)
                {
                    var random=new StoneBoundaryRandom(index,value);
                    var drops=new List<(long Item,long Count)>();
                    DungeonRewards.AppendStoryStones(drops,dungeon,0,map,checked((ushort)actor.Item1),actor.Item2,difficulty,random);
                    if(random.Calls!=2)throw new InvalidDataException("Source stone calls changed at boundary.");
                    return drops.Contains(item);
                }
                if(!Hits(0))throw new InvalidDataException("Source minimum draw changed.");
                int lo=0,hi=1000000;
                while(lo+1<hi){int mid=lo+(hi-lo)/2;if(Hits(mid))lo=mid;else hi=mid;}
                if(hi<1000000&&Hits(hi))throw new InvalidDataException("Invalid source rate boundary.");
                return new{item.Item,item.Count,Rate=hi};
            }).ToArray();
            sources.Add(new{Map=map,Actor=actor.Item1,Monster=actor.Item2,Difficulty=difficulty,Rows=rows});
        }
        Console.WriteLine($"CSHARP_{region}_STONES_PASS dungeon={dungeon} sources={sources.Count} exact-original-boundaries=true");
        return sources.ToArray();
    }

    // Gate 19 uses the original no-active-quest base room variants. The
    // probe checks the complete base maps have uniform source levels and no
    // special/friend actors; preserve all five source difficulty bodies.
    internal static object MapGate19(uint dungeon)
    {
        uint[] codes = dungeon switch {
            101 => [11230u, 11231u],
            102 => [16111u, 16112u],
            103 => [15102u, 15103u],
            104 => [10673u, 10674u],
            _ => throw new ArgumentOutOfRangeException(nameof(dungeon))
        };
        int level=dungeon switch { 101 or 102 => 82, 103 => 83, 104 => 84, _ => throw new ArgumentOutOfRangeException(nameof(dungeon)) };
        var result = JsonSerializer.SerializeToNode(Map(dungeon,level,14,2))!.AsObject();
        result["OriginTown"] = 14;
        result["OriginArea"] = 2;
        result["DifficultyBodies"] = JsonSerializer.SerializeToNode(Enumerable.Range(0,5)
            .Select(i => new { Difficulty = i, Body28 = Packets.DungeonInfo(dungeon,(byte)i) }).ToArray());
        var count = typeof(GameServer).GetMethod("PowerObjectCount",StaticPrivate)
            ?? throw new InvalidDataException("Source power object count missing.");
        result["PowerObjects"] = JsonSerializer.SerializeToNode(
            Packets.DungeonRooms(dungeon).SelectMany(map => codes.Select(code => new {
                Map = map, Code = code, Count = (int)count.Invoke(null,[dungeon,map,code])!
            })).Where(row => row.Count>0).ToArray());
        result["StoryStones"]=JsonSerializer.SerializeToNode(DistrictStoneRows(dungeon));
        var capacity=typeof(CharStore).GetMethod("StackCapacity",StaticPrivate)!;
        var voucher=typeof(CharStore).GetMethod("VoucherDays",StaticPrivate)!;
        var shared=typeof(CharStore).GetMethod("SharedStone",StaticPrivate)!;
        var items=result["Items"]!.AsArray();
        foreach(long item in new long[]{3330,3331,3341})
        {
            var category=CharStore.CategoryRange(item);
            if(!items.Any(row => row!["Item"]!.GetValue<long>()==item))
                items.Add(JsonSerializer.SerializeToNode(new { Item=item, Equipment=DungeonRewards.IsEquipment(item),
                    Start=category.Start, End=category.End, Rarity=EquipmentMetadata.Rarity(item),
                    WornSlot=EquipmentMetadata.WornSlot(item), Durability=RepairCatalog.MaxDurability((int)item),
                    StackCapacity=(long)capacity.Invoke(null,[item])!, SeparateCopies=CharStore.SeparateCopies(item),
                    VoucherDays=(int)voucher.Invoke(null,[item])!, SharedStone=(bool)shared.Invoke(null,[item])! }));
        }
        result["PowerReward"] = JsonSerializer.SerializeToNode(new { Item=3341L, Weight=1500 });
        return result;
    }

    internal static object MapGate32(uint dungeon)
    {
        uint[] codes = dungeon switch {
            190 => [68001u], 191 => [68002u], 192 => [68003u],
            193 => [68004u], 194 => [68005u],
            _ => throw new ArgumentOutOfRangeException(nameof(dungeon))
        };
        int level=dungeon switch { 190 or 191 or 192 => 88, 193 or 194 => 89, _ => throw new ArgumentOutOfRangeException(nameof(dungeon)) };
        var result = JsonSerializer.SerializeToNode(Map(dungeon,level,22,2))!.AsObject();
        result["OriginTown"] = 22;
        result["OriginArea"] = 2;
        result["DifficultyBodies"] = JsonSerializer.SerializeToNode(Enumerable.Range(0,5)
            .Select(i => new { Difficulty = i, Body28 = Packets.DungeonInfo(dungeon,(byte)i) }).ToArray());
        var count = typeof(GameServer).GetMethod("PowerObjectCount",StaticPrivate)
            ?? throw new InvalidDataException("Source power object count missing.");
        result["PowerObjects"] = JsonSerializer.SerializeToNode(
            Packets.DungeonRooms(dungeon).SelectMany(map => codes.Select(code => new {
                Map = map, Code = code, Count = (int)count.Invoke(null,[dungeon,map,code])!
            })).Where(row => row.Count>0).ToArray());
        result["StoryStones"]=JsonSerializer.SerializeToNode(DistrictStoneRows(dungeon,"GATE32"));
        var capacity=typeof(CharStore).GetMethod("StackCapacity",StaticPrivate)!;
        var voucher=typeof(CharStore).GetMethod("VoucherDays",StaticPrivate)!;
        var shared=typeof(CharStore).GetMethod("SharedStone",StaticPrivate)!;
        var items=result["Items"]!.AsArray();
        foreach(long item in new long[]{3330,3331,10099829})
        {
            var category=CharStore.CategoryRange(item);
            if(!items.Any(row => row!["Item"]!.GetValue<long>()==item))
                items.Add(JsonSerializer.SerializeToNode(new { Item=item, Equipment=DungeonRewards.IsEquipment(item),
                    Start=category.Start, End=category.End, Rarity=EquipmentMetadata.Rarity(item),
                    WornSlot=EquipmentMetadata.WornSlot(item), Durability=RepairCatalog.MaxDurability((int)item),
                    StackCapacity=(long)capacity.Invoke(null,[item])!, SeparateCopies=CharStore.SeparateCopies(item),
                    VoucherDays=(int)voucher.Invoke(null,[item])!, SharedStone=(bool)shared.Invoke(null,[item])! }));
        }
        result["PowerReward"] = JsonSerializer.SerializeToNode(new { Item=10099829L, Weight=2600 });
        return result;
    }

    internal static void Export(string directory){
        System.IO.Directory.CreateDirectory(directory);
        File.WriteAllBytes(Path.Combine(directory,"ordinary-source-directory.json"),JsonSerializer.SerializeToUtf8Bytes(Directory()));
        File.WriteAllBytes(Path.Combine(directory,"ordinary5-source-catalog.json"),JsonSerializer.SerializeToUtf8Bytes(MapFive()));
        File.WriteAllBytes(Path.Combine(directory,"ordinary6-source-catalog.json"),JsonSerializer.SerializeToUtf8Bytes(MapSix()));
        File.WriteAllBytes(Path.Combine(directory,"ordinary7-source-catalog.json"),JsonSerializer.SerializeToUtf8Bytes(MapSeven()));
        File.WriteAllBytes(Path.Combine(directory,"ordinary8-source-catalog.json"),JsonSerializer.SerializeToUtf8Bytes(MapEight()));
        File.WriteAllBytes(Path.Combine(directory,"ordinary9-source-catalog.json"),JsonSerializer.SerializeToUtf8Bytes(MapNine()));
        File.WriteAllBytes(Path.Combine(directory,"ordinary1000-source-catalog.json"),JsonSerializer.SerializeToUtf8Bytes(MapThousand()));
    }
}
