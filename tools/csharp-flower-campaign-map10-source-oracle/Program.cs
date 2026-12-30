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

// Original source only. Controlled level only; real tutorial, source dynamic past
// quest, genuine local current owner public gate and ordinary map10 entry/load.
// No battle defeat, settlement, injected progress, event claims or mail.
const BindingFlags Private=BindingFlags.Instance|BindingFlags.NonPublic;
const string Pin="fd72e69992bcdf9cf46257469944832420df8a28";
void Need(bool ok,string stage){if(!ok)throw new InvalidOperationException("Original Flower qualifying entry invariant: "+stage);}
Need(args.Length==1&&Environment.GetEnvironmentVariable("SOURCE_COMMIT")==Pin,"exact source/private directory");
Need(Regex.IsMatch(Environment.GetEnvironmentVariable("RUST_COMMIT")??"","^[0-9a-f]{40}$"),"exact native reference");
string Env(string key)=>Environment.GetEnvironmentVariable(key)??throw new InvalidOperationException("Generated fixture required");
string connection=Env("CN100_MYSQL_CONNECTION"),dbUser=Env("RUST_AUTH_TEST_USER");
var options=new MySqlConnectionStringBuilder(connection);
Need(Regex.IsMatch(dbUser,"^audit_[0-9a-f]{12}$")&&options.Server=="127.0.0.1"&&options.Port==33360&&options.UserID==dbUser&&Regex.IsMatch(options.Database,"^dnf100_flower_campaign_map10_source_[0-9]+$"),"isolated original MySQL");
var owner=Env("CN100_TEST_GAME_OWNER");var password=Env("CN100_TEST_GAME_PASSWORD");var mac=Env("CN100_TEST_GAME_MAC");
Need(Regex.IsMatch(owner,"^fixture_[0-9a-f]{12}$")&&Regex.IsMatch(password,"^[0-9a-f]{48}$")&&Regex.IsMatch(mac,"^[0-9a-f]{12}$"),"generated original owner");
var dir=Path.GetFullPath(args[0]);
Need(Directory.Exists(dir)&&Path.GetFileName(dir).StartsWith("flower-campaign-map10-")&&!Directory.Exists(Path.Combine(dir,"world")),"private new fixture directory");
var config=new AppConfig();CharStore.InitializeMySql(config);
var log=new FileLog(Path.Combine(dir,"log"));var store=new CharStore(config,log,Path.Combine(dir,"world"));
Need(store.Counts()==(0,0)&&store.CreateAccount(owner,password),"fresh original account");
byte grow=CharStore.NormalizeCareer(0,0);
Need(grow==0,"ordinary original creation branch");
var role=store.CreateCharacter(owner,"FlowerSkyOwner",0,0,grow)??throw new InvalidOperationException("Original ordinary creation denied");
Need(role.AccountId==owner&&role.Job==0&&role.Level==1&&role.Slot==0&&CharStore.GetGrowType(role)==grow,"real original ordinary newborn");
role=store.SetLevel(owner,role.Id,18)??throw new InvalidOperationException("Original controlled level only denied");
Need(role.Level==18&&role.Job==0&&CharStore.GetGrowType(role)==0&&!CharStore.IsTutorialFinished(role)
    && !CharStore.GetCompletedQuests(role).Contains(3161u)&&!CharStore.GetCompletedQuests(role).Contains(3167u)
    && !TownResume.RegionAccessAllowed(role,40,7)&&TownResume.Read(role)==null,"controlled Lv18 only; no tutorial/gate seed");
CharRow Row()=>store.FindCharacter(role.Id)??throw new InvalidOperationException("Original current role absent");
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
const ushort FlowerEvent=2370;
Need(!initial.MasterEnabled&&!initial.Events.Single(e=>e.Id==FlowerEvent).Enabled,"original factory master and event closed");
Need(!game.Activities.VisibleEventIds().Contains(FlowerEvent),"source visibility closed");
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
    Console.WriteLine("CSHARP_FLOWER_MAP10_STAGE:"+label);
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

async Task SelectAndReady(Peer peer){
    Console.WriteLine("CSHARP_FLOWER_MAP10_STAGE:closed-entry");
    var select=await peer.Exchange(4,[0,0]);
    Need(select.Any(f=>Key(f,1,4)&&f[16]==1)&&select.Any(f=>Key(f,0,1)),"actual original own selection");
    var actor=Current();
    Need(actor.EntryQuestSyncPending&&!actor.ChannelReconnect&&!actor.ChannelEntryAreaPending,"actual Town entry before ready");
    var ready=await peer.Exchange(1715,new byte[16]);
    actor=Current();
    Need(actor.BackpackInitSent&&!actor.EntryQuestSyncPending,"real Town ready completed");
    Need(!select.Concat(ready).Any(f=>Key(f,0,1198)),"closed Flower progress absent");
}
void NoFlowerFact(){
    Need(store.RecommendedReceipts03(owner).Length==0,"no actual recommended receipt before settlement");
    using var q=new MySqlCommand("SELECT payload FROM cn100_documents WHERE document_key='auction-mailbox'",sql);
    using var records=q.ExecuteReader();
    if(records.Read()){
        var doc=JsonNode.Parse(records.GetString(0))!;
        var festival=doc["Festivals"]?[owner];var flower=festival?["Flower03"];
        Need((flower?["Proper"]?.GetValue<int>()??0)==0&&(flower?["Entry"]?.GetValue<long>()??0)==0
            &&(festival?["FlowerCount"]?.GetValue<int>()??0)==0,"no Flower task or claim fact");
        Need((doc["Mails"] as JsonArray)?.Count==0&&!records.Read(),"no mail and unique own document");
    }
}
bool NoReward(IEnumerable<byte[]> frames)=>!frames.Any(f=>Key(f,0,31)||Key(f,0,34)||Key(f,0,35)||Key(f,0,38)||Key(f,0,39)||Key(f,1,46)||Key(f,1,43));
async Task TutorialReturn(Peer peer){
    Console.WriteLine("CSHARP_FLOWER_MAP10_STAGE:tutorial-entry");
    var prior=Row();var actor=Current();
    Need(!CharStore.IsTutorialFinished(prior)&&actor.Phase=="Town"&&actor.BackpackInitSent,"real pending tutorial");
    var route=TutorialCatalog.For(prior);
    Need(route.Job==0&&route.Grow==0&&!route.EventOnly&&route.Dungeon==7115,"source ordinary tutorial route");
    var oldBag=CharStore.GetInventory(prior).ToArray();var oldDone=CharStore.GetCompletedQuests(prior).ToArray();
    int gold=CharStore.GetGold(prior),cera=CharStore.GetCera(prior);ulong exp=CharStore.GetExp(prior);
    var entered=await peer.Exchange(120,[]);actor=DungeonOwner("DungeonSelect");
    Need(actor.Phase=="DungeonSelect"&&actor.DungeonId==7115&&actor.MapId==Packets.DungeonFirstRoom(7115)&&entered.Any(f=>Key(f,1,16)&&f[16]==1)&&NoReward(entered),"actual tutorial entry");
    Console.WriteLine("CSHARP_FLOWER_MAP10_STAGE:tutorial-load");
    var loaded=await peer.Exchange(37,[]);actor=DungeonOwner("Dungeon");
    Need(actor.Phase=="Dungeon"&&actor.Kills==0&&actor.RoomKills.Count==0&&!actor.SettlementStarted&&!actor.SettlementPublished&&!CharStore.IsTutorialFinished(Row())&&NoReward(loaded),"actual tutorial room without defeat");
    Console.WriteLine("CSHARP_FLOWER_MAP10_STAGE:tutorial-return");
    var returned=await peer.Exchange(42,[]);actor=Current();var saved=Row();
    Need(returned.Any(f=>Key(f,1,42)&&f[16]==1)&&actor.Phase=="Town"&&actor.Town==route.Town[0]&&actor.Area==route.Town[1]
        &&CharStore.IsTutorialFinished(saved)&&saved.Id==prior.Id&&saved.Level==18&&actor.Kills==0&&!actor.SettlementStarted&&!actor.SettlementPublished&&NoReward(returned),"actual incomplete tutorial return");
    Need(CharStore.GetInventory(saved).SequenceEqual(oldBag)&&CharStore.GetCompletedQuests(saved).SequenceEqual(oldDone)&&CharStore.GetGold(saved)==gold&&CharStore.GetCera(saved)==cera&&CharStore.GetExp(saved)==exp
        &&!CharStore.GetCompletedQuests(saved).Contains(3161u)&&!CharStore.GetCompletedQuests(saved).Contains(3167u),"tutorial no fake quest or reward");
    NoFlowerFact();
}
async Task Past(Peer peer){
    Console.WriteLine("CSHARP_FLOWER_MAP10_STAGE:past-preview");
    var prior=Row();var before=Capture();var plan=PastQuests.Plan(prior);
    Need(prior.Level==18&&CharStore.IsTutorialFinished(prior)&&plan.Contains(3161u)&&plan.Contains(3167u)&&!TownResume.RegionAccessAllowed(prior,40,7),"actual dynamic original plan includes gate and pass");
    var preview=await peer.Exchange(1422,new byte[4]);Need(preview.Any(f=>Key(f,1,1422)&&f[16]==1),"actual original preview");Same(before,Capture());
    Console.WriteLine("CSHARP_FLOWER_MAP10_STAGE:past-actual");
    var clear=await peer.Exchange(1449,[]);var after=Capture();var saved=Row();
    Need(saved.Id==prior.Id&&saved.AccountId==prior.AccountId&&saved.Level==18&&plan.All(q=>CharStore.GetCompletedQuests(saved).Contains(q))
        &&CharStore.GetCompletedQuests(saved).Contains(3161u)&&CharStore.GetCompletedQuests(saved).Contains(3167u)&&TownResume.RegionAccessAllowed(saved,40,7)
        &&clear.Any(f=>Key(f,0,561))&&clear.Any(f=>Key(f,0,342))&&clear.Any(f=>Key(f,0,21)),"actual original past-quest unlock and frame");
    Need(after["Revision"]!.GetValue<long>()==before["Revision"]!.GetValue<long>()+1,"one source actual past save");
    foreach(var field in new[]{"Accounts","Globals","Documents"})Need(JsonNode.DeepEquals(before[field],after[field]),"no unrelated world writes");
    NoFlowerFact();
}
async Task SkyGate(Peer peer){
    Console.WriteLine("CSHARP_FLOWER_MAP10_STAGE:public-gate");
    var actor=Current();
    if(actor.Town==38&&actor.Area==1){
        Need(actor.Phase=="Town"&&actor.BackpackInitSent&&CharStore.IsTutorialFinished(Row()),"actual ordinary login room exit");
        byte[] door=new byte[7];BitConverter.GetBytes((ushort)450).CopyTo(door,0);BitConverter.GetBytes((ushort)340).CopyTo(door,2);door[4]=5;
        var departed=await peer.Exchange(35,door);actor=Current();
        Need(departed.Any(f=>Key(f,0,23))&&actor.Phase=="Town"&&actor.Area==0&&actor.Town==38&&actor.X==622&&actor.Y==196,"actual default street exit");
    }
    var origin=(actor.Town,actor.Area);var row=Row();
    const ushort x=300,y=200;
    Need(TownResume.RegionAccessAllowed(row,40,7)&&new TownResume(40,7,x,y,5).Allowed(row),"actual original legal source public gate");
    byte[] pre=new byte[17];BitConverter.GetBytes(40u).CopyTo(pre,0);pre[4]=7;pre[16]=3;
    var check=await peer.Exchange(745,pre);Need(check.Any(f=>Key(f,1,745)&&f[16]==1),"source normal public precheck");
    byte[] move=new byte[20];BitConverter.GetBytes(40u).CopyTo(move,0);move[4]=7;BitConverter.GetBytes(x).CopyTo(move,5);BitConverter.GetBytes(y).CopyTo(move,7);move[9]=5;
    BitConverter.GetBytes(origin.Town).CopyTo(move,10);move[14]=(byte)origin.Area;
    var response=await peer.Exchange(36,move);actor=Current();
    Need(actor.Town==40&&actor.Area==7&&actor.X==x&&actor.Y==y&&actor.Phase=="Town"&&response.Any(f=>Key(f,0,23)),"actual normal public gate movement");
    NoFlowerFact();
}
GameSession DungeonOwner(string phase){
    Need(online.Count==1&&online.TryGetValue(role.Id,out var actor)&&actor.Account==owner&&actor.Selected?.Id==role.Id&&actor.Authed&&actor.IsLoopback&&actor.Phase==phase,"actual same current dungeon actor");
    return online[role.Id];
}
void BoundCampaign(GameSession actor){
    var run=typeof(GameServer).GetMethod("EventCampaign",Private)!.Invoke(game,[actor])??throw new InvalidDataException("Original actual campaign binding absent");
    var type=run.GetType();const BindingFlags Members=BindingFlags.Instance|BindingFlags.Public|BindingFlags.NonPublic;
    object Prop(string name)=>type.GetProperty(name,Members)!.GetValue(run)!;
    bool Flag(string name)=>(bool)type.GetField(name,Members)!.GetValue(run)!;
    Need((int)Prop("Character")==role.Id&&(int)Prop("Level")==18&&(uint)Prop("Dungeon")==10&&(uint)Prop("Quest")==0&&(long)Prop("Entry")==actor.DungeonEnteredAt.UtcTicks&&!Flag("Fought")&&!Flag("Saved"),"actual source campaign entry bound without fought/saved facts");
}
async Task EntryNegative(Peer peer){
    Console.WriteLine("CSHARP_FLOWER_MAP10_STAGE:map10-entry");
    Need(Current().Town==40&&Current().Area==7&&game.Activities.Enabled(FlowerEvent),"actual current eligible gate and operator event");
    var prior=Row();NoFlowerFact();
    byte[] entry=new byte[5];BitConverter.GetBytes(10u).CopyTo(entry,0);
    var frames=await peer.Exchange(16,entry);var actor=DungeonOwner("DungeonSelect");
    Need(frames.Any(f=>Key(f,1,16)&&f[16]==1)&&actor.DungeonId==10&&actor.MapId==Packets.DungeonFirstRoom(10)&&actor.MapId==58597&&actor.SpecialRunKind==0&&actor.SirocoChainQuest==0&&!actor.SettlementStarted&&!actor.SettlementPublished&&NoReward(frames),"actual normal map10 entry");
    BoundCampaign(actor);NoFlowerFact();
    Console.WriteLine("CSHARP_FLOWER_MAP10_STAGE:map10-load");
    var load=await peer.Exchange(37,[]);actor=DungeonOwner("Dungeon");
    Need(actor.MapId==58597&&actor.RoomKills.Count==0&&actor.Kills==0&&!actor.Op31Sent&&!actor.SettlementStarted&&!actor.SettlementPublished&&load.Any(f=>Key(f,0,30))&&NoReward(load),"actual original loaded normal room");
    var actors=((ushort,uint,byte,byte,byte,byte)[])typeof(GameServer).GetMethod("RoomMonstersFor",Private)!.Invoke(game,[actor])!;
    Need(actors.Any(m=>m.Item2!=0&&m.Item4!=5&&m.Item5!=1&&!Packets.IsExtendedFriend(actor.MapId,m.Item1)),"actual loaded hostile actor present");
    BoundCampaign(actor);NoFlowerFact();
    Console.WriteLine("CSHARP_FLOWER_MAP10_STAGE:map10-incomplete-return");
    var returned=await peer.Exchange(42,[]);actor=Current();var saved=Row();
    Need(returned.Any(f=>Key(f,1,42)&&f[16]==1)&&actor.Phase=="Town"&&!actor.SettlementStarted&&!actor.SettlementPublished&&actor.Kills==0&&!actor.Op31Sent&&NoReward(returned),"actual incomplete ordinary return");
    Need(saved.Id==prior.Id&&saved.AccountId==prior.AccountId&&saved.Level==18&&CharStore.GetExp(saved)==CharStore.GetExp(prior)&&CharStore.GetGold(saved)==CharStore.GetGold(prior)&&CharStore.GetInventory(saved).SequenceEqual(CharStore.GetInventory(prior))&&CharStore.GetCompletedQuests(saved).SequenceEqual(CharStore.GetCompletedQuests(prior)),"ordinary entry/return no combat reward or fabricated fact");
    NoFlowerFact();
}
byte[] ZeroPanel(){
    Need(FestivalRules.Bouquets.Length==4&&FestivalRules.Bouquets.Select(a=>a.Threshold).SequenceEqual(new[]{8,16,24,32})&&FestivalRules.Flowers.Length==32,"fixed source panel threshold shape");
    byte[] data=new byte[37];
    BinaryPrimitives.WriteInt32LittleEndian(data,FlowerEvent);
    return data;
}
async Task Pulse(Peer peer,string stage,bool visible,bool changed){
    Console.WriteLine("CSHARP_FLOWER_MAP10_STAGE:"+stage);
    var actor=Current();
    Need(actor.BackpackInitSent&&!actor.EntryQuestSyncPending,"already ready current actor");
    var before=Capture();
    var frames=await peer.Exchange(1715,new byte[16]);
    Need(frames.Any(f=>Key(f,1,1715)&&f[16]==1),"actual original ordinary pulse");
    Need(ReferenceEquals(Current(),actor)&&actor.BackpackInitSent&&!actor.EntryQuestSyncPending,"same ready current actor");
    var panels=frames.Where(f=>Key(f,0,1198)).ToArray();
    if(visible)Need(panels.Length==1&&panels[0].AsSpan(16).SequenceEqual(ZeroPanel()),"exact original flower count, four bouquet flags, daily task and claim readiness");
    else Need(panels.Length==0,"no absent or duplicate Flower page");
    Need(frames.Any(f=>Key(f,0,108))==changed,"actual activity visibility pulse");
    Need(!frames.Any(f=>Key(f,1,681)||Key(f,1,1288)),"no claims sent");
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
void Configure(bool enabled){
    Console.WriteLine("CSHARP_FLOWER_MAP10_STAGE:"+(enabled?"operator-enable":"operator-close"));
    var before=Capture();
    var prior=game.Activities.Read();
    var original=prior.Events.Single(e=>e.Id==FlowerEvent);
    // Isolated source operator configuration only. Keep actual dates, use
    // normal source wall clock and visibility, not a test timestamp.
    var updated=game.Activities.Update(prior.Revision,enabled,prior.Events.Select(e=>e with{Enabled=enabled&&e.Id==FlowerEvent}).ToArray());
    var actual=updated.Events.Single(e=>e.Id==FlowerEvent);
    Need(updated.Revision==prior.Revision+1&&updated.MasterEnabled==enabled&&actual.Enabled==enabled&&
        actual.StartUtc==original.StartUtc&&actual.EndUtc==original.EndUtc&&updated.Events.Where(e=>e.Enabled).All(e=>e.Id==FlowerEvent),"original operator settings only");
    var now=DateTimeOffset.UtcNow;
    int day=(int)typeof(GameServer).GetMethod("FestivalDay",BindingFlags.Static|BindingFlags.NonPublic)!.Invoke(null,[now])!;
    Need(day==DateOnly.FromDateTime(now.ToOffset(TimeSpan.FromHours(8)).DateTime.AddHours(-6)).DayNumber&&day>0,"actual original wall-clock FestivalDay");
    Need(game.Activities.Enabled(FlowerEvent)==enabled,"original operator visibility only");
    Need(game.Activities.VisibleEventIds().Contains(FlowerEvent)==enabled,"original event visibility");
    Same(before,Capture());
}
try{
    using(var peer=await Authenticate("closed-auth")){
        await SelectAndReady(peer);
        NoFlowerFact();
        await TutorialReturn(peer);
        await Past(peer);
        Configure(true);
        await Pulse(peer,"enabled-pulse",true,true);
        NoFlowerFact();
        await SkyGate(peer);
        await EntryNegative(peer);
        Configure(false);
        NoFlowerFact();
        await Exit(peer);
        NoFlowerFact();
    }
    Need(online.Count==0,"all generated owner sockets retired");
    Console.WriteLine("CSHARP_FLOWER_MAP10_ENTRY_PASS controlled-level=18 true-tutorial=1 dynamic-past-3161-3167=1 public-gate=1 actual-map10=1 bound-campaign=1 loaded-room=1 incomplete-return=1 no-defeat-settlement=1 no-flower-fact=1 no-claim-mail=1");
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

