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
if(options.Server!="127.0.0.1"||options.Port!=33360||options.UserID!="cn100_audit"||string.IsNullOrEmpty(options.Password)||!Regex.IsMatch(options.Database,"^dnf100_story_chain_source_[0-9]+$"))throw new InvalidDataException("Dedicated loopback fixture required");
string output=Path.GetFullPath(args[0]),dir=Path.GetDirectoryName(output)!;
Directory.CreateDirectory(dir);

var cfg=new AppConfig();CharStore.InitializeMySql(cfg);
var log=new FileLog(Path.Combine(dir,"story-chain-source-log"));
string root=Path.Combine(dir,"story-chain-source-world"),stateDir=Path.Combine(root,"state");Directory.CreateDirectory(stateDir);
var defaults=new ActivityControl(stateDir).Read();
var settings=defaults with {Revision=7,MasterEnabled=false,Events=defaults.Events.Select(e=>e with {Enabled=false}).ToArray()};
File.WriteAllText(Path.Combine(stateDir,"activities.json"),JsonSerializer.Serialize(settings));
var store=new CharStore(cfg,log,root);
const BindingFlags Hidden=BindingFlags.NonPublic|BindingFlags.Instance;
var commit=typeof(CharStore).GetMethod("CommitCharacterState",Hidden,null,[typeof(CharRow),typeof(string),typeof(int)],null)!;
int day=(int)typeof(GameServer).GetMethod("FestivalDay",BindingFlags.Static|BindingFlags.NonPublic)!.Invoke(null,[DateTimeOffset.UtcNow])!;int week=(day-3)/7;


// Coherent pinned predecessor archive only; the target is never pre-accepted or ready.
uint[] history=[3145,4873,3157,3054,3146,3147,3148,4875,3149,3150,3151,3152,3153,3154,3155,3156,3158,3159,3160,3161,3162,3163,3164,3165,3166,3167,3168,3169,3170,3171,3172,3173,3174,3175,3176,3177,3178,3179,3180,3181,3182,3184,3185,3186,3187,3188,3189,3190,3191,3192,3193,3194,3195,3196,3197,3198,3199,3200,3201,3202,3203,3204,3205,3206,3207,3208,3209,3210,3211,3212,3213,3214,3215,3216,3217];
var roles=new Dictionary<string,CharRow>();
foreach(string owner in new[]{"arrival"})
{
    if(!store.CreateAccount(owner,"tcp-test-only"))throw new InvalidDataException("Source account");
    var row=store.CreateCharacter(owner,$"到达{roles.Count:D2}",0,0,0)??throw new InvalidDataException("Source role");
    var state=JsonNode.Parse(row.StateJson)!.AsObject();
    state["tutorial_finished"]=true;state["accepted_quests"]=new JsonArray();
    state["completed_quests"]=JsonSerializer.SerializeToNode(history);
    state["gold"]=12345;state["inventory"]=new JsonArray();
    state["level"]=30;state["exp"]=CharStore.TotalExpForLevel(30);
    state["created"]=DateTimeOffset.UtcNow.AddDays(-40).ToUnixTimeSeconds();
    state["last_public_town"]=JsonSerializer.SerializeToNode(new TownResume(39,0,582,177,5));
    roles[owner]=(CharRow?)commit.Invoke(store,[store.FindCharacter(row.Id),state.ToJsonString(),30])??throw new InvalidDataException("Source role seed");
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
const uint Quest=3218;
JsonObject State(Physical p,int id)=>JsonNode.Parse(p.Characters.Select(x=>JsonNode.Parse(x)!).Single(r=>r["Id"]!.GetValue<int>()==id)["StateJson"]!.GetValue<string>())!.AsObject();
bool Ready(Physical p,int id)=>State(p,id)["wisdom_map_ready"]?["3218"]?.GetValue<bool>()==true;
bool Accepted(Physical p,int id)=>State(p,id)["accepted_quests"]!.AsArray().Any(x=>x!.GetValue<uint>()==Quest);
bool Equal(Physical a,Physical b)=>JsonSerializer.Serialize(a)==JsonSerializer.Serialize(b);
byte[] accept=[31,0,(byte)(Quest&255),(byte)(Quest>>8)];
byte[] arrive=[33,0,(byte)(Quest&255),(byte)(Quest>>8),0,0];
byte[] finish=[34,0,(byte)(Quest&255),(byte)(Quest>>8),0,0];
bool Completed(Physical p,int id)=>State(p,id)["completed_quests"]!.AsArray().Any(x=>x!.GetValue<uint>()==Quest);
void NextQuest(byte[][] frames,int id){
    var frame=frames.Last(f=>f[0]==0&&Opcode(f)==21);var row=store.FindCharacter(id)!;
    var available=QuestCatalog.Available(row,game.Activities);
    if(!available.Contains(3219u)||available.Contains(3218u)||!frame.AsSpan(16).SequenceEqual(Packets.QuestList(row.Level,available)))throw new InvalidDataException("Original next quest N21");
}
byte[] exit=Convert.FromBase64String("JgAAAABuAsQABQAAAAAAAAAAAAA=");
byte[] walk=new byte[7];BitConverter.GetBytes((ushort)1000).CopyTo(walk,0);BitConverter.GetBytes((ushort)250).CopyTo(walk,2);walk[4]=5;
object? Runtime(int id)=>online.TryGetValue(id,out var s)?new{s.Phase,s.Town,s.Area,s.X,s.Y,Dir=(int)s.Dir,s.InLoginRoom}:null;
byte[][] Scope(ushort op,byte[][] frames)=>op switch {
    4=>frames.Where(f=>Opcode(f) is 4 or 21 or 561).ToArray(),
    31=>frames.Where(f=>Opcode(f) is 31 or 561).ToArray(),
    36 or 132=>frames.Where(f=>Opcode(f) is 23 or 24).ToArray(),
    35=>frames.Where(f=>Opcode(f) is 22 or 23 or 24).ToArray(),
    7=>frames.Where(f=>Opcode(f)==7).ToArray(),
    _=>frames
};
async Task Step(NativeClient c,string owner,string label,string name,ushort opcode,byte[] body){
    int id=roles[owner].Id;var before=Capture();var prior=Runtime(id);
    byte[][] frames=Scope(opcode,await c.Exchange(opcode,body));
    var after=Capture();var runtime=Runtime(id);
    if(opcode==4&&!frames.Any(f=>f[0]==1&&Opcode(f)==4&&f[16]==1))throw new InvalidDataException("Original select "+name);
    if(opcode==31&&(!frames.Any(f=>f[0]==1&&Opcode(f)==31&&f[16]==1)||!Accepted(after,id)||Ready(after,id)))throw new InvalidDataException("Original C31 acceptance "+name);
    if(opcode==36&&(!frames.Select(Opcode).SequenceEqual(new ushort[]{23,24})||online[id].Town!=39||online[id].Area!=0))throw new InvalidDataException("Original normal town exit "+name);
    if(opcode==35&&(online[id].Town!=39||online[id].Area!=0||online[id].X!=1000||online[id].Y!=250||!Equal(before,after)))throw new InvalidDataException("Original movement "+name);
    if(opcode==132&&(!frames.Select(Opcode).SequenceEqual(new ushort[]{23,24})||!Equal(before,after)))throw new InvalidDataException("Original current location "+name);
    if(opcode==33){
            if(!frames.Select(Opcode).SequenceEqual(new ushort[]{33,561})||frames[0][16]!=1||!Ready(after,id)||!Accepted(after,id))throw new InvalidDataException("Original arrival success "+name);
            var a=State(before,id);var b=State(after,id);
            if(a["wisdom_map_ready"] is not JsonObject)a["wisdom_map_ready"]=new JsonObject();
            a["wisdom_map_ready"]!["3218"]=true;
            if(!JsonNode.DeepEquals(a,b)||before.Globals!=after.Globals||!before.Accounts.SequenceEqual(after.Accounts)||!before.Documents.SequenceEqual(after.Documents))throw new InvalidDataException("Arrival changed unrelated physical state "+name);
    }
    if(opcode==34){
        if(name=="finish"){
            if(!Ready(before,id)||!Accepted(before,id)||Completed(before,id)||Ready(after,id)||!Completed(after,id)||Accepted(after,id))throw new InvalidDataException("Original ordinary completion state");
            if(!frames.Select(Opcode).SequenceEqual(new ushort[]{14,37,34,561,342,21,1337})||frames[2][0]!=1||frames[2][16]!=1)throw new InvalidDataException("Original ordinary completion frames");
            var a=State(before,id);var b=State(after,id);
            if(after.Revision!=before.Revision+1||b["gold"]!.GetValue<int>()-a["gold"]!.GetValue<int>()!=1512||b["exp"]!.GetValue<long>()-a["exp"]!.GetValue<long>()!=165032||!JsonNode.DeepEquals(a["inventory"],b["inventory"])||before.Globals!=after.Globals||!before.Accounts.SequenceEqual(after.Accounts)||!before.Documents.SequenceEqual(after.Documents))throw new InvalidDataException($"Original existing completion transaction revision {before.Revision}->{after.Revision}; globals equal={before.Globals==after.Globals}; documents equal={before.Documents.SequenceEqual(after.Documents)}");
            NextQuest(frames,id);
            // The original common post-command refresh sends the read-only account progress after N21.
            // Preserve all six completion frames as well as the exact additional N1337 body.
            if(frames[6][0]!=0||!frames[6].AsSpan(16).SequenceEqual(Packets.AdventureUpdate((ushort)id,store.AdventureFor(owner))))throw new InvalidDataException("Original independent adventure progress N1337");
        }else{
            if(!Equal(before,after)||!frames.Select(Opcode).SequenceEqual(new ushort[]{34})||!frames[0].AsSpan(16).SequenceEqual(new byte[]{0,7,0}))throw new InvalidDataException("Original completion rejection/no change "+name);
        }
    }
    if(label.EndsWith("-reconnect")&&opcode==4){
        if(!Completed(before,id)||!Completed(after,id)||Accepted(after,id)||Ready(after,id))throw new InvalidDataException("Original durable completed fact");
        NextQuest(frames,id);
    }
    cases.Add(new{Account=owner,Label=label,Name=name,Role=id,Opcode=opcode,Body=body,Fault=false,Before=before,After=after,BeforeRuntime=prior,AfterRuntime=runtime,Frames=frames});
}
try{
    foreach(string owner in new[]{"arrival"}){
        using(var c=await Open(owner,owner)){
            await Step(c,owner,owner,"select",4,[0,0]);
            await Step(c,owner,owner,"accept",31,accept);
            await Step(c,owner,owner,"before-arrival",34,finish);
            await Step(c,owner,owner,"exit",36,exit);
            await Step(c,owner,owner,"walk",35,walk);
            await Step(c,owner,owner,"location",132,[]);
            await Step(c,owner,owner,"arrive",33,arrive);
            await Step(c,owner,owner,"finish",34,finish);
            await Step(c,owner,owner,"repeat-finish",34,finish);
            await Step(c,owner,owner,"leave",7,[]);
        }
        string label=owner+"-reconnect";using var back=await Open(owner,label);
        await Step(back,owner,label,"reselect",4,[0,0]);
        await Step(back,owner,label,"restart-repeat-finish",34,finish);
        await Step(back,owner,label,"reselect-leave",7,[]);
    }
}
finally{auth.Stop();stop.Cancel();listener.Stop();await authLoop;await gameLoop;}
if(cases.Count!=13||sessions.Count!=2)throw new InvalidDataException("Incomplete original arrival cases "+cases.Count);
File.WriteAllBytes(output,JsonSerializer.SerializeToUtf8Bytes(new{SourceCommit=Pin,RustCommit=rust,Initial=initial,Settings=settings,Now=DateTimeOffset.UtcNow.ToUnixTimeSeconds(),Day=day,Sessions=sessions,Cases=cases,Complete=true}));
Console.WriteLine("CSHARP_STORY_CHAIN_PASS cases=13 sessions=2 normal-completion=1 repeats=2 post1337=1");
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
