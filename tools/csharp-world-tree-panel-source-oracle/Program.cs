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
// changed only in this disposable fixture. Never request a claim, ring, material or progress.
const BindingFlags Private=BindingFlags.Instance|BindingFlags.NonPublic;
const string Pin="fd72e69992bcdf9cf46257469944832420df8a28";
void Need(bool ok,string stage){if(!ok)throw new InvalidOperationException("Original WorldTree panel invariant: "+stage);}
bool receiptOnly=args.Length==2&&args[1]=="--native-receipt";
Need((args.Length==1||receiptOnly)&&Environment.GetEnvironmentVariable("SOURCE_COMMIT")==Pin,"exact source/private directory");
var actualDigests=new List<string>();
Need(Regex.IsMatch(Environment.GetEnvironmentVariable("RUST_COMMIT")??"","^[0-9a-f]{40}$"),"exact native reference");
string Env(string key)=>Environment.GetEnvironmentVariable(key)??throw new InvalidOperationException("Generated fixture required");
string connection=Env("CN100_MYSQL_CONNECTION"),dbUser=Env("RUST_AUTH_TEST_USER");
var options=new MySqlConnectionStringBuilder(connection);
Need(Regex.IsMatch(dbUser,"^audit_[0-9a-f]{12}$")&&options.Server=="127.0.0.1"&&options.Port==33360&&options.UserID==dbUser&&Regex.IsMatch(options.Database,"^dnf100_world_tree_panel_source_[0-9]+$"),"isolated original MySQL");
var owner=Env("CN100_TEST_GAME_OWNER");var password=Env("CN100_TEST_GAME_PASSWORD");var mac=Env("CN100_TEST_GAME_MAC");
Need(Regex.IsMatch(owner,"^fixture_[0-9a-f]{12}$")&&Regex.IsMatch(password,"^[0-9a-f]{48}$")&&Regex.IsMatch(mac,"^[0-9a-f]{12}$"),"generated original owner");
var dir=Path.GetFullPath(args[0]);
Need(Directory.Exists(dir)&&Path.GetFileName(dir).StartsWith("world-tree-panel-")&&!Directory.Exists(Path.Combine(dir,"world")),"private new fixture directory");
var config=new AppConfig();CharStore.InitializeMySql(config);
var log=new FileLog(Path.Combine(dir,"log"));var store=new CharStore(config,log,Path.Combine(dir,"world"));
Need(store.Counts()==(0,0)&&store.CreateAccount(owner,password),"fresh original account");
byte grow=CharStore.NormalizeCareer(2,1);
Need(grow==1&&SkillBranches.HasBranch(2,grow),"ordinary original creation branch");
var role=store.CreateCharacter(owner,"世界树面板见证",2,0,grow)??throw new InvalidOperationException("Original ordinary creation denied");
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
const ushort Event=4182;
Need(!initial.MasterEnabled&&!initial.Events.Single(e=>e.Id==Event).Enabled&&!game.Activities.VisibleEventIds().Contains(Event),"original factory activity closed");
Need(FestivalRules.TreeMissions.Length==18&&FestivalRules.TreeMissions.Count(r=>r.Group=="daily")==4&&FestivalRules.TreeMissions.Count(r=>r.Group=="weekly")==4&&FestivalRules.TreeMissions.Count(r=>r.Group=="challenge")==10&&FestivalRules.TreeMissions.Select(r=>r.Group=="challenge"?8+r.Id:r.Id).OrderBy(n=>n).SequenceEqual(Enumerable.Range(0,18)),"fixed original progress row layout");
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
    Console.WriteLine("CSHARP_WORLD_TREE_PANEL_STAGE:"+label);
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



int DayNow()=>DateOnly.FromDateTime(DateTimeOffset.UtcNow.ToOffset(TimeSpan.FromHours(8)).DateTime.AddHours(-6)).DayNumber;
JsonNode? OwnTree(){
    byte[]? raw=store.ReadNativeDocument("auction-mailbox");
    return raw==null?null:JsonNode.Parse(raw)?["Festivals"]?[owner]?["Tree"]?.DeepClone();
}
byte[] Body(byte[] frame){
    Need(frame[15] is 0 or 1,"original frame encoding");
    return frame[15]==1?Wire.ZlibDecompress(frame[16..]):frame[16..];
}
async Task SelectClosed(Peer peer){
    Console.WriteLine("CSHARP_WORLD_TREE_PANEL_STAGE:closed-entry");
    // Actual normal entry while 4182 is CLOSED. The original active login
    // fact would be a write, so there is no subsequent active re-entry.
    Need(!game.Activities.VisibleEventIds().Contains(Event),"original event closed at actual login");
    var selection=await peer.Exchange(4,[0,0]);
    Need(selection.Any(f=>Key(f,1,4)&&f[16]==1)&&selection.Any(f=>Key(f,0,1)),"actual original selection");
    var actor=Current();
    Need(actor.EntryQuestSyncPending&&!actor.ChannelReconnect&&!actor.ChannelEntryAreaPending,"ordinary Town before ready");
    var before=Capture();
    var ready=await peer.Exchange(1715,new byte[16]);actor=Current();
    Need(actor.BackpackInitSent&&!actor.EntryQuestSyncPending,"real ordinary Town ready");
    Need(!selection.Concat(ready).Any(f=>Key(f,0,2163)),"closed default panel absent");
    Same(before,Capture());
}
void Configure(bool open){
    Console.WriteLine("CSHARP_WORLD_TREE_PANEL_STAGE:"+(open?"operator-enable":"operator-close"));
    var actor=Current();
    Need(actor.BackpackInitSent&&!actor.EntryQuestSyncPending,"actual existing ready owner before config");
    var before=Capture();var prior=game.Activities.Read();var tree=prior.Events.Single(e=>e.Id==Event);
    var changes=open?prior.Events.Select(e=>e with{Enabled=e.Id==Event}).ToArray():initial.Events;
    var next=game.Activities.Update(prior.Revision,open,changes);
    var actual=next.Events.Single(e=>e.Id==Event);
    Need(next.Revision==prior.Revision+1&&next.MasterEnabled==open&&actual.Enabled==open&&actual.StartUtc==tree.StartUtc&&actual.EndUtc==tree.EndUtc,"actual original operator update");
    if(open)Need(next.Events.Where(e=>e.Enabled).All(e=>e.Id==Event),"only original 4182 visible, not ring");
    Need(game.Activities.VisibleEventIds().Contains(Event)==open&&!game.Activities.VisibleEventIds().Contains((ushort)4181),"actual source visibility only");
    Same(before,Capture());
}
async Task Pulse(Peer peer,string stage,bool emit,int day,JsonNode? tree){
    Console.WriteLine("CSHARP_WORLD_TREE_PANEL_STAGE:"+stage);
    Need(DayNow()==day,"actual same service day");
    var before=Capture();var actor=Current();Need(actor.BackpackInitSent&&!actor.EntryQuestSyncPending,"same ready owner before heartbeat");
    var frames=await peer.Exchange(1715,new byte[16]);
    Need(frames.Any(f=>Key(f,1,1715)&&f[16]==1),"actual heartbeat acknowledgement");
    var panels=frames.Where(f=>Key(f,0,2163)).ToArray();
    if(emit) {
        Need(panels.Length==1&&Body(panels[0]).SequenceEqual(new byte[238]),"original 18 default progress rows plus points, no claim");
        Need(Convert.ToHexString(System.Security.Cryptography.SHA256.HashData(Body(panels[0]))).Equals("4be9668951428368983f9e78c4f352be61634b5aae887a12d0907b31c6d6babf",StringComparison.OrdinalIgnoreCase),"source exact default N2163 fixed digest");
        if(receiptOnly)actualDigests.Add(Convert.ToHexString(System.Security.Cryptography.SHA256.HashData(Body(panels[0]))).ToLowerInvariant());
    }
    else Need(panels.Length==0,"unchanged or closed panel absent");
    actor=Current();Need(actor.BackpackInitSent&&!actor.EntryQuestSyncPending&&DayNow()==day,"same actual owner/service day");
    Need(JsonNode.DeepEquals(tree,OwnTree()),"no persisted original Tree change");
    Same(before,Capture());
}
async Task Exit(Peer peer){
    Need(!game.Activities.VisibleEventIds().Contains(Event),"original event reclosed before normal exit");
    using var token=new CancellationTokenSource(TimeSpan.FromSeconds(20));
    await peer.Send(3,[0],token.Token);var ack=await peer.Read(token.Token);
    Need(Key(ack,1,3)&&ack.AsSpan(16).SequenceEqual(new byte[]{1,0,0,0,0}),"normal original exit");
    byte[] one=new byte[1];Need(await peer.Client.GetStream().ReadAsync(one,token.Token)==0,"normal socket closed");
    long retirement=Environment.TickCount64;
    while(online.ContainsKey(role.Id)&&Environment.TickCount64-retirement<5000)await Task.Delay(20);
    Need(online.Count==0,"normal owner retired");
}
try{
    using var peer=await Authenticate("closed-auth");
    await SelectClosed(peer);
    var tree=OwnTree();
    // A genuinely new owner and closed first login have no tree progress.
    Need(tree==null,"no persisted Tree book before visible read");
    int day=DayNow();
    Configure(true);
    await Pulse(peer,"enabled-heartbeat",true,day,tree);
    await Pulse(peer,"same-day-heartbeat",false,day,tree);
    Configure(false);
    await Pulse(peer,"reclosed-heartbeat",false,day,tree);
    await Exit(peer);
    if(receiptOnly){
        Need(actualDigests.Count==1&&DayNow()==day,"all current-day actual source panel receipts");
        using var output=new FileStream(Path.Combine(dir,"world-tree-panel-receipt.json"),FileMode.CreateNew,FileAccess.Write,FileShare.None);
        JsonSerializer.Serialize(output,new{SourceCommit=Pin,RustCommit=Env("RUST_COMMIT"),Day=day,Opcode=2163,Bytes=238,ActualDigests=actualDigests,Absent=2,NoPlayerWrite=true,NoActiveLoginOrGameplayOrClaim=true});
    }
    Console.WriteLine("CSHARP_WORLD_TREE_PANEL_PASS real_auth=1 original_operator_updates=2 closed_absent=2 enabled_n2163=true source_rows=18 points=0 same_day_suppressed=true no_player_write=true no_tree_book=true no_active_login_or_claim=true");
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

