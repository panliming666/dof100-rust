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
void Need(bool ok,string stage){if(!ok)throw new InvalidOperationException("Original weekly mission first login invariant: "+stage);}
bool receiptOnly=args.Length==2&&args[1]=="--native-receipt";
Need((args.Length==1||receiptOnly)&&Environment.GetEnvironmentVariable("SOURCE_COMMIT")==Pin,"exact source/private directory");
Need(Regex.IsMatch(Environment.GetEnvironmentVariable("RUST_COMMIT")??"","^[0-9a-f]{40}$"),"exact native reference");
string Env(string key)=>Environment.GetEnvironmentVariable(key)??throw new InvalidOperationException("Generated fixture required");
string connection=Env("CN100_MYSQL_CONNECTION"),dbUser=Env("RUST_AUTH_TEST_USER");
var options=new MySqlConnectionStringBuilder(connection);
Need(Regex.IsMatch(dbUser,"^audit_[0-9a-f]{12}$")&&options.Server=="127.0.0.1"&&options.Port==33360&&options.UserID==dbUser&&Regex.IsMatch(options.Database,"^dnf100_weekly_mission_login_source_[0-9]+$"),"isolated original MySQL");
var owner=Env("CN100_TEST_GAME_OWNER");var password=Env("CN100_TEST_GAME_PASSWORD");var mac=Env("CN100_TEST_GAME_MAC");
Need(Regex.IsMatch(owner,"^fixture_[0-9a-f]{12}$")&&Regex.IsMatch(password,"^[0-9a-f]{48}$")&&Regex.IsMatch(mac,"^[0-9a-f]{12}$"),"generated original owner");
var dir=Path.GetFullPath(args[0]);
Need(Directory.Exists(dir)&&Path.GetFileName(dir).StartsWith("weekly-mission-login-")&&!Directory.Exists(Path.Combine(dir,"world")),"private new fixture directory");
var config=new AppConfig();CharStore.InitializeMySql(config);
var log=new FileLog(Path.Combine(dir,"log"));var store=new CharStore(config,log,Path.Combine(dir,"world"));
Need(store.Counts()==(0,0)&&store.CreateAccount(owner,password),"fresh original account");
byte grow=CharStore.NormalizeCareer(2,1);
Need(grow==1&&SkillBranches.HasBranch(2,grow),"ordinary original creation branch");
var role=store.CreateCharacter(owner,"每周进度见证",2,0,grow)??throw new InvalidOperationException("Original ordinary creation denied");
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
const ushort Event=2615;
Need(!initial.MasterEnabled&&!initial.Events.Single(e=>e.Id==Event).Enabled&&!game.Activities.VisibleEventIds().Contains(Event),"original factory weekly closed");
Need(FestivalRules.WeeklyMissions.Select(q=>q.Id).OrderBy(x=>x).SequenceEqual(Enumerable.Range(1,8))
    &&FestivalRules.WeeklyPoints.Length==5&&FestivalRules.WeeklyCharacterCap==3,"fixed original 225-byte layout");
byte[] Expected(int loginCount){
    var bytes=new byte[225];
    foreach(var rule in FestivalRules.WeeklyMissions)BinaryPrimitives.WriteInt32LittleEndian(bytes.AsSpan(9+12*(rule.Id-1),4),rule.Id);
    BinaryPrimitives.WriteInt32LittleEndian(bytes.AsSpan(9+12*7+4,4),loginCount);
    return bytes;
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
    Console.WriteLine("CSHARP_WEEKLY_LOGIN_STAGE:"+label);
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

var actualPanels=new List<string>();string? rollbackPanel=null, reopenedPanel=null;
async Task SelectAndReady(Peer peer,string stage,bool enabled,int count=1,bool closeBeforeReady=false){
    Console.WriteLine("CSHARP_WEEKLY_LOGIN_STAGE:"+stage);
    var select=await peer.Exchange(4,[0,0]);
    Need(select.Any(f=>Key(f,1,4)&&f[16]==1)&&select.Any(f=>Key(f,0,1)),"actual original own selection");
    var actor=Current();
    Need(actor.EntryQuestSyncPending&&!actor.ChannelReconnect&&!actor.ChannelEntryAreaPending,"actual Town entry before ready");
    if(closeBeforeReady){
        Need(enabled&&count==1&&select.Any(f=>Key(f,0,2110)&&f.AsSpan(16).SequenceEqual(Expected(1))),"actual source task8 exists before first readiness");
        Configure(false);
    }
    var beforeReady=Capture();var ready=await peer.Exchange(1715,new byte[16]);
    actor=Current();
    Need(actor.BackpackInitSent&&!actor.EntryQuestSyncPending,"real Town ready completed");
    var panels=select.Concat(ready).Where(f=>Key(f,0,2110)).ToArray();
    if(enabled){
        Need(panels.Length==1&&panels[0].AsSpan(16).SequenceEqual(Expected(count)),"original weekly exact N2110");
        if(count==0)rollbackPanel=Convert.ToHexString(panels[0].AsSpan(16));else actualPanels.Add(Convert.ToHexString(panels[0].AsSpan(16)));
        if(closeBeforeReady)Need(actor.WeeklyView==null,"source close clears view, not physical task8");
        else Need(actor.WeeklyView is {} view&&view.Character==role.Id&&view.Week==Week()&&view.Revision==game.Activities.Read().Revision,"same owned source view");
    }else Need(panels.Length==0&&actor.WeeklyView==null,"closed weekly not sent");
    Same(beforeReady,Capture());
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
    Console.WriteLine("CSHARP_WEEKLY_LOGIN_STAGE:"+(master?"operator-enable":"operator-close"));
    var before=Capture();var prior=game.Activities.Read();var original=prior.Events.Single(e=>e.Id==Event);
    var updated=game.Activities.Update(prior.Revision,master,prior.Events.Select(e=>e with{Enabled=e.Id==Event}).ToArray());
    var actual=updated.Events.Single(e=>e.Id==Event);
    Need(updated.Revision==prior.Revision+1&&updated.MasterEnabled==master&&actual.Enabled&&actual.StartUtc==original.StartUtc&&actual.EndUtc==original.EndUtc&&updated.Events.Where(e=>e.Enabled).All(e=>e.Id==Event),"isolated existing operator settings only");
    Need(game.Activities.VisibleEventIds().Contains(Event)==master,"actual source visibility");
    Same(before,Capture());
}
int Day()=>DateOnly.FromDateTime(DateTimeOffset.UtcNow.ToOffset(TimeSpan.FromHours(8)).DateTime.AddHours(-6)).DayNumber;
int Week()=>FestivalRules.ThursdayWeek(DateTimeOffset.UtcNow);
JsonNode? OwnAuctionDocument(JsonNode snapshot)=>snapshot["Documents"]!.AsArray().SingleOrDefault(x=>x!["Key"]!.GetValue<string>()=="auction-mailbox");
void CompareOnlyWeeklyDoc(JsonNode before,JsonNode after,JsonNode expected,int expectedDay,int expectedWeek){
    var beforeDoc=OwnAuctionDocument(before);var afterDoc=OwnAuctionDocument(after);
    Need(afterDoc!=null&&afterDoc["Revision"]!.GetValue<long>()==(beforeDoc?["Revision"]?.GetValue<long>()??0)+1,"one original auction document revision");
    var actual=JsonNode.Parse(afterDoc!["Raw"]!.GetValue<string>())!;
    Need(JsonNode.DeepEquals(expected,actual),"complete original auction projection only adds own weekly fact");
    var weekly=actual["Festivals"]![owner]!["Weekly"]!;
    Need(weekly["Week"]!.GetValue<int>()==expectedWeek&&weekly["LastLogin"]!.GetValue<int>()==expectedDay&&weekly["Counts"]!.AsArray().Select(x=>x!.GetValue<int>()).SequenceEqual(new[]{0,0,0,0,0,0,0,1}),"actual owner first daily login fact");
    JsonNode WithoutAuction(JsonNode original){var clone=original.DeepClone();var docs=clone["Documents"]!.AsArray();var doc=OwnAuctionDocument(clone);if(doc!=null)docs.Remove(doc);return clone;}
    Same(WithoutAuction(before),WithoutAuction(after));
}
JsonNode ExpectedAuction(int day,int week){
    // Read the actual original in-memory market after a real closed login.
    // Reflection here is read-only and only produces an expected test value.
    var sourceMarket=typeof(GameServer).GetField("_auctionState",Private)!.GetValue(game)??throw new InvalidDataException("Original market not loaded");
    var result=JsonSerializer.SerializeToNode(sourceMarket,sourceMarket.GetType())!;
    var festivals=result["Festivals"]!.AsObject();
    Need(!festivals.ContainsKey(owner)&&festivals.Count==0,"no seeded or previous own weekly history");
    var read=typeof(GameServer).GetMethod("ReadFestival",BindingFlags.Static|BindingFlags.NonPublic)!;
    var sourceDefault=read.Invoke(null,new[]{sourceMarket,(object)owner})!;
    var ownerDefault=JsonSerializer.SerializeToNode(sourceDefault,sourceDefault.GetType())!;
    var weekly=ownerDefault["Weekly"]!;
    Need(weekly["Week"]!.GetValue<int>()==-1&&weekly["LastLogin"]!.GetValue<int>()==-1&&weekly["Counts"]!.AsArray().All(v=>v!.GetValue<int>()==0),"original default no daily facts");
    weekly["Week"]=week;weekly["LastLogin"]=day;weekly["Counts"]!.AsArray()[7]=JsonValue.Create(1);
    festivals[owner]=ownerDefault;
    return result;
}
async Task ReturnRoster(Peer peer){
    var frames=await peer.Exchange(7,[]);
    Need(frames.Any(f=>Key(f,1,7))&&online.Count==0,"genuine original C7 roster return");
}
try{
    int day=Day(),week=Week();
    using(var closed=await Authenticate("closed-auth")){
        await SelectAndReady(closed,"closed-entry",false);await Exit(closed);
    }
    // The actual first ordinary login above legitimately saves the separate
    // Adventure day. This next fresh auth is the first enabled weekly login.
    var baseline=Capture();var expected=ExpectedAuction(day,week);
    if(OwnAuctionDocument(baseline) is {} beforeDoc)
        Need(JsonNode.Parse(beforeDoc["Raw"]!.GetValue<string>())!["Festivals"]!.AsObject().Count==0,"closed original owner has no persisted weekly history");
    Configure(true);Same(baseline,Capture());
    if(receiptOnly){
        // Exact disposable source auction-document transaction failure; no
        // source login flag or elapsed data is fabricated. Both insert and
        // update are guarded because the original document may be absent.
        void Sql(string text){using var q=new MySqlCommand(text,sql);q.ExecuteNonQuery();}
        Sql("CREATE TRIGGER weekly_login_insert_fault BEFORE INSERT ON cn100_documents FOR EACH ROW BEGIN IF NEW.document_key='auction-mailbox' THEN SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='isolated source login rollback'; END IF; END");
        Sql("CREATE TRIGGER weekly_login_update_fault BEFORE UPDATE ON cn100_documents FOR EACH ROW BEGIN IF NEW.document_key='auction-mailbox' THEN SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='isolated source login rollback'; END IF; END");
        try{
            using var failed=await Authenticate("rollback-auth");Same(baseline,Capture());
            await SelectAndReady(failed,"rollback-entry",true,count:0);Same(baseline,Capture());
            await Exit(failed);Same(baseline,Capture());
        }finally{Sql("DROP TRIGGER weekly_login_update_fault");Sql("DROP TRIGGER weekly_login_insert_fault");}
    }
    using(var enabled=await Authenticate("first-weekly-auth")){
        Same(baseline,Capture());
        await SelectAndReady(enabled,"first-weekly-entry",true,closeBeforeReady:receiptOnly);
        var first=Capture();CompareOnlyWeeklyDoc(baseline,first,expected,day,week);
        if(receiptOnly){
            // Actual source C4 committed task8 even though event closed
            // before readiness. Reopening on the same role shows the real
            // persisted count rather than manufacturing a zero book.
            Configure(true);Console.WriteLine("CSHARP_WEEKLY_LOGIN_STAGE:reopen-earned");
            var pulse=await enabled.Exchange(1715,new byte[16]);var panels=pulse.Where(f=>Key(f,0,2110)).ToArray();
            Need(panels.Length==1&&panels[0].AsSpan(16).SequenceEqual(Expected(1)),"source persists task8 before readiness and reopens actual count");
            reopenedPanel=Convert.ToHexString(panels[0].AsSpan(16));Same(first,Capture());
            var repeat=await enabled.Exchange(1715,new byte[16]);Need(!repeat.Any(f=>Key(f,0,2110)),"source same revision suppresses earned view");Same(first,Capture());
        }
        await ReturnRoster(enabled);Same(first,Capture());
        await SelectAndReady(enabled,"same-day-reselect",true);Same(first,Capture());
        await Exit(enabled);Same(first,Capture());
        using var fresh=await Authenticate("same-day-fresh-auth");
        await SelectAndReady(fresh,"same-day-fresh-entry",true);Same(first,Capture());
        await Exit(fresh);Same(first,Capture());
    }
    Need(Day()==day&&Week()==week&&online.Count==0,"same actual service day and owner disconnected");
    if(receiptOnly){
        Need(actualPanels.Count==3&&actualPanels.All(body=>body==actualPanels[0])&&reopenedPanel==actualPanels[0]&&rollbackPanel==Convert.ToHexString(Expected(0)),"actual first/reselect/relogin/reopened source and confirmed rollback views");
        using var output=new FileStream(Path.Combine(dir,"weekly-login-receipt.json"),FileMode.CreateNew,FileAccess.Write,FileShare.None);
        JsonSerializer.Serialize(output,new{SourceCommit=Pin,RustCommit=Env("RUST_COMMIT"),Day=day,Week=week,ActualPanels=actualPanels,RollbackPanel=rollbackPanel,ReopenedPanel=reopenedPanel,Task8=1,DocumentDelta=1,PhysicalOtherEqual=true,RepeatZero=true,RollbackZero=true,CloseBeforeReadyEarned=true,NoClaimRewardBattle=true});
    }
    if(receiptOnly)Console.WriteLine("CSHARP_WEEKLY_LOGIN_RECOVERY_PASS rollback=1 close_before_ready_earned=1 reopened_count1=1 repeat_zero=1");
    Console.WriteLine($"CSHARP_WEEKLY_LOGIN_PASS real_auth={(receiptOnly?4:3)} actual_first_weekly_login=1 task8=1 one_document_delta=1 physical_other_equal=1 same_day_reselect_zero=1 fresh_relogin_zero=1 no_claim_reward_battle=true");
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

