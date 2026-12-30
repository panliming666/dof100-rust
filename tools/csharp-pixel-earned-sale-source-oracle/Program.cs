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

// Original source only: same generated ordinary owner earns one product via
// the proven free placement and actual held-material recipe, then a genuine
// original naturally generated visitor can buy that sole stock. No seeded
// goods/guest/coins, forced randomness, client clock changes, purchase or claim.
const BindingFlags Private=BindingFlags.Instance|BindingFlags.NonPublic;
const string Pin="fd72e69992bcdf9cf46257469944832420df8a28";
void Need(bool ok,string stage){if(!ok){Console.Error.WriteLine("CSHARP_PIXEL_EARNED_SALE_CHECK:"+stage);throw new InvalidOperationException("Original Pixel earned stock sale invariant: "+stage);}}
Need(args.Length==1&&Environment.GetEnvironmentVariable("SOURCE_COMMIT")==Pin,"exact source/private directory");
Need(Regex.IsMatch(Environment.GetEnvironmentVariable("RUST_COMMIT")??"","^[0-9a-f]{40}$"),"exact native reference");
string Env(string key)=>Environment.GetEnvironmentVariable(key)??throw new InvalidOperationException("Generated fixture required");
string connection=Env("CN100_MYSQL_CONNECTION"),dbUser=Env("RUST_AUTH_TEST_USER");
var options=new MySqlConnectionStringBuilder(connection);
Need(Regex.IsMatch(dbUser,"^audit_[0-9a-f]{12}$")&&options.Server=="127.0.0.1"&&options.Port==33360&&options.UserID==dbUser&&Regex.IsMatch(options.Database,"^dnf100_pixel_earned_sale_source_[0-9]+$"),"isolated original MySQL");
var owner=Env("CN100_TEST_GAME_OWNER");var password=Env("CN100_TEST_GAME_PASSWORD");var mac=Env("CN100_TEST_GAME_MAC");
Need(Regex.IsMatch(owner,"^fixture_[0-9a-f]{12}$")&&Regex.IsMatch(password,"^[0-9a-f]{48}$")&&Regex.IsMatch(mac,"^[0-9a-f]{12}$"),"generated original owner");
var dir=Path.GetFullPath(args[0]);
Need(Directory.Exists(dir)&&Path.GetFileName(dir).StartsWith("pixel-earned-sale-source-")&&!Directory.Exists(Path.Combine(dir,"world")),"private new fixture directory");
var config=new AppConfig();CharStore.InitializeMySql(config);
var log=new FileLog(Path.Combine(dir,"log"));var store=new CharStore(config,log,Path.Combine(dir,"world"));
Need(store.Counts()==(0,0)&&store.CreateAccount(owner,password),"fresh original account");
byte grow=CharStore.NormalizeCareer(2,1);
Need(grow==1&&SkillBranches.HasBranch(2,grow),"ordinary original creation branch");
var role=store.CreateCharacter(owner,"像素成交见证",2,0,grow)??throw new InvalidOperationException("Original ordinary creation denied");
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
    Console.WriteLine("CSHARP_PIXEL_EARNED_SALE_STAGE:"+label);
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
    Console.WriteLine("CSHARP_PIXEL_EARNED_SALE_STAGE:"+stage);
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
const int Shop=20004, Product=500, Material=10, BuildX=7, BuildY=9;
byte[] PixelView(int stage){
    Need(stage is >=0 and <=4,"fixed source proof stage");
    var original=FestivalRules.PixelBuildings;
    Need(original.Length==7&&FestivalRules.PixelGold==500&&FestivalRules.PixelMaxFatigue==156,"original default town metadata");
    var homes=stage>=2?original.Append(new[]{Shop,BuildX,BuildY,1}).ToArray():original;
    var people=FestivalRules.PixelPeople;
    var unlocked=Enumerable.Range(10000,16).Where(id=>Enumerable.Range(0,people.Length/3).Any(i=>
        people[3*i]==id&&homes.Any(h=>h[0]==people[3*i+1]&&h[3]>=people[3*i+2]))).ToArray();
    Need(unlocked.SequenceEqual(stage>=2?new[]{10000,10001,10002,10003,10007}:new[]{10000,10001,10002,10003}),"source actual default display heroes and only original shop unlock");
    var data=new byte[0x34ec];data[0]=1;
    void Put(int at,int value)=>BinaryPrimitives.WriteInt32LittleEndian(data.AsSpan(at,4),value);
    void Coord(int at,int value)=>BinaryPrimitives.WriteInt16LittleEndian(data.AsSpan(at,2),(short)value);
    Put(8,stage>=4?525:500);Put(0xc,homes.Length);
    for(int i=0;i<homes.Length;i++){int p=0x10+12*i;Put(p,homes[i][0]);Coord(p+4,homes[i][1]);Coord(p+6,homes[i][2]);data[p+8]=(byte)homes[i][3];}
    Put(0xe20,unlocked.Length);
    for(int i=0;i<unlocked.Length;i++){int p=0xe24+80*i;Put(p,unlocked[i]);Put(p+4,1);Put(p+12,156);Put(p+32,1000);}
    Put(0x1324,stage==3?2:1);Put(0x1328,Material);Put(0x132c,stage>=3?9:10);
    if(stage==3){Put(0x1330,Product);Put(0x1334,1);}
    if(stage>=1){Put(0x343c,1);for(int i=0;i<3;i++)Put(0x345c+8*i,1);}
    if(stage>=3){Put(0x343c+8*2,1);for(int i=6;i<=8;i++)Put(0x345c+8*i,1);}
    return data;
}
async Task Pulse(Peer peer,string stage,bool visible,bool changed,int pixelStage=0){
    Console.WriteLine("CSHARP_PIXEL_EARNED_SALE_STAGE:"+stage);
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
    Console.WriteLine("CSHARP_PIXEL_EARNED_SALE_STAGE:actual-entry");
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
    Console.WriteLine("CSHARP_PIXEL_EARNED_SALE_STAGE:"+(enabled?"operator-enable":"operator-close"));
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
    Console.WriteLine("CSHARP_PIXEL_EARNED_SALE_STAGE:"+label);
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
    Console.WriteLine("CSHARP_PIXEL_EARNED_SALE_STAGE:"+label);
    var actor=Current();var before=Capture();
    var frames=await peer.Exchange(681,body);RequireAck(frames,body,false);
    Need(!frames.Any(f=>Key(f,0,1940))&&ReferenceEquals(Current(),actor),"denied original action no town update");
    Same(before,Capture());
}
async Task<byte[]> Build(Peer peer,int day,byte[] actualVisible){
    var actor=Current();Need(actualVisible.SequenceEqual(PixelView(1)),"actual original visible prior town layout");
    int script=(int)typeof(GameServer).GetMethod("PixelBuildingScript03",BindingFlags.Static|BindingFlags.NonPublic)!.Invoke(null,[Shop])!;
    var spec=FestivalRules.Houses.Single(h=>h.Id==script);var cost=FestivalRules.BuildingCost.Single(p=>p.House==script&&p.Level==0);
    Need(script==20013&&spec.W==3&&spec.H==3&&cost.Price==0&&cost.Count==0&&cost.Base==1,"original canonical free building gate only");
    var sourceTask=(Task)typeof(GameServer).GetMethod("ReadSide03Async",Private)!.Invoke(game,[actor,PixelEvent])!;
    await sourceTask;var sourceBook=sourceTask.GetType().GetProperty("Result")!.GetValue(sourceTask)!;
    var sourceTown=sourceBook.GetType().GetProperty("Town601")!.GetValue(sourceBook)!;
    var homes=sourceTown.GetType().GetProperty("Homes")!.GetValue(sourceTown)!;
    // Source pure land check of actual original current homes. It does
    // not assign location; the legitimate client placement is sent below.
    Need((bool)typeof(GameServer).GetMethod("PixelLand03",BindingFlags.Static|BindingFlags.NonPublic)!.Invoke(null,[homes,BuildX,BuildY,spec.W,spec.H])!,
        "actual source placed on legal ground with current original occupancy");
    var old=await ReadExactSource("ReadSide03Async",actor,PixelEvent);var expected=old.DeepClone();
    Need(old["Town601"]!["Version"]!.GetValue<long>()==1&&old["Town601"]!["Bag"]!["10"]!.GetValue<int>()==10&&
         old["Pixel"]!["PixelCoins"]!.GetValue<int>()==500&&old["Town601"]!["Homes"]!.AsArray().Count==7,"actual canonical prior source owned stock and build capacity");
    expected["Town601"]!["Version"]=2;expected["Town601"]!["Homes"]!.AsArray().Add(JsonSerializer.SerializeToNode(new{Id=Shop,X=BuildX,Y=BuildY,Level=1}));
    expected["Pixel"]!["Revision"]=2;
    var body=Action(1,Shop,BuildX,BuildY);
    var emitted=await ActualAction(peer,day,"actual-free-build",body,expected,2);
    await Deny(peer,"duplicate-build-denied",body);
    return emitted;
}
async Task Produce(Peer peer,int day,byte[] actualVisible){
    Need(actualVisible.SequenceEqual(PixelView(2)),"actual source visible freely built store");
    var recipe=FestivalRules.Products.Single(r=>r.Item==Product);
    Need(recipe.House==20013&&recipe.Level==1&&recipe.Limit==9999&&recipe.Costs.SequenceEqual(new[]{Material,1}),"exact original material recipe");
    var old=await ReadExactSource("ReadSide03Async",Current(),PixelEvent);
    Need(old["Town601"]!["Version"]!.GetValue<long>()==2&&old["Town601"]!["Homes"]!.AsArray().Any(h=>h!["Id"]!.GetValue<int>()==Shop&&h["Level"]!.GetValue<int>()==1)&&
         old["Town601"]!["Bag"]!["10"]!.GetValue<int>()==10&&!old["Town601"]!["Bag"]!.AsObject().ContainsKey("500"),"actual original prior owned material and source building");
    var expected=old.DeepClone();
    expected["Town601"]!["Version"]=3;expected["Town601"]!["Bag"]!["10"]=9;expected["Town601"]!["Bag"]!["500"]=1;
    expected["Pixel"]!["Revision"]=3;expected["Pixel"]!["Today"]!["2"]=1;
    for(int i=6;i<=8;i++)expected["Pixel"]!["Total"]![i.ToString()]=1;
    await ActualAction(peer,day,"actual-held-material-production",Action(11,Product,1),expected,3);
    await Deny(peer,"insufficient-material-denied",Action(11,Product,10));
}
async Task<(int Profile,int Number,int Hunger,int Joy,int Money,long Earliest,long Latest)> NaturalVisitor(Peer peer,int day){
    Console.WriteLine("CSHARP_PIXEL_EARNED_SALE_STAGE:real-timer-wait");
    var stopwatch=System.Diagnostics.Stopwatch.StartNew();long begin=DateTimeOffset.UtcNow.ToUnixTimeMilliseconds();
    await Task.Delay(10_600);
    Need(stopwatch.ElapsedMilliseconds>=10_000&&DateTimeOffset.UtcNow.ToUnixTimeMilliseconds()-begin>=10_000,"actual untouched original visitor wait");
    Console.WriteLine("CSHARP_PIXEL_EARNED_SALE_STAGE:natural-visitor");
    var actor=Current();var before=Capture();
    long earliest=DateTimeOffset.UtcNow.ToUnixTimeSeconds();
    var frames=await peer.Exchange(1715,new byte[16]);
    long latest=DateTimeOffset.UtcNow.ToUnixTimeSeconds();
    Need(ReferenceEquals(Current(),actor)&&ActualDay()==day&&frames.Any(f=>Key(f,1,1715)&&f.AsSpan(16).SequenceEqual(new byte[]{1,0,0,0,0})),"actual current own pulse after natural elapsed");
    var notice=frames.Where(f=>Key(f,0,1941)).ToArray();
    Need(notice.Length==1&&notice[0][16..].Length==24,"one genuine original natural visitor");
    var body=notice[0][16..];
    Need(BitConverter.ToInt32(body,0)==1&&BitConverter.ToInt32(body,8)==1,"source actual first visitor creation");
    int profile=BitConverter.ToInt32(body,4),number=BitConverter.ToInt32(body,8),hunger=BitConverter.ToInt32(body,12),joy=BitConverter.ToInt32(body,16),money=BitConverter.ToInt32(body,20);
    var table=FestivalRules.PixelVisitors03;
    Need(table.Length%13==0&&FestivalRules.PixelCustomerCaps03[0]==3,"actual original level1 hall source capacity");
    var rows=Enumerable.Range(0,table.Length/13).Select(i=>13*i).Where(i=>table[i]==profile).ToArray();
    Need(rows.Length==1,"actual source original randomly selected visitor profile");
    int at=rows[0];Need(table[at+1]>0&&hunger>=table[at+5]&&hunger<=table[at+6]&&joy>=table[at+9]&&joy<=table[at+10]&&
         money>=table[at+2]&&money<=table[at+3],"actual emitted original visitor values");
    Need(!frames.Any(f=>Key(f,0,14)||Key(f,0,99)||Key(f,1,681)),"natural visitor no transaction assets or mail");
    Same(before,Capture());
    return (profile,number,hunger,joy,money,earliest,latest);
}
void RequireSaleAck(byte[][] frames,byte[] action,bool ok,int price){
    if(!ok){RequireAck(frames,action,false);return;}
    // Original successful visit ACK contains the actual source price, not
    // a client-selected price. The request itself contains no price.
    byte[] reply=new byte[20];action.CopyTo(reply,0);BinaryPrimitives.WriteInt32LittleEndian(reply.AsSpan(16),price);
    RequireAck(frames,reply,true);
}
async Task Sell(Peer peer,int day,(int Profile,int Number,int Hunger,int Joy,int Money,long Earliest,long Latest) guest){
    Console.WriteLine("CSHARP_PIXEL_EARNED_SALE_STAGE:actual-earned-sale");
    var actor=Current();Need(actor.BackpackInitSent&&!actor.EntryQuestSyncPending&&ActualDay()==day,"actual same ready owner before sale");
    var before=Capture();var original=await ReadExactSource("EnsureAuctionStateAsync");var old=await ReadExactSource("ReadSide03Async",actor,PixelEvent);Same(before,Capture());
    // Only the actual one product from the preceding ordinary paid-material
    // creation is accepted. Do not seed material, stock, building, visitor
    // or select a different random visitor if this real one cannot afford it.
    Need(old["Town601"]!["Version"]!.GetValue<long>()==3&&old["Town601"]!["Bag"]!.AsObject().Count==2&&
         old["Town601"]!["Bag"]!["10"]!.GetValue<int>()==9&&old["Town601"]!["Bag"]!["500"]!.GetValue<int>()==1&&
         old["Town601"]!["Homes"]!.AsArray().Any(h=>h!["Id"]!.GetValue<int>()==Shop&&h["Level"]!.GetValue<int>()==1)&&
         old["Pixel"]!["PixelCoins"]!.GetValue<int>()==500,"actual prior genuine source sole stock and lawful shop");
    var sale=FestivalRules.PixelSales03[Product];Need(sale.Cost==25&&sale.Hunger==0&&sale.Joy==10,"fixed original source product sale rule");
    var recipe=FestivalRules.Products.Single(p=>p.Item==Product);
    Need(recipe.House==20013&&recipe.Level==1&&FestivalRules.Products.Where(p=>p.House==recipe.House&&p.Level<=1&&old["Town601"]!["Bag"]?[p.Item.ToString()]?.GetValue<int>()>0).Select(p=>p.Item).SequenceEqual(new[]{Product}),
        "source actual sole eligible stock, no random stock reroll");
    long earliest=DateTimeOffset.UtcNow.ToUnixTimeSeconds();
    Need(guest.Money>=sale.Cost&&earliest-guest.Earliest<Math.Min(guest.Hunger,guest.Joy)-3,"actual emitted original live visitor can afford held product");
    var action=Action(8,guest.Number,Shop);var frames=await peer.Exchange(681,action);
    long latest=DateTimeOffset.UtcNow.ToUnixTimeSeconds();var after=Capture();
    Need(ReferenceEquals(Current(),actor)&&ActualDay()==day,"same current owner actual sale");
    RequireSaleAck(frames,action,true,sale.Cost);
    var visitors=frames.Where(f=>Key(f,0,1941)).ToArray();
    Need(visitors.Length==1&&visitors[0][16..].Length==24,"actual original visitor update after sale");
    var update=visitors[0][16..];
    int hunger=BitConverter.ToInt32(update,12),joy=BitConverter.ToInt32(update,16),money=BitConverter.ToInt32(update,20);
    int age=guest.Hunger-hunger;
    long minAge=Math.Max(0,earliest-guest.Latest),maxAge=Math.Max(0,latest-guest.Earliest);
    Need(BitConverter.ToInt32(update,0)==0&&BitConverter.ToInt32(update,4)==guest.Profile&&BitConverter.ToInt32(update,8)==guest.Number&&
         age>=minAge&&age<=maxAge&&joy==guest.Joy-age+sale.Joy&&money==guest.Money-sale.Cost&&hunger>0&&joy>0&&money>0,
         "exact actual current visitor source age and cost/joy update");
    var panels=frames.Where(f=>Key(f,0,1940)).ToArray();
    Need(panels.Length==1&&panels[0][16..].Length==0x34ec&&Array.IndexOf(frames,visitors[0])<Array.IndexOf(frames,panels[0])&&Array.IndexOf(frames,panels[0])<Array.FindIndex(frames,f=>Key(f,1,681)),"source actual visitor update and town view preceding ACK");
    var shown=panels[0][16..];int viewHunger=BitConverter.ToInt32(shown,0x326c+8),viewJoy=BitConverter.ToInt32(shown,0x326c+12);
    int viewAge=hunger-viewHunger;
    Need(viewAge>=0&&viewAge<=latest-earliest&&viewJoy==joy-viewAge&&viewHunger>0&&viewJoy>0,
        "same actual visitor ages only by real source interval in town view");
    var expectedView=PixelView(4);
    void Put(int offset,int value)=>BinaryPrimitives.WriteInt32LittleEndian(expectedView.AsSpan(offset,4),value);
    Put(0x3268,1);Put(0x326c,guest.Profile);Put(0x3270,guest.Number);Put(0x3274,viewHunger);Put(0x3278,viewJoy);Put(0x327c,money);
    Need(shown.SequenceEqual(expectedView),"exact complete source own town sale view");
    NoOtherPhysical(before,after);
    var previous=Doc(before)??throw new InvalidOperationException("Actual earned material book missing");
    var actualDoc=Doc(after)??throw new InvalidOperationException("Actual original sale book missing");
    Need(actualDoc["Revision"]!.GetValue<long>()==previous["Revision"]!.GetValue<long>()+1,"one original own sale document commit");
    var expected=old.DeepClone();expected["Town601"]!["Version"]=4;expected["Town601"]!["Bag"]!.AsObject().Remove("500");expected["Pixel"]!["PixelCoins"]=525;
    original["Festivals"]![owner]=expected.DeepClone();
    var actual=Payload(actualDoc);
    Need(actual["Mails"]!.AsArray().Count==0&&actual["Festivals"]!.AsObject().Count==1&&JsonNode.DeepEquals(original,actual),"exact whole source document sole earned stock debit and actual 25 pixel coins");
    Need(JsonNode.DeepEquals(expected,await ReadExactSource("ReadSide03Async",actor,PixelEvent)),"actual persisted source sale");
    Same(after,Capture());
    Console.WriteLine("CSHARP_PIXEL_EARNED_SALE_STAGE:duplicate-or-empty");
    // Source may reject a same-second duplicate, or reply zero when the
    // natural second boundary passes and no product remains. Both are
    // distinct real original no-write outcomes, not time-controlled retries.
    var duplicateBefore=Capture();
    var duplicate=await peer.Exchange(681,action);
    var duplicateAck=duplicate.Single(f=>Key(f,1,681));
    Need(duplicateAck[16] is 0 or 1,"original duplicate or empty response");
    RequireSaleAck(duplicate,action,duplicateAck[16]==1,0);
    Need(!duplicate.Any(f=>Key(f,0,1940)||Key(f,0,1941)),"duplicate or empty source no visitor or town mutation");
    Same(duplicateBefore,Capture());
}
try{
    int day=ActualDay();JsonNode? retained=null;
    using(var peer=await Authenticate("closed-auth")){
        await SelectAndReady(peer,"closed-entry");await Pulse(peer,"closed-pulse",false,false);
        Configure(true);await Pulse(peer,"enabled-prior-view",true,true);
        byte[] entered=await Enter(peer,day);
        byte[] built=await Build(peer,day,entered);
        await Produce(peer,day,built);
        var stock=Capture();var guest=await NaturalVisitor(peer,day);Same(stock,Capture());
        await Sell(peer,day,guest);
        retained=Capture();await Exit(peer);Same(retained,Capture());
    }
    using(var fresh=await Authenticate("fresh-enabled-auth")){
        await SelectAndReady(fresh,"fresh-enabled-entry",enabled:true,pixelStage:4);
        Same(retained!,Capture());
        var book=await ReadExactSource("ReadSide03Async",Current(),PixelEvent);
        Need(book["Town601"]!["Version"]!.GetValue<long>()==4&&book["Town601"]!["Bag"]!["10"]!.GetValue<int>()==9&&!book["Town601"]!["Bag"]!.AsObject().ContainsKey("500")&&
             book["Pixel"]!["PixelCoins"]!.GetValue<int>()==525&&book["Town601"]!["Roster"]!.AsObject().Count==0&&book["Town601"]!["NextTrip"]!.GetValue<long>()==0&&ActualDay()==day,"actual earned sale retained without orphan or extra grant");
        Configure(false);await Pulse(fresh,"closed-again-pulse",false,true);
        var end=Capture();await Exit(fresh);Same(end,Capture());
    }
    Need(online.Count==0,"all generated owner sockets retired");
    Console.WriteLine("CSHARP_PIXEL_EARNED_SALE_PASS real_auth=2 original_entry=1 original_free_shop=1 original_held_product=1 natural_visitor=1 actual_sale=1 source_price=25 sole_stock_debit=1 duplicate_or_empty_zero_write=1 fresh_retained=1 no_purchase_claim_reward=1");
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

