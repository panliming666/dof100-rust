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

// A107 original source-only. Genuine first departure, ordinary crossing
// to one actual new source port, then automatic route to the already
// visited origin using actual wall/monotonic time. No clock/state injection,
// cargo, battle, reward, retry or source import; generated local owner only.
const BindingFlags Private=BindingFlags.Instance|BindingFlags.NonPublic;
const string Pin="fd72e69992bcdf9cf46257469944832420df8a28";
void Need(bool ok,string stage){if(!ok){Console.Error.WriteLine("CSHARP_A107_AUTO_RETURN_CHECK:"+stage);throw new InvalidOperationException("Original Airship first own auto return invariant: "+stage);}}
Need(args.Length==1&&Environment.GetEnvironmentVariable("SOURCE_COMMIT")==Pin,"exact source/private directory");
Need(Regex.IsMatch(Environment.GetEnvironmentVariable("RUST_COMMIT")??"","^[0-9a-f]{40}$"),"exact native reference");
string Env(string key)=>Environment.GetEnvironmentVariable(key)??throw new InvalidOperationException("Generated fixture required");
string connection=Env("CN100_MYSQL_CONNECTION"),dbUser=Env("RUST_AUTH_TEST_USER");
var options=new MySqlConnectionStringBuilder(connection);
Need(Regex.IsMatch(dbUser,"^audit_[0-9a-f]{12}$")&&options.Server=="127.0.0.1"&&options.Port==33360&&options.UserID==dbUser&&Regex.IsMatch(options.Database,"^dnf100_airship_auto_return_source_[0-9]+$"),"isolated original MySQL");
var owner=Env("CN100_TEST_GAME_OWNER");var password=Env("CN100_TEST_GAME_PASSWORD");var mac=Env("CN100_TEST_GAME_MAC");
Need(Regex.IsMatch(owner,"^fixture_[0-9a-f]{12}$")&&Regex.IsMatch(password,"^[0-9a-f]{48}$")&&Regex.IsMatch(mac,"^[0-9a-f]{12}$"),"generated original owner");
var dir=Path.GetFullPath(args[0]);
string temporary=Env("RUNNER_TEMP");
Need(OperatingSystem.IsLinux()&&Path.IsPathFullyQualified(temporary)&&Path.GetFullPath(temporary)==temporary&&Directory.Exists(temporary)&&(File.GetAttributes(temporary)&FileAttributes.ReparsePoint)==0&&
     Path.IsPathFullyQualified(args[0])&&args[0]==dir&&Path.GetDirectoryName(dir)==temporary&&
     Regex.IsMatch(Path.GetFileName(dir),"^airship-auto-return-source-[A-Za-z0-9]{6}$")&&Directory.Exists(dir)&&
     (File.GetAttributes(dir)&FileAttributes.ReparsePoint)==0&&File.GetUnixFileMode(dir)==(UnixFileMode.UserRead|UnixFileMode.UserWrite|UnixFileMode.UserExecute)&&
     !Directory.Exists(Path.Combine(dir,"world")),"private generated source directory");
var config=new AppConfig();CharStore.InitializeMySql(config);
var log=new FileLog(Path.Combine(dir,"log"));var store=new CharStore(config,log,Path.Combine(dir,"world"));
Need(store.Counts()==(0,0)&&store.CreateAccount(owner,password),"fresh original account");
byte grow=CharStore.NormalizeCareer(2,1);
Need(grow==1&&SkillBranches.HasBranch(2,grow),"ordinary original creation branch");
var role=store.CreateCharacter(owner,"飞空艇返航证",2,0,grow)??throw new InvalidOperationException("Original ordinary creation denied");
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
    Console.WriteLine("CSHARP_A107_AUTO_RETURN_STAGE:"+label);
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

var initialPanels=new List<byte[]>();var arrangedPanels=new List<byte[]>();var departurePanels=new List<byte[]>();byte[]? autoReturnedPanel=null;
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
void ExactBytes(byte[] b,int day,bool arranged,bool departed=false){
    Need(b.Length==0x2139&&b.SequenceEqual(OriginalSerializer(day)),"full actual original own N2072 equals source serializer");
    var boat=FestivalRules.Boats.Single(x=>x.Id==205);
    Need(boat.Hold[0]==3&&boat.Endurance[0]==13&&boat.Power[0]==50,"fixed source default ship independent values");
    Need(Value(b,0)==RealMarket(day)&&Value(b,4)==(departed?0:1)&&Value(b,8)==301&&Value(b,12)==301&&
         Value(b,0x28)==(arranged?1:2)&&Value(b,0x2c)==1000&&Value(b,0x30)==(arranged?13:0)&&
         Value(b,0x38)==(arranged?13:0)&&Value(b,0x3c)==(arranged?50:0)&&Value(b,0x40)==(arranged?3:0),"source exact fleet head and unchanged balance");
    for(int n=0;n<5;n++)Need(Value(b,0x44+4*n)==(arranged&&n==0?0:-1),"source active index only actual first owned ship");
    Need(Value(b,0x58)==205&&Value(b,0x5c)==0&&b[0x60]==(arranged?1:0),"source same owned docked ship and active flag");
    for(int n=1;n<10;n++)Need(Value(b,0x58+12*n)==-1,"source no other ship granted");
    Need(Value(b,0xd0)==0&&b.AsSpan(0xd4,0x4d0-0xd4).ToArray().All(x=>x==0),"source exact empty hold");
    for(int i=0;i<64;i++){
        int off=0x4d0+15*i;
        if(i>=rules.Length){Need(b.AsSpan(off,15).ToArray().All(x=>x==0),"source unused mission slots zero");continue;}
        int id=rules[i].Id,count=id is 1 or 7?1:0;
        Need(Value(b,off)==id&&Value(b,off+4)==count&&b.AsSpan(off+8,5).ToArray().All(x=>x==0)&&b[off+13]==(id==1?1:0)&&b[off+14]==0,"exact source own mission row and unclaimed flag unchanged");
    }
}
void ExactPanel(byte[] frame,int day,bool arranged,bool departed=false){
    var b=Body(frame);ExactBytes(b,day,arranged,departed);
    var panels=departed?departurePanels:arranged?arrangedPanels:initialPanels;
    if(panels.Count>0)Need(b.SequenceEqual(panels[0]),"same actual day no reroll or unintended fleet mutation");
    panels.Add(b);
}
async Task SelectAndReady(Peer peer,string stage,bool enabled,int day,bool arranged=false,bool departed=false){
    Console.WriteLine("CSHARP_A107_AUTO_RETURN_STAGE:"+stage);
    var select=await peer.Exchange(4,[0,0]);
    Need(select.Any(f=>Key(f,1,4)&&f[16]==1)&&select.Any(f=>Key(f,0,1)),"actual original own selection");
    var actor=Current();
    Need(actor.EntryQuestSyncPending&&!actor.ChannelReconnect&&!actor.ChannelEntryAreaPending,"actual Town entry before ready");
    var beforeReady=Capture();var ready=await peer.Exchange(1715,new byte[16]);
    Need(ReferenceEquals(Current(),actor)&&actor.BackpackInitSent&&!actor.EntryQuestSyncPending,"real same owner Town ready completed");
    var panels=select.Where(f=>Key(f,0,2072)).ToArray();
    Need(!ready.Any(f=>Key(f,0,2072)||Key(f,0,2074)),"readiness does not duplicate source C4 fleet/mission status");
    if(enabled){Need(panels.Length==1,"actual original enabled C4 full fleet/mission panel");ExactPanel(panels[0],day,arranged,departed);}
    else Need(panels.Length==0,"closed Airship panel not sent");
    Same(beforeReady,Capture());
}
async Task Pulse(Peer peer,string stage,bool expected,int day,bool arranged=false,bool departed=false){
    Console.WriteLine("CSHARP_A107_AUTO_RETURN_STAGE:"+stage);
    var actor=Current();Need(actor.BackpackInitSent&&!actor.EntryQuestSyncPending&&Day()==day,"same real source owner and service day");
    var before=Capture();var frames=await peer.Exchange(1715,new byte[16]);
    Need(frames.Any(f=>Key(f,1,1715)&&Body(f).SequenceEqual(new byte[]{1,0,0,0,0})),"actual source heartbeat ACK");
    var panels=frames.Where(f=>Key(f,0,2072)).ToArray();
    Need(panels.Length==(expected?1:0)&&!frames.Any(f=>f[0]==0&&Op(f) is >=2073 and <=2076),"exact full or absent source and no extra section mutation");
    if(expected)ExactPanel(panels[0],day,arranged,departed);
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
    Console.WriteLine("CSHARP_A107_AUTO_RETURN_STAGE:"+(master?"operator-enable":"operator-close"));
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
    Console.WriteLine("CSHARP_A107_AUTO_RETURN_STAGE:actual-owned-formation");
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
async Task<JsonNode> DepartOwnedFleet(Peer peer,int day,JsonNode before){
    Console.WriteLine("CSHARP_A107_AUTO_RETURN_STAGE:actual-first-owned-departure");
    var actor=Current();
    Need(actor.BackpackInitSent&&!actor.EntryQuestSyncPending&&Day()==day,"actual ready current original own actor and same day");
    Same(before,Capture());
    var beforeDoc=OwnAuctionDocument(before)??throw new InvalidOperationException("Actual original arranged fleet missing");
    var expected=JsonNode.Parse(beforeDoc["Raw"]!.GetValue<string>())!;
    var fleet=expected["Festivals"]![owner]!["Air2557"]!;
    Need(fleet["Version"]!.GetValue<long>()==2&&fleet["Day"]!.GetValue<int>()==day&&
         fleet["Port"]!.GetValue<int>()==301&&fleet["Home"]!.GetValue<int>()==301&&fleet["Map"]!.GetValue<int>()==19&&
         fleet["Destination"]!.GetValue<int>()==0&&fleet["Silver"]!.GetValue<int>()==1000&&
         fleet["Endurance"]!.GetValue<int>()==13&&fleet["Formations"]!.GetValue<int>()==1&&
         fleet["Using"]!.AsArray().Select(v=>v!.GetValue<int>()).SequenceEqual(new[]{1})&&
         fleet["Cargo"]!.AsObject().Count==0&&fleet["Purchases"]!.AsObject().Count==0&&fleet["Treasures"]!.AsArray().Count==0,
         "actual original selected owned starter docked with empty hold and genuine endurance");
    Need(arrangedPanels.Count==1&&Value(arrangedPanels[0],4)==1&&Value(arrangedPanels[0],8)==301&&
         Value(arrangedPanels[0],0x38)==13&&Value(arrangedPanels[0],0x40)==3&&Value(arrangedPanels[0],0xd0)==0,
         "actual prior published arranged fleet and docked source prerequisites");
    var region=FestivalRules.AirRegions[18];
    // Ordinary original manual departure only; no further sea movement,
    // exhaustion, return, encounters, target coordinates or reward.
    var request=new byte[8];
    BinaryPrimitives.WriteInt32LittleEndian(request,Event);
    BinaryPrimitives.WriteInt32LittleEndian(request.AsSpan(4),13);
    var frames=await peer.Exchange(681,request);
    Need(ReferenceEquals(Current(),actor)&&Day()==day,"same actual original current owner and day");
    var after=Capture();var afterDoc=OwnAuctionDocument(after)??throw new InvalidOperationException("Actual departure document missing");
    Need(afterDoc["Revision"]!.GetValue<long>()==beforeDoc["Revision"]!.GetValue<long>()+1,"one actual source departure document commit");
    fleet["Version"]=3;fleet["Port"]=0;fleet["Cell"]=region.Spawn;
    Need(JsonNode.DeepEquals(expected,JsonNode.Parse(afterDoc["Raw"]!.GetValue<string>())),"complete exact source own departure only port/cell/version, no endurance or side change");
    JsonNode WithoutAuction(JsonNode original){var clone=original.DeepClone();var docs=clone["Documents"]!.AsArray();var doc=OwnAuctionDocument(clone);if(doc!=null)docs.Remove(doc);return clone;}
    Same(WithoutAuction(before),WithoutAuction(after));
    var sections=frames.Where(f=>f[0]==0&&Op(f) is >=2072 and <=2076).ToArray();
    var acks=frames.Where(f=>Key(f,1,681)).ToArray();
    Need(sections.Length==1&&Key(sections[0],0,2072)&&acks.Length==1&&!frames.Any(f=>Key(f,0,488)),"exact original full sea view and ACK only");
    Need(Array.IndexOf(frames,sections[0])<Array.IndexOf(frames,acks[0]),"actual source full sea view before ACK");
    byte[] full=OriginalSerializer(day);ExactBytes(full,day,true,true);
    var predicted=arrangedPanels[0].ToArray();
    BinaryPrimitives.WriteInt32LittleEndian(predicted.AsSpan(4),0);
    BinaryPrimitives.WriteInt32LittleEndian(predicted.AsSpan(0x10),region.Column);
    BinaryPrimitives.WriteInt32LittleEndian(predicted.AsSpan(0x14),region.Row);
    BinaryPrimitives.WriteInt32LittleEndian(predicted.AsSpan(0x18),region.Spawn%35);
    BinaryPrimitives.WriteInt32LittleEndian(predicted.AsSpan(0x1c),region.Spawn/35);
    Need(full.SequenceEqual(predicted)&&Body(sections[0]).SequenceEqual(full),"exact full original N2072 changes only sea status and source spawn");
    var ack=new byte[45];ack[0]=1;
    BinaryPrimitives.WriteInt32LittleEndian(ack.AsSpan(1),Event);BinaryPrimitives.WriteInt32LittleEndian(ack.AsSpan(5),13);
    Need(Body(acks[0]).SequenceEqual(ack),"exact source departure ACK values zero");
    Need(!frames.Any(f=>Key(f,0,14)||Key(f,0,99)||Key(f,0,53)),"no bag/wallet/mail/reward notification");
    departurePanels.Add(full);Same(after,Capture());return after;
}

async Task<JsonNode> AutoReturnAfterRealNewPort(Peer peer,int day,JsonNode before){
    var actor=Current();
    Need(actor.BackpackInitSent&&!actor.EntryQuestSyncPending&&Day()==day,"actual ready current own departed source actor");
    Same(before,Capture());
    var current=before;
    var prior=OwnAuctionDocument(before)??throw new InvalidOperationException("Actual original departed fleet missing");
    var expected=JsonNode.Parse(prior["Raw"]!.GetValue<string>())!;
    var own=expected["Festivals"]![owner]!;var fleet=own["Air2557"]!;var side=own["Ship"]!;
    var origin=FestivalRules.AirRegions[18];var adjacent=FestivalRules.AirRegions[14];
    const int gateX=17,gateFrom=17,gateTo=857,arrivalCell=822,newPortCell=793;
    Need(origin.Row==3&&origin.Column==4&&origin.Spawn==328&&origin.Port==301&&origin.Gates.Contains(gateFrom)&&
        adjacent.Row==2&&adjacent.Column==4&&adjacent.Spawn==795&&adjacent.Port==302&&adjacent.Gates.Contains(gateTo)&&
        FestivalRules.AirObject(15,newPortCell)==302&&FestivalRules.MoveCost==1,"fixed original reciprocal adjacent region and real new dock objects");
    var route=FestivalRules.Ports.Single(p=>p.Id==302).AutoMove;
    Need(Enumerable.Range(0,route.Length/3).Any(i=>route[3*i]==301&&route[3*i+1]==3&&route[3*i+2]==30),"fixed original available automatic return quote");
    Need(fleet["Version"]!.GetValue<long>()==3&&fleet["Day"]!.GetValue<int>()==day&&fleet["Port"]!.GetValue<int>()==0&&
        fleet["Home"]!.GetValue<int>()==301&&fleet["Map"]!.GetValue<int>()==19&&fleet["Cell"]!.GetValue<int>()==origin.Spawn&&
        fleet["Destination"]!.GetValue<int>()==0&&fleet["ArriveAt"]!.GetValue<long>()==0&&
        fleet["Visited"]!.AsArray().Select(v=>v!.GetValue<int>()).SequenceEqual(new[]{301})&&
        fleet["Endurance"]!.GetValue<int>()==13&&fleet["Silver"]!.GetValue<int>()==1000&&
        fleet["Using"]!.AsArray().Select(v=>v!.GetValue<int>()).SequenceEqual(new[]{1})&&
        fleet["Cargo"]!.AsObject().Count==0&&fleet["Purchases"]!.AsObject().Count==0&&
        side["Revision"]!.GetValue<long>()==1&&side["EnduranceDay"]!.GetValue<int>()<day&&
        side["Total"]!.AsObject().Count==0&&JsonNode.DeepEquals(side["Today"],new JsonObject{["1"]=1,["7"]=1}),
        "genuine first actual own departure and prior ordinary login only");
    Need(departurePanels.Count==1&&Value(departurePanels[0],4)==0&&Value(departurePanels[0],8)==301&&
        Value(departurePanels[0],0x10)==4&&Value(departurePanels[0],0x14)==3&&
        Value(departurePanels[0],0x18)==origin.Spawn%35&&Value(departurePanels[0],0x1c)==origin.Spawn/35,
        "actual initial own published departure panel");
    byte[] predicted=departurePanels[0].ToArray();
    void Put(int at,int value)=>BinaryPrimitives.WriteInt32LittleEndian(predicted.AsSpan(at),value);
    void PutTime(long value)=>BinaryPrimitives.WriteInt64LittleEndian(predicted.AsSpan(0x20),value);
    void Point(int col,int rowIndex,int cell){Put(0x10,col);Put(0x14,rowIndex);Put(0x18,cell%35);Put(0x1c,cell/35);}
    void Count(int id,int value){
        Need(Value(predicted,0x4d0+(id-1)*15)==id,"original task identifier preserved");
        Put(0x4d0+(id-1)*15+4,value);
    }
    byte[] MoveRequest(int action,params int[] values){
        byte[] body=new byte[8+4*values.Length];BinaryPrimitives.WriteInt32LittleEndian(body,Event);
        BinaryPrimitives.WriteInt32LittleEndian(body.AsSpan(4),action);
        for(int i=0;i<values.Length;i++)BinaryPrimitives.WriteInt32LittleEndian(body.AsSpan(8+4*i),values[i]);
        return body;
    }
    byte[] HeadHold()=>predicted[..0x44].Concat(predicted.AsSpan(0xd0,0x400).ToArray()).ToArray();
    byte[] HeadTasks()=>predicted[..0x44].Concat(predicted.AsSpan(0x4d0,0x3c0).ToArray()).ToArray();
    void ExactResponse(byte[][] frames,int action,int section,byte[] sectionBody,params int[] values){
        var notices=frames.Where(f=>f[0]==0&&Op(f) is >=2072 and <=2076).ToArray();
        var acks=frames.Where(f=>Key(f,1,681)).ToArray();
        Need(notices.Length==1&&Key(notices[0],0,(ushort)section)&&Body(notices[0]).SequenceEqual(sectionBody)&&acks.Length==1&&
            Array.IndexOf(frames,notices[0])<Array.IndexOf(frames,acks[0])&&!frames.Any(f=>Key(f,0,488)),
            "exact original current navigation section before own ACK only");
        byte[] ack=new byte[45];ack[0]=1;
        BinaryPrimitives.WriteInt32LittleEndian(ack.AsSpan(1),Event);BinaryPrimitives.WriteInt32LittleEndian(ack.AsSpan(5),action);
        for(int i=0;i<values.Length;i++)BinaryPrimitives.WriteInt32LittleEndian(ack.AsSpan(13+4*i),values[i]);
        Need(Body(acks[0]).SequenceEqual(ack),"exact original navigation receipt values");
        Need(!frames.Any(f=>Key(f,0,14)||Key(f,0,99)||Key(f,0,53)),"no ordinary bag wallet mail reward");
    }
    JsonNode WithoutAuction(JsonNode original){var clone=original.DeepClone();var docs=clone["Documents"]!.AsArray();var doc=OwnAuctionDocument(clone);if(doc!=null)docs.Remove(doc);return clone;}
    void CommitOnly(JsonNode observed,string stage){
        Need(ReferenceEquals(Current(),actor)&&Day()==day,"same actual current source actor and day");
        var previous=OwnAuctionDocument(current)??throw new InvalidOperationException("Actual prior document missing");
        var next=OwnAuctionDocument(observed)??throw new InvalidOperationException("Actual new document missing");
        Need(next["Revision"]!.GetValue<long>()==previous["Revision"]!.GetValue<long>()+1,"one actual source stage document commit: "+stage);
        Need(JsonNode.DeepEquals(expected,JsonNode.Parse(next["Raw"]!.GetValue<string>())),"whole original expected source document only: "+stage);
        Same(WithoutAuction(current),WithoutAuction(observed));
        Need(OriginalSerializer(day).SequenceEqual(predicted),"exact original complete own panel for stage: "+stage);
        Same(observed,Capture());current=observed;
    }

    Console.WriteLine("CSHARP_A107_AUTO_RETURN_STAGE:actual-origin-gate-move");
    var frames=await peer.Exchange(681,MoveRequest(21,gateX,0));
    fleet["Version"]=4;fleet["Cell"]=gateFrom;Point(4,3,gateFrom);
    CommitOnly(Capture(),"origin gate move");
    ExactResponse(frames,21,2075,HeadHold());

    Console.WriteLine("CSHARP_A107_AUTO_RETURN_STAGE:actual-reciprocal-cross");
    frames=await peer.Exchange(681,MoveRequest(14,4,2,gateX,23));
    fleet["Version"]=5;fleet["Map"]=15;fleet["Cell"]=arrivalCell;fleet["Endurance"]=12;
    side["Revision"]=2;side["EnduranceDay"]=day;
    foreach(int id in new[]{2,3,4}){side["Today"]![id.ToString()]=1;Count(id,1);}
    foreach(int id in new[]{13,14,15,16}){side["Total"]![id.ToString()]=1;Count(id,1);}
    Point(4,2,arrivalCell);Put(0x38,12);
    CommitOnly(Capture(),"reciprocal crossing");
    ExactResponse(frames,14,2074,HeadTasks());

    Console.WriteLine("CSHARP_A107_AUTO_RETURN_STAGE:actual-new-port-move");
    frames=await peer.Exchange(681,MoveRequest(21,newPortCell%35,newPortCell/35));
    fleet["Version"]=6;fleet["Cell"]=newPortCell;Point(4,2,newPortCell);
    CommitOnly(Capture(),"new port move");
    ExactResponse(frames,21,2075,HeadHold());

    Console.WriteLine("CSHARP_A107_AUTO_RETURN_STAGE:actual-new-port-dock");
    frames=await peer.Exchange(681,MoveRequest(16,302,newPortCell%35,newPortCell/35));
    fleet["Version"]=7;fleet["Port"]=302;fleet["Home"]=302;fleet["Cell"]=adjacent.Spawn;
    fleet["Visited"]=new JsonArray(301,302);
    side["Revision"]=3;side["FoundCities"]=new JsonArray(302);
    foreach(int id in new[]{29,30}){side["Total"]![id.ToString()]=1;Count(id,1);}
    Put(4,1);Put(8,302);Put(12,302);Point(4,2,adjacent.Spawn);
    Need(Value(predicted,0x890+6)==302,"fixed original port display row");
    predicted[0x890+6+4]=1;
    CommitOnly(Capture(),"new visited port dock");
    ExactResponse(frames,16,2072,predicted,302,1);

    Console.WriteLine("CSHARP_A107_AUTO_RETURN_STAGE:actual-auto-start");
    var startWall=DateTimeOffset.UtcNow;var transitWatch=System.Diagnostics.Stopwatch.StartNew();
    frames=await peer.Exchange(681,MoveRequest(12,301));
    var endWall=DateTimeOffset.UtcNow;
    var started=Capture();var startedDoc=OwnAuctionDocument(started)??throw new InvalidOperationException("Actual original automatic route document missing");
    var startedRaw=JsonNode.Parse(startedDoc["Raw"]!.GetValue<string>())!;
    long due=startedRaw["Festivals"]![owner]!["Air2557"]!["ArriveAt"]!.GetValue<long>();
    Need(due>=startWall.ToUnixTimeSeconds()+30&&due<=endWall.ToUnixTimeSeconds()+30&&due>endWall.ToUnixTimeSeconds(),
        "observed actual source deadline exactly original thirty seconds");
    fleet["Version"]=8;fleet["Destination"]=301;fleet["ArriveAt"]=due;fleet["Endurance"]=9;
    side["Revision"]=4;
    foreach(int id in new[]{2,3,4}){side["Today"]![id.ToString()]=4;Count(id,4);}
    Put(4,2);Put(12,301);PutTime(due);Put(0x38,9);
    CommitOnly(started,"automatic route start");
    ExactResponse(frames,12,2072,predicted);

    foreach(int early in new[]{8,18}){
        while(transitWatch.Elapsed<TimeSpan.FromSeconds(early))await Task.Delay(100);
        Need(Day()==day&&DateTimeOffset.UtcNow.ToUnixTimeSeconds()<due&&transitWatch.Elapsed<TimeSpan.FromSeconds(early+4),
            "actual early ordinary heartbeat before natural original deadline");
        await Pulse(peer,"auto-before-due",false,day);
        Need(DateTimeOffset.UtcNow.ToUnixTimeSeconds()<due,"actual early heartbeat remains before due");
        Same(started,Capture());
    }
    Console.WriteLine("CSHARP_A107_AUTO_RETURN_STAGE:natural-auto-arrival-wait");
    while(transitWatch.Elapsed<TimeSpan.FromSeconds(31)||DateTimeOffset.UtcNow.ToUnixTimeSeconds()<due){
        Need(Day()==day&&transitWatch.Elapsed<TimeSpan.FromSeconds(42),"bounded actual wall and monotonic arrival wait");
        await Task.Delay(100);
    }
    Need(Day()==day&&transitWatch.Elapsed>=TimeSpan.FromSeconds(31)&&DateTimeOffset.UtcNow.ToUnixTimeSeconds()>=due,
        "real source auto deadline elapsed without clock changes");
    Same(started,Capture());
    frames=await peer.Exchange(1715,new byte[16]);
    Need(frames.Any(f=>Key(f,1,1715)&&Body(f).SequenceEqual(new byte[]{1,0,0,0,0})),"actual ordinary arrival heartbeat ACK");
    var arrived=Capture();
    fleet["Version"]=9;fleet["Port"]=301;fleet["Home"]=301;fleet["Map"]=19;fleet["Cell"]=origin.Spawn;
    fleet["Destination"]=0;fleet["ArriveAt"]=0;
    Put(4,1);Put(8,301);Put(12,301);Point(4,3,origin.Spawn);PutTime(0);
    CommitOnly(arrived,"real timed arrival");
    var finalPanels=frames.Where(f=>Key(f,0,2072)).ToArray();
    Need(finalPanels.Length==1&&Body(finalPanels[0]).SequenceEqual(predicted)&&!frames.Any(f=>f[0]==0&&Op(f) is >=2073 and <=2076)&&
        !frames.Any(f=>Key(f,0,14)||Key(f,0,99)||Key(f,0,53)||Key(f,0,488)),"actual natural arrival full original own view only");
    autoReturnedPanel=predicted.ToArray();return arrived;
}

try{
    int day=Day();Need(day>0&&day==DateOnly.FromDateTime(DateTimeOffset.UtcNow.AddMinutes(3).ToOffset(TimeSpan.FromHours(8)).DateTime.AddHours(-6)).DayNumber,"actual real service day and natural auto route margin");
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
        var departed=await DepartOwnedFleet(enabled,day,arranged);
        retained=await AutoReturnAfterRealNewPort(enabled,day,departed);
        await Pulse(enabled,"same-day-repeat",false,day,true);Same(retained,Capture());
        await Exit(enabled);Same(retained,Capture());
    }
    using(var fresh=await Authenticate("same-day-fresh-auth")){
        Console.WriteLine("CSHARP_A107_AUTO_RETURN_STAGE:same-day-fresh-entry");
        var select=await fresh.Exchange(4,[0,0]);
        Need(select.Any(f=>Key(f,1,4)&&f[16]==1)&&select.Any(f=>Key(f,0,1)),"actual original same own returned C4");
        var actor=Current();Need(actor.EntryQuestSyncPending&&!actor.ChannelReconnect&&!actor.ChannelEntryAreaPending,"actual own returned before ready");
        var panels=select.Where(f=>Key(f,0,2072)).ToArray();
        Need(autoReturnedPanel!=null&&panels.Length==1&&Body(panels[0]).SequenceEqual(autoReturnedPanel),"actual fresh returned own full source panel retained");
        Same(retained,Capture());
        var ready=await fresh.Exchange(1715,new byte[16]);
        Need(ReferenceEquals(Current(),actor)&&actor.BackpackInitSent&&!actor.EntryQuestSyncPending&&!ready.Any(f=>f[0]==0&&Op(f) is >=2072 and <=2076),"actual fresh ready no repeat source panel");
        Same(retained,Capture());
        Configure(false);await Pulse(fresh,"final-close-pulse",false,day,true);Same(retained,Capture());
        await Exit(fresh);Same(retained,Capture());
    }
    Need(Day()==day&&online.Count==0&&initialPanels.Count==1&&arrangedPanels.Count==1&&departurePanels.Count==1&&autoReturnedPanel!=null,"same actual day true auto return and current owner retired");
    Console.WriteLine("CSHARP_A107_AUTO_RETURN_PASS real_auth=3 actual_first_fleet=1 actual_formation=1 actual_departure=1 actual_reciprocal_gate_cross=1 actual_new_visited302=1 auto_return_visited301=1 real_wait30s=1 early_heartbeat_zero=2 actual_arrival=1 source_endurance13_to9=1 source_silver1000_unchanged=1 fresh_retained=1 own_doc_commits=9 no_other_assets_or_route=true");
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

