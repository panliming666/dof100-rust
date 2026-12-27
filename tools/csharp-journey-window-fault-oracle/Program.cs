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
if(options.Server!="127.0.0.1"||options.Port!=33360||options.UserID!="cn100_audit"||string.IsNullOrEmpty(options.Password)||!Regex.IsMatch(options.Database,"^dnf100_journey_window_fault_source_[0-9]+$"))throw new InvalidDataException("Dedicated loopback fixture required");
string output=Path.GetFullPath(args[0]),dir=Path.GetDirectoryName(output)!;
Directory.CreateDirectory(dir);
var cfg=new AppConfig();CharStore.InitializeMySql(cfg);
var log=new FileLog(Path.Combine(dir,"window-fault-source-log"));
var store=new CharStore(cfg,log,Path.Combine(dir,"window-fault-source-world"));
if(store.Counts()!=(0,0)||!store.CreateAccount("tcp_account","tcp-test-only"))throw new InvalidDataException("Source accounts required");
var row=store.CreateCharacter("tcp_account","土罐金币",9,0,CharStore.NormalizeCareer(9,1))??throw new InvalidDataException("Source first role");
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
var festival=JsonSerializer.SerializeToNode(Activator.CreateInstance(festivalType,true),festivalType)!.AsObject();
int day=(int)typeof(GameServer).GetMethod("FestivalDay",BindingFlags.Static|Hidden)!.Invoke(null,[DateTimeOffset.UtcNow])!;
festival["Journey"]!["Day"]=day;festival["Journey"]!["Week"]=(day-3)/7;festival["Journey"]!["LoginDay"]=day;
festival["Journey"]!["DismantledApplied"]=5;festival["Journey"]!["Progress"]![11]=5;festival["Journey"]!["Version"]=11;
auction["Festivals"]!["tcp_account"]=festival;
auction["Festivals"]!["foreign_book"]=JsonSerializer.SerializeToNode(Activator.CreateInstance(festivalType,true),festivalType);
store.ReadNativeDocument("auction-mailbox");
store.SaveNativeDocument("auction-mailbox",JsonSerializer.SerializeToUtf8Bytes(JsonSerializer.Deserialize(auction.ToJsonString(),auctionType),auctionType));
var adventureMethod=typeof(CharStore).GetMethod("AdventureData",BindingFlags.Instance|Hidden)!;
var saveAdventure=typeof(CharStore).GetMethod("SaveAdventureData",BindingFlags.Instance|Hidden)!;
void SetDismantled(long count)
{
    // Genuine durable source account save; the disassembly player action is
    // not being claimed by this window test.
    var old=adventureMethod.Invoke(store,["tcp_account"])!;
    var data=JsonSerializer.SerializeToNode(old)!.AsObject();data["JourneyDismantled"]=count;
    saveAdventure.Invoke(store,["tcp_account",JsonSerializer.Deserialize(data.ToJsonString(),old.GetType())]);
    if(store.JourneyDismantledTotal("tcp_account")!=count)throw new InvalidDataException("Source durable fact seed rejected");
}
SetDismantled(5);
var initial=Capture();
var pending=new AuthPending();var auth=new AuthHttpHost(store,log,pending);
using var stop=new CancellationTokenSource();var authLoop=auth.RunAsync(stop.Token);
var listener=new TcpListener(IPAddress.Loopback,0);listener.Start();
var game=new GameServer(cfg,store,log,pending);
var defaults=game.Activities.Read();
var settings=game.Activities.Update(defaults.Revision,true,defaults.Events.Select(e=>e with{Enabled=e.Id==389}).ToArray());
var gameLoop=game.RunAsync(listener,stop.Token);
var sessions=new List<object>();var cases=new List<object>();var boundaries=new List<object>();
static ushort Opcode(byte[] f)=>BinaryPrimitives.ReadUInt16LittleEndian(f.AsSpan(1));
byte[] Claim(uint id,int slot)=>BitConverter.GetBytes(id).Concat(BitConverter.GetBytes(slot)).ToArray();
byte[] Window(uint id)=>BitConverter.GetBytes(id);
long Applied(Physical p)=>JsonNode.Parse(p.Documents.Single(d=>d.Key=="auction-mailbox").Raw)!["Festivals"]!["tcp_account"]!["Journey"]!["DismantledApplied"]!.GetValue<long>();
void Sql(string statement){using var sql=new MySqlConnection(connection);sql.Open();using var cmd=new MySqlCommand(statement,sql);cmd.ExecuteNonQuery();}
void Trigger(string mode)
{
    string applied="JSON_EXTRACT(NEW.payload,'$.Festivals.tcp_account.Journey.DismantledApplied')<>JSON_EXTRACT(OLD.payload,'$.Festivals.tcp_account.Journey.DismantledApplied')";
    string explored="JSON_EXTRACT(NEW.payload,'$.Festivals.tcp_account.ExploreTime.TotalMs')<>JSON_EXTRACT(OLD.payload,'$.Festivals.tcp_account.ExploreTime.TotalMs')";
    var condition=mode=="ack-delay"?explored:applied;
    var action=mode=="projection-fail"?"SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='journey projection fault'":"DO SLEEP(2)";
    Sql($"CREATE TRIGGER window_fault BEFORE UPDATE ON cn100_documents FOR EACH ROW BEGIN IF NEW.document_key='auction-mailbox' AND {condition} THEN {action}; END IF; END");
}
async Task WaitBlocked()
{
    using var sql=new MySqlConnection(connection);sql.Open();
    for(int i=0;i<150;i++) {using var cmd=new MySqlCommand("SELECT COUNT(*) FROM information_schema.PROCESSLIST WHERE STATE='User sleep' AND DB=DATABASE()",sql);
        if(Convert.ToInt32(cmd.ExecuteScalar())>0)return;await Task.Delay(10);}
    throw new InvalidDataException("Actual source SQL delay not observed");
}
async Task WaitOffline()
{
    for(int i=0;i<400&&game.IsOnline(row.Id);i++)await Task.Delay(20);
    if(game.IsOnline(row.Id))throw new InvalidDataException("Source session still online after disconnect");
    await Task.Delay(100);
}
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
async Task Case(NativeClient c,string label,string title,ushort op,byte[] body,long? fact=null,string? mode=null)
{
    if(fact is long n)SetDismantled(n);
    if(mode!=null)Trigger(mode);
    var before=Capture();var now=DateTimeOffset.UtcNow.ToUnixTimeMilliseconds();
    byte[][] frames;
    bool reset=mode is "projection-delay" or "ack-delay";
    if(reset)
    {
        using var timeout=new CancellationTokenSource(TimeSpan.FromSeconds(20));
        // Source SaveNativeDocument is genuinely blocked during the selected
        // pre-ACK or post-ACK business boundary.
        await Task.Delay(150);await c.Send(op,body,timeout.Token);
        frames=mode=="projection-delay"?[await c.Read(timeout.Token)]:[];
        if(mode=="projection-delay"&&(frames[0][0]!=1||Opcode(frames[0])!=681||frames[0][16]!=1))throw new InvalidDataException("Source ACK preceding projection missing");
        await WaitBlocked();
        c.Client.Client.LingerState=new LingerOption(true,0);c.Dispose();
        await WaitOffline();
        var logs=File.ReadAllText(Path.Combine(dir,"window-fault-source-log","log","server.log"));
        string failing=mode=="projection-delay"?"1292":"681";
        if(!logs.Contains($"native-send-disconnected opcode={failing} account=tcp_account"))throw new InvalidDataException("Source real socket failure not observed at "+failing);
    }
    else frames=op==637?await c.Probe():await c.Exchange(op,body);
    var after=Capture();
    if(mode!=null)Sql("DROP TRIGGER window_fault");
    var selected=frames.Where(f=>Opcode(f) is 681 or 1292 or 1785 or 108 or 680 or 488).ToArray();
    if(mode=="projection-fail"&&selected.Any(f=>Opcode(f) is 1292 or 1785))throw new InvalidDataException("Failed source projection published partial view");
    if(mode=="projection-fail"&&Applied(before)!=Applied(after))throw new InvalidDataException("Source failed projection consumed fact");
    if(title=="stale-view-rejected"&&selected.Single(f=>Opcode(f)==680)[16]!=0)throw new InvalidDataException("Old source Shown used after failed projection");
    cases.Add(new{Name=title,Label=label,Opcode=op,Body=body,Now=now,Fact=fact,Mode=mode,Reset=reset,Frames=selected,Before=before,After=after});
}
try
{
    using var first=await Open("tcp_account","first");
    await Case(first,"first","entry-shown",4,[0,0]);
    await Case(first,"first","failed-dismantled-sync",681,Window(312),14,"projection-fail");
    await Case(first,"first","stale-view-rejected",680,Claim(312,0),null,"projection-fail");
    await Case(first,"first","retry-sync",681,Window(389));
    await Case(first,"first","repeat-same-fact",681,Window(312));
    await Case(first,"first","reset-after-ack",681,Window(389),19,"projection-delay");
    using var second=await Open("tcp_account","second");
    await Case(second,"second","reconnect-applied",4,[0,0]);
    await Case(second,"second","reset-before-ack",681,Window(312),23,"ack-delay");
    using var third=await Open("tcp_account","third");
    await Case(third,"third","reconnect-not-applied",4,[0,0]);
    await Case(third,"third","repeat-final",681,Window(389));
    third.Dispose();await WaitOffline();
    // Exact adjacent notification failures use the unchanged original source
    // publisher with an observed Stream. Real TCP RST above independently
    // proves the native connection's failure at ACK and first UI frame.
    var dispatch=typeof(GameServer).GetMethod("DispatchAsync",Hidden|BindingFlags.Instance)!;
    var publish=typeof(GameServer).GetMethod("PublishJourneyAsync",Hidden|BindingFlags.Instance)!;
    var unregister=typeof(GameServer).GetMethod("UnregisterOnline",Hidden|BindingFlags.Instance)!;
    foreach(ushort fail in new ushort[]{1292,1785})
    {
        using var stream=new FaultStream();
        var s=new GameSession{Authed=true,Account="tcp_account",Roster=store.ListCharacters("tcp_account"),Phase="Roster",Stream=stream,GamePort=10019,Perks=SoloPerks.Legacy,IsLoopback=true};
        await (Task)dispatch.Invoke(game,[stream,s,"window-fault-boundary",(ushort)4,new byte[]{0,0}])!;
        if(s.JourneyShown==null)throw new InvalidDataException("Source initial Shown missing");
        var prior=s.JourneyShown;
        SetDismantled(fail==1292?27:31);
        var before=Capture();
        stream.Reset(fail);
        bool thrown=false;
        try {await(Task)publish.Invoke(game,[stream,s,false])!;}
        catch(IOException){thrown=true;}
        var after=Capture();
        if(!thrown||stream.Failed!=1||s.JourneyShown!=null||!s.TransportFailed||Applied(after)==Applied(before))throw new InvalidDataException("Exact source UI failure semantics differed");
        if(stream.Successful.Count!=(fail==1292?0:1))throw new InvalidDataException("Source notification prefix differed");
        boundaries.Add(new{Fail=fail,Now=DateTimeOffset.UtcNow.ToUnixTimeSeconds(),Before=before,After=after,PriorShown=prior,AfterShown=s.JourneyShown,Frames=stream.Successful,FailedFrame=stream.FailedFrame});
        unregister.Invoke(game,[s]);
    }
}
finally{auth.Stop();stop.Cancel();listener.Stop();await authLoop;await gameLoop;}
if(cases.Count!=10||sessions.Count!=3||boundaries.Count!=2)throw new InvalidDataException("Window fault fixture incomplete");
File.WriteAllBytes(output,JsonSerializer.SerializeToUtf8Bytes(new{SourceCommit=Pin,RustCommit=rust,Initial=initial,Settings=settings,Sessions=sessions,Cases=cases,Boundaries=boundaries,Complete=true}));
Console.WriteLine($"CSHARP_JOURNEY_WINDOW_FAULT_SOURCE_PASS cases={cases.Count} boundaries={boundaries.Count} SQL=actual TCP=actual source={Pin} rust={rust}");
sealed class FaultStream:MemoryStream
{
    ushort opcode;public int Failed{get;private set;} public byte[]? FailedFrame{get;private set;}
    public List<byte[]> Successful{get;}=new();
    public void Reset(ushort fail){opcode=fail;Successful.Clear();SetLength(0);Position=0;}
    public override ValueTask WriteAsync(ReadOnlyMemory<byte> buffer,CancellationToken token=default)
    {
        var frame=buffer.ToArray();var op=BinaryPrimitives.ReadUInt16LittleEndian(frame.AsSpan(1));
        if(op==opcode){Failed++;FailedFrame=frame;throw new IOException("Exact source native UI frame failure");}
        if(op is 1292 or 1785)Successful.Add(frame);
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
