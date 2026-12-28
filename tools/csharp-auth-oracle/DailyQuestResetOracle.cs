using System.Reflection;
using System.Text.Json;
using System.Text.Json.Nodes;
using System.Text.RegularExpressions;
using FreshRoot;
using MySqlConnector;

// F160: source daily quest ledger only; no quest admission, completion or reward is synthesized.
internal static class NativeDailyQuestResetOracle
{
    private const BindingFlags Private=BindingFlags.Instance|BindingFlags.NonPublic;
    private const string SourceCommit="68d38fbd5e2a26e6cbef6a500325a27299ddac1f";
    private static object File(CharStore store)=>typeof(CharStore).GetField("_file",Private)!.GetValue(store)!;
    private static object Property(CharStore store,string key)=>File(store).GetType().GetProperty(key)!.GetValue(File(store))!;
    private static void Replace(CharStore store,CharRow row)
    {
        var next=File(store).GetType().GetMethod("StageRoster")!.Invoke(File(store),null)!;
        next.GetType().GetProperty("Characters")!.SetValue(next,((List<CharRow>)Property(store,"Characters")).Select(r=>r.Id==row.Id?r with{StateJson=row.StateJson}:r).ToList());
        typeof(CharStore).GetMethod("SaveFile",Private)!.Invoke(store,[next]);
    }
    private static CharRow Physical(string connection,int id)
    {
        using var db=new MySqlConnection(connection);db.Open();
        using var command=new MySqlCommand("SELECT snapshot_json FROM cn100_characters WHERE character_id=@id",db);
        command.Parameters.AddWithValue("@id",id);return JsonSerializer.Deserialize<CharRow>((string)command.ExecuteScalar()!)!;
    }
    private static (long Revision,JsonElement Globals) World(string connection)
    {
        using var db=new MySqlConnection(connection);db.Open();
        using var command=new MySqlCommand("SELECT revision,globals_json FROM cn100_world WHERE singleton=1",db);
        using var r=command.ExecuteReader();r.Read();return(r.GetInt64(0),JsonSerializer.Deserialize<JsonElement>(r.GetString(1)));
    }
    private static void Fault(string connection,bool create)
    {
        using var db=new MySqlConnection(connection);db.Open();
        using var command=new MySqlCommand(create?"CREATE TRIGGER source_daily_quest_fail BEFORE UPDATE ON cn100_world FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='fixture daily quest reset rejected'":"DROP TRIGGER IF EXISTS source_daily_quest_fail",db);
        command.ExecuteNonQuery();
    }
    private sealed class ObservedStream(int failAt):MemoryStream
    {
        internal Action<byte[]>? Observe;
        internal List<byte[]> Attempted=new();
        public override ValueTask WriteAsync(ReadOnlyMemory<byte> buffer,CancellationToken token=default)
        {
            byte[] frame=buffer.ToArray();Attempted.Add(frame);Observe?.Invoke(frame);
            if(Attempted.Count==failAt)throw new IOException("fixture daily quest output failure");
            return base.WriteAsync(buffer,token);
        }
    }
    private static async Task<byte[][]> Frames(MemoryStream wire)
    {
        wire.Position=0;var frames=new List<byte[]>();while(wire.Position<wire.Length)frames.Add(await Wire.ReadServerFrameAsync(wire,CancellationToken.None));
        wire.SetLength(0);wire.Position=0;return frames.ToArray();
    }
    private static ushort Op(byte[] f)=>BitConverter.ToUInt16(f,1);
    internal static async Task Run(string output)
    {
        var options=new MySqlConnectionStringBuilder(Environment.GetEnvironmentVariable("CN100_MYSQL_CONNECTION"));
        if(options.Server!="127.0.0.1"||options.Port!=33360||options.UserID!="cn100_audit"||!Regex.IsMatch(options.Database,"^dnf100_game_source_[0-9]+$")||string.IsNullOrEmpty(options.Password))throw new InvalidOperationException("Dedicated local daily quest fixture required");
        var rust=Environment.GetEnvironmentVariable("RUST_COMMIT")??"";
        if(Environment.GetEnvironmentVariable("SOURCE_COMMIT")!=SourceCommit||!Regex.IsMatch(rust,"^[0-9a-f]{40}$"))throw new InvalidOperationException("Revision pin required");
        output=Path.GetFullPath(output);var directory=Path.GetDirectoryName(output)!;Directory.CreateDirectory(directory);
        var log=new FileLog(Path.Combine(directory,"daily-quest-source-log"));var config=new AppConfig();CharStore.InitializeMySql(config);
        var initial=new CharStore(config,log,Path.Combine(directory,"daily-quest-source"));
        if(initial.Counts()!=(0,0)||!initial.CreateAccount("dailyquest_account",FixtureCredentials.LoginSecret))throw new InvalidOperationException("Isolated source role");
        var prototype=initial.CreateCharacter("dailyquest_account","DailyQuest",0,0,0)!;
        uint[] ids=NativeFatigueOracle.DailyIds();if(ids.Length!=103||!ids.Contains(6051u)||ids.Contains(3145u))throw new InvalidOperationException("Original daily directory");
        var refresh=typeof(GameServer).GetMethod("RefreshDailyFatigueAsync",Private)!;
        var dispatch=typeof(GameServer).GetMethod("DispatchAsync",Private)!;
        var reconcile=typeof(GameServer).GetMethod("ReconcileTicketProjectionAsync",Private)!;
        var appearance=typeof(GameServer).GetMethod("CompleteInitialTownAppearanceAsync",Private)!;
        var unregister=typeof(GameServer).GetMethod("UnregisterOnline",Private)!;
        var normalization=new List<object>();
        foreach(var at in new[]{DateTimeOffset.Parse("2026-12-26T21:59:59Z"),DateTimeOffset.Parse("2026-12-26T22:00:00Z"),DateTimeOffset.Parse("2026-12-27T21:59:59Z"),DateTimeOffset.Parse("2026-12-27T22:00:00Z")})
        for(int variant=0;variant<5;variant++)
        {
            var root=new JsonObject{["fatigue"]=12,["fatigue_limit"]=156,["fatigue_day"]="20261226",["quest_daily_day"]="20261226",["accepted_quests"]=new JsonArray(3146,6051),["completed_quests"]=JsonSerializer.SerializeToNode(ids.Concat(new uint[]{3145,6404,6051,999999}))};
            root["completed_quests"]!.AsArray().Add(JsonValue.Create("6051"));root["completed_quests"]!.AsArray().Add(JsonValue.Create(true));
            if(variant==1)root["quest_daily_day"]="20261229";
            if(variant==2)root.Remove("quest_daily_day");
            if(variant==3){root.Remove("quest_daily_day");root.Remove("fatigue_day");}
            if(variant==4){root["quest_daily_day"]="20261225";root["fatigue_day"]="20261229";}
            var before=root.ToJsonString();var after=CharStore.NormalizeFatigueState(before,at);
            normalization.Add(new{Variant=variant,Now=at.ToUnixTimeSeconds(),Before=JsonSerializer.Deserialize<JsonElement>(before),After=JsonSerializer.Deserialize<JsonElement>(after),Repeat=JsonSerializer.Deserialize<JsonElement>(CharStore.NormalizeFatigueState(after,at))});
        }
        var cases=new List<object>();
        for(int variant=0;variant<16;variant++)
        {
            var fixture=NativeGameOracle.PreviewStore(options.ConnectionString,log,Path.Combine(directory,"daily-quest-preview"));
            var store=fixture.Store;string sql=Environment.GetEnvironmentVariable("CN100_PREVIEW_CONNECTION")!;
            var row=NativeSelectionMutationsOracle.Seed(store,prototype,0);
            var time=DateTimeOffset.UtcNow;string today=CharStore.FatigueDay(time),old=CharStore.FatigueDay(time.AddDays(-1)),future=CharStore.FatigueDay(time.AddDays(2));
            var root=JsonNode.Parse(row.StateJson)!.AsObject();
            root.Remove("town_rest_seconds");root["fatigue"]=12;root["fatigue_day"]=today;root["quest_daily_day"]=old;root["level100_highest_mail_sent"]=true;
            root["accepted_quests"]=variant>=13?new JsonArray():new JsonArray(3146);
            root["completed_quests"]=JsonSerializer.SerializeToNode(variant>=13?new uint[]{6051,3145,6051}:ids.Concat(new uint[]{3145,6404,6051,999999}));
            if(variant<13){root["completed_quests"]!.AsArray().Add(JsonValue.Create("6051"));root["completed_quests"]!.AsArray().Add(JsonValue.Create(true));}
            if(variant is 1 or 5 or 15)root["fatigue_day"]=old;
            if(variant==2)root["quest_daily_day"]=future;
            if(variant==3)root["quest_daily_day"]=today;
            if(variant is 4 or 5 or 6)root.Remove("quest_daily_day");
            if(variant==4)root.Remove("fatigue_day");
            if(variant==6)root["fatigue_day"]=future;
            if(variant==7)root["completed_quests"]=new JsonArray(3145,6404);
            Replace(store,row with{StateJson=root.ToJsonString()});row=store.ListCharacters(row.AccountId).Single(r=>r.Id==row.Id);
            var game=new GameServer(fixture.Config,store,log,new AuthPending());int failAt=variant is >=10 and <=14?variant-9:0;
            using var stream=new ObservedStream(failAt);
            var session=new GameSession{Authed=true,Account=row.AccountId,Selected=row,Roster=store.ListCharacters(row.AccountId),Phase=variant==8?"Dungeon":"Town",Town=38,Area=1,X=450,Y=234,Dir=5,Stream=stream,GamePort=10019,Perks=SoloPerks.Legacy,PcRoomBuff=0,IsLoopback=true};
            if(variant<13)session.AcceptedQuests.Add(3146);
            var input=Physical(sql,row.Id);var world=World(sql);var account=JsonSerializer.SerializeToElement(Property(store,"Accounts")).EnumerateArray().Single(a=>a.GetProperty("Id").GetString()==row.AccountId);
            var runtime=NativeRoomLoadingOracle.View(session);var captures=new List<object>();ushort sequence=session.Seq;string? error=null;
            stream.Observe=frame=>{var observed=World(sql);captures.Add(new{Index=captures.Count,Revision=observed.Revision,Globals=observed.Globals,Frame=frame,Selected=session.Selected,Runtime=NativeRoomLoadingOracle.View(session)});};
            if(variant==9)Fault(sql,true);
            try{await (Task)refresh.Invoke(game,[stream,session])!;}catch(Exception ex){error=(ex is TargetInvocationException call&&call.InnerException!=null?call.InnerException:ex).GetType().Name;}
            finally{stream.Observe=null;if(variant==9)Fault(sql,false);}
            // The original publisher closes its transport after an output fault.
            // MemoryStream.ToArray retains only bytes successfully written before closure.
            byte[][] frames; if(session.TransportFailed){using var prefix=new MemoryStream(stream.ToArray());frames=await Frames(prefix);}else frames=await Frames(stream);var after=World(sql);var final=Physical(sql,row.Id);var finalSelected=session.Selected;var finalRuntime=NativeRoomLoadingOracle.View(session);
            var attempted=stream.Attempted.ToArray();bool failed=session.TransportFailed;
            var opcodes=frames.Select(Op).ToArray();bool wrote=after.Revision==world.Revision+1;
            bool expectedWrite=variant is not (2 or 3 or 6 or 9);
            if(wrote!=expectedWrite||!session.AcceptedQuests.SequenceEqual(variant>=13?Array.Empty<uint>():new uint[]{3146})||(!wrote&&final!=input))throw new InvalidDataException("Original quest reset state "+variant);
            if(failAt>0){if(error!="IOException"||!failed||attempted.Length!=failAt||frames.Length!=failAt-1)throw new InvalidDataException("Original quest reset writer "+variant);}
            else if(error!=null||failed)throw new InvalidDataException("Unexpected original daily failure "+variant);
            ushort[] whole=variant switch{2 or 3 or 6 or 9=>[],4 or 7=>[36,1505,1627],8=>[36],_=>[36,1505,1627,342,21]};
            if(!opcodes.SequenceEqual(failAt>0?whole.Take(failAt-1):whole))throw new InvalidDataException("Original quest reset order "+variant+":"+string.Join(",",opcodes));
            if(variant is 0 or 1 or 5 or 8 or >=10 and <=15)
                if(CharStore.GetCompletedQuests(final).Any(EpicQuests.IsDaily))throw new InvalidDataException("Original daily retained historical daily "+variant);
            byte[][] repeat=[];
            if(!failed){stream.Attempted.Clear();if(variant!=9){await (Task)refresh.Invoke(game,[stream,session])!;repeat=await Frames(stream);if(repeat.Length!=0||World(sql).Revision!=after.Revision)throw new InvalidDataException("Original same-day repeat "+variant);}}
            session.Stream=null;unregister.Invoke(game,[session]);
            byte[][] rejoin=[];CharRow? rejoinRole=null;
            if(variant>=13)
            {
                var reopened=new CharStore(fixture.Config,log,Path.Combine(directory,"daily-quest-reopen"));
                var reGame=new GameServer(fixture.Config,reopened,log,new AuthPending());using var rewire=new MemoryStream();
                var re=new GameSession{Authed=true,Account=row.AccountId,Roster=reopened.ListCharacters(row.AccountId),Phase="Roster",Stream=rewire,GamePort=10019,Perks=SoloPerks.Legacy,IsLoopback=true};
                byte[] body=BitConverter.GetBytes(checked((ushort)re.Roster.FindIndex(r=>r.Id==row.Id)));
                try{await (Task)refresh.Invoke(reGame,[rewire,re])!;await (Task)reconcile.Invoke(reGame,[rewire,re,(ushort)4])!;await (Task)dispatch.Invoke(reGame,[rewire,re,"daily-quest-relogin",(ushort)4,body])!;await (Task)appearance.Invoke(reGame,[rewire,re,(ushort)4,body])!;rejoin=await Frames(rewire);rejoinRole=Physical(sql,row.Id);
                    if(re.Phase!="Town"||CharStore.GetCompletedQuests(rejoinRole).Any(EpicQuests.IsDaily)||!rejoin.Any(f=>f[0]==0&&Op(f)==342)||!rejoin.Any(f=>f[0]==0&&Op(f)==21))throw new InvalidDataException("Original daily reset relogin");}
                finally{re.Stream=null;unregister.Invoke(reGame,[re]);}
            }
            cases.Add(new{Name=$"daily-quest-{variant}",Variant=variant,Now=time.ToUnixTimeSeconds(),Today=today,Old=old,InputSequence=sequence,Account=account,AllAccounts=new[]{account},AllCharacters=new[]{input},Input=input,InputRevision=world.Revision,InputGlobals=world.Globals,InputRoster=new[]{input},InputSelected=row,InputRuntime=runtime,Owner=row.AccountId,Captures=captures,Attempted=attempted,Frames=frames,FaultAt=failAt,SqlFault=variant==9,Wrote=wrote,Error=error,TransportFailed=failed,Final=final,AfterCharacters=new[]{final},AfterRevision=after.Revision,AfterGlobals=after.Globals,FinalSelected=finalSelected,Runtime=finalRuntime,Repeat=repeat,RejoinFrames=rejoin,RejoinRole=rejoinRole});
        }
        System.IO.File.WriteAllBytes(output,JsonSerializer.SerializeToUtf8Bytes(new{SourceCommit,RustCommit=rust,DailyIds=ids,Normalization=normalization,Cases=cases}));
        Console.WriteLine("CSHARP_DAILY_QUEST_RESET_PASS daily=103 normalization=20 cases=16 faults=5 SQL=actual rejoin=actual");
    }
}
