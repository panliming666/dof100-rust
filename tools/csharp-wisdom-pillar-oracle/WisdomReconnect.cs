using FreshRoot;
using MySqlConnector;
using System.Buffers.Binary;
using System.Collections.Concurrent;
using System.Net;
using System.Net.Sockets;
using System.Reflection;
using System.Text;
using System.Text.Json;
using System.Text.Json.Nodes;
using System.Text.RegularExpressions;

// This lane uses the original socket handler, including its real finally
// cleanup. No private unregister call or synthetic dead/run state is used.
internal static class WisdomReconnect
{
    const BindingFlags Private=BindingFlags.Instance|BindingFlags.NonPublic;
    internal static string Stage="reconnect-preflight";
    internal static async Task Read(string output)
    {
        Encoding.RegisterProvider(CodePagesEncodingProvider.Instance);
        string connection=Environment.GetEnvironmentVariable("CN100_MYSQL_CONNECTION")??"";
        var options=new MySqlConnectionStringBuilder(connection);
        if(options.Server!="127.0.0.1"||options.Port!=33360||!Regex.IsMatch(options.UserID,"^cn100_wisdom_[a-f0-9]{12}$")||!Regex.IsMatch(options.Database,"^dnf100_wisdom_source_[0-9]{23}$"))throw new InvalidDataException("Explicit isolated Wisdom source database");
        string directory=Path.GetDirectoryName(Path.GetFullPath(output))!;
        var config=new AppConfig();CharStore.InitializeMySql(config);
        var log=new FileLog(Path.Combine(directory,"source-log"));
        var store=new CharStore(config,log,Path.Combine(directory,"source-world"));
        if(store.Counts()!=(0,0))throw new InvalidDataException("Fresh Wisdom reconnect source schema");
        const string owner="wisdom_reconnect", password="wisdom-fixture-only",mac="aabbccddee73";
        if(!store.CreateAccount(owner,password))throw new InvalidDataException("Original reconnect account");
        var created=store.CreateCharacter(owner,"WisdomReconnect",0,0,0)!;
        var state=JsonNode.Parse(created.StateJson)!.AsObject();
        state["tutorial_finished"]=true;state["accepted_quests"]=new JsonArray();state["completed_quests"]=new JsonArray(12173,12177);
        state["level"]=96;state["exp"]=CharStore.TotalExpForLevel(96);
        state["fatigue"]=156;state["fatigue_day"]=CharStore.FatigueDay(DateTimeOffset.UtcNow);
        state["inventory"]=new JsonArray(new JsonArray(3,10312874,54),new JsonArray(1,1,2));
        var file=typeof(CharStore).GetField("_file",Private)!;
        var rows=(System.Collections.IEnumerable)file.GetValue(store)!.GetType().GetProperty("Characters")!.GetValue(file.GetValue(store))!;
        int index=rows.Cast<CharRow>().ToList().FindIndex(r=>r.Id==created.Id);
        typeof(CharStore).GetMethod("SaveRosterRow",Private)!.Invoke(store,[index,created with{Level=96,StateJson=state.ToJsonString()}]);
        var current=store.FindCharacter(created.Id)!;
        var bag=CharStore.GetInventory(current);bag.Add((363,3033,23));
        var inventory=typeof(CharStore).GetMethod("WithInventory",BindingFlags.Static|BindingFlags.NonPublic,null,[typeof(string),typeof(List<(int,long,long)>)],null)!;
        string next=(string)inventory.Invoke(null,[current.StateJson,bag])!;
        var commit=typeof(CharStore).GetMethod("CommitCharacterState",Private,null,[typeof(CharRow),typeof(string)],null)!;
        if(commit.Invoke(store,[current,next]) is not CharRow)throw new InvalidDataException("Original reconnect shared-material commit");
        using var sql=new MySqlConnection(connection);sql.Open();
        string Scalar(string command){using var q=new MySqlCommand(command,sql);return Convert.ToString(q.ExecuteScalar())!;}
        JsonElement[] Rows(string command){using var q=new MySqlCommand(command,sql);using var r=q.ExecuteReader();var values=new List<JsonElement>();while(r.Read())values.Add(JsonSerializer.Deserialize<JsonElement>(r.GetString(0)));return values.ToArray();}
        JsonElement Snapshot()=>JsonSerializer.SerializeToElement(new{Accounts=Rows("SELECT snapshot_json FROM cn100_accounts ORDER BY ordinal_value"),Characters=Rows("SELECT snapshot_json FROM cn100_characters ORDER BY ordinal_value"),Revision=long.Parse(Scalar("SELECT revision FROM cn100_world WHERE singleton=1")),Globals=JsonSerializer.Deserialize<JsonElement>(Scalar("SELECT globals_json FROM cn100_world WHERE singleton=1")),Documents=Rows("SELECT JSON_OBJECT('Key',document_key,'Revision',revision,'Payload',CAST(payload AS JSON)) FROM cn100_documents ORDER BY document_key")});
        JsonElement Runtime(GameSession s)=>JsonSerializer.SerializeToElement(new{s.Phase,s.DungeonId,s.MapId,s.Room,s.PlayerDead,DungeonEnteredAtTicks=s.DungeonEnteredAt.UtcTicks,PaidRevivalEntryTicks=s.PaidRevivalEntry.UtcTicks,s.PotionReadyAt,s.WisdomBossMap,s.WisdomLootGranted,s.WisdomPillarInitialized,s.SettlementStarted,s.SettlementPublished,s.TransportFailed});
        var input=Snapshot();
        var steps=new List<object>();var boundaries=new List<object>();
        var pending=new AuthPending();var auth=new AuthHttpHost(store,log,pending);
        using var stop=new CancellationTokenSource();
        var listener=new TcpListener(IPAddress.Loopback,0);listener.Start();
        var game=new GameServer(config,store,log,pending);
        var authTask=auth.RunAsync(stop.Token);var gameTask=game.RunAsync(listener,stop.Token);
        var online=(ConcurrentDictionary<int,GameSession>)typeof(GameServer).GetField("_online",Private)!.GetValue(game)!;
        ushort sequence=0;TcpClient? client=null;
        byte[] Packet(ushort op,byte[] body){var frame=new byte[13+body.Length];frame[0]=1;BinaryPrimitives.WriteUInt16LittleEndian(frame.AsSpan(1),op);BinaryPrimitives.WriteInt32LittleEndian(frame.AsSpan(3),frame.Length);BinaryPrimitives.WriteUInt16LittleEndian(frame.AsSpan(11),sequence++);body.CopyTo(frame,13);BinaryPrimitives.WriteUInt32LittleEndian(frame.AsSpan(7),Wire.Checksum(frame.AsSpan(11)));return frame;}
        ushort Op(byte[] frame)=>BitConverter.ToUInt16(frame,1);
        async Task<byte[]> Receive(NetworkStream wire){using var limit=new CancellationTokenSource(TimeSpan.FromSeconds(20));return await Wire.ReadServerFrameAsync(wire,limit.Token);}
        GameSession Actor()=>online.TryGetValue(created.Id,out var actor)?actor:throw new InvalidDataException("Original online role");
        async Task<byte[][]> Step(string name,ushort op,byte[] body,int notices=1){
            Stage=name;var before=Snapshot();var actor=online.GetValueOrDefault(created.Id);
            var beforeRuntime=actor==null?(JsonElement?)null:Runtime(actor);
            long now=DateTimeOffset.UtcNow.ToUnixTimeMilliseconds();
            var wire=client!.GetStream();await wire.WriteAsync(Packet(op,body).Concat(Packet(469,[])).ToArray());
            var frames=new List<byte[]>();int seen=0;
            for(int i=0;i<500;i++){var frame=await Receive(wire);if(frame[0]==0&&Op(frame)==402&&++seen==notices)break;frames.Add(frame);}
            if(seen!=notices)throw new InvalidDataException("Original socket barrier");
            actor=online.GetValueOrDefault(created.Id);
            steps.Add(new{Name=name,Opcode=op,Body=body,Now=now,Before=before,After=Snapshot(),RuntimeBefore=beforeRuntime,RuntimeAfter=actor==null?(JsonElement?)null:Runtime(actor),SelectedAfter=actor?.Selected,Frames=frames.ToArray()});
            return frames.ToArray();
        }
        async Task Join(string name){
            Stage=name;var before=Snapshot();
            byte[] body=JsonSerializer.SerializeToUtf8Bytes(new{account=owner,password,mac});
            using(var login=new TcpClient()){
                await login.ConnectAsync(IPAddress.Loopback,AuthHttpHost.Port);using var wire=login.GetStream();
                byte[] header=Encoding.ASCII.GetBytes($"POST /auth/login HTTP/1.1\r\nHost: localhost\r\nContent-Length: {body.Length}\r\nConnection: close\r\n\r\n");
                await wire.WriteAsync(header);await wire.WriteAsync(body);using var response=new MemoryStream();await wire.CopyToAsync(response);
                if(!Encoding.ASCII.GetString(response.ToArray()).StartsWith("HTTP/1.1 200",StringComparison.Ordinal))throw new InvalidDataException("Original reconnect HTTP login");
            }
            client=new TcpClient();await client.ConnectAsync((IPEndPoint)listener.LocalEndpoint);sequence=0;var stream=client.GetStream();
            var greeting=await Receive(stream);if(greeting[0]!=1||Op(greeting)!=1)throw new InvalidDataException("Original reconnect greeting");
            await stream.WriteAsync(Packet(585,new byte[8].Concat(Encoding.ASCII.GetBytes(mac)).ToArray()).Concat(Packet(8,[])).ToArray());
            bool complete=false;for(int i=0;i<100;i++){var frame=await Receive(stream);if(frame[0]==0&&Op(frame)==1767){complete=true;break;}}if(!complete)throw new InvalidDataException("Original reconnect roster");
            var mid=new List<byte>();byte[] account=Encoding.ASCII.GetBytes(owner);Wire.PutU32(mid,(uint)account.Length);mid.AddRange(account);mid.Add(0);Wire.PutU32(mid,0);mid.Add(0);Wire.PutU32(mid,0);Wire.PutU32(mid,512);mid.AddRange(new byte[512+12+2]);
            await stream.WriteAsync(Packet(1,mid.ToArray()));var ack=await Receive(stream);if(ack[0]!=1||Op(ack)!=1||ack[16]!=1)throw new InvalidDataException("Original reconnect C1");
            var selection=await Step(name+"-c4",4,[0,0],2);
            if(!selection.Any(f=>f[0]==1&&Op(f)==4&&f[16]==1))throw new InvalidDataException("Original reconnect C4");
            await Step(name+"-ready",1715,[]);
            var actor=Actor();if(actor.PlayerDead||actor.Phase!="Town"||actor.PaidRevivalEntry!=default||actor.DungeonId!=0)throw new InvalidDataException("Original new connection has no previous dungeon death or paid marker");
            boundaries.Add(new{Name=name,Before=before,After=Snapshot(),Runtime=Runtime(actor)});
        }
        async Task Disconnect(string name){
            Stage=name;var actor=Actor();var before=Snapshot();var beforeRuntime=Runtime(actor);
            client!.Dispose();client=null;
            using var limit=new CancellationTokenSource(TimeSpan.FromSeconds(15));
            while(game.IsOnline(created.Id)){limit.Token.ThrowIfCancellationRequested();await Task.Delay(10,limit.Token);}
            var after=Snapshot();
            if(before.GetProperty("Revision").GetInt64()!=after.GetProperty("Revision").GetInt64())throw new InvalidDataException("Original dungeon disconnect does not debit or refund assets");
            boundaries.Add(new{Name=name,Before=before,After=after,Runtime=beforeRuntime,OnlineAfter=game.IsOnline(created.Id)});
        }
        async Task Enter(string name){
            await Step(name+"-move",35,[44,1,250,0,5,0,0]);
            var area=new List<byte>();Wire.PutU32(area,78);area.Add(0);Wire.PutU16(area,300);Wire.PutU16(area,250);area.Add(5);
            await Step(name+"-gate",36,area.ToArray());
            var body=BitConverter.GetBytes(100000151u).Concat(new byte[]{0}).ToArray();
            var entry=await Step(name+"-entry",16,body);
            if(!entry.Any(f=>f[0]==1&&Op(f)==16&&f[16]==1))throw new InvalidDataException("Original reconnect paid entry");
            await Step(name+"-load",37,[]);
        }
        try{
            await Join("first");await Enter("first");await Step("unpaid-death",40,new byte[6]);
            if(!Actor().PlayerDead)throw new InvalidDataException("Original socket death");
            await Disconnect("disconnect-dead-unpaid");
            await Join("second");await Step("town-revival-rejected",41,BitConverter.GetBytes((ushort)created.Id));await Enter("second");
            await Step("paid-death",40,new byte[6]);await Step("paid-revival",41,BitConverter.GetBytes((ushort)created.Id));
            if(Actor().PlayerDead||Actor().PaidRevivalEntry!=Actor().DungeonEnteredAt)throw new InvalidDataException("Original socket paid revival");
            await Disconnect("disconnect-after-paid-revival");
            await Join("third");await Step("repeated-town-revival-rejected",41,BitConverter.GetBytes((ushort)created.Id));await Enter("third");await Step("third-return",42,[]);
            var final=store.FindCharacter(created.Id)!;
            long Count(long item)=>CharStore.GetInventory(final).Where(i=>i.ItemId==item).Sum(i=>i.Count);
            if(Count(1)!=1||Count(10312874)!=0||Count(3033)!=23)throw new InvalidDataException("Original reconnect paid currency conservation");
            client!.Dispose();client=null;
            using var limit=new CancellationTokenSource(TimeSpan.FromSeconds(15));while(game.IsOnline(created.Id)){limit.Token.ThrowIfCancellationRequested();await Task.Delay(10,limit.Token);}
            File.WriteAllBytes(output,JsonSerializer.SerializeToUtf8Bytes(new{Schema=1,SourceCommit="fd72e69992bcdf9cf46257469944832420df8a28",RustCommit=Environment.GetEnvironmentVariable("RUST_COMMIT"),Owner=owner,Created=created,Input=input,Steps=steps,Boundaries=boundaries,Final=Snapshot()}));
            Console.WriteLine("CSHARP_FD72_WISDOM_RECONNECT_PASS connections=3 actual-http=true actual-socket=true disconnects=2 paid-entries=3 coin-saves=1");
        }finally{client?.Dispose();auth.Stop();stop.Cancel();listener.Stop();await authTask;await gameTask;}
    }
}
