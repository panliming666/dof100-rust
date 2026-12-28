using System.Reflection;
using System.Buffers.Binary;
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
if(options.Server!="127.0.0.1"||options.Port!=33360||options.UserID!="cn100_audit"||!Regex.IsMatch(options.Database,"^dnf100_aura_travel_source_[0-9]+$")||string.IsNullOrEmpty(options.Password))throw new InvalidOperationException("only isolated loopback fixture");
Encoding.RegisterProvider(CodePagesEncodingProvider.Instance);
var dir=Path.GetDirectoryName(Path.GetFullPath(args[0]))!;
Directory.CreateDirectory(dir);
var cfg=new AppConfig();CharStore.InitializeMySql(cfg);
var log=new FileLog(Path.Combine(dir,"source-log"));
var store=new CharStore(cfg,log,Path.Combine(dir,"source-world"));
const string owner="weekly_roster_owner",password="economy-test-only";
if(store.Counts()!=(0,0)||!store.CreateAccount(owner,password))throw new InvalidOperationException("empty fixture");
var commit=typeof(CharStore).GetMethod("CommitCharacterState",BindingFlags.Instance|BindingFlags.NonPublic,null,[typeof(CharRow),typeof(string)],null)!;
var a=store.CreateCharacter(owner,"AuraA",0,0,0)!;
var b=store.CreateCharacter(owner,"AuraB",0,1,0)!;
var state=JsonNode.Parse(a.StateJson)!.AsObject();
state["worn_avatars"]=new JsonArray(new JsonArray(9,101590011,3,DateTimeOffset.UtcNow.ToUnixTimeSeconds(),0));
if(commit.Invoke(store,[a,state.ToJsonString()])==null)throw new InvalidOperationException("source fixture seed");
using var sql=new MySqlConnection(connection);sql.Open();
string Scalar(string command){using var q=new MySqlCommand(command,sql);return Convert.ToString(q.ExecuteScalar())!;}
string[] Rows(string command){using var q=new MySqlCommand(command,sql);using var r=q.ExecuteReader();var rows=new List<string>();while(r.Read())rows.Add(r.GetString(0));return rows.ToArray();}
object Capture()=>new{Revision=long.Parse(Scalar("SELECT revision FROM cn100_world")),Globals=JsonNode.Parse(Scalar("SELECT globals_json FROM cn100_world")),Accounts=Rows("SELECT snapshot_json FROM cn100_accounts ORDER BY ordinal_value").Select(s=>JsonNode.Parse(s)).ToArray(),Characters=Rows("SELECT snapshot_json FROM cn100_characters ORDER BY ordinal_value").Select(s=>JsonNode.Parse(s)).ToArray(),Documents=Rows("SELECT JSON_OBJECT('Key',document_key,'Revision',revision,'Payload',CAST(payload AS JSON)) FROM cn100_documents ORDER BY document_key").Select(s=>JsonNode.Parse(s)).ToArray()};
var pending=new AuthPending();var auth=new AuthHttpHost(store,log,pending);
using var stop=new CancellationTokenSource();var authLoop=auth.RunAsync(stop.Token);
var listener=new TcpListener(IPAddress.Loopback,0);listener.Start();
var game=new GameServer(cfg,store,log,pending);var gameLoop=game.RunAsync(listener,stop.Token);
ushort seq=0;
byte[] Packet(ushort op,byte[] body){
    var frame=new byte[13+body.Length];frame[0]=1;BinaryPrimitives.WriteUInt16LittleEndian(frame.AsSpan(1),op);BinaryPrimitives.WriteInt32LittleEndian(frame.AsSpan(3),frame.Length);BinaryPrimitives.WriteUInt16LittleEndian(frame.AsSpan(11),seq++);body.CopyTo(frame,13);BinaryPrimitives.WriteUInt32LittleEndian(frame.AsSpan(7),Wire.Checksum(frame.AsSpan(11)));return frame;
}
async Task<byte[][]> Exchange(NetworkStream stream,ushort op,byte[] body){
    await stream.WriteAsync(Packet(op,body));await stream.WriteAsync(Packet(637,[]));var frames=new List<byte[]>();using var timeout=new CancellationTokenSource(TimeSpan.FromSeconds(30));
    for(int i=0;i<600;i++){
        var frame=await Wire.ReadServerFrameAsync(stream,timeout.Token);
        if(frame[0]==1&&BitConverter.ToUInt16(frame,1)==637)return frames.ToArray();
        frames.Add(frame);
    }
    throw new InvalidOperationException("source barrier missing");
}
async Task<TcpClient> Connect(string mac){
    seq=0;byte[] body=JsonSerializer.SerializeToUtf8Bytes(new{account=owner,password,mac});
    using(var client=new TcpClient()){await client.ConnectAsync(IPAddress.Loopback,AuthHttpHost.Port);using var wire=client.GetStream();byte[] header=Encoding.ASCII.GetBytes($"POST /auth/login HTTP/1.1\r\nHost: localhost\r\nContent-Length: {body.Length}\r\nConnection: close\r\n\r\n");await wire.WriteAsync(header);await wire.WriteAsync(body);using var response=new MemoryStream();await wire.CopyToAsync(response);if(!Encoding.UTF8.GetString(response.ToArray()).Contains("200"))throw new InvalidOperationException("source auth");}
    var tcp=new TcpClient();await tcp.ConnectAsync((IPEndPoint)listener.LocalEndpoint);var stream=tcp.GetStream();
    using(var cancel=new CancellationTokenSource(TimeSpan.FromSeconds(20)))await Wire.ReadServerFrameAsync(stream,cancel.Token);
    await stream.WriteAsync(Packet(585,[..new byte[8],..Encoding.ASCII.GetBytes(mac)]));
    var roster=await Exchange(stream,8,[]);
    if(!roster.Any(p=>p[0]==0&&BitConverter.ToUInt16(p,1)==2))throw new InvalidOperationException("source roster");
    return tcp;
}
async Task<byte[][]> Select(NetworkStream stream,byte index){
    var frames=await Exchange(stream,4,[index,0]);if(!frames.Any(p=>p[0]==1&&BitConverter.ToUInt16(p,1)==4&&p[16]==1))throw new InvalidOperationException("source C4");
    return frames;
}
byte[] Travel(uint town,byte area,ushort x,ushort y,byte dir=5)=>[..Enumerable.Repeat((byte)255,8),..BitConverter.GetBytes(town),area,..BitConverter.GetBytes(x),..BitConverter.GetBytes(y),dir];
var cases=new List<object>();object? initial=null;
try{
    using(var prime=await Connect("aabbccddef01")){
        var wire=prime.GetStream();await Select(wire,0);await Exchange(wire,7,[]);await Select(wire,1);await Exchange(wire,7,[]);
        await wire.WriteAsync(Packet(3,[0]));
    }
    await Task.Delay(200);
    initial=Capture();
    using(var client=await Connect("aabbccddef02")){
        var wire=client.GetStream();
        async Task Case(string label,ushort op,byte[] body,bool success=false){
            long now=DateTimeOffset.UtcNow.ToUnixTimeSeconds();
            var before=Capture();var frames=await Exchange(wire,op,body);var after=Capture();
            if(op==462){
                var reply=frames.Single(p=>p[0]==1&&BitConverter.ToUInt16(p,1)==462);
                if(!reply.AsSpan(16).SequenceEqual(success?new byte[]{1}:new byte[]{0,20,0,0,0,0,0}))throw new InvalidOperationException("source aura receipt "+label);
                if(success){
                    var area=frames.First(p=>p[0]==0&&BitConverter.ToUInt16(p,1)==23);
                    if(!area.AsSpan(18,10).SequenceEqual(body.AsSpan(8,10)))throw new InvalidOperationException("source destination "+label);
                    if(frames.Any(p=>p[0]==1&&BitConverter.ToUInt16(p,1)==4||p[0]==0&&BitConverter.ToUInt16(p,1)==1))throw new InvalidOperationException("source travel repeated C4");
                }
            }
            cases.Add(new{Label=label,Op=op,Body=body,Success=success,Now=now,Before=before,After=after,Frames=frames});
        }
        await Case("no-select",462,Travel(38,0,622,196));
        await Case("select-aura",4,[0,0],true);
        await Case("bad-shape",462,[255,255]);
        await Case("bad-direction",462,Travel(38,0,622,196,8));
        await Case("unknown-destination",462,Travel(999,0,622,196));
        await Case("level-denied",462,Travel(7,0,622,196));
        await Case("public-area-zero",462,Travel(38,0,622,196),true);
        await Case("public-area-two",462,Travel(38,2,300,250),true);
        await Case("public-area-four",462,Travel(38,4,300,230),true);
        await Case("private-room",462,Travel(38,1,450,234),true);
        await Case("return-roster",7,[]);
        await Case("select-no-aura",4,[1,0],true);
        await Case("unowned-aura",462,Travel(38,0,622,196));
        await wire.WriteAsync(Packet(3,[0]));
    }
}finally{auth.Stop();stop.Cancel();listener.Stop();await authLoop;await gameLoop;}
File.WriteAllBytes(args[0],JsonSerializer.SerializeToUtf8Bytes(new{SourceCommit=pin,Initial=initial,Cases=cases}));
Console.WriteLine($"CSHARP_AURA_TRAVEL_PASS cases={cases.Count} authenticated=true full-town-burst=true");
