using System.Buffers.Binary;
using System.Net;
using System.Net.Sockets;
using System.Text;
using System.Text.Json;
using System.Text.RegularExpressions;
using FreshRoot;
using MySqlConnector;

const string pin="c1a8d2be81b08db83ca07f8595bc9188253f1f09";
Encoding.RegisterProvider(CodePagesEncodingProvider.Instance);
if(args.Length!=1)throw new ArgumentException("Explicit output path required");
string connection=Environment.GetEnvironmentVariable("CN100_MYSQL_CONNECTION")??throw new InvalidDataException("Dedicated source connection required");
var options=new MySqlConnectionStringBuilder(connection);
if(options.Server!="127.0.0.1"||options.Port!=33360||options.UserID!="cn100_audit"||
    !Regex.IsMatch(options.Database,"^dnf100_payment_source_[0-9]+$"))throw new InvalidDataException("Dedicated source database required");
string directory=Path.GetDirectoryName(Path.GetFullPath(args[0]))!;Directory.CreateDirectory(directory);
var config=new AppConfig();CharStore.InitializeMySql(config);
var log=new FileLog(Path.Combine(directory,"payment-source-log"));
var store=new CharStore(config,log,Path.Combine(directory,"payment-source-world"));
const string owner="payment_owner",password="payment-fixture-only",mac="aabbccddee65";
if(store.Counts()!=(0,0)||!store.CreateAccount(owner,password))throw new InvalidDataException("Fresh source database required");
var row=store.CreateCharacter(owner,"支付选项",0,0,0)??throw new InvalidDataException("Source character");
string Physical()
{
    using var sql=new MySqlConnection(connection);sql.Open();
    string[] Rows(string query){using var command=new MySqlCommand(query,sql);using var reader=command.ExecuteReader();var rows=new List<string>();while(reader.Read())rows.Add(reader.GetString(0));return rows.ToArray();}
    return JsonSerializer.Serialize(new{
        Accounts=Rows("SELECT snapshot_json FROM cn100_accounts ORDER BY ordinal_value,account_id"),
        Characters=Rows("SELECT snapshot_json FROM cn100_characters ORDER BY ordinal_value,character_id"),
        World=Rows("SELECT CONCAT(revision,':',globals_json) FROM cn100_world"),
        Documents=Rows("SELECT CONCAT(document_key,':',revision,':',payload) FROM cn100_documents ORDER BY document_key")});
}
var pending=new AuthPending();var auth=new AuthHttpHost(store,log,pending);
using var stop=new CancellationTokenSource();var authLoop=auth.RunAsync(stop.Token);
var listener=new TcpListener(IPAddress.Loopback,0);listener.Start();
var game=new GameServer(config,store,log,pending);var gameLoop=game.RunAsync(listener,stop.Token);
var cases=new List<object>();
try
{
    using var client=new NativeClient();await client.Client.ConnectAsync((IPEndPoint)listener.LocalEndpoint);
    using(var timeout=new CancellationTokenSource(TimeSpan.FromSeconds(20))){var welcome=await client.Read(timeout.Token);if(welcome[0]!=1||NativeClient.Op(welcome)!=1)throw new InvalidDataException("Source welcome");}
    async Task Case(string phase,string name,byte[] body)
    {
        string before=Physical();var frames=await client.Exchange(65,body);string after=Physical();
        if(before!=after)throw new InvalidDataException("Payment request changed source storage: "+name);
        if(body.Length==0 && (frames.Length!=1||frames[0][0]!=1||NativeClient.Op(frames[0])!=65||!frames[0].AsSpan(16).SequenceEqual(new byte[]{0,0,0})))throw new InvalidDataException("Source unavailable reply: "+name);
        if(body.Length!=0 && frames.Length!=0)throw new InvalidDataException("Source nonempty fallback: "+name);
        cases.Add(new{Phase=phase,Name=name,Body=body,Frames=frames,Before=before,After=after});
    }
    await Case("unauthenticated","empty",[]);await Case("unauthenticated","repeat",[]);await Case("unauthenticated","nonempty",[0]);
    byte[] loginBody=JsonSerializer.SerializeToUtf8Bytes(new{account=owner,password,mac});
    using(var http=new TcpClient())
    {
        await http.ConnectAsync(IPAddress.Loopback,AuthHttpHost.Port);
        using var stream=http.GetStream();using var timeout=new CancellationTokenSource(TimeSpan.FromSeconds(20));
        byte[] header=Encoding.ASCII.GetBytes($"POST /auth/login HTTP/1.1\r\nHost: localhost\r\nContent-Length: {loginBody.Length}\r\nConnection: close\r\n\r\n");
        await stream.WriteAsync(header,timeout.Token);await stream.WriteAsync(loginBody,timeout.Token);
        using var memory=new MemoryStream();await stream.CopyToAsync(memory,timeout.Token);
        if(!Encoding.UTF8.GetString(memory.ToArray()).StartsWith("HTTP/1.1 200 "))throw new InvalidDataException("Source actual login");
    }
    await client.Exchange(585,new byte[8].Concat(Encoding.ASCII.GetBytes(mac)).ToArray());
    var mid=new List<byte>();Wire.PutU32(mid,(uint)owner.Length);mid.AddRange(Encoding.ASCII.GetBytes(owner));mid.Add(0);Wire.PutU32(mid,0);mid.Add(0);Wire.PutU32(mid,0);Wire.PutU32(mid,512);mid.AddRange(new byte[526]);
    var login=await client.Exchange(1,mid.ToArray());if(!login.Any(frame=>frame[0]==1&&NativeClient.Op(frame)==1&&frame[16]==1))throw new InvalidDataException("Source native login");
    var roster=await client.Exchange(8,[]);if(!roster.Any(frame=>NativeClient.Op(frame)==2))throw new InvalidDataException("Source roster");
    await Case("roster","empty",[]);await Case("roster","repeat",[]);await Case("roster","nonempty",[0]);
    var selected=await client.Exchange(4,[0,0]);if(!selected.Any(frame=>frame[0]==1&&NativeClient.Op(frame)==4&&frame[16]==1))throw new InvalidDataException("Source normal selection");
    await Case("selected","empty",[]);await Case("selected","repeat",[]);await Case("selected","nonempty",[0]);
    await client.Exchange(7,[]);
    await Case("returned-roster","empty",[]);await Case("returned-roster","repeat",[]);await Case("returned-roster","nonempty",[0]);
}
finally{auth.Stop();stop.Cancel();listener.Stop();await authLoop;await gameLoop;}
if(cases.Count!=12)throw new InvalidDataException("Source coverage count");
File.WriteAllBytes(args[0],JsonSerializer.SerializeToUtf8Bytes(new{SourceCommit=pin,Cases=cases}));
Console.WriteLine("CSHARP_NATIVE_PAYMENT_TCP_PASS cases=12 unchanged=true unauthenticated=true roster=true selected=true repeat=true nonempty=true");

sealed class NativeClient:IDisposable
{
    public TcpClient Client{get;}=new();ushort sequence;
    internal static ushort Op(byte[] frame)=>BinaryPrimitives.ReadUInt16LittleEndian(frame.AsSpan(1));
    public async Task<byte[]> Read(CancellationToken token)=>await Wire.ReadServerFrameAsync(Client.GetStream(),token);
    public async Task Send(ushort opcode,byte[] body,CancellationToken token)
    {
        byte[] frame=new byte[13+body.Length];frame[0]=1;BinaryPrimitives.WriteUInt16LittleEndian(frame.AsSpan(1),opcode);BinaryPrimitives.WriteInt32LittleEndian(frame.AsSpan(3),frame.Length);BinaryPrimitives.WriteUInt16LittleEndian(frame.AsSpan(11),sequence++);body.CopyTo(frame,13);BinaryPrimitives.WriteUInt32LittleEndian(frame.AsSpan(7),Wire.Checksum(frame.AsSpan(11)));await Client.GetStream().WriteAsync(frame,token);
    }
    public async Task<byte[][]> Exchange(ushort opcode,byte[] body)
    {
        using var timeout=new CancellationTokenSource(TimeSpan.FromSeconds(30));await Send(opcode,body,timeout.Token);await Send(637,[],timeout.Token);
        var frames=new List<byte[]>();for(int i=0;i<512;i++){var frame=await Read(timeout.Token);if(frame[0]==1&&Op(frame)==637)return frames.ToArray();frames.Add(frame);}throw new InvalidDataException("Source native barrier");
    }
    public void Dispose()=>Client.Dispose();
}
