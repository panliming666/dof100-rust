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

// Original O010 only: real generated owner and current ordinary document,
// source backup/inspection and one separate generated empty schema restore.
// No real user data, archive export, source overwrite, remote or generic restore.
const BindingFlags Private=BindingFlags.Instance|BindingFlags.NonPublic;
const string Pin="fd72e69992bcdf9cf46257469944832420df8a28";
void Need(bool ok,string stage){if(!ok)throw new InvalidOperationException("Original O010 empty restore invariant: "+stage);}
Need(args.Length==1&&Environment.GetEnvironmentVariable("SOURCE_COMMIT")==Pin,"exact source/private directory");
Need(Regex.IsMatch(Environment.GetEnvironmentVariable("RUST_COMMIT")??"","^[0-9a-f]{40}$"),"exact native reference");
string Env(string key)=>Environment.GetEnvironmentVariable(key)??throw new InvalidOperationException("Generated fixture required");
string connection=Env("CN100_MYSQL_CONNECTION"),dbUser=Env("RUST_AUTH_TEST_USER");
string targetConnection=Env("O010_TARGET_CONNECTION"),targetUser=Env("O010_TARGET_USER");
var options=new MySqlConnectionStringBuilder(connection);
var targetOptions=new MySqlConnectionStringBuilder(targetConnection);
string run=Env("GITHUB_RUN_ID"),attempt=Env("GITHUB_RUN_ATTEMPT");
Need(Regex.IsMatch(run,"^[0-9]+$")&&Regex.IsMatch(attempt,"^[0-9]+$")&&int.TryParse(attempt,out _),"generated run identity");
string suffix=run+int.Parse(attempt).ToString("D4");
bool Local(MySqlConnectionStringBuilder o,string user,string database)=>Regex.IsMatch(user,"^audit_[0-9a-f]{12}$")&&o.Server=="127.0.0.1"&&o.Port==33360&&o.UserID==user&&o.Database==database&&Regex.IsMatch(o.Password,"^[0-9a-f]{48}$");
Need(Local(options,dbUser,"dnf100_o010_source_"+suffix)&&Local(targetOptions,targetUser,"dnf100_o010_target_"+suffix)&&dbUser!=targetUser&&options.Password!=targetOptions.Password,"two separate generated local schema identities");
void EmptyUninitialized(string scopedConnection){
    using var db=new MySqlConnection(scopedConnection);db.Open();
    using var q=new MySqlCommand("SELECT COUNT(*) FROM information_schema.tables WHERE table_schema=DATABASE()",db);
    Need(Convert.ToInt64(q.ExecuteScalar())==0,"never initialize any preexisting schema tables");
}
EmptyUninitialized(connection);EmptyUninitialized(targetConnection);
var owner=Env("CN100_TEST_GAME_OWNER");var password=Env("CN100_TEST_GAME_PASSWORD");var mac=Env("CN100_TEST_GAME_MAC");
Need(Regex.IsMatch(owner,"^fixture_[0-9a-f]{12}$")&&Regex.IsMatch(password,"^[0-9a-f]{48}$")&&Regex.IsMatch(mac,"^[0-9a-f]{12}$"),"generated original owner");
var dir=Path.GetFullPath(args[0]);
string temporary=Env("RUNNER_TEMP");
Need(OperatingSystem.IsLinux()&&Path.IsPathFullyQualified(temporary)&&Path.GetFullPath(temporary)==temporary&&Directory.Exists(temporary)&&(File.GetAttributes(temporary)&FileAttributes.ReparsePoint)==0&&Path.IsPathFullyQualified(args[0])&&args[0]==dir&&Path.GetDirectoryName(dir)==temporary&&Regex.IsMatch(Path.GetFileName(dir),"^o010-empty-restore-[A-Za-z0-9]{6}$")&&Directory.Exists(dir)&&(File.GetAttributes(dir)&FileAttributes.ReparsePoint)==0&&File.GetUnixFileMode(dir)==(UnixFileMode.UserRead|UnixFileMode.UserWrite|UnixFileMode.UserExecute)&&!Directory.Exists(Path.Combine(dir,"world")),"private generated source directory");
var config=new AppConfig();Need(MySqlNativeStorage.Connection(config)==options.ConnectionString,"explicit fixed generated source config");CharStore.InitializeMySql(config);
var log=new FileLog(Path.Combine(dir,"log"));var store=new CharStore(config,log,Path.Combine(dir,"world"));
Need(store.Counts()==(0,0)&&store.CreateAccount(owner,password),"fresh original account");
byte grow=CharStore.NormalizeCareer(2,1);
Need(grow==1&&SkillBranches.HasBranch(2,grow),"ordinary original creation branch");
var role=store.CreateCharacter(owner,"备份恢复见证",2,0,grow)??throw new InvalidOperationException("Original ordinary creation denied");
Need(role.AccountId==owner&&role.Job==2&&role.Level==1&&role.Slot==0&&CharStore.GetGrowType(role)==grow,"real original ordinary newborn");
using var sql=new MySqlConnection(connection);sql.Open();
JsonNode CaptureFor(MySqlConnection db){
    string Scalar(string command){using var q=new MySqlCommand(command,db);return Convert.ToString(q.ExecuteScalar())!;}
    object[] Collect(string command,Func<MySqlDataReader,object> read){using var q=new MySqlCommand(command,db);using var r=q.ExecuteReader();var rows=new List<object>();while(r.Read())rows.Add(read(r));return rows.ToArray();}
    Need(Scalar("SELECT COUNT(*) FROM cn100_schema")=="1"&&Scalar("SELECT COUNT(*) FROM cn100_world")=="1","exact schema/world singleton");
    return JsonSerializer.SerializeToNode(new{
        Schema=int.Parse(Scalar("SELECT version FROM cn100_schema WHERE singleton=1")),
        Revision=long.Parse(Scalar("SELECT revision FROM cn100_world WHERE singleton=1")),
        Globals=Scalar("SELECT globals_json FROM cn100_world WHERE singleton=1"),
        Accounts=Collect("SELECT account_id,ordinal_value,snapshot_json FROM cn100_accounts ORDER BY ordinal_value,account_id",r=>new{Id=r.GetString(0),Ordinal=r.GetInt32(1),Raw=r.GetString(2)}),
        Characters=Collect("SELECT character_id,account_id,slot_value,character_name,ordinal_value,snapshot_json FROM cn100_characters ORDER BY ordinal_value,character_id",r=>new{Id=r.GetInt32(0),Account=r.GetString(1),Slot=r.GetInt32(2),Name=r.GetString(3),Ordinal=r.GetInt32(4),Raw=r.GetString(5)}),
        Documents=Collect("SELECT document_key,revision,payload FROM cn100_documents ORDER BY document_key",r=>new{Key=r.GetString(0),Revision=r.GetInt64(1),Raw=r.GetString(2)})
    })!;
}
JsonNode Capture()=>CaptureFor(sql);

var pending=new AuthPending();var authHost=new AuthHttpHost(store,log,pending);using var stop=new CancellationTokenSource();var authLoop=authHost.RunAsync(stop.Token);
var listener=new TcpListener(IPAddress.Loopback,0);listener.Start();
var game=new GameServer(config,store,log,pending);
var initial=game.Activities.Read();
const ushort HoneyEvent=313;
Need(!initial.MasterEnabled&&!initial.Events.Single(e=>e.Id==HoneyEvent).Enabled,"original factory master and event closed");
Need(!game.Activities.VisibleEventIds().Contains(HoneyEvent),"source visibility closed");
Need(HoneyTimeCN.RewardsPresent && HoneyTimeCN.Step==1_800_000 && HoneyTimeCN.Daily[0]==490021322,"actual original reward catalog and natural threshold");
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
    Console.WriteLine("CSHARP_O010_STAGE:"+label);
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

async Task SelectAndReady(Peer peer,string stage){
    Console.WriteLine("CSHARP_O010_STAGE:"+stage);
    var select=await peer.Exchange(4,[0,0]);
    Need(select.Any(f=>Key(f,1,4)&&f[16]==1)&&select.Any(f=>Key(f,0,1)),"actual original own selection");
    var actor=Current();
    Need(actor.EntryQuestSyncPending&&!actor.ChannelReconnect&&!actor.ChannelEntryAreaPending,"actual Town entry before ready");
    var ready=await peer.Exchange(1715,new byte[16]);
    actor=Current();
    Need(actor.BackpackInitSent&&!actor.EntryQuestSyncPending,"real Town ready completed");
    Need(actor.Account==owner&&actor.Selected?.Id==role.Id,"same authentic ready owner");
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
    Console.WriteLine("CSHARP_O010_STAGE:"+(enabled?"operator-enable":"operator-close"));
    var before=Capture();
    var prior=game.Activities.Read();
    var original=prior.Events.Single(e=>e.Id==HoneyEvent);
    var updated=game.Activities.Update(prior.Revision,enabled,prior.Events.Select(e=>e with{Enabled=enabled&&e.Id==HoneyEvent}).ToArray());
    var actual=updated.Events.Single(e=>e.Id==HoneyEvent);
    Need(updated.Revision==prior.Revision+1&&updated.MasterEnabled==enabled&&actual.Enabled==enabled&&
        actual.StartUtc==original.StartUtc&&actual.EndUtc==original.EndUtc&&updated.Events.Where(e=>e.Enabled).All(e=>e.Id==HoneyEvent),"original isolated operator config only");
    Need(game.Activities.VisibleEventIds().Contains(HoneyEvent)==enabled,"actual original catalog visibility");
    Same(before,Capture());
}
int Day(DateTimeOffset now)=>DateOnly.FromDateTime(now.ToOffset(TimeSpan.FromHours(8)).DateTime.AddHours(-6)).DayNumber;
long Number(JsonNode value,string name)=>value[name]!.GetValue<long>();
JsonNode? Auction(JsonNode image){
    var match=image["Documents"]!.AsArray().Where(v=>v!["Key"]!.GetValue<string>()=="auction-mailbox").ToArray();
    Need(match.Length<=1,"one durable auction mailbox");
    return match.Length==0?null:JsonNode.Parse(match[0]!["Raw"]!.GetValue<string>());
}
JsonNode Book(JsonNode image)=>Auction(image)?["Festivals"]?[owner]?["HoneyTime"]??throw new InvalidOperationException("actual source timer receipt required");
void SamePhysical(JsonNode before,JsonNode after){
    foreach(string key in new[]{"Revision","Globals","Accounts","Characters"})Same(before[key]!,after[key]!);
    JsonArray Other(JsonNode image)=>new(image["Documents"]!.AsArray().Where(v=>v!["Key"]!.GetValue<string>()!="auction-mailbox").Select(v=>v!.DeepClone()).ToArray());
    Same(Other(before),Other(after));
}
void SameUnrelated(JsonNode a,JsonNode b){
    SamePhysical(a,b);
    var left=Auction(a)!.AsObject();var right=Auction(b)!.AsObject();
    left["Festivals"]![owner]!.AsObject().Remove("HoneyTime");
    right["Festivals"]![owner]!.AsObject().Remove("HoneyTime");
    Same(left,right);
}
void TimerOnly(JsonNode a,JsonNode b){
    var left=Book(a).AsObject();var right=Book(b).AsObject();
    Need(Number(right,"Elapsed")>=Number(left,"Elapsed")&&Number(right,"Through")>=Number(left,"Through"),"actual timer monotonicity");
    foreach(string key in new[]{"Through","Elapsed"}){left.Remove(key);right.Remove(key);}
    Same(left,right);SameUnrelated(a,b);
}
byte[] Request(){
    var b=new byte[8];
    BinaryPrimitives.WriteInt32LittleEndian(b,HoneyEvent);
    return b;
}
void Ack(byte[][] frames,bool success){
    var replies=frames.Where(f=>Key(f,1,680)).ToArray();
    var exact=new byte[success?45:7];
    exact[0]=(byte)(success?1:0);
    if(!success)BinaryPrimitives.WriteUInt16LittleEndian(exact.AsSpan(1),19);
    BinaryPrimitives.WriteUInt32LittleEndian(exact.AsSpan(success?1:3),HoneyEvent);
    Need(replies.Length==1&&replies[0].AsSpan(16).SequenceEqual(exact),"exact original Honey read ACK");
}
void Panel(byte[][] frames,JsonNode book){
    var panel=new byte[52];
    BinaryPrimitives.WriteInt32LittleEndian(panel,(int)(Number(book,"Elapsed")/1000));
    BinaryPrimitives.WriteInt32LittleEndian(panel.AsSpan(5),(int)Number(book,"DailyTaken"));
    BinaryPrimitives.WriteInt32LittleEndian(panel.AsSpan(9),(int)Number(book,"Days"));
    BinaryPrimitives.WriteInt32LittleEndian(panel.AsSpan(14),(int)Number(book,"PeriodTaken"));
    var panels=frames.Where(f=>Key(f,0,1294)).ToArray();
    Need(panels.Length>0&&panels[^1].AsSpan(16).SequenceEqual(panel),"exact original timer panel");
}
try{
    using(var peer=await Authenticate("closed-auth")){
        await SelectAndReady(peer,"closed-entry");
        var closed=Capture();
        var deny=await peer.Exchange(680,Request());
        Ack(deny,false);Need(!deny.Any(f=>Key(f,0,1294)),"closed panel absent");Same(closed,Capture());
        var now=DateTimeOffset.UtcNow;
        Need(Day(now)==Day(now.AddMinutes(6)),"complete natural run within one source day");
        Configure(true);
        var started=DateTimeOffset.UtcNow;
        long tick=Environment.TickCount64;
        var initialPanel=await peer.Exchange(680,Request());Ack(initialPanel,true);
        await Task.Delay(1200);
        var first=await peer.Exchange(680,Request());Ack(first,true);
        var baseline=Capture();var book=Book(baseline);
        SamePhysical(closed,baseline);
        // Compare newly materialized source default account/auction metadata
        // to the original passive constructors or actual prior durable data.
        // No constructor output enters storage or controls eligibility.
        JsonNode SourceDefault(string name)=>JsonSerializer.SerializeToNode(Activator.CreateInstance(
            typeof(GameServer).GetNestedType(name,BindingFlags.NonPublic)!,nonPublic:true)!)!;
        var closedAuction=Auction(closed)??SourceDefault("AuctionState");
        var freshAuction=Auction(baseline)!;
        var priorFestival=closedAuction["Festivals"]?[owner]?.DeepClone()??SourceDefault("Festival");
        var currentFestival=freshAuction["Festivals"]![owner]!.DeepClone();
        priorFestival.AsObject().Remove("HoneyTime");currentFestival.AsObject().Remove("HoneyTime");
        Same(priorFestival,currentFestival);
        closedAuction["Festivals"]!.AsObject().Remove(owner);freshAuction["Festivals"]!.AsObject().Remove(owner);
        Same(closedAuction,freshAuction);
        Need(Number(book,"Elapsed")>0&&Number(book,"Elapsed")<10000&&Number(book,"Day")==Day(started)&&
            Number(book,"DailyTaken")==0&&Number(book,"Days")==0&&Number(book,"PeriodTaken")==0&&
            book["DailyRecipients"]==null&&book["PeriodRecipients"]==null&&Auction(baseline)!["Mails"]!.AsArray().Count==0,"actual first natural timer sample only");
        Panel(first,book);
        Need(Number(book,"Elapsed")<=Environment.TickCount64-tick&&Number(book,"Elapsed")<=DateTimeOffset.UtcNow.ToUnixTimeMilliseconds()-started.ToUnixTimeMilliseconds(),"genuine short current-owner elapsed");
        await Exit(peer);
        var retired=Capture();TimerOnly(baseline,retired);
        Configure(false);
    }
    Need(online.Count==0,"generated source owner retired");
}finally{authHost.Stop();stop.Cancel();listener.Stop();await authLoop;await gameLoop;}
Console.WriteLine("CSHARP_O010_STAGE:source-backup");
var before=Capture();
Need(before["Accounts"]!.AsArray().Count==1&&before["Characters"]!.AsArray().Count==1&&before["Documents"]!.AsArray().Count>0,"actual source rows and document");
Need(before["Accounts"]![0]!["Id"]!.GetValue<string>()==owner&&before["Characters"]![0]!["Id"]!.GetValue<int>()==role.Id&&before["Characters"]![0]!["Account"]!.GetValue<string>()==owner,"actual generated indexed owner and role only");
Need(Number(Book(before),"Elapsed")>0&&Number(Book(before),"Elapsed")<HoneyTimeCN.Step,"actual unclaimed source timer");
string backup=Path.Combine(dir,"original-generated.zip");
Need(!File.Exists(backup)&&!Directory.Exists(backup),"fresh private backup name");
if(!OperatingSystem.IsLinux())throw new PlatformNotSupportedException("Isolated Linux fixture required");
MySqlNativeStorage.CreateBackup(config,backup);
File.SetUnixFileMode(backup,UnixFileMode.UserRead|UnixFileMode.UserWrite);
Need((File.GetAttributes(backup)&FileAttributes.ReparsePoint)==0&&File.GetUnixFileMode(backup)==(UnixFileMode.UserRead|UnixFileMode.UserWrite),"private original archive");
var inspected=JsonSerializer.SerializeToNode(MySqlNativeStorage.InspectBackup(backup))!;
Need(inspected["backend"]!.GetValue<string>()=="mysql"&&Number(inspected,"format")==1&&Number(inspected,"schema")==1&&Number(inspected,"revision")==Number(before,"Revision")&&Number(inspected,"accounts")==1&&Number(inspected,"characters")==1&&Number(inspected,"documents")==before["Documents"]!.AsArray().Count,"source inspection matches actual source image");
Same(before,Capture());
Console.WriteLine("CSHARP_O010_STAGE:fresh-target");
try{
    EmptyUninitialized(targetConnection);
    Environment.SetEnvironmentVariable("CN100_MYSQL_CONNECTION",targetConnection);
    var targetConfig=new AppConfig();
    Need(MySqlNativeStorage.Connection(targetConfig)==targetOptions.ConnectionString,"explicit fixed generated target config");
    MySqlNativeStorage.Initialize(targetConfig);
    using var targetSql=new MySqlConnection(targetConnection);targetSql.Open();
    var empty=CaptureFor(targetSql);
    Need(Number(empty,"Schema")==1&&Number(empty,"Revision")==0&&JsonNode.Parse(empty["Globals"]!.GetValue<string>()) is JsonObject {Count:0}&&empty["Accounts"]!.AsArray().Count==0&&empty["Characters"]!.AsArray().Count==0&&empty["Documents"]!.AsArray().Count==0,"fresh initialized target only");
    Console.WriteLine("CSHARP_O010_STAGE:restore-once");
    MySqlNativeStorage.RestoreBackup(targetConfig,backup);
    var restored=CaptureFor(targetSql);
    var expected=before.DeepClone();
    expected["Revision"]=checked(Number(before,"Revision")+1);
    Same(expected,restored);
    Same(before,Capture());
    Console.WriteLine("CSHARP_O010_STAGE:nonempty-refusal");
    bool refused=false;
    try{MySqlNativeStorage.RestoreBackup(targetConfig,backup);}
    catch(InvalidOperationException ex) when(ex.Message=="恢复只允许全新空 MySQL 库，已保留当前存档。"||ex.Message=="目标库已有账号、角色或业务文档，未执行恢复。"){refused=true;}
    Need(refused,"source rejects nonempty overwrite");
    Same(restored,CaptureFor(targetSql));Same(before,Capture());
}finally{Environment.SetEnvironmentVariable("CN100_MYSQL_CONNECTION",connection);}
File.Delete(backup);
Need(!File.Exists(backup),"private generated backup removed");
Console.WriteLine("CSHARP_O010_EMPTY_RESTORE_PASS actual_source_role=1 actual_document=1 original_backup=1 original_inspect=1 fresh_target=1 exact_physical_restore=1 world_revision_plus1=1 nonempty_refusal_unchanged=1 source_unchanged=1 private_archive_removed=1");
sealed class Peer:IDisposable
{
    public TcpClient Client{get;}=new();
    ushort sequence;
    public async Task<byte[]> Read(CancellationToken token)=>await Wire.ReadServerFrameAsync(Client.GetStream(),token);
    public async Task Send(ushort opcode,byte[] body,CancellationToken token){byte[] frame=new byte[13+body.Length];frame[0]=1;BinaryPrimitives.WriteUInt16LittleEndian(frame.AsSpan(1),opcode);BinaryPrimitives.WriteInt32LittleEndian(frame.AsSpan(3),frame.Length);BinaryPrimitives.WriteUInt16LittleEndian(frame.AsSpan(11),sequence++);body.CopyTo(frame,13);BinaryPrimitives.WriteUInt32LittleEndian(frame.AsSpan(7),Wire.Checksum(frame.AsSpan(11)));await Client.GetStream().WriteAsync(frame,token);}
    public async Task<byte[][]> Exchange(ushort opcode,byte[] body){using var token=new CancellationTokenSource(TimeSpan.FromSeconds(30));await Send(opcode,body,token.Token);await Send(637,[],token.Token);var frames=new List<byte[]>();for(int i=0;i<512;i++){var f=await Read(token.Token);if(f[0]==1&&BinaryPrimitives.ReadUInt16LittleEndian(f.AsSpan(1))==637)return frames.ToArray();frames.Add(f);}throw new InvalidOperationException("Source read-only barrier missing");}
    public void Dispose()=>Client.Dispose();
}
