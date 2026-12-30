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

// A146 source-only same-owner cross-event actual isolation, no state import.
const BindingFlags Private=BindingFlags.Instance|BindingFlags.NonPublic;
const string Pin="fd72e69992bcdf9cf46257469944832420df8a28";
void Need(bool ok,string stage){if(!ok){Console.Error.WriteLine("CSHARP_A146_CROSS_LEDGER_CHECK:"+stage);throw new InvalidOperationException("Original cross-event ledger invariant: "+stage);}}
Need(args.Length==1&&Environment.GetEnvironmentVariable("SOURCE_COMMIT")==Pin,"exact source/private directory");
Need(Regex.IsMatch(Environment.GetEnvironmentVariable("RUST_COMMIT")??"","^[0-9a-f]{40}$"),"exact native reference");
string Env(string key)=>Environment.GetEnvironmentVariable(key)??throw new InvalidOperationException("Generated fixture required");
string connection=Env("CN100_MYSQL_CONNECTION"),dbUser=Env("RUST_AUTH_TEST_USER");
var options=new MySqlConnectionStringBuilder(connection);
Need(Regex.IsMatch(dbUser,"^audit_[0-9a-f]{12}$")&&options.Server=="127.0.0.1"&&options.Port==33360&&options.UserID==dbUser&&Regex.IsMatch(options.Database,"^dnf100_a146_cross_ledger_source_[0-9]+$"),"isolated original MySQL");
var owner=Env("CN100_TEST_GAME_OWNER");var password=Env("CN100_TEST_GAME_PASSWORD");var mac=Env("CN100_TEST_GAME_MAC");
Need(Regex.IsMatch(owner,"^fixture_[0-9a-f]{12}$")&&Regex.IsMatch(password,"^[0-9a-f]{48}$")&&Regex.IsMatch(mac,"^[0-9a-f]{12}$"),"generated original owner");
var dir=Path.GetFullPath(args[0]);
Need(Directory.Exists(dir)&&Path.GetFileName(dir).StartsWith("pixel-cross-ledger-")&&!Directory.Exists(Path.Combine(dir,"world")),"private new fixture directory");
Need(OperatingSystem.IsLinux(),"private source cross-event fixture requires Linux");
string temp=Env("RUNNER_TEMP");
Need(Path.IsPathFullyQualified(temp)&&temp==Path.GetFullPath(temp)&&Directory.Exists(temp)&&
     Path.IsPathFullyQualified(args[0])&&args[0]==dir&&Path.GetDirectoryName(dir)==temp&&
     Regex.IsMatch(Path.GetFileName(dir),"^pixel-cross-ledger-[A-Za-z0-9]{6}$")&&
     (File.GetAttributes(temp)&FileAttributes.ReparsePoint)==0&&(File.GetAttributes(dir)&FileAttributes.ReparsePoint)==0&&
     File.GetUnixFileMode(dir)==(UnixFileMode.UserRead|UnixFileMode.UserWrite|UnixFileMode.UserExecute),
     "exact private generated source directory");
var config=new AppConfig();CharStore.InitializeMySql(config);
var log=new FileLog(Path.Combine(dir,"log"));var store=new CharStore(config,log,Path.Combine(dir,"world"));
Need(store.Counts()==(0,0)&&store.CreateAccount(owner,password),"fresh original account");
byte grow=CharStore.NormalizeCareer(2,1);
Need(grow==1&&SkillBranches.HasBranch(2,grow),"ordinary original creation branch");
var role=store.CreateCharacter(owner,"跨活动见证",2,0,grow)??throw new InvalidOperationException("Original ordinary creation denied");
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
const ushort PixelEvent=601,ShipEvent=2557;
Need(!initial.Events.Single(e=>e.Id==ShipEvent).Enabled,"original factory Ship closed");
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
    Console.WriteLine("CSHARP_A146_CROSS_LEDGER_STAGE:"+label);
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

async Task<byte[][]> SelectReady(Peer peer,string stage,int activity){
    Console.WriteLine("CSHARP_A146_CROSS_LEDGER_STAGE:"+stage);
    var select=await peer.Exchange(4,[0,0]);
    Need(select.Any(f=>Key(f,1,4)&&f[16]==1)&&select.Any(f=>Key(f,0,1)),"actual ordinary current owner selection");
    var actor=Current();
    Need(actor.EntryQuestSyncPending&&!actor.ChannelReconnect&&!actor.ChannelEntryAreaPending,"actual Town entry before ready");
    var before=Capture();var ready=await peer.Exchange(1715,new byte[16]);
    Need(ReferenceEquals(Current(),actor)&&actor.BackpackInitSent&&!actor.EntryQuestSyncPending&&
        ready.Any(f=>Key(f,1,1715)&&f[16]==1),"actual owner ready");
    var frames=select.Concat(ready).ToArray();
    Need(!frames.Any(f=>Key(f,0,1940))&&select.Count(f=>Key(f,0,2072))==(activity==ShipEvent?1:0)&&
        !ready.Any(f=>Key(f,0,2072)||Key(f,0,2074)),"only requested event source panel on real C4");
    Same(before,Capture());
    return frames;
}
int ActualDay(){
    var now=DateTimeOffset.UtcNow;
    int day=(int)typeof(GameServer).GetMethod("FestivalDay",BindingFlags.Static|BindingFlags.NonPublic)!.Invoke(null,[now])!;
    Need(day==DateOnly.FromDateTime(now.ToOffset(TimeSpan.FromHours(8)).DateTime.AddHours(-6)).DayNumber&&day>0,"actual original wall-clock day");
    return day;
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
async Task PixelPulse(Peer peer,string stage,bool visible,bool entered,bool claimed){
    Console.WriteLine("CSHARP_A146_CROSS_LEDGER_STAGE:"+stage);
    var actor=Current();Need(actor.BackpackInitSent&&!actor.EntryQuestSyncPending,"actual ready current actor");
    var before=Capture();var frames=await peer.Exchange(1715,new byte[16]);
    Need(frames.Any(f=>Key(f,1,1715)&&f[16]==1)&&ReferenceEquals(Current(),actor),"actual same source pulse");
    var panels=frames.Where(f=>Key(f,0,1940)).ToArray();
    Need(panels.Length==(visible?1:0)&&!frames.Any(f=>f[0]==0&&Op(f) is >=2072 and <=2076),"only isolated Pixel view");
    if(visible)Need(panels[0][15]==0&&panels[0].AsSpan(16).SequenceEqual(PixelView(entered,claimed)),"exact source current Pixel view");
    Need(frames.Count(f=>Key(f,0,108))==1,"actual changed event display");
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
async Task Enter(Peer peer,int day,int priorVersion){
    Need(priorVersion is >=0 and <=2,"fixed ordinary entry test stages");
    bool repeat=priorVersion>0;
    Console.WriteLine("CSHARP_A146_CROSS_LEDGER_STAGE:"+(priorVersion==0?"actual-entry":priorVersion==1?"same-day-repeat":"second-same-day-repeat"));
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
void Configure(int active){
    Console.WriteLine("CSHARP_A146_CROSS_LEDGER_STAGE:"+ (active==0?"operator-close":active==PixelEvent?"operator-pixel":"operator-ship"));
    Need(active is 0 or 601 or 2557,"only isolated original operator profile");
    var before=Capture();var prior=game.Activities.Read();
    var updated=game.Activities.Update(prior.Revision,active!=0,prior.Events.Select(e=>e with{Enabled=active!=0&&e.Id==active}).ToArray());
    Need(updated.Revision==prior.Revision+1&&updated.MasterEnabled==(active!=0)&&
        updated.Events.All(e=>e.Enabled==(active!=0&&e.Id==active))&&
        updated.Events.Where(e=>e.Id is 601 or 2557).All(e=>e.StartUtc==null&&e.EndUtc==null)&&
        updated.Events.Any(e=>e.Id==2403&&!e.Enabled),"only exact isolated dates and activity settings");
    var visible=game.Activities.VisibleEventIds();
    Need(visible.Contains(PixelEvent)==(active==PixelEvent)&&visible.Contains(ShipEvent)==(active==ShipEvent),"actual isolated original visibility");
    Same(before,Capture());
}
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
    Console.WriteLine("CSHARP_A146_CROSS_LEDGER_STAGE:"+stage);
    OwnReadyDay(day);
    Need(game.Activities.VisibleEventIds().Contains(PixelEvent)==active,"source actual event visibility");
    var before=Capture();
    var frames=await peer.Exchange(680,DailyClaimRequest());
    ReadOnlyClaimShape(frames,active,entered,claimed);
    NoForeignEventOutput(frames,PixelEvent);
    OwnReadyDay(day);Same(before,Capture());
}
async Task SideClaimOnce(Peer peer,int day){
    Console.WriteLine("CSHARP_A146_CROSS_LEDGER_STAGE:actual-daily-earned-claim");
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
    NoForeignEventOutput(frames,PixelEvent);
}
int RealMarket(int day){
    var start=game.Activities.Read().Events.Single(e=>e.Id==ShipEvent).StartUtc??DateTimeOffset.UnixEpoch;
    int anchor=DateOnly.FromDateTime(start.ToOffset(TimeSpan.FromHours(8)).DateTime.AddHours(-6)).DayNumber;
    return ((day-anchor)%49+49)%49;
}
int Value(byte[] b,int p)=>BinaryPrimitives.ReadInt32LittleEndian(b.AsSpan(p,4));
byte[] OriginalSerializer(int day){
    // Same actual current in-memory source Market, loaded through genuine
    // owner entry. This invokes only the fixed source pure packet projection.
    // No coordinates, random seeds, tokens or stored fields are supplied to
    // any game action; random payload is verified then discarded.
    var market=typeof(GameServer).GetField("_auctionState",Private)!.GetValue(game)??throw new InvalidDataException("Original market missing");
    var read=typeof(GameServer).GetMethod("ReadFestival",BindingFlags.Static|BindingFlags.NonPublic)!;
    var festival=read.Invoke(null,new[]{market,(object)owner})!;
    var fleet=festival.GetType().GetProperty("Air2557")!.GetValue(festival)!;
    var ship=festival.GetType().GetProperty("Ship")!.GetValue(festival)!;
    var project=typeof(GameServer).GetMethod("SkyPacket03",BindingFlags.Static|BindingFlags.NonPublic)!;
    return (byte[])project.Invoke(null,new[]{fleet,ship,(object)RealMarket(day)})!;
}
byte[] Body(byte[] frame){
    Need(frame[15] is 0 or 1,"actual source frame encoding");
    return frame[15]==1?Wire.ZlibDecompress(frame[16..]):frame[16..];
}
void CompareOnlyFleetDoc(JsonNode before,JsonNode after,JsonNode expected,int day){
    var beforeDoc=Doc(before);var afterDoc=Doc(after);
    Need(afterDoc!=null&&afterDoc["Revision"]!.GetValue<long>()==(beforeDoc?["Revision"]?.GetValue<long>()??0)+1,"one original auction document revision");
    var actual=Payload(afterDoc!);
    var current=actual["Festivals"]![owner]!;
    var fleet=current["Air2557"]!;
    var side=current["Ship"]!;
    Need(fleet["Day"]!.GetValue<int>()==day&&fleet["Version"]!.GetValue<long>()==1&&side["Day"]!.GetValue<int>()==day&&side["LastConnect"]!.GetValue<int>()==day&&side["Revision"]!.GetValue<long>()==1,"one real own first fleet day and login receipt");
    int[] boxes=fleet["BoxSites"]!.AsArray().Select(x=>x!.GetValue<int>()).ToArray();
    int[] treasures=fleet["TreasureSites"]!.AsArray().Select(x=>x!.GetValue<int>()).ToArray();
    Need(boxes.Length==10&&boxes.Distinct().Count()==10&&boxes.All(site=>FestivalRules.AirSites03(601).Contains(site)),"one real original chosen gift sites, no seed or collection");
    Need(treasures.Length==3&&Enumerable.Range(0,3).All(i=>FestivalRules.AirSites03(701+i).Contains(treasures[i])),"one real original treasure site per source object, no selection/action");
    var intended=expected["Festivals"]![owner]!;
    var expectedFleet=intended["Air2557"]!;
    expectedFleet["Day"]=day;expectedFleet["Version"]=1;expectedFleet["BoxSites"]=JsonSerializer.SerializeToNode(boxes);expectedFleet["TreasureSites"]=JsonSerializer.SerializeToNode(treasures);
    expectedFleet["Endurance"]=0;expectedFleet["Formations"]=FestivalRules.InitialBuild;expectedFleet["LastRumor"]=0;
    var expectedSide=intended["Ship"]!;
    expectedSide["Day"]=day;expectedSide["Revision"]=1;expectedSide["LastConnect"]=day;
    expectedSide["Today"]=new JsonObject{["1"]=1,["7"]=1};
    Need(JsonNode.DeepEquals(expected,actual),"complete original auction document only adds source default fleet and one own login fact");
    JsonNode WithoutAuction(JsonNode original){var clone=original.DeepClone();var docs=clone["Documents"]!.AsArray();var doc=Doc(clone);if(doc!=null)docs.Remove(doc);return clone;}
    Same(WithoutAuction(before),WithoutAuction(after));
}
byte[] ShipPanel(byte[] frame,int day,bool claimed){
    var body=Body(frame);
    Need(body.Length==0x2139&&body.SequenceEqual(OriginalSerializer(day)),"actual full source Ship view equals current source serializer");
    Need(Value(body,0)==RealMarket(day)&&Value(body,4)==1&&Value(body,8)==301&&Value(body,12)==301&&
        Value(body,0x2c)==1000&&Value(body,0x30)==0&&Value(body,0x38)==0,"actual unchanged first fleet");
    var rules=FestivalRules.SideQuests.Where(r=>r.Event==ShipEvent).ToArray();
    Need(rules.Length==45&&rules.Select(r=>r.Id).SequenceEqual(Enumerable.Range(1,45)),"fixed original Ship task order");
    for(int i=0;i<64;i++){
        int off=0x4d0+i*15;
        if(i>=rules.Length){Need(body.AsSpan(off,15).ToArray().All(x=>x==0),"unused Ship task slots zero");continue;}
        int id=rules[i].Id,count=id is 1 or 7?1:0;
        Need(Value(body,off)==id&&Value(body,off+4)==count&&body.AsSpan(off+8,5).ToArray().All(x=>x==0)&&
            body[off+13]==(id==1?1:0)&&body[off+14]==(claimed&&id==1?1:0),"exact original isolated login task and claim flag");
    }
    return body;
}
byte[] ShipClaimRequest()=>[0xfd,0x09,0,0,1,0,0,0];
void NoForeignEventOutput(byte[][] frames,ushort active){
    Need(!frames.Any(f=>f[0]==0&&(Op(f) is 13 or 14 or 53 or 1941 or 1944||
        (active==PixelEvent&&Op(f) is >=2072 and <=2076)||(active==ShipEvent&&Op(f)==1940))),"no foreign event or player asset output");
}
async Task ShipClaimRefusal(Peer peer,int day,bool active,byte[]? priorPanel){
    Console.WriteLine("CSHARP_A146_CROSS_LEDGER_STAGE:"+(active?"ship-duplicate":"ship-closed-cross-event"));
    OwnReadyDay(day);Need(game.Activities.VisibleEventIds().Contains(ShipEvent)==active,"exact original Ship visibility");
    var before=Capture();var frames=await peer.Exchange(680,ShipClaimRequest());
    var match=frames.Where(f=>Key(f,1,680)||Key(f,0,2072)||Key(f,0,488)).ToArray();
    int at=active?1:0;
    Need(match.Length==at+3&&Key(match[at],1,680)&&match[at][15]==0&&
        match[at].AsSpan(16).SequenceEqual(new byte[]{0,19,0,0xfd,0x09,0,0}),"exact source Ship refusal ACK");
    if(active)Need(priorPanel!=null&&Key(match[0],0,2072)&&ShipPanel(match[0],day,true).SequenceEqual(priorPanel),"exact unchanged claimed Ship full panel");
    string message=active?"飞空艇传说 · 请核对任务进度与已领标记，港口隐藏任务解锁特产，无需再领邮件。":"飞空艇传说 · 活动未开启。";
    Need(Key(match[at+1],0,488)&&match[at+1][15]==0&&match[at+1].AsSpan(16).SequenceEqual(SideFeedback(message,2))&&
        Key(match[at+2],0,488)&&match[at+2][15]==0&&match[at+2].AsSpan(16).SequenceEqual(SideFeedback(message,3)),"exact original own Ship refusal feedback");
    Need(!frames.Any(f=>Key(f,0,99)||Key(f,0,1940)||f[0]==0&&Op(f) is >=2073 and <=2076),"no claim or other event output");
    NoForeignEventOutput(frames,ShipEvent);
    OwnReadyDay(day);Same(before,Capture());
}
async Task<byte[]> ShipClaimOnce(Peer peer,int day,byte[] priorPanel){
    Console.WriteLine("CSHARP_A146_CROSS_LEDGER_STAGE:actual-ship-earned-claim");
    OwnReadyDay(day);
    var rule=FestivalRules.SideQuests.Single(q=>q.Event==2557&&q.Daily&&q.Id==1);
    Need(rule.Kind=="login"&&rule.Param==0&&rule.Goal==1&&rule.City==0&&rule.Item==490022037&&rule.Count==20&&rule.Gold==0,
        "fixed actual Ship daily login reward");
    var before=Capture();var priorDoc=Doc(before)??throw new InvalidOperationException("Actual Ship login document missing");
    var prior=Payload(priorDoc);var book=prior["Festivals"]![owner]!;
    Need(prior["Festivals"]!.AsObject().Count==1&&prior["Mails"]!.AsArray().Count==1&&
        book["Pixel"]!["DailyClaims"]!.GetValue<ulong>()==1&&book["Pixel"]!["PixelCoins"]!.GetValue<int>()==1000&&
        book["Pixel"]!["Revision"]!.GetValue<long>()==2&&book["Town601"]!["Version"]!.GetValue<long>()==1&&
        book["Ship"]!["Day"]!.GetValue<int>()==day&&book["Ship"]!["LastConnect"]!.GetValue<int>()==day&&
        book["Ship"]!["Revision"]!.GetValue<long>()==1&&book["Ship"]!["Today"]!["1"]!.GetValue<int>()==1&&
        book["Ship"]!["DailyClaims"]!.GetValue<ulong>()==0&&book["Ship"]!["OnceClaims"]!.GetValue<ulong>()==0&&
        book["Air2557"]!["Version"]!.GetValue<long>()==1,"actual prior separate earned Ship fact and retained claimed Pixel book");
    var priorShip=book["Ship"]!;int priorVirtual=priorShip["PixelCoins"]!.GetValue<int>();
    var start=DateTimeOffset.UtcNow;
    var frames=await peer.Exchange(680,ShipClaimRequest());
    var end=DateTimeOffset.UtcNow;
    OwnReadyDay(day);var after=Capture();NoOtherPhysical(before,after);
    var saved=Doc(after)??throw new InvalidOperationException("Actual original Ship claim document missing");
    Need(saved["Revision"]!.GetValue<long>()==priorDoc["Revision"]!.GetValue<long>()+1,"one source Ship reward document commit");
    var actual=Payload(saved);long next=prior["NextId"]!.GetValue<long>();
    var mails=actual["Mails"]!.AsArray();
    Need(mails.Count==2&&actual["NextId"]!.GetValue<long>()==next+1&&JsonNode.DeepEquals(mails[0],prior["Mails"]![0]),
        "exact prior Pixel letter retained with one new Ship letter");
    var mail=mails[1]!;
    Need(mail["Id"]!.GetValue<long>()==next&&mail["ToCharId"]!.GetValue<int>()==role.Id&&
        mail["ToAccount"]!.GetValue<string>()==owner&&mail["Sender"]!.GetValue<string>()=="飞空艇传说"&&
        mail["Title"]!.GetValue<string>()=="飞空艇传说"&&mail["Body"]!.GetValue<string>()=="飞空艇传说任务奖励已送达。"&&
        mail["Gold"]!.GetValue<long>()==0&&mail["Cera"]!.GetValue<long>()==0&&
        !mail["Read"]!.GetValue<bool>()&&!mail["Claimed"]!.GetValue<bool>()&&!mail["GoldClaimed"]!.GetValue<bool>()&&!mail["Saved"]!.GetValue<bool>()&&
        mail.AsObject().Select(x=>x.Key).OrderBy(x=>x).SequenceEqual(
            new[]{"Id","ToCharId","ToAccount","Sender","Title","Body","Gold","Cera","Items","CreatedAt","ExpiresAt","Read","Claimed","GoldClaimed","Saved"}.OrderBy(x=>x)),
        "actual exact own unclaimed Ship letter metadata");
    long created=mail["CreatedAt"]!.GetValue<long>(),baseExpiry=mail["ExpiresAt"]!.GetValue<long>()-30*86400;
    Need(created>=start.ToUnixTimeSeconds()&&created<=end.ToUnixTimeSeconds()&&baseExpiry>=created&&baseExpiry<=end.ToUnixTimeSeconds(),"actual original Ship mail date");
    Need(mail["Items"]!.AsArray().Count==1,"one actual source own Ship attachment");
    var item=mail["Items"]![0]!;
    Need(item["ItemId"]!.GetValue<long>()==rule.Item&&item["Count"]!.GetValue<long>()==rule.Count&&
        !item["Claimed"]!.GetValue<bool>()&&item["RawItem"] is null&&item["Transfer"] is null&&
        item.AsObject().Select(x=>x.Key).OrderBy(x=>x).SequenceEqual(new[]{"RawItem","Transfer","ItemId","Count","Claimed"}.OrderBy(x=>x)),
        "only exact own unclaimed Ship attachment");
    priorShip["DailyClaims"]=2UL;priorShip["Revision"]=2L;
    Need(priorShip["PixelCoins"]!.GetValue<int>()==priorVirtual,"no virtual Pixel currency change from Ship claim");
    prior["Mails"]!.AsArray().Add(mail.DeepClone());prior["NextId"]=next+1;
    Need(JsonNode.DeepEquals(prior,actual),"entire source document changes only Ship claim bit/revision and exact distinct own mail; Pixel book retained");
    var reread=await ReadExactSource("ReadSide03Async",Current(),ShipEvent);
    Need(JsonNode.DeepEquals(reread,book),"actual current source claimed Ship view and retained own Pixel book");Same(after,Capture());
    byte[] expectedPanel=priorPanel.ToArray();expectedPanel[0x4d0+14]=1;
    Need(expectedPanel.SequenceEqual(OriginalSerializer(day)),"only exact Ship login claim flag changes actual complete source view");
    var expectedTasks=expectedPanel.AsSpan(0,0x44).ToArray().Concat(expectedPanel.AsSpan(0x4d0,0x890-0x4d0).ToArray()).ToArray();
    var result=frames.Where(f=>Key(f,0,99)||Key(f,0,488)||Key(f,1,680)||f[0]==0&&Op(f) is >=2072 and <=2076).ToArray();
    var ack=new byte[45];ack[0]=1;ShipClaimRequest().CopyTo(ack,1);
    // Original AlarmMailboxAsync counts all current unexpired unread own mail.
    // Both the retained Pixel letter and this new Ship letter are unread.
    Need(result.Length==5&&Key(result[0],0,99)&&result[0][15]==0&&result[0].AsSpan(16).SequenceEqual(new byte[]{2,0})&&
        Key(result[1],0,488)&&Key(result[2],0,488)&&result[1][15]==0&&result[2][15]==0&&
        result[1].Length>=21&&result[1].Length==result[2].Length&&result[1][16]==2&&result[2][16]==3&&
        result[1].AsSpan(17).SequenceEqual(result[2].AsSpan(17))&&
        BinaryPrimitives.ReadInt32LittleEndian(result[1].AsSpan(17,4))==result[1].Length-21&&
        Key(result[3],0,2074)&&Body(result[3]).SequenceEqual(expectedTasks)&&
        Key(result[4],1,680)&&result[4][15]==0&&result[4].AsSpan(16).SequenceEqual(ack),
        "actual source Ship mail alarm/private feedback pair/tasks section/ACK order");
    string message=Encoding.GetEncoding(54936).GetString(result[1],21,result[1].Length-21);
    Need(message==$"飞空艇传说 · 13周年印章 ×20 已寄到「{role.Name}」邮箱",
        "actual Ship private own reward feedback recipient/count");
    NoForeignEventOutput(frames,ShipEvent);
    return expectedPanel;
}

try{
    Encoding.RegisterProvider(CodePagesEncodingProvider.Instance);
    Configure(0);int day=ActualDay();
    Need(DateOnly.FromDateTime(DateTimeOffset.UtcNow.AddMinutes(3).ToOffset(TimeSpan.FromHours(8)).DateTime.AddHours(-6)).DayNumber==day,"same actual service day margin");
    JsonNode retainedPixel,retainedBoth;
    using(var pixel=await Authenticate("pixel-closed-auth")){
        await SelectReady(pixel,"pixel-closed-entry",0);
        Configure(PixelEvent);await PixelPulse(pixel,"pixel-enabled",true,false,false);
        long tick=Environment.TickCount64;var started=DateTimeOffset.UtcNow;
        await Enter(pixel,day,0);await SideClaimOnce(pixel,day);
        Need(Environment.TickCount64-tick<8000&&(DateTimeOffset.UtcNow-started).TotalMilliseconds is >=0 and <8000,"real source before Pixel visitor due");
        retainedPixel=Capture();var book=Payload(Doc(retainedPixel)!)["Festivals"]![owner]!;
        Need(book["Ship"]!["Day"]!.GetValue<int>()==-1&&book["Ship"]!["Revision"]!.GetValue<long>()==0&&
            book["Air2557"]!["Day"]!.GetValue<int>()==-1&&book["Air2557"]!["Version"]!.GetValue<long>()==0,"actual untouched closed Ship ledger before activation");
        await ShipClaimRefusal(pixel,day,false,null);Same(retainedPixel,Capture());
        Need(Environment.TickCount64-tick<8000&&(DateTimeOffset.UtcNow-started).TotalMilliseconds is >=0 and <8000,"actual cross-event refusal before Pixel visitor due");
        Configure(0);await PixelPulse(pixel,"pixel-closed",false,true,true);Same(retainedPixel,Capture());
        await Exit(pixel);Same(retainedPixel,Capture());
    }
    Configure(ShipEvent);Same(retainedPixel,Capture());
    using(var shipPeer=await Authenticate("ship-fresh-auth")){
        Same(retainedPixel,Capture());
        var frames=await SelectReady(shipPeer,"ship-first-entry",ShipEvent);
        OwnReadyDay(day);
        var shipFirst=Capture();var expected=Payload(Doc(retainedPixel)!);
        CompareOnlyFleetDoc(retainedPixel,shipFirst,expected,day);
        var priorPanel=ShipPanel(frames.Single(f=>Key(f,0,2072)),day,false);
        var claimedPanel=await ShipClaimOnce(shipPeer,day,priorPanel);
        retainedBoth=Capture();
        await SideClaimRefusal(shipPeer,day,"pixel-closed-cross-event",false,true,true);
        await ShipClaimRefusal(shipPeer,day,true,claimedPanel);Same(retainedBoth,Capture());
        Configure(0);Same(retainedBoth,Capture());
        await Exit(shipPeer);Same(retainedBoth,Capture());
    }
    using(var fresh=await Authenticate("fresh-closed-auth")){
        await SelectReady(fresh,"fresh-closed-entry",0);Same(retainedBoth,Capture());
        Configure(PixelEvent);await PixelPulse(fresh,"pixel-claimed-reopen",true,true,true);
        await SideClaimRefusal(fresh,day,"pixel-duplicate-after-ship",true,true,true);
        Same(retainedBoth,Capture());
        Configure(0);await PixelPulse(fresh,"final-close",false,true,true);
        await Exit(fresh);Same(retainedBoth,Capture());
    }
    Need(online.Count==0&&ActualDay()==day,"same actual current owner day and complete retirement");
    Console.WriteLine("CSHARP_A146_CROSS_LEDGER_PASS actual_auth=3 actual_pixel_entry=1 actual_ship_login=1 pixel_claim=1 ship_claim=1 cross_closed_denials=2 duplicates=2 exact_own_unclaimed_mail=2 pixel_virtual_coin_delta=500 isolated_same_owner_ledgers=true no_other_physical_or_attachment_claim=true");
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

