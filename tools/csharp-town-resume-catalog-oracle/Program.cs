using System.Buffers.Binary;
using System.Net;
using System.Net.Sockets;
using System.Text;
using System.Text.Json;
using System.Text.Json.Nodes;
using System.Text.RegularExpressions;
using System.Reflection;
using FreshRoot;
using MySqlConnector;
const string Pin="68d38fbd5e2a26e6cbef6a500325a27299ddac1f";
string rust=Environment.GetEnvironmentVariable("RUST_COMMIT")??"";
if(args.Length!=1||Environment.GetEnvironmentVariable("SOURCE_COMMIT")!=Pin||!Regex.IsMatch(rust,"^[0-9a-f]{40}$"))throw new InvalidDataException("Source and native commit pins required");
string connection=Environment.GetEnvironmentVariable("CN100_MYSQL_CONNECTION")??throw new InvalidDataException("Dedicated database required");
var options=new MySqlConnectionStringBuilder(connection);
if(options.Server!="127.0.0.1"||options.Port!=33360||options.UserID!="cn100_audit"||string.IsNullOrEmpty(options.Password)||!Regex.IsMatch(options.Database,"^dnf100_town_resume_catalog_source_[0-9]+$"))throw new InvalidDataException("Dedicated loopback fixture required");
string output=Path.GetFullPath(args[0]),dir=Path.GetDirectoryName(output)!;
Directory.CreateDirectory(dir);

var cfg=new AppConfig();CharStore.InitializeMySql(cfg);
var log=new FileLog(Path.Combine(dir,"town-resume-catalog-source-log"));
string root=Path.Combine(dir,"town-resume-catalog-source-world"),stateDir=Path.Combine(root,"state");Directory.CreateDirectory(stateDir);
var defaults=new ActivityControl(stateDir).Read();
var settings=defaults with {Revision=7,MasterEnabled=false,Events=defaults.Events.Select(e=>e with {Enabled=false}).ToArray()};
File.WriteAllText(Path.Combine(stateDir,"activities.json"),JsonSerializer.Serialize(settings));
var store=new CharStore(cfg,log,root);
const BindingFlags Hidden=BindingFlags.NonPublic|BindingFlags.Instance;
var commit=typeof(CharStore).GetMethod("CommitCharacterState",Hidden,null,[typeof(CharRow),typeof(string),typeof(int)],null)!;
int day=(int)typeof(GameServer).GetMethod("FestivalDay",BindingFlags.Static|BindingFlags.NonPublic)!.Invoke(null,[DateTimeOffset.UtcNow])!;int week=(day-3)/7;



var roles=new Dictionary<string,CharRow>();var inputs=new Dictionary<string,(TownResume? Exit,TownResume? Saved,string Reason)>();
// Each expected door and prerequisite is the original frozen Source case.
// The real Source rule independently admits the archive and chooses the
// fixed door before an actual native protocol request can be tested.
var destinations=new (TownResume Exit,int Level,int[] Completed)[]{
    (new(6,0,886,204,5),63,[3515]),(new(9,0,215,210,5),71,[3554]),
    (new(11,0,2012,220,5),75,[3616]),(new(14,0,321,212,5),81,[3697]),
    (new(17,1,1320,190,5),50,[]),(new(20,1,830,213,5),84,[3757]),
    (new(22,1,929,220,5),85,[3779]),(new(30,1,750,253,5),87,[3944]),
    (new(31,1,1841,219,5),87,[4840]),(new(39,0,582,177,5),17,[3156]),
    (new(40,0,470,180,5),17,[3156]),(new(41,1,200,110,5),30,[3223]),
    (new(42,0,143,214,5),35,[3248]),(new(43,0,1177,482,5),40,[3280]),
    (new(46,0,573,87,5),50,[3428]),(new(54,1,1050,494,5),90,[5936]),
    (new(60,1,1275,168,5),93,[6201]),(new(70,1,1320,190,5),95,[6359]),
    (new(80,0,1242,220,5),97,[12124]),(new(92,0,811,180,5),100,[12353])
};
CharRow Seed(string owner,int level,int[] done,JsonNode? saved,bool missing=false){
    if(!store.CreateAccount(owner,"tcp-test-only"))throw new InvalidDataException("Source account");
    var row=store.CreateCharacter(owner,$"归城{roles.Count:D2}",0,0,0)??throw new InvalidDataException("Source character");
    var state=JsonNode.Parse(row.StateJson)!.AsObject();state["tutorial_finished"]=true;state["accepted_quests"]=new JsonArray();state["completed_quests"]=JsonSerializer.SerializeToNode(done);state["gold"]=100000;state["inventory"]=new JsonArray();state["level"]=level;state["exp"]=CharStore.TotalExpForLevel(level);
    if(!missing)state["last_public_town"]=saved?.DeepClone();else state.Remove("last_public_town");
    row=(CharRow?)commit.Invoke(store,[store.FindCharacter(row.Id),state.ToJsonString(),level])??throw new InvalidDataException("Source archive seed");roles[owner]=row;
    return row;
}
void Valid(string owner,TownResume exit,int level,int[] done,string reason){
    var saved=exit with {X=exit.X+1,Dir=4};
    var row=Seed(owner,level,done,JsonSerializer.SerializeToNode(saved));
    if(!saved.Allowed(row)){
        saved=exit with{Dir=4};var state=JsonNode.Parse(row.StateJson)!.AsObject();state["last_public_town"]=JsonSerializer.SerializeToNode(saved);
        roles[owner]=row=(CharRow?)commit.Invoke(store,[row,state.ToJsonString(),level])??throw new InvalidDataException("Source allowed direction-only archive");
    }
    if(!saved.Allowed(row)||saved==exit||TownResume.Read(row)!=saved||saved.SeriaExit(row)!=exit)throw new InvalidDataException("Actual Source legal fixed exit "+owner);
    inputs[owner]=(exit,saved,reason);
}
foreach(var d in destinations)Valid($"map{d.Exit.Town:D2}",d.Exit,d.Level,d.Completed,"valid");
Valid("fault36",destinations[9].Exit,20,[3156],"sql-c36");
Valid("fault35",destinations[9].Exit,20,[3156],"sql-c35");
void Invalid(string owner,int level,int[] done,JsonNode? raw,string reason,bool missing=false){
    var row=Seed(owner,level,done,raw,missing);var saved=TownResume.Read(row);
    if(saved?.SeriaExit(row)!=null)throw new InvalidDataException("Original invalid archive unexpectedly resolves "+owner);
    inputs[owner]=(null,saved,reason);
}
var good=new TownResume(54,1,1050,494,5);
Invalid("missing",94,[5936],null,"missing",true);
Invalid("null",94,[5936],null,"null");
Invalid("text",94,[5936],JsonValue.Create("bad"),"wrong-type");
Invalid("array",94,[5936],new JsonArray(1),"wrong-type");
Invalid("boolean",94,[5936],JsonValue.Create(true),"wrong-type");
Invalid("empty",94,[5936],new JsonObject(),"missing-fields");
Invalid("wrongfield",94,[5936],new JsonObject{["Town"]="bad"},"wrong-field");
Invalid("unknowntown",94,[5936],JsonSerializer.SerializeToNode(good with{Town=999999}),"unknown-town");
Invalid("unknownarea",94,[5936],JsonSerializer.SerializeToNode(good with{Area=255}),"unknown-area");
Invalid("baddir",94,[5936],JsonSerializer.SerializeToNode(good with{Dir=8}),"bad-direction");
Invalid("dirlarge",94,[5936],new JsonObject{["Town"]=54,["Area"]=1,["X"]=1050,["Y"]=494,["Dir"]=256},"bad-direction-overflow");
Invalid("badpoint",94,[5936],JsonSerializer.SerializeToNode(good with{X=0}),"bad-coordinate");
Invalid("badlevel",89,[5936],JsonSerializer.SerializeToNode(good),"level");
Invalid("badquest",94,[],JsonSerializer.SerializeToNode(good),"quest");
Invalid("forbid17",95,[6359],JsonSerializer.SerializeToNode(destinations[4].Exit),"source-town17-story");
Invalid("forbid60",93,[],JsonSerializer.SerializeToNode(destinations[16].Exit),"source-town60-story");
Invalid("forbid92",100,[],JsonSerializer.SerializeToNode(destinations[19].Exit),"source-town92-story");
Valid("alt60",destinations[16].Exit,93,[6212],"alternative-story");
Valid("alt92",destinations[19].Exit,100,[12363],"alternative-story");
Physical Capture()
{
    using var sql=new MySqlConnection(connection);sql.Open();
    string[] Rows(string query){using var cmd=new MySqlCommand(query,sql);using var reader=cmd.ExecuteReader();var values=new List<string>();while(reader.Read())values.Add(reader.GetString(0));return values.ToArray();}
    var accounts=Rows("SELECT snapshot_json FROM cn100_accounts ORDER BY ordinal_value,account_id");
    var characters=Rows("SELECT snapshot_json FROM cn100_characters ORDER BY ordinal_value,character_id");
    var documents=new List<PhysicalDocument>();
    using(var cmd=new MySqlCommand("SELECT document_key,revision,payload FROM cn100_documents ORDER BY document_key",sql))
    using(var reader=cmd.ExecuteReader())while(reader.Read())documents.Add(new(reader.GetString(0),reader.GetInt64(1),reader.GetString(2)));
    using var world=new MySqlCommand("SELECT revision,globals_json FROM cn100_world WHERE singleton=1",sql);using var w=world.ExecuteReader();
    if(!w.Read())throw new InvalidDataException("Source world fixture unavailable");
    return new(w.GetInt64(0),w.GetString(1),accounts,characters,documents.ToArray());
}

var initial=Capture();
var pending=new AuthPending();var auth=new AuthHttpHost(store,log,pending);
using var stop=new CancellationTokenSource();var authLoop=auth.RunAsync(stop.Token);
var listener=new TcpListener(IPAddress.Loopback,0);listener.Start();
var game=new GameServer(cfg,store,log,pending);var gameLoop=game.RunAsync(listener,stop.Token);
var sessions=new List<object>();var cases=new List<object>();
static ushort Opcode(byte[] f)=>BinaryPrimitives.ReadUInt16LittleEndian(f.AsSpan(1));
void Sql(string statement){using var conn=new MySqlConnection(connection);conn.Open();using var cmd=new MySqlCommand(statement,conn);cmd.ExecuteNonQuery();}
async Task<NativeClient> Open(string account,string label)
{
    byte[] loginBody=JsonSerializer.SerializeToUtf8Bytes(new{account,password="tcp-test-only",mac="aabbccddee10"});
    byte[] loginReply;
    using(var http=new TcpClient())
    {
        await http.ConnectAsync(IPAddress.Loopback,AuthHttpHost.Port);
        using var stream=http.GetStream();using var timeout=new CancellationTokenSource(TimeSpan.FromSeconds(20));
        byte[] head=Encoding.ASCII.GetBytes($"POST /auth/login HTTP/1.1\r\nHost: localhost\r\nContent-Length: {loginBody.Length}\r\nConnection: close\r\n\r\n");
        await stream.WriteAsync(head,timeout.Token);await stream.WriteAsync(loginBody,timeout.Token);
        using var memory=new MemoryStream();await stream.CopyToAsync(memory,timeout.Token);loginReply=memory.ToArray();
        if(!Encoding.UTF8.GetString(loginReply).StartsWith("HTTP/1.1 200 "))throw new InvalidDataException("Original HTTP login rejected");
    }
    var c=new NativeClient();await c.Client.ConnectAsync((IPEndPoint)listener.LocalEndpoint);
    using var welcomeTimeout=new CancellationTokenSource(TimeSpan.FromSeconds(20));
    var welcome=await c.Read(welcomeTimeout.Token);
    if(welcome[0]!=1||Opcode(welcome)!=1)throw new InvalidDataException("Source welcome missing");
    await c.Send(585,new byte[8].Concat(Encoding.ASCII.GetBytes("aabbccddee10")).ToArray(),welcomeTimeout.Token);
    var mid=new List<byte>();Wire.PutU32(mid,(uint)account.Length);mid.AddRange(Encoding.ASCII.GetBytes(account));mid.Add(0);Wire.PutU32(mid,0);mid.Add(0);Wire.PutU32(mid,0);Wire.PutU32(mid,512);mid.AddRange(new byte[512+12+2]);
    var login=await c.Exchange(1,mid.ToArray());if(!login.Any(f=>f[0]==1&&Opcode(f)==1&&f[16]==1))throw new InvalidDataException("Source TCP login rejected");
    var roster=await c.Exchange(8,[]);if(!roster.Any(f=>Opcode(f)==2))throw new InvalidDataException("Source roster missing");
    sessions.Add(new{Account=account,Label=label,LoginBody=loginBody,LoginReply=loginReply,RosterFrames=roster.Where(f=>Opcode(f)==108).ToArray()});
    return c;
}




var online=(System.Collections.Concurrent.ConcurrentDictionary<int,GameSession>)typeof(GameServer).GetField("_online",Hidden)!.GetValue(game)!;
JsonNode State(Physical p,int id)=>JsonNode.Parse(p.Characters.Select(x=>JsonNode.Parse(x)!).Single(r=>r["Id"]!.GetValue<int>()==id)["StateJson"]!.GetValue<string>())!;
byte[] Move(int x,int y,byte dir){var b=new byte[7];BitConverter.GetBytes((ushort)x).CopyTo(b,0);BitConverter.GetBytes((ushort)y).CopyTo(b,2);b[4]=dir;return b;}
byte[] req=Convert.FromBase64String("JgAAAABuAsQABQAAAAAAAAAAAAA=");
byte[] direct=Move(450,330,2);
async Task Select(NativeClient c,string owner){
    var frames=await c.Exchange(4,[0,0]);int id=roles[owner].Id;
    if(!frames.Any(f=>f[0]==1&&Opcode(f)==4&&f[16]==1)||!online.ContainsKey(id)||online[id].Town!=38||online[id].Area!=1||online[id].Phase!="Town"||!online[id].InLoginRoom)throw new InvalidDataException("Original real C4 login room "+owner);
}
void Trigger(int id){
    string F(string side)=>$"JSON_EXTRACT(JSON_UNQUOTE(JSON_EXTRACT({side}.snapshot_json,'$.StateJson')),'$.last_public_town')";
    Sql($"CREATE TRIGGER catalog_fault BEFORE UPDATE ON cn100_characters FOR EACH ROW BEGIN IF NEW.character_id={id} AND NOT ({F("NEW")}<=>{F("OLD")}) THEN SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='actual restore SQL rejection'; END IF; END");
}
TownResume SessionPosition(GameSession s)=>new(s.Town,s.Area,s.X,s.Y,s.Dir);
var fallback=new TownResume(38,0,622,196,5);
try{
    foreach(var (owner,input) in inputs){
        int id=roles[owner].Id;var expected=input.Exit??fallback;
        using var c=await Open(owner,owner);await Select(c,owner);
        var before=Capture();bool fault36=input.Reason=="sql-c36",fault35=input.Reason=="sql-c35",valid=input.Exit!=null;
        if(fault36)Trigger(id);
        var frames=await c.Exchange(36,req);if(fault36)Sql("DROP TRIGGER catalog_fault");var after=Capture();
        if(SessionPosition(online[id])!=expected||after.Revision-before.Revision!=(valid&&!fault36?1:0))throw new InvalidDataException($"Original C36 restored wrong door {owner} position={SessionPosition(online[id])}");
        if(valid&&!fault36&&!JsonNode.DeepEquals(State(after,id)["last_public_town"],JsonSerializer.SerializeToNode(expected)))throw new InvalidDataException("Original source C36 durable restored door");
        byte[][] motion=[];var walkBefore=Capture();
        if(valid){var saved=input.Saved!;motion=await c.Exchange(35,Move(saved.X,saved.Y,saved.Dir));if(SessionPosition(online[id])!=saved)throw new InvalidDataException("Source original street movement");}
        var walkAfter=Capture();if(walkAfter.Revision!=walkBefore.Revision)throw new InvalidDataException("Source movement wrote before C7");
        await c.Exchange(7,[]);var leave=Capture();
        if(leave.Revision-walkAfter.Revision!=(valid&&!fault36?1:0))throw new InvalidDataException("Source C7 public archive restore "+owner);
        if(!JsonNode.DeepEquals(State(leave,id)["last_public_town"],State(before,id)["last_public_town"]))throw new InvalidDataException("Source original archive not retained "+owner);
        c.Dispose();
        using var q=await Open(owner,owner+"-return");await Select(q,owner);var directBefore=Capture();
        if(fault35)Trigger(id);
        var directFrames=await q.Exchange(35,direct);if(fault35)Sql("DROP TRIGGER catalog_fault");var directAfter=Capture();
        if(SessionPosition(online[id])!=expected||directAfter.Revision-directBefore.Revision!=(valid&&!fault35?1:0))throw new InvalidDataException("Original direct restored wrong door "+owner);
        await q.Exchange(7,[]);var final=Capture();
        if(final.Revision-directAfter.Revision!=(fault35?1:0))throw new InvalidDataException("Source final C7 independent retry "+owner);
        if(valid&&!JsonNode.DeepEquals(State(final,id)["last_public_town"],JsonSerializer.SerializeToNode(expected)))throw new InvalidDataException("Source final original public archive");
        cases.Add(new{Account=owner,Role=id,Reason=input.Reason,Valid=valid,Expected=expected,Saved=input.Saved,Body36=req,Body35=direct,Fault36=fault36,Fault35=fault35,Before=before,After=after,Frames=frames,WalkBody=valid?Move(input.Saved!.X,input.Saved.Y,input.Saved.Dir):Array.Empty<byte>(),Walk=motion,WalkBefore=walkBefore,WalkAfter=walkAfter,Leave=leave,DirectBefore=directBefore,DirectAfter=directAfter,DirectFrames=directFrames,Final=final});
    }
}
finally{auth.Stop();stop.Cancel();listener.Stop();await authLoop;await gameLoop;}
if(cases.Count!=41||sessions.Count!=82)throw new InvalidDataException("Incomplete actual Source catalog");
File.WriteAllBytes(output,JsonSerializer.SerializeToUtf8Bytes(new{SourceCommit=Pin,RustCommit=rust,Initial=initial,Settings=settings,Now=DateTimeOffset.UtcNow.ToUnixTimeSeconds(),Day=day,Sessions=sessions,Cases=cases,Complete=true}));
Console.WriteLine("CSHARP_TOWN_RESUME_CATALOG_TCP_PASS cases=41 exits=20 fallback=17 sql=2 alternatives=2 sessions=82");
record PhysicalDocument(string Key,long Revision,string Raw);
record Physical(long Revision,string Globals,string[] Accounts,string[] Characters,PhysicalDocument[] Documents);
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
        var frames=new List<byte[]>();for(int i=0;i<512;i++){var f=await Read(timeout.Token);if(f[0]==1&&BinaryPrimitives.ReadUInt16LittleEndian(f.AsSpan(1))==637)return frames.ToArray();frames.Add(f);}throw new InvalidDataException("Original C637 barrier missing");
    }
    public async Task<byte[][]> Probe()
    {
        using var timeout=new CancellationTokenSource(TimeSpan.FromSeconds(30));await Send(637,[],timeout.Token);
        var frames=new List<byte[]>();for(int i=0;i<512;i++){var f=await Read(timeout.Token);if(f[0]==1&&BinaryPrimitives.ReadUInt16LittleEndian(f.AsSpan(1))==637)return frames.ToArray();frames.Add(f);}throw new InvalidDataException("Source probe barrier missing");
    }
    public void Dispose(){Client.Dispose();}
}
