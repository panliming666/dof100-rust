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

// Original source only. Real already-ready generated ordinary owner uses the
// original C1715 activity pulse after operator config change in disposable DB.
// Never send claims, enter an activity, seed Jar03, grant or consume fragments.
const BindingFlags Private=BindingFlags.Instance|BindingFlags.NonPublic;
const string Pin="fd72e69992bcdf9cf46257469944832420df8a28";
void Need(bool ok,string stage){if(!ok)throw new InvalidOperationException("Original BrokenJar pulse invariant: "+stage);}
Need(args.Length==1&&Environment.GetEnvironmentVariable("SOURCE_COMMIT")==Pin,"exact source/private directory");
Need(Regex.IsMatch(Environment.GetEnvironmentVariable("RUST_COMMIT")??"","^[0-9a-f]{40}$"),"exact native reference");
string Env(string key)=>Environment.GetEnvironmentVariable(key)??throw new InvalidOperationException("Generated fixture required");
string connection=Env("CN100_MYSQL_CONNECTION"),dbUser=Env("RUST_AUTH_TEST_USER");
var options=new MySqlConnectionStringBuilder(connection);
Need(Regex.IsMatch(dbUser,"^audit_[0-9a-f]{12}$")&&options.Server=="127.0.0.1"&&options.Port==33360&&options.UserID==dbUser&&Regex.IsMatch(options.Database,"^dnf100_jar_progress_pulse_source_[0-9]+$"),"isolated original MySQL");
var owner=Env("CN100_TEST_GAME_OWNER");var password=Env("CN100_TEST_GAME_PASSWORD");var mac=Env("CN100_TEST_GAME_MAC");
Need(Regex.IsMatch(owner,"^fixture_[0-9a-f]{12}$")&&Regex.IsMatch(password,"^[0-9a-f]{48}$")&&Regex.IsMatch(mac,"^[0-9a-f]{12}$"),"generated original owner");
var dir=Path.GetFullPath(args[0]);
Need(Directory.Exists(dir)&&Path.GetFileName(dir).StartsWith("jar-progress-pulse-")&&!Directory.Exists(Path.Combine(dir,"world")),"private new fixture directory");
var config=new AppConfig();CharStore.InitializeMySql(config);
var log=new FileLog(Path.Combine(dir,"log"));var store=new CharStore(config,log,Path.Combine(dir,"world"));
Need(store.Counts()==(0,0)&&store.CreateAccount(owner,password),"fresh original account");
byte grow=CharStore.NormalizeCareer(2,1);
Need(grow==1&&SkillBranches.HasBranch(2,grow),"ordinary original creation branch");
var role=store.CreateCharacter(owner,"碎片进度见证",2,0,grow)??throw new InvalidOperationException("Original ordinary creation denied");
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
const ushort JarEvent=143;
Need(!initial.MasterEnabled&&!initial.Events.Single(e=>e.Id==JarEvent).Enabled,"original factory master and event closed");
Need(!game.Activities.VisibleEventIds().Contains(JarEvent),"source visibility closed");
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
    Console.WriteLine("CSHARP_JAR_PROGRESS_PULSE_STAGE:"+label);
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

async Task SelectAndReady(Peer peer,string stage){
    Console.WriteLine("CSHARP_JAR_PROGRESS_PULSE_STAGE:"+stage);
    var select=await peer.Exchange(4,[0,0]);
    Need(select.Any(f=>Key(f,1,4)&&f[16]==1)&&select.Any(f=>Key(f,0,1)),"actual original own selection");
    var actor=Current();
    Need(actor.EntryQuestSyncPending&&!actor.ChannelReconnect&&!actor.ChannelEntryAreaPending,"actual Town entry before ready");
    var before=Capture();
    var ready=await peer.Exchange(1715,new byte[16]);
    actor=Current();
    Need(actor.BackpackInitSent&&!actor.EntryQuestSyncPending,"real Town ready completed");
    Need(!select.Concat(ready).Any(f=>Key(f,0,538)),"closed Jar progress absent");
    Need(!CharStore.GetInventory(actor.Selected!).Any(item=>item.ItemId==490026290),"no held seeded fragment");
    Same(before,Capture());
}
byte[] ZeroPanel(){
    using var data=new MemoryStream(41);using var writer=new BinaryWriter(data);
    writer.Write((byte)4);
    for(byte id=1;id<=4;id++){writer.Write(id);writer.Write(0);writer.Write((byte)0);writer.Write(0);}
    return data.ToArray();
}
var privatePulses=new List<object>();
async Task Pulse(Peer peer,string stage,bool visible,bool changed){
    Console.WriteLine("CSHARP_JAR_PROGRESS_PULSE_STAGE:"+stage);
    var actor=Current();
    Need(actor.BackpackInitSent&&!actor.EntryQuestSyncPending,"already ready current actor");
    var before=Capture();
    var sourceProfile=game.Activities.Read();
    var observed=DateTimeOffset.UtcNow;
    int serviceDay=(int)typeof(GameServer).GetMethod("FestivalDay",BindingFlags.Static|BindingFlags.NonPublic)!.Invoke(null,[observed])!;
    var sourceEntry=sourceProfile.Events.Single(e=>e.Id==JarEvent);
    int relativeDay=-1;
    bool active=sourceProfile.MasterEnabled&&ActivityControl.MayPeriod(sourceEntry,observed,out relativeDay);
    Need(!active||relativeDay>=0,"actual source observed current May period");
    var frames=await peer.Exchange(1715,new byte[16]);
    Need(frames.Any(f=>Key(f,1,1715)&&f[16]==1),"actual original ordinary pulse");
    Need(ReferenceEquals(Current(),actor)&&actor.BackpackInitSent&&!actor.EntryQuestSyncPending,"same ready current actor");
    var panels=frames.Where(f=>Key(f,0,538)).ToArray();
    if(visible)Need(panels.Length==1&&panels[0].AsSpan(16).SequenceEqual(ZeroPanel()),"exact original four zero progress rows");
    else Need(panels.Length==0,"no absent or duplicate Jar page");
    Need(frames.Any(f=>Key(f,0,108))==changed,"actual activity visibility pulse");
    Need(!frames.Any(f=>Key(f,1,614)),"no claims sent");
    Need(!CharStore.GetInventory(actor.Selected!).Any(item=>item.ItemId==490026290),"no held fragment after pulse");
    Same(before,Capture());
    var afterTime=DateTimeOffset.UtcNow;
    int afterDay=(int)typeof(GameServer).GetMethod("FestivalDay",BindingFlags.Static|BindingFlags.NonPublic)!.Invoke(null,[afterTime])!;
    int afterRelative=-1;
    bool stillActive=sourceProfile.MasterEnabled&&ActivityControl.MayPeriod(sourceEntry,afterTime,out afterRelative);
    Need(game.Activities.Read().Revision==sourceProfile.Revision&&serviceDay==afterDay&&active==stillActive&&relativeDay==afterRelative,
        "same actual source day period and config during ready pulse");
    privatePulses.Add(new{Label=stage,Profile=sourceProfile,ObservedMs=observed.ToUnixTimeMilliseconds(),ServiceDay=serviceDay,
        RelativeDay=relativeDay,Body=visible?panels[0][16..].Select(b=>(int)b).ToArray():null,NoWrite=true,NoFragment=true});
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
    Console.WriteLine("CSHARP_JAR_PROGRESS_PULSE_STAGE:"+(enabled?"operator-enable":"operator-close"));
    var before=Capture();
    var prior=game.Activities.Read();
    var original=prior.Events.Single(e=>e.Id==JarEvent);
    // Isolated source operator configuration only. Keep actual dates, use
    // normal source wall clock and eligibility, not a test timestamp.
    var updated=game.Activities.Update(prior.Revision,enabled,prior.Events.Select(e=>e with{Enabled=enabled&&e.Id==JarEvent}).ToArray());
    var actual=updated.Events.Single(e=>e.Id==JarEvent);
    Need(updated.Revision==prior.Revision+1&&updated.MasterEnabled==enabled&&actual.Enabled==enabled&&
        actual.StartUtc==original.StartUtc&&actual.EndUtc==original.EndUtc&&updated.Events.Where(e=>e.Enabled).All(e=>e.Id==JarEvent),"original operator settings only");
    var now=DateTimeOffset.UtcNow;
    Need(ActivityControl.MayPeriod(actual,now,out int day)==enabled&&(!enabled||day>=0),"actual original wall-clock MayPeriod eligibility");
    Need(game.Activities.VisibleEventIds().Contains(JarEvent)==enabled,"original event visibility");
    Same(before,Capture());
}
try{
    using(var peer=await Authenticate("closed-auth")){
        await SelectAndReady(peer,"closed-entry");
        await Pulse(peer,"closed-pulse",false,false);
        Configure(true);
        await Pulse(peer,"enabled-pulse",true,true);
        await Pulse(peer,"repeat-pulse",false,false);
        // The optional native-oracle receipt adds one genuine same-active
        // source operator revision. No visible-list change or new N538 is
        // permitted by ActivityPulse03 for an already shown current day.
        if(Environment.GetEnvironmentVariable("CSHARP_JAR_PROGRESS_PULSE_JSON")!=null){
            Configure(true);
            await Pulse(peer,"same-active-revision",false,false);
        }
        Configure(false);
        await Pulse(peer,"closed-again-pulse",false,true);
        Configure(true);
        await Pulse(peer,"reopened-pulse",true,true);
        Configure(false);
        await Pulse(peer,"final-close-pulse",false,true);
        await Exit(peer);
    }
    using(var closed=await Authenticate("fresh-closed-auth")){
        await SelectAndReady(closed,"fresh-closed-entry");
        await Exit(closed);
    }
    Need(online.Count==0,"all generated owner sockets retired");
    var receiptPath=Environment.GetEnvironmentVariable("CSHARP_JAR_PROGRESS_PULSE_JSON");
    if(receiptPath!=null){
        string expected=Path.Combine(dir,"jar-progress.json");
        Need(Path.GetFullPath(receiptPath)==expected&&!File.Exists(expected),"exclusive private source projection receipt");
        using var receipt=new FileStream(expected,FileMode.CreateNew,FileAccess.Write,FileShare.None);
        JsonSerializer.Serialize(receipt,new{SourceCommit=Pin,RustCommit=Env("RUST_COMMIT"),Scope="original-owned-jar-default-ready-read-only",
            ActualSourceTcp=true,AuthenticReadyOwner=true,RoleLevel=role.Level,Pulses=privatePulses});
    }
    Console.WriteLine(receiptPath==null?
        "CSHARP_JAR_PROGRESS_PULSE_PASS real_auth=2 source_operator_updates=4 ready_pulses=6 n538_exact=2 n538_absent=4 pulse_no_write=6 operator_no_player_write=4 no_claim_fragment_reward=true":
        "CSHARP_JAR_PROGRESS_PULSE_NATIVE_ORACLE_PASS real_auth=2 source_operator_updates=5 ready_pulses=7 n538_exact=2 n538_absent=5 same_active_revision_absent=1 pulse_no_write=7 operator_no_player_write=5 no_claim_fragment_reward=true");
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

