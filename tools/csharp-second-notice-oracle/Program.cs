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
    !check.Database.StartsWith("dnf100_second_notice_source_")||check.Database.Length<="dnf100_second_notice_source_".Length||
    !check.Database["dnf100_second_notice_source_".Length..].All(char.IsAsciiDigit))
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
    raw["Level"]=60;state["level"]=60;state["inform_notice_2nd"]=id==role.Id?(JsonNode)new JsonArray(-1,255,7,2,7,254):id==sibling.Id?(JsonNode)new JsonArray(Enumerable.Range(0,254).Select(i=>(JsonNode)JsonValue.Create(i)).ToArray()):new JsonObject{["old"]=true};state["gold"]=123456;state["tutorial_finished"]=true;
    raw["StateJson"]=state.ToJsonString();
    using var q=new MySqlCommand("UPDATE cn100_characters SET snapshot_json=@row WHERE character_id=@id",sql);q.Parameters.AddWithValue("row",raw.ToJsonString());q.Parameters.AddWithValue("id",id);q.ExecuteNonQuery();
}
SeedRole(role.Id);SeedRole(sibling.Id);SeedRole(foreign.Id);
var world=JsonNode.Parse(Scalar("SELECT globals_json FROM cn100_world WHERE singleton=1"))!.AsObject();
world["AccountFixedMaterials"]??=new JsonObject();
world["AccountFixedMaterials"]![owner]=new JsonObject{["Version"]=1,["Revision"]=1,["Counts"]=new JsonArray(0,0,0,0,10,0,0,0,0,0,0,0)};
using(var q=new MySqlCommand("UPDATE cn100_world SET globals_json=@raw WHERE singleton=1",sql)){q.Parameters.AddWithValue("raw",world.ToJsonString());q.ExecuteNonQuery();}
var source=new CharStore(cfg,log,dir);
var account=source.GetAccount(owner);
var foreignAccount=source.GetAccount(foreignOwner);
if(!foreignAccount.Exists||!CharStore.CheckPassword("notice-other-password",foreignAccount.PasswordHash)||!account.Exists||!CharStore.CheckPassword(password,account.PasswordHash))throw new InvalidOperationException("Source credential verification fixture failed");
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
async Task Bind(string peer,string mac,bool valid,string loginOwner=owner,string loginPassword=password){
    if(valid)pending.Set(loginOwner,mac);
    var login=JsonSerializer.SerializeToUtf8Bytes(new{account=loginOwner,password=loginPassword,mac});
    var report=new byte[20];Encoding.ASCII.GetBytes(mac).CopyTo(report,8);
    long now=Now();var frames=await Call(peer,585,report);
    var s=sessions[peer].Session;
    if(s.Authed!=valid||valid&&s.Account!=loginOwner||!valid&&!s.LoginRejected)throw new InvalidOperationException("Actual source C585 bind/reject "+peer);
    operations.Add(new{Kind="bind",Peer=peer,Now=now,Valid=valid,LoginBody=login,Body=report,Frames=frames});
}
async Task Prelude(string peer,ushort op,byte[] body,string? expectPhase=null,int expectRole=0){
    long now=Now();var frames=await Call(peer,op,body);var s=sessions[peer].Session;
    if(expectPhase!=null&&s.Phase!=expectPhase||expectRole!=0&&s.Selected?.Id!=expectRole)
        throw new InvalidOperationException("Source actual prelude did not reach "+peer+":"+op+":"+s.Phase);
    operations.Add(new{Kind="prelude",Peer=peer,Now=now,Opcode=op,Body=body,Frames=frames,Phase=s.Phase,Selected=s.Selected?.Id??0,Current=Current(s)});
}
byte[] Id(uint id)=>BitConverter.GetBytes(id);
byte[] Notices(GameSession s)=>InformNoticePackets.Second(s.Selected);
int CountAttempt(){using var q=new MySqlCommand("SELECT n FROM notice_write_probe",sql);return Convert.ToInt32(q.ExecuteScalar());}
void FaultOn(){using(var q=new MySqlCommand("UPDATE notice_write_probe SET n=0",sql))q.ExecuteNonQuery();using(var q=new MySqlCommand("CREATE TRIGGER notice_world_no_write BEFORE UPDATE ON cn100_world FOR EACH ROW BEGIN UPDATE notice_write_probe SET n=n+1; SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='C495 injected save failure'; END",sql))q.ExecuteNonQuery();}
void FaultOff(){using var q=new MySqlCommand("DROP TRIGGER notice_world_no_write",sql);q.ExecuteNonQuery();}
async Task Notice(string name,string peer,byte[] body,string effect,bool fault=false){
    var s=sessions[peer].Session;var before=Snapshot();long now=Now();
    bool onlineCurrent=Current(s);int selected=s.Selected?.Id??0;string phase=s.Phase;
    var other=sessions.Where(kv=>kv.Key!=peer).ToDictionary(kv=>kv.Key,kv=>kv.Value.Stream.ToArray());
    var oldNotices=Notices(s);
    if(fault)FaultOn();
    byte[][] frames;try{frames=await Call(peer,495,body);}finally{if(fault)FaultOff();}
    var after=Snapshot();var newNotices=Notices(s);
    int attempts=fault?CountAttempt():-1;
    if(other.Any(kv=>!kv.Value.SequenceEqual(sessions[kv.Key].Stream.ToArray())))throw new InvalidOperationException("Other peer got C495 "+name);
    if(effect=="silent"||effect=="save-failure"){
        if(frames.Length!=0||Fingerprint(before)!=Fingerprint(after)||!oldNotices.SequenceEqual(newNotices))
            throw new InvalidOperationException("Source silent C495 "+name);
        if(effect=="save-failure"&&attempts!=1)throw new InvalidOperationException("Real source failed SQL update "+name);
    }else if(effect=="retired"){
        if(frames.Length!=1||frames[0][0]!=1||BitConverter.ToUInt16(frames[0],1)!=495||!frames[0][16..].SequenceEqual(new byte[]{0,20,0})||Fingerprint(before)!=Fingerprint(after))
            throw new InvalidOperationException("Source stale owner outer C495 "+name);
    }else{
        if(frames.Length!=1||frames[0][0]!=0||BitConverter.ToUInt16(frames[0],1)!=426||!frames[0][16..].SequenceEqual(newNotices))
            throw new InvalidOperationException("Source C495 N426 mismatch "+name);
        if(effect=="duplicate"){
            if(Fingerprint(before)!=Fingerprint(after)||!oldNotices.SequenceEqual(newNotices)||fault&&attempts!=0)throw new InvalidOperationException("Duplicate must avoid SQL "+name);
        }else{
            var expected=oldNotices.Skip(1).Append((byte)BitConverter.ToUInt32(body,0)).Distinct().Order().ToArray();
            if(Fingerprint(before)==Fingerprint(after)||newNotices[0]!=expected.Length||!newNotices.Skip(1).SequenceEqual(expected))
                throw new InvalidOperationException("Source actual save C495 "+name);
        }
    }
    if((s.Selected?.Id??0)!=selected||s.Phase!=phase||Current(s)!=onlineCurrent)throw new InvalidOperationException("C495 changed session identity");
    noticeCount++;operations.Add(new{Kind="notice",Name=name,Peer=peer,Body=body,Now=now,Selected=selected,Current=onlineCurrent,Phase=phase,Effect=effect,DbFault=fault,Attempts=attempts,Frames=frames,OldNotices=oldNotices,NewNotices=newNotices,Before=before,After=after});
}
NewPeer("not-bound");await Notice("unbound","not-bound",Id(1),"silent");
await Bind("not-bound","aabbccddee99",false);await Notice("rejected-login","not-bound",Id(1),"silent");
NewPeer("first");await Bind("first","aabbccddee10",true);
await Notice("before-roster","first",Id(1),"silent");await Prelude("first",8,[]);
await Notice("roster","first",Id(1),"silent");
await Prelude("first",4,[0,0],"Town",role.Id);
await Notice("empty","first",[],"silent");
await Notice("short","first",[0,0,0],"silent");
await Notice("long","first",[0,0,0,0,0],"silent");
await Notice("notice-255","first",Id(255),"silent");
await Notice("notice-u32-max","first",Id(uint.MaxValue),"silent");
await Notice("legacy-duplicates-no-write","first",Id(7),"duplicate",true);
await Notice("new-notice-sql-fail","first",Id(1),"save-failure",true);
await Notice("retry-new-after-sql-fail","first",Id(1),"save");
await Notice("zero-lower-bound","first",Id(0),"save");
await Notice("repeat-new","first",Id(0),"duplicate");
await Prelude("first",4,[1,0],"Town",sibling.Id);
await Notice("all-255-valid-count","first",Id(254),"save");
await Notice("duplicate-254","first",Id(254),"duplicate",true);
await Prelude("first",1715,[]);await Prelude("first",36,[38,0,0,0,1,194,1,234,0,5]);
await Prelude("first",35,[194,1,74,1,2,0,0]);await Prelude("first",36,[38,0,0,0,2,44,1,250,0,5]);
await Prelude("first",16,[3,0,0,0,0],"DungeonSelect",sibling.Id);
await Notice("dungeon-select","first",Id(254),"silent");
await Prelude("first",37,[],"Dungeon",sibling.Id);
await Notice("in-dungeon","first",Id(254),"silent");
await Prelude("first",42,[],"Town",sibling.Id);
await Notice("town-return","first",Id(254),"duplicate");
await Prelude("first",7,[]);
await Notice("returned-roster","first",Id(0),"silent");
NewPeer("second");await Bind("second","aabbccddee11",true);await Prelude("second",8,[]);
await Prelude("second",4,[0,0],"Town",role.Id);
await Notice("reselection-persists","second",Id(1),"duplicate");
await Notice("old-unselected-peer","first",Id(2),"silent");
var stale=sessions["second"].Session;
if(!Current(stale)||!online.TryRemove(role.Id,out var detached)||detached!=stale||stale.Selected?.Id!=role.Id)throw new InvalidOperationException("Exact source detached identity");
operations.Add(new{Kind="detach",Peer="second",Selected=role.Id,Now=Now()});
await Notice("retired-selected","second",Id(1),"retired");
NewPeer("third");await Bind("third","aabbccddee12",true);await Prelude("third",8,[]);
await Prelude("third",4,[0,0],"Town",role.Id);
await Notice("old-selected-new-owner","second",Id(3),"retired");
await Notice("current-owner","third",Id(3),"save");
var oldView=sessions["third"].Session.Selected!;
var abaBefore=Snapshot();
if(source.AddInventoryItem(owner,sibling.Id,3037,1).Row==null||!source.RemoveInventoryItem(owner,sibling.Id,3037,1).Ok)throw new InvalidOperationException("Actual source same-value fixed ABA");
var fresh=source.FindCharacter(role.Id)!;
if(oldView.StateJson!=fresh.StateJson||oldView.FixedMaterialRevision==fresh.FixedMaterialRevision)throw new InvalidOperationException("Source same-value fixed hidden token changed");
operations.Add(new{Kind="fixed-aba",Peer="third",Now=Now(),Before=abaBefore,After=Snapshot()});
await Notice("stale-hidden-token-duplicate-no-save","third",Id(3),"duplicate",true);
await Notice("stale-hidden-token-new-no-save","third",Id(5),"silent");
await Prelude("third",7,[]);await Prelude("third",8,[]);await Prelude("third",4,[0,0],"Town",role.Id);
await Notice("fresh-hidden-token-after-reselection","third",Id(5),"save");
NewPeer("foreign");await Bind("foreign","aabbccddee14",true,foreignOwner,"notice-other-password");await Prelude("foreign",8,[]);await Prelude("foreign",4,[0,0],"Town",foreign.Id);
await Notice("foreign-owner-separate-role","foreign",Id(7),"save");
await Notice("foreign-owner-duplicate","foreign",Id(7),"duplicate");
await Notice("original-owner-unaffected","third",Id(7),"duplicate");
var transport=new List<object>();
foreach(var (peer,id) in new[]{("third",3u),("fourth",4u)}){
    if(peer=="fourth"){
        if(!online.TryRemove(role.Id,out _))throw new InvalidOperationException("Source failed writer cleanup fixture");
        operations.Add(new{Kind="detach",Peer="third",Selected=role.Id,Now=Now()});
        NewPeer("fourth");await Bind("fourth","aabbccddee13",true);await Prelude("fourth",8,[]);await Prelude("fourth",4,[0,0],"Town",role.Id);
    }
    var (s,_)=sessions[peer];var before=Snapshot();long now=Now();var old=Notices(s);
    using var faulty=new NoticeFaultStream();s.Stream=faulty;bool thrown=false;
    try{await(Task)dispatch.Invoke(game,[faulty,s,"notice-second-source-fault",(ushort)495,Id(id)])!;}catch(IOException){thrown=true;}
    var after=Snapshot();var updated=Notices(s);
    if(!thrown||!s.TransportFailed||faulty.CanWrite||faulty.Attempts!=1||faulty.ToArray().Length!=0||faulty.Attempted.Length<17||
        faulty.Attempted[0]!=0||BitConverter.ToUInt16(faulty.Attempted,1)!=426||!faulty.Attempted[16..].SequenceEqual(updated)||
        (id==3)!=(Fingerprint(before)==Fingerprint(after)))
       throw new InvalidOperationException("Source C495 send fault after actual duplicate/save "+id);
    transport.Add(new{Peer=peer,Id=id,Now=now,Before=before,After=after,OldNotices=old,NewNotices=updated,Attempted=faulty.Attempted,TransportFailed=true,Attempts=1});
    operations.Add(new{Kind="transport",Peer=peer,Id=id,Now=now,Selected=role.Id});
}
foreach(var (s,stream) in sessions.Values){s.Stream=null;unregister.Invoke(game,[s]);stream.Dispose();}
File.WriteAllBytes(output,JsonSerializer.SerializeToUtf8Bytes(new{Initial=initial,Owner=owner,Role=role.Id,Sibling=sibling.Id,Operations=operations,Transport=transport,Notices=noticeCount}));
Console.WriteLine($"CSHARP_SECOND_NOTICE_SOURCE_PASS notices={noticeCount} transports={transport.Count} operations={operations.Count}");
sealed class NoticeFaultStream:MemoryStream{
    public int Attempts;public byte[] Attempted=Array.Empty<byte>();
    public override ValueTask WriteAsync(ReadOnlyMemory<byte> buffer,CancellationToken token=default){Attempts++;Attempted=buffer.ToArray();throw new IOException("Actual source C495 write failure");}
}
