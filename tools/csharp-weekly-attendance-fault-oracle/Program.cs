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
if(options.Server!="127.0.0.1"||options.Port!=33360||options.UserID!="cn100_audit"||string.IsNullOrEmpty(options.Password)||!Regex.IsMatch(options.Database,"^dnf100_weekly_attendance_fault_source_[0-9]+$"))throw new InvalidDataException("Dedicated loopback fixture required");
string output=Path.GetFullPath(args[0]),dir=Path.GetDirectoryName(output)!;
Directory.CreateDirectory(dir);

var cfg=new AppConfig();CharStore.InitializeMySql(cfg);
var log=new FileLog(Path.Combine(dir,"week-fault-source-log"));
string root=Path.Combine(dir,"week-fault-source-world"),stateDir=Path.Combine(root,"state");Directory.CreateDirectory(stateDir);
var defaults=new ActivityControl(stateDir).Read();
var settings=defaults with {Revision=7,MasterEnabled=true,Events=defaults.Events.Select(e=>e with {Enabled=e.Id==2208,StartUtc=e.Id==2208?DateTimeOffset.UtcNow.AddDays(-14).ToOffset(TimeSpan.FromHours(8)):null,EndUtc=e.Id==2208?DateTimeOffset.UtcNow.AddDays(-7):null}).ToArray()};
File.WriteAllText(Path.Combine(stateDir,"activities.json"),JsonSerializer.Serialize(settings));
var store=new CharStore(cfg,log,root);
const BindingFlags Hidden=BindingFlags.NonPublic|BindingFlags.Instance;
var commit=typeof(CharStore).GetMethod("CommitCharacterState",Hidden,null,[typeof(CharRow),typeof(string),typeof(int)],null)!;
var roles=new Dictionary<string,List<CharRow>>();
foreach(var entry in new[]{("faulta",new[]{17}),("faultb",new[]{17}),("reset",new[]{17}),("cached",new[]{17,18})})
{
    string owner=entry.Item1;if(!store.CreateAccount(owner,"tcp-test-only"))throw new InvalidDataException("Source account");
    var rows=roles[owner]=new List<CharRow>();
    for(int slot=0;slot<entry.Item2.Length;slot++)
    {
        int level=entry.Item2[slot];var row=store.CreateCharacter(owner,$"周签{roles.Count:D2}{slot:D2}",0,slot,0)??throw new InvalidDataException("Source role "+owner+"/"+slot);
        var state=JsonNode.Parse(row.StateJson)!.AsObject();state["tutorial_finished"]=true;state["accepted_quests"]=new JsonArray();state["completed_quests"]=new JsonArray();state["gold"]=0;state["inventory"]=new JsonArray();state["level"]=level;state["exp"]=CharStore.TotalExpForLevel(level);rows.Add((CharRow?)commit.Invoke(store,[store.FindCharacter(row.Id),state.ToJsonString(),level])??throw new InvalidDataException("Source role save"));
    }
}
int day=(int)typeof(GameServer).GetMethod("FestivalDay",BindingFlags.Static|BindingFlags.NonPublic)!.Invoke(null,[DateTimeOffset.UtcNow])!;int week=(day-3)/7;
var auctionType=typeof(GameServer).GetNestedType("AuctionState",BindingFlags.NonPublic)!;
var festivalType=typeof(GameServer).GetNestedType("Festival",BindingFlags.NonPublic)!;
var auction=JsonSerializer.SerializeToNode(Activator.CreateInstance(auctionType,true),auctionType)!.AsObject();
foreach(var entry in roles)
{
    string owner=entry.Key;var f=JsonSerializer.SerializeToNode(Activator.CreateInstance(festivalType,true),festivalType)!.AsObject();
    var card=f["Weekly03"]!;
    if(owner=="cached")
    {
      card["First"]=week-4;card["Week"]=week;card["Stamps"]=3;card["Signed"]=true;card["Proper"]=20;card["Recipients"]=new JsonArray(0,0,entry.Value[1].Id,0,0,0,0);
    }
    auction["Festivals"]![owner]=f;
}
store.ReadNativeDocument("auction-mailbox");store.SaveNativeDocument("auction-mailbox",JsonSerializer.SerializeToUtf8Bytes(JsonSerializer.Deserialize(auction.ToJsonString(),auctionType),auctionType));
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

var initial=Capture();var pending=new AuthPending();var auth=new AuthHttpHost(store,log,pending);
using var stop=new CancellationTokenSource();var authLoop=auth.RunAsync(stop.Token);
var listener=new TcpListener(IPAddress.Loopback,0);listener.Start();
var game=new GameServer(cfg,store,log,pending);var gameLoop=game.RunAsync(listener,stop.Token);
var sessions=new List<object>();var cases=new List<object>();var boundaries=new List<object>();object? reset=null;object? cachedRule=null;
static ushort Opcode(byte[] f)=>BinaryPrimitives.ReadUInt16LittleEndian(f.AsSpan(1));
JsonNode Card(Physical p,string owner)=>JsonNode.Parse(p.Documents.Single(d=>d.Key=="auction-mailbox").Raw)!["Festivals"]![owner]!["Weekly03"]!;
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

byte[][] Scope(byte[][] frames)
{
    var page=Array.FindIndex(frames,f=>f[0]==0&&Opcode(f)==1084);
    if(page<0)return [];
    var selected=new List<byte[]>{frames[page]};
    if(page+1<frames.Length&&frames[page+1][0]==0&&Opcode(frames[page+1])==488)selected.Add(frames[page+1]);
    return selected.ToArray();
}
async Task Case(NativeClient c,string label,string owner,string name,ushort op,byte[] body,int count,bool change=false,bool fault=false)
{
    var before=Capture();
    if(fault)Sql("CREATE TRIGGER week_page_fault BEFORE UPDATE ON cn100_documents FOR EACH ROW BEGIN IF NEW.document_key='auction-mailbox' AND NOT (JSON_EXTRACT(NEW.payload,'$.Festivals.rollover.Weekly03.Week')<=>JSON_EXTRACT(OLD.payload,'$.Festivals.rollover.Weekly03.Week')) THEN SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='actual week page SQL failure'; END IF; END");
    var frames=await c.Exchange(op,body);var after=Capture();
    if(fault)Sql("DROP TRIGGER week_page_fault");
    if(op==4&&!frames.Any(f=>f[0]==1&&Opcode(f)==4&&f[16]==1))throw new InvalidDataException("Source C4 rejected "+name);
    var scope=Scope(frames);if(scope.Length!=count||(!JsonNode.DeepEquals(Card(before,owner),Card(after,owner)))!=change)throw new InvalidDataException($"Source page {name}: {scope.Length} change={!JsonNode.DeepEquals(Card(before,owner),Card(after,owner))}");
    if(scope.Length>0&&scope[0].Length!=475)throw new InvalidDataException("Source V1084 size");
    // A page cannot create mail, stamps, prizes, or current-role inventory.
    var a=Card(before,owner);var b=Card(after,owner);
    foreach(var field in new[]{"Stamps","Extra","Claimed","Recipients","TotalRecipients","Entry","Character"})
      if(!JsonNode.DeepEquals(a[field],b[field]))throw new InvalidDataException("Page changed reward/fact "+field);
    cases.Add(new{Name=name,Label=label,Account=owner,Opcode=op,Body=body,Frames=scope,Before=before,After=after,Change=change,Fault=fault});
}
var dispatch=typeof(GameServer).GetMethod("DispatchAsync",Hidden)!;
var unregister=typeof(GameServer).GetMethod("UnregisterOnline",Hidden)!;
var clockMethod=typeof(GameServer).GetMethod("Clock03",Hidden)!;
var online=(System.Collections.Concurrent.ConcurrentDictionary<int,GameSession>)typeof(GameServer).GetField("_online",Hidden)!.GetValue(game)!;
async Task WaitOffline(int id){for(int i=0;i<400;i++){if(!online.ContainsKey(id))return;await Task.Delay(10);}throw new InvalidDataException("Source online role did not retire");}
async Task WaitBlocked(){using var conn=new MySqlConnection(connection);conn.Open();for(int i=0;i<150;i++){using var cmd=new MySqlCommand("SELECT COUNT(*) FROM information_schema.PROCESSLIST WHERE STATE='User sleep' AND DB=DATABASE()",conn);if(Convert.ToInt64(cmd.ExecuteScalar())>0)return;await Task.Delay(10);}throw new InvalidDataException("Actual page save delay not observed");}
try
{
    for(int fail=0;fail<2;fail++)
    {
        string owner=fail==0?"faulta":"faultb";
        using var stream=new FaultStream(fail);
        var s=new GameSession{Authed=true,Account=owner,Roster=store.ListCharacters(owner),Phase="Roster",Stream=stream,GamePort=10019,Perks=SoloPerks.Legacy,IsLoopback=true};
        var before=Capture();bool thrown=false;
        try{await(Task)dispatch.Invoke(game,[stream,s,"weekly-page-fault",(ushort)4,new byte[2]])!;}catch(IOException){thrown=true;}
        var after=Capture();
        var clock=clockMethod.Invoke(game,[s,roles[owner][0].Id])!;
        int stamp=(int)clock.GetType().GetField("StampWeek",BindingFlags.Public|BindingFlags.NonPublic|BindingFlags.Instance)!.GetValue(clock)!;
        if(!thrown||!s.TransportFailed||stream.FailedFrame==null||stream.Successful.Count!=fail||stamp!=(fail==0?-1:week)||Card(after,owner)["Week"]!.GetValue<int>()!=week)throw new InvalidDataException("Exact source page boundary "+fail);
        boundaries.Add(new{Account=owner,Index=fail,StampWeek=stamp,Before=before,After=after,Frames=stream.Successful.ToArray(),FailedFrame=stream.FailedFrame});
        unregister.Invoke(game,[s]);
        using var c=await Open(owner,"reconnect-"+owner);await Case(c,"reconnect",owner,"reconnect-"+owner,4,[0,0],2);await c.Exchange(7,[]);await WaitOffline(roles[owner][0].Id);
    }
    using(var c=await Open("reset","reset"))
    {
        var before=Capture();
        Sql("CREATE TRIGGER week_delay BEFORE UPDATE ON cn100_documents FOR EACH ROW BEGIN IF NEW.document_key='auction-mailbox' AND NOT (JSON_EXTRACT(NEW.payload,'$.Festivals.reset.Weekly03.Week')<=>JSON_EXTRACT(OLD.payload,'$.Festivals.reset.Weekly03.Week')) THEN DO SLEEP(2); END IF; END");
        using var token=new CancellationTokenSource(TimeSpan.FromSeconds(20));
        await c.Send(4,[0,0],token.Token);await WaitBlocked();c.Client.Client.LingerState=new LingerOption(true,0);c.Dispose();
        await Task.Delay(2500);await WaitOffline(roles["reset"][0].Id);Sql("DROP TRIGGER week_delay");
        var after=Capture();if(Card(after,"reset")["Week"]!.GetValue<int>()!=week)throw new InvalidDataException("Source durable page lost after reset");
        var logs=File.ReadAllText(Path.Combine(dir,"week-fault-source-log","log","server.log"));
        if(!logs.Contains("native-send-disconnected opcode=1084 account=reset"))throw new InvalidDataException("Source real RST N1084 missing");
        reset=new{Account="reset",Before=before,After=after,Blocked=true,First=1084};
    }
    using(var c=await Open("reset","reconnect-reset")){await Case(c,"reconnect","reset","reconnect-reset",4,[0,0],2);await c.Exchange(7,[]);}
    {
        using var stream=new FaultStream(-1);
        var roster=store.ListCharacters("cached");roster[1]=roster[1] with {Name="旧角色缓存"};
        var s=new GameSession{Authed=true,Account="cached",Roster=roster,Phase="Roster",Stream=stream,GamePort=10019,Perks=SoloPerks.Legacy,IsLoopback=true};
        var before=Capture();await(Task)dispatch.Invoke(game,[stream,s,"weekly-cached-roster",(ushort)4,new byte[2]])!;
        var after=Capture();if(stream.Successful.Count!=2||!JsonNode.DeepEquals(Card(before,"cached"),Card(after,"cached")))throw new InvalidDataException("Source cached rule");
        cachedRule=new{Account="cached",Name="旧角色缓存",Before=before,After=after,Frames=stream.Successful.ToArray()};
        unregister.Invoke(game,[s]);
    }
    using(var c=await Open("cached","cached"))
    {
        await Case(c,"cached","cached","cached-roster",4,[0,0],2);await c.Exchange(7,[]);
    }
}
finally{auth.Stop();stop.Cancel();listener.Stop();await authLoop;await gameLoop;}
if(cases.Count!=4||sessions.Count!=5||boundaries.Count!=2||reset==null||cachedRule==null)throw new InvalidDataException("Incomplete page fault fixture");
File.WriteAllBytes(output,JsonSerializer.SerializeToUtf8Bytes(new{SourceCommit=Pin,RustCommit=rust,Initial=initial,Settings=settings,Now=DateTimeOffset.UtcNow.ToUnixTimeSeconds(),Day=day,Week=week,Sessions=sessions,Cases=cases,Boundaries=boundaries,Reset=reset,CachedRule=cachedRule,Complete=true}));
Console.WriteLine("CSHARP_WEEKLY_ATTENDANCE_FAULT_SOURCE_PASS boundaries=2 reset=1 reconnects=3 SQL=actual TCP=actual");
sealed class FaultStream(int fail):MemoryStream
{
    int at;bool page;
    public byte[]? FailedFrame{get;private set;}
    public List<byte[]> Successful{get;}=new();
    public override ValueTask WriteAsync(ReadOnlyMemory<byte> buffer,CancellationToken token=default)
    {
        var frame=buffer.ToArray();var op=BinaryPrimitives.ReadUInt16LittleEndian(frame.AsSpan(1));
        if(op==1084||page&&op==488)
        {
            page=true;if(at++==fail){FailedFrame=frame;throw new IOException("Exact page send boundary");}Successful.Add(frame);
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
