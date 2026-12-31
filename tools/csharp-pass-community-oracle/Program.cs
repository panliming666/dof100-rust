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
using System.Security.Cryptography;

// Original source only: genuine generated ordinary current Town owner,
// isolated event2520 community unavailable stub. No community/progress,
// wallet, reward or original-state import; closed/malformed remain silent.
const BindingFlags Private=BindingFlags.Instance|BindingFlags.NonPublic;
const string Pin="fd72e69992bcdf9cf46257469944832420df8a28";
void Need(bool ok,string stage){if(!ok)throw new InvalidOperationException("Original pass community invariant: "+stage);}
Need(args.Length==1&&Environment.GetEnvironmentVariable("SOURCE_COMMIT")==Pin,"exact source/private directory");
Need(Regex.IsMatch(Environment.GetEnvironmentVariable("RUST_COMMIT")??"","^[0-9a-f]{40}$"),"exact native reference");
string Env(string key)=>Environment.GetEnvironmentVariable(key)??throw new InvalidOperationException("Generated fixture required");
string connection=Env("CN100_MYSQL_CONNECTION"),dbUser=Env("RUST_AUTH_TEST_USER");
var options=new MySqlConnectionStringBuilder(connection);
Need(Regex.IsMatch(dbUser,"^audit_[0-9a-f]{12}$")&&options.Server=="127.0.0.1"&&options.Port==33360&&options.UserID==dbUser&&Regex.IsMatch(options.Database,"^dnf100_pass_community_source_[0-9]+$"),"isolated original MySQL");
var owner=Env("CN100_TEST_GAME_OWNER");var password=Env("CN100_TEST_GAME_PASSWORD");var mac=Env("CN100_TEST_GAME_MAC");
Need(Regex.IsMatch(owner,"^fixture_[0-9a-f]{12}$")&&Regex.IsMatch(password,"^[0-9a-f]{48}$")&&Regex.IsMatch(mac,"^[0-9a-f]{12}$"),"generated original owner");
if(!OperatingSystem.IsLinux())throw new InvalidOperationException("Private fixture Linux only");
string suppliedTemp=Env("RUNNER_TEMP"),temp=Path.GetFullPath(suppliedTemp);
var dir=Path.GetFullPath(args[0]);var privateDir=new DirectoryInfo(dir);
Need(Path.IsPathFullyQualified(args[0])&&args[0]==dir&&Path.IsPathFullyQualified(suppliedTemp)&&suppliedTemp==temp&&
    Directory.Exists(temp)&&new DirectoryInfo(temp).LinkTarget==null&&privateDir.Exists&&privateDir.LinkTarget==null&&
    privateDir.Parent?.FullName==temp&&Regex.IsMatch(privateDir.Name,"^pass-community-[a-zA-Z0-9]{6}$")&&
    !Directory.Exists(Path.Combine(dir,"world")),"private new fixture directory");
Need((File.GetUnixFileMode(dir)&(UnixFileMode.GroupRead|UnixFileMode.GroupWrite|UnixFileMode.GroupExecute|UnixFileMode.OtherRead|UnixFileMode.OtherWrite|UnixFileMode.OtherExecute))==0,"private fixture directory");
var config=new AppConfig();CharStore.InitializeMySql(config);
var log=new FileLog(Path.Combine(dir,"log"));var store=new CharStore(config,log,Path.Combine(dir,"world"));
Need(store.Counts()==(0,0)&&store.CreateAccount(owner,password),"fresh original account");
byte grow=CharStore.NormalizeCareer(2,1);
Need(grow==1&&SkillBranches.HasBranch(2,grow),"ordinary original creation branch");
var role=store.CreateCharacter(owner,"战令社区证",2,0,grow)??throw new InvalidOperationException("Original ordinary creation denied");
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
const ushort PassEvent=2520;
Need(!initial.MasterEnabled&&!initial.Events.Single(e=>e.Id==PassEvent).Enabled,"original factory master and event closed");
Need(!game.Activities.VisibleEventIds().Contains(PassEvent),"source visibility closed");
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
    Console.WriteLine("CSHARP_PASS_COMMUNITY_STAGE:"+label);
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
    Console.WriteLine("CSHARP_PASS_COMMUNITY_STAGE:"+stage);
    var select=await peer.Exchange(4,[0,0]);
    Need(select.Any(f=>Key(f,1,4)&&f[16]==1)&&select.Any(f=>Key(f,0,1)),"actual original own selection");
    var actor=Current();
    Need(actor.EntryQuestSyncPending&&!actor.ChannelReconnect&&!actor.ChannelEntryAreaPending,"actual Town entry before ready");
    var ready=await peer.Exchange(1715,new byte[16]);
    Need(ready.Any(f=>Key(f,1,1715)&&f[16]==1),"original successful ready heartbeat");
    actor=Current();
    Need(actor.BackpackInitSent&&!actor.EntryQuestSyncPending,"real Town ready completed");
    Need(actor.Account==owner&&actor.Selected?.Id==role.Id,"same authentic ready owner");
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
    Console.WriteLine("CSHARP_PASS_COMMUNITY_STAGE:"+(enabled?"operator-enable":"operator-close"));
    var before=Capture();
    var prior=game.Activities.Read();
    var original=prior.Events.Single(e=>e.Id==PassEvent);
    var updated=game.Activities.Update(prior.Revision,enabled,prior.Events.Select(e=>e with{Enabled=enabled&&e.Id==PassEvent}).ToArray());
    var actual=updated.Events.Single(e=>e.Id==PassEvent);
    Need(updated.Revision==prior.Revision+1&&updated.MasterEnabled==enabled&&actual.Enabled==enabled&&
        actual.StartUtc==null&&actual.EndUtc==null&&original.StartUtc==null&&original.EndUtc==null&&updated.Events.Any(e=>e.Id==2403&&!e.Enabled)&&updated.Events.Where(e=>e.Enabled).All(e=>e.Id==PassEvent),"original isolated operator config only");
    Need(game.Activities.VisibleEventIds().Contains(PassEvent)==enabled,"actual original catalog visibility");
    Same(before,Capture());
}
// Only exact original community response sequence. No identity or raw
// payload can leave this fixture. Original active C4/login remains excluded.
var receipts=new List<object>();
void Check(string label,byte[][] frames,params (byte Class,ushort Opcode,byte[] Body)[] expected){
    Need(Current().BackpackInitSent&&!Current().EntryQuestSyncPending,"same actual ready current owner");
    var actual=frames.Where(f=>Key(f,1,1772)||Key(f,0,1863)).ToArray();
    Need(actual.Length==expected.Length,"exact community response count");
    for(int i=0;i<expected.Length;i++){
        var e=expected[i];var f=actual[i];
        Need(Key(f,e.Class,e.Opcode)&&f[15]==0&&f.AsSpan(16).SequenceEqual(e.Body),"exact community response order/body");
    }
    // Any actual unrelated pass projection would exceed this source scope.
    Need(!frames.Any(f=>f[0]==0&&Op(f) is 1850 or 1851 or 1852),"no battlepass projection");
    receipts.Add(new{Case=label,Frames=actual.Select(f=>new{Class=f[0],Opcode=Op(f),Length=f.Length-16,Sha256=Convert.ToHexString(SHA256.HashData(f.AsSpan(16))).ToLowerInvariant()}).ToArray()});
}
int ServiceDay()=>DateOnly.FromDateTime(DateTimeOffset.UtcNow.ToOffset(TimeSpan.FromHours(8)).DateTime.AddHours(-6)).DayNumber;
string? receipt=Environment.GetEnvironmentVariable("A017_SOURCE_RECEIPT");
int day=ServiceDay();
try{
    Configure(false);
    using(var peer=await Authenticate("first-auth")){
        await SelectAndReady(peer,"closed-entry");
        var baseline=Capture();
        Check("closed-default",await peer.Exchange(1772,[2,0]));Same(baseline,Capture());
        Configure(true);
        Need(ServiceDay()==day&&Current().BackpackInitSent&&!Current().EntryQuestSyncPending,"same current owner/day after isolated enable");
        var active=Capture();Same(baseline,active);
        Check("active-default",await peer.Exchange(1772,[2,0]),(0,1863,new byte[8]),(1,1772,new byte[]{1}));Same(active,Capture());
        Check("active-wrong",await peer.Exchange(1772,[2,1]),(1,1772,new byte[]{0,20,0}));Same(active,Capture());
        Check("active-short",await peer.Exchange(1772,[2]));Same(active,Capture());
        Check("active-long",await peer.Exchange(1772,[2,0,0]));Same(active,Capture());
        Check("active-repeat",await peer.Exchange(1772,[2,0]),(0,1863,new byte[8]),(1,1772,new byte[]{1}));Same(active,Capture());
        Configure(false);
        Check("reclosed-default",await peer.Exchange(1772,[2,0]));Same(active,Capture());
        Need(ServiceDay()==day,"same actual service day");
        await Exit(peer);
    }
    using(var fresh=await Authenticate("fresh-auth")){
        await SelectAndReady(fresh,"fresh-closed-entry");
        var before=Capture();
        Check("fresh-closed",await fresh.Exchange(1772,[2,0]));Same(before,Capture());
        Need(ServiceDay()==day,"same actual service day");
        await Exit(fresh);
    }
    Need(online.Count==0&&receipts.Count==8,"generated owner retired and exact cases");
    if(receipt is not null){
        Need(Path.IsPathFullyQualified(receipt)&&Path.GetFullPath(receipt)==receipt&&receipt==Path.Combine(dir,"a017-source-receipt.json")&&privateDir.LinkTarget==null,"private receipt path only");
        Need((File.GetUnixFileMode(dir)&(UnixFileMode.GroupRead|UnixFileMode.GroupWrite|UnixFileMode.GroupExecute|UnixFileMode.OtherRead|UnixFileMode.OtherWrite|UnixFileMode.OtherExecute))==0,"private receipt directory");
        byte[] bytes=JsonSerializer.SerializeToUtf8Bytes(new{Schema=1,SourceCommit=Pin,RustCommit=Env("RUST_COMMIT"),ServiceDay=day,ActualOwnCases=8,NoPhysicalImport=true,Cases=receipts});
        Need(bytes.Length>0&&bytes.Length<=32768,"bounded source digest receipt");
        using var output=new FileStream(receipt,new FileStreamOptions{Mode=FileMode.CreateNew,Access=FileAccess.Write,UnixCreateMode=UnixFileMode.UserRead|UnixFileMode.UserWrite});
        output.Write(bytes);
    }
    Console.WriteLine("CSHARP_A017_PASS_COMMUNITY_PASS actual_auth=2 own_cases=8 active_default=2 active_wrong=1 malformed=2 closed=3 no_progress_community_wallet_reward=true");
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
