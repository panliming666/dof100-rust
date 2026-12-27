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
if(options.Server!="127.0.0.1"||options.Port!=33360||options.UserID!="cn100_audit"||string.IsNullOrEmpty(options.Password)||!Regex.IsMatch(options.Database,"^dnf100_online_writer_source_[0-9]+$"))throw new InvalidDataException("Dedicated loopback fixture required");
string output=Path.GetFullPath(args[0]),dir=Path.GetDirectoryName(output)!;
Directory.CreateDirectory(dir);
var cfg=new AppConfig();CharStore.InitializeMySql(cfg);
var log=new FileLog(Path.Combine(dir,"online-source-log"));
var store=new CharStore(cfg,log,Path.Combine(dir,"online-source-world"));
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
int day=(int)typeof(GameServer).GetMethod("FestivalDay",BindingFlags.Static|Hidden)!.Invoke(null,[DateTimeOffset.UtcNow])!;
festival["Journey"]!["Day"]=day;festival["Journey"]!["Week"]=(day-3)/7;festival["Journey"]!["TodayProper"]=3;festival["Journey"]!["TodayMonsters"]=100;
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
void Delay(bool add)
{
    using var sql=new MySqlConnection(connection);sql.Open();
    string statement=add?"CREATE TRIGGER online_writer_delay BEFORE UPDATE ON cn100_world FOR EACH ROW BEGIN IF JSON_EXTRACT(NEW.globals_json,'$.AdventureAccounts.tcp_account.Materials.Festival.DanjinCoin')<>JSON_EXTRACT(OLD.globals_json,'$.AdventureAccounts.tcp_account.Materials.Festival.DanjinCoin') THEN DO SLEEP(2); END IF; END":"DROP TRIGGER online_writer_delay";
    using var cmd=new MySqlCommand(statement,sql);cmd.ExecuteNonQuery();
}
bool resetObserved=false;
async Task Case(NativeClient c,string account,string label,string title,ushort op,byte[] body,NativeClient? resetTarget=null)
{
    if(op is 95 or 680){int ms=DateTimeOffset.UtcNow.Millisecond;if(ms>600)await Task.Delay(1100-ms);}
    var before=Capture();long now=DateTimeOffset.UtcNow.ToUnixTimeMilliseconds();
    byte[][] frames;
    if(resetTarget!=null)
    {
        Delay(true);
        try
        {
            var command=c.Exchange(op,body);
            using var sql=new MySqlConnection(connection);sql.Open();
            for(int i=0;i<150;i++)
            {
                using var cmd=new MySqlCommand("SELECT COUNT(*) FROM information_schema.PROCESSLIST WHERE STATE='User sleep' AND DB=DATABASE()",sql);
                if(Convert.ToInt64(cmd.ExecuteScalar())>0){resetObserved=true;break;}
                await Task.Delay(10);
            }
            if(!resetObserved)throw new InvalidDataException("Original coin SQL delay not observed");
            using(var timeout=new CancellationTokenSource(TimeSpan.FromSeconds(5)))await resetTarget.Send(637,[],timeout.Token);
            await Task.Delay(100);
            resetTarget.Client.Client.LingerState=new LingerOption(true,0);
            resetTarget.Dispose();
            frames=await command;
        }
        finally{Delay(false);}
    }
    else frames=op==637?await c.Probe():await c.Exchange(op,body);
    var after=Capture();long end=DateTimeOffset.UtcNow.ToUnixTimeMilliseconds();
    var selected=frames.Where(f=>op switch{
        4=>AccountMaterials(f)||Opcode(f)==1331,
        7=>Opcode(f)==108,
        637=>AccountMaterials(f)||Opcode(f)==1331,
        95=>Opcode(f) is 95 or 97 or 99 or 13 or 53 or 1331 or 1763 or 488,
        _=>Opcode(f) is 680 or 681 or 99 or 488 or 1292
    }).ToArray();
    if(op==95)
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
    cases.Add(new{Name=title,Account=account,Label=label,Opcode=op,Body=body,Now=now,Reset=resetTarget!=null,Frames=selected,Before=before,After=after});
}
try
{
    using var c=await Open("tcp_account","owner");
    await Case(c,"tcp_account","owner","owner-entry",4,[0,0]);
    using var peer=await Open("tcp_account","sibling");
    await Case(peer,"tcp_account","sibling","sibling-entry",4,[1,0]);
    using var alien=await Open("foreign_account","alien");
    await Case(alien,"foreign_account","alien","alien-entry",4,[0,0]);
    // The original TownBurst publishes the recipient's own account profile
    // after the sibling enters. Capture it before the coin operation.
    await Case(c,"tcp_account","owner","entry-owner-received",637,[]);
    await Case(peer,"tcp_account","sibling","entry-sibling-no-self-echo",637,[]);
    await Case(alien,"foreign_account","alien","entry-alien-none",637,[]);
    await Case(c,"tcp_account","owner","actual-mail-1-and-10",680,Claim(312,0));
    await Case(c,"tcp_account","owner","actual-mail-3",680,Claim(312,1));
    await Case(c,"tcp_account","owner","actual-mail-4",680,Claim(312,2));
    var doc=JsonNode.Parse(Capture().Documents.Single(d=>d.Key=="auction-mailbox").Raw)!;
    var coins=doc["Mails"]!.AsArray().Where(m=>m!["Items"]![0]!["ItemId"]!.GetValue<long>()==490026073).Select(m=>m!["Id"]!.GetValue<ulong>()).ToArray();
    if(coins.Length!=4)throw new InvalidDataException("Original C680 must create four actual coin letters");
    await Case(c,"tcp_account","owner","coin-online",95,Extract(coins[0]));
    await Case(peer,"tcp_account","sibling","online-sibling-received",637,[]);
    await Case(alien,"foreign_account","alien","alien-no-delivery",637,[]);
    await Case(peer,"tcp_account","sibling","sibling-unregister",7,[]);
    await Case(c,"tcp_account","owner","coin-sibling-roster",95,Extract(coins[1]));
    await Case(peer,"tcp_account","sibling","roster-no-delivery",637,[]);
    await Case(alien,"foreign_account","alien","alien-still-none",637,[]);
    await Case(peer,"tcp_account","sibling","sibling-reselect",4,[1,0]);
    await Case(c,"tcp_account","owner","reselect-owner-received",637,[]);
    await Case(peer,"tcp_account","sibling","reselect-sibling-no-self-echo",637,[]);
    await Case(alien,"foreign_account","alien","reselect-alien-none",637,[]);
    await Case(c,"tcp_account","owner","coin-target-rst",95,Extract(coins[2]),peer);
    for(int i=0;i<100&&game.IsOnline(sibling.Id);i++)await Task.Delay(20);
    if(game.IsOnline(sibling.Id))throw new InvalidDataException("Original failed target not retired");
    string logs=File.ReadAllText(Path.Combine(dir,"online-source-log","log","server.log"));
    if(!logs.Contains("native-peer-delivery-failed opcode=13")&&!logs.Contains("native-send-disconnected opcode=13 account=tcp_account"))
        throw new InvalidDataException("Actual original remote send failure not observed");
    await Case(alien,"foreign_account","alien","alien-after-rst",637,[]);
    using var reconnect=await Open("tcp_account","reconnect");
    await Case(reconnect,"tcp_account","reconnect","new-connection-entry",4,[1,0]);
    await Case(c,"tcp_account","owner","reconnect-owner-received",637,[]);
    await Case(reconnect,"tcp_account","reconnect","reconnect-no-self-echo",637,[]);
    await Case(alien,"foreign_account","alien","reconnect-alien-none",637,[]);
    await Case(c,"tcp_account","owner","coin-new-connection",95,Extract(coins[3]));
    await Case(reconnect,"tcp_account","reconnect","new-connection-received",637,[]);
    await Case(alien,"foreign_account","alien","alien-final-none",637,[]);
}
finally{auth.Stop();stop.Cancel();listener.Stop();await authLoop;await gameLoop;}
if(cases.Count!=29||sessions.Count!=4||!resetObserved)throw new InvalidDataException("Source coin fixture incomplete");
File.WriteAllBytes(output,JsonSerializer.SerializeToUtf8Bytes(new{SourceCommit=Pin,RustCommit=rust,Initial=initial,Settings=settings,Sessions=sessions,Cases=cases,Owner=row.Id,Sibling=sibling.Id,Foreign=foreign.Id,Complete=true,ResetObserved=resetObserved}));
Console.WriteLine($"CSHARP_ONLINE_WRITER_SOURCE_PASS cases={cases.Count} SQL=actual TCP=actual source={Pin} rust={rust}");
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
