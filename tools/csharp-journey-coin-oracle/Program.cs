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
if(options.Server!="127.0.0.1"||options.Port!=33360||options.UserID!="cn100_audit"||string.IsNullOrEmpty(options.Password)||!Regex.IsMatch(options.Database,"^dnf100_journey_coin_source_[0-9]+$"))throw new InvalidDataException("Dedicated loopback fixture required");
string output=Path.GetFullPath(args[0]),dir=Path.GetDirectoryName(output)!;
Directory.CreateDirectory(dir);
var cfg=new AppConfig();CharStore.InitializeMySql(cfg);
var log=new FileLog(Path.Combine(dir,"coin-source-log"));
var store=new CharStore(cfg,log,Path.Combine(dir,"coin-source-world"));
if(store.Counts()!=(0,0)||!store.CreateAccount("tcp_account","tcp-test-only")||!store.CreateAccount("foreign_account","tcp-test-only"))throw new InvalidDataException("Source accounts required");
var row=store.CreateCharacter("tcp_account","土罐金币",9,0,CharStore.NormalizeCareer(9,1))??throw new InvalidDataException("Source first role");
var sibling=store.CreateCharacter("tcp_account","共享金币",9,1,CharStore.NormalizeCareer(9,1))??throw new InvalidDataException("Source sibling role");
var foreign=store.CreateCharacter("foreign_account","异号金币",9,0,CharStore.NormalizeCareer(9,1))??throw new InvalidDataException("Source foreign role");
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
festival["Journey"]!["Power"]=190;
auction["Festivals"]!["tcp_account"]=festival;
store.ReadNativeDocument("auction-mailbox");
store.SaveNativeDocument("auction-mailbox",JsonSerializer.SerializeToUtf8Bytes(JsonSerializer.Deserialize(auction.ToJsonString(),auctionType),auctionType));
// The existing account material balance is populated via original AdventureData.
var adventureMethod=typeof(CharStore).GetMethod("AdventureData",BindingFlags.Instance|Hidden)!;
var saveAdventure=typeof(CharStore).GetMethod("SaveAdventureData",BindingFlags.Instance|Hidden)!;
var old=adventureMethod.Invoke(store,["tcp_account"])!;
var data=JsonSerializer.SerializeToNode(old)!.AsObject();
data["Materials"]!["Festival"]!["DanjinCoin"]=5;
saveAdventure.Invoke(store,["tcp_account",JsonSerializer.Deserialize(data.ToJsonString(),old.GetType())]);
var initial=Capture();
var pending=new AuthPending();var auth=new AuthHttpHost(store,log,pending);
using var stop=new CancellationTokenSource();var authLoop=auth.RunAsync(stop.Token);
var listener=new TcpListener(IPAddress.Loopback,0);listener.Start();
var game=new GameServer(cfg,store,log,pending);
var defaults=game.Activities.Read();
var settings=game.Activities.Update(defaults.Revision,true,defaults.Events.Select(e=>e with{Enabled=e.Id==389}).ToArray());
var gameLoop=game.RunAsync(listener,stop.Token);
var sessions=new List<object>();var cases=new List<object>();
byte[] Claim(uint id,int slot)=>BitConverter.GetBytes(id).Concat(BitConverter.GetBytes(slot)).ToArray();
byte[] Extract(ulong id)=>BitConverter.GetBytes(1u).Concat(BitConverter.GetBytes(id)).ToArray();
static ushort Opcode(byte[] f)=>BinaryPrimitives.ReadUInt16LittleEndian(f.AsSpan(1));
static bool AccountMaterials(byte[] f)=>f[0]==0&&Opcode(f)==13&&f[16]==44;
async Task<NativeClient> Open(string account)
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
    sessions.Add(new{Account=account,LoginBody=loginBody,LoginReply=loginReply,RosterFrames=roster.Where(f=>Opcode(f)==108).ToArray()});
    return c;
}
void Fault(string fault,bool add)
{
    if(fault=="")return;
    using var sql=new MySqlConnection(connection);sql.Open();
    string statement=!add?"DROP TRIGGER coin_fault":fault=="world"?
        "CREATE TRIGGER coin_fault BEFORE UPDATE ON cn100_world FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='actual coin wallet fail'":
        "CREATE TRIGGER coin_fault BEFORE UPDATE ON cn100_documents FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='actual coin header fail'";
    using var cmd=new MySqlCommand(statement,sql);cmd.ExecuteNonQuery();
}
async Task Case(NativeClient c,string account,string title,ushort op,byte[] body,string fault="")
{
    if(op is 95 or 680){int ms=DateTimeOffset.UtcNow.Millisecond;if(ms>600)await Task.Delay(1100-ms);}
    var before=Capture();long now=DateTimeOffset.UtcNow.ToUnixTimeMilliseconds();Fault(fault,true);
    byte[][] frames;try{frames=await c.Exchange(op,body);}finally{Fault(fault,false);}
    var after=Capture();long end=DateTimeOffset.UtcNow.ToUnixTimeMilliseconds();
    var selected=frames.Where(f=>op switch{
        4=>AccountMaterials(f)||Opcode(f) is 1331 or 1292 or 1785 or 108,
        7=>Opcode(f)==108,
        95 or 96=>Opcode(f) is 95 or 96 or 97 or 99 or 13 or 53 or 1331 or 1763 or 488,
        _=>Opcode(f) is 680 or 681 or 99 or 488 or 1292 or 1785
    }).ToArray();
    if(op is 95 or 96)
    {
        var page=selected.FirstOrDefault(f=>f[0]==0&&Opcode(f)==97);
        if(page!=null&&page[16]>0)
        {
            int offset=18+8+4;int len=checked((int)BitConverter.ToUInt32(page,offset));offset+=4+len+4+4+16+153;
            uint remaining=BitConverter.ToUInt32(page,offset);ulong mailId=BitConverter.ToUInt64(page,offset+4);
            var doc=JsonNode.Parse(after.Documents.Single(d=>d.Key=="auction-mailbox").Raw)!;
            var mail=doc["Mails"]!.AsArray().Single(m=>m!["Id"]!.GetValue<ulong>()==mailId)!;
            long observed=mail["ExpiresAt"]!.GetValue<long>()-remaining;
            if(observed<now/1000||observed>end/1000)throw new InvalidDataException("Source mailbox observed clock outside dispatch");
            now=Math.Max(now,observed*1000);
        }
    }
    cases.Add(new{Name=title,Account=account,Opcode=op,Body=body,Now=now,Fault=fault,Frames=selected,Before=before,After=after});
}
try
{
    using(var c=await Open("tcp_account"))
    {
        await Case(c,"tcp_account","entry",4,[0,0]);
        await Task.Delay(50);
        await Case(c,"tcp_account","actual-journey-coin-mail",680,Claim(312,0));
        var doc=JsonNode.Parse(Capture().Documents.Single(d=>d.Key=="auction-mailbox").Raw)!;
        var coins=doc["Mails"]!.AsArray().Where(m=>m!["Items"]![0]!["ItemId"]!.GetValue<long>()==490026073).Select(m=>m!["Id"]!.GetValue<ulong>()).ToArray();
        if(coins.Length!=2)throw new InvalidDataException("Original C680 must create two actual coin letters");
        await Case(c,"tcp_account","coin-world-fault",95,Extract(coins[0]),"world");
        await Case(c,"tcp_account","coin-header-fault",95,Extract(coins[0]),"header");
        await Task.Delay(50);
        await Case(c,"tcp_account","journey-flush-header",681,BitConverter.GetBytes(389u));
        await Case(c,"tcp_account","coin-replay",95,Extract(coins[0]));
        await Case(c,"tcp_account","coin-second-letter",95,Extract(coins[1]));
        await Case(c,"tcp_account","exit-owner",7,[]);
        await Case(c,"tcp_account","entry-sibling",4,[1,0]);
        await Task.Delay(30);
        await Case(c,"tcp_account","sibling-foreign-recipient",95,Extract(coins[0]));
        await Case(c,"tcp_account","exit-sibling",7,[]);
        await Case(c,"tcp_account","reentry-owner",4,[0,0]);
        await Task.Delay(30);
        await Case(c,"tcp_account","owner-replay",95,Extract(coins[0]));
        await Case(c,"tcp_account","exit-final",7,[]);
    }
    using(var c=await Open("foreign_account"))
    {
        await Case(c,"foreign_account","foreign-entry",4,[0,0]);
        await Case(c,"foreign_account","foreign-denial",95,Extract(1));
    }
}
finally{auth.Stop();stop.Cancel();listener.Stop();await authLoop;await gameLoop;}
if(cases.Count!=16||sessions.Count!=2)throw new InvalidDataException("Source coin fixture incomplete");
File.WriteAllBytes(output,JsonSerializer.SerializeToUtf8Bytes(new{SourceCommit=Pin,RustCommit=rust,Initial=initial,Settings=settings,Sessions=sessions,Cases=cases,Owner=row.Id,Sibling=sibling.Id,Foreign=foreign.Id,Complete=true}));
Console.WriteLine($"CSHARP_JOURNEY_COIN_SOURCE_PASS cases={cases.Count} SQL=actual TCP=actual source={Pin} rust={rust}");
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
    public void Dispose(){Client.Dispose();}
}
