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
if(args.Length!=1)throw new ArgumentException("Explicit evidence output");
var source=Environment.GetEnvironmentVariable("SOURCE_COMMIT")!;
var rust=Environment.GetEnvironmentVariable("RUST_COMMIT")!;
if(source!="68d38fbd5e2a26e6cbef6a500325a27299ddac1f"||!Regex.IsMatch(rust,"^[a-f0-9]{40}$"))throw new InvalidOperationException("Pinned source and rust commits");
var connection=Environment.GetEnvironmentVariable("CN100_MYSQL_CONNECTION")!;
var options=new MySqlConnectionStringBuilder(connection);
var dbUser=Environment.GetEnvironmentVariable("RUST_AUTH_TEST_USER")??throw new InvalidOperationException("Temporary SQL user required");
if(!Regex.IsMatch(dbUser,"^audit_[0-9a-f]{12}$")||options.Server!="127.0.0.1"||options.Port!=33360||options.UserID!=dbUser||
    !Regex.IsMatch(options.Database,"^dnf100_adventure_gem_source_[0-9]+$"))throw new InvalidOperationException("Dedicated source DB");
var dir=Path.GetDirectoryName(Path.GetFullPath(args[0]))!;Directory.CreateDirectory(dir);
var config=new AppConfig();CharStore.InitializeMySql(config);
var log=new FileLog(Path.Combine(dir,"source-log"));
string worldDir=Path.Combine(dir,"source-world");
var store=new CharStore(config,log,worldDir);
var owner=Environment.GetEnvironmentVariable("CN100_TEST_GAME_OWNER")??throw new InvalidOperationException("Temporary game owner required");
var password=Environment.GetEnvironmentVariable("CN100_TEST_GAME_PASSWORD")??throw new InvalidOperationException("Temporary game password required");
var mac=Environment.GetEnvironmentVariable("CN100_TEST_GAME_MAC")??throw new InvalidOperationException("Temporary game identifier required");
if(!Regex.IsMatch(owner,"^fixture_[0-9a-f]{12}$")||!Regex.IsMatch(password,"^[0-9a-f]{48}$")||!Regex.IsMatch(mac,"^[0-9a-f]{12}$"))throw new InvalidOperationException("Dedicated generated fixture identity");
if(store.Counts()!=(0,0)||!store.CreateAccount(owner,password))throw new InvalidOperationException("Fresh own synthetic source DB");
var commit=typeof(CharStore).GetMethod("CommitCharacterState",Private,null,[typeof(CharRow),typeof(string),typeof(int)],null)!;
CharRow Seed(string name,int slot,int level,byte grow){
    var role=store.CreateCharacter(owner,name,0,slot,grow)??throw new InvalidOperationException("Original synthetic character create");
    var state=JsonNode.Parse(role.StateJson)!.AsObject();
    state["tutorial_finished"]=true;state["accepted_quests"]=new JsonArray();state["completed_quests"]=new JsonArray();
    state["level"]=level;state["exp"]=CharStore.TotalExpForLevel(level);state["grow_type"]=grow;state["gold"]=300;
    return (CharRow?)commit.Invoke(store,[role,state.ToJsonString(),level])??throw new InvalidOperationException("Original saved role fixture");
}
var current=Seed("冒险概览",0,10,0);
var hero=Seed("自有队员",1,90,0x21);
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
async Task<bool> FaultProbe(TcpClient client, ushort opcode, byte[] body){
    var before=Capture();long at=Now();var frames=new List<byte[]>();bool closed=false;
    Sql("CREATE TRIGGER adventure_gem_fault BEFORE UPDATE ON cn100_world FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='adventure gem shop fixture save failure'");
    try{
        var wire=client.GetStream();await wire.WriteAsync(Packet(opcode,body).Concat(Packet(469,[])).ToArray());
        for(int i=0;i<500;i++){
            byte[] frame;
            try{frame=await Read(wire);}catch(IOException){closed=true;break;}
            if(Key(frame,0,402))break;
            frames.Add(frame);
        }
    }finally{Sql("DROP TRIGGER adventure_gem_fault");}
    var after=Capture();
    if(JsonSerializer.Serialize(before)!=JsonSerializer.Serialize(after))throw new InvalidOperationException("Original failed Arad save changed physical state");
    cases.Add(new{Label="save-fault",Opcode=opcode,Body=body,Frames=frames.ToArray(),Now=at,Before=before,After=after,Fault=true,Closed=closed,Success=false});
    return closed;
}

JsonNode Arad(JsonNode global)=>JsonNode.Parse(global["AdventureAccounts"]![owner]!["AradState"]!.GetValue<string>())!;
async Task Probe(TcpClient client,string label,ushort opcode,byte[] body,bool success,int ticketChange=0,int credit=0){
    var before=Capture();var oldGlobal=Globals();long oldRev=Revision();long at=Now();
    var frames=await Barrier(client.GetStream(),opcode,body);
    var after=Capture();var newGlobal=Globals();long afterRev=Revision();
    if(!success){
        if(frames.Length!=2||!Key(frames[0],1,opcode)||!frames[0].AsSpan(16).SequenceEqual(new byte[]{0,1,0})||JsonSerializer.Serialize(before)!=JsonSerializer.Serialize(after))
            throw new InvalidOperationException("Original rejected adventure gem shop "+label);
    }else{
        var ack=frames[^2];
        if(!Key(ack,1,opcode)||ack[16]!=1||!frames.Any(f=>Key(f,0,1883))||
            (opcode==1800&&(!frames.Any(f=>Key(f,0,1880))||ack.Length!=17))||
            (opcode==1805&&(ack.Length!=21||BitConverter.ToInt32(ack,17)!=credit)))
            throw new InvalidOperationException("Original introduction/login publication "+label);
        var oldAccount=oldGlobal["AdventureAccounts"]![owner]!;
        var newAccount=newGlobal["AdventureAccounts"]![owner]!;
        var oldArad=Arad(oldGlobal);var target=oldArad.DeepClone();
        if(ticketChange!=0){
            if(ticketChange!=10||oldArad["TutorialGift"]!.GetValue<bool>())throw new InvalidOperationException("Original prior tutorial receipt");
            target["TutorialGift"]=true;
        }
        if(credit!=0){
            if(credit!=100)throw new InvalidOperationException("Ordinary full login fixture");
            target["ConnectDay"]=CharStore.AdventureServiceDay();
            target["Roster"]!["LoginPartialDay"]=-1;
            target["Roster"]!["LoginPaid"]=0;
        }
        if(!JsonNode.DeepEquals(target,Arad(newGlobal))||
            newAccount["Materials"]!["Ticket"]!.GetValue<int>()-oldAccount["Materials"]!["Ticket"]!.GetValue<int>()!=ticketChange||
            newAccount["Coins"]!.GetValue<int>()-oldAccount["Coins"]!.GetValue<int>()!=credit||
            (ticketChange!=0&&!frames.Any(f=>Key(f,0,13))))
            throw new InvalidOperationException("Original account reward or receipt mismatch "+label);
        oldAccount["Materials"]!["Ticket"]=newAccount["Materials"]!["Ticket"]!.DeepClone();
        oldAccount["Coins"]=newAccount["Coins"]!.DeepClone();
        oldAccount["ChallengeState"]=newAccount["ChallengeState"]!.DeepClone();
        oldAccount["AradState"]=newAccount["AradState"]!.DeepClone();
        if(!JsonNode.DeepEquals(oldGlobal,newGlobal))throw new InvalidOperationException("Original unrelated account mutation "+label);
        if(ticketChange==0&&credit==0&&JsonSerializer.Serialize(before)!=JsonSerializer.Serialize(after))
            throw new InvalidOperationException("Original repeat changes physical state "+label);
        if((ticketChange!=0||credit!=0)&&afterRev<=oldRev)throw new InvalidOperationException("Original reward not saved "+label);
    }
    cases.Add(new{Label=label,Opcode=opcode,Body=body,Frames=frames.Take(frames.Length-1).ToArray(),Barrier=frames[^1],Now=at,Before=before,After=after,Success=success});
}
byte[] Buy(int quantity)=>new byte[]{3}.Concat(BitConverter.GetBytes(10316361)).Concat(BitConverter.GetBytes(quantity)).ToArray();
async Task ShopProbe(TcpClient client,string label,int quantity,bool success){
    var before=Capture();var oldGlobal=Globals();long oldRev=Revision();long at=Now();
    var body=Buy(quantity);var frames=await Barrier(client.GetStream(),1406,body);
    var after=Capture();var newGlobal=Globals();long afterRev=Revision();
    var oldAccount=oldGlobal["AdventureAccounts"]![owner]!;
    var newAccount=newGlobal["AdventureAccounts"]![owner]!;
    if(!success){
        if(frames.Length!=4||!Key(frames[0],1,1406)||!frames[0].AsSpan(16).SequenceEqual(new byte[]{0,1,0})||
            !Key(frames[1],0,488)||!Key(frames[2],0,488)||JsonSerializer.Serialize(before)!=JsonSerializer.Serialize(after))
            throw new InvalidOperationException("Original failure shop transaction "+label);
    }else{
        var ack=frames.SingleOrDefault(f=>Key(f,1,1406));
        if(ack==null||ack.Length!=17||ack[16]!=1||!frames.Any(f=>Key(f,0,13))||!frames.Any(f=>Key(f,0,1331))||
            frames.Count(f=>Key(f,0,488))!=2||afterRev!=oldRev+1)
            throw new InvalidOperationException("Original receipt publication "+label);
        var bought=oldAccount["Purchases"]?["10316361"]?.GetValue<int>()??0;
        if(newAccount["Purchases"]?["10316361"]?.GetValue<int>()!=bought+quantity||
            oldAccount["Coins"]!.GetValue<int>()-newAccount["Coins"]!.GetValue<int>()!=100*quantity||
            newAccount["Materials"]!["Gem"]!.GetValue<int>()-oldAccount["Materials"]!["Gem"]!.GetValue<int>()!=quantity)
            throw new InvalidOperationException("Original source coin/month/gem conservation "+label);
        var purchases=oldAccount["Purchases"]?.DeepClone().AsObject()??new JsonObject();
        purchases["10316361"]=bought+quantity;
        oldAccount["Purchases"]=purchases;oldAccount["Coins"]=newAccount["Coins"]!.DeepClone();
        oldAccount["Materials"]!["Gem"]=newAccount["Materials"]!["Gem"]!.DeepClone();
        if(!JsonNode.DeepEquals(oldGlobal,newGlobal))throw new InvalidOperationException("Original unrelated shop state "+label);
        var p=JsonSerializer.SerializeToElement(before);var n=JsonSerializer.SerializeToElement(after);
        foreach(string key in new[]{"Accounts","Characters","Documents"})
            if(p.GetProperty(key).GetRawText()!=n.GetProperty(key).GetRawText())throw new InvalidOperationException("Original account-only material touched role "+label);
    }
    cases.Add(new{Label=label,Opcode=1406,Body=body,Frames=frames.Take(frames.Length-1).ToArray(),Barrier=frames[^1],Now=at,Before=before,After=after,Success=success});
}
try{
    using(var warm=await Join("prepare"))await Exit(warm);
    await Restart();var initial=Capture();
    using(var live=await Join("first")){
        await ShopProbe(live,"before-income",1,false);
        await Probe(live,"earned-naturally",1805,[],true,ticketChange:10,credit:100);
        await ShopProbe(live,"zero-quantity",0,false);
        await ShopProbe(live,"over-limit",151,false);
        if(!await FaultProbe(live,1406,Buy(1)))await Exit(live);
    }
    await Restart();
    using(var live=await Join("success")){
        await ShopProbe(live,"paid-gem",1,true);
        await ShopProbe(live,"repeat-insufficient",1,false);
        await Exit(live);
    }
    await Restart();
    using(var fresh=await Join("fresh")){
        await Probe(fresh,"no-extra-income",1805,[],true);
        await ShopProbe(fresh,"fresh-insufficient",1,false);
        await Exit(fresh);
    }
    if(cases.Count!=9)throw new InvalidOperationException("Missing normal gem shop cases");
    File.WriteAllBytes(args[0],JsonSerializer.SerializeToUtf8Bytes(new{SourceCommit=source,RustCommit=rust,Owner=owner,Initial=initial,Entries=headers,Cases=cases,Complete=true}));
    Console.WriteLine("CSHARP_ADVENTURE_GEM_SHOP_PASS cases=9 ordinary-warm=true fresh-relogin=true");
}finally{auth.Stop();stop.Cancel();listener.Stop();await authLoop;await gameLoop;stop.Dispose();}
