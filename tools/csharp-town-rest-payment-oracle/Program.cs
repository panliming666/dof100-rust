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
if(options.Server!="127.0.0.1"||options.Port!=33360||options.UserID!="cn100_audit"||string.IsNullOrEmpty(options.Password)||!Regex.IsMatch(options.Database,"^dnf100_town_rest_payment_source_[0-9]+$"))throw new InvalidDataException("Dedicated loopback fixture required");
string output=Path.GetFullPath(args[0]),dir=Path.GetDirectoryName(output)!;
Directory.CreateDirectory(dir);

var cfg=new AppConfig();CharStore.InitializeMySql(cfg);
var log=new FileLog(Path.Combine(dir,"town-rest-payment-source-log"));
string root=Path.Combine(dir,"town-rest-payment-source-world"),stateDir=Path.Combine(root,"state");Directory.CreateDirectory(stateDir);
var defaults=new ActivityControl(stateDir).Read();
var settings=defaults with {Revision=7,MasterEnabled=false,Events=defaults.Events.Select(e=>e with {Enabled=false}).ToArray()};
File.WriteAllText(Path.Combine(stateDir,"activities.json"),JsonSerializer.Serialize(settings));
var store=new CharStore(cfg,log,root);
const BindingFlags Hidden=BindingFlags.NonPublic|BindingFlags.Instance;
var commit=typeof(CharStore).GetMethod("CommitCharacterState",Hidden,null,[typeof(CharRow),typeof(string),typeof(int)],null)!;
int day=(int)typeof(GameServer).GetMethod("FestivalDay",BindingFlags.Static|BindingFlags.NonPublic)!.Invoke(null,[DateTimeOffset.UtcNow])!;int week=(day-3)/7;



var roles=new Dictionary<string,CharRow>();
foreach(string owner in new[]{"actor","poor","zero","faulta","faultb","faultc","reset"}){
    if(!store.CreateAccount(owner,"tcp-test-only"))throw new InvalidDataException("Source account");
    int level=owner=="zero"?6:20;
    var row=store.CreateCharacter(owner,$"恢复{roles.Count:D2}",0,0,0)??throw new InvalidDataException("Source role");
    var state=JsonNode.Parse(row.StateJson)!.AsObject();state["tutorial_finished"]=true;state["accepted_quests"]=new JsonArray();state["completed_quests"]=new JsonArray();state["gold"]=owner=="poor"?2776:100000;state["inventory"]=new JsonArray();state["level"]=level;state["exp"]=CharStore.TotalExpForLevel(level);state["created"]=DateTimeOffset.UtcNow.AddDays(-40).ToUnixTimeSeconds();state["town_rest_seconds"]=600;
    roles[owner]=(CharRow?)commit.Invoke(store,[store.FindCharacter(row.Id),state.ToJsonString(),level])??throw new InvalidDataException("Source rest save");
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
var game=new GameServer(cfg,store,log,pending);var gameLoop=game.RunAsync(listener,stop.Token);
var sessions=new List<object>();var cases=new List<object>();var boundaries=new List<object>();object? reset=null;
static ushort Opcode(byte[] f)=>BinaryPrimitives.ReadUInt16LittleEndian(f.AsSpan(1));
void Sql(string statement){using var conn=new MySqlConnection(connection);conn.Open();using var cmd=new MySqlCommand(statement,conn);cmd.ExecuteNonQuery();}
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
async Task Select(NativeClient c,string owner){var f=await c.Exchange(4,[0,0]);if(!f.Any(x=>x[0]==1&&Opcode(x)==4&&x[16]==1)||!online.ContainsKey(roles[owner].Id)||!f.Any(x=>x[0]==0&&Opcode(x)==4&&x[16]==50))throw new InvalidDataException("Actual initial C4/N4 "+owner);}
void Trigger(int id,bool delay){
    string F(string side)=>$"JSON_EXTRACT(JSON_UNQUOTE(JSON_EXTRACT({side}.snapshot_json,'$.StateJson')),'$.town_rest_seconds')";
    Sql($"CREATE TRIGGER payment_fault BEFORE UPDATE ON cn100_characters FOR EACH ROW BEGIN IF NEW.character_id={id} AND NOT ({F("NEW")}<=>{F("OLD")}) THEN "+(delay?"DO SLEEP(2);":"SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='actual rest payment save failure';")+" END IF; END");
}
async Task WaitBlocked(){using var conn=new MySqlConnection(connection);conn.Open();for(int i=0;i<150;i++){using var cmd=new MySqlCommand("SELECT COUNT(*) FROM information_schema.PROCESSLIST WHERE STATE='User sleep' AND DB=DATABASE()",conn);if(Convert.ToInt64(cmd.ExecuteScalar())>0)return;await Task.Delay(10);}throw new InvalidDataException("Actual payment SQL delay missing");}
async Task WaitOffline(int id){for(int i=0;i<400;i++){if(!online.ContainsKey(id))return;await Task.Delay(10);}throw new InvalidDataException("Source actor still online");}
async Task Case(NativeClient c,string owner,string name,byte[] b,byte ack,bool fault=false){
    var before=Capture();if(fault)Trigger(roles[owner].Id,false);
    var frames=await c.Exchange(9,b);
    if(fault)Sql("DROP TRIGGER payment_fault");var after=Capture();
    var a=frames.Single(f=>f[0]==1&&Opcode(f)==9);
    if((ack==1&&a[16]!=1)||(ack!=1&&(a[16]!=0||a[17]!=ack)))throw new InvalidDataException("Source C9 result "+name);
    cases.Add(new{Account=owner,Role=roles[owner].Id,Name=name,Body=b,Ack=ack,Fault=fault,Before=before,After=after,Frames=frames});
}
try{
    using(var c=await Open("actor","actor")){
        await Case(c,"actor","unselected",[0,0],18);
        await Select(c,"actor");
        await Case(c,"actor","short",[0],18);
        await Case(c,"actor","long",[0,0,0],18);
        await Case(c,"actor","invalid",[2,0],18);
        await Case(c,"actor","inactive-free",[1,0],126);
        await Case(c,"actor","sql-reject",[0,0],18,true);
        await Case(c,"actor","sql-retry",[0,0],1);
        await Case(c,"actor","repeat",[0,0],19);
        await c.Exchange(7,[]);
        await SelectRested(c,"actor");
        await Case(c,"actor","reselect",[1,0],19);
        await c.Exchange(7,[]);
    }
    using(var c=await Open("poor","poor")){await Select(c,"poor");await Case(c,"poor","poor",[0,0],22);await c.Exchange(7,[]);}
    using(var c=await Open("zero","zero")){await Select(c,"zero");await Case(c,"zero","zero",[0,0],1);await c.Exchange(7,[]);}
    using(var c=await Open("reset","reset")){
        await Select(c,"reset");int id=roles["reset"].Id;var before=Capture();Trigger(id,true);
        using(var token=new CancellationTokenSource(TimeSpan.FromSeconds(20))){await c.Send(9,[0,0],token.Token);await WaitBlocked();c.Client.Client.LingerState=new LingerOption(true,0);c.Dispose();await WaitOffline(id);}
        Sql("DROP TRIGGER payment_fault");var after=Capture();
        var logs=File.ReadAllText(Path.Combine(dir,"town-rest-payment-source-log","log","server.log"));if(!logs.Contains("native-send-disconnected opcode=9 account=reset"))throw new InvalidDataException("Original C9 RST missing");
        using var back=await Open("reset","reconnect");await SelectRested(back,"reset");var f=await back.Exchange(9,[0,0]);if(f[0][16]!=0||f[0][17]!=19)throw new InvalidDataException("Source repeated recovery after reconnect");
        reset=new{Account="reset",Role=id,Before=before,After=after,Reconnect=Capture(),Frames=f,Blocked=true};await back.Exchange(7,[]);
    }
    var dispatch=typeof(GameServer).GetMethod("DispatchAsync",Hidden)!;var unregister=typeof(GameServer).GetMethod("UnregisterOnline",Hidden)!;
    for(int fail=0;fail<3;fail++){
        string owner="fault"+(char)('a'+fail);using var q=await Open(owner,owner);await Select(q,owner);var sess=online[roles[owner].Id];
        var prior=Capture();using var stream=new FaultStream(fail);bool thrown=false;
        try{await(Task)dispatch.Invoke(game,[stream,sess,"town-payment-fault",(ushort)9,new byte[2]])!;}catch(IOException){thrown=true;}
        var post=Capture();
        if(!thrown||!sess.TransportFailed||stream.FailedFrame==null||stream.Successful.Count!=fail)throw new InvalidDataException("Source payment boundary "+fail);
        boundaries.Add(new{Account=owner,Role=roles[owner].Id,Index=fail,Before=prior,After=post,Frames=stream.Successful.ToArray(),FailedFrame=stream.FailedFrame});unregister.Invoke(game,[sess]);
    }
}
finally{auth.Stop();stop.Cancel();listener.Stop();await authLoop;await gameLoop;}
async Task SelectRested(NativeClient c,string owner){var f=await c.Exchange(4,[0,0]);if(!f.Any(x=>x[0]==1&&Opcode(x)==4&&x[16]==1)||!online.ContainsKey(roles[owner].Id)||f.Any(x=>x[0]==0&&Opcode(x)==4))throw new InvalidDataException("Actual rested C4 "+owner);}
if(cases.Count!=11||boundaries.Count!=3||reset==null)throw new InvalidDataException("Incomplete source payment cases "+cases.Count);
File.WriteAllBytes(output,JsonSerializer.SerializeToUtf8Bytes(new{SourceCommit=Pin,RustCommit=rust,Initial=initial,Settings=settings,Now=DateTimeOffset.UtcNow.ToUnixTimeSeconds(),Day=day,Sessions=sessions,Cases=cases,Boundaries=boundaries,Reset=reset,Complete=true}));
Console.WriteLine("CSHARP_TOWN_REST_PAYMENT_PASS cases=11 boundaries=3 reset=1");
sealed class FaultStream(int fail):MemoryStream
{
    int at;public byte[]? FailedFrame{get;private set;} public List<byte[]> Successful{get;}=new();
    public override ValueTask WriteAsync(ReadOnlyMemory<byte> buffer,CancellationToken token=default)
    {
        var frame=buffer.ToArray();var op=BinaryPrimitives.ReadUInt16LittleEndian(frame.AsSpan(1));
        if(op is 9 or 4 or 488){if(at++==fail){FailedFrame=frame;throw new IOException("Exact original C9 send failure");}Successful.Add(frame);}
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
    public async Task Send(ushort opcode,byte[] body,CancellationToken token)
    {
        byte[] frame=new byte[13+body.Length];frame[0]=1;BinaryPrimitives.WriteUInt16LittleEndian(frame.AsSpan(1),opcode);
        BinaryPrimitives.WriteInt32LittleEndian(frame.AsSpan(3),frame.Length);BinaryPrimitives.WriteUInt16LittleEndian(frame.AsSpan(11),sequence++);
        body.CopyTo(frame,13);BinaryPrimitives.WriteUInt32LittleEndian(frame.AsSpan(7),Wire.Checksum(frame.AsSpan(11)));
        await Client.GetStream().WriteAsync(frame,token);
    }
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
