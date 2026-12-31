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
using System.Security.Cryptography;

// Original source only. Real already-ready generated ordinary owner uses the
// original C1715 activity pulse after operator config change in disposable DB.
// Never send C681/C1288 claims, enter an activity, seed Flower03, award flowers or mail.
const BindingFlags Private=BindingFlags.Instance|BindingFlags.NonPublic;
const string Pin="fd72e69992bcdf9cf46257469944832420df8a28";
void Need(bool ok,string stage){if(!ok)throw new InvalidOperationException("Original Flower pulse invariant: "+stage);}
bool dailyRefusalOnly=args.Length==2&&args[1]=="--daily-reward-refusal";
Need((args.Length==1||dailyRefusalOnly)&&Environment.GetEnvironmentVariable("SOURCE_COMMIT")==Pin,"exact source/private directory");
Need(Regex.IsMatch(Environment.GetEnvironmentVariable("RUST_COMMIT")??"","^[0-9a-f]{40}$"),"exact native reference");
string Env(string key)=>Environment.GetEnvironmentVariable(key)??throw new InvalidOperationException("Generated fixture required");
string connection=Env("CN100_MYSQL_CONNECTION"),dbUser=Env("RUST_AUTH_TEST_USER");
var options=new MySqlConnectionStringBuilder(connection);
Need(Regex.IsMatch(dbUser,"^audit_[0-9a-f]{12}$")&&options.Server=="127.0.0.1"&&options.Port==33360&&options.UserID==dbUser&&Regex.IsMatch(options.Database,"^dnf100_flower_progress_pulse_source_[0-9]+$"),"isolated original MySQL");
var owner=Env("CN100_TEST_GAME_OWNER");var password=Env("CN100_TEST_GAME_PASSWORD");var mac=Env("CN100_TEST_GAME_MAC");
Need(Regex.IsMatch(owner,"^fixture_[0-9a-f]{12}$")&&Regex.IsMatch(password,"^[0-9a-f]{48}$")&&Regex.IsMatch(mac,"^[0-9a-f]{12}$"),"generated original owner");
var dir=Path.GetFullPath(args[0]);
Need(Directory.Exists(dir)&&Path.GetFileName(dir).StartsWith("flower-progress-pulse-")&&!Directory.Exists(Path.Combine(dir,"world")),"private new fixture directory");
if(dailyRefusalOnly){
    if(!OperatingSystem.IsLinux())throw new PlatformNotSupportedException("Private source receipt requires Linux");
    string root=Env("RUNNER_TEMP");var rootDir=new DirectoryInfo(root);var pd=new DirectoryInfo(dir);
    Need(Path.IsPathFullyQualified(root)&&Path.GetFullPath(root)==root&&rootDir.Exists&&rootDir.LinkTarget==null&&
        Path.IsPathFullyQualified(args[0])&&args[0]==dir&&pd.LinkTarget==null&&pd.Parent?.FullName==root&&
        Regex.IsMatch(pd.Name,"^flower-progress-pulse-[A-Za-z0-9]{6}$")&&
        File.GetUnixFileMode(dir)==(UnixFileMode.UserRead|UnixFileMode.UserWrite|UnixFileMode.UserExecute),"exact private daily refusal receipt directory");
}
var config=new AppConfig();CharStore.InitializeMySql(config);
var log=new FileLog(Path.Combine(dir,"log"));var store=new CharStore(config,log,Path.Combine(dir,"world"));
Need(store.Counts()==(0,0)&&store.CreateAccount(owner,password),"fresh original account");
byte grow=CharStore.NormalizeCareer(2,1);
Need(grow==1&&SkillBranches.HasBranch(2,grow),"ordinary original creation branch");
var role=store.CreateCharacter(owner,"花篮进度见证",2,0,grow)??throw new InvalidOperationException("Original ordinary creation denied");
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
    Console.WriteLine("CSHARP_FLOWER_PROGRESS_PULSE_STAGE:"+label);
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
    Console.WriteLine("CSHARP_FLOWER_PROGRESS_PULSE_STAGE:"+stage);
    var select=await peer.Exchange(4,[0,0]);
    Need(select.Any(f=>Key(f,1,4)&&f[16]==1)&&select.Any(f=>Key(f,0,1)),"actual original own selection");
    var actor=Current();
    Need(actor.EntryQuestSyncPending&&!actor.ChannelReconnect&&!actor.ChannelEntryAreaPending,"actual Town entry before ready");
    var before=Capture();
    var ready=await peer.Exchange(1715,new byte[16]);
    actor=Current();
    Need(actor.BackpackInitSent&&!actor.EntryQuestSyncPending,"real Town ready completed");
    Need(!select.Concat(ready).Any(f=>Key(f,0,1198)),"closed Flower progress absent");
    Same(before,Capture());
}
byte[] ZeroPanel(){
    Need(FestivalRules.Bouquets.Length==4&&FestivalRules.Bouquets.Select(a=>a.Threshold).SequenceEqual(new[]{8,16,24,32})&&FestivalRules.Flowers.Length==32,"fixed source panel threshold shape");
    byte[] data=new byte[37];
    BinaryPrimitives.WriteInt32LittleEndian(data,FlowerEvent);
    return data;
}
async Task Pulse(Peer peer,string stage,bool visible,bool changed){
    Console.WriteLine("CSHARP_FLOWER_PROGRESS_PULSE_STAGE:"+stage);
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
    Console.WriteLine("CSHARP_FLOWER_PROGRESS_PULSE_STAGE:"+(enabled?"operator-enable":"operator-close"));
    var before=Capture();
    var prior=game.Activities.Read();
    var original=prior.Events.Single(e=>e.Id==FlowerEvent);
    // Isolated source operator configuration only. Keep actual dates, use
    // normal source wall clock and visibility, not a test timestamp.
    var updated=game.Activities.Update(prior.Revision,enabled,prior.Events.Select(e=>e with{Enabled=enabled&&e.Id==FlowerEvent}).ToArray());
    var actual=updated.Events.Single(e=>e.Id==FlowerEvent);
    Need(updated.Revision==prior.Revision+1&&updated.MasterEnabled==enabled&&actual.Enabled==enabled&&
        actual.StartUtc==original.StartUtc&&actual.EndUtc==original.EndUtc&&updated.Events.Where(e=>e.Enabled).All(e=>e.Id==FlowerEvent),"original operator settings only");
    if(dailyRefusalOnly)Need(actual.StartUtc==null&&actual.EndUtc==null&&updated.Events.Any(e=>e.Id==2403&&!e.Enabled)&&updated.Events.All(e=>e.Enabled==(enabled&&e.Id==FlowerEvent)),"exact isolated daily refusal profile");
    var now=DateTimeOffset.UtcNow;
    int day=(int)typeof(GameServer).GetMethod("FestivalDay",BindingFlags.Static|BindingFlags.NonPublic)!.Invoke(null,[now])!;
    Need(day==DateOnly.FromDateTime(now.ToOffset(TimeSpan.FromHours(8)).DateTime.AddHours(-6)).DayNumber&&day>0,"actual original wall-clock FestivalDay");
    Need(game.Activities.Enabled(FlowerEvent)==enabled,"original operator visibility only");
    Need(game.Activities.VisibleEventIds().Contains(FlowerEvent)==enabled,"original event visibility");
    Same(before,Capture());
}
// A057 only: real current ordinary newborn has no Flower daily fact,
// and the controlled source operator has only 2370 active. Actual source
// refusal is tested; no flower, recipient, reward, mailbox or progress
// state is ever inserted, inferred from elsewhere or modified.
int DayNow()=>DateOnly.FromDateTime(DateTimeOffset.UtcNow.ToOffset(TimeSpan.FromHours(8)).DateTime.AddHours(-6)).DayNumber;
var dailyCases=new List<object>();
byte[] DailyFeedback(string reason,byte mode){
    Encoding.RegisterProvider(CodePagesEncodingProvider.Instance);
    var text=Encoding.GetEncoding(54936).GetBytes(reason);
    byte[] body=new byte[5+text.Length];body[0]=mode;
    BinaryPrimitives.WriteUInt32LittleEndian(body.AsSpan(1),checked((uint)text.Length));text.CopyTo(body,5);
    return body;
}
void NoFlowerFact(JsonNode snapshot){
    var doc=snapshot["Documents"]!.AsArray().SingleOrDefault(x=>x!["Key"]!.GetValue<string>()=="auction-mailbox");
    if(doc==null)return;
    var state=JsonNode.Parse(doc["Raw"]!.GetValue<string>())!;
    Need(state["Mails"]!.AsArray().Count==0,"no source flower reward mail");
    var book=state["Festivals"]?[owner];
    if(book==null)return;
    Need(book["FlowerCount"]!.GetValue<int>()==0&&book["FlowerDay"]!.GetValue<int>()==-1&&
        JsonNode.DeepEquals(book["Flower03"],JsonNode.Parse("""{"Day":-1,"Proper":0,"Character":0,"Entry":0,"Paid":-1,"LastStart":0,"DailyRecipient":0,"BouquetRecipients":null}""")),
        "actual persisted source flower default no daily/recipient/fact");
}
async Task RefuseDaily(Peer peer,string stage,bool active,int day){
    Console.WriteLine("CSHARP_A057_FLOWER_DAILY_STAGE:"+stage);
    var actor=Current();var selected=actor.Selected!;
    Need(selected.AccountId==owner&&selected.Id==role.Id&&selected.Level==1&&selected.Job==2&&CharStore.GetGrowType(selected)==1&&
        actor.Town==38&&actor.Area==1&&actor.BackpackInitSent&&!actor.EntryQuestSyncPending&&DayNow()==day&&
        game.Activities.VisibleEventIds().Contains(FlowerEvent)==active,"actual current ordinary owner level1 and source real day");
    var before=Capture();NoFlowerFact(before);
    byte[] request=new byte[4];BinaryPrimitives.WriteUInt32LittleEndian(request,FlowerEvent);
    var frames=await peer.Exchange(681,request);
    var replies=frames.Where(f=>Key(f,1,681)||Key(f,0,488)||Key(f,0,1198)).ToArray();
    byte[] ack=new byte[47];BinaryPrimitives.WriteUInt16LittleEndian(ack.AsSpan(1),19);request.CopyTo(ack,3);
    int off=active?1:0;
    string reason=active?"赛丽亚的瑰丽花篮 · 请用 17 级以上的角色通关推荐地下城。":"赛丽亚的瑰丽花篮 · 活动未开启。";
    Need(replies.Length==off+3&&replies.All(f=>f[15]==0)&&
        Key(replies[off],0,488)&&replies[off].AsSpan(16).SequenceEqual(DailyFeedback(reason,2))&&
        Key(replies[off+1],0,488)&&replies[off+1].AsSpan(16).SequenceEqual(DailyFeedback(reason,3))&&
        Key(replies[off+2],1,681)&&replies[off+2].AsSpan(16).SequenceEqual(ack),"exact source daily refusal and own private feedback");
    if(active)Need(Key(replies[0],0,1198)&&replies[0].AsSpan(16).SequenceEqual(ZeroPanel()),"actual source default zero flower daily eligibility refresh");
    Need(!frames.Any(f=>f[0]==0&&Op(f) is 13 or 14 or 53 or 99),"no source reward asset or mail output");
    var after=Capture();Same(before,after);NoFlowerFact(after);
    Need(ReferenceEquals(Current(),actor)&&DayNow()==day,"actual same source owner/day and no write");
    dailyCases.Add(new{Stage=stage,Active=active,Frames=replies.Select(f=>new{Kind=f[0],Op=Op(f),Length=f.Length-16,Sha256=Convert.ToHexString(SHA256.HashData(f.AsSpan(16))).ToLowerInvariant()}).ToArray()});
}
void WriteDailyReceipt(int day){
    if(!OperatingSystem.IsLinux())throw new PlatformNotSupportedException("Private source receipt requires Linux");
    Need(dailyCases.Count==4&&DayNow()==day,"four exact source refusal cases same actual day");
    byte[] data=JsonSerializer.SerializeToUtf8Bytes(new{Source=Pin,Native=Env("RUST_COMMIT"),Day=day,Opcode=681,Event=FlowerEvent,Cases=dailyCases});
    Need(data.Length>0&&data.Length<=8192,"bounded source digest receipt only");
    using var f=new FileStream(Path.Combine(dir,"flower-daily-refusal.json"),new FileStreamOptions{Mode=FileMode.CreateNew,Access=FileAccess.Write,Share=FileShare.None,UnixCreateMode=UnixFileMode.UserRead|UnixFileMode.UserWrite});
    f.Write(data);
}
try{
    if(dailyRefusalOnly){
        Configure(false);int day=DayNow();
        using(var first=await Authenticate("closed-auth")){
            await SelectAndReady(first,"closed-entry");await Pulse(first,"closed-pulse",false,false);
            var before=Capture();await RefuseDaily(first,"closed",false,day);
            Configure(true);await Pulse(first,"enabled-pulse",true,true);
            await RefuseDaily(first,"enabled-unqualified",true,day);
            await RefuseDaily(first,"enabled-repeat",true,day);
            Configure(false);await Pulse(first,"closed-again-pulse",false,true);
            Same(before,Capture());await Exit(first);Same(before,Capture());
        }
        using(var fresh=await Authenticate("fresh-closed-auth")){
            await SelectAndReady(fresh,"fresh-closed-entry");
            var before=Capture();await RefuseDaily(fresh,"fresh-closed",false,day);
            await Exit(fresh);Same(before,Capture());
        }
        Need(online.Count==0,"actual generated source owner retired");WriteDailyReceipt(day);
        Console.WriteLine("CSHARP_A057_FLOWER_DAILY_REFUSAL_PASS real_auth=2 source_C681=4 closed=2 unqualified=2 no_daily_fact=true no_claim_flower_mail_reward=true no_player_write=true");
        return;
    }
    using(var peer=await Authenticate("closed-auth")){
        await SelectAndReady(peer,"closed-entry");
        await Pulse(peer,"closed-pulse",false,false);
        Configure(true);
        await Pulse(peer,"enabled-pulse",true,true);
        await Pulse(peer,"repeat-pulse",false,false);
        Configure(false);
        await Pulse(peer,"closed-again-pulse",false,true);
        Configure(true);
        await Pulse(peer,"reopened-pulse",true,true);
        Configure(false);
        await Pulse(peer,"final-close-pulse",false,true);
        await Exit(peer);
    }
    using(var closed=await Authenticate("fresh-closed-auth")){
        await SelectAndReady(closed,"fresh-closed-entry");
        await Exit(closed);
    }
    Need(online.Count==0,"all generated owner sockets retired");
    Console.WriteLine("CSHARP_FLOWER_PROGRESS_PULSE_PASS real_auth=2 source_operator_updates=4 ready_pulses=6 n1198_exact=2 n1198_absent=4 pulse_no_write=6 operator_no_player_write=4 no_claim_flower_mail_reward=true");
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

