using System.Collections;
using System.IO.Compression;
using System.Reflection;
using System.Text.Json;
using System.Text.Json.Nodes;
using FreshRoot;
using MySqlConnector;

internal static class NativeOrdinaryThreeCombatOracle
{
    private const BindingFlags StaticPrivate=BindingFlags.Static|BindingFlags.NonPublic;
    private const BindingFlags Private=BindingFlags.Instance|BindingFlags.NonPublic;
    internal const int Count=16;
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
    // All actual base placements for the independently registered route.
    // Min/max/seeded tapes exercise the complete original provider order,
    // without using a captured wire body as a native production reward.
    internal static object BaseLootTapes(uint dungeon){
        var cases=new List<object>();
        foreach(uint map in Packets.DungeonRooms(dungeon))foreach(var actor in Packets.BaseRoomMonsters(map)){
            for(int mode=0;mode<3;mode++){
                var rng=new TraceRandom(checked((int)map+actor.Item1),mode);
                var loot=DungeonRewards.StoryLoot(actor.Item3,actor.Item4,0,1,rng,true);
                DungeonRewards.AppendIndependentMaterials(loot,actor.Item2,rng);
                DungeonRewards.AppendMonsterItems(loot,map,actor.Item2,0,rng);
                DungeonRewards.AppendStoryFragments(loot,map,actor.Item2,0,rng);
                DungeonRewards.AppendStoryStones(loot,dungeon,0,map,actor.Item1,actor.Item2,0,rng);
                DungeonRewards.AppendStoryBooks(loot,map,actor.Item2,actor.Item4==5,rng);
                cases.Add(new{Map=map,Actor=actor.Item1,Monster=actor.Item2,Level=actor.Item3,Kind=actor.Item4,Mode=mode,Calls=rng.Calls,Loot=Rows(loot)});
            }
        }
        Console.WriteLine($"CSHARP_ORDINARY_DUNGEON{dungeon}_LOOT_SOURCE_PASS cases={cases.Count} actual-original-providers=true");
        return new{Cases=cases,Equipment=GmPanelRates.Equipment,World=GmPanelRates.World};
    }
    // Gate19 has five source-allowed difficulties. Each actual placement
    // gets original seeded/minimum/maximum tapes per difficulty.
    internal static object Gate19LootTapes(uint dungeon)
    {
        if(dungeon is not(101 or 102 or 103 or 104))throw new ArgumentOutOfRangeException(nameof(dungeon));
        var cases=new List<object>();
        foreach(uint map in Packets.DungeonRooms(dungeon))
        foreach(var actor in Packets.BaseRoomMonsters(map))
        for(int difficulty=0;difficulty<=4;difficulty++)
        for(int mode=0;mode<3;mode++)
        {
            var rng=new TraceRandom(checked((int)map+actor.Item1+difficulty),mode);
            var loot=DungeonRewards.StoryLoot(actor.Item3,actor.Item4,difficulty,1,rng,true);
            DungeonRewards.AppendIndependentMaterials(loot,actor.Item2,rng);
            DungeonRewards.AppendMonsterItems(loot,map,actor.Item2,difficulty,rng);
            DungeonRewards.AppendStoryFragments(loot,map,actor.Item2,difficulty,rng);
            DungeonRewards.AppendStoryStones(loot,dungeon,0,map,actor.Item1,actor.Item2,difficulty,rng);
            DungeonRewards.AppendStoryBooks(loot,map,actor.Item2,actor.Item4==5,rng);
            cases.Add(new{Map=map,Actor=actor.Item1,Monster=actor.Item2,Level=actor.Item3,
                Kind=actor.Item4,Difficulty=difficulty,Mode=mode,Calls=rng.Calls,Loot=Rows(loot)});
        }
        Console.WriteLine($"CSHARP_GATE19_LOOT_TAPE_PASS dungeon={dungeon} cases={cases.Count} five-difficulties=true");
        return new{Cases=cases,Equipment=GmPanelRates.Equipment,World=GmPanelRates.World};
    }
    internal static object Gate32LootTapes(uint dungeon)
    {
        if(dungeon is not(190 or 191 or 192 or 193 or 194))throw new ArgumentOutOfRangeException(nameof(dungeon));
        var cases=new List<object>();
        foreach(uint map in Packets.DungeonRooms(dungeon))
        foreach(var actor in Packets.BaseRoomMonsters(map))
        for(int difficulty=0;difficulty<=4;difficulty++)
        for(int mode=0;mode<3;mode++)
        {
            var rng=new TraceRandom(checked((int)map+actor.Item1+difficulty),mode);
            var loot=DungeonRewards.StoryLoot(actor.Item3,actor.Item4,difficulty,1,rng,true);
            DungeonRewards.AppendIndependentMaterials(loot,actor.Item2,rng);
            DungeonRewards.AppendMonsterItems(loot,map,actor.Item2,difficulty,rng);
            DungeonRewards.AppendStoryFragments(loot,map,actor.Item2,difficulty,rng);
            DungeonRewards.AppendStoryStones(loot,dungeon,0,map,actor.Item1,actor.Item2,difficulty,rng);
            DungeonRewards.AppendStoryBooks(loot,map,actor.Item2,actor.Item4==5,rng);
            cases.Add(new{Map=map,Actor=actor.Item1,Monster=actor.Item2,Level=actor.Item3,
                Kind=actor.Item4,Difficulty=difficulty,Mode=mode,Calls=rng.Calls,Loot=Rows(loot)});
        }
        Console.WriteLine($"CSHARP_GATE32_LOOT_TAPE_PASS dungeon={dungeon} cases={cases.Count} five-difficulties=true");
        return new{Cases=cases,Equipment=GmPanelRates.Equipment,World=GmPanelRates.World};
    }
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
    private static JsonElement World(string connection){using var db=new MySqlConnection(connection);db.Open();using var cmd=new MySqlCommand("SELECT globals_json FROM cn100_world WHERE singleton=1",db);return JsonSerializer.Deserialize<JsonElement>((string)cmd.ExecuteScalar()!);}
    private static CharRow Physical(string connection,int id){using var db=new MySqlConnection(connection);db.Open();using var cmd=new MySqlCommand("SELECT snapshot_json FROM cn100_characters WHERE character_id=@id",db);cmd.Parameters.AddWithValue("id",id);return JsonSerializer.Deserialize<CharRow>((string)cmd.ExecuteScalar()!)!;}
    private static CharRow[] Roster(string connection,string account){using var db=new MySqlConnection(connection);db.Open();using var cmd=new MySqlCommand("SELECT snapshot_json FROM cn100_characters WHERE account_id=@owner ORDER BY character_id",db);cmd.Parameters.AddWithValue("owner",account);using var reader=cmd.ExecuteReader();var rows=new List<CharRow>();while(reader.Read())rows.Add(JsonSerializer.Deserialize<CharRow>(reader.GetString(0))!);return rows.ToArray();}
    private static async Task<byte[][]> Frames(MemoryStream stream){stream.Position=0;var frames=new List<byte[]>();while(stream.Position<stream.Length)frames.Add(await Wire.ReadServerFrameAsync(stream,CancellationToken.None));return frames.ToArray();}
    internal static CharRow Seed(CharStore store,CharRow prototype,int variant){
        if(variant is <0 or >=Count)throw new ArgumentOutOfRangeException(nameof(variant));var row=NativeTownExitOracle.Seed(store,prototype,0);int level=variant switch{2=>69,3=>99,4 or 5 or 9=>100,6=>10,7=>17,8=>70,_=>1};
        var state=JsonNode.Parse(row.StateJson)!.AsObject();state["level"]=level;state["exp"]=CharStore.TotalExpForLevel(level);if(variant==1)state["exp"]=CharStore.TotalExpForLevel(2)-1;if(variant is 2 or 3)state["exp"]=CharStore.TotalExpForLevel(level+1)-1;
        state["tutorial_finished"]=true;state["accepted_quests"]=new JsonArray();state["completed_quests"]=new JsonArray();if(variant==5)state["grow_type"]=17;state.Remove("town_rest_seconds");
        return(CharRow?)typeof(CharStore).GetMethod("CommitCharacterState",Private,null,[typeof(CharRow),typeof(string),typeof(int)],null)!.Invoke(store,[store.FindCharacter(row.Id),state.ToJsonString(),level])??throw new InvalidDataException("Original ordinary combat seed rejected");
    }
    internal static async Task<object> Read(string connection,FileLog log,string output,CharRow prototype){
        var cases=new List<object>();var dispatch=typeof(GameServer).GetMethod("DispatchAsync",Private)!;var core=typeof(GameServer).GetMethod("DispatchCoreAsync",Private)!;var current=typeof(GameServer).GetMethod("CurrentPlayer",Private)!;var unregister=typeof(GameServer).GetMethod("UnregisterOnline",Private)!;var activity=typeof(GameServer).GetMethod("ActivityRecommended",Private)!;
        for(int variant=0;variant<Count;variant++){
            var fixture=NativeGameOracle.PreviewStore(connection,log,Path.Combine(output,"ordinary-three-combat-preview"));var seed=Seed(fixture.Store,prototype,variant);string sql=Environment.GetEnvironmentVariable("CN100_PREVIEW_CONNECTION")!;var initial=Physical(sql,seed.Id);var initialWorld=World(sql);var game=new GameServer(fixture.Config,fixture.Store,log,new AuthPending());using var stream=new MemoryStream();var s=new GameSession{Authed=true,Account=seed.AccountId,Roster=fixture.Store.ListCharacters(seed.AccountId),Phase="Roster",Stream=stream,GamePort=10019,Perks=SoloPerks.Legacy,IsLoopback=true};
            async Task<byte[][]> Call(ushort op,byte[] body){stream.SetLength(0);stream.Position=0;await(Task)dispatch.Invoke(game,[stream,s,"ordinary-three-combat-source",op,body])!;return await Frames(stream);}
            async Task<object> Hit(string kind,uint actor){var row=s.Selected!;var physical=Physical(sql,row.Id);var world=World(sql);var roster=Roster(sql,row.AccountId);var before=NativeRoomLoadingOracle.View(s);var keys=s.GroundDrops.Keys.ToHashSet();bool owns=(bool)current.Invoke(game,[s])!;bool recommended=(bool)activity.Invoke(game,[s,row,false])!;long now=DateTimeOffset.UtcNow.ToUnixTimeSeconds();byte[] body=BitConverter.GetBytes(actor);if(variant==10){body=new byte[100];BitConverter.GetBytes(actor).CopyTo(body,0);}if(variant==12){body=new byte[70];BitConverter.GetBytes(actor).CopyTo(body,0);body[68]=7;}
                stream.SetLength(0);stream.Position=0;var args=new object?[core.GetParameters().Length];args[0]=stream;args[1]=s;args[2]="ordinary-three-combat-core";args[3]=(ushort)39;args[4]=body;await(Task)core.Invoke(game,args)!;
                return new{Name=$"ordinary3-combat-{variant}-{kind}",Kind=kind,Now=now,ClockAfter=DateTimeOffset.UtcNow.ToUnixTimeSeconds(),Body=body,PhysicalBeforeRow=physical,PhysicalAfterRow=Physical(sql,row.Id),BeforeWorld=world,AfterWorld=World(sql),SourceOwnerRoster=roster,RuntimeBefore=before,RuntimeAfter=NativeRoomLoadingOracle.View(s),CurrentOwner=owns,Recommended=recommended,BattlePassOpen=(bool)typeof(GameServer).GetMethod("BattlePassOpen",Private)!.Invoke(game,[])!,Frames=await Frames(stream),MasteryAfter=s.LastMasteryExperience,ObservedLoot=s.GroundDrops.Values.Where(d=>!keys.Contains(d.Key)).Select(d=>new{d.Item,d.Count}).ToArray()};}
            try{
                var selection=await Call(4,BitConverter.GetBytes(checked((ushort)s.Roster.FindIndex(r=>r.Id==seed.Id))));s.Phase="Town";s.Town=38;s.Area=2;s.X=300;s.Y=250;s.Dir=5;var entering=await Call(16,[3,0,0,0,0]);var loading=await Call(37,[]);
                if(s.ActiveDungeonRoute!=null||s.SirocoChainQuest!=0||s.DungeonId!=3||s.AcceptedQuests.Count!=0)throw new InvalidDataException("Original ordinary combat scope not empty base route");
                var commands=new List<object>();if(variant==11)s.PlayerDead=true;if(variant==12)s.SettlementStarted=true;if(variant==13)s.KilledByMap[s.MapId]=new(){9999};if(variant==14)commands.Add(await Hit("unknown",65535));if(variant==15)unregister.Invoke(game,[s]);
                var first=Packets.BaseRoomMonsters(s.MapId).First().Item1;commands.Add(await Hit("first",first));commands.Add(await Hit("repeat",first));
                if(variant==0){var rooms=Packets.DungeonRooms(3);foreach(int index in new[]{0,1,3,4,2,4,5}){uint map=rooms[index];if(s.MapId!=map){Packets.TryOrdinaryRoomCoordinates(3,index,map,out var x,out var y);await Call(45,[x,y]);await Call(37,[]);if(s.MapId!=map||s.Phase!="Dungeon")throw new InvalidDataException("Original six-room walk denied");}foreach(var actor in Packets.BaseRoomMonsters(map)){if(s.KilledByMap.TryGetValue(map,out var dead)&&dead.Contains(actor.Item1))continue;commands.Add(await Hit($"map-{map}-actor-{actor.Item1}",actor.Item1));}}}
                if(variant==11){s.MapId=58553;s.Room=5;s.Phase="Dungeon";s.SettlementStarted=false;s.SettlementPublished=false;s.PlayerDead=true;s.KilledByMap[58553]=Packets.BaseRoomMonsters(58553).Where(m=>m.Item1!=430).Select(m=>(uint)m.Item1).ToHashSet();commands.Add(await Hit("boss-while-dead",430));}
                cases.Add(new{Name=$"ordinary3-combat-family-{variant}",Variant=variant,PhysicalInputRow=initial,BeforeWorld=initialWorld,SelectionFrames=selection,EntryFrames=entering,LoadingFrames=loading,Commands=commands,PhysicalFinalRow=Physical(sql,seed.Id),AfterWorld=World(sql),OperatingSettings=fixture.Store.OperatingRules()});
            }finally{s.Stream=null;unregister.Invoke(game,[s]);}
        }
        Console.WriteLine($"CSHARP_ORDINARY3_COMBAT_CORE_SOURCE_PASS families={cases.Count} maps=6 random=observed-structured-outcome core=actual xp=original wear=original clear=original");return new{Cases=cases};
    }
}
