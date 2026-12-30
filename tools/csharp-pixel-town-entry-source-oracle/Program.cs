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

// Original source only: current isolated ordinary role observes canonical
// N1940 prior view, enters original pixel-town window once and repeats that
// entry. No building, hero action, trip, production, purchase, claim or mail.
const BindingFlags Private=BindingFlags.Instance|BindingFlags.NonPublic;
const string Pin="fd72e69992bcdf9cf46257469944832420df8a28";
void Need(bool ok,string stage){if(!ok){Console.Error.WriteLine("CSHARP_PIXEL_TOWN_ENTRY_CHECK:"+stage);throw new InvalidOperationException("Original Pixel town entry invariant: "+stage);}}
bool sideClaimOnly=args.Length==2&&args[1]=="--daily-side-claim";
Need((args.Length==1||sideClaimOnly)&&Environment.GetEnvironmentVariable("SOURCE_COMMIT")==Pin,"exact source/private directory");
Need(Regex.IsMatch(Environment.GetEnvironmentVariable("RUST_COMMIT")??"","^[0-9a-f]{40}$"),"exact native reference");
string Env(string key)=>Environment.GetEnvironmentVariable(key)??throw new InvalidOperationException("Generated fixture required");
string connection=Env("CN100_MYSQL_CONNECTION"),dbUser=Env("RUST_AUTH_TEST_USER");
var options=new MySqlConnectionStringBuilder(connection);
Need(Regex.IsMatch(dbUser,"^audit_[0-9a-f]{12}$")&&options.Server=="127.0.0.1"&&options.Port==33360&&options.UserID==dbUser&&Regex.IsMatch(options.Database,"^dnf100_pixel_town_entry_source_[0-9]+$"),"isolated original MySQL");
var owner=Env("CN100_TEST_GAME_OWNER");var password=Env("CN100_TEST_GAME_PASSWORD");var mac=Env("CN100_TEST_GAME_MAC");
Need(Regex.IsMatch(owner,"^fixture_[0-9a-f]{12}$")&&Regex.IsMatch(password,"^[0-9a-f]{48}$")&&Regex.IsMatch(mac,"^[0-9a-f]{12}$"),"generated original owner");
var dir=Path.GetFullPath(args[0]);
Need(Directory.Exists(dir)&&Path.GetFileName(dir).StartsWith("pixel-town-entry-")&&!Directory.Exists(Path.Combine(dir,"world")),"private new fixture directory");
string? receiptPath=Environment.GetEnvironmentVariable("CSHARP_PIXEL_ENTRY_RECEIPT_JSON");
if(receiptPath is not null)Need(Path.GetFullPath(receiptPath)==Path.Combine(dir,"pixel-entry-receipt.json")&&!File.Exists(receiptPath),"private new entry comparison receipt");
bool phaseProof=Environment.GetEnvironmentVariable("CSHARP_PIXEL_ENTRY_PHASE_PROOF")=="1";
bool thirdRepeat=Environment.GetEnvironmentVariable("CSHARP_PIXEL_ENTRY_THIRD_REPEAT")=="1";
Need(!phaseProof||receiptPath is not null,"phase proof requires same-run private receipt");
Need(!thirdRepeat||phaseProof,"third actual entry requires phase proof and same-run receipt");
if(sideClaimOnly){
    Need(!phaseProof&&!thirdRepeat&&receiptPath is null,"separate original side claim mode, no old receipt export");
    Need(OperatingSystem.IsLinux(),"private source side claim requires Linux");
    string temp=Env("RUNNER_TEMP");
    Need(Path.IsPathFullyQualified(temp)&&temp==Path.GetFullPath(temp)&&Directory.Exists(temp)&&
         Path.IsPathFullyQualified(args[0])&&args[0]==dir&&Path.GetDirectoryName(dir)==temp&&
         Regex.IsMatch(Path.GetFileName(dir),"^pixel-town-entry-[A-Za-z0-9]{6}$")&&
         (File.GetAttributes(temp)&FileAttributes.ReparsePoint)==0&&(File.GetAttributes(dir)&FileAttributes.ReparsePoint)==0&&
         File.GetUnixFileMode(dir)==(UnixFileMode.UserRead|UnixFileMode.UserWrite|UnixFileMode.UserExecute),
         "exact private generated source directory");
}
int expectedEntries=thirdRepeat?3:2;
string? priorPanelHex=null;
string[]? freshPanelHex=null;
JsonNode? freshTown=null,freshPixel=null;
var receiptEntries=new List<object>();
var config=new AppConfig();CharStore.InitializeMySql(config);
var log=new FileLog(Path.Combine(dir,"log"));var store=new CharStore(config,log,Path.Combine(dir,"world"));
Need(store.Counts()==(0,0)&&store.CreateAccount(owner,password),"fresh original account");
byte grow=CharStore.NormalizeCareer(2,1);
Need(grow==1&&SkillBranches.HasBranch(2,grow),"ordinary original creation branch");
var role=store.CreateCharacter(owner,"像素进城见证",2,0,grow)??throw new InvalidOperationException("Original ordinary creation denied");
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
    return actor;
}
async Task<Peer> Connect(){var peer=new Peer();await peer.Client.ConnectAsync((IPEndPoint)listener.LocalEndpoint);using var timeout=new CancellationTokenSource(TimeSpan.FromSeconds(20));if(!Key(await peer.Read(timeout.Token),1,1))throw new InvalidOperationException("Original connection greeting required");return peer;}
async Task<Peer> Authenticate(string label){
    Console.WriteLine("CSHARP_PIXEL_TOWN_ENTRY_STAGE:"+label);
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

async Task SelectAndReady(Peer peer,string stage,bool enabled=false, bool entered=false){
    Console.WriteLine("CSHARP_PIXEL_TOWN_ENTRY_STAGE:"+stage);
    var select=await peer.Exchange(4,[0,0]);
    Need(select.Any(f=>Key(f,1,4)&&f[16]==1)&&select.Any(f=>Key(f,0,1)),"actual original own selection");
    var actor=Current();
    Need(actor.EntryQuestSyncPending&&!actor.ChannelReconnect&&!actor.ChannelEntryAreaPending,"actual Town entry before ready");
    var before=Capture();
    var ready=await peer.Exchange(1715,new byte[16]);
    actor=Current();
    Need(actor.BackpackInitSent&&!actor.EntryQuestSyncPending,"real Town ready completed");
    var panels=select.Concat(ready).Where(f=>Key(f,0,1940)).ToArray();
    if(phaseProof){
        Need(ready.Any(f=>Key(f,1,1715)&&f[16]==1),"actual ready ACK boundary");
        var selectPanels=select.Where(f=>Key(f,0,1940)).ToArray();
        var readyPanels=ready.Where(f=>Key(f,0,1940)).ToArray();
        if(enabled){
            Need(entered&&selectPanels.Length==1&&readyPanels.Length==0,"fresh active exact C4 panel without ready duplicate");
            Need(Array.FindIndex(select,f=>Key(f,1,4))<Array.IndexOf(select,selectPanels[0]),"fresh C4 ACK precedes source panel");
            var visibility=select.Where(f=>Key(f,0,108)).ToArray();
            Need(visibility.Length==1&&ready.All(f=>!Key(f,0,108))&&Array.IndexOf(select,visibility[0])<Array.IndexOf(select,selectPanels[0])&&Wire.ZlibDecompress(visibility[0][16..]).SequenceEqual(PixelActiveVisibility()),"fresh C4 exact source active visibility before panel without duplicate");
        }else Need(selectPanels.Length==0&&readyPanels.Length==0,"closed C4 and ready no panel");
    }
    if(enabled)Need(panels.Length>=1&&panels.All(f=>f.AsSpan(16).SequenceEqual(PixelView(entered))),"actual original selected owner's canonical Pixel view");
    else Need(panels.Length==0,"closed pixel view absent");
    Same(before,Capture());
    if(receiptPath is not null&&enabled&&entered){
        Need(freshPanelHex is null,"one actual fresh selection receipt");
        freshPanelHex=panels.Select(f=>Convert.ToHexString(f.AsSpan(16))).ToArray();
    }
}
int ActualDay(){
    var now=DateTimeOffset.UtcNow;
    int day=(int)typeof(GameServer).GetMethod("FestivalDay",BindingFlags.Static|BindingFlags.NonPublic)!.Invoke(null,[now])!;
    Need(day==DateOnly.FromDateTime(now.ToOffset(TimeSpan.FromHours(8)).DateTime.AddHours(-6)).DayNumber&&day>0,"actual original wall-clock day");
    return day;
}
byte[] PixelActiveVisibility(){
    var data=new List<byte>();Wire.PutU16(data,5);
    foreach(ushort id in new ushort[]{414,462,482,601,2449}){Wire.PutU16(data,id);data.Add(1);data.AddRange(new byte[12]);}
    data.Add(0);return data.ToArray();
}
byte[] PixelView(bool entered,bool claimed=false){
    var homes=FestivalRules.PixelBuildings;
    Need(homes.Length==7&&FestivalRules.PixelGold==500&&FestivalRules.PixelMaxFatigue==156,"original default town metadata");
    var people=FestivalRules.PixelPeople;
    var unlocked=Enumerable.Range(10000,16).Where(id=>Enumerable.Range(0,people.Length/3).Any(i=>
        people[3*i]==id&&homes.Any(h=>h[0]==people[3*i+1]&&h[3]>=people[3*i+2]))).ToArray();
    Need(unlocked.SequenceEqual(new[]{10000,10001,10002,10003}),"source four initial display-only heroes");
    var data=new byte[0x34ec];data[0]=1;
    void Put(int at,int value)=>BinaryPrimitives.WriteInt32LittleEndian(data.AsSpan(at,4),value);
    void Coord(int at,int value)=>BinaryPrimitives.WriteInt16LittleEndian(data.AsSpan(at,2),(short)value);
    Put(8,500);Put(0xc,homes.Length);
    for(int i=0;i<homes.Length;i++){int p=0x10+12*i;Put(p,homes[i][0]);Coord(p+4,homes[i][1]);Coord(p+6,homes[i][2]);data[p+8]=(byte)homes[i][3];}
    Put(0xe20,unlocked.Length);
    for(int i=0;i<unlocked.Length;i++){int p=0xe24+80*i;Put(p,unlocked[i]);Put(p+4,1);Put(p+12,156);Put(p+32,1000);}
    Put(0x1324,1);Put(0x1328,10);Put(0x132c,10);
    if(entered){Put(0x343c,1);for(int i=0;i<3;i++)Put(0x345c+8*i,1);}
    if(claimed){Need(entered,"claim panel requires real entry");Put(8,1000);Put(0x3440,1);}
    return data;
}
async Task Pulse(Peer peer,string stage,bool visible,bool changed,bool entered=false,bool claimed=false){
    Console.WriteLine("CSHARP_PIXEL_TOWN_ENTRY_STAGE:"+stage);
    var actor=Current();Need(actor.BackpackInitSent&&!actor.EntryQuestSyncPending,"already ready current actor");
    var before=Capture();var frames=await peer.Exchange(1715,new byte[16]);
    Need(frames.Any(f=>Key(f,1,1715)&&f[16]==1),"actual source current pulse");
    Need(ReferenceEquals(Current(),actor)&&actor.BackpackInitSent&&!actor.EntryQuestSyncPending,"same ready actor");
    var panels=frames.Where(f=>Key(f,0,1940)).ToArray();
    if(visible)Need(panels.Length==1&&panels[0].AsSpan(16).SequenceEqual(PixelView(entered,claimed)),"exact original owner window prior or persisted entry");
    else Need(panels.Length==0,"no absent or duplicate pixel window");
    Need(frames.Any(f=>Key(f,0,108))==changed,"actual source visibility change");
    if(phaseProof&&visible){
        Need(changed&&frames.Count(f=>Key(f,0,108))==1&&Array.FindIndex(frames,f=>Key(f,1,1715))<Array.FindIndex(frames,f=>Key(f,0,108))&&Array.FindIndex(frames,f=>Key(f,0,108))<Array.IndexOf(frames,panels[0]),"actual ready ACK then visibility then Added Pixel panel");
        Need(Wire.ZlibDecompress(frames.Single(f=>Key(f,0,108))[16..]).SequenceEqual(PixelActiveVisibility()),"exact original isolated visibility bytes");
    }
    Same(before,Capture());
    if(receiptPath is not null&&visible&&!entered){
        Need(priorPanelHex is null,"one actual prior panel receipt");
        priorPanelHex=Convert.ToHexString(panels[0].AsSpan(16));
    }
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
async Task Enter(Peer peer,int day,int priorVersion){
    Need(priorVersion is >=0 and <=2,"fixed ordinary entry test stages");
    bool repeat=priorVersion>0;
    Console.WriteLine("CSHARP_PIXEL_TOWN_ENTRY_STAGE:"+(priorVersion==0?"actual-entry":priorVersion==1?"same-day-repeat":"second-same-day-repeat"));
    var actor=Current();Need(actor.BackpackInitSent&&!actor.EntryQuestSyncPending&&actor.Selected?.AccountId==owner,"actual ready own actor");
    var before=Capture();var old=await ReadExactSource("ReadSide03Async",actor,PixelEvent);
    var sourceAuction=await ReadExactSource("EnsureAuctionStateAsync");
    Same(before,Capture());
    var town=old["Town601"]!;var missions=old["Pixel"]!;
    Need(town["Version"]!.GetValue<long>()==priorVersion&&missions["PixelCoins"]!.GetValue<int>()==500&&
         town["Roster"]!.AsObject().Count==0&&town["BossWins"]!.AsArray().Count==0&&town["NextTrip"]!.GetValue<long>()==0&&
         town["Homes"]!.AsArray().Count==7&&town["Bag"]!.AsObject().Count==1&&town["Bag"]!["10"]!.GetValue<int>()==10,"actual source canonical defaults and no live trip");
    Need(missions["LastConnect"]!.GetValue<int>()==(repeat?day:-1)&&missions["Revision"]!.GetValue<long>()==(repeat?1:0),"original prior entry state");
    byte[] body=new byte[12];BinaryPrimitives.WriteUInt32LittleEndian(body,PixelEvent);
    BinaryPrimitives.WriteInt32LittleEndian(body.AsSpan(4),14);BinaryPrimitives.WriteInt32LittleEndian(body.AsSpan(8),1);
    var frames=await peer.Exchange(681,body);
    var after=Capture();Need(ReferenceEquals(Current(),actor)&&ActualDay()==day,"actual same current own actor and natural day");
    var ack=new byte[45];ack[0]=1;body.CopyTo(ack,1);
    Need(frames.Count(f=>Key(f,1,681))==1&&frames.Single(f=>Key(f,1,681)).AsSpan(16).SequenceEqual(ack),"exact original entry ACK");
    var panels=frames.Where(f=>Key(f,0,1940)).ToArray();
    Need(panels.Length==1&&panels[0].AsSpan(16).SequenceEqual(PixelView(true))&&Array.IndexOf(frames,panels[0])<Array.FindIndex(frames,f=>Key(f,1,681)),"exact original entry view before ACK");
    Need(!frames.Any(f=>Key(f,0,14)||Key(f,0,99)),"no asset or mail notification");
    NoOtherPhysical(before,after);
    var expected=old.DeepClone();expected["Town601"]!["Version"]=priorVersion+1;
    if(!repeat){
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
    if(receiptPath is not null){
        // Only source-owned canonical Pixel state and verified static-layout
        // response bodies. No account id, role id, world or SQL raw payload.
        receiptEntries.Add(new{
            BeforeTown601=town.DeepClone(),BeforePixel=missions.DeepClone(),
            AfterTown601=reread["Town601"]!.DeepClone(),AfterPixel=reread["Pixel"]!.DeepClone(),
            PanelHex=Convert.ToHexString(panels[0].AsSpan(16)),
            AckHex=Convert.ToHexString(frames.Single(f=>Key(f,1,681)).AsSpan(16)),
            BeforeDocumentRevision=priorDoc==null?0:priorDoc["Revision"]!.GetValue<long>(),
            AfterDocumentRevision=actualDoc["Revision"]!.GetValue<long>()
        });
    }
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
    Console.WriteLine("CSHARP_PIXEL_TOWN_ENTRY_STAGE:"+(enabled?"operator-enable":"operator-close"));
    var before=Capture();
    var prior=game.Activities.Read();
    var original=prior.Events.Single(e=>e.Id==PixelEvent);
    // Isolated source operator configuration only. Keep actual dates, use
    // normal source wall clock and visibility, not a test timestamp.
    var updated=game.Activities.Update(prior.Revision,enabled,prior.Events.Select(e=>e with{Enabled=enabled&&e.Id==PixelEvent}).ToArray());
    var actual=updated.Events.Single(e=>e.Id==PixelEvent);
    Need(updated.Revision==prior.Revision+1&&updated.MasterEnabled==enabled&&actual.Enabled==enabled&&
        actual.StartUtc==original.StartUtc&&actual.EndUtc==original.EndUtc&&updated.Events.Where(e=>e.Enabled).All(e=>e.Id==PixelEvent),"original operator settings only");
    var now=DateTimeOffset.UtcNow;
    int day=(int)typeof(GameServer).GetMethod("FestivalDay",BindingFlags.Static|BindingFlags.NonPublic)!.Invoke(null,[now])!;
    Need(day==DateOnly.FromDateTime(now.ToOffset(TimeSpan.FromHours(8)).DateTime.AddHours(-6)).DayNumber&&day>0,"actual original wall-clock FestivalDay");
    Need(game.Activities.Enabled(PixelEvent)==enabled,"original operator visibility only");
    Need(game.Activities.VisibleEventIds().Contains(PixelEvent)==enabled,"original event visibility");
    if(sideClaimOnly)Need(actual.StartUtc==null&&actual.EndUtc==null&&updated.Events.Any(e=>e.Id==2403&&!e.Enabled)&&updated.Events.All(e=>e.Enabled==(enabled&&e.Id==PixelEvent)),"exact isolated source side claim activity");
    Same(before,Capture());
}

// A144: actual first own daily Pixel entry fact only, never seeded progress,
// never a user/third-party claim, never mail attachment collection or trade.
byte[] DailyClaimRequest(){
    byte[] body=new byte[12];
    BinaryPrimitives.WriteUInt32LittleEndian(body,PixelEvent);
    BinaryPrimitives.WriteInt32LittleEndian(body.AsSpan(4),2);
    return body;
}
byte[] SideFeedback(string message,byte kind){
    var raw=Encoding.GetEncoding(54936).GetBytes(message);
    return [kind,..BitConverter.GetBytes(raw.Length),..raw];
}
void OwnReadyDay(int day){
    var actor=Current();
    Need(actor.BackpackInitSent&&!actor.EntryQuestSyncPending&&actor.Town==38&&actor.Area==1&&ActualDay()==day,"actual ordinary own ready role/day");
}
void ReadOnlyClaimShape(byte[][] frames,bool active,bool entered,bool claimed){
    var actual=frames.Where(f=>Key(f,1,680)||Key(f,0,1940)||Key(f,0,488)||Key(f,0,99)).ToArray();
    var ack=new byte[]{0,19,0,0x59,2,0,0};
    string message=active?"像素勇士大创造 · 请核对进度与已领标记，达标未领时可重试。":"像素勇士大创造 · 活动未开启。";
    Need(actual.Length==(active?4:3)&&actual.All(f=>f[15]==0)&&Key(actual[0],1,680)&&actual[0].AsSpan(16).SequenceEqual(ack),"exact original side claim denial ACK");
    int at=1;
    if(active){Need(Key(actual[at],0,1940)&&actual[at].AsSpan(16).SequenceEqual(PixelView(entered,claimed)),"exact source unchanged current claimed or unqualified panel");at++;}
    Need(Key(actual[at],0,488)&&actual[at].AsSpan(16).SequenceEqual(SideFeedback(message,2))&&
        Key(actual[at+1],0,488)&&actual[at+1].AsSpan(16).SequenceEqual(SideFeedback(message,3)),"exact source current own denial feedback");
    Need(!frames.Any(f=>Key(f,0,13)||Key(f,0,14)||Key(f,0,53)||Key(f,0,99)),"no asset/mail output on denial");
}
async Task SideClaimRefusal(Peer peer,int day,string stage,bool active,bool entered,bool claimed){
    Console.WriteLine("CSHARP_A144_PIXEL_SIDE_CLAIM_STAGE:"+stage);
    OwnReadyDay(day);
    Need(game.Activities.VisibleEventIds().Contains(PixelEvent)==active,"source actual event visibility");
    var before=Capture();
    var frames=await peer.Exchange(680,DailyClaimRequest());
    ReadOnlyClaimShape(frames,active,entered,claimed);
    OwnReadyDay(day);Same(before,Capture());
}
async Task SideClaimOnce(Peer peer,int day){
    Console.WriteLine("CSHARP_A144_PIXEL_SIDE_CLAIM_STAGE:actual-daily-earned-claim");
    OwnReadyDay(day);
    var rule=FestivalRules.SideQuests.Single(q=>q.Event==601&&q.Daily&&q.Id==0);
    Need(rule.Kind=="game connect"&&rule.Goal==1&&rule.City==0&&rule.Item==490020712&&rule.Count==40&&rule.Gold==500,"exact original daily login side reward catalogue");
    var before=Capture();var doc=Doc(before)??throw new InvalidOperationException("No actual original entry receipt");
    var prior=Payload(doc);var book=prior["Festivals"]![owner]!;
    Need(prior["Festivals"]!.AsObject().Count==1&&prior["Mails"]!.AsArray().Count==0&&
         book["Town601"]!["Version"]!.GetValue<long>()==1&&book["Pixel"]!["LastConnect"]!.GetValue<int>()==day&&
         book["Pixel"]!["Day"]!.GetValue<int>()==day&&book["Pixel"]!["Revision"]!.GetValue<long>()==1&&
         book["Pixel"]!["Today"]!["0"]!.GetValue<int>()==1&&book["Pixel"]!["DailyClaims"]!.GetValue<ulong>()==0&&
         book["Pixel"]!["OnceClaims"]!.GetValue<ulong>()==0&&book["Pixel"]!["PixelCoins"]!.GetValue<int>()==500,
         "actual own earned unclaimed daily entry fact, no other progress");
    var start=DateTimeOffset.UtcNow;
    var frames=await peer.Exchange(680,DailyClaimRequest());
    var end=DateTimeOffset.UtcNow;
    OwnReadyDay(day);var after=Capture();NoOtherPhysical(before,after);
    var saved=Doc(after)??throw new InvalidOperationException("Original claim document missing");
    Need(saved["Revision"]!.GetValue<long>()==doc["Revision"]!.GetValue<long>()+1,"one source claim document commit");
    var actual=Payload(saved);
    long next=prior["NextId"]!.GetValue<long>();
    var mails=actual["Mails"]!.AsArray();
    Need(mails.Count==1&&actual["NextId"]!.GetValue<long>()==next+1,"one actual own unclaimed source letter");
    var mail=mails[0]!;
    Need(mail["Id"]!.GetValue<long>()==next&&mail["ToCharId"]!.GetValue<int>()==role.Id&&
        mail["ToAccount"]!.GetValue<string>()==owner&&mail["Sender"]!.GetValue<string>()=="像素勇士大创造"&&
        mail["Title"]!.GetValue<string>()=="像素勇士大创造"&&mail["Body"]!.GetValue<string>()=="像素勇士大创造任务奖励已送达。"&&
        mail["Gold"]!.GetValue<long>()==0&&mail["Cera"]!.GetValue<long>()==0&&
        !mail["Read"]!.GetValue<bool>()&&!mail["Claimed"]!.GetValue<bool>()&&!mail["GoldClaimed"]!.GetValue<bool>()&&!mail["Saved"]!.GetValue<bool>()&&mail["OnlineProof"] is null,"exact actual current own unclaimed source reward only");
    Need(mail.AsObject().Select(x=>x.Key).OrderBy(x=>x).SequenceEqual(
        new[]{"Id","ToCharId","ToAccount","Sender","Title","Body","Gold","Cera","Items","CreatedAt","ExpiresAt","Read","Claimed","GoldClaimed","Saved"}.OrderBy(x=>x)),"exact original reward letter fields");
    long created=mail["CreatedAt"]!.GetValue<long>(),baseExpiry=mail["ExpiresAt"]!.GetValue<long>()-30*86400;
    Need(created>=start.ToUnixTimeSeconds()&&created<=end.ToUnixTimeSeconds()&&baseExpiry>=created&&baseExpiry<=end.ToUnixTimeSeconds(),"actual original reward mail dates");
    Need(mail["Items"]!.AsArray().Count==1,"one actual source own attachment");
    var item=mail["Items"]![0]!;
    Need(item["ItemId"]!.GetValue<long>()==rule.Item&&item["Count"]!.GetValue<long>()==rule.Count&&
        !item["Claimed"]!.GetValue<bool>()&&item["RawItem"] is null&&item["Transfer"] is null&&item["GmGear"] is null&&
        item.AsObject().Select(x=>x.Key).OrderBy(x=>x).SequenceEqual(new[]{"RawItem","Transfer","ItemId","Count","Claimed"}.OrderBy(x=>x)),"exact unclaimed source attachment fields");
    // Compare whole durable document, not just reward amount; use the
    // observed source mail only after all actual source fields checked above.
    book["Pixel"]!["DailyClaims"]=1UL;book["Pixel"]!["PixelCoins"]=1000;book["Pixel"]!["Revision"]=2L;
    prior["Mails"]!.AsArray().Add(mail.DeepClone());prior["NextId"]=next+1;
    Need(JsonNode.DeepEquals(prior,actual),"whole original document differs only earned daily claim bit, virtual Pixel coins and exact own mail");
    var reread=await ReadExactSource("ReadSide03Async",Current(),PixelEvent);
    Need(JsonNode.DeepEquals(reread,book),"actual source retained claimed view");Same(after,Capture());
    var result=frames.Where(f=>Key(f,0,99)||Key(f,0,488)||Key(f,0,1940)||Key(f,1,680)).ToArray();
    var ack=new byte[45];ack[0]=1;DailyClaimRequest().CopyTo(ack,1);
    string title=$"像素勇士大创造 · 复古像素碎片 ×40 已寄到「{role.Name}」邮箱";
    Need(result.Length==6&&result.All(f=>f[15]==0)&&Key(result[0],0,99)&&result[0].AsSpan(16).SequenceEqual(new byte[]{1,0})&&
        Key(result[1],0,488)&&result[1].AsSpan(16).SequenceEqual(SideFeedback(title,2))&&
        Key(result[2],0,488)&&result[2].AsSpan(16).SequenceEqual(SideFeedback(title,3))&&
        Key(result[3],0,1940)&&result[3].AsSpan(16).SequenceEqual(PixelView(true,true))&&
        Key(result[4],1,680)&&result[4].AsSpan(16).SequenceEqual(ack)&&
        Key(result[5],0,488)&&result[5].AsSpan(16).SequenceEqual(SideFeedback("像素勇士大创造 · 像素城镇金币 +500，已存入城镇。",2)),
        "exact original actual own source reward notification, claimed panel, ACK and virtual-coin feedback");
    Need(!frames.Any(f=>Key(f,0,13)||Key(f,0,14)||Key(f,0,53)),"no bag or player wallet output");
}
async Task RunSideClaim(){
    Encoding.RegisterProvider(CodePagesEncodingProvider.Instance);
    Configure(false);int day=ActualDay();JsonNode final;
    using(var peer=await Authenticate("closed-auth")){
        await SelectAndReady(peer,"closed-entry");
        await SideClaimRefusal(peer,day,"closed-before-entry",false,false,false);
        Configure(true);await Pulse(peer,"enabled-prior-view",true,true);
        await SideClaimRefusal(peer,day,"active-before-entry",true,false,false);
        await Enter(peer,day,0);await SideClaimOnce(peer,day);
        final=Capture();
        await SideClaimRefusal(peer,day,"active-duplicate",true,true,true);
        Configure(false);await Pulse(peer,"closed-again-pulse",false,true);
        await SideClaimRefusal(peer,day,"closed-after-claim",false,true,true);
        await Exit(peer);Same(final,Capture());
    }
    using(var fresh=await Authenticate("fresh-closed-auth")){
        await SelectAndReady(fresh,"fresh-closed-entry");Same(final,Capture());
        await SideClaimRefusal(fresh,day,"fresh-closed-duplicate",false,true,true);
        Configure(true);await Pulse(fresh,"reopened-claimed-pulse",true,true,true,true);
        await SideClaimRefusal(fresh,day,"fresh-active-duplicate",true,true,true);
        Configure(false);await Exit(fresh);Same(final,Capture());
    }
    Need(online.Count==0&&ActualDay()==day,"actual generated owner retired same day");
    Console.WriteLine("CSHARP_A144_PIXEL_SIDE_CLAIM_PASS actual_auth=2 actual_entry=1 daily_claim=1 duplicate_or_unqualified_denial=6 own_unclaimed_mail=1 source_virtual_coin_delta=500 no_other_physical_or_mail_attachment_claim=true");
}

try{
    if(sideClaimOnly){await RunSideClaim();return;}
    int day=ActualDay();
    using(var peer=await Authenticate("closed-auth")){
        await SelectAndReady(peer,"closed-entry");
        await Pulse(peer,"closed-pulse",false,false);
        Configure(true);
        await Pulse(peer,"enabled-prior-view",true,true);
        await Pulse(peer,"repeat-prior-view",false,false);
        await Enter(peer,day,0);
        await Enter(peer,day,1);
        if(thirdRepeat)await Enter(peer,day,2);
        var end=Capture();
        await Exit(peer);Same(end,Capture());
    }
    using(var fresh=await Authenticate("fresh-enabled-auth")){
        await SelectAndReady(fresh,"fresh-enabled-entry",enabled:true,entered:true);
        var actor=Current();var before=Capture();
        var book=await ReadExactSource("ReadSide03Async",actor,PixelEvent);
        Need(book["Town601"]!["Version"]!.GetValue<long>()==expectedEntries&&book["Town601"]!["NextTrip"]!.GetValue<long>()==0&&
             book["Town601"]!["Roster"]!.AsObject().Count==0&&book["Pixel"]!["Revision"]!.GetValue<long>()==1&&
             book["Pixel"]!["LastConnect"]!.GetValue<int>()==day&&ActualDay()==day,"fresh same owner true entry retained with no orphan");
        Same(before,Capture());
        if(receiptPath is not null){freshTown=book["Town601"]!.DeepClone();freshPixel=book["Pixel"]!.DeepClone();}
        Configure(false);await Pulse(fresh,"closed-again-pulse",false,true);
        var end=Capture();await Exit(fresh);Same(end,Capture());
    }
    Need(online.Count==0,"all generated owner sockets retired");
    if(receiptPath is not null){
        Need(priorPanelHex is not null&&receiptEntries.Count==expectedEntries&&freshPanelHex is {Length:>0}&&freshTown is not null&&freshPixel is not null,"all actual source entry receipt phases");
        using var output=new FileStream(receiptPath,FileMode.CreateNew,FileAccess.Write,FileShare.None);
        JsonSerializer.Serialize(output,new{Schema=1,SourceCommit=Pin,RustCommit=Environment.GetEnvironmentVariable("RUST_COMMIT"),Day=day,
            PriorPanelHex=priorPanelHex,Entries=receiptEntries,FreshPanelsHex=freshPanelHex,FreshTown601=freshTown,FreshPixel=freshPixel});
    }
    if(phaseProof)Console.WriteLine("CSHARP_PIXEL_TOWN_ENTRY_PHASE_PASS closed_c4_panel=0 closed_ready_panel=0 added_ready_panel=1 added_order=1 fresh_c4_panel=1 fresh_ready_duplicate=0 read_only=true");
    Console.WriteLine($"CSHARP_PIXEL_TOWN_ENTRY_PASS real_auth=2 prior_view=1 actual_entry=1 repeat_entry={expectedEntries-1} daily_fact_once=1 town_version={expectedEntries} canonical_assets_unchanged=1 fresh_reselect=1 no_trip=1 no_claim_mail_reward=1");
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

