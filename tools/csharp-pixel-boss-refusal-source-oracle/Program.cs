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

// Original source only. Current own generated ordinary Pixel actor,
// exact first source boss-reward refusal: no encounter, boss, defeat,
// paid entry, progression, claim, production or mail created.
// Only actual independent owned A091 first entry is a prerequisite.
const BindingFlags Private=BindingFlags.Instance|BindingFlags.NonPublic;
const string Pin="fd72e69992bcdf9cf46257469944832420df8a28";
void Need(bool ok,string stage){if(!ok){Console.Error.WriteLine("CSHARP_A097_PIXEL_BOSS_REFUSAL_CHECK:"+stage);throw new InvalidOperationException("Original Pixel boss refusal invariant: "+stage);}}
Need(args.Length==1&&Environment.GetEnvironmentVariable("SOURCE_COMMIT")==Pin,"exact source/private directory");
Need(Regex.IsMatch(Environment.GetEnvironmentVariable("RUST_COMMIT")??"","^[0-9a-f]{40}$"),"exact native reference");
string Env(string key)=>Environment.GetEnvironmentVariable(key)??throw new InvalidOperationException("Generated fixture required");
string connection=Env("CN100_MYSQL_CONNECTION"),dbUser=Env("RUST_AUTH_TEST_USER");
var options=new MySqlConnectionStringBuilder(connection);
Need(Regex.IsMatch(dbUser,"^audit_[0-9a-f]{12}$")&&options.Server=="127.0.0.1"&&options.Port==33360&&options.UserID==dbUser&&Regex.IsMatch(options.Database,"^dnf100_pixel_boss_refusal_source_[0-9]+$"),"isolated original MySQL");
var owner=Env("CN100_TEST_GAME_OWNER");var password=Env("CN100_TEST_GAME_PASSWORD");var mac=Env("CN100_TEST_GAME_MAC");
Need(Regex.IsMatch(owner,"^fixture_[0-9a-f]{12}$")&&Regex.IsMatch(password,"^[0-9a-f]{48}$")&&Regex.IsMatch(mac,"^[0-9a-f]{12}$"),"generated original owner");
var dir=Path.GetFullPath(args[0]);
Need(Directory.Exists(dir)&&Path.GetFileName(dir).StartsWith("pixel-boss-refusal-source-")&&!Directory.Exists(Path.Combine(dir,"world")),"private new fixture directory");
{
    if(!OperatingSystem.IsLinux())throw new PlatformNotSupportedException("Private source receipt requires Linux");
    string rawTemp=Env("RUNNER_TEMP"),temp=Path.GetFullPath(rawTemp);
    var folder=new DirectoryInfo(dir);
    Need(Path.IsPathFullyQualified(args[0])&&args[0]==dir&&Path.IsPathFullyQualified(rawTemp)&&rawTemp==temp&&Directory.Exists(temp)&&
         new DirectoryInfo(temp).LinkTarget==null&&folder.Parent?.FullName==temp&&folder.LinkTarget==null&&
         Regex.IsMatch(folder.Name,"^pixel-boss-refusal-source-[a-zA-Z0-9]{6}$")&&
         File.GetUnixFileMode(dir)==(UnixFileMode.UserRead|UnixFileMode.UserWrite|UnixFileMode.UserExecute),
         "exact private direct source directory");
}
var config=new AppConfig();CharStore.InitializeMySql(config);
var log=new FileLog(Path.Combine(dir,"log"));var store=new CharStore(config,log,Path.Combine(dir,"world"));
Need(store.Counts()==(0,0)&&store.CreateAccount(owner,password),"fresh original account");
byte grow=CharStore.NormalizeCareer(2,1);
Need(grow==1&&SkillBranches.HasBranch(2,grow),"ordinary original creation branch");
var role=store.CreateCharacter(owner,"像素领奖见证",2,0,grow)??throw new InvalidOperationException("Original ordinary creation denied");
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
// Actual original frames only; private bounded digest, never source state.
void Same(JsonNode before,JsonNode after)=>Need(JsonNode.DeepEquals(before,after),"read-only panel durable state");
GameSession Current(){
    Need(online.Count==1&&online.TryGetValue(role.Id,out _),"only one original generated online owner");
    var actor=online[role.Id];
    Need(actor.Account==owner&&actor.Selected?.Id==role.Id&&actor.Selected.AccountId==owner&&actor.Authed&&actor.Phase=="Town"&&actor.IsLoopback&&actor.PartyId==0&&actor.SpecialRunKind==0&&(bool)typeof(GameServer).GetMethod("CurrentPlayer",Private)!.Invoke(game,[actor])!,"actual current same owner");
    return actor;
}
async Task<Peer> Connect(){var peer=new Peer();await peer.Client.ConnectAsync((IPEndPoint)listener.LocalEndpoint);using var timeout=new CancellationTokenSource(TimeSpan.FromSeconds(20));if(!Key(await peer.Read(timeout.Token),1,1))throw new InvalidOperationException("Original connection greeting required");return peer;}
async Task<Peer> Authenticate(string label){
    Console.WriteLine("CSHARP_A097_PIXEL_BOSS_REFUSAL_STAGE:"+label);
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
    Console.WriteLine("CSHARP_A097_PIXEL_BOSS_REFUSAL_STAGE:"+stage);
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
const int Material=10;
byte[] PixelView(int stage){
    Need(stage is >=0 and <=1,"fixed source proof stage");
    var original=FestivalRules.PixelBuildings;
    Need(original.Length==7&&FestivalRules.PixelGold==500&&FestivalRules.PixelMaxFatigue==156,"original default town metadata");
    var homes=original;
    var people=FestivalRules.PixelPeople;
    var unlocked=Enumerable.Range(10000,16).Where(id=>Enumerable.Range(0,people.Length/3).Any(i=>
        people[3*i]==id&&homes.Any(h=>h[0]==people[3*i+1]&&h[3]>=people[3*i+2]))).ToArray();
    Need(unlocked.SequenceEqual(new[]{10000,10001,10002,10003}),"source actual default display heroes");
    var data=new byte[0x34ec];data[0]=1;
    void Put(int at,int value)=>BinaryPrimitives.WriteInt32LittleEndian(data.AsSpan(at,4),value);
    void Coord(int at,int value)=>BinaryPrimitives.WriteInt16LittleEndian(data.AsSpan(at,2),(short)value);
    Put(8,500);Put(0xc,homes.Length);
    for(int i=0;i<homes.Length;i++){int p=0x10+12*i;Put(p,homes[i][0]);Coord(p+4,homes[i][1]);Coord(p+6,homes[i][2]);data[p+8]=(byte)homes[i][3];}
    Put(0xe20,unlocked.Length);
    for(int i=0;i<unlocked.Length;i++){int p=0xe24+80*i;Put(p,unlocked[i]);Put(p+4,1);Put(p+12,156);Put(p+32,1000);}
    Put(0x1324,1);Put(0x1328,Material);Put(0x132c,10);
    if(stage>=1){Put(0x343c,1);for(int i=0;i<3;i++)Put(0x345c+8*i,1);}
    return data;
}
async Task Pulse(Peer peer,string stage,bool visible,bool changed,int pixelStage=0){
    Console.WriteLine("CSHARP_A097_PIXEL_BOSS_REFUSAL_STAGE:"+stage);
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
    Console.WriteLine("CSHARP_A097_PIXEL_BOSS_REFUSAL_STAGE:actual-entry");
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
    Console.WriteLine("CSHARP_A097_PIXEL_BOSS_REFUSAL_STAGE:"+(enabled?"operator-enable":"operator-close"));
    var before=Capture();
    var prior=game.Activities.Read();
    var original=prior.Events.Single(e=>e.Id==PixelEvent);
    // Isolated source operator configuration only. Keep actual dates, use
    // normal source wall clock and visibility, not a test timestamp.
    var updated=game.Activities.Update(prior.Revision,enabled,prior.Events.Select(e=>e with{Enabled=enabled&&e.Id==PixelEvent}).ToArray());
    var actual=updated.Events.Single(e=>e.Id==PixelEvent);
    Need(updated.Revision==prior.Revision+1&&updated.MasterEnabled==enabled&&actual.Enabled==enabled&&
        actual.StartUtc==original.StartUtc&&actual.EndUtc==original.EndUtc&&actual.StartUtc is null&&actual.EndUtc is null&&
        updated.Events.Single(e=>e.Id==2403).Enabled==false&&updated.Events.Where(e=>e.Enabled).All(e=>e.Id==PixelEvent),"original default isolated operator settings only");
    var now=DateTimeOffset.UtcNow;
    int day=(int)typeof(GameServer).GetMethod("FestivalDay",BindingFlags.Static|BindingFlags.NonPublic)!.Invoke(null,[now])!;
    Need(day==DateOnly.FromDateTime(now.ToOffset(TimeSpan.FromHours(8)).DateTime.AddHours(-6)).DayNumber&&day>0,"actual original wall-clock FestivalDay");
    Need(game.Activities.Enabled(PixelEvent)==enabled,"original operator visibility only");
    Need(game.Activities.VisibleEventIds().Contains(PixelEvent)==enabled,"original event visibility");
    Same(before,Capture());
}

byte[] Feedback(string reason,byte mode){
    Encoding.RegisterProvider(CodePagesEncodingProvider.Instance);
    var text=Encoding.GetEncoding(54936).GetBytes(reason);
    byte[] body=new byte[5+text.Length];body[0]=mode;
    BinaryPrimitives.WriteUInt32LittleEndian(body.AsSpan(1),checked((uint)text.Length));text.CopyTo(body,5);
    return body;
}
async Task RefuseBoss(Peer peer,int day,string stage,bool active,bool entered){
    Console.WriteLine("CSHARP_A097_PIXEL_BOSS_REFUSAL_STAGE:"+stage);
    var actor=Current();var selected=actor.Selected!;
    Need(actor.BackpackInitSent&&!actor.EntryQuestSyncPending&&actor.Town==38&&actor.Area==1&&selected.Id==role.Id&&
        selected.AccountId==owner&&selected.Level==1&&selected.Job==2&&CharStore.GetGrowType(selected)==1&&ActualDay()==day&&
        game.Activities.VisibleEventIds().Contains(PixelEvent)==active,
        "actual ordinary ready owner and real source day");
    var boss=FestivalRules.PixelBosses.Single(x=>x.Mission==0);
    Need(boss.Monster==30200&&boss.Route==1,"exact source first boss catalogue slot only");
    var before=Capture();
    var doc=Doc(before);
    if(entered){
        Need(doc!=null,"actual real prior source entry");
        var payload=Payload(doc!);
        var book=payload["Festivals"]![owner]!;
        var town=book["Town601"]!;
        Need(payload["Festivals"]!.AsObject().Count==1&&payload["Mails"]!.AsArray().Count==0&&
            town["Version"]!.GetValue<long>()==1&&town["Roster"]!.AsObject().Count==0&&town["NextTrip"]!.GetValue<long>()==0&&
            town["BossWins"]!.AsArray().Count==0&&town["UnclaimedBossWins"]!.AsObject().Count==0&&town["PendingFirstSouls"]!.AsObject().Count==0&&
            book["Pixel"]!["PixelBossMask"]!.GetValue<int>()==0&&book["Pixel"]!["PixelCoins"]!.GetValue<int>()==500&&
            book["Pixel"]!["Day"]!.GetValue<int>()==day&&book["Pixel"]!["Today"]!["0"]!.GetValue<int>()==1,
            "actual source only entry fact and no boss completion or reward entitlement");
        if(active){
            var observed=await ReadExactSource("ReadSide03Async",actor,PixelEvent);
            Need(JsonNode.DeepEquals(book,observed),"actual current owner source book equals durable prior");
            Same(before,Capture());
        }
    }
    // All three decoded i32 fields are explicitly interpreted by fixed
    // source HandlePixel03Async, C680 tab1 slot0 (not daily tab2).
    byte[] request=new byte[12];
    BinaryPrimitives.WriteInt32LittleEndian(request,PixelEvent);
    BinaryPrimitives.WriteInt32LittleEndian(request.AsSpan(4),1);
    BinaryPrimitives.WriteInt32LittleEndian(request.AsSpan(8),0);
    var frames=await peer.Exchange(680,request);
    var result=frames.Where(f=>Key(f,1,680)||Key(f,0,1940)||Key(f,0,488)).ToArray();
    byte[] ack=[0,19,0,0x59,2,0,0];
    int off=active?2:1;
    string reason=active?"像素勇士大创造 · 请先完成对应讨伐，每份已领取的奖励不能重复领取。":"像素勇士大创造 · 活动未开启。";
    Need(result.Length==off+2&&result.All(f=>f[15]==0)&&
        Key(result[0],1,680)&&result[0].AsSpan(16).SequenceEqual(ack)&&
        Key(result[off],0,488)&&result[off].AsSpan(16).SequenceEqual(Feedback(reason,2))&&
        Key(result[off+1],0,488)&&result[off+1].AsSpan(16).SequenceEqual(Feedback(reason,3)),
        "exact original boss-unqualified refusal ACK and own private feedback");
    if(active)Need(Key(result[1],0,1940)&&result[1].AsSpan(16).SequenceEqual(PixelView(1)),
        "exact original no boss completion default entered panel");
    Need(!frames.Any(f=>f[0]==0&&Op(f) is 13 or 14 or 53 or 99 or 1941),
        "no source visitor asset or reward mail output");
    Need(ReferenceEquals(Current(),actor)&&ActualDay()==day,"actual same source owner/day");
    Same(before,Capture());
}
try{
    Configure(false);int day=ActualDay();JsonNode? retained=null;
    using(var first=await Authenticate("closed-auth")){
        await SelectAndReady(first,"closed-entry");await Pulse(first,"closed-pulse",false,false);
        await RefuseBoss(first,day,"closed",false,false);
        Configure(true);await Pulse(first,"enabled-prior-view",true,true);
        long started=Environment.TickCount64;var wall=DateTimeOffset.UtcNow;
        await Enter(first,day);retained=Capture();
        await RefuseBoss(first,day,"active-unqualified",true,true);
        await RefuseBoss(first,day,"active-repeat",true,true);
        Need(Environment.TickCount64-started<8000&&(DateTimeOffset.UtcNow-wall).TotalMilliseconds is >=0 and <8000,
            "real actual source before visitor due");
        Same(retained,Capture());Configure(false);await Pulse(first,"closed-again-pulse",false,true);
        Same(retained,Capture());await Exit(first);Same(retained,Capture());
    }
    using(var fresh=await Authenticate("fresh-closed-auth")){
        await SelectAndReady(fresh,"fresh-closed-entry");
        Same(retained!,Capture());
        await RefuseBoss(fresh,day,"fresh-closed",false,true);
        await Exit(fresh);Same(retained!,Capture());
    }
    Need(online.Count==0&&ActualDay()==day,"all genuine source owner sockets retired same day");
    Console.WriteLine("CSHARP_A097_PIXEL_BOSS_REFUSAL_PASS real_auth=2 actual_entry=1 source_C680=4 closed=2 unqualified=2 exact_own_doc_commits=1 no_boss_combat_reward_asset=true all_refusal_no_write=4");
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

