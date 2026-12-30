using FreshRoot;
using MySqlConnector;
using System.Collections.Concurrent;
using System.Reflection;
using System.Security.Cryptography;
using System.IO.Compression;
using System.Buffers.Binary;
using System.Net;
using System.Net.Sockets;
using System.Text;
using System.Text.Json;
using System.Text.Json.Nodes;
using System.Text.RegularExpressions;

// Original source only. Real already-ready generated ordinary owner uses the
// original C1715 activity pulse after operator config change in disposable DB.
// Default mode never sends C681. Optional wrong-town-refusal uses only the
// original ordinary already-ready current owner at the real non-jeweler
// Town; no socket/craft can pass the original location guard, no seed/reward.
const BindingFlags Private=BindingFlags.Instance|BindingFlags.NonPublic;
const string Pin="fd72e69992bcdf9cf46257469944832420df8a28";
void Need(bool ok,string stage){if(!ok)throw new InvalidOperationException("Original Jewel default pulse invariant: "+stage);}
bool wrongTownOnly=args.Length==2&&args[1]=="--wrong-town-refusal";
Need((args.Length==1||wrongTownOnly)&&Environment.GetEnvironmentVariable("SOURCE_COMMIT")==Pin,"exact source/private directory");
string? receiptMode=Environment.GetEnvironmentVariable("CSHARP_JEWEL_WRONG_TOWN_RECEIPT");
Need(receiptMode is null || (wrongTownOnly&&receiptMode=="1"),"optional private refusal receipt mode");
bool writeReceipt=receiptMode=="1";
var receiptRows=new List<object>(4);
Need(Regex.IsMatch(Environment.GetEnvironmentVariable("RUST_COMMIT")??"","^[0-9a-f]{40}$"),"exact native reference");
string Env(string key)=>Environment.GetEnvironmentVariable(key)??throw new InvalidOperationException("Generated fixture required");
string connection=Env("CN100_MYSQL_CONNECTION"),dbUser=Env("RUST_AUTH_TEST_USER");
var options=new MySqlConnectionStringBuilder(connection);
Need(Regex.IsMatch(dbUser,"^audit_[0-9a-f]{12}$")&&options.Server=="127.0.0.1"&&options.Port==33360&&options.UserID==dbUser&&Regex.IsMatch(options.Database,"^dnf100_jewel_default_pulse_source_[0-9]+$"),"isolated original MySQL");
var owner=Env("CN100_TEST_GAME_OWNER");var password=Env("CN100_TEST_GAME_PASSWORD");var mac=Env("CN100_TEST_GAME_MAC");
Need(Regex.IsMatch(owner,"^fixture_[0-9a-f]{12}$")&&Regex.IsMatch(password,"^[0-9a-f]{48}$")&&Regex.IsMatch(mac,"^[0-9a-f]{12}$"),"generated original owner");
var dir=Path.GetFullPath(args[0]);
Need(Directory.Exists(dir)&&Path.GetFileName(dir).StartsWith("jewel-default-pulse-")&&!Directory.Exists(Path.Combine(dir,"world")),"private new fixture directory");
if(writeReceipt){
    string root=Env("RUNNER_TEMP");
    Need(Path.IsPathFullyQualified(root)&&Path.GetFullPath(root)==root&&Path.IsPathFullyQualified(args[0])&&args[0]==dir&&Path.GetDirectoryName(dir)==root&&Regex.IsMatch(Path.GetFileName(dir),"^jewel-default-pulse-[A-Za-z0-9]{6}$"),"exact private generated receipt directory");
    if(OperatingSystem.IsWindows())throw new InvalidOperationException("Optional refusal receipt requires Unix mode");
    Need(Directory.Exists(root)&&new DirectoryInfo(root).LinkTarget is null&&new DirectoryInfo(dir).LinkTarget is null,"private regular directories");
    Need((File.GetUnixFileMode(dir)&(UnixFileMode.GroupRead|UnixFileMode.GroupWrite|UnixFileMode.GroupExecute|UnixFileMode.OtherRead|UnixFileMode.OtherWrite|UnixFileMode.OtherExecute))==0,"private receipt directory mode");
}
var config=new AppConfig();CharStore.InitializeMySql(config);
var log=new FileLog(Path.Combine(dir,"log"));var store=new CharStore(config,log,Path.Combine(dir,"world"));
Need(store.Counts()==(0,0)&&store.CreateAccount(owner,password),"fresh original account");
byte grow=CharStore.NormalizeCareer(2,1);
Need(grow==1&&SkillBranches.HasBranch(2,grow),"ordinary original creation branch");
var role=store.CreateCharacter(owner,"宝戒资料见证",2,0,grow)??throw new InvalidOperationException("Original ordinary creation denied");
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
const ushort JewelEvent=4181;const ushort WorkshopEvent=4179;
Need(!initial.MasterEnabled&&!initial.Events.Single(e=>e.Id==JewelEvent).Enabled,"original factory master and event closed");
Need(!game.Activities.VisibleEventIds().Contains(JewelEvent)&&!game.Activities.VisibleEventIds().Contains(WorkshopEvent),"source jewel alias visibility closed");
var gameLoop=game.RunAsync(listener,stop.Token);
var online=(ConcurrentDictionary<int,GameSession>)typeof(GameServer).GetField("_online",Private)!.GetValue(game)!;
static ushort Op(byte[] f)=>BinaryPrimitives.ReadUInt16LittleEndian(f.AsSpan(1));
static bool Key(byte[] f,byte c,ushort op)=>f[0]==c&&Op(f)==op;
void Same(JsonNode before,JsonNode after)=>Need(JsonNode.DeepEquals(before,after),"read-only panel durable state");
void DefaultWorkshop(JsonNode data){
    var doc=data["Documents"]!.AsArray().SingleOrDefault(d=>d!["Key"]!.GetValue<string>()=="auction-mailbox");
    if(doc is null)return;
    var raw=JsonNode.Parse(doc["Raw"]!.GetValue<string>())!;
    var festival=raw["Festivals"]?[owner];
    Need(festival is null||(festival["FoundSets"]?.GetValue<ulong>()??0)==0&&festival["ActiveRing"] is null,"source genuine default own album and ring");
}
GameSession Current(){
    Need(online.Count==1&&online.TryGetValue(role.Id,out _),"only one original generated online owner");
    var actor=online[role.Id];
    Need(actor.Account==owner&&actor.Selected?.Id==role.Id&&actor.Authed&&actor.Phase=="Town"&&actor.IsLoopback,"actual current same owner");
    return actor;
}
async Task<Peer> Connect(){var peer=new Peer();await peer.Client.ConnectAsync((IPEndPoint)listener.LocalEndpoint);using var timeout=new CancellationTokenSource(TimeSpan.FromSeconds(20));if(!Key(await peer.Read(timeout.Token),1,1))throw new InvalidOperationException("Original connection greeting required");return peer;}
async Task<Peer> Authenticate(string label){
    Console.WriteLine("CSHARP_JEWEL_DEFAULT_PULSE_STAGE:"+label);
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

async Task SelectAndReady(Peer peer,string stage,bool visible=false){
    Console.WriteLine("CSHARP_JEWEL_DEFAULT_PULSE_STAGE:"+stage);
    var select=await peer.Exchange(4,[0,0]);
    Need(select.Any(f=>Key(f,1,4)&&f[16]==1)&&select.Any(f=>Key(f,0,1)),"actual original own selection");
    var actor=Current();
    Need(actor.EntryQuestSyncPending&&!actor.ChannelReconnect&&!actor.ChannelEntryAreaPending,"actual Town entry before ready");
    var before=Capture();DefaultWorkshop(before);
    var ready=await peer.Exchange(1715,new byte[16]);
    actor=Current();
    Need(actor.BackpackInitSent&&!actor.EntryQuestSyncPending,"real Town ready completed");
    var panels=select.Concat(ready).Where(f=>Key(f,0,1198)).ToArray();
    Need(visible ? panels.Length==1&&panels[0].AsSpan(16).SequenceEqual(ZeroPanel()) : panels.Length==0,"source new selection default or closed workshop");
    Same(before,Capture());
}
byte[] ZeroPanel(){
    byte[] data=new byte[37];
    BinaryPrimitives.WriteInt32LittleEndian(data,WorkshopEvent);
    return data;
}
async Task Pulse(Peer peer,string stage,bool visible,bool changed){
    Console.WriteLine("CSHARP_JEWEL_DEFAULT_PULSE_STAGE:"+stage);
    var actor=Current();
    Need(actor.BackpackInitSent&&!actor.EntryQuestSyncPending,"already ready current actor");
    var before=Capture();DefaultWorkshop(before);
    var frames=await peer.Exchange(1715,new byte[16]);
    Need(frames.Any(f=>Key(f,1,1715)&&f[16]==1),"actual original ordinary pulse");
    Need(ReferenceEquals(Current(),actor)&&actor.BackpackInitSent&&!actor.EntryQuestSyncPending,"same ready current actor");
    var panels=frames.Where(f=>Key(f,0,1198)).ToArray();
    if(visible)Need(panels.Length==1&&panels[0].AsSpan(16).SequenceEqual(ZeroPanel()),"exact original default gem mask, 35-recipe album, remaining and expiry");
    else Need(panels.Length==0,"no absent or duplicate Jewel page");
    var visibility=frames.Where(f=>Key(f,0,108)).ToArray();
    Need(visibility.Length==(changed?1:0),"actual activity visibility pulse");
    if(changed){
        Need(visibility[0][15]!=0,"source N108 compressed");
        using var compressed=new MemoryStream(visibility[0],16,visibility[0].Length-16);
        using var decoder=new ZLibStream(compressed,CompressionMode.Decompress);
        using var raw=new MemoryStream();decoder.CopyTo(raw);
        Need(raw.ToArray().SequenceEqual(game.Activities.VisibilityPacket()),"exact original emitted activity alias list");
    }
    Need(!frames.Any(f=>Key(f,1,681)||Key(f,1,1288)||Key(f,0,2)||Key(f,0,14)||Key(f,0,99)),"no jewel mutation, town speed, bag or mail publication");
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
    Console.WriteLine("CSHARP_JEWEL_DEFAULT_PULSE_STAGE:"+(enabled?"operator-enable":"operator-close"));
    var before=Capture();
    var prior=game.Activities.Read();
    var original=prior.Events.Single(e=>e.Id==JewelEvent);
    // Isolated source operator configuration only. Keep actual dates, use
    // normal source wall clock and visibility, not a test timestamp.
    var updated=game.Activities.Update(prior.Revision,enabled,prior.Events.Select(e=>e with{Enabled=enabled&&e.Id==JewelEvent}).ToArray());
    var actual=updated.Events.Single(e=>e.Id==JewelEvent);
    Need(updated.Revision==prior.Revision+1&&updated.MasterEnabled==enabled&&actual.Enabled==enabled&&
        actual.StartUtc==original.StartUtc&&actual.EndUtc==original.EndUtc&&updated.Events.Where(e=>e.Enabled).All(e=>e.Id==JewelEvent),"original operator settings only");
    // Optional wrong-town mode matches the actual narrow native profile
    // even when master is closed; retain historical one-argument mode.
    if(wrongTownOnly)Need(actual.StartUtc is null&&actual.EndUtc is null&&updated.Events.Any(e=>e.Id==2403&&!e.Enabled)&&updated.Events.All(e=>e.Enabled==(enabled&&e.Id==JewelEvent)),"exact isolated wrong-town raw flags");
    var now=DateTimeOffset.UtcNow;
    int day=(int)typeof(GameServer).GetMethod("FestivalDay",BindingFlags.Static|BindingFlags.NonPublic)!.Invoke(null,[now])!;
    Need(day==DateOnly.FromDateTime(now.ToOffset(TimeSpan.FromHours(8)).DateTime.AddHours(-6)).DayNumber&&day>0,"actual original wall-clock FestivalDay");
    Need(game.Activities.Enabled(JewelEvent)==enabled,"original operator visibility only");
    Need(game.Activities.VisibleEventIds().Contains(JewelEvent)==enabled&&game.Activities.VisibleEventIds().Contains(WorkshopEvent)==enabled,"original source implicit workshop alias visibility");
    Same(before,Capture());
}
int RealDay(){
    var now=DateTimeOffset.UtcNow;
    int day=(int)typeof(GameServer).GetMethod("FestivalDay",BindingFlags.Static|BindingFlags.NonPublic)!.Invoke(null,[now])!;
    Need(day==DateOnly.FromDateTime(now.ToOffset(TimeSpan.FromHours(8)).DateTime.AddHours(-6)).DayNumber&&day>0,"actual source service day");
    return day;
}
byte[] FeedbackBody(string text,byte mode){
    byte[] raw=Encoding.GetEncoding(54936).GetBytes(text);
    var body=new byte[5+raw.Length];body[0]=mode;
    BinaryPrimitives.WriteInt32LittleEndian(body.AsSpan(1),raw.Length);raw.CopyTo(body,5);
    return body;
}
string Digest(byte[] frame)=>Convert.ToHexString(SHA256.HashData(frame.AsSpan(16))).ToLowerInvariant();
async Task WrongTownRefusal(Peer peer,string stage,bool visible,int day){
    Console.WriteLine("CSHARP_JEWEL_WRONG_TOWN_STAGE:"+stage);
    var actor=Current();
    Need(actor.BackpackInitSent&&!actor.EntryQuestSyncPending&&actor.Town==38&&actor.Area==1&&
        actor.Town!=WorldTreeStory.Town&&RealDay()==day,"actual ordinary current own non-jeweler Town");
    Need(game.Activities.VisibleEventIds().Contains(JewelEvent)==visible&&game.Activities.VisibleEventIds().Contains(WorkshopEvent)==visible,"actual source alias visibility");
    Need(!CharStore.GetInventory(actor.Selected!).Any(i=>i.Count>0&&FestivalRules.Gems.Any(g=>g.Item==i.ItemId)),"no earned or seeded composition materials");
    var before=Capture();DefaultWorkshop(before);
    // Actual original C681 4179 workshop body, a valid three-distinct-bit
    // choice; genuine current ordinary Town is not source Jeweler Town.
    // Original HandleJewel03 location guard must reject before any cost.
    var request=new byte[8];
    BinaryPrimitives.WriteUInt32LittleEndian(request,WorkshopEvent);
    BinaryPrimitives.WriteInt32LittleEndian(request.AsSpan(4),7);
    var frames=await peer.Exchange(681,request);
    Need(ReferenceEquals(Current(),actor)&&actor.BackpackInitSent&&!actor.EntryQuestSyncPending&&RealDay()==day,"same actual current ready owner/day");
    var panel=frames.Where(f=>Key(f,0,1198)).ToArray();
    if(visible)Need(panel.Length==1&&panel[0][15]==0&&panel[0].AsSpan(16).SequenceEqual(ZeroPanel()),"source own default workshop projection before refusal");
    else Need(panel.Length==0,"source closed workshop no panel");
    const string hint="精灵宝戒 · 本次未扣宝石，请到精灵村佩雅诺身边";
    var feedback=frames.Where(f=>Key(f,0,488)).ToArray();
    Need(feedback.Length==2&&feedback[0][15]==0&&feedback[1][15]==0&&
        feedback[0].AsSpan(16).SequenceEqual(FeedbackBody(hint,2))&&
        feedback[1].AsSpan(16).SequenceEqual(FeedbackBody(hint,3)),"exact private original wrong-town detail and summary");
    var expectedAck=new byte[47];
    BinaryPrimitives.WriteUInt16LittleEndian(expectedAck.AsSpan(1),19);
    request.CopyTo(expectedAck,3);
    var ack=frames.Where(f=>Key(f,1,681)).ToArray();
    Need(ack.Length==1&&ack[0][15]==0&&ack[0].AsSpan(16).SequenceEqual(expectedAck),"source exact original 47-byte Fail19 request echo");
    Need(Array.IndexOf(frames,feedback[0])<Array.IndexOf(frames,feedback[1])&&
        Array.IndexOf(frames,feedback[1])<Array.IndexOf(frames,ack[0])&&
        (!visible||Array.IndexOf(frames,panel[0])<Array.IndexOf(frames,feedback[0])),"actual original default panel/private feedback/refusal order");
    Need(!frames.Any(f=>Key(f,0,108)||Key(f,0,2)||Key(f,0,14)||Key(f,0,99)||
        Key(f,0,2163)||Key(f,1,1288)),"no actual visibility change, ring effect, bag, tree or reward response");
    Same(before,Capture());DefaultWorkshop(Capture());
    // Capture only fixed packet digests already validated above, never source owner data.
    if(writeReceipt)receiptRows.Add(new{Stage=stage,Visible=visible,Panel=visible?Digest(panel[0]):null,Detail=Digest(feedback[0]),Summary=Digest(feedback[1]),Ack=Digest(ack[0])});
}
try{
    if(wrongTownOnly){
        // Source factory master is closed but may retain other raw enabled
        // flags. Use the real local operator to isolate before first auth.
        Configure(false);
        using var peer=await Authenticate("closed-auth");
        await SelectAndReady(peer,"closed-entry");
        await Pulse(peer,"closed-pulse",false,false);
        int day=RealDay();
        var baseline=Capture();DefaultWorkshop(baseline);
        await WrongTownRefusal(peer,"closed-refusal",false,day);
        Configure(true);
        Need(game.Activities.Read().Events.Any(e=>e.Id==2403&&!e.Enabled),"explicit original dust off");
        await Pulse(peer,"enabled-pulse",true,true);
        await WrongTownRefusal(peer,"enabled-refusal",true,day);
        await WrongTownRefusal(peer,"enabled-repeat-refusal",true,day);
        Configure(false);
        await Pulse(peer,"closed-again-pulse",false,true);
        await WrongTownRefusal(peer,"reclosed-refusal",false,day);
        Same(baseline,Capture());await Exit(peer);
        Need(online.Count==0&&RealDay()==day,"all generated owner sockets retired on real day");
        if(writeReceipt){
            if(OperatingSystem.IsWindows())throw new InvalidOperationException("Optional refusal receipt requires Unix mode");
            Need(receiptRows.Count==4,"four actual verified refusal receipt rows");
            byte[] bytes=JsonSerializer.SerializeToUtf8Bytes(new{SourceCommit=Pin,RustCommit=Env("RUST_COMMIT"),ServiceDay=day,Cases=receiptRows});
            Need(bytes.Length<=4096,"bounded fixed receipt");
            using var output=new FileStream(Path.Combine(dir,"jewel-wrong-town-receipt.json"),new FileStreamOptions{Mode=FileMode.CreateNew,Access=FileAccess.Write,Share=FileShare.None,UnixCreateMode=UnixFileMode.UserRead|UnixFileMode.UserWrite});
            output.Write(bytes);output.Flush(true);
        }
        Console.WriteLine("CSHARP_JEWEL_WRONG_TOWN_PASS real_auth=1 real_c681=4 closed_panel_absent=2 enabled_default_panel=2 exact_fail19=4 private_feedback=8 no_material_or_ring=true no_player_write=true no_tree_or_reward=true");
    }else{
    using(var peer=await Authenticate("closed-auth")){
        await SelectAndReady(peer,"closed-entry");
        await Pulse(peer,"closed-pulse",false,false);
        Configure(true);
        await Pulse(peer,"enabled-pulse",true,true);
        await Pulse(peer,"repeat-pulse",false,false);
        Configure(true); // same active ID, actual operator revision only
        await Pulse(peer,"same-active-revision",false,false);
        Configure(false);
        await Pulse(peer,"closed-again-pulse",false,true);
        Configure(true);
        await Pulse(peer,"reopened-pulse",true,true);
        await Exit(peer);
    }
    using(var active=await Authenticate("fresh-active-auth")){
        await SelectAndReady(active,"fresh-active-entry",true);
        Configure(false);
        await Pulse(active,"final-close-pulse",false,true);
        await Exit(active);
    }
    using(var closed=await Authenticate("fresh-closed-auth")){
        await SelectAndReady(closed,"fresh-closed-entry");
        await Exit(closed);
    }
    Need(online.Count==0,"all generated owner sockets retired");
    Console.WriteLine("CSHARP_JEWEL_DEFAULT_PULSE_PASS real_auth=3 source_operator_updates=5 ready_pulses=7 pulse_n1198_exact=2 pulse_n1198_absent=5 selection_n1198_exact=1 selection_n1198_absent=2 pulse_no_write=7 operator_no_player_write=5 no_craft_ring_bag_mail_reward=true");
    }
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

