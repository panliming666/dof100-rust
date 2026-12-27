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
if(options.Server!="127.0.0.1"||options.Port!=33360||options.UserID!="cn100_audit"||string.IsNullOrEmpty(options.Password)||!Regex.IsMatch(options.Database,"^dnf100_town_area_resend_source_[0-9]+$"))throw new InvalidDataException("Dedicated loopback fixture required");
string output=Path.GetFullPath(args[0]),dir=Path.GetDirectoryName(output)!;
Directory.CreateDirectory(dir);
var cfg=new AppConfig();CharStore.InitializeMySql(cfg);
var log=new FileLog(Path.Combine(dir,"area-resend-source-log"));
var store=new CharStore(cfg,log,Path.Combine(dir,"area-resend-source-world"));
if(store.Counts()!=(0,0)||!store.CreateAccount("tcp_account","tcp-test-only")||!store.CreateAccount("foreign_account","tcp-test-only"))throw new InvalidDataException("Source account required");
const BindingFlags Hidden=BindingFlags.NonPublic|BindingFlags.Instance;
var commit=typeof(CharStore).GetMethod("CommitCharacterState",Hidden,null,[typeof(CharRow),typeof(string),typeof(int)],null)!;

var roles=new List<CharRow>();
for(int slot=0;slot<3;slot++)
{
    string account=slot==2?"foreign_account":"tcp_account";
    var row=store.CreateCharacter(account,$"重发{slot:D2}",slot==2?9:0,slot==2?0:slot,(byte)(slot==2?CharStore.NormalizeCareer(9,1):0))??throw new InvalidDataException("Source original role creation");
    var state=JsonNode.Parse(row.StateJson)!.AsObject();state["tutorial_finished"]=true;state["accepted_quests"]=new JsonArray();state["completed_quests"]=new JsonArray();state["gold"]=0;state["inventory"]=new JsonArray();
    state["level"]=1;state["exp"]=CharStore.TotalExpForLevel(1);state["town_rest_seconds"]=0;
    roles.Add((CharRow?)commit.Invoke(store,[store.FindCharacter(row.Id),state.ToJsonString(),1])??throw new InvalidDataException("Source ordinary fixture save"));
}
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
var initial=Capture();
var pending=new AuthPending();var auth=new AuthHttpHost(store,log,pending);
using var stop=new CancellationTokenSource();var authLoop=auth.RunAsync(stop.Token);
var listener=new TcpListener(IPAddress.Loopback,0);listener.Start();
var game=new GameServer(cfg,store,log,pending);var config=game.Activities.Read();game.Activities.Update(config.Revision,false,config.Events.Select(e=>e with {Enabled=false}).ToArray());var gameLoop=game.RunAsync(listener,stop.Token);
var sessions=new List<object>();var cases=new List<object>();var boundaries=new List<object>();object? stale=null;object? pipeline=null;
static ushort Opcode(byte[] f)=>BinaryPrimitives.ReadUInt16LittleEndian(f.AsSpan(1));
bool Equal(Physical a,Physical b)=>JsonSerializer.Serialize(a)==JsonSerializer.Serialize(b);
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

var online=(System.Collections.Concurrent.ConcurrentDictionary<int,GameSession>)typeof(GameServer).GetField("_online",Hidden)!.GetValue(game)!;
object Runtime(GameSession s)=>new{s.Phase,s.Town,s.Area,s.X,s.Y,s.Dir,s.DungeonId,s.MapId,s.Room,s.BackpackInitSent,s.InLoginRoom};
async Task Case(NativeClient c,string name,byte[] body,int role=-1)
{
    var before=Capture();var prior=role<0?null:Runtime(online[roles[role].Id]);
    var frames=await c.Exchange(132,body);var after=Capture();
    var runtime=role<0?null:Runtime(online[roles[role].Id]);
    if(!Equal(before,after))throw new InvalidDataException("C132 changed original SQL "+name);
    if(role<0&&frames.Length!=0)throw new InvalidDataException("C132 unselected not silent "+name);
    if(role>=0&&(frames.Length<2||Opcode(frames[0])!=23||Opcode(frames[1])!=24||online[roles[role].Id].Phase!="Town"))throw new InvalidDataException("Source C132 not current two frames "+name+" "+string.Join(",",frames.Select(Opcode)));
    cases.Add(new{Name=name,Body=body,Role=role<0?0:roles[role].Id,Before=before,After=after,BeforeRuntime=prior,AfterRuntime=runtime,Frames=frames});
}
async Task CheckAck(NativeClient c,ushort op,byte[] body)
{
    var frames=await c.Exchange(op,body);if(!frames.Any(f=>f[0]==1&&Opcode(f)==op&&f[16]==1))throw new InvalidDataException("Source setup rejected "+op);
}
byte[] Area(uint town,byte area,ushort x,ushort y,byte dir=5){var b=new byte[20];BitConverter.GetBytes(town).CopyTo(b,0);b[4]=area;BitConverter.GetBytes(x).CopyTo(b,5);BitConverter.GetBytes(y).CopyTo(b,7);b[9]=dir;return b;}
byte[] Move(ushort x,ushort y,byte dir=5){var b=new byte[7];BitConverter.GetBytes(x).CopyTo(b,0);BitConverter.GetBytes(y).CopyTo(b,2);b[4]=dir;return b;}
try
{
    using var c=await Open("tcp_account","owner");
    await Case(c,"roster-empty",[]);await Case(c,"roster-wrong-length",[1,2,3]);
    using(var token=new CancellationTokenSource(TimeSpan.FromSeconds(30)))
    {
        await c.Send(4,[0,0],token.Token);await c.Send(132,[0xaa],token.Token);await c.Send(637,[],token.Token);
        var all=new List<byte[]>();for(int i=0;i<512;i++){var f=await c.Read(token.Token);if(f[0]==1&&Opcode(f)==637)break;all.Add(f);}
        int at=all.FindLastIndex(f=>Opcode(f)==23);
        if(at<0||all.Count(f=>Opcode(f)==23)!=2||all.Count(f=>Opcode(f)==24)!=2||!all.Any(f=>f[0]==1&&Opcode(f)==4&&f[16]==1)||!online[roles[0].Id].BackpackInitSent)throw new InvalidDataException("Source C4/C132 pipelined serialized initialization");
        var tail=all.Skip(at).ToArray();if(!tail.Select(Opcode).SequenceEqual(new ushort[]{23,24}))throw new InvalidDataException("Source repeated initialization burst");
        pipeline=new{Frames=tail,All=all.ToArray(),Runtime=Runtime(online[roles[0].Id]),After=Capture()};
    }
    await Case(c,"private-empty",[],0);await Case(c,"private-short",[7],0);await Case(c,"private-long",new byte[1024],0);
    // Another live socket cannot claim the already registered character.
    using(var duplicate=await Open("tcp_account","duplicate"))
    {
        var before=Capture();using var token=new CancellationTokenSource(TimeSpan.FromSeconds(20));
        await duplicate.SendPair(4,[0,0],132,[1,2],token.Token);var frames=new List<byte[]>();
        try {while(true)frames.Add(await duplicate.Read(token.Token));}catch(EndOfStreamException){}catch(IOException){}
        var after=Capture();
        if(frames.Count!=0||!Equal(before,after))throw new InvalidDataException("Source duplicate selected or processed queued C132");
        cases.Add(new{Name="duplicate-queued-retired",Body=new byte[]{1,2},Role=0,Before=before,After=after,BeforeRuntime=(object?)null,AfterRuntime=(object?)null,Frames=frames.ToArray()});
    }
    await c.Exchange(1715,[]);await c.Exchange(36,Area(38,0,622,196));
    await Case(c,"public-empty",[],0);await c.Exchange(35,Move(650,210,2));await Case(c,"public-moved",[0,1,2,3,4,5,6],0);
    using var alien=await Open("foreign_account","peer");await CheckAck(alien,4,[0,0]);await alien.Exchange(36,Area(38,0,630,200));
    await c.Probe();await alien.Probe();
    await Case(c,"public-peer-reload",[],0);
    var peerFrames=await alien.Probe();if(peerFrames.Length!=0)throw new InvalidDataException("Source resend rebroadcast to unchanged peer");
    cases.Add(new{Name="peer-no-duplicate",Body=Array.Empty<byte>(),Role=0,Before=Capture(),After=Capture(),BeforeRuntime=(object?)null,AfterRuntime=(object?)null,Frames=peerFrames});
    await Case(c,"public-peer-repeat",[1,2,3],0);
    await c.Exchange(36,Area(38,2,300,250));await alien.Probe();
    await CheckAck(c,16,[3,0,0,0,0]);await Case(c,"dungeon-select",[],0);
    await CheckAck(c,16,[3,0,0,0,0]);await CheckAck(c,37,[]);await Case(c,"dungeon-loaded",[1],0);
    await Case(c,"dungeon-resend-repeat",[],0);
    await CheckAck(c,16,[3,0,0,0,0]);await c.Exchange(7,[]);await Case(c,"after-C7",[]);
    await alien.Exchange(7,[]);
    var dispatch=typeof(GameServer).GetMethod("DispatchAsync",Hidden)!;
    var unregister=typeof(GameServer).GetMethod("UnregisterOnline",Hidden)!;
    // The exact two direct source send boundaries use the real source
    // Dispatcher and registered actor; only the stream write is injected.
    for(int fail=0;fail<2;fail++)
    {
        using var stream=new FaultStream();
        var sess=new GameSession{Authed=true,Account="tcp_account",Roster=store.ListCharacters("tcp_account"),Phase="Roster",Stream=stream,GamePort=10019,Perks=SoloPerks.Legacy,IsLoopback=true};
        await(Task)dispatch.Invoke(game,[stream,sess,"area-resend-setup",(ushort)4,new byte[]{1,0}])!;
        await(Task)dispatch.Invoke(game,[stream,sess,"area-resend-setup",(ushort)1715,Array.Empty<byte>()])!;
        await(Task)dispatch.Invoke(game,[stream,sess,"area-resend-setup",(ushort)36,Area(38,1,450,234)])!;
        await(Task)dispatch.Invoke(game,[stream,sess,"area-resend-setup",(ushort)35,Move(450,330,2)])!;
        await(Task)dispatch.Invoke(game,[stream,sess,"area-resend-setup",(ushort)36,Area(38,2,300,250)])!;
        await(Task)dispatch.Invoke(game,[stream,sess,"area-resend-setup",(ushort)16,new byte[]{3,0,0,0,0}])!;
        if(sess.Phase!="DungeonSelect"||!sess.BackpackInitSent)throw new InvalidDataException("Source boundary setup not selected dungeon");
        var before=Capture();var prior=Runtime(sess);stream.Reset(fail);bool thrown=false;
        try{await(Task)dispatch.Invoke(game,[stream,sess,"area-resend-fault",(ushort)132,new byte[]{1,2}])!;}catch(IOException){thrown=true;}
        var after=Capture();if(!thrown||!sess.TransportFailed||sess.Phase!="DungeonSelect"||stream.Successful.Count!=fail||stream.FailedFrame==null||!Equal(before,after))throw new InvalidDataException("Source area failed send boundary "+fail);
        boundaries.Add(new{Index=fail,Role=roles[1].Id,Before=before,After=after,BeforeRuntime=prior,AfterRuntime=Runtime(sess),Frames=stream.Successful.ToArray(),FailedFrame=stream.FailedFrame});
        unregister.Invoke(game,[sess]);
    }
    using(var stream=new FaultStream())
    {
        var sess=new GameSession{Authed=true,Account="tcp_account",Selected=store.FindCharacter(roles[1].Id),Phase="Town",Town=38,Area=0,BackpackInitSent=true,Stream=stream,GamePort=10019,Perks=SoloPerks.Legacy,IsLoopback=true};
        var before=Capture();stream.Reset(100);await(Task)dispatch.Invoke(game,[stream,sess,"retired-area-resend",(ushort)132,new byte[]{1}])!;var after=Capture();
        if(!Equal(before,after)||stream.Successful.Count!=1||stream.Successful[0][0]!=1||Opcode(stream.Successful[0])!=132||stream.Successful[0][16]!=0||stream.Successful[0][17]!=20)throw new InvalidDataException("Source retired owner guard");
        stale=new{Role=roles[1].Id,Before=before,After=after,Runtime=Runtime(sess),Frames=stream.Successful.ToArray()};
    }
}
finally{auth.Stop();stop.Cancel();listener.Stop();await authLoop;await gameLoop;}
if(cases.Count!=15||sessions.Count!=3||boundaries.Count!=2||stale==null||pipeline==null)throw new InvalidDataException("Incomplete source area fixture "+cases.Count);
File.WriteAllBytes(output,JsonSerializer.SerializeToUtf8Bytes(new{SourceCommit=Pin,RustCommit=rust,Initial=initial,Sessions=sessions,Cases=cases,Boundaries=boundaries,Stale=stale,Pipeline=pipeline,Complete=true}));
Console.WriteLine($"CSHARP_TOWN_AREA_RESEND_SOURCE_PASS cases={cases.Count} boundaries={boundaries.Count} stale=1 pipeline=1 SQL=actual TCP=actual source={Pin} rust={rust}");
sealed class FaultStream:MemoryStream
{
    int fail=-1,at;
    public byte[]? FailedFrame{get;private set;}
    public List<byte[]> Successful{get;}=new();
    public void Reset(int index){fail=index;at=0;Successful.Clear();SetLength(0);Position=0;}
    public override ValueTask WriteAsync(ReadOnlyMemory<byte> buffer,CancellationToken token=default)
    {
        var frame=buffer.ToArray();var op=BinaryPrimitives.ReadUInt16LittleEndian(frame.AsSpan(1));
        if(fail>=0&&op is 23 or 24 or 132)
        {
            if(at++==fail){FailedFrame=frame;throw new IOException("exact Source C132 publication failure");}
            Successful.Add(frame);
        }
        return base.WriteAsync(buffer,token);
    }
}
record PhysicalDocument(string Key,long Revision,string Raw);
record Physical(long Revision,string Globals,string[] Accounts,string[] Characters,PhysicalDocument[] Documents);
sealed class NativeClient:IDisposable
{
    public TcpClient Client{get;}=new();
    ushort sequence;
    public async Task<byte[]> Read(CancellationToken token)=>await Wire.ReadServerFrameAsync(Client.GetStream(),token);
    byte[] Packet(ushort opcode,byte[] body)
    {
        byte[] frame=new byte[13+body.Length];frame[0]=1;BinaryPrimitives.WriteUInt16LittleEndian(frame.AsSpan(1),opcode);
        BinaryPrimitives.WriteInt32LittleEndian(frame.AsSpan(3),frame.Length);BinaryPrimitives.WriteUInt16LittleEndian(frame.AsSpan(11),sequence++);
        body.CopyTo(frame,13);BinaryPrimitives.WriteUInt32LittleEndian(frame.AsSpan(7),Wire.Checksum(frame.AsSpan(11)));
        return frame;
    }
    public async Task Send(ushort opcode,byte[] body,CancellationToken token)=>await Client.GetStream().WriteAsync(Packet(opcode,body),token);
    public async Task SendPair(ushort a,byte[] x,ushort b,byte[] y,CancellationToken token)=>await Client.GetStream().WriteAsync(Packet(a,x).Concat(Packet(b,y)).ToArray(),token);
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
