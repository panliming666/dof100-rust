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
bool mercenaryPresetMode=args.Length==2&&args[1]=="--mercenary-preset";
if(args.Length!=1&&!mercenaryPresetMode)throw new ArgumentException("Explicit evidence output");
var source=Environment.GetEnvironmentVariable("SOURCE_COMMIT")!;
var rust=Environment.GetEnvironmentVariable("RUST_COMMIT")!;
// The historical intro oracle retains its original 68 pin by default.
// The current recruit regression explicitly opts into the complete fd72
// source world; do not normalize or omit newly persisted source fields.
var expectedSource=Environment.GetEnvironmentVariable("ARAD_INTRO_SOURCE_MODE") switch {
    null => "68d38fbd5e2a26e6cbef6a500325a27299ddac1f",
    "fd72" => "fd72e69992bcdf9cf46257469944832420df8a28",
    _ => throw new InvalidOperationException("Unsupported Arad intro source mode")
};
if(source!=expectedSource||!Regex.IsMatch(rust,"^[a-f0-9]{40}$")||mercenaryPresetMode&&expectedSource!="fd72e69992bcdf9cf46257469944832420df8a28")throw new InvalidOperationException("Pinned source and rust commits");
var connection=Environment.GetEnvironmentVariable("CN100_MYSQL_CONNECTION")!;
var options=new MySqlConnectionStringBuilder(connection);
var dbUser=Environment.GetEnvironmentVariable("RUST_AUTH_TEST_USER")??throw new InvalidOperationException("Temporary SQL user required");
if(!Regex.IsMatch(dbUser,"^audit_[0-9a-f]{12}$")||options.Server!="127.0.0.1"||options.Port!=33360||options.UserID!=dbUser||
    !Regex.IsMatch(options.Database,"^dnf100_arad_intro_source_[0-9]+$"))throw new InvalidOperationException("Dedicated source DB");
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
    Sql("CREATE TRIGGER arad_intro_fault BEFORE UPDATE ON cn100_world FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='Arad introduction fixture save failure'");
    try{
        var wire=client.GetStream();await wire.WriteAsync(Packet(opcode,body).Concat(Packet(469,[])).ToArray());
        for(int i=0;i<500;i++){
            byte[] frame;
            try{frame=await Read(wire);}catch(IOException){closed=true;break;}
            if(Key(frame,0,402))break;
            frames.Add(frame);
        }
    }finally{Sql("DROP TRIGGER arad_intro_fault");}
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
            throw new InvalidOperationException("Original rejected Arad introduction "+label);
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
// Optional genuine earned-mercenary proof. Each source command uses its own
// real generated account and original session; no selected member is seeded.
async Task<object> EarnedMercenaryPreset(){
    var presetCases=new List<object>();
    byte[] Rename(uint index,string value)=>BitConverter.GetBytes(index).Concat(BitConverter.GetBytes(value.Length)).Concat(Encoding.ASCII.GetBytes(value)).ToArray();
    byte[] Seats(uint index,uint memberId,bool duplicate=false,bool ambiguous=false){
        byte[] body=new byte[73];BitConverter.GetBytes(index).CopyTo(body,0);
        BitConverter.GetBytes(memberId).CopyTo(body,25);
        if(duplicate)BitConverter.GetBytes(memberId).CopyTo(body,37);
        if(ambiguous)BitConverter.GetBytes((uint)hero.Id).CopyTo(body,33);
        return body;
    }
    JsonObject Expected(uint index,string name,uint memberId){
        var seats=new JsonArray();
        for(int i=0;i<4;i++)seats.Add(new JsonObject{["Character"]=0,["Mercenary"]=i==0?memberId:0,["Region"]=0});
        return new JsonObject{["Index"]=index,["Name"]=name,["Seats"]=seats};
    }
    void Unrelated(object before,object after){
        var previous=JsonSerializer.SerializeToNode(before)!;var later=JsonSerializer.SerializeToNode(after)!;
        foreach(string field in new[]{"Accounts","Characters","Documents"})if(!JsonNode.DeepEquals(previous[field],later[field]))throw new InvalidOperationException("Original unrelated physical owner mutation");
    }
    async Task<byte[]?> Preset(TcpClient client,string label,ushort opcode,byte[] body,JsonObject? expected){
        Console.WriteLine("CSHARP_EARNED_MERCENARY_PRESET_STAGE:"+label);
        var before=Capture();var oldGlobal=Globals();long oldRev=Revision(),at=Now();
        var frames=await Barrier(client.GetStream(),opcode,body);
        var after=Capture();var newGlobal=Globals();long afterRev=Revision();
        if(expected==null){
            if(frames.Length!=2||!Key(frames[0],1,opcode)||!frames[0].AsSpan(16).SequenceEqual(new byte[]{0,1,0})||JsonSerializer.Serialize(before)!=JsonSerializer.Serialize(after))throw new InvalidOperationException("Original earned mercenary preset rejection");
        }else{
            if(frames.Length!=3||!Key(frames[0],0,1879)||!Key(frames[1],1,opcode)||!frames[1].AsSpan(16).SequenceEqual(new byte[]{1}))throw new InvalidOperationException("Original earned mercenary preset packet order");
            var oldArad=Arad(oldGlobal);var target=oldArad.DeepClone();uint index=expected["Index"]!.GetValue<uint>();
            if(index==0)target["Current"]=expected.DeepClone();
            else{
                var presets=target["Roster"]!["Presets"]!.AsArray();int found=-1;
                for(int i=0;i<presets.Count;i++)if(presets[i]!["Index"]!.GetValue<uint>()==index){found=i;break;}
                if(found<0)presets.Add(expected.DeepClone());else presets[found]=expected.DeepClone();
            }
            bool changed=!JsonNode.DeepEquals(oldArad,target);
            if(afterRev-oldRev!=(changed?1:0)||!JsonNode.DeepEquals(target,Arad(newGlobal)))throw new InvalidOperationException("Original earned mercenary preset save mismatch");
            oldGlobal["AdventureAccounts"]![owner]!["AradState"]=newGlobal["AdventureAccounts"]![owner]!["AradState"]!.DeepClone();
            if(!JsonNode.DeepEquals(oldGlobal,newGlobal))throw new InvalidOperationException("Original unrelated account mutation");
            if(!changed&&JsonSerializer.Serialize(before)!=JsonSerializer.Serialize(after))throw new InvalidOperationException("Original repeated earned mercenary preset write");
        }
        Unrelated(before,after);
        int expectedWrites=label is "rename" or "save" or "apply"?1:0;
        if(afterRev-oldRev!=expectedWrites)throw new InvalidOperationException("Original exact earned mercenary preset write count");
        presetCases.Add(new{Label=label,Opcode=opcode,Body=body,Frames=frames.Take(frames.Length-1).ToArray(),Now=at,Expected=expected,Success=expected!=null,Writes=afterRev-oldRev});
        return expected==null?null:frames[0];
    }
    uint mercenary;int grade,job,grow;byte[] last;JsonNode expectedOwner;
    using(var live=await Join("preset-earn")){
        await Barrier(live.GetStream(),1395,BitConverter.GetBytes((ushort)current.Id));
        Console.WriteLine("CSHARP_EARNED_MERCENARY_PRESET_STAGE:paid-recruit");
        var before=Capture();var oldGlobal=Globals();long oldRev=Revision();var original=Arad(oldGlobal);
        var oldAccount=oldGlobal["AdventureAccounts"]![owner]!;
        if(!original["TutorialGift"]!.GetValue<bool>()||original["Recruited"]!.GetValue<bool>()||original["Roster"]!["Mercenaries"]!.AsArray().Count!=0||original["Roster"]!["NextId"]!.GetValue<int>()!=1||oldAccount["Materials"]!["Ticket"]!.GetValue<int>()!=10||oldAccount["Materials"]!["EventTicket"]!.GetValue<int>()!=0||oldAccount["Materials"]!["SpecialTicket"]!.GetValue<int>()!=0)throw new InvalidOperationException("Original genuine intro ticket state required");
        var frames=await Barrier(live.GetStream(),1801,new byte[4]);var after=Capture();var global=Globals();var actual=Arad(global);var newAccount=global["AdventureAccounts"]![owner]!;
        var roster=actual["Roster"]!["Mercenaries"]!.AsArray();if(roster.Count!=1)throw new InvalidOperationException("Original single paid mercenary required");
        var unit=roster[0]!.Deserialize<AradUnit>()!;mercenary=(uint)unit.Id;grade=unit.Grade;job=unit.Job;grow=unit.Grow;
        if(mercenary!=1||grade<1||grade>4||AradRoster.Template(unit)==null||unit.Exp!=0||unit.RewardLevel!=0)throw new InvalidOperationException("Original legit sampled unit required");
        var ack=frames[^2];if(frames.Length<4||!Key(frames[^4],0,1882)||!Key(frames[^3],0,1883)||!Key(ack,1,1801)||ack.Length!=38||ack[16]!=1||BitConverter.ToUInt32(ack,17)!=1||BitConverter.ToUInt32(ack,21)!=mercenary||BitConverter.ToInt32(ack,25)!=grade-1||BitConverter.ToInt32(ack,29)!=job||BitConverter.ToInt32(ack,33)!=grow||ack[37]!=0)throw new InvalidOperationException("Original paid draw response shape");
        var target=original.DeepClone();target["Recruited"]=true;target["Roster"]!["NextId"]=2;target["Roster"]!["Mercenaries"]!.AsArray().Add(roster[0]!.DeepClone());
        if(Revision()!=oldRev+1||!JsonNode.DeepEquals(target,actual)||newAccount["Materials"]!["Ticket"]!.GetValue<int>()!=9)throw new InvalidOperationException("Original single paid draw durable delta");
        oldAccount["Materials"]!["Ticket"]=9;oldAccount["ChallengeState"]=newAccount["ChallengeState"]!.DeepClone();oldAccount["AradState"]=newAccount["AradState"]!.DeepClone();
        if(!JsonNode.DeepEquals(oldGlobal,global))throw new InvalidOperationException("Original paid draw unrelated account mutation");
        Unrelated(before,after);
        const string name="merc-team";
        string currentName=actual["Current"]?["Name"]?.GetValue<string>()??"";
        await Preset(live,"rename",1799,Rename(1,name),Expected(1,name,0));
        await Preset(live,"save",1798,Seats(1,mercenary),Expected(1,name,mercenary));
        await Preset(live,"duplicate",1798,Seats(1,mercenary,duplicate:true),null);
        await Preset(live,"ambiguous",1798,Seats(1,mercenary,ambiguous:true),null);
        await Preset(live,"apply",1798,Seats(0,mercenary),Expected(0,currentName,mercenary));
        last=(await Preset(live,"repeat",1798,Seats(0,mercenary),Expected(0,currentName,mercenary)))!;
        expectedOwner=Globals()["AdventureAccounts"]![owner]!.DeepClone();
        await Exit(live);
    }
    await Restart();
    using(var fresh=await Join("preset-fresh")){
        Console.WriteLine("CSHARP_EARNED_MERCENARY_PRESET_STAGE:fresh-reselect");
        var overview=await Barrier(fresh.GetStream(),1395,BitConverter.GetBytes((ushort)current.Id));
        if(!overview.Any(f=>Key(f,0,1879)&&f.AsSpan(16).SequenceEqual(last.AsSpan(16)))||!JsonNode.DeepEquals(Globals()["AdventureAccounts"]![owner],expectedOwner))throw new InvalidOperationException("Original earned mercenary preset fresh view");
        string currentName=Arad(Globals())["Current"]!["Name"]!.GetValue<string>();
        await Preset(fresh,"fresh-repeat",1798,Seats(0,mercenary),Expected(0,currentName,mercenary));
        await Exit(fresh);
    }
    if(presetCases.Count!=7)throw new InvalidOperationException("Exact seven earned mercenary preset cases required");
    return new{Mercenary=mercenary,Grade=grade,Job=job,Grow=grow,Cases=presetCases,Complete=true};
}
try{
    using(var warm=await Join("prepare"))await Exit(warm);
    await Restart();var initial=Capture();
    using(var live=await Join("fault")){
        if(!await FaultProbe(live,1800,[0]))await Exit(live);
    }
    await Restart();
    using(var live=await Join("first")){
        var overview=await Barrier(live.GetStream(),1395,BitConverter.GetBytes((ushort)current.Id));
        if(!overview.Any(f=>Key(f,0,1883)))throw new InvalidOperationException("Original warm introduction view");
        await Probe(live,"bad-intro-length",1800,[],false);
        await Probe(live,"bad-login-length",1805,[0],false);
        await Probe(live,"intro-first",1800,[0],true,ticketChange:10);
        await Probe(live,"intro-repeat",1800,[0],true);
        await Probe(live,"login-first",1805,[],true,credit:100);
        await Probe(live,"login-repeat",1805,[],true);
        await Exit(live);
    }
    await Restart();
    using(var fresh=await Join("fresh")){
        await Probe(fresh,"fresh-intro-repeat",1800,[0],true);
        await Probe(fresh,"fresh-login-repeat",1805,[],true);
        await Exit(fresh);
    }
    if(cases.Count!=9)throw new InvalidOperationException("Missing introduction cases");
    if(mercenaryPresetMode){
        await Restart();var preset=await EarnedMercenaryPreset();
        File.WriteAllBytes(args[0],JsonSerializer.SerializeToUtf8Bytes(new{SourceCommit=source,RustCommit=rust,Owner=owner,Initial=initial,Entries=headers,Cases=cases,MercenaryPreset=preset,Complete=true}));
        Console.WriteLine("CSHARP_EARNED_MERCENARY_PRESET_PASS paid=1 cases=7 writes=3 rejected=2 repeated=2 fresh-reselect=true");
    }else File.WriteAllBytes(args[0],JsonSerializer.SerializeToUtf8Bytes(new{SourceCommit=source,RustCommit=rust,Owner=owner,Initial=initial,Entries=headers,Cases=cases,Complete=true}));
    Console.WriteLine("CSHARP_ARAD_INTRO_REWARD_PASS cases=9 ordinary-warm=true fresh-relogin=true");
}finally{auth.Stop();stop.Cancel();listener.Stop();await authLoop;await gameLoop;stop.Dispose();}
