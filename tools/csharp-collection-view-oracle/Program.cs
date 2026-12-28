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
if(options.Server!="127.0.0.1"||options.Port!=33360||options.UserID!="cn100_audit"||string.IsNullOrEmpty(options.Password)||!Regex.IsMatch(options.Database,"^dnf100_collection_view_source_[0-9]+$"))throw new InvalidDataException("Dedicated loopback fixture required");
string output=Path.GetFullPath(args[0]),dir=Path.GetDirectoryName(output)!;
string profile=args[1];
(int level,uint quest,uint predecessor,long[][] inventory,uint expected) = profile switch {
    "stacked" => (30,3229u,3228u,new long[][]{[177,10164820,18],[178,10164820,10]},0u),
    "short" => (30,3229u,3228u,new long[][]{[177,10164820,24]},1u),
    "multi" => (41,3291u,3290u,Enumerable.Range(0,6).Select(i=>new long[]{177+i,10165048+i,1}).ToArray(),0u),
    _ => throw new InvalidDataException("Unknown original historical fixture")
};
Directory.CreateDirectory(dir);

var cfg=new AppConfig();CharStore.InitializeMySql(cfg);
var log=new FileLog(Path.Combine(dir,"collection-view-source-log"));
string root=Path.Combine(dir,"collection-view-source-world"),stateDir=Path.Combine(root,"state");Directory.CreateDirectory(stateDir);
var defaults=new ActivityControl(stateDir).Read();
var settings=defaults with {Revision=7,MasterEnabled=false,Events=defaults.Events.Select(e=>e with {Enabled=false}).ToArray()};
File.WriteAllText(Path.Combine(stateDir,"activities.json"),JsonSerializer.Serialize(settings));
var store=new CharStore(cfg,log,root);
const BindingFlags Hidden=BindingFlags.NonPublic|BindingFlags.Instance;
var commit=typeof(CharStore).GetMethod("CommitCharacterState",Hidden,null,[typeof(CharRow),typeof(string),typeof(int)],null)!;



// Reuse the three ordinary physical historical snapshots from
// QuestCompleteOracle variants 10, 11, 12, but do not invoke their completion.
// One isolated lab account and its single role, no item or quest action after setup.
const string owner="collection";
if(!store.CreateAccount(owner,"tcp-test-only"))throw new InvalidDataException("Source account");
var role=store.CreateCharacter(owner,"QuestTest",9,0,0)??throw new InvalidDataException("Source role");
var state=JsonNode.Parse(role.StateJson)!.AsObject();
state["tutorial_finished"]=true;
state["accepted_quests"]=JsonSerializer.SerializeToNode(new[]{quest});
state["completed_quests"]=JsonSerializer.SerializeToNode(new[]{predecessor});
state["inventory"]=JsonSerializer.SerializeToNode(inventory);
state["level"]=level;state["exp"]=CharStore.TotalExpForLevel(level);
state["skills"]=JsonSerializer.SerializeToNode(SkillBranches.Initial(0,level,9));
state["created"]=DateTimeOffset.UtcNow.AddDays(-40).ToUnixTimeSeconds();
state["last_public_town"]=JsonSerializer.SerializeToNode(new TownResume(39,0,582,177,5));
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
void RequireUnchanged(Physical before,Physical after)
{
    var a=OwnState(before);var b=OwnState(after);
    // Normal selection may initialize login housekeeping. No inventory,
    // quest facts, role progression, wallet, skill or other owned game data
    // may be changed by the observed UI.
    foreach(string key in new[]{"accepted_quests","completed_quests","inventory","inventory_locks","gold","level","exp","job","grow_type","skills","wisdom_map_ready","npc_quest_ready","epic_hunt_counts"})
        if(!JsonNode.DeepEquals(a[key],b[key]))throw new InvalidDataException("Ordinary collection display changed "+key);
    if(!before.Accounts.SequenceEqual(after.Accounts)||!before.Documents.SequenceEqual(after.Documents))throw new InvalidDataException("Collection display changed account/document state");
}
async Task Select(string label)
{
    using var client=await Open(owner,label);
    var before=Capture();
    var frames=await client.Exchange(4,[0,0]);
    var after=Capture();RequireUnchanged(before,after);
    if(!frames.Any(f=>f[0]==1&&Opcode(f)==4&&f[16]==1))throw new InvalidDataException("Original normal self select");
    var visible=frames.Where(f=>f[0]==0&&Opcode(f)==561).ToArray();
    if(visible.Length==0)throw new InvalidDataException("Original N561 absent");
    var chosen=visible.Last();
    var persisted=store.FindCharacter(role.Id)!;
    if(!CharStore.GetAcceptedQuests(persisted).SequenceEqual(new[]{quest})||
       !CharStore.GetCompletedQuests(persisted).Contains(predecessor)||
       !CharStore.TryQuestRemainingWire(persisted,quest,out uint remaining)||remaining!=expected)
        throw new InvalidDataException("Original collection objective view "+profile);
    var active=QuestCatalog.EffectiveAccepted(persisted,CharStore.GetAcceptedQuests(persisted));
    if(!chosen.AsSpan(16).SequenceEqual(Packets.ActiveQuestList(active,persisted)))throw new InvalidDataException("Original N561 exact payload");
    byte[] body=chosen[16..];
    if(body.Length!=10||BinaryPrimitives.ReadUInt32LittleEndian(body)!=1||
       BinaryPrimitives.ReadUInt16LittleEndian(body[4..])!=quest||
       BinaryPrimitives.ReadUInt32LittleEndian(body[6..])!=expected)throw new InvalidDataException("Original N561 historical row");
    cases.Add(new{Profile=profile,Quest=quest,Remaining=remaining,Label=label,Role=role.Id,Before=before,After=after,Frames=visible});
}
try{
    await Select("normal");
    await Select("reconnect");
}
finally{auth.Stop();stop.Cancel();listener.Stop();await authLoop;await gameLoop;}
if(cases.Count!=2||sessions.Count!=2)throw new InvalidDataException("Incomplete ordinary self collection display");
File.WriteAllBytes(output,JsonSerializer.SerializeToUtf8Bytes(new{SourceCommit=Pin,RustCommit=rust,Profile=profile,Quest=quest,Remaining=expected,Initial=initial,Settings=settings,Now=DateTimeOffset.UtcNow.ToUnixTimeSeconds(),Sessions=sessions,Cases=cases,Complete=true}));
Console.WriteLine($"CSHARP_COLLECTION_VIEW_PASS profile={profile} quest={quest} remaining={expected} C4=2 read-only-task-bag=true");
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
