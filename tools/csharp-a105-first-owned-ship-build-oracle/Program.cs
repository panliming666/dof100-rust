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

// A112 original source only: actual own first ordinary same-region battle.
// Reproduce lawful first fleet, formation and departure; move to a fixed
// original map object, then execute one actual source battle through real RNG.
// No source state import, seed, reroll, other route, cargo, reward claim or grant.
const BindingFlags Private=BindingFlags.Instance|BindingFlags.NonPublic;
const string Pin="fd72e69992bcdf9cf46257469944832420df8a28";
void Need(bool ok,string stage){if(!ok){Console.Error.WriteLine("CSHARP_A105_CHECK:"+stage);throw new InvalidOperationException("Original Airship first own same-region battle invariant: "+stage);}}
Need(args.Length==1&&Environment.GetEnvironmentVariable("SOURCE_COMMIT")==Pin,"exact source/private directory");
Need(Regex.IsMatch(Environment.GetEnvironmentVariable("RUST_COMMIT")??"","^[0-9a-f]{40}$"),"exact native reference");
string Env(string key)=>Environment.GetEnvironmentVariable(key)??throw new InvalidOperationException("Generated fixture required");
string connection=Env("CN100_MYSQL_CONNECTION"),dbUser=Env("RUST_AUTH_TEST_USER");
var options=new MySqlConnectionStringBuilder(connection);
Need(Regex.IsMatch(dbUser,"^audit_[0-9a-f]{12}$")&&options.Server=="127.0.0.1"&&options.Port==33360&&options.UserID==dbUser&&Regex.IsMatch(options.Database,"^dnf100_a105_first_owned_ship_source_[0-9]+$"),"isolated original MySQL");
var owner=Env("CN100_TEST_GAME_OWNER");var password=Env("CN100_TEST_GAME_PASSWORD");var mac=Env("CN100_TEST_GAME_MAC");
Need(Regex.IsMatch(owner,"^fixture_[0-9a-f]{12}$")&&Regex.IsMatch(password,"^[0-9a-f]{48}$")&&Regex.IsMatch(mac,"^[0-9a-f]{12}$"),"generated original owner");
var dir=Path.GetFullPath(args[0]);
string temporary=Env("RUNNER_TEMP");
Need(OperatingSystem.IsLinux()&&Path.IsPathFullyQualified(temporary)&&Path.GetFullPath(temporary)==temporary&&Directory.Exists(temporary)&&(File.GetAttributes(temporary)&FileAttributes.ReparsePoint)==0&&
     Path.IsPathFullyQualified(args[0])&&args[0]==dir&&Path.GetDirectoryName(dir)==temporary&&
     Regex.IsMatch(Path.GetFileName(dir),"^a105-first-owned-ship-source-[A-Za-z0-9]{6}$")&&Directory.Exists(dir)&&
     (File.GetAttributes(dir)&FileAttributes.ReparsePoint)==0&&File.GetUnixFileMode(dir)==(UnixFileMode.UserRead|UnixFileMode.UserWrite|UnixFileMode.UserExecute)&&
     !Directory.Exists(Path.Combine(dir,"world")),"private generated source directory");
var config=new AppConfig();CharStore.InitializeMySql(config);
var log=new FileLog(Path.Combine(dir,"log"));var store=new CharStore(config,log,Path.Combine(dir,"world"));
Need(store.Counts()==(0,0)&&store.CreateAccount(owner,password),"fresh original account");
byte grow=CharStore.NormalizeCareer(2,1);
Need(grow==1&&SkillBranches.HasBranch(2,grow),"ordinary original creation branch");
var role=store.CreateCharacter(owner,"飞空艇战斗证",2,0,grow)??throw new InvalidOperationException("Original ordinary creation denied");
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
    Console.WriteLine("CSHARP_A105_STAGE:"+label);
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

var initialPanels=new List<byte[]>();var arrangedPanels=new List<byte[]>();var departurePanels=new List<byte[]>();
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
byte[]? battlePanel=null;
async Task SelectAndReady(Peer peer,string stage,bool enabled,int day,bool arranged=false,bool departed=false,bool battled=false){
    Console.WriteLine("CSHARP_A105_STAGE:"+stage);
    var select=await peer.Exchange(4,[0,0]);
    Need(select.Any(f=>Key(f,1,4)&&f[16]==1)&&select.Any(f=>Key(f,0,1)),"actual original own selection");
    var actor=Current();
    Need(actor.EntryQuestSyncPending&&!actor.ChannelReconnect&&!actor.ChannelEntryAreaPending,"actual Town entry before ready");
    var beforeReady=Capture();var ready=await peer.Exchange(1715,new byte[16]);
    Need(ReferenceEquals(Current(),actor)&&actor.BackpackInitSent&&!actor.EntryQuestSyncPending,"real same owner Town ready completed");
    var panels=select.Where(f=>Key(f,0,2072)).ToArray();
    Need(!ready.Any(f=>Key(f,0,2072)||Key(f,0,2074)),"readiness does not duplicate source C4 fleet/mission status");
    if(enabled){
        Need(panels.Length==1,"actual original enabled C4 full fleet/mission panel");
        if(battled)Need(battlePanel!=null&&Body(panels[0]).SequenceEqual(battlePanel)&&Body(panels[0]).SequenceEqual(OriginalSerializer(day)),"actual fresh same owner complete won source panel retained");
        else ExactPanel(panels[0],day,arranged,departed);
    }
    else Need(panels.Length==0,"closed Airship panel not sent");
    Same(beforeReady,Capture());
}
async Task Pulse(Peer peer,string stage,bool expected,int day,bool arranged=false,bool departed=false){
    Console.WriteLine("CSHARP_A105_STAGE:"+stage);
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
    Console.WriteLine("CSHARP_A105_STAGE:"+(master?"operator-enable":"operator-close"));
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
    Console.WriteLine("CSHARP_A105_STAGE:actual-owned-formation");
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
    Console.WriteLine("CSHARP_A105_STAGE:actual-first-owned-departure");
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

async Task<JsonNode> FightFirstOrdinaryEnemy(Peer peer,int day,JsonNode before){
    Console.WriteLine("CSHARP_A105_STAGE:actual-current-enemy-move");
    var actor=Current();Need(actor.BackpackInitSent&&!actor.EntryQuestSyncPending&&Day()==day,"actual ready current original own sea actor");
    Same(before,Capture());
    var beforeDoc=OwnAuctionDocument(before)??throw new InvalidOperationException("Actual original departed fleet missing");
    var expected=JsonNode.Parse(beforeDoc["Raw"]!.GetValue<string>())!;
    var fleet=expected["Festivals"]![owner]!["Air2557"]!;
    var region=FestivalRules.AirRegions[18];
    const int cell=501, city=301, enemyId=108;
    Need(region.Port==city&&FestivalRules.AirObject(19,cell)==enemyId&&region.Spawn!=cell,
        "fixed actual source current map nearest ordinary enemy object");
    Need(fleet["Version"]!.GetValue<long>()==3&&fleet["Day"]!.GetValue<int>()==day&&fleet["Port"]!.GetValue<int>()==0&&
        fleet["Home"]!.GetValue<int>()==city&&fleet["Map"]!.GetValue<int>()==19&&fleet["Cell"]!.GetValue<int>()==region.Spawn&&
        fleet["Destination"]!.GetValue<int>()==0&&fleet["ArriveAt"]!.GetValue<long>()==0&&
        fleet["Visited"]!.AsArray().Select(v=>v!.GetValue<int>()).SequenceEqual(new[]{city})&&
        fleet["Endurance"]!.GetValue<int>()==13&&fleet["Silver"]!.GetValue<int>()==1000&&
        fleet["Using"]!.AsArray().Select(v=>v!.GetValue<int>()).SequenceEqual(new[]{1})&&
        fleet["Cargo"]!.AsObject().Count==0&&fleet["Purchases"]!.AsObject().Count==0,
        "actual own departed starter at source regional spawn and known port history");
    Need(departurePanels.Count==1&&Value(departurePanels[0],4)==0&&Value(departurePanels[0],8)==city&&
        Value(departurePanels[0],0x10)==region.Column&&Value(departurePanels[0],0x14)==region.Row&&
        Value(departurePanels[0],0x18)==region.Spawn%35&&Value(departurePanels[0],0x1c)==region.Spawn/35,
        "actual prior published full own sea view at source current spawn");
    byte[] MoveRequest(int action,params int[] values){
        byte[] body=new byte[8+4*values.Length];BinaryPrimitives.WriteInt32LittleEndian(body,Event);
        BinaryPrimitives.WriteInt32LittleEndian(body.AsSpan(4),action);
        for(int i=0;i<values.Length;i++)BinaryPrimitives.WriteInt32LittleEndian(body.AsSpan(8+4*i),values[i]);
        return body;
    }
    void ExactResponse(byte[][] frames,int action,int section,byte[] sectionBody,params int[] values){
        var sections=frames.Where(f=>f[0]==0&&Op(f) is >=2072 and <=2076).ToArray();
        var acks=frames.Where(f=>Key(f,1,681)).ToArray();
        Need(sections.Length==1&&Key(sections[0],0,(ushort)section)&&Body(sections[0]).SequenceEqual(sectionBody)&&acks.Length==1&&
            Array.IndexOf(frames,sections[0])<Array.IndexOf(frames,acks[0])&&!frames.Any(f=>Key(f,0,488)),
            "exact original current navigation section before own ACK only");
        byte[] ack=new byte[45];ack[0]=1;
        BinaryPrimitives.WriteInt32LittleEndian(ack.AsSpan(1),Event);BinaryPrimitives.WriteInt32LittleEndian(ack.AsSpan(5),action);
        for(int i=0;i<values.Length;i++)BinaryPrimitives.WriteInt32LittleEndian(ack.AsSpan(13+4*i),values[i]);
        Need(Body(acks[0]).SequenceEqual(ack),"exact original navigation receipt values");
        Need(!frames.Any(f=>Key(f,0,14)||Key(f,0,99)||Key(f,0,53)),"no ordinary bag wallet mail reward");
    }
    JsonNode WithoutAuction(JsonNode original){var clone=original.DeepClone();var docs=clone["Documents"]!.AsArray();var doc=OwnAuctionDocument(clone);if(doc!=null)docs.Remove(doc);return clone;}

    // The genuine source movement command within this same region, only to
    // the fixed original ordinary enemy object in the current region.
    var movedFrames=await peer.Exchange(681,MoveRequest(21,cell%35,cell/35));
    Need(ReferenceEquals(Current(),actor)&&Day()==day,"same actual own actor and day after movement");
    var moved=Capture();var movedDoc=OwnAuctionDocument(moved)??throw new InvalidOperationException("Actual original moved fleet missing");
    Need(movedDoc["Revision"]!.GetValue<long>()==beforeDoc["Revision"]!.GetValue<long>()+1,"one actual source same-region movement document commit");
    fleet["Version"]=4;fleet["Cell"]=cell;
    Need(JsonNode.DeepEquals(expected,JsonNode.Parse(movedDoc["Raw"]!.GetValue<string>())),"exact original movement only cell/version, endurance and side unchanged");
    Same(WithoutAuction(before),WithoutAuction(moved));
    byte[] movedFull=OriginalSerializer(day);ExactBytes(movedFull,day,true,true);
    byte[] predicted=departurePanels[0].ToArray();
    BinaryPrimitives.WriteInt32LittleEndian(predicted.AsSpan(0x18),cell%35);
    BinaryPrimitives.WriteInt32LittleEndian(predicted.AsSpan(0x1c),cell/35);
    Need(movedFull.SequenceEqual(predicted),"actual source current sea panel only fixed enemy cell movement");
    ExactResponse(movedFrames,21,2075,movedFull[..0x44].Concat(movedFull.AsSpan(0xd0,0x400).ToArray()).ToArray());
    Same(moved,Capture());

    Console.WriteLine("CSHARP_A105_STAGE:actual-first-ordinary-battle");
    var enemy=FestivalRules.AirEnemies.Single(e=>e.Id==enemyId);
    var boat=FestivalRules.Boats.Single(x=>x.Id==205);
    int gap=enemy.Power-boat.Power[0];
    var odds=FestivalRules.BattleOdds;
    int rate=Enumerable.Range(0,odds.Length/3).Where(n=>gap>=odds[n*3]&&gap<=odds[n*3+1]).Select(n=>odds[n*3+2]).Single();
    Need(enemy.Endurance==3&&enemy.Power==40&&enemy.Kind==0&&enemy.WinSilver==250&&enemy.LostCount==1&&enemy.LostSilver==5&&
        boat.Power[0]==50&&gap==-10&&rate==1000,"exact source ordinary enemy and guaranteed source-table rate; no RNG override");
    Need(fleet["Collected"]!.AsArray().Count==0&&fleet["Treasures"]!.AsArray().Count==0&&
        fleet["Cell"]!.GetValue<int>()==cell&&fleet["Endurance"]!.GetValue<int>()==13&&fleet["Silver"]!.GetValue<int>()==1000,
        "actual moved own first ordinary encounter and real capacity, no prior battle or treasure");
    var side=expected["Festivals"]![owner]!["Ship"]!;
    Need(side["Revision"]!.GetValue<long>()==1&&side["Day"]!.GetValue<int>()==day&&side["LastConnect"]!.GetValue<int>()==day&&
        side["EnduranceDay"]!.GetValue<int>()<day&&side["Total"]!.AsObject().Count==0&&
        JsonNode.DeepEquals(side["Today"],new JsonObject{["1"]=1,["7"]=1}),"actual only first prior login fact, no seeded battle history");
    Need(rules.Where(r=>r.Id is 2 or 3 or 4).All(r=>r.Daily&&r.Kind=="use endurance"&&r.Param==0)&&
        rules.Where(r=>r.Id is 13 or 14 or 15 or 16).All(r=>!r.Daily&&r.Kind=="daily use endurance"&&r.Param==1)&&
        rules.Single(r=>r.Id==8) is {Daily:false,Kind:"kill specific monster",Param:108,Goal:1}&&
        rules.Where(r=>r.Id is 23 or 24).All(r=>!r.Daily&&r.Kind=="kill monster"&&r.Param==0),
        "fixed exact source endurance and ordinary kill task rules");
    // Ordinary actual source battle at the actually reached enemy object.
    // AirFight03 executes its own real RNG; no seed, callback replacement or
    // reroll. Source odds 1000/1000 follow actual starter50 versus monster40.
    var battleRequest=MoveRequest(9,enemyId,cell%35,cell/35);
    var battleFrames=await peer.Exchange(681,battleRequest);
    Need(ReferenceEquals(Current(),actor)&&Day()==day,"same actual own actor and day after battle");
    var won=Capture();var wonDoc=OwnAuctionDocument(won)??throw new InvalidOperationException("Actual original battle document missing");
    Need(wonDoc["Revision"]!.GetValue<long>()==movedDoc["Revision"]!.GetValue<long>()+1,"one actual source first battle document commit");
    fleet["Version"]=5;fleet["Endurance"]=10;fleet["Silver"]=1250;fleet["Collected"]=new JsonArray(19000+cell);
    side["Revision"]=4;side["EnduranceDay"]=day;
    foreach(int id in new[]{2,3,4})side["Today"]![id.ToString()]=3;
    foreach(int id in new[]{8,13,14,15,16,23,24})side["Total"]![id.ToString()]=1;
    Need(JsonNode.DeepEquals(expected,JsonNode.Parse(wonDoc["Raw"]!.GetValue<string>())),"exact full source battle document; only endurance, virtual silver, collected object and original side facts changed");
    Same(WithoutAuction(moved),WithoutAuction(won));
    byte[] full=OriginalSerializer(day);predicted=movedFull.ToArray();
    BinaryPrimitives.WriteInt32LittleEndian(predicted.AsSpan(0x2c),1250);
    BinaryPrimitives.WriteInt32LittleEndian(predicted.AsSpan(0x38),10);
    foreach(int id in new[]{2,3,4})BinaryPrimitives.WriteInt32LittleEndian(predicted.AsSpan(0x4d0+15*(id-1)+4),3);
    foreach(int id in new[]{8,13,14,15,16,23,24})BinaryPrimitives.WriteInt32LittleEndian(predicted.AsSpan(0x4d0+15*(id-1)+4),1);
    predicted[0x4d0+15*(8-1)+13]=1;
    int[] point=[region.Column,region.Row,cell%35,cell/35,enemyId];
    for(int n=0;n<point.Length;n++)BinaryPrimitives.WriteInt32LittleEndian(predicted.AsSpan(0x8c0+4*n),point[n]);
    Need(full.SequenceEqual(predicted),"exact source full battle projection only battle header, original tasks and one collected marker");
    var sections=battleFrames.Where(f=>f[0]==0&&Op(f) is >=2072 and <=2076).ToArray();
    var acks=battleFrames.Where(f=>Key(f,1,681)).ToArray();
    Need(sections.Length==2&&Key(sections[0],0,2076)&&Key(sections[1],0,2074)&&acks.Length==1&&
        Array.IndexOf(battleFrames,sections[0])<Array.IndexOf(battleFrames,sections[1])&&
        Array.IndexOf(battleFrames,sections[1])<Array.IndexOf(battleFrames,acks[0]),
        "source exact map section then task section before own battle ACK");
    Need(Body(sections[0]).SequenceEqual(full[..0x44].Concat(full.AsSpan(0x890).ToArray()).Concat(full.AsSpan(0xd0,0x400).ToArray()))&&
        Body(sections[1]).SequenceEqual(full[..0x44].Concat(full.AsSpan(0x4d0,0x3c0).ToArray())),"exact original battle map and mission section bytes");
    byte[] wonAck=new byte[45];wonAck[0]=1;
    BinaryPrimitives.WriteInt32LittleEndian(wonAck.AsSpan(1),Event);BinaryPrimitives.WriteInt32LittleEndian(wonAck.AsSpan(5),9);
    BinaryPrimitives.WriteInt32LittleEndian(wonAck.AsSpan(13),1);BinaryPrimitives.WriteInt32LittleEndian(wonAck.AsSpan(17),250);
    Need(Body(acks[0]).SequenceEqual(wonAck)&&!battleFrames.Any(f=>Key(f,0,488)||Key(f,0,14)||Key(f,0,99)||Key(f,0,53)),
        "exact source actual winning receipt and no ordinary asset or mail grant");
    Same(won,Capture());
    // The source already-collected guard rejects this same encounter before
    // RNG; this is a one-time refusal check, never a reroll or second battle.
    var duplicate=await peer.Exchange(681,battleRequest);
    var rejected=duplicate.Where(f=>Key(f,1,681)).ToArray();
    var panels=duplicate.Where(f=>Key(f,0,2072)).ToArray();
    byte[] fail=new byte[47];BinaryPrimitives.WriteUInt16LittleEndian(fail.AsSpan(1),19);
    BinaryPrimitives.WriteInt32LittleEndian(fail.AsSpan(3),Event);BinaryPrimitives.WriteInt32LittleEndian(fail.AsSpan(7),9);
    Need(rejected.Length==1&&Body(rejected[0]).SequenceEqual(fail)&&panels.Length==1&&Body(panels[0]).SequenceEqual(full)&&
        Array.IndexOf(duplicate,panels[0])<Array.IndexOf(duplicate,rejected[0])&&
        !duplicate.Any(f=>f[0]==0&&Op(f) is >=2073 and <=2076)&&
        !duplicate.Any(f=>Key(f,0,488)||Key(f,0,14)||Key(f,0,99)||Key(f,0,53)),"actual original already collected refusal and exact unchanged view");
    Same(won,Capture());Need(ReferenceEquals(Current(),actor)&&Day()==day,"same actual current owner after refusal");
    battlePanel=full;return won;
}

async Task<JsonNode> ContinueFirstShipBuild(Peer peer,int day,JsonNode before){
    var actor=Current();Need(actor.BackpackInitSent&&!actor.EntryQuestSyncPending&&Day()==day,"actual current ordinary own ready");
    JsonNode current=before;int wins=1,spent=3;
    JsonNode WithoutAuction(JsonNode original){var copy=original.DeepClone();var docs=copy["Documents"]!.AsArray();var own=OwnAuctionDocument(copy);if(own!=null)docs.Remove(own);return copy;}
    JsonNode Own(){var d=OwnAuctionDocument(current)??throw new InvalidOperationException("actual own fleet missing");return JsonNode.Parse(d["Raw"]!.GetValue<string>())!["Festivals"]![owner]!;}
    int Field(string key)=>Own()["Air2557"]![key]!.GetValue<int>();
    async Task Step(int action,int[] args,int[] vals,int[] opcodes,Action<JsonNode,JsonNode> change){
        Need(ReferenceEquals(Current(),actor)&&Day()==day,"same real current source owner/day");Same(current,Capture());
        var old=OwnAuctionDocument(current)??throw new InvalidOperationException("actual own document missing");
        var expected=JsonNode.Parse(old["Raw"]!.GetValue<string>())!;var own=expected["Festivals"]![owner]!;var fleet=own["Air2557"]!;var side=own["Ship"]!;
        fleet["Version"]=checked(fleet["Version"]!.GetValue<long>()+1);change(fleet,side);
        var request=new byte[8+4*args.Length];BinaryPrimitives.WriteInt32LittleEndian(request,Event);BinaryPrimitives.WriteInt32LittleEndian(request.AsSpan(4),action);
        for(int i=0;i<args.Length;i++)BinaryPrimitives.WriteInt32LittleEndian(request.AsSpan(8+4*i),args[i]);
        var frames=await peer.Exchange(681,request);var after=Capture();var next=OwnAuctionDocument(after)??throw new InvalidOperationException("actual own source commit missing");
        Need(next["Revision"]!.GetValue<long>()==old["Revision"]!.GetValue<long>()+1&&JsonNode.DeepEquals(expected,JsonNode.Parse(next["Raw"]!.GetValue<string>())),"whole actual adjacent own source document exact");
        Same(WithoutAuction(current),WithoutAuction(after));
        byte[] full=OriginalSerializer(day);Need(full.Length==0x2139,"exact source full projection");
        var sections=frames.Where(f=>f[0]==0&&Op(f) is >=2072 and <=2076).ToArray();var acks=frames.Where(f=>Key(f,1,681)).ToArray();
        Need(sections.Select(f=>(int)Op(f)).SequenceEqual(opcodes)&&acks.Length==1&&Array.IndexOf(frames,sections[^1])<Array.IndexOf(frames,acks[0]),"exact source sections before one ACK");
        byte[] ExpectedSection(int op)=>op switch{2072=>full,2073=>full[..0xd0],2074=>full[..0x44].Concat(full.AsSpan(0x4d0,0x3c0).ToArray()).ToArray(),2075=>full[..0x44].Concat(full.AsSpan(0xd0,0x400).ToArray()).ToArray(),2076=>full[..0x44].Concat(full.AsSpan(0x890).ToArray()).Concat(full.AsSpan(0xd0,0x400).ToArray()).ToArray(),_=>throw new InvalidOperationException("unsupported section")};
        for(int i=0;i<sections.Length;i++){Need(Body(sections[i]).SequenceEqual(ExpectedSection(opcodes[i])),"exact original section bytes");if(i>0)Need(Array.IndexOf(frames,sections[i-1])<Array.IndexOf(frames,sections[i]),"exact original section ordering");}
        var ack=new byte[45];ack[0]=1;BinaryPrimitives.WriteInt32LittleEndian(ack.AsSpan(1),Event);BinaryPrimitives.WriteInt32LittleEndian(ack.AsSpan(5),action);
        for(int i=0;i<vals.Length;i++)BinaryPrimitives.WriteInt32LittleEndian(ack.AsSpan(13+4*i),vals[i]);
        Need(Body(acks[0]).SequenceEqual(ack)&&!frames.Any(f=>Key(f,0,14)||Key(f,0,99)||Key(f,0,53)||Key(f,0,488)),"exact source successful own ACK, no ordinary bag/wallet/mail or extra reward");
        Need(ReferenceEquals(Current(),actor)&&Day()==day,"same real owner after commit");Same(after,Capture());current=after;battlePanel=full;
    }
    void EnduranceFact(JsonNode side,int amount){spent+=amount;side["Revision"]=side["Revision"]!.GetValue<long>()+1;side["EnduranceDay"]=day;side["Today"]!["2"]=Math.Min(spent,5);side["Today"]!["3"]=Math.Min(spent,20);side["Today"]!["4"]=Math.Min(spent,30);side["Today"]!["7"]=1+(spent>=5?1:0)+(spent>=20?1:0)+(spent>=30?1:0);}
    async Task Move(int map,int cell){Need(Field("Map")==map&&Field("Port")==0,"actual own current sea region");await Step(21,[cell%35,cell/35],[],[2075],(f,s)=>f["Cell"]=cell);}
    async Task Fight(int map,int cell){Need(Field("Map")==map&&Field("Port")==0&&Field("Endurance")>=3&&FestivalRules.AirObject(map,cell)==108&&!Own()["Air2557"]!["Collected"]!.AsArray().Any(v=>v!.GetValue<int>()==map*1000+cell),"distinct original current ordinary source enemy, sufficient endurance");await Move(map,cell);await Step(9,[108,cell%35,cell/35],[1,250,0,0],[2076,2074],(f,s)=>{wins++;f["Endurance"]=f["Endurance"]!.GetValue<int>()-3;f["Silver"]=f["Silver"]!.GetValue<int>()+250;f["Collected"]!.AsArray().Add(map*1000+cell);EnduranceFact(s,3);s["Revision"]=s["Revision"]!.GetValue<long>()+2;s["Total"]!["23"]=wins;s["Total"]!["24"]=wins;});}
    async Task Dock(int map,int cell,int port,bool discovered){Need(Field("Map")==map&&Field("Port")==0&&FestivalRules.AirObject(map,cell)==port&&FestivalRules.AirRegions[map-1].Port==port,"actual source port object in current region");await Move(map,cell);await Step(16,[port,cell%35,cell/35],[port,1],[2072],(f,s)=>{f["Port"]=port;f["Home"]=port;f["Cell"]=FestivalRules.AirRegions[map-1].Spawn;if(discovered){f["Visited"]!.AsArray().Add(port);s["FoundCities"]!.AsArray().Add(port);s["Revision"]=s["Revision"]!.GetValue<long>()+1;s["Total"]!["29"]=1;s["Total"]!["30"]=1;}});}
    Need(Field("Version")==5&&Field("Silver")==1250&&Field("Endurance")==10&&Field("Formations")==1&&Field("Map")==19,"actual first A112 source outcome, one remaining real formation");
    Console.WriteLine("CSHARP_A105_STAGE:remaining-own-combat-first-leg");
    foreach(int cell in new[]{126,377,517})await Fight(19,cell);
    Need(Field("Silver")==2000&&Field("Endurance")==1,"four real ordinary wins");
    await Dock(19,257,301,false);
    Need(Field("Port")==301&&Field("Formations")==1&&Own()["Air2557"]!["Ships"]!.AsArray().Count==1&&Own()["Air2557"]!["Using"]!.AsArray().Select(v=>v!.GetValue<int>()).SequenceEqual(new[]{1}),"actual same owned selected starter at real port");
    Console.WriteLine("CSHARP_A105_STAGE:second-own-formation");
    await Step(4,[0,-1,-1,-1,-1],[],[2075],(f,s)=>{f["Formations"]=0;f["Endurance"]=13;});
    await Step(13,[],[0],[2072],(f,s)=>{f["Port"]=0;f["Cell"]=FestivalRules.AirRegions[18].Spawn;});
    await Fight(19,540);
    var from=FestivalRules.AirRegions[18];var to=FestivalRules.AirRegions[14];Need(from.Row==3&&from.Column==4&&from.Gates.Contains(17)&&to.Row==2&&to.Column==4&&to.Gates.Contains(857),"source reciprocal actual north gate");
    await Move(19,17);
    await Step(14,[4,2,17,23],[],[2074],(f,s)=>{f["Map"]=15;f["Cell"]=17+35*23;f["Endurance"]=f["Endurance"]!.GetValue<int>()-1;EnduranceFact(s,1);});
    Console.WriteLine("CSHARP_A105_STAGE:remaining-own-combat-second-leg");
    foreach(int cell in new[]{163,295,712})await Fight(15,cell);
    Need(wins==8&&spent==25&&Field("Silver")==3000&&Field("Endurance")==0,"eight actual distinct ordinary wins earned legal 3000 virtual silver");
    await Dock(15,793,302,true);
    var ship=FestivalRules.Boats.Single(x=>x.Id==202);var portInfo=FestivalRules.Ports.Single(x=>x.Id==302);
    Need(ship.Price==3000&&portInfo.Ships.Contains(202)&&Field("Port")==302&&Field("Silver")==ship.Price&&Field("NextNumber")==2&&Own()["Air2557"]!["Ships"]!.AsArray().Count==1,"real current dock and fully earned exact source ship quote");
    Console.WriteLine("CSHARP_A105_STAGE:actual-paid-new-ship");
    await Step(2,[202],[],[2073],(f,s)=>{f["Silver"]=0;f["Ships"]!.AsArray().Add(new JsonObject{["Number"]=2,["Model"]=202,["Level"]=1});f["NextNumber"]=3;});
    Need(Field("Version")==28&&Field("Port")==302&&Field("Silver")==0&&Field("NextNumber")==3&&Own()["Ship"]!["Revision"]!.GetValue<long>()==27&&Own()["Air2557"]!["Ships"]!.AsArray().Count==2&&battlePanel!=null,"exact first new owned ship and retained complete source daily facts");
    return current;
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
        var departed=await DepartOwnedFleet(enabled,day,arranged);
        retained=await FightFirstOrdinaryEnemy(enabled,day,departed);
        retained=await ContinueFirstShipBuild(enabled,day,retained);
        await Pulse(enabled,"same-day-repeat",false,day,true,true);Same(retained,Capture());
        await Exit(enabled);Same(retained,Capture());
    }
    using(var fresh=await Authenticate("same-day-fresh-auth")){
        await SelectAndReady(fresh,"same-day-fresh-entry",true,day,true,true,true);Same(retained,Capture());
        Configure(false);await Pulse(fresh,"final-close-pulse",false,day,true,true);Same(retained,Capture());
        await Exit(fresh);Same(retained,Capture());
    }
    Need(Day()==day&&online.Count==0&&initialPanels.Count==1&&arrangedPanels.Count==1&&departurePanels.Count==1&&battlePanel!=null,"same actual source day exact first ordinary battle retained and owner retired");
    Console.WriteLine("CSHARP_A105_FIRST_OWNED_SHIP_PASS real_auth=3 actual_paid_first_new_ship=1 own_ordinary_wins=8 actual_silver1000_to3000_to0=1 actual_two_formation_allowances=2 final_port302=1 source_ship202=1 exact_retained_two_ships=1 own_doc_commits=28 no_other_assets_or_route=true");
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

