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
if(options.Server!="127.0.0.1"||options.Port!=33360||options.UserID!="cn100_audit"||string.IsNullOrEmpty(options.Password)||!Regex.IsMatch(options.Database,"^dnf100_town_title_source_[0-9]+$"))throw new InvalidDataException("Dedicated loopback fixture required");
string output=Path.GetFullPath(args[0]),dir=Path.GetDirectoryName(output)!;
Directory.CreateDirectory(dir);
var cfg=new AppConfig();CharStore.InitializeMySql(cfg);
var log=new FileLog(Path.Combine(dir,"title-source-log"));
var store=new CharStore(cfg,log,Path.Combine(dir,"title-source-world"));
if(store.Counts()!=(0,0)||!store.CreateAccount("tcp_account","tcp-test-only"))throw new InvalidDataException("Source account required");
const BindingFlags Hidden=BindingFlags.NonPublic|BindingFlags.Instance;
var commit=typeof(CharStore).GetMethod("CommitCharacterState",Hidden,null,[typeof(CharRow),typeof(string),typeof(int)],null)!;
var roles=new List<CharRow>();
for(int slot=0;slot<6;slot++)
{
    var row=store.CreateCharacter("tcp_account",$"称号{slot:D2}",0,slot,0)??throw new InvalidDataException("Source original role creation");
    var state=JsonNode.Parse(row.StateJson)!.AsObject();state["tutorial_finished"]=true;state["accepted_quests"]=new JsonArray();state["completed_quests"]=new JsonArray();state["gold"]=0;state["inventory"]=new JsonArray();
    int level=slot==2?9:slot==4?100:10;state["level"]=level;state["exp"]=CharStore.TotalExpForLevel(level);state["accepted_quests"]=slot is 0 or 5?new JsonArray(6595):new JsonArray();state["completed_quests"]=slot==3?new JsonArray(6595):new JsonArray();if(slot==4)state["title_actions"]=new JsonObject{["6595"]=1};state.Remove("dungeon_reward_receipts");
    roles.Add((CharRow?)commit.Invoke(store,[store.FindCharacter(row.Id),state.ToJsonString(),level])??throw new InvalidDataException("Source ordinary fixture save"));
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
var game=new GameServer(cfg,store,log,pending);var config=game.Activities.Read();game.Activities.Update(config.Revision,false,config.Events.Select(e=>e with {Enabled=false}).ToArray());var gameLoop=game.RunAsync(listener,stop.Token);
var sessions=new List<object>();var cases=new List<object>();var claims=new List<object>();object? reset=null;
static ushort Opcode(byte[] f)=>BinaryPrimitives.ReadUInt16LittleEndian(f.AsSpan(1));
JsonNode State(Physical p,int id)=>JsonNode.Parse(JsonSerializer.Deserialize<CharRow>(p.Characters.Single(raw=>JsonSerializer.Deserialize<CharRow>(raw)!.Id==id))!.StateJson)!;
int Fact(Physical p,int id)=>State(p,id)["title_actions"]?["6595"]?.GetValue<int>()??0;
long Held(Physical p,int id)=>State(p,id)["inventory"]!.AsArray().Where(r=>r![1]!.GetValue<long>()==26704).Sum(r=>r![2]!.GetValue<long>());
void Sql(string statement){using var conn=new MySqlConnection(connection);conn.Open();using var cmd=new MySqlCommand(statement,conn);cmd.ExecuteNonQuery();}
async Task WaitBlocked(){using var conn=new MySqlConnection(connection);conn.Open();for(int i=0;i<150;i++){using var cmd=new MySqlCommand("SELECT COUNT(*) FROM information_schema.PROCESSLIST WHERE STATE='User sleep' AND DB=DATABASE()",conn);if(Convert.ToInt64(cmd.ExecuteScalar())>0)return;await Task.Delay(10);}throw new InvalidDataException("Actual source entry save delay not observed");}
async Task WaitOffline(int id){for(int i=0;i<300&&game.IsOnline(id);i++)await Task.Delay(20);if(game.IsOnline(id))throw new InvalidDataException("Source session still online");await Task.Delay(100);}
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
async Task TownGate(NativeClient c,int slot)
{
    var selected=await c.Exchange(4,BitConverter.GetBytes((ushort)slot));
    if(!selected.Any(f=>f[0]==1&&Opcode(f)==4&&f[16]==1))throw new InvalidDataException("Source role selection rejected "+slot);
    await c.Exchange(1715,[]);
    await c.Exchange(36,[38,0,0,0,1,194,1,234,0,5]);
    await c.Exchange(35,[194,1,74,1,2,0,0]);
    await c.Exchange(36,[38,0,0,0,2,44,1,250,0,5]);
}

var online=(System.Collections.Concurrent.ConcurrentDictionary<int,GameSession>)typeof(GameServer).GetField("_online",Hidden)!.GetValue(game)!;
var table=typeof(GameServer).GetField("_titleStays",Hidden)!.GetValue(game)!;
var tryGet=table.GetType().GetMethod("TryGetValue")!;
object? Stay(int slot){object?[] values=[online[roles[slot].Id],null];return (bool)tryGet.Invoke(table,values)!?values[1]:null;}
void Age(int slot,long elapsed)
{
    var stay=Stay(slot)??throw new InvalidDataException("Source actual dispatch timer absent");
    stay.GetType().GetProperty("Start")!.SetValue(stay,Environment.TickCount64-elapsed);
}
async Task Probe(NativeClient c,string name,int slot,long? elapsed,int beforeExpected,int afterExpected,ushort[] expected,bool fault=false)
{
    if(elapsed.HasValue)Age(slot,elapsed.Value);
    var before=Capture();if(Fact(before,roles[slot].Id)!=beforeExpected)throw new InvalidDataException("unexpected source title before "+name);
    if(fault)Sql("CREATE TRIGGER title_fault BEFORE UPDATE ON cn100_characters FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='actual title persistence failure'");
    var frames=await c.Exchange(469,[]);var after=Capture();
    if(fault)Sql("DROP TRIGGER title_fault");
    var actual=frames.Where(f=>Opcode(f) is 561 or 488).ToArray();
    if(Fact(after,roles[slot].Id)!=afterExpected||!actual.Select(Opcode).SequenceEqual(expected))throw new InvalidDataException("Source title boundary "+name+" packets="+string.Join(",",actual.Select(Opcode)));
    cases.Add(new{Name=name,Slot=slot,Elapsed=elapsed,Role=roles[slot].Id,Before=before,After=after,Frames=actual,Fault=fault});
}
async Task Claim(NativeClient c,string name,int slot,ushort op,bool ok,bool fault=false)
{
    int id=roles[slot].Id;var before=Capture();if(fault)Sql("CREATE TRIGGER title_fault BEFORE UPDATE ON cn100_characters FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='actual title claim failure'");
    var body=new byte[]{0,0,195,25,0,0};var frames=await c.Exchange(op,body);var after=Capture();if(fault)Sql("DROP TRIGGER title_fault");
    var ack=frames.Single(f=>f[0]==1&&Opcode(f)==op);
    if(ack[16]!=(ok?1:0)||Held(after,id)-Held(before,id)!=(op==34&&ok?1:0))throw new InvalidDataException("Source claim boundary "+name);
    claims.Add(new{Name=name,Slot=slot,Role=id,Opcode=op,Ok=ok,Fault=fault,Before=before,After=after,Frames=frames.Where(f=>Opcode(f) is 31 or 34 or 14 or 561 or 342 or 21 or 345).ToArray()});
}
try
{
    using var c=await Open("tcp_account","initial");
    await TownGate(c,0);
    await Claim(c,"premature",0,34,false);
    await Probe(c,"below",0,17_900_000,0,0,[]);
    await Probe(c,"save-fail",0,18_000_000,0,0,[],true);
    await Probe(c,"retry",0,null,0,1,[561,488]);
    await Probe(c,"duplicate",0,null,1,1,[]);
    await Claim(c,"claim-save-fail",0,34,false,true);
    await Claim(c,"claim",0,34,true);
    await Claim(c,"claim-duplicate",0,34,false);
    await c.Exchange(7,[]);
    await TownGate(c,1);
    await Probe(c,"other-role-fresh",1,17_900_000,0,0,[]);
    await c.Exchange(16,[3,0,0,0,0]);
    if(Stay(1)!=null)throw new InvalidDataException("Source town exit retained timer");
    await c.Exchange(37,[]);await c.Exchange(42,[]);
    if(Stay(1)==null)throw new InvalidDataException("Source town return did not restart timer");
    await Probe(c,"return-fresh",1,null,0,0,[]);
    await Probe(c,"no-accepted",1,18_000_000,0,1,[488]);
    await Claim(c,"accept-earned",1,31,true);await Claim(c,"claim-earned",1,34,true);
    await c.Exchange(7,[]);
    await TownGate(c,2);if(Stay(2)!=null)throw new InvalidDataException("Source level nine timer");
    await Probe(c,"low-level",2,null,0,0,[]);await Claim(c,"low-level-accept",2,31,false);
    await c.Exchange(7,[]);
    await TownGate(c,3);await Probe(c,"completed",3,18_000_000,0,0,[]);await Claim(c,"completed-accept",3,31,false);
    await c.Exchange(7,[]);
    await TownGate(c,4);await Probe(c,"already-earned",4,18_000_000,1,1,[]);await Claim(c,"cap-accept",4,31,true);await Claim(c,"cap-claim",4,34,true);
    await c.Exchange(7,[]);
    await TownGate(c,5);await Probe(c,"before-disconnect",5,17_900_000,0,0,[]);
    c.Dispose();await WaitOffline(roles[5].Id);
    using var retry=await Open("tcp_account","retry");
    await TownGate(retry,5);await Probe(retry,"reconnect-fresh",5,null,0,0,[]);
    Age(5,18_000_000);var before=Capture();int id=roles[5].Id;
    string old="CAST(JSON_EXTRACT(JSON_UNQUOTE(JSON_EXTRACT(OLD.snapshot_json,'$.StateJson')),'$.title_actions.\"6595\"') AS CHAR)";
    string next="CAST(JSON_EXTRACT(JSON_UNQUOTE(JSON_EXTRACT(NEW.snapshot_json,'$.StateJson')),'$.title_actions.\"6595\"') AS CHAR)";
    Sql($"CREATE TRIGGER title_delay BEFORE UPDATE ON cn100_characters FOR EACH ROW BEGIN IF NEW.character_id={id} AND NOT ({next}<=>{old}) THEN DO SLEEP(2); END IF; END");
    using(var token=new CancellationTokenSource(TimeSpan.FromSeconds(20))){await retry.Send(469,[],token.Token);await WaitBlocked();retry.Client.Client.LingerState=new LingerOption(true,0);retry.Dispose();await WaitOffline(id);}
    Sql("DROP TRIGGER title_delay");var after=Capture();
    if(Fact(before,id)!=0||Fact(after,id)!=1)throw new InvalidDataException("Source title fact lost on send failure");
    var logs=File.ReadAllText(Path.Combine(dir,"title-source-log","log","server.log"));
    if(!logs.Contains("native-send-disconnected opcode=561 account=tcp_account"))throw new InvalidDataException("Source N561 RST not observed");
    using var last=await Open("tcp_account","last");await TownGate(last,5);await Probe(last,"after-rst",5,18_000_000,1,1,[]);
    reset=new{Before=before,After=after,Role=id,Blocked=true};await last.Exchange(7,[]);
}
finally{auth.Stop();stop.Cancel();listener.Stop();await authLoop;await gameLoop;}
if(cases.Count!=13||claims.Count!=10||sessions.Count!=3||reset==null)throw new InvalidDataException("Incomplete original title fixture "+cases.Count+"/"+claims.Count);
File.WriteAllBytes(output,JsonSerializer.SerializeToUtf8Bytes(new{SourceCommit=Pin,RustCommit=rust,Initial=initial,Sessions=sessions,Cases=cases,Claims=claims,Reset=reset,Complete=true}));
Console.WriteLine($"CSHARP_TOWN_TITLE_SOURCE_PASS cases={cases.Count} claims={claims.Count} reset=1 SQL=actual TCP=actual source={Pin} rust={rust}");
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
