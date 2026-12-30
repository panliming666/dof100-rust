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

// Source-only ordinary held recipe/material fixture. No production edits,
// activity opening, new item authority or external server. Snapshot evidence
// is private synthetic data and must never be uploaded or printed.
const BindingFlags Hidden=BindingFlags.Instance|BindingFlags.NonPublic;
const int recipe=2600075, product=2600021, timer=13, title=6579, delay=600000;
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
    !Regex.IsMatch(options.Database,"^dnf100_session_potion_source_[0-9]+$")||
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
if(!ExpertJobs.FormulaFor(recipe,out var formula)||formula.Job!=2||formula.Rank!=7||
    formula.Product!=product||formula.Count!=1||!formula.Inputs.SequenceEqual(new[]{2610024,10,2610037,10})||
    !RegularPotions.Items.TryGetValue(product,out var potion)||potion.Level!=1||
    potion.Delay!=delay||potion.Key!=timer||potion.Keep||potion.Title!=title||potion.Second!=0||
    RegularPotions.RequiresSeparateAction(product)||CharStore.CategoryRange(product).Start!=65||
    CharStore.CategoryRange(recipe).Start!=65||CharStore.CategoryRange(2610024).Start!=233||
    CharStore.CategoryRange(2610037).Start!=233)
    throw new InvalidDataException("Fixed source recipe and session potion definition");

phase="source-role";
var created=store.CreateCharacter(owner,"Alchemy",0,0,0)!;
var current=store.SetLevel(owner,created.Id,80)!;
if(current.Level!=80)throw new InvalidDataException("Controlled source level");
var state=JsonNode.Parse(current.StateJson)!.AsObject();
var path=ExpertJobs.Paths.Single(p=>p.Id==2);
// Controlled original legal rank and held inputs, as in the existing
// specialist recipe fixture. Neither resulting potion nor title count
// exists initially; no cooldown or effects are seeded. Actual first use,
// same-session refusal and fresh selection are the only timer evidence.
state["tutorial_finished"]=true;
state["accepted_quests"]=new JsonArray();
state["completed_quests"]=new JsonArray();
state["expert_job"]=new JsonObject{["id"]=2,["exp"]=585,["level"]=7,
    ["durability"]=0,["machine_level"]=0,["giveups"]=0,["recipes"]=new JsonArray(path.Recipe)};
state["inventory"]=new JsonArray(new JsonArray(65,recipe,1),new JsonArray(233,2610024,20),new JsonArray(234,2610037,20));
phase="source-skills";
var skills=CharStore.GetSkills(current);
ExpertJobs.LearnSkill(current,path,skills);
var withSkills=typeof(CharStore).GetMethod("WithSkillsAndSpSpent",BindingFlags.Static|BindingFlags.NonPublic)!;
string seeded=(string)withSkills.Invoke(null,[state.ToJsonString(),skills,CharStore.GetSpSpent(current)])!;
phase="source-held-commit";
var commit=typeof(CharStore).GetMethod("CommitCharacterState",Hidden,null,[typeof(CharRow),typeof(string)],null)!;
if(commit.Invoke(store,[store.FindCharacter(current.Id)!,seeded])==null)
    throw new InvalidDataException("Controlled source preheld inputs");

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
long Held(int item)=>CharStore.GetInventory(Row()).Where(i=>i.ItemId==item).Sum(i=>i.Count);
int TitleCount()=>State()["title_actions"]?[title.ToString()]?.GetValue<int>()??0;
bool NoDurableTimer()=>State()["potion_cooldowns"]==null;
long Now()=>DateTimeOffset.UtcNow.ToUnixTimeMilliseconds();
byte[] Use(ushort slot,uint item)=>[..BitConverter.GetBytes(slot),..BitConverter.GetBytes(123u),..BitConverter.GetBytes(item)];
byte[] Produce()=>[..BitConverter.GetBytes(recipe),..BitConverter.GetBytes((ushort)2),..BitConverter.GetBytes(ushort.MaxValue)];
var entries=new List<object>();
var cases=new List<object>();

phase="source-listeners";
AuthPending pending=new();
var stop=new CancellationTokenSource();
var auth=new AuthHttpHost(store,log,pending,IPAddress.Loopback);
var authLoop=auth.RunAsync(stop.Token);
var listener=new TcpListener(IPAddress.Loopback,0);
listener.Start();
var game=new GameServer(config,store,log,pending);
var gameLoop=game.RunAsync(listener,stop.Token);
long SessionDeadline(){
    var online=(ConcurrentDictionary<int,GameSession>)typeof(GameServer).GetField("_online",Hidden)!.GetValue(game)!;
    if(!online.TryGetValue(created.Id,out var session)||session.Account!=owner||session.Selected?.Id!=created.Id)
        throw new InvalidDataException("Original current owner session timer");
    return session.PotionReadyAt.GetValueOrDefault(timer);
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
        session.Phase!="Town"||!session.BackpackInitSent||session.EntryQuestSyncPending||ExpertJobs.Current(session.Selected)!=2)
        throw new InvalidDataException("Source current ordinary alchemist");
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
    var ack=frames.Single(f=>Key(f,1,op));
    if((ack[16]==1)!=saved)throw new InvalidDataException("Source operation result");
    if(saved){if(Revision()!=revision+1)throw new InvalidDataException("Source operation save count");}
    else if(Physical()!=raw)throw new InvalidDataException("Source refused operation changed persistence");
    verify();
    cases.Add(new{Label=label,Opcode=op,Body=body,Frames=frames,Before=before,After=Capture(),Now=at,End=end,Saved=saved});
}

phase="initial";
try{
    var initial=Capture();
    using(var client=await Join("first")){
        phase="held-inputs";
        if(Held(recipe)!=1||Held(2610024)!=20||Held(2610037)!=20||Held(product)!=0||
            TitleCount()!=0||!NoDurableTimer()||SessionDeadline()!=0||State()["expert_job"]!["recipes"]!.AsArray().Any(v=>v!.GetValue<int>()==recipe))
            throw new InvalidDataException("Original controlled held inputs");
        var learn=Use(65,recipe);
        phase="learn";
        await Step(client,"learn",44,learn,true,()=>{
            if(Held(recipe)!=0||!State()["expert_job"]!["recipes"]!.AsArray().Any(v=>v!.GetValue<int>()==recipe)||
                Held(product)!=0||TitleCount()!=0||!NoDurableTimer()||SessionDeadline()!=0)
                throw new InvalidDataException("Source learned recipe exact held debit");
        });
        phase="craft";
        await Step(client,"craft",238,Produce(),true,()=>{
            if(Held(product)!=2||Held(2610024)!=0||Held(2610037)!=0||TitleCount()!=0||!NoDurableTimer()||SessionDeadline()!=0)
                throw new InvalidDataException("Source paid compound exact held ingredients");
        });
        var held=CharStore.GetInventory(Row()).Single(i=>i.ItemId==product);
        var use=Use((ushort)held.Slot,product);
        var completed=CharStore.GetCompletedQuests(Row()).ToArray();
        // The original source records a session-local monotonic deadline,
        // never a physical cooldown, on one actual held item use.
        var beforeUse=Environment.TickCount64;
        var beforeState=State();
        phase="first-use";
        await Step(client,"first-use",44,use,true,()=>{
            if(Held(product)!=1||TitleCount()!=1||!NoDurableTimer()||
                SessionDeadline()<beforeUse+delay||SessionDeadline()>Environment.TickCount64+delay||
                !CharStore.GetCompletedQuests(Row()).SequenceEqual(completed))
                throw new InvalidDataException("Source first use exact session timer");
            var expected=(JsonObject)beforeState.DeepClone();
            var target=expected["inventory"]!.AsArray().Single(x=>x![0]!.GetValue<int>()==held.Slot);
            target![2]=1;
            (expected["title_actions"]??=new JsonObject())[title.ToString()]=1;
            if(!JsonNode.DeepEquals(expected,State()))throw new InvalidDataException("Source only held debit and original title count");
        });
        long active=SessionDeadline();
        phase="repeat";
        await Step(client,"repeat",44,use,false,()=>{
            if(Held(product)!=1||TitleCount()!=1||!NoDurableTimer()||SessionDeadline()!=active)
                throw new InvalidDataException("Source active session cooldown repeated use");
        });
        phase="relogin";
        await Exit(client);
        await Restart();
        using var fresh=await Join("fresh");
        if(Held(product)!=1||TitleCount()!=1||!NoDurableTimer()||SessionDeadline()!=0)
            throw new InvalidDataException("Source fresh session starts with no old monotonic timer");
        var afterReload=CharStore.GetInventory(Row()).Single(i=>i.ItemId==product);
        var freshBefore=Environment.TickCount64;
        beforeState=State();
        phase="fresh-use";
        await Step(fresh,"fresh-use",44,Use((ushort)afterReload.Slot,product),true,()=>{
            if(Held(product)!=0||TitleCount()!=2||!NoDurableTimer()||
                SessionDeadline()<freshBefore+delay||SessionDeadline()>Environment.TickCount64+delay||
                !CharStore.GetCompletedQuests(Row()).SequenceEqual(completed))
                throw new InvalidDataException("Source fresh held item use after timer reset");
            var expected=(JsonObject)beforeState.DeepClone();
            var bag=expected["inventory"]!.AsArray();
            var target=bag.Single(x=>x![0]!.GetValue<int>()==afterReload.Slot);
            if(!bag.Remove(target))throw new InvalidDataException("Source second item debit baseline");
            expected["title_actions"]![title.ToString()]=2;
            if(!JsonNode.DeepEquals(expected,State()))throw new InvalidDataException("Source only second held debit and original title count");
        });
        await Exit(fresh);
    }
    phase="evidence";
    File.WriteAllBytes(args[0],JsonSerializer.SerializeToUtf8Bytes(new{SourceCommit=source,RustCommit=rust,Owner=owner,Initial=initial,Entries=entries,Cases=cases,Final=Capture(),ControlledHeldInputs=true,SessionTimerOnly=true,Complete=true}));
}
finally{
    auth.Stop();stop.Cancel();listener.Stop();
    await authLoop;await gameLoop;stop.Dispose();
}
    Console.WriteLine("CSHARP_SESSION_POTION_PASS recipe=2600075 crafted=2 consumed=2 immediate-deny=1 fresh-use=1 durable-timer=0 key=13 delay=600000 title-count=2");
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
    Console.WriteLine($"CSHARP_SESSION_POTION_FAIL phase={phase} kind={kind}");
    Environment.ExitCode=1;
}
