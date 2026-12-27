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
if(options.Server!="127.0.0.1"||options.Port!=33360||options.UserID!="cn100_audit"||string.IsNullOrEmpty(options.Password)||!Regex.IsMatch(options.Database,"^dnf100_town_presence_source_[0-9]+$"))throw new InvalidDataException("Dedicated loopback fixture required");
string output=Path.GetFullPath(args[0]),dir=Path.GetDirectoryName(output)!;
Directory.CreateDirectory(dir);
var cfg=new AppConfig();CharStore.InitializeMySql(cfg);
var log=new FileLog(Path.Combine(dir,"presence-source-log"));
var store=new CharStore(cfg,log,Path.Combine(dir,"presence-source-world"));
if(store.Counts()!=(0,0)||!store.CreateAccount("tcp_account","tcp-test-only")||!store.CreateAccount("foreign_account","tcp-test-only"))throw new InvalidDataException("Source accounts required");
var row=store.CreateCharacter("tcp_account","城镇甲",9,0,CharStore.NormalizeCareer(9,1))??throw new InvalidDataException("Source first role");
var sibling=store.CreateCharacter("tcp_account","城镇乙",9,1,CharStore.NormalizeCareer(9,1))??throw new InvalidDataException("Source sibling role");
var foreign=store.CreateCharacter("foreign_account","城镇丙",9,0,CharStore.NormalizeCareer(9,1))??throw new InvalidDataException("Source foreign role");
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
var game=new GameServer(cfg,store,log,pending);
var defaults=game.Activities.Read();
var settings=game.Activities.Update(defaults.Revision,true,defaults.Events.Select(e=>e with{Enabled=false}).ToArray());
var gameLoop=game.RunAsync(listener,stop.Token);
var sessions=new List<object>();var cases=new List<object>();
static ushort Opcode(byte[] f)=>BinaryPrimitives.ReadUInt16LittleEndian(f.AsSpan(1));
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
byte[] Area(uint town,byte area,ushort x,ushort y,byte dir=5){var b=new byte[20];BitConverter.GetBytes(town).CopyTo(b,0);b[4]=area;BitConverter.GetBytes(x).CopyTo(b,5);BitConverter.GetBytes(y).CopyTo(b,7);b[9]=dir;return b;}
byte[] Move(ushort x,ushort y,byte dir=5){var b=new byte[7];BitConverter.GetBytes(x).CopyTo(b,0);BitConverter.GetBytes(y).CopyTo(b,2);b[4]=dir;return b;}
async Task Case(NativeClient c,string label,string title,ushort op,byte[] body)
{
    var now=DateTimeOffset.UtcNow.ToUnixTimeMilliseconds();
    var before=Capture();var frames=op==637?await c.Probe():await c.Exchange(op,body);
    var after=Capture();
    // C4 and C7 have unrelated own actor/roster frames; use only the later
    // recipient barrier for peer deliveries; C36 own area is included.
    byte[][] scoped=op is 4 or 7 ? [] : frames.Where(f=>f[0]==0&&(Opcode(f) is 2 or 6 or 22 or 23 or 24)).ToArray();
    cases.Add(new{Name=title,Label=label,Opcode=op,Body=body,Now=now,Frames=scoped,Before=before,After=after});
}
try
{
    using var owner=await Open("tcp_account","owner");
    using var privatePeer=await Open("tcp_account","private");
    using var alien=await Open("foreign_account","alien");
    await Case(owner,"owner","owner-private-entry",4,[0,0]);
    await Case(privatePeer,"private","sibling-private-entry",4,[1,0]);
    await Case(alien,"alien","alien-private-entry",4,[0,0]);
    await Case(owner,"owner","private-no-other-actor",637,[]);
    await Case(privatePeer,"private","private-sibling-no-actor",637,[]);
    await Case(alien,"alien","private-alien-no-actor",637,[]);
    await Case(owner,"owner","owner-public",36,Area(38,0,622,196));
    await Case(alien,"alien","alien-public",36,Area(38,0,630,200));
    await Case(owner,"owner","owner-receives-alien",637,[]);
    await Case(privatePeer,"private","private-no-public-actor",637,[]);
    await Case(owner,"owner","owner-movement",35,Move(650,210,2));
    await Case(alien,"alien","alien-receives-movement",637,[]);
    await Case(privatePeer,"private","private-no-movement",637,[]);
    await Case(owner,"owner","owner-returns-private",36,Area(38,1,450,234));
    await Case(alien,"alien","alien-receives-leave",637,[]);
    await Case(owner,"owner","owner-rejoins-public",36,Area(38,0,622,196));
    await Case(alien,"alien","alien-receives-rejoin",637,[]);
    await Case(owner,"owner","owner-roster",7,[]);
    await Case(alien,"alien","alien-receives-roster-leave",637,[]);
    await Case(owner,"owner","owner-reselect",4,[0,0]);
    await Case(owner,"owner","owner-reselect-public",36,Area(38,0,622,196));
    await Case(alien,"alien","alien-receives-reselect",637,[]);
    owner.Dispose();
    for(int i=0;i<100&&game.IsOnline(row.Id);i++)await Task.Delay(20);
    if(game.IsOnline(row.Id))throw new InvalidDataException("Source disconnected owner still online");
    await Case(alien,"alien","alien-receives-disconnect",637,[]);
    using var reconnect=await Open("tcp_account","reconnect");
    await Case(reconnect,"reconnect","owner-reconnect-private",4,[0,0]);
    await Case(reconnect,"reconnect","owner-reconnect-public",36,Area(38,0,622,196));
    await Case(alien,"alien","alien-receives-reconnect",637,[]);
    await Case(privatePeer,"private","private-final-none",637,[]);
}
finally{auth.Stop();stop.Cancel();listener.Stop();await authLoop;await gameLoop;}
if(cases.Count!=27||sessions.Count!=4)throw new InvalidDataException("Source town fixture incomplete");
File.WriteAllBytes(output,JsonSerializer.SerializeToUtf8Bytes(new{SourceCommit=Pin,RustCommit=rust,Initial=initial,Settings=settings,Sessions=sessions,Cases=cases,Owner=row.Id,Sibling=sibling.Id,Foreign=foreign.Id,Complete=true}));
Console.WriteLine($"CSHARP_TOWN_PRESENCE_SOURCE_PASS cases={cases.Count} SQL=actual TCP=actual source={Pin} rust={rust}");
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
