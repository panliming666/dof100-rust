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

// Original source only: actual generated current ordinary owner normal
// original Pixel entry, one legal existing-menu decoration paid solely from
// genuine already-held original local Pixel coins, then actual explicit
// removal (no refund). No balance seed, purchase outside the window, reward,
// material alteration, sale, trip or battle.
const BindingFlags Private=BindingFlags.Instance|BindingFlags.NonPublic;
const string Pin="fd72e69992bcdf9cf46257469944832420df8a28";
void Need(bool ok,string stage){if(!ok){Console.Error.WriteLine("CSHARP_PIXEL_DECORATION_CHECK:"+stage);throw new InvalidOperationException("Original Pixel decoration invariant: "+stage);}}
bool interruptedPlacement=args.Length==2&&args[1]=="--interrupted-placement";
Need((args.Length==1||interruptedPlacement)&&Environment.GetEnvironmentVariable("SOURCE_COMMIT")==Pin,"exact source/private directory");
Need(Regex.IsMatch(Environment.GetEnvironmentVariable("RUST_COMMIT")??"","^[0-9a-f]{40}$"),"exact native reference");
string Env(string key)=>Environment.GetEnvironmentVariable(key)??throw new InvalidOperationException("Generated fixture required");
string connection=Env("CN100_MYSQL_CONNECTION"),dbUser=Env("RUST_AUTH_TEST_USER");
var options=new MySqlConnectionStringBuilder(connection);
Need(Regex.IsMatch(dbUser,"^audit_[0-9a-f]{12}$")&&options.Server=="127.0.0.1"&&options.Port==33360&&options.UserID==dbUser&&Regex.IsMatch(options.Database,"^dnf100_pixel_decoration_source_[0-9]+$"),"isolated original MySQL");
var owner=Env("CN100_TEST_GAME_OWNER");var password=Env("CN100_TEST_GAME_PASSWORD");var mac=Env("CN100_TEST_GAME_MAC");
Need(Regex.IsMatch(owner,"^fixture_[0-9a-f]{12}$")&&Regex.IsMatch(password,"^[0-9a-f]{48}$")&&Regex.IsMatch(mac,"^[0-9a-f]{12}$"),"generated original owner");
var dir=Path.GetFullPath(args[0]);
Need(Directory.Exists(dir)&&Path.GetFileName(dir).StartsWith("pixel-decoration-source-")&&!Directory.Exists(Path.Combine(dir,"world")),"private new fixture directory");
if(interruptedPlacement){
    var temp=Path.GetFullPath(Env("RUNNER_TEMP"));
    Need(OperatingSystem.IsLinux()&&Path.IsPathFullyQualified(args[0])&&args[0]==dir&&
         Path.GetDirectoryName(dir)==temp&&Regex.IsMatch(Path.GetFileName(dir),"^pixel-decoration-source-[A-Za-z0-9]{6}$")&&
         (File.GetAttributes(dir)&FileAttributes.ReparsePoint)==0&&
         File.GetUnixFileMode(dir)==(UnixFileMode.UserRead|UnixFileMode.UserWrite|UnixFileMode.UserExecute),
         "private generated interrupted source directory");
}
var config=new AppConfig();CharStore.InitializeMySql(config);
var log=new FileLog(Path.Combine(dir,"log"));var store=new CharStore(config,log,Path.Combine(dir,"world"));
Need(store.Counts()==(0,0)&&store.CreateAccount(owner,password),"fresh original account");
byte grow=CharStore.NormalizeCareer(2,1);
Need(grow==1&&SkillBranches.HasBranch(2,grow),"ordinary original creation branch");
var role=store.CreateCharacter(owner,"像素装饰见证",2,0,grow)??throw new InvalidOperationException("Original ordinary creation denied");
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
    Console.WriteLine("CSHARP_PIXEL_DECORATION_STAGE:"+label);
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
    Console.WriteLine("CSHARP_PIXEL_DECORATION_STAGE:"+stage);
    var select=await peer.Exchange(4,[0,0]);
    Need(select.Any(f=>Key(f,1,4)&&f[16]==1)&&select.Any(f=>Key(f,0,1)),"actual original own selection");
    var actor=Current();
    Need(actor.EntryQuestSyncPending&&!actor.ChannelReconnect&&!actor.ChannelEntryAreaPending,"actual Town entry before ready");
    var before=Capture();
    var ready=await peer.Exchange(1715,new byte[16]);
    actor=Current();
    Need(actor.BackpackInitSent&&!actor.EntryQuestSyncPending,"real Town ready completed");
    var panels=select.Concat(ready).Where(f=>Key(f,0,1940)).ToArray();
    if(enabled)Need(panels.Length>=1&&panels.All(f=>f.AsSpan(16).SequenceEqual(PixelView(pixelStage))),"actual original selected owner's canonical Pixel view");
    else Need(panels.Length==0,"closed pixel view absent");
    Same(before,Capture());
}
int ActualDay(){
    var now=DateTimeOffset.UtcNow;
    int day=(int)typeof(GameServer).GetMethod("FestivalDay",BindingFlags.Static|BindingFlags.NonPublic)!.Invoke(null,[now])!;
    Need(day==DateOnly.FromDateTime(now.ToOffset(TimeSpan.FromHours(8)).DateTime.AddHours(-6)).DayNumber&&day>0,"actual original wall-clock day");
    return day;
}
const int Decoration=23100, Menu=20015, Tool=20016, PlaceX=7, PlaceY=9;
byte[] PixelView(int stage){
    Need(stage is >=0 and <=3,"fixed source decoration stage");
    var original=FestivalRules.PixelBuildings;
    Need(original.Length==7&&FestivalRules.PixelGold==500&&FestivalRules.PixelMaxFatigue==156,"original canonical town metadata");
    var homes=stage==2?original.Append(new[]{Decoration,PlaceX,PlaceY,1}).ToArray():original;
    var people=FestivalRules.PixelPeople;
    var unlocked=Enumerable.Range(10000,16).Where(id=>Enumerable.Range(0,people.Length/3).Any(i=>
        people[3*i]==id&&homes.Any(h=>h[0]==people[3*i+1]&&h[3]>=people[3*i+2]))).ToArray();
    Need(unlocked.SequenceEqual(new[]{10000,10001,10002,10003}),"original default display hero set unchanged");
    var data=new byte[0x34ec];data[0]=1;
    void Put(int at,int value)=>BinaryPrimitives.WriteInt32LittleEndian(data.AsSpan(at,4),value);
    void Coord(int at,int value)=>BinaryPrimitives.WriteInt16LittleEndian(data.AsSpan(at,2),(short)value);
    Put(8,stage>=2?0:500);Put(0xc,homes.Length);
    for(int i=0;i<homes.Length;i++){int p=0x10+12*i;Put(p,homes[i][0]);Coord(p+4,homes[i][1]);Coord(p+6,homes[i][2]);data[p+8]=(byte)homes[i][3];}
    Put(0xe20,unlocked.Length);
    for(int i=0;i<unlocked.Length;i++){int p=0xe24+80*i;Put(p,unlocked[i]);Put(p+4,1);Put(p+12,156);Put(p+32,1000);}
    Put(0x1324,1);Put(0x1328,10);Put(0x132c,10);
    if(stage>=1){Put(0x343c,1);for(int i=0;i<3;i++)Put(0x345c+8*i,1);}
    return data;
}
async Task Pulse(Peer peer,string stage,bool visible,bool changed,int pixelStage=0){
    Console.WriteLine("CSHARP_PIXEL_DECORATION_STAGE:"+stage);
    var actor=Current();Need(actor.BackpackInitSent&&!actor.EntryQuestSyncPending,"already ready current actor");
    var before=Capture();var frames=await peer.Exchange(1715,new byte[16]);
    Need(frames.Any(f=>Key(f,1,1715)&&f[16]==1),"actual source current pulse");
    Need(ReferenceEquals(Current(),actor)&&actor.BackpackInitSent&&!actor.EntryQuestSyncPending,"same ready actor");
    var panels=frames.Where(f=>Key(f,0,1940)).ToArray();
    if(visible)Need(panels.Length==1&&panels[0].AsSpan(16).SequenceEqual(PixelView(pixelStage)),"exact original owner window prior or persisted entry");
    else Need(panels.Length==0,"no absent or duplicate pixel window");
    Need(frames.Any(f=>Key(f,0,108))==changed,"actual source visibility change");
    Same(before,Capture());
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
    Console.WriteLine("CSHARP_PIXEL_DECORATION_STAGE:actual-entry");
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
    Console.WriteLine("CSHARP_PIXEL_DECORATION_STAGE:"+(enabled?"operator-enable":"operator-close"));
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
}
async Task<byte[]> ActualAction(Peer peer,int day,string label,byte[] body,JsonNode expectedBook,int expectedStage){
    Console.WriteLine("CSHARP_PIXEL_DECORATION_STAGE:"+label);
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
    return panels[0][16..];
}
async Task Deny(Peer peer,string label,byte[] body){
    Console.WriteLine("CSHARP_PIXEL_DECORATION_STAGE:"+label);
    var actor=Current();var before=Capture();
    var frames=await peer.Exchange(681,body);RequireAck(frames,body,false);
    Need(!frames.Any(f=>Key(f,0,1940))&&ReferenceEquals(Current(),actor),"denied original action no town update");
    Same(before,Capture());
}
async Task<JsonNode> Place(Peer peer,int day,byte[] actualVisible){
    var actor=Current();Need(actualVisible.SequenceEqual(PixelView(1)),"actual original visible prior legal layout");
    // Read only the original fixed source menu/instance rule. No arbitrary
    // prop ID, balance or coordinate is generated in the source state.
    var sourceRule=typeof(GameServer).GetMethod("PixelDecoration03",BindingFlags.Static|BindingFlags.NonPublic)!.Invoke(null,[Decoration])??throw new InvalidOperationException("Original fixed decoration unavailable");
    var rule=JsonSerializer.SerializeToNode(sourceRule,sourceRule.GetType())!;
    Need(rule["Menu"]!.GetValue<int>()==Menu&&rule["Width"]!.GetValue<int>()==1&&rule["Height"]!.GetValue<int>()==1&&
         Decoration>=rule["First"]!.GetValue<int>()&&Decoration<=rule["Last"]!.GetValue<int>()&&rule["Gold"]!.GetValue<int>()==500&&
         rule["Count"]!.GetValue<int>()==0&&rule["Hall"]!.GetValue<int>()==1,"original exact first decoration source cost and legal instance");
    var sourceTask=(Task)typeof(GameServer).GetMethod("ReadSide03Async",Private)!.Invoke(game,[actor,PixelEvent])!;
    await sourceTask;var sourceBook=sourceTask.GetType().GetProperty("Result")!.GetValue(sourceTask)!;
    var sourceTown=sourceBook.GetType().GetProperty("Town601")!.GetValue(sourceBook)!;
    var homes=sourceTown.GetType().GetProperty("Homes")!.GetValue(sourceTown)!;
    Need((bool)typeof(GameServer).GetMethod("PixelLand03",BindingFlags.Static|BindingFlags.NonPublic)!.Invoke(null,[homes,PlaceX,PlaceY,1,1])!,
        "actual original visible empty legal ground");
    var old=await ReadExactSource("ReadSide03Async",actor,PixelEvent);
    Need(old["Town601"]!["Version"]!.GetValue<long>()==1&&old["Town601"]!["Homes"]!.AsArray().Count==7&&
         old["Town601"]!["Bag"]!.AsObject().Count==1&&old["Town601"]!["Bag"]!["10"]!.GetValue<int>()==10&&
         old["Pixel"]!["PixelCoins"]!.GetValue<int>()==500,"actual canonical original coin balance legitimately held");
    var placed=old.DeepClone();placed["Town601"]!["Version"]=2;
    placed["Town601"]!["Homes"]!.AsArray().Add(JsonSerializer.SerializeToNode(new{Id=Decoration,X=PlaceX,Y=PlaceY,Level=1}));
    placed["Pixel"]!["PixelCoins"]=0;
    byte[] place=Action(1,Decoration,PlaceX,PlaceY);
    var placedVisible=await ActualAction(peer,day,"actual-paid-decoration",place,placed,2);
    Need(placedVisible.SequenceEqual(PixelView(2))&&BitConverter.ToInt32(placedVisible,0x10+12*7)==Decoration&&BitConverter.ToInt16(placedVisible,0x14+12*7)==PlaceX&&
         BitConverter.ToInt16(placedVisible,0x16+12*7)==PlaceY&&BitConverter.ToInt32(placedVisible,8)==0,"actual source placed exact owned instance and current coin zero");
    await Deny(peer,"duplicate-place-denied",place);
    // Original tool requires the actual current owned placed same coordinates,
    // not a different instance or any invented ownership. Incorrect adjacent
    // coordinate is a normal original rejection and must not refund.
    await Deny(peer,"wrong-coordinate-remove-denied",Action(3,Decoration,Tool,PlaceX+1,PlaceY));
    return placed;
}
async Task RemovePlaced(Peer peer,int day,JsonNode placed){
    var removed=placed.DeepClone();removed["Town601"]!["Version"]=3;
    removed["Town601"]!["Homes"]!.AsArray().RemoveAt(7);
    await ActualAction(peer,day,"actual-remove-no-refund",Action(3,Decoration,Tool,PlaceX,PlaceY),removed,3);
    await Deny(peer,"duplicate-remove-denied",Action(3,Decoration,Tool,PlaceX,PlaceY));
}
try{
    int day=ActualDay();JsonNode? retained=null;
    using(var peer=await Authenticate("closed-auth")){
        await SelectAndReady(peer,"closed-entry");await Pulse(peer,"closed-pulse",false,false);
        Configure(true);await Pulse(peer,"enabled-prior-view",true,true);
        byte[] entered=await Enter(peer,day);
        var placed=await Place(peer,day,entered);
        if(!interruptedPlacement)await RemovePlaced(peer,day,placed);
        retained=Capture();await Exit(peer);Same(retained,Capture());
        if(interruptedPlacement){
            using var resumed=await Authenticate("placed-recovery-auth");
            await SelectAndReady(resumed,"placed-recovery-entry",enabled:true,pixelStage:2);
            Same(retained,Capture());
            var actor=Current();
            Need(ActualDay()==day&&actor.Selected?.AccountId==owner&&JsonNode.DeepEquals(placed,await ReadExactSource("ReadSide03Async",actor,PixelEvent)),"actual same own fresh persisted placement");
            Same(retained,Capture());
            await RemovePlaced(resumed,day,placed);
            retained=Capture();await Exit(resumed);Same(retained,Capture());
        }
    }
    using(var fresh=await Authenticate("fresh-enabled-auth")){
        await SelectAndReady(fresh,"fresh-enabled-entry",enabled:true,pixelStage:3);
        Same(retained!,Capture());
        var book=await ReadExactSource("ReadSide03Async",Current(),PixelEvent);
        Need(book["Town601"]!["Version"]!.GetValue<long>()==3&&book["Town601"]!["Homes"]!.AsArray().Count==7&&
             !book["Town601"]!["Homes"]!.AsArray().Any(h=>h!["Id"]!.GetValue<int>()==Decoration)&&book["Pixel"]!["PixelCoins"]!.GetValue<int>()==0&&
             book["Town601"]!["Bag"]!.AsObject().Count==1&&book["Town601"]!["Bag"]!["10"]!.GetValue<int>()==10&&book["Town601"]!["Roster"]!.AsObject().Count==0&&
             book["Town601"]!["NextTrip"]!.GetValue<long>()==0&&ActualDay()==day,"actual original consumed currency and removal persist without extra asset or refund");
        Configure(false);await Pulse(fresh,"closed-again-pulse",false,true);
        var end=Capture();await Exit(fresh);Same(end,Capture());
    }
    Need(online.Count==0,"all generated owner sockets retired");
    if(interruptedPlacement)Console.WriteLine("CSHARP_PIXEL_DECORATION_INTERRUPTED_PASS real_auth=3 original_entry=1 actual_owned_balance=500 legal_place=1 source_cost=500 placed_relogin_zero=1 duplicate_place_denied=1 wrong_remove_denied=1 actual_fresh_remove=1 refund=0 duplicate_remove_denied=1 exact_own_doc_commits=3 fresh_retained=1 no_extra_asset_mail_reward=1");
    else Console.WriteLine("CSHARP_PIXEL_DECORATION_PASS real_auth=2 original_entry=1 actual_owned_balance=500 legal_place=1 source_cost=500 duplicate_place_denied=1 wrong_remove_denied=1 actual_remove=1 refund=0 duplicate_remove_denied=1 exact_own_doc_commits=3 fresh_retained=1 no_extra_asset_mail_reward=1");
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

