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
bool rollover=args.Length==2&&args[1]=="--rollover";
if(args.Length!=1&&!rollover)throw new ArgumentException("Explicit evidence output");
var source=Environment.GetEnvironmentVariable("SOURCE_COMMIT")!;
var rust=Environment.GetEnvironmentVariable("RUST_COMMIT")!;
if(source!="68d38fbd5e2a26e6cbef6a500325a27299ddac1f"||!Regex.IsMatch(rust,"^[a-f0-9]{40}$"))throw new InvalidOperationException("Pinned source and rust commits");
var connection=Environment.GetEnvironmentVariable("CN100_MYSQL_CONNECTION")!;
var options=new MySqlConnectionStringBuilder(connection);
if(options.Server!="127.0.0.1"||options.Port!=33360||options.UserID!="cn100_audit"||
    !Regex.IsMatch(options.Database,"^dnf100_dailycap_source_[0-9]+$"))throw new InvalidOperationException("Dedicated source DB");
var dir=Path.GetDirectoryName(Path.GetFullPath(args[0]))!;Directory.CreateDirectory(dir);
var config=new AppConfig();CharStore.InitializeMySql(config);
var log=new FileLog(Path.Combine(dir,"source-log"));
string worldDir=Path.Combine(dir,"source-world");
var store=new CharStore(config,log,worldDir);
const string owner="dailycap_owner", password="tcp-test-only", mac="aabbccddee63";
if(store.Counts()!=(0,0)||!store.CreateAccount(owner,password))throw new InvalidOperationException("Fresh own synthetic source DB");
var commit=typeof(CharStore).GetMethod("CommitCharacterState",Private,null,[typeof(CharRow),typeof(string),typeof(int)],null)!;
CharRow Seed(string name,int slot,byte grow,uint quest,int[] hunt){
    const int level=100;
    var role=store.CreateCharacter(owner,name,0,slot,grow)??throw new InvalidOperationException("Original synthetic character create");
    var state=JsonNode.Parse(role.StateJson)!.AsObject();
    state["tutorial_finished"]=true;state["accepted_quests"]=JsonSerializer.SerializeToNode(new[]{quest});state["completed_quests"]=quest==13050?new JsonArray(3145,3697):new JsonArray(3145,3697,3757,3779);
    state["level"]=level;state["exp"]=CharStore.TotalExpForLevel(level);state["grow_type"]=grow;state["gold"]=300;
    state["skills"]=JsonSerializer.SerializeToNode(SkillBranches.Initial(grow,level,0));
    state["epic_hunt_counts"]=JsonSerializer.SerializeToNode(new Dictionary<uint,int[]>{{quest,hunt}});
    return (CharRow?)commit.Invoke(store,[role,state.ToJsonString(),level])??throw new InvalidOperationException("Original saved role fixture");
}
var current=Seed("满级每日甲",0,1,13050,[130,3]);
var second=Seed("满级每日乙",1,2,13053,[140,3]);
var unbranched=Seed("未转职满级",2,0,13053,[140,3]);
var partial=Seed("未完成每日",3,1,13050,[129,3]);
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
var headers=new List<object>();var cases=new List<object>();var rollovers=new List<object>();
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
    var ready=await Barrier(stream,1715,new byte[16]);
    var online=(ConcurrentDictionary<int,GameSession>)typeof(GameServer).GetField("_online",Private)!.GetValue(game)!;
    if(!online.TryGetValue(current.Id,out var session)||session.Account!=owner||session.Selected?.Id!=current.Id||session.Phase!="Town"||!session.BackpackInitSent||session.EntryQuestSyncPending||session.AradRefreshAt!=0||session.ChallengeAwardPending||session.AradRegion!=0)throw new InvalidOperationException("Source actual C4 normal warm runtime "+label);
    
    var raw=session.Selected.StateJson;
    foreach(string key in new[]{CharStore.AradMailQueue,CharStore.WeeklyMailQueue,TitleBook.MailQueue})if(raw.Contains(key,StringComparison.Ordinal)||JsonNode.Parse(raw)![key]!=null)throw new InvalidOperationException("Source pending mail not supported by warm UI scope");
    headers.Add(new{Label=label+"-entry",Selection=selection,Ready=ready,Now=Now(),Selected=session.Selected,Slot=slot,SourceWarm=true,Mastery=store.CharacterMastery(session.Selected),MasteryFrame=selection.LastOrDefault(f=>Key(f,0,37))});
    return client;
}
async Task Exit(TcpClient client){var wire=client.GetStream();await wire.WriteAsync(Packet(3,[0]));var f=await Read(wire);if(!Key(f,1,3))throw new InvalidOperationException("Source clean exit");using var timeout=new CancellationTokenSource(TimeSpan.FromSeconds(15));if(await wire.ReadAsync(new byte[1],timeout.Token)!=0)throw new InvalidOperationException("Source exit did not close");}
async Task Restart(){auth.Stop();stop.Cancel();listener.Stop();await authLoop;await gameLoop;stop.Dispose();store=new CharStore(config,log,worldDir);pending=new AuthPending();auth=new AuthHttpHost(store,log,pending);stop=new CancellationTokenSource();authLoop=auth.RunAsync(stop.Token);listener=new TcpListener(IPAddress.Loopback,0);listener.Start();game=new GameServer(config,store,log,pending);gameLoop=game.RunAsync(listener,stop.Token);}

object Capture(){
    object[] rawDocs;using(var cmd=new MySqlCommand("SELECT document_key,revision,payload FROM cn100_documents ORDER BY document_key",sql))using(var reader=cmd.ExecuteReader()){var result=new List<object>();while(reader.Read())result.Add(new{Key=reader.GetString(0),Revision=reader.GetInt64(1),Raw=reader.GetString(2)});rawDocs=result.ToArray();}
    return new{Revision=Revision(),Globals=Scalar("SELECT globals_json FROM cn100_world WHERE singleton=1"),Accounts=Rows("SELECT snapshot_json FROM cn100_accounts ORDER BY ordinal_value,account_id"),Characters=Rows("SELECT snapshot_json FROM cn100_characters ORDER BY ordinal_value,character_id"),Documents=rawDocs};
}


byte[] HandIn(ushort quest)=>[34,0,(byte)(quest&255),(byte)(quest>>8)];
async Task<bool> Probe(TcpClient client,string label,ushort quest,bool success,bool fault=false){
    var id=current.Id;
    var before=Capture();var beforeRow=Roles().Single(r=>r.Id==id);
    var beforeAccount=Globals()["AdventureAccounts"]![owner]!;
    ulong priorExtra=beforeAccount["Extra"]?.GetValue<ulong>()??0;
    ulong priorCapsule=beforeAccount["Capsule"]?.GetValue<ulong>()??0;
    ulong priorMastery=store.CharacterMastery(beforeRow);
    var oldInv=CharStore.GetInventory(beforeRow).Where(i=>i.ItemId==10163959).Sum(i=>i.Count);
    long beforeRev=Revision();long at=Now();
    bool closed=false;var frames=new List<byte[]>();
    if(fault)Sql("CREATE TRIGGER dailycap_fault BEFORE UPDATE ON cn100_world FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='capped daily account fixture save failure'");
    try{
        var wire=client.GetStream();await wire.WriteAsync(Packet(34,HandIn(quest)).Concat(Packet(469,[])).ToArray());
        for(int i=0;i<500;i++){
            byte[] f;try{f=await Read(wire);}catch(IOException){closed=true;break;}
            if(Key(f,0,402))break;frames.Add(f);
        }
    }finally{if(fault)Sql("DROP TRIGGER dailycap_fault");}
    var after=Capture();var afterRow=Roles().Single(r=>r.Id==id);var next=JsonNode.Parse(afterRow.StateJson)!;
    var ack=frames.SingleOrDefault(f=>Key(f,1,34));
    if(!success){
        if(!closed&&(ack==null||ack[16]!=0))throw new InvalidOperationException("Source rejects "+label);
        if(JsonSerializer.Serialize(before)!=JsonSerializer.Serialize(after))throw new InvalidOperationException("Source rejected task changed database "+label);
    }else{
        ulong reward=quest==13050?635516u:724212u;
        var account=Globals()["AdventureAccounts"]![owner]!;
        ulong mastery=store.CharacterMastery(afterRow);
        ulong expectedMastery=AdventureMastery.Eligible(beforeRow)?Math.Min(AdventureMastery.Limit,priorMastery+reward):priorMastery;
        if(closed||ack==null||ack[16]!=1||BitConverter.ToUInt32(ack,20)!=0||Revision()<=beforeRev||
            beforeRow.Level!=100||afterRow.Level!=100||CharStore.GetExp(afterRow)!=CharStore.GetExp(beforeRow)||
            CharStore.GetAcceptedQuests(afterRow).Contains(quest)||!CharStore.GetCompletedQuests(afterRow).Contains(quest)||
            next["epic_hunt_counts"]?[quest.ToString()]!=null||next["quest_daily_day"]==null||
            CharStore.GetInventory(afterRow).Where(i=>i.ItemId==10163959).Sum(i=>i.Count)-oldInv!=15||
            CharStore.GetGold(afterRow)!=CharStore.GetGold(beforeRow)||
            account["Extra"]!.GetValue<ulong>()!=priorExtra+reward||
            account["Capsule"]!.GetValue<ulong>()!=Math.Min((ulong)AdventureRules.CapsuleCapacity,priorCapsule+reward)||
            mastery!=expectedMastery)
            throw new InvalidOperationException("Source actual capped daily reward or progress mismatch "+label);
        var xp=frames.Where(f=>Key(f,0,37)).ToArray();
        if(mastery!=priorMastery){
            if(xp.Length!=1||BitConverter.ToUInt64(xp[0],16+63)!=mastery)
                throw new InvalidOperationException("Source actual mastery37 mismatch "+label);
        }else if(xp.Length!=0)throw new InvalidOperationException("Source unexpected mastery37 "+label);
    }
    cases.Add(new{Label=label,Slot=beforeRow.Slot,Opcode=34,Body=HandIn(quest),Frames=frames.ToArray(),Now=at,Before=before,After=after,Fault=fault,Closed=closed,Success=success});
    return closed;
}
try{
    for(int i=0;i<4;i++)using(var warm=await Join("prepare-"+i,i))await Exit(warm);
    await Restart();var initial=Capture();
    if(rollover){
        using(var c=await Join("first",0)){await Probe(c,"capped-13050",13050,true);await Exit(c);}
        using(var c=await Join("second",1)){await Probe(c,"capped-13053",13053,true);await Exit(c);}
        await Restart();
        var local=DateTimeOffset.UtcNow.ToOffset(TimeSpan.FromHours(8));
        var boundary=new DateTimeOffset(local.AddHours(-6).Date.AddDays(1).AddHours(6),TimeSpan.FromHours(8));
        foreach(var entry in new[]{(Label:"first",Slot:0,Quest:13050u),(Label:"second",Slot:1,Quest:13053u)}){
            var row=Roles().Single(r=>r.Slot==entry.Slot);
            var before=Capture();var rev=Revision();string globals=Scalar("SELECT globals_json FROM cn100_world WHERE singleton=1");
            var same=store.RefreshDailyFatigue(row,boundary.AddSeconds(-1));
            if(same==null||same.StateJson!=row.StateJson||Revision()!=rev)throw new InvalidOperationException("Before source service day no reset "+entry.Label);
            var updated=store.RefreshDailyFatigue(row,boundary)??throw new InvalidOperationException("Original service day save "+entry.Label);
            var old=JsonNode.Parse(row.StateJson)!;var next=JsonNode.Parse(updated.StateJson)!;
            if(Revision()!=rev+1||Scalar("SELECT globals_json FROM cn100_world WHERE singleton=1")!=globals||
                old["quest_daily_day"]?.GetValue<string>()!=CharStore.FatigueDay(boundary.AddSeconds(-1))||
                next["quest_daily_day"]?.GetValue<string>()!=CharStore.FatigueDay(boundary)||
                !CharStore.GetCompletedQuests(row).Contains(entry.Quest)||
                CharStore.GetCompletedQuests(updated).Contains(entry.Quest)||
                !CharStore.GetCompletedQuests(updated).SequenceEqual(CharStore.GetCompletedQuests(row).Where(x=>x!=entry.Quest))||
                !CharStore.GetAcceptedQuests(updated).SequenceEqual(CharStore.GetAcceptedQuests(row))||
                !CharStore.GetInventory(updated).SequenceEqual(CharStore.GetInventory(row))||
                CharStore.GetExp(updated)!=CharStore.GetExp(row))
                throw new InvalidOperationException("Original daily cap conservation "+entry.Label);
            var after=Capture();
            foreach(var at in new[]{boundary,boundary.AddSeconds(-1)})
                if(store.RefreshDailyFatigue(updated,at)?.StateJson!=updated.StateJson||Revision()!=rev+1)
                    throw new InvalidOperationException("Original same/future date protection "+entry.Label);
            await Restart();
            using(var c=await Join("rollover-"+entry.Label,entry.Slot)){
                var again=Roles().Single(r=>r.Slot==entry.Slot);
                if(JsonNode.Parse(again.StateJson)!["quest_daily_day"]?.GetValue<string>()!=CharStore.FatigueDay(boundary)||
                    CharStore.GetCompletedQuests(again).Contains(entry.Quest))throw new InvalidOperationException("Original actual rejoin future day "+entry.Label);
                await Exit(c);
            }
            rollovers.Add(new{entry.Label,entry.Slot,entry.Quest,Boundary=boundary.ToUnixTimeMilliseconds(),Before=before,After=after,RowBefore=row,RowAfter=updated,Mastery=store.CharacterMastery(updated)});
        }
        if(cases.Count!=2||rollovers.Count!=2)throw new InvalidOperationException("Missing rollovers");
        File.WriteAllBytes(args[0],JsonSerializer.SerializeToUtf8Bytes(new{SourceCommit=source,RustCommit=rust,Owner=owner,Initial=initial,Entries=headers,Cases=cases,Rollovers=rollovers,Complete=true}));
        Console.WriteLine("CSHARP_DAILYCAP_ROLLOVER_PASS handins=2 service-days=2 future-protection=true");
    }else{
    using(var c=await Join("partial",3)){await Probe(c,"not-ready",13050,false);await Exit(c);}
    using(var c=await Join("fault",0)){if(!await Probe(c,"account-save-fault",13050,false,true))await Exit(c);}
    await Restart();
    using(var c=await Join("first",0)){await Probe(c,"capped-13050",13050,true);await Probe(c,"same-session-repeat",13050,false);await Exit(c);}
    using(var c=await Join("second",1)){await Probe(c,"capped-13053",13053,true);await Exit(c);}
    using(var c=await Join("unbranched",2)){await Probe(c,"capped-no-mastery",13053,true);await Exit(c);}
    await Restart();
    using(var c=await Join("fresh",0)){await Probe(c,"fresh-repeat",13050,false);await Exit(c);}
    if(cases.Count!=7)throw new InvalidOperationException("Missing capped daily task cases");
    File.WriteAllBytes(args[0],JsonSerializer.SerializeToUtf8Bytes(new{SourceCommit=source,RustCommit=rust,Owner=owner,Initial=initial,Entries=headers,Cases=cases,Complete=true}));
    Console.WriteLine("CSHARP_DAILYCAP_PASS cases=7 ordinary-warm=true fresh-relogin=true");
    }
}finally{auth.Stop();stop.Cancel();listener.Stop();await authLoop;await gameLoop;stop.Dispose();}
