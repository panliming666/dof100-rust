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
if(options.Server!="127.0.0.1"||options.Port!=33360||options.UserID!="cn100_audit"||string.IsNullOrEmpty(options.Password)||!Regex.IsMatch(options.Database,"^dnf100_adventure_day_source_[0-9]+$"))throw new InvalidDataException("Dedicated loopback fixture required");
string output=Path.GetFullPath(args[0]),dir=Path.GetDirectoryName(output)!;
Directory.CreateDirectory(dir);

var cfg=new AppConfig();CharStore.InitializeMySql(cfg);
var log=new FileLog(Path.Combine(dir,"adventure-day-source-log"));
string root=Path.Combine(dir,"adventure-day-source-world"),stateDir=Path.Combine(root,"state");Directory.CreateDirectory(stateDir);
var defaults=new ActivityControl(stateDir).Read();
var settings=defaults with {Revision=7,MasterEnabled=false,Events=defaults.Events.Select(e=>e with {Enabled=false}).ToArray()};
File.WriteAllText(Path.Combine(stateDir,"activities.json"),JsonSerializer.Serialize(settings));
var store=new CharStore(cfg,log,root);
const BindingFlags Hidden=BindingFlags.NonPublic|BindingFlags.Instance;
var commit=typeof(CharStore).GetMethod("CommitCharacterState",Hidden,null,[typeof(CharRow),typeof(string),typeof(int)],null)!;
int day=(int)typeof(GameServer).GetMethod("FestivalDay",BindingFlags.Static|BindingFlags.NonPublic)!.Invoke(null,[DateTimeOffset.UtcNow])!;int week=(day-3)/7;
var roles=new Dictionary<string,List<CharRow>>();
foreach(var entry in new[]{("daily",new[]{17}),("week",new[]{17}),("peer",new[]{17,18}),("faultlogin",new[]{17}),("faultchallenge",new[]{17}),("faultarad",new[]{17}),("reset",new[]{17}),("favor",new[]{17})})
{
    string owner=entry.Item1;if(!store.CreateAccount(owner,"tcp-test-only"))throw new InvalidDataException("Source account");
    var rows=roles[owner]=new List<CharRow>();
    for(int slot=0;slot<entry.Item2.Length;slot++)
    {
        int level=entry.Item2[slot];var row=store.CreateCharacter(owner,$"周签{roles.Count:D2}{slot:D2}",0,slot,0)??throw new InvalidDataException("Source role "+owner+"/"+slot);
        var state=JsonNode.Parse(row.StateJson)!.AsObject();state["tutorial_finished"]=true;state["accepted_quests"]=new JsonArray();state["completed_quests"]=new JsonArray();state["gold"]=0;state["inventory"]=new JsonArray();state["level"]=level;state["exp"]=CharStore.TotalExpForLevel(level);state["created"]=DateTimeOffset.UtcNow.AddDays(-40).ToUnixTimeSeconds();if(owner=="favor")
        {
            JsonObject Record(int points,int date,int sent,JsonNode? colors=null)=>new(){["points"]=points,["day"]=date,["sent"]=sent,["colors"]=colors};
            state["npc_favor_cn"]=new JsonObject{
                ["78"]=Record(110000,day-1,5,new JsonArray(47,0,2,1)),
                ["1"]=Record(0,day,4),
                ["100000051"]=Record(70000,day+1,3,new JsonArray(0,0,0,47)),
                ["2"]=null,["11"]=Record(50001,day,0),
                ["56"]=Record(1,day,1),["01"]=Record(1,day,1),
                ["12"]=Record(1,day,-1),["17"]=Record(1,day,6),
                ["18"]=Record(1,-1,0),["19"]=Record(-1,day,0),
                ["26"]=Record(1,day,1,new JsonArray(0,0,0,48)),
                ["27"]=Record(1,day,1,new JsonArray(0,0,0)),
                ["28"]=new JsonObject{["points"]="1",["day"]=day,["sent"]=1},
                ["29"]=new JsonArray(1),["2147483648"]=null,
            };
        }
        rows.Add((CharRow?)commit.Invoke(store,[store.FindCharacter(row.Id),state.ToJsonString(),level])??throw new InvalidDataException("Source role save"));
    }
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

var pending=new AuthPending();var auth=new AuthHttpHost(store,log,pending);
using var stop=new CancellationTokenSource();var authLoop=auth.RunAsync(stop.Token);
var listener=new TcpListener(IPAddress.Loopback,0);listener.Start();
var game=new GameServer(cfg,store,log,pending);var gameLoop=game.RunAsync(listener,stop.Token);
var sessions=new List<object>();var cases=new List<object>();object? reset=null;object? peer=null;object? favor=null;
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

byte[][] Scope(byte[][] frames)=>frames.Where(f=>f[0]==0&&Opcode(f) is 402 or 733 or 1763 or 1765 or 1331 or 707 or 708 or 1878 or 1879 or 1880 or 1882 or 1881 or 1883 or 1884 or 1970 or 1969 || f[0]==0&&Opcode(f)==13&&f[16]==44).ToArray();
async Task<byte[]> Select(NativeClient c,int slot){var frames=await c.Exchange(4,BitConverter.GetBytes((ushort)slot));if(!frames.Any(f=>f[0]==1&&Opcode(f)==4&&f[16]==1))throw new InvalidDataException("Source selection");return frames.Single(f=>f[0]==0&&Opcode(f)==733);}
var online=(System.Collections.Concurrent.ConcurrentDictionary<int,GameSession>)typeof(GameServer).GetField("_online",Hidden)!.GetValue(game)!;
var readAdventure=typeof(CharStore).GetMethod("AdventureData",Hidden)!;
var saveAdventure=typeof(CharStore).GetMethod("SaveAdventureData",Hidden)!;
JsonNode Account(Physical p,string owner)=>JsonNode.Parse(p.Globals)!["AdventureAccounts"]![owner]!;
int Login(Physical p,string owner)=>Account(p,owner)["LoginDay"]!.GetValue<int>();
void Age(string owner,int age)
{
    object old=readAdventure.Invoke(store,[owner])!;
    var a=JsonSerializer.SerializeToNode(old,old.GetType())!.AsObject();
    int prior=day-age,ordinal=prior-719162;
    a["LoginDay"]=prior;a["LoginDays"]=1;
    var date=DateOnly.FromDayNumber(prior);a["CapsuleWeek"]=(date.DayNumber-new DateOnly(2018,2,22).DayNumber)/7;a["Month"]=date.Year*100+date.Month;
    var arad=JsonNode.Parse(a["AradState"]!.GetValue<string>())!;
    arad["Campaign"]!["Day"]=ordinal;arad["Campaign"]!["Week"]=ordinal/7;arad["Gabriel"]!["Day"]=prior;
    a["AradState"]=arad.ToJsonString();
    var ledger=JsonNode.Parse(a["ChallengeState"]!.GetValue<string>())!.AsObject();
    ledger["DailyDay"]=prior;ledger["DailyStreak"]=1;
    foreach(int id in new[]{95,105,106,107})ledger["Counts"]![id.ToString()]=1;
    a["ChallengeState"]=ledger.ToJsonString();
    saveAdventure.Invoke(store,[owner,JsonSerializer.Deserialize(a.ToJsonString(),old.GetType())!]);
    foreach(var role in roles[owner])
    {
        var s=online[role.Id];s.AdventureDay=prior;s.ChallengeRows=store.AdventureChallenges(owner,false);
    }
}
string PathExpr(string owner,string key,string side)=>$"JSON_EXTRACT({side}.globals_json,'$.AdventureAccounts.{owner}.{key}')";
void Trigger(string owner,string stage,bool delay=false)
{
    string old,newValue;
    if(stage=="login"){old=PathExpr(owner,"LoginDay","OLD");newValue=PathExpr(owner,"LoginDay","NEW");}
    else
    {
        string field=stage=="challenge"?"ChallengeState":"AradState", path=stage=="challenge"?"$.Counts.\"95\"":"$.Campaign.Day";
        old=$"JSON_EXTRACT(JSON_UNQUOTE({PathExpr(owner,field,"OLD")}),'{path}')";
        newValue=$"JSON_EXTRACT(JSON_UNQUOTE({PathExpr(owner,field,"NEW")}),'{path}')";
    }
    Sql($"CREATE TRIGGER adventure_day_fault BEFORE UPDATE ON cn100_world FOR EACH ROW BEGIN IF NOT ({newValue}<=>{old}) THEN "+(delay?"DO SLEEP(2);":"SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='actual adventure day save failure';")+" END IF; END");
}
async Task WaitBlocked(){using var conn=new MySqlConnection(connection);conn.Open();for(int i=0;i<150;i++){using var cmd=new MySqlCommand("SELECT COUNT(*) FROM information_schema.PROCESSLIST WHERE STATE='User sleep' AND DB=DATABASE()",conn);if(Convert.ToInt64(cmd.ExecuteScalar())>0)return;await Task.Delay(10);}throw new InvalidDataException("Actual Adventure day save delay not observed");}
async Task WaitOffline(int id){for(int i=0;i<400;i++){if(!online.ContainsKey(id))return;await Task.Delay(10);}throw new InvalidDataException("Original role still online");}
async Task Run(NativeClient c,string owner,string stage="")
{
    var before=Capture();if(stage!="")Trigger(owner,stage);
    byte[][] frames;
    if(stage=="")frames=Scope(await c.Exchange(469,[]));
    else
    {
        using var token=new CancellationTokenSource(TimeSpan.FromSeconds(20));await c.Send(469,[],token.Token);
        var all=new List<byte[]>();try{while(true)all.Add(await c.Read(token.Token));}catch(EndOfStreamException){}catch(IOException){}
        frames=Scope(all.ToArray());await WaitOffline(roles[owner][0].Id);Sql("DROP TRIGGER adventure_day_fault");
    }
    var after=Capture();if(frames.Length==0||Opcode(frames[0])!=402)throw new InvalidDataException("Original C469 missing");
    if(stage=="login"&&Login(after,owner)!=Login(before,owner))throw new InvalidDataException("Source rejected login save written");
    if(stage!="login"&&Login(after,owner)!=day)throw new InvalidDataException("Source login prefix missing");
    if(stage==""&&!frames.Any(f=>Opcode(f)==1969))throw new InvalidDataException("Source full Arad overview missing");
    cases.Add(new{Account=owner,Stage=stage,Before=before,After=after,Frames=frames});
}
var clients=new Dictionary<string,NativeClient>();
byte[]? favorEntry=null;
Physical? initial=null;
try
{
    foreach(var owner in roles.Keys)
    {
        var c=await Open(owner,owner);clients[owner]=c;var entry=await Select(c,0);if(owner=="favor")favorEntry=entry;
        if(owner=="peer"){var b=await Open(owner,"peer1");clients["peer1"]=b;await Select(b,1);await c.Probe();}
    }
    using var barrier=await Open("daily","barrier");await barrier.Probe();
    var gate=(SemaphoreSlim)typeof(GameServer).GetField("_testCommandGate",Hidden)!.GetValue(game)!;
    await gate.WaitAsync();
    try{foreach(var owner in roles.Keys)Age(owner,owner=="daily"?1:7);initial=Capture();}
    finally{gate.Release();}
    await Run(clients["daily"],"daily");
    await Run(clients["week"],"week");
    var beforePeer=Capture();await Run(clients["peer"],"peer");
    var secondary=Scope(await clients["peer1"].Probe());if(!secondary.Any(f=>Opcode(f)==1331)||secondary.Any(f=>Opcode(f)==733||Opcode(f)==707))throw new InvalidDataException("Source peer private profile update");
    peer=new{Account="peer",Before=beforePeer,After=Capture(),Frames=secondary};
    await Run(clients["favor"],"favor");
    var fc=clients["favor"];await fc.Exchange(7,[]);var reselection=await Select(fc,0);
    favor=new{Entry=favorEntry,Reselect=reselection};
    await Run(clients["faultlogin"],"faultlogin","login");
    await Run(clients["faultchallenge"],"faultchallenge","challenge");
    await Run(clients["faultarad"],"faultarad","arad");
    var c0=clients["reset"];var before=Capture();Trigger("reset","login",true);
    using(var token=new CancellationTokenSource(TimeSpan.FromSeconds(20)))
    {
        await c0.Send(469,[],token.Token);var notice=await c0.Read(token.Token);if(Opcode(notice)!=402)throw new InvalidDataException("Source pre-save C469 N402");
        await WaitBlocked();c0.Client.Client.LingerState=new LingerOption(true,0);c0.Dispose();await Task.Delay(2500);await WaitOffline(roles["reset"][0].Id);
        Sql("DROP TRIGGER adventure_day_fault");var after=Capture();
        if(Login(after,"reset")!=day)throw new InvalidDataException("Source RST login commit lost");
        var logs=File.ReadAllText(Path.Combine(dir,"adventure-day-source-log","log","server.log"));if(!logs.Contains("native-send-disconnected opcode=733 account=reset"))throw new InvalidDataException("Source real N733 RST missing");
        using var back=await Open("reset","reset-reconnect");await Select(back,0);var reconnect=Capture();await back.Exchange(7,[]);
        reset=new{Account="reset",Before=before,After=after,Reconnect=reconnect,Blocked=true,Notice=notice};
    }
}
finally{foreach(var c in clients.Values)c.Dispose();auth.Stop();stop.Cancel();listener.Stop();await authLoop;await gameLoop;}
if(cases.Count!=7||initial==null||peer==null||reset==null||favor==null)throw new InvalidDataException("Incomplete adventure day fixture");
File.WriteAllBytes(output,JsonSerializer.SerializeToUtf8Bytes(new{SourceCommit=Pin,RustCommit=rust,Initial=initial,Settings=settings,Now=DateTimeOffset.UtcNow.ToUnixTimeSeconds(),Day=day,Week=week,Sessions=sessions,Cases=cases,Peer=peer,Reset=reset,Favor=favor,Complete=true}));
Console.WriteLine("CSHARP_ADVENTURE_DAY_SOURCE_PASS cases=7 peer=1 reset=1 favor=1 SQL=actual TCP=actual");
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
