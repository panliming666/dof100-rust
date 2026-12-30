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
// changed only in this disposable fixture. Normal closed login, genuine enabled fresh C4 login fact, then exact closed requests. No task seed, eligible reward, battle or grant.
const BindingFlags Private=BindingFlags.Instance|BindingFlags.NonPublic;
const string Pin="fd72e69992bcdf9cf46257469944832420df8a28";
void Need(bool ok,string stage){if(!ok)throw new InvalidOperationException("Original WorldTree retained close invariant: "+stage);}
Need(args.Length==1&&Environment.GetEnvironmentVariable("SOURCE_COMMIT")==Pin,"exact source/private directory");
Need(Regex.IsMatch(Environment.GetEnvironmentVariable("RUST_COMMIT")??"","^[0-9a-f]{40}$"),"exact native reference");
string Env(string key)=>Environment.GetEnvironmentVariable(key)??throw new InvalidOperationException("Generated fixture required");
string connection=Env("CN100_MYSQL_CONNECTION"),dbUser=Env("RUST_AUTH_TEST_USER");
var options=new MySqlConnectionStringBuilder(connection);
Need(Regex.IsMatch(dbUser,"^audit_[0-9a-f]{12}$")&&options.Server=="127.0.0.1"&&options.Port==33360&&options.UserID==dbUser&&Regex.IsMatch(options.Database,"^dnf100_world_tree_close_source_[0-9]+$"),"isolated original MySQL");
var owner=Env("CN100_TEST_GAME_OWNER");var password=Env("CN100_TEST_GAME_PASSWORD");var mac=Env("CN100_TEST_GAME_MAC");
Need(Regex.IsMatch(owner,"^fixture_[0-9a-f]{12}$")&&Regex.IsMatch(password,"^[0-9a-f]{48}$")&&Regex.IsMatch(mac,"^[0-9a-f]{12}$"),"generated original owner");
if(!OperatingSystem.IsLinux())throw new InvalidOperationException("Private fixture Linux only");
string suppliedTemp=Env("RUNNER_TEMP"),temp=Path.GetFullPath(suppliedTemp);
var dir=Path.GetFullPath(args[0]);var privateDir=new DirectoryInfo(dir);
Need(Path.IsPathFullyQualified(args[0])&&args[0]==dir&&Path.IsPathFullyQualified(suppliedTemp)&&suppliedTemp==temp&&
    Directory.Exists(temp)&&new DirectoryInfo(temp).LinkTarget==null&&privateDir.Exists&&privateDir.LinkTarget==null&&
    privateDir.Parent?.FullName==temp&&Regex.IsMatch(privateDir.Name,"^world-tree-close-[a-zA-Z0-9]{6}$")&&
    !Directory.Exists(Path.Combine(dir,"world")),"private new fixture directory");
Need((File.GetUnixFileMode(dir)&(UnixFileMode.GroupRead|UnixFileMode.GroupWrite|UnixFileMode.GroupExecute|UnixFileMode.OtherRead|UnixFileMode.OtherWrite|UnixFileMode.OtherExecute))==0,"private fixture directory");
var config=new AppConfig();CharStore.InitializeMySql(config);
var log=new FileLog(Path.Combine(dir,"log"));var store=new CharStore(config,log,Path.Combine(dir,"world"));
Need(store.Counts()==(0,0)&&store.CreateAccount(owner,password),"fresh original account");
byte grow=CharStore.NormalizeCareer(2,1);
Need(grow==1&&SkillBranches.HasBranch(2,grow),"ordinary original creation branch");
var role=store.CreateCharacter(owner,"世界树关闭证",2,0,grow)??throw new InvalidOperationException("Original ordinary creation denied");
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
const ushort Event=4182;
Need(!initial.MasterEnabled&&!initial.Events.Single(e=>e.Id==Event).Enabled&&!game.Activities.VisibleEventIds().Contains(Event),"original factory WorldTree closed");
Need(FestivalRules.TreeMissions.Length==18&&FestivalRules.TreeMissions.Select(r=>r.Group=="challenge"?8+r.Id:r.Id).OrderBy(n=>n).SequenceEqual(Enumerable.Range(0,18)),"fixed original 238-byte row layout");
Need(FestivalRules.TreeMissions.Single(r=>r.Group=="weekly"&&r.Kind=="login").Id==4&&FestivalRules.TreeMissions.Single(r=>r.Group=="challenge"&&r.Kind=="login").Id==0,"original login progress rows");
byte[] Expected(){
    var bytes=new byte[238];
    BinaryPrimitives.WriteInt32LittleEndian(bytes.AsSpan(13*4,4),1);
    BinaryPrimitives.WriteInt32LittleEndian(bytes.AsSpan(13*8,4),1);
    return bytes;
}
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
    Console.WriteLine("CSHARP_WORLD_TREE_CLOSE_STAGE:"+label);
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

var actualPanels=new List<string>();
async Task SelectAndReady(Peer peer,string stage,bool enabled){
    Console.WriteLine("CSHARP_WORLD_TREE_CLOSE_STAGE:"+stage);
    var select=await peer.Exchange(4,[0,0]);
    Need(select.Any(f=>Key(f,1,4)&&f[16]==1)&&select.Any(f=>Key(f,0,1)),"actual original own selection");
    var actor=Current();
    Need(actor.EntryQuestSyncPending&&!actor.ChannelReconnect&&!actor.ChannelEntryAreaPending,"actual Town entry before ready");
    var beforeReady=Capture();var ready=await peer.Exchange(1715,new byte[16]);
    Need(ReferenceEquals(Current(),actor)&&actor.BackpackInitSent&&!actor.EntryQuestSyncPending,"real same owner Town ready completed");
    var panels=select.Where(f=>Key(f,0,2163)).ToArray();
    Need(!ready.Any(f=>Key(f,0,2163)),"readiness does not duplicate source C4 status");
    if(enabled){
        Need(panels.Length==1&&Body(panels[0]).SequenceEqual(Expected()),"original Tree first login exact N2163 already in C4");
        actualPanels.Add(Convert.ToHexString(System.Security.Cryptography.SHA256.HashData(Body(panels[0]))).ToLowerInvariant());
    }else Need(panels.Length==0,"closed Tree panel not sent");
    Same(beforeReady,Capture());
}
async Task Pulse(Peer peer,string stage,bool expected,int day,int week){
    Console.WriteLine("CSHARP_WORLD_TREE_CLOSE_STAGE:"+stage);
    var actor=Current();Need(actor.BackpackInitSent&&!actor.EntryQuestSyncPending&&Day()==day&&Week()==week,"same real source owner and service day/week");
    var before=Capture();var frames=await peer.Exchange(1715,new byte[16]);
    Need(frames.Any(f=>Key(f,1,1715)&&f.AsSpan(16).SequenceEqual(new byte[]{1,0,0,0,0})),"actual source heartbeat ACK");
    var panels=frames.Where(f=>Key(f,0,2163)).ToArray();
    Need(panels.Length==(expected?1:0)&&panels.All(f=>Body(f).SequenceEqual(Expected())),"exact source existing Tree login progress or absence");
    if(expected)actualPanels.Add(Convert.ToHexString(System.Security.Cryptography.SHA256.HashData(Body(panels[0]))).ToLowerInvariant());
    Need(ReferenceEquals(Current(),actor)&&Day()==day&&Week()==week,"same actual owner/day/week after heartbeat");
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
    Console.WriteLine("CSHARP_WORLD_TREE_CLOSE_STAGE:"+(master?"operator-enable":"operator-close"));
    var before=Capture();var prior=game.Activities.Read();var original=prior.Events.Single(e=>e.Id==Event);
    var updated=game.Activities.Update(prior.Revision,master,prior.Events.Select(e=>e with{Enabled=master&&e.Id==Event}).ToArray());
    var actual=updated.Events.Single(e=>e.Id==Event);
    Need(updated.Revision==prior.Revision+1&&updated.MasterEnabled==master&&actual.Enabled==master&&actual.StartUtc==null&&actual.EndUtc==null&&original.StartUtc==null&&original.EndUtc==null&&updated.Events.Any(e=>e.Id==2403&&!e.Enabled)&&updated.Events.Where(e=>e.Enabled).All(e=>e.Id==Event),"isolated existing operator settings only");
    Need(game.Activities.VisibleEventIds().Contains(Event)==master&&!game.Activities.VisibleEventIds().Contains((ushort)4181)&&!game.Activities.VisibleEventIds().Contains(WorldTreeStory.PortalEvent),"actual isolated Tree visibility, no ring or event portal");
    Same(before,Capture());
}
int Day()=>DateOnly.FromDateTime(DateTimeOffset.UtcNow.ToOffset(TimeSpan.FromHours(8)).DateTime.AddHours(-6)).DayNumber;
int Week()=>FestivalRules.ThursdayWeek(DateTimeOffset.UtcNow);
JsonNode? OwnAuctionDocument(JsonNode snapshot)=>snapshot["Documents"]!.AsArray().SingleOrDefault(x=>x!["Key"]!.GetValue<string>()=="auction-mailbox");
void CompareOnlyTreeDoc(JsonNode before,JsonNode after,JsonNode expected,int expectedDay,int expectedWeek){
    var beforeDoc=OwnAuctionDocument(before);var afterDoc=OwnAuctionDocument(after);
    Need(afterDoc!=null&&afterDoc["Revision"]!.GetValue<long>()==(beforeDoc?["Revision"]?.GetValue<long>()??0)+1,"one original auction document revision");
    var actual=JsonNode.Parse(afterDoc!["Raw"]!.GetValue<string>())!;
    Need(JsonNode.DeepEquals(expected,actual),"complete original auction document only adds own first Tree login fact");
    var tree=actual["Festivals"]![owner]!["Tree"]!;
    Need(tree["Day"]!.GetValue<int>()==expectedDay&&tree["Week"]!.GetValue<int>()==expectedWeek&&
        tree["LastLogin"]!.GetValue<int>()==expectedDay&&tree["LoginAll"]!.GetValue<int>()==1&&tree["LoginWeek"]!.GetValue<int>()==1,"actual owner first daily and Tree login fact");
    JsonNode WithoutAuction(JsonNode original){var clone=original.DeepClone();var docs=clone["Documents"]!.AsArray();var doc=OwnAuctionDocument(clone);if(doc!=null)docs.Remove(doc);return clone;}
    Same(WithoutAuction(before),WithoutAuction(after));
}
JsonNode ExpectedAuction(int day,int week){
    // Read-only actual original in-memory market after a real closed entry.
    // Reflection creates an expected test snapshot only, never writes source state.
    var sourceMarket=typeof(GameServer).GetField("_auctionState",Private)!.GetValue(game)??throw new InvalidDataException("Original market not loaded");
    var result=JsonSerializer.SerializeToNode(sourceMarket,sourceMarket.GetType())!;
    var festivals=result["Festivals"]!.AsObject();
    Need(!festivals.ContainsKey(owner)&&festivals.Count==0,"no seeded or previous own Tree history");
    var read=typeof(GameServer).GetMethod("ReadFestival",BindingFlags.Static|BindingFlags.NonPublic)!;
    var sourceDefault=read.Invoke(null,new[]{sourceMarket,(object)owner})!;
    var ownerDefault=JsonSerializer.SerializeToNode(sourceDefault,sourceDefault.GetType())!;
    var tree=ownerDefault["Tree"]!;
    Need(tree["Day"]!.GetValue<int>()==-1&&tree["Week"]!.GetValue<int>()==-1&&tree["LastLogin"]!.GetValue<int>()==-1&&
        tree["LoginAll"]!.GetValue<int>()==0&&tree["LoginWeek"]!.GetValue<int>()==0&&tree["Points"]!.GetValue<int>()==0,"original default no daily facts or points");
    tree["Day"]=day;tree["Week"]=week;tree["LastLogin"]=day;tree["LoginAll"]=1;tree["LoginWeek"]=1;
    festivals[owner]=ownerDefault;
    return result;
}
async Task ReturnRoster(Peer peer){
    var frames=await peer.Exchange(7,[]);
    Need(frames.Any(f=>Key(f,1,7))&&online.Count==0,"genuine original C7 roster return");
}
// Actual close refusal is distinct from N2163 visibility. This ordinary
// first login fact is below the real weekly/challenge thresholds; it must
// never be changed into eligible reward history by this test.
var refusals=new List<object>();
async Task ClosedClaim(Peer peer,string label,int group,int index,int day,int week,JsonNode retained){
    Console.WriteLine("CSHARP_WORLD_TREE_CLOSE_STAGE:"+label);
    var actor=Current();Need(actor.BackpackInitSent&&!actor.EntryQuestSyncPending&&Day()==day&&Week()==week&&
        !game.Activities.VisibleEventIds().Contains(Event),"actual own ready closed Tree");
    byte[] request=new byte[12];BinaryPrimitives.WriteUInt32LittleEndian(request,Event);
    BinaryPrimitives.WriteInt32LittleEndian(request.AsSpan(4),group);BinaryPrimitives.WriteInt32LittleEndian(request.AsSpan(8),index);
    var frames=await peer.Exchange(681,request);Need(!frames.Any(f=>Key(f,0,2163)||Key(f,0,99)||Key(f,0,53)||Key(f,0,14)),"closed request no panel, mail, wallet or bag feedback");
    var exact=frames.Where(f=>Key(f,0,488)||Key(f,1,681)).ToArray();
    Need(exact.Length==3&&Key(exact[0],0,488)&&Key(exact[1],0,488)&&Key(exact[2],1,681),"original closed feedback pair then rejection");
    var text=Encoding.GetEncoding(54936).GetBytes("精灵传说·世界树 · 本次未发奖，请核对任务进度和已领标记，已达标的未领任务可重试");
    for(int i=0;i<2;i++){
        byte[] expected=new byte[5+text.Length];expected[0]=(byte)(2+i);BinaryPrimitives.WriteInt32LittleEndian(expected.AsSpan(1),text.Length);text.CopyTo(expected,5);
        Need(Body(exact[i]).SequenceEqual(expected),"original exact closed detail/summary");
    }
    byte[] ack=new byte[47];BinaryPrimitives.WriteUInt16LittleEndian(ack.AsSpan(1),19);request.CopyTo(ack,3);
    Need(Body(exact[2]).SequenceEqual(ack),"original exact rejected ACK request echo");
    Need(ReferenceEquals(Current(),actor)&&Day()==day&&Week()==week,"same actual owner day/week after refusal");
    Same(retained,Capture());
    refusals.Add(new{Case=label,Frames=exact.Select(f=>new{Class=f[0],Opcode=Op(f),Length=Body(f).Length,Sha256=Convert.ToHexString(System.Security.Cryptography.SHA256.HashData(Body(f))).ToLowerInvariant()}).ToArray()});
}
try{
    Need(FestivalRules.TreeMissions.Single(r=>r.Group=="weekly"&&r.Id==4).Goal==3&&FestivalRules.TreeMissions.Single(r=>r.Group=="challenge"&&r.Id==0).Goal==15,"original real login award thresholds not met");
    int day=Day(),week=Week();
    Need(day>0&&week==(day-3)/7,"actual real service day/Thursday week");
    Configure(false);
    using(var closed=await Authenticate("closed-auth")){
        await SelectAndReady(closed,"closed-entry",false);await Exit(closed);
    }
    // Initial real closed ordinary login legitimately saves independent
    // Adventure day. First enabled fresh C4 is the genuine Tree login.
    var baseline=Capture();var expected=ExpectedAuction(day,week);
    if(OwnAuctionDocument(baseline) is {} beforeDoc)
        Need(JsonNode.Parse(beforeDoc["Raw"]!.GetValue<string>())!["Festivals"]!.AsObject().Count==0,"closed original owner has no persisted Tree history");
    Need(Day()==day&&Week()==week,"same actual source day/week before activation");
    Configure(true);Same(baseline,Capture());
    using(var enabled=await Authenticate("first-tree-auth")){
        Same(baseline,Capture());
        await SelectAndReady(enabled,"first-tree-entry",true);
        Need(Day()==day&&Week()==week,"same actual service day/week");
        var first=Capture();CompareOnlyTreeDoc(baseline,first,expected,day,week);
        await Pulse(enabled,"same-day-repeat",false,day,week);Same(first,Capture());
        await ReturnRoster(enabled);Same(first,Capture());
        await SelectAndReady(enabled,"same-day-reselect",true);Same(first,Capture());
        Configure(false);await Pulse(enabled,"reclosed-pulse",false,day,week);Same(first,Capture());
        await ClosedClaim(enabled,"closed-weekly",1,4,day,week,first);
        await ClosedClaim(enabled,"closed-challenge",2,0,day,week,first);
        await ClosedClaim(enabled,"closed-repeat",1,4,day,week,first);
        Configure(true);await Pulse(enabled,"reopened-pulse",true,day,week);Same(first,Capture());
        await Pulse(enabled,"second-repeat-pulse",false,day,week);Same(first,Capture());
        await Exit(enabled);Same(first,Capture());
        using var fresh=await Authenticate("same-day-fresh-auth");
        await SelectAndReady(fresh,"same-day-fresh-entry",true);Same(first,Capture());
        Configure(false);await Pulse(fresh,"final-close-pulse",false,day,week);Same(first,Capture());
        await Exit(fresh);Same(first,Capture());
        using var freshClosed=await Authenticate("fresh-closed-auth");
        await SelectAndReady(freshClosed,"fresh-closed-entry",false);Same(first,Capture());
        await ClosedClaim(freshClosed,"fresh-closed-weekly",1,4,day,week,first);
        await Exit(freshClosed);Same(first,Capture());
    }
    Need(Day()==day&&Week()==week&&online.Count==0,"same actual service day/week and owner retired");
    Need(actualPanels.Count==4&&actualPanels.All(body=>body==actualPanels[0])&&refusals.Count==4,"actual prior login and closed claim count");
    string? receipt=Environment.GetEnvironmentVariable("A126_SOURCE_RECEIPT");
    if(receipt is not null){
        Need(Path.IsPathFullyQualified(receipt)&&Path.GetFullPath(receipt)==receipt&&receipt==Path.Combine(dir,"a126-source-receipt.json")&&privateDir.LinkTarget==null,"private receipt path only");
        var bytes=JsonSerializer.SerializeToUtf8Bytes(new{Schema=1,SourceCommit=Pin,RustCommit=Env("RUST_COMMIT"),Day=day,Week=week,ActualLoginAll=1,ActualLoginWeek=1,Qualified=false,NoPhysicalImport=true,Cases=refusals});
        Need(bytes.Length>0&&bytes.Length<=32768,"bounded private digest receipt");
        using var output=new FileStream(receipt,new FileStreamOptions{Mode=FileMode.CreateNew,Access=FileAccess.Write,UnixCreateMode=UnixFileMode.UserRead|UnixFileMode.UserWrite});output.Write(bytes);
    }
    Console.WriteLine("CSHARP_A126_WORLD_TREE_CLOSE_PASS actual_auth=4 actual_prior_login=1 exact_closed_refusals=4 actual_weekly_login=1 not_qualified=true retained_physical_zero=true no_reward_mail_wallet_bag=true");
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

