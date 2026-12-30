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

// A109 original source only. First lawful cargo purchase from the
// actual original own default fleet and a real prior starter formation.
// No seeded balance, ship, stock, hidden-port task, sale, sailing, collection,
// reward, or source state import; generated local owner and isolated SQL only.
const BindingFlags Private=BindingFlags.Instance|BindingFlags.NonPublic;
const string Pin="fd72e69992bcdf9cf46257469944832420df8a28";
void Need(bool ok,string stage){if(!ok){Console.Error.WriteLine("CSHARP_AIRSHIP_FIRST_CARGO_CHECK:"+stage);throw new InvalidOperationException("Original Airship first cargo purchase invariant: "+stage);}}
bool observeQueuedRefusal=args.Length==2&&args[1]=="--queued-sale-refusal";
bool observeSale=args.Length==2&&args[1]=="--first-ordinary-sale"||observeQueuedRefusal;
Need((args.Length==1||observeSale)&&Environment.GetEnvironmentVariable("SOURCE_COMMIT")==Pin,"exact source/private directory");
Need(Regex.IsMatch(Environment.GetEnvironmentVariable("RUST_COMMIT")??"","^[0-9a-f]{40}$"),"exact native reference");
string Env(string key)=>Environment.GetEnvironmentVariable(key)??throw new InvalidOperationException("Generated fixture required");
string connection=Env("CN100_MYSQL_CONNECTION"),dbUser=Env("RUST_AUTH_TEST_USER");
var options=new MySqlConnectionStringBuilder(connection);
Need(Regex.IsMatch(dbUser,"^audit_[0-9a-f]{12}$")&&options.Server=="127.0.0.1"&&options.Port==33360&&options.UserID==dbUser&&Regex.IsMatch(options.Database,observeQueuedRefusal?"^dnf100_airship_queued_sale_source_[0-9]+$":"^dnf100_airship_first_cargo_source_[0-9]+$"),"isolated original MySQL");
var owner=Env("CN100_TEST_GAME_OWNER");var password=Env("CN100_TEST_GAME_PASSWORD");var mac=Env("CN100_TEST_GAME_MAC");
Need(Regex.IsMatch(owner,"^fixture_[0-9a-f]{12}$")&&Regex.IsMatch(password,"^[0-9a-f]{48}$")&&Regex.IsMatch(mac,"^[0-9a-f]{12}$"),"generated original owner");
var dir=Path.GetFullPath(args[0]);
string temporary=Env("RUNNER_TEMP");
Need(OperatingSystem.IsLinux()&&Path.IsPathFullyQualified(temporary)&&Path.GetFullPath(temporary)==temporary&&Directory.Exists(temporary)&&(File.GetAttributes(temporary)&FileAttributes.ReparsePoint)==0&&
     Path.IsPathFullyQualified(args[0])&&args[0]==dir&&Path.GetDirectoryName(dir)==temporary&&
     Regex.IsMatch(Path.GetFileName(dir),observeQueuedRefusal?"^airship-queued-sale-source-[A-Za-z0-9]{6}$":"^airship-first-cargo-source-[A-Za-z0-9]{6}$")&&Directory.Exists(dir)&&
     (File.GetAttributes(dir)&FileAttributes.ReparsePoint)==0&&File.GetUnixFileMode(dir)==(UnixFileMode.UserRead|UnixFileMode.UserWrite|UnixFileMode.UserExecute)&&
     !Directory.Exists(Path.Combine(dir,"world")),"private generated source directory");
var config=new AppConfig();CharStore.InitializeMySql(config);
var log=new FileLog(Path.Combine(dir,"log"));var store=new CharStore(config,log,Path.Combine(dir,"world"));
Need(store.Counts()==(0,0)&&store.CreateAccount(owner,password),"fresh original account");
byte grow=CharStore.NormalizeCareer(2,1);
Need(grow==1&&SkillBranches.HasBranch(2,grow),"ordinary original creation branch");
var role=store.CreateCharacter(owner,"飞空艇货物证",2,0,grow)??throw new InvalidOperationException("Original ordinary creation denied");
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
    Need(actor.Account==owner&&actor.Selected?.Id==role.Id&&actor.Authed&&actor.Phase=="Town"&&actor.Town==38&&actor.Area==1&&actor.IsLoopback,"actual current same owner");
    return actor;
}
async Task<Peer> Connect(){var peer=new Peer();await peer.Client.ConnectAsync((IPEndPoint)listener.LocalEndpoint);using var timeout=new CancellationTokenSource(TimeSpan.FromSeconds(20));if(!Key(await peer.Read(timeout.Token),1,1))throw new InvalidOperationException("Original connection greeting required");return peer;}
async Task<Peer> Authenticate(string label){
    Console.WriteLine("CSHARP_AIRSHIP_FIRST_CARGO_STAGE:"+label);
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

var initialPanels=new List<byte[]>();var arrangedPanels=new List<byte[]>();var cargoPanels=new List<byte[]>();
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
void ExactBytes(byte[] b,int day,bool arranged,bool bought=false){
    Need(b.Length==0x2139&&b.SequenceEqual(OriginalSerializer(day)),"full actual original own N2072 equals source serializer");
    var boat=FestivalRules.Boats.Single(x=>x.Id==205);
    Need(boat.Hold[0]==3&&boat.Endurance[0]==13&&boat.Power[0]==50,"fixed source default ship independent values");
    Need(Value(b,0)==RealMarket(day)&&Value(b,4)==1&&Value(b,8)==301&&Value(b,12)==301&&
         Value(b,0x28)==(arranged?1:2)&&Value(b,0x2c)==(bought?800:1000)&&Value(b,0x30)==(arranged?13:0)&&
         Value(b,0x38)==(arranged?13:0)&&Value(b,0x3c)==(arranged?50:0)&&Value(b,0x40)==(arranged?3:0),"source exact docked fleet head and current paid balance");
    for(int n=0;n<5;n++)Need(Value(b,0x44+4*n)==(arranged&&n==0?0:-1),"source active index only actual first owned ship");
    Need(Value(b,0x58)==205&&Value(b,0x5c)==0&&b[0x60]==(arranged?1:0),"source same owned docked ship and active flag");
    for(int n=1;n<10;n++)Need(Value(b,0x58+12*n)==-1,"source no other ship granted");
    Need(Value(b,0xd0)==(bought?1:0)&&b.AsSpan(0xd4,0x4d0-0xd4).ToArray().All(x=>x==0),"source exact one ordinary cargo item or empty hold");
    for(int i=0;i<64;i++){
        int off=0x4d0+15*i;
        if(i>=rules.Length){Need(b.AsSpan(off,15).ToArray().All(x=>x==0),"source unused mission slots zero");continue;}
        int id=rules[i].Id,count=id is 1 or 7?1:0;
        Need(Value(b,off)==id&&Value(b,off+4)==count&&b.AsSpan(off+8,5).ToArray().All(x=>x==0)&&b[off+13]==(id==1?1:0)&&b[off+14]==0,"exact source own mission row and unclaimed flag unchanged");
    }
}
void ExactPanel(byte[] frame,int day,bool arranged,bool bought=false){
    var b=Body(frame);ExactBytes(b,day,arranged,bought);
    var panels=bought?cargoPanels:arranged?arrangedPanels:initialPanels;
    if(panels.Count>0)Need(b.SequenceEqual(panels[0]),"same actual day no reroll or unintended fleet mutation");
    panels.Add(b);
}
async Task SelectAndReady(Peer peer,string stage,bool enabled,int day,bool arranged=false,bool bought=false){
    Console.WriteLine("CSHARP_AIRSHIP_FIRST_CARGO_STAGE:"+stage);
    var select=await peer.Exchange(4,[0,0]);
    Need(select.Any(f=>Key(f,1,4)&&f[16]==1)&&select.Any(f=>Key(f,0,1)),"actual original own selection");
    var actor=Current();
    Need(actor.EntryQuestSyncPending&&!actor.ChannelReconnect&&!actor.ChannelEntryAreaPending,"actual Town entry before ready");
    var beforeReady=Capture();var ready=await peer.Exchange(1715,new byte[16]);
    Need(ReferenceEquals(Current(),actor)&&actor.BackpackInitSent&&!actor.EntryQuestSyncPending,"real same owner Town ready completed");
    var panels=select.Where(f=>Key(f,0,2072)).ToArray();
    Need(!ready.Any(f=>Key(f,0,2072)||Key(f,0,2074)),"readiness does not duplicate source C4 fleet/mission status");
    if(enabled){Need(panels.Length==1,"actual original enabled C4 full fleet/mission panel");ExactPanel(panels[0],day,arranged,bought);}
    else Need(panels.Length==0,"closed Airship panel not sent");
    Same(beforeReady,Capture());
}
async Task Pulse(Peer peer,string stage,bool expected,int day,bool arranged=false,bool bought=false){
    Console.WriteLine("CSHARP_AIRSHIP_FIRST_CARGO_STAGE:"+stage);
    var actor=Current();Need(actor.BackpackInitSent&&!actor.EntryQuestSyncPending&&Day()==day,"same real source owner and service day");
    var before=Capture();var frames=await peer.Exchange(1715,new byte[16]);
    Need(frames.Any(f=>Key(f,1,1715)&&Body(f).SequenceEqual(new byte[]{1,0,0,0,0})),"actual source heartbeat ACK");
    var panels=frames.Where(f=>Key(f,0,2072)).ToArray();
    Need(panels.Length==(expected?1:0)&&!frames.Any(f=>f[0]==0&&Op(f) is >=2073 and <=2076),"exact full or absent source and no extra section mutation");
    if(expected)ExactPanel(panels[0],day,arranged,bought);
    Need(ReferenceEquals(Current(),actor)&&Day()==day,"same actual owner/day after heartbeat");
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
void Configure(bool master){
    Console.WriteLine("CSHARP_AIRSHIP_FIRST_CARGO_STAGE:"+(master?"operator-enable":"operator-close"));
    var before=Capture();var prior=game.Activities.Read();var original=prior.Events.Single(e=>e.Id==Event);
    var updated=game.Activities.Update(prior.Revision,master,prior.Events.Select(e=>e with{Enabled=master&&e.Id==Event}).ToArray());
    var actual=updated.Events.Single(e=>e.Id==Event);
    Need(updated.Revision==prior.Revision+1&&updated.MasterEnabled==master&&actual.Enabled==master&&actual.StartUtc==original.StartUtc&&actual.EndUtc==original.EndUtc&&updated.Events.Where(e=>e.Enabled).All(e=>e.Id==Event),"isolated existing operator settings only");
    Need(game.Activities.VisibleEventIds().Contains(Event)==master&&!game.Activities.VisibleEventIds().Contains((ushort)601)&&!game.Activities.VisibleEventIds().Contains((ushort)4182),"actual isolated Airship visibility, no Pixel or Tree");
    Need(updated.Events.Any(e=>e.Id==2403&&!e.Enabled),"explicit original dust disabled");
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
byte[] Formation(params int[] slots){
    Need(slots.Length==5,"fixed original formation UI slots");
    var body=new byte[28];
    BinaryPrimitives.WriteInt32LittleEndian(body,Event);
    BinaryPrimitives.WriteInt32LittleEndian(body.AsSpan(4),4);
    for(int i=0;i<5;i++)BinaryPrimitives.WriteInt32LittleEndian(body.AsSpan(8+i*4),slots[i]);
    return body;
}
void Ack(byte[][] frames,bool success){
    var expected=new byte[success?45:47];expected[0]=(byte)(success?1:0);
    int offset=success?1:3;
    if(!success)BinaryPrimitives.WriteUInt16LittleEndian(expected.AsSpan(1),19);
    BinaryPrimitives.WriteInt32LittleEndian(expected.AsSpan(offset),Event);
    BinaryPrimitives.WriteInt32LittleEndian(expected.AsSpan(offset+4),4);
    Need(frames.Count(f=>Key(f,1,681))==1&&Body(frames.Single(f=>Key(f,1,681))).SequenceEqual(expected),"exact original formation receipt only");
    Need(!frames.Any(f=>Key(f,0,14)||Key(f,0,99)||Key(f,0,53)),"no ordinary bag/wallet/mail/reward notification");
}
async Task ArrangeOwnedDefault(Peer peer,int day){
    Console.WriteLine("CSHARP_AIRSHIP_FIRST_CARGO_STAGE:actual-owned-formation");
    var actor=Current();Need(actor.BackpackInitSent&&!actor.EntryQuestSyncPending&&Day()==day,"actual source same ready owner");
    // The only selected index is taken from the already received actual
    // rendered N2072 dock. No hidden locations, resources or other ship
    // identifiers are used to decide the action.
    var visible=initialPanels[0];
    Need(Value(visible,4)==1&&Value(visible,0x28)==2&&Value(visible,0x44)==-1&&Value(visible,0x58)==205,"actual prior visible docked unselected source default ship");
    var before=Capture();var beforeDoc=OwnAuctionDocument(before)??throw new InvalidDataException("Actual original fleet missing");
    var expected=JsonNode.Parse(beforeDoc["Raw"]!.GetValue<string>())!;
    var fleet=expected["Festivals"]![owner]!["Air2557"]!;
    Need(fleet["Version"]!.GetValue<long>()==1&&fleet["Ships"]!.AsArray().Count==1&&
        fleet["Ships"]![0]!["Number"]!.GetValue<int>()==1&&fleet["Ships"]![0]!["Model"]!.GetValue<int>()==205&&
        fleet["Ships"]![0]!["Level"]!.GetValue<int>()==1&&fleet["Using"]!.AsArray().Count==0&&fleet["Formations"]!.GetValue<int>()==2,
        "actual existing own source default ship physical state");
    fleet["Version"]=2;fleet["Using"]=JsonSerializer.SerializeToNode(new[]{1});fleet["Formations"]=1;fleet["Endurance"]=13;
    var frames=await peer.Exchange(681,Formation(0,-1,-1,-1,-1));Ack(frames,true);
    var deck=frames.Where(f=>Key(f,0,2073)).ToArray();
    Need(deck.Length==1&&!frames.Any(f=>f[0]==0&&Op(f) is 2072 or 2074 or 2075 or 2076),"source only owned formation dock/head update");
    Need(Array.IndexOf(frames,deck[0])<Array.FindIndex(frames,f=>Key(f,1,681)),"source formation view before ACK");
    var full=OriginalSerializer(day);ExactBytes(full,day,true);
    Need(Body(deck[0]).SequenceEqual(full[..0xd0]),"actual exact original N2073 header and dock section");
    arrangedPanels.Add(full);
    var after=Capture();var afterDoc=OwnAuctionDocument(after)??throw new InvalidDataException("Original arrangement missing");
    Need(afterDoc["Revision"]!.GetValue<long>()==beforeDoc["Revision"]!.GetValue<long>()+1,"one original arrangement document commit");
    Need(JsonNode.DeepEquals(expected,JsonNode.Parse(afterDoc["Raw"]!.GetValue<string>())),"exact whole own source fleet doc only arrangement/version/allowance/endurance changed");
    JsonNode WithoutAuction(JsonNode original){var clone=original.DeepClone();var docs=clone["Documents"]!.AsArray();var doc=OwnAuctionDocument(clone);if(doc!=null)docs.Remove(doc);return clone;}
    Same(WithoutAuction(before),WithoutAuction(after));
    Need(ReferenceEquals(Current(),actor)&&Day()==day,"actual same owner and real service day");
}
async Task<JsonNode> BuyOneCargo(Peer peer,int day,JsonNode before){
    Console.WriteLine("CSHARP_AIRSHIP_FIRST_CARGO_STAGE:actual-first-ordinary-cargo");
    var actor=Current();
    Need(actor.BackpackInitSent&&!actor.EntryQuestSyncPending&&Day()==day,"actual ready current original own actor and same day");
    Same(before,Capture());
    var port=FestivalRules.Ports.Single(p=>p.Id==301);
    var goods=FestivalRules.GoodsByPort.Single(g=>g.Id==1);
    Need(port.Goods.Contains(1)&&goods.Price==200&&FestivalRules.InitialSilver==1000&&FestivalRules.BuyLimit>=1,"original fixed ordinary current-port item1 and price200");
    var beforeDoc=OwnAuctionDocument(before)??throw new InvalidOperationException("Actual original arranged fleet missing");
    var expected=JsonNode.Parse(beforeDoc["Raw"]!.GetValue<string>())!;
    var fleet=expected["Festivals"]![owner]!["Air2557"]!;
    Need(fleet["Version"]!.GetValue<long>()==2&&fleet["Day"]!.GetValue<int>()==day&&
         fleet["Port"]!.GetValue<int>()==301&&fleet["Destination"]!.GetValue<int>()==0&&
         fleet["Silver"]!.GetValue<int>()==1000&&fleet["Endurance"]!.GetValue<int>()==13&&fleet["Formations"]!.GetValue<int>()==1&&
         fleet["Using"]!.AsArray().Select(v=>v!.GetValue<int>()).SequenceEqual(new[]{1})&&
         fleet["Cargo"]!.AsObject().Count==0&&fleet["Purchases"]!.AsObject().Count==0&&fleet["Treasures"]!.AsArray().Count==0,
         "actual original selected existing starter with empty hold and full genuine balance");
    Need(arrangedPanels.Count==1&&Value(arrangedPanels[0],4)==1&&Value(arrangedPanels[0],8)==301&&
         Value(arrangedPanels[0],0x2c)==1000&&Value(arrangedPanels[0],0x40)==3&&Value(arrangedPanels[0],0xd0)==0,
         "actual prior published arranged fleet and source current cargo view prerequisites");
    // Actual regular source request. Source uses its current fixed quote;
    // no caller-supplied price, fake capacity, hidden-task unlock or RNG.
    var request=new byte[12];
    BinaryPrimitives.WriteInt32LittleEndian(request,Event);
    BinaryPrimitives.WriteInt32LittleEndian(request.AsSpan(4),7);
    BinaryPrimitives.WriteInt32LittleEndian(request.AsSpan(8),1);
    var frames=await peer.Exchange(681,request);
    Need(ReferenceEquals(Current(),actor)&&Day()==day,"same actual original current owner and day");
    var after=Capture();var afterDoc=OwnAuctionDocument(after)??throw new InvalidOperationException("Actual bought cargo document missing");
    Need(afterDoc["Revision"]!.GetValue<long>()==beforeDoc["Revision"]!.GetValue<long>()+1,"one actual source cargo document commit");
    fleet["Version"]=3;fleet["Silver"]=800;fleet["Cargo"]=new JsonObject{["1"]=1};fleet["Purchases"]=new JsonObject{["1"]=1};
    Need(JsonNode.DeepEquals(expected,JsonNode.Parse(afterDoc["Raw"]!.GetValue<string>())),"complete exact source own cargo balance/purchase count, no side or other state changes");
    JsonNode WithoutAuction(JsonNode original){var clone=original.DeepClone();var docs=clone["Documents"]!.AsArray();var doc=OwnAuctionDocument(clone);if(doc!=null)docs.Remove(doc);return clone;}
    Same(WithoutAuction(before),WithoutAuction(after));
    var sections=frames.Where(f=>f[0]==0&&Op(f) is >=2072 and <=2076).ToArray();
    var acks=frames.Where(f=>Key(f,1,681)).ToArray();
    var feedback=frames.Where(f=>Key(f,0,488)).ToArray();
    Need(sections.Length==1&&Key(sections[0],0,2075)&&acks.Length==1&&feedback.Length==2,
         "exact original one cargo section plus ACK and two private notices");
    Need(Array.IndexOf(frames,sections[0])<Array.IndexOf(frames,acks[0])&&Array.IndexOf(frames,acks[0])<Array.IndexOf(frames,feedback[0])&&
         Array.IndexOf(frames,feedback[0])<Array.IndexOf(frames,feedback[1]),"exact original cargo section then ACK then notices order");
    byte[] full=OriginalSerializer(day);ExactBytes(full,day,true,true);
    var predicted=arrangedPanels[0].ToArray();
    BinaryPrimitives.WriteInt32LittleEndian(predicted.AsSpan(0x2c),800);
    BinaryPrimitives.WriteInt32LittleEndian(predicted.AsSpan(0xd0),1);
    Need(full.SequenceEqual(predicted),"source full panel only actual balance and one cargo cell change");
    var part=full[..0x44].Concat(full.AsSpan(0xd0,0x4d0-0xd0).ToArray()).ToArray();
    Need(Body(sections[0]).SequenceEqual(part),"exact source N2075 header and hold section");
    var ack=new byte[45];ack[0]=1;
    BinaryPrimitives.WriteInt32LittleEndian(ack.AsSpan(1),Event);BinaryPrimitives.WriteInt32LittleEndian(ack.AsSpan(5),7);
    Need(Body(acks[0]).SequenceEqual(ack),"source successful trade receipt result zero, not request item echo");
    const string notice="飞空艇 · 购入赫顿玛尔 · 越桔 ×1，已装入货舱。花费 200 银币，余额 800。";
    byte[] raw=Encoding.GetEncoding(54936).GetBytes(notice);
    for(int i=0;i<2;i++){
        var detailed=new byte[5+raw.Length];detailed[0]=(byte)(2+i);
        BinaryPrimitives.WriteInt32LittleEndian(detailed.AsSpan(1),raw.Length);raw.CopyTo(detailed,5);
        Need(Body(feedback[i]).SequenceEqual(detailed),"exact private original trade feedback");
    }
    Need(!frames.Any(f=>Key(f,0,14)||Key(f,0,99)||Key(f,0,53)),"no bag/wallet/mail/reward notification");
    cargoPanels.Add(full);Same(after,Capture());return after;
}
async Task<(JsonNode State,byte[] Panel)> SellOneCargo(Peer peer,int day,JsonNode before){
    Console.WriteLine("CSHARP_AIRSHIP_FIRST_CARGO_STAGE:actual-first-ordinary-sale");
    var actor=Current();Need(actor.BackpackInitSent&&!actor.EntryQuestSyncPending&&Day()==day,"actual ready current original own sale actor");
    Same(before,Capture());
    Need(cargoPanels.Count==2&&cargoPanels[0].SequenceEqual(cargoPanels[1]),"genuine prior purchase and fresh retained current panel");
    var bought=cargoPanels[1];ExactBytes(bought,day,true,true);
    var rule=FestivalRules.GoodsByPort.Single(g=>g.Id==1);
    int market=Value(bought,0);
    Need(market==RealMarket(day)&&Value(bought,8)==301&&Value(bought,0xd0)==1,"actual current source market port and cargo slot");
    int[] columns=FestivalRules.CityColumns;
    int column=-1;
    for(int i=0;i+1<columns.Length;i+=2)if(columns[i]==301)column=columns[i+1];
    Need(column>=0&&column<8,"source current port quote column");
    int[] prices=rule.DailyPrices;int quoted=0;
    for(int i=0;i+8<prices.Length;i+=9)if(prices[i]==market){quoted=prices[i+1+column];break;}
    Need(quoted>0,"source actual current market quote exists");
    int[] trends=FestivalRules.Trending;
    for(int i=0;i+2<trends.Length;){
        int count=trends[i+2];Need(count>=0&&count<=trends.Length-i-3,"source bounded market trend records");
        if(trends[i]==market&&trends[i+1]==301&&Array.IndexOf(trends,1,i+3,count)>=0){
            quoted=checked(quoted*FestivalRules.TrendRate/10000);break;
        }
        i+=3+count;
    }
    var quoteMethod=typeof(GameServer).GetMethod("AirQuote",BindingFlags.Static|BindingFlags.NonPublic)!;
    Need(quoteMethod.Invoke(null,new object[]{rule,301,market}) is int sourceQuote&&sourceQuote==quoted&&quoted>0&&quoted<45000,"source pure current actual sale quote matches table");
    var beforeDoc=OwnAuctionDocument(before)??throw new InvalidOperationException("Actual own bought cargo missing");
    var expectation=JsonNode.Parse(beforeDoc["Raw"]!.GetValue<string>())!;
    var festival=expectation["Festivals"]![owner]!;
    var fleet=festival["Air2557"]!;
    var ship=festival["Ship"]!;
    Need(fleet["Version"]!.GetValue<long>()==3&&fleet["Silver"]!.GetValue<int>()==800&&fleet["Cargo"]!.AsObject().Count==1&&fleet["Cargo"]!["1"]!.GetValue<int>()==1&&
        fleet["Purchases"]!.AsObject().Count==1&&fleet["Purchases"]!["1"]!.GetValue<int>()==1&&ship["Total"]!.AsObject().Count==0,
        "exact actual own retained paid cargo and initial sale missions");
    byte[] request=new byte[12];
    BinaryPrimitives.WriteInt32LittleEndian(request,Event);
    BinaryPrimitives.WriteInt32LittleEndian(request.AsSpan(4),5);
    byte[][]? queuedDenial=null;
    byte[][] frames;
    if(observeQueuedRefusal){
        var pair=await peer.ExchangeOrdinaryDuplicateSale(request);
        int split=Array.FindIndex(pair,packet=>Key(packet,0,2072));
        Need(split>0&&pair.Count(packet=>Key(packet,1,681))==2,"ordinary local pair has first sale and source current full denial");
        frames=pair[..split];queuedDenial=pair[split..];
    }else frames=await peer.Exchange(681,request);
    Need(ReferenceEquals(Current(),actor)&&Day()==day,"same actual owner and day after sale");
    var after=Capture();var doc=OwnAuctionDocument(after)??throw new InvalidOperationException("Actual original sold cargo missing");
    Need(doc["Revision"]!.GetValue<long>()==beforeDoc["Revision"]!.GetValue<long>()+1,"one actual source sale document commit");
    fleet["Version"]=4;fleet["Silver"]=checked(800+quoted);fleet["Cargo"]=new JsonObject();
    ship["Revision"]=ship["Revision"]!.GetValue<long>()+2;
    foreach(int id in Enumerable.Range(17,5))ship["Total"]![id.ToString()]=quoted;
    Need(JsonNode.DeepEquals(expectation,JsonNode.Parse(doc["Raw"]!.GetValue<string>())),"complete exact own sold balance cargo and source sale missions");
    JsonNode WithoutAuction(JsonNode original){var clone=original.DeepClone();var docs=clone["Documents"]!.AsArray();var own=OwnAuctionDocument(clone);if(own!=null)docs.Remove(own);return clone;}
    Same(WithoutAuction(before),WithoutAuction(after));
    var full=OriginalSerializer(day);var predicted=bought.ToArray();
    BinaryPrimitives.WriteInt32LittleEndian(predicted.AsSpan(0x2c),800+quoted);
    BinaryPrimitives.WriteInt32LittleEndian(predicted.AsSpan(0xd0),0);
    foreach(int id in Enumerable.Range(17,5))BinaryPrimitives.WriteInt32LittleEndian(predicted.AsSpan(0x4d0+15*(id-1)+4),quoted);
    Need(full.SequenceEqual(predicted),"full original sold panel only actual balance cargo and mission counters changed");
    var sections=frames.Where(f=>f[0]==0&&Op(f) is >=2072 and <=2076).ToArray();
    var acks=frames.Where(f=>Key(f,1,681)).ToArray();
    var feedback=frames.Where(f=>Key(f,0,488)).ToArray();
    Need(sections.Length==2&&Key(sections[0],0,2075)&&Key(sections[1],0,2074)&&acks.Length==1&&feedback.Length==2&&
        Array.IndexOf(frames,sections[1])<Array.IndexOf(frames,acks[0])&&Array.IndexOf(frames,acks[0])<Array.IndexOf(frames,feedback[0]),"source cargo mission sections then ACK and feedback");
    Need(Body(sections[0]).SequenceEqual(full[..0x44].Concat(full.AsSpan(0xd0,0x400).ToArray()))&&
        Body(sections[1]).SequenceEqual(full[..0x44].Concat(full.AsSpan(0x4d0,0x3c0).ToArray())),"exact sold original cargo and mission section payloads");
    byte[] ack=new byte[45];ack[0]=1;BinaryPrimitives.WriteInt32LittleEndian(ack.AsSpan(1),Event);BinaryPrimitives.WriteInt32LittleEndian(ack.AsSpan(5),5);
    Need(Body(acks[0]).SequenceEqual(ack),"exact source successful sale receipt");
    byte[] raw=Encoding.GetEncoding(54936).GetBytes($"飞空艇 · 售出赫顿玛尔 · 越桔 ×1，获得 {quoted} 银币，余额 {800+quoted}。");
    for(int i=0;i<2;i++){
        byte[] notice=new byte[5+raw.Length];notice[0]=(byte)(2+i);BinaryPrimitives.WriteInt32LittleEndian(notice.AsSpan(1),raw.Length);raw.CopyTo(notice,5);
        Need(Body(feedback[i]).SequenceEqual(notice),"exact private sale feedback");
    }
    Need(!frames.Any(f=>Key(f,0,14)||Key(f,0,99)||Key(f,0,53)),"no sale asset reward notification");
    var duplicate=queuedDenial??await peer.Exchange(681,request);
    var duplicateAck=duplicate.Where(f=>Key(f,1,681)).ToArray();var duplicatePanels=duplicate.Where(f=>Key(f,0,2072)).ToArray();
    byte[] fail=new byte[47];BinaryPrimitives.WriteUInt16LittleEndian(fail.AsSpan(1),19);BinaryPrimitives.WriteInt32LittleEndian(fail.AsSpan(3),Event);BinaryPrimitives.WriteInt32LittleEndian(fail.AsSpan(7),5);
    var deniedFeedback=duplicate.Where(f=>Key(f,0,488)).ToArray();
    Need(duplicateAck.Length==1&&Body(duplicateAck[0]).SequenceEqual(fail)&&duplicatePanels.Length==1&&Body(duplicatePanels[0]).SequenceEqual(full)&&deniedFeedback.Length==2&&
        Array.IndexOf(duplicate,duplicatePanels[0])<Array.IndexOf(duplicate,duplicateAck[0])&&Array.IndexOf(duplicate,duplicateAck[0])<Array.IndexOf(duplicate,deniedFeedback[0])&&
        !duplicate.Any(f=>f[0]==0&&Op(f) is >=2073 and <=2076)&&
        !duplicate.Any(f=>Key(f,0,14)||Key(f,0,99)||Key(f,0,53)),"empty hold repeat refuses and returns same source view");
    if(observeQueuedRefusal){
        // Only actual manifestation of the original stale-slot queue warning
        // counts; an ordinary empty-hold denial is not evidence of this branch.
        byte[] deniedRaw=Encoding.GetEncoding(54936).GetBytes("飞空艇 · 上一笔交易后该格的货物有变化，请看刷新后的货舱再选。本次未扣货物或银币。");
        for(int i=0;i<2;i++){
            byte[] notice=new byte[5+deniedRaw.Length];notice[0]=(byte)(2+i);
            BinaryPrimitives.WriteInt32LittleEndian(notice.AsSpan(1),deniedRaw.Length);deniedRaw.CopyTo(notice,5);
            Need(Body(deniedFeedback[i]).SequenceEqual(notice),"actual original stale queued slot refusal, not ordinary empty-hold feedback");
        }
        Need(Array.IndexOf(duplicate,deniedFeedback[0])<Array.IndexOf(duplicate,deniedFeedback[1]),"actual source duplicate private feedback order");
    }
    Same(after,Capture());
    return (after,full);
}
try{
    int day=Day();Need(day>0,"actual real service day");
    Configure(false);
    using(var closed=await Authenticate("closed-auth")){
        await SelectAndReady(closed,"closed-entry",false,day);await Exit(closed);
    }
    var baseline=Capture();var expected=DefaultAuction();
    var globals=JsonNode.Parse(baseline["Globals"]!.GetValue<string>())!;
    var adventure=globals["AdventureAccounts"]?[owner];
    Need(CharStore.AdventureServiceDay()==day&&adventure!=null&&adventure["LoginDay"]!.GetValue<int>()==day&&
         adventure["LoginDays"]!.GetValue<int>()>=1,"actual prior ordinary own Adventure login before active C4");
    if(OwnAuctionDocument(baseline) is {} beforeDoc)
        Need(JsonNode.Parse(beforeDoc["Raw"]!.GetValue<string>())!["Festivals"]!.AsObject().Count==0,"closed original owner has no persisted fleet history");
    Need(Day()==day,"same actual source day before activation");
    Configure(true);Same(baseline,Capture());
    JsonNode retained;
    using(var enabled=await Authenticate("first-fleet-auth")){
        Same(baseline,Capture());
        await SelectAndReady(enabled,"first-fleet-entry",true,day);
        var first=Capture();CompareOnlyFleetDoc(baseline,first,expected,day);
        await ArrangeOwnedDefault(enabled,day);
        var arranged=Capture();
        retained=await BuyOneCargo(enabled,day,arranged);
        await Pulse(enabled,"same-day-repeat",false,day,true,true);Same(retained,Capture());
        await Exit(enabled);Same(retained,Capture());
    }
    byte[]? soldPanel=null;
    using(var fresh=await Authenticate("same-day-fresh-auth")){
        await SelectAndReady(fresh,"same-day-fresh-entry",true,day,true,true);Same(retained,Capture());
        if(observeSale){var sale=await SellOneCargo(fresh,day,retained);retained=sale.State;soldPanel=sale.Panel;}
        else {Configure(false);await Pulse(fresh,"final-close-pulse",false,day,true,true);Same(retained,Capture());}
        await Exit(fresh);Same(retained,Capture());
    }
    if(observeSale){
        using var sold=await Authenticate("sold-fresh-auth");
        var select=await sold.Exchange(4,[0,0]);
        Need(select.Any(f=>Key(f,1,4)&&f[16]==1)&&select.Any(f=>Key(f,0,1)),"actual fresh sold own C4");
        var panels=select.Where(f=>Key(f,0,2072)).ToArray();
        Need(soldPanel!=null&&panels.Length==1&&Body(panels[0]).SequenceEqual(soldPanel),"fresh original sold panel retained exactly");
        var actor=Current();Need(actor.EntryQuestSyncPending,"real sold selected before ready");
        var ready=await sold.Exchange(1715,new byte[16]);Need(ReferenceEquals(Current(),actor)&&actor.BackpackInitSent&&!actor.EntryQuestSyncPending&&!ready.Any(f=>Key(f,0,2072)||Key(f,0,2074)),"actual sold fresh ready without duplicate panel");
        Same(retained,Capture());Configure(false);await Pulse(sold,"final-close-pulse",false,day);Same(retained,Capture());await Exit(sold);Same(retained,Capture());
        Need(Day()==day&&online.Count==0,"same source sale day and owner retired");
        if(observeQueuedRefusal)Console.WriteLine("CSHARP_A113_QUEUED_SALE_REFUSAL_PASS actual_auth=4 actual_first_owned_buy=1 actual_fresh_sale_owner=1 ordinary_local_pair=1 sale_once=1 source_stale_slot_refusal=1 exact_refusal_feedback=1 one_sale_document_commit=1 fresh_sold_retained=1 no_extra_assets_or_route=true");
        else Console.WriteLine("CSHARP_AIRSHIP_FIRST_SALE_PASS real_auth=4 original_first_fleet=1 actual_formation=1 actual_purchase=1 bought_relogin=1 actual_sale_once=1 current_source_quote=1 exact_cargo_missions=1 source_ack_feedback=1 duplicate_zero=1 fresh_sold_retained=1 own_doc_commits=4 no_other_asset_reward_route=1");
    }else{
    Need(Day()==day&&online.Count==0&&initialPanels.Count==1&&arrangedPanels.Count==1&&cargoPanels.Count==2,"same actual source day exact first and retained bought cargo; owner retired");
    Console.WriteLine("CSHARP_AIRSHIP_FIRST_CARGO_PASS real_auth=3 original_first_fleet=1 actual_owned_formation=1 hold_capacity=3 source_current_port=301 actual_first_cargo=1 item1=1 price=200 balance800=1 purchase_count1=1 n2075_exact=1 private_feedback2=1 fresh_n2072_exact=1 own_doc_commits=3 same_day_zero_extra=true no_sale_sail_hidden_task_reward=true");
    }
}finally{authHost.Stop();stop.Cancel();listener.Stop();await authLoop;await gameLoop;}
sealed class Peer:IDisposable
{
    public TcpClient Client{get;}=new();
    ushort sequence;
    public async Task<byte[]> Read(CancellationToken token)=>await Wire.ReadServerFrameAsync(Client.GetStream(),token);
    public async Task Send(ushort opcode,byte[] body,CancellationToken token){byte[] frame=new byte[13+body.Length];frame[0]=1;BinaryPrimitives.WriteUInt16LittleEndian(frame.AsSpan(1),opcode);BinaryPrimitives.WriteInt32LittleEndian(frame.AsSpan(3),frame.Length);BinaryPrimitives.WriteUInt16LittleEndian(frame.AsSpan(11),sequence++);body.CopyTo(frame,13);BinaryPrimitives.WriteUInt32LittleEndian(frame.AsSpan(7),Wire.Checksum(frame.AsSpan(11)));await Client.GetStream().WriteAsync(frame,token);}
    public async Task<byte[][]> Exchange(ushort opcode,byte[] body){using var token=new CancellationTokenSource(TimeSpan.FromSeconds(30));await Send(opcode,body,token.Token);await Send(637,[],token.Token);var frames=new List<byte[]>();for(int i=0;i<512;i++){var f=await Read(token.Token);if(f[0]==1&&BinaryPrimitives.ReadUInt16LittleEndian(f.AsSpan(1))==637)return frames.ToArray();frames.Add(f);}throw new InvalidOperationException("Source read-only barrier missing");}
    // Ordinary duplicate request test only on the generated local owner.
    // No source queue state, socket timing or server state is injected.
    public async Task<byte[][]> ExchangeOrdinaryDuplicateSale(byte[] body){
        using var token=new CancellationTokenSource(TimeSpan.FromSeconds(30));
        byte[] Frame(ushort op,byte[] data){
            byte[] frame=new byte[13+data.Length];frame[0]=1;
            BinaryPrimitives.WriteUInt16LittleEndian(frame.AsSpan(1),op);
            BinaryPrimitives.WriteInt32LittleEndian(frame.AsSpan(3),frame.Length);
            BinaryPrimitives.WriteUInt16LittleEndian(frame.AsSpan(11),sequence++);
            data.CopyTo(frame,13);BinaryPrimitives.WriteUInt32LittleEndian(frame.AsSpan(7),Wire.Checksum(frame.AsSpan(11)));
            return frame;
        }
        await Client.GetStream().WriteAsync(Frame(681,body).Concat(Frame(681,body)).Concat(Frame(637,[])).ToArray(),token.Token);
        var frames=new List<byte[]>();
        for(int i=0;i<512;i++){
            var frame=await Read(token.Token);if(frame[0]==1&&BinaryPrimitives.ReadUInt16LittleEndian(frame.AsSpan(1))==637)return frames.ToArray();
            frames.Add(frame);
        }
        throw new InvalidOperationException("Source ordinary duplicate read-only barrier missing");
    }
    public void Dispose()=>Client.Dispose();
}

