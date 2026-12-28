using System.Buffers.Binary;
using System.Net;
using System.Net.Sockets;
using System.Text;
using System.Text.Json;
using System.Text.Json.Nodes;
using System.Text.RegularExpressions;
using FreshRoot;
using MySqlConnector;
const string Pin="68d38fbd5e2a26e6cbef6a500325a27299ddac1f";
string rust=Environment.GetEnvironmentVariable("RUST_COMMIT")??"";
bool weekly=Environment.GetEnvironmentVariable("ARAD_DUAL_WEEKLY_MODE")=="1";
if(args.Length!=1||Environment.GetEnvironmentVariable("SOURCE_COMMIT")!=Pin||!Regex.IsMatch(rust,"^[0-9a-f]{40}$"))throw new InvalidDataException("Pinned source and native commits required");
string connection=Environment.GetEnvironmentVariable("CN100_MYSQL_CONNECTION")??throw new InvalidDataException("Dedicated database required");
var options=new MySqlConnectionStringBuilder(connection);
string dbUser=Environment.GetEnvironmentVariable("RUST_AUTH_TEST_USER")??"";
if(!Regex.IsMatch(dbUser,"^audit_[0-9a-f]{12}$")||options.Server!="127.0.0.1"||options.Port!=33360||options.UserID!=dbUser||
    !Regex.IsMatch(options.Database,"^dnf100_arad_dual_prefs_source_[0-9]+$"))throw new InvalidDataException("Dedicated local source DB");
string output=Path.GetFullPath(args[0]),dir=Path.GetDirectoryName(output)!;Directory.CreateDirectory(dir);
string Env(string key)=>Environment.GetEnvironmentVariable(key)??throw new InvalidDataException("Generated synthetic identity required");
var viewer=Env("CN100_TEST_GAME_OWNER");
var owners=new[]{viewer,viewer};
var password=Env("CN100_TEST_GAME_PASSWORD");
var passwords=new[]{password,password};
var identifiers=new[]{Env("CN100_TEST_GAME_MAC"),Env("CN100_TEST_GAME_MAC2")};
if(!Regex.IsMatch(viewer,"^fixture_[0-9a-f]{12}$")||!Regex.IsMatch(password,"^[0-9a-f]{48}$")||identifiers.Distinct().Count()!=2||identifiers.Any(x=>!Regex.IsMatch(x,"^[0-9a-f]{12}$")))
    throw new InvalidDataException("One generated owner and two separate authenticated transports required");
var cfg=new AppConfig();CharStore.InitializeMySql(cfg);
var log=new FileLog(Path.Combine(dir,"arad-dual-prefs-source-log"));
var store=new CharStore(cfg,log,Path.Combine(dir,"arad-dual-prefs-source-world"));
if(store.Counts()!=(0,0))throw new InvalidDataException("Fresh isolated source");
if(!store.CreateAccount(viewer,password))throw new InvalidDataException("Original synthetic account creation");
var first=store.CreateCharacter(viewer,"冒险甲",9,0,CharStore.NormalizeCareer(9,1))??throw new InvalidDataException("Original first own low-level role");
var second=store.CreateCharacter(viewer,"冒险乙",9,1,CharStore.NormalizeCareer(9,1))??throw new InvalidDataException("Original second own low-level role");
object Capture(){
    using var sql=new MySqlConnection(connection);sql.Open();
    string[] Rows(string query){using var cmd=new MySqlCommand(query,sql);using var reader=cmd.ExecuteReader();var values=new List<string>();while(reader.Read())values.Add(reader.GetString(0));return values.ToArray();}
    var accounts=Rows("SELECT snapshot_json FROM cn100_accounts ORDER BY ordinal_value,account_id");
    var characters=Rows("SELECT snapshot_json FROM cn100_characters ORDER BY ordinal_value,character_id");
    var documents=new List<object>();
    using(var cmd=new MySqlCommand("SELECT document_key,revision,payload FROM cn100_documents ORDER BY document_key",sql))
    using(var reader=cmd.ExecuteReader())while(reader.Read())documents.Add(new{Key=reader.GetString(0),Revision=reader.GetInt64(1),Raw=reader.GetString(2)});
    using var world=new MySqlCommand("SELECT revision,globals_json FROM cn100_world WHERE singleton=1",sql);using var w=world.ExecuteReader();
    if(!w.Read())throw new InvalidDataException("Original physical source snapshot");
    return new{Revision=w.GetInt64(0),Globals=w.GetString(1),Accounts=accounts,Characters=characters,Documents=documents.ToArray()};
}
var pending=new AuthPending();var auth=new AuthHttpHost(store,log,pending);
using var stop=new CancellationTokenSource();var authLoop=auth.RunAsync(stop.Token);
var listener=new TcpListener(IPAddress.Loopback,0);listener.Start();
var game=new GameServer(cfg,store,log,pending);
var defaults=game.Activities.Read();var settings=game.Activities.Update(defaults.Revision,true,defaults.Events.Select(e=>e with{Enabled=false}).ToArray());
var gameLoop=game.RunAsync(listener,stop.Token);
var entries=new List<object>();var steps=new List<object>();
static ushort Op(byte[] f)=>BinaryPrimitives.ReadUInt16LittleEndian(f.AsSpan(1));
static bool Key(byte[] f,byte c,ushort op)=>f[0]==c&&Op(f)==op;
long Now()=>DateTimeOffset.UtcNow.ToUnixTimeMilliseconds();
async Task<NativeClient> Open(int index,string label){
    var owner=owners[index];long at=Now();
    byte[] authBody=JsonSerializer.SerializeToUtf8Bytes(new{account=owner,password=passwords[index],mac=identifiers[index]});
    byte[] reply;
    using(var http=new TcpClient()){
        await http.ConnectAsync(IPAddress.Loopback,AuthHttpHost.Port);
        using var stream=http.GetStream();using var timeout=new CancellationTokenSource(TimeSpan.FromSeconds(20));
        await stream.WriteAsync(Encoding.ASCII.GetBytes($"POST /auth/login HTTP/1.1\r\nHost: localhost\r\nContent-Length: {authBody.Length}\r\nConnection: close\r\n\r\n"),timeout.Token);
        await stream.WriteAsync(authBody,timeout.Token);using var memory=new MemoryStream();await stream.CopyToAsync(memory,timeout.Token);reply=memory.ToArray();
        if(!Encoding.UTF8.GetString(reply).StartsWith("HTTP/1.1 200 "))throw new InvalidDataException("Original HTTP login rejected");
    }
    var c=new NativeClient();await c.Client.ConnectAsync((IPEndPoint)listener.LocalEndpoint);
    using var welcomeTimeout=new CancellationTokenSource(TimeSpan.FromSeconds(20));
    if(!Key(await c.Read(welcomeTimeout.Token),1,1))throw new InvalidDataException("Original welcome missing");
    await c.Send(585,new byte[8].Concat(Encoding.ASCII.GetBytes(identifiers[index])).ToArray(),welcomeTimeout.Token);
    var mid=new List<byte>();Wire.PutU32(mid,(uint)owner.Length);mid.AddRange(Encoding.ASCII.GetBytes(owner));mid.Add(0);Wire.PutU32(mid,0);mid.Add(0);Wire.PutU32(mid,0);Wire.PutU32(mid,512);mid.AddRange(new byte[512+12+2]);
    var login=await c.Exchange(1,mid.ToArray());if(!login.Any(f=>Key(f,1,1)&&f[16]==1))throw new InvalidDataException("Original actual TCP login");
    var roster=await c.Exchange(8,[]);if(!roster.Any(f=>Key(f,0,2)))throw new InvalidDataException("Original roster");
    entries.Add(new{Label=label,Account=owner,Index=index,Response=reply,Now=at});
    return c;
}


void CheckHeroes(byte[] frame,byte region){
    if(!Key(frame,0,1880)||frame.Length<24)throw new InvalidDataException("Original owned hero region notification");
    int count=BitConverter.ToInt32(frame,20);
    if(count<=0||frame.Length!=24+69*count)throw new InvalidDataException("Original owned member list");
    for(int i=0;i<count;i++)if(frame[24+69*i]!=region)throw new InvalidDataException("Original owned member region not selected");
}
async Task Setup(NativeClient c,string label,ushort opcode,byte[] body){
    long at=Now();var frames=await c.Exchange(opcode,body);
    var selected=frames.Where(f=>Key(f,0,1880)).ToArray();
    if(opcode==4){
        if(!frames.Any(f=>Key(f,1,4)&&f[16]==1)||selected.Length!=1)throw new InvalidDataException("Original C4 hero display");
        CheckHeroes(selected[0],0);
    }
    steps.Add(new{Label=label,Opcode=opcode,Body=body,Now=at,Setup=true,Frames=selected});
}
async Task Exit(NativeClient client,int id){
    await client.Probe();
    using var timeout=new CancellationTokenSource(TimeSpan.FromSeconds(20));
    await client.Send(3,[0],timeout.Token);
    if(!Key(await client.Read(timeout.Token),1,3))throw new InvalidDataException("Original clean owner logout");
    client.Dispose();
    for(int i=0;i<100&&game.IsOnline(id);i++)await Task.Delay(20);
    if(game.IsOnline(id))throw new InvalidDataException("Original owner did not retire");
}
byte[] PublicArea(){var b=new byte[20];BitConverter.GetBytes(38u).CopyTo(b,0);BitConverter.GetBytes((ushort)622).CopyTo(b,5);BitConverter.GetBytes((ushort)196).CopyTo(b,7);b[9]=5;return b;}
async Task Select(NativeClient c,string label,byte slot){
    await Setup(c,label,4,[slot,0]);await Setup(c,label,1715,new byte[16]);await Setup(c,label,36,PublicArea());
}
JsonNode World(object snapshot)=>JsonNode.Parse(JsonSerializer.SerializeToNode(snapshot)!["Globals"]!.GetValue<string>())!;
JsonObject Arad(JsonNode world)=>JsonNode.Parse(world["AdventureAccounts"]![viewer]!["AradState"]!.GetValue<string>())!.AsObject();
JsonNode Account(JsonNode world)=>world["AdventureAccounts"]![viewer]!;
void Sql(string query){using var sql=new MySqlConnection(connection);sql.Open();using var cmd=new MySqlCommand(query,sql);cmd.ExecuteNonQuery();}
byte[] Skill(uint index,int points,bool reset=false)=>BitConverter.GetBytes(index).Concat(BitConverter.GetBytes(points)).Take(reset?6:8).ToArray();
byte[] Rename(uint index,string text){var bytes=Encoding.GetEncoding(54936).GetBytes(text);return BitConverter.GetBytes(index).Concat(BitConverter.GetBytes(bytes.Length)).Concat(bytes).ToArray();}
byte[] Seats(uint index,uint[] roles){
    byte[] body=new byte[73];BitConverter.GetBytes(index).CopyTo(body,0);
    for(int i=0;i<roles.Length;i++){int at=25+i*12;BitConverter.GetBytes(1u).CopyTo(body,at+4);BitConverter.GetBytes(roles[i]).CopyTo(body,at+8);}
    return body;
}
JsonObject ExpectedPreset(uint index,string name,uint[] roles){
    var seats=new JsonArray();
    for(int i=0;i<4;i++)seats.Add(new JsonObject{["Character"]=i<roles.Length?roles[i]:0,["Mercenary"]=0,["Region"]=i<roles.Length?1:0});
    return new JsonObject{["Index"]=index,["Name"]=name,["Seats"]=seats};
}
void PutSeats(JsonObject state,uint index,uint[] roles){
    if(index==0){
        string name=state["Current"]?["Name"]?.GetValue<string>()??"";
        state["Current"]=ExpectedPreset(index,name,roles);return;
    }
    var presets=state["Roster"]!["Presets"]!.AsArray();
    int found=-1;for(int i=0;i<presets.Count;i++)if(presets[i]!["Index"]!.GetValue<uint>()==index){found=i;break;}
    string existingName=found<0?"":presets[found]!["Name"]!.GetValue<string>();
    var value=ExpectedPreset(index,existingName,roles);
    if(found<0)presets.Add(value);else presets[found]=value;
}
void RenameExpected(JsonObject state,uint index,string name){
    var found=state["Roster"]!["Presets"]!.AsArray().Single(p=>p!["Index"]!.GetValue<uint>()==index)!;
    found["Name"]=name;
}
byte[][] Scoped(byte[][] all,ushort opcode)=>all.Where(f=>Key(f,0,1878)||Key(f,0,1879)||weekly&&Key(f,0,708)||Key(f,1,opcode)).ToArray();
int peerNotices=0,cases=0;
async Task EditCase(NativeClient c,string label,NativeClient? other,string? peerLabel,bool notifyPeer,
                    string name,ushort opcode,byte[] body,Action<JsonObject>? expect){
    if(other!=null)await other.Probe();
    var before=Capture();var oldWorld=World(before);var oldArad=Arad(oldWorld);var expected=(JsonObject)oldArad.DeepClone();
    if(expect!=null)expect(expected);
    long at=Now();var frames=Scoped(await c.Exchange(opcode,body),opcode);
    byte[][] peerFrames=other==null?[]:await other.Probe();
    ushort notice=opcode==1795?(ushort)1878:(ushort)1879;
    if(expect==null){
        if(frames.Length!=1||!Key(frames[0],1,opcode)||!frames[0].AsSpan(16).SequenceEqual(new byte[]{0,1,0})||peerFrames.Length!=0)
            throw new InvalidDataException("Original rejected preference frames "+name);
    }else{
        byte[] ack=opcode==1795?new byte[]{1}.Concat(body[..4]).ToArray():[1];
        if(frames.Length!=2||!Key(frames[0],0,notice)||!Key(frames[1],1,opcode)||!frames[1].AsSpan(16).SequenceEqual(ack))
            throw new InvalidDataException("Original preference owner frames "+name);
        if(notifyPeer){
            if(peerFrames.Length!=1||!Key(peerFrames[0],0,notice)||!frames[0].AsSpan(16).SequenceEqual(peerFrames[0].AsSpan(16)))
                throw new InvalidDataException("Original preference peer notice "+name);
            peerNotices++;
        }else if(peerFrames.Length!=0)throw new InvalidDataException("Original unexpected preference peer output "+name);
    }
    var after=Capture();
    var oldPhysical=JsonSerializer.SerializeToNode(before)!;var newPhysical=JsonSerializer.SerializeToNode(after)!;
    foreach(string key in new[]{"Characters","Accounts","Documents"})
        if(!JsonNode.DeepEquals(oldPhysical[key],newPhysical[key]))throw new InvalidDataException("Original preference changed non-account storage "+name);
    var newWorld=World(after);var actual=Arad(newWorld);
    bool changed=!JsonNode.DeepEquals(oldArad,expected);
    if(!JsonNode.DeepEquals(actual,expected)||newPhysical["Revision"]!.GetValue<long>()-oldPhysical["Revision"]!.GetValue<long>()!=(changed?1:0))
        throw new InvalidDataException("Original preference state or revision mismatch "+name);
    Account(oldWorld)["AradState"]=Account(newWorld)["AradState"]!.DeepClone();
    if(!JsonNode.DeepEquals(oldWorld,newWorld)||(!changed&&!JsonNode.DeepEquals(oldPhysical,newPhysical)))
        throw new InvalidDataException("Original preference unrelated account change "+name);
    steps.Add(new{Label=label,PeerLabel=peerLabel,Name=name,Opcode=opcode,Body=body,Now=at,Success=expect!=null,Frames=frames,PeerFrames=peerFrames,Before=before,After=after,Fault=false});
    cases++;
}
async Task WeeklyCase(NativeClient c,string label,NativeClient? other,string? peerLabel,bool notifyPeer,string name,byte[] body,bool success){
    if(other!=null)await other.Probe();
    var before=Capture();var oldWorld=World(before);var oldAccount=Account(oldWorld);
    string? oldValue=oldAccount["WeeklyDungeons"]?.GetValue<string>();
    string? expected=success?Convert.ToBase64String(body):oldValue;
    long at=Now();var frames=Scoped(await c.Exchange(783,body),783);
    byte[][] peerFrames=other==null?[]:await other.Probe();
    if(success){
        if(frames.Length!=1||!Key(frames[0],0,708)||!frames[0].AsSpan(16).SequenceEqual(body))
            throw new InvalidDataException("Original weekly owner frame "+name);
        if(notifyPeer){
            if(peerFrames.Length!=1||!Key(peerFrames[0],0,708)||!peerFrames[0].AsSpan(16).SequenceEqual(body))
                throw new InvalidDataException("Original weekly peer frame "+name);
            peerNotices++;
        }else if(peerFrames.Length!=0)throw new InvalidDataException("Original weekly unexpected peer frame "+name);
    }else if(frames.Length!=1||!Key(frames[0],1,783)||!frames[0].AsSpan(16).SequenceEqual(new byte[]{0,1,0})||peerFrames.Length!=0)
        throw new InvalidDataException("Original weekly rejected frame "+name);
    var after=Capture();var nextWorld=World(after);
    var priorPhysical=JsonSerializer.SerializeToNode(before)!;var nextPhysical=JsonSerializer.SerializeToNode(after)!;
    if(Account(nextWorld)["WeeklyDungeons"]?.GetValue<string>()!=expected||
       nextPhysical["Revision"]!.GetValue<long>()-priorPhysical["Revision"]!.GetValue<long>()!=(oldValue!=expected?1:0))
        throw new InvalidDataException("Original weekly state or revision "+name);
    oldAccount["WeeklyDungeons"]=Account(nextWorld)["WeeklyDungeons"]?.DeepClone();
    if(!JsonNode.DeepEquals(oldWorld,nextWorld)||new[]{"Characters","Accounts","Documents"}.Any(k=>!JsonNode.DeepEquals(priorPhysical[k],nextPhysical[k]))||
       oldValue==expected&&!JsonNode.DeepEquals(priorPhysical,nextPhysical))
        throw new InvalidDataException("Original weekly unrelated state "+name);
    steps.Add(new{Label=label,PeerLabel=peerLabel,Name=name,Opcode=783,Body=body,Now=at,Success=success,Frames=frames,PeerFrames=peerFrames,Before=before,After=after,Fault=false});
    cases++;
}
async Task<bool> FaultCase(NativeClient c,NativeClient other,string label,string peerLabel,int id){
    await other.Probe();var before=Capture();long at=Now();bool closed=false,barrier=false;var frames=new List<byte[]>();
    ushort opcode=weekly?(ushort)783:(ushort)1799;
    byte[] body=weekly?[255,0,17,27,255]:Rename(1,"故障重试");
    Sql("CREATE TRIGGER arad_dual_pref_fault BEFORE UPDATE ON cn100_world FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='isolated preference save failure'");
    try{
        using var timeout=new CancellationTokenSource(TimeSpan.FromSeconds(30));
        await c.Send(opcode,body,timeout.Token);
        try{
            await c.Send(637,[],timeout.Token);
            for(int i=0;i<512;i++){
                byte[] frame=await c.Read(timeout.Token);
                if(Key(frame,1,637)){barrier=true;break;}frames.Add(frame);
            }
        }catch(IOException){closed=true;}
    }finally{Sql("DROP TRIGGER arad_dual_pref_fault");}
    if(!closed&&!barrier)throw new InvalidDataException("Original preference fault not resolved");
    if(closed){
        c.Dispose();for(int i=0;i<100&&game.IsOnline(id);i++)await Task.Delay(20);
        if(game.IsOnline(id))throw new InvalidDataException("Original preference fault owner not retired");
    }
    var scoped=Scoped(frames.ToArray(),opcode);
    // A real transport failure may also publish established town departure
    // messages. Observe only the affected preference notice on this path.
    var peerFrames=(await other.Probe()).Where(f=>Key(f,0,1878)||Key(f,0,1879)||weekly&&Key(f,0,708)).ToArray();
    var after=Capture();
    if(scoped.Any(f=>Key(f,0,1878)||Key(f,0,1879)||weekly&&Key(f,0,708)||Key(f,1,opcode)&&f.Length>16&&f[16]==1)||peerFrames.Length!=0||
       JsonSerializer.Serialize(before)!=JsonSerializer.Serialize(after))
        throw new InvalidDataException("Original preference fault published or changed storage");
    steps.Add(new{Label=label,PeerLabel=peerLabel,Name="sql-fault",Opcode=opcode,Body=body,Now=at,Success=false,Frames=scoped,PeerFrames=peerFrames,Before=before,After=after,Fault=true,Closed=closed});
    cases++;return closed;
}
// The initial account is made warm only by ordinary authenticated selection
// and clean exit. Verify source inventory/gold and delivery data did not gain
// any reward, and the account has no actual recruitment or introductory gift.
void VerifyWarmNoRewards(object previous,object next){
    var before=JsonSerializer.SerializeToNode(previous)!;
    var after=JsonSerializer.SerializeToNode(next)!;
    CharRow[] Rows(JsonNode node)=>node["Characters"]!.AsArray().Select(raw=>JsonSerializer.Deserialize<CharRow>(raw!.GetValue<string>())!).ToArray();
    var oldRows=Rows(before);var newRows=Rows(after);
    if(oldRows.Length!=2||newRows.Length!=2)throw new InvalidDataException("Original warm prep changed role count");
    foreach(var prior in oldRows){
        var current=newRows.Single(row=>row.Id==prior.Id&&row.AccountId==prior.AccountId);
        if(CharStore.GetGold(prior)!=CharStore.GetGold(current)||
           !CharStore.GetInventory(prior).OrderBy(i=>i.Slot).ThenBy(i=>i.ItemId).ThenBy(i=>i.Count).SequenceEqual(CharStore.GetInventory(current).OrderBy(i=>i.Slot).ThenBy(i=>i.ItemId).ThenBy(i=>i.Count)))
            throw new InvalidDataException("Original warm prep changed role assets");
        var state=JsonNode.Parse(current.StateJson)!.AsObject();
        if(new[]{"pending_arad_conquest_mail","pending_adventure_weekly_mail","pending_title_section_mail"}.Any(state.ContainsKey))
            throw new InvalidDataException("Original warm prep has pending reward");
    }
    if(!JsonNode.DeepEquals(before["Documents"],after["Documents"]))
        throw new InvalidDataException("Original warm prep changed delivery documents");
    var world=JsonNode.Parse(after["Globals"]!.GetValue<string>())!;
    var account=world["AdventureAccounts"]![viewer]!;
    var arad=JsonNode.Parse(account["AradState"]!.GetValue<string>())!;
    var roster=arad["Roster"]!;
    bool ZeroMaterials(JsonNode? node)=>node is JsonObject group?group.All(kv=>ZeroMaterials(kv.Value)):
        node is JsonValue value&&value.TryGetValue<long>(out long number)&&number==0;
    if(arad["TutorialGift"]!.GetValue<bool>()||arad["Recruited"]!.GetValue<bool>()||
       account["Coins"]!.GetValue<int>()!=0||account["Capsule"]!.GetValue<ulong>()!=0||
       !ZeroMaterials(account["Materials"])||
       roster["Mercenaries"]!.AsArray().Count!=0||roster["Capsules"]!.GetValue<int>()!=0||
       roster["LoginPaid"]!.GetValue<int>()!=0||ChallengeLedger.Read(store.AdventureChallengeToken(viewer)).Claimed.Count!=0)
        throw new InvalidDataException("Original warm prep granted reward");
    var heroes=roster["Heroes"]!.AsArray();
    if(heroes.Count!=2||heroes.Any(hero=>hero!["Grade"]!.GetValue<int>()!=5)||
       !heroes.Select(hero=>hero!["Id"]!.GetValue<int>()).Order().SequenceEqual(new[]{(int)first.Id,(int)second.Id}.Order()))
        throw new InvalidDataException("Original warm prep contains unexpected members");
}
try{
    var beforeWarm=Capture();
    using(var preparedFirst=await Open(0,"prepare-first")){
        await Select(preparedFirst,"prepare-first",0);
        using(var preparedSecond=await Open(1,"prepare-second")){
            await Select(preparedSecond,"prepare-second",1);
            if(!game.IsOnline(first.Id)||!game.IsOnline(second.Id))throw new InvalidDataException("Original dual authenticated owners not online");
            await Exit(preparedSecond,second.Id);
        }
        await Exit(preparedFirst,first.Id);
    }
    var initial=Capture();
    VerifyWarmNoRewards(beforeWarm,initial);
    entries.Clear();steps.Clear();
    using var v=await Open(0,"first");await Select(v,"first",0);
    using var t=await Open(1,"second");await Select(t,"second",1);
    if(!game.IsOnline(first.Id)||!game.IsOnline(second.Id))throw new InvalidDataException("Original dual authenticated owners not online");
    if(weekly){
        await WeeklyCase(v,"first",t,"second",true,"initial-default",[27,26,19,22,24],true);
        await WeeklyCase(t,"second",v,"first",true,"choose-columns",[0,17,255,27,255],true);
        await WeeklyCase(v,"first",t,"second",true,"repeat-columns",[0,17,255,27,255],true);
        await WeeklyCase(v,"first",t,"second",true,"clear-columns",[255,255,255,255,255],true);
        await WeeklyCase(t,"second",v,"first",false,"duplicate-column",[0,0,255,255,255],false);
        await WeeklyCase(t,"second",v,"first",false,"retired-column",[2,255,255,255,255],false);
        await WeeklyCase(v,"first",t,"second",false,"short-selection",[255,255,255,255],false);
        bool faultClosed=await FaultCase(t,v,"second","first",second.Id);
        NativeClient current=t;string label="second";
        if(faultClosed){current=await Open(1,"second-fresh");label="second-fresh";await Select(current,label,1);}
        try{
            await WeeklyCase(current,label,v,"first",true,"retry-after-fault",[255,0,17,27,255],true);
            await Setup(current,label,7,[]);
            await WeeklyCase(v,"first",current,label,false,"roster-solitary",[27,26,19,22,24],true);
            await Select(current,label,1);
            if(!game.IsOnline(first.Id)||!game.IsOnline(second.Id))throw new InvalidDataException("Original dual reselected owners not online");
            await WeeklyCase(current,label,v,"first",true,"reselected-repeat",[27,26,19,22,24],true);
            await Exit(current,second.Id);
            steps.Add(new{Label=label,Opcode=0,Body=Array.Empty<byte>(),Now=Now(),Disconnect=true});
        }finally{if(faultClosed)current.Dispose();}
        await WeeklyCase(v,"first",null,null,false,"disconnected-repeat",[27,26,19,22,24],true);
        if(cases!=12||peerNotices!=6)throw new InvalidDataException("Missing real source weekly cases");
        File.WriteAllBytes(output,JsonSerializer.SerializeToUtf8Bytes(new{SourceCommit=Pin,RustCommit=rust,Initial=initial,Settings=settings,Entries=entries,Steps=steps,Cases=cases,PeerNotices=peerNotices,Weekly=true,SkillScope=false,SkillBudget=0,PrewarmNoRewards=true,Complete=true}));
        Console.WriteLine($"CSHARP_ARAD_DUAL_WEEKLY_PASS cases={cases} peer-notices={peerNotices} warm-source=true no-reward=true");
    }else{
    int budget=store.AdventureFor(viewer).Level;
    bool skillScope=budget is >=1 and <=40 && Arad(World(Capture()))["Skills"]!.Deserialize<int[]>()!.All(point=>point==0);
    if(skillScope){
        await EditCase(v,"first",t,"second",true,"skill-allocate",1795,Skill(0,1),state=>state["Skills"]=JsonSerializer.SerializeToNode(new[]{1,0,0,0}));
        await EditCase(t,"second",v,"first",true,"skill-repeat",1795,Skill(0,1),state=>state["Skills"]=JsonSerializer.SerializeToNode(new[]{1,0,0,0}));
        await EditCase(t,"second",v,"first",false,"skill-overbudget",1795,Skill(1,budget),null);
        await EditCase(v,"first",t,"second",false,"skill-unknown",1795,Skill(5,1),null);
        await EditCase(t,"second",v,"first",true,"skill-reset",1795,Skill(4,0,true),state=>state["Skills"]=JsonSerializer.SerializeToNode(new[]{0,0,0,0}));
    }
    uint[] own=[(uint)first.Id,(uint)second.Id];uint[] reversed=[(uint)second.Id,(uint)first.Id];
    await EditCase(v,"first",t,"second",true,"preset-save",1798,Seats(1,own),state=>PutSeats(state,1,own));
    await EditCase(t,"second",v,"first",true,"preset-rename",1799,Rename(1,"同队编组"),state=>RenameExpected(state,1,"同队编组"));
    await EditCase(v,"first",t,"second",true,"current-formation",1798,Seats(0,reversed),state=>PutSeats(state,0,reversed));
    await EditCase(t,"second",v,"first",true,"current-repeat",1798,Seats(0,reversed),state=>PutSeats(state,0,reversed));
    await EditCase(v,"first",t,"second",false,"duplicate-members",1798,Seats(0,[(uint)first.Id,(uint)first.Id]),null);
    await EditCase(t,"second",v,"first",false,"unknown-member",1798,Seats(0,[99999]),null);
    await EditCase(v,"first",t,"second",false,"invalid-name-index",1799,Rename(0,"队伍"),null);
    bool closed=await FaultCase(t,v,"second","first",second.Id);
    NativeClient active=t;string secondLabel="second";
    if(closed){active=await Open(1,"second-fresh");secondLabel="second-fresh";await Select(active,secondLabel,1);}
    try{
        await EditCase(active,secondLabel,v,"first",true,"retry-after-fault",1799,Rename(1,"故障重试"),state=>RenameExpected(state,1,"故障重试"));
        await Setup(active,secondLabel,7,[]);
        await EditCase(v,"first",active,secondLabel,false,"roster-solitary",1799,Rename(1,"单人设置"),state=>RenameExpected(state,1,"单人设置"));
        await Select(active,secondLabel,1);
        if(!game.IsOnline(first.Id)||!game.IsOnline(second.Id))throw new InvalidDataException("Original dual reselected owners not online");
        await EditCase(active,secondLabel,v,"first",true,"reselected-preference",1798,Seats(1,reversed),state=>PutSeats(state,1,reversed));
        await Exit(active,second.Id);
        steps.Add(new{Label=secondLabel,Opcode=0,Body=Array.Empty<byte>(),Now=Now(),Disconnect=true});
    }finally{if(closed)active.Dispose();}
    await EditCase(v,"first",null,null,false,"disconnected-solitary",1799,Rename(1,"单人设置"),state=>RenameExpected(state,1,"单人设置"));
    if(cases!=(skillScope?17:12)||peerNotices!=(skillScope?9:6))throw new InvalidDataException("Missing real source preference cases");
    File.WriteAllBytes(output,JsonSerializer.SerializeToUtf8Bytes(new{SourceCommit=Pin,RustCommit=rust,Initial=initial,Settings=settings,Entries=entries,Steps=steps,Cases=cases,PeerNotices=peerNotices,SkillScope=skillScope,SkillBudget=budget,PrewarmNoRewards=true,Complete=true}));
    Console.WriteLine($"CSHARP_ARAD_DUAL_PREFS_PASS cases={cases} peer-notices={peerNotices} skill-source={skillScope.ToString().ToLowerInvariant()} warm-source=true no-reward=true");
    }
}finally{auth.Stop();stop.Cancel();listener.Stop();await authLoop;await gameLoop;}
sealed class NativeClient:IDisposable
{
    public TcpClient Client{get;}=new();
    ushort sequence;
    public async Task<byte[]> Read(CancellationToken token)=>await Wire.ReadServerFrameAsync(Client.GetStream(),token);
    public async Task Send(ushort opcode,byte[] body,CancellationToken token)
    {
        byte[] frame=new byte[13+body.Length];frame[0]=1;BinaryPrimitives.WriteUInt16LittleEndian(frame.AsSpan(1),opcode);
        BinaryPrimitives.WriteInt32LittleEndian(frame.AsSpan(3),frame.Length);BinaryPrimitives.WriteUInt16LittleEndian(frame.AsSpan(11),sequence++);
        body.CopyTo(frame,13);BinaryPrimitives.WriteUInt32LittleEndian(frame.AsSpan(7),Wire.Checksum(frame.AsSpan(11)));
        await Client.GetStream().WriteAsync(frame,token);
    }
    public async Task<byte[][]> Exchange(ushort opcode,byte[] body)
    {
        using var timeout=new CancellationTokenSource(TimeSpan.FromSeconds(30));await Send(opcode,body,timeout.Token);await Send(637,[],timeout.Token);
        var frames=new List<byte[]>();for(int i=0;i<512;i++){var f=await Read(timeout.Token);if(f[0]==1&&BinaryPrimitives.ReadUInt16LittleEndian(f.AsSpan(1))==637)return frames.ToArray();frames.Add(f);}throw new InvalidDataException("Source C637 barrier missing");
    }
    public async Task<byte[][]> Probe()
    {
        using var timeout=new CancellationTokenSource(TimeSpan.FromSeconds(30));await Send(637,[],timeout.Token);
        var frames=new List<byte[]>();for(int i=0;i<512;i++){var f=await Read(timeout.Token);if(f[0]==1&&BinaryPrimitives.ReadUInt16LittleEndian(f.AsSpan(1))==637)return frames.ToArray();frames.Add(f);}throw new InvalidDataException("Source probe barrier missing");
    }
    public void Dispose(){Client.Dispose();}
}
