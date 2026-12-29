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
const BindingFlags Private=BindingFlags.Instance|BindingFlags.NonPublic;
bool displayOnly=args.Length==2&&args[0]=="--ordinary-career-display-observation";
if(args.Length!=1&&!displayOnly)throw new ArgumentException("Explicit evidence output");
string output=displayOnly?args[1]:args[0];
var source=Environment.GetEnvironmentVariable("SOURCE_COMMIT")!;
var rust=Environment.GetEnvironmentVariable("RUST_COMMIT")!;
if(source!="68d38fbd5e2a26e6cbef6a500325a27299ddac1f"||!Regex.IsMatch(rust,"^[a-f0-9]{40}$"))throw new InvalidOperationException("Pinned source and rust commits");
var connection=Environment.GetEnvironmentVariable("CN100_MYSQL_CONNECTION")!;
var options=new MySqlConnectionStringBuilder(connection);
if(options.Server!="127.0.0.1"||options.Port!=33360||options.UserID!="cn100_audit"||
    !Regex.IsMatch(options.Database,"^dnf100_career777_source_[0-9]+$"))throw new InvalidOperationException("Dedicated source DB");
var dir=Path.GetDirectoryName(Path.GetFullPath(output))!;Directory.CreateDirectory(dir);
var config=new AppConfig();CharStore.InitializeMySql(config);
var log=new FileLog(Path.Combine(dir,"source-log"));
string worldDir=Path.Combine(dir,"source-world");
var store=new CharStore(config,log,worldDir);
const string owner="career777_owner", password="tcp-test-only", mac="aabbccddee63";
if(store.Counts()!=(0,0)||!store.CreateAccount(owner,password))throw new InvalidOperationException("Fresh own synthetic source DB");
var commit=typeof(CharStore).GetMethod("CommitCharacterState",Private,null,[typeof(CharRow),typeof(string),typeof(int)],null)!;
CharRow Seed(string name,int slot,int level,byte grow,int gold,int count=0){
    var role=store.CreateCharacter(owner,name,0,slot,grow)??throw new InvalidOperationException("Original synthetic character create");
    var state=JsonNode.Parse(role.StateJson)!.AsObject();
    state["tutorial_finished"]=true;state["accepted_quests"]=new JsonArray();state["completed_quests"]=new JsonArray(3145);
    state["level"]=level;state["exp"]=CharStore.TotalExpForLevel(level);state["grow_type"]=grow;state["gold"]=gold;
    state["skills"]=JsonSerializer.SerializeToNode(SkillBranches.Initial(grow,level,0));
    state["equipment"]=new JsonArray();state["sp_spent"]=0;
    if((grow>>4)==1)state["completed_quests"]=new JsonArray(3145,3427,974,975,976,977);
    if(count!=0)state["low_level_career_changes"]=count;
    return (CharRow?)commit.Invoke(store,[role,state.ToJsonString(),level])??throw new InvalidOperationException("Original saved role fixture");
}
var current=Seed("转职测试",0,30,1,150000);
var high=Seed("等级限制",1,70,1,1000000);
var awake=Seed("已觉醒",2,55,17,1000000);
var capped=Seed("价格上限",3,30,1,1000000,9);
using var sql=new MySqlConnection(connection);sql.Open();
string Scalar(string command){using var q=new MySqlCommand(command,sql);return Convert.ToString(q.ExecuteScalar())!;}
void Sql(string command){using var q=new MySqlCommand(command,sql);q.ExecuteNonQuery();}
string[] Rows(string command){using var q=new MySqlCommand(command,sql);using var r=q.ExecuteReader();var rows=new List<string>();while(r.Read())rows.Add(r.GetString(0));return rows.ToArray();}
JsonNode?[] Accounts()=>Rows("SELECT snapshot_json FROM cn100_accounts ORDER BY ordinal_value").Select(x=>JsonNode.Parse(x)).ToArray();
CharRow[] Roles()=>Rows("SELECT snapshot_json FROM cn100_characters ORDER BY ordinal_value").Select(x=>JsonSerializer.Deserialize<CharRow>(x)!).ToArray();
long Revision()=>long.Parse(Scalar("SELECT revision FROM cn100_world WHERE singleton=1"));
JsonNode Globals()=>JsonNode.Parse(Scalar("SELECT globals_json FROM cn100_world WHERE singleton=1"))!;
object[] Documents(){using var q=new MySqlCommand("SELECT document_key,revision,payload FROM cn100_documents ORDER BY document_key",sql);using var r=q.ExecuteReader();var result=new List<object>();while(r.Read())result.Add(new{Key=r.GetString(0),Revision=r.GetInt64(1),Payload=JsonNode.Parse(r.GetString(2))});return result.ToArray();}
string Physical()=>JsonSerializer.Serialize(new{
    Accounts=Rows("SELECT snapshot_json FROM cn100_accounts ORDER BY ordinal_value"),
    Roles=Rows("SELECT snapshot_json FROM cn100_characters ORDER BY ordinal_value"),
    World=Rows("SELECT CONCAT(revision,':',globals_json) FROM cn100_world"),
    Documents=Rows("SELECT CONCAT(document_key,':',revision,':',payload) FROM cn100_documents ORDER BY document_key")
});
long Now()=>DateTimeOffset.UtcNow.ToUnixTimeMilliseconds();
var headers=new List<object>();var cases=new List<object>();
object? displayObservation=null;
AuthPending pending=new();var auth=new AuthHttpHost(store,log,pending);var stop=new CancellationTokenSource();var authLoop=auth.RunAsync(stop.Token);
var listener=new TcpListener(IPAddress.Loopback,0);listener.Start();var game=new GameServer(config,store,log,pending);var gameLoop=game.RunAsync(listener,stop.Token);
ushort seq=0;
byte[] Packet(ushort op,byte[] body){var frame=new byte[13+body.Length];frame[0]=1;BinaryPrimitives.WriteUInt16LittleEndian(frame.AsSpan(1),op);BinaryPrimitives.WriteInt32LittleEndian(frame.AsSpan(3),frame.Length);BinaryPrimitives.WriteUInt16LittleEndian(frame.AsSpan(11),seq++);body.CopyTo(frame,13);BinaryPrimitives.WriteUInt32LittleEndian(frame.AsSpan(7),Wire.Checksum(frame.AsSpan(11)));return frame;}
async Task<byte[]> Read(NetworkStream wire){using var timeout=new CancellationTokenSource(TimeSpan.FromSeconds(30));return await Wire.ReadServerFrameAsync(wire,timeout.Token);}
ushort Op(byte[] f)=>BitConverter.ToUInt16(f,1);
bool Key(byte[] f,byte cls,ushort op)=>f[0]==cls&&Op(f)==op;
async Task<byte[][]> Barrier(NetworkStream wire,ushort op,byte[] body,int notices=1){
    await wire.WriteAsync(Packet(op,body).Concat(Packet(469,[])).ToArray());
    var frames=new List<byte[]>();int seen=0;
    for(int i=0;i<500;i++){var f=await Read(wire);frames.Add(f);if(Key(f,0,402)&&++seen==notices)break;}
    if(seen!=notices||!Key(frames[^1],0,402))throw new InvalidOperationException("Original C469 barrier");
    return frames.ToArray();
}
async Task<TcpClient> Join(string label,int slot){
    current=Roles().Single(r=>r.Slot==slot);
    seq=0;byte[] body=JsonSerializer.SerializeToUtf8Bytes(new{account=owner,password,mac});
    long loginAt=Now();
    using(var tcp=new TcpClient()){await tcp.ConnectAsync(IPAddress.Loopback,AuthHttpHost.Port);using var wire=tcp.GetStream();byte[] request=Encoding.ASCII.GetBytes($"POST /auth/login HTTP/1.1\r\nHost: localhost\r\nContent-Length: {body.Length}\r\nConnection: close\r\n\r\n");await wire.WriteAsync(request);await wire.WriteAsync(body);using var response=new MemoryStream();await wire.CopyToAsync(response);if(!Encoding.ASCII.GetString(response.ToArray()).StartsWith("HTTP/1.1 200"))throw new InvalidOperationException("Actual source own login");headers.Add(new{Label=label,Body=body,Response=response.ToArray(),Now=loginAt});}
    var client=new TcpClient();await client.ConnectAsync((IPEndPoint)listener.LocalEndpoint);var stream=client.GetStream();
    var greeting=await Read(stream);if(!Key(greeting,1,1))throw new InvalidOperationException("Source greeting");
    await stream.WriteAsync(Packet(585,new byte[8].Concat(Encoding.ASCII.GetBytes(mac)).ToArray()).Concat(Packet(8,[])).ToArray());
    var roster=new List<byte[]>();for(int i=0;i<30;i++){var f=await Read(stream);roster.Add(f);if(Key(f,0,1767))break;}
    if(!roster.Any(f=>Key(f,0,2))||!Key(roster[^1],0,1767))throw new InvalidOperationException("Source original C8 roster");
    var mid=new List<byte>();byte[] name=Encoding.ASCII.GetBytes(owner);Wire.PutU32(mid,(uint)name.Length);mid.AddRange(name);mid.Add(0);Wire.PutU32(mid,0);mid.Add(0);Wire.PutU32(mid,0);Wire.PutU32(mid,512);mid.AddRange(new byte[512+12+2]);
    await stream.WriteAsync(Packet(1,mid.ToArray()));var login=await Read(stream);if(!Key(login,1,1)||login[16]!=1)throw new InvalidOperationException("Source own C1");
    var selection=await Barrier(stream,4,BitConverter.GetBytes((ushort)slot),2);
    if(!selection.Any(f=>Key(f,1,4)&&f[16]==1)||!selection.Any(f=>Key(f,0,707))||!selection.Any(f=>Key(f,0,1763)))throw new InvalidOperationException("Source real C4 initialization");
    var price=selection.SingleOrDefault(f=>Key(f,0,1141));
    if(price==null||price.Length!=22||price[16]!=Math.Min(127,CharStore.CareerChangeCount(current)))throw new InvalidOperationException("Original saved career count N1141 "+label);
    var ready=await Barrier(stream,1715,new byte[16]);
    var online=(ConcurrentDictionary<int,GameSession>)typeof(GameServer).GetField("_online",Private)!.GetValue(game)!;
    if(!online.TryGetValue(current.Id,out var session)||session.Account!=owner||session.Selected?.Id!=current.Id||session.Phase!="Town"||!session.BackpackInitSent||session.EntryQuestSyncPending||session.AradRefreshAt!=0||session.ChallengeAwardPending||session.AradRegion!=0)throw new InvalidOperationException("Source actual C4 normal warm runtime "+label);
    
    var raw=session.Selected.StateJson;
    foreach(string key in new[]{CharStore.AradMailQueue,CharStore.WeeklyMailQueue,TitleBook.MailQueue})if(raw.Contains(key,StringComparison.Ordinal)||JsonNode.Parse(raw)![key]!=null)throw new InvalidOperationException("Source pending mail not supported by warm UI scope");
    if(displayOnly&&label=="fresh") {
        var observed=session.Selected!;
        var physical=Roles().Single(r=>r.Id==observed.Id&&r.AccountId==observed.AccountId);
        int count=CharStore.CareerChangeCount(observed);
        if(displayObservation!=null||count!=2||CharStore.CareerChangeCount(physical)!=count||
            physical.Job!=observed.Job||physical.Level!=observed.Level)
            throw new InvalidOperationException("Original ordinary current career observation");
        // Keep only the actual response body and the non-identity fields
        // required by the Rust display helper. Never export source frames or rows.
        displayObservation=new{Job=observed.Job,Level=observed.Level,Count=count,Body=price.AsSpan(16).ToArray()};
    }
    headers.Add(new{Label=label+"-entry",Selection=selection,Ready=ready,Now=Now(),Selected=session.Selected,Slot=slot,Price=price,SourceWarm=true});
    return client;
}
async Task Exit(TcpClient client){var wire=client.GetStream();await wire.WriteAsync(Packet(3,[0]));var f=await Read(wire);if(!Key(f,1,3))throw new InvalidOperationException("Source clean exit");using var timeout=new CancellationTokenSource(TimeSpan.FromSeconds(15));if(await wire.ReadAsync(new byte[1],timeout.Token)!=0)throw new InvalidOperationException("Source exit did not close");}
async Task Restart(){auth.Stop();stop.Cancel();listener.Stop();await authLoop;await gameLoop;stop.Dispose();store=new CharStore(config,log,worldDir);pending=new AuthPending();auth=new AuthHttpHost(store,log,pending);stop=new CancellationTokenSource();authLoop=auth.RunAsync(stop.Token);listener=new TcpListener(IPAddress.Loopback,0);listener.Start();game=new GameServer(config,store,log,pending);gameLoop=game.RunAsync(listener,stop.Token);}

object Capture(){
    object[] rawDocs;using(var cmd=new MySqlCommand("SELECT document_key,revision,payload FROM cn100_documents ORDER BY document_key",sql))using(var reader=cmd.ExecuteReader()){var result=new List<object>();while(reader.Read())result.Add(new{Key=reader.GetString(0),Revision=reader.GetInt64(1),Raw=reader.GetString(2)});rawDocs=result.ToArray();}
    return new{Revision=Revision(),Globals=Scalar("SELECT globals_json FROM cn100_world WHERE singleton=1"),Accounts=Rows("SELECT snapshot_json FROM cn100_accounts ORDER BY ordinal_value,account_id"),Characters=Rows("SELECT snapshot_json FROM cn100_characters ORDER BY ordinal_value,character_id"),Documents=rawDocs};
}

byte[] Change(byte branch,byte flag=1){var body=new byte[15];body[13]=branch;body[14]=flag;return body;}
async Task<bool> Probe(TcpClient client,string label,byte[] body,bool success,int fee=0,bool fault=false){
    var id=current.Id;var before=Capture();var beforeRow=Roles().Single(r=>r.Id==id);long beforeRev=Revision();long at=Now();
    if(label=="first-awakening-preserved"&&(CharStore.GetGrowType(beforeRow)>>4)!=1)throw new InvalidOperationException("Original stage1 fixture must remain awakened");
    var frames=new List<byte[]>();bool closed=false;
    if(fault)Sql("CREATE TRIGGER career777_fault BEFORE UPDATE ON cn100_characters FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='career fixture save failure'");
    try{
        var wire=client.GetStream();await wire.WriteAsync(Packet(777,body).Concat(Packet(469,[])).ToArray());
        for(int i=0;i<500;i++){
            byte[] f;try{f=await Read(wire);}catch(IOException){closed=true;break;}
            if(Key(f,0,402))break;frames.Add(f);
        }
    }finally{if(fault)Sql("DROP TRIGGER career777_fault");}
    var after=Capture();var result=Roles().Single(r=>r.Id==id);var ack=frames.SingleOrDefault(f=>Key(f,1,777));
    if(!success){
       if(!closed&&(ack==null||ack[16]!=0))throw new InvalidOperationException("Original rejected career "+label);
       if(JsonSerializer.Serialize(before)!=JsonSerializer.Serialize(after))throw new InvalidOperationException("Original rejected career changed state "+label);
    }else{
       if(closed||ack==null||ack[16]!=1||Revision()<=beforeRev||
           CharStore.GetGold(beforeRow)-CharStore.GetGold(result)!=fee||
           CharStore.CareerChangeCount(result)!=CharStore.CareerChangeCount(beforeRow)+1||
           CharStore.GetGrowType(result)!=(byte)((CharStore.GetGrowType(beforeRow)&0xf0)|body[13])||
           CharStore.GetSpSpent(result)!=0||CharStore.GetInventory(beforeRow).SequenceEqual(CharStore.GetInventory(result))==false||
           !CharStore.GetCompletedQuests(beforeRow).SequenceEqual(CharStore.GetCompletedQuests(result))||
           !CharStore.GetAcceptedQuests(beforeRow).SequenceEqual(CharStore.GetAcceptedQuests(result)))
           throw new InvalidOperationException("Original career conservation "+label);
       if(!frames.Any(f=>Key(f,0,19))||!frames.Any(f=>Key(f,0,1361))||!frames.Any(f=>Key(f,0,21))||!frames.Any(f=>Key(f,0,561)))throw new InvalidOperationException("Original career publication "+label);
    }
    cases.Add(new{Label=label,Slot=beforeRow.Slot,Opcode=777,Body=body,Frames=frames.ToArray(),Now=at,Before=before,After=after,Fault=fault,Closed=closed,Success=success});
    return closed;
}
try{
    for(int i=0;i<4;i++)using(var warm=await Join("prepare-"+i,i))await Exit(warm);
    await Restart();var initial=Capture();
    using(var c=await Join("invalid",0)){
        await Probe(c,"bad-length",Change(2)[..14],false);
        await Probe(c,"bad-flag",Change(2,2),false);
        await Probe(c,"same-branch",Change(1),false);
        if(!await Probe(c,"save-fault",Change(2),false,fault:true))await Exit(c);
    }
    await Restart();
    using(var c=await Join("change",0)){
        await Probe(c,"first-free",Change(2),true);
        await Probe(c,"same-after",Change(2),false);
        await Probe(c,"second-paid",Change(3),true,100113);
        await Probe(c,"insufficient-gold",Change(1),false);
        await Exit(c);
    }
    using(var c=await Join("high",1)){await Probe(c,"level-gate",Change(2),false);await Exit(c);}
    using(var c=await Join("awake",2)){await Probe(c,"first-awakening-preserved",Change(2),true);await Exit(c);}
    using(var c=await Join("cap",3)){await Probe(c,"fee-cap",Change(2),true,1000000);await Exit(c);}
    await Restart();
    using(var c=await Join("fresh",0)){await Probe(c,"fresh-price-and-branch",Change(3),false);await Exit(c);}
    if(cases.Count!=12)throw new InvalidOperationException("Missing career cases");
    if(displayOnly) {
        File.WriteAllBytes(output,JsonSerializer.SerializeToUtf8Bytes(new{SourceCommit=source,RustCommit=rust,
            ActualFree=1,ActualPaid=1,FreshReselect=1,Observation=displayObservation??throw new InvalidOperationException("Original observation absent"),Complete=true}));
        Console.WriteLine("CSHARP_ORDINARY_CAREER_DISPLAY_OBSERVATION_PASS free=1 paid=1 reselect=1 nonzero=true body=6");
    }else File.WriteAllBytes(output,JsonSerializer.SerializeToUtf8Bytes(new{SourceCommit=source,RustCommit=rust,Owner=owner,Initial=initial,Entries=headers,Cases=cases,Complete=true}));
    Console.WriteLine("CSHARP_CAREER777_PASS cases=12 ordinary-warm=true fresh-relogin=true");
}finally{auth.Stop();stop.Cancel();listener.Stop();await authLoop;await gameLoop;stop.Dispose();}
