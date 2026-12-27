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
if(options.Server!="127.0.0.1"||options.Port!=33360||options.UserID!="cn100_audit"||string.IsNullOrEmpty(options.Password)||!Regex.IsMatch(options.Database,"^dnf100_town_title_fault_source_[0-9]+$"))throw new InvalidDataException("Dedicated loopback fixture required");
string output=Path.GetFullPath(args[0]),dir=Path.GetDirectoryName(output)!;
Directory.CreateDirectory(dir);
var cfg=new AppConfig();CharStore.InitializeMySql(cfg);
var log=new FileLog(Path.Combine(dir,"title-fault-source-log"));
var store=new CharStore(cfg,log,Path.Combine(dir,"title-fault-source-world"));
if(store.Counts()!=(0,0)||!store.CreateAccount("tcp_account","tcp-test-only"))throw new InvalidDataException("Source account required");
const BindingFlags Hidden=BindingFlags.NonPublic|BindingFlags.Instance;
var commit=typeof(CharStore).GetMethod("CommitCharacterState",Hidden,null,[typeof(CharRow),typeof(string),typeof(int)],null)!;
var roles=new List<CharRow>();
for(int slot=0;slot<11;slot++)
{
    var row=store.CreateCharacter("tcp_account",$"称号{slot:D2}",0,slot,0)??throw new InvalidDataException("Source original role creation");
    var state=JsonNode.Parse(row.StateJson)!.AsObject();state["tutorial_finished"]=true;state["accepted_quests"]=new JsonArray();state["completed_quests"]=new JsonArray();state["gold"]=0;state["inventory"]=new JsonArray();
    int level=10;state["level"]=level;state["exp"]=CharStore.TotalExpForLevel(level);state["accepted_quests"]=slot is 0 or 1 or 3 or 4 or 5 or 6 or 7 or 10?new JsonArray(6595):new JsonArray();state["completed_quests"]=new JsonArray();if(slot is >=3 and <=7 or 10)state["title_actions"]=new JsonObject{["6595"]=1};state.Remove("dungeon_reward_receipts");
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
var game=new GameServer(cfg,store,log,pending,handoff:new ChannelHandoff(log));var config=game.Activities.Read();game.Activities.Update(config.Revision,false,config.Events.Select(e=>e with {Enabled=false}).ToArray());var gameLoop=game.RunAsync(listener,stop.Token);
var sessions=new List<object>();var cases=new List<object>();var resets=new List<object>();var boundaries=new List<object>();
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

async Task Case(NativeClient c,string name,int slot,ushort op,byte[] body,int factDelta,int heldDelta)
{
    var before=Capture();var frames=await c.Exchange(op,body);var after=Capture();int id=roles[slot].Id;
    if(Fact(after,id)-Fact(before,id)!=factDelta||Held(after,id)-Held(before,id)!=heldDelta)throw new InvalidDataException("Source boundary "+name);
    var scope=frames.Where(f=>Opcode(f) is 561 or 488 or 34 or 14 or 342 or 21).ToArray();
    cases.Add(new{Name=name,Role=id,Slot=slot,Before=before,After=after,Opcode=op,Body=body,Frames=scope});
}
async Task<NativeClient> Handoff(NativeClient original)
{
    using var token=new CancellationTokenSource(TimeSpan.FromSeconds(20));
    await original.Send(3,[1],token.Token);var ack=await original.Read(token.Token);
    if(ack[0]!=1||Opcode(ack)!=3||ack[16]!=1)throw new InvalidDataException("Original handoff ACK");
    byte[] end=new byte[1];if(await original.Client.GetStream().ReadAsync(end,token.Token)!=0)throw new InvalidDataException("Old socket did not retire");
    original.Dispose();
    var c=new NativeClient();await c.Client.ConnectAsync((IPEndPoint)listener.LocalEndpoint);
    var welcome=await c.Read(token.Token);if(welcome[0]!=1||Opcode(welcome)!=1)throw new InvalidDataException("Handoff welcome");
    byte[] report=new byte[31];BinaryPrimitives.WriteInt32LittleEndian(report.AsSpan(15),12);Encoding.ASCII.GetBytes("aabbccddee10").CopyTo(report,19);
    var frames=await c.Exchange(2,report);if(!frames.Any(f=>f[0]==1&&Opcode(f)==2&&f[16]==1))throw new InvalidDataException("Original handoff C2");
    return c;
}
async Task Reset(NativeClient c,int slot,ushort op,byte[] body,string field,ushort first)
{
    int id=roles[slot].Id;var before=Capture();
    string old=$"CAST(JSON_EXTRACT(JSON_UNQUOTE(JSON_EXTRACT(OLD.snapshot_json,'$.StateJson')),'{field}') AS CHAR)";
    string next=$"CAST(JSON_EXTRACT(JSON_UNQUOTE(JSON_EXTRACT(NEW.snapshot_json,'$.StateJson')),'{field}') AS CHAR)";
    Sql($"CREATE TRIGGER title_delay BEFORE UPDATE ON cn100_characters FOR EACH ROW BEGIN IF NEW.character_id={id} AND NOT ({next}<=>{old}) THEN DO SLEEP(2); END IF; END");
    using(var token=new CancellationTokenSource(TimeSpan.FromSeconds(20))){await c.Send(op,body,token.Token);await WaitBlocked();c.Client.Client.LingerState=new LingerOption(true,0);c.Dispose();await WaitOffline(id);}
    Sql("DROP TRIGGER title_delay");var after=Capture();
    if(op==469?Fact(after,id)!=1:Held(after,id)!=Held(before,id)+1)throw new InvalidDataException("Source retained asset/fact failed");
    var logs=File.ReadAllText(Path.Combine(dir,"title-fault-source-log","log","server.log"));
    if(!logs.Contains($"native-send-disconnected opcode={first} account=tcp_account"))throw new InvalidDataException("Source actual RST missing "+first);
    resets.Add(new{Slot=slot,Role=id,Opcode=op,Body=body,Field=field,First=first,Before=before,After=after,Blocked=true});
}
try
{
    byte[] claim=[0,0,195,25,0,0];
    using var c=await Open("tcp_account","handoff-start");await TownGate(c,8);
    Age(8,17_900_000);await Case(c,"pre-handoff",8,469,[],0,0);
    using var moved=await Handoff(c);await TownGate(moved,8);
    await Case(moved,"post-handoff-fresh",8,469,[],0,0);
    Age(8,18_000_000);await Case(moved,"post-handoff-earned",8,469,[],1,0);
    await moved.Exchange(7,[]);await TownGate(moved,9);
    Age(9,18_000_000);await Reset(moved,9,469,[],"$.title_actions",488);
    using var second=await Open("tcp_account","claim-rst");
    await TownGate(second,10);await Reset(second,10,34,claim,"$.completed_quests",14);
    using var third=await Open("tcp_account","after-rst");await TownGate(third,9);Age(9,18_000_000);
    await Case(third,"rst-no-notice-repeat",9,469,[],0,0);await third.Exchange(7,[]);
    await TownGate(third,10);await Case(third,"rst-claim-repeat",10,34,claim,0,0);await third.Exchange(7,[]);
    third.Dispose();await WaitOffline(roles[10].Id);
    var dispatch=typeof(GameServer).GetMethod("DispatchAsync",Hidden)!;
    var unregister=typeof(GameServer).GetMethod("UnregisterOnline",Hidden)!;
    for(int slot=0;slot<8;slot++)
    {
        bool title=slot<3;int fail=slot==0?0:slot==1?1:slot==2?0:slot-3;
        using var stream=new FaultStream();
        var s=new GameSession{Authed=true,Account="tcp_account",Roster=store.ListCharacters("tcp_account"),Phase="Roster",Stream=stream,GamePort=10019,Perks=SoloPerks.Legacy,IsLoopback=true};
        await(Task)dispatch.Invoke(game,[stream,s,"title-fault-setup",(ushort)4,BitConverter.GetBytes((ushort)slot)])!;
        if(title)Age(slot,18_000_000);
        var before=Capture();stream.Reset(fail,title);bool thrown=false;
        ushort op=(ushort)(title?469:34);byte[] body=title?[]:claim;
        try{await(Task)dispatch.Invoke(game,[stream,s,"title-fault-boundary",op,body])!;}
        catch(IOException){thrown=true;}
        var after=Capture();int id=roles[slot].Id;
        if(!thrown||!s.TransportFailed||stream.FailedFrame==null||stream.Successful.Count!=fail)throw new InvalidDataException("Source exact title/claim failure prefix "+slot);
        if(title?Fact(before,id)!=0||Fact(after,id)!=1:Held(after,id)!=Held(before,id)+1)throw new InvalidDataException("Source lost durable title/claim "+slot);
        boundaries.Add(new{Slot=slot,Role=id,Kind=title?"title":"claim",Index=fail,Opcode=op,Body=body,Before=before,After=after,Frames=stream.Successful.ToArray(),FailedFrame=stream.FailedFrame});
        unregister.Invoke(game,[s]);
    }
    using var done=await Open("tcp_account","boundary-reconnect");
    for(int slot=0;slot<8;slot++)
    {
        await TownGate(done,slot);
        if(slot<3){Age(slot,18_000_000);await Case(done,$"boundary-reconnect-{slot}",slot,469,[],0,0);}
        else await Case(done,$"boundary-reconnect-{slot}",slot,34,claim,0,0);
        await done.Exchange(7,[]);
    }
}
finally{auth.Stop();stop.Cancel();listener.Stop();await authLoop;await gameLoop;}
if(cases.Count!=13||resets.Count!=2||boundaries.Count!=8||sessions.Count!=4)throw new InvalidDataException("Incomplete source fault fixture "+cases.Count+"/"+resets.Count+"/"+boundaries.Count+"/"+sessions.Count);
File.WriteAllBytes(output,JsonSerializer.SerializeToUtf8Bytes(new{SourceCommit=Pin,RustCommit=rust,Initial=initial,Sessions=sessions,Cases=cases,Resets=resets,Boundaries=boundaries,Complete=true}));
Console.WriteLine($"CSHARP_TOWN_TITLE_FAULT_SOURCE_PASS cases={cases.Count} boundaries={boundaries.Count} resets={resets.Count} SQL=actual TCP=actual source={Pin} rust={rust}");
sealed class FaultStream:MemoryStream
{
    int fail=-1,at;bool title;
    public byte[]? FailedFrame{get;private set;}
    public List<byte[]> Successful{get;}=new();
    public void Reset(int index,bool isTitle){fail=index;title=isTitle;at=0;Successful.Clear();SetLength(0);Position=0;}
    public override ValueTask WriteAsync(ReadOnlyMemory<byte> buffer,CancellationToken token=default)
    {
        var frame=buffer.ToArray();var op=BinaryPrimitives.ReadUInt16LittleEndian(frame.AsSpan(1));
        if(fail>=0&&(title?op is 561 or 488:op is 14 or 34 or 561 or 342 or 21))
        {
            if(at++==fail){FailedFrame=frame;throw new IOException("exact title publication boundary");}
            Successful.Add(frame);
        }
        return base.WriteAsync(buffer,token);
    }
}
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
