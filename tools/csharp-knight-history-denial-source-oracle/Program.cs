using FreshRoot;
using MySqlConnector;
using System.Collections.Concurrent;
using System.Reflection;
using System.Security.Cryptography;
using System.Buffers.Binary;
using System.Net;
using System.Net.Sockets;
using System.Text;
using System.Text.Json;
using System.Text.Json.Nodes;
using System.Text.RegularExpressions;

// Held source-only negative oracle. Real own Lv1 ready ordinary Town.
// Every C1287 is rejected before source race/history read or creation.
// No active heartbeat, C1285/C1286, wagers, race or reward.
const BindingFlags Private=BindingFlags.Instance|BindingFlags.NonPublic;
const string Pin="fd72e69992bcdf9cf46257469944832420df8a28";
void Need(bool ok,string stage){if(!ok)throw new InvalidOperationException("Original knight history denial invariant: "+stage);}
Need(args.Length==1&&Environment.GetEnvironmentVariable("SOURCE_COMMIT")==Pin,"exact source/private directory");
string? mode=Environment.GetEnvironmentVariable("CSHARP_KNIGHT_HISTORY_RECEIPT");
Need(mode is null or "1","optional private digest mode");
var receiptRows=new List<object>(6);
Need(Regex.IsMatch(Environment.GetEnvironmentVariable("RUST_COMMIT")??"","^[0-9a-f]{40}$"),"exact native reference");
string Env(string key)=>Environment.GetEnvironmentVariable(key)??throw new InvalidOperationException("Generated fixture required");
string connection=Env("CN100_MYSQL_CONNECTION"),dbUser=Env("RUST_AUTH_TEST_USER");
var options=new MySqlConnectionStringBuilder(connection);
Need(Regex.IsMatch(dbUser,"^audit_[0-9a-f]{12}$")&&options.Server=="127.0.0.1"&&options.Port==33360&&options.UserID==dbUser&&Regex.IsMatch(options.Database,"^dnf100_knight_history_source_[0-9]+$"),"isolated original MySQL");
var owner=Env("CN100_TEST_GAME_OWNER");var password=Env("CN100_TEST_GAME_PASSWORD");var mac=Env("CN100_TEST_GAME_MAC");
Need(Regex.IsMatch(owner,"^fixture_[0-9a-f]{12}$")&&Regex.IsMatch(password,"^[0-9a-f]{48}$")&&Regex.IsMatch(mac,"^[0-9a-f]{12}$"),"generated original owner");
var dir=Path.GetFullPath(args[0]);
Need(Directory.Exists(dir)&&Regex.IsMatch(Path.GetFileName(dir),"^knight-history-[A-Za-z0-9]{6}$")&&!Directory.Exists(Path.Combine(dir,"world")),"private new fixture directory");

string root=Env("RUNNER_TEMP");
Need(Path.IsPathFullyQualified(root)&&Path.GetFullPath(root)==root&&Path.IsPathFullyQualified(args[0])&&args[0]==dir&&Path.GetDirectoryName(dir)==root,"exact private fixture directory");
if(OperatingSystem.IsWindows())throw new InvalidOperationException("Private Unix fixture required");
Need(Directory.Exists(root)&&new DirectoryInfo(root).LinkTarget is null&&new DirectoryInfo(dir).LinkTarget is null&&
    (File.GetUnixFileMode(dir)&(UnixFileMode.GroupRead|UnixFileMode.GroupWrite|UnixFileMode.GroupExecute|UnixFileMode.OtherRead|UnixFileMode.OtherWrite|UnixFileMode.OtherExecute))==0,"private fixture path");
var config=new AppConfig();CharStore.InitializeMySql(config);
var log=new FileLog(Path.Combine(dir,"log"));var store=new CharStore(config,log,Path.Combine(dir,"world"));
Need(store.Counts()==(0,0)&&store.CreateAccount(owner,password),"fresh original account");
byte grow=CharStore.NormalizeCareer(2,1);
Need(grow==1&&SkillBranches.HasBranch(2,grow),"ordinary original creation branch");
var role=store.CreateCharacter(owner,"骑士史见证",2,0,grow)??throw new InvalidOperationException("Original ordinary creation denied");
Need(role.AccountId==owner&&role.Job==2&&role.Level==1&&role.Slot==0&&CharStore.GetGrowType(role)==grow,"real original ordinary newborn");
using var sql=new MySqlConnection(connection);sql.Open();
string Scalar(string command){using var q=new MySqlCommand(command,sql);return Convert.ToString(q.ExecuteScalar())!;}
string[] Rows(string command){using var q=new MySqlCommand(command,sql);using var r=q.ExecuteReader();var rows=new List<string>();while(r.Read())rows.Add(r.GetString(0));return rows.ToArray();}
JsonNode Capture(){
    object[] rawDocs;using(var q=new MySqlCommand("SELECT document_key,revision,payload FROM cn100_documents ORDER BY document_key",sql))using(var r=q.ExecuteReader()){var result=new List<object>();while(r.Read())result.Add(new{Key=r.GetString(0),Revision=r.GetInt64(1),Raw=r.GetString(2)});rawDocs=result.ToArray();}
    return JsonSerializer.SerializeToNode(new{Revision=long.Parse(Scalar("SELECT revision FROM cn100_world WHERE singleton=1")),Globals=Scalar("SELECT globals_json FROM cn100_world WHERE singleton=1"),Accounts=Rows("SELECT snapshot_json FROM cn100_accounts ORDER BY ordinal_value,account_id"),Characters=Rows("SELECT snapshot_json FROM cn100_characters ORDER BY ordinal_value,character_id"),Documents=rawDocs})!;
}

var pending=new AuthPending();var authHost=new AuthHttpHost(store,log,pending);using var stop=new CancellationTokenSource();var authLoop=authHost.RunAsync(stop.Token);
var listener=new TcpListener(IPAddress.Loopback,0);listener.Start();
var game=new GameServer(config,store,log,pending);

const ushort Event=2365;
var initial=game.Activities.Read();
Need(!initial.MasterEnabled&&!initial.Events.Single(e=>e.Id==Event).Enabled,"original factory closed");
var gameLoop=game.RunAsync(listener,stop.Token);
var online=(ConcurrentDictionary<int,GameSession>)typeof(GameServer).GetField("_online",Private)!.GetValue(game)!;
static ushort Op(byte[] f)=>BinaryPrimitives.ReadUInt16LittleEndian(f.AsSpan(1));
static bool Key(byte[] f,byte c,ushort op)=>f[0]==c&&Op(f)==op;
void Same(JsonNode before,JsonNode after)=>Need(JsonNode.DeepEquals(before,after),"source exact physical state unchanged");

GameSession Current(){
    Need(online.Count==1&&online.TryGetValue(role.Id,out _),"only one original generated online owner");
    var actor=online[role.Id];
    Need(actor.Account==owner&&actor.Selected?.Id==role.Id&&actor.Authed&&actor.Phase=="Town"&&actor.IsLoopback,"actual current same owner");
    return actor;
}
async Task<Peer> Connect(){var peer=new Peer();await peer.Client.ConnectAsync((IPEndPoint)listener.LocalEndpoint);using var timeout=new CancellationTokenSource(TimeSpan.FromSeconds(20));if(!Key(await peer.Read(timeout.Token),1,1))throw new InvalidOperationException("Original connection greeting required");return peer;}
async Task<Peer> Authenticate(string label){
    Console.WriteLine("CSHARP_KNIGHT_HISTORY_DENIAL_STAGE:"+label);
    byte[] body=JsonSerializer.SerializeToUtf8Bytes(new{account=owner,password,mac});byte[] reply;
    using(var http=new TcpClient()){
        await http.ConnectAsync(IPAddress.Loopback,AuthHttpHost.Port);using var wire=http.GetStream();using var timeout=new CancellationTokenSource(TimeSpan.FromSeconds(20));await wire.WriteAsync(Encoding.ASCII.GetBytes($"POST /auth/login HTTP/1.1\r\nHost: localhost\r\nContent-Length: {body.Length}\r\nConnection: close\r\n\r\n"),timeout.Token);await wire.WriteAsync(body,timeout.Token);using var memory=new MemoryStream();await wire.CopyToAsync(memory,timeout.Token);reply=memory.ToArray();if(!Encoding.ASCII.GetString(reply).StartsWith("HTTP/1.1 200 "))throw new InvalidOperationException("Original password authenticated login required");
    }
    var peer=await Connect();using var token=new CancellationTokenSource(TimeSpan.FromSeconds(20));await peer.Send(585,new byte[8].Concat(Encoding.ASCII.GetBytes(mac)).ToArray(),token.Token);
    var mid=new List<byte>();Wire.PutU32(mid,(uint)owner.Length);mid.AddRange(Encoding.ASCII.GetBytes(owner));mid.Add(0);Wire.PutU32(mid,0);mid.Add(0);Wire.PutU32(mid,0);Wire.PutU32(mid,512);mid.AddRange(new byte[512+12+2]);
    var login=await peer.Exchange(1,mid.ToArray());if(!login.Any(f=>Key(f,1,1)&&f[16]==1))throw new InvalidOperationException("Original authenticated own C1 required");
    var roster=await peer.Exchange(8,[]);if(!roster.Any(f=>Key(f,0,2)))throw new InvalidOperationException("Original authenticated own roster required");
    return peer;
}

async Task Exit(Peer peer){
    using var token=new CancellationTokenSource(TimeSpan.FromSeconds(20));
    await peer.Send(3,[0],token.Token);
    var ack=await peer.Read(token.Token);
    Need(Key(ack,1,3)&&ack.AsSpan(16).SequenceEqual(new byte[]{1,0,0,0,0}),"normal original exit");
    byte[] one=new byte[1];Need(await peer.Client.GetStream().ReadAsync(one,token.Token)==0,"normal socket closed");
    long retirement=Environment.TickCount64;
    while(online.ContainsKey(role.Id)&&Environment.TickCount64-retirement<5000)await Task.Delay(20);
    Need(online.Count==0,"normal owner retired");
}

byte[] FeedbackBody(string text,byte mode){
    byte[] raw=Encoding.GetEncoding(54936).GetBytes(text);
    var body=new byte[5+raw.Length];body[0]=mode;
    BinaryPrimitives.WriteInt32LittleEndian(body.AsSpan(1),raw.Length);raw.CopyTo(body,5);
    return body;
}

void NoKnightBook(JsonNode snapshot){
    var doc=snapshot["Documents"]!.AsArray().SingleOrDefault(d=>d!["Key"]!.GetValue<string>()=="auction-mailbox");
    if(doc is null)return;
    var raw=JsonNode.Parse(doc["Raw"]!.GetValue<string>())!;
    var state=raw["Festivals"]?[owner];
    Need(state is null||state["Joust03"] is null,"no original own knight history or race state");
}
void Configure(bool enabled){
    var before=Capture();
    var prior=game.Activities.Read();
    var original=prior.Events.Single(e=>e.Id==Event);
    var updated=game.Activities.Update(prior.Revision,enabled,prior.Events.Select(e=>e with{Enabled=enabled&&e.Id==Event}).ToArray());
    var actual=updated.Events.Single(e=>e.Id==Event);
    Need(updated.Revision==prior.Revision+1&&updated.MasterEnabled==enabled&&actual.Enabled==enabled&&
        actual.StartUtc==original.StartUtc&&actual.EndUtc==original.EndUtc&&actual.StartUtc is null&&actual.EndUtc is null&&
        updated.Events.Any(e=>e.Id==2403&&!e.Enabled)&&updated.Events.All(e=>e.Enabled==(enabled&&e.Id==Event))&&
        game.Activities.VisibleEventIds().Contains(Event)==enabled,"original isolated activity configuration only");
    Same(before,Capture());NoKnightBook(Capture());
}
void Ready(GameSession actor){
    Need(actor.BackpackInitSent&&!actor.EntryQuestSyncPending&&actor.Selected?.Level==1&&actor.Town==38&&actor.Area==1,
        "actual same ordinary Lv1 current owner and ready Town");
}
int RealDay(){
    var now=DateTimeOffset.UtcNow;
    int day=(int)typeof(GameServer).GetMethod("FestivalDay",BindingFlags.Static|BindingFlags.NonPublic)!.Invoke(null,[now])!;
    Need(day==DateOnly.FromDateTime(now.ToOffset(TimeSpan.FromHours(8)).DateTime.AddHours(-6)).DayNumber&&day>0,"actual source service day");
    return day;
}
string Digest(byte[] frame)=>Convert.ToHexString(SHA256.HashData(frame.AsSpan(16))).ToLowerInvariant();
async Task Refuse(Peer peer,string stage,byte[] request,bool malformed,bool enabled,int day){
    var actor=Current();Ready(actor);Need(RealDay()==day,"source actual same day");
    Need(game.Activities.VisibleEventIds().Contains(Event)==enabled,"actual source configuration before refusal");
    var before=Capture();NoKnightBook(before);
    var frames=await peer.Exchange(1287,request);
    Need(ReferenceEquals(Current(),actor),"same current actor after request");Ready(actor);
    string reason=malformed?"请求格式不符，请重新打开活动":"角色达到 50 级后才可参与";
    string hint="骑士大竞猜 · "+reason;
    var acks=frames.Where(f=>Key(f,1,1287)).ToArray();
    var feedback=frames.Where(f=>Key(f,0,488)).ToArray();
    Need(acks.Length==1&&acks[0][15]==0&&acks[0].AsSpan(16).SequenceEqual(new byte[]{0,1,0}),"exact source history failure");
    Need(feedback.Length==2&&feedback[0][15]==0&&feedback[1][15]==0&&
        feedback[0].AsSpan(16).SequenceEqual(FeedbackBody(hint,2))&&
        feedback[1].AsSpan(16).SequenceEqual(FeedbackBody(hint,3)),"exact source private denial feedback");
    Need(Array.IndexOf(frames,acks[0])<Array.IndexOf(frames,feedback[0])&&
        Array.IndexOf(frames,feedback[0])<Array.IndexOf(frames,feedback[1]),"exact source failure before feedback");
    Need(frames.Length==3,"only failure and two private messages");
    Same(before,Capture());NoKnightBook(Capture());Need(RealDay()==day,"source same day after refusal");
    if(mode=="1")receiptRows.Add(new{Stage=stage,Enabled=enabled,Malformed=malformed,Ack=Digest(acks[0]),Detail=Digest(feedback[0]),Summary=Digest(feedback[1])});
}
try{
    Configure(false);
    using var peer=await Authenticate("closed-auth");
    var selected=await peer.Exchange(4,[0,0]);
    Need(selected.Any(f=>Key(f,1,4)&&f[16]==1)&&selected.Any(f=>Key(f,0,1)),"actual original own selection");
    var actor=Current();
    Need(actor.EntryQuestSyncPending&&!actor.ChannelReconnect&&!actor.ChannelEntryAreaPending,"actual Town before readiness");
    var ready=await peer.Exchange(1715,new byte[16]);
    Need(ready.Any(f=>Key(f,1,1715)&&f[16]==1),"actual original ready heartbeat");
    Ready(Current());
    int day=RealDay();
    var baseline=Capture();NoKnightBook(baseline);
    await Refuse(peer,"closed-valid",[],false,false,day);
    await Refuse(peer,"closed-malformed",new byte[1],true,false,day);
    Configure(true);
    // No active C1715: the original gate under test checks Lv1 before any
    // ReadKnightWindow03 side effects, not RefreshKnight's separate path.
    await Refuse(peer,"enabled-valid",new byte[13],false,true,day);
    await Refuse(peer,"enabled-malformed",new byte[1],true,true,day);
    Configure(false);
    await Refuse(peer,"reclosed-valid",[],false,false,day);
    await Refuse(peer,"reclosed-malformed",new byte[1],true,false,day);
    Same(baseline,Capture());
    await Exit(peer);
    Need(online.Count==0&&RealDay()==day,"generated owner retired on actual day");
    if(mode=="1"){
        Need(receiptRows.Count==6,"six actual refusal digest rows");
        byte[] bytes=JsonSerializer.SerializeToUtf8Bytes(new{SourceCommit=Pin,RustCommit=Env("RUST_COMMIT"),ServiceDay=day,Cases=receiptRows});
        Need(bytes.Length<=4096,"bounded private receipt");
        using var output=new FileStream(Path.Combine(dir,"knight-history-denial-receipt.json"),new FileStreamOptions{Mode=FileMode.CreateNew,Access=FileAccess.Write,Share=FileShare.None,UnixCreateMode=UnixFileMode.UserRead|UnixFileMode.UserWrite});
        output.Write(bytes);output.Flush(true);
    }
    Console.WriteLine("CSHARP_KNIGHT_HISTORY_DENIAL_PASS actual_auth=1 actual_c1287=6 low_level=3 malformed=3 exact_fail1=6 private_feedback=12 no_history_or_race=true no_player_write=true");
}finally{authHost.Stop();stop.Cancel();listener.Stop();await authLoop;await gameLoop;}
sealed class Peer:IDisposable
{
    public TcpClient Client{get;}=new();
    ushort sequence;
    public async Task<byte[]> Read(CancellationToken token)=>await Wire.ReadServerFrameAsync(Client.GetStream(),token);
    public async Task Send(ushort opcode,byte[] body,CancellationToken token){byte[] frame=new byte[13+body.Length];frame[0]=1;BinaryPrimitives.WriteUInt16LittleEndian(frame.AsSpan(1),opcode);BinaryPrimitives.WriteInt32LittleEndian(frame.AsSpan(3),frame.Length);BinaryPrimitives.WriteUInt16LittleEndian(frame.AsSpan(11),sequence++);body.CopyTo(frame,13);BinaryPrimitives.WriteUInt32LittleEndian(frame.AsSpan(7),Wire.Checksum(frame.AsSpan(11)));await Client.GetStream().WriteAsync(frame,token);}
    public async Task<byte[][]> Exchange(ushort opcode,byte[] body){using var token=new CancellationTokenSource(TimeSpan.FromSeconds(30));await Send(opcode,body,token.Token);await Send(637,[],token.Token);var frames=new List<byte[]>();for(int i=0;i<512;i++){var f=await Read(token.Token);if(f[0]==1&&BinaryPrimitives.ReadUInt16LittleEndian(f.AsSpan(1))==637)return frames.ToArray();frames.Add(f);}throw new InvalidOperationException("Source read-only barrier missing");}
    public void Dispose()=>Client.Dispose();
}

