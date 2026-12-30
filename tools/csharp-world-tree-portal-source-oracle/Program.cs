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

// Original source only. A genuinely generated legal ordinary owner and real
// local source auth/selection/ready. Actual source operator configuration is
// changed only in this disposable fixture. Activate only after readiness; no movement into the event town, quest or reward.
const BindingFlags Private=BindingFlags.Instance|BindingFlags.NonPublic;
const string Pin="fd72e69992bcdf9cf46257469944832420df8a28";
void Need(bool ok,string stage){if(!ok)throw new InvalidOperationException("Original world tree portal visibility invariant: "+stage);}
bool receiptMode=args.Length==2&&args[1]=="--native-receipt";
Need((args.Length==1||receiptMode)&&Environment.GetEnvironmentVariable("SOURCE_COMMIT")==Pin,"exact source/private directory");
Need(Regex.IsMatch(Environment.GetEnvironmentVariable("RUST_COMMIT")??"","^[0-9a-f]{40}$"),"exact native reference");
string Env(string key)=>Environment.GetEnvironmentVariable(key)??throw new InvalidOperationException("Generated fixture required");
string connection=Env("CN100_MYSQL_CONNECTION"),dbUser=Env("RUST_AUTH_TEST_USER");
var options=new MySqlConnectionStringBuilder(connection);
Need(Regex.IsMatch(dbUser,"^audit_[0-9a-f]{12}$")&&options.Server=="127.0.0.1"&&options.Port==33360&&options.UserID==dbUser&&Regex.IsMatch(options.Database,"^dnf100_world_tree_portal_source_[0-9]+$"),"isolated original MySQL");
var owner=Env("CN100_TEST_GAME_OWNER");var password=Env("CN100_TEST_GAME_PASSWORD");var mac=Env("CN100_TEST_GAME_MAC");
Need(Regex.IsMatch(owner,"^fixture_[0-9a-f]{12}$")&&Regex.IsMatch(password,"^[0-9a-f]{48}$")&&Regex.IsMatch(mac,"^[0-9a-f]{12}$"),"generated original owner");
var dir=Path.GetFullPath(args[0]);
Need(Directory.Exists(dir)&&Path.GetFileName(dir).StartsWith("world-tree-portal-")&&!Directory.Exists(Path.Combine(dir,"world")),"private new fixture directory");
if(receiptMode){
    if(!OperatingSystem.IsLinux())throw new PlatformNotSupportedException("Private source receipt requires Linux");
    var temp=Path.GetFullPath(Env("RUNNER_TEMP"));
    Need(Path.GetDirectoryName(dir)==temp&&
        Regex.IsMatch(Path.GetFileName(dir),"^world-tree-portal-[A-Za-z0-9]{6}$")&&
        new DirectoryInfo(temp).LinkTarget is null&&new DirectoryInfo(dir).LinkTarget is null&&
        File.GetUnixFileMode(dir)==(UnixFileMode.UserRead|UnixFileMode.UserWrite|UnixFileMode.UserExecute),
        "private direct source receipt directory");
}
var config=new AppConfig();CharStore.InitializeMySql(config);
var log=new FileLog(Path.Combine(dir,"log"));var store=new CharStore(config,log,Path.Combine(dir,"world"));
Need(store.Counts()==(0,0)&&store.CreateAccount(owner,password),"fresh original account");
byte grow=CharStore.NormalizeCareer(2,1);
Need(grow==1&&SkillBranches.HasBranch(2,grow),"ordinary original creation branch");
var role=store.CreateCharacter(owner,"世界树入口见证",2,0,grow)??throw new InvalidOperationException("Original ordinary creation denied");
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
var initial=game.Activities.Read();
const ushort Event=WorldTreeStory.PortalEvent;
Need(Event==10003&&WorldTreeStory.Town==156&&WorldTreeStory.Area==0,"fixed original portal metadata");
Need(!initial.MasterEnabled&&!initial.Events.Single(e=>e.Id==Event).Enabled&&!game.Activities.VisibleEventIds().Contains(Event),"original factory portal closed");
byte[] Expected(bool enabled){
    ushort[] ids=enabled?[414,462,482,2449,10003]:[414,462,482,2449];
    var bytes=new byte[2+15*ids.Length+1];BinaryPrimitives.WriteUInt16LittleEndian(bytes,(ushort)ids.Length);
    for(int n=0;n<ids.Length;n++){BinaryPrimitives.WriteUInt16LittleEndian(bytes.AsSpan(2+15*n,2),ids[n]);bytes[4+15*n]=1;}
    // No timed extra parameters for this exact isolated event profile.
    Need(game.Activities.VisibleEventIds().SequenceEqual(ids)&&game.Activities.VisibilityPacket().SequenceEqual(bytes),"fixed source portal visibility shape");
    return bytes;
}
var gameLoop=game.RunAsync(listener,stop.Token);
var online=(ConcurrentDictionary<int,GameSession>)typeof(GameServer).GetField("_online",Private)!.GetValue(game)!;
static ushort Op(byte[] f)=>BinaryPrimitives.ReadUInt16LittleEndian(f.AsSpan(1));
static bool Key(byte[] f,byte c,ushort op)=>f[0]==c&&Op(f)==op;
void Same(JsonNode before,JsonNode after)=>Need(JsonNode.DeepEquals(before,after),"read-only panel durable state");
GameSession Current(){
    Need(online.Count==1&&online.TryGetValue(role.Id,out _),"only one original generated online owner");
    var actor=online[role.Id];
    Need(actor.Account==owner&&actor.Selected?.Id==role.Id&&actor.Authed&&actor.Phase=="Town"&&actor.IsLoopback,"actual current same owner");
    return actor;
}
async Task<Peer> Connect(){var peer=new Peer();await peer.Client.ConnectAsync((IPEndPoint)listener.LocalEndpoint);using var timeout=new CancellationTokenSource(TimeSpan.FromSeconds(20));if(!Key(await peer.Read(timeout.Token),1,1))throw new InvalidOperationException("Original connection greeting required");return peer;}
async Task<Peer> Authenticate(string label){
    Console.WriteLine("CSHARP_WORLD_TREE_PORTAL_STAGE:"+label);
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

async Task SelectAndReady(Peer peer){
    Console.WriteLine("CSHARP_WORLD_TREE_PORTAL_STAGE:closed-entry");
    var select=await peer.Exchange(4,[0,0]);
    Need(select.Any(f=>Key(f,1,4)&&f[16]==1)&&select.Any(f=>Key(f,0,1)),"actual original own selection");
    var actor=Current();
    Need(actor.EntryQuestSyncPending&&!actor.ChannelReconnect&&!actor.ChannelEntryAreaPending,"actual Town entry before ready");
    var before=Capture();
    var ready=await peer.Exchange(1715,new byte[16]);
    actor=Current();
    Need(actor.BackpackInitSent&&!actor.EntryQuestSyncPending&&actor.Town!=WorldTreeStory.Town,"real ordinary Town ready completed while portal closed");
    var expected=Expected(false);
    Need(select.Where(f=>Key(f,0,108)).Any()&&select.Concat(ready).Where(f=>Key(f,0,108)).All(f=>Wire.ZlibDecompress(f.AsSpan(16).ToArray()).SequenceEqual(expected)),"actual original closed entry visibility");
    Need(actor.LastActivityDisplay.SequenceEqual(expected),"source current closed visibility cache");
    Same(before,Capture());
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
void Configure(bool master){
    Console.WriteLine("CSHARP_WORLD_TREE_PORTAL_STAGE:"+(master?"operator-enable":"operator-close"));
    var before=Capture();var prior=game.Activities.Read();var original=prior.Events.Single(e=>e.Id==Event);
    var updated=game.Activities.Update(prior.Revision,master,prior.Events.Select(e=>e with{Enabled=e.Id==Event}).ToArray());
    var actual=updated.Events.Single(e=>e.Id==Event);
    Need(updated.Revision==prior.Revision+1&&updated.MasterEnabled==master&&actual.Enabled&&actual.StartUtc==original.StartUtc&&actual.EndUtc==original.EndUtc&&updated.Events.Where(e=>e.Enabled).All(e=>e.Id==Event),"isolated existing operator settings only");
    Need(game.Activities.VisibleEventIds().Contains(Event)==master,"actual source visibility");
    Same(before,Capture());
}
int ServiceDay()=>DateOnly.FromDateTime(DateTimeOffset.UtcNow.ToOffset(TimeSpan.FromHours(8)).DateTime.AddHours(-6)).DayNumber;
var actualPulses=new List<string?>();
async Task Pulse(Peer peer,string stage,bool enabled,bool emits){
    Console.WriteLine("CSHARP_WORLD_TREE_PORTAL_STAGE:"+stage);
    var actor=Current();Need(actor.BackpackInitSent&&!actor.EntryQuestSyncPending,"actual already ready source owner");
    var before=Capture();int day=ServiceDay();var location=(actor.Town,actor.Area,actor.X,actor.Y);
    var frames=await peer.Exchange(1715,new byte[16]);
    Need(frames.Any(f=>Key(f,1,1715)&&f.AsSpan(16).SequenceEqual(new byte[]{1,0,0,0,0})),"actual source heartbeat ACK");
    Need(ReferenceEquals(Current(),actor)&&ServiceDay()==day&&actor.BackpackInitSent&&!actor.EntryQuestSyncPending&&(actor.Town,actor.Area,actor.X,actor.Y)==location&&actor.Town!=WorldTreeStory.Town,"same ordinary source owner/location/day");
    var expected=Expected(enabled);
    var panels=frames.Where(f=>Key(f,0,108)).ToArray();
    Need(panels.Length==(emits?1:0)&&panels.All(f=>Wire.ZlibDecompress(f.AsSpan(16).ToArray()).SequenceEqual(expected)),"exact original portal visibility or suppressed repeat");
    Need(actor.LastActivityDisplay.SequenceEqual(expected),"source current actor cache");
    actualPulses.Add(panels.Length==0?null:Convert.ToHexString(Wire.ZlibDecompress(panels.Single().AsSpan(16).ToArray())));
    Need(!frames.Any(f=>Key(f,0,23)||Key(f,0,24)||Key(f,1,31)||Key(f,1,34)||Key(f,1,681)),"no travel, quest or reward request");
    Same(before,Capture());
}
try{
    using var peer=await Authenticate("closed-auth");
    await SelectAndReady(peer);
    int day=ServiceDay();var baseline=Capture();
    await Pulse(peer,"closed-pulse",false,false);
    Configure(true);
    await Pulse(peer,"enabled-pulse",true,true);
    await Pulse(peer,"repeat-pulse",true,false);
    Configure(false);
    await Pulse(peer,"reclosed-pulse",false,true);
    Configure(true);
    await Pulse(peer,"reopened-pulse",true,true);
    await Pulse(peer,"second-repeat-pulse",true,false);
    Configure(false);
    await Pulse(peer,"final-close-pulse",false,true);
    Need(ServiceDay()==day,"same original actual service day");Same(baseline,Capture());
    await Exit(peer);Need(online.Count==0,"all generated owner sockets retired");
    if(receiptMode){
        if(!OperatingSystem.IsLinux())throw new PlatformNotSupportedException("Private source receipt requires Linux");
        Need(actualPulses.Count==7&&ServiceDay()==day,"actual source pulse receipt same day");
        // Fixed public visibility bodies only, not the generated owner or location.
        // This file is a comparator observation, never an entitlement or admission.
        using var receipt=new FileStream(Path.Combine(dir,"world-tree-portal-receipt.json"),new FileStreamOptions{Mode=FileMode.CreateNew,Access=FileAccess.Write,Share=FileShare.None,UnixCreateMode=UnixFileMode.UserRead|UnixFileMode.UserWrite});
        JsonSerializer.Serialize(receipt,new{SourceCommit=Pin,RustCommit=Env("RUST_COMMIT"),Day=day,Portal=Event,
            ActualPulses=actualPulses,FactoryClosedReady=true,OperatorUpdates=4,NoPlayerWrite=true,OrdinaryLocationUnchanged=true,NoTownEntryTaskReward=true});
    }
    Console.WriteLine("CSHARP_WORLD_TREE_PORTAL_PASS real_auth=1 operator_updates=4 ready_pulses=7 n108_enabled=2 n108_closed=2 repeat_absent=3 portal=10003 ordinary_location_unchanged=true no_player_write=true no_town_entry_task_reward=true");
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

