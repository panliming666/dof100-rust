using System.Reflection;
using System.Text.Json;
using System.Text.Json.Nodes;
using FreshRoot;
using MySqlConnector;

internal static class NativeTownRestOracle
{
    private const BindingFlags Private=BindingFlags.Instance|BindingFlags.NonPublic;
    private const BindingFlags Static=BindingFlags.Static|BindingFlags.Public|BindingFlags.NonPublic;
    private static readonly Type Timer=typeof(GameServer).GetNestedType("TownRest",BindingFlags.NonPublic)!;
    private static object NewTimer(int character,long left,long tick,bool running,int display){var timer=Activator.CreateInstance(Timer,true)!;foreach(var field in new (string,object)[]{("Character",character),("LeftMs",left),("Tick",tick),("Running",running),("Display",display)})Timer.GetField(field.Item1,Private)!.SetValue(timer,field.Item2);return timer;}
    private static object View(object timer)=>new{Character=(int)Timer.GetField("Character",Private)!.GetValue(timer)!,LeftMs=(long)Timer.GetField("LeftMs",Private)!.GetValue(timer)!,Tick=(long)Timer.GetField("Tick",Private)!.GetValue(timer)!,Running=(bool)Timer.GetField("Running",Private)!.GetValue(timer)!,Display=(int)Timer.GetField("Display",Private)!.GetValue(timer)!};
    private static object Table(GameServer game)=>typeof(GameServer).GetField("_townRests",Private)!.GetValue(game)!;
    private static object? Cache(GameServer game,GameSession session){var table=Table(game);object?[] args=[session,null];return (bool)table.GetType().GetMethod("TryGetValue")!.Invoke(table,args)!?View(args[1]!):null;}
    private static void Put(GameServer game,GameSession session,object? timer){var table=Table(game);table.GetType().GetMethod("Remove")!.Invoke(table,[session]);if(timer!=null)table.GetType().GetMethod("Add")!.Invoke(table,[session,timer]);}
    private static CharRow Physical(string connection,int id){using var db=new MySqlConnection(connection);db.Open();using var cmd=new MySqlCommand("SELECT snapshot_json FROM cn100_characters WHERE character_id=@id",db);cmd.Parameters.AddWithValue("id",id);return JsonSerializer.Deserialize<CharRow>((string)cmd.ExecuteScalar()!)!;}
    private static (long Revision,JsonElement Globals) World(string connection){using var db=new MySqlConnection(connection);db.Open();using var cmd=new MySqlCommand("SELECT revision,globals_json FROM cn100_world WHERE singleton=1",db);using var reader=cmd.ExecuteReader();if(!reader.Read())throw new InvalidDataException();return(reader.GetInt64(0),JsonSerializer.Deserialize<JsonElement>(reader.GetString(1)));}
    private static void Fault(string connection,bool add){using var db=new MySqlConnection(connection);db.Open();using var cmd=new MySqlCommand(add?"CREATE TRIGGER town_rest_source_fault BEFORE UPDATE ON cn100_world FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='source rest failure'":"DROP TRIGGER IF EXISTS town_rest_source_fault",db);cmd.ExecuteNonQuery();}
    private static async Task<byte[][]> Frames(MemoryStream stream){stream.Position=0;var frames=new List<byte[]>();while(stream.Position<stream.Length)frames.Add(await Wire.ReadServerFrameAsync(stream,CancellationToken.None));return frames.ToArray();}
    internal static async Task<object> Read(string connection,FileLog log,string output,CharRow prototype){
        var cases=new List<object>();var worlds=new List<JsonElement>();var indices=new Dictionary<string,int>();
        int WorldIndex(JsonElement world){string text=world.GetRawText();if(indices.TryGetValue(text,out int index))return index;index=worlds.Count;indices.Add(text,index);worlds.Add(world);return index;}
        var dispatch=typeof(GameServer).GetMethod("DispatchAsync",Private)!;var unregister=typeof(GameServer).GetMethod("UnregisterOnline",Private)!;var current=typeof(GameServer).GetMethod("CurrentPlayer",Private)!;var commit=typeof(CharStore).GetMethod("CommitCharacterState",Private,null,[typeof(CharRow),typeof(string)],null)!;
        for(int variant=0;variant<34;variant++){
            var fixture=NativeGameOracle.PreviewStore(connection,log,Path.Combine(output,"town-rest-preview"));string sql=Environment.GetEnvironmentVariable("CN100_PREVIEW_CONNECTION")!;
            var state=JsonNode.Parse(CharStore.NewState(0,20,1))!.AsObject();state["tutorial_finished"]=true;state["gold"]=100000;var seed=prototype with{Job=0,Level=20,StateJson=state.ToJsonString()};NativeGuildOracle.Seed(fixture.Store,seed,0);seed=NativeSocialStateOracle.Seed(fixture.Store,seed,0);
            var game=new GameServer(fixture.Config,fixture.Store,log,new AuthPending());using var stream=new MemoryStream();var s=new GameSession{Authed=true,Account=seed.AccountId,Roster=fixture.Store.ListCharacters(seed.AccountId),Stream=stream,Phase="Roster",GamePort=10019,Perks=SoloPerks.Legacy,IsLoopback=true};bool fault=variant is 16 or 17 or 18 or 30;
            try{
                await (Task)dispatch.Invoke(game,[stream,s,"town-rest-setup",(ushort)4,BitConverter.GetBytes(checked((ushort)s.Roster.FindIndex(row=>row.Id==seed.Id)))])!;
                state=JsonNode.Parse(s.Selected!.StateJson)!.AsObject();state["town_rest_seconds"]=variant==11?9999:variant is 13 or 33?0:600;if(variant==12)state["town_rest_seconds"]=null;if(variant is 14 or 29)state.Remove("town_rest_seconds");
                var row=(CharRow)commit.Invoke(fixture.Store,[s.Selected,state.ToJsonString()])!;s.Selected=row;s.Roster=fixture.Store.ListCharacters(row.AccountId);s.Phase=variant is 6 or 8 or 9 or 16 or 18?"Dungeon":variant==21?"Selected":"Town";
                long elapsed=variant is 4 or 17?600000:variant==5?600001:variant is 2 or 6 or 13 or 16 or 21 or 24 or 30 or 31?12001:variant==3?11900:0;
                object? timer=variant is 0 or 9 or 11 or 12?null:NewTimer(variant is 10 or 28?row.Id+1:row.Id,variant is 15 or 26 or 33?0:600000,Environment.TickCount64-elapsed,variant is not (7 or 8),variant is 22?50:variant is 33?3:50);Put(game,s,timer);
                if(variant is 19 or 31 or 32)s.Selected=null;if(variant is 20 or 27)s.Account="rest_foreign_owner";
                string action=variant is >=24 and <=31?"leave":variant is 22 or 23 or 32 or 33?"profile":"update";bool nonempty=variant!=23;
                var before=Physical(sql,row.Id);var world=World(sql);int index=WorldIndex(world.Globals);bool selected=s.Selected!=null;bool owner=(bool)current.Invoke(game,[s])!;var beforeCache=Cache(game,s);stream.SetLength(0);stream.Position=0;long now=DateTimeOffset.UtcNow.ToUnixTimeSeconds();long tick=Environment.TickCount64;
                if(fault)Fault(sql,true);
                try{if(action=="update")await (Task)typeof(GameServer).GetMethod("UpdateTownRestAsync",Private)!.Invoke(game,[stream,s])!;else if(action=="leave")typeof(GameServer).GetMethod("LeaveRest",Private)!.Invoke(game,[s,row.Id]);else typeof(GameServer).GetMethod("ApplyTownRest",Private)!.Invoke(game,[s,nonempty?new byte[1]:Array.Empty<byte>()]);}finally{if(fault)Fault(sql,false);}
                long afterTick=Environment.TickCount64;var after=World(sql);
                cases.Add(new{Name=$"town-rest-{variant}",Variant=variant,Action=action,Now=now,TickBefore=tick,TickAfter=afterTick,Input=before,Final=Physical(sql,row.Id),Selected=selected,CurrentOwner=owner,Owner=s.Account,Character=row.Id,Phase=s.Phase,StoreOk=!fault,Nonempty=nonempty,CacheBefore=beforeCache,CacheAfter=Cache(game,s),WorldIndex=index,BeforeRevision=world.Revision,AfterRevision=after.Revision,AfterWorldIndex=WorldIndex(after.Globals),Frames=await Frames(stream)});
            }finally{s.Stream=null;unregister.Invoke(game,[s]);}
        }
        var staminaCases=new List<object>();
        for(int variant=0;variant<30;variant++){
            int level=variant switch{0 or 28=>1,1=>5,2=>6,3=>19,5=>21,6=>50,7=>98,8=>99,9=>100,_=>20};
            var fixture=NativeGameOracle.PreviewStore(connection,log,Path.Combine(output,"town-stamina-preview"));string sql=Environment.GetEnvironmentVariable("CN100_PREVIEW_CONNECTION")!;
            var state=JsonNode.Parse(CharStore.NewState(0,level,1))!.AsObject();state["tutorial_finished"]=true;state["gold"]=100000;var seed=prototype with{Job=0,Level=level,StateJson=state.ToJsonString()};NativeGuildOracle.Seed(fixture.Store,seed,0);seed=NativeSocialStateOracle.Seed(fixture.Store,seed,0);
            var game=new GameServer(fixture.Config,fixture.Store,log,new AuthPending());using var stream=new MemoryStream();var s=new GameSession{Authed=true,Account=seed.AccountId,Roster=fixture.Store.ListCharacters(seed.AccountId),Stream=stream,Phase="Roster",GamePort=10019,Perks=SoloPerks.Legacy,IsLoopback=true};bool fault=variant==23;
            try{
                await (Task)dispatch.Invoke(game,[stream,s,"town-stamina-setup",(ushort)4,BitConverter.GetBytes(checked((ushort)s.Roster.FindIndex(row=>row.Id==seed.Id)))])!;
                state=JsonNode.Parse(s.Selected!.StateJson)!.AsObject();state["town_rest_seconds"]=variant==16?0:variant==26?9999:600;if(variant==27)state["town_rest_seconds"]="600";if(variant==25)state.Remove("town_rest_seconds");state["gold"]=variant is 10 or 29?0:variant==11?2777:variant==12?2776:100000;
                var row=(CharRow)commit.Invoke(fixture.Store,[s.Selected,state.ToJsonString()])!;s.Selected=row;s.Roster=fixture.Store.ListCharacters(row.AccountId);s.Phase=variant==20?"Dungeon":"Town";
                Put(game,s,variant==14?null:NewTimer(row.Id,600000,Environment.TickCount64-(variant==15?600000:0),true,variant==29?-1:50));if(variant==21)s.Selected=null;if(variant==22)s.Account="stamina_foreign_owner";if(variant==24){unregister.Invoke(game,[s]);Put(game,s,NewTimer(row.Id,600000,Environment.TickCount64,true,50));}
                byte[] body=variant==17?new byte[1]:variant==18?new byte[3]:variant==19?new byte[]{2,0}:variant is 13 or 14 or 28?new byte[]{1,0}:new byte[2];
                for(int command=0;command<2;command++){
                    var before=Physical(sql,row.Id);var world=World(sql);int index=WorldIndex(world.Globals);bool selected=s.Selected!=null;bool owner=(bool)current.Invoke(game,[s])!;var beforeCache=Cache(game,s);stream.SetLength(0);stream.Position=0;long now=DateTimeOffset.UtcNow.ToUnixTimeSeconds();long tick=Environment.TickCount64;
                    if(fault)Fault(sql,true);
                    try{
                        await (Task)typeof(GameServer).GetMethod("DispatchCoreAsync",Private)!.Invoke(game,[stream,s,"town-stamina-core",(ushort)9,body,null,null])!;
                        long coreTick=Environment.TickCount64;var coreRow=Physical(sql,row.Id);var coreWorld=World(sql);var coreCache=Cache(game,s);var coreFrames=await Frames(stream);stream.SetLength(0);stream.Position=0;long postTick=Environment.TickCount64;
                        await (Task)typeof(GameServer).GetMethod("UpdateTownRestAsync",Private)!.Invoke(game,[stream,s])!;long afterTick=Environment.TickCount64;var finalWorld=World(sql);
                        staminaCases.Add(new{Name=$"town-stamina-{variant}-{command}",Variant=variant,Now=now,TickBefore=tick,CoreTickAfter=coreTick,PostTickBefore=postTick,TickAfter=afterTick,Input=before,CoreRow=coreRow,Final=Physical(sql,row.Id),Selected=selected,CurrentOwner=owner,Phase=s.Phase,StoreOk=!fault,Body=body,CacheBefore=beforeCache,CoreCache=coreCache,CacheAfter=Cache(game,s),WorldIndex=index,CoreWorldIndex=WorldIndex(coreWorld.Globals),AfterWorldIndex=WorldIndex(finalWorld.Globals),BeforeRevision=world.Revision,CoreRevision=coreWorld.Revision,AfterRevision=finalWorld.Revision,Frames=coreFrames,PostFrames=await Frames(stream)});
                    }finally{if(fault)Fault(sql,false);}
                }
            }finally{s.Stream=null;unregister.Invoke(game,[s]);}
        }
        Console.WriteLine($"CSHARP_TOWN_REST_SOURCE_PASS cases={cases.Count} stamina={staminaCases.Count} source=UpdateTownRest-LeaveRest-ApplyTownRest-C9 persistence=actual failure=real-world-trigger cache=private-original c9-post=actual-update");
        return new{Cases=cases,StaminaCases=staminaCases,Worlds=worlds};
    }
    internal static object Metadata()=>new{Schema=1,SourceCommit="68d38fbd5e2a26e6cbef6a500325a27299ddac1f",Prices=(int[])typeof(CharStore).GetField("StaminaRecoveryGold",Static)!.GetValue(null)!,Stamina=Enumerable.Range(-5,616).Select(seconds=>new{Seconds=seconds,Value=(byte)typeof(GameServer).GetMethod("TownStamina",Static)!.Invoke(null,[seconds])!}).ToArray()};
    internal static object ReadClock(CharRow prototype){
        var current=Timer.GetMethod("Current",Private)!;var reset=Timer.GetMethod("Reset",Private)!;var cases=new List<object>();var resets=new List<object>();
        foreach(long left in new long[]{0,1,999,1000,1001,12000,600000})foreach(long elapsed in new long[]{-1001,-1,0,1,999,1000,1001,12000,599999,600000,600001})foreach(bool running in new[]{false,true}){
            long tick=Environment.TickCount64-elapsed;var timer=NewTimer(prototype.Id,left,tick,running,-1);long begin=Environment.TickCount64;int seconds=(int)current.Invoke(timer,null)!;long end=Environment.TickCount64;
            cases.Add(new{Input=View(timer),TickBefore=begin,TickAfter=end,Seconds=seconds});
        }
        foreach(int seconds in new[]{-1,0,1,12,599,600,601})foreach(bool running in new[]{false,true}){var timer=NewTimer(prototype.Id,7,-1,true,5);long begin=Environment.TickCount64;reset.Invoke(timer,[seconds,running]);long end=Environment.TickCount64;resets.Add(new{Seconds=seconds,Running=running,TickBefore=begin,TickAfter=end,Final=View(timer)});}
        var readings=new List<object>();
        foreach(string raw in new[]{"{}","{\"town_rest_seconds\":null}","{\"town_rest_seconds\":\"600\"}","{\"town_rest_seconds\":-1}","{\"town_rest_seconds\":0}","{\"town_rest_seconds\":1}","{\"town_rest_seconds\":12}","{\"town_rest_seconds\":599}","{\"town_rest_seconds\":600}","{\"town_rest_seconds\":601}","{\"town_rest_seconds\":2147483648}","{\"town_rest_seconds\":6.0}","{\"nested\":{\"town_rest_seconds\":600}}","{\"proof\":\"town_rest_seconds\"}","{\"town_rest_seconds\":600,\"town_rest_seconds\":1}"}){var row=prototype with{StateJson=raw};readings.Add(new{Row=row,Seconds=CharStore.RestSeconds(row)});}
        Console.WriteLine($"CSHARP_TOWN_REST_CLOCK_SOURCE_PASS current={cases.Count} reset={resets.Count} readings={readings.Count} tick=actual-window stamina=source prices=source");
        return new{Metadata=Metadata(),Cases=cases,Resets=resets,Readings=readings};
    }
}
