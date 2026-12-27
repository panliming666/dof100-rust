using System.Collections.Concurrent;
using System.Reflection;
using System.Text;
using System.Text.Json;
using System.Text.Json.Nodes;
using FreshRoot;
using MySqlConnector;

const BindingFlags Private=BindingFlags.Instance|BindingFlags.NonPublic;
if(args.Length!=1)throw new ArgumentException("Explicit isolated source oracle output");
Encoding.RegisterProvider(CodePagesEncodingProvider.Instance);
var output=Path.GetFullPath(args[0]);Directory.CreateDirectory(Path.GetDirectoryName(output)!);
var connection=Environment.GetEnvironmentVariable("CN100_MYSQL_CONNECTION")!;
var check=new MySqlConnectionStringBuilder(connection);
if(check.Server!="127.0.0.1"||check.Port!=33360||check.UserID!="cn100_audit"||
    !check.Database.StartsWith("dnf100_notice_source_")||check.Database.Length<="dnf100_notice_source_".Length||
    !check.Database["dnf100_notice_source_".Length..].All(char.IsAsciiDigit))
    throw new InvalidOperationException("Dedicated notification source schema required");
var cfg=new AppConfig();CharStore.InitializeMySql(cfg);
var log=new FileLog(Path.Combine(Path.GetDirectoryName(output)!,"source-log"));
var dir=Path.Combine(Path.GetDirectoryName(output)!,"source-world");
var seed=new CharStore(cfg,log,dir);
const string owner="notice_prefetch",password="notice-prefetch-password",foreignOwner="notice_other";
if(seed.Counts()!=(0,0)||!seed.CreateAccount(owner,password)||!seed.CreateAccount(foreignOwner,"notice-other-password"))
    throw new InvalidOperationException("Fresh isolated schema required");
var role=seed.CreateCharacter(owner,"通知测试一",0,0,0)!;var sibling=seed.CreateCharacter(owner,"通知测试二",0,1,0)!;
var foreign=seed.CreateCharacter(foreignOwner,"独立通知账号",0,0,0)!;
using var sql=new MySqlConnection(connection);sql.Open();
string Scalar(string command){using var q=new MySqlCommand(command,sql);return (string)q.ExecuteScalar()!;}
void SeedRole(int id){
    var raw=JsonNode.Parse(Scalar("SELECT snapshot_json FROM cn100_characters WHERE character_id="+id))!.AsObject();
    var state=JsonNode.Parse(raw["StateJson"]!.GetValue<string>())!.AsObject();
    raw["Level"]=60;state["level"]=60;state["gold"]=123456;state["tutorial_finished"]=true;
    raw["StateJson"]=state.ToJsonString();
    using var q=new MySqlCommand("UPDATE cn100_characters SET snapshot_json=@row WHERE character_id=@id",sql);q.Parameters.AddWithValue("row",raw.ToJsonString());q.Parameters.AddWithValue("id",id);q.ExecuteNonQuery();
}
SeedRole(role.Id);SeedRole(sibling.Id);SeedRole(foreign.Id);
var source=new CharStore(cfg,log,dir);
var account=source.GetAccount(owner);
if(!account.Exists||!CharStore.CheckPassword(password,account.PasswordHash))throw new InvalidOperationException("Source credential verification fixture failed");
var pending=new AuthPending();var game=new GameServer(cfg,source,log,pending);
var dispatch=typeof(GameServer).GetMethod("DispatchAsync",Private)!;
var current=typeof(GameServer).GetMethod("CurrentPlayer",Private)!;
var unregister=typeof(GameServer).GetMethod("UnregisterOnline",Private)!;
var online=(ConcurrentDictionary<int,GameSession>)typeof(GameServer).GetField("_online",Private)!.GetValue(game)!;
string[] RawRows(string command){using var q=new MySqlCommand(command,sql);using var rr=q.ExecuteReader();var rows=new List<string>();while(rr.Read())rows.Add(rr.GetString(0));return rows.ToArray();}
object Snapshot(){
    var accounts=RawRows("SELECT snapshot_json FROM cn100_accounts ORDER BY ordinal_value,account_id");
    var chars=RawRows("SELECT snapshot_json FROM cn100_characters ORDER BY ordinal_value,character_id");
    long rev;string globals;
    using(var q=new MySqlCommand("SELECT revision,globals_json FROM cn100_world WHERE singleton=1",sql))
    using(var rr=q.ExecuteReader()){rr.Read();rev=rr.GetInt64(0);globals=rr.GetString(1);}
    var docs=new List<object>();
    using(var q=new MySqlCommand("SELECT document_key,revision,payload FROM cn100_documents ORDER BY document_key",sql))
    using(var rr=q.ExecuteReader()){while(rr.Read())docs.Add(new{Key=rr.GetString(0),Revision=rr.GetInt64(1),Raw=rr.GetString(2)});}
    return new{Revision=rev,Globals=globals,Accounts=accounts,Characters=chars,Documents=docs.ToArray()};
}
string Fingerprint(object snapshot)=>JsonSerializer.Serialize(snapshot);
var initial=Snapshot();
using(var q=new MySqlCommand("CREATE TABLE notice_write_probe(n BIGINT NOT NULL) ENGINE=MyISAM",sql))q.ExecuteNonQuery();
using(var q=new MySqlCommand("INSERT INTO notice_write_probe VALUES(0)",sql))q.ExecuteNonQuery();
var sessions=new Dictionary<string,(GameSession Session,MemoryStream Stream)>();
var operations=new List<object>();
int noticeCount=0;
bool Current(GameSession s)=>(bool)current.Invoke(game,[s])!;
long Now()=>DateTimeOffset.UtcNow.ToUnixTimeMilliseconds();
async Task<byte[][]> ReadFrames(byte[] raw){
    using var stream=new MemoryStream(raw);var frames=new List<byte[]>();while(stream.Position<stream.Length)frames.Add(await Wire.ReadServerFrameAsync(stream,CancellationToken.None));return frames.ToArray();
}
void NewPeer(string peer){
    var stream=new MemoryStream();var s=new GameSession{Authed=false,Phase="CharacterList",Stream=stream,GamePort=10019,Perks=SoloPerks.Legacy,IsLoopback=true};
    sessions[peer]=(s,stream);operations.Add(new{Kind="connect",Peer=peer,Now=Now()});
}
async Task<byte[][]> Call(string peer,ushort op,byte[] body){
    var (s,stream)=sessions[peer];stream.SetLength(0);stream.Position=0;
    await(Task)dispatch.Invoke(game,[stream,s,"notice-prefetch-source",op,body])!;
    return await ReadFrames(stream.ToArray());
}
async Task Bind(string peer,string mac,bool valid){
    if(valid)pending.Set(owner,mac);
    var login=JsonSerializer.SerializeToUtf8Bytes(new{account=owner,password,mac});
    var report=new byte[20];Encoding.ASCII.GetBytes(mac).CopyTo(report,8);
    long now=Now();var frames=await Call(peer,585,report);
    var s=sessions[peer].Session;
    if(s.Authed!=valid||valid&&s.Account!=owner||!valid&&!s.LoginRejected)throw new InvalidOperationException("Actual source C585 bind/reject "+peer);
    operations.Add(new{Kind="bind",Peer=peer,Now=now,Valid=valid,LoginBody=login,Body=report,Frames=frames});
}
async Task Prelude(string peer,ushort op,byte[] body,string? expectPhase=null,int expectRole=0){
    long now=Now();var frames=await Call(peer,op,body);var s=sessions[peer].Session;
    if(expectPhase!=null&&s.Phase!=expectPhase||expectRole!=0&&s.Selected?.Id!=expectRole)
        throw new InvalidOperationException("Source actual prelude did not reach "+peer+":"+op+":"+s.Phase);
    operations.Add(new{Kind="prelude",Peer=peer,Now=now,Opcode=op,Body=body,Frames=frames,Phase=s.Phase,Selected=s.Selected?.Id??0,Current=Current(s)});
}
async Task Notice(string name,string peer,byte[] body,bool fault=false){
    var s=sessions[peer].Session;var before=Snapshot();long now=Now();
    bool authed=s.Authed,ownerCurrent=Current(s);int selected=s.Selected?.Id??0;string phase=s.Phase;
    var otherStreams=sessions.Where(kv=>kv.Key!=peer).ToDictionary(kv=>kv.Key,kv=>kv.Value.Stream.ToArray());
    if(fault){
        using(var q=new MySqlCommand("UPDATE notice_write_probe SET n=0",sql))q.ExecuteNonQuery();
        using(var q=new MySqlCommand("CREATE TRIGGER notice_world_no_write BEFORE UPDATE ON cn100_world FOR EACH ROW BEGIN UPDATE notice_write_probe SET n=n+1; SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='C469 must not attempt a world save'; END",sql))q.ExecuteNonQuery();
    }
    byte[][] frames;
    try{frames=await Call(peer,469,body);}finally{
        if(fault){
            using(var q=new MySqlCommand("DROP TRIGGER notice_world_no_write",sql))q.ExecuteNonQuery();
            using var read=new MySqlCommand("SELECT n FROM notice_write_probe",sql);
            if(Convert.ToInt64(read.ExecuteScalar())!=0)throw new InvalidOperationException("C469 attempted a source world write");
        }
    }
    var after=Snapshot();
    if(otherStreams.Any(kv=>!kv.Value.SequenceEqual(sessions[kv.Key].Stream.ToArray())))throw new InvalidOperationException("Source C469 published to another peer "+name);
    if(frames.Length!=1||frames[0][0]!=0||BitConverter.ToUInt16(frames[0],1)!=402||!frames[0][16..].SequenceEqual(new byte[]{0})||
        Fingerprint(before)!=Fingerprint(after)||s.Authed!=authed||Current(s)!=ownerCurrent||s.Phase!=phase||(s.Selected?.Id??0)!=selected)
        throw new InvalidOperationException("Original C469 did not preserve exact read-only notice "+name);
    noticeCount++;operations.Add(new{Kind="notice",Name=name,Peer=peer,Body=body,Now=now,Authed=authed,Current=ownerCurrent,Selected=selected,Phase=phase,DbFault=fault,Frame=frames[0],Before=before,After=after});
}
var longBody=Enumerable.Range(0,255).Select(i=>(byte)i).ToArray();
NewPeer("not-bound");
await Notice("unbound-empty","not-bound",[]);
await Notice("unbound-nonempty","not-bound",[255,0,1]);
await Bind("not-bound","aabbccddee99",false);
await Notice("rejected-auth-still-notice","not-bound",longBody);
NewPeer("first");
await Bind("first","aabbccddee10",true);
await Notice("bound-before-roster","first",[]);
await Prelude("first",8,[]);
await Notice("roster-empty","first",[]);
await Notice("roster-ignores-body","first",longBody);
await Prelude("first",4,[0,0],"Town",role.Id);
await Notice("selected-town","first",[]);
await Notice("save-unavailable-no-write","first",[],fault:true);
await Notice("selected-town-trailing-bytes","first",[1,2,3,4,255]);
await Notice("same-request-repeat","first",[1,2,3,4,255]);
await Prelude("first",4,[1,0],"Town",sibling.Id);
await Notice("direct-role-replacement","first",[7]);
await Prelude("first",1715,[]);
await Prelude("first",36,[38,0,0,0,1,194,1,234,0,5]);
await Prelude("first",35,[194,1,74,1,2,0,0]);
await Prelude("first",36,[38,0,0,0,2,44,1,250,0,5]);
await Prelude("first",16,[3,0,0,0,0],"DungeonSelect",sibling.Id);
await Notice("dungeon-select","first",[]);
await Prelude("first",37,[],"Dungeon",sibling.Id);
await Notice("actual-dungeon","first",longBody);
await Prelude("first",42,[],"Town",sibling.Id);
await Notice("returned-town","first",[]);
await Prelude("first",7,[]);
await Notice("returned-roster","first",[0]);
NewPeer("second");await Bind("second","aabbccddee11",true);await Prelude("second",8,[]);
await Prelude("second",4,[0,0],"Town",role.Id);
await Notice("old-unselected-peer-new-owner-live","first",[]);
await Notice("new-selected-owner","second",[1,2]);
var stale=sessions["second"].Session;
if(!Current(stale)||!online.TryRemove(role.Id,out var detached)||detached!=stale||stale.Selected?.Id!=role.Id)
    throw new InvalidOperationException("Exact source test-only detached selected identity");
operations.Add(new{Kind="detach",Peer="second",Selected=role.Id,Now=Now()});
await Notice("detached-selected-no-owner","second",[]);
NewPeer("third");await Bind("third","aabbccddee12",true);await Prelude("third",8,[]);
await Prelude("third",4,[0,0],"Town",role.Id);
await Notice("retired-selected-peer-after-replacement","second",longBody);
await Notice("current-owner-after-retired-peer","third",[]);
var transport=new List<object>();
foreach(string peer in new[]{"not-bound","third"}){
    var (s,_)=sessions[peer];var before=Snapshot();long now=Now();
    using var faulty=new NoticeFaultStream();s.Stream=faulty;
    bool thrown=false;
    try{await(Task)dispatch.Invoke(game,[faulty,s,"notice-actual-source-fault",(ushort)469,Array.Empty<byte>()])!;}catch(IOException){thrown=true;}
    if(!thrown||!s.TransportFailed||faulty.CanWrite||faulty.Attempts!=1||faulty.ToArray().Length!=0||Fingerprint(before)!=Fingerprint(Snapshot()))
        throw new InvalidOperationException("Original single C469 source send fault "+peer);
    bool closed=false;
    try{await(Task)dispatch.Invoke(game,[faulty,s,"notice-actual-source-closed",(ushort)469,new byte[]{1,2}])!;}catch(IOException){closed=true;}
    if(!closed||faulty.Attempts!=1||Fingerprint(before)!=Fingerprint(Snapshot()))
        throw new InvalidOperationException("Original closed transport forbids next C469 write "+peer);
    transport.Add(new{Peer=peer,Now=now,Before=before,After=Snapshot(),TransportFailed=s.TransportFailed,WriteAttempts=faulty.Attempts,Prefix=Array.Empty<byte>(),NextRejected=closed});
}
foreach(var (s,stream) in sessions.Values){s.Stream=null;unregister.Invoke(game,[s]);stream.Dispose();}
File.WriteAllBytes(output,JsonSerializer.SerializeToUtf8Bytes(new{Initial=initial,Owner=owner,Role=role.Id,Sibling=sibling.Id,Operations=operations,Transport=transport,Notices=noticeCount}));
Console.WriteLine($"CSHARP_NOTICE_PREFETCH_SOURCE_PASS notices={noticeCount} transports={transport.Count} operations={operations.Count}");
sealed class NoticeFaultStream:MemoryStream{
    public int Attempts;
    public override ValueTask WriteAsync(ReadOnlyMemory<byte> buffer,CancellationToken token=default){
        Attempts++;throw new IOException("Actual source C469 write failure");
    }
}
