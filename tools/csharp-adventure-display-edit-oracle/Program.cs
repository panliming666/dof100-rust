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
if(options.Server!="127.0.0.1"||options.Port!=33360||options.UserID!="cn100_audit"||
    !Regex.IsMatch(options.Database,"^dnf100_adventure_display_source_[0-9]+$"))throw new InvalidOperationException("Dedicated source DB");
var dir=Path.GetDirectoryName(Path.GetFullPath(args[0]))!;Directory.CreateDirectory(dir);
var config=new AppConfig();CharStore.InitializeMySql(config);
var log=new FileLog(Path.Combine(dir,"source-log"));
string worldDir=Path.Combine(dir,"source-world");
var store=new CharStore(config,log,worldDir);
const string owner="adventure_display_owner", outsider="adventure_display_other", password="tcp-test-only", mac="aabbccddee63";
if(store.Counts()!=(0,0)||!store.CreateAccount(owner,password)||!store.CreateAccount(outsider,password))throw new InvalidOperationException("Fresh own synthetic source DB");
var commit=typeof(CharStore).GetMethod("CommitCharacterState",Private,null,[typeof(CharRow),typeof(string),typeof(int)],null)!;
CharRow Seed(string name,int slot,int level,byte grow,string account=owner){
    var role=store.CreateCharacter(account,name,0,slot,grow)??throw new InvalidOperationException("Original synthetic character create");
    var state=JsonNode.Parse(role.StateJson)!.AsObject();
    state["tutorial_finished"]=true;state["accepted_quests"]=new JsonArray();state["completed_quests"]=new JsonArray();
    state["level"]=level;state["exp"]=CharStore.TotalExpForLevel(level);state["grow_type"]=grow;state["gold"]=300;
    return (CharRow?)commit.Invoke(store,[role,state.ToJsonString(),level])??throw new InvalidOperationException("Original saved role fixture");
}
var current=Seed("冒险概览",0,10,0);
var hero=Seed("自有队员",1,90,0x21);
var alternate=Seed("较高队员",2,100,0x31);
var foreign=Seed("旁人队员",0,95,0x21,outsider);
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
    using(var tcp=new TcpClient()){await tcp.ConnectAsync(IPAddress.Loopback,AuthHttpHost.Port);using var wire=tcp.GetStream();byte[] request=Encoding.ASCII.GetBytes($"POST /auth/login HTTP/1.1\r\nHost: localhost\r\nContent-Length: {body.Length}\r\nConnection: close\r\n\r\n");await wire.WriteAsync(request);await wire.WriteAsync(body);using var response=new MemoryStream();await wire.CopyToAsync(response);if(!Encoding.ASCII.GetString(response.ToArray()).StartsWith("HTTP/1.1 200"))throw new InvalidOperationException("Actual source own login");headers.Add(new{Label=label,Body=body,Response=response.ToArray(),Now=loginAt});}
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
    Sql("CREATE TRIGGER adventure_display_fault BEFORE UPDATE ON cn100_world FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='adventure display fixture save failure'");
    try{
        var wire=client.GetStream();await wire.WriteAsync(Packet(opcode,body).Concat(Packet(469,[])).ToArray());
        for(int i=0;i<500;i++){
            byte[] frame;
            try{frame=await Read(wire);}catch(IOException){closed=true;break;}
            if(Key(frame,0,402))break;
            frames.Add(frame);
        }
    }finally{Sql("DROP TRIGGER adventure_display_fault");}
    var after=Capture();
    if(JsonSerializer.Serialize(before)!=JsonSerializer.Serialize(after))throw new InvalidOperationException("Original failed display save changed physical state");
    cases.Add(new{Label="save-fault",Opcode=opcode,Body=body,Frames=frames.ToArray(),Now=at,Before=before,After=after,Fault=true,Closed=closed,Success=false});
    return closed;
}

byte[] Set(byte group,int id,byte grow=0x21)=>new byte[]{group}.Concat(BitConverter.GetBytes(id)).Concat(new byte[]{0,grow}).ToArray();
async Task<byte> GetGroup(TcpClient client){
    var reply=await Barrier(client.GetStream(),1468,[0,0x21]);
    var f=reply[0];
    if(!Key(f,1,1468)||f[16]!=1||f[17]!=1||f[19]!=2)throw new InvalidOperationException("Original actual owner candidates");
    return f[18];
}
async Task Probe(TcpClient client,string label,ushort opcode,byte[] body,bool success,int expected=0){
    var before=Capture();var oldGlobal=Globals();long oldRev=Revision();long at=Now();
    var frames=await Barrier(client.GetStream(),opcode,body);
    var after=Capture();var newGlobal=Globals();long afterRev=Revision();
    if(opcode==1468){
        var frame=frames[0];
        if(frames.Length!=2||!Key(frame,1,1468)||frame[16]!=1||frame[17]!=1||frame[19]!=2||
            BitConverter.ToInt32(frame,32)!=alternate.Id||BitConverter.ToInt32(frame,84)!=hero.Id||
            JsonSerializer.Serialize(before)!=JsonSerializer.Serialize(after))
            throw new InvalidOperationException("Original own candidate read "+label);
    }else if(!success){
        if(frames.Length!=2||!Key(frames[0],1,opcode)||!frames[0].AsSpan(16).SequenceEqual(new byte[]{0,1,0})||JsonSerializer.Serialize(before)!=JsonSerializer.Serialize(after))
            throw new InvalidOperationException("Original rejected collection selection "+label);
    }else{
        var ack=frames[0];
        if(frames.Length!=3||!Key(ack,1,opcode)||ack[16]!=1||!Key(frames[1],0,1331)||
            (opcode==1469&&(ack.Length!=80||BitConverter.ToInt32(ack,36)!=expected))||
            (opcode==1470&&ack.Length!=17))
            throw new InvalidOperationException("Original collection ACK/profile "+label);
        var account=oldGlobal["AdventureAccounts"]![owner]!;
        var next=newGlobal["AdventureAccounts"]![owner]!;
        var display=account["Display"]?.DeepClone().AsObject()??new JsonObject();
        if(opcode==1469)display["1"]=expected;
        else display.Remove("1");
        if(!JsonNode.DeepEquals(display,next["Display"]))
            throw new InvalidOperationException("Original display ledger "+label);
        account["Display"]=next["Display"]!.DeepClone();
        if(!JsonNode.DeepEquals(oldGlobal,newGlobal)||afterRev!=oldRev+1)
            throw new InvalidOperationException("Original unrelated state or save boundary "+label);
        var collection=store.GetAdventureProfile(owner).Collection.Single(x=>x.Job==0&&AdventureRules.Branch(x)==1);
        if(collection.Id!=(opcode==1469?expected:alternate.Id))throw new InvalidOperationException("Original selected collection member "+label);
    }
    cases.Add(new{Label=label,Opcode=opcode,Body=body,Frames=frames.Take(frames.Length-1).ToArray(),Barrier=frames[^1],Now=at,Before=before,After=after,Success=success});
}
try{
    using(var warm=await Join("prepare"))await Exit(warm);
    await Restart();var initial=Capture();
    using(var live=await Join("fault")){
        byte group=await GetGroup(live);
        if(!await FaultProbe(live,1469,Set(group,hero.Id)))await Exit(live);
    }
    await Restart();
    using(var live=await Join("first")){
        byte group=await GetGroup(live);
        await Probe(live,"query",1468,[0,0x21],true);
        await Probe(live,"foreign",1469,Set(group,foreign.Id),false);
        await Probe(live,"wrong-group",1469,Set((byte)(group^1),hero.Id),false);
        await Probe(live,"higher-stage",1469,Set(group,hero.Id,0x31),false);
        await Probe(live,"short",1469,Set(group,hero.Id)[..6],false);
        await Probe(live,"missing-clear",1470,[0,6],false);
        await Probe(live,"set-low",1469,Set(group,hero.Id),true,hero.Id);
        await Probe(live,"repeat-low",1469,Set(group,hero.Id),true,hero.Id);
        await Probe(live,"set-high",1469,Set(group,alternate.Id,0x31),true,alternate.Id);
        await Probe(live,"clear",1470,[0,1],true);
        await Probe(live,"repeat-clear",1470,[0,1],true);
        await Probe(live,"persist-low",1469,Set(group,hero.Id),true,hero.Id);
        await Exit(live);
    }
    await Restart();
    using(var fresh=await Join("fresh")){
        if(store.GetAdventureProfile(owner).Collection.Single(x=>x.Job==0&&AdventureRules.Branch(x)==1).Id!=hero.Id)
            throw new InvalidOperationException("Source collection choice did not survive real rejoin");
        await Probe(fresh,"fresh-clear",1470,[0,1],true);
        await Probe(fresh,"fresh-query",1468,[0,0x21],true);
        await Exit(fresh);
    }
    if(cases.Count!=15)throw new InvalidOperationException("Missing collection display cases");
    File.WriteAllBytes(args[0],JsonSerializer.SerializeToUtf8Bytes(new{SourceCommit=source,RustCommit=rust,Owner=owner,Initial=initial,Entries=headers,Cases=cases,Complete=true}));
    Console.WriteLine("CSHARP_ADVENTURE_DISPLAY_EDIT_PASS cases=15 ordinary-warm=true fresh-relogin=true");
}finally{auth.Stop();stop.Cancel();listener.Stop();await authLoop;await gameLoop;stop.Dispose();}
