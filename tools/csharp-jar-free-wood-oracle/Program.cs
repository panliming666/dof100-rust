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

// Original source only. Genuine generated own ordinary ready Town owner
// with a naturally published source quote and no held or shared coins.
// Exactly one free wood reward committed from original entropy, no item
// seed, no mail attachment claim, no paid draw, no fixture RNG.
const BindingFlags Private=BindingFlags.Instance|BindingFlags.NonPublic;
const string Pin="fd72e69992bcdf9cf46257469944832420df8a28";
void Need(bool ok,string stage){if(!ok)throw new InvalidOperationException("Original Danjin first free wood invariant: "+stage);}
Need(args.Length==1&&Environment.GetEnvironmentVariable("SOURCE_COMMIT")==Pin,"exact source/private directory");
Need(Regex.IsMatch(Environment.GetEnvironmentVariable("RUST_COMMIT")??"","^[0-9a-f]{40}$"),"exact native reference");
string Env(string key)=>Environment.GetEnvironmentVariable(key)??throw new InvalidOperationException("Generated fixture required");
string connection=Env("CN100_MYSQL_CONNECTION"),dbUser=Env("RUST_AUTH_TEST_USER");
var options=new MySqlConnectionStringBuilder(connection);
Need(Regex.IsMatch(dbUser,"^audit_[0-9a-f]{12}$")&&options.Server=="127.0.0.1"&&options.Port==33360&&options.UserID==dbUser&&Regex.IsMatch(options.Database,"^dnf100_jar_free_wood_source_[0-9]+$"),"isolated original MySQL");
var owner=Env("CN100_TEST_GAME_OWNER");var password=Env("CN100_TEST_GAME_PASSWORD");var mac=Env("CN100_TEST_GAME_MAC");
Need(Regex.IsMatch(owner,"^fixture_[0-9a-f]{12}$")&&Regex.IsMatch(password,"^[0-9a-f]{48}$")&&Regex.IsMatch(mac,"^[0-9a-f]{12}$"),"generated original owner");
if(!OperatingSystem.IsLinux())throw new InvalidOperationException("Private fixture Linux only");
string suppliedTemp=Env("RUNNER_TEMP"),temp=Path.GetFullPath(suppliedTemp);
var dir=Path.GetFullPath(args[0]);var privateDir=new DirectoryInfo(dir);
Need(Path.IsPathFullyQualified(args[0])&&args[0]==dir&&Path.IsPathFullyQualified(suppliedTemp)&&suppliedTemp==temp&&
    Directory.Exists(temp)&&new DirectoryInfo(temp).LinkTarget==null&&privateDir.Exists&&privateDir.LinkTarget==null&&
    privateDir.Parent?.FullName==temp&&Regex.IsMatch(privateDir.Name,"^jar-free-wood-[a-zA-Z0-9]{6}$")&&
    !Directory.Exists(Path.Combine(dir,"world")),"private generated directory");
Need(File.GetUnixFileMode(dir)==(UnixFileMode.UserRead|UnixFileMode.UserWrite|UnixFileMode.UserExecute),"private exact fixture mode");
Encoding.RegisterProvider(CodePagesEncodingProvider.Instance);
var config=new AppConfig();CharStore.InitializeMySql(config);
var log=new FileLog(Path.Combine(dir,"log"));var store=new CharStore(config,log,Path.Combine(dir,"world"));
Need(store.Counts()==(0,0)&&store.CreateAccount(owner,password),"fresh original account");
byte grow=CharStore.NormalizeCareer(2,1);
Need(grow==1&&SkillBranches.HasBranch(2,grow),"ordinary original creation branch");
var role=store.CreateCharacter(owner,"土罐免费证",2,0,grow)??throw new InvalidOperationException("Original ordinary creation denied");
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
const ushort Event=615;
Need(!initial.MasterEnabled&&!initial.Events.Single(e=>e.Id==Event).Enabled&&!game.Activities.VisibleEventIds().Contains(Event),"original factory activity closed");
Need(FestivalRules.Jars.Select(j=>j.Id).SequenceEqual(new[]{1,2,3,4})&&FestivalRules.Jars.Select(j=>j.Coins).SequenceEqual(new[]{5,2,3,4})&&FestivalRules.FreeWood==1,"fixed original four source pools and prices");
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
    Console.WriteLine("CSHARP_JAR_FREE_WOOD_STAGE:"+label);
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


int DayNow()=>DateOnly.FromDateTime(DateTimeOffset.UtcNow.ToOffset(TimeSpan.FromHours(8)).DateTime.AddHours(-6)).DayNumber;
async Task SelectClosed(Peer peer){
    Console.WriteLine("CSHARP_JAR_FREE_WOOD_STAGE:closed-entry");
    var selection=await peer.Exchange(4,[0,0]);
    Need(selection.Any(f=>Key(f,1,4)&&f[16]==1)&&selection.Any(f=>Key(f,0,1)),"actual original selector");
    var actor=Current();
    Need(actor.EntryQuestSyncPending&&!actor.ChannelReconnect&&!actor.ChannelEntryAreaPending,"ordinary Town entry before ready");
    var before=Capture();var ready=await peer.Exchange(1715,new byte[16]);
    actor=Current();Need(actor.BackpackInitSent&&!actor.EntryQuestSyncPending,"real Town ready");
    Need(!selection.Concat(ready).Any(f=>Key(f,0,2134))&&actor.JarsShown==null,"closed original jar display absent");
    Same(before,Capture());
}
ActivityControl.Snapshot Configure(bool open){
    Console.WriteLine("CSHARP_JAR_FREE_WOOD_STAGE:"+(open?"operator-enable":"operator-close"));
    var before=Capture();var prior=game.Activities.Read();var jar=prior.Events.Single(e=>e.Id==Event);
    var changes=prior.Events.Select(e=>e with{Enabled=open&&e.Id==Event}).ToArray();
    var next=game.Activities.Update(prior.Revision,open,changes);
    var now=next.Events.Single(e=>e.Id==Event);
    Need(next.Revision==prior.Revision+1&&next.MasterEnabled==open&&now.Enabled==open&&now.StartUtc==null&&now.EndUtc==null&&
        jar.StartUtc==null&&jar.EndUtc==null&&next.Events.Any(e=>e.Id==2403&&!e.Enabled)&&next.Events.All(e=>e.Enabled==(open&&e.Id==Event)),"actual isolated original operator settings");
    Need(game.Activities.VisibleEventIds().Contains(Event)==open,"actual source visibility");
    Same(before,Capture());return next;
}
async Task Refresh(Peer peer,string stage,bool visible,bool emit,long revision,int? stableDay=null){
    Console.WriteLine("CSHARP_JAR_FREE_WOOD_STAGE:"+stage);
    var before=Capture();int dayBefore=DayNow();
    if(stableDay.HasValue)Need(dayBefore==stableDay.Value,"real unchanged service day");
    var frames=await peer.Exchange(1715,new byte[16]);int dayAfter=DayNow();
    Need(frames.Any(f=>Key(f,1,1715)&&f[16]==1),"actual heartbeat acknowledgement");
    var panels=frames.Where(f=>Key(f,0,2134)).ToArray();
    if(emit)Need(panels.Length==1&&panels[0].AsSpan(16).SequenceEqual(new byte[28]),"original 28-byte default pool masks/free-used/paid/energy");
    else Need(panels.Length==0,"absent or unchanged source display suppressed");
    var actor=Current();Need(actor.BackpackInitSent&&!actor.EntryQuestSyncPending,"same existing ordinary ready owner");
    if(visible){
        var view=actor.JarsShown??throw new InvalidOperationException("Original own display state missing");
        Need(view.Character==role.Id&&view.Schedule==revision&&view.Revision==0&&view.Free&&(view.Day==dayBefore||view.Day==dayAfter),"original own free-available current-day view");
        if(stableDay.HasValue)Need(dayAfter==stableDay.Value&&view.Day==stableDay.Value,"real same-day refresh");
    }else Need(actor.JarsShown==null,"original closed ephemeral view cleared");
    Same(before,Capture());
}
async Task Exit(Peer peer){
    using var token=new CancellationTokenSource(TimeSpan.FromSeconds(20));
    await peer.Send(3,[0],token.Token);var ack=await peer.Read(token.Token);
    Need(Key(ack,1,3)&&ack.AsSpan(16).SequenceEqual(new byte[]{1,0,0,0,0}),"normal original exit");
    byte[] one=new byte[1];Need(await peer.Client.GetStream().ReadAsync(one,token.Token)==0,"normal socket closed");
    long retirement=Environment.TickCount64;
    while(online.ContainsKey(role.Id)&&Environment.TickCount64-retirement<5000)await Task.Delay(20);
    Need(online.Count==0,"normal owner retired");
}
void NoCoin(){
    Need(store.AdventureMaterials(owner).Festival.DanjinCoin==0&&
        !CharStore.GetInventory(Current().Selected!).Any(i=>i.ItemId==FestivalRules.Coin),"actual ordinary owner has no shared or held paid currency");
}
byte[] Feedback(string message,byte kind){
    var raw=Encoding.GetEncoding(54936).GetBytes(message);
    return [kind,..BitConverter.GetBytes(raw.Length),..raw];
}
JsonNode? AuctionDoc(JsonNode image)=>image["Documents"]!.AsArray().SingleOrDefault(x=>x!["Key"]!.GetValue<string>()=="auction-mailbox");
JsonNode SourceDefaultAuction(){
    // Read existing original source market/default only to construct test
    // expectation; never inject this record or a drawn item into store.
    var market=typeof(GameServer).GetField("_auctionState",Private)!.GetValue(game)??throw new InvalidDataException("Original market not loaded");
    return JsonSerializer.SerializeToNode(market,market.GetType())!;
}
JsonNode SourceDefaultFestival(){
    var market=typeof(GameServer).GetField("_auctionState",Private)!.GetValue(game)??throw new InvalidDataException("Original market not loaded");
    var method=typeof(GameServer).GetMethod("ReadFestival",BindingFlags.Static|BindingFlags.NonPublic)!;
    var item=method.Invoke(null,new[]{market,(object)owner})!;
    return JsonSerializer.SerializeToNode(item,item.GetType())!;
}
long Number(JsonNode v,string key)=>v[key]!.GetValue<long>();
void OtherEqual(JsonNode before,JsonNode after){
    JsonNode WithoutAuction(JsonNode image){var copy=image.DeepClone();var doc=AuctionDoc(copy);if(doc!=null)copy["Documents"]!.AsArray().Remove(doc);return copy;}
    Same(WithoutAuction(before),WithoutAuction(after));
}
byte[] Request()=>[..BitConverter.GetBytes((int)Event),..BitConverter.GetBytes(1),..BitConverter.GetBytes(0)];
byte[] Panel(bool used){var body=new byte[28];body[16]=(byte)(used?1:0);return body;}
void View(bool free,int day,long revision,long schedule){
    var q=Current().JarsShown??throw new InvalidOperationException("Original current quote needed");
    Need(q.Character==role.Id&&q.Day==day&&q.Revision==revision&&q.Schedule==schedule&&q.Free==free,"exact actual own current quote");
}
void Refusal(byte[][] frames,string reason,bool visible,bool used){
    var filtered=frames.Where(f=>Key(f,1,680)||Key(f,0,488)||Key(f,0,2134)||Key(f,0,99)).ToArray();
    string text="土罐商店 · 本次未扣特制金币。"+reason;
    Need(filtered.Length==(visible?4:3)&&Key(filtered[0],1,680)&&Key(filtered[1],0,488)&&Key(filtered[2],0,488)&&
        filtered.All(f=>f[15]==0)&&filtered[0].AsSpan(16).SequenceEqual(new byte[]{0,19,0,0x67,2,0,0})&&
        filtered[1].AsSpan(16).SequenceEqual(Feedback(text,2))&&filtered[2].AsSpan(16).SequenceEqual(Feedback(text,3)),"original exact refusal without award");
    if(visible)Need(Key(filtered[3],0,2134)&&filtered[3].AsSpan(16).SequenceEqual(Panel(used)),"source exact current panel");
    Need(!frames.Any(f=>Key(f,0,13)||Key(f,0,14)||Key(f,0,53)||Key(f,0,99)),"no asset output on refusal");
}
void VerifyPositive(byte[][] frames,JsonNode before,JsonNode after,JsonNode expectedAuction,JsonNode expectedFestival,int day,DateTimeOffset start,DateTimeOffset end){
    OtherEqual(before,after);
    var doc=AuctionDoc(after)!;
    Need(Number(doc,"Revision")==((AuctionDoc(before)?["Revision"]?.GetValue<long>()??0)+1),"one original auction document revision");
    var auction=JsonNode.Parse(doc["Raw"]!.GetValue<string>())!;
    var mails=auction["Mails"]!.AsArray();
    Need(mails.Count==1&&Number(auction,"NextId")==Number(expectedAuction,"NextId")+1,"one source free draw own mail only");
    var mail=mails[0]!;
    Need(Number(mail,"Id")==Number(expectedAuction,"NextId")&&Number(mail,"ToCharId")==role.Id&&mail["ToAccount"]!.GetValue<string>()==owner&&
        mail["Sender"]!.GetValue<string>()=="土罐"&&mail["Title"]!.GetValue<string>()=="土罐的特别袖珍罐商店"&&mail["Body"]!.GetValue<string>()=="袖珍罐开启奖励已送达！"&&
        Number(mail,"Gold")==0&&Number(mail,"Cera")==0&&!mail["Read"]!.GetValue<bool>()&&!mail["Claimed"]!.GetValue<bool>()&&!mail["GoldClaimed"]!.GetValue<bool>()&&!mail["Saved"]!.GetValue<bool>()&&mail["OnlineProof"]==null,"actual exact own unclaimed source free mail");
    Need(mail.AsObject().Select(pair=>pair.Key).OrderBy(key=>key).SequenceEqual(
        new[]{"Id","ToCharId","ToAccount","Sender","Title","Body","Gold","Cera","Items","CreatedAt","ExpiresAt","Read","Claimed","GoldClaimed","Saved"}.OrderBy(key=>key)),"exact single original mail field set without other receipts");
    long created=Number(mail,"CreatedAt"),expiryBase=Number(mail,"ExpiresAt")-30*86400;
    Need(created>=start.ToUnixTimeSeconds()&&created<=end.ToUnixTimeSeconds()&&expiryBase>=created&&expiryBase<=end.ToUnixTimeSeconds(),"actual original mail creation/expiry");
    Need(mail["Items"]!.AsArray().Count==1,"one source attachment");
    var item=mail["Items"]![0]!;long picked=Number(item,"ItemId");
    Need(FestivalRules.Jars[0].Items.Count(x=>x.Item==picked&&x.Count==1&&x.Weight>0)==1&&Number(item,"Count")==1&&
        !item["Claimed"]!.GetValue<bool>()&&item["RawItem"]==null&&item["Transfer"]==null&&item["GmGear"]==null,"actual entropy award is one valid source wood pool item only");
    Need(item.AsObject().Select(pair=>pair.Key).OrderBy(key=>key).SequenceEqual(
        new[]{"RawItem","Transfer","ItemId","Count","Claimed"}.OrderBy(key=>key)),"exact original one attachment field set");
    var expectedBook=expectedFestival["Jars"]!;
    Need(Number(expectedBook,"FreeDay")==-1&&Number(expectedBook,"Paid")==0&&Number(expectedBook,"Revision")==0&&expectedBook["Drawn"]!.AsObject().Count==0,"canonical actual source prior free wood book");
    expectedBook["FreeDay"]=day;expectedBook["Revision"]=1;
    expectedAuction["Festivals"]![owner]=expectedFestival;
    expectedAuction["Mails"]!.AsArray().Add(mail.DeepClone());expectedAuction["NextId"]=Number(expectedAuction,"NextId")+1;
    Same(expectedAuction,auction);
    // The chosen item may differ in an independent native run; original
    // response must first agree with its own actual committed source award.
    byte[] ack=new byte[45];ack[0]=1;BinaryPrimitives.WriteUInt32LittleEndian(ack.AsSpan(1),Event);
    BinaryPrimitives.WriteInt32LittleEndian(ack.AsSpan(5),1);BinaryPrimitives.WriteInt32LittleEndian(ack.AsSpan(13),checked((int)picked));BinaryPrimitives.WriteInt32LittleEndian(ack.AsSpan(17),1);
    var name=(string)typeof(GameServer).GetMethod("FestivalName",BindingFlags.Static|BindingFlags.NonPublic)!.Invoke(null,new object[]{picked})!;
    string delivery=$"土罐的特别袖珍罐商店 · {name} ×1 已寄到「{role.Name}」邮箱";
    var actual=frames.Where(f=>Key(f,0,99)||Key(f,0,488)||Key(f,1,680)||Key(f,0,2134)).ToArray();
    Need(actual.Length==6&&actual.All(f=>f[15]==0)&&Key(actual[0],0,99)&&actual[0].AsSpan(16).SequenceEqual(new byte[]{1,0})&&
        Key(actual[1],0,488)&&actual[1].AsSpan(16).SequenceEqual(Feedback(delivery,2))&&Key(actual[2],0,488)&&actual[2].AsSpan(16).SequenceEqual(Feedback(delivery,3))&&
        Key(actual[3],1,680)&&actual[3].AsSpan(16).SequenceEqual(ack)&&Key(actual[4],0,488)&&
        actual[4].AsSpan(16).SequenceEqual(Feedback("土罐商店 · 今日免费木罐已用，不增加能量，再开需要特制金币，公共仓库特制金币余 0，累计付费开罐 0 次。",2))&&
        Key(actual[5],0,2134)&&actual[5].AsSpan(16).SequenceEqual(Panel(true)),"exact original current owner free draw response and single receipt");
    Need(!frames.Any(f=>Key(f,0,13)||Key(f,0,14)||Key(f,0,53)),"no bag or wallet response");
}
try{
    Need(FestivalRules.Jars[0] is {Id:1,Unlimited:true,Coins:5}&&FestivalRules.Jars[0].Items.Length==18&&
        FestivalRules.Jars[0].Items.All(x=>x.Count==1&&x.Weight>0)&&FestivalRules.Jars[0].Items.Select(x=>x.Item).Distinct().Count()==18,"exact source 18 valid free wood outcomes");
    Configure(false);
    using var peer=await Authenticate("closed-auth");await SelectClosed(peer);
    var open=Configure(true);await Refresh(peer,"enabled-heartbeat",true,true,open.Revision);
    int day=Current().JarsShown!.Day;await Refresh(peer,"same-day-heartbeat",true,false,open.Revision,day);
    NoCoin();View(true,day,0,open.Revision);
    var before=Capture();var expectedAuction=SourceDefaultAuction();var expectedFestival=SourceDefaultFestival();
    Need(expectedAuction["Mails"]!.AsArray().Count==0&&expectedAuction["Festivals"]!.AsObject().Count==0,"genuine fresh no prior free reward");
    // Real source save failure before the single successful draw. Original
    // RNG may run on the failed attempt, but no durable award is possible.
    void Sql(string text){using var q=new MySqlCommand(text,sql);q.ExecuteNonQuery();}
    string operation=AuctionDoc(before)==null?"INSERT":"UPDATE";
    Console.WriteLine("CSHARP_JAR_FREE_WOOD_STAGE:rollback");
    Sql($"CREATE TRIGGER jar_free_fault AFTER {operation} ON cn100_documents FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='isolated free wood rollback'");
    try{
        Refusal(await peer.Exchange(680,Request()),"开罐奖励未能保存，请刷新后重试。",true,false);
        Same(before,Capture());View(true,day,0,open.Revision);
    }finally{Sql("DROP TRIGGER jar_free_fault");}
    Need(DayNow()==day&&game.Activities.Read().Revision==open.Revision,"same actual free quote day/profile");
    Console.WriteLine("CSHARP_JAR_FREE_WOOD_STAGE:actual-free");
    var began=DateTimeOffset.UtcNow;var success=await peer.Exchange(680,Request());var after=Capture();
    VerifyPositive(success,before,after,expectedAuction,expectedFestival,day,began,DateTimeOffset.UtcNow);
    NoCoin();View(false,day,1,open.Revision);
    // After real source anti-double-click window, same body now requires
    // actual five coins. The ordinary current owner has none, so no second RNG.
    await Task.Delay(1600);
    Need(DayNow()==day&&game.Activities.Read().Revision==open.Revision,"same actual used free day/profile");
    Refusal(await peer.Exchange(680,Request()),"需要土罐的特制金币 ×5，请检查可用数量和道具锁。",true,true);
    Same(after,Capture());NoCoin();View(false,day,1,open.Revision);
    Configure(false);
    Refusal(await peer.Exchange(680,Request()),"商店未开启。",false,true);
    Same(after,Capture());await Exit(peer);
    using var fresh=await Authenticate("fresh-closed-auth");await SelectClosed(fresh);Same(after,Capture());NoCoin();
    var reopened=Configure(true);var ready=await fresh.Exchange(1715,new byte[16]);
    var panel=ready.Where(f=>Key(f,0,2134)).ToArray();Need(panel.Length==1&&panel[0].AsSpan(16).SequenceEqual(Panel(true)),"fresh actual used free slot displayed");
    Same(after,Capture());View(false,day,1,reopened.Revision);NoCoin();
    Refusal(await fresh.Exchange(680,Request()),"需要土罐的特制金币 ×5，请检查可用数量和道具锁。",true,true);
    Same(after,Capture());Configure(false);await Exit(fresh);Same(after,Capture());
    Need(DayNow()==day&&online.Count==0,"same actual source day and retired generated owner");
    Console.WriteLine("CSHARP_A072_FREE_WOOD_PASS actual_auth=2 actual_free_commit=1 source_weighted_pool=18 own_unclaimed_mail=1 paid_energy_coin_zero=true rollback=1 used_free_refusal=2 closed_refusal=1 no_other_assets=true");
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

