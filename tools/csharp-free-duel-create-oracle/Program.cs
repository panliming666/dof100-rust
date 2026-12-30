using FreshRoot;
using MySqlConnector;
using System.Collections.Concurrent;
using System.Reflection;
using System.Buffers.Binary;
using System.Net;
using System.Net.Sockets;
using System.Text;
using System.Text.Json;
using System.Text.Json.Nodes;
using System.Text.RegularExpressions;

// Fixed original source, genuine generated current owner in native dedicated
// FreeDuel channel, ephemeral room creation and emitted owner list only.
// No combat, peer endpoint setup, partner, awards, or production changes.
const string Pin="fd72e69992bcdf9cf46257469944832420df8a28";
const BindingFlags Private=BindingFlags.Instance|BindingFlags.NonPublic;
string stage="preflight";
void Need(bool ok,string label){if(!ok){Console.Error.WriteLine("Source F104 check: "+label);throw new InvalidDataException("Original duel lobby: "+label);}}
try
{
    Need(args.Length==1&&Environment.Version.Major==10&&Environment.GetEnvironmentVariable("SOURCE_COMMIT")==Pin,"fixed original source");
    string rust=Environment.GetEnvironmentVariable("RUST_COMMIT")??"";
    string owner=Environment.GetEnvironmentVariable("F104_OWNER")??"",password=Environment.GetEnvironmentVariable("F104_PASSWORD")??"",mac=Environment.GetEnvironmentVariable("F104_MAC")??"";
    Need(Regex.IsMatch(rust,"^[a-f0-9]{40}$")&&Regex.IsMatch(owner,"^f104_[a-f0-9]{12}$")&&Regex.IsMatch(password,"^[a-f0-9]{48}$")&&Regex.IsMatch(mac,"^[a-f0-9]{12}$"),"disposable identity");
    var connection=Environment.GetEnvironmentVariable("CN100_MYSQL_CONNECTION")??"";
    var options=new MySqlConnectionStringBuilder(connection);
    Need(options.Server=="127.0.0.1"&&options.Port==33360&&Regex.IsMatch(options.UserID,"^cn100_f104_[a-f0-9]{12}$")&&Regex.IsMatch(options.Database,"^dnf100_f104_duel_source_[0-9]{23}$"),"dedicated private schema");
    string output=Path.GetFullPath(args[0]),dir=Path.GetDirectoryName(output)!;
    Need(Path.GetFileName(output)=="source.json"&&!File.Exists(output),"exclusive private receipt");
    Encoding.RegisterProvider(CodePagesEncodingProvider.Instance);
    var config=new AppConfig();CharStore.InitializeMySql(config);
    var log=new FileLog(Path.Combine(dir,"source-log"));var store=new CharStore(config,log,Path.Combine(dir,"source-world"));
    Need(store.Counts()==(0,0),"empty isolated schema");
    Need(store.CreateAccount(owner,password),"actual original account");
    var created=store.CreateCharacter(owner,"DuelOwner",0,0,0)??throw new InvalidDataException("Original role creation");
    int id=created.Id;
    Need(created.Level==1&&created.AccountId==owner,"ordinary actual generated role");
    using var sql=new MySqlConnection(connection);sql.Open();
    string Scalar(string command){using var q=new MySqlCommand(command,sql);return Convert.ToString(q.ExecuteScalar())!;}
    JsonElement[] Rows(string command){using var q=new MySqlCommand(command,sql);using var r=q.ExecuteReader();var result=new List<JsonElement>();while(r.Read())result.Add(JsonSerializer.Deserialize<JsonElement>(r.GetString(0)));return result.ToArray();}
    JsonNode Snapshot()=>JsonSerializer.SerializeToNode(new{Accounts=Rows("SELECT snapshot_json FROM cn100_accounts ORDER BY ordinal_value,account_id"),Characters=Rows("SELECT snapshot_json FROM cn100_characters ORDER BY ordinal_value,character_id"),Revision=long.Parse(Scalar("SELECT revision FROM cn100_world WHERE singleton=1")),Globals=JsonSerializer.Deserialize<JsonElement>(Scalar("SELECT globals_json FROM cn100_world WHERE singleton=1")),Documents=Rows("SELECT JSON_OBJECT('Key',document_key,'Revision',revision,'Payload',CAST(payload AS JSON)) FROM cn100_documents ORDER BY document_key")})!;
    var baseTable=new ChannelTable("");
    var free=baseTable.Endpoints.Single(e=>e.Def.Type==13);
    var duel=baseTable.Endpoints.Single(e=>e.Def.Type==8);
    Need(free.Def.Group==99&&free.Def.Id==125&&duel.Def.Group==99&&duel.Def.Id==126,"original built-in duel channels");
    TcpListener Listen(){var l=new TcpListener(IPAddress.Loopback,0);l.Start();Need(!baseTable.Endpoints.Any(e=>e.Port==((IPEndPoint)l.LocalEndpoint).Port),"exclusive loopback test endpoint");return l;}
    var freeListener=Listen();var duelListener=Listen();var ordinaryListener=Listen();
    int Port(TcpListener l)=>((IPEndPoint)l.LocalEndpoint).Port;
    var table=new ChannelTable(baseTable,new Dictionary<int,int>{{free.Port,Port(freeListener)},{duel.Port,Port(duelListener)}});
    Need(table.Endpoints.Single(e=>e.Port==Port(freeListener)).Def.Type==13&&table.Endpoints.Single(e=>e.Port==Port(duelListener)).Def.Type==8&&!table.Endpoints.Any(e=>e.Port==Port(ordinaryListener)),"actual source listener table");
    AuthPending pending=new();var auth=new AuthHttpHost(store,log,pending);using var stop=new CancellationTokenSource();var authLoop=auth.RunAsync(stop.Token);
    var game=new GameServer(config,store,log,pending,table);
    var loops=new[]{game.RunAsync(freeListener,stop.Token),game.RunAsync(duelListener,stop.Token),game.RunAsync(ordinaryListener,stop.Token)};
    ushort seq=0;
    byte[] Packet(ushort op,byte[] body){var f=new byte[13+body.Length];f[0]=1;BinaryPrimitives.WriteUInt16LittleEndian(f.AsSpan(1),op);BinaryPrimitives.WriteInt32LittleEndian(f.AsSpan(3),f.Length);BinaryPrimitives.WriteUInt16LittleEndian(f.AsSpan(11),seq++);body.CopyTo(f,13);BinaryPrimitives.WriteUInt32LittleEndian(f.AsSpan(7),Wire.Checksum(f.AsSpan(11)));return f;}
    bool Key(byte[] f,byte cls,ushort op)=>f[0]==cls&&BitConverter.ToUInt16(f,1)==op;
    async Task<byte[]> Frame(NetworkStream wire){using var timeout=new CancellationTokenSource(TimeSpan.FromSeconds(30));return await Wire.ReadServerFrameAsync(wire,timeout.Token);}
    async Task<byte[][]> Barrier(NetworkStream wire,ushort op,byte[] body,int notices=1)
    {
        // Only before room creation: original C469 itself removes room membership.
        await wire.WriteAsync(Packet(op,body).Concat(Packet(469,[])).ToArray());var frames=new List<byte[]>();int seen=0;
        for(int i=0;i<500;i++){var f=await Frame(wire);frames.Add(f);if(Key(f,0,402)&&++seen==notices)break;}
        Need(seen==notices&&Key(frames[^1],0,402),"actual original entry barrier");return frames.Take(frames.Count-1).ToArray();
    }
    async Task<byte[][]> RoomBarrier(NetworkStream wire,ushort op,byte[] body)
    {
        // Existing source C637 empty current-Town rejection is read-only and
        // does not leave a room. C1715 init completes before this later ACK.
        var packets=Packet(op,body).Concat(Packet(637,[])).ToArray();
        await wire.WriteAsync(packets);var frames=new List<byte[]>();
        for(int i=0;i<500;i++){var f=await Frame(wire);if(Key(f,1,637)){Need(f.AsSpan(16).SequenceEqual(Packets.Fail(1)),"original current-town rejection barrier");return frames.ToArray();}frames.Add(f);}
        throw new InvalidDataException("Missing original current-town rejection barrier");
    }
    var online=(ConcurrentDictionary<int,GameSession>)typeof(GameServer).GetField("_online",Private)!.GetValue(game)!;
    var rooms=(FreeDuel)typeof(GameServer).GetField("_duels",Private)!.GetValue(game)!;
    var currentPlayer=typeof(GameServer).GetMethod("CurrentPlayer",Private)!;
    var channelType=typeof(GameServer).GetMethod("LoginChannelType",Private)!;
    GameSession Owner(byte channel)
    {
        Need(online.TryGetValue(id,out var actor)&&online.Count==1&&actor.Account==owner&&actor.Selected?.AccountId==owner&&actor.Selected.Id==id&&actor.Phase=="Town"&&actor.Peer>0&&actor.PartyId==0&&actor.SpecialRunKind==0&&actor.SpecialRunPartyId==0&&(bool)currentPlayer.Invoke(game,[actor])!&&(byte)channelType.Invoke(game,[actor])! == channel,"actual current authenticated source owner");
        Need(channel==22?actor!.Town==38:actor!.Town==10&&actor.Area==0&&actor.X==474&&actor.Y==234&&actor.Dir==5,"original channel entry town");
        return actor!;
    }
    async Task<TcpClient> Join(TcpListener listener,byte channel)
    {
        seq=0;
        byte[] loginBody=JsonSerializer.SerializeToUtf8Bytes(new{account=owner,password,mac});
        using(var http=new TcpClient()){await http.ConnectAsync(IPAddress.Loopback,AuthHttpHost.Port);using var wire=http.GetStream();await wire.WriteAsync(Encoding.ASCII.GetBytes($"POST /auth/login HTTP/1.1\r\nHost: localhost\r\nContent-Length: {loginBody.Length}\r\nConnection: close\r\n\r\n"));await wire.WriteAsync(loginBody);using var response=new MemoryStream();await wire.CopyToAsync(response);Need(Encoding.ASCII.GetString(response.ToArray()).StartsWith("HTTP/1.1 200"),"actual source authentication");}
        var client=new TcpClient();await client.ConnectAsync((IPEndPoint)listener.LocalEndpoint);var stream=client.GetStream();Need(Key(await Frame(stream),1,1),"source greeting");
        await stream.WriteAsync(Packet(585,new byte[8].Concat(Encoding.ASCII.GetBytes(mac)).ToArray()).Concat(Packet(8,[])).ToArray());
        var roster=new List<byte[]>();for(int i=0;i<30;i++){var f=await Frame(stream);roster.Add(f);if(Key(f,0,1767))break;}
        Need(roster.Any(f=>Key(f,0,2))&&Key(roster[^1],0,1767),"actual source roster");
        var login=new List<byte>();var name=Encoding.ASCII.GetBytes(owner);Wire.PutU32(login,(uint)name.Length);login.AddRange(name);login.Add(0);Wire.PutU32(login,0);login.Add(0);Wire.PutU32(login,0);Wire.PutU32(login,512);login.AddRange(new byte[512+12+2]);
        await stream.WriteAsync(Packet(1,login.ToArray()));var accepted=await Frame(stream);Need(Key(accepted,1,1)&&accepted[16]==1,"source C1");
        var selection=await Barrier(stream,4,[0,0],2);Need(selection.Any(f=>Key(f,1,4)&&f[16]==1)&&selection.Any(f=>Key(f,0,707))&&selection.Any(f=>Key(f,0,1763)),"actual source C4");
        var ready=await RoomBarrier(stream,1715,new byte[16]);Need(ready.Any(f=>Key(f,1,1715)&&f.AsSpan(16).SequenceEqual(new byte[]{1,0,0,0,0})),"actual source live heartbeat");Owner(channel);return client;
    }
    async Task Exit(TcpClient client)
    {
        var stream=client.GetStream();await stream.WriteAsync(Packet(3,[0]));Need(Key(await Frame(stream),1,3),"source clean exit");
        using var timeout=new CancellationTokenSource(TimeSpan.FromSeconds(15));var closeBuffer=new byte[8192];int total=0,read;while((read=await stream.ReadAsync(closeBuffer,timeout.Token))!=0){total+=read;Need(total<=1048576,"bounded source disconnect notices");}
    }

    var cases=new List<object>();
    var valid=new byte[]{1,0,0,0,0,0}; // source preset 1, map0, no password, ordinary mode
    var invalid=new byte[]{1,8,0,0,0,0}; // source map guard rejects 8
    byte[][] PacketBodies(byte[][] frames,byte cls,ushort op)=>frames.Where(f=>Key(f,cls,op)).Select(f=>f[16..]).ToArray();
    async Task<byte[][]> Observe(TcpClient client,byte channel,string label,byte[] body)
    {
        stage=label;var actor=Owner(channel);var before=Snapshot();
        var frames=await RoomBarrier(client.GetStream(),50,body);
        Need(ReferenceEquals(actor,Owner(channel))&&JsonNode.DeepEquals(before,Snapshot()),label+" unchanged physical own state");
        Need(!frames.Any(f=>Key(f,0,47)||Key(f,0,46)||Key(f,0,14)),label+" no duel results or inventory writes");
        cases.Add(new{Label=label,Channel=channel,Body=body,Frames=frames,NoWrite=true});
        return frames;
    }
    ushort Created(byte[][] frames,GameSession actor)
    {
        Need(rooms.Find(actor) is {},"actual original room exists");
        var room=rooms.Find(actor)!;Need(room.Port==actor.GamePort&&room.Preset==1&&room.Map==0&&room.Mode==2&&room.Owner==0&&room.Phase==0&&room.Deadline==0&&room.Password.Length==0&&room.Players.Length==1&&ReferenceEquals(room.Seats[0].Player,actor)&&room.Seats[0].Team==1&&!room.Seats[0].Ready&&room.Seats.Skip(1).All(x=>x.Player==null)&&actor.DuelRoomActive,"actual sole current room source state");
        Need(PacketBodies(frames,1,50).Single().SequenceEqual(new byte[]{1}),"original C50 success");
        Need(PacketBodies(frames,0,41).Single().SequenceEqual(FreeDuel.List([room])),"actual emitted source N41 list");
        Need(PacketBodies(frames,0,43).Single().SequenceEqual(FreeDuel.Seats(room)),"actual original N43 seats");
        Need(PacketBodies(frames,0,23).Any(b=>b.SequenceEqual(Packets.UserArea((uint)actor.Selected!.Id,10,254,actor.X,actor.Y,actor.Dir))),"actual exact own room area update");
        return room.Id;
    }
    async Task CloseAndWait(TcpClient client,GameSession actor)
    {
        await Exit(client);client.Dispose();
        for(int i=0;i<100&&online.Count!=0;i++)await Task.Delay(10);
        Need(online.Count==0&&rooms.Find(actor)==null,"actual source disconnect removes room and old owner");
    }
    try
    {
        stage="ordinary-selection";var normal=await Join(ordinaryListener,22);
        var normalActor=Owner(22);var ordinary=await Observe(normal,22,"ordinary-deny",valid);
        Need(rooms.Find(normalActor)==null&&!normalActor.DuelRoomActive&&!ordinary.Any(f=>Key(f,1,50)||Key(f,0,41)||Key(f,0,43)),"source ordinary C50 unhandled");
        await CloseAndWait(normal,normalActor);
        stage="type8-selection";var other=await Join(duelListener,8);
        var otherActor=Owner(8);var denied=await Observe(other,8,"type8-deny",valid);
        Need(PacketBodies(denied,1,50).Single().SequenceEqual(Packets.Fail(19))&&rooms.Find(otherActor)==null&&!otherActor.DuelRoomActive&&!denied.Any(f=>Key(f,0,41)||Key(f,0,43)),"source type8 refuses normal room");
        await CloseAndWait(other,otherActor);
        stage="free-selection";var first=await Join(freeListener,13);var current=Owner(13);
        var bad=await Observe(first,13,"invalid-map",invalid);
        Need(PacketBodies(bad,1,50).Single().SequenceEqual(Packets.Fail(19))&&rooms.Find(current)==null&&!current.DuelRoomActive,"source illegal map refused");
        var positive=await Observe(first,13,"create",valid);ushort firstId=Created(positive,current);
        var duplicate=await Observe(first,13,"duplicate",valid);
        Need(PacketBodies(duplicate,1,50).Single().SequenceEqual(Packets.Fail(19))&&rooms.Find(current)?.Id==firstId&&current.DuelRoomActive&&!duplicate.Any(f=>Key(f,0,41)||Key(f,0,43)),"source duplicate denied, old room remains");
        await CloseAndWait(first,current);
        stage="relogin";var renewed=await Join(freeListener,13);var fresh=Owner(13);
        Need(!ReferenceEquals(current,fresh)&&rooms.Find(fresh)==null&&!fresh.DuelRoomActive,"fresh actual owner no old room");
        var second=await Observe(renewed,13,"fresh-create",valid);ushort secondId=Created(second,fresh);
        Need(secondId!=firstId,"fresh distinct original room ID");await CloseAndWait(renewed,fresh);
        Need(cases.Count==6,"exact source cases");
        using var outputFile=new FileStream(output,FileMode.CreateNew,FileAccess.Write,FileShare.None);
        JsonSerializer.Serialize(outputFile,new{Schema=1,SourceCommit=Pin,RustCommit=rust,Scope="original-current-owner-free-duel-create-only",ActualSourceTcp=true,GeneratedOwnRoleOnly=true,Channels=new[]{22,8,13},Cases=cases,RoomIds=new[]{firstId,secondId},Complete=true});
        Console.WriteLine("CSHARP_FD72_FREE_DUEL_CREATE_PASS channels=22/8/13 creates=2 emitted-lists=2 invalid=1 duplicate=1 zero-writes=6 disconnect=2 battle=false");
    }
    finally{auth.Stop();stop.Cancel();freeListener.Stop();duelListener.Stop();ordinaryListener.Stop();await authLoop;await Task.WhenAll(loops);}
}
catch(Exception failure)
{
    Console.Error.WriteLine("Source F104 stage: "+stage);Console.Error.WriteLine("Source exception type: "+failure.GetBaseException().GetType().Name);Environment.ExitCode=1;
}
// end
