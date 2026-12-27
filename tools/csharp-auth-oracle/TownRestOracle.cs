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
    private static object? Cache(GameServer game,GameSession session){var table=Table(game);object?[] args=[session,null];return (bool)table.GetType().GetMethod("TryGetValue",[typeof(GameSession),Timer.MakeByRefType()])!.Invoke(table,args)!?View(args[1]!):null;}
    private static void Put(GameServer game,GameSession session,object? timer){var table=Table(game);table.GetType().GetMethod("Remove",[typeof(GameSession)])!.Invoke(table,[session]);if(timer!=null)table.GetType().GetMethod("Add",[typeof(GameSession),Timer])!.Invoke(table,[session,timer]);}
    private static CharRow Physical(string connection,int id){using var db=new MySqlConnection(connection);db.Open();using var cmd=new MySqlCommand("SELECT snapshot_json FROM cn100_characters WHERE character_id=@id",db);cmd.Parameters.AddWithValue("id",id);return JsonSerializer.Deserialize<CharRow>((string)cmd.ExecuteScalar()!)!;}
    private static (long Revision,JsonElement Globals) World(string connection){using var db=new MySqlConnection(connection);db.Open();using var cmd=new MySqlCommand("SELECT revision,globals_json FROM cn100_world WHERE singleton=1",db);using var reader=cmd.ExecuteReader();if(!reader.Read())throw new InvalidDataException();return(reader.GetInt64(0),JsonSerializer.Deserialize<JsonElement>(reader.GetString(1)));}
    private static void Fault(string connection,bool add){using var db=new MySqlConnection(connection);db.Open();using var cmd=new MySqlCommand(add?"CREATE TRIGGER town_rest_source_fault BEFORE UPDATE ON cn100_world FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='source rest failure'":"DROP TRIGGER IF EXISTS town_rest_source_fault",db);cmd.ExecuteNonQuery();}
    private static void LeaveFault(string connection,bool add){using var db=new MySqlConnection(connection);db.Open();using var cmd=new MySqlCommand(add?"CREATE TRIGGER town_rest_leave_fault BEFORE UPDATE ON cn100_characters FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='source leave rest failure'":"DROP TRIGGER IF EXISTS town_rest_leave_fault",db);cmd.ExecuteNonQuery();}
    private static async Task<byte[][]> Frames(MemoryStream stream){stream.Position=0;var frames=new List<byte[]>();while(stream.Position<stream.Length)frames.Add(await Wire.ReadServerFrameAsync(stream,CancellationToken.None));return frames.ToArray();}
    private static int[] OwnedOnline(GameServer game,GameSession session)=>((IEnumerable<KeyValuePair<int,GameSession>>)typeof(GameServer).GetField("_online",Private)!.GetValue(game)!).Where(pair=>pair.Value==session).Select(pair=>pair.Key).ToArray();
    private static CharRow[] PhysicalOwner(string connection,string owner){using var db=new MySqlConnection(connection);db.Open();using var cmd=new MySqlCommand("SELECT snapshot_json FROM cn100_characters WHERE account_id=@owner ORDER BY ordinal_value,character_id",db);cmd.Parameters.AddWithValue("owner",owner);using var reader=cmd.ExecuteReader();var rows=new List<CharRow>();while(reader.Read())rows.Add(JsonSerializer.Deserialize<CharRow>(reader.GetString(0))!);return rows.ToArray();}
    internal static async Task<object> ReadSelectionSessions(string connection,FileLog log,string output,CharRow prototype){
        var chains=new List<object>();var worlds=new List<JsonElement>();var indices=new Dictionary<string,int>();
        int Index(JsonElement world){string text=world.GetRawText();if(indices.TryGetValue(text,out int index))return index;index=worlds.Count;indices.Add(text,index);worlds.Add(world);return index;}
        var dispatch=typeof(GameServer).GetMethod("DispatchAsync",Private)!;var unregister=typeof(GameServer).GetMethod("UnregisterOnline",Private)!;var commit=typeof(CharStore).GetMethod("CommitCharacterState",Private,null,[typeof(CharRow),typeof(string),typeof(int)],null)!;
        for(int variant=0;variant<6;variant++){
            var fixture=NativeGameOracle.PreviewStore(connection,log,Path.Combine(output,"town-rest-selection-preview"));string sql=Environment.GetEnvironmentVariable("CN100_PREVIEW_CONNECTION")!;
            JsonObject State(){var state=JsonNode.Parse(CharStore.NewState(0,20,1))!.AsObject();state["tutorial_finished"]=true;state["town_rest_seconds"]=600;state["gold"]=100000;return state;}
            var first=prototype with{Job=0,Level=20,StateJson=State().ToJsonString()};NativeGuildOracle.Seed(fixture.Store,first,0);first=NativeSocialStateOracle.Seed(fixture.Store,first,0);
            var created=fixture.Store.CreateCharacter(first.AccountId,$"休切{variant:D2}",0,1,0)??throw new InvalidDataException("Original second rest character creation failed");var second=(CharRow?)commit.Invoke(fixture.Store,[created,State().ToJsonString(),20])??throw new InvalidDataException("Original second rest character setup failed");
            var game=new GameServer(fixture.Config,fixture.Store,log,new AuthPending());using var stream=new MemoryStream();using var duplicateStream=new MemoryStream();
            GameSession Session(MemoryStream target)=>new(){Authed=true,Account=first.AccountId,Roster=fixture.Store.ListCharacters(first.AccountId),Stream=target,Phase="Roster",GamePort=10019,Perks=SoloPerks.Legacy,IsLoopback=true};var s=Session(stream);var duplicate=Session(duplicateStream);var steps=new List<object>();
            async Task Step(string action,GameSession active,MemoryStream target,ushort opcode=0,int selected=0,bool fault=false){
                var rows=PhysicalOwner(sql,first.AccountId);var world=World(sql);var before=Cache(game,active);var owned=OwnedOnline(game,active);var mainOwned=OwnedOnline(game,s);int? prior=active.Selected?.Id;long tick=Environment.TickCount64;long now=DateTimeOffset.UtcNow.ToUnixTimeSeconds();target.SetLength(0);target.Position=0;int[]? removed=null;object? error=null;int? rosterIndex=null;
                if(fault)LeaveFault(sql,true);
                try{
                    if(action=="disconnect"){active.Stream=null;removed=(int[])unregister.Invoke(game,[active])!;}
                    else{byte[] body=[];if(opcode==4){int actualIndex=active.Roster.FindIndex(row=>row.Id==selected);rosterIndex=actualIndex;if(actualIndex<0)throw new InvalidDataException("Original role missing from session roster");body=BitConverter.GetBytes(checked((ushort)actualIndex));}await (Task)dispatch.Invoke(game,[target,active,"town-rest-selection-session",opcode,body])!;}
                }catch(Exception ex)when(action=="duplicate-c4"){var actual=ex is TargetInvocationException call&&call.InnerException!=null?call.InnerException:ex;error=new{Type=actual.GetType().Name,actual.Message};}
                finally{if(fault)LeaveFault(sql,false);}
                long end=Environment.TickCount64;steps.Add(new{Action=action,Opcode=opcode,Target=active==s?"main":"duplicate",Requested=selected,RosterIndex=rosterIndex,Now=now,TickBefore=tick,TickAfter=end,SelectedBefore=prior,SelectedAfter=active.Selected?.Id,PhaseAfter=active.Phase,OwnedBefore=owned,OwnedAfter=OwnedOnline(game,active),MainOwnedBefore=mainOwned,MainOwnedAfter=OwnedOnline(game,s),ReturnedRemoved=removed,CacheBefore=before,CacheAfter=Cache(game,active),RowsBefore=rows,RowsAfter=PhysicalOwner(sql,first.AccountId),SourceRoster=fixture.Store.ListCharacters(first.AccountId),WorldIndex=Index(world.Globals),AfterWorldIndex=Index(World(sql).Globals),Fault=fault,Error=error,Frames=await Frames(target)});
            }
            void Elapse(long millis){var before=Cache(game,s);if(before==null||s.Selected==null)throw new InvalidDataException("Original selected rest timer missing");var value=JsonSerializer.SerializeToElement(before);Put(game,s,NewTimer(s.Selected.Id,value.GetProperty("LeftMs").GetInt64(),Environment.TickCount64-millis,value.GetProperty("Running").GetBoolean(),value.GetProperty("Display").GetInt32()));steps.Add(new{Action="trusted-elapsed",Millis=millis,Selected=s.Selected.Id,CacheBefore=before,CacheAfter=Cache(game,s)});}
            try{
                await Step("c4-first",s,stream,4,first.Id);Elapse(12001);
                if(variant==3){await Step("duplicate-c4",duplicate,duplicateStream,4,first.Id);await Step("disconnect",duplicate,duplicateStream);await Step("disconnect",s,stream);}
                else if(variant==1){await Step("c4-repeat",s,stream,4,first.Id);Elapse(12001);await Step("disconnect",s,stream);}
                else{
                    if(variant==2){var rows=PhysicalOwner(sql,first.AccountId);var stale=s.Selected!;var current=fixture.Store.FindCharacter(first.Id)!;var state=JsonNode.Parse(current.StateJson)!.AsObject();state["gold"]=123456;if(commit.Invoke(fixture.Store,[current,state.ToJsonString(),20])==null)throw new InvalidDataException("Original independent role commit failed");steps.Add(new{Action="external-store-commit",Character=first.Id,SelectedBefore=stale,SelectedAfter=s.Selected,RowsBefore=rows,RowsAfter=PhysicalOwner(sql,first.AccountId)});}
                    await Step("c4-second",s,stream,4,second.Id);Elapse(12001);
                    if(variant==0){await Step("c4-repeat",s,stream,4,second.Id);Elapse(12001);}
                    if(variant==2){await Step("c4-first-again",s,stream,4,first.Id);Elapse(12001);}
                    if(variant is 0 or 5)await Step("c7",s,stream,7,fault:variant==5);else await Step("disconnect",s,stream,fault:variant==4);
                }
                chains.Add(new{Name=$"town-rest-selection-session-{variant}",Variant=variant,First=first.Id,Second=second.Id,Steps=steps,FinalRows=PhysicalOwner(sql,first.AccountId)});
            }finally{s.Stream=null;duplicate.Stream=null;unregister.Invoke(game,[s]);unregister.Invoke(game,[duplicate]);}
        }
        Console.WriteLine($"CSHARP_TOWN_REST_SELECTION_SESSION_SOURCE_PASS chains={chains.Count} c4=selected-assigned-before-unregister-before-register duplicate-login=actual-error c7=selected-null disconnect=selected-retained old-rows=actual-source-store");return new{Chains=chains,Worlds=worlds};
    }
    internal static async Task<object> ReadNetwork(string connection,FileLog log,string output,CharRow prototype){
        var chains=new List<object>();var worlds=new List<JsonElement>();var indices=new Dictionary<string,int>();
        int Index(JsonElement world){string text=world.GetRawText();if(indices.TryGetValue(text,out int index))return index;index=worlds.Count;indices.Add(text,index);worlds.Add(world);return index;}
        var dispatch=typeof(GameServer).GetMethod("DispatchAsync",Private)!;var unregister=typeof(GameServer).GetMethod("UnregisterOnline",Private)!;var appearance=typeof(GameServer).GetMethod("CompleteInitialTownAppearanceAsync",Private)!;
        for(int variant=0;variant<4;variant++){
            var fixture=NativeGameOracle.PreviewStore(connection,log,Path.Combine(output,"town-rest-network-preview"));string sql=Environment.GetEnvironmentVariable("CN100_PREVIEW_CONNECTION")!;
            var state=JsonNode.Parse(CharStore.NewState(0,20,1))!.AsObject();state["tutorial_finished"]=true;state["town_rest_seconds"]=600;state["gold"]=100000;var seed=prototype with{Job=0,Level=20,StateJson=state.ToJsonString()};NativeGuildOracle.Seed(fixture.Store,seed,0);seed=NativeSocialStateOracle.Seed(fixture.Store,seed,0);
            var initial=Physical(sql,seed.Id);var initialWorld=World(sql);var game=new GameServer(fixture.Config,fixture.Store,log,new AuthPending());using var stream=new MemoryStream();var s=new GameSession{Authed=true,Account=seed.AccountId,Roster=fixture.Store.ListCharacters(seed.AccountId),Stream=stream,Phase="Roster",GamePort=10019,Perks=SoloPerks.Legacy,IsLoopback=true};var steps=new List<object>();
            async Task Send(ushort opcode,byte[] body){
                var row=Physical(sql,seed.Id);var before=World(sql);var cache=Cache(game,s);bool selected=s.Selected!=null;string phase=s.Phase;long now=DateTimeOffset.UtcNow.ToUnixTimeSeconds();long tick=Environment.TickCount64;stream.SetLength(0);stream.Position=0;
                await (Task)dispatch.Invoke(game,[stream,s,"town-rest-network",opcode,body])!;await (Task)appearance.Invoke(game,[stream,s,opcode,body])!;long afterTick=Environment.TickCount64;var after=World(sql);
                steps.Add(new{Opcode=opcode,Body=body,Now=now,TickBefore=tick,TickAfter=afterTick,Input=row,Final=Physical(sql,seed.Id),PhaseBefore=phase,PhaseAfter=s.Phase,SelectedBefore=selected,SelectedAfter=s.Selected!=null,CacheBefore=cache,CacheAfter=Cache(game,s),BeforeWorldIndex=Index(before.Globals),AfterWorldIndex=Index(after.Globals),BeforeRevision=before.Revision,AfterRevision=after.Revision,Frames=await Frames(stream)});
            }
            try{
                await Send(4,BitConverter.GetBytes(checked((ushort)s.Roster.FindIndex(row=>row.Id==seed.Id))));
                // The fixture supplies a trusted elapsed timer, never a client
                // request to set duration. The following commands are original.
                Put(game,s,NewTimer(seed.Id,600000,Environment.TickCount64-(variant==2?600000:12001),true,50));var injected=Cache(game,s);
                if(variant==1)await Send(9,new byte[2]);if(variant==2)await Send(1715,Array.Empty<byte>());
                if(variant==3)LeaveFault(sql,true);try{await Send(7,Array.Empty<byte>());}finally{if(variant==3)LeaveFault(sql,false);}
                var rosterRow=Physical(sql,seed.Id);if(variant==0&&CharStore.RestSeconds(rosterRow) is not (>0 and <600))throw new InvalidDataException("Actual C7 did not preserve elapsed town rest");if(variant==3&&CharStore.RestSeconds(rosterRow)!=600)throw new InvalidDataException("Failed C7 rest save did not retain original duration");if(variant is 1 or 2&&CharStore.RestSeconds(rosterRow)!=0)throw new InvalidDataException("Actual recovery did not clear the durable timer");
                await Send(4,BitConverter.GetBytes(checked((ushort)s.Roster.FindIndex(row=>row.Id==seed.Id))));await Send(1715,Array.Empty<byte>());var heartbeat=new byte[16];heartbeat[13]=7;heartbeat[14]=8;heartbeat[15]=9;await Send(1715,heartbeat);await Send(1715,heartbeat);await Send(9,new byte[]{1,0});
                chains.Add(new{Name=$"town-rest-network-{variant}",Variant=variant,InitialRow=initial,InitialWorldIndex=Index(initialWorld.Globals),InjectedTimer=injected,LeaveStoreOk=variant!=3,Steps=steps,FinalRow=Physical(sql,seed.Id),FinalWorldIndex=Index(World(sql).Globals),FinalCache=Cache(game,s)});
            }finally{s.Stream=null;unregister.Invoke(game,[s]);}
        }
        Console.WriteLine($"CSHARP_TOWN_REST_NETWORK_SOURCE_PASS chains={chains.Count} source=actual-dispatch-plus-appearance elapsed=trusted-fixture c7=save-or-real-failure c4=restore heartbeat=short-long-repeat c9=paid-inactive-free zero=actual");
        return new{Chains=chains,Worlds=worlds};
    }
    internal static async Task<object> ReadExitReadiness(string connection,FileLog log,string output,CharRow prototype){
        var chains=new List<object>();var worlds=new List<JsonElement>();var indices=new Dictionary<string,int>();
        int Index(JsonElement world){string text=world.GetRawText();if(indices.TryGetValue(text,out int index))return index;index=worlds.Count;indices.Add(text,index);worlds.Add(world);return index;}
        var dispatch=typeof(GameServer).GetMethod("DispatchAsync",Private)!;var unregister=typeof(GameServer).GetMethod("UnregisterOnline",Private)!;var appearance=typeof(GameServer).GetMethod("CompleteInitialTownAppearanceAsync",Private)!;
        for(int variant=0;variant<2;variant++){
            var fixture=NativeGameOracle.PreviewStore(connection,log,Path.Combine(output,"town-rest-exit-ready-preview"));string sql=Environment.GetEnvironmentVariable("CN100_PREVIEW_CONNECTION")!;
            var seed=NativeOrdinaryThreeExitOracle.Seed(fixture.Store,prototype,0);seed=NativeSocialStateOracle.Seed(fixture.Store,seed,0);
            var game=new GameServer(fixture.Config,fixture.Store,log,new AuthPending());using var stream=new MemoryStream();var s=new GameSession{Authed=true,Account=seed.AccountId,Roster=fixture.Store.ListCharacters(seed.AccountId),Stream=stream,Phase="Roster",GamePort=10019,Perks=SoloPerks.Legacy,IsLoopback=true};var steps=new List<object>();
            async Task Send(ushort opcode,byte[] body){
                var row=Physical(sql,seed.Id);var world=World(sql);var before=Cache(game,s);bool pending=s.TownAvatarRefreshPending;long tick=Environment.TickCount64;long now=DateTimeOffset.UtcNow.ToUnixTimeSeconds();stream.SetLength(0);stream.Position=0;
                await (Task)dispatch.Invoke(game,[stream,s,"town-rest-exit-readiness",opcode,body])!;long coreTick=Environment.TickCount64;var coreCache=Cache(game,s);var coreFrames=await Frames(stream);stream.SetLength(0);stream.Position=0;
                await (Task)appearance.Invoke(game,[stream,s,opcode,body])!;long afterTick=Environment.TickCount64;
                steps.Add(new{Opcode=opcode,Body=body,Now=now,TickBefore=tick,CoreTickAfter=coreTick,TickAfter=afterTick,Input=row,Final=Physical(sql,seed.Id),WorldIndex=Index(world.Globals),AfterWorldIndex=Index(World(sql).Globals),CacheBefore=before,CoreCache=coreCache,CacheAfter=Cache(game,s),PendingBefore=pending,PendingAfter=s.TownAvatarRefreshPending,CoreFrames=coreFrames,AppearanceFrames=await Frames(stream)});
            }
            try{
                await Send(4,BitConverter.GetBytes(checked((ushort)s.Roster.FindIndex(row=>row.Id==seed.Id))));s.Phase="Town";s.Town=38;s.Area=2;s.X=300;s.Y=250;s.Dir=5;await Send(16,[3,0,0,0,4]);await Send(37,[]);
                if(s.Phase!="Dungeon"||s.DungeonId!=3)throw new InvalidDataException("Town rest readiness source did not load actual ordinary dungeon 3");
                await Send(42,[]);await Send(variant==0?(ushort)1715:(ushort)143,[]);var heartbeat=new byte[16];heartbeat[13]=7;heartbeat[14]=8;heartbeat[15]=9;await Send(1715,heartbeat);await Send(1715,heartbeat);
                chains.Add(new{Name=$"town-rest-exit-readiness-{variant}",Variant=variant,Steps=steps});
            }finally{s.Stream=null;unregister.Invoke(game,[s]);}
        }
        Console.WriteLine($"CSHARP_TOWN_REST_EXIT_READINESS_SOURCE_PASS chains={chains.Count} source=actual-C4-C16-C37-C42-Dispatch-appearance order=core-update-then-appearance next-heartbeat=authoritative-stamina");return new{Chains=chains,Worlds=worlds};
    }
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
