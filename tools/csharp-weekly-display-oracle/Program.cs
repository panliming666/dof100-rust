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
    !Regex.IsMatch(options.Database,"^dnf100_weekly_display_source_[0-9]+$"))throw new InvalidDataException("Dedicated local source DB");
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
var log=new FileLog(Path.Combine(dir,"weekly-display-source-log"));
var store=new CharStore(cfg,log,Path.Combine(dir,"weekly-display-source-world"));
if(store.Counts()!=(0,0))throw new InvalidDataException("Fresh isolated source");
for(int i=0;i<2;i++)if(!store.CreateAccount(owners[i],passwords[i]))throw new InvalidDataException("Original synthetic account creation");
var first=store.CreateCharacter(viewer,"周账本甲",9,0,CharStore.NormalizeCareer(9,1))??throw new InvalidDataException("Original own role");
var sibling=store.CreateCharacter(viewer,"周账本乙",9,1,CharStore.NormalizeCareer(9,1))??throw new InvalidDataException("Original own second role");
var foreign=store.CreateCharacter(subject,"外账号角色",9,0,CharStore.NormalizeCareer(9,1))??throw new InvalidDataException("Original other owner role");
if(new[]{first,sibling,foreign}.Any(row=>row.Level>=95))throw new InvalidDataException("Only original low-level roles");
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
    entries.Add(new{Label=label,Account=owner,Index=index,Response=reply,Now=at});
    return c;
}

Encoding.RegisterProvider(CodePagesEncodingProvider.Instance);
var encoding=Encoding.GetEncoding(54936);
byte[] Counts(byte region,byte column,params string[] names){
    var body=new List<byte>{region,column,(byte)names.Length};
    foreach(var name in names){var raw=encoding.GetBytes(name);body.AddRange(BitConverter.GetBytes(raw.Length));body.AddRange(raw);}
    return body.ToArray();
}
JsonNode State(object snapshot)=>JsonSerializer.SerializeToNode(snapshot)!;
void AssertPreference(object before,object after,byte[] body){
    var old=State(before);var fresh=State(after);
    if(fresh["Revision"]!.GetValue<long>()!=old["Revision"]!.GetValue<long>()+1)throw new InvalidDataException("Original weekly preference must commit once");
    foreach(string field in new[]{"Accounts","Characters","Documents"})if(!JsonNode.DeepEquals(old[field],fresh[field]))throw new InvalidDataException("Original weekly preference touched role assets");
    var oldGlobal=JsonNode.Parse(old["Globals"]!.GetValue<string>())!;
    var newGlobal=JsonNode.Parse(fresh["Globals"]!.GetValue<string>())!;
    var data=newGlobal["AdventureAccounts"]![viewer]!;
    if(data["WeeklyDungeons"]!.GetValue<string>()!=Convert.ToBase64String(body))throw new InvalidDataException("Original weekly preference physical value");
    oldGlobal["AdventureAccounts"]![viewer]!["WeeklyDungeons"]=data["WeeklyDungeons"]!.DeepClone();
    if(!JsonNode.DeepEquals(oldGlobal,newGlobal))throw new InvalidDataException("Original weekly preference changed unrelated account state");
}
async Task Setup(NativeClient c,string label,ushort opcode,byte[] body,byte[]? selection=null){
    long at=Now();var frames=await c.Exchange(opcode,body);
    var selected=frames.Where(f=>Key(f,0,708)).ToArray();
    if(opcode==4){
        if(!frames.Any(f=>Key(f,1,4)&&f[16]==1)||selected.Length!=1||!selected[0].AsSpan(16).SequenceEqual(selection))
            throw new InvalidDataException("Original C4 weekly preference publication");
    }
    steps.Add(new{Label=label,Opcode=opcode,Body=body,Now=at,Setup=true,Frames=selected});
}
async Task Case(NativeClient c,string client,string name,ushort opcode,byte[] body,bool success,bool write=false,bool silent=false){
    var before=Capture();long now=Now();var frames=(await c.Exchange(opcode,body))
        .Where(f=>Key(f,1,opcode)||Key(f,0,705)||Key(f,0,706)||Key(f,0,708)).ToArray();
    if(silent){if(frames.Length!=0)throw new InvalidDataException("Original unselected weekly silence "+name);}
    else if(!success){
        var expected=opcode==782?new byte[]{0,1,0,body.Length>0?body[0]:(byte)0,body.Length>1?body[1]:(byte)28,0}:new byte[]{0,1,0};
        if(frames.Length!=1||!Key(frames[0],1,opcode)||!frames[0].AsSpan(16).SequenceEqual(expected))throw new InvalidDataException("Original weekly rejection "+name);
    }else if(opcode==781){
        if(frames.Length!=1||!Key(frames[0],0,705)||frames[0][16]!=body[0]||frames[0][17]!=2)throw new InvalidDataException("Original own roster display");
    }else if(opcode==782){
        if(frames.Length!=2||!Key(frames[0],1,782)||!frames[0].AsSpan(16).SequenceEqual(new byte[]{1})||!Key(frames[1],0,706)||
           frames[1][16]!=body[0]||frames[1][17]!=body[2])throw new InvalidDataException("Original weekly counts order "+name);
        int offset=18;
        for(int i=0;i<body[2];i++){
            int size=BitConverter.ToInt32(frames[1],offset);offset+=4+size;
            if(size<1||size>=30||offset+252>frames[1].Length||frames[1].AsSpan(offset,252).ToArray().Any(b=>b!=0))
                throw new InvalidDataException("Original actual below95 record must be zero");
            offset+=252;
        }
        if(offset!=frames[1].Length)throw new InvalidDataException("Original counts length");
    }else if(frames.Length!=1||!Key(frames[0],0,708)||!frames[0].AsSpan(16).SequenceEqual(body))
        throw new InvalidDataException("Original weekly preference response "+name);
    var after=Capture();
    if(write)AssertPreference(before,after,body);
    else if(JsonSerializer.Serialize(before)!=JsonSerializer.Serialize(after))throw new InvalidDataException("Original read/repeat mutated state "+name);
    steps.Add(new{Label=client,Name=name,Opcode=opcode,Body=body,Now=now,Frames=frames,Before=before,After=after,Success=success,Write=write,Silent=silent});
}
async Task Fault(NativeClient client,byte[] body){
    var before=Capture();long now=Now();bool closed=false;
    using var sql=new MySqlConnection(connection);sql.Open();
    void Run(string command){using var q=new MySqlCommand(command,sql);q.ExecuteNonQuery();}
    Run("CREATE TRIGGER weekly_display_fault BEFORE UPDATE ON cn100_world FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='weekly preference fixture save fault'");
    var frames=new List<byte[]>();
    try{
        using var timeout=new CancellationTokenSource(TimeSpan.FromSeconds(30));
        await client.Send(783,body,timeout.Token);await client.Send(637,[],timeout.Token);
        for(int i=0;i<512;i++){
            byte[] frame;
            try{frame=await client.Read(timeout.Token);}catch(IOException){closed=true;break;}catch(SocketException){closed=true;break;}
            if(Key(frame,1,637))break;
            if(Key(frame,0,708)||Key(frame,1,783))frames.Add(frame);
        }
    }finally{Run("DROP TRIGGER weekly_display_fault");}
    var after=Capture();
    if(JsonSerializer.Serialize(before)!=JsonSerializer.Serialize(after)||frames.Any(f=>Key(f,0,708)))throw new InvalidDataException("Original failed preference changed state");
    if(!closed&&frames.Count!=1)throw new InvalidDataException("Original weekly SQL fault response");
    steps.Add(new{Label="viewer",Name="preference-fault",Opcode=783,Body=body,Now=now,Frames=frames.ToArray(),Before=before,After=after,Success=false,Fault=true,Closed=closed,Write=false});
}
byte[] defaultsSelection=[27,26,19,22,24];
byte[] custom=[255,255,0,17,27];
byte[] empty=[255,255,255,255,255];
try{
    using var v=await Open(0,"viewer");using var t=await Open(1,"subject");
    await Case(t,"subject","unselected-counts",782,Counts(0,28,foreign.Name),false,silent:true);
    await Case(t,"subject","unselected-preference",783,custom,false,silent:true);
    await Setup(v,"viewer",4,[0,0],defaultsSelection);await Setup(v,"viewer",1715,new byte[16]);
    await Case(v,"viewer","own-roster",781,[9],true);
    await Case(v,"viewer","own-two-low",782,Counts(9,28,sibling.Name,first.Name),true);
    await Case(v,"viewer","one-low",782,Counts(0,0,first.Name),true);
    await Case(v,"viewer","short-counts",782,[],false);
    await Case(v,"viewer","invalid-column",782,Counts(9,29,first.Name),false);
    await Case(v,"viewer","zero-names",782,[9,28,0],false);
    await Case(v,"viewer","too-many",782,[9,28,15],false);
    await Case(v,"viewer","duplicate-name",782,Counts(9,28,first.Name,first.Name),false);
    await Case(v,"viewer","other-account-name",782,Counts(9,28,foreign.Name),false);
    await Case(v,"viewer","unknown-name",782,Counts(9,28,"不存在"),false);
    await Case(v,"viewer","invalid-length",782,[9,28,1,255,255,255,255],false);
    await Case(v,"viewer","trailing",782,Counts(9,28,first.Name).Concat(new byte[]{4}).ToArray(),false);
    await Case(v,"viewer","bad-encoding",782,[9,28,1,1,0,0,0,0x81],false);
    await Case(v,"viewer","short-selection",783,[1,0],false);
    await Case(v,"viewer","retired-index",783,[2,255,255,255,255],false);
    await Case(v,"viewer","duplicate-column",783,[0,0,255,255,255],false);
    await Case(v,"viewer","explicit-default",783,defaultsSelection,true,true);
    await Case(v,"viewer","repeat-default",783,defaultsSelection,true);
    await Case(v,"viewer","custom-empty-slots",783,custom,true,true);
    await Case(v,"viewer","repeat-custom",783,custom,true);
    await Fault(v,empty);v.Dispose();
    using var v2=await Open(0,"viewer-fresh");
    await Setup(v2,"viewer-fresh",4,[0,0],custom);await Setup(v2,"viewer-fresh",1715,new byte[16]);
    await Case(v2,"viewer-fresh","fresh-counts",782,Counts(9,28,sibling.Name,first.Name),true);
    await Case(v2,"viewer-fresh","fresh-repeat-custom",783,custom,true);
    await Case(v2,"viewer-fresh","all-empty",783,empty,true,true);
    await Case(v2,"viewer-fresh","repeat-empty",783,empty,true);
    if(steps.Count(s=>JsonSerializer.SerializeToElement(s).GetProperty("Opcode").GetUInt16() is 781 or 782 or 783)!=27)
        throw new InvalidDataException("Missing source weekly display cases");
    File.WriteAllBytes(output,JsonSerializer.SerializeToUtf8Bytes(new{SourceCommit=Pin,RustCommit=rust,Initial=initial,Settings=settings,Entries=entries,Steps=steps,Complete=true}));
    Console.WriteLine("CSHARP_WEEKLY_DISPLAY_PASS cases=27 low-level=true preferences=3 fault=true no-assets=true");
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
