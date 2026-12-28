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
if(args.Length!=2||Environment.GetEnvironmentVariable("SOURCE_COMMIT")!=Pin||!Regex.IsMatch(rust,"^[0-9a-f]{40}$"))throw new InvalidDataException("Source and native commit pins required");
string connection=Environment.GetEnvironmentVariable("CN100_MYSQL_CONNECTION")??throw new InvalidDataException("Dedicated database required");
var options=new MySqlConnectionStringBuilder(connection);
if(options.Server!="127.0.0.1"||options.Port!=33360||options.UserID!="cn100_audit"||string.IsNullOrEmpty(options.Password)||!Regex.IsMatch(options.Database,"^dnf100_npc_meet_source_[0-9]+$"))throw new InvalidDataException("Dedicated loopback fixture required");
string output=Path.GetFullPath(args[0]),dir=Path.GetDirectoryName(output)!;
string profile=args[1];
(int level,uint quest,uint[] history) = profile switch {
    "4873" => (3,4873u,new uint[]{3145}),
    "4875" => (8,4875u,new uint[]{3145,4873,3157,3054,3146,3147,3148}),
    "3153" => (15,3153u,new uint[]{3145,4873,3157,3054,3146,3147,3148,4875,3149,3150,3151,3152}),
    "3155" => (15,3155u,new uint[]{3145,4873,3157,3054,3146,3147,3148,4875,3149,3150,3151,3152,3153,3154}),
    _ => throw new InvalidDataException("Unknown original ordinary dialogue")
};
Directory.CreateDirectory(dir);

var cfg=new AppConfig();CharStore.InitializeMySql(cfg);
var log=new FileLog(Path.Combine(dir,"npc-meet-source-log"));
string root=Path.Combine(dir,"npc-meet-source-world"),stateDir=Path.Combine(root,"state");Directory.CreateDirectory(stateDir);
var defaults=new ActivityControl(stateDir).Read();
var settings=defaults with {Revision=7,MasterEnabled=false,Events=defaults.Events.Select(e=>e with {Enabled=false}).ToArray()};
File.WriteAllText(Path.Combine(stateDir,"activities.json"),JsonSerializer.Serialize(settings));
var store=new CharStore(cfg,log,root);
const BindingFlags Hidden=BindingFlags.NonPublic|BindingFlags.Instance;
var commit=typeof(CharStore).GetMethod("CommitCharacterState",Hidden,null,[typeof(CharRow),typeof(string),typeof(int)],null)!;



// Coherent original prerequisite archive only; the target is never pre-accepted or ready.
// One isolated ordinary role, no reward or completion action.
const string owner="meeting";
if(!store.CreateAccount(owner,"tcp-test-only"))throw new InvalidDataException("Source account");
var role=store.CreateCharacter(owner,"MeetTest",0,0,0)??throw new InvalidDataException("Source role");
var state=JsonNode.Parse(role.StateJson)!.AsObject();
state["tutorial_finished"]=true;
state["accepted_quests"]=new JsonArray();
state["completed_quests"]=JsonSerializer.SerializeToNode(history);
state["inventory"]=new JsonArray();
state["level"]=level;state["exp"]=CharStore.TotalExpForLevel(level);
state["skills"]=JsonSerializer.SerializeToNode(SkillBranches.Initial(0,level,0));
state["created"]=DateTimeOffset.UtcNow.AddDays(-40).ToUnixTimeSeconds();
role=(CharRow?)commit.Invoke(store,[store.FindCharacter(role.Id),state.ToJsonString(),level])??throw new InvalidDataException("Original historical fixture setup");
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



JsonObject OwnState(Physical p)
{
    if(p.Accounts.Length!=1||p.Characters.Length!=1)throw new InvalidDataException("One original synthetic account and role required");
    var row=JsonNode.Parse(p.Characters.Single())!;
    if(row["Id"]!.GetValue<int>()!=role.Id||row["AccountId"]!.GetValue<string>()!=owner)throw new InvalidDataException("Own row only");
    return JsonNode.Parse(row["StateJson"]!.GetValue<string>())!.AsObject();
}
bool Ready(Physical p)=>OwnState(p)["npc_quest_ready"]?[quest.ToString()]?.GetValue<bool>()==true;
bool Accepted(Physical p)=>OwnState(p)["accepted_quests"]!.AsArray().Any(x=>x!.GetValue<uint>()==quest);
bool Equal(Physical a,Physical b)=>JsonSerializer.Serialize(a)==JsonSerializer.Serialize(b);
byte[] accept=[31,0,(byte)(quest&255),(byte)(quest>>8)];
byte[] meet=[33,0,(byte)(quest&255),(byte)(quest>>8),0,0];
byte[] seven=[..meet,0];
byte[] Area(byte area,ushort x,ushort y){
    byte[] b=new byte[20];BitConverter.GetBytes(38u).CopyTo(b,0);b[4]=area;
    BitConverter.GetBytes(x).CopyTo(b,5);BitConverter.GetBytes(y).CopyTo(b,7);b[9]=5;return b;
}
void Sql(string statement){using var sql=new MySqlConnection(connection);sql.Open();using var cmd=new MySqlCommand(statement,sql);cmd.ExecuteNonQuery();}
void Trigger(){
    string Field(string side)=>$"JSON_EXTRACT(JSON_UNQUOTE(JSON_EXTRACT({side}.snapshot_json,'$.StateJson')),'$.npc_quest_ready')";
    Sql($"CREATE TRIGGER npc_meet_fault BEFORE UPDATE ON cn100_characters FOR EACH ROW BEGIN IF NEW.character_id={role.Id} AND NOT ({Field("NEW")}<=>{Field("OLD")}) THEN SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='original dialogue save failed'; END IF; END");
}
var online=(System.Collections.Concurrent.ConcurrentDictionary<int,GameSession>)typeof(GameServer).GetField("_online",Hidden)!.GetValue(game)!;
object? Runtime()=>online.TryGetValue(role.Id,out var r)?new{r.Phase,r.Town,r.Area,r.InLoginRoom}:null;
byte[][] Scope(ushort op,byte[][] frames)=>op switch{
    4=>frames.Where(f=>Opcode(f) is 4 or 561).ToArray(),
    7=>frames.Where(f=>Opcode(f)==7).ToArray(),
    36=>frames.Where(f=>Opcode(f) is 23 or 24).ToArray(),
    _=>frames
};
async Task Step(NativeClient client,string label,string name,ushort opcode,byte[] body,bool fault=false){
    var before=Capture();var prior=Runtime();
    if(fault)Trigger();
    byte[][] frames;
    try{frames=Scope(opcode,await client.Exchange(opcode,body));}
    finally{if(fault)Sql("DROP TRIGGER npc_meet_fault");}
    var after=Capture();var afterRuntime=Runtime();
    if(opcode==4&&(!frames.Any(f=>f[0]==1&&Opcode(f)==4&&f[16]==1)||label=="reconnect"&&(!Ready(before)||!Ready(after)||!Accepted(after))))throw new InvalidDataException("Original ordinary select "+name);
    if(opcode==36&&(!frames.Select(Opcode).SequenceEqual(new ushort[]{23,24})||online[role.Id].Town!=38||online[role.Id].Area!=body[4]))throw new InvalidDataException("Original public town movement "+name);
    if(opcode==31&&(!frames.Any(f=>f[0]==1&&Opcode(f)==31&&f[16]==1)||Accepted(before)||!Accepted(after)||Ready(after)))throw new InvalidDataException("Original normal acceptance");
    if(opcode==33){
        if(name=="meet"||name=="repeat"||name=="reconnect-repeat"){
            if(!Accepted(before)||!Accepted(after)||!Ready(after)||!frames.Select(Opcode).SequenceEqual(new ushort[]{33,561})||
               frames[0][0]!=1||frames[0][16]!=1||BinaryPrimitives.ReadUInt32LittleEndian(frames[0].AsSpan(19))!=0)
                throw new InvalidDataException("Original ordinary dialogue "+name);
            var actual=store.FindCharacter(role.Id)!;
            var active=QuestCatalog.EffectiveAccepted(actual,CharStore.GetAcceptedQuests(actual));
            if(!frames[1].AsSpan(16).SequenceEqual(Packets.ActiveQuestList(active,actual)))throw new InvalidDataException("Original N561");
            if(name=="meet"){
                if(Ready(before)||after.Revision!=before.Revision+1)throw new InvalidDataException("Original first dialogue persistence");
                var a=OwnState(before);var b=OwnState(after);
                if(a["npc_quest_ready"] is not JsonObject)a["npc_quest_ready"]=new JsonObject();
                a["npc_quest_ready"]![quest.ToString()]=true;
                if(!JsonNode.DeepEquals(a,b)||before.Globals!=after.Globals||!before.Accounts.SequenceEqual(after.Accounts)||!before.Documents.SequenceEqual(after.Documents))
                    throw new InvalidDataException("Original dialogue touched non-readiness state");
            }else if(!Ready(before)||!Equal(before,after))throw new InvalidDataException("Original ordinary repeat writes");
        }else if(name=="malformed"){
            if(frames.Length!=0||!Equal(before,after))throw new InvalidDataException("Original malformed dialogue");
        }else{
            if(!frames.Select(Opcode).SequenceEqual(new ushort[]{33})||!frames[0].AsSpan(16).SequenceEqual(new byte[]{0,7,0})||!Equal(before,after))
                throw new InvalidDataException("Original ordinary dialogue rejection "+name);
        }
    }
    cases.Add(new{Profile=profile,Quest=quest,Label=label,Name=name,Role=role.Id,Opcode=opcode,Body=body,Fault=fault,Before=before,After=after,BeforeRuntime=prior,AfterRuntime=afterRuntime,Frames=frames});
}
try{
    using(var c=await Open(owner,"normal")){
        await Step(c,"normal","select",4,[0,0]);
        await Step(c,"normal","public-before",36,Area(0,622,196));
        await Step(c,"normal","not-accepted",33,meet);
        await Step(c,"normal","private",36,Area(1,450,234));
        await Step(c,"normal","accept",31,accept);
        await Step(c,"normal","wrong-place",33,meet);
        await Step(c,"normal","public",36,Area(0,622,196));
        await Step(c,"normal","malformed",33,meet[..5]);
        await Step(c,"normal","save-fault",33,meet,true);
        await Step(c,"normal","meet",33,meet);
        await Step(c,"normal","repeat",33,seven);
        await Step(c,"normal","leave",7,[]);
    }
    using(var c=await Open(owner,"reconnect")){
        await Step(c,"reconnect","reselect",4,[0,0]);
        await Step(c,"reconnect","public-reconnect",36,Area(0,622,196));
        await Step(c,"reconnect","reconnect-repeat",33,meet);
        await Step(c,"reconnect","reconnect-leave",7,[]);
    }
}
finally{auth.Stop();stop.Cancel();listener.Stop();await authLoop;await gameLoop;}
if(cases.Count!=16||sessions.Count!=2)throw new InvalidDataException("Incomplete ordinary dialogue flow");
File.WriteAllBytes(output,JsonSerializer.SerializeToUtf8Bytes(new{SourceCommit=Pin,RustCommit=rust,Profile=profile,Quest=quest,Initial=initial,Settings=settings,Now=DateTimeOffset.UtcNow.ToUnixTimeSeconds(),Sessions=sessions,Cases=cases,Complete=true}));
Console.WriteLine($"CSHARP_NPC_MEET_PASS profile={profile} C4=2 C33=7 ready=1 no-reward=true");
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
        var frames=new List<byte[]>();for(int i=0;i<512;i++){var f=await Read(timeout.Token);if(f[0]==1&&BinaryPrimitives.ReadUInt16LittleEndian(f.AsSpan(1))==637)return frames.ToArray();frames.Add(f);}throw new InvalidDataException("Source C637 barrier missing");
    }
    public async Task<byte[][]> Probe()
    {
        using var timeout=new CancellationTokenSource(TimeSpan.FromSeconds(30));await Send(637,[],timeout.Token);
        var frames=new List<byte[]>();for(int i=0;i<512;i++){var f=await Read(timeout.Token);if(f[0]==1&&BinaryPrimitives.ReadUInt16LittleEndian(f.AsSpan(1))==637)return frames.ToArray();frames.Add(f);}throw new InvalidDataException("Source probe barrier missing");
    }
    public void Dispose(){Client.Dispose();}
}
