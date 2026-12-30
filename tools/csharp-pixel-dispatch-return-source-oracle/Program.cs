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

// Original source only: real ordinary generated current owner enters the
// canonical Pixel window, actually dispatches one original displayed default
// unlocked hero to an allowed ordinary non-boss route and returns it normally.
// No battle, claim, hero seed, building, purchase, asset adjustment or reward.
const BindingFlags Private=BindingFlags.Instance|BindingFlags.NonPublic;
const string Pin="fd72e69992bcdf9cf46257469944832420df8a28";
void Need(bool ok,string stage){if(!ok){Console.Error.WriteLine("CSHARP_PIXEL_DISPATCH_RETURN_CHECK:"+stage);throw new InvalidOperationException("Original Pixel dispatch return invariant: "+stage);}}
bool repeatedReloginOnly=args.Length==2&&args[1]=="--repeated-active-relogin";
bool gearRefusalOnly=args.Length==2&&args[1]=="--gear-no-input-refusal";
Need((args.Length==1||repeatedReloginOnly||gearRefusalOnly)&&Environment.GetEnvironmentVariable("SOURCE_COMMIT")==Pin,"exact source/private directory");
Need(Regex.IsMatch(Environment.GetEnvironmentVariable("RUST_COMMIT")??"","^[0-9a-f]{40}$"),"exact native reference");
string Env(string key)=>Environment.GetEnvironmentVariable(key)??throw new InvalidOperationException("Generated fixture required");
string connection=Env("CN100_MYSQL_CONNECTION"),dbUser=Env("RUST_AUTH_TEST_USER");
string? reloginMode=Environment.GetEnvironmentVariable("PIXEL_ACTIVE_RELOGIN_ONLY");
Need(reloginMode is null or "1","explicit optional original relogin mode");
Need(!repeatedReloginOnly||reloginMode is null,"repeat recovery separate from historical active relogin");
bool reloginOnly=reloginMode=="1"||repeatedReloginOnly;
Need(!gearRefusalOnly||!reloginOnly,"gear refusal is separate from original relogin modes");
string? receiptMode=Environment.GetEnvironmentVariable("PIXEL_ACTIVE_RELOGIN_RECEIPT");
Need(receiptMode is null or "1","explicit optional private receipt");
bool writeReceipt=receiptMode=="1";
Need(!writeReceipt||reloginOnly&&!repeatedReloginOnly,"receipt only historical original relogin proof");
var options=new MySqlConnectionStringBuilder(connection);
Need(Regex.IsMatch(dbUser,"^audit_[0-9a-f]{12}$")&&options.Server=="127.0.0.1"&&options.Port==33360&&options.UserID==dbUser&&Regex.IsMatch(options.Database,gearRefusalOnly?"^dnf100_pixel_gear_refusal_source_[0-9]+$":repeatedReloginOnly?"^dnf100_pixel_repeat_relogin_source_[0-9]+$":reloginOnly?"^dnf100_pixel_active_relogin_source_[0-9]+$":"^dnf100_pixel_dispatch_return_source_[0-9]+$"),"isolated original MySQL");
var owner=Env("CN100_TEST_GAME_OWNER");var password=Env("CN100_TEST_GAME_PASSWORD");var mac=Env("CN100_TEST_GAME_MAC");
Need(Regex.IsMatch(owner,"^fixture_[0-9a-f]{12}$")&&Regex.IsMatch(password,"^[0-9a-f]{48}$")&&Regex.IsMatch(mac,"^[0-9a-f]{12}$"),"generated original owner");
var dir=Path.GetFullPath(args[0]);
Need(Directory.Exists(dir)&&Path.GetFileName(dir).StartsWith(gearRefusalOnly?"pixel-gear-refusal-source-":repeatedReloginOnly?"pixel-repeat-relogin-source-":reloginOnly?"pixel-active-relogin-source-":"pixel-dispatch-return-source-")&&!Directory.Exists(Path.Combine(dir,"world")),"private new fixture directory");
if(writeReceipt||repeatedReloginOnly||gearRefusalOnly){
    if(!OperatingSystem.IsLinux())throw new PlatformNotSupportedException("private receipt requires Linux");
    string root=Env("RUNNER_TEMP");
    Need(OperatingSystem.IsLinux()&&Path.IsPathFullyQualified(root)&&Path.GetFullPath(root)==root&&Directory.Exists(root),"original private receipt root");
    Need(Path.IsPathFullyQualified(args[0])&&args[0]==dir&&Path.GetDirectoryName(dir)==root&&
         Regex.IsMatch(Path.GetFileName(dir),gearRefusalOnly?"^pixel-gear-refusal-source-[A-Za-z0-9]{6}$":repeatedReloginOnly?"^pixel-repeat-relogin-source-[A-Za-z0-9]{6}$":"^pixel-active-relogin-source-[A-Za-z0-9]{6}$"),"original private direct generated directory");
    Need((File.GetAttributes(root)&FileAttributes.ReparsePoint)==0&&(File.GetAttributes(dir)&FileAttributes.ReparsePoint)==0&&
         File.GetUnixFileMode(dir)==(UnixFileMode.UserRead|UnixFileMode.UserWrite|UnixFileMode.UserExecute),"original private nonlinked dir");
}
var receiptCases=new List<object>();
void RecordReceipt(string label,byte[][] frames,bool panelsOnly=false){
    if(!writeReceipt)return;
    var observed=frames.Where(f=>Key(f,0,1940)||(!panelsOnly&&Key(f,1,681))).ToArray();
    receiptCases.Add(new{Case=label,Frames=observed.Select(f=>new{
       Category=f[0],Opcode=Op(f),BodyLength=f.Length-16,
       Sha256=Convert.ToHexString(SHA256.HashData(f.AsSpan(16))).ToLowerInvariant()
    }).ToArray()});
}
void SaveReceipt(int day){
    if(!writeReceipt)return;
    if(!OperatingSystem.IsLinux())throw new PlatformNotSupportedException("private receipt requires Linux");
    Need(ActualDay()==day&&receiptCases.Count==8,"actual original complete same-day receipt phases");
    var path=Path.Combine(dir,"pixel-active-relogin-receipt.json");
    var data=JsonSerializer.SerializeToUtf8Bytes(new{
        SourceCommit=Pin,RustCommit=Env("RUST_COMMIT"),ServiceDay=day,
        Scope="A095 original first own dispatch and fresh projected return only",Cases=receiptCases
    });
    Need(data.Length<=8192,"bounded private receipt");
    using var receipt=new FileStream(path,new FileStreamOptions{Mode=FileMode.CreateNew,Access=FileAccess.Write,Share=FileShare.None,
        UnixCreateMode=UnixFileMode.UserRead|UnixFileMode.UserWrite});
    receipt.Write(data);
}
var config=new AppConfig();CharStore.InitializeMySql(config);
var log=new FileLog(Path.Combine(dir,"log"));var store=new CharStore(config,log,Path.Combine(dir,"world"));
Need(store.Counts()==(0,0)&&store.CreateAccount(owner,password),"fresh original account");
byte grow=CharStore.NormalizeCareer(2,1);
Need(grow==1&&SkillBranches.HasBranch(2,grow),"ordinary original creation branch");
var role=store.CreateCharacter(owner,"像素派遣见证",2,0,grow)??throw new InvalidOperationException("Original ordinary creation denied");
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
const ushort PixelEvent=601;
Need(!initial.MasterEnabled&&!initial.Events.Single(e=>e.Id==PixelEvent).Enabled,"original factory master and event closed");
Need(!game.Activities.VisibleEventIds().Contains(PixelEvent),"source visibility closed");
var gameLoop=game.RunAsync(listener,stop.Token);
var online=(ConcurrentDictionary<int,GameSession>)typeof(GameServer).GetField("_online",Private)!.GetValue(game)!;
static ushort Op(byte[] f)=>BinaryPrimitives.ReadUInt16LittleEndian(f.AsSpan(1));
static bool Key(byte[] f,byte c,ushort op)=>f[0]==c&&Op(f)==op;
void Same(JsonNode before,JsonNode after)=>Need(JsonNode.DeepEquals(before,after),"read-only panel durable state");
GameSession Current(){
    Need(online.Count==1&&online.TryGetValue(role.Id,out _),"only one original generated online owner");
    var actor=online[role.Id];
    Need(actor.Account==owner&&actor.Selected?.Id==role.Id&&actor.Selected.AccountId==owner&&actor.Authed&&actor.Phase=="Town"&&actor.IsLoopback&&actor.PartyId==0&&actor.SpecialRunKind==0&&(bool)typeof(GameServer).GetMethod("CurrentPlayer",Private)!.Invoke(game,[actor])!,"actual current same owner");
    if(repeatedReloginOnly||gearRefusalOnly)Need(actor.Town==38&&actor.Area==1,"actual ordinary source owner in Seria");
    return actor;
}
async Task<Peer> Connect(){var peer=new Peer();await peer.Client.ConnectAsync((IPEndPoint)listener.LocalEndpoint);using var timeout=new CancellationTokenSource(TimeSpan.FromSeconds(20));if(!Key(await peer.Read(timeout.Token),1,1))throw new InvalidOperationException("Original connection greeting required");return peer;}
async Task<Peer> Authenticate(string label){
    Console.WriteLine("CSHARP_PIXEL_DISPATCH_RETURN_STAGE:"+label);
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

async Task SelectAndReady(Peer peer,string stage,bool enabled=false, int pixelStage=0){
    Console.WriteLine("CSHARP_PIXEL_DISPATCH_RETURN_STAGE:"+stage);
    var select=await peer.Exchange(4,[0,0]);
    Need(select.Any(f=>Key(f,1,4)&&f[16]==1)&&select.Any(f=>Key(f,0,1)),"actual original own selection");
    var actor=Current();
    Need(actor.EntryQuestSyncPending&&!actor.ChannelReconnect&&!actor.ChannelEntryAreaPending,"actual Town entry before ready");
    var before=Capture();
    var ready=await peer.Exchange(1715,new byte[16]);
    actor=Current();
    Need(actor.BackpackInitSent&&!actor.EntryQuestSyncPending,"real Town ready completed");
    if(repeatedReloginOnly||gearRefusalOnly)Need(!select.Concat(ready).Any(f=>Key(f,0,1941)),"no original visitor during actual repeated recovery selection");
    var panels=select.Concat(ready).Where(f=>Key(f,0,1940)).ToArray();
    if(enabled)Need(panels.Length>=1&&panels.All(f=>f.AsSpan(16).SequenceEqual(PixelView(pixelStage))),"actual original selected owner's canonical Pixel view");
    else Need(panels.Length==0,"closed pixel view absent");
    Same(before,Capture());
    if(enabled&&stage=="fresh-enabled-entry"&&reloginOnly){
        RecordReceipt("fresh-c4-projection",select,true);
        RecordReceipt("fresh-ready-projection",ready,true);
    }
}
int ActualDay(){
    var now=DateTimeOffset.UtcNow;
    int day=(int)typeof(GameServer).GetMethod("FestivalDay",BindingFlags.Static|BindingFlags.NonPublic)!.Invoke(null,[now])!;
    Need(day==DateOnly.FromDateTime(now.ToOffset(TimeSpan.FromHours(8)).DateTime.AddHours(-6)).DayNumber&&day>0,"actual original wall-clock day");
    return day;
}
const int Hero=10000, Route=100;
byte[] PixelView(int stage){
    Need(stage is >=0 and <=4,"fixed original dispatch stage");
    var homes=FestivalRules.PixelBuildings;
    Need(homes.Length==7&&FestivalRules.PixelGold==500&&FestivalRules.PixelMaxFatigue==156,"original canonical town defaults");
    var people=FestivalRules.PixelPeople;
    var unlocked=Enumerable.Range(10000,16).Where(id=>Enumerable.Range(0,people.Length/3).Any(i=>
        people[3*i]==id&&homes.Any(h=>h[0]==people[3*i+1]&&h[3]>=people[3*i+2]))).ToArray();
    Need(unlocked.SequenceEqual(new[]{10000,10001,10002,10003}),"original four initial display-only heroes");
    var data=new byte[0x34ec];data[0]=1;
    void Put(int at,int value)=>BinaryPrimitives.WriteInt32LittleEndian(data.AsSpan(at,4),value);
    void Coord(int at,int value)=>BinaryPrimitives.WriteInt16LittleEndian(data.AsSpan(at,2),(short)value);
    Put(8,500);Put(0xc,homes.Length);
    for(int i=0;i<homes.Length;i++){int p=0x10+12*i;Put(p,homes[i][0]);Coord(p+4,homes[i][1]);Coord(p+6,homes[i][2]);data[p+8]=(byte)homes[i][3];}
    Put(0xe20,unlocked.Length);
    for(int i=0;i<unlocked.Length;i++){
        int p=0xe24+80*i;Put(p,unlocked[i]);Put(p+4,1);Put(p+12,156);Put(p+32,1000);
        if(unlocked[i]==Hero&&stage is 2 or 3)Put(p+28,Route);
    }
    Put(0x1324,1);Put(0x1328,10);Put(0x132c,10);
    if(stage>=1){Put(0x343c,1);for(int i=0;i<3;i++)Put(0x345c+8*i,1);}
    if(stage>=2)Put(0x343c+8,1);
    return data;
}
async Task Pulse(Peer peer,string stage,bool visible,bool changed,int pixelStage=0){
    Console.WriteLine("CSHARP_PIXEL_DISPATCH_RETURN_STAGE:"+stage);
    var actor=Current();Need(actor.BackpackInitSent&&!actor.EntryQuestSyncPending,"already ready current actor");
    var before=Capture();var frames=await peer.Exchange(1715,new byte[16]);
    Need(frames.Any(f=>Key(f,1,1715)&&f[16]==1),"actual source current pulse");
    Need(ReferenceEquals(Current(),actor)&&actor.BackpackInitSent&&!actor.EntryQuestSyncPending,"same ready actor");
    var panels=frames.Where(f=>Key(f,0,1940)).ToArray();
    if(visible)Need(panels.Length==1&&panels[0].AsSpan(16).SequenceEqual(PixelView(pixelStage)),"exact original owner window prior or persisted entry");
    else Need(panels.Length==0,"no absent or duplicate pixel window");
    Need(frames.Any(f=>Key(f,0,108))==changed,"actual source visibility change");
    if(repeatedReloginOnly||gearRefusalOnly)Need(!frames.Any(f=>Key(f,0,1941)),"no original visitor during recovery or gear refusal pulse");
    Same(before,Capture());
    if(stage=="enabled-prior-view")RecordReceipt(stage,frames,true);
}
async Task<JsonNode> ReadExactSource(string method, params object[] args){
    // Read-only original source routine after the current owner has passed
    // actual wire admission. Source runtime observation is solely for exact
    // assertion; no private fields are assigned or used to create facts.
    var task=(Task)typeof(GameServer).GetMethod(method,Private)!.Invoke(game,args)!;
    await task;var value=task.GetType().GetProperty("Result")!.GetValue(task)??throw new InvalidOperationException("Current source read missing");
    return JsonSerializer.SerializeToNode(value,value.GetType())!;
}
JsonNode? Doc(JsonNode snapshot)=>snapshot["Documents"]!.AsArray().SingleOrDefault(d=>d!["Key"]!.GetValue<string>()=="auction-mailbox");
JsonNode Payload(JsonNode doc)=>JsonNode.Parse(doc["Raw"]!.GetValue<string>())!;
void NoOtherPhysical(JsonNode before,JsonNode after){
    foreach(var key in new[]{"Revision","Globals","Accounts","Characters"})Need(JsonNode.DeepEquals(before[key],after[key]),"physical owner and world unchanged");
    var b=before["Documents"]!.AsArray().Where(d=>d!["Key"]!.GetValue<string>()!="auction-mailbox").ToArray();
    var a=after["Documents"]!.AsArray().Where(d=>d!["Key"]!.GetValue<string>()!="auction-mailbox").ToArray();
    Need(b.Length==a.Length&&b.Zip(a).All(pair=>JsonNode.DeepEquals(pair.First,pair.Second)),"no other documents");
}
async Task<byte[]> Enter(Peer peer,int day){
    Console.WriteLine("CSHARP_PIXEL_DISPATCH_RETURN_STAGE:actual-entry");
    var actor=Current();Need(actor.BackpackInitSent&&!actor.EntryQuestSyncPending&&actor.Selected?.AccountId==owner,"actual ready own actor");
    var before=Capture();var old=await ReadExactSource("ReadSide03Async",actor,PixelEvent);
    var sourceAuction=await ReadExactSource("EnsureAuctionStateAsync");
    Same(before,Capture());
    var town=old["Town601"]!;var missions=old["Pixel"]!;
    Need(town["Version"]!.GetValue<long>()==0&&missions["PixelCoins"]!.GetValue<int>()==500&&
         town["Roster"]!.AsObject().Count==0&&town["BossWins"]!.AsArray().Count==0&&town["NextTrip"]!.GetValue<long>()==0&&
         town["Homes"]!.AsArray().Count==7&&town["Bag"]!.AsObject().Count==1&&town["Bag"]!["10"]!.GetValue<int>()==10,"actual source canonical defaults and no live trip");
    Need(missions["LastConnect"]!.GetValue<int>()==-1&&missions["Revision"]!.GetValue<long>()==0,"original prior entry state");
    byte[] body=new byte[12];BinaryPrimitives.WriteUInt32LittleEndian(body,PixelEvent);
    BinaryPrimitives.WriteInt32LittleEndian(body.AsSpan(4),14);BinaryPrimitives.WriteInt32LittleEndian(body.AsSpan(8),1);
    var frames=await peer.Exchange(681,body);
    var after=Capture();Need(ReferenceEquals(Current(),actor)&&ActualDay()==day,"actual same current own actor and natural day");
    var ack=new byte[45];ack[0]=1;body.CopyTo(ack,1);
    Need(frames.Count(f=>Key(f,1,681))==1&&frames.Single(f=>Key(f,1,681)).AsSpan(16).SequenceEqual(ack),"exact original entry ACK");
    var panels=frames.Where(f=>Key(f,0,1940)).ToArray();
    Need(panels.Length==1&&panels[0].AsSpan(16).SequenceEqual(PixelView(1))&&Array.IndexOf(frames,panels[0])<Array.FindIndex(frames,f=>Key(f,1,681)),"exact original entry view before ACK");
    Need(!frames.Any(f=>Key(f,0,14)||Key(f,0,99)),"no asset or mail notification");
    if(repeatedReloginOnly||gearRefusalOnly)Need(!frames.Any(f=>Key(f,0,1941)),"no original visitor during first entry");
    NoOtherPhysical(before,after);
    var expected=old.DeepClone();expected["Town601"]!["Version"]=1;
    {
        expected["Pixel"]!["Day"]=day;expected["Pixel"]!["Revision"]=1;expected["Pixel"]!["LastConnect"]=day;expected["Pixel"]!["PixelBossMask"]=0;
        expected["Pixel"]!["Today"]=JsonSerializer.SerializeToNode(new Dictionary<int,int>{{0,1},{3,0}});
        expected["Pixel"]!["Total"]=JsonSerializer.SerializeToNode(new Dictionary<int,int>{{0,1},{1,1},{2,1},{17,0}});
    }
    var actualDoc=Doc(after)??throw new InvalidOperationException("Actual original own Pixel document missing");
    var actual=Payload(actualDoc);
    var priorDoc=Doc(before);
    Need(actualDoc["Revision"]!.GetValue<long>()==(priorDoc==null?1:priorDoc["Revision"]!.GetValue<long>()+1),"one actual source document commit");
    Need(actual["Festivals"]!.AsObject().Count==1&&actual["Festivals"]![owner]!=null&&actual["Mails"]!.AsArray().Count==0&&
         JsonNode.DeepEquals(expected,actual["Festivals"]![owner]),"only exact source entry version and daily fact, no other changes");
    sourceAuction["Festivals"]![owner]=expected.DeepClone();
    Need(JsonNode.DeepEquals(sourceAuction,actual),"whole original auction state unchanged except own canonical entry");
    var reread=await ReadExactSource("ReadSide03Async",actor,PixelEvent);Need(JsonNode.DeepEquals(reread,expected),"exact actual source visible own persisted entry");
    Same(after,Capture());
    RecordReceipt("actual-entry",frames);
    return panels[0][16..];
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
    Console.WriteLine("CSHARP_PIXEL_DISPATCH_RETURN_STAGE:"+(enabled?"operator-enable":"operator-close"));
    var before=Capture();
    var prior=game.Activities.Read();
    var original=prior.Events.Single(e=>e.Id==PixelEvent);
    // Isolated source operator configuration only. Keep actual dates, use
    // normal source wall clock and visibility, not a test timestamp.
    var updated=game.Activities.Update(prior.Revision,enabled,prior.Events.Select(e=>e with{Enabled=enabled&&e.Id==PixelEvent}).ToArray());
    var actual=updated.Events.Single(e=>e.Id==PixelEvent);
    Need(updated.Revision==prior.Revision+1&&updated.MasterEnabled==enabled&&actual.Enabled==enabled&&
        actual.StartUtc==original.StartUtc&&actual.EndUtc==original.EndUtc&&updated.Events.Where(e=>e.Enabled).All(e=>e.Id==PixelEvent),"original operator settings only");
    if(repeatedReloginOnly||gearRefusalOnly)Need(actual.StartUtc==null&&actual.EndUtc==null&&updated.Events.Any(e=>e.Id==2403&&!e.Enabled)&&updated.Events.All(e=>e.Enabled==(enabled&&e.Id==PixelEvent)),"exact isolated repeated-relogin profile");
    var now=DateTimeOffset.UtcNow;
    int day=(int)typeof(GameServer).GetMethod("FestivalDay",BindingFlags.Static|BindingFlags.NonPublic)!.Invoke(null,[now])!;
    Need(day==DateOnly.FromDateTime(now.ToOffset(TimeSpan.FromHours(8)).DateTime.AddHours(-6)).DayNumber&&day>0,"actual original wall-clock FestivalDay");
    Need(game.Activities.Enabled(PixelEvent)==enabled,"original operator visibility only");
    Need(game.Activities.VisibleEventIds().Contains(PixelEvent)==enabled,"original event visibility");
    Same(before,Capture());
}
byte[] Action(params int[] fields){
    // Fixed genuine normal source commands used only in this isolated
    // original flow. Every permitted action follows actual owner state.
    var body=new byte[4+4*fields.Length];BinaryPrimitives.WriteUInt32LittleEndian(body,PixelEvent);
    for(int i=0;i<fields.Length;i++)BinaryPrimitives.WriteInt32LittleEndian(body.AsSpan(4+4*i),fields[i]);
    return body;
}
void RequireAck(byte[][] frames,byte[] body,bool ok){
    var ack=new byte[ok?45:47];ack[0]=ok?(byte)1:(byte)0;int offset=ok?1:3;
    if(!ok)BinaryPrimitives.WriteUInt16LittleEndian(ack.AsSpan(1),19);
    body.CopyTo(ack,offset);
    Need(frames.Count(f=>Key(f,1,681))==1&&frames.Single(f=>Key(f,1,681)).AsSpan(16).SequenceEqual(ack),"exact original fixed action response");
    Need(!frames.Any(f=>Key(f,0,14)||Key(f,0,99)),"no original ordinary asset or mail notification");
    if(repeatedReloginOnly)Need(!frames.Any(f=>Key(f,0,1941)),"no original visitor during recovery action");
}
async Task<byte[]> ActualAction(Peer peer,int day,string label,byte[] body,JsonNode expectedBook,int expectedStage){
    Console.WriteLine("CSHARP_PIXEL_DISPATCH_RETURN_STAGE:"+label);
    var actor=Current();Need(actor.BackpackInitSent&&!actor.EntryQuestSyncPending&&ActualDay()==day,"actual same ready owner and day");
    var before=Capture();var original=await ReadExactSource("EnsureAuctionStateAsync");Same(before,Capture());
    var frames=await peer.Exchange(681,body);var after=Capture();
    Need(ReferenceEquals(Current(),actor)&&ActualDay()==day,"actual unchanged current ordinary owner");
    RequireAck(frames,body,true);
    var panels=frames.Where(f=>Key(f,0,1940)).ToArray();
    Need(panels.Length==1&&panels[0].AsSpan(16).SequenceEqual(PixelView(expectedStage))&&Array.IndexOf(frames,panels[0])<Array.FindIndex(frames,f=>Key(f,1,681)),"exact original same-owner town view before response");
    NoOtherPhysical(before,after);
    var previous=Doc(before)??throw new InvalidOperationException("Actual original entry book missing");
    var actualDoc=Doc(after)??throw new InvalidOperationException("Actual original updated book missing");
    Need(actualDoc["Revision"]!.GetValue<long>()==previous["Revision"]!.GetValue<long>()+1,"one actual ordinary source document save");
    var actual=Payload(actualDoc);
    original["Festivals"]![owner]=expectedBook.DeepClone();
    Need(actual["Mails"]!.AsArray().Count==0&&actual["Festivals"]!.AsObject().Count==1&&JsonNode.DeepEquals(original,actual),"exact complete original document only intended own change");
    Need(JsonNode.DeepEquals(expectedBook,await ReadExactSource("ReadSide03Async",actor,PixelEvent)),"actual original persisted own state");
    Same(after,Capture());
    if(label is "actual-dispatch" or "fresh-ordinary-entry")RecordReceipt(label,frames);
    return panels[0][16..];
}
async Task Deny(Peer peer,string label,byte[] body){
    Console.WriteLine("CSHARP_PIXEL_DISPATCH_RETURN_STAGE:"+label);
    var actor=Current();var before=Capture();
    var frames=await peer.Exchange(681,body);RequireAck(frames,body,false);
    Need(!frames.Any(f=>Key(f,0,1940))&&ReferenceEquals(Current(),actor),"denied original action no town update");
    Same(before,Capture());
    if(label is "fresh-projected-return-denied" or "duplicate-return-denied")RecordReceipt(label,frames);
}
async Task<JsonNode> ActualOriginalDefaultHero(GameSession actor){
    var task=(Task)typeof(GameServer).GetMethod("ReadSide03Async",Private)!.Invoke(game,[actor,PixelEvent])!;
    await task;var sourceBook=task.GetType().GetProperty("Result")!.GetValue(task)??throw new InvalidOperationException("Actual current owner source book missing");
    var town=sourceBook.GetType().GetProperty("Town601")!.GetValue(sourceBook)!;
    Need((bool)town.GetType().GetMethod("Unlocked",BindingFlags.Instance|BindingFlags.NonPublic)!.Invoke(town,[Hero])!,
        "actual original current owner default displayed hero unlocked");
    long now=DateTimeOffset.UtcNow.ToUnixTimeSeconds();
    var source=town.GetType().GetMethod("Hero",BindingFlags.Instance|BindingFlags.Public)!.Invoke(town,[Hero,now])!;
    var observed=JsonSerializer.SerializeToNode(source,source.GetType())!;
    Need(observed["Level"]!.GetValue<int>()==1&&observed["Energy"]!.GetValue<int>()==156&&observed["Life"]!.GetValue<int>()==1000&&
         observed["Xp"]!.GetValue<int>()==0&&observed["Route"]!.GetValue<int>()==0&&observed["Owner"]!.GetValue<int>()==0&&
         observed["Trip"]!.GetValue<long>()==0&&observed["RestUntil"]!.GetValue<long>()==0&&observed["Ready"]!.GetValue<bool>()&&
         observed["Gear"]!.AsArray().All(x=>x!.GetValue<int>()==0)&&observed["Points"]!.AsArray().All(x=>x!.GetValue<int>()==0),
         "actual original default hero not seeded or modified");
    return observed;
}
async Task<(JsonNode Active,JsonNode DefaultHero)> DispatchReturn(Peer peer,int day,byte[] actualVisible,bool leaveActive=false,bool leaveRepeatedActive=false){
    var actor=Current();
    Need(actualVisible.SequenceEqual(PixelView(1))&&BitConverter.ToInt32(actualVisible,0xe24)==Hero&&BitConverter.ToInt32(actualVisible,0xe24+4)==1&&
         BitConverter.ToInt32(actualVisible,0xe24+12)==156&&BitConverter.ToInt32(actualVisible,0xe24+28)==0,
         "actual source emitted owned default hero prior display");
    var access=FestivalRules.VillageAccess.Single(x=>x.Level==1);var route=FestivalRules.Expeditions.Single(x=>x.Id==Route);
    Need(access.Routes.Contains(Route)&&route.Target==0&&route.Members==0&&route.Level==0&&route.Rewards.Length==0,"original allowed ordinary non-boss route without reward");
    var before=Capture();var old=await ReadExactSource("ReadSide03Async",actor,PixelEvent);
    var hero=await ActualOriginalDefaultHero(actor);Same(before,Capture());
    Need(old["Town601"]!["Version"]!.GetValue<long>()==1&&old["Town601"]!["Roster"]!.AsObject().Count==0&&
         old["Town601"]!["NextTrip"]!.GetValue<long>()==0&&old["Town601"]!["Bag"]!.AsObject().Count==1&&old["Town601"]!["Bag"]!["10"]!.GetValue<int>()==10&&
         old["Pixel"]!["PixelCoins"]!.GetValue<int>()==500,"actual canonical prior owned source town");
    var expected=old.DeepClone();expected["Town601"]!["Version"]=2;expected["Town601"]!["NextTrip"]=1;
    var assigned=hero.DeepClone();assigned["Route"]=Route;assigned["Owner"]=role.Id;assigned["Trip"]=1;assigned["SurvivorsAfterLoss"]=0;
    expected["Town601"]!["Roster"]![Hero.ToString()]=assigned.DeepClone();
    expected["Pixel"]!["Revision"]=2;expected["Pixel"]!["Today"]!["1"]=1;
    var dispatch=Action(13,Hero,Route);
    await ActualAction(peer,day,"actual-dispatch",dispatch,expected,2);
    if(leaveActive)return(expected,hero);
    // Source same-route repeat is a successful Town version update only;
    // it does not add a second expedition fact or create another trip.
    var repeated=expected.DeepClone();repeated["Town601"]!["Version"]=3;
    await ActualAction(peer,day,"same-route-repeat",dispatch,repeated,3);
    if(leaveRepeatedActive)return(repeated,hero);
    // This is the original explicit legitimate current owner return action.
    // No defeat, completion, item/experience, or other hero operation.
    var returned=repeated.DeepClone();returned["Town601"]!["Version"]=4;
    returned["Town601"]!["Roster"]![Hero.ToString()]=hero.DeepClone();
    await ActualAction(peer,day,"actual-return",Action(13,Hero,0),returned,4);
    await Deny(peer,"duplicate-return-denied",Action(13,Hero,0));
    return(expected,hero);
}
try{
    if(gearRefusalOnly){
        // Only real initial current-owner gear and point refusals. The source
        // catalog identifies a valid slot0 item, but the player does not own it.
        Need(FestivalRules.PixelGear03.TryGetValue(1000,out var gear)&&gear.Slot==0,"original compatible gear metadata");
        int day=ActualDay();
        JsonNode? retained=null;
        byte[] equip=Action(5,Hero,0,1000), point=Action(9,Hero,0,1);
        void NaturalBeforeVisitor(long started,DateTimeOffset wall){
            Need(Environment.TickCount64-started<8000&&(DateTimeOffset.UtcNow-wall).TotalMilliseconds is >=0 and <8000&&ActualDay()==day,"actual same-day before visitor");
        }
        async Task NoGearPointImage(JsonNode expected){
            var before=Capture();var actor=Current();
            var book=await ReadExactSource("ReadSide03Async",actor,PixelEvent);
            Need(actor.BackpackInitSent&&!actor.EntryQuestSyncPending&&actor.Town==38&&actor.Area==1&&
                 JsonNode.DeepEquals(expected,book)&&book["Town601"]!["Version"]!.GetValue<long>()==1&&
                 book["Town601"]!["Bag"]!.AsObject().Count==1&&book["Town601"]!["Bag"]!["10"]!.GetValue<int>()==10&&
                 book["Town601"]!["Roster"]!.AsObject().Count==0&&book["Pixel"]!["PixelCoins"]!.GetValue<int>()==500,
                 "actual current canonical default entered town, no held gear and only starter material");
            await ActualOriginalDefaultHero(actor);
            Same(before,Capture());
        }
        async Task RefuseGearPoint(Peer peer,string label,byte[] body){
            Console.WriteLine("CSHARP_PIXEL_DISPATCH_RETURN_STAGE:"+label);
            var actor=Current();var before=Capture();
            var frames=await peer.Exchange(681,body);
            RequireAck(frames,body,false);
            Need(!frames.Any(f=>f[0]==0&&Op(f) is 13 or 14 or 53 or 99 or 1940 or 1941 or 1944)&&
                 ReferenceEquals(Current(),actor)&&ActualDay()==day,"original refused gear/point request no panel, asset, visitor or mail");
            Same(before,Capture());
        }
        Configure(false);
        JsonNode? enteredBook=null;
        using(var peer=await Authenticate("gear-closed-auth")){
            await SelectAndReady(peer,"gear-closed-entry");
            await RefuseGearPoint(peer,"gear-closed-refusal",equip);
            Configure(true);await Pulse(peer,"enabled-prior-view",true,true);
            long started=Environment.TickCount64;var wall=DateTimeOffset.UtcNow;
            await Enter(peer,day);
            enteredBook=await ReadExactSource("ReadSide03Async",Current(),PixelEvent);
            retained=Capture();await NoGearPointImage(enteredBook);
            foreach(var (label,body) in new[]{("gear-absent",equip),("point-unearned",point),("gear-repeat",equip)}){
                NaturalBeforeVisitor(started,wall);await RefuseGearPoint(peer,label,body);
                NaturalBeforeVisitor(started,wall);await NoGearPointImage(enteredBook);Same(retained,Capture());
            }
            await Exit(peer);Same(retained,Capture());
        }
        using(var fresh=await Authenticate("gear-fresh-auth")){
            long started=Environment.TickCount64;var wall=DateTimeOffset.UtcNow;
            await SelectAndReady(fresh,"gear-fresh-entry",enabled:true,pixelStage:1);
            Same(retained!,Capture());await NoGearPointImage(enteredBook!);NaturalBeforeVisitor(started,wall);
            await RefuseGearPoint(fresh,"gear-fresh-absent",equip);NaturalBeforeVisitor(started,wall);
            await RefuseGearPoint(fresh,"point-fresh-unearned",point);
            await NoGearPointImage(enteredBook!);Same(retained!,Capture());NaturalBeforeVisitor(started,wall);
            Configure(false);await Pulse(fresh,"gear-fresh-close",false,true);
            Same(retained!,Capture());await Exit(fresh);Same(retained!,Capture());
        }
        Need(online.Count==0&&ActualDay()==day,"all genuine gear refusal owners retired same day");
        Console.WriteLine("CSHARP_A098_PIXEL_GEAR_REFUSAL_PASS real_auth=2 original_entry=1 source_C681_refusals=6 closed=1 missing_gear=3 unearned_point=2 whole_no_write=6 no_gear_point_asset_reward=true");
    }else if(reloginOnly){
        int day=ActualDay();JsonNode? retained=null;
        if(repeatedReloginOnly)Configure(false);
        JsonNode? active=null,defaultHero=null;
        using(var peer=await Authenticate("closed-auth")){
            await SelectAndReady(peer,"closed-entry");await Pulse(peer,"closed-pulse",false,false);
            Configure(true);await Pulse(peer,"enabled-prior-view",true,true);
            long started=Environment.TickCount64;var wall=DateTimeOffset.UtcNow;
            byte[] entered=await Enter(peer,day);
            (active,defaultHero)=await DispatchReturn(peer,day,entered,leaveActive:!repeatedReloginOnly,leaveRepeatedActive:repeatedReloginOnly);
            if(repeatedReloginOnly){
                Need(Environment.TickCount64-started<8000&&(DateTimeOffset.UtcNow-wall).TotalMilliseconds is >=0 and <8000,"real repeat before visitor due");
                Need(active!["Town601"]!["Version"]!.GetValue<int>()==3&&active["Town601"]!["NextTrip"]!.GetValue<int>()==1&&active["Pixel"]!["Revision"]!.GetValue<int>()==2&&active["Pixel"]!["Today"]!["1"]!.GetValue<int>()==1,"exact actual same-route repeated active prerequisite");
            }
            retained=Capture();
            Need(JsonNode.DeepEquals(active,await ReadExactSource("ReadSide03Async",Current(),PixelEvent)),"actual original own active trip before exit");
            Same(retained,Capture());await Exit(peer);Same(retained,Capture());
        }
        using(var fresh=await Authenticate("fresh-enabled-auth")){
            // Source fresh login projects the returned hero in N1940, not a
            // persisted return. No automatic original request or write is seeded.
            await SelectAndReady(fresh,"fresh-enabled-entry",enabled:true,pixelStage:4);
            Same(retained!,Capture());
            var book=await ReadExactSource("ReadSide03Async",Current(),PixelEvent);
            Need(JsonNode.DeepEquals(active,book)&&book["Town601"]!["Roster"]![Hero.ToString()]!["Route"]!.GetValue<int>()==Route&&
                 book["Town601"]!["Roster"]![Hero.ToString()]!["Owner"]!.GetValue<int>()==role.Id&&
                 book["Town601"]!["Roster"]![Hero.ToString()]!["Trip"]!.GetValue<long>()==1&&ActualDay()==day,
                 "fresh original visible return leaves durable active trip unchanged");
            Same(retained!,Capture());
            await Deny(fresh,"fresh-projected-return-denied",Action(13,Hero,0));
            Same(retained!,Capture());
            // The ordinary existing source entry action now saves its projected
            // current town under original version and current-owner checks.
            var returned=active!.DeepClone();returned["Town601"]!["Version"]=repeatedReloginOnly?4:3;
            returned["Town601"]!["Roster"]![Hero.ToString()]=defaultHero!.DeepClone();
            long nextStarted=Environment.TickCount64;var nextWall=DateTimeOffset.UtcNow;
            await ActualAction(fresh,day,"fresh-ordinary-entry",Action(14,1),returned,4);
            var stored=await ReadExactSource("ReadSide03Async",Current(),PixelEvent);
            Need(JsonNode.DeepEquals(returned,stored)&&JsonNode.DeepEquals(stored["Town601"]!["Roster"]![Hero.ToString()],await ActualOriginalDefaultHero(Current())),
                 "actual original next legitimate entry persists projected returned hero");
            await Deny(fresh,"duplicate-return-denied",Action(13,Hero,0));
            var committed=Capture();
            if(repeatedReloginOnly){
                Need(Environment.TickCount64-nextStarted<8000&&(DateTimeOffset.UtcNow-nextWall).TotalMilliseconds is >=0 and <8000,"actual next legal entry and duplicate before visitor due");
                retained=committed;await Exit(fresh);Same(committed,Capture());
            }else{
                Configure(false);await Pulse(fresh,"closed-again-pulse",false,true);
                Same(committed,Capture());await Exit(fresh);Same(committed,Capture());
            }
        }
        if(repeatedReloginOnly){
            using(var final=await Authenticate("fresh-returned-auth")){
                await SelectAndReady(final,"fresh-enabled-entry",enabled:true,pixelStage:4);
                Same(retained!,Capture());
                var book=await ReadExactSource("ReadSide03Async",Current(),PixelEvent);
                var hero=book["Town601"]!["Roster"]![Hero.ToString()]!;
                Need(book["Town601"]!["Version"]!.GetValue<long>()==4&&book["Town601"]!["NextTrip"]!.GetValue<long>()==1&&
                    JsonNode.DeepEquals(hero,defaultHero)&&hero["Route"]!.GetValue<int>()==0&&hero["Owner"]!.GetValue<int>()==0&&hero["Trip"]!.GetValue<long>()==0&&
                    book["Pixel"]!["Revision"]!.GetValue<long>()==2&&book["Pixel"]!["Today"]!["1"]!.GetValue<int>()==1&&ActualDay()==day,
                    "genuine fresh completed repeat recovery retains exact returned hero and one source fact");
                Same(retained!,Capture());Configure(false);await Pulse(final,"closed-again-pulse",false,true);
                Same(retained!,Capture());await Exit(final);Same(retained!,Capture());
            }
            Need(online.Count==0&&ActualDay()==day,"original repeated active recovery all owners retired same day");
            Console.WriteLine("CSHARP_PIXEL_REPEATED_ACTIVE_RELOGIN_PASS real_auth=3 original_entry=1 original_dispatch=1 same_route_repeat=1 active_v3_exit_no_write=1 fresh_projected_return=1 fresh_durable_v3_active=1 projected_return_denied=1 actual_next_entry_v4=1 duplicate_return_denied=1 fresh_v4_retained=1 exact_own_doc_commits=4 no_battle_assets_reward=1");
            return;
        }
        Need(online.Count==0,"all generated owner sockets retired");
        SaveReceipt(day);
        Console.WriteLine("CSHARP_PIXEL_ACTIVE_RELOGIN_PASS real_auth=2 original_entry=1 original_dispatch=1 active_exit_no_write=1 fresh_projected_return=1 fresh_durable_active=1 duplicate_projected_return_denied=1 actual_next_entry=1 persisted_returned=1 exact_own_doc_commits=3 no_battle_asset_reward=1");
    }else{
    int day=ActualDay();JsonNode? retained=null;
    using(var peer=await Authenticate("closed-auth")){
        await SelectAndReady(peer,"closed-entry");await Pulse(peer,"closed-pulse",false,false);
        Configure(true);await Pulse(peer,"enabled-prior-view",true,true);
        byte[] entered=await Enter(peer,day);
        await DispatchReturn(peer,day,entered);
        retained=Capture();await Exit(peer);Same(retained,Capture());
    }
    using(var fresh=await Authenticate("fresh-enabled-auth")){
        await SelectAndReady(fresh,"fresh-enabled-entry",enabled:true,pixelStage:4);
        Same(retained!,Capture());
        var actor=Current();var book=await ReadExactSource("ReadSide03Async",actor,PixelEvent);
        var stored=book["Town601"]!["Roster"]![Hero.ToString()]!;
        Need(book["Town601"]!["Version"]!.GetValue<long>()==4&&book["Town601"]!["NextTrip"]!.GetValue<long>()==1&&
             book["Town601"]!["Roster"]!.AsObject().Count==1&&stored["Route"]!.GetValue<int>()==0&&stored["Owner"]!.GetValue<int>()==0&&stored["Trip"]!.GetValue<long>()==0&&
             book["Pixel"]!["PixelCoins"]!.GetValue<int>()==500&&book["Pixel"]!["Today"]!["1"]!.GetValue<int>()==1&&ActualDay()==day,
             "actual original manual return retained without orphan or new task");
        Need(JsonNode.DeepEquals(stored,await ActualOriginalDefaultHero(actor)),"actual fresh original returned hero unchanged");
        Same(retained!,Capture());Configure(false);await Pulse(fresh,"closed-again-pulse",false,true);
        var end=Capture();await Exit(fresh);Same(end,Capture());
    }
    Need(online.Count==0,"all generated owner sockets retired");
    Console.WriteLine("CSHARP_PIXEL_DISPATCH_RETURN_PASS real_auth=2 original_entry=1 actual_default_hero=1 actual_dispatch=1 same_route_no_fact_repeat=1 actual_return=1 duplicate_return_denied=1 exact_own_doc_commits=4 fresh_no_orphan=1 no_battle_assets_reward=1");
    }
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

