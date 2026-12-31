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

// Original source only: real owned ordinary first login progress for source 312/389.
// PRD A075 description cites Journey, but 2636 is a separate notebook conversion.
// A077: only the original same-day naturally earned first daily claim; no seeded progress, assets, time, or attachment redemption.
const BindingFlags Private=BindingFlags.Instance|BindingFlags.NonPublic;
const string Pin="fd72e69992bcdf9cf46257469944832420df8a28";
long shownSeconds=0;bool claimedView=false;
void Need(bool ok,string stage){if(!ok)throw new InvalidOperationException("Original Journey first login invariant: "+stage);}
Need(args.Length==1&&Environment.GetEnvironmentVariable("SOURCE_COMMIT")==Pin,"exact source/private directory");
Need(Regex.IsMatch(Environment.GetEnvironmentVariable("RUST_COMMIT")??"","^[0-9a-f]{40}$"),"exact native reference");
string Env(string key)=>Environment.GetEnvironmentVariable(key)??throw new InvalidOperationException("Generated fixture required");
string connection=Env("CN100_MYSQL_CONNECTION"),dbUser=Env("RUST_AUTH_TEST_USER");
var options=new MySqlConnectionStringBuilder(connection);
Need(Regex.IsMatch(dbUser,"^audit_[0-9a-f]{12}$")&&options.Server=="127.0.0.1"&&options.Port==33360&&options.UserID==dbUser&&Regex.IsMatch(options.Database,"^dnf100_journey_first_login_source_[0-9]+$"),"isolated original MySQL");
var owner=Env("CN100_TEST_GAME_OWNER");var password=Env("CN100_TEST_GAME_PASSWORD");var mac=Env("CN100_TEST_GAME_MAC");
Need(Regex.IsMatch(owner,"^fixture_[0-9a-f]{12}$")&&Regex.IsMatch(password,"^[0-9a-f]{48}$")&&Regex.IsMatch(mac,"^[0-9a-f]{12}$"),"generated original owner");
var dir=Path.GetFullPath(args[0]);
Need(OperatingSystem.IsLinux()&&Path.IsPathFullyQualified(args[0])&&args[0]==dir&&Path.GetDirectoryName(dir)==Path.GetFullPath(Env("RUNNER_TEMP"))&&Regex.IsMatch(Path.GetFileName(dir),"^journey-first-login-[A-Za-z0-9]{6}$")&&Directory.Exists(dir)&&(File.GetAttributes(dir)&FileAttributes.ReparsePoint)==0&&File.GetUnixFileMode(dir)==(UnixFileMode.UserRead|UnixFileMode.UserWrite|UnixFileMode.UserExecute)&&!Directory.Exists(Path.Combine(dir,"world")),"private generated source directory");
var config=new AppConfig();CharStore.InitializeMySql(config);
var log=new FileLog(Path.Combine(dir,"log"));var store=new CharStore(config,log,Path.Combine(dir,"world"));
Need(store.Counts()==(0,0)&&store.CreateAccount(owner,password),"fresh original account");
byte grow=CharStore.NormalizeCareer(2,1);
Need(grow==1&&SkillBranches.HasBranch(2,grow),"ordinary original creation branch");
var role=store.CreateCharacter(owner,"旅程首登验",2,0,grow)??throw new InvalidOperationException("Original ordinary creation denied");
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
const ushort Guide=389, Period=312;
Need(!initial.MasterEnabled&&initial.Events.Count(e=>e.Id==Guide)==1&&!game.Activities.VisibleEventIds().Contains(Guide)&&!game.Activities.VisibleEventIds().Contains(Period),"original factory Journey closed");
byte[] Visibility(bool active){
    ushort[] ids=new ushort[]{414,462,482,2449}.Concat(active?new ushort[]{Period,Guide}:Array.Empty<ushort>()).OrderBy(x=>x).ToArray();
    byte[] bytes=new byte[2+15*ids.Length+1];BinaryPrimitives.WriteUInt16LittleEndian(bytes,(ushort)ids.Length);
    for(int n=0;n<ids.Length;n++){BinaryPrimitives.WriteUInt16LittleEndian(bytes.AsSpan(2+15*n,2),ids[n]);bytes[4+15*n]=1;}
    Need(game.Activities.VisibleEventIds().SequenceEqual(ids)&&game.Activities.VisibilityPacket().SequenceEqual(bytes),"fixed original Journey visibility only");
    return bytes;
}
var gameLoop=game.RunAsync(listener,stop.Token);
var online=(ConcurrentDictionary<int,GameSession>)typeof(GameServer).GetField("_online",Private)!.GetValue(game)!;
static ushort Op(byte[] f)=>BinaryPrimitives.ReadUInt16LittleEndian(f.AsSpan(1));
static bool Key(byte[] f,byte c,ushort op)=>f[0]==c&&Op(f)==op;
void Same(JsonNode before,JsonNode after)=>Need(JsonNode.DeepEquals(before,after),"read-only Journey durable state");
GameSession Current(){
    Need(online.Count==1&&online.TryGetValue(role.Id,out _),"only one original generated online owner");
    var actor=online[role.Id];
    Need(actor.Account==owner&&actor.Selected?.Id==role.Id&&actor.Authed&&actor.Phase=="Town"&&actor.IsLoopback,"actual current same owner");
    return actor;
}
async Task<Peer> Connect(){var peer=new Peer();await peer.Client.ConnectAsync((IPEndPoint)listener.LocalEndpoint);using var timeout=new CancellationTokenSource(TimeSpan.FromSeconds(20));if(!Key(await peer.Read(timeout.Token),1,1))throw new InvalidOperationException("Original connection greeting required");return peer;}
async Task<Peer> Authenticate(string label){
    Console.WriteLine("CSHARP_JOURNEY_FIRST_LOGIN_STAGE:"+label);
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
int ServiceDay()=>DateOnly.FromDateTime(DateTimeOffset.UtcNow.ToOffset(TimeSpan.FromHours(8)).DateTime.AddHours(-6)).DayNumber;
JsonNode? Auction(JsonNode snapshot)=>snapshot["Documents"]!.AsArray().SingleOrDefault(x=>x!["Key"]!.GetValue<string>()=="auction-mailbox");
JsonNode WithoutAuction(JsonNode snapshot){var clone=snapshot.DeepClone();var other=Auction(clone);if(other!=null)clone["Documents"]!.AsArray().Remove(other);return clone;}
void Configure(bool active){
    var before=Capture();var prior=game.Activities.Read();
    var updated=game.Activities.Update(prior.Revision,active,prior.Events.Select(e=>e with{Enabled=active&&e.Id==Guide}).ToArray());
    Need(updated.Revision==prior.Revision+1&&updated.MasterEnabled==active&&updated.Events.Where(e=>e.Enabled).Select(e=>e.Id).SequenceEqual(active?new ushort[]{Guide}:Array.Empty<ushort>()),"isolated original actual event configuration");
    foreach(var e in prior.Events){var next=updated.Events.Single(x=>x.Id==e.Id);Need(next.StartUtc==e.StartUtc&&next.EndUtc==e.EndUtc,"original event dates unchanged");}
    _=Visibility(active);Same(before,Capture());
}
byte[] ExpectedPeriod(){
    byte[] body=new byte[37];body[0]=9;
    ushort[] values=[1,0,0,1,1,0,0,0,0];
    Need(DanjinJourneyTable.PeriodTasks.Select(x=>x.Goal).SequenceEqual(new[]{1,3,100,3,3,20,15,2,4}),"fixed source period goal table");
    for(int i=0;i<9;i++){body[1+4*i]=(byte)i;BinaryPrimitives.WriteUInt16LittleEndian(body.AsSpan(3+4*i,2),values[i]);}
    if(claimedView)body[2]=1;
    return body;
}
byte[] ExpectedChallenge(){
    byte[] body=new byte[78];BinaryPrimitives.WriteUInt16LittleEndian(body.AsSpan(4),1);
    BinaryPrimitives.WriteUInt32LittleEndian(body.AsSpan(6),1);
    BinaryPrimitives.WriteUInt32LittleEndian(body,(uint)(claimedView?30:0));
    BinaryPrimitives.WriteUInt32LittleEndian(body.AsSpan(6+6*6),(uint)shownSeconds);return body;
}
void Panels(byte[][] frames,bool expected){
    var daily=frames.Where(f=>Key(f,0,1292)).ToArray();var challenge=frames.Where(f=>Key(f,0,1785)).ToArray();
    Need(daily.Length==(expected?1:0)&&challenge.Length==(expected?1:0),"exact original Journey panels or absence");
    if(expected)Need(daily[0][15]==0&&challenge[0][15]==0&&daily[0].AsSpan(16).SequenceEqual(ExpectedPeriod())&&challenge[0].AsSpan(16).SequenceEqual(ExpectedChallenge())&&Array.IndexOf(frames,daily[0])<Array.IndexOf(frames,challenge[0]),"exact source login-only N1292 and N1785 order/body");
}
void CurrentOrdinary(int day){
    var actor=Current();
    Need(actor.BackpackInitSent&&!actor.EntryQuestSyncPending&&actor.Town==38&&actor.Area==1&&actor.InLoginRoom&&!actor.ChannelReconnect&&!actor.ChannelEntryAreaPending&&actor.ForestRun==null&&actor.SpecialRunKind==0&&actor.PartyId==0&&ServiceDay()==day,"actual authenticated own ordinary ready and same day");
}
async Task SelectReady(Peer peer,bool active,int day){
    var select=await peer.Exchange(4,[0,0]);Need(select.Any(f=>Key(f,1,4)&&f[16]==1),"actual original own C4");
    var beforeReady=Capture();var ready=await peer.Exchange(1715,new byte[16]);Need(ready.Any(f=>Key(f,1,1715)&&f.AsSpan(16).SequenceEqual(new byte[]{1,0,0,0,0})),"actual original ready ACK");
    CurrentOrdinary(day);
    var all=select.Concat(ready).ToArray();
    Need(all.Any(f=>Key(f,0,23)&&f.Length==29&&BinaryPrimitives.ReadUInt16LittleEndian(f.AsSpan(16))==role.Id&&BinaryPrimitives.ReadUInt32LittleEndian(f.AsSpan(18))==38&&f[22]==1),"actual same role Town38/1 frame");
    var expected=Visibility(active);
    Need(select.Any(f=>Key(f,0,108))&&all.Where(f=>Key(f,0,108)).All(f=>Wire.ZlibDecompress(f.AsSpan(16).ToArray()).SequenceEqual(expected)),"actual original selected visibility");
    Panels(select,active);Panels(ready,false);Same(beforeReady,Capture());
}
JsonNode ExpectedFirst(JsonNode baseline,int day){
    var sourceMarket=typeof(GameServer).GetField("_auctionState",Private)!.GetValue(game)??throw new InvalidOperationException("Actual original market required");
    var result=JsonSerializer.SerializeToNode(sourceMarket,sourceMarket.GetType())!;
    var festivals=result["Festivals"]!.AsObject();Need(festivals.Count==0&&!festivals.ContainsKey(owner),"no source owner festival history");
    var method=typeof(GameServer).GetMethod("ReadFestival",BindingFlags.Static|BindingFlags.NonPublic)!;
    var actual=method.Invoke(null,new[]{sourceMarket,(object)owner})!;
    var own=JsonSerializer.SerializeToNode(actual,actual.GetType())!;
    var j=own["Journey"]!.AsObject();
    Need(j["Version"]!.GetValue<long>()==0&&j["Day"]!.GetValue<int>()==-1&&j["Week"]!.GetValue<int>()==-1&&j["LoginDay"]!.GetValue<int>()==-1&&j["WeekLogins"]!.GetValue<int>()==0&&j["Power"]!.GetValue<int>()==0&&j["Gifts"]!.GetValue<uint>()==0&&j["Progress"]!.AsArray().Count==12&&j["Progress"]!.AsArray().All(x=>x!.GetValue<long>()==0)&&j["Taken"]!.AsArray().Count==12&&j["Taken"]!.AsArray().All(x=>x!.GetValue<int>()==0)&&j["PeriodClaims"]!.AsArray().Count==0&&own["ExploreTime"]!["TotalMs"]!.GetValue<long>()==0,"actual untouched original default Journey");
    if(Auction(baseline) is {} previous)Need(JsonNode.DeepEquals(JsonNode.Parse(previous["Raw"]!.GetValue<string>()),result),"actual source cache/durable default equality");
    j["Version"]=1;j["Day"]=day;j["Week"]=(day-3)/7;j["LoginDay"]=day;j["WeekLogins"]=1;j["Progress"]![0]=1;
    festivals[owner]=own;return result;
}
void FirstOnly(JsonNode before,JsonNode after,JsonNode expected){
    var prior=Auction(before);var saved=Auction(after)??throw new InvalidOperationException("Actual source Journey commit missing");
    Need(saved["Revision"]!.GetValue<long>()==(prior?["Revision"]?.GetValue<long>()??0)+1&&JsonNode.DeepEquals(JsonNode.Parse(saved["Raw"]!.GetValue<string>()),expected),"one exact own source login fact and no other document fields");
    Same(WithoutAuction(before),WithoutAuction(after));
}
async Task Pulse(Peer peer,bool active,bool change,bool panels,int day){
    CurrentOrdinary(day);var original=Current();var location=(original.Town,original.Area,original.X,original.Y);
    var frames=await peer.Exchange(1715,new byte[16]);Need(frames.Any(f=>Key(f,1,1715)&&f.AsSpan(16).SequenceEqual(new byte[]{1,0,0,0,0})),"actual original heartbeat");
    CurrentOrdinary(day);Need(ReferenceEquals(original,Current())&&(original.Town,original.Area,original.X,original.Y)==location,"same actual current role no movement");
    var notice=frames.Where(f=>Key(f,0,108)).ToArray();var expected=Visibility(active);
    Need(notice.Length==(change?1:0)&&notice.All(f=>Wire.ZlibDecompress(f.AsSpan(16).ToArray()).SequenceEqual(expected))&&original.LastActivityDisplay.SequenceEqual(expected),"actual changed-only source visibility");
    Panels(frames,panels);
    if(panels&&change)Need(Array.IndexOf(frames,notice[0])<Array.FindIndex(frames,f=>Key(f,0,1292)),"visibility precedes Journey panels");
    Need(!frames.Any(f=>Key(f,0,23)||Key(f,0,24)||Key(f,0,14)||Key(f,0,99)||Key(f,1,681)),"no move, inventory or reward action");
}

async Task<JsonNode> Claim(Peer peer,int slot,bool success,string failure,int day)
{
    CurrentOrdinary(day);
    var actor=Current();
    var prior=actor.FestivalSample??throw new InvalidOperationException("actual prior natural sample required");
    Need(prior.Account==owner&&prior.Character==role.Id&&prior.Explore&&!prior.Fruit&&!prior.Honey&&prior.Revision==game.Activities.Read().Revision,"same current ordinary sample");
    var before=Capture();
    var raw=Auction(before)??throw new InvalidOperationException("actual own prior Journey required");
    var expected=JsonNode.Parse(raw["Raw"]!.GetValue<string>())!;
    var own=expected["Festivals"]![owner]!;
    var j=own["Journey"]!;
    Need(j["LoginDay"]!.GetValue<int>()==day&&j["Progress"]![0]!.GetValue<long>()==1&&j["Power"]!.GetValue<int>()==(claimedView?30:0),"actual natural earned prior");
    Need(DanjinJourneyTable.PeriodTasks[0] is {Goal:1,Power:30,Item:490026073,Count:1},"fixed source first daily reward");
    byte[] request=new byte[8];BinaryPrimitives.WriteUInt32LittleEndian(request,312);BinaryPrimitives.WriteInt32LittleEndian(request.AsSpan(4),slot);
    long lowerWall=DateTimeOffset.UtcNow.ToUnixTimeMilliseconds(),lowerTick=Environment.TickCount64;
    var frames=await peer.Exchange(680,request);
    long upperWall=DateTimeOffset.UtcNow.ToUnixTimeMilliseconds(),upperTick=Environment.TickCount64;
    CurrentOrdinary(day);Need(ReferenceEquals(actor,Current()),"actual unchanged current owner");
    var sample=actor.FestivalSample??throw new InvalidOperationException("actual current natural sample required");
    Need(sample.Account==prior.Account&&sample.Character==prior.Character&&sample.Revision==prior.Revision&&sample.Explore&&!sample.Fruit&&!sample.Honey&&sample.At>=prior.At&&sample.Tick>=prior.Tick&&sample.At<=upperWall&&sample.Tick<=upperTick&&upperTick-prior.Tick<45000,"actual unchanged natural interval");
    var time=own["ExploreTime"]!;
    bool flush=sample!=prior;
    if(flush){
        Need(sample.At>=lowerWall&&sample.Tick>=lowerTick&&sample.At>prior.At&&sample.Tick>prior.Tick,"actual source sampled request interval");
        long from=Math.Max(prior.At,sample.At-(sample.Tick-prior.Tick));
        long naturalFrom=Math.Max(from,time["Through"]!.GetValue<long>());
        Need(sample.At>naturalFrom,"actual positive deduplicated natural interval");
        var china=DateTimeOffset.FromUnixTimeMilliseconds(sample.At).ToOffset(TimeSpan.FromHours(8));
        long boundary=new DateTimeOffset(china.AddHours(-6).Date.AddHours(6),china.Offset).ToUnixTimeMilliseconds();
        time["Through"]=sample.At;
        time["TotalMs"]=checked(time["TotalMs"]!.GetValue<long>()+sample.At-naturalFrom);
        time["TodayMs"]=checked((time["Day"]!.GetValue<int>()==day?time["TodayMs"]!.GetValue<long>():0)+sample.At-Math.Max(naturalFrom,boundary));
        time["Day"]=day;
    }
    shownSeconds=time["TotalMs"]!.GetValue<long>()/1000;
    var after=Capture();var saved=Auction(after)??throw new InvalidOperationException("actual claim document missing");
    var actual=JsonNode.Parse(saved["Raw"]!.GetValue<string>())!;
    var mails=expected["Mails"]!.AsArray();
    if(success){
        Need(slot==0&&!claimedView&&j["PeriodClaims"]!.AsArray().Count==0&&mails.Count==0,"only actual first earned claim allowed");
        j["Version"]=checked(j["Version"]!.GetValue<long>()+1);j["Power"]=30;j["PeriodClaims"]!.AsArray().Add("D"+day+"/0");
        ulong id=expected["NextId"]!.GetValue<ulong>();
        var delivered=actual["Mails"]!.AsArray();
        Need(delivered.Count==1,"exact single real earned letter");
        var letter=delivered[0]!;
        long created=letter["CreatedAt"]!.GetValue<long>(),expires=letter["ExpiresAt"]!.GetValue<long>();
        Need(created>=lowerWall/1000&&created<=upperWall/1000&&expires>=lowerWall/1000+30L*86400&&expires<=upperWall/1000+30L*86400,"original actual mail clock");
        var exact=JsonSerializer.SerializeToNode(new { Id=id,ToCharId=role.Id,ToAccount=owner,Sender="土罐",Title="阿拉德流浪之旅",Body="[与土罐携手 阿拉德流浪之旅]活动奖励已送达， 请注意查收。",Gold=0L,Cera=0L,Items=new[]{new {RawItem=(string?)null,Transfer=(string?)null,ItemId=490026073L,Count=1L,Claimed=false}},CreatedAt=created,ExpiresAt=expires,Read=false,Claimed=false,GoldClaimed=false,Saved=false});
        Need(JsonNode.DeepEquals(letter,exact),"exact original own unclaimed mail and attachment");
        mails.Add(exact);expected["NextId"]=checked(id+1);claimedView=true;
    }
    Need(JsonNode.DeepEquals(actual,expected)&&saved["Revision"]!.GetValue<long>()==raw["Revision"]!.GetValue<long>()+(flush?1:0)+(success?1:0),"exact separate time and reward revisions and full document conservation");
    Same(WithoutAuction(before),WithoutAuction(after));
    byte[] ack=new byte[success?45:7];ack[0]=(byte)(success?1:0);
    if(success)BinaryPrimitives.WriteUInt32LittleEndian(ack.AsSpan(1),312);
    else {BinaryPrimitives.WriteUInt16LittleEndian(ack.AsSpan(1),19);BinaryPrimitives.WriteUInt32LittleEndian(ack.AsSpan(3),312);}
    byte[] Text(byte mode,string value){var bytes=Encoding.GetEncoding(54936).GetBytes(value);var data=new byte[5+bytes.Length];data[0]=mode;BinaryPrimitives.WriteUInt32LittleEndian(data.AsSpan(1),(uint)bytes.Length);bytes.CopyTo(data,5);return data;}
    var detail=frames.Where(f=>Key(f,0,488)).ToArray();
    var alarm=frames.Where(f=>Key(f,0,99)).ToArray();
    var accepted=frames.Where(f=>Key(f,1,680)).ToArray();
    Need(accepted.Length==1&&accepted[0][15]==0&&accepted[0].AsSpan(16).SequenceEqual(ack),"exact source claim ACK");
    if(success){
        Need(alarm.Length==1&&alarm[0].AsSpan(16).SequenceEqual(new byte[]{1,0})&&detail.Length==3,"exact own receipt count");
        string receipt="阿拉德流浪之旅 · 土罐的特制金币 ×1 已寄到「"+role.Name+"」邮箱";
        Need(detail[0].AsSpan(16).SequenceEqual(Text(2,receipt))&&detail[1].AsSpan(16).SequenceEqual(Text(3,receipt))&&detail[2].AsSpan(16).SequenceEqual(Text(2,"阿拉德流浪之旅 · 探索度 +30，累计30。")),"exact original receipt text and progress");
        Need(Array.IndexOf(frames,alarm[0])<Array.IndexOf(frames,detail[0]),"own mailbox alarm before receipt");
    }else{
        Need(alarm.Length==0&&detail.Length==2&&detail[0].AsSpan(16).SequenceEqual(Text(2,"阿拉德流浪之旅 · "+failure))&&detail[1].AsSpan(16).SequenceEqual(Text(3,"阿拉德流浪之旅 · "+failure)),"exact original rejection only");
    }
    Need(detail.Select(f=>Array.IndexOf(frames,f)).All(i=>i<Array.IndexOf(frames,accepted[0])),"receipt precedes original ACK");
    Panels(frames,true);
    Need(Array.IndexOf(frames,accepted[0])<Array.FindIndex(frames,f=>Key(f,0,1292))&&!frames.Any(f=>Key(f,0,14)),"ACK before refresh and no bag movement");
    return after;
}

try{
    int day=ServiceDay();Need(day>0,"actual real day");
    JsonNode retained;
    using(var peer=await Authenticate("closed-auth")){
        Console.WriteLine("CSHARP_JOURNEY_FIRST_LOGIN_STAGE:closed-entry");await SelectReady(peer,false,day);var baseline=Capture();var expected=ExpectedFirst(baseline,day);
        await Pulse(peer,false,false,false,day);Same(baseline,Capture());
        Configure(true);long start=Environment.TickCount64;
        Console.WriteLine("CSHARP_JOURNEY_FIRST_LOGIN_STAGE:first-active-pulse");await Pulse(peer,true,true,true,day);retained=Capture();FirstOnly(baseline,retained,expected);
        Console.WriteLine("CSHARP_JOURNEY_FIRST_LOGIN_STAGE:repeat");await Pulse(peer,true,false,false,day);Same(retained,Capture());
        Need(Environment.TickCount64-start<45000,"actual before source 60-second sampling threshold");
        Configure(false);await Pulse(peer,false,true,false,day);Same(retained,Capture());
        await Exit(peer);Same(retained,Capture());
    }
    Configure(true);long freshStart=Environment.TickCount64;
    using(var fresh=await Authenticate("fresh-active-auth")){
        Console.WriteLine("CSHARP_JOURNEY_FIRST_LOGIN_STAGE:fresh-active-entry");await SelectReady(fresh,true,day);Same(retained,Capture());
        await Pulse(fresh,true,false,false,day);Same(retained,Capture());
        Need(Environment.TickCount64-freshStart<45000,"actual fresh before source 60-second sampling threshold");
        Console.WriteLine("CSHARP_A077_STAGE:unearned");retained=await Claim(fresh,1,false,"任务进度为0/3，尚未达标。",day);
        Console.WriteLine("CSHARP_A077_STAGE:earned");retained=await Claim(fresh,0,true,"",day);
        Console.WriteLine("CSHARP_A077_STAGE:repeat");retained=await Claim(fresh,0,false,"今天已领取该任务奖励。",day);
        Need(Environment.TickCount64-freshStart<45000,"actual claims before source sampling threshold");
        Configure(false);await Pulse(fresh,false,true,false,day);Same(retained,Capture());
        await Exit(fresh);Same(retained,Capture());
    }
    Configure(true);long verification=Environment.TickCount64;
    using(var final=await Authenticate("fresh-active-auth")){
        await SelectReady(final,true,day);Same(retained,Capture());
        await Pulse(final,true,false,false,day);Same(retained,Capture());
        Need(Environment.TickCount64-verification<45000,"actual final before source sampling threshold");
        Configure(false);await Pulse(final,false,true,false,day);Same(retained,Capture());
        await Exit(final);Same(retained,Capture());
    }
    Need(ServiceDay()==day&&online.Count==0,"actual same day current owner retirement");
    Console.WriteLine("CSHARP_A077_NATURAL_FIRST_DAILY_PASS real_auth=3 natural_login_one=1 unearned_reject=1 earned=1 mail_one=1 repeat_reward_zero=1 actual_time_only=1 fresh_retention=1 no_attachment_claim=1");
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

