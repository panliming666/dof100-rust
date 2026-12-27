using System.Buffers.Binary;
using System.Net;
using System.Net.Sockets;
using System.Text;
using System.Text.Json;
using System.Text.RegularExpressions;
using FreshRoot;
using MySqlConnector;

const string Pin="68d38fbd5e2a26e6cbef6a500325a27299ddac1f";
const uint Unknown=54321;
if(args.Length!=1)throw new ArgumentException("Explicit output JSON path is required.");
string rust=Environment.GetEnvironmentVariable("RUST_COMMIT")??"";
if(Environment.GetEnvironmentVariable("SOURCE_COMMIT")!=Pin||!Regex.IsMatch(rust,"^[0-9a-f]{40}$"))throw new InvalidDataException("Checkout pins required");
string connection=Environment.GetEnvironmentVariable("CN100_MYSQL_CONNECTION")??throw new InvalidDataException("Dedicated source database required");
var options=new MySqlConnectionStringBuilder(connection);
if(options.Server!="127.0.0.1"||options.Port!=33360||options.UserID!="cn100_audit"||string.IsNullOrEmpty(options.Password)||!Regex.IsMatch(options.Database,"^dnf100_activity_source_[0-9]+$"))
    throw new InvalidDataException("Dedicated loopback activity source fixture required");
string output=Path.GetFullPath(args[0]), dir=Path.GetDirectoryName(output)!;
Directory.CreateDirectory(dir);
var cfg=new AppConfig();
CharStore.InitializeMySql(cfg);
var log=new FileLog(Path.Combine(dir,"activity-source-log"));
var store=new CharStore(cfg,log,Path.Combine(dir,"activity-source-world"));
if(store.Counts()!=(0,0)||!store.CreateAccount("tcp_account","tcp-test-only"))
    throw new InvalidDataException("Original source fixture account unavailable");
var row=store.CreateCharacter("tcp_account","活动路由",9,0,CharStore.NormalizeCareer(9,1))??throw new InvalidDataException("Original source fixture role unavailable");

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
static void SamePhysical(Physical before,Physical after,string label)
{
    if(!JsonSerializer.SerializeToUtf8Bytes(before).AsSpan().SequenceEqual(JsonSerializer.SerializeToUtf8Bytes(after)))
        throw new InvalidDataException("Unhandled activity unexpectedly changed original physical SQL: "+label);
}
static byte[] Body(uint id,int size)
{
    byte[] bytes=new byte[size];
    if(size>=4)BinaryPrimitives.WriteUInt32LittleEndian(bytes,id);
    for(int i=4;i<size;i++)bytes[i]=(byte)(i*7+19);
    return bytes;
}
static ushort Opcode(byte[] frame)=>BinaryPrimitives.ReadUInt16LittleEndian(frame.AsSpan(1));
static async Task<byte[]> Read(NetworkStream stream,CancellationToken token)=>await Wire.ReadServerFrameAsync(stream,token);

var initial=Capture();
var pending=new AuthPending();
var auth=new AuthHttpHost(store,log,pending);
using var stop=new CancellationTokenSource();
var authLoop=auth.RunAsync(stop.Token);
var listener=new TcpListener(IPAddress.Loopback,0);listener.Start();
var game=new GameServer(cfg,store,log,pending);
var gameLoop=game.RunAsync(listener,stop.Token);
var cases=new List<object>();
var sessions=new List<object>();
try
{
    // Original real TCP path: same unsupported ID while master is off and
    // while an explicitly configured unknown ID is enabled. No recognized
    // activity is opened in this fixture.
    foreach(bool master in new[]{false,true})
    {
        var config=game.Activities.Read();
        var changes=config.Events.Select(entry=>entry with {Enabled=false}).ToList();
        if(!changes.Any(entry=>entry.Id==Unknown))changes.Add(new((ushort)Unknown,"未知测试活动",master));
        else changes=changes.Select(entry=>entry.Id==Unknown?entry with {Enabled=master}:entry).ToList();
        var settings=game.Activities.Update(config.Revision,master,changes);
        bool visible=ActivityControl.VisibleEventIds(settings).Contains((ushort)Unknown);
        if(visible!=master)throw new InvalidDataException("Source activity master fixture failed");

        byte[] loginBody=JsonSerializer.SerializeToUtf8Bytes(new{account="tcp_account",password="tcp-test-only",mac="aabbccddee10"});
        byte[] loginReply;
        using(var http=new TcpClient())
        {
            await http.ConnectAsync(IPAddress.Loopback,AuthHttpHost.Port);
            using var stream=http.GetStream();using var timeout=new CancellationTokenSource(TimeSpan.FromSeconds(20));
            byte[] head=Encoding.ASCII.GetBytes($"POST /auth/login HTTP/1.1\r\nHost: localhost\r\nContent-Length: {loginBody.Length}\r\nConnection: close\r\n\r\n");
            await stream.WriteAsync(head,timeout.Token);await stream.WriteAsync(loginBody,timeout.Token);
            using var memory=new MemoryStream();await stream.CopyToAsync(memory,timeout.Token);loginReply=memory.ToArray();
            if(!Encoding.UTF8.GetString(loginReply).StartsWith("HTTP/1.1 200 "))throw new InvalidDataException("Original source HTTP login rejected");
        }
        using var client=new TcpClient();
        await client.ConnectAsync((IPEndPoint)listener.LocalEndpoint);
        using var wire=client.GetStream();
        using var welcomeTimeout=new CancellationTokenSource(TimeSpan.FromSeconds(30));
        var welcome=await Read(wire,welcomeTimeout.Token);
        if(welcome[0]!=1||Opcode(welcome)!=1)throw new InvalidDataException("Source welcome missing");
        ushort sequence=0;
        async Task Send(ushort opcode,byte[] body,CancellationToken token)
        {
            byte[] frame=new byte[13+body.Length];frame[0]=1;
            BinaryPrimitives.WriteUInt16LittleEndian(frame.AsSpan(1),opcode);
            BinaryPrimitives.WriteInt32LittleEndian(frame.AsSpan(3),frame.Length);
            BinaryPrimitives.WriteUInt16LittleEndian(frame.AsSpan(11),sequence++);
            body.CopyTo(frame,13);BinaryPrimitives.WriteUInt32LittleEndian(frame.AsSpan(7),Wire.Checksum(frame.AsSpan(11)));
            await wire.WriteAsync(frame,token);
        }
        async Task<byte[][]> Exchange(ushort opcode,byte[] body)
        {
            using var timeout=new CancellationTokenSource(TimeSpan.FromSeconds(30));
            await Send(opcode,body,timeout.Token);await Send(637,[],timeout.Token);
            var frames=new List<byte[]>();
            for(int i=0;i<512;i++)
            {
                var frame=await Read(wire,timeout.Token);
                if(frame[0]==1&&Opcode(frame)==637)return frames.ToArray();
                frames.Add(frame);
            }
            throw new InvalidDataException("Source C637 dispatch barrier missing");
        }
        // Reproduce the original TCP login and actual role-list interaction.
        using(var timeout=new CancellationTokenSource(TimeSpan.FromSeconds(20)))
            await Send(585,new byte[8].Concat(Encoding.ASCII.GetBytes("aabbccddee10")).ToArray(),timeout.Token);
        var mid=new List<byte>();Wire.PutU32(mid,11);mid.AddRange("tcp_account"u8.ToArray());mid.Add(0);Wire.PutU32(mid,0);mid.Add(0);Wire.PutU32(mid,0);Wire.PutU32(mid,512);mid.AddRange(new byte[512+12+2]);
        var login=await Exchange(1,mid.ToArray());
        if(!login.Any(frame=>frame[0]==1&&Opcode(frame)==1&&frame[16]==1))throw new InvalidDataException("Source TCP login rejected");
        var roster=await Exchange(8,[]);
        if(!roster.Any(frame=>frame[0]==0&&Opcode(frame)==2))throw new InvalidDataException("Source roster missing");

        async Task Case(string phase,ushort op,byte[] body,string title)
        {
            var before=Capture();long now=DateTimeOffset.UtcNow.ToUnixTimeMilliseconds();
            var frames=await Exchange(op,body);
            var after=Capture();
            SamePhysical(before,after,title);
            if(frames.Length!=1||frames[0][0]!=1||Opcode(frames[0])!=op||frames[0][16]!=0)
                throw new InvalidDataException($"Source fallback expected one rejection: {phase}/{title} count={frames.Length}");
            cases.Add(new{Name=title,Master=master,Phase=phase,Opcode=op,Body=body,Now=now,Frames=frames,Before=before,After=after});
        }
        foreach(var (op,body,name) in new (ushort,byte[],string)[]{
            (680,[],"empty680"),(680,[0xff],"short680"),(680,[1,2,3],"three680"),
            (680,Body(Unknown,4),"unknown680"),(680,Body(313,8),"unselected-honey680"),
            (680,Body(322,16),"unselected-juicer680"),(680,Body(601,4),"unselected-pixel680"),
            (680,Body(2557,4),"unselected-airship680"),
            (681,[],"empty681"),(681,[1,2,3],"short681"),(681,Body(312,12),"unselected-journey681"),
            (681,Body(2208,16),"unselected-week681"),(681,Body(4171,44),"unselected-destiny681"),
            (613,[],"old613"),(613,[1],"old613-option"),(614,[],"unselected614-empty"),
            (614,[1],"unselected614-task"),(614,Body(Unknown,13),"unselected614-shape")})
            await Case("Roster",op,body,name);

        var entry=await Exchange(4,[0,0]);
        if(!entry.Any(frame=>frame[0]==1&&Opcode(frame)==4&&frame[16]==1)||
           !entry.Any(frame=>frame[0]==0&&Opcode(frame)==23))throw new InvalidDataException("Source selected role entry missing");
        foreach(var (op,body,name) in new (ushort,byte[],string)[]{
            (680,[],"selected-empty680"),(680,[1,2,3],"selected-short680"),
            (680,Body(0,4),"selected-zero680"),(680,Body(Unknown,4),"selected-unknown680"),
            (680,Body(uint.MaxValue,12),"selected-max680"),(680,Body(2347,4),"storage-juicer-key680"),
            (680,Body(143,8),"claim-only-jar680"),(680,Body(4171,16),"destiny-other-route680"),
            (681,[],"selected-empty681"),(681,[1,2,3],"selected-short681"),
            (681,Body(Unknown,4),"selected-id681"),(681,Body(Unknown,5),"selected-unaligned5"),
            (681,Body(Unknown,7),"selected-unaligned7"),(681,Body(Unknown,8),"selected-aligned8"),
            (681,Body(Unknown,12),"selected-aligned12"),(681,Body(Unknown,16),"selected-aligned16"),
            (681,Body(uint.MaxValue,44),"selected-aligned44"),(681,Body(Unknown,45),"selected-oversize45"),
            (681,Body(Unknown,48),"selected-oversize48"),(613,[],"selected-old613-empty"),
            (613,[4],"selected-old613-option"),(613,Body(Unknown,13),"selected-old613-shape")})
            await Case("Town",op,body,name);
        // Retry the same unknown route before returning to the roster.
        await Case("Town",680,Body(Unknown,4),"retry680");
        await Case("Town",681,Body(Unknown,44),"retry681");
        var deselect=await Exchange(7,[]);
        if(!deselect.Any(frame=>frame[0]==1&&Opcode(frame)==7&&frame[16]==1))throw new InvalidDataException("Source roster return failed");
        await Case("Roster",614,[1],"after-roster614");
        sessions.Add(new{Master=master,Settings=settings,UnknownVisible=visible,LoginBody=loginBody,LoginReply=loginReply,Now=DateTimeOffset.UtcNow.ToUnixTimeMilliseconds(),RoleId=row.Id});
        using(var finish=new CancellationTokenSource(TimeSpan.FromSeconds(10)))
        {
            await Send(3,[0],finish.Token);
            var ack=await Read(wire,finish.Token);
            if(ack[0]!=1||Opcode(ack)!=3||ack[16]!=1)throw new InvalidDataException("Source exit acknowledgment missing");
            if(await wire.ReadAsync(new byte[1],finish.Token)!=0)throw new InvalidDataException("Source exit did not close the original TCP session");
        }
    }
}
finally
{
    auth.Stop();stop.Cancel();listener.Stop();await authLoop;await gameLoop;
}
if(cases.Count!=86||sessions.Count!=2)throw new InvalidDataException($"Incomplete original activity fallback: {cases.Count}");
File.WriteAllBytes(output,JsonSerializer.SerializeToUtf8Bytes(new{SourceCommit=Pin,RustCommit=rust,Complete=true,Initial=initial,Sessions=sessions,Cases=cases}));
Console.WriteLine($"CSHARP_ACTIVITY_ROUTE_SOURCE_PASS cases={cases.Count} sessions={sessions.Count} SQL=actual TCP=actual enabled-unknown=actual source={Pin} rust={rust}");

record PhysicalDocument(string Key,long Revision,string Raw);
record Physical(long Revision,string Globals,string[] Accounts,string[] Characters,PhysicalDocument[] Documents);
