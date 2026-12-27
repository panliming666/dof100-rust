using System.Reflection;
using System.Text.Json;
using System.Text.Json.Nodes;
using FreshRoot;
using MySqlConnector;

internal static class NativeOrdinaryThreeExitOracle
{
    private const BindingFlags Private=BindingFlags.Instance|BindingFlags.NonPublic;
    internal const int Count=22;
    private static JsonElement World(string connection){using var db=new MySqlConnection(connection);db.Open();using var cmd=new MySqlCommand("SELECT globals_json FROM cn100_world WHERE singleton=1",db);return JsonSerializer.Deserialize<JsonElement>((string)cmd.ExecuteScalar()!);}
    private static CharRow Physical(string connection,CharRow row){using var db=new MySqlConnection(connection);db.Open();using var cmd=new MySqlCommand("SELECT snapshot_json FROM cn100_characters WHERE character_id=@id AND account_id=@owner",db);cmd.Parameters.AddWithValue("id",row.Id);cmd.Parameters.AddWithValue("owner",row.AccountId);return JsonSerializer.Deserialize<CharRow>((string)cmd.ExecuteScalar()!)!;}
    private static void Fault(string connection,bool add){using var db=new MySqlConnection(connection);db.Open();using var cmd=new MySqlCommand(add?"CREATE TRIGGER native_exit_world_fault BEFORE UPDATE ON cn100_world FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='ordinary3 exit source rollback proof'":"DROP TRIGGER IF EXISTS native_exit_world_fault",db);cmd.ExecuteNonQuery();}
    private static void PartialFault(string connection,int variant,bool add){using var db=new MySqlConnection(connection);db.Open();string path=variant==20?"$.title_actions.\"6539\"":"$.town_rest_seconds";string value=variant==20?"1":"600";using var cmd=new MySqlCommand(add?$"CREATE TRIGGER native_exit_role_fault BEFORE UPDATE ON cn100_characters FOR EACH ROW BEGIN IF COALESCE(CAST(JSON_UNQUOTE(JSON_EXTRACT(JSON_UNQUOTE(JSON_EXTRACT(NEW.snapshot_json,'$.StateJson')),'{path}')) AS SIGNED),0)={value} THEN SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='ordinary3 independent commit proof'; END IF; END":"DROP TRIGGER IF EXISTS native_exit_role_fault",db);cmd.ExecuteNonQuery();}
    private static async Task<byte[][]> Frames(MemoryStream stream){stream.Position=0;var frames=new List<byte[]>();while(stream.Position<stream.Length)frames.Add(await Wire.ReadServerFrameAsync(stream,CancellationToken.None));return frames.ToArray();}
    private static object? Rest(GameServer game,GameSession s){var table=typeof(GameServer).GetField("_townRests",Private)!.GetValue(game)!;object?[] args=[s,null];if(!(bool)table.GetType().GetMethod("TryGetValue")!.Invoke(table,args)!)return null;var rest=args[1]!;object F(string name)=>rest.GetType().GetField(name,Private|BindingFlags.Public)!.GetValue(rest)!;return new{Character=F("Character"),LeftMs=F("LeftMs"),Running=F("Running"),Display=F("Display")};}
    internal static CharRow Seed(CharStore store,CharRow prototype,int variant){
        if(variant is <0 or >=Count)throw new ArgumentOutOfRangeException(nameof(variant));
        var file=typeof(CharStore).GetField("_file",Private)!.GetValue(store)!;int next=Convert.ToInt32(file.GetType().GetProperty("NextCharId")!.GetValue(file));
        int level=variant is >=8 and <=15 or 20 or 21?70:1;var created=store.CreateCharacter(prototype.AccountId,$"普退{variant:D2}_{next}",0,1,0)??throw new InvalidDataException("Original ordinary exit creation rejected");
        NativeGuildOracle.Seed(store,created,0);var row=store.FindCharacter(created.Id)!;var state=JsonNode.Parse(row.StateJson)!.AsObject();state["tutorial_finished"]=true;state["accepted_quests"]=new JsonArray();state["completed_quests"]=new JsonArray();
        state["level"]=level;state["fatigue"]=156;state["fatigue_day"]=CharStore.FatigueDay(DateTimeOffset.UtcNow);
        state.Remove("pc_rest_guard_until");state.Remove("town_rest_seconds");state.Remove("title_actions");state.Remove("gm_sp");
        if(variant==4)state["pc_rest_guard_until"]=DateTimeOffset.UtcNow.ToUnixTimeMilliseconds()+60000;if(variant==5)state["pc_rest_guard_until"]=1;
        if(variant is 6 or 7)state["town_rest_seconds"]=variant==6?600:9999;
        if(level>=70){long total=CharStore.TotalSpForLevel(level);state["sp_spent"]=total+(variant==9?-1:variant==10?5:0);if(variant==10)state["gm_sp"]=5;}
        if(variant==11)state["title_actions"]=new JsonObject{{"6539",1}};if(variant==12)state["completed_quests"]=new JsonArray(6539);if(variant==13)state["title_actions"]=new JsonArray();
        return (CharRow?)typeof(CharStore).GetMethod("CommitCharacterState",Private,null,[typeof(CharRow),typeof(string),typeof(int)],null)!.Invoke(store,[row,state.ToJsonString(),level])??throw new InvalidDataException("Original exit setup commit rejected");
    }
    internal static async Task<object> Read(string connection,FileLog log,string output,CharRow prototype){
        var cases=new List<object>();var dispatch=typeof(GameServer).GetMethod("DispatchAsync",Private)!;var unregister=typeof(GameServer).GetMethod("UnregisterOnline",Private)!;var current=typeof(GameServer).GetMethod("CurrentPlayer",Private)!;var commit=typeof(CharStore).GetMethod("CommitCharacterState",Private,null,[typeof(CharRow),typeof(string)],null)!;
        for(int variant=0;variant<Count;variant++){
            var fixture=NativeGameOracle.PreviewStore(connection,log,Path.Combine(output,"ordinary-three-exit-preview"));var seed=Seed(fixture.Store,prototype,variant);string sql=Environment.GetEnvironmentVariable("CN100_PREVIEW_CONNECTION")!;var game=new GameServer(fixture.Config,fixture.Store,log,new AuthPending());using var stream=new MemoryStream();var s=new GameSession{Authed=true,Account=seed.AccountId,Roster=fixture.Store.ListCharacters(seed.AccountId),Phase="Roster",Stream=stream,GamePort=10019,Perks=SoloPerks.Legacy,IsLoopback=true};
            async Task<byte[][]> Call(ushort op,byte[] body){stream.SetLength(0);stream.Position=0;await (Task)dispatch.Invoke(game,[stream,s,"ordinary-three-exit-source",op,body])!;return await Frames(stream);}
            try{
                var selection=await Call(4,BitConverter.GetBytes(checked((ushort)s.Roster.FindIndex(r=>r.Id==seed.Id))));s.Phase="Town";s.Town=38;s.Area=2;s.X=300;s.Y=250;s.Dir=5;var enter=await Call(16,[3,0,0,0,4]);var loading=await Call(37,[]);
                if(s.Phase!="Dungeon"||s.DungeonId!=3)throw new InvalidDataException("Original ordinary exit did not load dungeon 3");
                if(variant==1)s.DungeonEnteredAt=default;if(variant==2)s.Phase="DungeonSelect";if(variant==3)s.Phase="Town";if(variant==18)s.Phase="Roster";if(variant==16)s.Selected=null;if(variant==17)unregister.Invoke(game,[s]);
                var row=s.Selected??Physical(sql,seed);if(variant==15){var state=JsonNode.Parse(row.StateJson)!.AsObject();state["gold"]=1;if(commit.Invoke(fixture.Store,[fixture.Store.FindCharacter(seed.Id),state.ToJsonString()])==null)throw new InvalidDataException("Original exit stale setup rejected");}
                bool selected=s.Selected!=null;bool owner=(bool)current.Invoke(game,[s])!;var before=NativeRoomLoadingOracle.View(s);var physical=Physical(sql,seed);var world=World(sql);var restBefore=Rest(game,s);long millis=DateTimeOffset.UtcNow.ToUnixTimeMilliseconds();long now=millis/1000;var actor=new{AdventureName=s.AdventureGroup??"",AdventureLevel=fixture.Store.AdventureFor(seed.AccountId).Level,Standing=fixture.Store.SpeechStanding(row),SkillContract=fixture.Store.PremiumExpirations(seed.AccountId).GetValueOrDefault((byte)27)>now};byte[] body=variant==19?[255,0,1]:[];byte[][] frames;
                if(variant==14)Fault(sql,true);if(variant is 20 or 21)PartialFault(sql,variant,true);try{frames=await Call(42,body);}finally{if(variant==14)Fault(sql,false);if(variant is 20 or 21)PartialFault(sql,variant,false);}
                cases.Add(new{Name=$"ordinary3-exit-{variant}",Variant=variant,Now=now,NowMillis=millis,Body=body,Row=row,Selected=selected,CurrentOwner=owner,Actor=actor,RestStoreOk=variant is not(14 or 15 or 21),TitleStoreOk=variant is not(14 or 15 or 20),BeforeRuntime=before,AfterRuntime=NativeRoomLoadingOracle.View(s),PhysicalBeforeRow=physical,PhysicalAfterRow=Physical(sql,seed),SelectedAfter=s.Selected,BeforeWorld=world,AfterWorld=World(sql),RestBefore=restBefore,RestAfter=Rest(game,s),SelectionFrames=selection,EntryFrames=enter,LoadingFrames=loading,Frames=frames});
            }finally{s.Stream=null;unregister.Invoke(game,[s]);}
        }
        Console.WriteLine($"CSHARP_ORDINARY3_EXIT_SOURCE_PASS cases={cases.Count} retreat=source-600 title=source6539 failures=actual-trigger,stale");return new{Cases=cases};
    }
}
