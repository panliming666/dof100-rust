using System.Buffers.Binary;
using System.Net;
using System.Net.Sockets;
using System.Text;
using System.Text.Json;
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
    !Regex.IsMatch(options.Database,"^dnf100_adventure_party_public_source_[0-9]+$"))throw new InvalidDataException("Dedicated local source DB");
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
var log=new FileLog(Path.Combine(dir,"party-public-source-log"));
var store=new CharStore(cfg,log,Path.Combine(dir,"party-public-source-world"));
if(store.Counts()!=(0,0))throw new InvalidDataException("Fresh isolated source");
for(int i=0;i<2;i++)if(!store.CreateAccount(owners[i],passwords[i]))throw new InvalidDataException("Original synthetic account creation");
if(!store.RegisterAdventureName(viewer,"观者冒险团",preview:false)||!store.RegisterAdventureName(subject,"公开冒险团",preview:false))throw new InvalidDataException("Original synthetic public team names");
var vr=store.CreateCharacter(viewer,"同城观者",9,0,CharStore.NormalizeCareer(9,1))??throw new InvalidDataException("Original viewer role");
var sr=store.CreateCharacter(subject,"同城队员",9,0,CharStore.NormalizeCareer(9,1))??throw new InvalidDataException("Original subject role");
var sibling=store.CreateCharacter(subject,"同城二号",9,1,CharStore.NormalizeCareer(9,1))??throw new InvalidDataException("Original other role");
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
    entries.Add(new{Label=label,Account=owner,Response=reply,Now=at});
    return c;
}
byte[] Area(byte area){var b=new byte[20];BitConverter.GetBytes(38u).CopyTo(b,0);b[4]=area;BitConverter.GetBytes((ushort)(area==1?450:area==2?300:622)).CopyTo(b,5);BitConverter.GetBytes((ushort)(area==1?234:area==2?250:196)).CopyTo(b,7);b[9]=5;return b;}
async Task Setup(NativeClient c,string label,ushort opcode,byte[] body){
    long at=Now();var frames=await c.Exchange(opcode,body);
    if((opcode is 4 or 10 or 11 or 12 or 13) && !frames.Any(f=>Key(f,1,opcode)&&f[16]==1))
        throw new InvalidDataException("Original fixture setup did not succeed "+opcode);
    steps.Add(new{Label=label,Opcode=opcode,Body=body,Now=at,Query=false});
}
const int BlockAt=16+19;
byte[] PublicProfile(byte[] frame,int target){
    if(frame.Length<BlockAt+0x1d68||!Key(frame,1,1395)||frame[15]!=0||frame[16]!=1||
       BitConverter.ToUInt16(frame,17)!=target||BitConverter.ToUInt32(frame,31)!=0x1d68)
        throw new InvalidDataException("Original actual public visit profile layout");
    // PRD deliberately differs from source for visitor privacy. The original
    // source response is checked above, then only the identified public block
    // ranges are copied into the proof. No raw private visitor packet is exported.
    var projected=(byte[])frame.Clone();
    Array.Clear(projected,19,4); // account creation fallback date
    Array.Clear(projected,BlockAt,0x1d68);
    foreach(var range in new (int Start,int End)[]{(0,4),(8,0x10),(0x10,0x14),(0x20,0x28),(0x38,0x3a),(0x3c,0x40),(0x44,0x46),(0x1d0c,0x1d14)})
        Array.Copy(frame,BlockAt+range.Start,projected,BlockAt+range.Start,range.End-range.Start);
    for(int i=0;i<100;i++)foreach(var field in new (int Start,int End)[]{(0,2),(4,41),(42,43),(44,46),(48,52)})
        Array.Copy(frame,BlockAt+0x48+i*52+field.Start,projected,BlockAt+0x48+i*52+field.Start,field.End-field.Start);
    for(int i=0;i<20;i++)projected[BlockAt+0x1cc0+i*3]=frame[BlockAt+0x1cc0+i*3];
    BinaryPrimitives.WriteUInt32LittleEndian(projected.AsSpan(7),Wire.Checksum(projected.AsSpan(11)));
    return projected;
}
async Task Query(NativeClient c,string label,string name,int target,bool success){
    var body=BitConverter.GetBytes(checked((ushort)target));long at=Now();var before=Capture();
    var response=await c.Exchange(1395,body);
    var scoped=response.Where(f=>Key(f,0,1773)||Key(f,1,1395)).ToArray();
    if(success){
        if(scoped.Length!=2||!Key(scoped[0],0,1773))throw new InvalidDataException("Original public visit order "+name);
        scoped[1]=PublicProfile(scoped[1],target);
    }else if(scoped.Length!=1||!Key(scoped[0],1,1395)||!scoped[0].AsSpan(16).SequenceEqual(new byte[]{0,1,0}))
        throw new InvalidDataException("Original invalid visitor rejection "+name);
    var after=Capture();
    if(JsonSerializer.Serialize(before)!=JsonSerializer.Serialize(after))throw new InvalidDataException("Original visit changed physical state "+name);
    steps.Add(new{Label=label,Name=name,Opcode=1395,Body=body,Now=at,Query=true,Frames=scoped,Before=before,After=after,Success=success});
}
// Explicit Native-only policy check: source's party visibility is broader; do not
// execute a source visit into a private room or represent this as source proof.
void NativePrivate(string label,string name,int target){
    steps.Add(new{Label=label,Name=name,Opcode=1395,Body=BitConverter.GetBytes(checked((ushort)target)),
        Now=Now(),Query=true,Success=false,NativeOnly=true});
}
byte[] CreateParty(){var b=new byte[15];b[1]=1;b[2]=4;return b;}
byte[] Invite(int target)=>BitConverter.GetBytes(checked((ushort)target)).Concat(new byte[11]).ToArray();
byte[] Accept(int sender)=>BitConverter.GetBytes(checked((ushort)sender)).Concat(new byte[5]).ToArray();
async Task Join(NativeClient v,NativeClient t,int target){
    await Setup(v,"viewer",10,Invite(target));
    await Setup(t,"subject",11,Accept(vr.Id));
}
async Task ToOtherPublicArea(NativeClient t,bool privateChecks,int target){
    await Setup(t,"subject",36,Area(1));
    if(privateChecks){NativePrivate("viewer","private-target",target);NativePrivate("subject","private-viewer",vr.Id);}
    await Setup(t,"subject",35,[194,1,74,1,2,0,0]);
    await Setup(t,"subject",36,Area(2));
}
try{
    using var v=await Open(0,"viewer");using var t=await Open(1,"subject");
    await Setup(v,"viewer",4,[0,0]);await Setup(v,"viewer",1715,new byte[16]);await Setup(t,"subject",4,[0,0]);await Setup(t,"subject",1715,new byte[16]);
    await Setup(v,"viewer",36,Area(0));await Setup(t,"subject",36,Area(0));
    await Query(v,"viewer","same-town-smoke",sr.Id,true);
    await Setup(v,"viewer",12,CreateParty());
    await Join(v,t,sr.Id);
    await Query(v,"viewer","same-town-party",sr.Id,true);
    await ToOtherPublicArea(t,true,sr.Id);
    await Query(v,"viewer","same-party-cross-public",sr.Id,true);
    await Query(t,"subject","same-party-cross-public-reverse",vr.Id,true);
    await Query(v,"viewer","inactive-sibling",sibling.Id,false);
    await Setup(t,"subject",13,new byte[4]);
    await Query(v,"viewer","left-party",sr.Id,false);
    await Query(t,"subject","left-party-reverse",vr.Id,false);
    await Setup(t,"subject",7,[]);
    await Setup(t,"subject",4,[1,0]);await Setup(t,"subject",1715,new byte[16]);await Setup(t,"subject",36,Area(0));
    await Query(v,"viewer","old-role",sr.Id,false);
    await Query(v,"viewer","new-visible-role",sibling.Id,true);
    await Join(v,t,sibling.Id);
    await ToOtherPublicArea(t,false,sibling.Id);
    await Query(v,"viewer","old-role-new-party",sr.Id,false);
    await Query(v,"viewer","new-current-party-cross-public",sibling.Id,true);
    t.Dispose();for(int i=0;i<100&&game.IsOnline(sibling.Id);i++)await Task.Delay(20);
    if(game.IsOnline(sibling.Id))throw new InvalidDataException("Original target did not retire");
    steps.Add(new{Label="subject",Opcode=0,Body=Array.Empty<byte>(),Now=Now(),Query=false,Disconnect=true});
    await Query(v,"viewer","subject-disconnected",sibling.Id,false);
    File.WriteAllBytes(output,JsonSerializer.SerializeToUtf8Bytes(new{SourceCommit=Pin,RustCommit=rust,Initial=initial,Settings=settings,Entries=entries,Steps=steps,Complete=true,Queries=12,NativeDefenses=2,IntentionalSourcePrivacyDifference=true}));
    Console.WriteLine("CSHARP_ADVENTURE_PARTY_PUBLIC_PASS queries=12 ordinary-party=true privacy-projection=true pure-read=true");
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
