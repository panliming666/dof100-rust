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
if(options.Server!="127.0.0.1"||options.Port!=33360||options.UserID!="cn100_audit"||string.IsNullOrEmpty(options.Password)||!Regex.IsMatch(options.Database,"^dnf100_weekly_attendance_cycle_source_[0-9]+$"))throw new InvalidDataException("Dedicated loopback fixture required");
string output=Path.GetFullPath(args[0]),dir=Path.GetDirectoryName(output)!;
Directory.CreateDirectory(dir);

var cfg=new AppConfig();CharStore.InitializeMySql(cfg);
var log=new FileLog(Path.Combine(dir,"cycle-source-log"));
string root=Path.Combine(dir,"cycle-source-world"),stateDir=Path.Combine(root,"state");Directory.CreateDirectory(stateDir);
var defaults=new ActivityControl(stateDir).Read();
var settings=defaults with {Revision=7,MasterEnabled=true,Events=defaults.Events.Select(e=>e with {Enabled=e.Id==2208,StartUtc=e.Id==2208?DateTimeOffset.UtcNow.AddDays(-14).ToOffset(TimeSpan.FromHours(8)):null,EndUtc=e.Id==2208?DateTimeOffset.UtcNow.AddDays(-7):null}).ToArray()};
File.WriteAllText(Path.Combine(stateDir,"activities.json"),JsonSerializer.Serialize(settings));
var store=new CharStore(cfg,log,root);
const BindingFlags Hidden=BindingFlags.NonPublic|BindingFlags.Instance;
var commit=typeof(CharStore).GetMethod("CommitCharacterState",Hidden,null,[typeof(CharRow),typeof(string),typeof(int)],null)!;
var roles=new Dictionary<string,List<CharRow>>();
foreach(var entry in new[]{("same",new[]{17}),("next",new[]{17,18}),("multi",new[]{24}),("under",new[]{16}),("future",new[]{17}),("phase",new[]{17}),("failure",new[]{17}),("reset",new[]{17}),("closed",new[]{17})})
{
    string owner=entry.Item1;if(!store.CreateAccount(owner,"tcp-test-only"))throw new InvalidDataException("Source account");
    var rows=roles[owner]=new List<CharRow>();
    for(int slot=0;slot<entry.Item2.Length;slot++)
    {
        int level=entry.Item2[slot];var row=store.CreateCharacter(owner,$"周签{roles.Count:D2}{slot:D2}",0,slot,0)??throw new InvalidDataException("Source role "+owner+"/"+slot);
        var state=JsonNode.Parse(row.StateJson)!.AsObject();state["tutorial_finished"]=true;state["accepted_quests"]=new JsonArray();state["completed_quests"]=new JsonArray();state["gold"]=0;state["inventory"]=new JsonArray();state["level"]=level;state["exp"]=CharStore.TotalExpForLevel(level);state["created"]=DateTimeOffset.UtcNow.AddDays(-40).ToUnixTimeSeconds();rows.Add((CharRow?)commit.Invoke(store,[store.FindCharacter(row.Id),state.ToJsonString(),level])??throw new InvalidDataException("Source role save"));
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
    card["First"]=week-6;card["Week"]=owner is "same" or "closed"?week:owner=="future"?week+1:owner=="multi"?week-3:week-1;
    card["Stamps"]=3;card["Extra"]=1;card["Proper"]=24;card["Signed"]=true;card["Claimed"]=8;
    card["Character"]=entry.Value[0].Id;card["Entry"]=77777L;
    card["Recipients"]=new JsonArray(entry.Value[0].Id,entry.Value[0].Id,entry.Value.Last().Id,0,0,0,0);
    card["TotalRecipients"]=new JsonArray(0,0,entry.Value.Last().Id,0,0,0,0);
    auction["Festivals"]![owner]=f;
    var recipient=entry.Value.Last();long created=DateTimeOffset.UtcNow.ToUnixTimeSeconds()-25*86400;
    foreach(var sku in new[]{490022654L,490022662L})
    {
        ulong id=auction["NextId"]!.GetValue<ulong>();auction["NextId"]=id+1;
        auction["Mails"]!.AsArray().Add(JsonSerializer.SerializeToNode(new{Id=id,ToCharId=recipient.Id,ToAccount=owner,Sender="赛丽亚",Title="周周惊喜乐开怀",Body="[周周惊喜乐开怀] 签到奖励已送达，请查收。",Gold=0L,Cera=0L,Items=new[]{new{RawItem=(object?)null,Transfer=(object?)null,ItemId=sku,Count=1L,Claimed=false}},CreatedAt=created,ExpiresAt=created+30*86400,Read=false,Claimed=false,GoldClaimed=false,Saved=false}));
    }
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
var sessions=new List<object>();var cases=new List<object>();object? reset=null;object? closed=null;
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

byte[][] Scope(byte[][] frames)
{
    var page=Array.FindIndex(frames,f=>f[0]==0&&Opcode(f)==1084);
    if(page<0)return [];
    var selected=new List<byte[]>{frames[page]};
    if(page+1<frames.Length&&frames[page+1][0]==0&&Opcode(frames[page+1])==488)selected.Add(frames[page+1]);
    return selected.ToArray();
}
void Fault(string name,bool delay=false)
{
    Sql($"CREATE TRIGGER roll_guard BEFORE UPDATE ON cn100_documents FOR EACH ROW BEGIN IF NEW.document_key='auction-mailbox' AND NOT (JSON_EXTRACT(NEW.payload,'$.Festivals.{name}.Weekly03.Week')<=>JSON_EXTRACT(OLD.payload,'$.Festivals.{name}.Weekly03.Week')) THEN "+(delay?"DO SLEEP(2);":"SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='actual rollover save failure';")+" END IF; END");
}
async Task Select(NativeClient c,string owner,int slot=0,bool defer=false)
{
    if(defer)Fault(owner);
    var frames=await c.Exchange(4,BitConverter.GetBytes((ushort)slot));
    if(defer)Sql("DROP TRIGGER roll_guard");
    if(!frames.Any(f=>f[0]==1&&Opcode(f)==4&&f[16]==1))throw new InvalidDataException("Source C4 select "+owner);
}
async Task Case(NativeClient c,string owner,string name,ushort op,byte[] body,int count,bool change=false,bool fault=false)
{
    var before=Capture();if(fault)Fault(owner);var frames=await c.Exchange(op,body);if(fault)Sql("DROP TRIGGER roll_guard");var after=Capture();
    var scope=Scope(frames);
    if(scope.Length!=count||(!JsonNode.DeepEquals(Card(before,owner),Card(after,owner)))!=change)throw new InvalidDataException($"Source rollover {name}: {scope.Length} changed={!JsonNode.DeepEquals(Card(before,owner),Card(after,owner))}");
    var a=Card(before,owner);var b=Card(after,owner);
    foreach(var field in new[]{"First","Stamps","Extra","Claimed","Recipients","TotalRecipients","Entry","Character"})
      if(!JsonNode.DeepEquals(a[field],b[field]))throw new InvalidDataException("Rollover changed delivery/fact "+field);
    cases.Add(new{Name=name,Account=owner,Opcode=op,Body=body,Frames=scope,Before=before,After=after,Change=change,Fault=fault});
}
var clockMethod=typeof(GameServer).GetMethod("Clock03",Hidden)!;
var online=(System.Collections.Concurrent.ConcurrentDictionary<int,GameSession>)typeof(GameServer).GetField("_online",Hidden)!.GetValue(game)!;
void Age(string owner,int days){var id=roles[owner][0].Id;var session=online[id];var clock=clockMethod.Invoke(game,[session,id])!;clock.GetType().GetField("TownDay")!.SetValue(clock,day-days);}
void Phase(string owner,string phase){if(online[roles[owner][0].Id].Phase!=phase)throw new InvalidDataException("Source phase "+owner+" expected "+phase+" actual "+online[roles[owner][0].Id].Phase);}
async Task WaitOffline(int id){for(int i=0;i<400;i++){if(!online.ContainsKey(id))return;await Task.Delay(10);}throw new InvalidDataException("Source online role did not retire");}
async Task WaitBlocked(){using var conn=new MySqlConnection(connection);conn.Open();for(int i=0;i<150;i++){using var cmd=new MySqlCommand("SELECT COUNT(*) FROM information_schema.PROCESSLIST WHERE STATE='User sleep' AND DB=DATABASE()",conn);if(Convert.ToInt64(cmd.ExecuteScalar())>0)return;await Task.Delay(10);}throw new InvalidDataException("Actual rollover save delay not observed");}
int sameAge=Math.Min(1,(day-3)%7);
byte[] heartbeat=new byte[16];
try
{
    using(var c=await Open("same","same")){await Select(c,"same");Age("same",sameAge);await Case(c,"same","same-week-day",1715,heartbeat,0);await Case(c,"same","same-week-repeat",1715,heartbeat,0);await c.Exchange(7,[]);}
    using(var c=await Open("next","next"))
    {
        await Select(c,"next",defer:true);Age("next",7);await Case(c,"next","short-heartbeat",1715,new byte[15],0);
        await Case(c,"next","week",1715,heartbeat,2,true);
        await Case(c,"next","week-repeat",1715,heartbeat,0);await c.Exchange(7,[]);
        await Case(c,"next","other-character-reselect",4,[1,0],2);await c.Exchange(7,[]);
    }
    using(var c=await Open("multi","multi")){await Select(c,"multi",defer:true);Age("multi",21);await Case(c,"multi","multi-week",1715,heartbeat,2,true);await c.Exchange(7,[]);}
    using(var c=await Open("under","under")){await Select(c,"under");Age("under",7);await Case(c,"under","underage-rollover",1715,heartbeat,1);await Case(c,"under","underage-repeat",1715,heartbeat,0);await c.Exchange(7,[]);}
    using(var c=await Open("future","future")){await Select(c,"future");Age("future",7);await Case(c,"future","future-book",1715,heartbeat,0);Age("future",-7);await Case(c,"future","future-clock",1715,heartbeat,0);await c.Exchange(7,[]);}
    using(var c=await Open("phase","phase"))
    {
        await Select(c,"phase",defer:true);await c.Exchange(1715,[]);
        await c.Exchange(36,[38,0,0,0,1,194,1,234,0,5]);await c.Exchange(35,[194,1,74,1,2,0,0]);await c.Exchange(36,[38,0,0,0,2,44,1,250,0,5]);
        await c.Exchange(16,[3,0,0,0,0]);Phase("phase","DungeonSelect");Age("phase",7);
        await Case(c,"phase","dungeon-select-pulse",1715,heartbeat,0);
        await c.Exchange(37,[]);Phase("phase","Dungeon");
        await Case(c,"phase","dungeon-pulse",1715,heartbeat,0);
        // Separate legal recovery route. The original cross-day C42 common
        // adventure suffix is explicitly unimplemented in the Rust parent and
        // remains a red independent fixture on commit 69b87caf.
        await Case(c,"phase","return-roster",7,[],0);
        await Case(c,"phase","reselect-town",4,[0,0],2,true);Phase("phase","Town");
        await c.Exchange(7,[]);
    }
    using(var c=await Open("failure","failure"))
    {
        await Select(c,"failure",defer:true);Age("failure",7);
        await Case(c,"failure","sql-failure",1715,heartbeat,0,false,true);
        await Case(c,"failure","same-day-no-retry",1715,heartbeat,0);await c.Exchange(7,[]);
        await Case(c,"failure","reselect-retry",4,[0,0],2,true);await c.Exchange(7,[]);
    }
    using(var c=await Open("reset","reset"))
    {
        await Select(c,"reset",defer:true);Age("reset",7);var before=Capture();Fault("reset",delay:true);
        using var token=new CancellationTokenSource(TimeSpan.FromSeconds(20));await c.Send(1715,heartbeat,token.Token);
        var ack=await c.Read(token.Token);if(ack[0]!=1||Opcode(ack)!=1715)throw new InvalidDataException("Source heartbeat ACK before rollover");
        await WaitBlocked();c.Client.Client.LingerState=new LingerOption(true,0);c.Dispose();
        await Task.Delay(2500);await WaitOffline(roles["reset"][0].Id);Sql("DROP TRIGGER roll_guard");var after=Capture();
        if(Card(after,"reset")["Week"]!.GetValue<int>()!=week)throw new InvalidDataException("Source durable rollover lost");
        var logs=File.ReadAllText(Path.Combine(dir,"cycle-source-log","log","server.log"));
        if(!logs.Contains("native-send-disconnected opcode=1084 account=reset"))throw new InvalidDataException("Source RST page missing");
        reset=new{Account="reset",Before=before,After=after,Blocked=true,First=1084,Ack=ack};
    }
    using(var c=await Open("reset","reset-reconnect")){await Case(c,"reset","reset-reconnect",4,[0,0],2);await c.Exchange(7,[]);}
    var cfg0=game.Activities.Read();closed=game.Activities.Update(cfg0.Revision,false,cfg0.Events);
    using(var c=await Open("closed","closed")){await Select(c,"closed");Age("closed",7);await Case(c,"closed","closed-week",1715,heartbeat,0);await c.Exchange(7,[]);}
}
finally{auth.Stop();stop.Cancel();listener.Stop();await authLoop;await gameLoop;}
if(cases.Count!=20||reset==null||closed==null)throw new InvalidDataException("Incomplete rollover fixture "+cases.Count);
File.WriteAllBytes(output,JsonSerializer.SerializeToUtf8Bytes(new{SourceCommit=Pin,RustCommit=rust,Initial=initial,Settings=settings,Closed=closed,Now=DateTimeOffset.UtcNow.ToUnixTimeSeconds(),Day=day,Week=week,SameAge=sameAge,Sessions=sessions,Cases=cases,Reset=reset,Complete=true}));
Console.WriteLine("CSHARP_WEEKLY_ATTENDANCE_CYCLE_SOURCE_PASS cases=20 reset=1 SQL=actual TCP=actual");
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
