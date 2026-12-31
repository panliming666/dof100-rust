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
// changed only in this disposable fixture. Normal closed login first, then truly enabled original fresh auth/C4; no time or task seed, battle, claim or reward.
const BindingFlags Private=BindingFlags.Instance|BindingFlags.NonPublic;
const string Pin="fd72e69992bcdf9cf46257469944832420df8a28";
void Need(bool ok,string stage){if(!ok)throw new InvalidOperationException("Original Airship paid rumor invariant: "+stage);}
Need(args.Length==1&&Environment.GetEnvironmentVariable("SOURCE_COMMIT")==Pin,"exact source/private directory");
Need(Regex.IsMatch(Environment.GetEnvironmentVariable("RUST_COMMIT")??"","^[0-9a-f]{40}$"),"exact native reference");
string Env(string key)=>Environment.GetEnvironmentVariable(key)??throw new InvalidOperationException("Generated fixture required");
string connection=Env("CN100_MYSQL_CONNECTION"),dbUser=Env("RUST_AUTH_TEST_USER");
var options=new MySqlConnectionStringBuilder(connection);
Need(Regex.IsMatch(dbUser,"^audit_[0-9a-f]{12}$")&&options.Server=="127.0.0.1"&&options.Port==33360&&options.UserID==dbUser&&Regex.IsMatch(options.Database,"^dnf100_o027_activity_disconnect_source_[0-9]+$"),"isolated original MySQL");
var owner=Env("CN100_TEST_GAME_OWNER");var password=Env("CN100_TEST_GAME_PASSWORD");var mac=Env("CN100_TEST_GAME_MAC");
Need(Regex.IsMatch(owner,"^fixture_[0-9a-f]{12}$")&&Regex.IsMatch(password,"^[0-9a-f]{48}$")&&Regex.IsMatch(mac,"^[0-9a-f]{12}$"),"generated original owner");
var dir=Path.GetFullPath(args[0]);
Need(OperatingSystem.IsLinux()&&Path.IsPathFullyQualified(args[0])&&args[0]==dir&&Path.GetDirectoryName(dir)==Path.GetFullPath(Env("RUNNER_TEMP"))&&Regex.IsMatch(Path.GetFileName(dir),"^o027-activity-disconnect-source-[A-Za-z0-9]{6}$")&&Directory.Exists(dir)&&(File.GetAttributes(dir)&FileAttributes.ReparsePoint)==0&&File.GetUnixFileMode(dir)==(UnixFileMode.UserRead|UnixFileMode.UserWrite|UnixFileMode.UserExecute)&&!Directory.Exists(Path.Combine(dir,"world")),"private generated source directory");
var config=new AppConfig();CharStore.InitializeMySql(config);
var log=new FileLog(Path.Combine(dir,"log"));var store=new CharStore(config,log,Path.Combine(dir,"world"));
Need(store.Counts()==(0,0)&&store.CreateAccount(owner,password),"fresh original account");
byte grow=CharStore.NormalizeCareer(2,1);
Need(grow==1&&SkillBranches.HasBranch(2,grow),"ordinary original creation branch");
var role=store.CreateCharacter(owner,"飞空艇资料见证",2,0,grow)??throw new InvalidOperationException("Original ordinary creation denied");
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
const ushort Event=2557;
Need(!initial.MasterEnabled&&!initial.Events.Single(e=>e.Id==Event).Enabled&&!game.Activities.VisibleEventIds().Contains(Event),"original factory Airship closed");
var rules=FestivalRules.SideQuests.Where(r=>r.Event==Event).ToArray();
Need(rules.Length==45&&rules.Select(r=>r.Id).SequenceEqual(Enumerable.Range(1,45)),"exact source side rule order 45/64 rows");
Need(rules[0].Daily&&rules[0].Kind=="login"&&rules[0].Goal==1&&rules[6].Daily&&rules[6].Kind=="clear all daily"&&rules[6].Goal==6,"exact source initial login and completion counter rules");
byte[] Body(byte[] frame){
    Need(frame[15] is 0 or 1,"source frame encoding");
    return frame[15]==1?Wire.ZlibDecompress(frame[16..]):frame[16..];
}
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
    Console.WriteLine("CSHARP_O027_STAGE:"+label);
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

var actualPanels=new List<byte[]>();
byte[]? paidPanel=null;
int RealMarket(int day){
    var start=game.Activities.Read().Events.Single(e=>e.Id==Event).StartUtc??DateTimeOffset.UnixEpoch;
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
void ExactPanel(byte[] frame,int day,bool paid=false){
    var b=Body(frame);Need(b.Length==0x2139&&b.SequenceEqual(OriginalSerializer(day)),"full actual original own N2072 equals source serializer");
    Need(Value(b,0)==RealMarket(day)&&Value(b,4)==1&&Value(b,8)==301&&Value(b,12)==301&&Value(b,0x28)==2&&Value(b,0x2c)==(paid?995:1000)&&Value(b,0x30)==0&&Value(b,0x38)==0&&Value(b,0x3c)==0&&Value(b,0x40)==0,"source default fleet state only");
    for(int n=0;n<5;n++)Need(Value(b,0x44+4*n)==-1,"source no active ships");
    Need(Value(b,0x58)==205&&Value(b,0x5c)==0&&b[0x60]==0,"source initial docked inactive ship");
    Need(b.AsSpan(0xd0,0x4d0-0xd0).ToArray().All(x=>x==0),"source initial zero cargo");
    // The source panel has 64 slots; source rules occupy 1..45 in order.
    // Current login is the only completed mission; daily aggregate counts
    // that one completed fact, not a claimed reward. All flags are exact.
    for(int i=0;i<64;i++){
        int off=0x4d0+15*i;
        if(i>=rules.Length){Need(b.AsSpan(off,15).ToArray().All(x=>x==0),"source unused mission slots zero");continue;}
        int id=rules[i].Id,count=(id==1||id==7||(paid&&(id==37||id==40)))?1:0;
        Need(Value(b,off)==id&&Value(b,off+4)==count&&b.AsSpan(off+8,5).ToArray().All(x=>x==0)&&b[off+13]==(id==1?1:0)&&b[off+14]==0,"exact source own mission row and unclaimed flag");
    }
    if(paid)Need(paidPanel!=null&&b.SequenceEqual(paidPanel),"same actual source paid retained fleet/no reroll");
    else {if(actualPanels.Count>0)Need(b.SequenceEqual(actualPanels[0]),"same actual day no reroll or changed fleet panel");actualPanels.Add(b);}
}
async Task SelectAndReady(Peer peer,string stage,bool enabled,int day,bool paid=false){
    Console.WriteLine("CSHARP_O027_STAGE:"+stage);
    var select=await peer.Exchange(4,[0,0]);
    Need(select.Any(f=>Key(f,1,4)&&f[16]==1)&&select.Any(f=>Key(f,0,1)),"actual original own selection");
    var actor=Current();
    Need(actor.EntryQuestSyncPending&&!actor.ChannelReconnect&&!actor.ChannelEntryAreaPending,"actual Town entry before ready");
    var beforeReady=Capture();var ready=await peer.Exchange(1715,new byte[16]);
    Need(ReferenceEquals(Current(),actor)&&actor.BackpackInitSent&&!actor.EntryQuestSyncPending,"real same owner Town ready completed");
    var panels=select.Where(f=>Key(f,0,2072)).ToArray();
    Need(!ready.Any(f=>Key(f,0,2072)||Key(f,0,2074)),"readiness does not duplicate source C4 fleet/mission status");
    if(enabled){Need(panels.Length==1,"actual original enabled C4 full fleet/mission panel");ExactPanel(panels[0],day,paid);}
    else Need(panels.Length==0,"closed Airship panel not sent");
    Same(beforeReady,Capture());
}
async Task Pulse(Peer peer,string stage,bool expected,int day){
    Console.WriteLine("CSHARP_O027_STAGE:"+stage);
    var actor=Current();Need(actor.BackpackInitSent&&!actor.EntryQuestSyncPending&&Day()==day,"same real source owner and service day");
    var before=Capture();var frames=await peer.Exchange(1715,new byte[16]);
    Need(frames.Any(f=>Key(f,1,1715)&&Body(f).SequenceEqual(new byte[]{1,0,0,0,0})),"actual source heartbeat ACK");
    var panels=frames.Where(f=>Key(f,0,2072)).ToArray();
    Need(panels.Length==(expected?1:0)&&!frames.Any(f=>f[0]==0&&Op(f) is >=2073 and <=2076),"exact full or absent source and no extra section mutation");
    if(expected)ExactPanel(panels[0],day);
    Need(ReferenceEquals(Current(),actor)&&Day()==day,"same actual owner/day after heartbeat");
    Same(before,Capture());
}
async Task Disconnect(Peer peer){
    Console.WriteLine("CSHARP_O027_STAGE:actual-transport-disconnect");
    var actor=Current();
    Need(online.Count==1 && online.TryGetValue(role.Id,out var live) && ReferenceEquals(live,actor),"same actual own online actor before close");
    peer.Client.Client.Shutdown(SocketShutdown.Both);
    peer.Dispose();
    long started=Environment.TickCount64;
    while(online.ContainsKey(role.Id)&&Environment.TickCount64-started<5000)await Task.Delay(20);
    Need(online.Count==0,"actual own transport finally retired before fresh auth");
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
void Configure(bool master){
    Console.WriteLine("CSHARP_O027_STAGE:"+(master?"operator-enable":"operator-close"));
    var before=Capture();var prior=game.Activities.Read();var original=prior.Events.Single(e=>e.Id==Event);
    var updated=game.Activities.Update(prior.Revision,master,prior.Events.Select(e=>e with{Enabled=master&&e.Id==Event}).ToArray());
    var actual=updated.Events.Single(e=>e.Id==Event);
    Need(updated.Revision==prior.Revision+1&&updated.MasterEnabled==master&&actual.Enabled==master&&actual.StartUtc==original.StartUtc&&actual.EndUtc==original.EndUtc&&updated.Events.Where(e=>e.Enabled).All(e=>e.Id==Event),"isolated existing operator settings only");
    Need(game.Activities.VisibleEventIds().Contains(Event)==master&&!game.Activities.VisibleEventIds().Contains((ushort)601)&&!game.Activities.VisibleEventIds().Contains((ushort)4182),"actual isolated Airship visibility, no Pixel or Tree");
    Same(before,Capture());
}
int Day()=>DateOnly.FromDateTime(DateTimeOffset.UtcNow.ToOffset(TimeSpan.FromHours(8)).DateTime.AddHours(-6)).DayNumber;
JsonNode? OwnAuctionDocument(JsonNode snapshot)=>snapshot["Documents"]!.AsArray().SingleOrDefault(x=>x!["Key"]!.GetValue<string>()=="auction-mailbox");
JsonNode DefaultAuction(){
    var sourceMarket=typeof(GameServer).GetField("_auctionState",Private)!.GetValue(game)??throw new InvalidDataException("Original market not loaded");
    var result=JsonSerializer.SerializeToNode(sourceMarket,sourceMarket.GetType())!;
    var festivals=result["Festivals"]!.AsObject();
    Need(!festivals.ContainsKey(owner)&&festivals.Count==0,"no seeded or previous own fleet history");
    var read=typeof(GameServer).GetMethod("ReadFestival",BindingFlags.Static|BindingFlags.NonPublic)!;
    var sourceDefault=read.Invoke(null,new[]{sourceMarket,(object)owner})!;
    var ownerDefault=JsonSerializer.SerializeToNode(sourceDefault,sourceDefault.GetType())!;
    Need(ownerDefault["Air2557"]!["Day"]!.GetValue<int>()==-1&&ownerDefault["Air2557"]!["Version"]!.GetValue<long>()==0&&ownerDefault["Ship"]!["Day"]!.GetValue<int>()==-1&&ownerDefault["Ship"]!["LastConnect"]!.GetValue<int>()==-1&&ownerDefault["Ship"]!["Revision"]!.GetValue<long>()==0,"actual source default no saved own fleet or side login");
    festivals[owner]=ownerDefault;
    return result;
}
void CompareOnlyFleetDoc(JsonNode before,JsonNode after,JsonNode expected,int day){
    var beforeDoc=OwnAuctionDocument(before);var afterDoc=OwnAuctionDocument(after);
    Need(afterDoc!=null&&afterDoc["Revision"]!.GetValue<long>()==(beforeDoc?["Revision"]?.GetValue<long>()??0)+1,"one original auction document revision");
    var actual=JsonNode.Parse(afterDoc!["Raw"]!.GetValue<string>())!;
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
    JsonNode WithoutAuction(JsonNode original){var clone=original.DeepClone();var docs=clone["Documents"]!.AsArray();var doc=OwnAuctionDocument(clone);if(doc!=null)docs.Remove(doc);return clone;}
    Same(WithoutAuction(before),WithoutAuction(after));
}
async Task<JsonNode> BuyOneRumor(Peer peer,int day,JsonNode first){
    Console.WriteLine("CSHARP_O027_STAGE:actual-paid-rumor");
    var actor=Current();Need(actor.BackpackInitSent&&!actor.EntryQuestSyncPending&&Day()==day,"actual same ready source owner and day");
    Same(first,Capture());
    var newPort=FestivalRules.Ports.Single(p=>p.Id==301);
    Need(FestivalRules.InitialSilver==1000&&FestivalRules.RumorPrice==5&&newPort.Rumors.SequenceEqual(new[]{24,25,26,27}),"fixed original rumor cost and legal source port pool");
    var beforeDoc=OwnAuctionDocument(first)??throw new InvalidOperationException("Original prior fleet missing");
    var expected=JsonNode.Parse(beforeDoc["Raw"]!.GetValue<string>())!;
    var intended=expected["Festivals"]![owner]!;
    var fleet=intended["Air2557"]!;var missions=intended["Ship"]!;
    Need(fleet["Version"]!.GetValue<long>()==1&&fleet["Day"]!.GetValue<int>()==day&&fleet["Port"]!.GetValue<int>()==301&&fleet["Destination"]!.GetValue<int>()==0&&fleet["Silver"]!.GetValue<int>()==1000&&fleet["LastRumor"]!.GetValue<int>()==0&&fleet["Using"]!.AsArray().Count==0&&fleet["Cargo"]!.AsObject().Count==0&&missions["Revision"]!.GetValue<long>()==1&&missions["LastConnect"]!.GetValue<int>()==day,"genuine original available initial fleet balance and same-day login");
    byte[] action=new byte[8];BinaryPrimitives.WriteInt32LittleEndian(action,Event);BinaryPrimitives.WriteInt32LittleEndian(action.AsSpan(4),8);
    var frames=await peer.Exchange(681,action);var after=Capture();
    Need(ReferenceEquals(Current(),actor)&&Day()==day,"actual current same owner after one original rumor");
    var afterDoc=OwnAuctionDocument(after)??throw new InvalidOperationException("Original paid fleet missing");
    Need(afterDoc["Revision"]!.GetValue<long>()==beforeDoc["Revision"]!.GetValue<long>()+1,"one actual original paid rumor document save");
    var actual=JsonNode.Parse(afterDoc["Raw"]!.GetValue<string>())!;
    int rumor=actual["Festivals"]![owner]!["Air2557"]!["LastRumor"]!.GetValue<int>();
    Need(newPort.Rumors.Contains(rumor),"one original actual RNG outcome in fixed current port pool");
    // Only compare the one outcome actually committed by original source.
    // Never choose, retry, set or import RNG or stored source state.
    fleet["Version"]=2;fleet["Silver"]=995;fleet["LastRumor"]=rumor;
    missions["Revision"]=2;missions["Total"]=new JsonObject{["37"]=1,["40"]=1};
    Need(JsonNode.DeepEquals(expected,actual),"exact original paid fleet and side fact only");
    JsonNode WithoutAuction(JsonNode original){var clone=original.DeepClone();var docs=clone["Documents"]!.AsArray();var doc=OwnAuctionDocument(clone);if(doc!=null)docs.Remove(doc);return clone;}
    Same(WithoutAuction(first),WithoutAuction(after));
    var notices=frames.Where(f=>f[0]==0&&Op(f) is >=2072 and <=2076).ToArray();
    var acks=frames.Where(f=>Key(f,1,681)).ToArray();var ack=new byte[45];ack[0]=1;
    BinaryPrimitives.WriteInt32LittleEndian(ack.AsSpan(1),Event);BinaryPrimitives.WriteInt32LittleEndian(ack.AsSpan(5),8);
    Need(acks.Length==1&&Body(acks[0]).SequenceEqual(ack),"exact original successful rumor ACK");
    Need(notices.Length==1&&Key(notices[0],0,2074)&&Array.IndexOf(frames,notices[0])<Array.IndexOf(frames,acks[0]),"one original changed task projection before action ACK");
    byte[] full=OriginalSerializer(day);var expectedPanel=(byte[])actualPanels[0].Clone();
    BinaryPrimitives.WriteInt32LittleEndian(expectedPanel.AsSpan(0x2c),995);
    foreach(int id in new[]{37,40})BinaryPrimitives.WriteInt32LittleEndian(expectedPanel.AsSpan(0x4d0+(id-1)*15+4),1);
    Need(full.SequenceEqual(expectedPanel),"original full paid panel differs only balance and two side fact counts");
    byte[] partial=full.AsSpan(0,0x44).ToArray().Concat(full.AsSpan(0x4d0,0x890-0x4d0).ToArray()).ToArray();
    Need(Body(notices[0]).SequenceEqual(partial)&&!frames.Any(f=>Key(f,0,14)||Key(f,0,99)),"exact original paid task delta without item or mail");
    paidPanel=full;Same(after,Capture());return after;
}
try{
    int day=Day();Need(day>0,"actual real service day");
    using(var closed=await Authenticate("closed-auth")){
        await SelectAndReady(closed,"closed-entry",false,day);await Exit(closed);
    }
    var baseline=Capture();var expected=DefaultAuction();
    if(OwnAuctionDocument(baseline) is {} beforeDoc)
        Need(JsonNode.Parse(beforeDoc["Raw"]!.GetValue<string>())!["Festivals"]!.AsObject().Count==0,"closed original owner has no persisted fleet history");
    Need(Day()==day,"same actual source day before activation");
    Configure(true);Same(baseline,Capture());
    JsonNode retained;
    using(var enabled=await Authenticate("first-fleet-auth")){
        Same(baseline,Capture());
        await SelectAndReady(enabled,"first-fleet-entry",true,day);
        Need(Day()==day,"same actual service day");
        var first=Capture();CompareOnlyFleetDoc(baseline,first,expected,day);
        await Pulse(enabled,"same-day-repeat",false,day);Same(first,Capture());
        retained=await BuyOneRumor(enabled,day,first);
        await Disconnect(enabled);Same(retained,Capture());
    }
    using(var fresh=await Authenticate("same-day-fresh-auth")){
        await SelectAndReady(fresh,"same-day-fresh-entry",true,day,paid:true);Same(retained,Capture());
        Configure(false);await Pulse(fresh,"final-close-pulse",false,day);Same(retained,Capture());
        await Exit(fresh);Same(retained,Capture());
    }
    Need(Day()==day&&online.Count==0&&actualPanels.Count==1&&paidPanel!=null,"same actual day retained paid fleet and owner retired");
    Console.WriteLine("CSHARP_O027_ACTIVITY_DISCONNECT_PASS actual_paid=1 actual_transport_close_without_c3_c7=1 own_online_retired_before_fresh=1 fresh_retained_paid_n2072=1 own_doc_commits=2 no_other_write=true");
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

