using System.Reflection;
using System.Buffers.Binary;
using System.Net;
using System.Net.Sockets;
using System.Text;
using System.Text.Json;
using System.Text.Json.Nodes;
using FreshRoot;
using MySqlConnector;

internal static class NativeShopCloseOracle
{
    private const BindingFlags Private=BindingFlags.Instance|BindingFlags.NonPublic;
    private static object File(CharStore store)=>typeof(CharStore).GetField("_file",Private)!.GetValue(store)!;
    private static object Property(CharStore store,string name)=>File(store).GetType().GetProperty(name)!.GetValue(File(store))!;
    private static void Replace(CharStore store,CharRow row){var next=File(store).GetType().GetMethod("StageRoster")!.Invoke(File(store),null)!;next.GetType().GetProperty("Characters")!.SetValue(next,((List<CharRow>)Property(store,"Characters")).Select(role=>role.Id==row.Id?row:role).ToList());typeof(CharStore).GetMethod("SaveFile",Private)!.Invoke(store,[next]);}
    private static CharRow[] Rows(string db){using var c=new MySqlConnection(db);c.Open();using var cmd=new MySqlCommand("SELECT snapshot_json FROM cn100_characters ORDER BY ordinal_value",c);using var r=cmd.ExecuteReader();var rows=new List<CharRow>();while(r.Read())rows.Add(JsonSerializer.Deserialize<CharRow>(r.GetString(0))!);return rows.ToArray();}
    private static (long Revision,JsonElement Globals) World(string db){using var c=new MySqlConnection(db);c.Open();using var cmd=new MySqlCommand("SELECT revision,globals_json FROM cn100_world WHERE singleton=1",c);using var r=cmd.ExecuteReader();if(!r.Read())throw new InvalidDataException("native C4 fault world absent");return(r.GetInt64(0),JsonSerializer.Deserialize<JsonElement>(r.GetString(1)));}
    private static object[] Documents(string db){using var c=new MySqlConnection(db);c.Open();using var cmd=new MySqlCommand("SELECT document_key,revision,payload FROM cn100_documents ORDER BY document_key",c);using var r=cmd.ExecuteReader();var rows=new List<object>();while(r.Read())rows.Add(new{Key=r.GetString(0),Revision=r.GetInt64(1),Payload=JsonSerializer.Deserialize<JsonElement>(r.GetString(2))});return rows.ToArray();}
    private static void Sql(string db,string query){using var c=new MySqlConnection(db);c.Open();using var cmd=new MySqlCommand(query,c);cmd.ExecuteNonQuery();}
    private static object[] Saves(string db){using var c=new MySqlConnection(db);c.Open();using var cmd=new MySqlCommand("SELECT revision,globals_json,role_json FROM shop_close_audit ORDER BY ordinal_value",c);using var r=cmd.ExecuteReader();var rows=new List<object>();while(r.Read())rows.Add(new{Revision=r.GetInt64(0),Globals=JsonSerializer.Deserialize<JsonElement>(r.GetString(1)),Row=JsonSerializer.Deserialize<CharRow>(r.GetString(2))});return rows.ToArray();}
    internal static async Task<object> Read(string connection,FileLog log,string output,CharRow prototype,string? cut=null)

    {
        string stage=cut??"ShopCloseNormal";string dir=Path.Combine(output,"native-shop-close-"+stage);var fixture=NativeGameOracle.PreviewStore(connection,log,dir);var store=fixture.Store;string db=Environment.GetEnvironmentVariable("CN100_PREVIEW_CONNECTION")!;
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
        if(Rows(db).Single(r=>r.Id==id)!=initialTarget)throw new InvalidDataException("source prime mutated the independent fault target "+stage);
        var selectedSeed=Rows(db).Single(r=>r.Id==id);var selectedState=JsonNode.Parse(selectedSeed.StateJson)!.AsObject();
        selectedState["tutorial_finished"]=true;selectedState["town_rest_seconds"]=0;selectedState["level100_highest_mail_sent"]=true;
        selectedState["fatigue_day"]=CharStore.FatigueDay(DateTimeOffset.UtcNow);selectedState["fatigue_limit"]=156;selectedState["fatigue"]=156;
        Replace(store,selectedSeed with{StateJson=selectedState.ToJsonString()});
        const int positiveCera=12345;
        if(store.SetCera(owner,id,positiveCera)==null||CharStore.GetCera(store.ListCharacters(owner).Single(r=>r.Id==id))!=positiveCera)
            throw new InvalidDataException("source actual Cera wallet setup failed");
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
        async Task Ready(NetworkStream wire,bool initial,byte[]? body=null,int expectedCera=0){
            var prior=World(db);string priorRows=JsonSerializer.Serialize(Rows(db));string priorDocs=JsonSerializer.Serialize(Documents(db));
            byte[] request=Packet(63,body??[]).Concat(Packet(469,[])).ToArray();long now=Now(),tick=Environment.TickCount64;
            await wire.WriteAsync(request);var frames=new List<byte[]>();using var timeout=new CancellationTokenSource(TimeSpan.FromSeconds(10));
            for(int i=0;i<100;i++){var frame=await Wire.ReadServerFrameAsync(wire,timeout.Token);frames.Add(frame);if(frame[15]==0)lastServerSeq=BitConverter.ToUInt16(frame,11);if(frame[0]==0&&BitConverter.ToUInt16(frame,1)==402)break;}
            bool Has(byte cls,ushort op)=>frames.Any(frame=>frame[0]==cls&&BitConverter.ToUInt16(frame,1)==op);
            if(!Has(1,63)||!Has(0,53)||!Has(0,402)||Has(0,561)!=initial||Has(0,342)!=initial||Has(0,21)!=initial||Has(0,1370)!=initial||Has(0,2)||Has(0,13)||frames.Count(frame=>frame[0]==0&&BitConverter.ToUInt16(frame,1)==1018)!=(initial?12:0))
                throw new InvalidDataException("source C4 ready quest/appearance publication boundary "+stage+" initial="+initial);
            var walletFrame=frames.Single(frame=>frame[0]==0&&BitConverter.ToUInt16(frame,1)==53);
            if(walletFrame.Length!=29||walletFrame[16]!=1||BitConverter.ToUInt32(walletFrame,17)!=(uint)expectedCera||walletFrame[21..].Any(b=>b!=0))
                throw new InvalidDataException("source C63 cached selected/zero Cera wallet shape "+stage);
            operations.Add(new{Kind="exchange",Request=request,Responses=frames,Now=now,Tick=tick});
            if(World(db).Revision!=prior.Revision||JsonSerializer.Serialize(Rows(db))!=priorRows||JsonSerializer.Serialize(Documents(db))!=priorDocs)
                throw new InvalidDataException("original C63 changed physical state");
            Checkpoint("C63-"+expectedCera+"-"+(initial?"ready":"no-sync"));
        }
        async Task Exit(NetworkStream wire){await Exchange(wire,3,[0],1);using var timeout=new CancellationTokenSource(TimeSpan.FromSeconds(10));if(await wire.ReadAsync(new byte[1],timeout.Token)!=0)throw new InvalidDataException("original fault C3 did not retire");}
        void Checkpoint(string label){var w=World(db);operations.Add(new{Kind="checkpoint",Label=label,w.Revision,w.Globals,Rows=Rows(db),Documents=Documents(db),WorldSaves=Saves(db),Now=Now(),Tick=Environment.TickCount64});}
        async Task Restart(){auth.Stop();stop.Cancel();listener.Stop();await authLoop;await gameLoop;stop.Dispose();store=new CharStore(fixture.Config,log,dir);pending=new AuthPending();auth=new AuthHttpHost(store,log,pending);stop=new CancellationTokenSource();authLoop=auth.RunAsync(stop.Token);listener=new TcpListener(IPAddress.Loopback,0);listener.Start();game=new GameServer(fixture.Config,store,log,pending);gameLoop=game.RunAsync(listener,stop.Token);operations.Add(new{Kind="restart-host",Now=Now(),Tick=Environment.TickCount64});}
        async Task<byte[][]> Command(NetworkStream wire,ushort op,byte[] inputBody){
            byte[] request=Packet(op,inputBody).Concat(Packet(469,[])).ToArray();long now=Now(),tick=Environment.TickCount64;
            await wire.WriteAsync(request);var frames=new List<byte[]>();using var timeout=new CancellationTokenSource(TimeSpan.FromSeconds(30));
            for(int i=0;i<600;i++){var frame=await Wire.ReadServerFrameAsync(wire,timeout.Token);frames.Add(frame);if(frame[0]==0&&BitConverter.ToUInt16(frame,1)==402)break;}
            if(frames.Count==0||frames[^1][0]!=0||BitConverter.ToUInt16(frames[^1],1)!=402)throw new InvalidDataException("source ordinary C63 phase barrier");
            operations.Add(new{Kind="exchange",Request=request,Responses=frames,Now=now,Tick=tick});return frames.ToArray();
        }
        byte[] Move(){var data=new byte[7];BitConverter.GetBytes((ushort)450).CopyTo(data,0);BitConverter.GetBytes((ushort)234).CopyTo(data,2);data[4]=5;return data;}
        byte[] Area(){var data=new byte[10];BitConverter.GetBytes(38u).CopyTo(data,0);data[4]=2;BitConverter.GetBytes((ushort)300).CopyTo(data,5);BitConverter.GetBytes((ushort)250).CopyTo(data,7);data[9]=5;return data;}
        try{
            Sql(db,"CREATE TABLE shop_close_audit (ordinal_value BIGINT NOT NULL AUTO_INCREMENT PRIMARY KEY,revision BIGINT NOT NULL,globals_json LONGTEXT NOT NULL,role_json LONGTEXT NOT NULL) ENGINE=InnoDB");
            Sql(db,$"CREATE TRIGGER shop_close_world AFTER UPDATE ON cn100_world FOR EACH ROW INSERT INTO shop_close_audit(revision,globals_json,role_json) SELECT NEW.revision,NEW.globals_json,snapshot_json FROM cn100_characters WHERE character_id={id}");
            operations.Add(new{Kind="audit-on",Now=Now(),Tick=Environment.TickCount64});Checkpoint("initial");
            if(cut==null){
            using(var old=await Connect()){
                var oldWire=old.GetStream();await Select(oldWire,false);Checkpoint("old-town");
                await Ready(oldWire,true,expectedCera:positiveCera);await Ready(oldWire,false,[9,8,7],positiveCera);
                await Exchange(oldWire,7,[],7);await Ready(oldWire,false);Checkpoint("old-roster");
                ushort oldSeq=seq;
                operations.Add(new{Kind="suspend-connection",Now=Now(),Tick=Environment.TickCount64});
                using(var fresh=await Connect()){
                    var freshWire=fresh.GetStream();await Select(freshWire,false);Checkpoint("new-owner-town-pending");
                    ushort newSeq=seq;operations.Add(new{Kind="owner-swap",Now=Now(),Tick=Environment.TickCount64});seq=oldSeq;
                    await Ready(oldWire,false,[0,1,2,3]);oldSeq=seq;Checkpoint("old-released-owner-no-wallet");
                    operations.Add(new{Kind="owner-swap",Now=Now(),Tick=Environment.TickCount64});seq=newSeq;
                    var moved=await Command(freshWire,35,Move());if(moved.Length!=1)throw new InvalidDataException("source C35 movement");
                    var area=await Command(freshWire,36,Area());if(!area.Any(p=>p[0]==0&&BitConverter.ToUInt16(p,1)==23&&p[22]==2))throw new InvalidDataException("source ordinary area");
                    var beforeEntry=Rows(db).Single(r=>r.Id==id);var entry=await Command(freshWire,16,[3,0,0,0,0]);
                    if(!entry.Any(p=>p[0]==1&&BitConverter.ToUInt16(p,1)==16&&p[16]==1)||CharStore.GetFatigue(Rows(db).Single(r=>r.Id==id))!=CharStore.GetFatigue(beforeEntry)-1)
                        throw new InvalidDataException("source normal C16 wrong-phase C63 setup failed");
                    Checkpoint("dungeon-select");await Ready(freshWire,false,[255],positiveCera);Checkpoint("non-town-C63-no-sync");
                    await Exit(freshWire);
                }
                operations.Add(new{Kind="resume-connection",Now=Now(),Tick=Environment.TickCount64});seq=oldSeq;await Exit(oldWire);
            }
            }else{
                using(var tcp=await Connect()){}
                await Task.Delay(100);
                var session=new GameSession{Authed=true,Account=owner,Mac="aabbccddee30",Roster=store.ListCharacters(owner),Phase="CharacterList",GamePort=10019,Peer=1,Perks=SoloPerks.Legacy,IsLoopback=true};
                using(var rosterWire=new MemoryStream()){
                    session.Stream=rosterWire;session.Seq=BitConverter.ToUInt16(rosterPrelude![0],11);
                    await(Task)typeof(GameServer).GetMethod("SendRosterAsync",Private)!.Invoke(game,[rosterWire,session,null])!;
                    rosterWire.Position=0;var captured=new List<byte[]>();while(rosterWire.Position<rosterWire.Length)captured.Add(await Wire.ReadServerFrameAsync(rosterWire,CancellationToken.None));
                    if(captured.Count!=rosterPrelude.Length||!captured.Zip(rosterPrelude).All(pair=>pair.First.SequenceEqual(pair.Second)))
                        throw new InvalidDataException("source actual C8 prelude equivalence for C63 cut "+cut);
                }
                session.Seq=unchecked((ushort)(lastServerSeq+1));
                var pipeListener=new TcpListener(IPAddress.Loopback,0);pipeListener.Start();
                using var transportClient=new TcpClient();await transportClient.ConnectAsync((IPEndPoint)pipeListener.LocalEndpoint);
                using var transportAccepted=await pipeListener.AcceptTcpClientAsync();pipeListener.Stop();
                bool armed=false;
                using var writer=new TransportStream(transportAccepted,frame=>armed&&frame[0]==0&&BitConverter.ToUInt16(frame,1)==(cut=="Wallet"?53:1018));
                session.Stream=writer;
                var reader=Task.Run(async()=>{
                    var frames=new List<byte[]>();using var timeout=new CancellationTokenSource(TimeSpan.FromSeconds(30));
                    try{while(true)frames.Add(await Wire.ReadServerFrameAsync(transportClient.GetStream(),timeout.Token));}
                    catch(EndOfStreamException){}catch(IOException ex)when(ex.InnerException is SocketException){}
                    return frames.ToArray();
                });
                async Task DispatchFixture(ushort opcode,byte[] body){
                    await(Task)typeof(GameServer).GetMethod("RefreshDailyFatigueAsync",Private)!.Invoke(game,[writer,session])!;
                    await(Task)typeof(GameServer).GetMethod("ReconcileTicketProjectionAsync",Private)!.Invoke(game,[writer,session,opcode])!;
                    await(Task)typeof(GameServer).GetMethod("DispatchAsync",Private)!.Invoke(game,[writer,session,"source-shop-close-fixture",opcode,body])!;
                    await(Task)typeof(GameServer).GetMethod("CompleteInitialTownAppearanceAsync",Private)!.Invoke(game,[writer,session,opcode,body])!;
                }
                ushort index=checked((ushort)session.Roster.FindIndex(role=>role.Id==id));byte[] selectBody=BitConverter.GetBytes(index);
                byte[] selectRequest=Packet(4,selectBody).Concat(Packet(469,[])).ToArray();long selectNow=Now(),selectTick=Environment.TickCount64;
                await DispatchFixture(4,selectBody);await DispatchFixture(469,[]);
                var selectFrames=writer.Published.ToArray();
                if(!session.EntryQuestSyncPending||selectFrames.Count(frame=>frame[0]==0&&BitConverter.ToUInt16(frame,1)==402)!=2||!selectFrames.Any(frame=>frame[0]==1&&BitConverter.ToUInt16(frame,1)==4&&frame[16]==1))
                    throw new InvalidDataException("source real C4 before C63 cut did not reach selected town");
                operations.Add(new{Kind="exchange",Request=selectRequest,Responses=selectFrames,Now=selectNow,Tick=selectTick});
                Checkpoint("before-shop-cut");var saved=World(db);string savedRows=JsonSerializer.Serialize(Rows(db));string savedDocs=JsonSerializer.Serialize(Documents(db));
                armed=true;byte[] closeBody=[7,0,255];byte[] closeRequest=Packet(63,closeBody);string? error=null;long closeNow=Now(),closeTick=Environment.TickCount64;
                try{await DispatchFixture(63,closeBody);}
                catch(Exception failure){error=(failure is TargetInvocationException targetException&&targetException.InnerException!=null?targetException.InnerException:failure).GetType().Name;}
                finally{session.Stream=null;typeof(GameServer).GetMethod("UnregisterOnline",Private)!.Invoke(game,[session]);try{transportAccepted.Client.Shutdown(SocketShutdown.Both);}catch(SocketException){}}
                var received=await reader;var prefix=received.Skip(selectFrames.Length).ToArray();
                if(!writer.UnderlyingError||writer.Attempted==null||!session.TransportFailed||error!="IOException"||received.Length!=writer.Published.Count||!received.Zip(writer.Published).All(pair=>pair.First.SequenceEqual(pair.Second))
                    || prefix.Length!=(cut=="Wallet"?1:6)||session.EntryQuestSyncPending!=(cut=="Wallet")||!session.BackpackInitSent)
                    throw new InvalidDataException("source actual C63 send-cut prefix/pending mismatch "+cut);
                if(World(db).Revision!=saved.Revision||JsonSerializer.Serialize(Rows(db))!=savedRows||JsonSerializer.Serialize(Documents(db))!=savedDocs)
                    throw new InvalidDataException("source C63 failed send changed physical state "+cut);
                operations.Add(new{Kind="transport-close",Request=closeRequest,Responses=prefix,AttemptedFrame=writer.Attempted,EntryQuestSyncPending=session.EntryQuestSyncPending,Now=closeNow,Tick=closeTick});
                Checkpoint("shop-cut-result");
            }
            await Restart();Checkpoint("after-fresh-store");
            using(var last=await Connect()){await Select(last.GetStream(),false);Checkpoint("fresh-town");await Ready(last.GetStream(),true,expectedCera:positiveCera);await Ready(last.GetStream(),false,expectedCera:positiveCera);Checkpoint("final");await Exit(last.GetStream());}
        }finally{auth.Stop();stop.Cancel();listener.Stop();await authLoop;await gameLoop;stop.Dispose();Sql(db,"DROP TRIGGER IF EXISTS shop_close_world");Sql(db,"DROP TABLE IF EXISTS shop_close_audit");}
        Console.WriteLine(cut==null?"CSHARP_SHOP_CLOSE_SOURCE_PASS mode=normal positive-wallet=true preauth-zero=true unselected-zero=true body-ignored=true prior-owner-zero=true non-town-no-sync=true ready-once=true relogin=true actual-tcp=true":$"CSHARP_SHOP_CLOSE_SOURCE_PASS mode={cut} positive-wallet=true actual-send-cut=true source-pending={(cut=="Wallet")} relogin=true actual-tcp=true");
        return new{Stage=stage,TargetId=id,Account=account,AllAccounts=accounts,AllCharacters=all,Input=input,InputRevision=before.Revision,InputGlobals=before.Globals,InputRoster=all.Where(r=>r.AccountId==owner).OrderBy(r=>r.Slot).ToArray(),DocumentsBefore=docs,Operations=operations,Final=Rows(db).Single(r=>r.Id==id),AfterRows=Rows(db),AfterRevision=World(db).Revision,AfterGlobals=World(db).Globals,DocumentsAfter=Documents(db)};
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
