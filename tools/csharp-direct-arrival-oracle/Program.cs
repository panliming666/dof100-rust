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
if(options.Server!="127.0.0.1"||options.Port!=33360||options.UserID!="cn100_audit"||string.IsNullOrEmpty(options.Password)||!Regex.IsMatch(options.Database,"^dnf100_direct_arrival_source_[0-9]+$"))throw new InvalidDataException("Dedicated loopback fixture required");
string output=Path.GetFullPath(args[0]),dir=Path.GetDirectoryName(output)!;
Directory.CreateDirectory(dir);

var cfg=new AppConfig();CharStore.InitializeMySql(cfg);
var log=new FileLog(Path.Combine(dir,"direct-arrival-source-log"));
string root=Path.Combine(dir,"direct-arrival-source-world"),stateDir=Path.Combine(root,"state");Directory.CreateDirectory(stateDir);
var defaults=new ActivityControl(stateDir).Read();
var settings=defaults with {Revision=7,MasterEnabled=false,Events=defaults.Events.Select(e=>e with {Enabled=false}).ToArray()};
File.WriteAllText(Path.Combine(stateDir,"activities.json"),JsonSerializer.Serialize(settings));
var store=new CharStore(cfg,log,root);
const BindingFlags Hidden=BindingFlags.NonPublic|BindingFlags.Instance;
var commit=typeof(CharStore).GetMethod("CommitCharacterState",Hidden,null,[typeof(CharRow),typeof(string),typeof(int)],null)!;
int day=(int)typeof(GameServer).GetMethod("FestivalDay",BindingFlags.Static|BindingFlags.NonPublic)!.Invoke(null,[DateTimeOffset.UtcNow])!;int week=(day-3)/7;


// Coherent pinned predecessor archive only; the target is never pre-accepted or ready.
uint[] history=[3145,4873,3157,3054,3146,3147,3148,4875,3149,3150,3151,3152,3153,3154,3155,3156,3158,3159,3160,3161,3162,3163,3164,3165,3166,3167,3168,3169,3170,3171,3172,3173,3174,3175,3176,3177,3178,3179,3180,3181,3182,3184,3185,3186,3187,3188,3189,3190,3191,3192,3193,3194,3195,3196,3197,3198,3199,3200,3201,3202,3203,3204,3205,3206,3207,3208,3209,3210,3211,3212,3213,3214,3215,3216,3217];
// Append only three additional pinned coherent predecessor archives.
Fixture[] fixtures=[
 new("arrival",3218,30,39,0,582,177,582,177,1000,250,history),
 new("savefault",3218,30,39,0,582,177,582,177,1000,250,history),
 new("route3223",3223,30,39,2,582,177,250,250,500,250,[3145,4873,3157,3054,3146,3147,3148,4875,3149,3150,3151,3152,3153,3154,3155,3156,3158,3159,3160,3161,3162,3163,3164,3165,3166,3167,3168,3169,3170,3171,3172,3173,3174,3175,3176,3177,3178,3179,3180,3181,3182,3184,3185,3186,3187,3188,3189,3190,3191,3192,3193,3194,3195,3196,3197,3198,3199,3200,3201,3202,3203,3204,3205,3206,3207,3208,3209,3210,3211,3212,3213,3214,3215,3216,3217,3218,3219,3220,3221,3222]),
 new("route3256",3256,36,42,1,143,214,250,280,350,280,[3145,4873,3157,3054,3146,3147,3148,4875,3149,3150,3151,3152,3153,3154,3155,3156,3158,3159,3160,3161,3162,3163,3164,3165,3166,3167,3168,3169,3170,3171,3172,3173,3174,3175,3176,3177,3178,3179,3180,3181,3182,3184,3185,3186,3187,3188,3189,3190,3191,3192,3193,3194,3195,3196,3197,3198,3199,3200,3201,3202,3203,3204,3205,3206,3207,3208,3209,3210,3211,3212,3213,3214,3215,3216,3217,3218,3219,3220,3221,3222,3223,3224,3225,3226,3227,3228,3229,3230,3231,3232,3233,3234,3235,3236,3237,3238,3239,3240,3241,3242,3243,3244,3245,3246,3247,3248,3609,3610,3249,3250,3251,3252,3253,3254,3255]),
 new("route3278",3278,39,42,1,143,214,250,270,500,270,[3145,4873,3157,3054,3146,3147,3148,4875,3149,3150,3151,3152,3153,3154,3155,3156,3158,3159,3160,3161,3162,3163,3164,3165,3166,3167,3168,3169,3170,3171,3172,3173,3174,3175,3176,3177,3178,3179,3180,3181,3182,3184,3185,3186,3187,3188,3189,3190,3191,3192,3193,3194,3195,3196,3197,3198,3199,3200,3201,3202,3203,3204,3205,3206,3207,3208,3209,3210,3211,3212,3213,3214,3215,3216,3217,3218,3219,3220,3221,3222,3223,3224,3225,3226,3227,3228,3229,3230,3231,3232,3233,3234,3235,3236,3237,3238,3239,3240,3241,3242,3243,3244,3245,3246,3247,3248,3609,3610,3249,3250,3251,3252,3253,3254,3255,3256,3257,3258,3259,3260,3261,3262,3263,3264,3265,3266,3267,3268,3269,3270,3271,3272,5149,5150,3273,3274,3275,3276,3277])
];
var byOwner=fixtures.ToDictionary(f=>f.Owner);
var targets=fixtures.DistinctBy(f=>f.Quest).Select(f=>new{f.Quest,Range=EpicQuests.Range(f.Quest)??throw new InvalidDataException("Original range missing")}).ToArray();
var roles=new Dictionary<string,CharRow>();
foreach(var fixture in fixtures)
{
    string owner=fixture.Owner;int level=fixture.Level;
    if(fixture.History.Contains(fixture.Quest)||!fixture.History.Contains(fixture.Quest-1))throw new InvalidDataException("Original predecessor archive");
    if(!store.CreateAccount(owner,"tcp-test-only"))throw new InvalidDataException("Source account");
    var row=store.CreateCharacter(owner,$"到达{roles.Count:D2}",0,0,0)??throw new InvalidDataException("Source role");
    var state=JsonNode.Parse(row.StateJson)!.AsObject();
    state["tutorial_finished"]=true;state["accepted_quests"]=new JsonArray();
    state["completed_quests"]=JsonSerializer.SerializeToNode(fixture.History);
    state["gold"]=12345;state["inventory"]=new JsonArray();
    state["level"]=level;state["exp"]=CharStore.TotalExpForLevel(level);
    state["created"]=DateTimeOffset.UtcNow.AddDays(-40).ToUnixTimeSeconds();
    state["last_public_town"]=JsonSerializer.SerializeToNode(new TownResume(fixture.Town,0,fixture.HomeX,fixture.HomeY,5));
    roles[owner]=(CharRow?)commit.Invoke(store,[store.FindCharacter(row.Id),state.ToJsonString(),level])??throw new InvalidDataException("Source role seed");
}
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
JsonObject State(Physical p,int id)=>JsonNode.Parse(p.Characters.Select(x=>JsonNode.Parse(x)!).Single(r=>r["Id"]!.GetValue<int>()==id)["StateJson"]!.GetValue<string>())!.AsObject();
bool Ready(Physical p,int id,uint quest)=>State(p,id)["wisdom_map_ready"]?[quest.ToString()]?.GetValue<bool>()==true;
bool Accepted(Physical p,int id,uint quest)=>State(p,id)["accepted_quests"]!.AsArray().Any(x=>x!.GetValue<uint>()==quest);
bool Equal(Physical a,Physical b)=>JsonSerializer.Serialize(a)==JsonSerializer.Serialize(b);
byte[] exit=Convert.FromBase64String("JgAAAABuAsQABQAAAAAAAAAAAAA=");
byte[] Area(Fixture f){var b=new byte[20];BitConverter.GetBytes(f.Town).CopyTo(b,0);b[4]=f.Area;BitConverter.GetBytes(f.StartX).CopyTo(b,5);BitConverter.GetBytes(f.StartY).CopyTo(b,7);b[9]=5;return b;}
byte[] Walk(Fixture f){var b=new byte[7];BitConverter.GetBytes(f.WalkX).CopyTo(b,0);BitConverter.GetBytes(f.WalkY).CopyTo(b,2);b[4]=5;return b;}
object? Runtime(int id)=>online.TryGetValue(id,out var s)?new{s.Phase,s.Town,s.Area,s.X,s.Y,Dir=(int)s.Dir,s.InLoginRoom}:null;
byte[][] Scope(uint quest,ushort op,byte[][] frames)=>quest!=3218&&(op is 31 or 35 or 36 or 132)?frames:op switch {
    4=>frames.Where(f=>Opcode(f) is 4 or 561).ToArray(),
    31=>frames.Where(f=>Opcode(f) is 31 or 561).ToArray(),
    36 or 132=>frames.Where(f=>Opcode(f) is 23 or 24).ToArray(),
    35=>frames.Where(f=>Opcode(f) is 22 or 23 or 24).ToArray(),
    7=>frames.Where(f=>Opcode(f)==7).ToArray(),
    _=>frames
};
void Trigger(int id){
    string Field(string side)=>$"JSON_EXTRACT(JSON_UNQUOTE(JSON_EXTRACT({side}.snapshot_json,'$.StateJson')),'$.wisdom_map_ready')";
    Sql($"CREATE TRIGGER direct_arrival_fault BEFORE UPDATE ON cn100_characters FOR EACH ROW BEGIN IF NEW.character_id={id} AND NOT ({Field("NEW")}<=>{Field("OLD")}) THEN SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='actual arrival save failure'; END IF; END");
}
async Task Step(NativeClient c,string owner,string label,string name,ushort opcode,byte[] body,bool fault=false){
    var fixture=byOwner[owner];uint quest=fixture.Quest;int id=roles[owner].Id;var before=Capture();var prior=Runtime(id);
    if(fault)Trigger(id);
    byte[][] frames;
    try{frames=Scope(quest,opcode,await c.Exchange(opcode,body));}
    finally{if(fault)Sql("DROP TRIGGER direct_arrival_fault");}
    var after=Capture();var runtime=Runtime(id);
    if(opcode==4&&!frames.Any(f=>f[0]==1&&Opcode(f)==4&&f[16]==1))throw new InvalidDataException("Original select "+name);
    if(opcode==31&&(!frames.Any(f=>f[0]==1&&Opcode(f)==31&&f[16]==1)||!Accepted(after,id,quest)||Ready(after,id,quest)))throw new InvalidDataException("Original C31 acceptance "+name);
    if(opcode==36&&(!frames.Where(f=>Opcode(f) is 23 or 24).Select(Opcode).SequenceEqual(new ushort[]{23,24})||online[id].Town!=fixture.Town||online[id].Area!=(name=="area"?fixture.Area:0)))throw new InvalidDataException("Original normal town exit "+name);
    if(opcode==35&&(online[id].Town!=fixture.Town||online[id].Area!=fixture.Area||online[id].X!=fixture.WalkX||online[id].Y!=fixture.WalkY||!Equal(before,after)))throw new InvalidDataException("Original movement "+name);
    if(opcode==132&&(!frames.Where(f=>Opcode(f) is 23 or 24).Select(Opcode).SequenceEqual(new ushort[]{23,24})||!Equal(before,after)))throw new InvalidDataException("Original current location "+name);
    if(opcode==33){
        if(fault){
            if(!frames.Select(Opcode).SequenceEqual(new ushort[]{33})||!frames[0].AsSpan(16).SequenceEqual(new byte[]{0,7,0})||!Equal(before,after)||Ready(after,id,quest))throw new InvalidDataException("Original SQL rollback "+name);
        }else{
            if(!frames.Select(Opcode).SequenceEqual(new ushort[]{33,561})||frames[0][16]!=1||!Ready(after,id,quest)||!Accepted(after,id,quest))throw new InvalidDataException("Original arrival success "+name);
            var a=State(before,id);var b=State(after,id);
            if(a["wisdom_map_ready"] is not JsonObject)a["wisdom_map_ready"]=new JsonObject();
            a["wisdom_map_ready"]![quest.ToString()]=true;
            if(!JsonNode.DeepEquals(a,b)||before.Globals!=after.Globals||!before.Accounts.SequenceEqual(after.Accounts)||!before.Documents.SequenceEqual(after.Documents))throw new InvalidDataException("Arrival changed unrelated physical state "+name);
        }
    }
    if(label.EndsWith("-reconnect")&&opcode==4&&(!Ready(before,id,quest)||!Ready(after,id,quest)||!Accepted(after,id,quest)))throw new InvalidDataException("Original ready fact not retained on new login");
    cases.Add(new{Account=owner,Label=label,Name=name,Quest=quest,Role=id,Opcode=opcode,Body=body,Fault=fault,Before=before,After=after,BeforeRuntime=prior,AfterRuntime=runtime,Frames=frames});
}
try{
    foreach(var fixture in fixtures){
        string owner=fixture.Owner;uint quest=fixture.Quest;
        byte[] accept=[31,0,(byte)(quest&255),(byte)(quest>>8)];
        byte[] arrive=[33,0,(byte)(quest&255),(byte)(quest>>8),0,0];
        using(var c=await Open(owner,owner)){
            await Step(c,owner,owner,"select",4,[0,0]);
            await Step(c,owner,owner,"accept",31,accept);
            await Step(c,owner,owner,"exit",36,exit);
            if(quest!=3218)await Step(c,owner,owner,"area",36,Area(fixture));
            await Step(c,owner,owner,"walk",35,Walk(fixture));
            await Step(c,owner,owner,"location",132,[]);
            if(owner=="savefault"||quest!=3218)await Step(c,owner,owner,"save-fault",33,arrive,true);
            await Step(c,owner,owner,"arrive",33,arrive);
            await Step(c,owner,owner,"repeat",33,arrive);
            await Step(c,owner,owner,"leave",7,[]);
        }
        string label=owner+"-reconnect";using var back=await Open(owner,label);
        await Step(back,owner,label,"reselect",4,[0,0]);
        await Step(back,owner,label,"reselect-leave",7,[]);
    }
}
finally{auth.Stop();stop.Cancel();listener.Stop();await authLoop;await gameLoop;}
if(cases.Count!=57||sessions.Count!=10)throw new InvalidDataException("Incomplete original arrival cases "+cases.Count);
File.WriteAllBytes(output,JsonSerializer.SerializeToUtf8Bytes(new{SourceCommit=Pin,RustCommit=rust,Initial=initial,Settings=settings,Now=DateTimeOffset.UtcNow.ToUnixTimeSeconds(),Day=day,Targets=targets,Sessions=sessions,Cases=cases,Complete=true}));
Console.WriteLine("CSHARP_DIRECT_ARRIVAL_PASS cases=57 sessions=10 direct=10 sql=4 original=21");
record Fixture(string Owner,uint Quest,int Level,uint Town,byte Area,ushort HomeX,ushort HomeY,ushort StartX,ushort StartY,ushort WalkX,ushort WalkY,uint[] History);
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
