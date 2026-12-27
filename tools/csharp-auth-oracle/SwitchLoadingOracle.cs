using System.Reflection;
using System.Text.Json;
using FreshRoot;
using MySqlConnector;

internal static class NativeSwitchLoadingOracle
{
    private const BindingFlags Private=BindingFlags.Instance|BindingFlags.NonPublic;
    private static object File(CharStore store)=>typeof(CharStore).GetField("_file",Private)!.GetValue(store)!;
    private static JsonElement World(string connection){using var db=new MySqlConnection(connection);db.Open();using var cmd=new MySqlCommand("SELECT globals_json FROM cn100_world WHERE singleton=1",db);return JsonSerializer.Deserialize<JsonElement>((string)cmd.ExecuteScalar()!);}
    private static CharRow Physical(string connection,int id){using var db=new MySqlConnection(connection);db.Open();using var cmd=new MySqlCommand("SELECT snapshot_json FROM cn100_characters WHERE character_id=@id",db);cmd.Parameters.AddWithValue("@id",id);return JsonSerializer.Deserialize<CharRow>((string)cmd.ExecuteScalar()!)!;}
    private static async Task<byte[][]> Frames(MemoryStream stream){stream.Position=0;var frames=new List<byte[]>();while(stream.Position<stream.Length)frames.Add(await Wire.ReadServerFrameAsync(stream,CancellationToken.None));return frames.ToArray();}
    private static void Contracts(CharStore store,string owner,int variant){
        var old=File(store);var next=old.GetType().GetMethod("StageRoster")!.Invoke(old,null)!;var property=next.GetType().GetProperty("PremiumExpirations")!;var previous=(Dictionary<string,Dictionary<byte,long>>)property.GetValue(old)!;
        var owned=new Dictionary<byte,long>(previous.GetValueOrDefault(owner)??new());long now=DateTimeOffset.UtcNow.ToUnixTimeSeconds();owned[22]=variant%2==1?now+3600:0;owned[27]=variant%4>=2?now+3600:0;
        property.SetValue(next,new Dictionary<string,Dictionary<byte,long>>(previous){[owner]=owned});typeof(CharStore).GetMethod("SaveFile",Private)!.Invoke(store,[next]);
    }
    internal const int Count=16;
    internal static CharRow Seed(CharStore store,CharRow prototype,int variant){
        if(variant is <0 or >=Count)throw new ArgumentOutOfRangeException(nameof(variant));
        var cleared=NativeGuildOracle.Seed(store,prototype,0);var row=NativeSkillSwitchOracle.Seed(store,cleared,variant);Contracts(store,row.AccountId,variant);
        if(variant==2){
            var lights=((Lazy<HashSet<long>>)typeof(CharStore).GetField("VagabondLightsabers",BindingFlags.Static|BindingFlags.NonPublic)!.GetValue(null)!).Value;
            var state=System.Text.Json.Nodes.JsonNode.Parse(row.StateJson)!.AsObject();var learned=CharStore.GetSkills(row);if(!learned.TryGetValue(33,out var lightSkill)||lightSkill.Level<=0){learned[33]=(1,SkillCatalog.AllocateSlot(learned.Values.Select(value=>value.Slot).ToHashSet(),SkillBranches.Get(0,33,0x11).Active));state["skills"]=JsonSerializer.SerializeToNode(learned.Select(pair=>new[]{pair.Key,pair.Value.Level,pair.Value.Slot}).ToArray());row=row with{StateJson=state.ToJsonString()};}long item=lights.Order().First(item=>store.CanPutOn(row,item,11));var weapon=state["equipment"]!.AsArray().Single(part=>part!.AsArray()[0]!.GetValue<int>()==11)!.AsArray();weapon[1]=item;row=row with{StateJson=state.ToJsonString()};
            var old=File(store);var next=old.GetType().GetMethod("StageRoster")!.Invoke(old,null)!;next.GetType().GetProperty("Characters")!.SetValue(next,((List<CharRow>)old.GetType().GetProperty("Characters")!.GetValue(old)!).Select(stored=>stored.Id==row.Id&&stored.AccountId==row.AccountId?row:stored).ToList());typeof(CharStore).GetMethod("SaveFile",Private)!.Invoke(store,[next]);row=store.ListCharacters(row.AccountId).Single(stored=>stored.Id==row.Id);
        }
        return row;
    }
    internal static async Task<object> Read(string connection,FileLog log,string output,CharRow prototype){
        var cases=new List<object>();var replayCases=new List<object>();var dispatch=typeof(GameServer).GetMethod("DispatchAsync",Private)!;var unregister=typeof(GameServer).GetMethod("UnregisterOnline",Private)!;var current=typeof(GameServer).GetMethod("CurrentPlayer",Private)!;
        var refresh=typeof(GameServer).GetMethod("RefreshDailyFatigueAsync",Private)!;var projection=typeof(GameServer).GetMethod("ReconcileTicketProjectionAsync",Private)!;var privilege=typeof(GameServer).GetMethod("FestivalDiscount",Private)!;
        for(int variant=0;variant<24;variant++){
            var fixture=NativeGameOracle.PreviewStore(connection,log,Path.Combine(output,"switch-loading-preview"));var preview=Environment.GetEnvironmentVariable("CN100_PREVIEW_CONNECTION")!;
            var row=Seed(fixture.Store,prototype,variant%Count);var seeded=Physical(preview,row.Id);var selectionWorld=World(preview);
            var game=new GameServer(fixture.Config,fixture.Store,log,new AuthPending());using var stream=new MemoryStream();var session=new GameSession{Authed=true,Account=row.AccountId,Roster=fixture.Store.ListCharacters(row.AccountId),Phase="Roster",Stream=stream,GamePort=10019,Perks=SoloPerks.Legacy,IsLoopback=true};
            try{
                await (Task)dispatch.Invoke(game,[stream,session,"switch-loading-c4",(ushort)4,BitConverter.GetBytes(checked((ushort)session.Roster.FindIndex(role=>role.Id==row.Id)))])!;var selection=await Frames(stream);stream.SetLength(0);stream.Position=0;
                session.Phase="DungeonSelect";session.DungeonId=3;session.DungeonDifficulty=0;session.MapId=58548;session.Room=0;session.PendingRoom=(0,0,58548);session.DungeonEnteredAt=DateTimeOffset.UtcNow;
                await (Task)refresh.Invoke(game,[stream,session])!;await (Task)projection.Invoke(game,[stream,session,(ushort)37])!;stream.SetLength(0);stream.Position=0;
                if(variant==16)session.Phase="Town";if(variant==17)session.Phase="Roster";if(variant==18)session.Selected=null;if(variant==19)session.Account="switch-wrong-owner";if(variant==20)session.Authed=false;if(variant==21)unregister.Invoke(game,[session]);if(variant==22)session.DungeonId=0;if(variant==23)session.MapId=0;
                var input=Physical(preview,row.Id);var before=NativeRoomLoadingOracle.View(session);var world=World(preview);long now=DateTimeOffset.UtcNow.ToUnixTimeSeconds();bool owns=(bool)current.Invoke(game,[session])!;
                var deadlines=fixture.Store.PremiumExpirations(row.AccountId);bool contract22=deadlines.GetValueOrDefault((byte)22)>now,contract27=deadlines.GetValueOrDefault((byte)27)>now;var loadout=session.Selected==null?new SkillSwitchCN.Loadout(0,[]):fixture.Store.ActiveSwitch(session.Selected);
                await (Task)dispatch.Invoke(game,[stream,session,"switch-loading-c37",(ushort)37,Array.Empty<byte>()])!;
                cases.Add(new{Name=$"switch-loading-{variant}",Variant=variant,Now=now,Seeded=seeded,BeforeSelectionWorld=selectionWorld,Input=input,Final=Physical(preview,row.Id),InputWorld=world,AfterWorld=World(preview),BeforeRuntime=before,Runtime=NativeRoomLoadingOracle.View(session),Selected=session.Selected!=null,CurrentOwner=owns,HasRoom=session.Perks.HasRoom,RoomType=session.Perks.RoomType,SkillContract=contract27,GrowthContract=contract22,PrivilegeEnabled=(bool)privilege.Invoke(game,[session])!,PrivilegeUntil=session.PrivilegeTo.ToUnixTimeSeconds(),Loadout=loadout,SelectionFrames=selection,Frames=await Frames(stream)});
                if(variant<Count){
                    stream.SetLength(0);stream.Position=0;await (Task)refresh.Invoke(game,[stream,session])!;await (Task)projection.Invoke(game,[stream,session,(ushort)37])!;stream.SetLength(0);stream.Position=0;
                    var replayInput=Physical(preview,row.Id);var replayBefore=NativeRoomLoadingOracle.View(session);var replayWorld=World(preview);long replayNow=DateTimeOffset.UtcNow.ToUnixTimeSeconds();
                    var replayLoadout=fixture.Store.ActiveSwitch(session.Selected);byte[] replayBody=[255,1,2,3,0,255];
                    await (Task)dispatch.Invoke(game,[stream,session,"switch-loading-replay-c37",(ushort)37,replayBody])!;
                    replayCases.Add(new{Name=$"switch-loading-replay-{variant}",Variant=variant,Now=replayNow,Input=replayInput,Final=Physical(preview,row.Id),InputWorld=replayWorld,AfterWorld=World(preview),BeforeRuntime=replayBefore,Runtime=NativeRoomLoadingOracle.View(session),Selected=session.Selected!=null,CurrentOwner=(bool)current.Invoke(game,[session])!,HasRoom=session.Perks.HasRoom,RoomType=session.Perks.RoomType,SkillContract=fixture.Store.PremiumExpirations(row.AccountId).GetValueOrDefault((byte)27)>replayNow,GrowthContract=fixture.Store.PremiumExpirations(row.AccountId).GetValueOrDefault((byte)22)>replayNow,PrivilegeEnabled=(bool)privilege.Invoke(game,[session])!,PrivilegeUntil=session.PrivilegeTo.ToUnixTimeSeconds(),Loadout=replayLoadout,RequestBody=replayBody,Frames=await Frames(stream)});
                }
            }finally{session.Stream=null;unregister.Invoke(game,[session]);}
        }
        Console.WriteLine($"CSHARP_SWITCH_LOADING_SOURCE_PASS cases={cases.Count} C4=actual C37=actual nonempty=source contracts22+27=independent");
        return new{SourceCommit="68d38fbd5e2a26e6cbef6a500325a27299ddac1f",Cases=cases,ReplayCases=replayCases};
    }
}