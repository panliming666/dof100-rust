using FreshRoot;
using MySqlConnector;
using System.Collections.Concurrent;
using System.Reflection;
using System.Security.Cryptography;
using System.Buffers.Binary;
using System.Net;
using System.Net.Sockets;
using System.Text;
using System.Text.Json;
using System.Text.Json.Nodes;
using System.Text.RegularExpressions;

// Original source only. A genuinely generated legal ordinary owner and real
// local source auth/selection/ready. Actual source operator configuration is
// changed only in this disposable fixture. Historical modes never request purchase.
// Optional stale-quote mode requests only an unfunded paid nonfree slot, proving original refusal.
const BindingFlags Private=BindingFlags.Instance|BindingFlags.NonPublic;
const string Pin="fd72e69992bcdf9cf46257469944832420df8a28";
void Need(bool ok,string stage){if(!ok)throw new InvalidOperationException("Original Danjin jar shop display invariant: "+stage);}
bool revisionOnly=args.Length==2&&args[1]=="--revision-only";
bool quoteOnly=args.Length==2&&args[1]=="--stale-paid-quote";
bool epicChoiceOnly=args.Length==2&&args[1]=="--epic-choice-refusal";
Need((args.Length==1||revisionOnly||quoteOnly||epicChoiceOnly)&&Environment.GetEnvironmentVariable("SOURCE_COMMIT")==Pin,"exact source/private directory");
Need(Regex.IsMatch(Environment.GetEnvironmentVariable("RUST_COMMIT")??"","^[0-9a-f]{40}$"),"exact native reference");
string Env(string key)=>Environment.GetEnvironmentVariable(key)??throw new InvalidOperationException("Generated fixture required");
string connection=Env("CN100_MYSQL_CONNECTION"),dbUser=Env("RUST_AUTH_TEST_USER");
var options=new MySqlConnectionStringBuilder(connection);
Need(Regex.IsMatch(dbUser,"^audit_[0-9a-f]{12}$")&&options.Server=="127.0.0.1"&&options.Port==33360&&options.UserID==dbUser&&Regex.IsMatch(options.Database,"^dnf100_jar_shop_panel_source_[0-9]+$"),"isolated original MySQL");
var owner=Env("CN100_TEST_GAME_OWNER");var password=Env("CN100_TEST_GAME_PASSWORD");var mac=Env("CN100_TEST_GAME_MAC");
Need(Regex.IsMatch(owner,"^fixture_[0-9a-f]{12}$")&&Regex.IsMatch(password,"^[0-9a-f]{48}$")&&Regex.IsMatch(mac,"^[0-9a-f]{12}$"),"generated original owner");
var dir=Path.GetFullPath(args[0]);
Need(Directory.Exists(dir)&&Path.GetFileName(dir).StartsWith("jar-shop-panel-")&&!Directory.Exists(Path.Combine(dir,"world")),"private new fixture directory");
if(quoteOnly||epicChoiceOnly){
    if(!OperatingSystem.IsLinux())throw new PlatformNotSupportedException("Private source receipt requires Linux");
    string runner=Env("RUNNER_TEMP");
    Need(Path.IsPathFullyQualified(runner)&&Directory.Exists(runner),"actual absolute private runner root");
    string temp=Path.GetFullPath(runner);
    Need(new DirectoryInfo(temp).LinkTarget is null&&Path.GetDirectoryName(dir)==temp&&Regex.IsMatch(Path.GetFileName(dir),"^jar-shop-panel-[A-Za-z0-9]{6}$")&&
        new DirectoryInfo(dir).LinkTarget is null&&File.GetUnixFileMode(dir)==(UnixFileMode.UserRead|UnixFileMode.UserWrite|UnixFileMode.UserExecute),"private direct generated receipt directory");
    Encoding.RegisterProvider(CodePagesEncodingProvider.Instance);
}
var config=new AppConfig();CharStore.InitializeMySql(config);
var log=new FileLog(Path.Combine(dir,"log"));var store=new CharStore(config,log,Path.Combine(dir,"world"));
Need(store.Counts()==(0,0)&&store.CreateAccount(owner,password),"fresh original account");
byte grow=CharStore.NormalizeCareer(2,1);
Need(grow==1&&SkillBranches.HasBranch(2,grow),"ordinary original creation branch");
var role=store.CreateCharacter(owner,"土罐面板见证",2,0,grow)??throw new InvalidOperationException("Original ordinary creation denied");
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
ushort Event=epicChoiceOnly?(ushort)2636:(ushort)615;
Need(!initial.MasterEnabled&&!initial.Events.Single(e=>e.Id==Event).Enabled&&!game.Activities.VisibleEventIds().Contains(Event),"original factory activity closed");
if(!epicChoiceOnly)Need(FestivalRules.Jars.Select(j=>j.Id).SequenceEqual(new[]{1,2,3,4})&&FestivalRules.Jars.Select(j=>j.Coins).SequenceEqual(new[]{5,2,3,4})&&FestivalRules.FreeWood==1,"fixed original four source pools and prices");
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
    Console.WriteLine("CSHARP_JAR_SHOP_PANEL_STAGE:"+label);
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
    Console.WriteLine("CSHARP_JAR_SHOP_PANEL_STAGE:closed-entry");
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
    Console.WriteLine("CSHARP_JAR_SHOP_PANEL_STAGE:"+(open?"operator-enable":"operator-close"));
    var before=Capture();var prior=game.Activities.Read();var jar=prior.Events.Single(e=>e.Id==Event);
    // Original operator method on its own disposable file; source dates are
    // preserved. Historical modes restore initial settings on close.
    // A074 keeps every other raw flag explicitly off even when master is closed,
    // exactly matching the independently isolated native test profile.
    var changes=open||quoteOnly||epicChoiceOnly?prior.Events.Select(e=>e with{Enabled=open&&e.Id==Event}).ToArray():initial.Events;
    var next=game.Activities.Update(prior.Revision,open,changes);
    var now=next.Events.Single(e=>e.Id==Event);
    Need(next.Revision==prior.Revision+1&&next.MasterEnabled==open&&now.Enabled==open&&now.StartUtc==jar.StartUtc&&now.EndUtc==jar.EndUtc,"actual original operator settings");
    if(open)Need(next.Events.Where(e=>e.Enabled).All(e=>e.Id==Event),"only original selected activity enabled");
    if(quoteOnly||epicChoiceOnly)Need(next.Events.Any(e=>e.Id==2403&&!e.Enabled)&&next.Events.All(e=>e.Enabled==(open&&e.Id==Event)),"exact isolated source paid-quote raw flags");
    Need(game.Activities.VisibleEventIds().Contains(Event)==open,"actual source visibility");
    Same(before,Capture());return next;
}
async Task Refresh(Peer peer,string stage,bool visible,bool emit,long revision,int? stableDay=null){
    Console.WriteLine("CSHARP_JAR_SHOP_PANEL_STAGE:"+stage);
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
// Optional source refusal mode never submits the free wood slot.
void NoCoin(){
    var row=Current().Selected!;
    Need(FestivalRules.Jars[1] is {Id:2,Unlimited:false,Coins:2}&&
        store.AdventureMaterials(owner).Festival.DanjinCoin==0&&
        !CharStore.GetInventory(row).Any(i=>i.ItemId==FestivalRules.Coin),"actual ordinary owner owns no paid-jars currency");
}
byte[] Feedback(string message,byte kind){
    var raw=Encoding.GetEncoding(54936).GetBytes(message);
    return [kind,..BitConverter.GetBytes(raw.Length),..raw];
}
var observations=new List<object>();
async Task RefusePaid(Peer peer,string stage,string reason,bool visible,long schedule,int day){
    Console.WriteLine("CSHARP_JAR_SHOP_PANEL_STAGE:"+stage);
    var actor=Current();NoCoin();
    Need(actor.BackpackInitSent&&!actor.EntryQuestSyncPending&&DayNow()==day,"current genuine same-day ready role");
    var before=Capture();
    byte[] request=[..BitConverter.GetBytes((int)Event),..BitConverter.GetBytes(1),..BitConverter.GetBytes(1)];
    var frames=await peer.Exchange(680,request);
    var filtered=frames.Where(f=>Key(f,1,680)||Key(f,0,488)||Key(f,0,2134)).ToArray();
    var message="土罐商店 · 本次未扣特制金币。"+reason;
    Need(filtered.Length==(visible?4:3)&&Key(filtered[0],1,680)&&Key(filtered[1],0,488)&&Key(filtered[2],0,488)&&
        filtered.All(f=>f[15]==0)&&filtered[0].AsSpan(16).SequenceEqual(new byte[]{0,19,0,0x67,2,0,0})&&
        filtered[1].AsSpan(16).SequenceEqual(Feedback(message,2))&&filtered[2].AsSpan(16).SequenceEqual(Feedback(message,3)),
        "exact source paid refusal ACK then two private feedback");
    if(visible){
        Need(Key(filtered[3],0,2134)&&filtered[3].AsSpan(16).SequenceEqual(new byte[28]),"actual source refreshed zero default panel");
        var view=actor.JarsShown??throw new InvalidOperationException("Original refreshed own view required");
        Need(view.Character==role.Id&&view.Day==day&&view.Schedule==schedule&&view.Revision==0&&view.Free,"exact refreshed current source quote");
    }else Need(actor.JarsShown==null,"actual closed source request retires old quote");
    Need(!frames.Any(f=>Key(f,0,13)||Key(f,0,14)||Key(f,0,53)||Key(f,0,99)),"no source bag/currency/mail output");
    Need(ReferenceEquals(Current(),actor)&&DayNow()==day,"same genuine owner and service day");NoCoin();Same(before,Capture());
    observations.Add(new{Stage=stage,Frames=filtered.Select(f=>new{Kind=f[0],Op=Op(f),Body=Convert.ToHexString(f.AsSpan(16))}).ToArray()});
}
void WriteQuoteReceipt(int day){
    if(!OperatingSystem.IsLinux())throw new PlatformNotSupportedException("Private source receipt requires Linux");
    Need(observations.Count==4&&DayNow()==day,"actual four refusals on same real day");
    var body=JsonSerializer.SerializeToUtf8Bytes(new{Source=Pin,Native=Env("RUST_COMMIT"),Day=day,Slot=1,Cost=2,Refusals=observations});
    Need(body.Length<=8192,"bounded public source receipt");
    using var f=new FileStream(Path.Combine(dir,"stale-paid-quote.json"),new FileStreamOptions{Mode=FileMode.CreateNew,Access=FileAccess.Write,Share=FileShare.None,UnixCreateMode=UnixFileMode.UserRead|UnixFileMode.UserWrite});
    f.Write(body);
}

// A078 source-only C1937 refusal. The fixed output is a genuine original
// catalogue entry; no corresponding equipment or transformer is created.
// Both requested positions are observed empty in the actual selected bag.
const uint EpicOutput=100100843;
var epicObservations=new List<object>();
(ushort Target,ushort Payment) EmptyEpicPositions()
{
    var actor=Current();
    var row=actor.Selected!;
    Need(row.Level==1&&row.Job==2&&row.Slot==0&&CharStore.GetGrowType(row)==1&&
        actor.Town==38&&actor.Area==1&&actor.BackpackInitSent&&!actor.EntryQuestSyncPending&&
        actor.SpecialRunKind==0&&actor.SpecialRunPartyId==0,"actual ordinary current ready owner");
    var actualBag=CharStore.GetInventory(row);
    Need(!actualBag.Any(i=>i.ItemId is EpicChoiceCN.Siroco or EpicChoiceCN.Ozma),
        "actual generated owner holds no transformation ticket");
    var slots=Enumerable.Range(1,128).Where(slot=>!actualBag.Any(i=>i.Slot==slot)).Take(2).ToArray();
    Need(slots.Length==2&&slots[0]!=slots[1],"actual distinct empty bag slots");
    // Metadata-only catalogue assertion. The static material ID is not
    // owned, equipped, inserted, submitted or treated as current material.
    Need(EpicChoiceCN.Resolve(EpicChoiceCN.Siroco,100322826,EpicOutput)!=null,
        "fixed source Siroco catalogue output exists");
    return ((ushort)slots[0],(ushort)slots[1]);
}
async Task RefuseEpicChoice(Peer peer,string stage,bool visible,int day)
{
    Console.WriteLine("CSHARP_A078_EPIC_CHOICE_STAGE:"+stage);
    var actor=Current();
    var slots=EmptyEpicPositions();
    Need(game.Activities.VisibleEventIds().Contains(Event)==visible&&DayNow()==day,"actual source visibility and same day");
    byte[] body=new byte[9];
    BinaryPrimitives.WriteUInt16LittleEndian(body.AsSpan(1),slots.Target);
    BinaryPrimitives.WriteUInt16LittleEndian(body.AsSpan(3),slots.Payment);
    BinaryPrimitives.WriteUInt32LittleEndian(body.AsSpan(5),EpicOutput);
    var before=Capture();
    var frames=await peer.Exchange(1937,body);
    var selected=frames.Where(f=>Key(f,1,1937)||Key(f,0,488)).ToArray();
    byte[] ack=new byte[12];ack[0]=1;BinaryPrimitives.WriteInt32LittleEndian(ack.AsSpan(1),19);
    const string reason="请在土罐商店开放时回到普通城镇，选择背包中的装备和变换器。 原装备和变换器已保留。";
    Need(selected.Length==3&&Key(selected[0],1,1937)&&Key(selected[1],0,488)&&Key(selected[2],0,488)&&
        selected.All(f=>f[15]==0)&&selected[0].AsSpan(16).SequenceEqual(ack)&&
        selected[1].AsSpan(16).SequenceEqual(Feedback(reason,2))&&selected[2].AsSpan(16).SequenceEqual(Feedback(reason,3)),
        "exact source missing transformer rejection and private feedback");
    Need(!frames.Any(f=>Key(f,0,13)||Key(f,0,14)||Key(f,0,53)||Key(f,0,99)),"no source bag/currency/mail output");
    Need(ReferenceEquals(Current(),actor)&&DayNow()==day&&EmptyEpicPositions()==slots,
        "actual same current owner and still empty source positions");
    Same(before,Capture());
    epicObservations.Add(new{Stage=stage,Visible=visible,Frames=selected.Select(f=>new{Kind=f[0],Op=Op(f),Length=f.Length-16,Sha256=Convert.ToHexString(SHA256.HashData(f.AsSpan(16))).ToLowerInvariant()}).ToArray()});
}
void WriteEpicChoiceReceipt(int day)
{
    if(!OperatingSystem.IsLinux())throw new PlatformNotSupportedException("Private source receipt requires Linux");
    Need(epicObservations.Count==4&&DayNow()==day,"four actual source refusals same real day");
    byte[] data=JsonSerializer.SerializeToUtf8Bytes(new{Source=Pin,Native=Env("RUST_COMMIT"),Day=day,Opcode=1937,Output=EpicOutput,Cases=epicObservations});
    Need(data.Length<=8192,"bounded source digest receipt only");
    using var f=new FileStream(Path.Combine(dir,"epic-choice-refusal.json"),new FileStreamOptions{Mode=FileMode.CreateNew,Access=FileAccess.Write,Share=FileShare.None,UnixCreateMode=UnixFileMode.UserRead|UnixFileMode.UserWrite});
    f.Write(data);
}
try{
    if(epicChoiceOnly){
        Configure(false);
        int realDay=DayNow();
        using(var first=await Authenticate("epic-closed-auth")){
            await SelectClosed(first);
            var baseline=Capture();
            await RefuseEpicChoice(first,"closed",false,realDay);
            Configure(true);
            await RefuseEpicChoice(first,"enabled-no-ticket",true,realDay);
            await RefuseEpicChoice(first,"enabled-repeat",true,realDay);
            Configure(false);
            Same(baseline,Capture());
            await Exit(first);
        }
        using(var fresh=await Authenticate("epic-fresh-auth")){
            await SelectClosed(fresh);
            var baseline=Capture();
            await RefuseEpicChoice(fresh,"fresh-closed",false,realDay);
            Same(baseline,Capture());
            await Exit(fresh);
        }
        WriteEpicChoiceReceipt(realDay);
        Console.WriteLine("CSHARP_A078_EPIC_CHOICE_REFUSAL_PASS real_auth=2 source_C1937=4 closed=2 enabled=2 no_transformer=true no_player_write=true no_transform_random_reward=true");
        return;
    }
    if(quoteOnly)Configure(false);
    using var peer=await Authenticate("closed-auth");
    await SelectClosed(peer);
    var open=Configure(true);
    await Refresh(peer,"enabled-heartbeat",true,true,open.Revision);
    int day=Current().JarsShown!.Day;
    await Refresh(peer,"same-day-heartbeat",true,false,open.Revision,day);
    if(quoteOnly){
        NoCoin();
        var first=Current().JarsShown!;
        var firstClosed=Configure(false);
        Need(ReferenceEquals(Current().JarsShown,first),"actual previously published quote still resident before any next request");
        await RefusePaid(peer,"closed-old-quote","商店未开启。",false,firstClosed.Revision,day);
        var fresh=Configure(true);
        await Refresh(peer,"reopened-fresh-heartbeat",true,true,fresh.Revision,day);
        var oldQuote=Current().JarsShown!;
        Configure(false);var reopened=Configure(true);
        Need(ReferenceEquals(Current().JarsShown,oldQuote)&&oldQuote.Schedule!=reopened.Revision,"actual older published quote preserved through operator-only close/reopen");
        await RefusePaid(peer,"reopened-stale-quote","商店状态已更新，请重新选择袖珍罐。",true,reopened.Revision,day);
        await RefusePaid(peer,"refreshed-insufficient","需要土罐的特制金币 ×2，请检查可用数量和道具锁。",true,reopened.Revision,day);
        await RefusePaid(peer,"refreshed-repeat","需要土罐的特制金币 ×2，请检查可用数量和道具锁。",true,reopened.Revision,day);
        var lastClosed=Configure(false);
        await Refresh(peer,"quote-final-closed",false,false,lastClosed.Revision,day);
        await Exit(peer);
        using(var freshPeer=await Authenticate("quote-fresh-auth")){
            await SelectClosed(freshPeer);NoCoin();
            var finalOpen=Configure(true);
            await Refresh(freshPeer,"quote-fresh-ready",true,true,finalOpen.Revision,day);
            var finalClose=Configure(false);
            await Refresh(freshPeer,"quote-fresh-closed",false,false,finalClose.Revision,day);
            await Exit(freshPeer);
        }
        WriteQuoteReceipt(day);
        Console.WriteLine("CSHARP_JAR_SHOP_STALE_QUOTE_PASS actual_auth=2 paid_slot=1 cost=2 actual_C680_refusals=4 closed=1 stale=1 insufficient=2 exact_private_feedback=4 refreshed_panels=3 no_player_write=true no_draw_debit_reward=true");
        return;
    }
    if(revisionOnly){
        var sameActor=Current();
        var renewed=Configure(true);
        Need(renewed.Revision==open.Revision+1&&renewed.Events.SequenceEqual(open.Events),"actual same enabled source profile new revision only");
        await Refresh(peer,"new-revision-heartbeat",true,true,renewed.Revision,day);
        await Refresh(peer,"same-new-revision-heartbeat",true,false,renewed.Revision,day);
        Need(ReferenceEquals(sameActor,Current()),"same actual ready original owner through revision-only update");
    }
    var closed=Configure(false);
    await Refresh(peer,"reclosed-heartbeat",false,false,closed.Revision);
    await Exit(peer);
    if(revisionOnly)Console.WriteLine("CSHARP_JAR_SHOP_REVISION_PASS real_auth=1 original_operator_updates=3 closed_absent=2 n2134_exact=2 same_day_suppressed=2 revision_only_refresh=true no_player_write=true no_buy_draw_reward=true");
    else Console.WriteLine("CSHARP_JAR_SHOP_PANEL_PASS real_auth=1 original_operator_updates=2 closed_absent=2 enabled_n2134=true source_pools=4 free_available=true paid=0 energy=0 same_day_suppressed=true no_player_write=true no_buy_draw_reward=true");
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

