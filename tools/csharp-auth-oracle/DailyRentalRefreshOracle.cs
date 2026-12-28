using System.Reflection;
using System.Text.Json;
using System.Text.Json.Nodes;
using System.Text.RegularExpressions;
using FreshRoot;
using MySqlConnector;

// F194: original own-role rental display only; no reclaim, deletion or asset permission change.
internal static class NativeDailyRentalRefreshOracle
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
        using var command=new MySqlCommand(create?"CREATE TRIGGER source_daily_rental_fail BEFORE UPDATE ON cn100_world FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='fixture daily rental refresh rejected'":"DROP TRIGGER IF EXISTS source_daily_rental_fail",db);
        command.ExecuteNonQuery();
    }
    private sealed class ObservedStream(int failAt):MemoryStream
    {
        internal Action<byte[]>? Observe;
        internal List<byte[]> Attempted=new();
        public override ValueTask WriteAsync(ReadOnlyMemory<byte> buffer,CancellationToken token=default)
        {
            byte[] frame=buffer.ToArray();Attempted.Add(frame);Observe?.Invoke(frame);
            if(Attempted.Count==failAt)throw new IOException("fixture daily rental output failure");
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
        if(options.Server!="127.0.0.1"||options.Port!=33360||options.UserID!="cn100_audit"||!Regex.IsMatch(options.Database,"^dnf100_game_source_[0-9]+$")||string.IsNullOrEmpty(options.Password))throw new InvalidOperationException("Dedicated local rental display fixture required");
        var rust=Environment.GetEnvironmentVariable("RUST_COMMIT")??"";
        if(Environment.GetEnvironmentVariable("SOURCE_COMMIT")!=SourceCommit||!Regex.IsMatch(rust,"^[0-9a-f]{40}$"))throw new InvalidOperationException("Revision pin required");
        output=Path.GetFullPath(output);var directory=Path.GetDirectoryName(output)!;Directory.CreateDirectory(directory);
        var log=new FileLog(Path.Combine(directory,"daily-rental-source-log"));var config=new AppConfig();CharStore.InitializeMySql(config);
        var initial=new CharStore(config,log,Path.Combine(directory,"daily-rental-source"));
        if(initial.Counts()!=(0,0)||!initial.CreateAccount("dailyrental_account",FixtureCredentials.LoginSecret))throw new InvalidOperationException("Isolated source role");
        var prototype=initial.CreateCharacter("dailyrental_account","DailyRental",0,0,0)!;
        var refresh=typeof(GameServer).GetMethod("RefreshDailyFatigueAsync",Private)!;
        var dispatch=typeof(GameServer).GetMethod("DispatchAsync",Private)!;
        var reconcile=typeof(GameServer).GetMethod("ReconcileTicketProjectionAsync",Private)!;
        var appearance=typeof(GameServer).GetMethod("CompleteInitialTownAppearanceAsync",Private)!;
        var unregister=typeof(GameServer).GetMethod("UnregisterOnline",Private)!;
        var cases=new List<object>();
        for(int variant=0;variant<11;variant++)
        {
            var fixture=NativeGameOracle.PreviewStore(options.ConnectionString,log,Path.Combine(directory,"daily-rental-preview"));
            var store=fixture.Store;string sql=Environment.GetEnvironmentVariable("CN100_PREVIEW_CONNECTION")!;
            var row=NativeSelectionMutationsOracle.Seed(store,prototype,0);
            var time=DateTimeOffset.UtcNow;string today=CharStore.FatigueDay(time),old=CharStore.FatigueDay(time.AddDays(-1));
            var root=JsonNode.Parse(row.StateJson)!.AsObject();
            root.Remove("town_rest_seconds");root.Remove("quest_daily_day");root.Remove("pc_room_inventory_day");root.Remove("special_item_inventory_week");
            root["fatigue"]=12;root["fatigue_day"]=variant==7?today:old;root["level100_highest_mail_sent"]=true;
            long item=variant switch{3 or 5=>101011020,9=>401000096,_=>101000770};
            long expiry=time.ToUnixTimeSeconds()+(variant==4?86400:variant==8?0:-3600);
            var worn=root["equipment"]!.AsArray();
            for(int i=worn.Count-1;i>=0;i--)if(worn[i]!.AsArray()[0]!.GetValue<int>()==11)worn.RemoveAt(i);
            worn.Add(new JsonArray(11,item));
            var bag=root["inventory"]!.AsArray();
            for(int i=bag.Count-1;i>=0;i--)if(bag[i]!.AsArray()[0]!.GetValue<int>()==9)bag.RemoveAt(i);
            bag.Add(new JsonArray(9,item,1));
            var craft=new CharStore.CraftState(item,GrowthUntil:expiry,PrivilegeLease:variant==3?(byte)2:(byte)0);
            root["equipment_craft"]=JsonSerializer.SerializeToNode(new Dictionary<int,CharStore.CraftState>{{65547,craft},{9,craft}});
            root["rental_fixture_other"]=new JsonObject{["keep"]="own archive display only",["number"]=19};
            string raw=root.ToJsonString();
            if(variant==6)raw=raw.Replace("\"GrowthUntil\"","\"\\u0047rowthUntil\"",StringComparison.Ordinal).Replace("\"equipment_craft\"","\"\\u0065quipment_craft\"",StringComparison.Ordinal);
            Replace(store,row with{StateJson=raw});row=store.ListCharacters(row.AccountId).Single(r=>r.Id==row.Id);
            var game=new GameServer(fixture.Config,store,log,new AuthPending());int failAt=variant==1?4:variant==2?5:0;
            using var stream=new ObservedStream(failAt);
            var session=new GameSession{Authed=true,Account=row.AccountId,Selected=row,Roster=store.ListCharacters(row.AccountId),Phase="Town",Town=38,Area=1,X=450,Y=234,Dir=5,Stream=stream,GamePort=10019,Perks=SoloPerks.Legacy,PcRoomBuff=0,IsLoopback=true};
            var input=Physical(sql,row.Id);var world=World(sql);var account=JsonSerializer.SerializeToElement(Property(store,"Accounts")).EnumerateArray().Single(a=>a.GetProperty("Id").GetString()==row.AccountId);
            var runtime=NativeRoomLoadingOracle.View(session);var captures=new List<object>();ushort sequence=session.Seq;string? error=null;
            stream.Observe=frame=>{var observed=World(sql);captures.Add(new{Index=captures.Count,Revision=observed.Revision,Globals=observed.Globals,Frame=frame,Selected=session.Selected,Runtime=NativeRoomLoadingOracle.View(session)});};
            if(variant==10)Fault(sql,true);
            try{await (Task)refresh.Invoke(game,[stream,session])!;}catch(Exception ex){error=(ex is TargetInvocationException call&&call.InnerException!=null?call.InnerException:ex).GetType().Name;}
            finally{stream.Observe=null;if(variant==10)Fault(sql,false);}
            byte[][] frames;if(session.TransportFailed){using var prefix=new MemoryStream(stream.ToArray());frames=await Frames(prefix);}else frames=await Frames(stream);
            var after=World(sql);var final=Physical(sql,row.Id);var finalSelected=session.Selected;var finalRuntime=NativeRoomLoadingOracle.View(session);
            var attempted=stream.Attempted.ToArray();bool failed=session.TransportFailed;bool wrote=after.Revision==world.Revision+1;
            bool expectedWrite=variant is not (7 or 10);
            bool expectedRental=variant is 0 or 1 or 2 or 3 or 6 or 8 or 9;
            if(wrote!=expectedWrite||(!wrote&&final!=input))throw new InvalidDataException("Original rental refresh state "+variant);
            if(failAt>0){if(error!="IOException"||!failed||attempted.Length!=failAt||frames.Length!=failAt-1)throw new InvalidDataException("Original rental writer "+variant);}
            else if(error!=null||failed)throw new InvalidDataException("Unexpected rental refresh failure "+variant);
            ushort[] whole=!expectedWrite?[]:expectedRental?[36,1505,1627,13,13]:[36,1505,1627];
            if(!frames.Select(Op).SequenceEqual(failAt>0?whole.Take(failAt-1):whole))throw new InvalidDataException("Original rental frame order "+variant+":"+string.Join(",",frames.Select(Op)));
            if(expectedRental){var n13=attempted.Where(f=>Op(f)==13).ToArray();if(n13.Length!=(failAt==4?1:2)||n13[0][16]!=3||(n13.Length==2&&n13[1][16]!=0))throw new InvalidDataException("Original worn then main bag order "+variant);}
            var inputState=JsonNode.Parse(input.StateJson)!.AsObject();var finalState=JsonNode.Parse(final.StateJson)!.AsObject();
            foreach(string field in new[]{"inventory","equipment","equipment_craft","gold","cera","rental_fixture_other"})
                if(!JsonNode.DeepEquals(inputState[field],finalState[field]))throw new InvalidDataException("Rental display must not reclaim physical field "+field+" "+variant);
            if(variant==6&&(!input.StateJson.Contains("\\u0047rowthUntil")||!input.StateJson.Contains("\\u0065quipment_craft")||!final.StateJson.Contains("\"GrowthUntil\"")||!final.StateJson.Contains("\"equipment_craft\"")))throw new InvalidDataException("Original escaped to literal normalization");
            byte[][] repeat=[];
            if(!failed&&variant!=10){stream.Attempted.Clear();await (Task)refresh.Invoke(game,[stream,session])!;repeat=await Frames(stream);if(repeat.Length!=0||World(sql).Revision!=after.Revision)throw new InvalidDataException("Original same-day repeat");}
            session.Stream=null;unregister.Invoke(game,[session]);
            byte[][] rejoin=[];CharRow? rejoinRole=null;
            if(variant is 0 or 1 or 2 or 6)
            {
                var reopened=new CharStore(fixture.Config,log,Path.Combine(directory,"daily-rental-reopen"));
                var reGame=new GameServer(fixture.Config,reopened,log,new AuthPending());using var rewire=new MemoryStream();
                var re=new GameSession{Authed=true,Account=row.AccountId,Roster=reopened.ListCharacters(row.AccountId),Phase="Roster",Stream=rewire,GamePort=10019,Perks=SoloPerks.Legacy,IsLoopback=true};
                byte[] body=BitConverter.GetBytes(checked((ushort)re.Roster.FindIndex(r=>r.Id==row.Id)));
                try{await (Task)refresh.Invoke(reGame,[rewire,re])!;await (Task)reconcile.Invoke(reGame,[rewire,re,(ushort)4])!;await (Task)dispatch.Invoke(reGame,[rewire,re,"daily-rental-relogin",(ushort)4,body])!;await (Task)appearance.Invoke(reGame,[rewire,re,(ushort)4,body])!;rejoin=await Frames(rewire);rejoinRole=Physical(sql,row.Id);
                    if(re.Phase!="Town"||!rejoin.Any(f=>f[0]==0&&Op(f)==13&&f[16]==3)||!rejoin.Any(f=>f[0]==0&&Op(f)==13&&f[16]==0))throw new InvalidDataException("Original rental relogin display");
                    var rejoinedState=JsonNode.Parse(rejoinRole.StateJson)!.AsObject();
                    foreach(string field in new[]{"inventory","equipment","equipment_craft","gold","cera","rental_fixture_other"})
                        if(!JsonNode.DeepEquals(finalState[field],rejoinedState[field]))throw new InvalidDataException("Rental relogin must keep "+field);
                }finally{re.Stream=null;unregister.Invoke(reGame,[re]);}
            }
            cases.Add(new{Name=$"daily-rental-{variant}",Variant=variant,Now=time.ToUnixTimeSeconds(),Today=today,Old=old,InputSequence=sequence,Account=account,AllAccounts=new[]{account},AllCharacters=new[]{input},Input=input,InputRevision=world.Revision,InputGlobals=world.Globals,InputRoster=new[]{input},InputSelected=row,InputRuntime=runtime,Owner=row.AccountId,Captures=captures,Attempted=attempted,Frames=frames,FaultAt=failAt,SqlFault=variant==10,Wrote=wrote,Error=error,TransportFailed=failed,Final=final,AfterCharacters=new[]{final},AfterRevision=after.Revision,AfterGlobals=after.Globals,FinalSelected=finalSelected,Runtime=finalRuntime,Repeat=repeat,RejoinFrames=rejoin,RejoinRole=rejoinRole,ExpectedRental=expectedRental});
        }
        System.IO.File.WriteAllBytes(output,JsonSerializer.SerializeToUtf8Bytes(new{SourceCommit,RustCommit=rust,Cases=cases,Complete=true}));
        Console.WriteLine("CSHARP_DAILY_RENTAL_REFRESH_PASS cases=11 faults=2 SQL=actual source-clock=component rejoin=dispatch-component");
    }
}
