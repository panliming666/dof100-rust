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
if(options.Server!="127.0.0.1"||options.Port!=33360||options.UserID!="cn100_audit"||string.IsNullOrEmpty(options.Password)||!Regex.IsMatch(options.Database,"^dnf100_town_effect_source_[0-9]+$"))throw new InvalidDataException("Dedicated loopback fixture required");
string output=Path.GetFullPath(args[0]),dir=Path.GetDirectoryName(output)!;
Directory.CreateDirectory(dir);

var cfg=new AppConfig();CharStore.InitializeMySql(cfg);
var log=new FileLog(Path.Combine(dir,"town-effect-source-log"));
string root=Path.Combine(dir,"town-effect-source-world"),stateDir=Path.Combine(root,"state");Directory.CreateDirectory(stateDir);
var defaults=new ActivityControl(stateDir).Read();
var settings=defaults with {Revision=7,MasterEnabled=false,Events=defaults.Events.Select(e=>e with {Enabled=false}).ToArray()};
File.WriteAllText(Path.Combine(stateDir,"activities.json"),JsonSerializer.Serialize(settings));
var store=new CharStore(cfg,log,root);
const BindingFlags Hidden=BindingFlags.NonPublic|BindingFlags.Instance;
var commit=typeof(CharStore).GetMethod("CommitCharacterState",Hidden,null,[typeof(CharRow),typeof(string),typeof(int)],null)!;
int day=(int)typeof(GameServer).GetMethod("FestivalDay",BindingFlags.Static|BindingFlags.NonPublic)!.Invoke(null,[DateTimeOffset.UtcNow])!;int week=(day-3)/7;



var roles=new Dictionary<string,CharRow>();var slotMap=new Dictionary<uint,ushort>();
uint[] items=[10002625,2680401,2680415,7576,10000113,10000114];
foreach(string owner in new[]{"actor","visible","far","private","faulta","faultb","faultc","healthy"})
{
    if(!store.CreateAccount(owner,"tcp-test-only"))throw new InvalidDataException("Source account");
    var row=store.CreateCharacter(owner,$"烟火{roles.Count:D2}",0,0,0)??throw new InvalidDataException("Source role");
    var state=JsonNode.Parse(row.StateJson)!.AsObject();state["tutorial_finished"]=true;state["accepted_quests"]=new JsonArray();state["completed_quests"]=new JsonArray();state["gold"]=12345;state["inventory"]=new JsonArray();state["level"]=20;state["exp"]=CharStore.TotalExpForLevel(20);state["created"]=DateTimeOffset.UtcNow.AddDays(-40).ToUnixTimeSeconds();
    row=(CharRow?)commit.Invoke(store,[store.FindCharacter(row.Id),state.ToJsonString(),20])??throw new InvalidDataException("Source role save");
    if(owner=="actor"||owner.StartsWith("fault")){
        foreach(uint item in items){
            if(CharStore.CategoryRange(item)!=(65,120))throw new InvalidDataException("Unexpected original pure effect category "+item);
            var added=store.AddInventoryItem(owner,row.Id,item,4);row=added.Row??throw new InvalidDataException("Source original actual item receipt "+item);
            if(!CharStore.AllowedBagPosition(row,item,added.Slot))throw new InvalidDataException("Source effect item slot invalid");
            if(owner=="actor")slotMap[item]=(ushort)added.Slot;
            else if(slotMap[item]!=added.Slot)throw new InvalidDataException("Source actual item slot mismatch");
        }
        state=JsonNode.Parse(row.StateJson)!.AsObject();
        var inv=state["inventory"]!.AsArray();inv.Add(new JsonArray(90,10002625,1));inv.Add(new JsonArray(120,10002625,1));
        state["inventory_locks"]=new JsonObject{["90"]=true};
        row=(CharRow?)commit.Invoke(store,[store.FindCharacter(row.Id),state.ToJsonString(),20])??throw new InvalidDataException("Effect test extra slot save");
    }
    roles[owner]=row;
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
var game=new GameServer(cfg,store,log,pending);var gameLoop=game.RunAsync(listener,stop.Token);
var sessions=new List<object>();var cases=new List<object>();var boundaries=new List<object>();object? reset=null;var peerCases=new List<object>();
static ushort Opcode(byte[] f)=>BinaryPrimitives.ReadUInt16LittleEndian(f.AsSpan(1));
void Sql(string statement){using var conn=new MySqlConnection(connection);conn.Open();using var cmd=new MySqlCommand(statement,conn);cmd.ExecuteNonQuery();}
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
var gate=(SemaphoreSlim)typeof(GameServer).GetField("_testCommandGate",Hidden)!.GetValue(game)!;
byte[] Req(uint item,ushort? slot=null)=>BitConverter.GetBytes(item).Concat(BitConverter.GetBytes(slot??slotMap[item])).ToArray();
byte[] Area(byte area,ushort x=622,ushort y=196){var b=new byte[20];BitConverter.GetBytes(38u).CopyTo(b,0);b[4]=area;BitConverter.GetBytes(x).CopyTo(b,5);BitConverter.GetBytes(y).CopyTo(b,7);b[9]=5;return b;}
async Task Select(NativeClient c,string owner){var f=await c.Exchange(4,[0,0]);if(!f.Any(x=>x[0]==1&&Opcode(x)==4&&x[16]==1)||!online.ContainsKey(roles[owner].Id))throw new InvalidDataException("Actual C4 "+owner);}
byte[][] Effects(byte[][] fs)=>fs.Where(f=>Opcode(f)==219).ToArray();
async Task Age(string owner,uint item){await gate.WaitAsync();try{online[roles[owner].Id].PotionReadyAt[(int)item]=Environment.TickCount64;}finally{gate.Release();}}
long Delay(uint item)=>item switch{2680401 or 2680415=>10000,7576=>5000,10000113 or 10000114=>1000,10002625=>100,_=>0};
void Trigger(int id,bool delay)
{
    string F(string side)=>$"JSON_EXTRACT(JSON_UNQUOTE(JSON_EXTRACT({side}.snapshot_json,'$.StateJson')),'$.inventory')";
    Sql($"CREATE TRIGGER effect_fault BEFORE UPDATE ON cn100_characters FOR EACH ROW BEGIN IF NEW.character_id={id} AND NOT ({F("NEW")}<=>{F("OLD")}) THEN "+(delay?"DO SLEEP(2);":"SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='actual town effect save failure';")+" END IF; END");
}
async Task WaitBlocked(){using var conn=new MySqlConnection(connection);conn.Open();for(int i=0;i<150;i++){using var cmd=new MySqlCommand("SELECT COUNT(*) FROM information_schema.PROCESSLIST WHERE STATE='User sleep' AND DB=DATABASE()",conn);if(Convert.ToInt64(cmd.ExecuteScalar())>0)return;await Task.Delay(10);}throw new InvalidDataException("Actual effect SQL delay missing");}
async Task WaitOffline(int id){for(int i=0;i<400;i++){if(!online.ContainsKey(id))return;await Task.Delay(10);}throw new InvalidDataException("Actor still online");}
var viewers=new Dictionary<string,NativeClient>();
async Task Case(NativeClient c,string name,byte[] b,bool success,bool selected=true,bool age=false,bool fault=false,bool visible=false)
{
    uint item=b.Length>=4?BitConverter.ToUInt32(b):0;
    if(age)await Age("actor",item);
    var before=Capture();if(fault)Trigger(roles["actor"].Id,false);
    var session=selected?online[roles["actor"].Id]:null;
    long readyBefore=session?.PotionReadyAt.GetValueOrDefault((int)item)??0;
    long tick=Environment.TickCount64;var frames=await c.Exchange(251,b);long end=Environment.TickCount64;
    if(fault)Sql("DROP TRIGGER effect_fault");var after=Capture();
    long readyAfter=session?.PotionReadyAt.GetValueOrDefault((int)item)??0;
    if(success&&!(readyAfter>=tick+Delay(item)&&readyAfter<=end+Delay(item))||!success&&readyAfter!=readyBefore)throw new InvalidDataException("Source cooldown "+name);
    var ack=frames.Single(f=>f[0]==1&&Opcode(f)==251);if((ack[16]==1)!=success)throw new InvalidDataException("Source effect result "+name);
    var peer=new Dictionary<string,byte[][]>();
    foreach(var v in viewers){var effect=Effects(await v.Value.Probe());int count=visible&&v.Key=="visible"?1:0;if(effect.Length!=count)throw new InvalidDataException("Source peer scene "+name+" "+v.Key);peer[v.Key]=effect;}
    cases.Add(new{Name=name,Body=b,Success=success,Selected=selected,Age=age,Fault=fault,Visible=visible,Before=before,After=after,Frames=frames,Peer=peer,ReadyBefore=readyBefore,ReadyAfter=readyAfter,Tick=tick,End=end});
}
try{
    using var c=await Open("actor","actor");
    await Case(c,"unselected",Req(10002625),false,false);
    await Select(c,"actor");
    foreach(string v in new[]{"visible","far","private"}){
        var p=await Open(v,v);viewers[v]=p;await Select(p,v);
        if(v=="far")await p.Exchange(36,Area(2,300,250));
        if(v=="visible")await p.Exchange(36,Area(0));
        await c.Probe();
    }
    foreach(var p in viewers.Values)await p.Probe();
    await Case(c,"bad-shape",Req(10002625)[..5],false);
    await Case(c,"private-effect",Req(10002625),true);
    await c.Exchange(36,Area(0));foreach(var p in viewers.Values)await p.Probe();await c.Probe();
    foreach(uint item in items.Skip(1))await Case(c,"pure-"+item,Req(item),true,visible:true);
    await Case(c,"cooldown",Req(2680401),false);
    await Case(c,"wrong-slot",Req(10002625,89),false,age:true);
    await Case(c,"locked",Req(10002625,90),false,age:true);
    await Case(c,"unopened",Req(10002625,120),false,age:true);
    await Case(c,"unsupported",Req(2749112,65),false);
    await Case(c,"long",Req(10002625).Concat(new byte[]{0}).ToArray(),false);
    await Case(c,"expired-cooldown",Req(2680401),true,age:true,visible:true);
    await Case(c,"sql-reject",Req(2680415),false,age:true,fault:true);
    await Case(c,"sql-retry",Req(2680415),true,visible:true);
    await c.Exchange(36,Area(2,300,250));foreach(var p in viewers.Values)await p.Probe();
    var enter=await c.Exchange(16,[3,0,0,0,0]);if(!enter.Any(f=>f[0]==1&&Opcode(f)==16&&f[16]==1))throw new InvalidDataException("Source actual dungeon selection");
    await Case(c,"dungeon-select",Req(2680401),false,age:true);
    await c.Exchange(7,[]);await Select(c,"actor");
    foreach(var p in viewers.Values)await p.Probe();
    await Case(c,"fresh-long",Req(2680415),true);
    await c.Exchange(7,[]);await Select(c,"actor");foreach(var p in viewers.Values)await p.Probe();
    await Case(c,"reselect-cooldown-cleared",Req(2680415),true);
    await c.Exchange(36,Area(0));foreach(var p in viewers.Values)await p.Probe();await c.Probe();
    await Age("actor",2680401);int id=roles["actor"].Id;var before=Capture();var b=Req(2680401);Trigger(id,true);
    using(var token=new CancellationTokenSource(TimeSpan.FromSeconds(20))){await c.Send(251,b,token.Token);await WaitBlocked();c.Client.Client.LingerState=new LingerOption(true,0);c.Dispose();await WaitOffline(id);}
    Sql("DROP TRIGGER effect_fault");var after=Capture();
    var logs=File.ReadAllText(Path.Combine(dir,"town-effect-source-log","log","server.log"));if(!logs.Contains("native-send-disconnected opcode=251 account=actor"))throw new InvalidDataException("Source real C251 RST missing");
    var peer=new Dictionary<string,byte[][]>();foreach(var v in viewers){var f=Effects(await v.Value.Probe());if(f.Length!=0)throw new InvalidDataException("Source failed sender broadcast");peer[v.Key]=f;}
    using var back=await Open("actor","reconnect");await Select(back,"actor");reset=new{Role=id,Body=b,Before=before,After=after,Reconnect=Capture(),Blocked=true,Peer=peer};await back.Exchange(7,[]);
    var dispatch=typeof(GameServer).GetMethod("DispatchAsync",Hidden)!;var unregister=typeof(GameServer).GetMethod("UnregisterOnline",Hidden)!;
    for(int fail=0;fail<3;fail++){
        string owner="fault"+(char)('a'+fail);using var q=await Open(owner,owner);await Select(q,owner);var sess=online[roles[owner].Id];
        var prior=Capture();var req=Req(10002625);var tick=Environment.TickCount64;using var stream=new FaultStream(fail);bool thrown=false;
        try{await(Task)dispatch.Invoke(game,[stream,sess,"town-effect-fault",(ushort)251,req])!;}catch(IOException){thrown=true;}
        var end=Environment.TickCount64;var post=Capture();long ready=sess.PotionReadyAt.GetValueOrDefault(10002625);
        if(!thrown||!sess.TransportFailed||stream.FailedFrame==null||stream.Successful.Count!=fail||ready<tick+100||ready>end+100)throw new InvalidDataException("Source effect boundary "+fail);
        boundaries.Add(new{Account=owner,Role=roles[owner].Id,Index=fail,Body=req,Before=prior,After=post,Frames=stream.Successful.ToArray(),FailedFrame=stream.FailedFrame,Ready=ready,Tick=tick,End=end});
        unregister.Invoke(game,[sess]);
    }
    // Reuse a real reconnected actor, two same-screen viewers, and real
    // private/different-area observers. Prove the target's writer fails while
    // the authoritative C251 transaction is blocked, rather than simulating
    // a receipt or merely disconnecting a viewer before the command.
    await Select(back,"actor");await back.Exchange(36,Area(0));foreach(var p in viewers.Values)await p.Probe();
    var healthy=await Open("healthy","healthy");viewers["healthy"]=healthy;await Select(healthy,"healthy");await healthy.Exchange(36,Area(0));
    foreach(var p in viewers.Values)await p.Probe();await back.Probe();
    async Task PeerCase(string name,uint item,bool failTarget){
        await Age("actor",item);var prior=Capture();var req=Req(item);byte[][] frames;bool blocked=false;
        if(failTarget){
            Trigger(id,true);
            try{
                var command=back.Exchange(251,req);
                await WaitBlocked();blocked=true;
                var target=viewers["visible"];
                // The original target command is waiting at the serialized
                // dispatch gate, so TCP teardown cannot unregister it early.
                using(var token=new CancellationTokenSource(TimeSpan.FromSeconds(5)))await target.Send(637,[],token.Token);
                await Task.Delay(100);
                target.Client.Client.LingerState=new LingerOption(true,0);target.Dispose();viewers.Remove("visible");
                frames=await command;
            }finally{Sql("DROP TRIGGER effect_fault");}
            await WaitOffline(roles["visible"].Id);
            string logText=File.ReadAllText(Path.Combine(dir,"town-effect-source-log","log","server.log"));
            if(!logText.Contains("native-send-disconnected opcode=219 account=visible")||!logText.Contains($"native-peer-delivery-failed opcode=219 char={roles["visible"].Id} origin={id}"))throw new InvalidDataException("Actual original peer N219 transport failure absent");
        }else frames=await back.Exchange(251,req);
        if(!frames.Any(f=>f[0]==1&&Opcode(f)==251&&f[16]==1)||!online.ContainsKey(id)||!online.ContainsKey(roles["healthy"].Id))throw new InvalidDataException("Source owner/healthy peer not live");
        // Failed peer retirement may append presence-only N2/N6/N24 to
        // the origin. Retain those frames separately; C251 receipt exactly
        // ACK251 -> N219 -> N14, and all peer N219 are individually fenced.
        var receipt=frames.Where(f=>Opcode(f) is 251 or 219 or 14).ToArray();
        if(!receipt.Select(Opcode).SequenceEqual(new ushort[]{251,219,14}))throw new InvalidDataException("Source C251 receipt order");
        var actualPeers=new Dictionary<string,byte[][]>();
        foreach(var v in viewers){var f=Effects(await v.Value.Probe());int n=v.Key is "visible" or "healthy"?1:0;if(f.Length!=n||n==1&&!f[0].AsSpan(16).SequenceEqual(receipt[1].AsSpan(16)))throw new InvalidDataException("Source peer exact receipt "+v.Key);actualPeers[v.Key]=f;}
        if(failTarget&&online.ContainsKey(roles["visible"].Id))throw new InvalidDataException("Failed peer retained");
        var post=Capture();peerCases.Add(new{Name=name,Role=id,Target=roles["visible"].Id,Body=req,Before=prior,After=post,Frames=receipt,AllFrames=frames,Peer=actualPeers,Failed=failTarget,Blocked=blocked,TargetOnline=online.ContainsKey(roles["visible"].Id),HealthyOnline=online.ContainsKey(roles["healthy"].Id)});
    }
    await PeerCase("before-peer-failure",10000113,false);
    await PeerCase("actual-peer-rst",10000114,true);
    var returned=await Open("visible","visible-return");viewers["visible"]=returned;await Select(returned,"visible");await returned.Exchange(36,Area(0));foreach(var p in viewers.Values)await p.Probe();await back.Probe();
    await PeerCase("new-peer-receives",10002625,false);
    await back.Exchange(7,[]);

}
finally{foreach(var v in viewers.Values)v.Dispose();auth.Stop();stop.Cancel();listener.Stop();await authLoop;await gameLoop;}
if(cases.Count!=20||boundaries.Count!=3||peerCases.Count!=3||reset==null)throw new InvalidDataException("Incomplete source effect cases "+cases.Count);
File.WriteAllBytes(output,JsonSerializer.SerializeToUtf8Bytes(new{SourceCommit=Pin,RustCommit=rust,Initial=initial,Settings=settings,Now=DateTimeOffset.UtcNow.ToUnixTimeSeconds(),Day=day,Sessions=sessions,Cases=cases,Boundaries=boundaries,Reset=reset,PeerCases=peerCases,Slots=slotMap,Complete=true}));
Console.WriteLine("CSHARP_TOWN_EFFECT_PASS cases=20 boundaries=3 reset=1");
Console.WriteLine("CSHARP_TOWN_EFFECT_PEER_PASS cases=3 real-peer-N219-failure=1");
sealed class FaultStream(int fail):MemoryStream
{
    int at;public byte[]? FailedFrame{get;private set;} public List<byte[]> Successful{get;}=new();
    public override ValueTask WriteAsync(ReadOnlyMemory<byte> buffer,CancellationToken token=default)
    {
        var frame=buffer.ToArray();var op=BinaryPrimitives.ReadUInt16LittleEndian(frame.AsSpan(1));
        if(op is 251 or 219 or 14){if(at++==fail){FailedFrame=frame;throw new IOException("Exact original C251 send failure");}Successful.Add(frame);}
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
