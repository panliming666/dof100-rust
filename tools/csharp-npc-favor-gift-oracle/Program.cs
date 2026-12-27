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
if(options.Server!="127.0.0.1"||options.Port!=33360||options.UserID!="cn100_audit"||string.IsNullOrEmpty(options.Password)||!Regex.IsMatch(options.Database,"^dnf100_npc_favor_gift_source_[0-9]+$"))throw new InvalidDataException("Dedicated loopback fixture required");
string output=Path.GetFullPath(args[0]),dir=Path.GetDirectoryName(output)!;
Directory.CreateDirectory(dir);

var cfg=new AppConfig();CharStore.InitializeMySql(cfg);
var log=new FileLog(Path.Combine(dir,"npc-favor-gift-source-log"));
string root=Path.Combine(dir,"npc-favor-gift-source-world"),stateDir=Path.Combine(root,"state");Directory.CreateDirectory(stateDir);
var defaults=new ActivityControl(stateDir).Read();
var settings=defaults with {Revision=7,MasterEnabled=false,Events=defaults.Events.Select(e=>e with {Enabled=false}).ToArray()};
File.WriteAllText(Path.Combine(stateDir,"activities.json"),JsonSerializer.Serialize(settings));
var store=new CharStore(cfg,log,root);
const BindingFlags Hidden=BindingFlags.NonPublic|BindingFlags.Instance;
var commit=typeof(CharStore).GetMethod("CommitCharacterState",Hidden,null,[typeof(CharRow),typeof(string),typeof(int)],null)!;
int day=(int)typeof(GameServer).GetMethod("FestivalDay",BindingFlags.Static|BindingFlags.NonPublic)!.Invoke(null,[DateTimeOffset.UtcNow])!;int week=(day-3)/7;

var roles=new Dictionary<string,List<CharRow>>();
foreach(var entry in new[]{("favor",new[]{20,19}),("foreign",new[]{20}),("quest",new[]{20}),("faulta",new[]{20}),("faultb",new[]{20}),("faultc",new[]{20}),("faultd",new[]{20}),("faulte",new[]{20}),("faultf",new[]{20}),("faultg",new[]{20}),("faulth",new[]{20})})
{
    if(!store.CreateAccount(entry.Item1,"tcp-test-only"))throw new InvalidDataException("Source account");
    var list=roles[entry.Item1]=new List<CharRow>();
    for(int slot=0;slot<entry.Item2.Length;slot++)
    {
        int level=entry.Item2[slot];var row=store.CreateCharacter(entry.Item1,$"情缘{roles.Count:D2}{slot:D2}",0,slot,0)??throw new InvalidDataException("Source role");
        var state=JsonNode.Parse(row.StateJson)!.AsObject();state["tutorial_finished"]=true;state["accepted_quests"]=new JsonArray();state["completed_quests"]=new JsonArray();state["gold"]=12345;state["inventory"]=new JsonArray(new JsonArray(177,10157249,5),new JsonArray(178,10157249,1),new JsonArray(179,10157249,3),new JsonArray(180,10157249,5),new JsonArray(209,10157249,2));state["inventory_locks"]=new JsonObject{["179"]=true};state["level"]=level;state["exp"]=CharStore.TotalExpForLevel(level);state["created"]=DateTimeOffset.UtcNow.AddDays(-40).ToUnixTimeSeconds();
        state["npc_favor_cn"]=new JsonObject{
            ["1"]=new JsonObject{["points"]=39850,["day"]=day-1,["sent"]=5,["colors"]=new JsonArray(2,3,0,4)},
            ["308"]=new JsonObject{["points"]=100,["day"]=day,["sent"]=4},
        };
        list.Add((CharRow?)commit.Invoke(store,[store.FindCharacter(row.Id),state.ToJsonString(),level])??throw new InvalidDataException("Source role save"));
    }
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
var sessions=new List<object>();var cases=new List<object>();var boundaries=new List<object>();object? reset=null;object? active=null;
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
byte[] Area(uint town,byte area){var b=new byte[20];BitConverter.GetBytes(town).CopyTo(b,0);b[4]=area;BitConverter.GetBytes((ushort)622).CopyTo(b,5);BitConverter.GetBytes((ushort)196).CopyTo(b,7);b[9]=5;return b;}
byte[] Req(int npc,ushort slot,byte list=0)=>new byte[]{2}.Concat(BitConverter.GetBytes(npc)).Concat(new byte[]{list}).Concat(BitConverter.GetBytes(slot)).ToArray();
async Task Town(NativeClient c,string owner,int slot)
{
    var f=await c.Exchange(4,BitConverter.GetBytes((ushort)slot));if(!f.Any(x=>x[0]==1&&Opcode(x)==4&&x[16]==1))throw new InvalidDataException("C4 rejected");
    await c.Exchange(1715,[]);await c.Exchange(36,Area(38,0));
    var sess=online[roles[owner][slot].Id];if(sess.Phase!="Town"||sess.Town!=38||sess.Area!=0)throw new InvalidDataException("Actual source Town position");
}
async Task Case(NativeClient c,string name,byte[] b,bool success,int role=0,bool fault=false)
{
    var before=Capture();if(fault)Trigger(role,false);
    var frames=await c.Exchange(806,b);if(fault)Sql("DROP TRIGGER favor_fault");
    var after=Capture();
    var ack=frames.Single(f=>f[0]==1&&Opcode(f)==806);if((ack[16]==1)!=success)throw new InvalidDataException("Source C806 result "+name);
    cases.Add(new{Name=name,Body=b,Success=success,Role=role,Fault=fault,Before=before,After=after,Frames=frames});
}
void Trigger(int id,bool delay)
{
    string F(string side)=>$"JSON_EXTRACT(JSON_UNQUOTE(JSON_EXTRACT({side}.snapshot_json,'$.StateJson')),'$.npc_favor_cn')";
    Sql($"CREATE TRIGGER favor_fault BEFORE UPDATE ON cn100_characters FOR EACH ROW BEGIN IF NEW.character_id={id} AND NOT ({F("NEW")}<=>{F("OLD")}) THEN "+(delay?"DO SLEEP(2);":"SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='actual favor gift save failure';")+" END IF; END");
}
async Task WaitBlocked(){using var conn=new MySqlConnection(connection);conn.Open();for(int i=0;i<150;i++){using var cmd=new MySqlCommand("SELECT COUNT(*) FROM information_schema.PROCESSLIST WHERE STATE='User sleep' AND DB=DATABASE()",conn);if(Convert.ToInt64(cmd.ExecuteScalar())>0)return;await Task.Delay(10);}throw new InvalidDataException("Actual SQL save delay missing");}
async Task WaitOffline(int id){for(int i=0;i<400;i++){if(!online.ContainsKey(id))return;await Task.Delay(10);}throw new InvalidDataException("Original owner still online");}
byte[][] Scope(byte[][] f)=>f.Where(x=>Opcode(x)==733||Opcode(x)==806||Opcode(x)==488||Opcode(x)==14||Opcode(x)==561).ToArray();
var id=roles["favor"][0].Id;
try {

    using var c=await Open("favor","main");
    await Case(c,"unselected",Req(1,177),false);
    await Town(c,"favor",0);
    await Case(c,"bad-list",Req(1,177,36),false,id);
    await Case(c,"bad-length",Req(1,177).Concat(new byte[]{1}).ToArray(),false,id);
    await Case(c,"wrong-area",Req(2,177),false,id);
    await Case(c,"empty-slot",Req(1,181),false,id);
    await Case(c,"locked",Req(1,179),false,id);
    await Case(c,"unopened-tab",Req(1,209),false,id);
    await Case(c,"old-day-single",Req(1,178),true,id);
    await Case(c,"spent-slot",Req(1,178),false,id);
    await Case(c,"ceiling-clamp",Req(1,177),true,id);
    await Case(c,"at-ceiling",Req(1,177),false,id);
    await Case(c,"fifth",Req(308,177),true,id);
    await Case(c,"sixth",Req(308,177),false,id);
    await c.Exchange(36,Area(38,1));
    await Case(c,"new-relation",Req(2,180),true,id);
    await Case(c,"sql-rejected",Req(2,180),false,id,true);
    await Case(c,"retry",Req(2,180),true,id);
    await c.Exchange(36,Area(38,2));var d=await c.Exchange(16,[3,0,0,0,0]);if(!d.Any(f=>f[0]==1&&Opcode(f)==16&&f[16]==1))throw new InvalidDataException("Source dungeon selection denied");
    await Case(c,"dungeon-select",Req(1,177),false,id);
    await c.Exchange(7,[]);await Town(c,"favor",1);
    await Case(c,"under-level",Req(1,177),false,roles["favor"][1].Id);
    await c.Exchange(7,[]);await Town(c,"favor",0);
    using var peer=await Open("foreign","foreign");await Town(peer,"foreign",0);await c.Probe();await peer.Probe();
    await c.Exchange(36,Area(38,1));await peer.Probe();
    await Case(c,"foreign-isolated",Req(2,180),true,id);
    var peerFrames=await peer.Probe();if(Scope(peerFrames).Length!=0)throw new InvalidDataException("Source private gift broadcast");
    using var barrier=await Open("favor","barrier");await barrier.Probe();
    var before=Capture();var body=Req(2,180);Trigger(id,true);
    using(var token=new CancellationTokenSource(TimeSpan.FromSeconds(20))) {
        await c.Send(806,body,token.Token);await WaitBlocked();c.Client.Client.LingerState=new LingerOption(true,0);c.Dispose();await WaitOffline(id);
    }
    Sql("DROP TRIGGER favor_fault");var after=Capture();
    var logs=File.ReadAllText(Path.Combine(dir,"npc-favor-gift-source-log","log","server.log"));if(!logs.Contains("native-send-disconnected opcode=806 account=favor"))throw new InvalidDataException("Source actual C806 RST missing");
    using var back=await Open("favor","reconnect");var rf=await back.Exchange(4,[0,0]);var reselect=rf.Single(f=>Opcode(f)==733);
    reset=new{Role=id,Body=body,Before=before,After=after,Reconnect=Capture(),Blocked=true,Reselect=reselect,Peer=peerFrames};
    byte[] accept=[31,0,73,12];
    async Task<byte[][]> Accept(NativeClient socket,string owner)
    {
        var f=await socket.Exchange(31,accept);
        if(!f.Any(x=>x[0]==1&&Opcode(x)==31&&x[16]==1)||!f.Any(x=>Opcode(x)==561)||!online[roles[owner][0].Id].AcceptedQuests.Contains(3145))throw new InvalidDataException("Actual C31 quest not accepted "+owner);
        return f.Where(x=>Opcode(x)==31||Opcode(x)==561).ToArray();
    }
    {
        using var q=await Open("quest","quest");await Town(q,"quest",0);
        var acceptFrames=await Accept(q,"quest");var questRole=roles["quest"][0].Id;
        await Case(q,"active-quest",Req(1,177),true,questRole);
        active=new{Account="quest",Role=questRole,Accept=accept,Frames=acceptFrames};
        await q.Exchange(7,[]);
    }
    var dispatch=typeof(GameServer).GetMethod("DispatchAsync",Hidden)!;
    var unregister=typeof(GameServer).GetMethod("UnregisterOnline",Hidden)!;
    for(int i=0;i<8;i++)
    {
        string owner="fault"+(char)('a'+i);
        using var q=await Open(owner,owner);await Town(q,owner,0);
        var acceptFrames=await Accept(q,owner);
        int role=roles[owner][0].Id;var session=online[role];
        bool success=i<4;int fail=i%4;var req=Req(1,success?(ushort)177:(ushort)179);
        using var stream=new FaultStream(fail);
        var beforeFault=Capture();bool thrown=false;
        try { await (Task)dispatch.Invoke(game,[stream,session,"npc-favor-gift-boundary",(ushort)806,req])!; }
        catch(IOException){thrown=true;}
        var afterFault=Capture();
        if(!thrown||!session.TransportFailed||stream.FailedFrame==null||stream.Successful.Count!=fail)throw new InvalidDataException("Source C806 exact failure boundary "+i);
        if(session.Selected==null||!session.AcceptedQuests.Contains(3145)||!session.Roster.Any(r=>r.Id==role&&r.StateJson==session.Selected.StateJson))throw new InvalidDataException("Source selected/roster/quest adoption "+i);
        unregister.Invoke(game,[session]);q.Dispose();await WaitOffline(role);
        using var again=await Open(owner,"reconnect-"+owner);var re=await again.Exchange(4,[0,0]);var favor=re.Single(fr=>Opcode(fr)==733);var quest=re.Last(fr=>Opcode(fr)==561);
        boundaries.Add(new{Account=owner,Role=role,Index=fail,Success=success,Body=req,Before=beforeFault,After=afterFault,Accept=acceptFrames,Frames=stream.Successful.ToArray(),FailedFrame=stream.FailedFrame,Selected=session.Selected,Roster=session.Roster,Reconnect=Capture(),Favor=favor,Quest=quest});
        await again.Exchange(7,[]);
    }

}
finally{auth.Stop();stop.Cancel();listener.Stop();await authLoop;await gameLoop;}
if(cases.Count!=20||boundaries.Count!=8||reset==null||active==null)throw new InvalidDataException("Incomplete C806 fixture "+cases.Count);
File.WriteAllBytes(output,JsonSerializer.SerializeToUtf8Bytes(new{SourceCommit=Pin,RustCommit=rust,Initial=initial,Settings=settings,Now=DateTimeOffset.UtcNow.ToUnixTimeSeconds(),Day=day,Sessions=sessions,Cases=cases,Reset=reset,Active=active,Boundaries=boundaries,Complete=true}));
Console.WriteLine("CSHARP_NPC_FAVOR_GIFT_PASS cases=20 reset=1 boundaries=8");
sealed class FaultStream(int fail):MemoryStream
{
    int at;public byte[]? FailedFrame{get;private set;} public List<byte[]> Successful{get;}=new();
    public override ValueTask WriteAsync(ReadOnlyMemory<byte> buffer,CancellationToken token=default)
    {
        var frame=buffer.ToArray();var op=BinaryPrimitives.ReadUInt16LittleEndian(frame.AsSpan(1));
        if(op is 806 or 14 or 561 or 488 or 733){if(at++==fail){FailedFrame=frame;throw new IOException("Exact original C806 send failure");}Successful.Add(frame);}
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
