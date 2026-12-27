using System.Buffers.Binary;
using System.Net;
using System.Net.Sockets;
using System.Text;
using System.Text.Json;
using System.Text.Json.Nodes;
using System.Text.RegularExpressions;
using System.Reflection;
using FreshRoot;
using MySqlConnector;
const string Pin="68d38fbd5e2a26e6cbef6a500325a27299ddac1f";
string rust=Environment.GetEnvironmentVariable("RUST_COMMIT")??"";
if(args.Length!=1||Environment.GetEnvironmentVariable("SOURCE_COMMIT")!=Pin||!Regex.IsMatch(rust,"^[0-9a-f]{40}$"))throw new InvalidDataException("Source and native commit pins required");
string connection=Environment.GetEnvironmentVariable("CN100_MYSQL_CONNECTION")??throw new InvalidDataException("Dedicated database required");
var options=new MySqlConnectionStringBuilder(connection);
if(options.Server!="127.0.0.1"||options.Port!=33360||options.UserID!="cn100_audit"||string.IsNullOrEmpty(options.Password)||!Regex.IsMatch(options.Database,"^dnf100_town_rest_fault_source_[0-9]+$"))throw new InvalidDataException("Dedicated loopback fixture required");
string output=Path.GetFullPath(args[0]),dir=Path.GetDirectoryName(output)!;
Directory.CreateDirectory(dir);
var cfg=new AppConfig();CharStore.InitializeMySql(cfg);
var log=new FileLog(Path.Combine(dir,"rest-fault-source-log"));
var store=new CharStore(cfg,log,Path.Combine(dir,"rest-fault-source-world"));
if(store.Counts()!=(0,0)||!store.CreateAccount("tcp_account","tcp-test-only"))throw new InvalidDataException("Source account required");
const BindingFlags Hidden=BindingFlags.NonPublic|BindingFlags.Instance;
var commit=typeof(CharStore).GetMethod("CommitCharacterState",Hidden,null,[typeof(CharRow),typeof(string),typeof(int)],null)!;

var roles=new List<CharRow>();
for(int slot=0;slot<6;slot++)
{
    var row=store.CreateCharacter("tcp_account",$"休息{slot:D2}",0,slot,0)??throw new InvalidDataException("Source original role creation");
    var state=JsonNode.Parse(row.StateJson)!.AsObject();state["tutorial_finished"]=true;state["accepted_quests"]=new JsonArray();state["completed_quests"]=new JsonArray();state["gold"]=0;state["inventory"]=new JsonArray();state["level"]=1;state["exp"]=CharStore.TotalExpForLevel(1);state["town_rest_seconds"]=600;
    roles.Add((CharRow?)commit.Invoke(store,[store.FindCharacter(row.Id),state.ToJsonString(),1])??throw new InvalidDataException("Source rest role seed"));
}
Physical Capture()
{
    using var sql=new MySqlConnection(connection);sql.Open();
    string[] Rows(string query){using var cmd=new MySqlCommand(query,sql);using var reader=cmd.ExecuteReader();var values=new List<string>();while(reader.Read())values.Add(reader.GetString(0));return values.ToArray();}
    var accounts=Rows("SELECT snapshot_json FROM cn100_accounts ORDER BY ordinal_value,account_id");
    var characters=Rows("SELECT snapshot_json FROM cn100_characters ORDER BY ordinal_value,character_id");
    var documents=new List<PhysicalDocument>();
    using(var cmd=new MySqlCommand("SELECT document_key,revision,payload FROM cn100_documents ORDER BY document_key",sql))
    using(var reader=cmd.ExecuteReader())while(reader.Read())documents.Add(new(reader.GetString(0),reader.GetInt64(1),reader.GetString(2)));
    using var world=new MySqlCommand("SELECT revision,globals_json FROM cn100_world WHERE singleton=1",sql);using var w=world.ExecuteReader();
    if(!w.Read())throw new InvalidDataException("Source world fixture unavailable");
    return new(w.GetInt64(0),w.GetString(1),accounts,characters,documents.ToArray());
}
var initial=Capture();
var pending=new AuthPending();var auth=new AuthHttpHost(store,log,pending);
using var stop=new CancellationTokenSource();var authLoop=auth.RunAsync(stop.Token);
var listener=new TcpListener(IPAddress.Loopback,0);listener.Start();
var game=new GameServer(cfg,store,log,pending);var config=game.Activities.Read();game.Activities.Update(config.Revision,false,config.Events.Select(e=>e with {Enabled=false}).ToArray());var gameLoop=game.RunAsync(listener,stop.Token);
var sessions=new List<object>();var boundaries=new List<object>();object? natural=null;object? reset=null;
static ushort Opcode(byte[] f)=>BinaryPrimitives.ReadUInt16LittleEndian(f.AsSpan(1));
JsonNode State(Physical p,int id)=>JsonNode.Parse(JsonSerializer.Deserialize<CharRow>(p.Characters.Single(raw=>JsonSerializer.Deserialize<CharRow>(raw)!.Id==id))!.StateJson)!;
int Rest(Physical p,int id)=>State(p,id)["town_rest_seconds"]?.GetValue<int>()??0;
void Sql(string statement){using var conn=new MySqlConnection(connection);conn.Open();using var cmd=new MySqlCommand(statement,conn);cmd.ExecuteNonQuery();}
async Task WaitOffline(int id){for(int i=0;i<300&&game.IsOnline(id);i++)await Task.Delay(20);if(game.IsOnline(id))throw new InvalidDataException("Source rest session still online");await Task.Delay(100);}
async Task WaitBlocked(){using var conn=new MySqlConnection(connection);conn.Open();for(int i=0;i<150;i++){using var cmd=new MySqlCommand("SELECT COUNT(*) FROM information_schema.PROCESSLIST WHERE STATE='User sleep' AND DB=DATABASE()",conn);if(Convert.ToInt64(cmd.ExecuteScalar())>0)return;await Task.Delay(10);}throw new InvalidDataException("Actual source Rest save delay not observed");}
async Task<NativeClient> Open(string account,string label)
{
    byte[] loginBody=JsonSerializer.SerializeToUtf8Bytes(new{account,password="tcp-test-only",mac="aabbccddee10"});
    byte[] loginReply;
    using(var http=new TcpClient())
    {
        await http.ConnectAsync(IPAddress.Loopback,AuthHttpHost.Port);
        using var stream=http.GetStream();using var timeout=new CancellationTokenSource(TimeSpan.FromSeconds(20));
        byte[] head=Encoding.ASCII.GetBytes($"POST /auth/login HTTP/1.1\r\nHost: localhost\r\nContent-Length: {loginBody.Length}\r\nConnection: close\r\n\r\n");
        await stream.WriteAsync(head,timeout.Token);await stream.WriteAsync(loginBody,timeout.Token);
        using var memory=new MemoryStream();await stream.CopyToAsync(memory,timeout.Token);loginReply=memory.ToArray();
        if(!Encoding.UTF8.GetString(loginReply).StartsWith("HTTP/1.1 200 "))throw new InvalidDataException("Original HTTP login rejected");
    }
    var c=new NativeClient();await c.Client.ConnectAsync((IPEndPoint)listener.LocalEndpoint);
    using var welcomeTimeout=new CancellationTokenSource(TimeSpan.FromSeconds(20));
    var welcome=await c.Read(welcomeTimeout.Token);
    if(welcome[0]!=1||Opcode(welcome)!=1)throw new InvalidDataException("Source welcome missing");
    await c.Send(585,new byte[8].Concat(Encoding.ASCII.GetBytes("aabbccddee10")).ToArray(),welcomeTimeout.Token);
    var mid=new List<byte>();Wire.PutU32(mid,(uint)account.Length);mid.AddRange(Encoding.ASCII.GetBytes(account));mid.Add(0);Wire.PutU32(mid,0);mid.Add(0);Wire.PutU32(mid,0);Wire.PutU32(mid,512);mid.AddRange(new byte[512+12+2]);
    var login=await c.Exchange(1,mid.ToArray());if(!login.Any(f=>f[0]==1&&Opcode(f)==1&&f[16]==1))throw new InvalidDataException("Source TCP login rejected");
    var roster=await c.Exchange(8,[]);if(!roster.Any(f=>Opcode(f)==2))throw new InvalidDataException("Source roster missing");
    sessions.Add(new{Account=account,Label=label,LoginBody=loginBody,LoginReply=loginReply,RosterFrames=roster.Where(f=>Opcode(f)==108).ToArray()});
    return c;
}



var online=(System.Collections.Concurrent.ConcurrentDictionary<int,GameSession>)typeof(GameServer).GetField("_online",Hidden)!.GetValue(game)!;
var table=typeof(GameServer).GetField("_townRests",Hidden)!.GetValue(game)!;var tryGet=table.GetType().GetMethod("TryGetValue")!;
object? Timer(GameSession sess){object?[] args=[sess,null];return (bool)tryGet.Invoke(table,args)!?args[1]:null;}
object? Cache(GameSession sess){var timer=Timer(sess);if(timer==null)return null;object F(string n)=>timer.GetType().GetField(n,Hidden|BindingFlags.Public)!.GetValue(timer)!;return new{Character=F("Character"),LeftMs=F("LeftMs"),Tick=F("Tick"),Running=F("Running"),Display=F("Display")};}
void Age(GameSession sess,long elapsed){var timer=Timer(sess)??throw new InvalidDataException("Original rest timer missing");timer.GetType().GetField("Tick",Hidden|BindingFlags.Public)!.SetValue(timer,Environment.TickCount64-elapsed);}
try
{
    var dispatch=typeof(GameServer).GetMethod("DispatchAsync",Hidden)!;
    var unregister=typeof(GameServer).GetMethod("UnregisterOnline",Hidden)!;
    for(int slot=0;slot<4;slot++)
    {
        using var stream=new FaultStream();
        var sess=new GameSession{Authed=true,Account="tcp_account",Roster=store.ListCharacters("tcp_account"),Phase="Roster",Stream=stream,GamePort=10019,Perks=SoloPerks.Legacy,IsLoopback=true};
        var before=Capture();stream.Reset(slot,2);bool thrown=false;
        try{await(Task)dispatch.Invoke(game,[stream,sess,"rest-mode-fault",(ushort)4,BitConverter.GetBytes((ushort)slot)])!;}catch(IOException){thrown=true;}
        var after=Capture();var cache=Cache(sess);
        if(!thrown||!sess.TransportFailed||stream.Successful.Count!=slot||stream.FailedFrame==null||Rest(after,roles[slot].Id)!=600||((slot==3)!=(cache!=null)))throw new InvalidDataException("Source C4 profile boundary "+slot);
        if(slot==3){var timer=JsonSerializer.SerializeToNode(cache)!;if(timer["Running"]!.GetValue<bool>()!=true||timer["LeftMs"]!.GetValue<long>()!=600000||timer["Display"]!.GetValue<int>()!=-1)throw new InvalidDataException("Source Town full timer not created before send");}
        boundaries.Add(new{Index=slot,Role=roles[slot].Id,Before=before,After=after,Frames=stream.Successful.ToArray(),FailedFrame=stream.FailedFrame,Cache=cache,Phase=sess.Phase});
        unregister.Invoke(game,[sess]);
        if(Cache(sess)!=null)throw new InvalidDataException("Source disconnected timer retained");
    }
    // Natural zero: actual Source store succeeds before failed N4. The
    // durable row is cleared, while the timer/Display are still pre-send.
    using(var stream=new FaultStream())
    {
        var sess=new GameSession{Authed=true,Account="tcp_account",Roster=store.ListCharacters("tcp_account"),Phase="Roster",Stream=stream,GamePort=10019,Perks=SoloPerks.Legacy,IsLoopback=true};
        await(Task)dispatch.Invoke(game,[stream,sess,"rest-zero-setup",(ushort)4,new byte[]{5,0}])!;
        Age(sess,600100);var before=Capture();var prior=Cache(sess);stream.Reset(0,4);
        bool thrown=false;try{await(Task)dispatch.Invoke(game,[stream,sess,"rest-zero-fault",(ushort)469,Array.Empty<byte>()])!;}catch(IOException){thrown=true;}
        var after=Capture();var later=Cache(sess);if(!thrown||stream.FailedFrame==null||Rest(after,roles[5].Id)!=0||!JsonNode.DeepEquals(JsonSerializer.SerializeToNode(prior),JsonSerializer.SerializeToNode(later)))throw new InvalidDataException("Source clear/N4 failed volatile prefix");
        natural=new{Role=roles[5].Id,Before=before,After=after,BeforeCache=prior,AfterCache=later,FailedFrame=stream.FailedFrame};
        unregister.Invoke(game,[sess]);
    }
    // Actual kernel socket failure while the zero save is blocked.
    using var c=await Open("tcp_account","reset");var selected=await c.Exchange(4,[4,0]);
    if(!selected.Any(f=>f[0]==0&&Opcode(f)==4&&f[16]==50))throw new InvalidDataException("Source rest initial N4");
    // A C637 ACK precedes its own common post-dispatch. A second,
    // independently authenticated but unselected socket passing the original
    // serialized command gate proves the first socket's previous post has
    // completed before the test advances its rest timer.
    using var barrier=await Open("tcp_account","post-c637-barrier");
    var barrierFrames=await barrier.Exchange(469,[]);
    if(barrierFrames.Length!=1||barrierFrames[0][0]!=0||Opcode(barrierFrames[0])!=402)throw new InvalidDataException("Source independent command barrier");
    int id=roles[4].Id;var oldDb=Capture();
    if(Rest(oldDb,id)!=600)throw new InvalidDataException("Source rest cleared before trigger");
    string old="CAST(JSON_EXTRACT(JSON_UNQUOTE(JSON_EXTRACT(OLD.snapshot_json,'$.StateJson')),'$.town_rest_seconds') AS CHAR)";
    string next="CAST(JSON_EXTRACT(JSON_UNQUOTE(JSON_EXTRACT(NEW.snapshot_json,'$.StateJson')),'$.town_rest_seconds') AS CHAR)";
    Sql($"CREATE TRIGGER rest_fault_delay BEFORE UPDATE ON cn100_characters FOR EACH ROW BEGIN IF NEW.character_id={id} AND NOT ({next}<=>{old}) THEN DO SLEEP(2); END IF; END");
    Age(online[id],600100);
    byte[] notice;using(var token=new CancellationTokenSource(TimeSpan.FromSeconds(20)))
    {
        await c.Send(469,[],token.Token);notice=await c.Read(token.Token);if(Opcode(notice)!=402)throw new InvalidDataException("Source pre-save heartbeat");
        await WaitBlocked();c.Client.Client.LingerState=new LingerOption(true,0);c.Dispose();await WaitOffline(id);
    }
    Sql("DROP TRIGGER rest_fault_delay");var newDb=Capture();
    if(Rest(oldDb,id)!=600||Rest(newDb,id)!=0)throw new InvalidDataException("Source RST lost zero commit");
    var logs=File.ReadAllText(Path.Combine(dir,"rest-fault-source-log","log","server.log"));if(!logs.Contains("native-send-disconnected opcode=4 account=tcp_account"))throw new InvalidDataException("Source N4 real socket failure absent");
    using var back=await Open("tcp_account","reconnect");
    var frames=await back.Exchange(4,[4,0]);var probe=await back.Exchange(469,[]);var again=Capture();
    if(Rest(again,id)!=0||frames.Concat(probe).Any(f=>f[0]==0&&Opcode(f)==4))throw new InvalidDataException("Source reconnect replayed cleared rest");
    reset=new{Role=id,Before=oldDb,After=newDb,Reconnect=again,Notice=notice,BarrierFrames=barrierFrames,Frames=frames.Where(f=>f[0]==0&&Opcode(f)==4).ToArray(),Blocked=true};await back.Exchange(7,[]);
}
finally{auth.Stop();stop.Cancel();listener.Stop();await authLoop;await gameLoop;}
if(boundaries.Count!=4||natural==null||reset==null||sessions.Count!=3)throw new InvalidDataException("Incomplete original rest failure fixture");
File.WriteAllBytes(output,JsonSerializer.SerializeToUtf8Bytes(new{SourceCommit=Pin,RustCommit=rust,Initial=initial,Sessions=sessions,Boundaries=boundaries,Natural=natural,Reset=reset,Complete=true}));
Console.WriteLine($"CSHARP_TOWN_REST_FAULT_SOURCE_PASS boundaries={boundaries.Count} natural=1 reset=1 SQL=actual TCP=actual source={Pin} rust={rust}");
sealed class FaultStream:MemoryStream
{
    int fail=-1,at;ushort op;
    public byte[]? FailedFrame{get;private set;}
    public List<byte[]> Successful{get;}=new();
    public void Reset(int index,ushort opcode){fail=index;op=opcode;at=0;Successful.Clear();SetLength(0);Position=0;}
    public override ValueTask WriteAsync(ReadOnlyMemory<byte> buffer,CancellationToken token=default)
    {
        var frame=buffer.ToArray();
        if(fail>=0&&frame[0]==0&&BinaryPrimitives.ReadUInt16LittleEndian(frame.AsSpan(1))==op)
        {
            if(at++==fail){FailedFrame=frame;throw new IOException("exact Source rest mode publication boundary");}
            Successful.Add(frame);
        }
        return base.WriteAsync(buffer,token);
    }
}
record PhysicalDocument(string Key,long Revision,string Raw);
record Physical(long Revision,string Globals,string[] Accounts,string[] Characters,PhysicalDocument[] Documents);
sealed class NativeClient:IDisposable
{
    public TcpClient Client{get;}=new();
    ushort sequence;
    public async Task<byte[]> Read(CancellationToken token)=>await Wire.ReadServerFrameAsync(Client.GetStream(),token);
    byte[] Packet(ushort opcode,byte[] body)
    {
        byte[] frame=new byte[13+body.Length];frame[0]=1;BinaryPrimitives.WriteUInt16LittleEndian(frame.AsSpan(1),opcode);
        BinaryPrimitives.WriteInt32LittleEndian(frame.AsSpan(3),frame.Length);BinaryPrimitives.WriteUInt16LittleEndian(frame.AsSpan(11),sequence++);
        body.CopyTo(frame,13);BinaryPrimitives.WriteUInt32LittleEndian(frame.AsSpan(7),Wire.Checksum(frame.AsSpan(11)));
        return frame;
    }
    public async Task Send(ushort opcode,byte[] body,CancellationToken token)=>await Client.GetStream().WriteAsync(Packet(opcode,body),token);
    public async Task SendPair(ushort a,byte[] x,ushort b,byte[] y,CancellationToken token)=>await Client.GetStream().WriteAsync(Packet(a,x).Concat(Packet(b,y)).ToArray(),token);
    public async Task<byte[][]> Exchange(ushort opcode,byte[] body)
    {
        using var timeout=new CancellationTokenSource(TimeSpan.FromSeconds(30));await Send(opcode,body,timeout.Token);await Send(637,[],timeout.Token);
        var frames=new List<byte[]>();for(int i=0;i<512;i++){var f=await Read(timeout.Token);if(f[0]==1&&BinaryPrimitives.ReadUInt16LittleEndian(f.AsSpan(1))==637)return frames.ToArray();frames.Add(f);}throw new InvalidDataException("Source C637 barrier missing");
    }
    public async Task<byte[][]> Probe()
    {
        using var timeout=new CancellationTokenSource(TimeSpan.FromSeconds(30));await Send(637,[],timeout.Token);
        var frames=new List<byte[]>();for(int i=0;i<512;i++){var f=await Read(timeout.Token);if(f[0]==1&&BinaryPrimitives.ReadUInt16LittleEndian(f.AsSpan(1))==637)return frames.ToArray();frames.Add(f);}throw new InvalidDataException("Source probe barrier missing");
    }
    public void Dispose(){Client.Dispose();}
}
