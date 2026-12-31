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

// Original source only. Historical default mode: exactly one naturally
// earned online fruit box through real 2347 alias322, no attachment claim.
// Independent A045 source chain uses only actual naturally earned own box,
// real first recipe, actual own juice attachment and one normal source use.
// No fake clock, state import, seed or additional use/reward.
const BindingFlags Private=BindingFlags.Instance|BindingFlags.NonPublic;
const string Pin="fd72e69992bcdf9cf46257469944832420df8a28";
void Need(bool ok,string stage){if(!ok)throw new InvalidOperationException("Original natural fruit welfare invariant: "+stage);}
bool juiceChainOnly=args.Length==2&&args[1]=="--first-juice-use";
Need(juiceChainOnly&&Environment.GetEnvironmentVariable("SOURCE_COMMIT")==Pin,"exact source/private directory");
Need(Regex.IsMatch(Environment.GetEnvironmentVariable("RUST_COMMIT")??"","^[0-9a-f]{40}$"),"exact native reference");
string Env(string key)=>Environment.GetEnvironmentVariable(key)??throw new InvalidOperationException("Generated fixture required");
string connection=Env("CN100_MYSQL_CONNECTION"),dbUser=Env("RUST_AUTH_TEST_USER");
var options=new MySqlConnectionStringBuilder(connection);
Need(Regex.IsMatch(dbUser,"^audit_[0-9a-f]{12}$")&&options.Server=="127.0.0.1"&&options.Port==33360&&options.UserID==dbUser&&Regex.IsMatch(options.Database,"^dnf100_fruit_juice_use_source_[0-9]+$"),"isolated original MySQL");
var owner=Env("CN100_TEST_GAME_OWNER");var password=Env("CN100_TEST_GAME_PASSWORD");var mac=Env("CN100_TEST_GAME_MAC");
Need(Regex.IsMatch(owner,"^fixture_[0-9a-f]{12}$")&&Regex.IsMatch(password,"^[0-9a-f]{48}$")&&Regex.IsMatch(mac,"^[0-9a-f]{12}$"),"generated original owner");
var dir=Path.GetFullPath(args[0]);
if(!OperatingSystem.IsLinux())throw new PlatformNotSupportedException("Private generated source Linux fixture");
string temp=Env("RUNNER_TEMP");
Need(Path.IsPathFullyQualified(temp)&&temp==Path.GetFullPath(temp)&&Directory.Exists(temp)&&
    Path.IsPathFullyQualified(args[0])&&args[0]==dir&&Path.GetDirectoryName(dir)==temp&&
    Regex.IsMatch(Path.GetFileName(dir),"^fruit-juice-use-[A-Za-z0-9]{6}$")&&Directory.Exists(dir)&&
    (File.GetAttributes(temp)&FileAttributes.ReparsePoint)==0&&(File.GetAttributes(dir)&FileAttributes.ReparsePoint)==0&&
    File.GetUnixFileMode(dir)==(UnixFileMode.UserRead|UnixFileMode.UserWrite|UnixFileMode.UserExecute)&&
    !Directory.Exists(Path.Combine(dir,"world")),"exact private generated source directory");
// Do not start a long natural timer close to the real source 06:00 boundary.
Need(Day()==DateOnly.FromDateTime(DateTimeOffset.UtcNow.AddMinutes(45).ToOffset(TimeSpan.FromHours(8)).DateTime.AddHours(-6)).DayNumber,
    "actual source same-day natural timer margin");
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
void HeldFruit(GameSession actor,int count){
    var selected=actor.Selected??throw new InvalidOperationException("Actual current original role required");
    var goods=CharStore.GetInventory(selected).Where(item=>SummerFruit.Goods(item.ItemId)).ToArray();
    Need(count>0&&goods.Length==1&&goods[0].ItemId==490008888&&goods[0].Count==count,
         "actual own lawful held fruit only, no held box or juice");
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
async Task SelectAndReady(Peer peer,int day,bool delivered=false,int heldFruit=0){
    Console.WriteLine("CSHARP_FRUIT_WELFARE_STAGE:closed-entry");
    var select=await peer.Exchange(4,[0,0]);
    Need(select.Any(f=>Key(f,1,4)&&f[16]==1)&&select.Any(f=>Key(f,0,1)),"actual original own selection");
    var actor=Current();
    Need(actor.EntryQuestSyncPending&&!actor.ChannelReconnect&&!actor.ChannelEntryAreaPending,"actual Town entry before ready");
    var before=Capture();if(!delivered)NoWelfareOrMail(before);
    var ready=await peer.Exchange(1715,new byte[16]);actor=Current();
    Need(ready.Any(f=>Key(f,1,1715)&&f[16]==1)&&actor.BackpackInitSent&&!actor.EntryQuestSyncPending,"real Town ready completed");
    Need(Day()==day,"same actual source day");
    if(heldFruit==0)NoFruit(actor);else HeldFruit(actor,heldFruit);
    Same(before,Capture());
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
async Task Pulse(Peer peer,string stage,bool changed,int day,bool delivered=false,int heldFruit=0){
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
    Need(Day()==day,"same actual service day");if(heldFruit==0)NoFruit(actor);else HeldFruit(actor,heldFruit);
    Same(before,Capture());if(!delivered)NoWelfareOrMail(before);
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

// Separate optional A044 source proof. All inputs below are taken from
// the real current owner after the original naturally earned A046 mail.
// No direct inventory/document edits, clocks, source outcome injection,
// second juice claim, or regular-potion use.
JsonNode MailMarket(JsonNode image)=>JsonNode.Parse(AuctionDoc(image)!["Raw"]!.GetValue<string>())!;
long MailRevision(JsonNode image)=>Number(AuctionDoc(image)!,"Revision");
JsonNode RoleImage(JsonNode image){
    var rows=image["Characters"]!.AsArray();Need(rows.Count==1,"single genuine original own role");
    var row=JsonNode.Parse(rows[0]!.GetValue<string>())!;
    Need(row["Id"]!.GetValue<int>()==role.Id&&row["AccountId"]!.GetValue<string>()==owner,"actual current source own physical role");
    return row;
}
JsonNode StateImage(JsonNode image)=>JsonNode.Parse(RoleImage(image)["StateJson"]!.GetValue<string>())!;
void OtherDocuments(JsonNode before,JsonNode after){
    var a=before["Documents"]!.AsArray().Where(x=>x!["Key"]!.GetValue<string>()!="auction-mailbox").ToArray();
    var b=after["Documents"]!.AsArray().Where(x=>x!["Key"]!.GetValue<string>()!="auction-mailbox").ToArray();
    Need(a.Length==b.Length&&a.Zip(b).All(pair=>JsonNode.DeepEquals(pair.First,pair.Second)),"no other physical source document");
}
void RoleOnly(JsonNode before,JsonNode after,bool recipeReceipt=false){
    Need(Number(after,"Revision")==Number(before,"Revision")+1,"exact one original role/world commit");
    Same(before["Accounts"]!,after["Accounts"]!);
    if(recipeReceipt){
        // CommitAuctionChange(edit) first saves the pending document,
        // CommitAuctionEdits stores one matching roster receipt, then
        // SaveAuctionState flattens the document. No other globals may change.
        var oldGlobals=JsonNode.Parse(before["Globals"]!.GetValue<string>())!;
        var newGlobals=JsonNode.Parse(after["Globals"]!.GetValue<string>())!;
        Guid oldKey=Guid.ParseExact(oldGlobals["LatestAuctionChange"]!.GetValue<string>(),"D");
        Guid newKey=Guid.ParseExact(newGlobals["LatestAuctionChange"]!.GetValue<string>(),"D");
        Need(newKey!=Guid.Empty&&newKey!=oldKey&&store.HasAuctionReceipt(newKey)&&!store.HasAuctionReceipt(oldKey),
            "exact new original roster auction receipt");
        oldGlobals["LatestAuctionChange"]=newGlobals["LatestAuctionChange"]!.DeepClone();
        Same(oldGlobals,newGlobals);
    }
    else Same(before["Globals"]!,after["Globals"]!);
    var old=RoleImage(before);var current=RoleImage(after);
    old["StateJson"]=current["StateJson"]!.DeepClone();Same(old,current);OtherDocuments(before,after);
}
byte[] AckBody(byte[][] frames,ushort op){
    var rows=frames.Where(f=>Key(f,1,op)).ToArray();
    Need(rows.Length==1&&rows[0][15]==0,"one exact original uncompressed ACK");
    return rows[0].AsSpan(16).ToArray();
}
byte[] ClaimRequest(ulong claim)=>[..BitConverter.GetBytes(1u),..BitConverter.GetBytes(claim)];
byte[] ClaimAck(ulong claim,ulong mail)=>[1,..BitConverter.GetBytes(1u),..BitConverter.GetBytes(mail),..BitConverter.GetBytes(claim),0,0,0,0];
byte[] OpenBox(ushort slot)=>[..BitConverter.GetBytes(slot),..BitConverter.GetBytes(1u)];
void BeforeNextMinute(GameServer.FestivalSample sample,int day,long revision){
    var actor=Current();long age=Environment.TickCount64-sample.Tick;
    long wall=DateTimeOffset.UtcNow.ToUnixTimeMilliseconds()-sample.At;
    Need(ReferenceEquals(actor.FestivalSample,sample)&&age>=0&&age<45_000&&wall>=0&&wall<45_000&&
         Day()==day&&game.Activities.Read().Revision==revision&&
         OnlineWelfare03.MachineAvailable(game.Activities.Read(),DateTimeOffset.UtcNow)&&
         actor.BackpackInitSent&&!actor.EntryQuestSyncPending&&actor.Town==38&&actor.Area==1,
         "actual uninterrupted source current owner before next natural minute");
}
(ulong Claim,ulong Mail) VisibleFruitBox(byte[][] frames,JsonNode earned,long started,long ended){
    var rows=frames.Where(f=>Key(f,0,97)).ToArray();
    Need(rows.Length==1&&rows[0][15] is 0 or 1,"actual one current source mailbox view");
    var decoded=rows[0][15]==1?Wire.ZlibDecompress(rows[0][16..]):rows[0][16..];
    using var stream=new MemoryStream(decoded);using var reader=new BinaryReader(stream);
    Need(reader.ReadByte()==1&&reader.ReadByte()==0,"one actual visible own attachment");
    ulong claim=reader.ReadUInt64();Need(reader.ReadUInt32()==0,"ordinary source mailbox item");
    int length=reader.ReadInt32();Need(length is >=0 and <=29,"bounded actual visible sender");
    Need(Encoding.GetEncoding(54936).GetString(reader.ReadBytes(length))=="卡妮娜"&&reader.ReadUInt32()==0&&
         reader.ReadUInt32()==490008930,"actual original natural fruit box visible");
    var summary=reader.ReadBytes(16);var raw=reader.ReadBytes(153);
    Need(summary.Length==16&&raw.Length==153&&raw.AsSpan().SequenceEqual(Convert.FromBase64String(earned["Items"]![0]!["RawItem"]!.GetValue<string>())),
         "exact actual earned source attachment row");
    long remaining=reader.ReadUInt32();long expires=Number(earned,"ExpiresAt");
    Need(remaining>0&&remaining>=expires-ended&&remaining<=expires-started,"actual source remaining time");
    ulong mail=reader.ReadUInt64();Need(mail==(ulong)Number(earned,"Id")&&claim==mail*1000+1&&reader.ReadByte()==0,"actual own attachment id");
    return (claim,mail);
}
void BagChange(CharRow before,CharRow after,long removed,long added,long addedCount){
    var old=CharStore.GetInventory(before).OrderBy(x=>x.Slot).ToArray();
    var next=CharStore.GetInventory(after).OrderBy(x=>x.Slot).ToArray();
    if(removed!=0)Need(old.Count(x=>x.ItemId==removed&&x.Count==1)==1&&!next.Any(x=>x.ItemId==removed),"exact one actual held box debit");
    Need(!old.Any(x=>x.ItemId==added)&&next.Count(x=>x.ItemId==added&&x.Count==addedCount)==1,"exact one actual source result stack");
    Need(old.Where(x=>x.ItemId!=removed).SequenceEqual(next.Where(x=>x.ItemId!=added)),"all other actual bag entries unchanged");
}
async Task<(JsonNode Physical,long BoxReady)> ClaimAndMakeFirstJuice(Peer peer,JsonNode natural,int day,long revision,GameServer.FestivalSample sample){
    const long box=490008930,fruit=490008888,drink=490008891;
    BeforeNextMinute(sample,day,revision);NoFruit(Current());
    var original=Current().Selected!;var earned=MailMarket(natural);
    Need(earned["Mails"]!.AsArray().Count==1,"one actual natural source letter only");
    var mail=earned["Mails"]![0]!;
    Need(Number(mail,"FruitBox")==box&&mail["OnlineProof"]!=null&&!mail["Claimed"]!.GetValue<bool>(),"actual already verified natural box mail");
    Console.WriteLine("CSHARP_A044_JUICE_STAGE:visible-earned-box");
    long visibleStart=DateTimeOffset.UtcNow.ToUnixTimeSeconds();
    var opened=await peer.Exchange(96,[]);
    long visibleEnd=DateTimeOffset.UtcNow.ToUnixTimeSeconds();
    Need(AckBody(opened,96).SequenceEqual(new byte[]{1,0,0}),"actual original mailbox read");
    var visible=VisibleFruitBox(opened,mail,visibleStart,visibleEnd);Same(natural,Capture());
    BeforeNextMinute(sample,day,revision);
    Console.WriteLine("CSHARP_A044_JUICE_STAGE:actual-own-box-attachment");
    var received=await peer.Exchange(95,ClaimRequest(visible.Claim));
    Need(AckBody(received,95).SequenceEqual(ClaimAck(visible.Claim,visible.Mail)),"actual original own earned fruit attachment");
    var heldRole=Current().Selected!;var held=Capture();
    RoleOnly(natural,held);BagChange(original,heldRole,0,box,1);
    var beforeState=StateImage(natural);var heldState=StateImage(held);
    Need(beforeState["mail_receipts"]==null||beforeState["mail_receipts"]!.AsObject().Count==0,"no prior attachment receipt");
    beforeState["inventory"]=heldState["inventory"]!.DeepClone();
    beforeState["mail_receipts"]=new JsonObject{[$"{visible.Mail}/{Number(mail,"CreatedAt")}/0"]=Number(mail,"ExpiresAt")};
    Same(beforeState,heldState);
    var heldExpected=earned.DeepClone();
    heldExpected["Mails"]![0]!["Read"]=true;heldExpected["Mails"]![0]!["Claimed"]=true;
    heldExpected["Mails"]![0]!["Items"]![0]!["Claimed"]=true;
    Same(heldExpected,MailMarket(held));Need(MailRevision(held)==MailRevision(natural)+1,"one source header commit");
    BeforeNextMinute(sample,day,revision);
    var duplicate=await peer.Exchange(95,ClaimRequest(visible.Claim));
    Need(AckBody(duplicate,95).SequenceEqual(new byte[]{1,0,0,0,0}),"actual duplicate attachment no further grant");Same(held,Capture());
    var boxRow=CharStore.GetInventory(heldRole).Single(i=>i.ItemId==box&&i.Count==1);
    // Original ReceiveMail uses PlaceInBag(...quickFirst:true) for
    // category65 supplies. Independently derive the first available
    // quickbar cell from the real pre-claim row, including source locks.
    var priorSlots=CharStore.GetInventory(original).Select(i=>i.Slot).ToHashSet();
    var priorLocks=JsonNode.Parse(original.StateJson)!.AsObject();
    foreach(int candidate in Enumerable.Range(3,6))
        if(new[]{"equipment_lock","inventory_locks","sort_lock"}.Any(name=>
            priorLocks[name]!=null&&(priorLocks[name] is not JsonObject map||map.ContainsKey(candidate.ToString()))))
            priorSlots.Add(candidate);
    int firstQuick=CharStore.FirstFreeSlot(priorSlots,3,8);
    Need(CharStore.CategoryRange(box).Start==65&&firstQuick>=3&&firstQuick<=8&&
        boxRow.Slot==firstQuick&&CharStore.AllowedBagPosition(heldRole,box,boxRow.Slot),
        "actual held original first free unlocked consumable quickbar slot");
    ushort slot=checked((ushort)boxRow.Slot);
    BeforeNextMinute(sample,day,revision);
    Console.WriteLine("CSHARP_A044_JUICE_STAGE:actual-owned-deterministic-fruit-box");
    var giftActor=Current();Need(giftActor.PotionReadyAt.Count==0,"actual prior gift timers empty");
    long giftBefore=Environment.TickCount64;
    var gift=await peer.Exchange(160,OpenBox(slot));var giftAck=AckBody(gift,160);
    long giftAfter=Environment.TickCount64;
    Need(giftAck.Length==28&&giftAck[0]==1&&giftAck[1]==0&&BitConverter.ToUInt32(giftAck,2)==box&&
         BitConverter.ToUInt16(giftAck,6)==slot&&BitConverter.ToUInt32(giftAck,8)==1&&BitConverter.ToUInt32(giftAck,12)==0&&
         BitConverter.ToUInt16(giftAck,16)==1&&BitConverter.ToUInt32(giftAck,18)==fruit&&
         BitConverter.ToUInt32(giftAck,22)==10&&giftAck[26]==0&&giftAck[27]==1,"actual original fixed fruit gift result");
    bool hasBoxTimer=giftActor.PotionReadyAt.TryGetValue(checked(-(int)box),out long boxReady);
    Need(ReferenceEquals(Current(),giftActor)&&giftActor.PotionReadyAt.Count==1&&hasBoxTimer&&boxReady>=giftBefore+1000&&boxReady<=giftAfter+1000,"actual original gift box one-second private cooldown");
    var fruitRole=Current().Selected!;var fruitImage=Capture();RoleOnly(held,fruitImage);
    Same(held["Documents"]!,fruitImage["Documents"]!);BagChange(heldRole,fruitRole,box,fruit,10);HeldFruit(Current(),10);
    // Passive original state serializer from the independently observed
    // real result, not a gift draw, inventory write or test grant.
    var observedPlan=new GiftCatalog.Plan(slot,box,CharStore.GetInventory(fruitRole),CharStore.GetAvatarInventory(heldRole),
       [new GiftCatalog.Reward(fruit,10,"stackable")],[]){Pets=PetInventory.Read(heldRole)};
    Need(CharStore.GetAvatarInventory(heldRole).SequenceEqual(CharStore.GetAvatarInventory(fruitRole))&&
         PetInventory.Read(heldRole).SequenceEqual(PetInventory.Read(fruitRole)),"no avatar/pet grant");
    Same(JsonNode.Parse(CharStore.PreviewGift(heldRole,observedPlan).StateJson)!,JsonNode.Parse(fruitRole.StateJson)!);
    BeforeNextMinute(sample,day,revision);
    Console.WriteLine("CSHARP_A044_JUICE_STAGE:actual-first-juice-recipe");
    byte[] request=new[]{322,30,1,0}.SelectMany(value=>BitConverter.GetBytes(value)).ToArray();
    long began=DateTimeOffset.UtcNow.ToUnixTimeSeconds();
    var made=await peer.Exchange(680,request);
    long ended=DateTimeOffset.UtcNow.ToUnixTimeSeconds();
    var expectedAck=new byte[45];expectedAck[0]=1;
    BitConverter.GetBytes(322).CopyTo(expectedAck,1);BitConverter.GetBytes((int)drink).CopyTo(expectedAck,5);
    BitConverter.GetBytes(1).CopyTo(expectedAck,9);BitConverter.GetBytes(-1).CopyTo(expectedAck,13);
    Need(AckBody(made,680).SequenceEqual(expectedAck),"exact original fixed recipe successful ACK");
    byte[] note=Encoding.GetEncoding(54936).GetBytes("消暑果汁机 · 已用水果 ×3，成品 ×1 已寄到邮箱。");
    int preceding=Array.FindIndex(made,f=>Key(f,1,680));
    foreach(byte mode in new byte[]{2,3}){
        byte[] expectedFeedback=[mode,..BitConverter.GetBytes(note.Length),..note];
        var exact=Enumerable.Range(0,made.Length).Where(i=>Key(made[i],0,488)&&made[i][15]==0&&made[i].AsSpan(16).SequenceEqual(expectedFeedback)).ToArray();
        Need(exact.Length==1&&exact[0]>preceding,"actual exact ordered source private recipe feedback");
        preceding=exact[0];
    }
    var afterRole=Current().Selected!;var after=Capture();RoleOnly(fruitImage,after,recipeReceipt:true);HeldFruit(Current(),7);
    var oldBag=CharStore.GetInventory(fruitRole).OrderBy(i=>i.Slot).ToArray();
    var newBag=CharStore.GetInventory(afterRole).OrderBy(i=>i.Slot).ToArray();
    var originalFruit=oldBag.Single(i=>i.ItemId==fruit);var remainingFruit=newBag.Single(i=>i.ItemId==fruit);
    Need(originalFruit.Count==10&&remainingFruit.Count==7&&originalFruit.Slot==remainingFruit.Slot&&
         oldBag.Where(i=>i.ItemId!=fruit).SequenceEqual(newBag.Where(i=>i.ItemId!=fruit)),
         "actual exactly three legally held fruit consumed, other bag unchanged");
    var expectedState=StateImage(fruitImage);var finalState=StateImage(after);
    expectedState["inventory"]=finalState["inventory"]!.DeepClone();Same(expectedState,finalState);
    var expectedMarket=MailMarket(fruitImage);var actualMarket=MailMarket(after);
    Need(actualMarket["Mails"]!.AsArray().Count==2&&Number(expectedMarket,"NextId")==2&&MailRevision(after)==MailRevision(fruitImage)+2&&
         expectedMarket["Pending"]==null&&actualMarket["Pending"]==null,
         "exact original pending and flattened recipe document commits and one new own mail");
    var juice=actualMarket["Mails"]![1]!;
    long created=Number(juice,"CreatedAt"),expiryBase=Number(juice,"ExpiresAt")-30*86400;
    Need(created>=began&&created<=ended&&expiryBase>=created&&expiryBase<=ended,"actual source creation/expiry");
    var freshMail=JsonNode.Parse(JsonSerializer.Serialize(new{
        Id=2,ToCharId=role.Id,ToAccount=owner,Sender="卡妮娜",Title="消暑果汁",Body="果汁已经榨好啦，请收取。",
        Gold=0,Cera=0,Items=new[]{new{RawItem=(string?)null,Transfer=(object?)null,ItemId=drink,Count=1,Claimed=false}},
        CreatedAt=created,ExpiresAt=expiryBase+30*86400,Read=false,Claimed=false,GoldClaimed=false,Saved=false
    }))!;
    Same(freshMail,juice);
    expectedMarket["NextId"]=3;expectedMarket["Mails"]!.AsArray().Add(freshMail.DeepClone());
    Same(expectedMarket,actualMarket);BeforeNextMinute(sample,day,revision);
    return (after,boxReady);
}

// A045 follows the original fully verified first recipe with only its
// real current own second attachment and ordinary alive-Town consumption.
// No direct timer/state assignment or imported prior disposable database.
(ulong Claim,ulong Mail) VisibleJuice(byte[][] frames,JsonNode earned,long started,long ended){
    var rows=frames.Where(f=>Key(f,0,97)).ToArray();
    Need(rows.Length==1&&rows[0][15] is 0 or 1,"one actual current original juice mailbox view");
    var decoded=rows[0][15]==1?Wire.ZlibDecompress(rows[0][16..]):rows[0][16..];
    using var stream=new MemoryStream(decoded);using var reader=new BinaryReader(stream);
    Need(reader.ReadByte()==1&&reader.ReadByte()==0,"only actual unclaimed own juice attachment visible");
    ulong claim=reader.ReadUInt64();Need(reader.ReadUInt32()==0,"source system sender");
    int length=reader.ReadInt32();Need(length is >=0 and <=29,"bounded source sender");
    Need(Encoding.GetEncoding(54936).GetString(reader.ReadBytes(length))=="卡妮娜"&&reader.ReadUInt32()==0&&
         reader.ReadUInt32()==490008891,"actual original source crafted juice visibly available");
    byte[] expectedSummary=new byte[16];expectedSummary[0]=1;
    BinaryPrimitives.WriteUInt32LittleEndian(expectedSummary.AsSpan(1),1);
    BinaryPrimitives.WriteUInt16LittleEndian(expectedSummary.AsSpan(5),45);
    byte[] expectedRow=new byte[153];
    BinaryPrimitives.WriteUInt32LittleEndian(expectedRow.AsSpan(2),490008891);
    BinaryPrimitives.WriteUInt32LittleEndian(expectedRow.AsSpan(6),1);
    BinaryPrimitives.WriteUInt16LittleEndian(expectedRow.AsSpan(11),45);
    Need(earned["Items"]![0]!["RawItem"]==null&&reader.ReadBytes(16).SequenceEqual(expectedSummary)&&
        reader.ReadBytes(153).SequenceEqual(expectedRow),"exact source generated plain juice mail row and summary");
    long remaining=reader.ReadUInt32();long expires=Number(earned,"ExpiresAt");
    Need(remaining>0&&remaining>=expires-ended&&remaining<=expires-started,"actual source juice remaining lifetime");
    ulong mail=reader.ReadUInt64();Need(mail==(ulong)Number(earned,"Id")&&claim==mail*1000+1&&reader.ReadByte()==0,
        "actual genuine current own crafted juice claim identifier");
    Need(reader.ReadUInt16()==0&&reader.ReadUInt16()==2,"both actual prior and juice mail headers remain");
    return (claim,mail);
}
byte[] UseRequest(ushort slot,uint item)=>[..BitConverter.GetBytes(slot),0,0,0,0,0,..BitConverter.GetBytes(item),0,0,0,0];
void ExactUseDenial(byte[][] frames,byte[] request){
    Need(AckBody(frames,44).SequenceEqual(new byte[]{0,20,0}.Concat(request.AsSpan(2,9).ToArray())),
        "exact original C44 Fail20 request echo");
    Need(!frames.Any(f=>f[0]==0&&Op(f) is 13 or 14 or 53 or 99 or 488 or 561),
        "source denied use emits no inventory or reward mutation");
}
async Task<JsonNode> ClaimAndUseFirstJuice(Peer peer,JsonNode made,long boxReady,int day,long revision,GameServer.FestivalSample sample){
    const long fruit=490008888,drink=490008891;
    BeforeNextMinute(sample,day,revision);HeldFruit(Current(),7);
    var market=MailMarket(made);var mail=market["Mails"]![1]!;
    Need(market["Mails"]!.AsArray().Count==2&&market["Mails"]![0]!["Claimed"]!.GetValue<bool>()&&
         Number(mail,"Id")==2&&Number(mail["Items"]![0]!,"ItemId")==drink&&
         Number(mail["Items"]![0]!,"Count")==1&&!mail["Claimed"]!.GetValue<bool>(),
         "only own actual first source recipe juice available");
    var beforeRole=Current().Selected!;
    Console.WriteLine("CSHARP_A045_JUICE_USE_STAGE:visible-own-juice");
    long from=DateTimeOffset.UtcNow.ToUnixTimeSeconds();
    var view=await peer.Exchange(96,[]);
    long to=DateTimeOffset.UtcNow.ToUnixTimeSeconds();
    Need(AckBody(view,96).SequenceEqual(new byte[]{1,0,0}),"actual original mailbox read");
    var visible=VisibleJuice(view,mail,from,to);Same(made,Capture());
    // Actual first free unlocked category65 quickbar before the original
    // standard C95, same proven source allocator as the real fruit box.
    var priorSlots=CharStore.GetInventory(beforeRole).Select(i=>i.Slot).ToHashSet();
    var priorLocks=JsonNode.Parse(beforeRole.StateJson)!.AsObject();
    foreach(int candidate in Enumerable.Range(3,6))
        if(new[]{"equipment_lock","inventory_locks","sort_lock"}.Any(name=>
            priorLocks[name]!=null&&(priorLocks[name] is not JsonObject locks||locks.ContainsKey(candidate.ToString()))))
            priorSlots.Add(candidate);
    int firstQuick=CharStore.FirstFreeSlot(priorSlots,3,8);
    Need(CharStore.CategoryRange(drink).Start==65&&firstQuick is >=3 and <=8,"actual original available consumable quickbar");
    BeforeNextMinute(sample,day,revision);
    Console.WriteLine("CSHARP_A045_JUICE_USE_STAGE:actual-own-juice-attachment");
    var claim=await peer.Exchange(95,ClaimRequest(visible.Claim));
    Need(AckBody(claim,95).SequenceEqual(ClaimAck(visible.Claim,visible.Mail)),"actual original own crafted juice attachment claimed");
    var heldRole=Current().Selected!;var held=Capture();
    RoleOnly(made,held);BagChange(beforeRole,heldRole,0,drink,1);
    var heldDrink=CharStore.GetInventory(heldRole).Single(x=>x.ItemId==drink&&x.Count==1);
    Need(heldDrink.Slot==firstQuick&&CharStore.AllowedBagPosition(heldRole,drink,heldDrink.Slot)&&
        !CharStore.LockedInBag(heldRole,heldDrink.Slot),"actual own legally held source juice slot only");
    var expectedState=StateImage(made);var heldState=StateImage(held);
    Need(expectedState["mail_receipts"] is JsonObject receipts&&receipts.Count==1,
        "exact actual prior earned fruit box receipt retained");
    expectedState["inventory"]=heldState["inventory"]!.DeepClone();
    expectedState["mail_receipts"]![$"{visible.Mail}/{Number(mail,"CreatedAt")}/0"]=Number(mail,"ExpiresAt");
    Same(expectedState,heldState);
    var heldMarket=market.DeepClone();
    heldMarket["Mails"]![1]!["Read"]=true;heldMarket["Mails"]![1]!["Claimed"]=true;
    heldMarket["Mails"]![1]!["Items"]![0]!["Claimed"]=true;
    Same(heldMarket,MailMarket(held));Need(MailRevision(held)==MailRevision(made)+1,"one source juice attachment header commit");
    var duplicateClaim=await peer.Exchange(95,ClaimRequest(visible.Claim));
    Need(AckBody(duplicateClaim,95).SequenceEqual(new byte[]{1,0,0,0,0}),"actual duplicate source juice attachment no extra");
    Same(held,Capture());BeforeNextMinute(sample,day,revision);
    var actor=Current();
    Need(!actor.PlayerDead&&actor.Phase=="Town"&&actor.Selected!.Level>=1&&
         OnlineWelfare03.Period(game.Activities.Read(),DateTimeOffset.UtcNow,out _,out _)&&
         SummerFruit.Allows(actor,drink)&&FestivalSupplies.EventOf(drink)==ControlEvent&&
         RegularPotions.Items.TryGetValue(drink,out var rule)&&rule.Level==1&&rule.Key==2&&rule.Delay==10_000&&!rule.Keep&&rule.Title==0&&rule.Second==0&&
         RegularPotions.Items.TryGetValue(fruit,out var shared)&&shared.Key==2&&shared.Delay==10_000&&!shared.Keep&&
         actor.PotionReadyAt.Count==1&&actor.PotionReadyAt.TryGetValue(-490008930,out long priorBoxReady)&&priorBoxReady==boxReady&&!actor.PotionReadyAt.ContainsKey(2),"actual current legal living source actor and exact first shared potion group");
    // No slot metadata belongs to this exact fresh plain source juice.
    // ClearBagPosition on consumption cannot change unrelated role data.
    string slotKey=heldDrink.Slot.ToString();
    Need(new[]{"unsealed","durability","equipment_craft","change_ability"}.All(name=>
        heldState[name]==null||heldState[name] is JsonObject map&&!map.ContainsKey(slotKey)),
        "actual fresh plain juice has no slot metadata to clear");
    Console.WriteLine("CSHARP_A045_JUICE_USE_STAGE:actual-first-juice-use");
    byte[] req=UseRequest(checked((ushort)heldDrink.Slot),(uint)drink);
    long tickBefore=Environment.TickCount64;
    var used=await peer.Exchange(44,req);
    long tickAfter=Environment.TickCount64;
    Need(ReferenceEquals(Current(),actor)&&AckBody(used,44).SequenceEqual(new byte[]{1}.Concat(req.AsSpan(0,11).ToArray())),
        "exact actual original juice use ACK");
    byte[] expectedDelta=new byte[156];expectedDelta[1]=1;
    BinaryPrimitives.WriteUInt16LittleEndian(expectedDelta.AsSpan(3),checked((ushort)heldDrink.Slot));
    BinaryPrimitives.WriteUInt32LittleEndian(expectedDelta.AsSpan(5),uint.MaxValue);
    var deltas=used.Where(f=>Key(f,0,14)).ToArray();
    Need(deltas.Length==1&&deltas[0][15]==0&&deltas[0].AsSpan(16).SequenceEqual(expectedDelta)&&
         Array.FindIndex(used,f=>Key(f,1,44))<Array.IndexOf(used,deltas[0])&&
         !used.Any(f=>f[0]==0&&Op(f) is 13 or 53 or 99 or 488 or 561),"actual source exact empty item delta after ACK only");
    bool hasCooldown=actor.PotionReadyAt.TryGetValue(2,out long readyAt);
    Need(actor.PotionReadyAt.Count==2&&actor.PotionReadyAt.GetValueOrDefault(-490008930)==boxReady&&hasCooldown&&
         readyAt>=tickBefore+10_000&&readyAt<=tickAfter+10_000,"actual source first use real ten-second shared cooldown");
    var final=Capture();RoleOnly(held,final);HeldFruit(actor,7);
    var afterRole=actor.Selected!;
    Need(CharStore.GetInventory(heldRole).Where(i=>i.ItemId!=drink).OrderBy(i=>i.Slot)
         .SequenceEqual(CharStore.GetInventory(afterRole).OrderBy(i=>i.Slot)),"one legally held juice consumed and every other bag entry unchanged");
    var consumedState=StateImage(held);var actualState=StateImage(final);
    consumedState["inventory"]=actualState["inventory"]!.DeepClone();Same(consumedState,actualState);
    Same(held["Documents"]!,final["Documents"]!);BeforeNextMinute(sample,day,revision);
    Console.WriteLine("CSHARP_A045_JUICE_USE_STAGE:actual-stale-and-shared-cooldown-refusals");
    var duplicate=await peer.Exchange(44,req);ExactUseDenial(duplicate,req);Same(final,Capture());
    Need(actor.PotionReadyAt.Count==2&&actor.PotionReadyAt.GetValueOrDefault(-490008930)==boxReady&&actor.PotionReadyAt.GetValueOrDefault(2)==readyAt,"actual stale denial preserves both exact cooldown entries");
    var sourceFruit=CharStore.GetInventory(afterRole).Single(i=>i.ItemId==fruit&&i.Count==7);
    Need(CharStore.AllowedBagPosition(afterRole,fruit,sourceFruit.Slot)&&!CharStore.LockedInBag(afterRole,sourceFruit.Slot)&&
        Environment.TickCount64<readyAt-2_000&&actor.PotionReadyAt.GetValueOrDefault(2)==readyAt,
        "actual legally held original same-group fruit and real cooldown still active");
    byte[] sharedReq=UseRequest(checked((ushort)sourceFruit.Slot),(uint)fruit);
    var denied=await peer.Exchange(44,sharedReq);ExactUseDenial(denied,sharedReq);Same(final,Capture());
    Need(Environment.TickCount64<readyAt&&actor.PotionReadyAt.Count==2&&actor.PotionReadyAt.GetValueOrDefault(-490008930)==boxReady&&actor.PotionReadyAt.GetValueOrDefault(2)==readyAt,
        "genuine source cooldown remains unmodified by rejected requests");
    BeforeNextMinute(sample,day,revision);HeldFruit(actor,7);
    return final;
}


try{
    int day=Day();Need(day>0,"actual current source service day");
    Configure(false,day);JsonNode final;
    using(var peer=await Authenticate("closed-auth")){
        await SelectAndReady(peer,day);
        var closed=Capture();NoWelfareOrMail(closed);
        var expected=await ReadActualDefault();Same(closed,Capture());
        var now=DateTimeOffset.UtcNow;
        Need(Day()==day&&day==DateOnly.FromDateTime(now.AddMinutes(45).ToOffset(TimeSpan.FromHours(8)).DateTime.AddHours(-6)).DayNumber,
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
        var madeJuice=await ClaimAndMakeFirstJuice(peer,final,day,revision,last);
        final=await ClaimAndUseFirstJuice(peer,madeJuice.Physical,madeJuice.BoxReady,day,revision,last);
        Configure(false,day);await Pulse(peer,"reclosed-pulse",true,day,true,7);
        Need(Environment.TickCount64-last.Tick<60_000&&ReferenceEquals(retired.FestivalSample,last),
            "actual post-delivery source closes before another minute");
        Same(final,Capture());await Exit(peer);Same(final,Capture());
        Need(retired.FestivalSample is null,"actual normal exit retires source sample");
    }
    using(var fresh=await Authenticate("fresh-closed-auth")){
        await SelectAndReady(fresh,day,true,7);Same(final,Capture());
        await Pulse(fresh,"fresh-closed-pulse",false,day,true,7);Same(final,Capture());
        Need(Current().FestivalSample is null,"closed fresh owner has no timer or extra mail");
        await Exit(fresh);Same(final,Capture());
    }
    Need(online.Count==0&&Day()==day,"actual same service day owner retired");
    Console.WriteLine("CSHARP_A045_FIRST_JUICE_USE_PASS real_auth=2 natural_minutes30=1 actual_own_fruit_box_claim_open=1 actual_recipe30=1 actual_own_juice_attachment=1 actual_juice_c44_use=1 real_shared_cooldown10s=1 duplicate_attachment_use_and_cooldown_denials_zero=true fresh_closed_unchanged=true no_extra_grant_or_persistent_effect=true");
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

