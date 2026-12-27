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
if(options.Server!="127.0.0.1"||options.Port!=33360||options.UserID!="cn100_audit"||string.IsNullOrEmpty(options.Password)||!Regex.IsMatch(options.Database,"^dnf100_town_rest_display_source_[0-9]+$"))throw new InvalidDataException("Dedicated loopback fixture required");
string output=Path.GetFullPath(args[0]),dir=Path.GetDirectoryName(output)!;
Directory.CreateDirectory(dir);
var cfg=new AppConfig();CharStore.InitializeMySql(cfg);
var log=new FileLog(Path.Combine(dir,"rest-display-source-log"));
var store=new CharStore(cfg,log,Path.Combine(dir,"rest-display-source-world"));
if(store.Counts()!=(0,0)||!store.CreateAccount("tcp_account","tcp-test-only")||!store.CreateAccount("foreign_account","tcp-test-only"))throw new InvalidDataException("Source account required");
const BindingFlags Hidden=BindingFlags.NonPublic|BindingFlags.Instance;
var commit=typeof(CharStore).GetMethod("CommitCharacterState",Hidden,null,[typeof(CharRow),typeof(string),typeof(int)],null)!;

var roles=new List<CharRow>();
for(int slot=0;slot<3;slot++)
{
    string account=slot==2?"foreign_account":"tcp_account";
    var row=store.CreateCharacter(account,$"重发{slot:D2}",slot==2?9:0,slot==2?0:slot,(byte)(slot==2?CharStore.NormalizeCareer(9,1):0))??throw new InvalidDataException("Source original role creation");
    var state=JsonNode.Parse(row.StateJson)!.AsObject();state["tutorial_finished"]=true;state["accepted_quests"]=new JsonArray();state["completed_quests"]=new JsonArray();state["gold"]=0;state["inventory"]=new JsonArray();
    state["level"]=1;state["exp"]=CharStore.TotalExpForLevel(1);state["town_rest_seconds"]=slot==0?600:slot==1?300:0;
    roles.Add((CharRow?)commit.Invoke(store,[store.FindCharacter(row.Id),state.ToJsonString(),1])??throw new InvalidDataException("Source ordinary fixture save"));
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
var sessions=new List<object>();var cases=new List<object>();var disconnects=new List<object>();byte[][]? peerReload=null;
static ushort Opcode(byte[] f)=>BinaryPrimitives.ReadUInt16LittleEndian(f.AsSpan(1));
JsonNode State(Physical p,int id)=>JsonNode.Parse(JsonSerializer.Deserialize<CharRow>(p.Characters.Single(raw=>JsonSerializer.Deserialize<CharRow>(raw)!.Id==id))!.StateJson)!;
int Rest(Physical p,int id)=>State(p,id)["town_rest_seconds"]?.GetValue<int>()??0;
void Sql(string statement){using var conn=new MySqlConnection(connection);conn.Open();using var cmd=new MySqlCommand(statement,conn);cmd.ExecuteNonQuery();}
async Task WaitOffline(int id){for(int i=0;i<300&&game.IsOnline(id);i++)await Task.Delay(20);if(game.IsOnline(id))throw new InvalidDataException("Source rest session still online");await Task.Delay(100);}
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
var table=typeof(GameServer).GetField("_townRests",Hidden)!.GetValue(game)!;
var tryGet=table.GetType().GetMethod("TryGetValue")!;
object Timer(int slot){object?[] args=[online[roles[slot].Id],null];if(!(bool)tryGet.Invoke(table,args)!)throw new InvalidDataException("Actual source full profile timer missing");return args[1]!;}
object Cache(int slot){var timer=Timer(slot);object F(string n)=>timer.GetType().GetField(n,Hidden|BindingFlags.Public)!.GetValue(timer)!;return new{Character=F("Character"),LeftMs=F("LeftMs"),Tick=F("Tick"),Running=F("Running"),Display=F("Display")};}
void Age(int slot,long elapsed){var timer=Timer(slot);timer.GetType().GetField("Tick",Hidden|BindingFlags.Public)!.SetValue(timer,Environment.TickCount64-elapsed);}
byte[] Area(uint town,byte area,ushort x,ushort y,byte dir=5){var b=new byte[20];BitConverter.GetBytes(town).CopyTo(b,0);b[4]=area;BitConverter.GetBytes(x).CopyTo(b,5);BitConverter.GetBytes(y).CopyTo(b,7);b[9]=dir;return b;}
void Fault(int slot)
{
    int id=roles[slot].Id;
    string old="CAST(JSON_EXTRACT(JSON_UNQUOTE(JSON_EXTRACT(OLD.snapshot_json,'$.StateJson')),'$.town_rest_seconds') AS CHAR)";
    string next="CAST(JSON_EXTRACT(JSON_UNQUOTE(JSON_EXTRACT(NEW.snapshot_json,'$.StateJson')),'$.town_rest_seconds') AS CHAR)";
    Sql($"CREATE TRIGGER rest_display_fault BEFORE UPDATE ON cn100_characters FOR EACH ROW BEGIN IF NEW.character_id={id} AND NOT ({next}<=>{old}) THEN SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='actual rest display persistence failure'; END IF; END");
}
async Task Case(NativeClient c,string name,int slot,ushort op,byte[] body,long? elapsed,int expectedRest,byte[] expectedN4,bool fault=false,bool select=false)
{
    int id=roles[slot].Id;if(elapsed.HasValue)Age(slot,elapsed.Value);
    var before=Capture();object? cacheBefore=select?null:Cache(slot);if(fault)Fault(slot);
    var frames=await c.Exchange(op,body);if(fault)await Task.Delay(75);var after=Capture();if(fault)Sql("DROP TRIGGER rest_display_fault");
    if(select&&!frames.Any(f=>f[0]==1&&Opcode(f)==4&&f[16]==1))throw new InvalidDataException("Source rest selection rejected");
    var actual=frames.Where(f=>f[0]==0&&Opcode(f)==4).ToArray();
    if(Rest(after,id)!=expectedRest||!actual.Select(f=>f[16]).SequenceEqual(expectedN4))throw new InvalidDataException($"Source rest case {name}: saved={Rest(after,id)} N4={string.Join(",",actual.Select(f=>f[16]))}");
    cases.Add(new{Name=name,Slot=slot,Role=id,Opcode=op,Body=body,Elapsed=elapsed,Fault=fault,Select=select,Before=before,After=after,CacheBefore=cacheBefore,CacheAfter=Cache(slot),Frames=actual,Profiles=frames.Where(f=>f[0]==0&&Opcode(f)==2).ToArray()});
}
async Task Disconnect(NativeClient c,int slot,string name,long elapsed,bool fault,int expected)
{
    Age(slot,elapsed);var before=Capture();var cache=Cache(slot);if(fault)Fault(slot);
    c.Dispose();await WaitOffline(roles[slot].Id);if(fault)Sql("DROP TRIGGER rest_display_fault");
    var after=Capture();if(Rest(after,roles[slot].Id)!=expected)throw new InvalidDataException("Source disconnect saved wrong rest "+name);
    disconnects.Add(new{Name=name,Role=roles[slot].Id,Elapsed=elapsed,Fault=fault,Before=before,After=after,Cache=cache});
}
try
{
    using var c=await Open("tcp_account","owner");
    await Case(c,"initial",0,4,[0,0],null,600,[50],select:true);
    await Case(c,"same-second0",0,469,[],100,600,[]);
    await Case(c,"next-second",0,469,[],1100,600,[]);
    await Case(c,"before-step",0,469,[],11100,600,[]);
    await Case(c,"step",0,469,[],12100,600,[51]);
    await Case(c,"same-step",0,469,[],12500,600,[]);
    await Case(c,"next-no-step",0,469,[],13100,600,[]);
    await Case(c,"private-resend-not-full",0,132,[7],13200,600,[]);
    await c.Exchange(1715,[]);
    // If the entry readiness produced a real mode1, its refresh is handled
    // by the next heartbeat; the subsequent C132 has no full actor.
    await c.Exchange(469,[]);
    await c.Exchange(36,Area(38,0,622,196));
    await Case(c,"public-resend-not-full",0,132,[],13300,600,[]);
    using var peer=await Open("foreign_account","peer");
    await peer.Exchange(4,[0,0]);await peer.Exchange(36,Area(38,0,630,200));
    await Case(c,"peer-join-full-profile-reset",0,469,[],13400,600,[51]);
    await Case(c,"peer-join-no-repeat",0,469,[],13500,600,[]);
    var reload=await peer.Exchange(132,[]);peerReload=reload;
    if(!reload.Any(f=>f[0]==0&&Opcode(f)==2&&f[16]==1&&BitConverter.ToUInt16(f,42)==roles[0].Id))throw new InvalidDataException("Source peer full profile not emitted");
    await Case(c,"peer-reload-full-profile-reset",0,469,[],13600,600,[51]);
    await Case(c,"peer-reload-no-repeat",0,469,[],13700,600,[]);
    await c.Exchange(36,Area(38,2,300,250));await peer.Probe();
    await Case(c,"pause-entry",0,16,[3,0,0,0,0],24100,576,[]);
    await Case(c,"paused-no-countdown",0,469,[],120100,576,[]);
    await Case(c,"resume-without-retreat",0,42,[],121100,576,[52]);
    await Case(c,"resume-same-second",0,469,[],100,576,[]);
    await Case(c,"resumed-next-step",0,469,[],12100,576,[53]);
    await Disconnect(c,0,"leave-save-failed",12100,true,576);
    using var retry=await Open("tcp_account","retry");
    await Case(retry,"reconnect-saved-only",0,4,[0,0],null,576,[52],select:true);
    await Disconnect(retry,0,"leave-save-ok",12100,false,564);
    using var last=await Open("tcp_account","last");
    await Case(last,"reconnect-after-save",0,4,[0,0],null,564,[53],select:true);
    await Case(last,"natural-zero-failed",0,469,[],564100,564,[],true);
    await Case(last,"natural-zero-retry",0,469,[],564200,0,[100]);
    await Case(last,"natural-zero-repeat",0,469,[],null,0,[]);
    await last.Exchange(7,[]);await Case(last,"other-role-owns-timer",1,4,[1,0],null,300,[75],select:true);
    await Case(last,"other-role-same-second",1,469,[],100,300,[]);await last.Exchange(7,[]);
    await peer.Exchange(7,[]);
}
finally{auth.Stop();stop.Cancel();listener.Stop();await authLoop;await gameLoop;}
if(cases.Count!=25||disconnects.Count!=2||sessions.Count!=4||peerReload==null)throw new InvalidDataException("Incomplete source rest fixture "+cases.Count+"/"+disconnects.Count);
File.WriteAllBytes(output,JsonSerializer.SerializeToUtf8Bytes(new{SourceCommit=Pin,RustCommit=rust,Initial=initial,Sessions=sessions,Cases=cases,Disconnects=disconnects,PeerReload=peerReload,Complete=true}));
Console.WriteLine($"CSHARP_TOWN_REST_DISPLAY_SOURCE_PASS cases={cases.Count} disconnects={disconnects.Count} SQL=actual TCP=actual source={Pin} rust={rust}");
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
