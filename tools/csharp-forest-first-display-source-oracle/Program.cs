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
// changed only in this disposable fixture. Activate only after readiness; no movement into the event town, quest or reward.
const BindingFlags Private=BindingFlags.Instance|BindingFlags.NonPublic;
const string Pin="fd72e69992bcdf9cf46257469944832420df8a28";
void Need(bool ok,string stage){if(!ok)throw new InvalidOperationException("Original forest first display invariant: "+stage);}
Need(args.Length==1&&Environment.GetEnvironmentVariable("SOURCE_COMMIT")==Pin,"exact source/private directory");
Need(Regex.IsMatch(Environment.GetEnvironmentVariable("RUST_COMMIT")??"","^[0-9a-f]{40}$"),"exact native reference");
string Env(string key)=>Environment.GetEnvironmentVariable(key)??throw new InvalidOperationException("Generated fixture required");
string connection=Env("CN100_MYSQL_CONNECTION"),dbUser=Env("RUST_AUTH_TEST_USER");
var options=new MySqlConnectionStringBuilder(connection);
Need(Regex.IsMatch(dbUser,"^audit_[0-9a-f]{12}$")&&options.Server=="127.0.0.1"&&options.Port==33360&&options.UserID==dbUser&&Regex.IsMatch(options.Database,"^dnf100_forest_first_display_source_[0-9]+$"),"isolated original MySQL");
var owner=Env("CN100_TEST_GAME_OWNER");var password=Env("CN100_TEST_GAME_PASSWORD");var mac=Env("CN100_TEST_GAME_MAC");
Need(Regex.IsMatch(owner,"^fixture_[0-9a-f]{12}$")&&Regex.IsMatch(password,"^[0-9a-f]{48}$")&&Regex.IsMatch(mac,"^[0-9a-f]{12}$"),"generated original owner");
var dir=Path.GetFullPath(args[0]);
Need(OperatingSystem.IsLinux()&&Path.IsPathFullyQualified(args[0])&&args[0]==dir&&Path.GetDirectoryName(dir)==Path.GetFullPath(Env("RUNNER_TEMP"))&&Regex.IsMatch(Path.GetFileName(dir),"^forest-first-display-[A-Za-z0-9]{6}$")&&Directory.Exists(dir)&&(File.GetAttributes(dir)&FileAttributes.ReparsePoint)==0&&File.GetUnixFileMode(dir)==(UnixFileMode.UserRead|UnixFileMode.UserWrite|UnixFileMode.UserExecute)&&!Directory.Exists(Path.Combine(dir,"world")),"private generated source directory");
var config=new AppConfig();CharStore.InitializeMySql(config);
var log=new FileLog(Path.Combine(dir,"log"));var store=new CharStore(config,log,Path.Combine(dir,"world"));
Need(store.Counts()==(0,0)&&store.CreateAccount(owner,password),"fresh original account");
byte grow=CharStore.NormalizeCareer(2,1);
Need(grow==1&&SkillBranches.HasBranch(2,grow),"ordinary original creation branch");
var role=store.CreateCharacter(owner,"世界树入口见证",2,0,grow)??throw new InvalidOperationException("Original ordinary creation denied");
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
const ushort Portal=WorldTreeStory.PortalEvent;
const ushort ForestEvent=4188;
Need(Portal==10003&&WorldTreeStory.Town==156&&WorldTreeStory.Area==0&&ElfForest.Daily==1&&ElfForest.Capacity==3,"fixed original forest and portal metadata");
Need(!initial.MasterEnabled&&initial.Events.Count(e=>e.Id==Portal||e.Id==ForestEvent)==2&&!initial.Events.Any(e=>e.Enabled&&(e.Id==Portal||e.Id==ForestEvent))&&!game.Activities.VisibleEventIds().Contains(Portal)&&!game.Activities.VisibleEventIds().Contains(ForestEvent),"original factory forest/portal closed");
byte[] ExpectedVisibility(bool portal,bool forest){
    ushort[] ids=new ushort[]{414,462,482,2449}.Concat(forest?new[]{ForestEvent}:Array.Empty<ushort>()).Concat(portal?new[]{Portal}:Array.Empty<ushort>()).ToArray();
    var bytes=new byte[2+15*ids.Length+1];BinaryPrimitives.WriteUInt16LittleEndian(bytes,(ushort)ids.Length);
    for(int n=0;n<ids.Length;n++){BinaryPrimitives.WriteUInt16LittleEndian(bytes.AsSpan(2+15*n,2),ids[n]);bytes[4+15*n]=1;}
    Need(game.Activities.VisibleEventIds().SequenceEqual(ids)&&game.Activities.VisibilityPacket().SequenceEqual(bytes),"fixed source independent pair visibility shape");
    return bytes;
}
byte[] ForestPanel(){var body=new byte[24];BinaryPrimitives.WriteInt32LittleEndian(body.AsSpan(20),ElfForest.Daily);return body;}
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
    Console.WriteLine("CSHARP_FOREST_FIRST_DISPLAY_STAGE:"+label);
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

async Task SelectAndReady(Peer peer,bool enabled){
    Console.WriteLine("CSHARP_FOREST_FIRST_DISPLAY_STAGE:"+(enabled?"fresh-pair-entry":"closed-entry"));
    var select=await peer.Exchange(4,[0,0]);
    Need(select.Any(f=>Key(f,1,4)&&f[16]==1)&&select.Any(f=>Key(f,0,1)),"actual original own selection");
    var actor=Current();Need(actor.EntryQuestSyncPending&&!actor.ChannelReconnect&&!actor.ChannelEntryAreaPending,"actual ordinary Town entry before ready");
    var before=Capture();var ready=await peer.Exchange(1715,new byte[16]);
    actor=Current();Need(actor.BackpackInitSent&&!actor.EntryQuestSyncPending&&actor.Town!=WorldTreeStory.Town&&actor.ForestRun==null,"actual normal own Town ready no forest run");
    var expected=ExpectedVisibility(enabled,enabled);
    Need(select.Where(f=>Key(f,0,108)).Any()&&select.Concat(ready).Where(f=>Key(f,0,108)).All(f=>Wire.ZlibDecompress(f.AsSpan(16).ToArray()).SequenceEqual(expected)),"actual original activity visibility");
    Need(actor.LastActivityDisplay.SequenceEqual(expected),"actual selected own visibility cache");
    var panels=select.Concat(ready).Where(f=>Key(f,0,2162)).ToArray();
    Need(panels.Length==(enabled?1:0)&&panels.All(f=>f[15]==0&&f.AsSpan(16).SequenceEqual(ForestPanel())),"exact actual current own forest default panel");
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
void Configure(bool portal,bool forest){
    Console.WriteLine("CSHARP_FOREST_FIRST_DISPLAY_STAGE:"+(portal?(forest?"operator-pair":"operator-portal-only"):(forest?"operator-forest-only":"operator-close")));
    var before=Capture();var prior=game.Activities.Read();
    var updated=game.Activities.Update(prior.Revision,portal||forest,prior.Events.Select(e=>e with{Enabled=(portal&&e.Id==Portal)||(forest&&e.Id==ForestEvent)}).ToArray());
    Need(updated.Revision==prior.Revision+1&&updated.MasterEnabled==(portal||forest),"isolated original operator switches only");
    foreach(ushort id in new[]{Portal,ForestEvent}){
        var a=prior.Events.Single(e=>e.Id==id);var b=updated.Events.Single(e=>e.Id==id);
        Need(a.StartUtc==b.StartUtc&&a.EndUtc==b.EndUtc&&b.Enabled==(id==Portal?portal:forest),"original unchanged event dates and exact pair switch");
    }
    Need(updated.Events.Where(e=>e.Enabled).All(e=>e.Id==Portal||e.Id==ForestEvent),"no other active event");
    _=ExpectedVisibility(portal,forest);Same(before,Capture());
}
int ServiceDay()=>DateOnly.FromDateTime(DateTimeOffset.UtcNow.ToOffset(TimeSpan.FromHours(8)).DateTime.AddHours(-6)).DayNumber;
JsonNode? OwnAuctionDocument(JsonNode snapshot)=>snapshot["Documents"]!.AsArray().SingleOrDefault(x=>x!["Key"]!.GetValue<string>()=="auction-mailbox");
JsonNode DefaultAuction(){
    var sourceMarket=typeof(GameServer).GetField("_auctionState",Private)!.GetValue(game)??throw new InvalidDataException("Actual original market not loaded");
    var result=JsonSerializer.SerializeToNode(sourceMarket,sourceMarket.GetType())!;
    var festivals=result["Festivals"]!.AsObject();Need(festivals.Count==0&&!festivals.ContainsKey(owner),"no source owner festival history");
    var read=typeof(GameServer).GetMethod("ReadFestival",BindingFlags.Static|BindingFlags.NonPublic)!;
    var sourceDefault=read.Invoke(null,new[]{sourceMarket,(object)owner})!;
    var book=JsonSerializer.SerializeToNode(sourceDefault,sourceDefault.GetType())!;
    var f=book["Forest"]!;
    Need(f["Day"]!.GetValue<int>()==-1&&f["Revision"]!.GetValue<long>()==0&&f["Chances"]!.GetValue<int>()==0&&f["Cleared"]!.GetValue<uint>()==0&&f["FirstSent"]!.GetValue<uint>()==0&&f["LastRun"]!.GetValue<string>()==Guid.Empty.ToString(),"actual original default forest no history");
    festivals[owner]=book;return result;
}
void FirstOnly(JsonNode before,JsonNode after,JsonNode expected,int day){
    var b=OwnAuctionDocument(before);var a=OwnAuctionDocument(after)??throw new InvalidOperationException("Actual original first forest document missing");
    Need(a["Revision"]!.GetValue<long>()==(b?["Revision"]?.GetValue<long>()??0)+1,"one genuine first source display document save");
    var forest=expected["Festivals"]![owner]!["Forest"]!;forest["Day"]=day;forest["Chances"]=ElfForest.Daily;
    Need(JsonNode.DeepEquals(expected,JsonNode.Parse(a["Raw"]!.GetValue<string>())),"only original first display day/chances exact full owner document");
    JsonNode WithoutAuction(JsonNode original){var clone=original.DeepClone();var docs=clone["Documents"]!.AsArray();var other=OwnAuctionDocument(clone);if(other!=null)docs.Remove(other);return clone;}
    Same(WithoutAuction(before),WithoutAuction(after));
}
async Task Pulse(Peer peer,string stage,bool portal,bool forest,bool emitsVisibility,bool emitsForest,int day,JsonNode? firstExpected=null){
    Console.WriteLine("CSHARP_FOREST_FIRST_DISPLAY_STAGE:"+stage);
    var actor=Current();Need(actor.BackpackInitSent&&!actor.EntryQuestSyncPending&&actor.ForestRun==null&&ServiceDay()==day,"actual current ready ordinary owner");
    var before=Capture();var location=(actor.Town,actor.Area,actor.X,actor.Y);
    var frames=await peer.Exchange(1715,new byte[16]);
    Need(frames.Any(f=>Key(f,1,1715)&&f.AsSpan(16).SequenceEqual(new byte[]{1,0,0,0,0})),"actual original heartbeat ACK");
    Need(ReferenceEquals(Current(),actor)&&ServiceDay()==day&&(actor.Town,actor.Area,actor.X,actor.Y)==location&&actor.Town!=WorldTreeStory.Town&&actor.ForestRun==null,"actual same ordinary owner/location no forest run");
    var expected=ExpectedVisibility(portal,forest);
    var panels=frames.Where(f=>Key(f,0,108)).ToArray();
    Need(panels.Length==(emitsVisibility?1:0)&&panels.All(f=>Wire.ZlibDecompress(f.AsSpan(16).ToArray()).SequenceEqual(expected))&&actor.LastActivityDisplay.SequenceEqual(expected),"actual original visibility or duplicate suppressed");
    var progress=frames.Where(f=>Key(f,0,2162)).ToArray();
    Need(progress.Length==(emitsForest?1:0)&&progress.All(f=>f[15]==0&&f.AsSpan(16).SequenceEqual(ForestPanel())),"exact actual initial forest display no run");
    Need(!frames.Any(f=>Key(f,0,23)||Key(f,0,24)||Key(f,0,14)||Key(f,0,99)||Key(f,1,16)||Key(f,1,31)||Key(f,1,34)||Key(f,1,681)),"no travel, quest, paid entry or reward request");
    var after=Capture();
    if(firstExpected!=null)FirstOnly(before,after,firstExpected,day);else Same(before,after);
}
try{
    int day=ServiceDay();Need(day>0,"actual real current source day");
    JsonNode retained;
    using(var peer=await Authenticate("closed-auth")){
        await SelectAndReady(peer,false);
        var baseline=Capture();var expected=DefaultAuction();
        if(OwnAuctionDocument(baseline) is {} existing)Need(JsonNode.Parse(existing["Raw"]!.GetValue<string>())!["Festivals"]!.AsObject().Count==0,"no source owner forest history");
        await Pulse(peer,"closed-pulse",false,false,false,false,day);
        Configure(true,false);await Pulse(peer,"portal-only-pulse",true,false,true,false,day);Same(baseline,Capture());
        Configure(false,true);await Pulse(peer,"forest-only-pulse",false,true,true,false,day);Same(baseline,Capture());
        Configure(true,true);await Pulse(peer,"pair-first-display",true,true,true,true,day,expected);
        retained=Capture();
        await Pulse(peer,"pair-repeat",true,true,false,false,day);Same(retained,Capture());
        Configure(false,true);await Pulse(peer,"pair-broken",false,true,true,false,day);Same(retained,Capture());
        Configure(true,true);await Pulse(peer,"pair-reopened",true,true,true,true,day);Same(retained,Capture());
        await Exit(peer);Same(retained,Capture());
    }
    using(var fresh=await Authenticate("fresh-pair-auth")){
        await SelectAndReady(fresh,true);Same(retained,Capture());
        Configure(false,false);await Pulse(fresh,"closed-final",false,false,true,false,day);Same(retained,Capture());
        await Exit(fresh);Same(retained,Capture());
    }
    Need(ServiceDay()==day&&online.Count==0,"actual real same day both own sessions retired");
    Console.WriteLine("CSHARP_FOREST_FIRST_DISPLAY_PASS real_auth=2 closed_zero=1 portal_only_zero=1 forest_only_zero=1 pair_first=1 source_chance1=1 clear_flags_zero=20 pair_repeat_zero=1 broken_pair_zero=1 reopened_read_only=1 fresh_read_only=1 exact_own_doc_commit=1 no_entry_no_reward=true");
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

