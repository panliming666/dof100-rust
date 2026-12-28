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
if(options.Server!="127.0.0.1"||options.Port!=33360||options.UserID!="cn100_audit"||string.IsNullOrEmpty(options.Password)||!Regex.IsMatch(options.Database,"^dnf100_altar_count_page_source_[0-9]+$"))throw new InvalidDataException("Dedicated loopback fixture required");
string output=Path.GetFullPath(args[0]),dir=Path.GetDirectoryName(output)!;
Directory.CreateDirectory(dir);
var cfg=new AppConfig();CharStore.InitializeMySql(cfg);
var log=new FileLog(Path.Combine(dir,"altar-count-page-source-log"));
var store=new CharStore(cfg,log,Path.Combine(dir,"altar-count-page-source-world"));

const string Owner="altar_count_account",Password="altar-count-page-only";
if(store.Counts()!=(0,0)||!store.CreateAccount(Owner,Password))throw new InvalidDataException("Fresh own fixture required");
const BindingFlags Hidden=BindingFlags.NonPublic|BindingFlags.Instance;
var commit=typeof(CharStore).GetMethod("CommitCharacterState",Hidden,null,[typeof(CharRow),typeof(string),typeof(int)],null)!;
var day=DateTimeOffset.UtcNow;
var defs=new(int Level,string Day,int Infinite,int Ultimate)[]{(59,CharStore.DungeonCountsDay(day),1,2),(60,CharStore.DungeonCountsDay(day),1,2),(64,CharStore.DungeonCountsDay(day.AddDays(-1)),3,3),(65,CharStore.DungeonCountsDay(day),3,1),(90,CharStore.DungeonCountsDay(day.AddDays(1)),2,3)};
var roles=new List<CharRow>();
for(int slot=0;slot<defs.Length;slot++)
{
    var def=defs[slot];var row=store.CreateCharacter(Owner,$"祭坛显示{slot:D2}",0,slot,0)??throw new InvalidDataException("Source own character");
    var state=JsonNode.Parse(row.StateJson)!.AsObject();
    state["tutorial_finished"]=true;state["accepted_quests"]=new JsonArray();state["completed_quests"]=new JsonArray(3280);state["level"]=def.Level;state["exp"]=CharStore.TotalExpForLevel(def.Level);state["town_rest_seconds"]=0;
    state["altar_entry_day"]=def.Day;state["infinite_altar_entries"]=def.Infinite;state["ultimate_altar_entries"]=def.Ultimate;
    roles.Add((CharRow?)commit.Invoke(store,[store.FindCharacter(row.Id),state.ToJsonString(),def.Level])??throw new InvalidDataException("Source owned ordinary archive fixture"));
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
var sessions=new List<object>();var cases=new List<object>();var boundaries=new List<object>();var preludes=new List<object>();
static ushort Opcode(byte[] f)=>BinaryPrimitives.ReadUInt16LittleEndian(f.AsSpan(1));
bool Equal(Physical a,Physical b)=>JsonSerializer.Serialize(a)==JsonSerializer.Serialize(b);
async Task<NativeClient> Open(string account,string label)
{
    byte[] loginBody=JsonSerializer.SerializeToUtf8Bytes(new{account,password="altar-count-page-only",mac="aabbccddee10"});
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
byte[] Area(uint town,byte area,ushort x,ushort y,byte dir=5){var b=new byte[20];BitConverter.GetBytes(town).CopyTo(b,0);b[4]=area;BitConverter.GetBytes(x).CopyTo(b,5);BitConverter.GetBytes(y).CopyTo(b,7);b[9]=dir;return b;}
byte[] TownBody=Area(38,0,622,196),AltarBody=Area(38,5,300,250);
async Task Select(NativeClient c,int slot){
    var frames=await c.Exchange(4,BitConverter.GetBytes((ushort)slot));
    if(!frames.Any(f=>f[0]==1&&Opcode(f)==4&&f[16]==1))throw new InvalidDataException("Source own C4");
    await c.Exchange(1715,[]);var scene=await c.Exchange(36,TownBody);
    preludes.Add(new{Slot=slot,Area=0,Frames=scene.Where(f=>Opcode(f) is 23 or 24).ToArray()});
    if(!online.TryGetValue(roles[slot].Id,out var s)||s.Phase!="Town"||s.Town!=38||s.Area!=0)throw new InvalidDataException("Original normal Town C36");
}
async Task GoAltar(NativeClient c,int slot){
    var scene=await c.Exchange(36,AltarBody);var s=online[roles[slot].Id];
    preludes.Add(new{Slot=slot,Area=5,Frames=scene.Where(f=>Opcode(f) is 23 or 24).ToArray()});
    if(s.Phase!="Town"||s.Town!=38||s.Area!=5||s.SpecialRunKind!=0)throw new InvalidDataException("Original legal Town38 area5");
    await c.Probe();
}
static uint Dungeon(byte[] f)=>BinaryPrimitives.ReadUInt32LittleEndian(f.AsSpan(16));
static bool CountFrame(byte[] f)=>f[0]==0&&Opcode(f)==537&&f.Length==22&&Dungeon(f) is 11006 or 11007;
async Task ReadPage(NativeClient c,int slot,string name,byte[] body,bool altar){
    var id=roles[slot].Id;var s=online[id];var before=Capture();var prior=Runtime(s);long now=DateTimeOffset.UtcNow.ToUnixTimeMilliseconds();
    var frames=await c.Exchange(15,body);var after=Capture();
    if(!Equal(before,after)||JsonSerializer.Serialize(prior)!=JsonSerializer.Serialize(Runtime(s)))throw new InvalidDataException("C15 own display modified original physical or live state "+name);
    var counts=frames.Where(CountFrame).ToArray();
    var def=defs[slot];var used=def.Day==CharStore.DungeonCountsDay(DateTimeOffset.UtcNow)?(def.Infinite,def.Ultimate):(0,0);
    var wanted=new List<(uint,byte)>();if(altar&&def.Level>=60)wanted.Add((11006,(byte)Math.Max(0,3-used.Item1)));if(altar&&def.Level>=65)wanted.Add((11007,(byte)Math.Max(0,3-used.Item2)));
    if(!counts.Select(f=>(Dungeon(f),f[20])).SequenceEqual(wanted)||counts.Any(f=>f[21]!=255))throw new InvalidDataException("Original altar independent count projection "+name);
    if(!frames.Select(Opcode).SequenceEqual((altar?new ushort[]{561,342,21}:Array.Empty<ushort>()).Concat(wanted.Select(_=>(ushort)537)).Concat(new ushort[]{15,27}))||frames[^2][0]!=1||!frames[^2][16..].SequenceEqual(new byte[]{1,1,0}))throw new InvalidDataException("Original C15 order "+name+" "+string.Join(",",frames.Select(Opcode)));
    cases.Add(new{Name=name,Slot=slot,Role=id,Body=body,Now=now,Before=before,After=after,BeforeRuntime=prior,AfterRuntime=Runtime(s),Frames=frames,AtAltar=altar});
}
try{
    for(int slot=0;slot<defs.Length;slot++){
        using var c=await Open(Owner,"slot-"+slot);await Select(c,slot);
        if(slot==3)await ReadPage(c,slot,"ordinary-outside-altar",[],false);
        await GoAltar(c,slot);
        await ReadPage(c,slot,$"level-{defs[slot].Level}-first",[],true);
        await ReadPage(c,slot,$"level-{defs[slot].Level}-repeat",[0],true);
        await c.Exchange(7,[]);
    }
    using(var c=await Open(Owner,"rejoin")){
        await Select(c,3);await GoAltar(c,3);await ReadPage(c,3,"rejoin-same-counts",[],true);await c.Exchange(7,[]);
    }
    var dispatch=typeof(GameServer).GetMethod("DispatchAsync",Hidden)!;var unregister=typeof(GameServer).GetMethod("UnregisterOnline",Hidden)!;
    for(int fail=0;fail<2;fail++){
        using var stream=new FaultStream();int slot=3;
        var sess=new GameSession{Authed=true,Account=Owner,Roster=store.ListCharacters(Owner),Phase="Roster",Stream=stream,GamePort=10019,Perks=SoloPerks.Legacy,IsLoopback=true};
        await(Task)dispatch.Invoke(game,[stream,sess,"altar-display-setup",(ushort)4,BitConverter.GetBytes((ushort)slot)])!;
        await(Task)dispatch.Invoke(game,[stream,sess,"altar-display-setup",(ushort)1715,Array.Empty<byte>()])!;
        await(Task)dispatch.Invoke(game,[stream,sess,"altar-display-setup",(ushort)36,TownBody])!;
        await(Task)dispatch.Invoke(game,[stream,sess,"altar-display-setup",(ushort)36,AltarBody])!;
        if(sess.Phase!="Town"||sess.Town!=38||sess.Area!=5||sess.Selected?.Id!=roles[slot].Id||sess.SpecialRunKind!=0)throw new InvalidDataException("Source boundary setup not actual own normal altar page");
        var before=Capture();var prior=Runtime(sess);long now=DateTimeOffset.UtcNow.ToUnixTimeMilliseconds();stream.Reset(3+fail);bool thrown=false;
        try{await(Task)dispatch.Invoke(game,[stream,sess,"altar-display-fault",(ushort)15,Array.Empty<byte>()])!;}catch(IOException){thrown=true;}
        var after=Capture();
        if(!thrown||!sess.TransportFailed||stream.Successful.Count!=3+fail||stream.FailedFrame==null||!CountFrame(stream.FailedFrame)||Dungeon(stream.FailedFrame)!=(uint)(11006+fail)||!Equal(before,after)||JsonSerializer.Serialize(prior)!=JsonSerializer.Serialize(Runtime(sess)))throw new InvalidDataException("Source exact altar send boundary "+fail);
        boundaries.Add(new{Index=fail,FaultAt=3+fail,Role=roles[slot].Id,Now=now,Before=before,After=after,BeforeRuntime=prior,AfterRuntime=Runtime(sess),Frames=stream.Successful.ToArray(),FailedFrame=stream.FailedFrame});
        unregister.Invoke(game,[sess]);
    }
}finally{auth.Stop();stop.Cancel();listener.Stop();await authLoop;await gameLoop;}
if(cases.Count!=12||sessions.Count!=6||boundaries.Count!=2||preludes.Count!=12)throw new InvalidDataException("Incomplete actual source altar display fixture");
File.WriteAllBytes(output,JsonSerializer.SerializeToUtf8Bytes(new{SourceCommit=Pin,RustCommit=rust,Initial=initial,Settings=game.Activities.Read(),Sessions=sessions,Cases=cases,Boundaries=boundaries,Preludes=preludes,TownBody,AltarBody,Complete=true}));
Console.WriteLine("CSHARP_ALTAR_COUNT_PAGE_PASS cases=12 boundaries=2 TCP=actual SQL=actual");

sealed class FaultStream:MemoryStream
{
    int fail=-1,at;
    public byte[]? FailedFrame{get;private set;}
    public List<byte[]> Successful{get;}=new();
    public void Reset(int index){fail=index;at=0;Successful.Clear();SetLength(0);Position=0;}
    public override ValueTask WriteAsync(ReadOnlyMemory<byte> buffer,CancellationToken token=default)
    {
        var frame=buffer.ToArray();
        if(fail>=0)
        {
            if(at++==fail){FailedFrame=frame;throw new IOException("exact source altar display publication failure");}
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
