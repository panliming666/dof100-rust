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
if(options.Server!="127.0.0.1"||options.Port!=33360||options.UserID!="cn100_audit"||string.IsNullOrEmpty(options.Password)||!Regex.IsMatch(options.Database,"^dnf100_town_area_precheck_source_[0-9]+$"))throw new InvalidDataException("Dedicated loopback fixture required");
string output=Path.GetFullPath(args[0]),dir=Path.GetDirectoryName(output)!;
Directory.CreateDirectory(dir);

var cfg=new AppConfig();CharStore.InitializeMySql(cfg);
var log=new FileLog(Path.Combine(dir,"town-area-precheck-source-log"));
string root=Path.Combine(dir,"town-area-precheck-source-world"),stateDir=Path.Combine(root,"state");Directory.CreateDirectory(stateDir);
var defaults=new ActivityControl(stateDir).Read();
var settings=defaults with {Revision=7,MasterEnabled=false,Events=defaults.Events.Select(e=>e with {Enabled=false}).ToArray()};
File.WriteAllText(Path.Combine(stateDir,"activities.json"),JsonSerializer.Serialize(settings));
var store=new CharStore(cfg,log,root);
const BindingFlags Hidden=BindingFlags.NonPublic|BindingFlags.Instance;
var commit=typeof(CharStore).GetMethod("CommitCharacterState",Hidden,null,[typeof(CharRow),typeof(string),typeof(int)],null)!;
int day=(int)typeof(GameServer).GetMethod("FestivalDay",BindingFlags.Static|BindingFlags.NonPublic)!.Invoke(null,[DateTimeOffset.UtcNow])!;int week=(day-3)/7;


var roles=new Dictionary<string,CharRow>();
foreach(var entry in new[]{("low",16),("seventeen",17),("ninetyfour",94),("ninetyfive",95),("homea",20),("homeb",20),("faulta",16),("faultb",16),("faultc",16),("faultd",16)})
{
    string owner=entry.Item1;int level=entry.Item2;
    if(!store.CreateAccount(owner,"tcp-test-only"))throw new InvalidDataException("Source account");
    var row=store.CreateCharacter(owner,$"区域{roles.Count:D2}",0,0,0)??throw new InvalidDataException("Source role");
    var state=JsonNode.Parse(row.StateJson)!.AsObject();state["tutorial_finished"]=true;state["accepted_quests"]=new JsonArray();state["completed_quests"]=new JsonArray();state["gold"]=12345;state["inventory"]=new JsonArray();state["level"]=level;state["exp"]=CharStore.TotalExpForLevel(level);state["created"]=DateTimeOffset.UtcNow.AddDays(-40).ToUnixTimeSeconds();
    if(owner.StartsWith("home")) {state["completed_quests"]=new JsonArray(3156);state["last_public_town"]=JsonSerializer.SerializeToNode(new TownResume(39,0,600,220,5));}
    roles[owner]=(CharRow?)commit.Invoke(store,[store.FindCharacter(row.Id),state.ToJsonString(),level])??throw new InvalidDataException("Source role save");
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
var sessions=new List<object>();var cases=new List<object>();var boundaries=new List<object>();var moves=new List<object>();object? duplicate=null;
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
object Runtime(GameSession s)=>new{s.Phase,s.Town,s.Area,s.X,s.Y,Dir=(int)s.Dir,s.InLoginRoom};
byte[] Req(uint town,byte area,byte type=3){var b=new byte[17];BitConverter.GetBytes(town).CopyTo(b,0);b[4]=area;b[16]=type;return b;}
byte[] Area(byte area,ushort x=622,ushort y=196){var b=new byte[20];BitConverter.GetBytes(38u).CopyTo(b,0);b[4]=area;BitConverter.GetBytes(x).CopyTo(b,5);BitConverter.GetBytes(y).CopyTo(b,7);b[9]=5;return b;}
async Task Select(NativeClient c,string owner){var frames=await c.Exchange(4,[0,0]);if(!frames.Any(x=>x[0]==1&&Opcode(x)==4&&x[16]==1)||!online.ContainsKey(roles[owner].Id))throw new InvalidDataException("Actual source C4 "+owner);}
bool Equal(Physical a,Physical b)=>JsonSerializer.Serialize(a)==JsonSerializer.Serialize(b);
async Task Case(NativeClient c,string owner,string name,byte[] b,bool success,bool selected=true)
{
    var before=Capture();var prior=selected?Runtime(online[roles[owner].Id]):null;
    var frames=await c.Exchange(745,b);var after=Capture();var runtime=selected?Runtime(online[roles[owner].Id]):null;
    if(!Equal(before,after))throw new InvalidDataException("Precheck changed SQL "+name);
    var ack=frames.Single(f=>f[0]==1&&Opcode(f)==745);if((ack[16]==1)!=success)throw new InvalidDataException("Source precheck result "+name);
    var positions=selected?await c.Exchange(132,[]):Array.Empty<byte[]>();
    if(!Equal(after,Capture()))throw new InvalidDataException("Position probe changed original SQL "+name);
    cases.Add(new{Account=owner,Name=name,Body=b,Success=success,Selected=selected,Before=before,After=after,BeforeRuntime=prior,AfterRuntime=runtime,Frames=frames,PositionFrames=positions});
}
try{
    using(var c=await Open("low","low")){
        await Case(c,"low","unselected",Req(38,0),false,false);
        await Case(c,"low","unselected-empty",[],false,false);
        await Select(c,"low");
        using(var dup=await Open("low","duplicate")){
            var before=Capture();var req=Req(38,0);
            using var token=new CancellationTokenSource(TimeSpan.FromSeconds(20));
            await dup.Send(4,[0,0],token.Token);await dup.Send(745,req,token.Token);
            var f=new List<byte[]>();try{while(true)f.Add(await dup.Read(token.Token));}catch(EndOfStreamException){}catch(IOException){}
            var after=Capture();if(f.Count!=0||!Equal(before,after))throw new InvalidDataException("Original duplicate C4 processed queued precheck");
            duplicate=new{Account="low",Body=req,Before=before,After=after,Frames=f.ToArray()};
        }
        await Case(c,"low","gate-level16",Req(117,0),true);
        foreach(byte area in new byte[]{1,2,4})await Case(c,"low","wuling-low-"+area,Req(117,area),false);
        await Case(c,"low","relic-low",Req(121,0),false);
        await Case(c,"low","secret-low",Req(122,0),false);
        await Case(c,"low","dungeon-low",Req(117,3),false);
        await Case(c,"low","invalid-wuling",Req(117,5),false);
        await Case(c,"low","invalid-relic",Req(121,1),false);
        await Case(c,"low","invalid-secret",Req(122,255),false);
        await Case(c,"low","other-zero",Req(0,255),true);
        await Case(c,"low","other-max",Req(uint.MaxValue,255),true);
        await Case(c,"low","wrong-type",Req(38,0,2),false);
        await Case(c,"low","short",Req(38,0)[..16],false);
        await Case(c,"low","long",Req(38,0).Concat(new byte[]{0}).ToArray(),false);
        await Case(c,"low","empty",[],false);
        await Case(c,"low","other-login-area",Req(38,1),true);
        await Case(c,"low","explicit-destination",Req(38,0),true);
        await Case(c,"low","explicit-repeat",Req(38,0),true);
        await c.Exchange(36,Area(2,300,250));
        var entry=await c.Exchange(16,[3,0,0,0,0]);if(!entry.Any(f=>f[0]==1&&Opcode(f)==16&&f[16]==1))throw new InvalidDataException("Actual dungeon selection");
        await Case(c,"low","dungeon-select",Req(117,0),false);
        await c.Exchange(7,[]);
    }
    using(var c=await Open("seventeen","seventeen")){
        await Select(c,"seventeen");
        foreach(byte area in new byte[]{1,2,4})await Case(c,"seventeen","wuling-level17-"+area,Req(117,area),true);
        await Case(c,"seventeen","relic-level17",Req(121,0),true);
        await Case(c,"seventeen","secret-level17",Req(122,0),true);
        await Case(c,"seventeen","dungeon-level17",Req(117,3),false);
        await c.Exchange(7,[]);
    }
    foreach(string owner in new[]{"ninetyfour","ninetyfive"}){
        using var c=await Open(owner,owner);await Select(c,owner);await Case(c,owner,"dungeon-"+owner,Req(117,3),owner=="ninetyfive");await c.Exchange(7,[]);
    }
    foreach(string owner in new[]{"homea","homeb"}){
        using var c=await Open(owner,owner);await Select(c,owner);
        if(owner=="homeb")await Case(c,owner,"home-explicit",Req(38,0),true);
        else await Case(c,owner,"home-malformed",Req(38,0,2),false);
        var before=Capture();var prior=Runtime(online[roles[owner].Id]);var body=Area(0);
        var frames=await c.Exchange(36,body);var after=Capture();var runtime=Runtime(online[roles[owner].Id]);
        uint wanted=owner=="homea"?39u:38u;
        if(online[roles[owner].Id].Town!=wanted||online[roles[owner].Id].Area!=0||!frames.Any(f=>Opcode(f)==23)||!frames.Any(f=>Opcode(f)==24))throw new InvalidDataException("Source C745 explicit destination follow-up "+owner);
        moves.Add(new{Account=owner,Body=body,Before=before,After=after,BeforeRuntime=prior,AfterRuntime=runtime,Frames=frames});
        await c.Exchange(7,[]);
    }
    var dispatch=typeof(GameServer).GetMethod("DispatchAsync",Hidden)!;
    var unregister=typeof(GameServer).GetMethod("UnregisterOnline",Hidden)!;
    for(int i=0;i<4;i++){
        string owner="fault"+(char)('a'+i);using var c=await Open(owner,owner);await Select(c,owner);
        var sess=online[roles[owner].Id];var b=i==0?Req(38,0):Req(117,5);int fail=i==0?0:i-1;
        var prior=Runtime(sess);var before=Capture();using var stream=new FaultStream(fail);bool thrown=false;
        try{await(Task)dispatch.Invoke(game,[stream,sess,"town-area-precheck-send", (ushort)745,b])!;}catch(IOException){thrown=true;}
        var after=Capture();var runtime=Runtime(sess);
        if(!thrown||!sess.TransportFailed||stream.FailedFrame==null||stream.Successful.Count!=fail||!Equal(before,after))throw new InvalidDataException("Source C745 fault "+i);
        boundaries.Add(new{Account=owner,Role=roles[owner].Id,Index=fail,Success=i==0,Body=b,Before=before,After=after,BeforeRuntime=prior,AfterRuntime=runtime,Frames=stream.Successful.ToArray(),FailedFrame=stream.FailedFrame});
        unregister.Invoke(game,[sess]);
    }
}
finally{auth.Stop();stop.Cancel();listener.Stop();await authLoop;await gameLoop;}
if(cases.Count!=32||moves.Count!=2||boundaries.Count!=4||duplicate==null)throw new InvalidDataException("Incomplete source C745 cases "+cases.Count);
File.WriteAllBytes(output,JsonSerializer.SerializeToUtf8Bytes(new{SourceCommit=Pin,RustCommit=rust,Initial=initial,Settings=settings,Now=DateTimeOffset.UtcNow.ToUnixTimeSeconds(),Day=day,Sessions=sessions,Cases=cases,Moves=moves,Boundaries=boundaries,Duplicate=duplicate,Complete=true}));
Console.WriteLine("CSHARP_TOWN_AREA_PRECHECK_PASS cases=32 moves=2 boundaries=4 duplicate=1");
sealed class FaultStream(int fail):MemoryStream
{
    int at;public byte[]? FailedFrame{get;private set;} public List<byte[]> Successful{get;}=new();
    public override ValueTask WriteAsync(ReadOnlyMemory<byte> buffer,CancellationToken token=default)
    {
        var frame=buffer.ToArray();var op=BinaryPrimitives.ReadUInt16LittleEndian(frame.AsSpan(1));
        if(op is 745 or 488){if(at++==fail){FailedFrame=frame;throw new IOException("Exact C745 send failure");}Successful.Add(frame);}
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
