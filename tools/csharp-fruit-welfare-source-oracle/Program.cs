using FreshRoot;
using MySqlConnector;
using System.Collections.Concurrent;
using System.Reflection;
using System.IO.Compression;
using System.Buffers.Binary;
using System.Net;
using System.Net.Sockets;
using System.Text;
using System.Text.Json;
using System.Text.Json.Nodes;
using System.Text.RegularExpressions;

// Original source only. Genuine current ordinary role with no held fruit.
// Exactly one naturally earned online fruit box through real 2347 alias322
// timer. No clock override, attachment claim/open, juice or additional grant.
const BindingFlags Private=BindingFlags.Instance|BindingFlags.NonPublic;
const string Pin="fd72e69992bcdf9cf46257469944832420df8a28";
void Need(bool ok,string stage){if(!ok)throw new InvalidOperationException("Original natural fruit welfare invariant: "+stage);}
Need(args.Length==1&&Environment.GetEnvironmentVariable("SOURCE_COMMIT")==Pin,"exact source/private directory");
Need(Regex.IsMatch(Environment.GetEnvironmentVariable("RUST_COMMIT")??"","^[0-9a-f]{40}$"),"exact native reference");
string Env(string key)=>Environment.GetEnvironmentVariable(key)??throw new InvalidOperationException("Generated fixture required");
string connection=Env("CN100_MYSQL_CONNECTION"),dbUser=Env("RUST_AUTH_TEST_USER");
var options=new MySqlConnectionStringBuilder(connection);
Need(Regex.IsMatch(dbUser,"^audit_[0-9a-f]{12}$")&&options.Server=="127.0.0.1"&&options.Port==33360&&options.UserID==dbUser&&Regex.IsMatch(options.Database,"^dnf100_fruit_welfare_source_[0-9]+$"),"isolated original MySQL");
var owner=Env("CN100_TEST_GAME_OWNER");var password=Env("CN100_TEST_GAME_PASSWORD");var mac=Env("CN100_TEST_GAME_MAC");
Need(Regex.IsMatch(owner,"^fixture_[0-9a-f]{12}$")&&Regex.IsMatch(password,"^[0-9a-f]{48}$")&&Regex.IsMatch(mac,"^[0-9a-f]{12}$"),"generated original owner");
var dir=Path.GetFullPath(args[0]);
if(!OperatingSystem.IsLinux())throw new PlatformNotSupportedException("Private generated source Linux fixture");
string temp=Env("RUNNER_TEMP");
Need(Path.IsPathFullyQualified(temp)&&temp==Path.GetFullPath(temp)&&Directory.Exists(temp)&&
    Path.IsPathFullyQualified(args[0])&&args[0]==dir&&Path.GetDirectoryName(dir)==temp&&
    Regex.IsMatch(Path.GetFileName(dir),"^fruit-welfare-[A-Za-z0-9]{6}$")&&Directory.Exists(dir)&&
    (File.GetAttributes(temp)&FileAttributes.ReparsePoint)==0&&(File.GetAttributes(dir)&FileAttributes.ReparsePoint)==0&&
    File.GetUnixFileMode(dir)==(UnixFileMode.UserRead|UnixFileMode.UserWrite|UnixFileMode.UserExecute)&&
    !Directory.Exists(Path.Combine(dir,"world")),"exact private generated source directory");
// Do not start a long natural timer close to the real source 06:00 boundary.
Need(Day()==DateOnly.FromDateTime(DateTimeOffset.UtcNow.AddMinutes(40).ToOffset(TimeSpan.FromHours(8)).DateTime.AddHours(-6)).DayNumber,
    "actual source same-day minimum remaining forty minutes");
var config=new AppConfig();CharStore.InitializeMySql(config);
var log=new FileLog(Path.Combine(dir,"log"));var store=new CharStore(config,log,Path.Combine(dir,"world"));
Need(store.Counts()==(0,0)&&store.CreateAccount(owner,password),"fresh original account");
byte grow=CharStore.NormalizeCareer(2,1);
Need(grow==1&&SkillBranches.HasBranch(2,grow),"ordinary original creation branch");
var role=store.CreateCharacter(owner,"水果在线证",2,0,grow)??throw new InvalidOperationException("Original ordinary creation denied");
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
const ushort ControlEvent=2347;const ushort MachineEvent=322;
Need(!initial.MasterEnabled&&!initial.Events.Single(e=>e.Id==ControlEvent).Enabled,"original factory master and machine control closed");
Need(!game.Activities.VisibleEventIds().Contains(MachineEvent),"source machine alias closed");
Need(OnlineWelfare03.Boxes.All(id=>GiftCatalog.Contains(id))&&OnlineWelfare03.Boxes.Length==4&&OnlineWelfare03.Boxes[0]==490008930&&OnlineWelfare03.Step==1_800_000,"actual public original fruit gift catalogue and thirty-minute threshold");
Encoding.RegisterProvider(CodePagesEncodingProvider.Instance);
var gameLoop=game.RunAsync(listener,stop.Token);
var online=(ConcurrentDictionary<int,GameSession>)typeof(GameServer).GetField("_online",Private)!.GetValue(game)!;
static ushort Op(byte[] f)=>BinaryPrimitives.ReadUInt16LittleEndian(f.AsSpan(1));
static bool Key(byte[] f,byte c,ushort op)=>f[0]==c&&Op(f)==op;
void Same(JsonNode before,JsonNode after)=>Need(JsonNode.DeepEquals(before,after),"exact no player or document write");
GameSession Current(){
    Need(online.Count==1&&online.TryGetValue(role.Id,out _),"only one original generated online owner");
    var actor=online[role.Id];
    Need(actor.Account==owner&&actor.Selected?.Id==role.Id&&actor.Authed&&actor.Phase=="Town"&&actor.IsLoopback,"actual current same owner");
    return actor;
}
async Task<Peer> Connect(){var peer=new Peer();await peer.Client.ConnectAsync((IPEndPoint)listener.LocalEndpoint);using var timeout=new CancellationTokenSource(TimeSpan.FromSeconds(20));if(!Key(await peer.Read(timeout.Token),1,1))throw new InvalidOperationException("Original connection greeting required");return peer;}
async Task<Peer> Authenticate(string label){
    Console.WriteLine("CSHARP_FRUIT_WELFARE_STAGE:"+label);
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

int Day()=>DateOnly.FromDateTime(DateTimeOffset.UtcNow.ToOffset(TimeSpan.FromHours(8)).DateTime.AddHours(-6)).DayNumber;
void NoFruit(GameSession actor){
    var selected=actor.Selected??throw new InvalidOperationException("Actual current original role required");
    Need(!CharStore.GetInventory(selected).Any(item=>SummerFruit.Goods(item.ItemId)),
        "genuine original ordinary owner holds no fruit, fruit box, or juice");
}
void NoWelfareOrMail(JsonNode image){
    var doc=image["Documents"]!.AsArray().SingleOrDefault(x=>x!["Key"]!.GetValue<string>()=="auction-mailbox");
    if(doc is null)return;
    var market=JsonNode.Parse(doc["Raw"]!.GetValue<string>())!;
    Need(market["Mails"]!.AsArray().Count==0,"no actual source mail or fruit delivery");
    var owned=market["Festivals"]?[owner];
    if(owned is null)return;
    Need((owned["WelfareTime"]?["Through"]?.GetValue<long>()??0)==0&&
         (owned["WelfareTime"]?["TotalMs"]?.GetValue<long>()??0)==0&&
         (owned["FruitTime03"]?["Elapsed"]?.GetValue<long>()??0)==0&&
         (owned["FruitTime03"]?["Sent"]?.GetValue<int>()??0)==0,
         "no source online time or delivery committed in this short closed-controlled test");
}
async Task SelectAndReady(Peer peer,int day,bool delivered=false){
    Console.WriteLine("CSHARP_FRUIT_WELFARE_STAGE:closed-entry");
    var select=await peer.Exchange(4,[0,0]);
    Need(select.Any(f=>Key(f,1,4)&&f[16]==1)&&select.Any(f=>Key(f,0,1)),"actual original own selection");
    var actor=Current();
    Need(actor.EntryQuestSyncPending&&!actor.ChannelReconnect&&!actor.ChannelEntryAreaPending,"actual Town entry before ready");
    var before=Capture();if(!delivered)NoWelfareOrMail(before);
    var ready=await peer.Exchange(1715,new byte[16]);actor=Current();
    Need(ready.Any(f=>Key(f,1,1715)&&f[16]==1)&&actor.BackpackInitSent&&!actor.EntryQuestSyncPending,"real Town ready completed");
    Need(Day()==day,"same actual source day");
    NoFruit(actor);Same(before,Capture());
}
void Configure(bool enabled,int day){
    Console.WriteLine("CSHARP_FRUIT_WELFARE_STAGE:"+(enabled?"operator-enable":"operator-close"));
    var before=Capture();var prior=game.Activities.Read();
    var original=prior.Events.Single(e=>e.Id==ControlEvent);
    var updated=game.Activities.Update(prior.Revision,enabled,
        prior.Events.Select(e=>e with{Enabled=enabled&&e.Id==ControlEvent}).ToArray());
    var entry=updated.Events.Single(e=>e.Id==ControlEvent);
    Need(updated.Revision==prior.Revision+1&&updated.MasterEnabled==enabled&&entry.Enabled==enabled&&
        entry.StartUtc==original.StartUtc&&entry.EndUtc==original.EndUtc&&
        updated.Events.Where(e=>e.Enabled).All(e=>e.Id==ControlEvent)&&
        updated.Events.Any(e=>e.Id==2403&&!e.Enabled)&&!updated.Events.Any(e=>e.Id==MachineEvent&&e.Enabled),
        "exact source isolated old control, no separately enabled machine");
    var ids=game.Activities.VisibleEventIds();
    Need(OnlineWelfare03.MachineAvailable(updated,DateTimeOffset.UtcNow)==enabled&&
        ids.Contains(MachineEvent)==enabled&&!ids.Contains(ControlEvent)&&
        OnlineWelfare03.Boxes.All(id=>GiftCatalog.Contains(id))&&GiftCatalog.Contains(490008900),
        "actual source machine available from public catalog and exact alias");
    Need(Day()==day,"same actual source service day");Same(before,Capture());
}
async Task Pulse(Peer peer,string stage,bool changed,int day,bool delivered=false){
    Console.WriteLine("CSHARP_FRUIT_WELFARE_STAGE:"+stage);
    var before=Capture();var actor=Current();
    var frames=await peer.Exchange(1715,new byte[16]);
    Need(frames.Any(f=>Key(f,1,1715)&&f[16]==1)&&ReferenceEquals(Current(),actor)&&actor.BackpackInitSent&&!actor.EntryQuestSyncPending,"same actual current ready owner");
    var visibility=frames.Where(f=>Key(f,0,108)).ToArray();
    Need(visibility.Length==(changed?1:0),"actual source activity visibility pulse");
    if(changed){
        Need(visibility[0][15]!=0,"actual original compressed N108");
        using var compressed=new MemoryStream(visibility[0],16,visibility[0].Length-16);
        using var decoder=new ZLibStream(compressed,CompressionMode.Decompress);
        using var raw=new MemoryStream();decoder.CopyTo(raw);
        Need(raw.ToArray().SequenceEqual(game.Activities.VisibilityPacket()),"exact actual alias list");
    }
    Need(!frames.Any(f=>Key(f,0,14)||Key(f,0,99)||Key(f,1,680)||Key(f,1,681)),"no fruit, mail, or craft output");
    Need(Day()==day,"same actual service day");NoFruit(actor);Same(before,Capture());if(!delivered)NoWelfareOrMail(before);
}
byte[] Feedback(string message,byte kind){
    var raw=Encoding.GetEncoding(54936).GetBytes(message);
    return [kind,..BitConverter.GetBytes(raw.Length),..raw];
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

JsonNode? AuctionDoc(JsonNode image)=>image["Documents"]!.AsArray().SingleOrDefault(x=>x!["Key"]!.GetValue<string>()=="auction-mailbox");
long Number(JsonNode value,string key)=>value[key]!.GetValue<long>();
void NoOtherPhysical(JsonNode before,JsonNode after){
    foreach(var key in new[]{"Revision","Globals","Accounts","Characters"})Same(before[key]!,after[key]!);
    var a=before["Documents"]!.AsArray().Where(x=>x!["Key"]!.GetValue<string>()!="auction-mailbox").ToArray();
    var b=after["Documents"]!.AsArray().Where(x=>x!["Key"]!.GetValue<string>()!="auction-mailbox").ToArray();
    Need(a.Length==b.Length&&a.Zip(b).All(pair=>JsonNode.DeepEquals(pair.First,pair.Second)),"no other physical document");
}
async Task<(JsonNode Market,JsonNode Festival)> ReadActualDefault(){
    // Read actual original cache/default only to build an expected
    // comparison image. Never assign any original runtime or SQL value.
    var task=(Task)typeof(GameServer).GetMethod("EnsureAuctionStateAsync",Private)!.Invoke(game,null)!;
    await task;
    var market=task.GetType().GetProperty("Result")!.GetValue(task)??throw new InvalidOperationException("Actual original market read");
    var result=JsonSerializer.SerializeToNode(market,market.GetType())!;
    Need(result["Festivals"]!.AsObject().Count==0&&result["Mails"]!.AsArray().Count==0,"actual original fresh owner no festival or mail history");
    var method=typeof(GameServer).GetMethod("ReadFestival",BindingFlags.Static|BindingFlags.NonPublic)!;
    var book=method.Invoke(null,new[]{market,(object)owner})!;
    var festival=JsonSerializer.SerializeToNode(book,book.GetType())!;
    Need(JsonNode.DeepEquals(festival["WelfareTime"],JsonNode.Parse("""{"Through":0,"TotalMs":0,"Day":-1,"TodayMs":0}"""))&&
        JsonNode.DeepEquals(festival["FruitTime03"],JsonNode.Parse("""{"Day":-1,"Elapsed":0,"Sent":0,"Recipients":null}""")),
        "exact original default online fruit time and no receipt");
    return (result,festival);
}
GameServer.FestivalSample OwnSample(int day,long revision){
    var actor=Current();
    Need(actor.BackpackInitSent&&!actor.EntryQuestSyncPending&&actor.Town==38&&actor.Area==1&&
        Day()==day&&game.Activities.Read().Revision==revision&&OnlineWelfare03.MachineAvailable(game.Activities.Read(),DateTimeOffset.UtcNow),
        "actual current own ordinary ready source with immutable isolated timer profile");
    NoFruit(actor);
    var sample=actor.FestivalSample??throw new InvalidOperationException("Actual source natural timing sample required");
    Need(sample.Account==owner&&sample.Character==role.Id&&sample.Revision==revision&&sample.Fruit&&!sample.Explore&&!sample.Honey,
        "exact actual own source sample only");
    return sample;
}
void VerifyFirstFruitMail(JsonNode mail,ulong id,DateTimeOffset began,DateTimeOffset ended){
    const long itemId=490008930;
    Need(mail["Id"]!.GetValue<ulong>()==id&&mail["ToCharId"]!.GetValue<int>()==role.Id&&
        mail["ToAccount"]!.GetValue<string>()==owner&&mail["FruitBox"]!.GetValue<int>()==itemId&&
        mail["Sender"]!.GetValue<string>()=="卡妮娜"&&mail["Title"]!.GetValue<string>()=="在线福利 · 30分钟"&&
        mail["Body"]!.GetValue<string>()=="消暑果汁机 · 今天已累计在线 30 分钟，附件为突变草莓礼盒 ×1。请收取后在消耗品栏打开。"&&
        Number(mail,"Gold")==0&&Number(mail,"Cera")==0&&!mail["Read"]!.GetValue<bool>()&&!mail["Claimed"]!.GetValue<bool>()&&
        !mail["GoldClaimed"]!.GetValue<bool>()&&!mail["Saved"]!.GetValue<bool>(),"exact actual original current own unclaimed first welfare box mail");
    Need(mail.AsObject().Select(x=>x.Key).OrderBy(x=>x).SequenceEqual(
        new[]{"FruitBox","OnlineProof","Id","ToCharId","ToAccount","Sender","Title","Body","Gold","Cera","Items","CreatedAt","ExpiresAt","Read","Claimed","GoldClaimed","Saved"}.OrderBy(x=>x)),"exact source mail field set");
    long created=Number(mail,"CreatedAt"),expiryBase=Number(mail,"ExpiresAt")-30*86400;
    Need(created>=began.ToUnixTimeSeconds()&&created<=ended.ToUnixTimeSeconds()&&expiryBase>=created&&expiryBase<=ended.ToUnixTimeSeconds(),"actual source mail wall time and expiry");
    var proof=mail["OnlineProof"]!;
    Need(proof["Event"]!.GetValue<int>()==ControlEvent&&proof["MailId"]!.GetValue<ulong>()==id&&
        Number(proof,"Created")==created&&proof["Character"]!.GetValue<int>()==role.Id&&
        proof["Account"]!.GetValue<string>()==owner&&Number(proof,"Item")==itemId&&Number(proof,"Quantity")==1&&
        proof.AsObject().Select(x=>x.Key).OrderBy(x=>x).SequenceEqual(new[]{"Event","MailId","Created","Character","Account","Item","Quantity"}.OrderBy(x=>x)),
        "exact original atomic online delivery proof for this owner only");
    Need(mail["Items"]!.AsArray().Count==1,"exactly one source earned attachment");
    var item=mail["Items"]![0]!;
    Need(Number(item,"ItemId")==itemId&&Number(item,"Count")==1&&!item["Claimed"]!.GetValue<bool>()&&
        item["Transfer"] is null&&item["GmGear"] is null&&
        item.AsObject().Select(x=>x.Key).OrderBy(x=>x).SequenceEqual(new[]{"RawItem","Transfer","ItemId","Count","Claimed"}.OrderBy(x=>x)),"one exact original unclaimed stackable attachment");
    var raw=Convert.FromBase64String(item["RawItem"]!.GetValue<string>());
    var expected=new byte[153];BinaryPrimitives.WriteUInt32LittleEndian(expected.AsSpan(2),checked((uint)itemId));
    BinaryPrimitives.WriteUInt32LittleEndian(expected.AsSpan(6),1);BinaryPrimitives.WriteUInt16LittleEndian(expected.AsSpan(11),45);
    Need(raw.AsSpan().SequenceEqual(expected),"exact original fresh stackable source mail attachment row");
}
void VerifyHeartbeat(byte[][] frames,bool mailed){
    var relevant=frames.Where(f=>Key(f,1,1715)||Key(f,0,99)||Key(f,0,488)).ToArray();
    Need(relevant.Length==(mailed?4:1)&&relevant.All(f=>f[15]==0)&&Key(relevant[0],1,1715)&&
        relevant[0].AsSpan(16).SequenceEqual(new byte[]{1,0,0,0,0}),"exact normal source heartbeat ACK and no unsolicited reward");
    if(mailed){
        string text=$"水果补给 · 在线 30 分钟，突变草莓礼盒 ×1 已寄至「{role.Name}」邮箱";
        Need(Key(relevant[1],0,99)&&relevant[1].AsSpan(16).SequenceEqual(new byte[]{1,0})&&
            Key(relevant[2],0,488)&&relevant[2].AsSpan(16).SequenceEqual(Feedback(text,2))&&
            Key(relevant[3],0,488)&&relevant[3].AsSpan(16).SequenceEqual(Feedback(text,3)),
            "exact original first natural online material own mail alarm and private feedback");
    }
    Need(!frames.Any(f=>Key(f,0,13)||Key(f,0,14)||Key(f,0,53)||Key(f,1,680)||Key(f,1,681)||Key(f,0,108)),
        "no bag wallet craft or generic new visibility during stable timer");
}
async Task DelayTo(GameServer.FestivalSample sample,long target,long max){
    long age=Environment.TickCount64-sample.Tick;
    Need(age>=0&&age<=max,"actual monotonic source timer bound");
    if(age<target)await Task.Delay(checked((int)(target-age)));
    age=Environment.TickCount64-sample.Tick;
    Need(age>=target&&age<=max,"actual elapsed untouched timer bound");
}
try{
    int day=Day();Need(day>0,"actual current source service day");
    Configure(false,day);JsonNode final;
    using(var peer=await Authenticate("closed-auth")){
        await SelectAndReady(peer,day);
        var closed=Capture();NoWelfareOrMail(closed);
        var expected=await ReadActualDefault();Same(closed,Capture());
        var now=DateTimeOffset.UtcNow;
        Need(Day()==day&&day==DateOnly.FromDateTime(now.AddMinutes(40).ToOffset(TimeSpan.FromHours(8)).DateTime.AddHours(-6)).DayNumber,
            "same actual natural service day with forty minute margin before activation");
        Configure(true,day);
        await Pulse(peer,"active-pulse",true,day);
        long revision=game.Activities.Read().Revision;
        var first=OwnSample(day,revision);
        var firstTick=first.Tick;var firstAt=first.At;
        long through=0,total=0;int credits=0;
        var prior=Capture();Same(closed,prior);
        int sent=0;
        Console.WriteLine("CSHARP_FRUIT_WELFARE_STAGE:natural-online");
        while(sent==0){
            var sample=OwnSample(day,revision);
            Need(Environment.TickCount64-firstTick<=1_950_000&&credits<32,"bounded actual thirty-minute source timer");
            // Normal real heartbeats while waiting, all below the 60-second
            // accounting threshold. No clock override or direct timer call.
            foreach(long early in new long[]{15_000,30_000,45_000}){
                await DelayTo(sample,early,early+5_000);
                var frames=await peer.Exchange(1715,new byte[16]);VerifyHeartbeat(frames,false);
                Need(ReferenceEquals(OwnSample(day,revision),sample)&&Environment.TickCount64-sample.Tick<60_000,
                    "actual pre-threshold source sample retained");
                Same(prior,Capture());
            }
            await DelayTo(sample,61_000,70_000);
            var before=DateTimeOffset.UtcNow;
            var credited=await peer.Exchange(1715,new byte[16]);
            var after=DateTimeOffset.UtcNow;
            var next=OwnSample(day,revision);
            Need(!ReferenceEquals(next,sample)&&next.Tick-sample.Tick>=60_000&&next.At>sample.At&&
                next.At>=before.ToUnixTimeMilliseconds()&&next.At<=after.ToUnixTimeMilliseconds(),
                "actual source minute sample committed at genuine heartbeat");
            long from=Math.Max(sample.At,next.At-(next.Tick-sample.Tick));
            long begin=Math.Max(through,from);
            Need(next.At>begin,"actual positive source natural interval");
            total=checked(total+next.At-begin);through=next.At;
            Need(total>0&&total<=next.Tick-firstTick&&total<=next.At-firstAt&&total<2*OnlineWelfare03.Step,
                "actual timer bounded by both natural clocks and first tier only");
            sent=(int)(total/OnlineWelfare03.Step);
            var durable=Capture();NoOtherPhysical(prior,durable);
            var oldDoc=AuctionDoc(prior);var newDoc=AuctionDoc(durable)??throw new InvalidOperationException("Actual source timer document commit missing");
            Need(Number(newDoc,"Revision")==(oldDoc is null?1:Number(oldDoc,"Revision")+1),"one actual minute/account document revision");
            expected.Festival["WelfareTime"]=new JsonObject{["Through"]=through,["TotalMs"]=total,["Day"]=day,["TodayMs"]=total};
            expected.Festival["FruitTime03"]=new JsonObject{["Day"]=day,["Elapsed"]=total,["Sent"]=sent,
                ["Recipients"]=sent==1?JsonSerializer.SerializeToNode(new[]{role.Id,0,0,0}):null};
            expected.Market["Festivals"]![owner]=expected.Festival.DeepClone();
            var actual=JsonNode.Parse(newDoc["Raw"]!.GetValue<string>())!;
            if(sent==1){
                Need(actual["Mails"]!.AsArray().Count==1,"one actual source natural material mail");
                var mail=actual["Mails"]![0]!;
                ulong id=expected.Market["NextId"]!.GetValue<ulong>();
                VerifyFirstFruitMail(mail,id,before,after);
                expected.Market["NextId"]=checked(id+1);
                expected.Market["Mails"]!.AsArray().Add(mail.DeepClone());
            }
            Need(JsonNode.DeepEquals(expected.Market,actual),"exact whole original owner timer and one source-earned mail only");
            VerifyHeartbeat(credited,sent==1);prior=durable;credits++;
        }
        Need(total>=OnlineWelfare03.Step&&Environment.TickCount64-firstTick>=OnlineWelfare03.Step&&
            DateTimeOffset.UtcNow.ToUnixTimeMilliseconds()-firstAt>=OnlineWelfare03.Step&&sent==1,"actual natural thirty-minute first original reward only");
        final=Capture();Same(prior,final);
        // Close immediately, before another normal write boundary. The
        // actual source closed pulse is read-only and C3 retires the sample.
        var retired=Current();var last=OwnSample(day,revision);
        Configure(false,day);await Pulse(peer,"reclosed-pulse",true,day,true);
        Need(Environment.TickCount64-last.Tick<60_000&&ReferenceEquals(retired.FestivalSample,last),
            "actual post-delivery source closes before another minute");
        Same(final,Capture());await Exit(peer);Same(final,Capture());
        Need(retired.FestivalSample is null,"actual normal exit retires source sample");
    }
    using(var fresh=await Authenticate("fresh-closed-auth")){
        await SelectAndReady(fresh,day,true);Same(final,Capture());
        await Pulse(fresh,"fresh-closed-pulse",false,day,true);Same(final,Capture());
        Need(Current().FestivalSample is null,"closed fresh owner has no timer or extra mail");
        await Exit(fresh);Same(final,Capture());
    }
    Need(online.Count==0&&Day()==day,"actual same service day owner retired");
    Console.WriteLine("CSHARP_A046_FRUIT_WELFARE_PASS real_auth=2 real_minutes30=1 minute_samples_exact=true own_first_box490008930=1 exact_online_proof=1 welfare_time_exact=1 fresh_closed_zero_extra=true no_other_physical_or_attachment_claim=true");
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

