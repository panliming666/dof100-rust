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
    !Regex.IsMatch(options.Database,"^dnf100_adventure_dual_source_[0-9]+$"))throw new InvalidDataException("Dedicated local source DB");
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
var log=new FileLog(Path.Combine(dir,"adventure-dual-source-log"));
var store=new CharStore(cfg,log,Path.Combine(dir,"adventure-dual-source-world"));
if(store.Counts()!=(0,0))throw new InvalidDataException("Fresh isolated source");
if(!store.CreateAccount(viewer,password))throw new InvalidDataException("Original synthetic account creation");
var first=store.CreateCharacter(viewer,"冒险甲",9,0,CharStore.NormalizeCareer(9,1))??throw new InvalidDataException("Original first own low-level role");
var second=store.CreateCharacter(viewer,"冒险乙",9,1,CharStore.NormalizeCareer(9,1))??throw new InvalidDataException("Original second own low-level role");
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
async Task Select(NativeClient c,string label,byte slot){
    await Setup(c,label,4,[slot,0]);await Setup(c,label,1715,new byte[16]);await Setup(c,label,36,PublicArea());
}
async Task Case(NativeClient c,string label,NativeClient? other,string? peerLabel,string name,byte[] body,bool success=true){
    if(other!=null)await other.Probe(); // drain unrelated normal setup publications before the observed request
    var before=Capture();long now=Now();
    var frames=(await c.Exchange(1395,body)).Where(f=>Key(f,1,1395)||f[0]==0&&Op(f) is 707 or 708 or 13 or 1878 or 1879 or 1880 or 1882 or 1881 or 1883 or 1884 or 1970 or 1969 or 1763).ToArray();
    if(success){
        if(frames.Length!=14||!Key(frames[^1],1,1395)||frames[^1][16]!=1)
            throw new InvalidDataException("Original warm owner overview "+name);
        CheckHeroes(frames.Single(f=>Key(f,0,1880)),0);
    }else if(frames.Length!=1||!Key(frames[0],1,1395)||!frames[0].AsSpan(16).SequenceEqual(new byte[]{0,1,0}))
        throw new InvalidDataException("Original invalid owner request "+name);
    var peerFrames=other==null ? Array.Empty<byte[]>() : await other.Probe();
    if(peerFrames.Length!=0)throw new InvalidDataException("Original unexpected peer output "+name);
    var after=Capture();
    if(JsonSerializer.Serialize(before)!=JsonSerializer.Serialize(after))throw new InvalidDataException("Original own view mutated physical state "+name);
    steps.Add(new{Label=label,PeerLabel=peerLabel,Name=name,Opcode=1395,Body=body,Now=now,Success=success,Frames=frames,Before=before,After=after,PeerSilent=true});
}
// The initial account is made warm only by ordinary authenticated selection
// and clean exit. Verify source inventory/gold and delivery data did not gain
// any reward, and the account has no actual recruitment or introductory gift.
void VerifyWarmNoRewards(object previous,object next){
    var before=JsonSerializer.SerializeToNode(previous)!;
    var after=JsonSerializer.SerializeToNode(next)!;
    CharRow[] Rows(JsonNode node)=>node["Characters"]!.AsArray().Select(raw=>JsonSerializer.Deserialize<CharRow>(raw!.GetValue<string>())!).ToArray();
    var oldRows=Rows(before);var newRows=Rows(after);
    if(oldRows.Length!=2||newRows.Length!=2)throw new InvalidDataException("Original warm prep changed role count");
    foreach(var prior in oldRows){
        var current=newRows.Single(row=>row.Id==prior.Id&&row.AccountId==prior.AccountId);
        if(CharStore.GetGold(prior)!=CharStore.GetGold(current)||
           !CharStore.GetInventory(prior).OrderBy(i=>i.Slot).ThenBy(i=>i.ItemId).ThenBy(i=>i.Count).SequenceEqual(CharStore.GetInventory(current).OrderBy(i=>i.Slot).ThenBy(i=>i.ItemId).ThenBy(i=>i.Count)))
            throw new InvalidDataException("Original warm prep changed role assets");
        var state=JsonNode.Parse(current.StateJson)!.AsObject();
        if(new[]{"pending_arad_conquest_mail","pending_adventure_weekly_mail","pending_title_section_mail"}.Any(state.ContainsKey))
            throw new InvalidDataException("Original warm prep has pending reward");
    }
    if(!JsonNode.DeepEquals(before["Documents"],after["Documents"]))
        throw new InvalidDataException("Original warm prep changed delivery documents");
    var world=JsonNode.Parse(after["Globals"]!.GetValue<string>())!;
    var account=world["AdventureAccounts"]![viewer]!;
    var arad=JsonNode.Parse(account["AradState"]!.GetValue<string>())!;
    var roster=arad["Roster"]!;
    bool ZeroMaterials(JsonNode? node)=>node is JsonObject group?group.All(kv=>ZeroMaterials(kv.Value)):
        node is JsonValue value&&value.TryGetValue<long>(out long number)&&number==0;
    if(arad["TutorialGift"]!.GetValue<bool>()||arad["Recruited"]!.GetValue<bool>()||
       account["Coins"]!.GetValue<int>()!=0||account["Capsule"]!.GetValue<ulong>()!=0||
       !ZeroMaterials(account["Materials"])||
       roster["Mercenaries"]!.AsArray().Count!=0||roster["Capsules"]!.GetValue<int>()!=0||
       roster["LoginPaid"]!.GetValue<int>()!=0||ChallengeLedger.Read(store.AdventureChallengeToken(viewer)).Claimed.Count!=0)
        throw new InvalidDataException("Original warm prep granted reward");
    var heroes=roster["Heroes"]!.AsArray();
    if(heroes.Count!=2||heroes.Any(hero=>hero!["Grade"]!.GetValue<int>()!=5)||
       !heroes.Select(hero=>hero!["Id"]!.GetValue<int>()).Order().SequenceEqual(new[]{(int)first.Id,(int)second.Id}.Order()))
        throw new InvalidDataException("Original warm prep contains unexpected members");
}
try{
    var beforeWarm=Capture();
    using(var preparedFirst=await Open(0,"prepare-first")){
        await Select(preparedFirst,"prepare-first",0);
        using(var preparedSecond=await Open(1,"prepare-second")){
            await Select(preparedSecond,"prepare-second",1);
            if(!game.IsOnline(first.Id)||!game.IsOnline(second.Id))throw new InvalidDataException("Original dual authenticated owners not online");
            await Exit(preparedSecond,second.Id);
        }
        await Exit(preparedFirst,first.Id);
    }
    var initial=Capture();
    VerifyWarmNoRewards(beforeWarm,initial);
    entries.Clear();steps.Clear();
    using var v=await Open(0,"first");
    await Select(v,"first",0);
    await Case(v,"first",null,null,"solo-first",BitConverter.GetBytes((ushort)first.Id));
    using var t=await Open(1,"second");
    await Select(t,"second",1);
    if(!game.IsOnline(first.Id)||!game.IsOnline(second.Id))throw new InvalidDataException("Original dual authenticated owners not online");
    await Case(v,"first",t,"second","dual-first-owner",BitConverter.GetBytes((ushort)first.Id));
    await Case(t,"second",v,"first","dual-second-owner",BitConverter.GetBytes((ushort)second.Id));
    await Case(v,"first",t,"second","dual-first-default",[0,0]);
    await Case(t,"second",v,"first","dual-second-universal",[255,255]);
    await Case(v,"first",t,"second","dual-malformed",[],false);
    await Setup(t,"second",7,[]);
    await Case(v,"first",null,null,"other-returned-roster",[0,0]);
    await Select(t,"second",1);
    if(!game.IsOnline(first.Id)||!game.IsOnline(second.Id))throw new InvalidDataException("Original dual reselected owners not online");
    await Case(v,"first",t,"second","dual-reselected-first",[0,0]);
    await Case(t,"second",v,"first","dual-reselected-second",[0,0]);
    await Exit(t,second.Id);
    steps.Add(new{Label="second",Opcode=0,Body=Array.Empty<byte>(),Now=Now(),Disconnect=true});
    await Case(v,"first",null,null,"other-disconnected",[0,0]);
    int sourceCases=steps.Count(s=>JsonSerializer.SerializeToElement(s).TryGetProperty("Before",out _));
    if(sourceCases!=10)throw new InvalidDataException("Missing real source dual cases");
    File.WriteAllBytes(output,JsonSerializer.SerializeToUtf8Bytes(new{SourceCommit=Pin,RustCommit=rust,Initial=initial,Settings=settings,Entries=entries,Steps=steps,Cases=sourceCases,PrewarmNoRewards=true,Complete=true}));
    Console.WriteLine("CSHARP_ADVENTURE_DUAL_PASS cases=10 dual-peer-silent=7 no-writes=true actual-auth=true warm-source=true no-reward=true");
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
