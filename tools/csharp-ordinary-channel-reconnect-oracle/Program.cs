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

// Same-instance ordinary local source only. The generated owner's password
// is verified through the real source HTTP login. No session is assigned or
// authorized by this test, and no handoff is issued by the fixture itself.
const BindingFlags Private=BindingFlags.Instance|BindingFlags.NonPublic;
const string Pin="fd72e69992bcdf9cf46257469944832420df8a28";
if(args.Length!=1||Environment.GetEnvironmentVariable("SOURCE_COMMIT")!=Pin)throw new InvalidOperationException("Exact source pin and private output required");
string rust=Environment.GetEnvironmentVariable("RUST_COMMIT")??"";
if(!Regex.IsMatch(rust,"^[0-9a-f]{40}$"))throw new InvalidOperationException("Exact native pin required");
string Env(string key)=>Environment.GetEnvironmentVariable(key)??throw new InvalidOperationException("Generated fixture identity required");
string connection=Env("CN100_MYSQL_CONNECTION"),dbUser=Env("RUST_AUTH_TEST_USER");
var options=new MySqlConnectionStringBuilder(connection);
if(!Regex.IsMatch(dbUser,"^audit_[0-9a-f]{12}$")||options.Server!="127.0.0.1"||options.Port!=33360||options.UserID!=dbUser||!Regex.IsMatch(options.Database,"^dnf100_channel_reconnect_source_[0-9]+$"))throw new InvalidOperationException("Dedicated local source schema required");
var owner=Env("CN100_TEST_GAME_OWNER");var password=Env("CN100_TEST_GAME_PASSWORD");var mac=Env("CN100_TEST_GAME_MAC");
if(!Regex.IsMatch(owner,"^fixture_[0-9a-f]{12}$")||!Regex.IsMatch(password,"^[0-9a-f]{48}$")||!Regex.IsMatch(mac,"^[0-9a-f]{12}$"))throw new InvalidOperationException("Temporary generated owner required");
var output=Path.GetFullPath(args[0]);var dir=Path.GetDirectoryName(output)!;
if(Path.GetFileName(output)!="source-channel-reconnect.json"||File.Exists(output))throw new InvalidOperationException("Private write-once source receipt required");
var config=new AppConfig();CharStore.InitializeMySql(config);
var log=new FileLog(Path.Combine(dir,"source-channel-reconnect-log"));var store=new CharStore(config,log,Path.Combine(dir,"source-channel-reconnect-world"));
if(store.Counts()!=(0,0)||!store.CreateAccount(owner,password))throw new InvalidOperationException("Fresh original account required");
// Exact original normal creation branch also used by #487. No held item,
// balance, level, quest, phase, permission or character record is seeded.
byte grow=CharStore.NormalizeCareer(2,1);
if(grow!=1||!SkillBranches.HasBranch(2,grow))throw new InvalidOperationException("Original ordinary normal creation required");
var role=store.CreateCharacter(owner,"普通频道见证",2,0,grow)??throw new InvalidOperationException("Original actual character creation denied");
if(role.AccountId!=owner||role.Job!=2||role.Level!=1||role.Slot!=0||CharStore.GetGrowType(role)!=grow)throw new InvalidOperationException("Original newborn state required");
using var sql=new MySqlConnection(connection);sql.Open();
string Scalar(string command){using var q=new MySqlCommand(command,sql);return Convert.ToString(q.ExecuteScalar())!;}
string[] Rows(string command){using var q=new MySqlCommand(command,sql);using var r=q.ExecuteReader();var rows=new List<string>();while(r.Read())rows.Add(r.GetString(0));return rows.ToArray();}
JsonNode Capture(){
    object[] rawDocs;using(var q=new MySqlCommand("SELECT document_key,revision,payload FROM cn100_documents ORDER BY document_key",sql))using(var r=q.ExecuteReader()){var result=new List<object>();while(r.Read())result.Add(new{Key=r.GetString(0),Revision=r.GetInt64(1),Raw=r.GetString(2)});rawDocs=result.ToArray();}
    return JsonSerializer.SerializeToNode(new{Revision=long.Parse(Scalar("SELECT revision FROM cn100_world WHERE singleton=1")),Globals=Scalar("SELECT globals_json FROM cn100_world WHERE singleton=1"),Accounts=Rows("SELECT snapshot_json FROM cn100_accounts ORDER BY ordinal_value,account_id"),Characters=Rows("SELECT snapshot_json FROM cn100_characters ORDER BY ordinal_value,character_id"),Documents=rawDocs})!;
}
var initial=Capture();
long Now()=>DateTimeOffset.UtcNow.ToUnixTimeMilliseconds();
var entries=new List<object>();var cases=new List<object>();
var pending=new AuthPending();var auth=new AuthHttpHost(store,log,pending);using var stop=new CancellationTokenSource();var authLoop=auth.RunAsync(stop.Token);
var listener=new TcpListener(IPAddress.Loopback,0);listener.Start();
// Normal original server construction with its real channel-switch holder.
// Only the real authenticated source exit command may issue its ticket.
var game=new GameServer(config,store,log,pending,handoff:new ChannelHandoff(log));
if(game.Activities.Read().MasterEnabled)throw new InvalidOperationException("Original factory ordinary activity state required");
var gameLoop=game.RunAsync(listener,stop.Token);
var online=(ConcurrentDictionary<int,GameSession>)typeof(GameServer).GetField("_online",Private)!.GetValue(game)!;
using var udp=new UdpClient(new IPEndPoint(IPAddress.Loopback,0));
var endpoint=(IPEndPoint)udp.Client.LocalEndPoint!;
var address=BitConverter.ToUInt32(IPAddress.Loopback.GetAddressBytes());
var port=checked((ushort)endpoint.Port);
// Same generated verified owner report as the normal original login, with
// an actually bound own loopback UDP endpoint and no outside peer.
byte[] Report(){var body=new byte[31];BitConverter.GetBytes(address).CopyTo(body,1);BitConverter.GetBytes(address).CopyTo(body,5);BitConverter.GetBytes(port).CopyTo(body,9);BitConverter.GetBytes(12).CopyTo(body,15);Encoding.ASCII.GetBytes(mac).CopyTo(body,19);return body;}
static ushort Op(byte[] f)=>BinaryPrimitives.ReadUInt16LittleEndian(f.AsSpan(1));
static bool Key(byte[] f,byte c,ushort op)=>f[0]==c&&Op(f)==op;
void Same(JsonNode before,JsonNode after){if(!JsonNode.DeepEquals(before,after))throw new InvalidOperationException("Original unapproved/read-only command changed durable state");}
GameSession Current(){
    if(!online.TryGetValue(role.Id,out var actor)||actor.Account!=owner||actor.Selected?.Id!=role.Id||!actor.Authed||actor.Phase!="Town"||!actor.IsLoopback)throw new InvalidOperationException("Original current sole owner required");
    if(online.Count!=1)throw new InvalidOperationException("Only generated current role may be online");
    return actor;
}
async Task<Peer> Connect(){var peer=new Peer();await peer.Client.ConnectAsync((IPEndPoint)listener.LocalEndpoint);using var timeout=new CancellationTokenSource(TimeSpan.FromSeconds(20));if(!Key(await peer.Read(timeout.Token),1,1))throw new InvalidOperationException("Original connection greeting required");return peer;}
async Task<Peer> Authenticate(string label){
    Console.WriteLine("CSHARP_CHANNEL_RECONNECT_STAGE:"+label);
    var before=Capture();long at=Now();byte[] body=JsonSerializer.SerializeToUtf8Bytes(new{account=owner,password,mac});byte[] reply;
    using(var http=new TcpClient()){
        await http.ConnectAsync(IPAddress.Loopback,AuthHttpHost.Port);using var wire=http.GetStream();using var timeout=new CancellationTokenSource(TimeSpan.FromSeconds(20));await wire.WriteAsync(Encoding.ASCII.GetBytes($"POST /auth/login HTTP/1.1\r\nHost: localhost\r\nContent-Length: {body.Length}\r\nConnection: close\r\n\r\n"),timeout.Token);await wire.WriteAsync(body,timeout.Token);using var memory=new MemoryStream();await wire.CopyToAsync(memory,timeout.Token);reply=memory.ToArray();if(!Encoding.ASCII.GetString(reply).StartsWith("HTTP/1.1 200 "))throw new InvalidOperationException("Original password authenticated login required");
    }
    var peer=await Connect();using var token=new CancellationTokenSource(TimeSpan.FromSeconds(20));await peer.Send(585,new byte[8].Concat(Encoding.ASCII.GetBytes(mac)).ToArray(),token.Token);
    var mid=new List<byte>();Wire.PutU32(mid,(uint)owner.Length);mid.AddRange(Encoding.ASCII.GetBytes(owner));mid.Add(0);Wire.PutU32(mid,0);mid.Add(0);Wire.PutU32(mid,0);Wire.PutU32(mid,512);mid.AddRange(new byte[512+12+2]);
    var login=await peer.Exchange(1,mid.ToArray());if(!login.Any(f=>Key(f,1,1)&&f[16]==1))throw new InvalidOperationException("Original authenticated own C1 required");
    var roster=await peer.Exchange(8,[]);if(!roster.Any(f=>Key(f,0,2)))throw new InvalidOperationException("Original authenticated own roster required");
    entries.Add(new{Label=label,Response=reply,Now=at,Before=before,After=Capture(),Login=login,Roster=roster});return peer;
}
async Task Select(Peer peer,string label,bool reconnect){
    Console.WriteLine("CSHARP_CHANNEL_RECONNECT_STAGE:"+label);
    var before=Capture();long at=Now();var frames=await peer.Exchange(4,[0,0]);
    if(!frames.Any(f=>Key(f,1,4)&&f[16]==1))throw new InvalidOperationException("Original current owner selection rejected");
    if(!frames.Any(f=>Key(f,0,1)))throw new InvalidOperationException("Original channel readiness missing");
    var actor=Current();if(actor.ChannelReconnect||actor.ChannelEntryAreaPending!=reconnect)throw new InvalidOperationException("Original entry authority boundary mismatch");
    if(reconnect&&(actor.UdpEndpoint==null||actor.UdpEndpoint.Address0!=address||actor.UdpEndpoint.Address1!=address||actor.UdpEndpoint.PortWord!=port))throw new InvalidOperationException("Original verified local endpoint not restored");
    var afterSelect=Capture();var ready=await peer.Exchange(1715,new byte[16]);actor=Current();
    if(!actor.BackpackInitSent)throw new InvalidOperationException("Original selected backpack readiness missing");
    cases.Add(new{Label=label,Opcode=4,Body=new byte[]{0,0},Now=at,Before=before,After=afterSelect,Frames=frames,Ready=ready,AfterReady=Capture(),ChannelEntryAreaPending=actor.ChannelEntryAreaPending,Udp=actor.UdpEndpoint,Success=true});
}
async Task Exit(Peer peer,string label,byte reason){
    Console.WriteLine("CSHARP_CHANNEL_RECONNECT_STAGE:"+label);
    var before=Capture();long at=Now();using var token=new CancellationTokenSource(TimeSpan.FromSeconds(20));await peer.Send(3,[reason],token.Token);var ack=await peer.Read(token.Token);if(!Key(ack,1,3)||!ack.AsSpan(16).SequenceEqual(new byte[]{1,0,0,0,0}))throw new InvalidOperationException("Original authenticated exit acknowledgement required");byte[] one=new byte[1];if(await peer.Client.GetStream().ReadAsync(one,token.Token)!=0)throw new InvalidOperationException("Original previous socket did not retire");
    long retirement=Environment.TickCount64;while(online.ContainsKey(role.Id)&&Environment.TickCount64-retirement<5000)await Task.Delay(20);
    if(online.ContainsKey(role.Id))throw new InvalidOperationException("Original previous owner did not retire");
    cases.Add(new{Label=label,Opcode=3,Body=new byte[]{reason},Now=at,Before=before,After=Capture(),Frames=new[]{ack},Success=true});
}
async Task<Peer> ReportOwn(string label){
    Console.WriteLine("CSHARP_CHANNEL_RECONNECT_STAGE:"+label);
    var peer=await Connect();var before=Capture();long at=Now();var body=Report();var frames=await peer.Exchange(2,body);if(!frames.Any(f=>Key(f,1,2)&&f.AsSpan(16).SequenceEqual(new byte[]{1})))throw new InvalidOperationException("Original local report acknowledgement differs");
    var after=Capture();Same(before,after);cases.Add(new{Label=label,Opcode=2,Body=body,Now=at,Before=before,After=after,Frames=frames});return peer;
}
async Task DenySelect(Peer peer,string label,GameSession? preserved){
    Console.WriteLine("CSHARP_CHANNEL_RECONNECT_STAGE:"+label);
    var before=Capture();long at=Now();var frames=await peer.Exchange(4,[0,0]);if(!frames.Any(f=>Key(f,1,4)&&f.AsSpan(16).SequenceEqual(new byte[]{0,1,0}))||frames.Any(f=>Key(f,1,4)&&f[16]==1))throw new InvalidOperationException("Original missing/used/expired authorization not refused");
    if(preserved==null?online.ContainsKey(role.Id):!ReferenceEquals(Current(),preserved))throw new InvalidOperationException("Original denied connection gained owner authority");
    var after=Capture();Same(before,after);cases.Add(new{Label=label,Opcode=4,Body=new byte[]{0,0},Now=at,Before=before,After=after,Frames=frames,Success=false});
}
try{
    using(var first=await Authenticate("initial-auth")){
        await Select(first,"initial-select",false);await Exit(first,"authorized-retire",1);
    }
    // No new password authentication here; the real original authorized
    // previous exit is the only valid handoff for this same generated owner.
    using(var next=await ReportOwn("authorized-report")){
        await Select(next,"authorized-reselect",true);var current=Current();
        using(var used=await ReportOwn("used-report"))await DenySelect(used,"used-denied",current);
        await Exit(next,"normal-exit",0);
    }
    using(var missing=await ReportOwn("normal-report"))await DenySelect(missing,"normal-denied",null);
    using(var expiring=await Authenticate("expiry-auth")){
        await Select(expiring,"expiry-select",false);await Exit(expiring,"expiry-retire",1);
    }
    // Real source 30-second lifetime on a fresh authorized handoff. Do not
    // change the original clock, token data, source endpoint or account.
    var waitFrom=Now();await Task.Delay(TimeSpan.FromSeconds(31));if(Now()-waitFrom<30000)throw new InvalidOperationException("Original actual stale wait required");
    using(var stale=await ReportOwn("expired-report"))await DenySelect(stale,"expired-denied",null);
    using(var final=await Authenticate("fresh-auth")){
        await Select(final,"fresh-select",false);await Exit(final,"fresh-normal-exit",0);
    }
    if(entries.Count!=3||cases.Count!=15||online.Count!=0)throw new InvalidOperationException("Exact authorized ordinary source lifecycle required");
    var finalState=Capture();
    using(var file=new FileStream(output,FileMode.CreateNew,FileAccess.Write,FileShare.None))JsonSerializer.Serialize(file,new{SourceCommit=Pin,RustCommit=rust,Owner=owner,Initial=initial,Entries=entries,Cases=cases,Final=finalState,ControlledOwner=true,Complete=true});
    Console.WriteLine("CSHARP_ORDINARY_CHANNEL_RECONNECT_PASS real_auth=3 authorized_switch=2 reconnect=1 denied=3 no_write=3 actual_stale_wait=true fresh_auth=true");
}finally{auth.Stop();stop.Cancel();listener.Stop();await authLoop;await gameLoop;}
sealed class Peer:IDisposable
{
    public TcpClient Client{get;}=new();
    ushort sequence;
    public async Task<byte[]> Read(CancellationToken token)=>await Wire.ReadServerFrameAsync(Client.GetStream(),token);
    public async Task Send(ushort opcode,byte[] body,CancellationToken token){byte[] frame=new byte[13+body.Length];frame[0]=1;BinaryPrimitives.WriteUInt16LittleEndian(frame.AsSpan(1),opcode);BinaryPrimitives.WriteInt32LittleEndian(frame.AsSpan(3),frame.Length);BinaryPrimitives.WriteUInt16LittleEndian(frame.AsSpan(11),sequence++);body.CopyTo(frame,13);BinaryPrimitives.WriteUInt32LittleEndian(frame.AsSpan(7),Wire.Checksum(frame.AsSpan(11)));await Client.GetStream().WriteAsync(frame,token);}
    public async Task<byte[][]> Exchange(ushort opcode,byte[] body){using var token=new CancellationTokenSource(TimeSpan.FromSeconds(30));await Send(opcode,body,token.Token);await Send(637,[],token.Token);var frames=new List<byte[]>();for(int i=0;i<512;i++){var f=await Read(token.Token);if(f[0]==1&&BinaryPrimitives.ReadUInt16LittleEndian(f.AsSpan(1))==637)return frames.ToArray();frames.Add(f);}throw new InvalidOperationException("Source read-only barrier missing");}
    public void Dispose()=>Client.Dispose();
}
