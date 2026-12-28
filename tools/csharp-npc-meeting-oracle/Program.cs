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
if(options.Server!="127.0.0.1"||options.Port!=33360||options.UserID!="cn100_audit"||string.IsNullOrEmpty(options.Password)||!Regex.IsMatch(options.Database,"^dnf100_npc_meeting_source_[0-9]+$"))throw new InvalidDataException("Dedicated loopback fixture required");
string output=Path.GetFullPath(args[0]),dir=Path.GetDirectoryName(output)!;
Directory.CreateDirectory(dir);

var cfg=new AppConfig();CharStore.InitializeMySql(cfg);
var log=new FileLog(Path.Combine(dir,"npc-meeting-source-log"));
string root=Path.Combine(dir,"npc-meeting-source-world"),stateDir=Path.Combine(root,"state");Directory.CreateDirectory(stateDir);
var defaults=new ActivityControl(stateDir).Read();
var settings=defaults with {Revision=7,MasterEnabled=false,Events=defaults.Events.Select(e=>e with {Enabled=false}).ToArray()};
File.WriteAllText(Path.Combine(stateDir,"activities.json"),JsonSerializer.Serialize(settings));
var store=new CharStore(cfg,log,root);
const BindingFlags Hidden=BindingFlags.NonPublic|BindingFlags.Instance;
var commit=typeof(CharStore).GetMethod("CommitCharacterState",Hidden,null,[typeof(CharRow),typeof(string),typeof(int)],null)!;
int day=(int)typeof(GameServer).GetMethod("FestivalDay",BindingFlags.Static|BindingFlags.NonPublic)!.Invoke(null,[DateTimeOffset.UtcNow])!;int week=(day-3)/7;



Fixture[] fixtures=[
new("npc3159",3159,17,39,4,100,280,[3145,4873,3157,3054,3146,3147,3148,4875,3149,3150,3151,3152,3153,3154,3155,3156,3158]),
new("npc3181",3181,21,39,4,100,280,[3145,4873,3157,3054,3146,3147,3148,4875,3149,3150,3151,3152,3153,3154,3155,3156,3158,3159,3160,3161,3162,3163,3164,3165,3166,3167,3168,3169,3170,3171,3172,3173,3174,3175,3176,3177,3178,3179,3180]),
new("npc3221",3221,30,39,4,100,280,[3145,4873,3157,3054,3146,3147,3148,4875,3149,3150,3151,3152,3153,3154,3155,3156,3158,3159,3160,3161,3162,3163,3164,3165,3166,3167,3168,3169,3170,3171,3172,3173,3174,3175,3176,3177,3178,3179,3180,3181,3182,3184,3185,3186,3187,3188,3189,3190,3191,3192,3193,3194,3195,3196,3197,3198,3199,3200,3201,3202,3203,3204,3205,3206,3207,3208,3209,3210,3211,3212,3213,3214,3215,3216,3217,3218,3219,3220]),
new("npc3222",3222,30,39,4,100,280,[3145,4873,3157,3054,3146,3147,3148,4875,3149,3150,3151,3152,3153,3154,3155,3156,3158,3159,3160,3161,3162,3163,3164,3165,3166,3167,3168,3169,3170,3171,3172,3173,3174,3175,3176,3177,3178,3179,3180,3181,3182,3184,3185,3186,3187,3188,3189,3190,3191,3192,3193,3194,3195,3196,3197,3198,3199,3200,3201,3202,3203,3204,3205,3206,3207,3208,3209,3210,3211,3212,3213,3214,3215,3216,3217,3218,3219,3220,3221]),
new("npc3330",3330,46,39,4,100,280,[3145,4873,3157,3054,3146,3147,3148,4875,3149,3150,3151,3152,3153,3154,3155,3156,3158,3159,3160,3161,3162,3163,3164,3165,3166,3167,3168,3169,3170,3171,3172,3173,3174,3175,3176,3177,3178,3179,3180,3181,3182,3184,3185,3186,3187,3188,3189,3190,3191,3192,3193,3194,3195,3196,3197,3198,3199,3200,3201,3202,3203,3204,3205,3206,3207,3208,3209,3210,3211,3212,3213,3214,3215,3216,3217,3218,3219,3220,3221,3222,3223,3224,3225,3226,3227,3228,3229,3230,3231,3232,3233,3234,3235,3236,3237,3238,3239,3240,3241,3242,3243,3244,3245,3246,3247,3248,3609,3610,3249,3250,3251,3252,3253,3254,3255,3256,3257,3258,3259,3260,3261,3262,3263,3264,3265,3266,3267,3268,3269,3270,3271,3272,5149,5150,3273,3274,3275,3276,3277,3278,3279,3280,3281,3282,3283,3284,3285,3613,3614,3286,3287,3288,3289,3290,3291,3292,3293,3294,3295,3296,3297,3298,3299,3300,3319,3320,3321,3322,3323,3324,3325,3326,3327,3328,3329]),
new("npc3161",3161,17,40,0,100,250,[3145,4873,3157,3054,3146,3147,3148,4875,3149,3150,3151,3152,3153,3154,3155,3156,3158,3159,3160]),
new("npc3165",3165,17,40,0,100,250,[3145,4873,3157,3054,3146,3147,3148,4875,3149,3150,3151,3152,3153,3154,3155,3156,3158,3159,3160,3161,3162,3163,3164]),
new("npc3167",3167,17,40,0,100,250,[3145,4873,3157,3054,3146,3147,3148,4875,3149,3150,3151,3152,3153,3154,3155,3156,3158,3159,3160,3161,3162,3163,3164,3165,3166]),
new("npc3176",3176,20,40,0,100,250,[3145,4873,3157,3054,3146,3147,3148,4875,3149,3150,3151,3152,3153,3154,3155,3156,3158,3159,3160,3161,3162,3163,3164,3165,3166,3167,3168,3169,3170,3171,3172,3173,3174,3175]),
new("npc3166",3166,17,39,0,582,177,[3145,4873,3157,3054,3146,3147,3148,4875,3149,3150,3151,3152,3153,3154,3155,3156,3158,3159,3160,3161,3162,3163,3164,3165]),
new("npc3184",3184,21,39,0,582,177,[3145,4873,3157,3054,3146,3147,3148,4875,3149,3150,3151,3152,3153,3154,3155,3156,3158,3159,3160,3161,3162,3163,3164,3165,3166,3167,3168,3169,3170,3171,3172,3173,3174,3175,3176,3177,3178,3179,3180,3181,3182]),
new("npc3186",3186,21,39,0,582,177,[3145,4873,3157,3054,3146,3147,3148,4875,3149,3150,3151,3152,3153,3154,3155,3156,3158,3159,3160,3161,3162,3163,3164,3165,3166,3167,3168,3169,3170,3171,3172,3173,3174,3175,3176,3177,3178,3179,3180,3181,3182,3184,3185]),
new("npc3289",3289,40,39,0,582,177,[3145,4873,3157,3054,3146,3147,3148,4875,3149,3150,3151,3152,3153,3154,3155,3156,3158,3159,3160,3161,3162,3163,3164,3165,3166,3167,3168,3169,3170,3171,3172,3173,3174,3175,3176,3177,3178,3179,3180,3181,3182,3184,3185,3186,3187,3188,3189,3190,3191,3192,3193,3194,3195,3196,3197,3198,3199,3200,3201,3202,3203,3204,3205,3206,3207,3208,3209,3210,3211,3212,3213,3214,3215,3216,3217,3218,3219,3220,3221,3222,3223,3224,3225,3226,3227,3228,3229,3230,3231,3232,3233,3234,3235,3236,3237,3238,3239,3240,3241,3242,3243,3244,3245,3246,3247,3248,3609,3610,3249,3250,3251,3252,3253,3254,3255,3256,3257,3258,3259,3260,3261,3262,3263,3264,3265,3266,3267,3268,3269,3270,3271,3272,5149,5150,3273,3274,3275,3276,3277,3278,3279,3280,3281,3282,3283,3284,3285,3613,3614,3286,3287,3288]),
new("npc3329",3329,45,39,0,582,177,[3145,4873,3157,3054,3146,3147,3148,4875,3149,3150,3151,3152,3153,3154,3155,3156,3158,3159,3160,3161,3162,3163,3164,3165,3166,3167,3168,3169,3170,3171,3172,3173,3174,3175,3176,3177,3178,3179,3180,3181,3182,3184,3185,3186,3187,3188,3189,3190,3191,3192,3193,3194,3195,3196,3197,3198,3199,3200,3201,3202,3203,3204,3205,3206,3207,3208,3209,3210,3211,3212,3213,3214,3215,3216,3217,3218,3219,3220,3221,3222,3223,3224,3225,3226,3227,3228,3229,3230,3231,3232,3233,3234,3235,3236,3237,3238,3239,3240,3241,3242,3243,3244,3245,3246,3247,3248,3609,3610,3249,3250,3251,3252,3253,3254,3255,3256,3257,3258,3259,3260,3261,3262,3263,3264,3265,3266,3267,3268,3269,3270,3271,3272,5149,5150,3273,3274,3275,3276,3277,3278,3279,3280,3281,3282,3283,3284,3285,3613,3614,3286,3287,3288,3289,3290,3291,3292,3293,3294,3295,3296,3297,3298,3299,3300,3319,3320,3321,3322,3323,3324,3325,3326,3327,3328]),
new("npc3172",3172,20,40,0,100,250,[3145,4873,3157,3054,3146,3147,3148,4875,3149,3150,3151,3152,3153,3154,3155,3156,3158,3159,3160,3161,3162,3163,3164,3165,3166,3167,3168,3169,3170,3171]),
new("npc3180",3180,21,40,0,100,250,[3145,4873,3157,3054,3146,3147,3148,4875,3149,3150,3151,3152,3153,3154,3155,3156,3158,3159,3160,3161,3162,3163,3164,3165,3166,3167,3168,3169,3170,3171,3172,3173,3174,3175,3176,3177,3178,3179]),
new("npc3195",3195,24,40,0,100,250,[3145,4873,3157,3054,3146,3147,3148,4875,3149,3150,3151,3152,3153,3154,3155,3156,3158,3159,3160,3161,3162,3163,3164,3165,3166,3167,3168,3169,3170,3171,3172,3173,3174,3175,3176,3177,3178,3179,3180,3181,3182,3184,3185,3186,3187,3188,3189,3190,3191,3192,3193,3194])
];
var byOwner=fixtures.ToDictionary(f=>f.Owner);
var roles=new Dictionary<string,CharRow>();
foreach(var fixture in fixtures)
{
    string owner=fixture.Owner;int level=fixture.Level;
    if(fixture.History.Contains(fixture.Quest))throw new InvalidDataException("Original predecessor archive");
    if(!store.CreateAccount(owner,"tcp-test-only"))throw new InvalidDataException("Source account");
    var row=store.CreateCharacter(owner,$"会面{roles.Count:D2}",0,0,0)??throw new InvalidDataException("Source role");
    var state=JsonNode.Parse(row.StateJson)!.AsObject();
    state["tutorial_finished"]=true;
    state["accepted_quests"]=JsonSerializer.SerializeToNode(new[]{fixture.Quest});
    state["completed_quests"]=JsonSerializer.SerializeToNode(fixture.History);
    state["gold"]=12345;state["inventory"]=new JsonArray();
    state["level"]=level;state["exp"]=CharStore.TotalExpForLevel(level);
    state["created"]=DateTimeOffset.UtcNow.AddDays(-40).ToUnixTimeSeconds();
    state["last_public_town"]=JsonSerializer.SerializeToNode(new TownResume(fixture.Town,fixture.Area,fixture.X,fixture.Y,5));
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
bool Ready(Physical p,int id,uint quest)=>State(p,id)["npc_quest_ready"]?[quest.ToString()]?.GetValue<bool>()==true;
bool Accepted(Physical p,int id,uint quest)=>State(p,id)["accepted_quests"]!.AsArray().Any(x=>x!.GetValue<uint>()==quest);
bool Equal(Physical a,Physical b)=>JsonSerializer.Serialize(a)==JsonSerializer.Serialize(b);
byte[] exit=Convert.FromBase64String("JgAAAABuAsQABQAAAAAAAAAAAAA=");
byte[] Area(Fixture f){var b=new byte[20];BitConverter.GetBytes(f.Town).CopyTo(b,0);b[4]=f.Area;BitConverter.GetBytes(f.X).CopyTo(b,5);BitConverter.GetBytes(f.Y).CopyTo(b,7);b[9]=5;return b;}
byte[][] Scope(ushort op,byte[][] frames)=>op switch {
    4=>frames.Where(f=>Opcode(f) is 4 or 561).ToArray(),
    36=>frames.Where(f=>Opcode(f) is 23 or 24).ToArray(),
    7=>frames.Where(f=>Opcode(f)==7).ToArray(),
    _=>frames
};
void Trigger(int id){
    string Field(string side)=>$"JSON_EXTRACT(JSON_UNQUOTE(JSON_EXTRACT({side}.snapshot_json,'$.StateJson')),'$.npc_quest_ready')";
    Sql($"CREATE TRIGGER npc_meet_fault BEFORE UPDATE ON cn100_characters FOR EACH ROW BEGIN IF NEW.character_id={id} AND NOT ({Field("NEW")}<=>{Field("OLD")}) THEN SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='actual NPC save failure'; END IF; END");
}
async Task Step(NativeClient c,string owner,string label,string name,ushort opcode,byte[] body,bool fault=false){
    var fixture=byOwner[owner];uint quest=fixture.Quest;int id=roles[owner].Id;var before=Capture();
    if(fault)Trigger(id);
    byte[][] frames;
    try{frames=Scope(opcode,await c.Exchange(opcode,body));}
    finally{if(fault)Sql("DROP TRIGGER npc_meet_fault");}
    var after=Capture();
    if(opcode==4&&!frames.Any(f=>f[0]==1&&Opcode(f)==4&&f[16]==1))throw new InvalidDataException("Original select "+name);
    if(opcode==36&&(!frames.Where(f=>Opcode(f) is 23 or 24).Select(Opcode).SequenceEqual(new ushort[]{23,24})||online[id].Town!=fixture.Town||online[id].Area!=(name=="area"?fixture.Area:0)))throw new InvalidDataException("Original normal town exit "+name);
    if(opcode==33){
        bool rejected=fault||name=="before-exit"||name=="wrong-flag";
        if(rejected){
            if(!frames.Select(Opcode).SequenceEqual(new ushort[]{33})||!frames[0].AsSpan(16).SequenceEqual(new byte[]{0,7,0})||!Equal(before,after)||Ready(after,id,quest))throw new InvalidDataException("Original rejected NPC "+name);
        }else{
            if(!frames.Select(Opcode).SequenceEqual(new ushort[]{33,561})||frames[0][16]!=1||!Ready(after,id,quest)||!Accepted(after,id,quest))throw new InvalidDataException("Original NPC success "+name);
            var a=State(before,id);var b=State(after,id);
            if(a["npc_quest_ready"] is not JsonObject)a["npc_quest_ready"]=new JsonObject();
            a["npc_quest_ready"]![quest.ToString()]=true;
            if(!JsonNode.DeepEquals(a,b)||before.Globals!=after.Globals||!before.Accounts.SequenceEqual(after.Accounts)||!before.Documents.SequenceEqual(after.Documents))throw new InvalidDataException("Meeting changed unrelated physical state "+name);
            if(name=="repeat"&&!Equal(before,after))throw new InvalidDataException("Repeated meeting saved again");
        }
    }
    if(label.EndsWith("-reconnect")&&opcode==4&&(!Ready(before,id,quest)||!Ready(after,id,quest)||!Accepted(after,id,quest)))throw new InvalidDataException("Original ready fact not retained on new login");
    cases.Add(new{Account=owner,Label=label,Name=name,Quest=quest,Role=id,Opcode=opcode,Body=body,Fault=fault,Before=before,After=after,Frames=frames});
}
try{
    foreach(var fixture in fixtures){
        string owner=fixture.Owner;uint quest=fixture.Quest;
        byte[] arrive=[33,0,(byte)(quest&255),(byte)(quest>>8),0,0];
        byte[] invalid=arrive.ToArray();invalid[^1]=1;
        using(var c=await Open(owner,owner)){
            await Step(c,owner,owner,"select",4,[0,0]);
            await Step(c,owner,owner,"before-exit",33,arrive);
            await Step(c,owner,owner,"exit",36,exit);
            if(fixture.Area!=0)await Step(c,owner,owner,"area",36,Area(fixture));
            await Step(c,owner,owner,"wrong-flag",33,invalid);
            await Step(c,owner,owner,"save-fault",33,arrive,true);
            await Step(c,owner,owner,"meet",33,arrive);
            await Step(c,owner,owner,"repeat",33,arrive);
            await Step(c,owner,owner,"leave",7,[]);
        }
        string label=owner+"-reconnect";using var back=await Open(owner,label);
        await Step(back,owner,label,"reselect",4,[0,0]);
        await Step(back,owner,label,"reselect-leave",7,[]);
    }
}
finally{auth.Stop();stop.Cancel();listener.Stop();await authLoop;await gameLoop;}
if(cases.Count!=175||sessions.Count!=34)throw new InvalidDataException("Incomplete NPC cases "+cases.Count);
File.WriteAllBytes(output,JsonSerializer.SerializeToUtf8Bytes(new{SourceCommit=Pin,RustCommit=rust,Initial=initial,Settings=settings,Now=DateTimeOffset.UtcNow.ToUnixTimeSeconds(),Day=day,Sessions=sessions,Cases=cases,Complete=true}));
Console.WriteLine("CSHARP_NPC_MEETING_PASS cases=175 sessions=34");
record Fixture(string Owner,uint Quest,int Level,uint Town,byte Area,ushort X,ushort Y,uint[] History);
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
