using System.Reflection;
using System.Buffers.Binary;
using System.Net;
using System.Net.Sockets;
using System.Text;
using System.Text.Json;
using System.Text.Json.Nodes;
using FreshRoot;
using MySqlConnector;

internal static class NativeRosterImageOracle
{
    private const BindingFlags Private=BindingFlags.Instance|BindingFlags.NonPublic;
    private static object File(CharStore store)=>typeof(CharStore).GetField("_file",Private)!.GetValue(store)!;
    private static object Property(CharStore store,string name)=>File(store).GetType().GetProperty(name)!.GetValue(File(store))!;
    private static void Replace(CharStore store,CharRow row){var next=File(store).GetType().GetMethod("StageRoster")!.Invoke(File(store),null)!;next.GetType().GetProperty("Characters")!.SetValue(next,((List<CharRow>)Property(store,"Characters")).Select(role=>role.Id==row.Id?row:role).ToList());typeof(CharStore).GetMethod("SaveFile",Private)!.Invoke(store,[next]);}
    private static CharRow[] Rows(string db){using var c=new MySqlConnection(db);c.Open();using var cmd=new MySqlCommand("SELECT snapshot_json FROM cn100_characters ORDER BY ordinal_value",c);using var r=cmd.ExecuteReader();var rows=new List<CharRow>();while(r.Read())rows.Add(JsonSerializer.Deserialize<CharRow>(r.GetString(0))!);return rows.ToArray();}
    private static (long Revision,JsonElement Globals) World(string db){using var c=new MySqlConnection(db);c.Open();using var cmd=new MySqlCommand("SELECT revision,globals_json FROM cn100_world WHERE singleton=1",c);using var r=cmd.ExecuteReader();if(!r.Read())throw new InvalidDataException("native C4 fault world absent");return(r.GetInt64(0),JsonSerializer.Deserialize<JsonElement>(r.GetString(1)));}
    private static object[] Documents(string db){using var c=new MySqlConnection(db);c.Open();using var cmd=new MySqlCommand("SELECT document_key,revision,payload FROM cn100_documents ORDER BY document_key",c);using var r=cmd.ExecuteReader();var rows=new List<object>();while(r.Read())rows.Add(new{Key=r.GetString(0),Revision=r.GetInt64(1),Payload=JsonSerializer.Deserialize<JsonElement>(r.GetString(2))});return rows.ToArray();}
    private static void Sql(string db,string query){using var c=new MySqlConnection(db);c.Open();using var cmd=new MySqlCommand(query,c);cmd.ExecuteNonQuery();}
    private static long Attempts(string db){using var c=new MySqlConnection(db);c.Open();using var cmd=new MySqlCommand("SELECT COUNT(*) FROM roster_image_attempts",c);return Convert.ToInt64(cmd.ExecuteScalar());}
    internal static async Task<object[]> Read(string connection,FileLog log,string output,CharRow prototype)=>
        [await ReadCase(connection,log,output,prototype,"basic"),await ReadCase(connection,log,output,prototype,"entitled"),await ReadCase(connection,log,output,prototype,"expiry")];

    private static void SeedDocument(string db,JsonObject document){
        using var c=new MySqlConnection(db);c.Open();using var cmd=new MySqlCommand("INSERT INTO cn100_documents(document_key,revision,payload) VALUES('auction-mailbox',1,@payload)",c);
        cmd.Parameters.AddWithValue("@payload",document.ToJsonString());if(cmd.ExecuteNonQuery()!=1)throw new InvalidDataException("source old theme archive seed");
    }
    private static async Task<object> ReadCase(string connection,FileLog log,string output,CharRow prototype,string mode)
    {
        string dir=Path.Combine(output,"roster-image-preview-"+mode);var fixture=NativeGameOracle.PreviewStore(connection,log,dir);var store=fixture.Store;string db=Environment.GetEnvironmentVariable("CN100_PREVIEW_CONNECTION")!;
        var target=NativeSelectionMutationsOracle.Seed(store,prototype,0);int id=target.Id;string owner=target.AccountId;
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
        if(Rows(db).Single(r=>r.Id==id)!=initialTarget)throw new InvalidDataException("source prime mutated the independent image target "+mode);
        var targetCurrent=Rows(db).Single(r=>r.Id==id);var targetState=JsonNode.Parse(targetCurrent.StateJson)!.AsObject();targetState["level100_highest_mail_sent"]=true;targetState["town_rest_seconds"]=0;
        Replace(store,targetCurrent with{StateJson=targetState.ToJsonString()});
        const string foreignOwner="image_other";const string mac="aabbccddee40";const string foreignMac="aabbccddee41";
        if(mode=="basic"){
            if(!store.CreateAccount(foreignOwner,"tcp-test-only")||store.CreateCharacter(foreignOwner,"名册主题旁账号",0,0,1)==null)
                throw new InvalidDataException("source actual secondary roster account");
        }
        Sql(db,"DELETE FROM cn100_documents WHERE document_key='auction-mailbox'");
        long until=mode=="expiry"?DateTimeOffset.UtcNow.ToUnixTimeSeconds()+5:mode=="entitled"?DateTimeOffset.UtcNow.ToUnixTimeSeconds()+3600:0;
        bool forest=mode=="entitled";
        if(mode!="basic"){
            // This is a legal existing account archive, not a simulated
            // voucher-learning or unlock operation.
            var owned=NativeFestivalOracle.FullAccount(new JsonObject{["DestinyImageUntil"]=until,["HasForestImage"]=forest,["RosterImageGroup"]=1,["RosterImageNumber"]=5});
            SeedDocument(db,new JsonObject{["Mails"]=new JsonArray(),["Festivals"]=new JsonObject{[owner]=owned}});
        }
        store=new CharStore(fixture.Config,log,dir);
        var before=World(db);var all=Rows(db);var accounts=JsonSerializer.SerializeToElement(Property(store,"Accounts"));var account=accounts.EnumerateArray().Single(a=>a.GetProperty("Id").GetString()==owner);var docs=Documents(db);var input=all.Single(r=>r.Id==id);
        var pending=new AuthPending();var auth=new AuthHttpHost(store,log,pending);var stop=new CancellationTokenSource();var authLoop=auth.RunAsync(stop.Token);var listener=new TcpListener(IPAddress.Loopback,0);listener.Start();var game=new GameServer(fixture.Config,store,log,pending);var gameLoop=game.RunAsync(listener,stop.Token);
        var operations=new List<object>();long Now()=>DateTimeOffset.UtcNow.ToUnixTimeMilliseconds();ushort seq=0;
        byte[] Packet(ushort op,byte[] body){var frame=new byte[13+body.Length];frame[0]=1;BinaryPrimitives.WriteUInt16LittleEndian(frame.AsSpan(1),op);BinaryPrimitives.WriteInt32LittleEndian(frame.AsSpan(3),frame.Length);BinaryPrimitives.WriteUInt16LittleEndian(frame.AsSpan(11),seq++);body.CopyTo(frame,13);BinaryPrimitives.WriteUInt32LittleEndian(frame.AsSpan(7),Wire.Checksum(frame.AsSpan(11)));return frame;}
        async Task<byte[][]> Read(NetworkStream wire,int n){var frames=new List<byte[]>();using var timeout=new CancellationTokenSource(TimeSpan.FromSeconds(10));for(int i=0;i<n;i++)frames.Add(await Wire.ReadServerFrameAsync(wire,timeout.Token));return frames.ToArray();}
        void ExpectImage(byte[][] frames,byte group,ushort image,bool entitlement,bool permanent){
            var frame=frames.Single(p=>p[0]==0&&BitConverter.ToUInt16(p,1)==1767);var body=frame[16..];int count=(entitlement?1:0)+(permanent?1:0);
            if(body.Length!=4+7*count||body[0]!=group||BitConverter.ToUInt16(body,1)!=image||body[3]!=count)
                throw new InvalidDataException("source N1767 selected/entitlement "+mode+" "+Convert.ToHexString(body));
            int at=4;
            if(entitlement){if(body[at]!=1||BitConverter.ToUInt16(body,at+1)!=5||BitConverter.ToInt32(body,at+3)!=until)throw new InvalidDataException("source destiny absolute deadline");at+=7;}
            if(permanent&&(body[at]!=1||BitConverter.ToUInt16(body,at+1)!=8||BitConverter.ToInt32(body,at+3)!=int.MaxValue))throw new InvalidDataException("source permanent forest image");
        }
        async Task<byte[][]> Exchange(NetworkStream wire,ushort op,byte[] body,int count){
            var request=Packet(op,body);long now=Now(),tick=Environment.TickCount64;await wire.WriteAsync(request);var responses=await Read(wire,count);
            operations.Add(new{Kind="exchange",Request=request,Responses=responses,Now=now,Tick=tick});return responses;
        }
        async Task Choose(NetworkStream wire,byte[] body,bool silent,byte group=0,ushort image=0,bool entitlement=false,bool permanent=false){
            byte[] request=Packet(1724,body).Concat(Packet(469,[])).ToArray();long now=Now(),tick=Environment.TickCount64;await wire.WriteAsync(request);
            var frames=new List<byte[]>();using var timeout=new CancellationTokenSource(TimeSpan.FromSeconds(10));
            for(int i=0;i<10;i++){var p=await Wire.ReadServerFrameAsync(wire,timeout.Token);frames.Add(p);if(p[0]==0&&BitConverter.ToUInt16(p,1)==402)break;}
            if(frames.Count!=(silent?1:2)||frames[^1][0]!=0||BitConverter.ToUInt16(frames[^1],1)!=402)
                throw new InvalidDataException("source C1724 silence/response boundary "+mode+" "+Convert.ToHexString(body));
            if(!silent)ExpectImage(frames.ToArray(),group,image,entitlement,permanent);
            operations.Add(new{Kind="exchange",Request=request,Responses=frames,Now=now,Tick=tick});
        }
        byte[] Choice(byte group,ushort image)=>[group,..BitConverter.GetBytes(image)];
        async Task<TcpClient> Connect(string who,string physicalMac,byte group,ushort image,bool entitlement,bool permanent){
            seq=0;byte[] body=JsonSerializer.SerializeToUtf8Bytes(new{account=who,password="tcp-test-only",mac=physicalMac});
            using(var client=new TcpClient()){await client.ConnectAsync(IPAddress.Loopback,AuthHttpHost.Port);using var wire=client.GetStream();byte[] header=Encoding.ASCII.GetBytes($"POST /auth/login HTTP/1.1\r\nHost: localhost\r\nContent-Length: {body.Length}\r\nConnection: close\r\n\r\n");long now=Now(),tick=Environment.TickCount64;await wire.WriteAsync(header);await wire.WriteAsync(body);using var response=new MemoryStream();await wire.CopyToAsync(response);operations.Add(new{Kind="http",Body=body,Response=response.ToArray(),Now=now,Tick=tick});}
            var tcp=new TcpClient();await tcp.ConnectAsync((IPEndPoint)listener.LocalEndpoint);var stream=tcp.GetStream();
            operations.Add(new{Kind="connect",Responses=await Read(stream,1),Now=Now(),Tick=Environment.TickCount64});
            await Choose(stream,Choice(0,2),true);
            byte[] early=Packet(8,[]);await stream.WriteAsync(early);operations.Add(new{Kind="send",Request=early,Now=Now(),Tick=Environment.TickCount64});await Task.Delay(100);
            ExpectImage(await Exchange(stream,585,new byte[8].Concat(Encoding.ASCII.GetBytes(physicalMac)).ToArray(),7),group,image,entitlement,permanent);
            var mid=new List<byte>();byte[] name=Encoding.ASCII.GetBytes(who);Wire.PutU32(mid,(uint)name.Length);mid.AddRange(name);mid.Add(0);Wire.PutU32(mid,0);mid.Add(0);Wire.PutU32(mid,0);Wire.PutU32(mid,512);mid.AddRange(new byte[512+12+2]);await Exchange(stream,1,mid.ToArray(),1);return tcp;
        }
        async Task Select(NetworkStream wire){
            ushort index=checked((ushort)store.ListCharacters(owner).FindIndex(r=>r.Id==id));byte[] request=Packet(4,BitConverter.GetBytes(index)).Concat(Packet(469,[])).ToArray();
            long now=Now(),tick=Environment.TickCount64;await wire.WriteAsync(request);var frames=new List<byte[]>();int barriers=0;using var timeout=new CancellationTokenSource(TimeSpan.FromSeconds(30));
            for(int i=0;i<600;i++){var p=await Wire.ReadServerFrameAsync(wire,timeout.Token);frames.Add(p);if(p[0]==0&&BitConverter.ToUInt16(p,1)==402&&++barriers==2)break;}
            if(barriers!=2||!frames.Any(p=>p[0]==1&&BitConverter.ToUInt16(p,1)==4&&p[16]==1))throw new InvalidDataException("source C4 legal stored roster image denied "+mode);
            operations.Add(new{Kind="exchange",Request=request,Responses=frames,Now=now,Tick=tick});
        }
        async Task Exit(NetworkStream wire){await Exchange(wire,3,[0],1);using var timeout=new CancellationTokenSource(TimeSpan.FromSeconds(10));if(await wire.ReadAsync(new byte[1],timeout.Token)!=0)throw new InvalidDataException("source image C3 not retired");}
        void Checkpoint(string label){var w=World(db);operations.Add(new{Kind="checkpoint",Label=label,w.Revision,w.Globals,Rows=Rows(db),Documents=Documents(db),Attempts=Attempts(db),Now=Now(),Tick=Environment.TickCount64});}
        void Fault(string operation){
            if(operation=="off"){Sql(db,"DROP TRIGGER IF EXISTS roster_image_fault");operations.Add(new{Kind="fault-off",Now=Now(),Tick=Environment.TickCount64});return;}
            string sqlOperation=operation=="insert"?"INSERT":"UPDATE";
            Sql(db,$"CREATE TRIGGER roster_image_fault BEFORE {sqlOperation} ON cn100_documents FOR EACH ROW BEGIN IF NEW.document_key='auction-mailbox' THEN INSERT INTO roster_image_attempts VALUES('attempt'); SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='source roster image SQL failure'; END IF; END");
            operations.Add(new{Kind="fault-on",Operation=operation,Now=Now(),Tick=Environment.TickCount64});
        }
        async Task Restart(){auth.Stop();stop.Cancel();listener.Stop();await authLoop;await gameLoop;stop.Dispose();store=new CharStore(fixture.Config,log,dir);pending=new AuthPending();auth=new AuthHttpHost(store,log,pending);stop=new CancellationTokenSource();authLoop=auth.RunAsync(stop.Token);listener=new TcpListener(IPAddress.Loopback,0);listener.Start();game=new GameServer(fixture.Config,store,log,pending);gameLoop=game.RunAsync(listener,stop.Token);operations.Add(new{Kind="restart-host",Now=Now(),Tick=Environment.TickCount64});}
        long DocRev(){using var c=new MySqlConnection(db);c.Open();using var cmd=new MySqlCommand("SELECT revision FROM cn100_documents WHERE document_key='auction-mailbox'",c);var v=cmd.ExecuteScalar();return v==null?0:Convert.ToInt64(v);}
        void Stored(string who,byte group,ushort image,long revision,long expires=0,bool permanent=false){
            if(DocRev()!=revision)throw new InvalidDataException("source roster image document revision "+mode+" expected="+revision+" actual="+DocRev());
            using var c=new MySqlConnection(db);c.Open();using var cmd=new MySqlCommand("SELECT payload FROM cn100_documents WHERE document_key='auction-mailbox'",c);
            var payload=JsonNode.Parse((string)cmd.ExecuteScalar()!)!.AsObject();var festival=payload["Festivals"]![who]!;
            if(festival["RosterImageGroup"]!.GetValue<byte>()!=group||festival["RosterImageNumber"]!.GetValue<ushort>()!=image||festival["DestinyImageUntil"]!.GetValue<long>()!=expires||festival["HasForestImage"]!.GetValue<bool>()!=permanent)
                throw new InvalidDataException("source physical selected image or entitlement changed "+mode+" "+who);
        }
        async Task Roster(NetworkStream wire,byte group,ushort image,bool entitled=false,bool permanent=false){
            ExpectImage(await Exchange(wire,8,[],6),group,image,entitled,permanent);
        }
        async Task SelectAndReturn(NetworkStream wire,byte group,ushort image,bool entitled=false,bool permanent=false){
            await Select(wire);Checkpoint("selected-full-C4");
            long rev=DocRev();await Choose(wire,Choice(0,2),true);if(DocRev()!=rev)throw new InvalidDataException("source selected C1724 unexpectedly saved");Checkpoint("selected-1724-silent");
            ExpectImage(await Exchange(wire,7,[],7),group,image,entitled,permanent);Checkpoint("C7-roster-image");
        }
        try{
            Sql(db,"CREATE TABLE roster_image_attempts (field VARCHAR(32)) ENGINE=MyISAM");
            operations.Add(new{Kind="audit-on",Now=Now(),Tick=Environment.TickCount64});Checkpoint("initial");
            if(mode=="basic"){
                using(var primary=await Connect(owner,mac,0,0,false,false)){
                    var wire=primary.GetStream();if(DocRev()!=0)throw new InvalidDataException("original empty C8 persisted mailbox");Checkpoint("empty-C8-no-doc");
                    await Choose(wire,[0,1],true);await Choose(wire,[0,1,0,0],true);
                    await Choose(wire,Choice(2,0),false);await Choose(wire,Choice(0,6),false);await Choose(wire,Choice(0,0),false);
                    if(DocRev()!=0)throw new InvalidDataException("original invalid/repeated default saved");Checkpoint("invalid-and-default-no-doc");
                    Fault("insert");await Choose(wire,Choice(0,1),false);if(Attempts(db)!=1||DocRev()!=0)throw new InvalidDataException("original first image INSERT fault");Checkpoint("failed-first-save");Fault("off");
                    long revision=0;
                    foreach(ushort image in new ushort[]{1,2,3,4,5,0,5}){
                        await Choose(wire,Choice(0,image),false,0,image);Stored(owner,0,image,++revision);Checkpoint("saved-free-"+image);
                    }
                    await Choose(wire,Choice(0,5),false,0,5);await Roster(wire,0,5);Stored(owner,0,5,revision);Checkpoint("same-and-C8-no-write");
                    ushort primarySeq=seq;operations.Add(new{Kind="suspend-connection",Now=Now(),Tick=Environment.TickCount64});
                    using(var secondary=await Connect(foreignOwner,foreignMac,0,0,false,false)){
                        await Choose(secondary.GetStream(),Choice(0,2),false,0,2);
                        Stored(foreignOwner,0,2,++revision);Stored(owner,0,5,revision);Checkpoint("foreign-account-isolated");
                        await Exit(secondary.GetStream());
                    }
                    operations.Add(new{Kind="resume-connection",Now=Now(),Tick=Environment.TickCount64});seq=primarySeq;
                    await Roster(wire,0,5);Stored(owner,0,5,revision);Checkpoint("primary-roster-after-foreign-save");
                    Fault("update");await Choose(wire,Choice(0,3),false,0,5);if(Attempts(db)!=2)throw new InvalidDataException("original image UPDATE fault missing");
                    Stored(owner,0,5,revision);Checkpoint("failed-update-keeps-cache");Fault("off");
                    Sql(db,$"UPDATE cn100_documents SET revision=revision+1,payload=JSON_SET(payload,'$.Festivals.{owner}.RosterImageGroup',0,'$.Festivals.{owner}.RosterImageNumber',3) WHERE document_key='auction-mailbox' AND revision={revision}");
                    operations.Add(new{Kind="external-doc",Owner=owner,Group=0,Image=3,ExpectedRevision=revision,Now=Now(),Tick=Environment.TickCount64});revision++;
                    Stored(owner,0,3,revision);Checkpoint("external-physical-newer");
                    await Choose(wire,Choice(0,4),false,0,5);Stored(owner,0,3,revision);
                    await Roster(wire,0,5);Stored(foreignOwner,0,2,revision);Checkpoint("stale-save-and-roster-old-cache");
                    if(World(db).Revision!=before.Revision)throw new InvalidDataException("source image selections wrote role world");
                    await Exit(wire);
                    await Restart();
                    using(var fresh=await Connect(owner,mac,0,3,false,false)){
                        var freshWire=fresh.GetStream();Stored(owner,0,3,revision);Checkpoint("fresh-host-observes-real-newer");
                        await Choose(freshWire,Choice(0,4),false,0,4);Stored(owner,0,4,++revision);Stored(foreignOwner,0,2,revision);Checkpoint("fresh-valid-save");
                        await SelectAndReturn(freshWire,0,4);Stored(owner,0,4,revision);await Exit(freshWire);
                    }
                }
            }else if(mode=="entitled"){
                using(var tcp=await Connect(owner,mac,1,5,true,true)){
                    var wire=tcp.GetStream();Stored(owner,1,5,1,until,true);Checkpoint("owned-images-C8");
                    await Choose(wire,Choice(1,8),false,1,8,true,true);Stored(owner,1,8,2,until,true);Checkpoint("select-permanent");
                    await Choose(wire,Choice(1,5),false,1,5,true,true);Stored(owner,1,5,3,until,true);Checkpoint("select-timed");
                    await Choose(wire,Choice(1,5),false,1,5,true,true);await Choose(wire,Choice(1,4),false,1,5,true,true);
                    Stored(owner,1,5,3,until,true);Checkpoint("duplicate-unowned-no-write");
                    await Choose(wire,Choice(0,4),false,0,4,true,true);Stored(owner,0,4,4,until,true);Checkpoint("free-choice-keeps-entitlement");
                    await Choose(wire,Choice(1,8),false,1,8,true,true);Stored(owner,1,8,5,until,true);Checkpoint("restore-permanent");
                    await Exit(wire);
                }
                await Restart();using(var fresh=await Connect(owner,mac,1,8,true,true)){
                    Checkpoint("entitled-fresh-host");await SelectAndReturn(fresh.GetStream(),1,8,true,true);Stored(owner,1,8,5,until,true);await Exit(fresh.GetStream());
                }
            }else{
                using(var tcp=await Connect(owner,mac,1,5,true,false)){
                    var wire=tcp.GetStream();Stored(owner,1,5,1,until,false);Checkpoint("before-real-expiry");
                    while(DateTimeOffset.UtcNow.ToUnixTimeSeconds()<=until)await Task.Delay(100);
                    operations.Add(new{Kind="expiry-wait",Until=until,Now=Now(),Tick=Environment.TickCount64});
                    await Choose(wire,Choice(1,5),false,0,0);await Choose(wire,Choice(1,8),false,0,0);await Roster(wire,0,0);
                    Stored(owner,1,5,1,until,false);Checkpoint("expired-view-fallback-no-write");
                    await SelectAndReturn(wire,0,0);Stored(owner,1,5,1,until,false);
                    await Choose(wire,Choice(0,3),false,0,3);Stored(owner,0,3,2,until,false);Checkpoint("choose-free-keeps-expired-entitlement");
                    await Exit(wire);
                }
                await Restart();using(var fresh=await Connect(owner,mac,0,3,false,false)){
                    Checkpoint("expired-fresh-host");await SelectAndReturn(fresh.GetStream(),0,3);Stored(owner,0,3,2,until,false);await Exit(fresh.GetStream());
                }
            }
            Checkpoint("final");
        }finally{auth.Stop();stop.Cancel();listener.Stop();await authLoop;await gameLoop;stop.Dispose();Sql(db,"DROP TRIGGER IF EXISTS roster_image_fault");Sql(db,"DROP TABLE IF EXISTS roster_image_attempts");}
        Console.WriteLine($"CSHARP_ROSTER_IMAGE_SOURCE_PASS mode={mode} actual-http-tcp=true no-grant=true persistent-relogin=true faults={(mode=="basic"?2:0)} actual-expiry={mode=="expiry"}");
        return new{Mode=mode,TargetId=id,Until=until,Forest=forest,Account=account,AllAccounts=accounts,AllCharacters=all,Input=input,InputRevision=before.Revision,InputGlobals=before.Globals,InputRoster=all.Where(r=>r.AccountId==owner).OrderBy(r=>r.Slot).ToArray(),DocumentsBefore=docs,Operations=operations,Final=Rows(db).Single(r=>r.Id==id),AfterRows=Rows(db),AfterRevision=World(db).Revision,AfterGlobals=World(db).Globals,DocumentsAfter=Documents(db)};
    }
}
