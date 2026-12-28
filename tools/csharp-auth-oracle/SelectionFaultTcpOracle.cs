using System.Reflection;
using System.Buffers.Binary;
using System.Net;
using System.Net.Sockets;
using System.Text;
using System.Text.Json;
using System.Text.Json.Nodes;
using FreshRoot;
using MySqlConnector;

internal static class NativeSelectionFaultTcpOracle
{
    private const BindingFlags Private=BindingFlags.Instance|BindingFlags.NonPublic;
    private static object File(CharStore store)=>typeof(CharStore).GetField("_file",Private)!.GetValue(store)!;
    private static object Property(CharStore store,string name)=>File(store).GetType().GetProperty(name)!.GetValue(File(store))!;
    private static void Replace(CharStore store,CharRow row){var next=File(store).GetType().GetMethod("StageRoster")!.Invoke(File(store),null)!;next.GetType().GetProperty("Characters")!.SetValue(next,((List<CharRow>)Property(store,"Characters")).Select(role=>role.Id==row.Id?row:role).ToList());typeof(CharStore).GetMethod("SaveFile",Private)!.Invoke(store,[next]);}
    private static CharRow[] Rows(string db){using var c=new MySqlConnection(db);c.Open();using var cmd=new MySqlCommand("SELECT snapshot_json FROM cn100_characters ORDER BY ordinal_value",c);using var r=cmd.ExecuteReader();var rows=new List<CharRow>();while(r.Read())rows.Add(JsonSerializer.Deserialize<CharRow>(r.GetString(0))!);return rows.ToArray();}
    private static (long Revision,JsonElement Globals) World(string db){using var c=new MySqlConnection(db);c.Open();using var cmd=new MySqlCommand("SELECT revision,globals_json FROM cn100_world WHERE singleton=1",c);using var r=cmd.ExecuteReader();if(!r.Read())throw new InvalidDataException("native C4 fault world absent");return(r.GetInt64(0),JsonSerializer.Deserialize<JsonElement>(r.GetString(1)));}
    private static object[] Documents(string db){using var c=new MySqlConnection(db);c.Open();using var cmd=new MySqlCommand("SELECT document_key,revision,payload FROM cn100_documents ORDER BY document_key",c);using var r=cmd.ExecuteReader();var rows=new List<object>();while(r.Read())rows.Add(new{Key=r.GetString(0),Revision=r.GetInt64(1),Payload=JsonSerializer.Deserialize<JsonElement>(r.GetString(2))});return rows.ToArray();}
    private static void Sql(string db,string query){using var c=new MySqlConnection(db);c.Open();using var cmd=new MySqlCommand(query,c);cmd.ExecuteNonQuery();}
    private static long Attempts(string db){using var c=new MySqlConnection(db);c.Open();using var cmd=new MySqlCommand("SELECT COUNT(*) FROM selection_native_fault_attempts",c);return Convert.ToInt64(cmd.ExecuteScalar());}
    private static object[] Saves(string db){using var c=new MySqlConnection(db);c.Open();using var cmd=new MySqlCommand("SELECT revision,globals_json,role_json FROM selection_native_fault_audit ORDER BY ordinal_value",c);using var r=cmd.ExecuteReader();var rows=new List<object>();while(r.Read())rows.Add(new{Revision=r.GetInt64(0),Globals=JsonSerializer.Deserialize<JsonElement>(r.GetString(1)),Row=JsonSerializer.Deserialize<CharRow>(r.GetString(2))});return rows.ToArray();}
    internal static async Task<object> Read(string connection,FileLog log,string output,CharRow prototype,string stage,int variant,string predicate,bool freshHighest=false,bool rejectDocument=false,bool worldFault=false)
    {
        string dir=Path.Combine(output,"native-selection-fault-preview-"+stage.Replace(':','-'));var fixture=NativeGameOracle.PreviewStore(connection,log,dir);var store=fixture.Store;string db=Environment.GetEnvironmentVariable("CN100_PREVIEW_CONNECTION")!;
        var target=NativeSelectionMutationsOracle.Seed(store,prototype,variant);int id=target.Id;string owner=target.AccountId;
        // Warm only account-wide Arad using an independently created legal peer.
        // Never execute the target's C4 stages before its actual native fault.
        var initialTarget=Rows(db).Single(r=>r.Id==id);
        int slot=Enumerable.Range(0,16).First(n=>!store.ListCharacters(owner).Any(r=>r.Slot==n));
        var peer=store.CreateCharacter(owner,"故障验证旁角",0,slot,1)??throw new InvalidDataException("original C4 fault peer creation failed");
        var state=JsonNode.Parse(CharStore.NewState(0,20,1))!.AsObject();state["tutorial_finished"]=true;state["town_rest_seconds"]=0;state["inventory"]=new JsonArray(new JsonArray(65,8474,1));peer=peer with{Job=0,Level=20,StateJson=state.ToJsonString()};Replace(store,peer);
        var prime=new GameServer(fixture.Config,store,log,new AuthPending());using(var memory=new MemoryStream()){
            var session=new GameSession{Authed=true,Account=owner,Roster=store.ListCharacters(owner),Phase="Roster",Stream=memory,GamePort=10019,Perks=SoloPerks.Legacy,IsLoopback=true};ushort index=checked((ushort)session.Roster.FindIndex(r=>r.Id==peer.Id));
            await(Task)typeof(GameServer).GetMethod("DispatchAsync",Private)!.Invoke(prime,[memory,session,"native-fault-account-prime",(ushort)4,BitConverter.GetBytes(index)])!;
            await(Task)typeof(GameServer).GetMethod("CompleteInitialTownAppearanceAsync",Private)!.Invoke(prime,[memory,session,(ushort)4,BitConverter.GetBytes(index)])!;
            session.Stream=null;typeof(GameServer).GetMethod("UnregisterOnline",Private)!.Invoke(prime,[session]);
        }
        if(Rows(db).Single(r=>r.Id==id)!=initialTarget)throw new InvalidDataException("source prime mutated the independent fault target "+stage);
        if(stage is "AdventureLogin" or "ChallengeRoster"){
            // Restore only the legitimate account field that the next C4
            // must reconcile. Keep the source-primed Arad random state.
            var original=typeof(CharStore).GetMethod("AdventureData",Private)!.Invoke(store,[owner])!;
            var accountState=JsonSerializer.SerializeToNode(original,original.GetType())!.AsObject();
            if(stage=="AdventureLogin")accountState["LoginDay"]=accountState["LoginDay"]!.GetValue<int>()-1;
            else accountState["ChallengeState"]="";
            var updated=JsonSerializer.Deserialize(accountState.ToJsonString(),original.GetType())!;
            typeof(CharStore).GetMethod("SaveAdventureData",Private)!.Invoke(store,[owner,updated]);
        }
        if(stage is "Perks" or "LegacyFragments" or "GraveDocument"){
            var current=Rows(db).Single(r=>r.Id==id);
            var targetState=JsonNode.Parse(current.StateJson)!.AsObject();
            // Keep the highest-level delivery unrelated to these three failures.
            targetState["level100_highest_mail_sent"]=true;
            if(stage=="Perks"){
                targetState["fatigue_day"]=CharStore.FatigueDay(DateTimeOffset.UtcNow);
                targetState["fatigue_limit"]=156;targetState["fatigue"]=156;
                targetState.Remove("gm_room_fatigue");targetState.Remove("solo_black_diamond");
            }
            if(stage=="LegacyFragments"){
                var bag=targetState["inventory"]!.AsArray();
                if(bag.Any(e=>e![0]!.GetValue<int>()==121))throw new InvalidDataException("legacy fragment spare slot unavailable");
                bag.Add(new JsonArray(121,490017334,2));
            }
            Replace(store,current with{StateJson=targetState.ToJsonString()});
            if(stage=="Perks"){
                var next=File(store).GetType().GetMethod("StageRoster")!.Invoke(File(store),null)!;
                var settings=JsonSerializer.SerializeToNode(Property(store,"RoomControl")) as JsonObject??new JsonObject();
                settings[owner]=new JsonObject{["Amount"]=32,["Revision"]=Guid.Parse("d378ab59-60d6-4480-8b99-c84910668f60")};
                var property=next.GetType().GetProperty("RoomControl")!;
                property.SetValue(next,JsonSerializer.Deserialize(settings.ToJsonString(),property.PropertyType));
                typeof(CharStore).GetMethod("SaveFile",Private)!.Invoke(store,[next]);
            }
            if(stage=="GraveDocument"){
                var bytes=store.ReadNativeDocument("auction-mailbox");
                var document=bytes==null?new JsonObject{["Mails"]=new JsonArray()}:JsonNode.Parse(bytes)!.AsObject();
                var day=DateOnly.FromDateTime(DateTimeOffset.UtcNow.ToOffset(TimeSpan.FromHours(8)).DateTime.AddHours(-6)).DayNumber;
                var festivalAccount=NativeFestivalOracle.FullAccount(new JsonObject{["Grave"]=new JsonObject{["Week"]=(day-3)/7,["Due"]=new JsonObject{[id.ToString()]=new JsonObject{["Amount"]=25,["Jar"]=490020889}}}});
                document["Festivals"]??=new JsonObject();
                document["Festivals"]![owner]=festivalAccount;
                store.SaveNativeDocument("auction-mailbox",JsonSerializer.SerializeToUtf8Bytes(document));
            }
        }
        if(stage=="GuildSave"){
            var period=GuildCN.Period(DateTimeOffset.UtcNow);
            var member=new GuildMember(Guild:71,Login:-1,Week:period.Week,Month:period.Month,Points:17,Monthly:23,ScrollDay:period.Day);
            var group=new GuildGroup(71,"选角故障公会",id,1700000000,Notice:"登录存储顺序",Xp:305250,Funds:876543,Crystals:37,Introduction:"实际公会故障验证",JoinMode:2,Tags:0x10204);
            var book=new GuildBook(80,new(){{71,group}},new(){{id,member}},new());
            var next=File(store).GetType().GetMethod("StageRoster")!.Invoke(File(store),null)!;next.GetType().GetProperty("Guilds")!.SetValue(next,book);typeof(CharStore).GetMethod("SaveFile",Private)!.Invoke(store,[next]);
        }
        if(freshHighest){
            var bytes=store.ReadNativeDocument("auction-mailbox");var document=bytes==null?new JsonObject{["Mails"]=new JsonArray(),["Level100Deliveries"]=new JsonArray()}:JsonNode.Parse(bytes)!.AsObject();
            string receipt=$"{owner}/{id}";if(document["Level100Deliveries"] is JsonArray receipts)for(int i=receipts.Count-1;i>=0;i--)if(receipts[i]!.GetValue<string>()==receipt)receipts.RemoveAt(i);
            if(document["Mails"] is JsonArray mails)for(int i=mails.Count-1;i>=0;i--)if(mails[i]?["ToCharId"]?.GetValue<int>()==id&&mails[i]?["ToAccount"]?.GetValue<string>()==owner&&mails[i]?["Sender"]?.GetValue<string>()=="赛丽亚"&&mails[i]?["Title"]?.GetValue<string>()=="满级奖励：最高天装备")mails.RemoveAt(i);
            store.SaveNativeDocument("auction-mailbox",JsonSerializer.SerializeToUtf8Bytes(document));
        }
        var before=World(db);var all=Rows(db);var accounts=JsonSerializer.SerializeToElement(Property(store,"Accounts"));var account=accounts.EnumerateArray().Single(a=>a.GetProperty("Id").GetString()==owner);var docs=Documents(db);var input=all.Single(r=>r.Id==id);
        var pending=new AuthPending();var auth=new AuthHttpHost(store,log,pending);var stop=new CancellationTokenSource();var authLoop=auth.RunAsync(stop.Token);var listener=new TcpListener(IPAddress.Loopback,0);listener.Start();var game=new GameServer(fixture.Config,store,log,pending);var gameLoop=game.RunAsync(listener,stop.Token);
        var operations=new List<object>();long Now()=>DateTimeOffset.UtcNow.ToUnixTimeMilliseconds();ushort seq=0;
        byte[] Packet(ushort op,byte[] body){var frame=new byte[13+body.Length];frame[0]=1;BinaryPrimitives.WriteUInt16LittleEndian(frame.AsSpan(1),op);BinaryPrimitives.WriteInt32LittleEndian(frame.AsSpan(3),frame.Length);BinaryPrimitives.WriteUInt16LittleEndian(frame.AsSpan(11),seq++);body.CopyTo(frame,13);BinaryPrimitives.WriteUInt32LittleEndian(frame.AsSpan(7),Wire.Checksum(frame.AsSpan(11)));return frame;}
        async Task<byte[][]> Read(NetworkStream wire,int n){var frames=new List<byte[]>();using var timeout=new CancellationTokenSource(TimeSpan.FromSeconds(10));for(int i=0;i<n;i++)frames.Add(await Wire.ReadServerFrameAsync(wire,timeout.Token));return frames.ToArray();}
        async Task Exchange(NetworkStream wire,ushort op,byte[] body,int count){var request=Packet(op,body);long now=Now(),tick=Environment.TickCount64;await wire.WriteAsync(request);operations.Add(new{Kind="exchange",Request=request,Responses=await Read(wire,count),Now=now,Tick=tick});}
        async Task<TcpClient> Connect(){seq=0;byte[] body=JsonSerializer.SerializeToUtf8Bytes(new{account=owner,password=FixtureCredentials.LoginSecret,mac="aabbccddee30"});using(var client=new TcpClient()){await client.ConnectAsync(IPAddress.Loopback,AuthHttpHost.Port);using var wire=client.GetStream();byte[] header=Encoding.ASCII.GetBytes($"POST /auth/login HTTP/1.1\r\nHost: localhost\r\nContent-Length: {body.Length}\r\nConnection: close\r\n\r\n");long now=Now(),tick=Environment.TickCount64;await wire.WriteAsync(header);await wire.WriteAsync(body);using var response=new MemoryStream();await wire.CopyToAsync(response);operations.Add(new{Kind="http",Body=body,Response=response.ToArray(),Now=now,Tick=tick});}
            var tcp=new TcpClient();await tcp.ConnectAsync((IPEndPoint)listener.LocalEndpoint);var stream=tcp.GetStream();operations.Add(new{Kind="connect",Responses=await Read(stream,1),Now=Now(),Tick=Environment.TickCount64});byte[] early=Packet(8,[]);await stream.WriteAsync(early);operations.Add(new{Kind="send",Request=early,Now=Now(),Tick=Environment.TickCount64});await Task.Delay(100);await Exchange(stream,585,new byte[8].Concat(Encoding.ASCII.GetBytes("aabbccddee30")).ToArray(),7);
            var mid=new List<byte>();byte[] name=Encoding.ASCII.GetBytes(owner);Wire.PutU32(mid,(uint)name.Length);mid.AddRange(name);mid.Add(0);Wire.PutU32(mid,0);mid.Add(0);Wire.PutU32(mid,0);Wire.PutU32(mid,512);mid.AddRange(new byte[512+12+2]);await Exchange(stream,1,mid.ToArray(),1);return tcp;}
        async Task<bool> Select(NetworkStream wire,bool faulted){ushort index=checked((ushort)store.ListCharacters(owner).FindIndex(r=>r.Id==id));byte[] request=Packet(4,BitConverter.GetBytes(index)).Concat(Packet(469,[])).ToArray();long now=Now(),tick=Environment.TickCount64;await wire.WriteAsync(request);var frames=new List<byte[]>();int barriers=0;bool closed=false;using var timeout=new CancellationTokenSource(TimeSpan.FromSeconds(30));try{for(int i=0;i<600;i++){var p=await Wire.ReadServerFrameAsync(wire,timeout.Token);frames.Add(p);if(p[0]==0&&BitConverter.ToUInt16(p,1)==402&&++barriers==2)break;}}catch(EndOfStreamException){closed=true;}catch(IOException ex)when(ex.InnerException is SocketException){closed=true;}
            if(!closed&&(barriers!=2||!frames.Any(p=>p[0]==1&&BitConverter.ToUInt16(p,1)==4&&p[16]==1)))throw new InvalidDataException("source C4 fault did not reach expected selection barrier "+stage);
            if(!faulted&&closed)throw new InvalidDataException("source fresh C4 failed after removing fault "+stage);
            operations.Add(new{Kind=closed?"close-exchange":"exchange",Request=request,Responses=frames,Now=now,Tick=tick});return closed;}
        async Task Exit(NetworkStream wire){await Exchange(wire,3,[0],1);using var timeout=new CancellationTokenSource(TimeSpan.FromSeconds(10));if(await wire.ReadAsync(new byte[1],timeout.Token)!=0)throw new InvalidDataException("original fault C3 did not retire");}
        void Checkpoint(string label){var w=World(db);operations.Add(new{Kind="checkpoint",Label=label,w.Revision,w.Globals,Rows=Rows(db),Documents=Documents(db),Attempts=Attempts(db),WorldSaves=Saves(db),Now=Now(),Tick=Environment.TickCount64});}
        void Fault(bool enabled){if(enabled){string table=rejectDocument?"cn100_documents":worldFault?"cn100_world":"cn100_characters";string where=rejectDocument?(stage=="GraveDocument"?$"OLD.document_key='auction-mailbox' AND JSON_EXTRACT(OLD.payload,'$.Festivals.{owner}.Grave.Due.\"{id}\"') IS NOT NULL AND JSON_EXTRACT(NEW.payload,'$.Festivals.{owner}.Grave.Due.\"{id}\"') IS NULL":"OLD.document_key='auction-mailbox'"):worldFault?predicate:$"OLD.character_id={id} AND ({predicate})";Sql(db,$"CREATE TRIGGER selection_native_fault BEFORE UPDATE ON {table} FOR EACH ROW BEGIN IF {where} THEN INSERT INTO selection_native_fault_attempts VALUES('attempt'); SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='actual native C4 independent save rejected'; END IF; END");}else Sql(db,"DROP TRIGGER IF EXISTS selection_native_fault");operations.Add(new{Kind=enabled?"fault-on":"fault-off",Now=Now(),Tick=Environment.TickCount64});}
        async Task Restart(){auth.Stop();stop.Cancel();listener.Stop();await authLoop;await gameLoop;stop.Dispose();store=new CharStore(fixture.Config,log,dir);pending=new AuthPending();auth=new AuthHttpHost(store,log,pending);stop=new CancellationTokenSource();authLoop=auth.RunAsync(stop.Token);listener=new TcpListener(IPAddress.Loopback,0);listener.Start();game=new GameServer(fixture.Config,store,log,pending);gameLoop=game.RunAsync(listener,stop.Token);operations.Add(new{Kind="restart-host",Now=Now(),Tick=Environment.TickCount64});}
        bool firstClosed=false;
        try{
            Sql(db,"CREATE TABLE selection_native_fault_attempts (field VARCHAR(32)) ENGINE=MyISAM");
            Sql(db,"CREATE TABLE selection_native_fault_audit (ordinal_value BIGINT NOT NULL AUTO_INCREMENT PRIMARY KEY,revision BIGINT NOT NULL,globals_json LONGTEXT NOT NULL,role_json LONGTEXT NOT NULL) ENGINE=InnoDB");
            Sql(db,$"CREATE TRIGGER selection_native_fault_world AFTER UPDATE ON cn100_world FOR EACH ROW INSERT INTO selection_native_fault_audit(revision,globals_json,role_json) SELECT NEW.revision,NEW.globals_json,snapshot_json FROM cn100_characters WHERE character_id={id}");
            operations.Add(new{Kind="audit-on",Now=Now(),Tick=Environment.TickCount64});Checkpoint("initial");Fault(true);
            using(var tcp=await Connect()){firstClosed=await Select(tcp.GetStream(),true);if(Attempts(db)<=0)throw new InvalidDataException("source TCP never attempted selected stage "+stage);Checkpoint("fault-result");if(!firstClosed)await Exit(tcp.GetStream());}
            Fault(false);await Restart();Checkpoint("after-fresh-store");
            using(var tcp=await Connect()){await Select(tcp.GetStream(),false);Checkpoint("fresh-retry");await Exit(tcp.GetStream());}
        }finally{auth.Stop();stop.Cancel();listener.Stop();await authLoop;await gameLoop;stop.Dispose();Sql(db,"DROP TRIGGER IF EXISTS selection_native_fault");Sql(db,"DROP TRIGGER IF EXISTS selection_native_fault_world");Sql(db,"DROP TABLE IF EXISTS selection_native_fault_audit");Sql(db,"DROP TABLE IF EXISTS selection_native_fault_attempts");}
        Console.WriteLine($"CSHARP_SELECTION_NATIVE_FAULT_TCP_SOURCE_PASS stage={stage} variant={variant} closed={firstClosed} actual-trigger=true fresh-host=true");
        return new{Stage=stage,Variant=variant,Predicate=predicate,RejectDocument=rejectDocument,WorldFault=worldFault,TargetId=id,FirstClosed=firstClosed,Account=account,AllAccounts=accounts,AllCharacters=all,Input=input,InputRevision=before.Revision,InputGlobals=before.Globals,InputRoster=all.Where(r=>r.AccountId==owner).OrderBy(r=>r.Slot).ToArray(),DocumentsBefore=docs,Operations=operations,Final=Rows(db).Single(r=>r.Id==id),AfterRows=Rows(db),AfterRevision=World(db).Revision,AfterGlobals=World(db).Globals,DocumentsAfter=Documents(db)};
    }
}
