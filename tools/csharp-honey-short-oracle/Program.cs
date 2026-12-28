using System.Buffers.Binary;
using System.Net;
using System.Net.Sockets;
using System.Text;
using System.Text.Json;
using System.Text.Json.Nodes;
using System.Text.RegularExpressions;
using FreshRoot;
using MySqlConnector;
const string Pin="68d38fbd5e2a26e6cbef6a500325a27299ddac1f";
string rust=Environment.GetEnvironmentVariable("RUST_COMMIT")??"";
if(args.Length!=1||Environment.GetEnvironmentVariable("SOURCE_COMMIT")!=Pin||!Regex.IsMatch(rust,"^[0-9a-f]{40}$"))throw new InvalidDataException("Pinned source and native commits required");
string connection=Environment.GetEnvironmentVariable("CN100_MYSQL_CONNECTION")??throw new InvalidDataException("Dedicated database required");
var options=new MySqlConnectionStringBuilder(connection);
string dbUser=Environment.GetEnvironmentVariable("RUST_AUTH_TEST_USER")??"";
if(!Regex.IsMatch(dbUser,"^audit_[0-9a-f]{12}$")||options.Server!="127.0.0.1"||options.Port!=33360||options.UserID!=dbUser||
    !Regex.IsMatch(options.Database,"^dnf100_honey_short_source_[0-9]+$"))throw new InvalidDataException("Dedicated local source DB");
string output=Path.GetFullPath(args[0]),dir=Path.GetDirectoryName(output)!;Directory.CreateDirectory(dir);
string Env(string key)=>Environment.GetEnvironmentVariable(key)??throw new InvalidDataException("Generated synthetic identity required");
var viewer=Env("CN100_TEST_GAME_OWNER");
var owners=new[]{viewer,viewer};
var password=Env("CN100_TEST_GAME_PASSWORD");
var passwords=new[]{password,password};
var identifiers=new[]{Env("CN100_TEST_GAME_MAC"),Env("CN100_TEST_GAME_MAC2")};
if(!Regex.IsMatch(viewer,"^fixture_[0-9a-f]{12}$")||!Regex.IsMatch(password,"^[0-9a-f]{48}$")||identifiers.Distinct().Count()!=2||identifiers.Any(x=>!Regex.IsMatch(x,"^[0-9a-f]{12}$")))
    throw new InvalidDataException("One generated owner and two separate authenticated transports required");
var cfg=new AppConfig();CharStore.InitializeMySql(cfg);
var log=new FileLog(Path.Combine(dir,"honey-short-source-log"));
var store=new CharStore(cfg,log,Path.Combine(dir,"honey-short-source-world"));
if(store.Counts()!=(0,0))throw new InvalidDataException("Fresh isolated source");
if(!store.CreateAccount(viewer,password))throw new InvalidDataException("Original synthetic account creation");
var first=store.CreateCharacter(viewer,"在线甲",9,0,CharStore.NormalizeCareer(9,1))??throw new InvalidDataException("Original first own low-level role");
var second=store.CreateCharacter(viewer,"在线乙",9,1,CharStore.NormalizeCareer(9,1))??throw new InvalidDataException("Original second own low-level role");
object Capture(){
    using var sql=new MySqlConnection(connection);sql.Open();
    string[] Rows(string query){using var cmd=new MySqlCommand(query,sql);using var reader=cmd.ExecuteReader();var values=new List<string>();while(reader.Read())values.Add(reader.GetString(0));return values.ToArray();}
    var accounts=Rows("SELECT snapshot_json FROM cn100_accounts ORDER BY ordinal_value,account_id");
    var characters=Rows("SELECT snapshot_json FROM cn100_characters ORDER BY ordinal_value,character_id");
    var documents=new List<object>();
    using(var cmd=new MySqlCommand("SELECT document_key,revision,payload FROM cn100_documents ORDER BY document_key",sql))
    using(var reader=cmd.ExecuteReader())while(reader.Read())documents.Add(new{Key=reader.GetString(0),Revision=reader.GetInt64(1),Raw=reader.GetString(2)});
    using var world=new MySqlCommand("SELECT revision,globals_json FROM cn100_world WHERE singleton=1",sql);using var w=world.ExecuteReader();
    if(!w.Read())throw new InvalidDataException("Original physical source snapshot");
    return new{Revision=w.GetInt64(0),Globals=w.GetString(1),Accounts=accounts,Characters=characters,Documents=documents.ToArray()};
}
var pending=new AuthPending();var auth=new AuthHttpHost(store,log,pending);
using var stop=new CancellationTokenSource();var authLoop=auth.RunAsync(stop.Token);
var listener=new TcpListener(IPAddress.Loopback,0);listener.Start();
var game=new GameServer(cfg,store,log,pending);
if(!HoneyTimeCN.RewardsPresent)throw new InvalidDataException("Original Honey catalogue unavailable");
var defaults=game.Activities.Read();
var settings=game.Activities.Update(defaults.Revision,true,defaults.Events.Select(e=>e with{Enabled=e.Id==HoneyTimeCN.Id}).ToArray());
var gameLoop=game.RunAsync(listener,stop.Token);
var entries=new List<object>();var steps=new List<object>();
static ushort Op(byte[] f)=>BinaryPrimitives.ReadUInt16LittleEndian(f.AsSpan(1));
static bool Key(byte[] f,byte c,ushort op)=>f[0]==c&&Op(f)==op;
long Now()=>DateTimeOffset.UtcNow.ToUnixTimeMilliseconds();
async Task<NativeClient> Open(int index,string label){
    var owner=owners[index];long at=Now();
    byte[] authBody=JsonSerializer.SerializeToUtf8Bytes(new{account=owner,password=passwords[index],mac=identifiers[index]});
    byte[] reply;
    using(var http=new TcpClient()){
        await http.ConnectAsync(IPAddress.Loopback,AuthHttpHost.Port);
        using var stream=http.GetStream();using var timeout=new CancellationTokenSource(TimeSpan.FromSeconds(20));
        await stream.WriteAsync(Encoding.ASCII.GetBytes($"POST /auth/login HTTP/1.1\r\nHost: localhost\r\nContent-Length: {authBody.Length}\r\nConnection: close\r\n\r\n"),timeout.Token);
        await stream.WriteAsync(authBody,timeout.Token);using var memory=new MemoryStream();await stream.CopyToAsync(memory,timeout.Token);reply=memory.ToArray();
        if(!Encoding.UTF8.GetString(reply).StartsWith("HTTP/1.1 200 "))throw new InvalidDataException("Original HTTP login rejected");
    }
    var c=new NativeClient();await c.Client.ConnectAsync((IPEndPoint)listener.LocalEndpoint);
    using var welcomeTimeout=new CancellationTokenSource(TimeSpan.FromSeconds(20));
    if(!Key(await c.Read(welcomeTimeout.Token),1,1))throw new InvalidDataException("Original welcome missing");
    await c.Send(585,new byte[8].Concat(Encoding.ASCII.GetBytes(identifiers[index])).ToArray(),welcomeTimeout.Token);
    var mid=new List<byte>();Wire.PutU32(mid,(uint)owner.Length);mid.AddRange(Encoding.ASCII.GetBytes(owner));mid.Add(0);Wire.PutU32(mid,0);mid.Add(0);Wire.PutU32(mid,0);Wire.PutU32(mid,512);mid.AddRange(new byte[512+12+2]);
    var login=await c.Exchange(1,mid.ToArray());if(!login.Any(f=>Key(f,1,1)&&f[16]==1))throw new InvalidDataException("Original actual TCP login");
    var roster=await c.Exchange(8,[]);if(!roster.Any(f=>Key(f,0,2)))throw new InvalidDataException("Original roster");
    entries.Add(new{Label=label,Account=owner,Index=index,Response=reply,Now=at});
    return c;
}


async Task Exit(NativeClient client,int id){
    await client.Probe();
    using var timeout=new CancellationTokenSource(TimeSpan.FromSeconds(20));
    await client.Send(3,[0],timeout.Token);
    if(!Key(await client.Read(timeout.Token),1,3))throw new InvalidDataException("Original clean owner logout");
    client.Dispose();
    for(int i=0;i<100&&game.IsOnline(id);i++)await Task.Delay(20);
    if(game.IsOnline(id))throw new InvalidDataException("Original owner did not retire");
}
byte[] PublicArea(){var b=new byte[20];BitConverter.GetBytes(38u).CopyTo(b,0);BitConverter.GetBytes((ushort)622).CopyTo(b,5);BitConverter.GetBytes((ushort)196).CopyTo(b,7);b[9]=5;return b;}

async Task Select(NativeClient c,byte slot){
    var selected=await c.Exchange(4,[slot,0]);
    if(!selected.Any(f=>Key(f,1,4)&&f[16]==1))throw new InvalidDataException("Original selected owner");
    var heartbeat=await c.Exchange(1715,new byte[16]);
    var town=await c.Exchange(36,PublicArea());
    // Source heartbeat acknowledges before its entry-sync/pulse sends.
    // One further normal probe observes the already queued ready window.
    var postAck=await c.Probe();
    if(!selected.Concat(heartbeat).Concat(town).Concat(postAck).Any(f=>Key(f,0,1198)))
        throw new InvalidDataException("Missing original ready Honey window");
}
void Toggle(bool enabled){
    var old=game.Activities.Read();
    game.Activities.Update(old.Revision,true,old.Events.Select(e=>e with{Enabled=enabled&&e.Id==HoneyTimeCN.Id}).ToArray());
}
void Sql(string text){
    using var db=new MySqlConnection(connection);db.Open();using var command=new MySqlCommand(text,db);command.ExecuteNonQuery();
}
Sample Book(){
    using var db=new MySqlConnection(connection);db.Open();
    using var cmd=new MySqlCommand("SELECT revision,payload FROM cn100_documents WHERE document_key='auction-mailbox'",db);
    using var reader=cmd.ExecuteReader();
    if(!reader.Read())return new(0,-1,0,0,0,0,0);
    long revision=reader.GetInt64(0);
    var document=JsonNode.Parse(reader.GetString(1))!.AsObject();
    if(document["Mails"] is JsonArray mails && mails.Count!=0)throw new InvalidDataException("Unexpected source mail");
    var h=document["Festivals"]?[viewer]?["HoneyTime"];
    if(h==null)return new(0,-1,0,0,0,0,revision);
    if(h["DailyRecipients"]!=null||h["PeriodRecipients"]!=null)throw new InvalidDataException("Unexpected source receipt");
    var sample=new Sample(h["Through"]!.GetValue<long>(),h["Day"]!.GetValue<int>(),h["Elapsed"]!.GetValue<long>(),h["Days"]!.GetValue<int>(),h["DailyTaken"]!.GetValue<int>(),h["PeriodTaken"]!.GetValue<int>(),revision);
    if(sample.Elapsed<0||sample.Elapsed>=1_800_000||sample.Days!=0||sample.Daily!=0||sample.Period!=0)
        throw new InvalidDataException("Source short-time fixture outside scope");
    return sample;
}
string Unrelated(){
    var snapshot=JsonSerializer.SerializeToNode(Capture())!.AsObject();
    var docs=snapshot["Documents"]!.AsArray();
    foreach(var doc in docs.Where(x=>x?["Key"]?.GetValue<string>()=="auction-mailbox").ToList())docs.Remove(doc);
    return snapshot.ToJsonString();
}
async Task<Sample> Query(NativeClient c,bool open){
    // Existing actual source query only; no claim request or user-supplied time.
    byte[] body=new byte[8];BinaryPrimitives.WriteUInt32LittleEndian(body,313);
    var frames=await c.Exchange(680,body);
    var replies=frames.Where(f=>Key(f,1,680)).ToArray();
    if(replies.Length!=1||replies[0][16]!=(open?1:0))throw new InvalidDataException("Original read availability");
    var windows=frames.Where(f=>Key(f,0,1198)).ToArray();
    var book=Book();
    if(open){
        if(windows.Length==0)throw new InvalidDataException("Missing original short window");
        var window=windows[^1];
        if(window.Length!=68||BinaryPrimitives.ReadInt32LittleEndian(window.AsSpan(16))!=book.Elapsed/1000||
           BinaryPrimitives.ReadInt32LittleEndian(window.AsSpan(21))!=0||
           BinaryPrimitives.ReadInt32LittleEndian(window.AsSpan(25))!=0||
           BinaryPrimitives.ReadInt32LittleEndian(window.AsSpan(30))!=0||
           window.AsSpan(20).IndexOfAnyExcept((byte)0)>=0)
            throw new InvalidDataException("Original short window fields");
    }else if(windows.Length!=0)throw new InvalidDataException("Closed source window emitted");
    return book;
}
void SameDay(Sample a,Sample b){
    if(a.Day>=0&&b.Day!=a.Day)throw new InvalidDataException("Source short sample crossed service day");
}
void Advanced(Sample before,Sample after,long since){
    SameDay(before,after);
    if(after.Elapsed<=before.Elapsed||after.Through<=before.Through||after.Elapsed-before.Elapsed>Now()-since+1000)
        throw new InvalidDataException("Original actual elapsed not bounded");
}
var initial=Capture();
var labels=new List<string>();
string stage="initial";
try{
    stage="empty";
    if(Book().Elapsed!=0)throw new InvalidDataException("Original empty Honey ledger required");
    stage="open";
    using(var c=await Open(0,"first")){
        stage="select";await Select(c,0);
        stage="first-query";var start=await Query(c,true);labels.Add("initial-window");stage="short-accrual";
        string unchanged=Unrelated();long since=Now();
        await Task.Delay(1200);
        var earned=await Query(c,true);Advanced(start,earned,since);
        if(Unrelated()!=unchanged)throw new InvalidDataException("Source query wrote unrelated state");
        labels.Add("real-short-accrual");stage="repeat";
        since=Now();await Task.Delay(250);var repeat=await Query(c,true);Advanced(earned,repeat,since);
        labels.Add("repeat-new-interval");stage="disabled";
        Toggle(false);await Task.Delay(1100);
        var off=await Query(c,false);if(off!=repeat)throw new InvalidDataException("Source disabled interval wrote");
        labels.Add("disabled");stage="revision-restart";
        Toggle(true);var resumed=await Query(c,true);if(resumed!=off)throw new InvalidDataException("Source revision reset backfilled time");
        since=Now();await Task.Delay(1100);
        var resumedMore=await Query(c,true);Advanced(resumed,resumedMore,since);
        labels.Add("revision-restart");stage="sql-failure";
        // Fault only the own disposable source document update, no reward operation.
        Sql("CREATE TRIGGER synthetic_honey_short_rollback BEFORE UPDATE ON cn100_documents FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='isolated Honey rollback'");
        try{
            await Task.Delay(1100);
            var rejected=await Query(c,true);
            if(rejected!=resumedMore)throw new InvalidDataException("Source failed time commit changed ledger");
        }finally{Sql("DROP TRIGGER synthetic_honey_short_rollback");}
        labels.Add("sql-failure");stage="retry";
        since=resumedMore.Through;
        var retry=await Query(c,true);Advanced(resumedMore,retry,since);
        labels.Add("retry-real-interval");stage="offline-reselect";
        await Exit(c,first.Id);
    }
    var left=Book();
    await Task.Delay(2500);long returnedAt=Now();
    using(var c=await Open(1,"second")){
        await Select(c,1);
        var resumed=await Query(c,true);SameDay(left,resumed);
        if(resumed.Elapsed<left.Elapsed||resumed.Elapsed-left.Elapsed>Now()-returnedAt+1000)
            throw new InvalidDataException("Source offline interval credited");
        labels.Add("reselect-offline-excluded");stage="relogin-accrual";
        long since=Now();await Task.Delay(1200);
        var after=await Query(c,true);Advanced(resumed,after,since);
        if(after.Daily!=0||after.Period!=0||after.Days!=0)throw new InvalidDataException("Source claim state changed");
        labels.Add("relogin-real-accrual");
        await Exit(c,second.Id);
    }
    File.WriteAllBytes(output,JsonSerializer.SerializeToUtf8Bytes(new{SourceCommit=Pin,RustCommit=rust,Initial=initial,Settings=settings,Entries=entries,Cases=labels,Complete=true}));
    Console.WriteLine("CSHARP_HONEY_SHORT_PASS cases="+labels.Count);
}catch{Console.Error.WriteLine("HONEY_SOURCE_FAILURE stage="+stage);return 1;}
finally{auth.Stop();stop.Cancel();listener.Stop();await authLoop;await gameLoop;}
return 0;
sealed record Sample(long Through,int Day,long Elapsed,int Days,int Daily,int Period,long Revision);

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
