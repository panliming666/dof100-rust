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
if(options.Server!="127.0.0.1"||options.Port!=33360||options.UserID!="cn100_audit"||string.IsNullOrEmpty(options.Password)||!Regex.IsMatch(options.Database,"^dnf100_journey_shared_source_[0-9]+$"))throw new InvalidDataException("Dedicated loopback fixture required");
string output=Path.GetFullPath(args[0]),dir=Path.GetDirectoryName(output)!;
Directory.CreateDirectory(dir);
var cfg=new AppConfig();CharStore.InitializeMySql(cfg);
var log=new FileLog(Path.Combine(dir,"shared-source-log"));
var store=new CharStore(cfg,log,Path.Combine(dir,"shared-source-world"));
if(store.Counts()!=(0,0)||!store.CreateAccount("tcp_account","tcp-test-only")||!store.CreateAccount("foreign_account","tcp-test-only"))throw new InvalidDataException("Source accounts required");
var row=store.CreateCharacter("tcp_account","旅程甲",9,0,CharStore.NormalizeCareer(9,1))??throw new InvalidDataException("Source first role");
var sibling=store.CreateCharacter("tcp_account","旅程乙",9,1,CharStore.NormalizeCareer(9,1))??throw new InvalidDataException("Source sibling role");
var foreign=store.CreateCharacter("foreign_account","旅程丙",9,0,CharStore.NormalizeCareer(9,1))??throw new InvalidDataException("Source foreign role");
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
const BindingFlags Hidden=BindingFlags.NonPublic;
var auctionType=typeof(GameServer).GetNestedType("AuctionState",Hidden)!;
var festivalType=typeof(GameServer).GetNestedType("Festival",Hidden)!;
var auction=JsonSerializer.SerializeToNode(Activator.CreateInstance(auctionType,true),auctionType)!.AsObject();
int day=(int)typeof(GameServer).GetMethod("FestivalDay",BindingFlags.Static|Hidden)!.Invoke(null,[DateTimeOffset.UtcNow])!;
foreach(string account in new[]{"tcp_account","foreign_account"})
{
    var f=JsonSerializer.SerializeToNode(Activator.CreateInstance(festivalType,true),festivalType)!.AsObject();
    var book=f["Journey"]!;
    book["Day"]=day-8;book["LoginDay"]=day-8;book["Week"]=(day-11)/7;
    book["WeekLogins"]=4;book["TodayProper"]=7;book["TodayMonsters"]=81;book["WeekProper"]=29;book["WeekGrowth"]=11;book["WeekRaids"]=3;
    book["Version"]=11;book["Progress"]![0]=account=="tcp_account"?9:3;book["Progress"]![1]=500;
    book["Power"]=account=="tcp_account"?190:120;
    book["PeriodClaims"]=new JsonArray($"D{day-8}/0",$"W{(day-11)/7}/4");
    auction["Festivals"]![account]=f;
}
store.ReadNativeDocument("auction-mailbox");
store.SaveNativeDocument("auction-mailbox",JsonSerializer.SerializeToUtf8Bytes(JsonSerializer.Deserialize(auction.ToJsonString(),auctionType),auctionType));
var initial=Capture();
var pending=new AuthPending();var auth=new AuthHttpHost(store,log,pending);
using var stop=new CancellationTokenSource();var authLoop=auth.RunAsync(stop.Token);
var listener=new TcpListener(IPAddress.Loopback,0);listener.Start();
var game=new GameServer(cfg,store,log,pending);
var defaults=game.Activities.Read();
var settings=game.Activities.Update(defaults.Revision,true,defaults.Events.Select(e=>e with{Enabled=e.Id==389}).ToArray());
var gameLoop=game.RunAsync(listener,stop.Token);
var sessions=new List<object>();var cases=new List<object>();object? concurrent=null;
byte[] Claim(uint id,int slot)=>BitConverter.GetBytes(id).Concat(BitConverter.GetBytes(slot)).ToArray();
byte[] Window(uint id)=>BitConverter.GetBytes(id);
static ushort Opcode(byte[] f)=>BinaryPrimitives.ReadUInt16LittleEndian(f.AsSpan(1));
byte[][] Scoped(byte[][] frames)=>frames.Where(f=>Opcode(f) is 680 or 681 or 1292 or 1785 or 99 or 488 or 108).ToArray();
JsonNode Doc(Physical p)=>JsonNode.Parse(p.Documents.Single(d=>d.Key=="auction-mailbox").Raw)!;
JsonNode Book(Physical p,string account)=>Doc(p)["Festivals"]![account]!["Journey"]!;
void Sql(string sql){using var conn=new MySqlConnection(connection);conn.Open();using var cmd=new MySqlCommand(sql,conn);cmd.ExecuteNonQuery();}
async Task WaitBlocked(){using var conn=new MySqlConnection(connection);conn.Open();for(int i=0;i<150;i++){using var cmd=new MySqlCommand("SELECT COUNT(*) FROM information_schema.PROCESSLIST WHERE STATE='User sleep' AND DB=DATABASE()",conn);if(Convert.ToInt64(cmd.ExecuteScalar())>0)return;await Task.Delay(10);}throw new InvalidDataException("Actual origin reward SQL delay not observed");}
async Task WaitOffline(int id){for(int i=0;i<200&&game.IsOnline(id);i++)await Task.Delay(20);if(game.IsOnline(id))throw new InvalidDataException("Source session still online");await Task.Delay(100);}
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
async Task Case(NativeClient c,string account,string label,string title,ushort op,byte[] body,bool? ok=null,bool fault=false)
{
    if(fault)Sql("CREATE TRIGGER shared_claim_fault BEFORE UPDATE ON cn100_documents FOR EACH ROW BEGIN IF NEW.document_key='auction-mailbox' AND JSON_EXTRACT(NEW.payload,'$.Festivals.tcp_account.Journey.Power')<>JSON_EXTRACT(OLD.payload,'$.Festivals.tcp_account.Journey.Power') THEN SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='actual shared claim fault'; END IF; END");
    var before=Capture();var now=DateTimeOffset.UtcNow.ToUnixTimeMilliseconds();
    var frames=op==637?await c.Probe():await c.Exchange(op,body);var after=Capture();var end=DateTimeOffset.UtcNow.ToUnixTimeMilliseconds();
    if(fault)Sql("DROP TRIGGER shared_claim_fault");
    var selected=(op is 4 or 7)?frames.Where(f=>Opcode(f) is 108 or 1292 or 1785).ToArray():Scoped(frames);
    if(op is 680 or 681)
    {
        var ack=selected.Single(f=>f[0]==1&&Opcode(f)==op);
        if(ack[16]!=(ok==true?1:0))throw new InvalidDataException("Original result "+title);
    }
    if(op==637 && selected.Length!=0)throw new InvalidDataException("Unexpected source unsolicited Journey publication "+title);
    cases.Add(new{Name=title,Account=account,Label=label,Opcode=op,Body=body,Now=now,ClockAfter=end,Ok=ok,Fault=fault,Frames=selected,Before=before,After=after});
}
try
{
    using var a=await Open("tcp_account","owner");
    await Case(a,"tcp_account","owner","first-period-entry",4,[0,0]);
    using var b=await Open("tcp_account","sibling");
    await Case(b,"tcp_account","sibling","second-period-entry",4,[1,0]);
    using var alien=await Open("foreign_account","alien");
    await Case(alien,"foreign_account","alien","foreign-period-entry",4,[0,0]);
    await Case(a,"tcp_account","owner","owner-window",681,Window(389),true);
    await Case(b,"tcp_account","sibling","sibling-window",681,Window(312),true);
    await Case(alien,"foreign_account","alien","foreign-window",681,Window(389),true);
    // Force two genuinely pending TCP claims with an observed live SQL lock.
    // Same initial Shown, same day/slot, different characters, one winner.
    var before=Capture();long now=DateTimeOffset.UtcNow.ToUnixTimeMilliseconds();
    Sql("CREATE TRIGGER shared_claim_delay BEFORE UPDATE ON cn100_documents FOR EACH ROW BEGIN IF NEW.document_key='auction-mailbox' AND JSON_EXTRACT(NEW.payload,'$.Festivals.tcp_account.Journey.Power')<>JSON_EXTRACT(OLD.payload,'$.Festivals.tcp_account.Journey.Power') THEN DO SLEEP(2); END IF; END");
    using(var token=new CancellationTokenSource(TimeSpan.FromSeconds(20)))
    {
        await a.Send(680,Claim(312,0),token.Token);await a.Send(637,[],token.Token);
        await WaitBlocked();
        long secondNow=DateTimeOffset.UtcNow.ToUnixTimeMilliseconds();
        await b.Send(680,Claim(312,0),token.Token);await b.Send(637,[],token.Token);
        var af=Scoped(await a.UntilBarrier(token.Token));var bf=Scoped(await b.UntilBarrier(token.Token));
        var after=Capture();
        if(af.Single(f=>Opcode(f)==680)[16]!=1||bf.Single(f=>Opcode(f)==680)[16]!=0)throw new InvalidDataException("Source double claim race did not have exactly one winner");
        if(bf.Any(f=>Opcode(f)==99))throw new InvalidDataException("Loser received winner mail alarm");
        if(Book(after,"tcp_account")["Version"]!.GetValue<long>()!=Book(before,"tcp_account")["Version"]!.GetValue<long>()+1)throw new InvalidDataException("Source concurrent claim credited more than once");
        if(!JsonNode.DeepEquals(Book(before,"foreign_account"),Book(after,"foreign_account")))throw new InvalidDataException("Source foreign account changed");
        concurrent=new{Before=before,After=after,Now=now,SecondNow=secondNow,ClockAfter=DateTimeOffset.UtcNow.ToUnixTimeMilliseconds(),OwnerFrames=af,PeerFrames=bf,Blocked=true};
    }
    Sql("DROP TRIGGER shared_claim_delay");
    await Case(alien,"foreign_account","alien","foreign-no-race-notices",637,[]);
    await Case(b,"tcp_account","sibling","sibling-duplicate",680,Claim(312,0),false);
    await Case(a,"tcp_account","owner","owner-no-duplicate-notices",637,[]);
    await Case(b,"tcp_account","sibling","sibling-save-fault",680,Claim(389,1),false,true);
    await Case(a,"tcp_account","owner","owner-no-fault-notices",637,[]);
    await Case(a,"tcp_account","owner","owner-valid-after-fault",680,Claim(389,1),true);
    await Case(b,"tcp_account","sibling","sibling-old-shown",680,Claim(389,1),false);
    await Case(b,"tcp_account","sibling","sibling-not-met-next-tier",680,Claim(389,1),false);
    await Case(b,"tcp_account","sibling","sibling-unselect",7,[]);
    await Case(b,"tcp_account","sibling","sibling-roster-window",681,Window(389),false);
    await Case(a,"tcp_account","owner","owner-progress-during-roster",680,Claim(389,0),true);
    await Case(b,"tcp_account","sibling","roster-no-notices",637,[]);
    await Case(b,"tcp_account","sibling","sibling-reselect-shared",4,[1,0]);
    b.Dispose();await WaitOffline(sibling.Id);
    await Case(a,"tcp_account","owner","owner-no-close-notices",637,[]);
    using var reconnect=await Open("tcp_account","reconnect");
    await Case(reconnect,"tcp_account","reconnect","sibling-reconnect-shared",4,[1,0]);
    await Case(reconnect,"tcp_account","reconnect","sibling-valid-next-tier",680,Claim(389,0),true);
    await Case(a,"tcp_account","owner","owner-stale-after-peer",680,Claim(389,0),false);
    reconnect.Dispose();await WaitOffline(sibling.Id);
    await Case(a,"tcp_account","owner","owner-unselect",7,[]);
    await Case(a,"tcp_account","owner","owner-switch-to-sibling",4,[1,0]);
    await Case(a,"tcp_account","owner","switched-role-not-met",680,Claim(389,1),false);
    await Case(alien,"foreign_account","alien","foreign-valid-own-daily",680,Claim(312,0),true);
    await Case(a,"tcp_account","owner","switched-role-no-foreign-notice",637,[]);
    await Case(a,"tcp_account","owner","switched-role-own-window",681,Window(389),true);
    await Case(a,"tcp_account","owner","owner-final-exit",7,[]);
    await Case(alien,"foreign_account","alien","alien-final-exit",7,[]);
}
finally{auth.Stop();stop.Cancel();listener.Stop();await authLoop;await gameLoop;}
if(cases.Count!=31||sessions.Count!=4||concurrent==null)throw new InvalidDataException($"Shared fixture incomplete {cases.Count}");
File.WriteAllBytes(output,JsonSerializer.SerializeToUtf8Bytes(new{SourceCommit=Pin,RustCommit=rust,Initial=initial,Settings=settings,Sessions=sessions,Cases=cases,Concurrent=concurrent,Owner=row.Id,Sibling=sibling.Id,Foreign=foreign.Id,Complete=true}));
Console.WriteLine($"CSHARP_JOURNEY_SHARED_SOURCE_PASS cases={cases.Count} concurrent=2 SQL=actual TCP=actual source={Pin} rust={rust}");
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
    public async Task<byte[][]> UntilBarrier(CancellationToken token)
    {
        var frames=new List<byte[]>();for(int i=0;i<512;i++){var f=await Read(token);if(f[0]==1&&BinaryPrimitives.ReadUInt16LittleEndian(f.AsSpan(1))==637)return frames.ToArray();frames.Add(f);}throw new InvalidDataException("Source concurrent barrier missing");
    }
    public async Task<byte[][]> Probe()
    {
        using var timeout=new CancellationTokenSource(TimeSpan.FromSeconds(30));await Send(637,[],timeout.Token);
        var frames=new List<byte[]>();for(int i=0;i<512;i++){var f=await Read(timeout.Token);if(f[0]==1&&BinaryPrimitives.ReadUInt16LittleEndian(f.AsSpan(1))==637)return frames.ToArray();frames.Add(f);}throw new InvalidDataException("Source probe barrier missing");
    }
    public void Dispose(){Client.Dispose();}
}
