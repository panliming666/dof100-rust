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
if(options.Server!="127.0.0.1"||options.Port!=33360||options.UserID!="cn100_audit"||string.IsNullOrEmpty(options.Password)||!Regex.IsMatch(options.Database,"^dnf100_weekly_attendance_total_source_[0-9]+$"))throw new InvalidDataException("Dedicated loopback fixture required");
string output=Path.GetFullPath(args[0]),dir=Path.GetDirectoryName(output)!;
Directory.CreateDirectory(dir);

var cfg=new AppConfig();CharStore.InitializeMySql(cfg);
var log=new FileLog(Path.Combine(dir,"total-source-log"));
string root=Path.Combine(dir,"total-source-world"),stateDir=Path.Combine(root,"state");Directory.CreateDirectory(stateDir);
var defaults=new ActivityControl(stateDir).Read();
var settings=defaults with {Revision=7,MasterEnabled=true,Events=defaults.Events.Select(e=>e with {Enabled=e.Id==2208,StartUtc=e.Id==2208?DateTimeOffset.UtcNow.AddDays(-14).ToOffset(TimeSpan.FromHours(8)):null,EndUtc=e.Id==2208?DateTimeOffset.UtcNow.AddDays(-7):null}).ToArray()};
File.WriteAllText(Path.Combine(stateDir,"activities.json"),JsonSerializer.Serialize(settings));
var store=new CharStore(cfg,log,root);
const BindingFlags Hidden=BindingFlags.NonPublic|BindingFlags.Instance;
var commit=typeof(CharStore).GetMethod("CommitCharacterState",Hidden,null,[typeof(CharRow),typeof(string),typeof(int)],null)!;
var roles=new Dictionary<string,List<CharRow>>();
foreach(var entry in new[]{("three",new[]{17,18}),("both",new[]{24}),("six",new[]{30,31}),("low",new[]{16}),("short",new[]{17}),("past",new[]{17}),("future",new[]{17}),("save",new[]{17}),("reset",new[]{17}),("race",new[]{17,18}),("fault0",new[]{17}),("fault1",new[]{17}),("fault2",new[]{17}),("fault3",new[]{17}),("fault4",new[]{17})})
{
    string owner=entry.Item1;if(!store.CreateAccount(owner,"tcp-test-only"))throw new InvalidDataException("Source account");
    var rows=roles[owner]=new List<CharRow>();
    for(int slot=0;slot<entry.Item2.Length;slot++)
    {
        int level=entry.Item2[slot];var row=store.CreateCharacter(owner,$"周签{roles.Count:D2}{slot:D2}",0,slot,0)??throw new InvalidDataException("Source role "+owner+"/"+slot);
        var state=JsonNode.Parse(row.StateJson)!.AsObject();state["tutorial_finished"]=true;state["accepted_quests"]=new JsonArray();state["completed_quests"]=new JsonArray();state["gold"]=0;state["inventory"]=new JsonArray();state["level"]=level;state["exp"]=CharStore.TotalExpForLevel(level);rows.Add((CharRow?)commit.Invoke(store,[store.FindCharacter(row.Id),state.ToJsonString(),level])??throw new InvalidDataException("Source role save"));
    }
}
int day=(int)typeof(GameServer).GetMethod("FestivalDay",BindingFlags.Static|BindingFlags.NonPublic)!.Invoke(null,[DateTimeOffset.UtcNow])!;int week=(day-3)/7;
var auctionType=typeof(GameServer).GetNestedType("AuctionState",BindingFlags.NonPublic)!;
var festivalType=typeof(GameServer).GetNestedType("Festival",BindingFlags.NonPublic)!;
var auction=JsonSerializer.SerializeToNode(Activator.CreateInstance(auctionType,true),auctionType)!.AsObject();
foreach(var entry in roles)
{
    string owner=entry.Key;var f=JsonSerializer.SerializeToNode(Activator.CreateInstance(festivalType,true),festivalType)!.AsObject();
    var card=f["Weekly03"]!;
    card["First"]=week-6;card["Week"]=week;card["Stamps"]=6;card["Proper"]=4;card["Signed"]=true;
    if(owner=="three")card["Stamps"]=3;
    if(owner=="six"){card["Claimed"]=8;card["TotalRecipients"]=new JsonArray(0,0,entry.Value[1].Id,0,0,0,0);}
    if(owner=="short")card["Stamps"]=2;
    if(owner=="past"){card["Week"]=week-1;card["Proper"]=100;card["Signed"]=true;}
    if(owner=="future")card["Week"]=week+1;
    auction["Festivals"]![owner]=f;
}
store.ReadNativeDocument("auction-mailbox");store.SaveNativeDocument("auction-mailbox",JsonSerializer.SerializeToUtf8Bytes(JsonSerializer.Deserialize(auction.ToJsonString(),auctionType),auctionType));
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

var initial=Capture();var pending=new AuthPending();var auth=new AuthHttpHost(store,log,pending);
using var stop=new CancellationTokenSource();var authLoop=auth.RunAsync(stop.Token);
var listener=new TcpListener(IPAddress.Loopback,0);listener.Start();
var game=new GameServer(cfg,store,log,pending);var gameLoop=game.RunAsync(listener,stop.Token);
var sessions=new List<object>();var cases=new List<object>();var boundaries=new List<object>();object? reset=null;object? closed=null;object? race=null;object? retired=null;object? duplicate=null;
static ushort Opcode(byte[] f)=>BinaryPrimitives.ReadUInt16LittleEndian(f.AsSpan(1));
JsonNode Card(Physical p,string owner)=>JsonNode.Parse(p.Documents.Single(d=>d.Key=="auction-mailbox").Raw)!["Festivals"]![owner]!["Weekly03"]!;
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

byte[][] Scope(byte[][] frames)=>frames.Where(f=>f[0]==0&&Opcode(f) is 99 or 1084 or 488 || f[0]==1&&Opcode(f)==681).ToArray();
async Task Select(NativeClient c,int slot){var frames=await c.Exchange(4,BitConverter.GetBytes((ushort)slot));if(!frames.Any(f=>f[0]==1&&Opcode(f)==4&&f[16]==1))throw new InvalidDataException("Source C4 select");}
int Claimed(Physical p,string owner)=>Card(p,owner)["Claimed"]!.GetValue<int>();
int Mails(Physical p,string owner)=>JsonNode.Parse(p.Documents.Single(d=>d.Key=="auction-mailbox").Raw)!["Mails"]!.AsArray().Count(m=>m!["ToAccount"]!.GetValue<string>()==owner);
async Task Case(NativeClient c,string owner,string name,byte[] body,int grants,bool fault=false)
{
    var before=Capture();
    if(fault)Sql("CREATE TRIGGER stamp_save_fault BEFORE UPDATE ON cn100_documents FOR EACH ROW BEGIN IF NEW.document_key='auction-mailbox' AND NOT (JSON_EXTRACT(NEW.payload,'$.Festivals.save.Weekly03.Claimed')<=>JSON_EXTRACT(OLD.payload,'$.Festivals.save.Weekly03.Claimed')) THEN SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='actual total save failure'; END IF; END");
    var frames=Scope(await c.Exchange(681,body));var after=Capture();
    if(fault)Sql("DROP TRIGGER stamp_save_fault");
    var ack=frames.Single(f=>f[0]==1&&Opcode(f)==681);
    if(ack[16]!=(grants>0?1:0)||Mails(after,owner)-Mails(before,owner)!=grants|| ((Claimed(after,owner)!=Claimed(before,owner))!=(grants>0)))throw new InvalidDataException("Source stamp result "+name);
    cases.Add(new{Name=name,Account=owner,Body=body,Frames=frames,Before=before,After=after,Grants=grants,Fault=fault});
}
var dispatch=typeof(GameServer).GetMethod("DispatchAsync",Hidden)!;
var unregister=typeof(GameServer).GetMethod("UnregisterOnline",Hidden)!;
var clockMethod=typeof(GameServer).GetMethod("Clock03",Hidden)!;
var online=(System.Collections.Concurrent.ConcurrentDictionary<int,GameSession>)typeof(GameServer).GetField("_online",Hidden)!.GetValue(game)!;
async Task WaitOffline(int id){for(int i=0;i<400;i++){if(!online.ContainsKey(id))return;await Task.Delay(10);}throw new InvalidDataException("Source online role did not retire");}
async Task WaitBlocked(){using var conn=new MySqlConnection(connection);conn.Open();for(int i=0;i<150;i++){using var cmd=new MySqlCommand("SELECT COUNT(*) FROM information_schema.PROCESSLIST WHERE STATE='User sleep' AND DB=DATABASE()",conn);if(Convert.ToInt64(cmd.ExecuteScalar())>0)return;await Task.Delay(10);}throw new InvalidDataException("Actual page save delay not observed");}
byte[] Body(int length=16,int action=0){var b=new byte[length];if(length>=4)BitConverter.GetBytes(2208u).CopyTo(b,0);if(length>=8)BitConverter.GetBytes(action).CopyTo(b,4);return b;}
try
{
    byte[] body=Body();
    using(var c=await Open("three","three")){var early=Scope(await c.Exchange(681,body));if(early.Length!=1||early[0][16]!=0)throw new InvalidDataException("Unselected total");await Select(c,0);
        using(var d=await Open("three","duplicate"))
        {
            var before=Capture();using var token=new CancellationTokenSource(TimeSpan.FromSeconds(20));
            await d.SendMany([(4,new byte[2]),(1107,new byte[13]),(681,body)],token.Token);
            var frames=new List<byte[]>();try{while(true)frames.Add(await d.Read(token.Token));}catch(EndOfStreamException){}catch(IOException){}
            var after=Capture();if(frames.Count!=0||JsonSerializer.Serialize(before)!=JsonSerializer.Serialize(after))throw new InvalidDataException("Duplicate queued activity commands not retired");
            duplicate=new{Account="three",Before=before,After=after,Frames=frames.ToArray()};
        }
await Case(c,"three","third",body,1);await Case(c,"three","repeat",body,0);await c.Exchange(7,[]);await Select(c,1);await Case(c,"three","other-role-repeat",body,0);await c.Exchange(7,[]);}
    using(var c=await Open("both","both")){await Select(c,0);await Case(c,"both","both",body,2);await Case(c,"both","both-repeat",body,0);await c.Exchange(7,[]);}
    using(var c=await Open("six","six")){await Select(c,0);await Case(c,"six","six",body,1);await Case(c,"six","six-repeat",body,0);await c.Exchange(7,[]);}
    foreach(var owner in new[]{"low","short","past","future"})using(var c=await Open(owner,owner)){await Select(c,0);await Case(c,owner,owner,body,owner=="past"?2:0);await c.Exchange(7,[]);}
    using(var c=await Open("save","save"))
    {
        await Select(c,0);
        foreach(int length in new[]{4,8,12,20,44,45})await Case(c,"save","bad-length-"+length,Body(length,123),0);
        await Case(c,"save","bad-action",Body(16,3),0);
        var bad=Body();bad[15]=1;await Case(c,"save","bad-trailing",bad,0);
        await Case(c,"save","sql-failure",body,0,true);await Case(c,"save","sql-retry",body,2);
        await c.Exchange(16,[3,0,0,0,0]);await Case(c,"save","outside-town",body,0);await c.Exchange(7,[]);
    }
    using(var c=await Open("reset","reset"))
    {
        await Select(c,0);var before=Capture();
        Sql("CREATE TRIGGER total_delay BEFORE UPDATE ON cn100_documents FOR EACH ROW BEGIN IF NEW.document_key='auction-mailbox' AND NOT (JSON_EXTRACT(NEW.payload,'$.Festivals.reset.Weekly03.Claimed')<=>JSON_EXTRACT(OLD.payload,'$.Festivals.reset.Weekly03.Claimed')) THEN DO SLEEP(2); END IF; END");
        using var token=new CancellationTokenSource(TimeSpan.FromSeconds(20));
        await c.Send(681,body,token.Token);await WaitBlocked();c.Client.Client.LingerState=new LingerOption(true,0);c.Dispose();
        await Task.Delay(2500);await WaitOffline(roles["reset"][0].Id);Sql("DROP TRIGGER total_delay");
        var after=Capture();if(Claimed(after,"reset")!=72||Mails(after,"reset")!=2)throw new InvalidDataException("Source durable total lost after reset");
        var logs=File.ReadAllText(Path.Combine(dir,"total-source-log","log","server.log"));
        if(!logs.Contains("native-send-disconnected opcode=99 account=reset"))throw new InvalidDataException("Source real RST N99 missing");
        reset=new{Account="reset",Before=before,After=after,Blocked=true,First=99,Grants=2};
    }
    using(var c=await Open("reset","reconnect-reset")){await Select(c,0);await Case(c,"reset","reconnect-repeat",body,0);await c.Exchange(7,[]);}
    for(int fail=0;fail<5;fail++)
    {
        string owner="fault"+fail;
        using var stream=new FaultStream();
        var s=new GameSession{Authed=true,Account=owner,Roster=store.ListCharacters(owner),Phase="Roster",Stream=stream,GamePort=10019,Perks=SoloPerks.Legacy,IsLoopback=true};
        await(Task)dispatch.Invoke(game,[stream,s,"total-setup",(ushort)4,new byte[2]])!;
        stream.Reset(fail);var before=Capture();bool thrown=false;
        try{await(Task)dispatch.Invoke(game,[stream,s,"total-fault",(ushort)681,body])!;}catch(IOException){thrown=true;}
        var after=Capture();
        if(!thrown||!s.TransportFailed||stream.FailedFrame==null||stream.Successful.Count!=fail||Claimed(after,owner)!=72||Mails(after,owner)!=2)throw new InvalidDataException("Exact source total boundary "+fail);
        boundaries.Add(new{Account=owner,Index=fail,Before=before,After=after,Frames=stream.Successful.ToArray(),FailedFrame=stream.FailedFrame,Grants=2});
        unregister.Invoke(game,[s]);
        using var c=await Open(owner,"reconnect-"+owner);await Select(c,0);await Case(c,owner,"reconnect-"+owner,body,0);await c.Exchange(7,[]);
    }
    using(var a=await Open("race","race0"))
    using(var b=await Open("race","race1"))
    {
        await Select(a,0);await Select(b,1);var before=Capture();
        var replies=await Task.WhenAll(a.Exchange(681,body),b.Exchange(681,body));var after=Capture();
        var scopes=replies.Select(Scope).ToArray();var winner=Array.FindIndex(scopes,fs=>fs.Any(f=>f[0]==1&&Opcode(f)==681&&f[16]==1));
        if(winner<0||scopes.Count(fs=>fs.Any(f=>f[0]==1&&Opcode(f)==681&&f[16]==1))!=1||Claimed(after,"race")!=72||Mails(after,"race")!=2)throw new InvalidDataException("Race");
        race=new{Account="race",Before=before,After=after,Winner=winner,Frames=scopes,Grants=2};await a.Exchange(7,[]);await b.Exchange(7,[]);
    }
    {
        using var stream=new MemoryStream();
        var s=new GameSession{Authed=true,Account="short",Roster=store.ListCharacters("short"),Phase="Roster",Stream=stream,GamePort=10019,Perks=SoloPerks.Legacy,IsLoopback=true};
        await(Task)dispatch.Invoke(game,[stream,s,"retired-setup",(ushort)4,new byte[2]])!;
        unregister.Invoke(game,[s]);if(s.Selected==null)throw new InvalidDataException("Source retired selected expected");
        stream.SetLength(0);stream.Position=0;var before=Capture();
        await(Task)dispatch.Invoke(game,[stream,s,"retired-stamp",(ushort)1107,new byte[13]])!;
        await(Task)dispatch.Invoke(game,[stream,s,"retired-total",(ushort)681,body])!;
        var raw=stream.ToArray();var frames=new List<byte[]>();for(int at=0;at<raw.Length;){int n=BinaryPrimitives.ReadInt32LittleEndian(raw.AsSpan(at+3));frames.Add(raw.AsSpan(at,n).ToArray());at+=n;}
        var after=Capture();
        if(frames.Count!=2||frames[0][16]!=0||frames[0][17]!=20||Opcode(frames[0])!=1107||frames[1][16]!=0||frames[1][17]!=20||Opcode(frames[1])!=681||JsonSerializer.Serialize(before)!=JsonSerializer.Serialize(after))throw new InvalidDataException("Original retired owner Fail20 pair");
        retired=new{Account="short",Before=before,After=after,Frames=frames.ToArray()};
    }
    var cfg0=game.Activities.Read();closed=game.Activities.Update(cfg0.Revision,false,cfg0.Events);
    using(var c=await Open("short","closed")){await Select(c,0);await Case(c,"short","closed",body,0);await c.Exchange(7,[]);}
}
finally{auth.Stop();stop.Cancel();listener.Stop();await authLoop;await gameLoop;}
if(cases.Count!=29||boundaries.Count!=5||reset==null||race==null||closed==null||retired==null||duplicate==null)throw new InvalidDataException("Incomplete total fixture "+cases.Count);
File.WriteAllBytes(output,JsonSerializer.SerializeToUtf8Bytes(new{SourceCommit=Pin,RustCommit=rust,Initial=initial,Settings=settings,Closed=closed,Now=DateTimeOffset.UtcNow.ToUnixTimeSeconds(),Day=day,Week=week,Sessions=sessions,Cases=cases,Boundaries=boundaries,Reset=reset,Race=race,Retired=retired,Duplicate=duplicate,Complete=true}));
Console.WriteLine("CSHARP_WEEKLY_ATTENDANCE_TOTAL_SOURCE_PASS cases=29 boundaries=5 reset=1 race=1 duplicate=1 retired=2 SQL=actual TCP=actual");
sealed class FaultStream:MemoryStream
{
    int fail=-1,at;
    public byte[]? FailedFrame{get;private set;}
    public List<byte[]> Successful{get;}=new();
    public void Reset(int index){fail=index;at=0;Successful.Clear();SetLength(0);Position=0;}
    public override ValueTask WriteAsync(ReadOnlyMemory<byte> buffer,CancellationToken token=default)
    {
        var frame=buffer.ToArray();var op=BinaryPrimitives.ReadUInt16LittleEndian(frame.AsSpan(1));
        if(fail>=0&&(op is 99 or 1084 or 488 or 681))
        {
            if(at++==fail){FailedFrame=frame;throw new IOException("Exact total send boundary");}Successful.Add(frame);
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
    private byte[] Encode(ushort opcode,byte[] body)
    {
        byte[] frame=new byte[13+body.Length];frame[0]=1;BinaryPrimitives.WriteUInt16LittleEndian(frame.AsSpan(1),opcode);
        BinaryPrimitives.WriteInt32LittleEndian(frame.AsSpan(3),frame.Length);BinaryPrimitives.WriteUInt16LittleEndian(frame.AsSpan(11),sequence++);
        body.CopyTo(frame,13);BinaryPrimitives.WriteUInt32LittleEndian(frame.AsSpan(7),Wire.Checksum(frame.AsSpan(11)));
        return frame;
    }
    public async Task Send(ushort opcode,byte[] body,CancellationToken token)=>await Client.GetStream().WriteAsync(Encode(opcode,body),token);
    public async Task SendMany((ushort Op,byte[] Body)[] requests,CancellationToken token)=>await Client.GetStream().WriteAsync(requests.SelectMany(r=>Encode(r.Op,r.Body)).ToArray(),token);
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
