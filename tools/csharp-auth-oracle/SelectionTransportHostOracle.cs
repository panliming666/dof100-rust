using System.Reflection;
using System.Buffers.Binary;
using System.Net;
using System.Net.Sockets;
using System.Text;
using System.Text.Json;
using System.Text.Json.Nodes;
using FreshRoot;
using MySqlConnector;

internal static class NativeSelectionTransportHostOracle
{
    private const BindingFlags Private=BindingFlags.Instance|BindingFlags.NonPublic;
    private static object File(CharStore store)=>typeof(CharStore).GetField("_file",Private)!.GetValue(store)!;
    private static object Property(CharStore store,string name)=>File(store).GetType().GetProperty(name)!.GetValue(File(store))!;
    private static void Replace(CharStore store,CharRow row){var next=File(store).GetType().GetMethod("StageRoster")!.Invoke(File(store),null)!;next.GetType().GetProperty("Characters")!.SetValue(next,((List<CharRow>)Property(store,"Characters")).Select(role=>role.Id==row.Id?row:role).ToList());typeof(CharStore).GetMethod("SaveFile",Private)!.Invoke(store,[next]);}
    private static CharRow[] Rows(string db){using var c=new MySqlConnection(db);c.Open();using var cmd=new MySqlCommand("SELECT snapshot_json FROM cn100_characters ORDER BY ordinal_value",c);using var r=cmd.ExecuteReader();var rows=new List<CharRow>();while(r.Read())rows.Add(JsonSerializer.Deserialize<CharRow>(r.GetString(0))!);return rows.ToArray();}
    private static (long Revision,JsonElement Globals) World(string db){using var c=new MySqlConnection(db);c.Open();using var cmd=new MySqlCommand("SELECT revision,globals_json FROM cn100_world WHERE singleton=1",c);using var r=cmd.ExecuteReader();if(!r.Read())throw new InvalidDataException("native C4 fault world absent");return(r.GetInt64(0),JsonSerializer.Deserialize<JsonElement>(r.GetString(1)));}
    private static object[] Documents(string db){using var c=new MySqlConnection(db);c.Open();using var cmd=new MySqlCommand("SELECT document_key,revision,payload FROM cn100_documents ORDER BY document_key",c);using var r=cmd.ExecuteReader();var rows=new List<object>();while(r.Read())rows.Add(new{Key=r.GetString(0),Revision=r.GetInt64(1),Payload=JsonSerializer.Deserialize<JsonElement>(r.GetString(2))});return rows.ToArray();}
    private static void Sql(string db,string query){using var c=new MySqlConnection(db);c.Open();using var cmd=new MySqlCommand(query,c);cmd.ExecuteNonQuery();}
    private static object[] Saves(string db){using var c=new MySqlConnection(db);c.Open();using var cmd=new MySqlCommand("SELECT revision,globals_json,role_json FROM selection_transport_host_audit ORDER BY ordinal_value",c);using var r=cmd.ExecuteReader();var rows=new List<object>();while(r.Read())rows.Add(new{Revision=r.GetInt64(0),Globals=JsonSerializer.Deserialize<JsonElement>(r.GetString(1)),Row=JsonSerializer.Deserialize<CharRow>(r.GetString(2))});return rows.ToArray();}
    internal static async Task<object> Read(string connection,FileLog log,string output,CharRow prototype,string stage)
    {
        string dir=Path.Combine(output,"native-selection-transport-host-"+stage.Replace(':','-'));var fixture=NativeGameOracle.PreviewStore(connection,log,dir);var store=fixture.Store;string db=Environment.GetEnvironmentVariable("CN100_PREVIEW_CONNECTION")!;
        var target=NativeSelectionMutationsOracle.Seed(store,prototype,11);int id=target.Id;string owner=target.AccountId;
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
        {
            var bytes=store.ReadNativeDocument("auction-mailbox");var document=bytes==null?new JsonObject{["Mails"]=new JsonArray(),["Level100Deliveries"]=new JsonArray()}:JsonNode.Parse(bytes)!.AsObject();
            string receipt=$"{owner}/{id}";if(document["Level100Deliveries"] is JsonArray receipts)for(int i=receipts.Count-1;i>=0;i--)if(receipts[i]!.GetValue<string>()==receipt)receipts.RemoveAt(i);
            if(document["Mails"] is JsonArray mails)for(int i=mails.Count-1;i>=0;i--)if(mails[i]?["ToCharId"]?.GetValue<int>()==id&&mails[i]?["ToAccount"]?.GetValue<string>()==owner&&mails[i]?["Sender"]?.GetValue<string>()=="赛丽亚"&&mails[i]?["Title"]?.GetValue<string>()=="满级奖励：最高天装备")mails.RemoveAt(i);
            store.SaveNativeDocument("auction-mailbox",JsonSerializer.SerializeToUtf8Bytes(document));
        }
        var before=World(db);var all=Rows(db);var accounts=JsonSerializer.SerializeToElement(Property(store,"Accounts"));var account=accounts.EnumerateArray().Single(a=>a.GetProperty("Id").GetString()==owner);var docs=Documents(db);var input=all.Single(r=>r.Id==id);
        var pending=new AuthPending();var auth=new AuthHttpHost(store,log,pending);var stop=new CancellationTokenSource();var authLoop=auth.RunAsync(stop.Token);var listener=new TcpListener(IPAddress.Loopback,0);listener.Start();var game=new GameServer(fixture.Config,store,log,pending);var gameLoop=game.RunAsync(listener,stop.Token);
        var operations=new List<object>();long Now()=>DateTimeOffset.UtcNow.ToUnixTimeMilliseconds();ushort seq=0,lastServerSeq=0;byte[][]? rosterPrelude=null;
        byte[] Packet(ushort op,byte[] body){var frame=new byte[13+body.Length];frame[0]=1;BinaryPrimitives.WriteUInt16LittleEndian(frame.AsSpan(1),op);BinaryPrimitives.WriteInt32LittleEndian(frame.AsSpan(3),frame.Length);BinaryPrimitives.WriteUInt16LittleEndian(frame.AsSpan(11),seq++);body.CopyTo(frame,13);BinaryPrimitives.WriteUInt32LittleEndian(frame.AsSpan(7),Wire.Checksum(frame.AsSpan(11)));return frame;}
        async Task<byte[][]> Read(NetworkStream wire,int n){var frames=new List<byte[]>();using var timeout=new CancellationTokenSource(TimeSpan.FromSeconds(10));for(int i=0;i<n;i++){var frame=await Wire.ReadServerFrameAsync(wire,timeout.Token);frames.Add(frame);if(frame[15]==0)lastServerSeq=BitConverter.ToUInt16(frame,11);}return frames.ToArray();}
        async Task Exchange(NetworkStream wire,ushort op,byte[] body,int count){var request=Packet(op,body);long now=Now(),tick=Environment.TickCount64;await wire.WriteAsync(request);var responses=await Read(wire,count);if(op==585)rosterPrelude=responses;operations.Add(new{Kind="exchange",Request=request,Responses=responses,Now=now,Tick=tick});}
        async Task<TcpClient> Connect(){seq=0;byte[] body=JsonSerializer.SerializeToUtf8Bytes(new{account=owner,password=FixtureCredentials.LoginSecret,mac="aabbccddee30"});using(var client=new TcpClient()){await client.ConnectAsync(IPAddress.Loopback,AuthHttpHost.Port);using var wire=client.GetStream();byte[] header=Encoding.ASCII.GetBytes($"POST /auth/login HTTP/1.1\r\nHost: localhost\r\nContent-Length: {body.Length}\r\nConnection: close\r\n\r\n");long now=Now(),tick=Environment.TickCount64;await wire.WriteAsync(header);await wire.WriteAsync(body);using var response=new MemoryStream();await wire.CopyToAsync(response);operations.Add(new{Kind="http",Body=body,Response=response.ToArray(),Now=now,Tick=tick});}
            var tcp=new TcpClient();await tcp.ConnectAsync((IPEndPoint)listener.LocalEndpoint);var stream=tcp.GetStream();operations.Add(new{Kind="connect",Responses=await Read(stream,1),Now=Now(),Tick=Environment.TickCount64});
            // C63 has no body-length branch in the original. Before binding
            // and again on the verified roster it publishes only zero Cera,
            // never the account's wallet or pending selected-role quest sync.
            await Ready(stream,false,[7,0,255]);byte[] early=Packet(8,[]);await stream.WriteAsync(early);operations.Add(new{Kind="send",Request=early,Now=Now(),Tick=Environment.TickCount64});await Task.Delay(100);await Exchange(stream,585,new byte[8].Concat(Encoding.ASCII.GetBytes("aabbccddee30")).ToArray(),7);
            var mid=new List<byte>();byte[] name=Encoding.ASCII.GetBytes(owner);Wire.PutU32(mid,(uint)name.Length);mid.AddRange(name);mid.Add(0);Wire.PutU32(mid,0);mid.Add(0);Wire.PutU32(mid,0);Wire.PutU32(mid,512);mid.AddRange(new byte[512+12+2]);await Exchange(stream,1,mid.ToArray(),1);await Ready(stream,false);return tcp;}
        async Task<bool> Select(NetworkStream wire,bool faulted){ushort index=checked((ushort)store.ListCharacters(owner).FindIndex(r=>r.Id==id));byte[] request=Packet(4,BitConverter.GetBytes(index)).Concat(Packet(469,[])).ToArray();long now=Now(),tick=Environment.TickCount64;await wire.WriteAsync(request);var frames=new List<byte[]>();int barriers=0;bool closed=false;using var timeout=new CancellationTokenSource(TimeSpan.FromSeconds(30));try{for(int i=0;i<600;i++){var p=await Wire.ReadServerFrameAsync(wire,timeout.Token);frames.Add(p);if(p[0]==0&&BitConverter.ToUInt16(p,1)==402&&++barriers==2)break;}}catch(EndOfStreamException){closed=true;}catch(IOException ex)when(ex.InnerException is SocketException){closed=true;}
            if(!closed&&(barriers!=2||!frames.Any(p=>p[0]==1&&BitConverter.ToUInt16(p,1)==4&&p[16]==1)))throw new InvalidDataException("source C4 fault did not reach expected selection barrier "+stage);
            if(!faulted&&closed)throw new InvalidDataException("source fresh C4 failed after removing fault "+stage);
            operations.Add(new{Kind=closed?"close-exchange":"exchange",Request=request,Responses=frames,Now=now,Tick=tick});return closed;}
        async Task Ready(NetworkStream wire,bool initial,byte[]? body=null){
            byte[] request=Packet(63,body??[]).Concat(Packet(469,[])).ToArray();long now=Now(),tick=Environment.TickCount64;
            await wire.WriteAsync(request);var frames=new List<byte[]>();using var timeout=new CancellationTokenSource(TimeSpan.FromSeconds(10));
            for(int i=0;i<100;i++){var frame=await Wire.ReadServerFrameAsync(wire,timeout.Token);frames.Add(frame);if(frame[15]==0)lastServerSeq=BitConverter.ToUInt16(frame,11);if(frame[0]==0&&BitConverter.ToUInt16(frame,1)==402)break;}
            bool Has(byte cls,ushort op)=>frames.Any(frame=>frame[0]==cls&&BitConverter.ToUInt16(frame,1)==op);
            if(!Has(1,63)||!Has(0,53)||!Has(0,402)||Has(0,561)!=initial||Has(0,342)!=initial||Has(0,21)!=initial||Has(0,2))
                throw new InvalidDataException("source C4 ready quest/appearance publication boundary "+stage+" initial="+initial);
            var wallet=frames.Single(frame=>frame[0]==0&&BitConverter.ToUInt16(frame,1)==53);
            if(wallet.Length!=29||wallet[16]!=1||BitConverter.ToUInt32(wallet,17)!=0||wallet[21..].Any(b=>b!=0))
                throw new InvalidDataException("source unselected/zero-Cera wallet shape "+stage);
            operations.Add(new{Kind="exchange",Request=request,Responses=frames,Now=now,Tick=tick});
        }
        async Task Exit(NetworkStream wire){await Exchange(wire,3,[0],1);using var timeout=new CancellationTokenSource(TimeSpan.FromSeconds(10));if(await wire.ReadAsync(new byte[1],timeout.Token)!=0)throw new InvalidDataException("original fault C3 did not retire");}
        void Checkpoint(string label){var w=World(db);operations.Add(new{Kind="checkpoint",Label=label,w.Revision,w.Globals,Rows=Rows(db),Documents=Documents(db),WorldSaves=Saves(db),Now=Now(),Tick=Environment.TickCount64});}
        async Task Restart(){auth.Stop();stop.Cancel();listener.Stop();await authLoop;await gameLoop;stop.Dispose();store=new CharStore(fixture.Config,log,dir);pending=new AuthPending();auth=new AuthHttpHost(store,log,pending);stop=new CancellationTokenSource();authLoop=auth.RunAsync(stop.Token);listener=new TcpListener(IPAddress.Loopback,0);listener.Start();game=new GameServer(fixture.Config,store,log,pending);gameLoop=game.RunAsync(listener,stop.Token);operations.Add(new{Kind="restart-host",Now=Now(),Tick=Environment.TickCount64});}
        var wirePrefix=Array.Empty<byte[]>();byte[]? attempted=null;
        try{
            Sql(db,"CREATE TABLE selection_transport_host_audit (ordinal_value BIGINT NOT NULL AUTO_INCREMENT PRIMARY KEY,revision BIGINT NOT NULL,globals_json LONGTEXT NOT NULL,role_json LONGTEXT NOT NULL) ENGINE=InnoDB");
            Sql(db,$"CREATE TRIGGER selection_transport_host_world AFTER UPDATE ON cn100_world FOR EACH ROW INSERT INTO selection_transport_host_audit(revision,globals_json,role_json) SELECT NEW.revision,NEW.globals_json,snapshot_json FROM cn100_characters WHERE character_id={id}");
            operations.Add(new{Kind="audit-on",Now=Now(),Tick=Environment.TickCount64});Checkpoint("initial");
            // Real original HTTP and native roster/login prelude, followed by
            // an equivalent post-auth source session for deterministic injection.
            using(var tcp=await Connect()){}
            await Task.Delay(100);
            var session=new GameSession{Authed=true,Account=owner,Mac="aabbccddee30",Roster=store.ListCharacters(owner),Phase="CharacterList",GamePort=10019,Peer=1,Perks=SoloPerks.Legacy,IsLoopback=true};
            using(var rosterWire=new MemoryStream()){
                session.Stream=rosterWire;session.Seq=BitConverter.ToUInt16(rosterPrelude![0],11);
                await(Task)typeof(GameServer).GetMethod("SendRosterAsync",Private)!.Invoke(game,[rosterWire,session,null])!;
                rosterWire.Position=0;var captured=new List<byte[]>();
                while(rosterWire.Position<rosterWire.Length)captured.Add(await Wire.ReadServerFrameAsync(rosterWire,CancellationToken.None));
                if(captured.Count!=rosterPrelude.Length||!captured.Zip(rosterPrelude).All(pair=>pair.First.SequenceEqual(pair.Second)))throw new InvalidDataException("source real C8 and reconstructed authorized roster prefix differ "+stage);
            }
            if(World(db).Revision!=before.Revision)throw new InvalidDataException("source prelude unexpectedly saved role/world "+stage);
            session.Seq=unchecked((ushort)(lastServerSeq+1));
            var pipeListener=new TcpListener(IPAddress.Loopback,0);pipeListener.Start();
            using var client=new TcpClient();
            await client.ConnectAsync((IPEndPoint)pipeListener.LocalEndpoint);
            using var accepted=await pipeListener.AcceptTcpClientAsync();pipeListener.Stop();
            using var writer=new TransportStream(accepted,frame=>{
                byte cls=frame[0];ushort op=BitConverter.ToUInt16(frame,1);
                return stage switch{"Ack"=>cls==1&&op==4,"Select"=>cls==0&&op==108,"Area"=>cls==0&&op==23,"Adventure"=>cls==0&&op==1763,"Details"=>cls==0&&op==1437,"AfterMail"=>cls==0&&op==1361,"Ready"=>cls==0&&op==1&&session.BackpackInitSent,_=>throw new InvalidDataException("unknown original C4 transport boundary")};
            });
            session.Stream=writer;
            var readTask=Task.Run(async()=>{
                var frames=new List<byte[]>();using var timeout=new CancellationTokenSource(TimeSpan.FromSeconds(30));
                try{while(true)frames.Add(await Wire.ReadServerFrameAsync(client.GetStream(),timeout.Token));}
                catch(EndOfStreamException){}catch(IOException ex)when(ex.InnerException is SocketException){}
                return frames.ToArray();
            });
            ushort index=checked((ushort)session.Roster.FindIndex(role=>role.Id==id));byte[] body=BitConverter.GetBytes(index);byte[] request=Packet(4,body);
            string? error=null;long now=Now(),tick=Environment.TickCount64;
            try{
                await(Task)typeof(GameServer).GetMethod("RefreshDailyFatigueAsync",Private)!.Invoke(game,[writer,session])!;
                await(Task)typeof(GameServer).GetMethod("ReconcileTicketProjectionAsync",Private)!.Invoke(game,[writer,session,(ushort)4])!;
                await(Task)typeof(GameServer).GetMethod("DispatchAsync",Private)!.Invoke(game,[writer,session,"local-source-transport-c4",(ushort)4,body])!;
                await(Task)typeof(GameServer).GetMethod("CompleteInitialTownAppearanceAsync",Private)!.Invoke(game,[writer,session,(ushort)4,body])!;
            }catch(Exception failure){error=(failure is TargetInvocationException targetException&&targetException.InnerException!=null?targetException.InnerException:failure).GetType().Name;}
            finally{
                session.Stream=null;typeof(GameServer).GetMethod("UnregisterOnline",Private)!.Invoke(game,[session]);
                try{accepted.Client.Shutdown(SocketShutdown.Both);}catch(SocketException){}
            }
            wirePrefix=await readTask;attempted=writer.Attempted;
            if(!writer.UnderlyingError||attempted==null||!session.TransportFailed||error!="IOException"||wirePrefix.Length!=writer.Published.Count||!wirePrefix.Zip(writer.Published).All(pair=>pair.First.SequenceEqual(pair.Second)))
                throw new InvalidDataException("source C4 genuine failed socket write/prefix mismatch "+stage+" "+error);
            if(session.EntryQuestSyncPending || session.BackpackInitSent!=(stage is "AfterMail" or "Ready") || session.TownAvatarRefreshPending)
                throw new InvalidDataException("source C4 failure changed pending markers at the wrong write boundary "+stage);
            operations.Add(new{Kind="transport-close",Request=request,Responses=wirePrefix,AttemptedFrame=attempted,EntryQuestSyncPending=session.EntryQuestSyncPending,BackpackInitSent=session.BackpackInitSent,TownAvatarRefreshPending=session.TownAvatarRefreshPending,Now=now,Tick=tick});
            Checkpoint("fault-result");
            await Restart();Checkpoint("after-fresh-store");
            using(var tcp=await Connect()){await Select(tcp.GetStream(),false);Checkpoint("fresh-retry");await Ready(tcp.GetStream(),true);await Ready(tcp.GetStream(),false);await Ready(tcp.GetStream(),false,[7,0,255]);Checkpoint("ready-sync");await Exchange(tcp.GetStream(),7,[],7);await Ready(tcp.GetStream(),false);await Exit(tcp.GetStream());}
        }finally{auth.Stop();stop.Cancel();listener.Stop();await authLoop;await gameLoop;stop.Dispose();Sql(db,"DROP TRIGGER IF EXISTS selection_transport_host_world");Sql(db,"DROP TABLE IF EXISTS selection_transport_host_audit");}
        Console.WriteLine($"CSHARP_SELECTION_TRANSPORT_HOST_SOURCE_PASS stage={stage} prefix={wirePrefix.Length} actual-socket-write=true physical-restart=true");
        return new{Stage=stage,TargetId=id,FirstClosed=true,Account=account,AllAccounts=accounts,AllCharacters=all,Input=input,InputRevision=before.Revision,InputGlobals=before.Globals,InputRoster=all.Where(r=>r.AccountId==owner).OrderBy(r=>r.Slot).ToArray(),DocumentsBefore=docs,Operations=operations,Final=Rows(db).Single(r=>r.Id==id),AfterRows=Rows(db),AfterRevision=World(db).Revision,AfterGlobals=World(db).Globals,DocumentsAfter=Documents(db)};
    }

    private sealed class TransportStream(TcpClient socket,Func<byte[],bool> reject):MemoryStream
    {
        private readonly NetworkStream wire=socket.GetStream();
        internal List<byte[]> Published=new();
        internal byte[]? Attempted;
        internal bool UnderlyingError;
        public override async ValueTask WriteAsync(ReadOnlyMemory<byte> buffer,CancellationToken cancellationToken=default)
        {
            byte[] frame=buffer.ToArray();
            if(reject(frame)){
                Attempted=frame;socket.Client.Shutdown(SocketShutdown.Send);
                try{await wire.WriteAsync(buffer,cancellationToken);}
                catch(IOException){UnderlyingError=true;throw;}
                throw new InvalidDataException("source OS write unexpectedly succeeded");
            }
            await wire.WriteAsync(buffer,cancellationToken);Published.Add(frame);
        }
    }
}
