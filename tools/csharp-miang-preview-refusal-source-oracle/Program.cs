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
using System.Security.Cryptography;

// Original source only. Genuine own ordinary ready role with no held compass,
// placed preview, funding or active run. Exact source C1782 refusal/empty
// remove only; never enter, move, pay, alter assets or create a preview.
const BindingFlags Private=BindingFlags.Instance|BindingFlags.NonPublic;
const string Pin="fd72e69992bcdf9cf46257469944832420df8a28";
void Need(bool ok,string stage){if(!ok)throw new InvalidOperationException("Original Miang no-preview refusal invariant: "+stage);}
bool noInputCraftOnly=args.Length==2&&args[1]=="--no-input-craft-refusals";
Need((args.Length==1||noInputCraftOnly)&&Environment.GetEnvironmentVariable("SOURCE_COMMIT")==Pin,"exact source/private directory");
Need(Regex.IsMatch(Environment.GetEnvironmentVariable("RUST_COMMIT")??"","^[0-9a-f]{40}$"),"exact native reference");
string Env(string key)=>Environment.GetEnvironmentVariable(key)??throw new InvalidOperationException("Generated fixture required");
string connection=Env("CN100_MYSQL_CONNECTION"),dbUser=Env("RUST_AUTH_TEST_USER");
var options=new MySqlConnectionStringBuilder(connection);
Need(Regex.IsMatch(dbUser,"^audit_[0-9a-f]{12}$")&&options.Server=="127.0.0.1"&&options.Port==33360&&options.UserID==dbUser&&Regex.IsMatch(options.Database,"^dnf100_miang_preview_refusal_source_[0-9]+$"),"isolated original MySQL");
var owner=Env("CN100_TEST_GAME_OWNER");var password=Env("CN100_TEST_GAME_PASSWORD");var mac=Env("CN100_TEST_GAME_MAC");
Need(Regex.IsMatch(owner,"^fixture_[0-9a-f]{12}$")&&Regex.IsMatch(password,"^[0-9a-f]{48}$")&&Regex.IsMatch(mac,"^[0-9a-f]{12}$"),"generated original owner");
var dir=Path.GetFullPath(args[0]);
if(!OperatingSystem.IsLinux())throw new InvalidOperationException("Private source fixture requires Linux");
string root=Env("RUNNER_TEMP");
var info=new DirectoryInfo(dir);var parent=new DirectoryInfo(root);
Need(Path.IsPathFullyQualified(root)&&Path.GetFullPath(root)==root&&args[0]==dir&&
    parent.Exists&&parent.LinkTarget is null&&info.Exists&&info.LinkTarget is null&&
    info.Parent?.FullName==root&&Regex.IsMatch(info.Name,"^miang-preview-refusal-[A-Za-z0-9]{6}$")&&
    !Directory.Exists(Path.Combine(dir,"world"))&&
    File.GetUnixFileMode(dir)==(UnixFileMode.UserRead|UnixFileMode.UserWrite|UnixFileMode.UserExecute),
    "exact private direct source fixture directory");
// Optional future native comparator: only fixed validated source-frame digests,
// never generated owner IDs, packets, inventory, state, or original source fixture.
// Keep the ordinary one-argument original path unchanged.
string? receiptFlag=Environment.GetEnvironmentVariable("F212_SOURCE_RECEIPT");
Need((receiptFlag is null or "1")&&(!noInputCraftOnly||receiptFlag is null),"optional source receipt mode");
string? groupReceiptFlag=Environment.GetEnvironmentVariable("F213_GROUP_SOURCE_RECEIPT");
Need(groupReceiptFlag is null || (noInputCraftOnly&&groupReceiptFlag=="1"),"optional grouped source receipt mode");
var sourceCases=new List<object>();
var groupSourceCases=new List<object>();
void SaveGroupSourceReceipt(int day){
    if(groupReceiptFlag is null)return;
    if(!OperatingSystem.IsLinux())throw new InvalidOperationException("Private group source receipt requires Linux");
    Need(Directory.Exists(root)&&new DirectoryInfo(root).LinkTarget is null&&Directory.Exists(dir)&&new DirectoryInfo(dir).LinkTarget is null&&
        File.GetUnixFileMode(dir)==(UnixFileMode.UserRead|UnixFileMode.UserWrite|UnixFileMode.UserExecute),"actual private group source receipt directory retained");
    Need(groupSourceCases.Count==20,"exact grouped source refusal receipt");
    byte[] bytes=JsonSerializer.SerializeToUtf8Bytes(new{SourceCommit=Pin,RustCommit=Env("RUST_COMMIT"),ServiceDay=day,
        Scope="F213-F217 original current ordinary no held jade/compass or placement refusal only",Cases=groupSourceCases});
    Need(bytes.Length<=16384,"bounded private group source receipt");
    using var output=new FileStream(Path.Combine(dir,"group-source-receipt.json"),
        new FileStreamOptions{Mode=FileMode.CreateNew,Access=FileAccess.Write,Share=FileShare.None,
            UnixCreateMode=UnixFileMode.UserRead|UnixFileMode.UserWrite});
    output.Write(bytes);output.Flush(true);
}
void SaveSourceReceipt(int day){
    if(receiptFlag is null)return;
    if(!OperatingSystem.IsLinux())throw new InvalidOperationException("Private source receipt requires Linux");
    Need(Directory.Exists(root)&&new DirectoryInfo(root).LinkTarget is null&&Directory.Exists(dir)&&new DirectoryInfo(dir).LinkTarget is null&&
        File.GetUnixFileMode(dir)==(UnixFileMode.UserRead|UnixFileMode.UserWrite|UnixFileMode.UserExecute),"actual private source receipt directory retained");
    Need(sourceCases.Count==9,"exact source refusal/remove case receipt");
    byte[] bytes=JsonSerializer.SerializeToUtf8Bytes(new{SourceCommit=Pin,RustCommit=Env("RUST_COMMIT"),ServiceDay=day,
        Scope="F212 original current ordinary no compass/preview refusal and empty remove only",Cases=sourceCases});
    Need(bytes.Length<=16384,"bounded private source receipt");
    using var output=new FileStream(Path.Combine(dir,"source-receipt.json"),
        new FileStreamOptions{Mode=FileMode.CreateNew,Access=FileAccess.Write,Share=FileShare.None,
            UnixCreateMode=UnixFileMode.UserRead|UnixFileMode.UserWrite});
    output.Write(bytes);output.Flush(true);
}
var config=new AppConfig();CharStore.InitializeMySql(config);
var log=new FileLog(Path.Combine(dir,"log"));var store=new CharStore(config,log,Path.Combine(dir,"world"));
Need(store.Counts()==(0,0)&&store.CreateAccount(owner,password),"fresh original account");
byte grow=CharStore.NormalizeCareer(2,1);
Need(grow==1&&SkillBranches.HasBranch(2,grow),"ordinary original creation branch");
var role=store.CreateCharacter(owner,"司南拒绝证",2,0,grow)??throw new InvalidOperationException("Original ordinary creation denied");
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
const ushort ControlEvent=2535;
Need(!initial.MasterEnabled&&!game.Activities.Enabled(ControlEvent),"original factory Miang master closed");
Need(!game.Activities.VisibleEventIds().Contains(ControlEvent),"original source Miang closed visibility");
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
    Console.WriteLine("CSHARP_MIANG_PREVIEW_REFUSAL_STAGE:"+label);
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
void NoCompass(GameSession actor){
    var selected=actor.Selected??throw new InvalidOperationException("Actual current original role required");
    Need(JadeInventory.ReadCompasses(selected).Count==0,"actual own ordinary role holds no compass");
    Need(actor.Phase=="Town"&&actor.MiangPlacedSlot==-1&&actor.MiangPlacedOwner==0&&actor.MiangPreview==null&&
        actor.MiangFundingPrice==0&&actor.MiangRun==null,"actual original no preview/funding/active run");
}
async Task SelectAndReady(Peer peer,int day){
    Console.WriteLine("CSHARP_MIANG_PREVIEW_REFUSAL_STAGE:closed-entry");
    var select=await peer.Exchange(4,[0,0]);
    Need(select.Any(f=>Key(f,1,4)&&f[16]==1)&&select.Any(f=>Key(f,0,1)),"actual original own selection");
    var actor=Current();
    Need(actor.EntryQuestSyncPending&&!actor.ChannelReconnect&&!actor.ChannelEntryAreaPending,"actual Town entry before ready");
    var before=Capture();
    var ready=await peer.Exchange(1715,new byte[16]);actor=Current();
    Need(ready.Any(f=>Key(f,1,1715)&&f[16]==1)&&actor.BackpackInitSent&&!actor.EntryQuestSyncPending,"real Town ready completed");
    Need(Day()==day,"same actual source day");
    NoCompass(actor);Same(before,Capture());
}
void Configure(bool enabled,int day){
    Console.WriteLine("CSHARP_MIANG_PREVIEW_REFUSAL_STAGE:"+(enabled?"operator-enable":"operator-close"));
    var before=Capture();var prior=game.Activities.Read();
    var original=prior.Events.Single(e=>e.Id==ControlEvent);
    var updated=game.Activities.Update(prior.Revision,enabled,
        prior.Events.Select(e=>e with{Enabled=enabled&&e.Id==ControlEvent}).ToArray());
    var entry=updated.Events.Single(e=>e.Id==ControlEvent);
    Need(updated.Revision==prior.Revision+1&&updated.MasterEnabled==enabled&&entry.Enabled==enabled&&
        entry.StartUtc==original.StartUtc&&entry.EndUtc==original.EndUtc&&
        updated.Events.Where(e=>e.Enabled).All(e=>e.Id==ControlEvent)&&
        updated.Events.Any(e=>e.Id==2403&&!e.Enabled),"exact source isolated Miang operator setting");
    Need(game.Activities.Enabled(ControlEvent)==enabled&&game.Activities.VisibleEventIds().Contains(ControlEvent)==enabled,
        "actual source Miang visibility and enable predicate");
    Need(Day()==day,"same actual source service day");Same(before,Capture());
}
async Task Pulse(Peer peer,string stage,int day){
    Console.WriteLine("CSHARP_MIANG_PREVIEW_REFUSAL_STAGE:"+stage);
    var before=Capture();var actor=Current();
    var frames=await peer.Exchange(1715,new byte[16]);
    Need(frames.Any(f=>Key(f,1,1715)&&f[16]==1)&&ReferenceEquals(Current(),actor)&&actor.BackpackInitSent&&!actor.EntryQuestSyncPending,"same actual current ready owner");
    var visibility=frames.Where(f=>Key(f,0,108)).ToArray();
    Need(visibility.Length==1&&visibility[0][15]!=0,"actual source changed compressed visibility");
    using var compressed=new MemoryStream(visibility[0],16,visibility[0].Length-16);
    using var decoder=new ZLibStream(compressed,CompressionMode.Decompress);
    using var raw=new MemoryStream();decoder.CopyTo(raw);
    Need(raw.ToArray().SequenceEqual(game.Activities.VisibilityPacket()),"exact actual original visibility list");
    Need(!frames.Any(f=>Key(f,0,14)||Key(f,0,99)||Key(f,0,28)||Key(f,0,29)||Key(f,1,1782)),"no bag, mail or run output");
    Need(Day()==day,"same actual service day");NoCompass(actor);Same(before,Capture());
}
byte[] DungeonAck(uint result,byte action,int slot)=>[1,..BitConverter.GetBytes(result),action,..BitConverter.GetBytes(slot)];
byte[] ClosedFeedback(byte kind){
    var raw=Encoding.GetEncoding(54936).GetBytes("云上长安战未央当前未开启，未消耗物品。");
    return [kind,..BitConverter.GetBytes(raw.Length),..raw];
}
async Task RefuseOrRemove(Peer peer,string label,byte action,bool enabled,int day,JsonNode baseline){
    Console.WriteLine("CSHARP_MIANG_PREVIEW_REFUSAL_STAGE:"+label);
    var actor=Current();
    Need(actor.BackpackInitSent&&!actor.EntryQuestSyncPending&&Day()==day&&game.Activities.Enabled(ControlEvent)==enabled,"actual same intended source active/closed ordinary owner");
    NoCompass(actor);
    var before=Capture();Same(baseline,before);
    const int slot=0; // actual owner has no compass in any slot; no fabricated slot/instance asset
    var frames=await peer.Exchange(1782,[action,..BitConverter.GetBytes(slot)]);
    bool empty=action==1||!enabled;
    bool closedRefusal=!enabled&&action!=1;
    uint result=action==1?0u:4u;
    Need(frames.Length==(empty?2:1)+(closedRefusal?2:0),"exact source refusal/remove response count");
    int index=0;
    if(empty){
        Need(Key(frames[index],0,1927)&&frames[index][15]==0&&frames[index].AsSpan(16).SequenceEqual(new byte[]{1}),"actual original empty preview N1927");
        index++;
    }
    Need(Key(frames[index],1,1782)&&frames[index][15]==0&&frames[index].AsSpan(16).SequenceEqual(DungeonAck(result,action,slot)),"exact original 10-byte result/action/slot ACK");
    index++;
    if(closedRefusal){
        Need(Key(frames[index],0,488)&&Key(frames[index+1],0,488)&&frames[index][15]==0&&frames[index+1][15]==0&&
            frames[index].AsSpan(16).SequenceEqual(ClosedFeedback(2))&&frames[index+1].AsSpan(16).SequenceEqual(ClosedFeedback(3)),
            "exact original private closed refusal detail/summary");
    }
    Need(ReferenceEquals(Current(),actor)&&Day()==day,"same actual source actor and service day");
    NoCompass(actor);Same(before,Capture());
    if(receiptFlag is not null)sourceCases.Add(new{Case=label,Action=action,Slot=slot,Enabled=enabled,Result=result,
        Frames=frames.Select(f=>new{Category=f[0],Opcode=Op(f),BodyLength=f.Length-16,
            Sha256=Convert.ToHexString(SHA256.HashData(f.AsSpan(16))).ToLowerInvariant()}).ToArray()});
}
// Optional independent no-input scope: no mutation or genuine asset is requested.
// Every case has actual absent jades/compasses and no placed preview or funding.
async Task NoInputCraftRefusals(Peer peer,string phase,bool enabled,int day,JsonNode baseline){
    var cases=new (string Label,ushort Opcode,byte[] Body)[]{
        ("odd-compound",1783,[0,..BitConverter.GetBytes(0),..BitConverter.GetBytes(0),..BitConverter.GetBytes(1),..BitConverter.GetBytes(0),..BitConverter.GetBytes(0)]),
        ("odd-seal",1784,new byte[12]),
        ("compass-compound",1822,[..BitConverter.GetBytes(0),..BitConverter.GetBytes(0),..BitConverter.GetBytes(1),..BitConverter.GetBytes(0),..BitConverter.GetBytes(2),..BitConverter.GetBytes(0),..BitConverter.GetBytes(3),..BitConverter.GetBytes(0)]),
        ("compass-fusion",1823,new byte[12]),
        ("funding-no-preview",1891,new byte[4])
    };
    foreach(var test in cases){
        Console.WriteLine("CSHARP_MIANG_PREVIEW_REFUSAL_STAGE:"+phase+"-"+test.Label);
        var actor=Current();
        Need(actor.BackpackInitSent&&!actor.EntryQuestSyncPending&&Day()==day&&game.Activities.Enabled(ControlEvent)==enabled,"actual current own source context");
        NoCompass(actor);
        Need(JadeInventory.Read(actor.Selected!).Count==0,"actual no held jade inputs");
        Same(baseline,Capture());
        var frames=await peer.Exchange(test.Opcode,test.Body);
        bool funding=test.Opcode==1891;
        Need(frames.Length==(enabled?1:funding?4:3),"exact no-input source count");
        int index=0;
        if(!enabled&&funding){
            Need(Key(frames[index],0,1927)&&frames[index][15]==0&&frames[index].AsSpan(16).SequenceEqual(new byte[]{1}),"closed source empty preview");
            index++;
        }
        byte[] ack=funding?[0,19,0]:[1,..BitConverter.GetBytes(4u),..BitConverter.GetBytes(-1)];
        Need(Key(frames[index],1,test.Opcode)&&frames[index][15]==0&&frames[index].AsSpan(16).SequenceEqual(ack),"exact no-input source ACK");
        index++;
        if(!enabled)
            Need(Key(frames[index],0,488)&&Key(frames[index+1],0,488)&&frames[index][15]==0&&frames[index+1][15]==0&&
                frames[index].AsSpan(16).SequenceEqual(ClosedFeedback(2))&&frames[index+1].AsSpan(16).SequenceEqual(ClosedFeedback(3)),
                "exact closed own refusal detail and summary");
        Need(ReferenceEquals(Current(),actor)&&Day()==day,"same current original owner/day");
        NoCompass(actor);
        Need(JadeInventory.Read(actor.Selected!).Count==0,"still no held jade inputs");
        Same(baseline,Capture());
        if(groupReceiptFlag is not null)groupSourceCases.Add(new{Case=phase+"-"+test.Label,Opcode=test.Opcode,Enabled=enabled,
            Frames=frames.Select(f=>new{Category=f[0],Opcode=Op(f),BodyLength=f.Length-16,
                Sha256=Convert.ToHexString(SHA256.HashData(f.AsSpan(16))).ToLowerInvariant()}).ToArray()});
    }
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

try{
    int day=Day();Need(day>0,"actual service day");
    Configure(false,day);
    JsonNode baseline;
    if(noInputCraftOnly){
        using(var peer=await Authenticate("craft-closed-auth")){
            await SelectAndReady(peer,day);
            baseline=Capture();
            await NoInputCraftRefusals(peer,"closed-craft",false,day,baseline);
            Configure(true,day);await Pulse(peer,"active-craft-pulse",day);
            await NoInputCraftRefusals(peer,"active-craft",true,day,baseline);
            Configure(false,day);await Pulse(peer,"reclosed-craft-pulse",day);
            await NoInputCraftRefusals(peer,"reclosed-craft",false,day,baseline);
            await Exit(peer);Same(baseline,Capture());
        }
        using(var fresh=await Authenticate("fresh-closed-craft-auth")){
            await SelectAndReady(fresh,day);Same(baseline,Capture());
            await NoInputCraftRefusals(fresh,"fresh-closed-craft",false,day,baseline);
            await Exit(fresh);Same(baseline,Capture());
        }
        Need(online.Count==0&&Day()==day,"same-day normal source owner retired");
        SaveGroupSourceReceipt(day);
        Console.WriteLine("CSHARP_MIANG_NO_INPUT_CRAFT_REFUSAL_PASS real_auth=2 exact_source_cases=20 closed=15 active=5 no_jades_compasses_preview_funding_run=true no_player_write=true");
        return;
    }
    using(var peer=await Authenticate("closed-auth")){
        await SelectAndReady(peer,day);
        baseline=Capture();
        await RefuseOrRemove(peer,"closed-place",0,false,day,baseline);
        await RefuseOrRemove(peer,"closed-enter",2,false,day,baseline);
        await RefuseOrRemove(peer,"closed-remove-empty",1,false,day,baseline);
        Configure(true,day);await Pulse(peer,"active-pulse",day);
        await RefuseOrRemove(peer,"active-place-no-compass",0,true,day,baseline);
        await RefuseOrRemove(peer,"active-enter-no-preview",2,true,day,baseline);
        await RefuseOrRemove(peer,"active-remove-empty",1,true,day,baseline);
        Configure(false,day);await Pulse(peer,"reclosed-pulse",day);
        await RefuseOrRemove(peer,"reclosed-enter",2,false,day,baseline);
        await Exit(peer);Same(baseline,Capture());
    }
    using(var fresh=await Authenticate("fresh-closed-auth")){
        await SelectAndReady(fresh,day);Same(baseline,Capture());
        await RefuseOrRemove(fresh,"fresh-closed-place",0,false,day,baseline);
        await RefuseOrRemove(fresh,"fresh-closed-remove-empty",1,false,day,baseline);
        await Exit(fresh);Same(baseline,Capture());
    }
    Need(online.Count==0&&Day()==day,"same-day normal source owner retired");
    SaveSourceReceipt(day);
    Console.WriteLine("CSHARP_MIANG_PREVIEW_REFUSAL_PASS real_auth=2 source_C1782=9 closed_denial=4 active_no_ticket=2 empty_remove=3 no_actual_entry_compass_funding_reward=true no_player_write=true");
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

