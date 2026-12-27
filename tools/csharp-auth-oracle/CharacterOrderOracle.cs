using System.Reflection;
using System.Buffers.Binary;
using System.Net;
using System.Net.Sockets;
using System.Text;
using System.Text.Json;
using System.Text.Json.Nodes;
using FreshRoot;
using MySqlConnector;

internal static class NativeCharacterOrderOracle
{
    private const BindingFlags Private=BindingFlags.Instance|BindingFlags.NonPublic;
    private static object File(CharStore store)=>typeof(CharStore).GetField("_file",Private)!.GetValue(store)!;
    private static object Property(CharStore store,string name)=>File(store).GetType().GetProperty(name)!.GetValue(File(store))!;
    private static void Replace(CharStore store,CharRow row){var next=File(store).GetType().GetMethod("StageRoster")!.Invoke(File(store),null)!;next.GetType().GetProperty("Characters")!.SetValue(next,((List<CharRow>)Property(store,"Characters")).Select(role=>role.Id==row.Id?row:role).ToList());typeof(CharStore).GetMethod("SaveFile",Private)!.Invoke(store,[next]);}
    private static CharRow[] Rows(string db){using var c=new MySqlConnection(db);c.Open();using var cmd=new MySqlCommand("SELECT snapshot_json FROM cn100_characters ORDER BY ordinal_value",c);using var r=cmd.ExecuteReader();var rows=new List<CharRow>();while(r.Read())rows.Add(JsonSerializer.Deserialize<CharRow>(r.GetString(0))!);return rows.ToArray();}
    private static (long Revision,JsonElement Globals) World(string db){using var c=new MySqlConnection(db);c.Open();using var cmd=new MySqlCommand("SELECT revision,globals_json FROM cn100_world WHERE singleton=1",c);using var r=cmd.ExecuteReader();if(!r.Read())throw new InvalidDataException("native C4 fault world absent");return(r.GetInt64(0),JsonSerializer.Deserialize<JsonElement>(r.GetString(1)));}
    private static object[] Documents(string db){using var c=new MySqlConnection(db);c.Open();using var cmd=new MySqlCommand("SELECT document_key,revision,payload FROM cn100_documents ORDER BY document_key",c);using var r=cmd.ExecuteReader();var rows=new List<object>();while(r.Read())rows.Add(new{Key=r.GetString(0),Revision=r.GetInt64(1),Payload=JsonSerializer.Deserialize<JsonElement>(r.GetString(2))});return rows.ToArray();}
    private static void Sql(string db,string query){using var c=new MySqlConnection(db);c.Open();using var cmd=new MySqlCommand(query,c);cmd.ExecuteNonQuery();}
    private static long Attempts(string db){using var c=new MySqlConnection(db);c.Open();using var cmd=new MySqlCommand("SELECT COUNT(*) FROM character_order_attempts",c);return Convert.ToInt64(cmd.ExecuteScalar());}
    internal static async Task<object> Read(string connection,FileLog log,string output,CharRow prototype)
    {
        string dir=Path.Combine(output,"character-order-preview");
        var fixture=NativeGameOracle.PreviewStore(connection,log,dir);var store=fixture.Store;
        string db=Environment.GetEnvironmentVariable("CN100_PREVIEW_CONNECTION")!;
        var target=NativeSelectionMutationsOracle.Seed(store,prototype,0);int a=target.Id;string owner=target.AccountId;
        // Four actual same-owner physical rows with deliberately noncontiguous slots.
        CharRow Add(string name,int slot,byte favorite){
            var row=store.CreateCharacter(owner,name,0,slot,1)??throw new InvalidDataException("source order roster create failed");
            row=row with{FavoriteSlot=favorite};Replace(store,row);return row;
        }
        var bRow=Add("排序乙",2,2);var cRow=Add("排序丙",5,0);var dRow=Add("排序丁",8,5);
        int b=bRow.Id,c=cRow.Id,d=dRow.Id;
        var prime=new GameServer(fixture.Config,store,log,new AuthPending());using(var memory=new MemoryStream()){
            var session=new GameSession{Authed=true,Account=owner,Roster=store.ListCharacters(owner),Phase="Roster",Stream=memory,GamePort=10019,Perks=SoloPerks.Legacy,IsLoopback=true};
            ushort index=checked((ushort)session.Roster.FindIndex(r=>r.Id==a));
            await(Task)typeof(GameServer).GetMethod("DispatchAsync",Private)!.Invoke(prime,[memory,session,"character-order-prime",(ushort)4,BitConverter.GetBytes(index)])!;
            await(Task)typeof(GameServer).GetMethod("CompleteInitialTownAppearanceAsync",Private)!.Invoke(prime,[memory,session,(ushort)4,BitConverter.GetBytes(index)])!;
            session.Stream=null;typeof(GameServer).GetMethod("UnregisterOnline",Private)!.Invoke(prime,[session]);
        }
        var primed=Rows(db).Single(r=>r.Id==a);var state=JsonNode.Parse(primed.StateJson)!.AsObject();
        state["town_rest_seconds"]=0;state["level100_highest_mail_sent"]=true;Replace(store,primed with{StateJson=state.ToJsonString(),FavoriteSlot=0});
        const string foreignOwner="order_other";const string mac="aabbccddee50";const string secondMac="aabbccddee51";
        if(!store.CreateAccount(foreignOwner,"tcp-test-only")||store.CreateCharacter(foreignOwner,"排序旁角",0,0,1)==null)
            throw new InvalidDataException("source order separate account");
        var before=World(db);var all=Rows(db);var accounts=JsonSerializer.SerializeToElement(Property(store,"Accounts"));
        var account=accounts.EnumerateArray().Single(x=>x.GetProperty("Id").GetString()==owner);
        var docs=Documents(db);var input=all.Single(r=>r.Id==a);var initialGlobals=JsonNode.Parse(before.Globals.GetRawText())!.AsObject();
        if(initialGlobals["AccountCera"]![foreignOwner]!=null||all.Where(r=>r.AccountId==foreignOwner).Any(r=>JsonNode.Parse(r.StateJson)!["cera"]!.GetValue<int>()!=0))throw new InvalidDataException("source requires actual absent foreign zero ledger");
        var slots=all.Where(r=>r.AccountId==owner).OrderBy(r=>r.Slot).Select(r=>r.Slot).ToArray();
        if(!slots.SequenceEqual(new[]{0,2,5,8}))throw new InvalidDataException("source order fixture physical slot set");
        var pending=new AuthPending();var auth=new AuthHttpHost(store,log,pending);var stop=new CancellationTokenSource();var authLoop=auth.RunAsync(stop.Token);var listener=new TcpListener(IPAddress.Loopback,0);listener.Start();var game=new GameServer(fixture.Config,store,log,pending);var gameLoop=game.RunAsync(listener,stop.Token);
        var operations=new List<object>();long Now()=>DateTimeOffset.UtcNow.ToUnixTimeMilliseconds();ushort seq=0;long revision=before.Revision;bool entered=false;long expectedAttempts=0;
        byte[] Packet(ushort op,byte[] body,ushort? replay=null){
            var frame=new byte[13+body.Length];frame[0]=1;BinaryPrimitives.WriteUInt16LittleEndian(frame.AsSpan(1),op);BinaryPrimitives.WriteInt32LittleEndian(frame.AsSpan(3),frame.Length);
            BinaryPrimitives.WriteUInt16LittleEndian(frame.AsSpan(11),replay??seq++);body.CopyTo(frame,13);BinaryPrimitives.WriteUInt32LittleEndian(frame.AsSpan(7),Wire.Checksum(frame.AsSpan(11)));return frame;
        }
        byte[] Request(bool swap,bool insertBefore,bool sourceFixed,uint source,bool targetFixed,uint target){
            byte[] body=new byte[16];body[0]=(byte)(swap?1:0);if(!swap)body[1]=(byte)(insertBefore?1:0);int at=swap?1:2;
            body[at]=(byte)(sourceFixed?1:0);BinaryPrimitives.WriteUInt32LittleEndian(body.AsSpan(at+1),source);body[at+5]=(byte)(targetFixed?1:0);BinaryPrimitives.WriteUInt32LittleEndian(body.AsSpan(at+6),target);return body;
        }
        async Task<byte[][]> ReadFrames(NetworkStream wire,int n){var frames=new List<byte[]>();using var timeout=new CancellationTokenSource(TimeSpan.FromSeconds(30));for(int i=0;i<n;i++)frames.Add(await Wire.ReadServerFrameAsync(wire,timeout.Token));return frames.ToArray();}
        async Task<byte[][]> Exchange(NetworkStream wire,ushort op,byte[] body,int count,ushort? replay=null){
            byte[] request=Packet(op,body,replay);long now=Now(),tick=Environment.TickCount64;await wire.WriteAsync(request);var responses=await ReadFrames(wire,count);
            operations.Add(new{Kind="exchange",Request=request,Responses=responses,Now=now,Tick=tick});return responses;
        }
        async Task<ushort> Order(NetworkStream wire,byte[] body,bool success,ushort? replay=null){
            ushort requestSequence=replay??seq;
            var p=(await Exchange(wire,295,body,1,replay))[0];byte[] expected=success?[1,0,0,0,0,0,0,0]:[0,19,0,0,0,0,0,0];
            if(p[0]!=1||BitConverter.ToUInt16(p,1)!=295||!p.AsSpan(16).SequenceEqual(expected))throw new InvalidDataException("source C295 ACK "+Convert.ToHexString(body)+" expected "+success);
            return requestSequence;
        }
        async Task<TcpClient> Connect(string physicalMac){
            seq=0;byte[] body=JsonSerializer.SerializeToUtf8Bytes(new{account=owner,password="tcp-test-only",mac=physicalMac});
            using(var client=new TcpClient()){await client.ConnectAsync(IPAddress.Loopback,AuthHttpHost.Port);using var wire=client.GetStream();byte[] header=Encoding.ASCII.GetBytes($"POST /auth/login HTTP/1.1\r\nHost: localhost\r\nContent-Length: {body.Length}\r\nConnection: close\r\n\r\n");long now=Now(),tick=Environment.TickCount64;await wire.WriteAsync(header);await wire.WriteAsync(body);using var response=new MemoryStream();await wire.CopyToAsync(response);operations.Add(new{Kind="http",Body=body,Response=response.ToArray(),Now=now,Tick=tick});}
            var tcp=new TcpClient();await tcp.ConnectAsync((IPEndPoint)listener.LocalEndpoint);var stream=tcp.GetStream();
            operations.Add(new{Kind="connect",Responses=await ReadFrames(stream,1),Now=Now(),Tick=Environment.TickCount64});
            await Order(stream,Request(true,false,false,0,false,1),false);
            byte[] early=Packet(8,[]);long earlyNow=Now(),earlyTick=Environment.TickCount64;await stream.WriteAsync(early);operations.Add(new{Kind="send",Request=early,Now=earlyNow,Tick=earlyTick});await Task.Delay(100);
            await Exchange(stream,585,new byte[8].Concat(Encoding.ASCII.GetBytes(physicalMac)).ToArray(),7);
            var mid=new List<byte>();byte[] name=Encoding.ASCII.GetBytes(owner);Wire.PutU32(mid,(uint)name.Length);mid.AddRange(name);mid.Add(0);Wire.PutU32(mid,0);mid.Add(0);Wire.PutU32(mid,0);Wire.PutU32(mid,512);mid.AddRange(new byte[512+12+2]);await Exchange(stream,1,mid.ToArray(),1);
            return tcp;
        }
        async Task Exit(NetworkStream wire){await Exchange(wire,3,[0],1);using var timeout=new CancellationTokenSource(TimeSpan.FromSeconds(10));if(await wire.ReadAsync(new byte[1],timeout.Token)!=0)throw new InvalidDataException("source character order C3 not retired");}
        async Task Restart(){auth.Stop();stop.Cancel();listener.Stop();await authLoop;await gameLoop;stop.Dispose();store=new CharStore(fixture.Config,log,dir);pending=new AuthPending();auth=new AuthHttpHost(store,log,pending);stop=new CancellationTokenSource();authLoop=auth.RunAsync(stop.Token);listener=new TcpListener(IPAddress.Loopback,0);listener.Start();game=new GameServer(fixture.Config,store,log,pending);gameLoop=game.RunAsync(listener,stop.Token);operations.Add(new{Kind="restart-host",Now=Now(),Tick=Environment.TickCount64});}
        void Checkpoint(string label, params (int Id,byte Favorite)[] order){
            var w=World(db);var physical=Rows(db);var roster=physical.Where(r=>r.AccountId==owner).OrderBy(r=>r.Slot).ToArray();
            if(w.Revision!=revision||!roster.Select(r=>(r.Id,r.FavoriteSlot)).SequenceEqual(order)||!roster.Select(r=>r.Slot).SequenceEqual(slots))
                throw new InvalidDataException("source order witness "+label+" expected revision "+revision+" actual "+w.Revision);
            if(!entered){
                var expectedGlobals=initialGlobals.DeepClone();if(revision>before.Revision)expectedGlobals["AccountCera"]![foreignOwner]=0;
                if(!JsonNode.DeepEquals(JsonNode.Parse(w.Globals.GetRawText()),expectedGlobals)){
                    void Diff(JsonNode? left,JsonNode? right,string path){
                        if(JsonNode.DeepEquals(left,right))return;
                        if(left is JsonObject lo&&right is JsonObject ro){foreach(string key in lo.Select(x=>x.Key).Union(ro.Select(x=>x.Key)))Diff(lo[key],ro[key],path+"."+key);return;}
                        string old=left?.ToJsonString()??"<absent>",next=right?.ToJsonString()??"<absent>";
                        Console.WriteLine($"CSHARP_CHARACTER_ORDER_GLOBAL_DIFF path={path} before={old} after={next}");
                    }
                    Diff(expectedGlobals,JsonNode.Parse(w.Globals.GetRawText()),"Globals");
                    throw new InvalidDataException("source C295 modified globals at "+label);
                }
                foreach(var row in physical){var old=all.Single(x=>x.Id==row.Id);if((row with{Slot=old.Slot,FavoriteSlot=old.FavoriteSlot})!=old)throw new InvalidDataException("source C295 touched non-order state");if(row.AccountId!=owner&&row!=old)throw new InvalidDataException("source C295 touched foreign row");}
                if(JsonSerializer.Serialize(Documents(db))!=JsonSerializer.Serialize(docs))throw new InvalidDataException("source C295 modified documents");
            }
            if(label.EndsWith("-fault",StringComparison.Ordinal))expectedAttempts++;if(Attempts(db)!=expectedAttempts)throw new InvalidDataException("source exact order fault attempt count "+label);operations.Add(new{Kind="checkpoint",Label=label,w.Revision,w.Globals,Rows=physical,Documents=Documents(db),Attempts=Attempts(db),Order=order.Select(x=>new{Id=x.Id,Favorite=x.Favorite}).ToArray(),Now=Now(),Tick=Environment.TickCount64});
        }
        void Fault(string operation,int id=0){
            if(operation=="off"){Sql(db,"DROP TRIGGER IF EXISTS character_order_fault");operations.Add(new{Kind="fault-off",Now=Now(),Tick=Environment.TickCount64});return;}
            string table=operation=="world"?"cn100_world":"cn100_characters",verb=operation=="world"?"UPDATE":operation.ToUpperInvariant();
            string condition=operation=="world"?"TRUE":operation=="delete"?$"OLD.character_id={id}":$"NEW.character_id={id}";
            Sql(db,$"CREATE TRIGGER character_order_fault BEFORE {verb} ON {table} FOR EACH ROW BEGIN IF {condition} THEN INSERT INTO character_order_attempts VALUES('attempt'); SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='source order persistence failure'; END IF; END");
            operations.Add(new{Kind="fault-on",Operation=operation,Id=id,Now=Now(),Tick=Environment.TickCount64});
        }
        try{
            Sql(db,"CREATE TABLE character_order_attempts (field VARCHAR(32)) ENGINE=MyISAM");operations.Add(new{Kind="audit-on",Now=Now(),Tick=Environment.TickCount64});
            Checkpoint("initial",(a,0),(b,2),(c,0),(d,5));
            using(var primary=await Connect(mac)){
                var wire=primary.GetStream();ushort primarySeq=seq;operations.Add(new{Kind="suspend-connection",Now=Now(),Tick=Environment.TickCount64});
                using(var stale=await Connect(secondMac)){
                    ushort staleSeq=seq;
                    // The primary saved roster predates the second connection;
                    // both have the same authoritative initial physical list.
                    operations.Add(new{Kind="swap-connection",Now=Now(),Tick=Environment.TickCount64});seq=primarySeq;
                    byte[] swap=Request(true,false,false,0,false,2);ushort sequence=await Order(wire,swap,true);revision++;
                    Checkpoint("swap-normal",(c,0),(b,2),(a,0),(d,5));
                    await Order(wire,swap[..11],true,sequence);Checkpoint("canonical-same-sequence-replay",(c,0),(b,2),(a,0),(d,5));await Order(wire,Request(true,false,false,99,false,0),false,sequence);Checkpoint("same-sequence-different-request",(c,0),(b,2),(a,0),(d,5));
                    primarySeq=seq;operations.Add(new{Kind="swap-connection",Now=Now(),Tick=Environment.TickCount64});seq=staleSeq;
                    var staleWire=stale.GetStream();byte[] noOp=Request(true,false,false,0,false,0);ushort rejected=await Order(staleWire,noOp,false);
                    Checkpoint("stale-roster-rejected",(c,0),(b,2),(a,0),(d,5));
                    await Exchange(staleWire,8,[],6);await Order(staleWire,noOp,false,rejected);
                    Checkpoint("stale-replay-after-roster-refresh",(c,0),(b,2),(a,0),(d,5));
                    await Order(staleWire,noOp,true);Checkpoint("new-sequence-no-write",(c,0),(b,2),(a,0),(d,5));
                    await Exit(staleWire);
                }
                operations.Add(new{Kind="resume-connection",Now=Now(),Tick=Environment.TickCount64});seq=primarySeq;
                foreach(var invalid in new[]{Array.Empty<byte>(),new byte[17],new byte[]{2},Request(true,false,false,99,false,0),Request(true,false,false,0,true,0),Request(true,false,false,0,true,6),Request(true,false,true,4,false,0),Request(true,false,false,0,false,99)})
                    await Order(wire,invalid,false);
                var reserved=Request(true,false,false,0,false,1);reserved[15]=1;await Order(wire,reserved,false);
                var flags=Request(false,false,false,0,false,1);flags[1]=2;await Order(wire,flags,false);
                Checkpoint("invalid-no-write",(c,0),(b,2),(a,0),(d,5));
                await Order(wire,Request(false,true,false,2,false,0),true);revision++;Checkpoint("insert-before",(a,0),(c,0),(b,2),(d,5));
                await Order(wire,Request(false,false,false,0,false,2),true);revision++;Checkpoint("insert-after",(c,0),(b,2),(a,0),(d,5));
                await Order(wire,Request(true,false,false,2,true,1),true);revision++;Checkpoint("assign-empty-favorite",(c,0),(b,2),(a,1),(d,5));
                await Order(wire,Request(true,false,true,1,true,5),true);revision++;Checkpoint("swap-occupied-favorite",(c,0),(b,2),(d,1),(a,5));
                await Order(wire,Request(false,true,true,2,false,0),true);revision++;Checkpoint("remove-favorite-on-insert",(b,0),(c,0),(d,1),(a,5));
                await Order(wire,Request(true,false,false,0,false,0),true);Checkpoint("same-index-no-write",(b,0),(c,0),(d,1),(a,5));
                byte[] first=Request(true,false,false,0,false,1);Fault("delete",b);ushort retry=await Order(wire,first,false);Checkpoint("delete-fault",(b,0),(c,0),(d,1),(a,5));Fault("off");await Order(wire,first,true,retry);revision++;Checkpoint("delete-same-sequence-retry",(c,0),(b,0),(d,1),(a,5));
                byte[] second=Request(true,false,true,1,false,3);Fault("insert",d);retry=await Order(wire,second,false);Checkpoint("insert-fault",(c,0),(b,0),(d,1),(a,5));Fault("off");await Order(wire,second,true,retry);revision++;Checkpoint("insert-same-sequence-retry",(c,0),(b,0),(a,1),(d,5));
                byte[] favorite=Request(true,false,true,5,true,3);Fault("update",d);retry=await Order(wire,favorite,false);Checkpoint("favorite-update-fault",(c,0),(b,0),(a,1),(d,5));Fault("off");await Order(wire,favorite,true,retry);revision++;Checkpoint("favorite-same-sequence-retry",(c,0),(b,0),(a,1),(d,3));
                byte[] world=Request(true,false,false,1,false,3);Fault("world");retry=await Order(wire,world,false);Checkpoint("world-fault",(c,0),(b,0),(a,1),(d,3));Fault("off");await Order(wire,world,true,retry);revision++;Checkpoint("world-same-sequence-retry",(c,0),(d,0),(a,1),(b,3));
                if(Attempts(db)!=4)throw new InvalidDataException("source all order fault SQL attempts");
                await Exchange(wire,8,[],6);Checkpoint("roster-publication",(c,0),(d,0),(a,1),(b,3));await Exit(wire);
            }
            await Restart();using(var fresh=await Connect(mac)){
                var wire=fresh.GetStream();Checkpoint("fresh-host-ordered-roster",(c,0),(d,0),(a,1),(b,3));
                // Exact actual C4 proves the selected-phase rejection without granting a reorder.
                ushort index=checked((ushort)store.ListCharacters(owner).FindIndex(r=>r.Id==a));byte[] request=Packet(4,BitConverter.GetBytes(index)).Concat(Packet(469,[])).ToArray();
                long now=Now(),tick=Environment.TickCount64;await wire.WriteAsync(request);var frames=new List<byte[]>();int barriers=0;using var timeout=new CancellationTokenSource(TimeSpan.FromSeconds(30));
                for(int i=0;i<600;i++){var p=await Wire.ReadServerFrameAsync(wire,timeout.Token);frames.Add(p);if(p[0]==0&&BitConverter.ToUInt16(p,1)==402&&++barriers==2)break;}
                if(barriers!=2||!frames.Any(p=>p[0]==1&&BitConverter.ToUInt16(p,1)==4&&p[16]==1))throw new InvalidDataException("source order selected-phase fixture C4 failed");
                operations.Add(new{Kind="exchange",Request=request,Responses=frames,Now=now,Tick=tick});entered=true;revision=World(db).Revision;
                Checkpoint("selected-before-rejected-order",(c,0),(d,0),(a,1),(b,3));var selectedRows=Rows(db);string selectedDocs=JsonSerializer.Serialize(Documents(db));var selectedWorld=World(db);await Order(wire,Request(true,false,false,0,false,1),false);if(!selectedRows.SequenceEqual(Rows(db))||selectedDocs!=JsonSerializer.Serialize(Documents(db))||selectedWorld.Revision!=World(db).Revision||selectedWorld.Globals.GetRawText()!=World(db).Globals.GetRawText())throw new InvalidDataException("source wrong-state C295 changed physical data");Checkpoint("selected-order-no-write",(c,0),(d,0),(a,1),(b,3));
                await Exchange(wire,7,[],7);revision=World(db).Revision;Checkpoint("return-roster-order-retained",(c,0),(d,0),(a,1),(b,3));await Exit(wire);
            }
            Checkpoint("final",(c,0),(d,0),(a,1),(b,3));
        }finally{auth.Stop();stop.Cancel();listener.Stop();await authLoop;await gameLoop;stop.Dispose();Sql(db,"DROP TRIGGER IF EXISTS character_order_fault");Sql(db,"DROP TABLE IF EXISTS character_order_attempts");}
        Console.WriteLine("CSHARP_CHARACTER_ORDER_TCP_SOURCE_PASS actual-http-tcp=true noncontiguous-slots=true replay=true stale=true SQL-faults=4 fresh-host=true raw-state-unchanged=true missing-zero-wallet=true");
        return new{TargetId=a,Account=account,AllAccounts=accounts,AllCharacters=all,Input=input,InputRevision=before.Revision,InputGlobals=before.Globals,InputRoster=all.Where(r=>r.AccountId==owner).OrderBy(r=>r.Slot).ToArray(),DocumentsBefore=docs,Operations=operations,Final=Rows(db).Single(r=>r.Id==a),AfterRows=Rows(db),AfterRevision=World(db).Revision,AfterGlobals=World(db).Globals,DocumentsAfter=Documents(db)};
    }
}
