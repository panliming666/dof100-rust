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
    !Regex.IsMatch(options.Database,"^dnf100_arad_region_source_[0-9]+$"))throw new InvalidDataException("Dedicated local source DB");
string output=Path.GetFullPath(args[0]),dir=Path.GetDirectoryName(output)!;Directory.CreateDirectory(dir);
string Env(string key)=>Environment.GetEnvironmentVariable(key)??throw new InvalidDataException("Generated synthetic identity required");
var viewer=Env("CN100_TEST_GAME_OWNER");
var owners=new[]{viewer};
var passwords=new[]{Env("CN100_TEST_GAME_PASSWORD")};
var identifiers=new[]{Env("CN100_TEST_GAME_MAC")};
if(!Regex.IsMatch(viewer,"^fixture_[0-9a-f]{12}$")||!Regex.IsMatch(passwords[0],"^[0-9a-f]{48}$")||!Regex.IsMatch(identifiers[0],"^[0-9a-f]{12}$"))
    throw new InvalidDataException("One generated source identity required");
var cfg=new AppConfig();CharStore.InitializeMySql(cfg);
var log=new FileLog(Path.Combine(dir,"arad-region-source-log"));
var store=new CharStore(cfg,log,Path.Combine(dir,"arad-region-source-world"));
if(store.Counts()!=(0,0))throw new InvalidDataException("Fresh isolated source");
for(int i=0;i<owners.Length;i++)if(!store.CreateAccount(owners[i],passwords[i]))throw new InvalidDataException("Original synthetic account creation");
var first=store.CreateCharacter(viewer,"冒险观者",9,0,CharStore.NormalizeCareer(9,1))??throw new InvalidDataException("Original own low-level role");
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


JsonNode Globals(object snapshot)=>JsonNode.Parse(JsonSerializer.SerializeToNode(snapshot)!["Globals"]!.GetValue<string>())!;
JsonNode Arad(JsonNode world)=>JsonNode.Parse(world["AdventureAccounts"]![viewer]!["AradState"]!.GetValue<string>())!;
void CheckHeroes(byte[] frame,byte region){
    if(!Key(frame,0,1880)||frame.Length<24)throw new InvalidDataException("Original owned hero region notification");
    int count=BitConverter.ToInt32(frame,20);
    if(count<=0||frame.Length!=24+69*count)throw new InvalidDataException("Original owned member list");
    for(int i=0;i<count;i++)if(frame[24+69*i]!=region)throw new InvalidDataException("Original owned member region not selected");
}
async Task Setup(NativeClient c,string label,ushort opcode,byte[] body){
    long at=Now();var frames=await c.Exchange(opcode,body);
    var selected=frames.Where(f=>Key(f,0,1880)).ToArray();
    if(opcode==4){
        if(!frames.Any(f=>Key(f,1,4)&&f[16]==1)||selected.Length!=1)throw new InvalidDataException("Original C4 hero display");
        CheckHeroes(selected[0],0);
    }
    steps.Add(new{Label=label,Opcode=opcode,Body=body,Now=at,Setup=true,Frames=selected});
}
async Task Exit(NativeClient client){
    using var timeout=new CancellationTokenSource(TimeSpan.FromSeconds(20));
    await client.Send(3,[0],timeout.Token);
    if(!Key(await client.Read(timeout.Token),1,3))throw new InvalidDataException("Original clean owner logout");
    client.Dispose();
    for(int i=0;i<100&&game.IsOnline(first.Id);i++)await Task.Delay(20);
    if(game.IsOnline(first.Id))throw new InvalidDataException("Original owner did not retire");
}
async Task AcquireOriginalGift(NativeClient c){
    await c.Exchange(4,[0,0]);await c.Exchange(1715,new byte[16]);
    var before=Globals(Capture());var state=Arad(before);
    var account=before["AdventureAccounts"]![viewer]!;
    if(state["TutorialGift"]!.GetValue<bool>()||account["Materials"]!["Ticket"]!.GetValue<int>()!=0)
        throw new InvalidDataException("Expected original unclaimed tutorial gift");
    var frames=await c.Exchange(1800,[0]);
    if(!frames.Any(f=>Key(f,1,1800)&&f[16]==1))throw new InvalidDataException("Actual original introduction gift failed");
    var after=Globals(Capture());var newState=Arad(after);
    var latest=after["AdventureAccounts"]![viewer]!;
    state["TutorialGift"]=true;
    if(!JsonNode.DeepEquals(state,newState)||latest["Materials"]!["Ticket"]!.GetValue<int>()!=10)
        throw new InvalidDataException("Actual original introduction receipt not exact");
    account["Materials"]!["Ticket"]=10;account["AradState"]=latest["AradState"]!.DeepClone();
    if(!JsonNode.DeepEquals(before,after))throw new InvalidDataException("Original gift changed unrelated account state");
}
async Task Case(NativeClient c,string label,string name,ushort opcode,byte[] body,byte region,bool success=true){
    var before=Capture();long now=Now();
    var frames=(await c.Exchange(opcode,body)).Where(f=>Key(f,1,opcode)||f[0]==0&&Op(f) is 707 or 708 or 13 or 1878 or 1879 or 1880 or 1882 or 1881 or 1883 or 1884 or 1970 or 1969 or 1763).ToArray();
    if(!success){
        if(frames.Length!=1||!Key(frames[0],1,opcode)||!frames[0].AsSpan(16).SequenceEqual(new byte[]{0,1,0}))
            throw new InvalidDataException("Original invalid region request "+name);
    }else{
        if(opcode==1800){
            if(frames.Length!=3||!Key(frames[0],0,1880)||!Key(frames[1],0,1883)||!Key(frames[2],1,1800)||frames[2][16]!=1)
                throw new InvalidDataException("Original warm region selection order "+name);
        }else if(frames.Length!=14||!Key(frames[^1],1,1395)||frames[^1][16]!=1)
            throw new InvalidDataException("Original warm owner overview "+name);
        CheckHeroes(frames.Single(f=>Key(f,0,1880)),region);
    }
    var after=Capture();
    if(JsonSerializer.Serialize(before)!=JsonSerializer.Serialize(after))throw new InvalidDataException("Original region view mutated physical state "+name);
    steps.Add(new{Label=label,Name=name,Opcode=opcode,Body=body,Now=now,Region=region,Success=success,Frames=frames,Before=before,After=after});
}
void Policy(string name,ushort opcode,byte[] body){
    // This is an explicitly narrower native defense, not a source replay.
    // The actual source session stays in its previously selected legal region.
    steps.Add(new{Label="viewer",Name=name,Opcode=opcode,Body=body,Now=Now(),NativeOnly=true,Success=false,Region=1});
}
try{
    using(var prepared=await Open(0,"prepare")){await AcquireOriginalGift(prepared);await Exit(prepared);}
    entries.Clear();var initial=Capture();
    using var v=await Open(0,"viewer");
    await Setup(v,"viewer",4,[0,0]);await Setup(v,"viewer",1715,new byte[16]);
    await Case(v,"viewer","initial-owner",1395,BitConverter.GetBytes((ushort)first.Id),0);
    await Case(v,"viewer","region-one",1800,[1],1);
    Policy("unknown-nine",1800,[9]);Policy("unknown-max",1800,[255]);
    Policy("nondefault-login-reward",1805,[]);
    Policy("nondefault-skill-write",1795,[4,0,0,0,0,0]);
    Policy("nondefault-weekly-write",783,[255,255,255,255,255]);
    await Case(v,"viewer","owner-one",1395,[0,0],1);
    await Case(v,"viewer","region-two",1800,[2],2);
    await Case(v,"viewer","repeat-two",1800,[2],2);
    await Case(v,"viewer","owner-two",1395,[255,255],2);
    await Case(v,"viewer","region-eight",1800,[8],8);
    await Case(v,"viewer","owner-eight",1395,BitConverter.GetBytes((ushort)first.Id),8);
    await Case(v,"viewer","malformed",1800,[],8,false);
    await Case(v,"viewer","owner-still-eight",1395,[0,0],8);
    await Case(v,"viewer","return-default",1800,[0],0);
    await Case(v,"viewer","owner-default",1395,[0,0],0);
    await Case(v,"viewer","region-before-roster",1800,[1],1);
    await Setup(v,"viewer",7,[]);await Setup(v,"viewer",4,[0,0]);await Setup(v,"viewer",1715,new byte[16]);
    await Case(v,"viewer","roster-reset",1395,[0,0],0);
    await Case(v,"viewer","region-before-exit",1800,[2],2);
    await Exit(v);
    steps.Add(new{Label="viewer",Opcode=0,Body=Array.Empty<byte>(),Now=Now(),Disconnect=true});
    using var fresh=await Open(0,"viewer-fresh");
    await Setup(fresh,"viewer-fresh",4,[0,0]);await Setup(fresh,"viewer-fresh",1715,new byte[16]);
    await Case(fresh,"viewer-fresh","fresh-reset",1395,[0,0],0);
    await Case(fresh,"viewer-fresh","fresh-default-repeat",1800,[0],0);
    int sourceCases=steps.Count(s=>JsonSerializer.SerializeToElement(s).TryGetProperty("Before",out _));
    if(sourceCases!=17)throw new InvalidDataException("Missing real source region cases");
    File.WriteAllBytes(output,JsonSerializer.SerializeToUtf8Bytes(new{SourceCommit=Pin,RustCommit=rust,Initial=initial,Settings=settings,Entries=entries,Steps=steps,GiftObtained=true,Cases=sourceCases,Complete=true}));
    Console.WriteLine("CSHARP_ARAD_REGION_PASS cases=17 gift-source=true no-writes=true region-view=true");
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
