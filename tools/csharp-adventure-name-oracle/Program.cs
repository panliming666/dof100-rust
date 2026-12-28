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
    !Regex.IsMatch(options.Database,"^dnf100_adventure_name_source_[0-9]+$"))throw new InvalidDataException("Dedicated local source DB");
string output=Path.GetFullPath(args[0]),dir=Path.GetDirectoryName(output)!;Directory.CreateDirectory(dir);
string Env(string key)=>Environment.GetEnvironmentVariable(key)??throw new InvalidDataException("Generated synthetic identity required");
var viewer=Env("CN100_TEST_GAME_OWNER");var subject=Env("CN100_TEST_GAME_OWNER2");
var owners=new[]{viewer,subject};
var passwords=new[]{Env("CN100_TEST_GAME_PASSWORD"),Env("CN100_TEST_GAME_PASSWORD2")};
var identifiers=new[]{Env("CN100_TEST_GAME_MAC"),Env("CN100_TEST_GAME_MAC2")};
if(owners.Distinct().Count()!=2||passwords.Distinct().Count()!=2||identifiers.Distinct().Count()!=2||
   owners.Any(x=>!Regex.IsMatch(x,"^fixture_[0-9a-f]{12}$"))||passwords.Any(x=>!Regex.IsMatch(x,"^[0-9a-f]{48}$"))||
   identifiers.Any(x=>!Regex.IsMatch(x,"^[0-9a-f]{12}$")))throw new InvalidDataException("Two generated source identities");
var cfg=new AppConfig();CharStore.InitializeMySql(cfg);
var log=new FileLog(Path.Combine(dir,"adventure-name-source-log"));
var store=new CharStore(cfg,log,Path.Combine(dir,"adventure-name-source-world"));
if(store.Counts()!=(0,0))throw new InvalidDataException("Fresh isolated source");
for(int i=0;i<2;i++)if(!store.CreateAccount(owners[i],passwords[i]))throw new InvalidDataException("Original synthetic account creation");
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
var initial=Capture();var pending=new AuthPending();var auth=new AuthHttpHost(store,log,pending);
using var stop=new CancellationTokenSource();var authLoop=auth.RunAsync(stop.Token);
var listener=new TcpListener(IPAddress.Loopback,0);listener.Start();
var game=new GameServer(cfg,store,log,pending);
var defaults=game.Activities.Read();var settings=game.Activities.Update(defaults.Revision,true,defaults.Events.Select(e=>e with{Enabled=false}).ToArray());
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
    entries.Add(new{Label=label,Account=owner,Index=index,Response=reply,Now=at,Roster=roster.Where(f=>Key(f,0,1363)||Key(f,0,1331)).ToArray()});
    return c;
}

Encoding.RegisterProvider(CodePagesEncodingProvider.Instance);
var encoding=Encoding.GetEncoding(54936);
byte[] Name(string text,params byte[] trailing){
    byte[] bytes=encoding.GetBytes(text);return BitConverter.GetBytes(bytes.Length).Concat(bytes).Concat(trailing).ToArray();
}
byte[] Ack(byte[] body)=>new byte[]{1}.Concat(body.Take(4+BitConverter.ToInt32(body,0))).ToArray();
JsonNode State(object snapshot)=>JsonSerializer.SerializeToNode(snapshot)!;
void AssertRegistration(object before,object after,string owner,string name,long now){
    var old=State(before);var fresh=State(after);
    if(fresh["Revision"]!.GetValue<long>()!=old["Revision"]!.GetValue<long>()+1)
        throw new InvalidDataException("Original registration must commit once");
    foreach(string field in new[]{"Accounts","Characters","Documents"})if(!JsonNode.DeepEquals(old[field],fresh[field]))
        throw new InvalidDataException("Original name touched physical "+field);
    var oldGlobal=JsonNode.Parse(old["Globals"]!.GetValue<string>())!;
    var newGlobal=JsonNode.Parse(fresh["Globals"]!.GetValue<string>())!;
    if(oldGlobal["AdventureGroups"]![owner]!=null||oldGlobal["AdventureAccounts"]![owner]!=null)
        throw new InvalidDataException("Expected a fresh own source registration");
    if(newGlobal["AdventureGroups"]![owner]!.GetValue<string>()!=name)
        throw new InvalidDataException("Original registered name differs");
    var date=DateTimeOffset.FromUnixTimeMilliseconds(now).ToOffset(TimeSpan.FromHours(8));
    var account=newGlobal["AdventureAccounts"]![owner]!;
    if(account["CreatedDate"]!.GetValue<int>()!=date.Year*10000+date.Month*100+date.Day)
        throw new InvalidDataException("Original account profile name date");
    foreach(string field in new[]{"Retired","Extra","Capsule","Redeemed","Settled","Crystals","Coins","Glory","LoginDays"})
        if(account[field]!.GetValue<long>()!=0)throw new InvalidDataException("Original name acquired unrelated assets");
    if(account["ChallengeState"]!.GetValue<string>()!=""||account["AradState"]!.GetValue<string>()!="")
        throw new InvalidDataException("Original name acquired unrelated progress");
    oldGlobal["AdventureGroups"]![owner]=name;
    oldGlobal["AdventureAccounts"]![owner]=account.DeepClone();
    if(!JsonNode.DeepEquals(oldGlobal,newGlobal))throw new InvalidDataException("Original name changed unrelated owner state");
}
async Task Case(NativeClient c,string client,string label,ushort opcode,byte[] body,bool success,string? registration=null){
    var before=Capture();long now=Now();
    var frames=(await c.Exchange(opcode,body)).Where(f=>Key(f,1,opcode)).ToArray();
    if(frames.Length!=1||!frames[0].AsSpan(16).SequenceEqual(success?Ack(body):new byte[]{0,1,0}))
        throw new InvalidDataException("Original name response "+label);
    var after=Capture();
    if(registration==null){
        if(JsonSerializer.Serialize(before)!=JsonSerializer.Serialize(after))throw new InvalidDataException("Original preview/echo mutated durable state "+label);
    }else AssertRegistration(before,after,client.StartsWith("viewer")?viewer:subject,registration,now);
    steps.Add(new{Label=client,Name=label,Opcode=opcode,Body=body,Now=now,Frames=frames,Before=before,After=after,Success=success,Registration=registration});
}
async Task Fault(NativeClient client,byte[] body){
    var before=Capture();long now=Now();bool closed=false;
    using var sql=new MySqlConnection(connection);sql.Open();
    void Run(string command){using var q=new MySqlCommand(command,sql);q.ExecuteNonQuery();}
    Run("CREATE TRIGGER adventure_name_fixture_fault BEFORE UPDATE ON cn100_world FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='original name fixture save fault'");
    var frames=new List<byte[]>();
    try{
        using var timeout=new CancellationTokenSource(TimeSpan.FromSeconds(30));
        await client.Send(1430,body,timeout.Token);await client.Send(637,[],timeout.Token);
        for(int i=0;i<512;i++){
            byte[] frame;
            try{frame=await client.Read(timeout.Token);}catch(IOException){closed=true;break;}catch(SocketException){closed=true;break;}
            if(Key(frame,1,637))break;
            if(Key(frame,1,1430))frames.Add(frame);
        }
    }finally{Run("DROP TRIGGER adventure_name_fixture_fault");}
    var after=Capture();
    if(JsonSerializer.Serialize(before)!=JsonSerializer.Serialize(after)||frames.Any(f=>f[16]==1))
        throw new InvalidDataException("Original failed name commit changed state");
    if(!closed&&frames.Count!=1)throw new InvalidDataException("Original name SQL fault response");
    steps.Add(new{Label="subject",Name="commit-fault",Opcode=1430,Body=body,Now=now,Frames=frames.ToArray(),Before=before,After=after,Success=false,Fault=true,Closed=closed});
}
try{
    using var v=await Open(0,"viewer");using var t=await Open(1,"subject");
    var primary=Name("Team星团");var secondary=Name("Second团");
    await Case(v,"viewer","too-long",1436,Name("12345678901234567"),false);
    await Case(v,"viewer","blank",1436,Name("  "),false);
    await Case(v,"viewer","control",1436,new byte[]{1,0,0,0,0},false);
    await Case(v,"viewer","bad-encoding",1436,new byte[]{1,0,0,0,0x81},false);
    await Case(v,"viewer","negative-length",1436,BitConverter.GetBytes(-1),false);
    await Case(v,"viewer","short",1436,[1,0,0],false);
    await Case(v,"viewer","max-length-preview",1436,Name("1234567890123456"),true);
    await Case(v,"viewer","invalid-confirm-clears",1430,[],false);
    await Case(v,"viewer","max-length-stale-echo",1430,Name("1234567890123456"),true);
    await Case(v,"viewer","preview",1436,primary,true);
    await Case(v,"viewer","mismatched-confirm",1430,Name("OtherName"),true);
    await Case(v,"viewer","stale-echo",1430,primary,true);
    await Case(v,"viewer","preview-trailing",1436,Name("Team星团",9,3),true);
    await Case(v,"viewer","matching-register",1430,Name("Team星团",7),true,"Team星团");
    await Case(v,"viewer","repeated-confirm",1430,primary,true);
    await Case(v,"viewer","already-same-preview",1436,primary,true);
    await Case(v,"viewer","already-same-confirm",1430,primary,true);
    await Case(v,"viewer","rename-rejected",1436,Name("OtherName"),false);
    await Case(v,"viewer","standalone-rename-echo",1430,Name("OtherName"),true);
    await Case(t,"subject","case-folded-conflict",1436,Name("team星团"),false);
    await Case(t,"subject","standalone-conflict-echo",1430,Name("team星团"),true);
    await Case(t,"subject","other-preview",1436,secondary,true);
    await Fault(t,secondary);
    t.Dispose();
    using var t2=await Open(1,"subject-fresh");
    await Case(t2,"subject-fresh","fresh-no-intent",1430,secondary,true);
    await Case(t2,"subject-fresh","fresh-preview",1436,secondary,true);
    await Case(t2,"subject-fresh","fresh-register",1430,secondary,true,"Second团");
    v.Dispose();
    using var v2=await Open(0,"viewer-fresh");
    await Case(v2,"viewer-fresh","relogin-same-preview",1436,primary,true);
    await Case(v2,"viewer-fresh","relogin-different-spelling",1436,Name("team星团"),false);
    if(steps.Count!=28)throw new InvalidDataException("Missing source name cases");
    File.WriteAllBytes(output,JsonSerializer.SerializeToUtf8Bytes(new{SourceCommit=Pin,RustCommit=rust,Initial=initial,Settings=settings,Entries=entries,Steps=steps,Complete=true}));
    Console.WriteLine("CSHARP_ADVENTURE_NAME_PASS cases=28 authentic-list=true registrations=2 fault=true no-assets=true");
}finally{auth.Stop();stop.Cancel();listener.Stop();await authLoop;await gameLoop;}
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
