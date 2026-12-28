using System.Reflection;
using System.Buffers.Binary;
using System.Net;
using System.Net.Sockets;
using System.Text;
using System.Text.Json;
using System.Text.Json.Nodes;
using FreshRoot;
using MySqlConnector;

internal static class NativeRosterStatusOracle
{
    private const BindingFlags Private=BindingFlags.Instance|BindingFlags.NonPublic;
    private static object File(CharStore store)=>typeof(CharStore).GetField("_file",Private)!.GetValue(store)!;
    private static object Property(CharStore store,string name)=>File(store).GetType().GetProperty(name)!.GetValue(File(store))!;
    private static void Replace(CharStore store,CharRow row){var next=File(store).GetType().GetMethod("StageRoster")!.Invoke(File(store),null)!;next.GetType().GetProperty("Characters")!.SetValue(next,((List<CharRow>)Property(store,"Characters")).Select(role=>role.Id==row.Id?row:role).ToList());typeof(CharStore).GetMethod("SaveFile",Private)!.Invoke(store,[next]);}
    private static CharRow[] Rows(string db){using var c=new MySqlConnection(db);c.Open();using var cmd=new MySqlCommand("SELECT snapshot_json FROM cn100_characters ORDER BY ordinal_value",c);using var r=cmd.ExecuteReader();var rows=new List<CharRow>();while(r.Read())rows.Add(JsonSerializer.Deserialize<CharRow>(r.GetString(0))!);return rows.ToArray();}
    private static (long Revision,JsonElement Globals) World(string db){using var c=new MySqlConnection(db);c.Open();using var cmd=new MySqlCommand("SELECT revision,globals_json FROM cn100_world WHERE singleton=1",c);using var r=cmd.ExecuteReader();if(!r.Read())throw new InvalidDataException("native C4 fault world absent");return(r.GetInt64(0),JsonSerializer.Deserialize<JsonElement>(r.GetString(1)));}
    private static object[] Documents(string db){using var c=new MySqlConnection(db);c.Open();using var cmd=new MySqlCommand("SELECT document_key,revision,payload FROM cn100_documents ORDER BY document_key",c);using var r=cmd.ExecuteReader();var rows=new List<object>();while(r.Read())rows.Add(new{Key=r.GetString(0),Revision=r.GetInt64(1),Payload=JsonSerializer.Deserialize<JsonElement>(r.GetString(2))});return rows.ToArray();}
    private static void Sql(string db,string query){using var c=new MySqlConnection(db);c.Open();using var cmd=new MySqlCommand(query,c);cmd.ExecuteNonQuery();}
    private static long Attempts(string db){using var c=new MySqlConnection(db);c.Open();using var cmd=new MySqlCommand("SELECT COUNT(*) FROM roster_status_attempts",c);return Convert.ToInt64(cmd.ExecuteScalar());}
    private static readonly string[] ProbeTriggers=["roster_status_world","roster_status_role","roster_status_doc_update","roster_status_doc_insert"];
    internal static async Task<object> Read(string connection,FileLog log,string output,CharRow prototype)
    {
        string dir=Path.Combine(output,"roster-status-preview");var fixture=NativeGameOracle.PreviewStore(connection,log,dir);var store=fixture.Store;string db=Environment.GetEnvironmentVariable("CN100_PREVIEW_CONNECTION")!;
        var target=NativeSelectionMutationsOracle.Seed(store,prototype,0);int id=target.Id;string owner=target.AccountId;
        // Warm only account-wide Arad using an independently created legal peer.
        // Never execute the target's C4 stages before its actual native fault.
        var initialTarget=Rows(db).Single(r=>r.Id==id);
        int slot=Enumerable.Range(0,16).First(n=>!store.ListCharacters(owner).Any(r=>r.Slot==n));
        var peer=store.CreateCharacter(owner,"状态验证旁角",0,slot,1)??throw new InvalidDataException("original C4 fault peer creation failed");
        var state=JsonNode.Parse(CharStore.NewState(0,20,1))!.AsObject();state["tutorial_finished"]=true;state["town_rest_seconds"]=0;state["inventory"]=new JsonArray(new JsonArray(65,8474,1));peer=peer with{Job=0,Level=20,StateJson=state.ToJsonString()};Replace(store,peer);
        var prime=new GameServer(fixture.Config,store,log,new AuthPending());using(var memory=new MemoryStream()){
            var session=new GameSession{Authed=true,Account=owner,Roster=store.ListCharacters(owner),Phase="Roster",Stream=memory,GamePort=10019,Perks=SoloPerks.Legacy,IsLoopback=true};ushort index=checked((ushort)session.Roster.FindIndex(r=>r.Id==peer.Id));
            await(Task)typeof(GameServer).GetMethod("DispatchAsync",Private)!.Invoke(prime,[memory,session,"roster-status-account-prime",(ushort)4,BitConverter.GetBytes(index)])!;
            await(Task)typeof(GameServer).GetMethod("CompleteInitialTownAppearanceAsync",Private)!.Invoke(prime,[memory,session,(ushort)4,BitConverter.GetBytes(index)])!;
            session.Stream=null;typeof(GameServer).GetMethod("UnregisterOnline",Private)!.Invoke(prime,[session]);
        }
        if(Rows(db).Single(r=>r.Id==id)!=initialTarget)throw new InvalidDataException("source prime mutated the independent fault target ");
        var selectedSeed=Rows(db).Single(r=>r.Id==id);var selectedState=JsonNode.Parse(selectedSeed.StateJson)!.AsObject();
        selectedState["tutorial_finished"]=true;selectedState["town_rest_seconds"]=0;selectedState["level100_highest_mail_sent"]=true;
        selectedState["fatigue_day"]=CharStore.FatigueDay(DateTimeOffset.UtcNow);selectedState["fatigue_limit"]=156;selectedState["fatigue"]=156;
        Replace(store,selectedSeed with{StateJson=selectedState.ToJsonString()});
        var before=World(db);var all=Rows(db);var accounts=JsonSerializer.SerializeToElement(Property(store,"Accounts"));var account=accounts.EnumerateArray().Single(a=>a.GetProperty("Id").GetString()==owner);var docs=Documents(db);var input=all.Single(r=>r.Id==id);
        const string physicalMac="aabbccddee60";
        var pending=new AuthPending();var auth=new AuthHttpHost(store,log,pending);var stop=new CancellationTokenSource();var authLoop=auth.RunAsync(stop.Token);var listener=new TcpListener(IPAddress.Loopback,0);listener.Start();var game=new GameServer(fixture.Config,store,log,pending);var gameLoop=game.RunAsync(listener,stop.Token);
        var operations=new List<object>();long Now()=>DateTimeOffset.UtcNow.ToUnixTimeMilliseconds();ushort seq=0;
        byte[] Packet(ushort op,byte[] body){var frame=new byte[13+body.Length];frame[0]=1;BinaryPrimitives.WriteUInt16LittleEndian(frame.AsSpan(1),op);BinaryPrimitives.WriteInt32LittleEndian(frame.AsSpan(3),frame.Length);BinaryPrimitives.WriteUInt16LittleEndian(frame.AsSpan(11),seq++);body.CopyTo(frame,13);BinaryPrimitives.WriteUInt32LittleEndian(frame.AsSpan(7),Wire.Checksum(frame.AsSpan(11)));return frame;}
        async Task<byte[][]> ReadFrames(NetworkStream wire,int n){var frames=new List<byte[]>();using var timeout=new CancellationTokenSource(TimeSpan.FromSeconds(30));for(int i=0;i<n;i++)frames.Add(await Wire.ReadServerFrameAsync(wire,timeout.Token));return frames.ToArray();}
        async Task<byte[][]> Exchange(NetworkStream wire,ushort op,byte[] body,int count){var request=Packet(op,body);long now=Now(),tick=Environment.TickCount64;await wire.WriteAsync(request);var responses=await ReadFrames(wire,count);operations.Add(new{Kind="exchange",Request=request,Responses=responses,Now=now,Tick=tick});return responses;}
        void Checkpoint(string label){var w=World(db);if(Attempts(db)!=0)throw new InvalidDataException("source C637 attempted durable write "+label);operations.Add(new{Kind="checkpoint",Label=label,w.Revision,w.Globals,Rows=Rows(db),Documents=Documents(db),Attempts=Attempts(db),Now=Now(),Tick=Environment.TickCount64});}
        void ProbeOn(){
            foreach(var (name,table,verb) in new[]{("roster_status_world","cn100_world","UPDATE"),("roster_status_role","cn100_characters","UPDATE"),("roster_status_doc_update","cn100_documents","UPDATE"),("roster_status_doc_insert","cn100_documents","INSERT")})
                Sql(db,$"CREATE TRIGGER {name} BEFORE {verb} ON {table} FOR EACH ROW BEGIN INSERT INTO roster_status_attempts VALUES('attempt'); SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='source C637 may not attempt a save'; END");
            operations.Add(new{Kind="probe-on",Now=Now(),Tick=Environment.TickCount64});
        }
        void ProbeOff(){foreach(string name in ProbeTriggers)Sql(db,$"DROP TRIGGER IF EXISTS {name}");operations.Add(new{Kind="probe-off",Now=Now(),Tick=Environment.TickCount64});}
        async Task Probe(NetworkStream wire,string label,bool allowed,byte[]? prefix=null){
            var old=World(db);var oldRows=Rows(db);string oldDocs=JsonSerializer.Serialize(Documents(db));Checkpoint(label+"-before");
            ProbeOn();
            byte[] repeated=Packet(637,[]);var request=(prefix??[]).Concat(repeated).Concat(repeated).Concat(Packet(637,[0])).Concat(Packet(637,[1,2])).Concat(Packet(637,new byte[16])).Concat(Packet(469,[])).ToArray();
            long now=Now(),tick=Environment.TickCount64;await wire.WriteAsync(request);var frames=await ReadFrames(wire,6);
            for(int i=0;i<5;i++){
                byte[] expected=allowed&&i<2?[1,0]:[0,1,0];
                if(frames[i][0]!=1||BitConverter.ToUInt16(frames[i],1)!=637||!frames[i].AsSpan(16).SequenceEqual(expected))
                    throw new InvalidDataException("source exact C637 state/length result "+label+" index="+i);
            }
            if(frames[5][0]!=0||BitConverter.ToUInt16(frames[5],1)!=402)throw new InvalidDataException("source C637 complete frame barrier "+label);
            operations.Add(new{Kind="exchange",Request=request,Responses=frames,Probe=label,Allowed=allowed,Now=now,Tick=tick});
            ProbeOff();var next=World(db);
            if(old.Revision!=next.Revision||old.Globals.GetRawText()!=next.Globals.GetRawText()||!oldRows.SequenceEqual(Rows(db))||oldDocs!=JsonSerializer.Serialize(Documents(db))||Attempts(db)!=0)
                throw new InvalidDataException("source C637 not physically read-only "+label);
            Checkpoint(label+"-after");
        }
        async Task<TcpClient> ConnectSocket(){
            seq=0;var tcp=new TcpClient();await tcp.ConnectAsync((IPEndPoint)listener.LocalEndpoint);var stream=tcp.GetStream();
            operations.Add(new{Kind="connect",Responses=await ReadFrames(stream,1),Now=Now(),Tick=Environment.TickCount64});return tcp;
        }
        async Task<TcpClient> Connect(string name){
            byte[] body=JsonSerializer.SerializeToUtf8Bytes(new{account=owner,password=FixtureCredentials.LoginSecret,mac=physicalMac});
            using(var client=new TcpClient()){await client.ConnectAsync(IPAddress.Loopback,AuthHttpHost.Port);using var wire=client.GetStream();byte[] header=Encoding.ASCII.GetBytes($"POST /auth/login HTTP/1.1\r\nHost: localhost\r\nContent-Length: {body.Length}\r\nConnection: close\r\n\r\n");long now=Now(),tick=Environment.TickCount64;await wire.WriteAsync(header);await wire.WriteAsync(body);using var response=new MemoryStream();await wire.CopyToAsync(response);operations.Add(new{Kind="http",Body=body,Response=response.ToArray(),Now=now,Tick=tick});}
            var tcp=await ConnectSocket();var stream=tcp.GetStream();
            await Probe(stream,name+"-pending-not-bound",false);
            // C585 without an earlier C8 has no roster output. Original
            // CharacterList phase is already authenticated, however.
            await Probe(stream,name+"-bound-before-roster",true,Packet(585,new byte[8].Concat(Encoding.ASCII.GetBytes(physicalMac)).ToArray()));
            var roster=await Exchange(stream,8,[],7);if(!roster.Any(p=>p[0]==0&&BitConverter.ToUInt16(p,1)==2))throw new InvalidDataException("source actual C8 roster missing");
            var mid=new List<byte>();byte[] accountName=Encoding.ASCII.GetBytes(owner);Wire.PutU32(mid,(uint)accountName.Length);mid.AddRange(accountName);mid.Add(0);Wire.PutU32(mid,0);mid.Add(0);Wire.PutU32(mid,0);Wire.PutU32(mid,512);mid.AddRange(new byte[512+12+2]);await Exchange(stream,1,mid.ToArray(),1);
            await Probe(stream,name+"-roster",true);return tcp;
        }
        async Task Select(NetworkStream wire){ushort index=checked((ushort)store.ListCharacters(owner).FindIndex(r=>r.Id==id));byte[] request=Packet(4,BitConverter.GetBytes(index)).Concat(Packet(469,[])).ToArray();long now=Now(),tick=Environment.TickCount64;await wire.WriteAsync(request);var frames=new List<byte[]>();int barriers=0;using var timeout=new CancellationTokenSource(TimeSpan.FromSeconds(30));for(int i=0;i<600;i++){var p=await Wire.ReadServerFrameAsync(wire,timeout.Token);frames.Add(p);if(p[0]==0&&BitConverter.ToUInt16(p,1)==402&&++barriers==2)break;}
            if(barriers!=2||!frames.Any(p=>p[0]==1&&BitConverter.ToUInt16(p,1)==4&&p[16]==1))throw new InvalidDataException("source original C4 setup for C637");
            operations.Add(new{Kind="exchange",Request=request,Responses=frames,Now=now,Tick=tick});
        }
        async Task<byte[][]> Command(NetworkStream wire,ushort op,byte[] inputBody){
            byte[] request=Packet(op,inputBody).Concat(Packet(469,[])).ToArray();long now=Now(),tick=Environment.TickCount64;await wire.WriteAsync(request);var frames=new List<byte[]>();using var timeout=new CancellationTokenSource(TimeSpan.FromSeconds(30));
            for(int i=0;i<600;i++){var frame=await Wire.ReadServerFrameAsync(wire,timeout.Token);frames.Add(frame);if(frame[0]==0&&BitConverter.ToUInt16(frame,1)==402)break;}
            if(frames.Count==0||frames[^1][0]!=0||BitConverter.ToUInt16(frames[^1],1)!=402)throw new InvalidDataException("source ordinary C637 phase barrier");
            operations.Add(new{Kind="exchange",Request=request,Responses=frames,Now=now,Tick=tick});return frames.ToArray();
        }
        byte[] Move(){var data=new byte[7];BitConverter.GetBytes((ushort)450).CopyTo(data,0);BitConverter.GetBytes((ushort)234).CopyTo(data,2);data[4]=5;return data;}
        byte[] Area(){var data=new byte[10];BitConverter.GetBytes(38u).CopyTo(data,0);data[4]=2;BitConverter.GetBytes((ushort)300).CopyTo(data,5);BitConverter.GetBytes((ushort)250).CopyTo(data,7);data[9]=5;return data;}
        async Task Exit(NetworkStream wire){await Exchange(wire,3,[0],1);using var timeout=new CancellationTokenSource(TimeSpan.FromSeconds(10));if(await wire.ReadAsync(new byte[1],timeout.Token)!=0)throw new InvalidDataException("source status C3 not retired");}
        async Task Restart(){auth.Stop();stop.Cancel();listener.Stop();await authLoop;await gameLoop;stop.Dispose();store=new CharStore(fixture.Config,log,dir);pending=new AuthPending();auth=new AuthHttpHost(store,log,pending);stop=new CancellationTokenSource();authLoop=auth.RunAsync(stop.Token);listener=new TcpListener(IPAddress.Loopback,0);listener.Start();game=new GameServer(fixture.Config,store,log,pending);gameLoop=game.RunAsync(listener,stop.Token);operations.Add(new{Kind="restart-host",Now=Now(),Tick=Environment.TickCount64});}
        try{
            Sql(db,"CREATE TABLE roster_status_attempts (field VARCHAR(32)) ENGINE=MyISAM");operations.Add(new{Kind="audit-on",Now=Now(),Tick=Environment.TickCount64});Checkpoint("initial");
            using(var unbound=await ConnectSocket()){await Probe(unbound.GetStream(),"no-http-or-owner",false);unbound.Close();}
            await Task.Delay(100);operations.Add(new{Kind="client-close",Now=Now(),Tick=Environment.TickCount64});Checkpoint("unauth-disconnected");
            using(var primary=await Connect("primary")){
                var wire=primary.GetStream();await Select(wire);Checkpoint("town-setup");await Probe(wire,"selected-town",false);
                await Exchange(wire,7,[],7);Checkpoint("return-roster-setup");await Probe(wire,"returned-roster",true);await Exit(wire);
            }
            await Restart();
            using(var fresh=await Connect("second")){
                var wire=fresh.GetStream();await Select(wire);Checkpoint("second-town-setup");
                var moved=await Command(wire,35,Move());if(moved.Length!=1)throw new InvalidDataException("source C35 movement");
                var area=await Command(wire,36,Area());if(!area.Any(p=>p[0]==0&&BitConverter.ToUInt16(p,1)==23&&p[22]==2))throw new InvalidDataException("source ordinary area");
                var beforeEntry=Rows(db).Single(r=>r.Id==id);var entry=await Command(wire,16,[3,0,0,0,0]);
                if(!entry.Any(p=>p[0]==1&&BitConverter.ToUInt16(p,1)==16&&p[16]==1)||CharStore.GetFatigue(Rows(db).Single(r=>r.Id==id))!=CharStore.GetFatigue(beforeEntry)-1)throw new InvalidDataException("source legal ordinary dungeon selector setup");
                Checkpoint("dungeon-select-setup");await Probe(wire,"selected-dungeon-select",false);await Exit(wire);
            }
            await Restart();
            using(var fresh=await Connect("final")){Checkpoint("durable-relogin");await Exit(fresh.GetStream());}
            Checkpoint("final");
        }finally{auth.Stop();stop.Cancel();listener.Stop();await authLoop;await gameLoop;stop.Dispose();foreach(string name in ProbeTriggers)Sql(db,$"DROP TRIGGER IF EXISTS {name}");Sql(db,"DROP TABLE IF EXISTS roster_status_attempts");}
        Console.WriteLine("CSHARP_ROSTER_STATUS_TCP_SOURCE_PASS actual-http-tcp=true before-bind=true bound-before-roster=true selected-town-dungeon=true repeat=true wrong-length=true actual-sql-attempts=0 fresh-host=true");
        return new{TargetId=id,Account=account,AllAccounts=accounts,AllCharacters=all,Input=input,InputRevision=before.Revision,InputGlobals=before.Globals,InputRoster=all.Where(r=>r.AccountId==owner).OrderBy(r=>r.Slot).ToArray(),DocumentsBefore=docs,Operations=operations,Final=Rows(db).Single(r=>r.Id==id),AfterRows=Rows(db),AfterRevision=World(db).Revision,AfterGlobals=World(db).Globals,DocumentsAfter=Documents(db)};
    }
}
