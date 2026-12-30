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
// changed only in this disposable fixture. True ordinary generated current owner; only original negative C16 source gate. No fake region, registration, quest, assets, or admission.
const BindingFlags Private=BindingFlags.Instance|BindingFlags.NonPublic;
const string Pin="fd72e69992bcdf9cf46257469944832420df8a28";
void Need(bool ok,string stage){if(!ok)throw new InvalidOperationException("Original growth source gate denial invariant: "+stage);}
bool receiptOnly=args.Length==2&&args[1]=="--native-receipt";
Need((args.Length==1||receiptOnly)&&Environment.GetEnvironmentVariable("SOURCE_COMMIT")==Pin,"exact source/private directory");
Need(Regex.IsMatch(Environment.GetEnvironmentVariable("RUST_COMMIT")??"","^[0-9a-f]{40}$"),"exact native reference");
string Env(string key)=>Environment.GetEnvironmentVariable(key)??throw new InvalidOperationException("Generated fixture required");
string connection=Env("CN100_MYSQL_CONNECTION"),dbUser=Env("RUST_AUTH_TEST_USER");
var options=new MySqlConnectionStringBuilder(connection);
Need(Regex.IsMatch(dbUser,"^audit_[0-9a-f]{12}$")&&options.Server=="127.0.0.1"&&options.Port==33360&&options.UserID==dbUser&&Regex.IsMatch(options.Database,"^dnf100_growth_gate_denial_source_[0-9]+$"),"isolated original MySQL");
var owner=Env("CN100_TEST_GAME_OWNER");var password=Env("CN100_TEST_GAME_PASSWORD");var mac=Env("CN100_TEST_GAME_MAC");
Need(Regex.IsMatch(owner,"^fixture_[0-9a-f]{12}$")&&Regex.IsMatch(password,"^[0-9a-f]{48}$")&&Regex.IsMatch(mac,"^[0-9a-f]{12}$"),"generated original owner");
var dir=Path.GetFullPath(args[0]);
Need(Directory.Exists(dir)&&Path.GetFileName(dir).StartsWith("growth-gate-denial-")&&!Directory.Exists(Path.Combine(dir,"world")),"private new fixture directory");
Encoding.RegisterProvider(CodePagesEncodingProvider.Instance);
var config=new AppConfig();CharStore.InitializeMySql(config);
var log=new FileLog(Path.Combine(dir,"log"));var store=new CharStore(config,log,Path.Combine(dir,"world"));
Need(store.Counts()==(0,0)&&store.CreateAccount(owner,password),"fresh original account");
byte grow=CharStore.NormalizeCareer(2,1);
Need(grow==1&&SkillBranches.HasBranch(2,grow),"ordinary original creation branch");
var role=store.CreateCharacter(owner,"成长门槛见证",2,0,grow)??throw new InvalidOperationException("Original ordinary creation denied");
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
const ushort Event=2107;
const uint Dungeon=400002101;
Need(!initial.MasterEnabled&&!initial.Events.Single(e=>e.Id==Event).Enabled&&!game.Activities.VisibleEventIds().Contains((ushort)368),"original factory growth closed");
Need(GrowthCommand.IsDungeon(Dungeon)&&GrowthDungeons.Rules.TryGetValue(Dungeon,out var originalRule)&&originalRule.Fame==5000&&originalRule.DailyLimit==10,"fixed original growth target");
var gameLoop=game.RunAsync(listener,stop.Token);
var online=(ConcurrentDictionary<int,GameSession>)typeof(GameServer).GetField("_online",Private)!.GetValue(game)!;
static ushort Op(byte[] f)=>BinaryPrimitives.ReadUInt16LittleEndian(f.AsSpan(1));
static bool Key(byte[] f,byte c,ushort op)=>f[0]==c&&Op(f)==op;
void Same(JsonNode before,JsonNode after)=>Need(JsonNode.DeepEquals(before,after),"read-only panel durable state");
GameSession Current(){
    Need(online.Count==1&&online.TryGetValue(role.Id,out _),"only one original generated online owner");
    var actor=online[role.Id];
    Need(actor.Account==owner&&actor.Selected?.Id==role.Id&&actor.Authed&&actor.Phase=="Town"&&actor.IsLoopback&&actor.PartyId==0&&actor.SpecialRunKind==0&&(bool)typeof(GameServer).GetMethod("CurrentPlayer",Private)!.Invoke(game,[actor])!,"actual current same owner");
    return actor;
}
async Task<Peer> Connect(){var peer=new Peer();await peer.Client.ConnectAsync((IPEndPoint)listener.LocalEndpoint);using var timeout=new CancellationTokenSource(TimeSpan.FromSeconds(20));if(!Key(await peer.Read(timeout.Token),1,1))throw new InvalidOperationException("Original connection greeting required");return peer;}
async Task<Peer> Authenticate(string label){
    Console.WriteLine("CSHARP_GROWTH_GATE_DENIAL_STAGE:"+label);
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
    Console.WriteLine("CSHARP_GROWTH_GATE_DENIAL_STAGE:closed-entry");
    var select=await peer.Exchange(4,[0,0]);
    Need(select.Any(f=>Key(f,1,4)&&f[16]==1)&&select.Any(f=>Key(f,0,1)),"actual original own selection");
    var actor=Current();
    Need(actor.EntryQuestSyncPending&&!actor.ChannelReconnect&&!actor.ChannelEntryAreaPending,"actual Town entry before ready");
    var before=Capture();
    await peer.Exchange(1715,new byte[16]);actor=Current();
    Need(actor.BackpackInitSent&&!actor.EntryQuestSyncPending&&actor.Selected!.Level==1&&actor.Town!=GrowthCommand.Town&&actor.GrowthRun==null,"real ordinary unqualified selected owner in original Town");
    Need(!CharStore.GetCompletedQuests(actor.Selected!).Contains(8895u)&&!CharStore.GetAcceptedQuests(actor.Selected!).Contains(8895u)&&store.GetBladeSong(owner,role.Id).CharId!=role.Id,"no activity qualification, quest or registration seeded");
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
void Configure(bool enabled){
    Console.WriteLine("CSHARP_GROWTH_GATE_DENIAL_STAGE:"+(enabled?"operator-enable":"operator-close"));
    var before=Capture();var prior=game.Activities.Read();var original=prior.Events.Single(e=>e.Id==Event);
    var updated=game.Activities.Update(prior.Revision,enabled,prior.Events.Select(e=>e with{Enabled=e.Id==Event&&enabled}).ToArray());
    var actual=updated.Events.Single(e=>e.Id==Event);
    Need(updated.Revision==prior.Revision+1&&updated.MasterEnabled==enabled&&actual.Enabled==enabled&&actual.StartUtc==original.StartUtc&&actual.EndUtc==original.EndUtc&&updated.Events.Where(e=>e.Enabled).All(e=>e.Id==Event),"isolated existing operator settings only");
    var visible=game.Activities.VisibleEventIds();
    Need(visible.Contains((ushort)368)==enabled&&visible.Contains((ushort)851)==enabled,"actual source growth alias visibility");
    Same(before,Capture());
}
byte[] Feedback(string text,byte mode){var raw=Encoding.GetEncoding(54936).GetBytes(text);var body=new byte[5+raw.Length];body[0]=mode;BinaryPrimitives.WriteInt32LittleEndian(body.AsSpan(1),raw.Length);raw.CopyTo(body,5);return body;}
var actualCases=new List<object>();
async Task Denied(Peer peer,string stage,bool enabled){
    Console.WriteLine("CSHARP_GROWTH_GATE_DENIAL_STAGE:"+stage);
    var actor=Current();
    var row=actor.Selected!;
    Need(actor.BackpackInitSent&&!actor.EntryQuestSyncPending&&actor.Town!=GrowthCommand.Town&&row.Level==1&&actor.GrowthRun==null&&!CharStore.GetCompletedQuests(row).Contains(8895u),"true original ordinary current unqualified actor");
    Need(game.Activities.VisibleEventIds().Contains((ushort)368)==enabled,"actual source operator state");
    var before=Capture();var location=(actor.Town,actor.Area,actor.X,actor.Y,actor.Dir,actor.DungeonId,actor.MapId);
    var body=new byte[5];BinaryPrimitives.WriteUInt32LittleEndian(body,Dungeon);
    var frames=await peer.Exchange(16,body);
    Need(ReferenceEquals(Current(),actor)&&actor.Selected?.Id==row.Id&&actor.Phase=="Town"&&actor.GrowthRun==null&&!actor.SettlementStarted&&(actor.Town,actor.Area,actor.X,actor.Y,actor.Dir,actor.DungeonId,actor.MapId)==location,"no original run, movement or qualification");
    var ack=frames.Where(f=>Key(f,1,16)).ToArray();
    Need(ack.Length==1&&ack[0].AsSpan(16).SequenceEqual(Packets.Fail(20)),"exact original failure ack");
    string hint=enabled?"成长加速 · 达到 100 级后，在赛丽亚房间与教官百鬼对话，再到成长支援司令部的地下城大厅进入。":"成长加速 · 活动当前未开启。";
    var messages=frames.Where(f=>Key(f,0,488)).ToArray();
    Need(messages.Length==2&&messages[0].AsSpan(16).SequenceEqual(Feedback(hint,2))&&messages[1].AsSpan(16).SequenceEqual(Feedback(hint,3))&&Array.IndexOf(frames,ack[0])<Array.IndexOf(frames,messages[0]),"actual original private exact two source denial feedbacks");
    Need(!frames.Any(f=>Key(f,0,14)||Key(f,0,29)||Key(f,0,31)||Key(f,0,34)||Key(f,0,35)||Key(f,0,99)||Key(f,1,46)),"no source entry, debit, combat or reward notice");
    Same(before,Capture());
    actualCases.Add(new{Enabled=enabled,Request=Convert.ToHexString(body),Level=row.Level,Job=row.Job,Grow=CharStore.GetGrowType(row),
        AckClass=ack[0][0],AckOpcode=BinaryPrimitives.ReadUInt16LittleEndian(ack[0].AsSpan(1)),Ack=Convert.ToHexString(ack[0].AsSpan(16)),
        FeedbackCount=messages.Length,Detail=Convert.ToHexString(messages[0].AsSpan(16)),Summary=Convert.ToHexString(messages[1].AsSpan(16)),
        NoPlayerWrite=true,NoEntryCardReward=true});
}
try{
    using var peer=await Authenticate("closed-auth");
    await SelectAndReady(peer);var baseline=Capture();
    await Denied(peer,"closed-reject",false);
    Configure(true);
    await Denied(peer,"enabled-unqualified-reject",true);
    await Denied(peer,"enabled-repeat-reject",true);
    Configure(false);await Denied(peer,"reclosed-reject",false);
    Same(baseline,Capture());await Exit(peer);Need(online.Count==0,"actual owner retired");
    if(receiptOnly){
        Need(actualCases.Count==4,"actual four original case observations");
        using var output=new FileStream(Path.Combine(dir,"growth-gate-denial-receipt.json"),FileMode.CreateNew,FileAccess.Write,FileShare.None);
        JsonSerializer.Serialize(output,new{SourceCommit=Pin,RustCommit=Env("RUST_COMMIT"),Cases=actualCases,ActualCaseCount=actualCases.Count,NoPlayerWrite=true,NoEntryCardReward=true});
    }
    Console.WriteLine("CSHARP_GROWTH_GATE_DENIAL_PASS real_auth=1 C16_denials=4 closed_feedback=2 unqualified_feedback=2 owner_private_feedback=4 no_player_write=true no_entry_card_reward=true");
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

