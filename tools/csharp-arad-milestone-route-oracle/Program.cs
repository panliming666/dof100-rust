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
if(args.Length!=2)throw new ArgumentException("Explicit imported earned receipt and evidence output required");
var source=Environment.GetEnvironmentVariable("SOURCE_COMMIT")!;
var rust=Environment.GetEnvironmentVariable("RUST_COMMIT")!;
if(source!="fd72e69992bcdf9cf46257469944832420df8a28"||!Regex.IsMatch(rust,"^[a-f0-9]{40}$"))throw new InvalidOperationException("Exact source and native pins required");
var receiptPath=Path.GetFullPath(args[0]);var output=Path.GetFullPath(args[1]);
if(Path.GetFileName(receiptPath)!="native-milestone-route.json"||Path.GetFileName(output)!="source-milestone-route.json"||Path.GetDirectoryName(receiptPath)!=Path.GetDirectoryName(output)||File.Exists(output))throw new InvalidOperationException("Private paired receipt path required");
var receipt=JsonNode.Parse(File.ReadAllBytes(receiptPath))!;
if(receipt["Complete"]!.GetValue<bool>()!=true||receipt["SourceCommit"]!.GetValue<string>()!=source||receipt["RustCommit"]!.GetValue<string>()!=rust||receipt["PaidDraws"]!.GetValue<int>()!=7||receipt["EarnedCapsules"]!.GetValue<int>()!=6||receipt["EarlierUsedCapsules"]!.GetValue<int>()!=1)throw new InvalidOperationException("Complete genuine native paid chain receipt required");
var connection=Environment.GetEnvironmentVariable("CN100_MYSQL_CONNECTION")!;
var options=new MySqlConnectionStringBuilder(connection);
var dbUser=Environment.GetEnvironmentVariable("RUST_AUTH_TEST_USER")??throw new InvalidOperationException("Temporary SQL user required");
if(!Regex.IsMatch(dbUser,"^audit_[0-9a-f]{12}$")||options.Server!="127.0.0.1"||options.Port!=33360||options.UserID!=dbUser||!Regex.IsMatch(options.Database,"^dnf100_arad_milestone_source_[0-9]+$"))throw new InvalidOperationException("Dedicated source schema required");
var owner=Environment.GetEnvironmentVariable("CN100_TEST_GAME_OWNER")??throw new InvalidOperationException("Temporary game owner required");
var password=Environment.GetEnvironmentVariable("CN100_TEST_GAME_PASSWORD")??throw new InvalidOperationException("Temporary game password required");
var mac=Environment.GetEnvironmentVariable("CN100_TEST_GAME_MAC")??throw new InvalidOperationException("Temporary game identifier required");
if(!Regex.IsMatch(owner,"^fixture_[0-9a-f]{12}$")||!Regex.IsMatch(password,"^[0-9a-f]{48}$")||!Regex.IsMatch(mac,"^[0-9a-f]{12}$")||receipt["Owner"]!.GetValue<string>()!=owner)throw new InvalidOperationException("Exact generated fixture identity required");
var dir=Path.GetDirectoryName(output)!;
var config=new AppConfig();CharStore.InitializeMySql(config);
var log=new FileLog(Path.Combine(dir,"milestone-source-log"));
string worldDir=Path.Combine(dir,"milestone-source-world");
var store=new CharStore(config,log,worldDir);
if(store.Counts()!=(0,0))throw new InvalidOperationException("Empty dedicated source schema required");
using var sql=new MySqlConnection(connection);sql.Open();
string Scalar(string command){using var q=new MySqlCommand(command,sql);return Convert.ToString(q.ExecuteScalar())!;}
string[] Rows(string command){using var q=new MySqlCommand(command,sql);using var r=q.ExecuteReader();var rows=new List<string>();while(r.Read())rows.Add(r.GetString(0));return rows.ToArray();}
long Revision()=>long.Parse(Scalar("SELECT revision FROM cn100_world WHERE singleton=1"));
JsonNode Globals()=>JsonNode.Parse(Scalar("SELECT globals_json FROM cn100_world WHERE singleton=1"))!;
JsonNode Account(JsonNode world)=>world["AdventureAccounts"]![owner]!;
AradAccount Arad(JsonNode world)=>JsonSerializer.Deserialize<AradAccount>(Account(world)["AradState"]!.GetValue<string>())!;
JsonNode DecodeWorld(JsonNode snapshot)=>JsonNode.Parse(snapshot["Globals"]!.GetValue<string>())!;
byte[] Body(JsonNode node)=>node.AsArray().Select(x=>x!.GetValue<byte>()).ToArray();
var imported=receipt["Before"]!;var expected=receipt["After"]!;
var importedWorld=DecodeWorld(imported);var expectedWorld=DecodeWorld(expected);
var importedArad=Arad(importedWorld);var expectedArad=Arad(expectedWorld);
var original=importedArad.Roster.Mercenaries.Single();var leveled=expectedArad.Roster.Mercenaries.Single();
var request=Body(receipt["Body"]!);
if(request.Length!=13||request[0]!=0||BitConverter.ToUInt32(request,1)!=0||BitConverter.ToUInt32(request,5)!=(uint)original.Id||BitConverter.ToInt32(request,9)!=5||!importedArad.TutorialGift||!importedArad.Recruited||original.Grade!=1||original.Exp!=50000||original.RewardLevel!=0||AradRoster.Template(original)==null||importedArad.Roster.Capsules!=5||leveled.Id!=original.Id||leveled.Grade!=1||leveled.Exp!=300000||leveled.Level!=10||leveled.RewardLevel!=10||expectedArad.Roster.Capsules!=0||Account(importedWorld)["Materials"]!["Ticket"]!.GetValue<int>()!=3||!JsonNode.DeepEquals(Account(importedWorld)["Materials"],Account(expectedWorld)["Materials"])||Account(expectedWorld)["Coins"]!.GetValue<int>()-Account(importedWorld)["Coins"]!.GetValue<int>()!=50||expected["Revision"]!.GetValue<long>()-imported["Revision"]!.GetValue<long>()!=1)throw new InvalidOperationException("Exact earned first milestone receipt required");
foreach(string field in new[]{"Accounts","Characters","Documents"})if(!JsonNode.DeepEquals(imported[field],expected[field]))throw new InvalidOperationException("Imported receipt changed unrelated records");
// Controlled import of the complete, unedited physical snapshot generated
// by the actual native source-legal paid-draw and first-use service proof.
// The source is not claimed to have drawn those random duplicates itself.
Console.WriteLine("CSHARP_ARAD_MILESTONE_STAGE:controlled-import");
var accounts=imported["Accounts"]!.AsArray();if(accounts.Count!=1)throw new InvalidOperationException("Only generated current owner required");
int ordinal=0;
foreach(var value in accounts){string raw=value!.GetValue<string>();if(JsonNode.Parse(raw)!["Id"]!.GetValue<string>()!=owner)throw new InvalidOperationException("Imported account owner mismatch");using var q=new MySqlCommand("INSERT INTO cn100_accounts(account_id,ordinal_value,snapshot_json) VALUES(@id,@ordinal,@raw)",sql);q.Parameters.AddWithValue("id",owner);q.Parameters.AddWithValue("ordinal",ordinal++);q.Parameters.AddWithValue("raw",raw);q.ExecuteNonQuery();}
var characters=imported["Characters"]!.AsArray();if(characters.Count!=2)throw new InvalidOperationException("Only generated original owner roster required");
ordinal=0;var roles=new List<CharRow>();
foreach(var value in characters){string raw=value!.GetValue<string>();var role=JsonSerializer.Deserialize<CharRow>(raw)!;if(role.AccountId!=owner)throw new InvalidOperationException("Imported character owner mismatch");roles.Add(role);using var q=new MySqlCommand("INSERT INTO cn100_characters(character_id,account_id,slot_value,character_name,ordinal_value,snapshot_json) VALUES(@id,@owner,@slot,@name,@ordinal,@raw)",sql);q.Parameters.AddWithValue("id",role.Id);q.Parameters.AddWithValue("owner",owner);q.Parameters.AddWithValue("slot",role.Slot);q.Parameters.AddWithValue("name",role.Name);q.Parameters.AddWithValue("ordinal",ordinal++);q.Parameters.AddWithValue("raw",raw);q.ExecuteNonQuery();}
foreach(var doc in imported["Documents"]!.AsArray()){using var q=new MySqlCommand("INSERT INTO cn100_documents(document_key,revision,payload) VALUES(@key,@revision,@raw)",sql);q.Parameters.AddWithValue("key",doc!["Key"]!.GetValue<string>());q.Parameters.AddWithValue("revision",doc["Revision"]!.GetValue<long>());q.Parameters.AddWithValue("raw",doc["Raw"]!.GetValue<string>());q.ExecuteNonQuery();}
using(var q=new MySqlCommand("UPDATE cn100_world SET revision=@revision,globals_json=@raw WHERE singleton=1",sql)){q.Parameters.AddWithValue("revision",imported["Revision"]!.GetValue<long>());q.Parameters.AddWithValue("raw",imported["Globals"]!.GetValue<string>());if(q.ExecuteNonQuery()!=1)throw new InvalidOperationException("Exact imported singleton required");}
var current=roles.Single(r=>r.Slot==0);store=new CharStore(config,log,worldDir);
long Now()=>DateTimeOffset.UtcNow.ToUnixTimeMilliseconds();
var headers=new List<object>();var cases=new List<object>();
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
async Task<TcpClient> Join(string label){
    seq=0;byte[] body=JsonSerializer.SerializeToUtf8Bytes(new{account=owner,password,mac});
    long loginAt=Now();
    using(var tcp=new TcpClient()){await tcp.ConnectAsync(IPAddress.Loopback,AuthHttpHost.Port);using var wire=tcp.GetStream();byte[] request=Encoding.ASCII.GetBytes($"POST /auth/login HTTP/1.1\r\nHost: localhost\r\nContent-Length: {body.Length}\r\nConnection: close\r\n\r\n");await wire.WriteAsync(request);await wire.WriteAsync(body);using var response=new MemoryStream();await wire.CopyToAsync(response);if(!Encoding.ASCII.GetString(response.ToArray()).StartsWith("HTTP/1.1 200"))throw new InvalidOperationException("Actual source own login");headers.Add(new{Label=label,Response=response.ToArray(),Now=loginAt});}
    var client=new TcpClient();await client.ConnectAsync((IPEndPoint)listener.LocalEndpoint);var stream=client.GetStream();
    var greeting=await Read(stream);if(!Key(greeting,1,1))throw new InvalidOperationException("Source greeting");
    await stream.WriteAsync(Packet(585,new byte[8].Concat(Encoding.ASCII.GetBytes(mac)).ToArray()).Concat(Packet(8,[])).ToArray());
    var roster=new List<byte[]>();for(int i=0;i<30;i++){var f=await Read(stream);roster.Add(f);if(Key(f,0,1767))break;}
    if(!roster.Any(f=>Key(f,0,2))||!Key(roster[^1],0,1767))throw new InvalidOperationException("Source original C8 roster");
    var mid=new List<byte>();byte[] name=Encoding.ASCII.GetBytes(owner);Wire.PutU32(mid,(uint)name.Length);mid.AddRange(name);mid.Add(0);Wire.PutU32(mid,0);mid.Add(0);Wire.PutU32(mid,0);Wire.PutU32(mid,512);mid.AddRange(new byte[512+12+2]);
    await stream.WriteAsync(Packet(1,mid.ToArray()));var login=await Read(stream);if(!Key(login,1,1)||login[16]!=1)throw new InvalidOperationException("Source own C1");
    var selection=await Barrier(stream,4,[0,0],2);
    if(!selection.Any(f=>Key(f,1,4)&&f[16]==1)||!selection.Any(f=>Key(f,0,707))||!selection.Any(f=>Key(f,0,1763)))throw new InvalidOperationException("Source real C4 initialization");
    var ready=await Barrier(stream,1715,new byte[16]);
    var online=(ConcurrentDictionary<int,GameSession>)typeof(GameServer).GetField("_online",Private)!.GetValue(game)!;
    if(!online.TryGetValue(current.Id,out var session)||session.Account!=owner||session.Selected?.Id!=current.Id||session.Phase!="Town"||!session.BackpackInitSent||session.EntryQuestSyncPending||session.AradRefreshAt!=0||session.ChallengeAwardPending||session.AradRegion!=0)throw new InvalidOperationException("Source actual C4 normal warm runtime "+label);
    if(session.ChallengeRows?.Any(c=>c.Completed&&!c.Claimed)!=false)throw new InvalidOperationException("Source pending challenges not supported by warm UI scope");
    var raw=session.Selected.StateJson;
    foreach(string key in new[]{CharStore.AradMailQueue,CharStore.WeeklyMailQueue,TitleBook.MailQueue})if(raw.Contains(key,StringComparison.Ordinal)||JsonNode.Parse(raw)![key]!=null)throw new InvalidOperationException("Source pending mail not supported by warm UI scope");
    headers.Add(new{Label=label+"-entry",Selection=selection,Ready=ready,Now=Now(),Selected=session.Selected,SourceWarm=true});
    return client;
}
async Task Exit(TcpClient client){var wire=client.GetStream();await wire.WriteAsync(Packet(3,[0]));var f=await Read(wire);if(!Key(f,1,3))throw new InvalidOperationException("Source clean exit");using var timeout=new CancellationTokenSource(TimeSpan.FromSeconds(15));if(await wire.ReadAsync(new byte[1],timeout.Token)!=0)throw new InvalidOperationException("Source exit did not close");}
async Task Restart(){auth.Stop();stop.Cancel();listener.Stop();await authLoop;await gameLoop;stop.Dispose();store=new CharStore(config,log,worldDir);pending=new AuthPending();auth=new AuthHttpHost(store,log,pending);stop=new CancellationTokenSource();authLoop=auth.RunAsync(stop.Token);listener=new TcpListener(IPAddress.Loopback,0);listener.Start();game=new GameServer(config,store,log,pending);gameLoop=game.RunAsync(listener,stop.Token);}

object Capture(){
    object[] rawDocs;using(var cmd=new MySqlCommand("SELECT document_key,revision,payload FROM cn100_documents ORDER BY document_key",sql))using(var reader=cmd.ExecuteReader()){var result=new List<object>();while(reader.Read())result.Add(new{Key=reader.GetString(0),Revision=reader.GetInt64(1),Raw=reader.GetString(2)});rawDocs=result.ToArray();}
    return new{Revision=Revision(),Globals=Scalar("SELECT globals_json FROM cn100_world WHERE singleton=1"),Accounts=Rows("SELECT snapshot_json FROM cn100_accounts ORDER BY ordinal_value,account_id"),Characters=Rows("SELECT snapshot_json FROM cn100_characters ORDER BY ordinal_value,character_id"),Documents=rawDocs};
}
void CompareState(JsonNode actual,JsonNode want,bool exactRevision=false){
    if(exactRevision&&actual["Revision"]!.GetValue<long>()!=want["Revision"]!.GetValue<long>()){Console.WriteLine("CSHARP_ARAD_MILESTONE_STATE_MISMATCH:revision");throw new InvalidOperationException("Original exact imported revision mismatch");}
    if(!JsonNode.DeepEquals(DecodeWorld(actual),DecodeWorld(want))){Console.WriteLine("CSHARP_ARAD_MILESTONE_STATE_MISMATCH:world");throw new InvalidOperationException("Original complete world mismatch");}
    foreach(string field in new[]{"Accounts","Characters","Documents"})if(!JsonNode.DeepEquals(actual[field],want[field])){Console.WriteLine("CSHARP_ARAD_MILESTONE_STATE_MISMATCH:"+field);throw new InvalidOperationException("Original unrelated physical mismatch");}
}
JsonNode Snapshot()=>JsonSerializer.SerializeToNode(Capture())!;
void CompareServiceFrames(byte[][] frames){
    var packets=receipt["Packets"]!.AsArray();if(frames.Length!=packets.Count)throw new InvalidOperationException("Original milestone response count mismatch");
    for(int i=0;i<frames.Length;i++){
        var packet=packets[i]!;var frame=frames[i];
        if(frame[0]!=packet["Class"]!.GetValue<byte>()||Op(frame)!=packet["Opcode"]!.GetValue<ushort>()||packet["Compressed"]!.GetValue<bool>()||frame[15]!=0||!frame.AsSpan(16).SequenceEqual(Body(packet["Body"]!))){Console.WriteLine($"CSHARP_ARAD_MILESTONE_PACKET_MISMATCH index={i} opcode={Op(frame)} expected={packet["Opcode"]!.GetValue<ushort>()}");throw new InvalidOperationException("Original milestone source packet differs from service receipt");}
    }
}
async Task Probe(TcpClient client,string label,byte[] body,bool success){
    Console.WriteLine("CSHARP_ARAD_MILESTONE_STAGE:"+label);
    var before=Snapshot();long at=Now();var frames=await Barrier(client.GetStream(),1802,body);var after=Snapshot();var command=frames.Take(frames.Length-1).ToArray();
    if(success){
        CompareState(before,imported);CompareState(after,expected);
        if(after["Revision"]!.GetValue<long>()-before["Revision"]!.GetValue<long>()!=1)throw new InvalidOperationException("Original milestone exactly one durable save");
        CompareServiceFrames(command);
    }else{
        if(command.Length!=1||!Key(command[0],1,1802)||!command[0].AsSpan(16).SequenceEqual(new byte[]{0,1,0})||!JsonNode.DeepEquals(before,after))throw new InvalidOperationException("Original rejected milestone must write zero rows");
    }
    cases.Add(new{Label=label,Opcode=1802,Body=body,Now=at,Frames=command,Before=before,After=after,Success=success});
}
try{
    CompareState(Snapshot(),imported,exactRevision:true);
    using(var live=await Join("first")){
        Console.WriteLine("CSHARP_ARAD_MILESTONE_STAGE:warm-owner");
        await Barrier(live.GetStream(),1395,BitConverter.GetBytes((ushort)current.Id));CompareState(Snapshot(),imported);
        await Probe(live,"bad-length",request[..12],false);
        await Probe(live,"milestone",request,true);
        await Probe(live,"replay",request,false);
        await Exit(live);
    }
    await Restart();byte[][] freshOverview;
    using(var fresh=await Join("fresh")){
        Console.WriteLine("CSHARP_ARAD_MILESTONE_STAGE:fresh-reselect");
        freshOverview=await Barrier(fresh.GetStream(),1395,BitConverter.GetBytes((ushort)current.Id));CompareState(Snapshot(),expected);
        foreach(ushort opcode in new ushort[]{1880,1882,1883})if(freshOverview.Count(f=>Key(f,0,opcode))!=1)throw new InvalidOperationException("Original milestone fresh member/status view required");
        await Probe(fresh,"fresh-replay",request,false);
        await Exit(fresh);
    }
    if(cases.Count!=4)throw new InvalidOperationException("Exact milestone route cases required");
    using(var evidence=new FileStream(output,FileMode.CreateNew,FileAccess.Write,FileShare.None))JsonSerializer.Serialize(evidence,new{SourceCommit=source,RustCommit=rust,Owner=owner,Entries=headers,Cases=cases,FreshOverview=freshOverview,ControlledImportedEarnedState=true,Complete=true});
    Console.WriteLine("CSHARP_ARAD_MILESTONE_ROUTE_PASS imported=1 capsules=5 exp=300000 reward=50 writes=1 rejected=3 fresh-reselect=true");
}finally{auth.Stop();stop.Cancel();listener.Stop();await authLoop;await gameLoop;stop.Dispose();}
