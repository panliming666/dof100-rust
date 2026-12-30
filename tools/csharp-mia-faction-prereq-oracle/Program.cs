using FreshRoot;
using MySqlConnector;
using System.Buffers.Binary;
using System.Collections.Concurrent;
using System.Net;
using System.Net.Sockets;
using System.Reflection;
using System.Text;
using System.Text.Json;
using System.Text.Json.Nodes;
using System.Text.RegularExpressions;

// Source-only ordinary actual faction prerequisite and held communicator fixture. No production edits,
// activity opening, new item authority or external server. Snapshot evidence
// is private synthetic data and must never be uploaded or printed.
const BindingFlags Hidden=BindingFlags.Instance|BindingFlags.NonPublic;
const uint item=10312154, quest=12121, boardQuest=12122, question=3868, branch=3870;
const int delay=3000;
string phase="arguments";
try{
if(args.Length!=1)throw new ArgumentException("Explicit private evidence output required");
phase="pins";
var source=Environment.GetEnvironmentVariable("SOURCE_COMMIT")!;
var rust=Environment.GetEnvironmentVariable("RUST_COMMIT")!;
if(source!="fd72e69992bcdf9cf46257469944832420df8a28"||!Regex.IsMatch(rust,"^[a-f0-9]{40}$"))
    throw new InvalidDataException("Pinned source and native commits");
phase="fixture-config";
var connection=Environment.GetEnvironmentVariable("CN100_MYSQL_CONNECTION")!;
var dbUser=Environment.GetEnvironmentVariable("RUST_AUTH_TEST_USER")!;
var owner=Environment.GetEnvironmentVariable("CN100_TEST_GAME_OWNER")!;
var password=Environment.GetEnvironmentVariable("CN100_TEST_GAME_PASSWORD")!;
var mac=Environment.GetEnvironmentVariable("CN100_TEST_GAME_MAC")!;
var options=new MySqlConnectionStringBuilder(connection);
if(options.Server!="127.0.0.1"||options.Port!=33360||options.UserID!=dbUser||
    !Regex.IsMatch(dbUser,"^cn100_audit_[0-9a-f]{12}$")||
    !Regex.IsMatch(options.Database,"^dnf100_mia_faction_source_[0-9]+$")||
    !Regex.IsMatch(options.Password,"^[0-9a-f]{48}$")||
    !Regex.IsMatch(owner,"^fixture_[0-9a-f]{12}$")||
    !Regex.IsMatch(password,"^[0-9a-f]{48}$")||!Regex.IsMatch(mac,"^[0-9a-f]{12}$"))
    throw new InvalidDataException("Dedicated source fixture only");
phase="source-init";
Encoding.RegisterProvider(CodePagesEncodingProvider.Instance);
var dir=Path.GetDirectoryName(Path.GetFullPath(args[0]))!;
Directory.CreateDirectory(dir);
var config=new AppConfig();
CharStore.InitializeMySql(config);
var log=new FileLog(Path.Combine(dir,"source-log"));
var worldDir=Path.Combine(dir,"source-world");
var store=new CharStore(config,log,worldDir);
if(store.Counts()!=(0,0)||!store.CreateAccount(owner,password))
    throw new InvalidDataException("Fresh generated source account required");

phase="source-definition";
if(CharStore.AirshipItem!=item || CharStore.BoardAirshipQuest!=boardQuest ||
   CharStore.AirshipCooldownMs!=delay || CharStore.AirshipCooldownKey!="airship_used_at_ms" ||
   CharStore.CategoryRange(item).Start!=65)
    throw new InvalidDataException("Original ordinary communicator definition");
phase="source-role";
// The only controlled fixture change is source's original level setter;
// no completed/accepted quest, communicator, location or cooldown is seeded.
var created=store.CreateCharacter(owner,"MiaFixture",0,0,0)!;
var current=store.SetLevel(owner,created.Id,96)!;
if(current.Level!=96 || CharStore.GetCompletedQuests(current).Count!=0 ||
   CharStore.GetInventory(current).Any(i=>i.ItemId==item) ||
   JsonNode.Parse(current.StateJson)?[CharStore.AirshipCooldownKey]!=null ||
   CharStore.UsedAirshipItem(current))
    throw new InvalidDataException("Original controlled level only");

phase="source-sql";
using var sql=new MySqlConnection(connection);
sql.Open();
string Scalar(string command){using var q=new MySqlCommand(command,sql);return q.ExecuteScalar()?.ToString()??throw new InvalidDataException("Source scalar missing");}
string[] Rows(string command){using var q=new MySqlCommand(command,sql);using var r=q.ExecuteReader();var rows=new List<string>();while(r.Read())rows.Add(r.GetString(0));return rows.ToArray();}
object Capture(){
    var accounts=Rows("SELECT snapshot_json FROM cn100_accounts ORDER BY ordinal_value,account_id");
    var roles=Rows("SELECT snapshot_json FROM cn100_characters ORDER BY ordinal_value,character_id");
    var docs=new List<object>();
    using(var q=new MySqlCommand("SELECT document_key,revision,payload FROM cn100_documents ORDER BY document_key",sql))
    using(var r=q.ExecuteReader())while(r.Read())docs.Add(new{Key=r.GetString(0),Revision=r.GetInt64(1),Raw=r.GetString(2)});
    return new{Revision=long.Parse(Scalar("SELECT revision FROM cn100_world WHERE singleton=1")),Globals=Scalar("SELECT globals_json FROM cn100_world WHERE singleton=1"),Accounts=accounts,Characters=roles,Documents=docs};
}
string Physical()=>JsonSerializer.Serialize(Capture());
long Revision()=>long.Parse(Scalar("SELECT revision FROM cn100_world WHERE singleton=1"));
CharRow Row()=>store.FindCharacter(created.Id)??throw new InvalidDataException("Source current row");
JsonObject State()=>JsonNode.Parse(Row().StateJson)!.AsObject();
long Held()=>CharStore.GetInventory(Row()).Where(i=>i.ItemId==item).Sum(i=>i.Count);
long Stamp()=>State()[CharStore.AirshipCooldownKey]?.GetValue<long>()??0;
long Now()=>DateTimeOffset.UtcNow.ToUnixTimeMilliseconds();
byte[] Use(ushort slot)=>[..BitConverter.GetBytes(slot),..BitConverter.GetBytes(123u),..BitConverter.GetBytes(item)];
byte[] QuestBody(uint id)=>[0,0,..BitConverter.GetBytes(checked((ushort)id))];
byte[] MeetBody(uint id)=>[33,0,..BitConverter.GetBytes(checked((ushort)id)),0,0];
byte[] HandInBody(uint id)=>[..QuestBody(id),255,255];
byte[] AreaBody(TownResume pos){
    var b=new byte[20];BitConverter.GetBytes(pos.Town).CopyTo(b,0);b[4]=checked((byte)pos.Area);
    BitConverter.GetBytes(checked((ushort)pos.X)).CopyTo(b,5);
    BitConverter.GetBytes(checked((ushort)pos.Y)).CopyTo(b,7);b[9]=pos.Dir;return b;
}
// Original C507 selects the authoritative actual held item from slot, and
// echoes action. Zero is a controlled source request, not a client trace claim.
byte[] ActionUse(ushort slot)=>[..BitConverter.GetBytes(slot),..new byte[17]];
var entries=new List<object>();
var cases=new List<object>();
var previewPlans=new List<object>();

phase="source-listeners";
AuthPending pending=new();
var stop=new CancellationTokenSource();
var auth=new AuthHttpHost(store,log,pending,IPAddress.Loopback);
var authLoop=auth.RunAsync(stop.Token);
var listener=new TcpListener(IPAddress.Loopback,0);
listener.Start();
var game=new GameServer(config,store,log,pending);
var gameLoop=game.RunAsync(listener,stop.Token);
GameSession CurrentSession(){
    var online=(ConcurrentDictionary<int,GameSession>)typeof(GameServer).GetField("_online",Hidden)!.GetValue(game)!;
    if(!online.TryGetValue(created.Id,out var session)||session.Account!=owner||session.Selected?.Id!=created.Id)
        throw new InvalidDataException("Original current owner session");
    return session;
}
void Boarded(){
    var session=CurrentSession();
    if(session.Phase!="Town"||session.Town!=76||session.Area!=0||session.X!=1783||session.Y!=300||session.Dir!=5)
        throw new InvalidDataException("Original communicator destination");
}
ushort seq=0;
byte[] Packet(ushort op,byte[] body){
    var frame=new byte[13+body.Length];frame[0]=1;
    BinaryPrimitives.WriteUInt16LittleEndian(frame.AsSpan(1),op);
    BinaryPrimitives.WriteInt32LittleEndian(frame.AsSpan(3),frame.Length);
    BinaryPrimitives.WriteUInt16LittleEndian(frame.AsSpan(11),seq++);
    body.CopyTo(frame,13);
    BinaryPrimitives.WriteUInt32LittleEndian(frame.AsSpan(7),Wire.Checksum(frame.AsSpan(11)));
    return frame;
}
async Task<byte[]> Read(NetworkStream stream){
    using var timeout=new CancellationTokenSource(TimeSpan.FromSeconds(30));
    return await Wire.ReadServerFrameAsync(stream,timeout.Token);
}
bool Key(byte[] f,byte cls,ushort op)=>f[0]==cls&&BitConverter.ToUInt16(f,1)==op;
async Task<byte[][]> Barrier(NetworkStream stream,ushort op,byte[] body,int notices=1){
    await stream.WriteAsync(Packet(op,body).Concat(Packet(469,[])).ToArray());
    var frames=new List<byte[]>();int seen=0;
    for(int i=0;i<500;i++){var f=await Read(stream);frames.Add(f);if(Key(f,0,402)&&++seen==notices)break;}
    if(seen!=notices||!Key(frames[^1],0,402))throw new InvalidDataException("Source ordinary barrier");
    return frames.ToArray();
}
async Task<TcpClient> Join(string label){
    seq=0;
    var body=JsonSerializer.SerializeToUtf8Bytes(new{account=owner,password,mac});
    using(var tcp=new TcpClient()){
        await tcp.ConnectAsync(IPAddress.Loopback,AuthHttpHost.Port);
        using var stream=tcp.GetStream();
        var request=Encoding.ASCII.GetBytes($"POST /auth/login HTTP/1.1\r\nHost: localhost\r\nContent-Length: {body.Length}\r\nConnection: close\r\n\r\n");
        await stream.WriteAsync(request);await stream.WriteAsync(body);
        using var response=new MemoryStream();await stream.CopyToAsync(response);
        if(!Encoding.ASCII.GetString(response.ToArray()).StartsWith("HTTP/1.1 200"))
            throw new InvalidDataException("Source generated owner auth");
    }
    var client=new TcpClient();await client.ConnectAsync((IPEndPoint)listener.LocalEndpoint);
    var wire=client.GetStream();
    if(!Key(await Read(wire),1,1))throw new InvalidDataException("Source greeting");
    await wire.WriteAsync(Packet(585,new byte[8].Concat(Encoding.ASCII.GetBytes(mac)).ToArray()).Concat(Packet(8,[])).ToArray());
    var roster=new List<byte[]>();
    for(int i=0;i<30;i++){var f=await Read(wire);roster.Add(f);if(Key(f,0,1767))break;}
    if(!roster.Any(f=>Key(f,0,2))||!Key(roster[^1],0,1767))
        throw new InvalidDataException("Source actual roster");
    var mid=new List<byte>();var name=Encoding.ASCII.GetBytes(owner);
    Wire.PutU32(mid,(uint)name.Length);mid.AddRange(name);mid.Add(0);Wire.PutU32(mid,0);
    mid.Add(0);Wire.PutU32(mid,0);Wire.PutU32(mid,512);mid.AddRange(new byte[512+12+2]);
    await wire.WriteAsync(Packet(1,mid.ToArray()));
    var login=await Read(wire);
    if(!Key(login,1,1)||login[16]!=1)throw new InvalidDataException("Source actual C1 owner");
    var selection=await Barrier(wire,4,[0,0],2);
    if(!selection.Any(f=>Key(f,1,4)&&f[16]==1))throw new InvalidDataException("Source actual C4 owner");
    var ready=await Barrier(wire,1715,new byte[16]);
    var online=(ConcurrentDictionary<int,GameSession>)typeof(GameServer).GetField("_online",Hidden)!.GetValue(game)!;
    if(!online.TryGetValue(created.Id,out var session)||session.Account!=owner||session.Selected?.Id!=created.Id||
        session.Phase!="Town"||!session.BackpackInitSent||session.EntryQuestSyncPending)
        throw new InvalidDataException("Source current ordinary role");
    entries.Add(new{Label=label,Selection=selection,Ready=ready,After=Capture()});
    return client;
}
async Task Exit(TcpClient client){
    var wire=client.GetStream();await wire.WriteAsync(Packet(3,[0]));
    var f=await Read(wire);
    if(!Key(f,1,3))throw new InvalidDataException("Source clean exit");
    using var timeout=new CancellationTokenSource(TimeSpan.FromSeconds(15));
    if(await wire.ReadAsync(new byte[1],timeout.Token)!=0)throw new InvalidDataException("Source exit did not close");
}
async Task Restart(){
    auth.Stop();stop.Cancel();listener.Stop();
    await authLoop;await gameLoop;stop.Dispose();
    store=new CharStore(config,log,worldDir);pending=new AuthPending();
    auth=new AuthHttpHost(store,log,pending,IPAddress.Loopback);stop=new CancellationTokenSource();
    authLoop=auth.RunAsync(stop.Token);listener=new TcpListener(IPAddress.Loopback,0);listener.Start();
    game=new GameServer(config,store,log,pending);gameLoop=game.RunAsync(listener,stop.Token);
}
async Task Step(TcpClient client,string label,ushort op,byte[] body,bool saved,Action verify){
    var before=Capture();var raw=Physical();var revision=Revision();var at=Now();
    var frames=await Barrier(client.GetStream(),op,body);
    var end=Now();
    if(op!=1449){
        var ack=frames.Single(f=>Key(f,1,op));
        if((ack[16]==1)!=(op==1422||saved))throw new InvalidDataException("Source operation result");
    }
    else if(frames.Any(f=>Key(f,1,1449)))throw new InvalidDataException("Source past quest no ACK");
    if(saved){if(Revision()!=revision+1)throw new InvalidDataException("Source operation save count");}
    else if(Physical()!=raw)throw new InvalidDataException("Source refused/preview operation changed persistence");
    if(saved && (op is 44 or 507)){
        if(!frames.Any(f=>Key(f,0,14))||!frames.Any(f=>Key(f,0,23))||!frames.Any(f=>Key(f,0,24)))
            throw new InvalidDataException("Source retained item and scene response");
        if(Stamp()<at||Stamp()>end)throw new InvalidDataException("Source current wall stamp");
    }
    verify();
    cases.Add(new{Label=label,Opcode=op,Body=body,Frames=frames,Before=before,After=Capture(),Now=at,End=end,Saved=saved});
}

async Task Move(TcpClient client,string label,byte[] body,uint town,uint area){
    var before=Capture();
    var beforeDone=CharStore.GetCompletedQuests(Row()).ToArray();
    var beforeActive=CharStore.GetAcceptedQuests(Row()).ToArray();
    long held=Held();
    var frames=await Barrier(client.GetStream(),36,body);
    var session=CurrentSession();
    if(session.Phase!="Town"||session.Town!=town||session.Area!=area||
       !frames.Any(f=>Key(f,0,23))||!frames.Any(f=>Key(f,0,24))||
       !CharStore.GetCompletedQuests(Row()).SequenceEqual(beforeDone)||
       !CharStore.GetAcceptedQuests(Row()).SequenceEqual(beforeActive)||Held()!=held)
        throw new InvalidDataException("Original ordinary movement to actual quest region");
    cases.Add(new{Label=label,Opcode=36,Body=body,Frames=frames,Before=before,After=Capture()});
}

phase="initial";
try{
    var initial=Capture();
    using(var client=await Join("first")){
        phase="held-inputs";
        if(Row().Level!=96||CharStore.GetCompletedQuests(Row()).Contains(quest)||Held()!=0||Stamp()!=0)
            throw new InvalidDataException("No prior communicator or unlock");
        phase="partial-plan";
        // The original #506 demonstrated a fresh Lv96 manual plan cannot
        // cross the faction dependency. Exercise the original real partial
        // plan first instead of supplying its missing completion/answer.
        var partial=PastQuests.Plan(Row());
        previewPlans.Add(new{Label="partial-preview",Ids=partial});
        if(!partial.Contains(question)||partial.Contains(quest)||partial.Any(FactionQuests.Handles))
            throw new InvalidDataException("Original manual plan cannot legally reach faction question");
        phase="partial-preview";
        await Step(client,"partial-preview",1422,new byte[4],false,()=>{
            if(Held()!=0||CharStore.GetCompletedQuests(Row()).Contains(question))
                throw new InvalidDataException("Original partial preview only");
        });
        phase="partial-skip";
        await Step(client,"partial-skip",1449,[],true,()=>{
            var done=CharStore.GetCompletedQuests(Row());
            if(!done.Contains(question)||done.Contains(quest)||done.Any(FactionQuests.Handles)||
               !partial.All(done.Contains)||Held()!=0||FactionQuests.Choice(Row())!=0||
               !FactionQuests.TryAnswer(Row(),question,out var answer)||answer.HasValue)
                throw new InvalidDataException("Original actual partial skip, no faction answer or item");
        });
        phase="faction-visible";
        // This is the original legacy/manual-past question state, not an
        // invented default: explicitly require source Visible and CanAccept,
        // then exercise a real player choice of exactly one visible branch.
        if(!FactionQuests.Visible(Row(),branch)||!PastQuests.CanAcceptKnownQuest(Row(),branch)||
           !QuestCatalog.CanAccept(Row(),branch,game.Activities)||
           NpcQuests.Destination(branch)!=346||!TownResume.RegionAccessAllowed(Row(),22,1))
            throw new InvalidDataException("Original current actor cannot accept branch or use NPC region");
        phase="faction-accept";
        await Step(client,"faction-accept",31,QuestBody(branch),true,()=>{
            var row=Row();
            if(!CharStore.GetAcceptedQuests(row).Contains(branch)||
               CharStore.GetCompletedQuests(row).Any(FactionQuests.Handles)||
               !FactionQuests.Visible(row,branch)||Held()!=0)
                throw new InvalidDataException("Source actual chosen branch only");
        });
        // Already source-proven normal login room exit shape. No stored
        // position or injected teleport; then require original town region
        // permission and the source public doorway point for Town22/area1.
        phase="login-exit";
        await Move(client,"login-exit",Convert.FromBase64String("JgAAAABuAsQABQAAAAAAAAAAAAA="),38,0);
        phase="faction-move";
        var pos=new TownResume(22,1,929,220,5);
        if(!pos.Allowed(Row()))throw new InvalidDataException("Original ordinary NPC region point");
        await Move(client,"faction-move",AreaBody(pos),22,1);
        phase="faction-meet";
        await Step(client,"faction-meet",33,MeetBody(branch),true,()=>{
            if(CharStore.QuestRemaining(Row(),branch)!=0||
                CharStore.GetCompletedQuests(Row()).Contains(branch)||Held()!=0)
                throw new InvalidDataException("Source actual NPC meeting, no synthetic hand-in");
        });
        phase="faction-hand-in";
        await Step(client,"faction-hand-in",34,HandInBody(branch),true,()=>{
            var done=CharStore.GetCompletedQuests(Row());
            if(!done.Contains(branch)||done.Count(FactionQuests.Handles)!=1||
                done.Contains(quest)||Held()!=0)
                throw new InvalidDataException("Source actual selected faction completion");
        });
        phase="past-plan";
        var plan=PastQuests.Plan(Row());
        previewPlans.Add(new{Label="past-preview",Ids=plan});
        if(!plan.Contains(quest)||!plan.Contains(boardQuest))
            throw new InvalidDataException("Ordinary source manual plan still cannot legally reach both prior quests");
        phase="preview";
        await Step(client,"past-preview",1422,new byte[4],false,()=>{
            if(Held()!=0||CharStore.GetCompletedQuests(Row()).Contains(quest))
                throw new InvalidDataException("Source preview only");
        });
        phase="past-skip";
        await Step(client,"past-skip",1449,[],true,()=>{
            var done=CharStore.GetCompletedQuests(Row());
            if(!done.Contains(quest)||!done.Contains(boardQuest)||!plan.All(done.Contains)||
                Held()!=1||Stamp()!=0||CharStore.UsedAirshipItem(Row()))
                throw new InvalidDataException("Original manual skip and carried one communicator");
        });
        var held=CharStore.GetInventory(Row()).Single(i=>i.ItemId==item);
        var slot=(ushort)held.Slot;
        var beforeState=State();
        phase="board44";
        await Step(client,"board44",44,Use(slot),true,()=>{
            Boarded();
            if(Held()!=1||CharStore.UsedAirshipItem(Row()))throw new InvalidDataException("Post-quest board no active fact");
            var expected=(JsonObject)beforeState.DeepClone();
            expected[CharStore.AirshipCooldownKey]=Stamp();
            if(!JsonNode.DeepEquals(expected,State()))throw new InvalidDataException("Source only retained-use timestamp");
        });
        long first=Stamp();
        phase="repeat507";
        await Step(client,"repeat507",507,ActionUse(slot),false,()=>{
            if(Held()!=1||Stamp()!=first||CharStore.UsedAirshipItem(Row()))
                throw new InvalidDataException("Source immediate repeat held unchanged");
        });
        phase="relogin";
        await Exit(client);
        await Restart();
        using var fresh=await Join("fresh");
        if(Held()!=1||Stamp()!=first||CharStore.UsedAirshipItem(Row()))
            throw new InvalidDataException("Source physical timestamp and retained item after reload");
        // A read-only original cooldown check on the actual persisted receipt:
        // no test-supplied runtime clock or artificial persisted timestamp.
        if(CharStore.AirshipCooldownReady(Row(),DateTimeOffset.FromUnixTimeMilliseconds(first+2999))||
           !CharStore.AirshipCooldownReady(Row(),DateTimeOffset.FromUnixTimeMilliseconds(first+3000)))
            throw new InvalidDataException("Original 3000ms retained boundary");
        var wait=Math.Max(0,first+delay+50-Now());
        if(wait>delay+1000)throw new InvalidDataException("Original source clock range");
        if(wait>0)await Task.Delay((int)wait);
        var freshSlot=(ushort)CharStore.GetInventory(Row()).Single(i=>i.ItemId==item).Slot;
        beforeState=State();
        phase="board507";
        await Step(fresh,"board507",507,ActionUse(freshSlot),true,()=>{
            Boarded();
            if(Held()!=1||Stamp()<first+delay||CharStore.UsedAirshipItem(Row()))
                throw new InvalidDataException("Source second ordinary boarding after retained cooldown");
            var expected=(JsonObject)beforeState.DeepClone();
            expected[CharStore.AirshipCooldownKey]=Stamp();
            if(!JsonNode.DeepEquals(expected,State()))throw new InvalidDataException("Source only second timestamp");
        });
        await Exit(fresh);
    }
    phase="evidence";
    File.WriteAllBytes(args[0],JsonSerializer.SerializeToUtf8Bytes(new{SourceCommit=source,RustCommit=rust,Owner=owner,Initial=initial,Entries=entries,Cases=cases,PreviewPlans=previewPlans,Final=Capture(),ControlledLevelOnly=true,ManualPastQuest=true,ActualFactionBranch=branch,ActiveBoardQuest=false,Complete=true}));
}
finally{
    auth.Stop();stop.Cancel();listener.Stop();
    await authLoop;await gameLoop;stop.Dispose();
}
    Console.WriteLine("CSHARP_MIA_FACTION_PASS partial-past=1 actual-faction3870=1 manual-past=1 unlock12121=1 completed12122=1 held=1 board44=1 immediate-deny507=1 fresh-board507=1 cooldown=3000 active-fact=0");
}
catch(Exception ex){
    // Output only fixed exception class names, never original messages,
    // connection parameters, stack traces, or private state.
    var cause=ex is TargetInvocationException {InnerException: not null} ? ex.InnerException : ex;
    var kind=cause switch{
        MySqlException => "mysqlexception",
        InvalidDataException => "invaliddataexception",
        ArgumentException => "argumentexception",
        TargetParameterCountException => "targetparametercountexception",
        InvalidOperationException => "invalidoperationexception",
        NullReferenceException => "nullreferenceexception",
        SocketException => "socketexception",
        OperationCanceledException => "operationcanceledexception",
        IOException => "ioexception",
        FormatException => "formatexception",
        TypeInitializationException => "typeinitializationexception",
        _ => "other"
    };
    Console.WriteLine($"CSHARP_MIA_FACTION_FAIL phase={phase} kind={kind}");
    Environment.ExitCode=1;
}
