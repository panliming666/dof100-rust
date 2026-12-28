using System.Reflection;
using System.Buffers.Binary;
using System.Collections;
using System.Net;
using System.Net.Sockets;
using System.Text;
using System.Text.Json;
using System.Text.Json.Nodes;
using System.Text.RegularExpressions;
using FreshRoot;
using MySqlConnector;

const string pin="68d38fbd5e2a26e6cbef6a500325a27299ddac1f";
if(args.Length!=1)throw new ArgumentException("explicit output path required");
string connection=Environment.GetEnvironmentVariable("CN100_MYSQL_CONNECTION")??throw new InvalidOperationException("Isolated source database required");
var options=new MySqlConnectionStringBuilder(connection);
if(options.Server!="127.0.0.1"||options.Port!=33360||options.UserID!="cn100_audit"||!Regex.IsMatch(options.Database,"^dnf100_privilege_view_source_[0-9]+$")||string.IsNullOrEmpty(options.Password))throw new InvalidOperationException("only isolated source fixture");
Encoding.RegisterProvider(CodePagesEncodingProvider.Instance);
var dir=Path.GetDirectoryName(Path.GetFullPath(args[0]))!;Directory.CreateDirectory(dir);
var cfg=new AppConfig();CharStore.InitializeMySql(cfg);
var log=new FileLog(Path.Combine(dir,"source-log"));
var store=new CharStore(cfg,log,Path.Combine(dir,"source-world"));
const string password="economy-test-only";
if(store.Counts()!=(0,0))throw new InvalidOperationException("empty fixture");
var now=DateTimeOffset.UtcNow;
int Day(DateTimeOffset at)=>DateOnly.FromDateTime(at.ToOffset(TimeSpan.FromHours(8)).DateTime.AddHours(-6)).DayNumber;
var auctionType=typeof(GameServer).GetNestedType("AuctionState",BindingFlags.NonPublic)!;
var festivalType=typeof(GameServer).GetNestedType("Festival",BindingFlags.NonPublic)!;
var seasonType=typeof(GameServer).GetNestedType("SeasonLogin",BindingFlags.NonPublic)!;
var auction=Activator.CreateInstance(auctionType,nonPublic:true)!;
var books=(IDictionary)auctionType.GetProperty("Festivals")!.GetValue(auction)!;
void Seed(string account,DateTimeOffset? start,int season=8,int days=30){
    if(!store.CreateAccount(account,password)||store.CreateCharacter(account,account.Replace("_","")[..Math.Min(8,account.Replace("_","").Length)],0,0,0)==null)throw new InvalidOperationException("source synthetic account");
    if(start is not {} from)return;
    var festival=Activator.CreateInstance(festivalType,nonPublic:true)!;
    festivalType.GetProperty("PrivilegeStart")!.SetValue(festival,from);
    festivalType.GetProperty("PrivilegeUntil")!.SetValue(festival,from.AddDays(days));
    var seasonLog=seasonType.GetConstructors(BindingFlags.Public|BindingFlags.NonPublic|BindingFlags.Instance).Single(c=>c.GetParameters().Length==9)
        .Invoke([season,Day(from),1,-1,0u,-1,0,-1,-1]);
    festivalType.GetProperty("Privilege")!.SetValue(festival,seasonLog);
    books.Add(account,festival);
}
// Synthetic persisted source-format existing contracts, not a purchase or a
// production grant. The original complete auction type owns serialization.
Seed("priv_valid",now.AddDays(-1));Seed("priv_expired",now.AddDays(-31));
Seed("priv_future",now.AddDays(1));Seed("priv_legacy",now.AddDays(-1),0);
Seed("priv_wrong",now.AddDays(-1),9);Seed("priv_unknown",null);
Seed("priv_duration",now.AddDays(-1),8,31);
if(store.ReadNativeDocument("auction-mailbox")!=null)throw new InvalidOperationException("empty synthetic auction fixture");
store.SaveNativeDocument("auction-mailbox",JsonSerializer.SerializeToUtf8Bytes(auction,auctionType));
var config=new ActivityControl.Snapshot(0,true,[new(2484,"DNF优享礼遇特权",true),new(2483,"购买入口关闭",false),new(2403,"其他活动关闭",false)]);
File.WriteAllText(Path.Combine(store.StateDir,"activities.json"),JsonSerializer.Serialize(config));
var control=store.ActivitySwitches;
using var sql=new MySqlConnection(connection);sql.Open();
string Scalar(string command){using var q=new MySqlCommand(command,sql);return Convert.ToString(q.ExecuteScalar())!;}
string[] Rows(string command){using var q=new MySqlCommand(command,sql);using var r=q.ExecuteReader();var rows=new List<string>();while(r.Read())rows.Add(r.GetString(0));return rows.ToArray();}
object Capture()=>new{
    Revision=long.Parse(Scalar("SELECT revision FROM cn100_world")),Globals=JsonNode.Parse(Scalar("SELECT globals_json FROM cn100_world")),
    Accounts=Rows("SELECT snapshot_json FROM cn100_accounts ORDER BY ordinal_value").Select(s=>JsonNode.Parse(s)).ToArray(),
    Characters=Rows("SELECT snapshot_json FROM cn100_characters ORDER BY ordinal_value").Select(s=>JsonNode.Parse(s)).ToArray(),
    Documents=Rows("SELECT JSON_OBJECT('Key',document_key,'Revision',revision,'Payload',CAST(payload AS JSON)) FROM cn100_documents ORDER BY document_key").Select(s=>JsonNode.Parse(s)).ToArray()
};
var initial=Capture();
var pending=new AuthPending();var auth=new AuthHttpHost(store,log,pending);using var stop=new CancellationTokenSource();var authLoop=auth.RunAsync(stop.Token);
var listener=new TcpListener(IPAddress.Loopback,0);listener.Start();var game=new GameServer(cfg,store,log,pending);var gameLoop=game.RunAsync(listener,stop.Token);
ushort seq=0;int serial=0;
byte[] Packet(ushort op,byte[] body){var frame=new byte[13+body.Length];frame[0]=1;BinaryPrimitives.WriteUInt16LittleEndian(frame.AsSpan(1),op);BinaryPrimitives.WriteInt32LittleEndian(frame.AsSpan(3),frame.Length);BinaryPrimitives.WriteUInt16LittleEndian(frame.AsSpan(11),seq++);body.CopyTo(frame,13);BinaryPrimitives.WriteUInt32LittleEndian(frame.AsSpan(7),Wire.Checksum(frame.AsSpan(11)));return frame;}
async Task<byte[][]> Exchange(NetworkStream wire,ushort op,byte[] body){
    await wire.WriteAsync(Packet(op,body));await wire.WriteAsync(Packet(637,[]));var frames=new List<byte[]>();using var timeout=new CancellationTokenSource(TimeSpan.FromSeconds(30));
    for(int i=0;i<300;i++){var frame=await Wire.ReadServerFrameAsync(wire,timeout.Token);if(frame[0]==1&&BitConverter.ToUInt16(frame,1)==637)return frames.ToArray();frames.Add(frame);}
    throw new InvalidOperationException("source barrier missing");
}
async Task<TcpClient> Connect(string account){
    seq=0;string mac="aabbccdde1"+(++serial).ToString("x2");
    byte[] body=JsonSerializer.SerializeToUtf8Bytes(new{account,password,mac});
    using(var client=new TcpClient()){await client.ConnectAsync(IPAddress.Loopback,AuthHttpHost.Port);using var wire=client.GetStream();byte[] header=Encoding.ASCII.GetBytes($"POST /auth/login HTTP/1.1\r\nHost: localhost\r\nContent-Length: {body.Length}\r\nConnection: close\r\n\r\n");await wire.WriteAsync(header);await wire.WriteAsync(body);using var response=new MemoryStream();await wire.CopyToAsync(response);if(!Encoding.UTF8.GetString(response.ToArray()).Contains("200"))throw new InvalidOperationException("source auth");}
    var tcp=new TcpClient();await tcp.ConnectAsync((IPEndPoint)listener.LocalEndpoint);var stream=tcp.GetStream();
    using(var cancel=new CancellationTokenSource(TimeSpan.FromSeconds(20)))await Wire.ReadServerFrameAsync(stream,cancel.Token);
    await stream.WriteAsync(Packet(585,[..new byte[8],..Encoding.ASCII.GetBytes(mac)]));
    return tcp;
}
var cases=new List<object>();
async Task Case(string label,string account,bool sourceLive,bool admitted){
    using var client=await Connect(account);var wire=client.GetStream();
    long observed=DateTimeOffset.UtcNow.ToUnixTimeMilliseconds();var before=Capture();
    var frames=await Exchange(wire,8,[]);var roster=frames.Single(f=>f[0]==0&&BitConverter.ToUInt16(f,1)==1631);
    if(roster.Length!=28 || (BitConverter.ToUInt32(roster,20)==0)!=sourceLive || (BitConverter.ToUInt32(roster,24)>0)!=sourceLive)throw new InvalidOperationException("source N1631 "+label);
    if(JsonSerializer.Serialize(Capture())!=JsonSerializer.Serialize(before))throw new InvalidOperationException("source read mutated data");
    cases.Add(new{Label=label,Account=account,SourceLive=sourceLive,Admitted=admitted,Now=observed,Config=control.Read(),Frames=frames});
    await wire.WriteAsync(Packet(3,[0]));
}
try{
    await Case("valid","priv_valid",true,true);
    await Case("other-owner","priv_unknown",false,false);
    await Case("expired","priv_expired",false,false);
    await Case("future","priv_future",false,false);
    await Case("wrong-season","priv_wrong",false,false);
    // Legacy season zero and anomalous duration may be visible to the old
    // C# roster; Rust deliberately refuses these unverified contract shapes.
    await Case("legacy-not-trusted","priv_legacy",true,false);
    await Case("duration-not-trusted","priv_duration",true,false);
    control.Update(control.Read().Revision,false,[]);
    await Case("operator-off","priv_valid",false,false);
    control.Update(control.Read().Revision,true,[]);
    await Case("valid-reopened","priv_valid",true,true);
    if(JsonSerializer.Serialize(Capture())!=JsonSerializer.Serialize(initial))throw new InvalidOperationException("source roster changed world or auction");
}finally{auth.Stop();stop.Cancel();listener.Stop();await authLoop;await gameLoop;}
File.WriteAllBytes(args[0],JsonSerializer.SerializeToUtf8Bytes(new{SourceCommit=pin,Initial=initial,Cases=cases}));
Console.WriteLine($"CSHARP_PRIVILEGE_VIEW_PASS cases={cases.Count} authenticated=true source-roster=true readonly=true");
