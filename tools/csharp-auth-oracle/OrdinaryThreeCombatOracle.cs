using System.Collections;
using System.IO.Compression;
using System.Reflection;
using System.Text.Json;
using FreshRoot;

internal static class NativeOrdinaryThreeCombatOracle
{
    private const BindingFlags StaticPrivate=BindingFlags.Static|BindingFlags.NonPublic;
    private sealed record Draw(string Method,long Min,long Max,long Value);
    private sealed class TraceRandom(int seed,int mode=0,long[]? script=null):Random
    {
        private readonly Random _random=new(seed);private int _at;
        internal readonly List<Draw> Calls=new();
        private long Pick(string method,long min,long max,Func<long> source){long value=script!=null&&_at<script.Length?Math.Clamp(script[_at++],min,max-1):mode==1?min:mode==2?max-1:source();Calls.Add(new(method,min,max,value));return value;}
        public override int Next(int maxValue)=>(int)Pick("NextMax",0,maxValue,()=>_random.Next(maxValue));
        public override int Next(int minValue,int maxValue)=>(int)Pick("NextRange",minValue,maxValue,()=>_random.Next(minValue,maxValue));
        public override long NextInt64(long maxValue)=>Pick("NextInt64",0,maxValue,()=>_random.NextInt64(maxValue));
    }
    private static object[] Rows(List<(long Item,long Count)> loot)=>loot.Select(p=>(object)new{p.Item,p.Count}).ToArray();
    internal static object Metadata(){
        using var raw=typeof(DungeonRewards).Assembly.GetManifestResourceStream("FreshRoot.story-drops.json.gz")!;using var gzip=new GZipStream(raw,CompressionMode.Decompress);using var document=JsonDocument.Parse(gzip);var data=document.RootElement;
        int[][] Matrix(string key)=>data.GetProperty(key).Deserialize<int[][]>()!;var rates=Matrix("Rates").Single(r=>r[0]<=5&&r[1]>=5);var range=Matrix("Ranges")[4];int min=Math.Max(1,5-range[1]),end=5+range[2];var gear=Matrix("Gear").Where(r=>r[1]>=min&&r[1]<end).ToArray();var stacks=Matrix("Stacks").Where(r=>r[1]>=min&&r[1]<end).ToArray();
        var materials=((int Item,int Min,int Max,int Rate)[])typeof(DungeonRewards).GetField("StoryMaterials",StaticPrivate)!.GetValue(null)!;var world=materials.Where(r=>r.Min<=5&&r.Max>=5).Select(r=>new{r.Item,r.Min,r.Max,r.Rate}).ToArray();
        var independent=(IDictionary)typeof(DungeonRewards).GetField("IndependentByMonster",StaticPrivate)!.GetValue(null)!;var codes=Packets.DungeonRooms(3).SelectMany(map=>Packets.BaseRoomMonsters(map)).Select(m=>m.Item2).Distinct().Order().ToArray();
        var cards=new List<object>();foreach(uint code in codes)if(independent.Contains(code))cards.Add(new{Monster=code,Rows=JsonSerializer.SerializeToElement(independent[code])});
        var bookSources=(IDictionary)typeof(DungeonRewards).GetField("StoryBookSources",StaticPrivate)!.GetValue(null)!;var books=new List<object>();var poolIds=new HashSet<int>();foreach(uint code in codes.Concat(new uint[]{9,12}).Distinct().Order())if(bookSources.Contains((false,code))){var rows=JsonSerializer.SerializeToElement(bookSources[(false,code)]);books.Add(new{Monster=code,Rows=rows});foreach(var row in rows.EnumerateArray())poolIds.Add(row.GetProperty("Pool").GetInt32());}
        var allPools=(Array)typeof(DungeonRewards).GetField("StoryBookPools",StaticPrivate)!.GetValue(null)!;var pools=poolIds.Order().Select(id=>{var pool=allPools.GetValue(id)!;return new{Id=id,Total=(int)pool.GetType().GetField("Item1")!.GetValue(pool)!,Choices=JsonSerializer.SerializeToElement(pool.GetType().GetField("Item2")!.GetValue(pool))};}).ToArray();
        var extra=new List<object>();foreach(uint map in Packets.DungeonRooms(3))foreach(var actor in Packets.BaseRoomMonsters(map)){var rng=new TraceRandom(0,1);var drops=new List<(long Item,long Count)>();DungeonRewards.AppendIndependentMaterials(drops,actor.Item2,rng);DungeonRewards.AppendStoryFragments(drops,map,actor.Item2,0,rng);DungeonRewards.AppendStoryStones(drops,3,0,map,actor.Item1,actor.Item2,0,rng);DungeonRewards.AppendStoryBooks(drops,map,actor.Item2,actor.Item4==5,rng);extra.Add(new{Map=map,Actor=actor.Item1,Monster=actor.Item2,Items=Rows(drops),RandomCalls=rng.Calls});}
        var weight=typeof(DungeonRewards).GetMethod("CommonStackWeight",StaticPrivate)!;var ids=gear.Select(r=>(long)r[0]).Concat(stacks.Select(r=>(long)r[0])).Concat(world.Select(r=>(long)r.Item)).Concat(pools.SelectMany(p=>p.Choices.EnumerateArray().Select(c=>c.GetProperty("Item").GetInt64()))).Concat(new long[]{3619,3610,1065}).Distinct().Order().ToArray();
        var capacity=typeof(CharStore).GetMethod("StackCapacity",StaticPrivate)!;var voucher=typeof(CharStore).GetMethod("VoucherDays",StaticPrivate)!;var shared=typeof(CharStore).GetMethod("SharedStone",StaticPrivate)!;
        var items=ids.Select(item=>{var category=CharStore.CategoryRange(item);return new{Item=item,Equipment=DungeonRewards.IsEquipment(item),Start=category.Start,End=category.End,Rarity=EquipmentMetadata.Rarity(item),WornSlot=EquipmentMetadata.WornSlot(item),Durability=RepairCatalog.MaxDurability(checked((int)item)),StackCapacity=(long)capacity.Invoke(null,[item])!,SeparateCopies=CharStore.SeparateCopies(item),VoucherDays=(int)voucher.Invoke(null,[item])!,SharedStone=(bool)shared.Invoke(null,[item])!};}).ToArray();
        var components=new List<object>();
        void Case(string name,int kind,uint monster,int seed,int mode,long[]? script=null,bool allowItems=true){var random=new TraceRandom(seed,mode,script);var loot=DungeonRewards.StoryLoot(5,kind,0,1,random,allowItems);if(allowItems)DungeonRewards.AppendIndependentMaterials(loot,monster,random);if(allowItems)DungeonRewards.AppendMonsterItems(loot,58548,monster,0,random);if(allowItems)DungeonRewards.AppendStoryFragments(loot,58548,monster,0,random);if(allowItems)DungeonRewards.AppendStoryStones(loot,3,0,58548,402,monster,0,random);if(allowItems)DungeonRewards.AppendStoryBooks(loot,58548,monster,false,random);components.Add(new{Name=name,Level=5,Kind=kind,Difficulty=0,Members=1,Map=58548,Actor=402,Monster=monster,AllowItems=allowItems,Calls=random.Calls,Loot=Rows(loot)});}
        foreach(int kind in new[]{0,3}){for(int seed=0;seed<64;seed++)Case($"seed-{kind}-{seed}",kind,seed%3==0?3u:seed%3==1?5u:1u,seed,0);Case($"all-min-{kind}",kind,3,0,1);Case($"all-max-{kind}",kind,3,0,2);Case($"gold-only-{kind}",kind,3,0,1,allowItems:false);}
        foreach((string name,long[] script) in new (string,long[])[]{("gold-before",[985]),("gold-at",[986]),("stack-before",[9999,59,1,0]),("stack-at",[9999,60]),("gear-before",[9999,9999,49,1,0]),("gear-at",[9999,9999,50]),("stack-left-last",[9999,0,1,899]),("stack-right-first",[9999,0,1,900]),("stack-last",[9999,0,1,1699])})Case(name,0,1,0,2,script);
        foreach(int rarity in data.GetProperty("Rarity").Deserialize<int[]>()!.Where(v=>v<=1000000)){Case($"rarity-at-{rarity}",0,1,0,2,[9999,0,rarity]);if(rarity<1000000)Case($"rarity-after-{rarity}",0,1,0,2,[9999,0,rarity+1]);}
        for(int i=0;i<world.Length;i++)foreach(int delta in new[]{-1,0}){var script=Enumerable.Repeat(9999L,3+world.Length).ToArray();script[3+i]=world[i].Rate+delta;Case($"world-{world[i].Item}-{delta}",0,1,0,2,script);}
        foreach((uint monster,int rate) in new[]{(3u,5000),(5u,2000)})foreach(int delta in new[]{-1,0}){var script=Enumerable.Repeat(9999L,4+world.Length).ToArray();script[^1]=rate+delta;Case($"card-{monster}-{delta}",0,monster,0,2,script);}
        foreach(uint monster in new[]{9u,12u}){Case($"book-min-{monster}",monster==12?3:0,monster,0,1);foreach(int delta in new[]{-1,0}){var script=Enumerable.Repeat(9999L,4+world.Length).ToArray();script[^1]=2300+delta;Case($"book-boundary-{monster}-{delta}",0,monster,0,2,script);}}
        bool story=(bool)typeof(GameServer).GetMethod("IsStoryDropRoom",StaticPrivate)!.Invoke(null,[new GameSession{DungeonId=3}])!;
        Console.WriteLine($"CSHARP_ORDINARY3_COMBAT_INPUT_SOURCE_PASS maps=6 actors={extra.Count} gear={gear.Length} stacks={stacks.Length} world={world.Length} components={components.Count}");
        return new{Schema=1,SourceCommit="68d38fbd5e2a26e6cbef6a500325a27299ddac1f",Dungeon=3,Level=5,Monsters=codes,StoryDropWithoutAccepted=story,Scales=new{GmPanelRates.World,GmPanelRates.Equipment},Rules=new{Rates=rates,Rarity=data.GetProperty("Rarity").Deserialize<int[]>(),Type=data.GetProperty("Type").Deserialize<double[]>(),Difficulty=data.GetProperty("Difficulty").Deserialize<double[]>(),Party=data.GetProperty("Party").Deserialize<double[]>(),Gold=Matrix("Gold")[4],Range=range,Gear=gear,Stacks=stacks},StackWeights=stacks.Select(r=>new{Item=r[0],Weight=(int)weight.Invoke(null,[r[0]])!}).ToArray(),WorldMaterials=world,Independent=cards,Books=new{Sources=books,Pools=pools},AdditionalProviderChecks=extra,Items=items,Components=components};
    }
}
