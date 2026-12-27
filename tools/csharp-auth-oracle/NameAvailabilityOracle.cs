using System.Reflection;
using System.Buffers.Binary;
using System.Net;
using System.Net.Sockets;
using System.Text;
using System.Text.Json;
using System.Text.Json.Nodes;
using FreshRoot;
using MySqlConnector;

internal static class NativeNameAvailabilityOracle
{
    private const BindingFlags Private=BindingFlags.Instance|BindingFlags.NonPublic;
    private static object File(CharStore store)=>typeof(CharStore).GetField("_file",Private)!.GetValue(store)!;
    private static object Property(CharStore store,string name)=>File(store).GetType().GetProperty(name)!.GetValue(File(store))!;
    private static void Replace(CharStore store,CharRow row){var next=File(store).GetType().GetMethod("StageRoster")!.Invoke(File(store),null)!;next.GetType().GetProperty("Characters")!.SetValue(next,((List<CharRow>)Property(store,"Characters")).Select(role=>role.Id==row.Id?row:role).ToList());typeof(CharStore).GetMethod("SaveFile",Private)!.Invoke(store,[next]);}
    private static CharRow[] Rows(string db){using var c=new MySqlConnection(db);c.Open();using var cmd=new MySqlCommand("SELECT snapshot_json FROM cn100_characters ORDER BY ordinal_value",c);using var r=cmd.ExecuteReader();var rows=new List<CharRow>();while(r.Read())rows.Add(JsonSerializer.Deserialize<CharRow>(r.GetString(0))!);return rows.ToArray();}
    private static (long Revision,JsonElement Globals) World(string db){using var c=new MySqlConnection(db);c.Open();using var cmd=new MySqlCommand("SELECT revision,globals_json FROM cn100_world WHERE singleton=1",c);using var r=cmd.ExecuteReader();if(!r.Read())throw new InvalidDataException("native C4 fault world absent");return(r.GetInt64(0),JsonSerializer.Deserialize<JsonElement>(r.GetString(1)));}
    private static object[] Documents(string db){using var c=new MySqlConnection(db);c.Open();using var cmd=new MySqlCommand("SELECT document_key,revision,payload FROM cn100_documents ORDER BY document_key",c);using var r=cmd.ExecuteReader();var rows=new List<object>();while(r.Read())rows.Add(new{Key=r.GetString(0),Revision=r.GetInt64(1),Payload=JsonSerializer.Deserialize<JsonElement>(r.GetString(2))});return rows.ToArray();}
    private static void Sql(string db,string query){using var c=new MySqlConnection(db);c.Open();using var cmd=new MySqlCommand(query,c);cmd.ExecuteNonQuery();}
    private static long Attempts(string db){using var c=new MySqlConnection(db);c.Open();using var cmd=new MySqlCommand("SELECT COUNT(*) FROM name_availability_attempts",c);return Convert.ToInt64(cmd.ExecuteScalar());}
    private static readonly string[] ProbeTriggers=["name_availability_world","name_availability_role","name_availability_doc_update","name_availability_doc_insert"];
    internal static async Task<object> Read(string connection,FileLog log,string output,CharRow prototype)
    {
        string dir=Path.Combine(output,"name-availability-preview");var fixture=NativeGameOracle.PreviewStore(connection,log,dir);var store=fixture.Store;string db=Environment.GetEnvironmentVariable("CN100_PREVIEW_CONNECTION")!;
        var target=NativeSelectionMutationsOracle.Seed(store,prototype,0);int id=target.Id;string owner=target.AccountId;
        // Warm only account-wide Arad using an independently created legal peer.
        // Never execute the target's C4 stages before its actual native fault.
        var initialTarget=Rows(db).Single(r=>r.Id==id);
        int slot=Enumerable.Range(0,16).First(n=>!store.ListCharacters(owner).Any(r=>r.Slot==n));
        var peer=store.CreateCharacter(owner,"状态验证旁角",0,slot,1)??throw new InvalidDataException("original C4 fault peer creation failed");
        var state=JsonNode.Parse(CharStore.NewState(0,20,1))!.AsObject();state["tutorial_finished"]=true;state["town_rest_seconds"]=0;state["inventory"]=new JsonArray(new JsonArray(65,8474,1));peer=peer with{Job=0,Level=20,StateJson=state.ToJsonString()};Replace(store,peer);
        var prime=new GameServer(fixture.Config,store,log,new AuthPending());using(var memory=new MemoryStream()){
            var session=new GameSession{Authed=true,Account=owner,Roster=store.ListCharacters(owner),Phase="Roster",Stream=memory,GamePort=10019,Perks=SoloPerks.Legacy,IsLoopback=true};ushort index=checked((ushort)session.Roster.FindIndex(r=>r.Id==peer.Id));
            await(Task)typeof(GameServer).GetMethod("DispatchAsync",Private)!.Invoke(prime,[memory,session,"name-availability-account-prime",(ushort)4,BitConverter.GetBytes(index)])!;
            await(Task)typeof(GameServer).GetMethod("CompleteInitialTownAppearanceAsync",Private)!.Invoke(prime,[memory,session,(ushort)4,BitConverter.GetBytes(index)])!;
            session.Stream=null;typeof(GameServer).GetMethod("UnregisterOnline",Private)!.Invoke(prime,[session]);
        }
        if(Rows(db).Single(r=>r.Id==id)!=initialTarget)throw new InvalidDataException("source prime mutated the independent fault target ");
        var selectedSeed=Rows(db).Single(r=>r.Id==id);var selectedState=JsonNode.Parse(selectedSeed.StateJson)!.AsObject();
        selectedState["tutorial_finished"]=true;selectedState["town_rest_seconds"]=0;selectedState["level100_highest_mail_sent"]=true;
        selectedState["fatigue_day"]=CharStore.FatigueDay(DateTimeOffset.UtcNow);selectedState["fatigue_limit"]=156;selectedState["fatigue"]=156;
        Replace(store,selectedSeed with{StateJson=selectedState.ToJsonString()});
        const string foreignOwner="name_other";const string otherMac="aabbccddee71";
        if(!store.CreateAccount(foreignOwner,"tcp-test-only"))throw new InvalidDataException("source separate name owner");
        var foreign=store.CreateCharacter(foreignOwner,"CaseName",0,0,1)??throw new InvalidDataException("source existing name");
        if(store.CreateCharacter(foreignOwner,"Äbc",0,1,1)==null)throw new InvalidDataException("source Unicode case name");
        Encoding.RegisterProvider(CodePagesEncodingProvider.Instance);
        long until=DateTimeOffset.UtcNow.ToUnixTimeSeconds()+15,expired=until-75;
        var prior=JsonNode.Parse(foreign.StateJson)!.AsObject();prior["character_rename"]=new JsonObject{
            ["Source"]=0,["Granted"]=0,["NextAllowed"]=0,["Reserved"]=new JsonObject{["old_kept"]=until,["另保留"]=until,["old_expired"]=expired}
        };
        // Legally existing prior rename archive; this is a query, not a new
        // rename/grant/claim operation.
        Replace(store,foreign with{StateJson=prior.ToJsonString()});
        var before=World(db);var all=Rows(db);var accounts=JsonSerializer.SerializeToElement(Property(store,"Accounts"));var account=accounts.EnumerateArray().Single(a=>a.GetProperty("Id").GetString()==owner);var docs=Documents(db);var input=all.Single(r=>r.Id==id);
        const string physicalMac="aabbccddee70";
        var pending=new AuthPending();var auth=new AuthHttpHost(store,log,pending);var stop=new CancellationTokenSource();var authLoop=auth.RunAsync(stop.Token);var listener=new TcpListener(IPAddress.Loopback,0);listener.Start();var game=new GameServer(fixture.Config,store,log,pending);var gameLoop=game.RunAsync(listener,stop.Token);
        var operations=new List<object>();long Now()=>DateTimeOffset.UtcNow.ToUnixTimeMilliseconds();ushort seq=0;
        byte[] Packet(ushort op,byte[] body){var frame=new byte[13+body.Length];frame[0]=1;BinaryPrimitives.WriteUInt16LittleEndian(frame.AsSpan(1),op);BinaryPrimitives.WriteInt32LittleEndian(frame.AsSpan(3),frame.Length);BinaryPrimitives.WriteUInt16LittleEndian(frame.AsSpan(11),seq++);body.CopyTo(frame,13);BinaryPrimitives.WriteUInt32LittleEndian(frame.AsSpan(7),Wire.Checksum(frame.AsSpan(11)));return frame;}
        async Task<byte[][]> ReadFrames(NetworkStream wire,int n){var frames=new List<byte[]>();using var timeout=new CancellationTokenSource(TimeSpan.FromSeconds(30));for(int i=0;i<n;i++)frames.Add(await Wire.ReadServerFrameAsync(wire,timeout.Token));return frames.ToArray();}
        async Task<byte[][]> Exchange(NetworkStream wire,ushort op,byte[] body,int count){var request=Packet(op,body);long now=Now(),tick=Environment.TickCount64;await wire.WriteAsync(request);var responses=await ReadFrames(wire,count);operations.Add(new{Kind="exchange",Request=request,Responses=responses,Now=now,Tick=tick});return responses;}
        void Checkpoint(string label){var w=World(db);if(Attempts(db)!=0)throw new InvalidDataException("source C684 attempted durable write "+label);operations.Add(new{Kind="checkpoint",Label=label,w.Revision,w.Globals,Rows=Rows(db),Documents=Documents(db),Attempts=Attempts(db),Now=Now(),Tick=Environment.TickCount64});}
        void ProbeOn(){
            foreach(var (name,table,verb) in new[]{("name_availability_world","cn100_world","UPDATE"),("name_availability_role","cn100_characters","UPDATE"),("name_availability_doc_update","cn100_documents","UPDATE"),("name_availability_doc_insert","cn100_documents","INSERT")})
                Sql(db,$"CREATE TRIGGER {name} BEFORE {verb} ON {table} FOR EACH ROW BEGIN INSERT INTO name_availability_attempts VALUES('attempt'); SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='source C684 may not attempt a save'; END");
            operations.Add(new{Kind="probe-on",Now=Now(),Tick=Environment.TickCount64});
        }
        void ProbeOff(){foreach(string name in ProbeTriggers)Sql(db,$"DROP TRIGGER IF EXISTS {name}");operations.Add(new{Kind="probe-off",Now=Now(),Tick=Environment.TickCount64});}
        byte[] Name(string name,int? declared=null,byte[]? suffix=null){byte[] data=Encoding.GetEncoding(54936).GetBytes(name);return BitConverter.GetBytes(declared??data.Length).Concat(data).Concat(suffix??[]).ToArray();}
        (string Name,byte[] Body,bool Allowed,bool Repeat) Check(string label,string name,bool allowed=true,byte[]? suffix=null)=>(label,Name(name,suffix:suffix),allowed,false);
        (string Name,byte[] Body,bool Allowed,bool Repeat) Bad(string label,byte[] body)=>(label,body,false,false);
        async Task Probe(NetworkStream wire,string label,(string Name,byte[] Body,bool Allowed,bool Repeat)[] cases,byte[]? prefix=null){
            var old=World(db);var oldRows=Rows(db);string oldDocs=JsonSerializer.Serialize(Documents(db));Checkpoint(label+"-before");ProbeOn();
            var request=new List<byte>(prefix??[]);byte[]? last=null;
            foreach(var test in cases){
                if(test.Repeat){if(last==null||!last.AsSpan(13).SequenceEqual(test.Body))throw new InvalidDataException("source C684 repeat fixture");request.AddRange(last);}
                else{last=Packet(684,test.Body);request.AddRange(last);}
            }
            request.AddRange(Packet(469,[]));long now=Now(),tick=Environment.TickCount64;await wire.WriteAsync(request.ToArray());var frames=await ReadFrames(wire,cases.Length+1);
            for(int i=0;i<cases.Length;i++){
                byte[] expected=cases[i].Allowed?[1]:[0,1,0];
                if(frames[i][0]!=1||BitConverter.ToUInt16(frames[i],1)!=684||!frames[i].AsSpan(16).SequenceEqual(expected))
                    throw new InvalidDataException("source C684 "+label+" "+cases[i].Name+" "+Convert.ToHexString(cases[i].Body)+" expected="+cases[i].Allowed+" actual="+Convert.ToHexString(frames[i]));
            }
            if(frames[^1][0]!=0||BitConverter.ToUInt16(frames[^1],1)!=402)throw new InvalidDataException("source C684 complete frame barrier "+label);
            operations.Add(new{Kind="exchange",Request=request.ToArray(),Responses=frames,Probe=label,Cases=cases.Select(x=>new{x.Name,x.Body,x.Allowed,x.Repeat}).ToArray(),Now=now,Tick=tick});
            ProbeOff();var next=World(db);
            if(old.Revision!=next.Revision||old.Globals.GetRawText()!=next.Globals.GetRawText()||!oldRows.SequenceEqual(Rows(db))||oldDocs!=JsonSerializer.Serialize(Documents(db))||Attempts(db)!=0)
                throw new InvalidDataException("source C684 not physically read-only "+label);
            Checkpoint(label+"-after");
        }
        async Task<TcpClient> ConnectSocket(){
            seq=0;var tcp=new TcpClient();await tcp.ConnectAsync((IPEndPoint)listener.LocalEndpoint);var stream=tcp.GetStream();
            operations.Add(new{Kind="connect",Responses=await ReadFrames(stream,1),Now=Now(),Tick=Environment.TickCount64});return tcp;
        }
        async Task<TcpClient> Connect(string who,string mac,string label){
            byte[] body=JsonSerializer.SerializeToUtf8Bytes(new{account=who,password="tcp-test-only",mac});
            using(var client=new TcpClient()){await client.ConnectAsync(IPAddress.Loopback,AuthHttpHost.Port);using var wire=client.GetStream();byte[] header=Encoding.ASCII.GetBytes($"POST /auth/login HTTP/1.1\r\nHost: localhost\r\nContent-Length: {body.Length}\r\nConnection: close\r\n\r\n");long now=Now(),tick=Environment.TickCount64;await wire.WriteAsync(header);await wire.WriteAsync(body);using var response=new MemoryStream();await wire.CopyToAsync(response);operations.Add(new{Kind="http",Body=body,Response=response.ToArray(),Now=now,Tick=tick});}
            var tcp=await ConnectSocket();var stream=tcp.GetStream();
            await Probe(stream,label+"-pending-not-bound",[Check("valid-free","FreeName",false),Check("valid-other","CaseName",false)]);
            await Probe(stream,label+"-bound-before-roster",[Check("valid-free","FreeName")],Packet(585,new byte[8].Concat(Encoding.ASCII.GetBytes(mac)).ToArray()));
            var roster=await Exchange(stream,8,[],7);if(!roster.Any(p=>p[0]==0&&BitConverter.ToUInt16(p,1)==2))throw new InvalidDataException("source actual C8 roster missing");
            var mid=new List<byte>();byte[] accountName=Encoding.ASCII.GetBytes(who);Wire.PutU32(mid,(uint)accountName.Length);mid.AddRange(accountName);mid.Add(0);Wire.PutU32(mid,0);mid.Add(0);Wire.PutU32(mid,0);Wire.PutU32(mid,512);mid.AddRange(new byte[512+12+2]);await Exchange(stream,1,mid.ToArray(),1);return tcp;
        }
        async Task Select(NetworkStream wire){ushort index=checked((ushort)store.ListCharacters(owner).FindIndex(r=>r.Id==id));byte[] request=Packet(4,BitConverter.GetBytes(index)).Concat(Packet(469,[])).ToArray();long now=Now(),tick=Environment.TickCount64;await wire.WriteAsync(request);var frames=new List<byte[]>();int barriers=0;using var timeout=new CancellationTokenSource(TimeSpan.FromSeconds(30));for(int i=0;i<600;i++){var p=await Wire.ReadServerFrameAsync(wire,timeout.Token);frames.Add(p);if(p[0]==0&&BitConverter.ToUInt16(p,1)==402&&++barriers==2)break;}
            if(barriers!=2||!frames.Any(p=>p[0]==1&&BitConverter.ToUInt16(p,1)==4&&p[16]==1))throw new InvalidDataException("source original C4 setup for C684");
            operations.Add(new{Kind="exchange",Request=request,Responses=frames,Now=now,Tick=tick});
        }
        async Task Exit(NetworkStream wire){await Exchange(wire,3,[0],1);using var timeout=new CancellationTokenSource(TimeSpan.FromSeconds(10));if(await wire.ReadAsync(new byte[1],timeout.Token)!=0)throw new InvalidDataException("source status C3 not retired");}
        async Task Restart(){auth.Stop();stop.Cancel();listener.Stop();await authLoop;await gameLoop;stop.Dispose();store=new CharStore(fixture.Config,log,dir);pending=new AuthPending();auth=new AuthHttpHost(store,log,pending);stop=new CancellationTokenSource();authLoop=auth.RunAsync(stop.Token);listener=new TcpListener(IPAddress.Loopback,0);listener.Start();game=new GameServer(fixture.Config,store,log,pending);gameLoop=game.RunAsync(listener,stop.Token);operations.Add(new{Kind="restart-host",Now=Now(),Tick=Environment.TickCount64});}
        try{
            Sql(db,"CREATE TABLE name_availability_attempts (field VARCHAR(32)) ENGINE=MyISAM");operations.Add(new{Kind="audit-on",Now=Now(),Tick=Environment.TickCount64});Checkpoint("initial");
            using(var unbound=await ConnectSocket()){await Probe(unbound.GetStream(),"no-http-or-owner",[Check("valid-free","FreeName",false),Bad("short",[1,2])]);unbound.Close();}
            await Task.Delay(100);operations.Add(new{Kind="client-close",Now=Now(),Tick=Environment.TickCount64});Checkpoint("unauth-disconnected");
            using(var primary=await Connect(owner,physicalMac,"primary")){
                var wire=primary.GetStream();
                if(DateTimeOffset.UtcNow.ToUnixTimeSeconds()>=until-2)throw new InvalidDataException("source reserve window elapsed before probes");
                await Probe(wire,"full-name-matrix",[
                    Check("free-no-reservation","FreeName"),("same-seq-free",Name("FreeName"),true,true),
                    Check("cross-owner-taken","CaseName",false),Check("ordinal-case-taken","cASEnAME",false),Check("unicode-ordinal-case","äBC",false),
                    Check("no-compatibility-normalize","ＣaseName"),Check("active-reserved","old_kept",false),Check("active-reserved-case","OLD_KEPT",false),Check("active-unicode-reserved","另保留",false),Check("expired-reserved","old_expired"),
                    Check("exact12-ascii","abcdefghijkl"),Check("13-ascii","abcdefghijklm",false),Check("exact12-han","天地玄黄宇宙"),Check("14-byte-han","天地玄黄宇宙洪",false),
                    Check("canonical-emoji","😀"),Check("mixed-whitespace-original"," x "),Check("punctuation-query-original","/"),Check("trailing-body-ignored","tailok",true,[0xff,0,0x81]),
                    Check("all-ascii-space"," ",false),Check("all-ideographic-space","　",false),Check("control-tab","\t",false),Check("control-null","\0",false),
                    Bad("empty-body",[]),Bad("short-header",[1,2,3]),Bad("declared-zero",Name("",0)),Bad("declared-negative",Name("a",-1)),Bad("declared-larger-than-body",Name("a",2)),
                    Bad("incomplete-multibyte",BitConverter.GetBytes(1).Concat(new byte[]{0x81}).ToArray()),
                    Bad("incomplete-four-byte",BitConverter.GetBytes(3).Concat(new byte[]{0x81,0x30,0x81}).ToArray())
                ]);
                await Select(wire);Checkpoint("selected-town-setup");
                await Probe(wire,"selected-town-query",[Check("selected-free","FreeName"),Check("selected-taken","CaseName",false),Check("selected-mixed-space"," x ")]);
                await Exchange(wire,7,[],7);Checkpoint("return-roster-setup");
                await Probe(wire,"returned-roster",[Check("return-free","FreeName")]);
                while(DateTimeOffset.UtcNow.ToUnixTimeSeconds()<=until)await Task.Delay(100);
                operations.Add(new{Kind="expiry-wait",Until=until,Now=Now(),Tick=Environment.TickCount64});
                await Probe(wire,"actual-reservation-expired",[Check("now-available","old_kept"),Check("case-now-available","OLD_KEPT"),Check("unicode-now-available","另保留"),Check("already-expired","old_expired")]);await Exit(wire);
            }
            using(var foreignTcp=await Connect(foreignOwner,otherMac,"foreign")){
                await Probe(foreignTcp.GetStream(),"foreign-global-query",[Check("other-account-free-again","FreeName"),Check("other-own-name","casename",false),Check("expired-remains-available","old_kept")]);await Exit(foreignTcp.GetStream());
            }
            await Restart();
            using(var fresh=await Connect(owner,physicalMac,"final")){
                await Probe(fresh.GetStream(),"fresh-host-query",[Check("free-remains-free","FreeName"),Check("taken-remains-taken","CASENAME",false),Check("expired-remains-available","OLD_KEPT")]);Checkpoint("durable-relogin");await Exit(fresh.GetStream());
            }
            Checkpoint("final");
        }finally{auth.Stop();stop.Cancel();listener.Stop();await authLoop;await gameLoop;stop.Dispose();foreach(string name in ProbeTriggers)Sql(db,$"DROP TRIGGER IF EXISTS {name}");Sql(db,"DROP TABLE IF EXISTS name_availability_attempts");}
        Console.WriteLine("CSHARP_NAME_AVAILABILITY_TCP_SOURCE_PASS actual-http-tcp=true raw-codec=true ordinal-ignore-case=true 12-byte=true actual-expiry=true selected-query=true repeat-unreserved=true actual-sql-attempts=0 fresh-host=true");
        return new{TargetId=id,ReservedOwner=foreignOwner,Until=until,Expired=expired,Account=account,AllAccounts=accounts,AllCharacters=all,Input=input,InputRevision=before.Revision,InputGlobals=before.Globals,InputRoster=all.Where(r=>r.AccountId==owner).OrderBy(r=>r.Slot).ToArray(),DocumentsBefore=docs,Operations=operations,Final=Rows(db).Single(r=>r.Id==id),AfterRows=Rows(db),AfterRevision=World(db).Revision,AfterGlobals=World(db).Globals,DocumentsAfter=Documents(db)};
    }
}
