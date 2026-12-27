using System.Buffers.Binary;
using System.Net;
using System.Net.Sockets;
using System.Text;
using System.Text.Json;
using System.Text.Json.Nodes;
using System.Reflection;
using System.Text.RegularExpressions;
using FreshRoot;
using MySqlConnector;

const string Pin="68d38fbd5e2a26e6cbef6a500325a27299ddac1f";
if(args.Length!=1)throw new ArgumentException("Explicit output JSON path is required.");
string rust=Environment.GetEnvironmentVariable("RUST_COMMIT")??"";
if(Environment.GetEnvironmentVariable("SOURCE_COMMIT")!=Pin||!Regex.IsMatch(rust,"^[0-9a-f]{40}$"))throw new InvalidDataException("Checkout pins required");
string connection=Environment.GetEnvironmentVariable("CN100_MYSQL_CONNECTION")??throw new InvalidDataException("Dedicated source database required");
var options=new MySqlConnectionStringBuilder(connection);
if(options.Server!="127.0.0.1"||options.Port!=33360||options.UserID!="cn100_audit"||string.IsNullOrEmpty(options.Password)||!Regex.IsMatch(options.Database,"^dnf100_journey_window_source_[0-9]+$"))
    throw new InvalidDataException("Dedicated loopback activity source fixture required");
string output=Path.GetFullPath(args[0]), dir=Path.GetDirectoryName(output)!;
Directory.CreateDirectory(dir);
var cfg=new AppConfig();
CharStore.InitializeMySql(cfg);
var log=new FileLog(Path.Combine(dir,"journey-window-source-log"));
var store=new CharStore(cfg,log,Path.Combine(dir,"journey-window-source-world"));
if(store.Counts()!=(0,0)||!store.CreateAccount("tcp_account","tcp-test-only"))
    throw new InvalidDataException("Original source fixture account unavailable");
var row=store.CreateCharacter("tcp_account","旅程窗口",9,0,CharStore.NormalizeCareer(9,1))??throw new InvalidDataException("Original source fixture role unavailable");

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
static byte[] Body(uint id,int size)
{
    byte[] bytes=new byte[size];
    if(size>=4)BinaryPrimitives.WriteUInt32LittleEndian(bytes,id);
    for(int i=4;i<size;i++)bytes[i]=(byte)(i*7+19);
    return bytes;
}
static ushort Opcode(byte[] frame)=>BinaryPrimitives.ReadUInt16LittleEndian(frame.AsSpan(1));
static async Task<byte[]> Read(NetworkStream stream,CancellationToken token)=>await Wire.ReadServerFrameAsync(stream,token);

// Seed an old account Journey book via genuine source types and source CAS.
// The active C4 must roll day and week from this historical progress; the
// inactive pass must leave it untouched. No private packet builder is used.
const BindingFlags Hidden=BindingFlags.NonPublic|BindingFlags.Static;
var auctionType=typeof(GameServer).GetNestedType("AuctionState",BindingFlags.NonPublic)!;
var festivalType=typeof(GameServer).GetNestedType("Festival",BindingFlags.NonPublic)!;
var oldAuction=JsonSerializer.SerializeToNode(Activator.CreateInstance(auctionType,true),auctionType)!.AsObject();
var oldFestival=JsonSerializer.SerializeToNode(Activator.CreateInstance(festivalType,true),festivalType)!.AsObject();
int day=(int)typeof(GameServer).GetMethod("FestivalDay",Hidden)!.Invoke(null,[DateTimeOffset.UtcNow])!;
var oldBook=oldFestival["Journey"]!.AsObject();
oldBook["Day"]=day-8;oldBook["LoginDay"]=day-8;oldBook["Week"]=(day-11)/7;
oldBook["WeekLogins"]=4;oldBook["TodayProper"]=7;oldBook["TodayMonsters"]=81;oldBook["WeekProper"]=29;oldBook["WeekGrowth"]=11;oldBook["WeekRaids"]=3;
oldBook["Version"]=11;oldBook["Progress"]![0]=9;oldBook["PeriodClaims"]=new JsonArray($"D{day-8}/0",$"W{(day-11)/7}/8");
oldAuction["Festivals"]!["tcp_account"]=oldFestival;
oldAuction["Festivals"]!["journey_foreign_owner"]=JsonSerializer.SerializeToNode(Activator.CreateInstance(festivalType,true),festivalType);
store.ReadNativeDocument("auction-mailbox");
store.SaveNativeDocument("auction-mailbox",JsonSerializer.SerializeToUtf8Bytes(JsonSerializer.Deserialize(oldAuction.ToJsonString(),auctionType),auctionType));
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
        var changes=config.Events.Select(entry=>entry with {Enabled=entry.Id==389}).ToArray();
        var settings=game.Activities.Update(config.Revision,master,changes);
        bool visible=ActivityControl.VisibleEventIds(settings).Contains((ushort)389);
        if(visible!=master)throw new InvalidDataException("Source Journey master fixture failed");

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
            var selected=frames.Where(f=>Opcode(f) is 681 or 1292 or 1785 or 108).ToArray();
            if(op==681 && (!selected.Any(f=>f[0]==1&&Opcode(f)==681)|| selected.Count(f=>Opcode(f)==1292)!=(master&&phase=="Town"?1:0)|| selected.Count(f=>Opcode(f)==1785)!=(master&&phase=="Town"?1:0)))
                throw new InvalidDataException("Original Journey response missing: "+title);
            cases.Add(new{Name=title,Master=master,Phase=phase,Opcode=op,Body=body,Now=now,Frames=selected,Before=before,After=after});
        }
        await Case("Roster",681,Body(312,12),"roster-312");
        await Case("Roster",4,[0,0],"entry");
        await Task.Delay(80);
        await Case("Town",681,Body(312,4),"open-312");
        await Task.Delay(80);
        await Case("Town",681,Body(389,4),"open-389");
        await Case("Town",681,Body(389,8),"malformed-389");
        await Task.Delay(80);
        await Case("Town",681,Body(312,4),"retry-312");
        await Case("Town",1715,new byte[16],"same-period-heartbeat");
        await Case("Town",7,[],"exit");
        await Case("Roster",681,Body(389,4),"after-exit");
        sessions.Add(new{Master=master,Settings=settings,Visible=visible,LoginBody=loginBody,LoginReply=loginReply,RosterFrames=roster.Where(f=>Opcode(f)==108).ToArray(),RoleId=row.Id});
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
if(cases.Count!=18||sessions.Count!=2)throw new InvalidDataException($"Incomplete original journey window: {cases.Count}");
File.WriteAllBytes(output,JsonSerializer.SerializeToUtf8Bytes(new{SourceCommit=Pin,RustCommit=rust,Complete=true,Initial=initial,Sessions=sessions,Cases=cases}));
Console.WriteLine($"CSHARP_JOURNEY_WINDOW_SOURCE_PASS cases={cases.Count} sessions={sessions.Count} SQL=actual TCP=actual journey=actual source={Pin} rust={rust}");

record PhysicalDocument(string Key,long Revision,string Raw);
record Physical(long Revision,string Globals,string[] Accounts,string[] Characters,PhysicalDocument[] Documents);
