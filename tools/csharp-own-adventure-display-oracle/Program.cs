using FreshRoot;
using MySqlConnector;
using System.Collections.Concurrent;
using System.Reflection;
using System.Buffers.Binary;
using System.Net;
using System.Net.Sockets;
using System.Text;
using System.Text.Json;
using System.Text.Json.Nodes;
using System.Text.RegularExpressions;
const BindingFlags Private=BindingFlags.Instance|BindingFlags.NonPublic;
if(args.Length!=1)throw new ArgumentException("Explicit evidence output");
var source=Environment.GetEnvironmentVariable("SOURCE_COMMIT")!;
var rust=Environment.GetEnvironmentVariable("RUST_COMMIT")!;
if(source!="68d38fbd5e2a26e6cbef6a500325a27299ddac1f"||!Regex.IsMatch(rust,"^[a-f0-9]{40}$"))throw new InvalidOperationException("Pinned source and rust commits");
var connection=Environment.GetEnvironmentVariable("CN100_MYSQL_CONNECTION")!;
var options=new MySqlConnectionStringBuilder(connection);
if(options.Server!="127.0.0.1"||options.Port!=33360||options.UserID!="cn100_audit"||
    !Regex.IsMatch(options.Database,"^dnf100_game_source_[0-9]+$"))throw new InvalidOperationException("Dedicated source DB");
var dir=Path.GetDirectoryName(Path.GetFullPath(args[0]))!;Directory.CreateDirectory(dir);
var config=new AppConfig();CharStore.InitializeMySql(config);
var log=new FileLog(Path.Combine(dir,"source-log"));
string worldDir=Path.Combine(dir,"source-world");
var store=new CharStore(config,log,worldDir);
const string owner="adventure_display_owner", password="tcp-test-only", mac="aabbccddee64";
if(store.Counts()!=(0,0)||!store.CreateAccount(owner,password))throw new InvalidOperationException("Fresh own synthetic source DB");
var commit=typeof(CharStore).GetMethod("CommitCharacterState",Private,null,[typeof(CharRow),typeof(string),typeof(int)],null)!;
CharRow Seed(string name,int slot,int level,byte grow){
    var role=store.CreateCharacter(owner,name,0,slot,grow)??throw new InvalidOperationException("Original synthetic character create");
    var state=JsonNode.Parse(role.StateJson)!.AsObject();
    state["tutorial_finished"]=true;state["accepted_quests"]=new JsonArray();state["completed_quests"]=new JsonArray();
    state["level"]=level;state["exp"]=CharStore.TotalExpForLevel(level);state["grow_type"]=grow;state["gold"]=300;
    return (CharRow?)commit.Invoke(store,[role,state.ToJsonString(),level])??throw new InvalidOperationException("Original saved role fixture");
}
var current=Seed("冒险概览",0,10,0);
var hero=Seed("自有队员",1,90,0x21);
var defaultHero=Seed("默认队员",2,91,0x21);
using var sql=new MySqlConnection(connection);sql.Open();
string Scalar(string command){using var q=new MySqlCommand(command,sql);return Convert.ToString(q.ExecuteScalar())!;}
void Sql(string command){using var q=new MySqlCommand(command,sql);q.ExecuteNonQuery();}
string[] Rows(string command){using var q=new MySqlCommand(command,sql);using var r=q.ExecuteReader();var rows=new List<string>();while(r.Read())rows.Add(r.GetString(0));return rows.ToArray();}
JsonNode?[] Accounts()=>Rows("SELECT snapshot_json FROM cn100_accounts ORDER BY ordinal_value").Select(x=>JsonNode.Parse(x)).ToArray();
CharRow[] Roles()=>Rows("SELECT snapshot_json FROM cn100_characters ORDER BY ordinal_value").Select(x=>JsonSerializer.Deserialize<CharRow>(x)!).ToArray();
long Revision()=>long.Parse(Scalar("SELECT revision FROM cn100_world WHERE singleton=1"));
JsonNode Globals()=>JsonNode.Parse(Scalar("SELECT globals_json FROM cn100_world WHERE singleton=1"))!;
object[] Documents(){using var q=new MySqlCommand("SELECT document_key,revision,payload FROM cn100_documents ORDER BY document_key",sql);using var r=q.ExecuteReader();var result=new List<object>();while(r.Read())result.Add(new{Key=r.GetString(0),Revision=r.GetInt64(1),Payload=JsonNode.Parse(r.GetString(2))});return result.ToArray();}
string Physical()=>JsonSerializer.Serialize(new{
    Accounts=Rows("SELECT snapshot_json FROM cn100_accounts ORDER BY ordinal_value"),
    Roles=Rows("SELECT snapshot_json FROM cn100_characters ORDER BY ordinal_value"),
    World=Rows("SELECT CONCAT(revision,':',globals_json) FROM cn100_world"),
    Documents=Rows("SELECT CONCAT(document_key,':',revision,':',payload) FROM cn100_documents ORDER BY document_key")
});
long Now()=>DateTimeOffset.UtcNow.ToUnixTimeMilliseconds();
var headers=new List<object>();var cases=new List<object>();var queries=new List<object>();var previews=new List<object>();
AuthPending pending=new();var auth=new AuthHttpHost(store,log,pending);var stop=new CancellationTokenSource();var authLoop=auth.RunAsync(stop.Token);
var listener=new TcpListener(IPAddress.Loopback,0);listener.Start();var game=new GameServer(config,store,log,pending);var gameLoop=game.RunAsync(listener,stop.Token);
ushort seq=0;
byte[] Packet(ushort op,byte[] body){var frame=new byte[13+body.Length];frame[0]=1;BinaryPrimitives.WriteUInt16LittleEndian(frame.AsSpan(1),op);BinaryPrimitives.WriteInt32LittleEndian(frame.AsSpan(3),frame.Length);BinaryPrimitives.WriteUInt16LittleEndian(frame.AsSpan(11),seq++);body.CopyTo(frame,13);BinaryPrimitives.WriteUInt32LittleEndian(frame.AsSpan(7),Wire.Checksum(frame.AsSpan(11)));return frame;}
async Task<byte[]> Read(NetworkStream wire){using var timeout=new CancellationTokenSource(TimeSpan.FromSeconds(30));return await Wire.ReadServerFrameAsync(wire,timeout.Token);}
ushort Op(byte[] f)=>BitConverter.ToUInt16(f,1);
bool Key(byte[] f,byte cls,ushort op)=>f[0]==cls&&Op(f)==op;
async Task<byte[][]> Barrier(NetworkStream wire,ushort op,byte[] body,int notices=1){
    await wire.WriteAsync(Packet(op,body).Concat(Packet(469,[])).ToArray());
    var frames=new List<byte[]>();int seen=0;
    for(int i=0;i<500;i++){var f=await Read(wire);frames.Add(f);if(Key(f,0,402)&&++seen==notices)break;}
    if(seen!=notices||!Key(frames[^1],0,402))throw new InvalidOperationException("Original C469 barrier");
    return frames.ToArray();
}
async Task<TcpClient> Join(string label){
    seq=0;byte[] body=JsonSerializer.SerializeToUtf8Bytes(new{account=owner,password,mac});
    long loginAt=Now();
    using(var tcp=new TcpClient()){await tcp.ConnectAsync(IPAddress.Loopback,AuthHttpHost.Port);using var wire=tcp.GetStream();byte[] request=Encoding.ASCII.GetBytes($"POST /auth/login HTTP/1.1\r\nHost: localhost\r\nContent-Length: {body.Length}\r\nConnection: close\r\n\r\n");await wire.WriteAsync(request);await wire.WriteAsync(body);using var response=new MemoryStream();await wire.CopyToAsync(response);if(!Encoding.ASCII.GetString(response.ToArray()).StartsWith("HTTP/1.1 200"))throw new InvalidOperationException("Actual source own login");headers.Add(new{Label=label,Body=body,Response=response.ToArray(),Now=loginAt});}
    var client=new TcpClient();await client.ConnectAsync((IPEndPoint)listener.LocalEndpoint);var stream=client.GetStream();
    var greeting=await Read(stream);if(!Key(greeting,1,1))throw new InvalidOperationException("Source greeting");
    await stream.WriteAsync(Packet(585,new byte[8].Concat(Encoding.ASCII.GetBytes(mac)).ToArray()).Concat(Packet(8,[])).ToArray());
    var roster=new List<byte[]>();for(int i=0;i<30;i++){var f=await Read(stream);roster.Add(f);if(Key(f,0,1767))break;}
    if(!roster.Any(f=>Key(f,0,2))||!Key(roster[^1],0,1767))throw new InvalidOperationException("Source original C8 roster");
    var mid=new List<byte>();byte[] name=Encoding.ASCII.GetBytes(owner);Wire.PutU32(mid,(uint)name.Length);mid.AddRange(name);mid.Add(0);Wire.PutU32(mid,0);mid.Add(0);Wire.PutU32(mid,0);Wire.PutU32(mid,512);mid.AddRange(new byte[512+12+2]);
    await stream.WriteAsync(Packet(1,mid.ToArray()));var login=await Read(stream);if(!Key(login,1,1)||login[16]!=1)throw new InvalidOperationException("Source own C1");
    var selection=await Barrier(stream,4,[0,0],2);
    if(!selection.Any(f=>Key(f,1,4)&&f[16]==1)||!selection.Any(f=>Key(f,0,707))||!selection.Any(f=>Key(f,0,1763)))throw new InvalidOperationException("Source real C4 initialization");
    var ready=await Barrier(stream,1715,new byte[16]);
    var online=(ConcurrentDictionary<int,GameSession>)typeof(GameServer).GetField("_online",Private)!.GetValue(game)!;
    if(!online.TryGetValue(current.Id,out var session)||session.Account!=owner||session.Selected?.Id!=current.Id||session.Phase!="Town"||!session.BackpackInitSent||session.EntryQuestSyncPending||session.AradRefreshAt!=0||session.ChallengeAwardPending||session.AradRegion!=0)throw new InvalidOperationException("Source actual C4 normal warm runtime "+label);
    if(session.ChallengeRows?.Any(c=>c.Completed&&!c.Claimed)!=false)throw new InvalidOperationException("Source pending challenges not supported by warm UI scope");
    var raw=session.Selected.StateJson;
    foreach(string key in new[]{CharStore.AradMailQueue,CharStore.WeeklyMailQueue,TitleBook.MailQueue})if(raw.Contains(key,StringComparison.Ordinal)||JsonNode.Parse(raw)![key]!=null)throw new InvalidOperationException("Source pending mail not supported by warm UI scope");
    headers.Add(new{Label=label+"-entry",Selection=selection,Ready=ready,Now=Now(),Selected=session.Selected,SourceWarm=true});
    return client;
}
async Task Exit(TcpClient client){var wire=client.GetStream();await wire.WriteAsync(Packet(3,[0]));var f=await Read(wire);if(!Key(f,1,3))throw new InvalidOperationException("Source clean exit");using var timeout=new CancellationTokenSource(TimeSpan.FromSeconds(15));if(await wire.ReadAsync(new byte[1],timeout.Token)!=0)throw new InvalidOperationException("Source exit did not close");}
async Task Restart(){auth.Stop();stop.Cancel();listener.Stop();await authLoop;await gameLoop;stop.Dispose();store=new CharStore(config,log,worldDir);pending=new AuthPending();auth=new AuthHttpHost(store,log,pending);stop=new CancellationTokenSource();authLoop=auth.RunAsync(stop.Token);listener=new TcpListener(IPAddress.Loopback,0);listener.Start();game=new GameServer(config,store,log,pending);gameLoop=game.RunAsync(listener,stop.Token);}
string[] triggers=["display_role","display_account","display_doc_update","display_doc_insert"];
void Guard(bool on){
    if(!on){Sql("DROP TRIGGER IF EXISTS display_world");foreach(var name in triggers)Sql("DROP TRIGGER IF EXISTS "+name);Sql("DROP TABLE IF EXISTS display_attempts");return;}
    Sql("CREATE TABLE display_attempts (marker VARCHAR(32)) ENGINE=MyISAM");
    string[] clauses=["UPDATE ON cn100_characters","UPDATE ON cn100_accounts","UPDATE ON cn100_documents","INSERT ON cn100_documents"];
    for(int i=0;i<triggers.Length;i++)Sql($"CREATE TRIGGER {triggers[i]} BEFORE {clauses[i]} FOR EACH ROW BEGIN INSERT INTO display_attempts VALUES('other'); SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='own display never saves role/account/document'; END");
}
void WorldGuard(bool fail){
    Sql("DROP TRIGGER IF EXISTS display_world");
    Sql($"CREATE TRIGGER display_world BEFORE UPDATE ON cn100_world FOR EACH ROW BEGIN INSERT INTO display_attempts VALUES('world');{(fail?" SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='actual own display world failure';":"")} END");
}
long Attempts(string marker)=>long.Parse(Scalar($"SELECT COUNT(*) FROM display_attempts WHERE marker='{marker}'"));
int ProfileMember(byte[] frame,bool reply)=>BitConverter.ToInt32(frame,16+(reply?1:0)+18+0x48+8);
void UnchangedOther(string before,string after){
    var old=JsonNode.Parse(before)!.AsObject();var next=JsonNode.Parse(after)!.AsObject();
    foreach(string key in new[]{"Accounts","Roles","Documents"})if(!JsonNode.DeepEquals(old[key],next[key]))throw new InvalidOperationException("Display touched physical "+key);
}
JsonNode WithoutDisplay(JsonNode globals){var copy=globals.DeepClone();((JsonObject)copy["AdventureAccounts"]![owner]!).Remove("Display");return copy;}
JsonNode? Display(JsonNode globals)=>globals["AdventureAccounts"]![owner]!["Display"];
async Task<byte[]> Candidates(TcpClient client,string label){
    var before=Physical();long at=Now();
    var frames=await Barrier(client.GetStream(),1468,[0,0x21]);
    if(frames.Length!=2||!Key(frames[0],1,1468)||!Key(frames[1],0,402)||frames[0][16]!=1||frames[0][17]!=1||frames[0][19]!=2)throw new InvalidOperationException("Real own C1468 candidate list");
    var body=frames[0][16..];var members=new[]{BitConverter.ToInt32(body,4+12),BitConverter.ToInt32(body,4+52+12)};
    if(!members.SequenceEqual(new[]{defaultHero.Id,hero.Id})||Physical()!=before)throw new InvalidOperationException("Real C1468 two eligible own candidates");
    queries.Add(new{Label=label,Body=new byte[]{0,0x21},Frames=frames.Take(1).ToArray(),Barrier=frames[^1],Now=at,After=Now(),Members=members,RawBefore=before,RawAfter=Physical()});
    return body;
}
byte[] SetBody(byte[] candidates,int id){
    for(int at=4;at<candidates.Length;at+=52)if(BitConverter.ToInt32(candidates,at+12)==id)
        return new byte[]{candidates[2]}.Concat(BitConverter.GetBytes(id)).Concat(new[]{candidates[at],(byte)(candidates[at+1]|(BitConverter.ToUInt16(candidates,at+50)<<4))}).ToArray();
    throw new InvalidOperationException("Own display target was not in preceding actual source C1468");
}
async Task Preview(TcpClient client,string label,int member){
    string before=Physical();long revision=Revision();var globals=Globals();var rows=Roles();var docs=Documents();long at=Now(),writes=Attempts("world");
    var frames=await Barrier(client.GetStream(),1395,[0,0]);
    ushort[] opcodes=[707,708,13,1878,1879,1880,1882,1881,1883,1884,1970,1969,1763,1395,402];
    if(!frames.Select(Op).SequenceEqual(opcodes)||frames.Take(13).Any(f=>f[0]!=0)||!Key(frames[13],1,1395)||frames[13][16]!=1||ProfileMember(frames[13],true)!=member||!Key(frames[14],0,402))throw new InvalidOperationException("Original renewed warm overview "+label);
    if(Physical()!=before||Revision()!=revision||Attempts("world")!=writes||Attempts("other")!=0)throw new InvalidOperationException("Warm own preview attempted storage "+label);
    previews.Add(new{Label=label,Member=member,Body=new byte[]{0,0},Frames=frames.Take(14).ToArray(),Barrier=frames[^1],Now=at,After=Now(),Revision=revision,Globals=globals,Rows=rows,Documents=docs,RawBefore=before,RawAfter=Physical(),Attempts=0});
}
async Task Probe(TcpClient client,ushort opcode,byte[] body,string label,int display,int member){
    string before=Physical();long revision=Revision();var globals=Globals();long at=Now(),writes=Attempts("world");
    var frames=await Barrier(client.GetStream(),opcode,body);
    if(frames.Length!=3||!Key(frames[0],1,opcode)||frames[0][16]!=1||!Key(frames[1],0,1331)||!Key(frames[2],0,402)||ProfileMember(frames[1],false)!=member)throw new InvalidOperationException("Original display ACK then profile "+label+" actual="+string.Join(",",frames.Select(f=>$"{f[0]}/{Op(f)}")));
    if(opcode==1469&&(frames[0].Length!=80||BitConverter.ToInt32(frames[0],36)!=member)||opcode==1470&&!frames[0].AsSpan(16).SequenceEqual(new byte[]{1}))throw new InvalidOperationException("Original display ACK member "+label);
    var after=Globals();string physicalAfter=Physical();UnchangedOther(before,physicalAfter);
    if(Revision()!=revision+1||Attempts("world")!=writes+1||Attempts("other")!=0||!JsonNode.DeepEquals(WithoutDisplay(globals),WithoutDisplay(after))||((Display(after)?["1"]?.GetValue<int>())??0)!=display)throw new InvalidOperationException("Original display only persistence "+label);
    cases.Add(new{Label=label,Opcode=opcode,Body=body,Display=display,Member=member,Frames=frames.Take(2).ToArray(),Barrier=frames[^1],Now=at,After=Now(),BeforeRevision=revision,AfterRevision=Revision(),BeforeGlobals=globals,AfterGlobals=after,RawBefore=before,RawAfter=physicalAfter,WorldAttempts=1,OtherAttempts=0});
}
async Task Fail(TcpClient client,byte[] body){
    string before=Physical();long revision=Revision();var globals=Globals();long at=Now(),writes=Attempts("world");WorldGuard(true);
    var wire=client.GetStream();await wire.WriteAsync(Packet(1469,body));
    using var timeout=new CancellationTokenSource(TimeSpan.FromSeconds(20));
    if(await wire.ReadAsync(new byte[1],timeout.Token)!=0)throw new InvalidOperationException("Original failed display sent a response");
    if(Physical()!=before||Revision()!=revision||Attempts("world")!=writes+1||Attempts("other")!=0)throw new InvalidOperationException("Original failed display not fully rolled back");
    cases.Add(new{Label="sql-fault",Opcode=1469,Body=body,Display=0,Member=defaultHero.Id,Frames=Array.Empty<byte[]>(),Now=at,After=Now(),BeforeRevision=revision,AfterRevision=Revision(),BeforeGlobals=globals,AfterGlobals=Globals(),RawBefore=before,RawAfter=Physical(),WorldAttempts=1,OtherAttempts=0,Closed=true});
}
try{
    using(var warm=await Join("prepare"))await Exit(warm);
    await Restart();
    var initialAccounts=Accounts();var initialRoles=Roles();var initialGlobals=Globals();var initialRevision=Revision();var initialDocs=Documents();
    using(var live=await Join("first")){
        Guard(true);try{
            WorldGuard(false);
            byte[] candidates=await Candidates(live,"first");
            await Preview(live,"initial",defaultHero.Id);
            var low=SetBody(candidates,hero.Id);var high=SetBody(candidates,defaultHero.Id);
            await Probe(live,1469,low,"set-low",hero.Id,hero.Id);
            await Probe(live,1469,low,"repeat-low",hero.Id,hero.Id);
            await Probe(live,1469,high,"set-default",defaultHero.Id,defaultHero.Id);
            await Probe(live,1470,[0,1],"remove",0,defaultHero.Id);
            await Probe(live,1470,[0,1],"repeat-remove",0,defaultHero.Id);
            await Fail(live,low);
        }finally{Guard(false);}
    }
    await Restart();
    using(var fresh=await Join("fresh")){
        Guard(true);try{
            WorldGuard(false);
            byte[] candidates=await Candidates(fresh,"fresh");
            await Preview(fresh,"after-failure",defaultHero.Id);
            await Probe(fresh,1469,SetBody(candidates,hero.Id),"persist-low",hero.Id,hero.Id);
        }finally{Guard(false);}
        await Exit(fresh);
    }
    await Restart();
    using(var final=await Join("final")){
        Guard(true);try{WorldGuard(false);await Candidates(final,"final");await Preview(final,"fresh-persisted",hero.Id);}finally{Guard(false);}
        await Exit(final);
    }
    var output=new{SourceCommit=source,RustCommit=rust,Owner=owner,TargetId=current.Id,HeroId=hero.Id,DefaultHeroId=defaultHero.Id,Account=initialAccounts.Single(a=>a!["Id"]!.GetValue<string>()==owner),AllAccounts=initialAccounts,AllCharacters=initialRoles,InputRoster=initialRoles,InputRevision=initialRevision,InputGlobals=initialGlobals,DocumentsBefore=initialDocs,Entries=headers,Cases=cases,Queries=queries,Previews=previews,QueueKeys=new[]{CharStore.AradMailQueue,CharStore.WeeklyMailQueue,TitleBook.MailQueue}};
    File.WriteAllBytes(args[0],JsonSerializer.SerializeToUtf8Bytes(output));
    Console.WriteLine("CSHARP_OWN_ADVENTURE_DISPLAY_PASS writes=6 sql-failures=1 candidate-reads=3 overview-reads=3 own-only=true physical-role-account-document-unchanged=true fresh-hosts=2");
}finally{auth.Stop();stop.Cancel();listener.Stop();await authLoop;await gameLoop;stop.Dispose();Guard(false);}
