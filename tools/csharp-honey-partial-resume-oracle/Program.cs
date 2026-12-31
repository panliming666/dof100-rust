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

// Original source only: one fresh generated ordinary owner, privately enabled
// HoneyTime 313, two actual short online segments and genuine normal offline gap.
// No synthetic time/elapsed/progress, no real user, no award or claim.
const BindingFlags Private=BindingFlags.Instance|BindingFlags.NonPublic;
const string Pin="fd72e69992bcdf9cf46257469944832420df8a28";
void Need(bool ok,string stage){if(!ok)throw new InvalidOperationException("Original HoneyTime partial resume invariant: "+stage);}
Need(args.Length==1&&Environment.GetEnvironmentVariable("SOURCE_COMMIT")==Pin,"exact source/private directory");
Need(Regex.IsMatch(Environment.GetEnvironmentVariable("RUST_COMMIT")??"","^[0-9a-f]{40}$"),"exact native reference");
string Env(string key)=>Environment.GetEnvironmentVariable(key)??throw new InvalidOperationException("Generated fixture required");
string connection=Env("CN100_MYSQL_CONNECTION"),dbUser=Env("RUST_AUTH_TEST_USER");
var options=new MySqlConnectionStringBuilder(connection);
Need(Regex.IsMatch(dbUser,"^audit_[0-9a-f]{12}$")&&options.Server=="127.0.0.1"&&options.Port==33360&&options.UserID==dbUser&&Regex.IsMatch(options.Database,"^dnf100_honey_partial_resume_source_[0-9]+$"),"isolated original MySQL");
var owner=Env("CN100_TEST_GAME_OWNER");var password=Env("CN100_TEST_GAME_PASSWORD");var mac=Env("CN100_TEST_GAME_MAC");
Need(Regex.IsMatch(owner,"^fixture_[0-9a-f]{12}$")&&Regex.IsMatch(password,"^[0-9a-f]{48}$")&&Regex.IsMatch(mac,"^[0-9a-f]{12}$"),"generated original owner");
var dir=Path.GetFullPath(args[0]);
Need(Directory.Exists(dir)&&Path.GetFileName(dir).StartsWith("honey-partial-resume-")&&!Directory.Exists(Path.Combine(dir,"world")),"private new fixture directory");
var config=new AppConfig();CharStore.InitializeMySql(config);
var log=new FileLog(Path.Combine(dir,"log"));var store=new CharStore(config,log,Path.Combine(dir,"world"));
Need(store.Counts()==(0,0)&&store.CreateAccount(owner,password),"fresh original account");
byte grow=CharStore.NormalizeCareer(2,1);
Need(grow==1&&SkillBranches.HasBranch(2,grow),"ordinary original creation branch");
var role=store.CreateCharacter(owner,"在线恢复见证",2,0,grow)??throw new InvalidOperationException("Original ordinary creation denied");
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
    Console.WriteLine("CSHARP_A042_PARTIAL_RESUME_STAGE:"+label);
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
    Console.WriteLine("CSHARP_A042_PARTIAL_RESUME_STAGE:"+stage);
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
    Console.WriteLine("CSHARP_A042_PARTIAL_RESUME_STAGE:"+(enabled?"operator-enable":"operator-close"));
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
        Console.WriteLine("CSHARP_A042_PARTIAL_RESUME_STAGE:first-segment");
        var enabled=game.Activities.Read();
        await Task.Delay(65000);
        Need(Current().BackpackInitSent&&!Current().EntryQuestSyncPending,"same current first ready owner");
        var pulse=await peer.Exchange(1715,new byte[16]);
        Need(pulse.Any(f=>Key(f,1,1715)&&f[16]==1),"actual first heartbeat");
        var read=await peer.Exchange(680,Request());Ack(read,true);
        var partial=Capture();TimerOnly(baseline,partial);Panel(read,Book(partial));
        long earned=Number(Book(partial),"Elapsed");
        Need(earned>=60000&&earned<HoneyTimeCN.Step&&earned<=Environment.TickCount64-tick&&earned<=DateTimeOffset.UtcNow.ToUnixTimeMilliseconds()-started.ToUnixTimeMilliseconds(),"real first segment only");
        await Exit(peer);
        var retired=Capture();TimerOnly(partial,retired);
        long retained=Number(Book(retired),"Elapsed");
        Need(retained>=earned&&retained<HoneyTimeCN.Step&&retained<=Environment.TickCount64-tick&&retained<=DateTimeOffset.UtcNow.ToUnixTimeMilliseconds()-started.ToUnixTimeMilliseconds(),"actual exit partial only");
        Console.WriteLine("CSHARP_A042_PARTIAL_RESUME_STAGE:offline");
        long offlineMono=Environment.TickCount64,offlineWall=DateTimeOffset.UtcNow.ToUnixTimeMilliseconds();
        await Task.Delay(20000);
        bool offlineOwner=online.Count==0;
        bool offlineMonotonic=Environment.TickCount64-offlineMono>=20000;
        bool offlineWallElapsed=DateTimeOffset.UtcNow.ToUnixTimeMilliseconds()-offlineWall>=20000;
        Console.WriteLine($"CSHARP_A042_OFFLINE_BOOL owner={Convert.ToInt32(offlineOwner)} mono={Convert.ToInt32(offlineMonotonic)} wall={Convert.ToInt32(offlineWallElapsed)}");
        Need(offlineOwner&&offlineMonotonic&&offlineWallElapsed,"real offline");
        Console.WriteLine("CSHARP_A042_PARTIAL_RESUME_STAGE:offline-capture");
        var offlineImage=Capture();
        bool sameWorldRevision=JsonNode.DeepEquals(retired["Revision"],offlineImage["Revision"]);
        bool sameGlobals=JsonNode.DeepEquals(retired["Globals"],offlineImage["Globals"]);
        bool sameAccounts=JsonNode.DeepEquals(retired["Accounts"],offlineImage["Accounts"]);
        bool sameCharacters=JsonNode.DeepEquals(retired["Characters"],offlineImage["Characters"]);
        bool sameDocuments=JsonNode.DeepEquals(retired["Documents"],offlineImage["Documents"]);
        Console.WriteLine($"CSHARP_A042_OFFLINE_PHYSICAL revision={Convert.ToInt32(sameWorldRevision)} globals={Convert.ToInt32(sameGlobals)} accounts={Convert.ToInt32(sameAccounts)} characters={Convert.ToInt32(sameCharacters)} documents={Convert.ToInt32(sameDocuments)}");
        Same(retired,offlineImage);
        Console.WriteLine("CSHARP_A042_PARTIAL_RESUME_STAGE:offline-conserved");
        long resumeMono=Environment.TickCount64,resumeWall=DateTimeOffset.UtcNow.ToUnixTimeMilliseconds();
        long Budget()=>Math.Min(Environment.TickCount64-resumeMono,DateTimeOffset.UtcNow.ToUnixTimeMilliseconds()-resumeWall);
        using(var fresh=await Authenticate("fresh-partial-auth")){
            await SelectAndReady(fresh,"fresh-partial-entry");
            var resumed=await fresh.Exchange(680,Request());Ack(resumed,true);
            var resumedImage=Capture();TimerOnly(retired,resumedImage);Panel(resumed,Book(resumedImage));
            long resumedElapsed=Number(Book(resumedImage),"Elapsed");
            Need(resumedElapsed-retained<=Budget(),"offline not credited");
            Console.WriteLine("CSHARP_A042_PARTIAL_RESUME_STAGE:second-segment");
            await Task.Delay(65000);
            Need(Current().BackpackInitSent&&!Current().EntryQuestSyncPending,"same current second ready owner");
            var readyAgain=await fresh.Exchange(1715,new byte[16]);
            Need(readyAgain.Any(f=>Key(f,1,1715)&&f[16]==1),"fresh actual heartbeat");
            var next=await fresh.Exchange(680,Request());Ack(next,true);
            var finalImage=Capture();TimerOnly(resumedImage,finalImage);Panel(next,Book(finalImage));
            var finalBook=Book(finalImage);
            long finalElapsed=Number(finalBook,"Elapsed");
            Need(finalElapsed-resumedElapsed>=60000&&finalElapsed-retained<=Budget()&&finalElapsed<HoneyTimeCN.Step&&Day(DateTimeOffset.UtcNow)==Day(started)&&game.Activities.Read().Revision==enabled.Revision,"same day real second segment");
            Need(Number(finalBook,"DailyTaken")==0&&Number(finalBook,"Days")==0&&Number(finalBook,"PeriodTaken")==0&&finalBook["DailyRecipients"]==null&&finalBook["PeriodRecipients"]==null&&Auction(finalImage)!["Mails"]!.AsArray().Count==0,"no awards");
            await Exit(fresh);
            var finished=Capture();TimerOnly(finalImage,finished);
            Need(Number(Book(finished),"Elapsed")-retained<=Budget(),"normal exit does not credit offline time");
            Configure(false);
        }
    }
    Need(online.Count==0,"all generated owner sockets retired");
    Console.WriteLine("CSHARP_A042_PARTIAL_RESUME_PASS real_auth=2 real_online_segments=2 real_offline=1 source_timer_retained=true no_reward=true");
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
