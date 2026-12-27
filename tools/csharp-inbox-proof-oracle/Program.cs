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
    !check.Database.StartsWith("dnf100_inbox_source_")||check.Database.Length<="dnf100_inbox_source_".Length||
    !check.Database["dnf100_inbox_source_".Length..].All(char.IsAsciiDigit))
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
var escaped=seed.CreateCharacter(foreignOwner,"历史凭据词法",0,1,0)!;
using var sql=new MySqlConnection(connection);sql.Open();
string Scalar(string command){using var q=new MySqlCommand(command,sql);return (string)q.ExecuteScalar()!;}
long created=DateTimeOffset.UtcNow.ToUnixTimeSeconds()-100;
void SeedRole(int id){
    var raw=JsonNode.Parse(Scalar("SELECT snapshot_json FROM cn100_characters WHERE character_id="+id))!.AsObject();
    var state=JsonNode.Parse(raw["StateJson"]!.GetValue<string>())!.AsObject();
    raw["Level"]=60;state["level"]=60;state["gold"]=123456;state["tutorial_finished"]=true;
    if(id==role.Id)state["mail_receipts"]=new JsonObject{[$"1/{created}/wallet"]=created+100000,[$"1/{created}/0"]=created+100000,[$"2/{created}/0"]=created+100000,[$"3/{created}/wallet"]=created-1,[$"4/{created-1}/wallet"]=created+100000};
    if(id==sibling.Id)state["mail_receipts"]=new JsonObject{[$"7/{created-1}/wallet"]=created+100000};
    if(id==escaped.Id)state["mail_receipts"]=new JsonObject{[$"92/{created}/wallet"]=created+100000};
    var stateJson=state.ToJsonString();
    if(id==escaped.Id)stateJson=stateJson.Replace("\"mail_receipts\"","\"mail_\\u0072eceipts\"",StringComparison.Ordinal);
    raw["StateJson"]=stateJson;
    using var q=new MySqlCommand("UPDATE cn100_characters SET snapshot_json=@row WHERE character_id=@id",sql);q.Parameters.AddWithValue("row",raw.ToJsonString());q.Parameters.AddWithValue("id",id);q.ExecuteNonQuery();
}
SeedRole(role.Id);SeedRole(sibling.Id);SeedRole(foreign.Id);SeedRole(escaped.Id);
var source=new CharStore(cfg,log,dir);
var account=source.GetAccount(owner);
if(!account.Exists||!CharStore.CheckPassword(password,account.PasswordHash))throw new InvalidOperationException("Source credential verification fixture failed");
JsonObject Letter(ulong id,int roleId,string accountId,long when,long expire,long gold=0,long cera=0,int items=0,bool read=false,bool claimed=false){
    var attachments=new JsonArray();
    for(int i=0;i<items;i++)attachments.Add(new JsonObject{["ItemId"]=3142,["Count"]=i%8+1,["Claimed"]=claimed});
    return new JsonObject{
        ["Id"]=id,["ToCharId"]=roleId,["ToAccount"]=accountId,["CreatedAt"]=when,["ExpiresAt"]=expire,
        ["Sender"]="邮箱展示测试 发件人",["Title"]="验收",["Body"]="原始正文 \u4e2d\u6587 "+id,["Gold"]=gold,["Cera"]=cera,["Items"]=attachments,
        ["Read"]=read,["Claimed"]=claimed,["GoldClaimed"]=claimed,["Saved"]=false};
}
var expire=created+100000;
var mails=new JsonArray(
    Letter(1,role.Id,owner,created,expire,gold:900,items:1),
    Letter(2,role.Id,owner,created,expire,gold:100,items:2),
    Letter(3,role.Id,owner,created,expire,gold:200),
    Letter(4,role.Id,owner,created,expire,cera:60),
    Letter(5,role.Id,"",created-1,expire,gold:50),
    Letter(6,role.Id,foreignOwner,created-1,expire,gold:9999),
    Letter(7,sibling.Id,owner,created-1,expire,gold:40),
    Letter(8,foreign.Id,foreignOwner,created-1,created-1,gold:90),
    Letter(9,role.Id,owner,created-1,created-1,gold:90)
);
var timer=Letter(10,role.Id,owner,created,expire);
timer["FruitBox"]=490008930;timer["Sender"]="卡妮娜";timer["Title"]="在线福利 · 30分钟";mails.Add(timer);
var validProof=Letter(11,role.Id,owner,created,expire,items:1);
validProof["Sender"]="探险迷妹";validProof["Title"]="黄金之沙 神秘之瞳";
validProof["Items"]![0]!["ItemId"]=490009802;validProof["Items"]![0]!["Count"]=1;
validProof["OnlineProof"]=new JsonObject{["MailId"]=11,["Created"]=created,["Character"]=role.Id,["Account"]=owner,["Event"]=2403,["Item"]=490009802,["Quantity"]=1};mails.Add(validProof);
var invalidProof=Letter(12,role.Id,owner,created,expire);
invalidProof["Sender"]="卡妮娜";invalidProof["Title"]="在线福利 · 30分钟";
invalidProof["OnlineProof"]=new JsonObject{["MailId"]=999,["Created"]=created,["Character"]=role.Id,["Account"]=owner,["Event"]=2347,["Item"]=490008930,["Quantity"]=1};mails.Add(invalidProof);
for(ulong k=20;k<75;k++)mails.Add(Letter(k,role.Id,owner,created-(long)k,expire,gold:k<23?100:0,read:k%2==0));
mails.Add(Letter(80,sibling.Id,owner,created+1,expire,items:250));
mails.Add(Letter(81,sibling.Id,owner,created,expire,items:5));
mails.Add(Letter(82,sibling.Id,owner,created-2,expire,items:1));
mails.Add(Letter(90,foreign.Id,foreignOwner,created+1,expire,items:256));
mails.Add(Letter(91,foreign.Id,foreignOwner,created,expire,items:1));
mails.Add(Letter(92,escaped.Id,foreignOwner,created,expire,gold:100));
var wireDoc=new JsonObject{["NextId"]=100,["Mails"]=mails,["BotGoldPool"]=5000000000L};
var auctionType=typeof(GameServer).GetNestedType("AuctionState",BindingFlags.NonPublic)!;
var typed=JsonSerializer.Deserialize(wireDoc.ToJsonString(),auctionType)!;
if(source.ReadNativeDocument("auction-mailbox")!=null)throw new InvalidOperationException("Fresh inbox document required");
source.SaveNativeDocument("auction-mailbox",JsonSerializer.SerializeToUtf8Bytes(typed,auctionType));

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
int noticeCount=0,selectionAlarmCount=0,selectionFaultCount=0,selectionSaveCount=0;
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
async Task Prelude(string peer,ushort op,byte[] body,string? expectPhase=null,int expectRole=0,bool fault=false){
    long now=Now();var mailboxBefore=op==4?Doc():null;long mailboxRevisionBefore=op==4?DocumentRev():-1;
    if(fault)FaultOn();byte[][] frames;try{frames=await Call(peer,op,body);}finally{if(fault)FaultOff();}var s=sessions[peer].Session;
    var mailboxAfter=op==4?Doc():null;long mailboxRevisionAfter=op==4?DocumentRev():-1;
    int attempts=fault?Attempts():-1;byte[][] mailboxAlarm=[];
    if(op==4){
        int index=Array.FindIndex(frames,f=>f[0]==0&&BitConverter.ToUInt16(f,1)==99);
        if(index<0)throw new InvalidOperationException("Source actual C4 SelectMailboxAlarm missing N99");
        mailboxAlarm=frames.Skip(index).Take(1+frames.Skip(index+1).TakeWhile(f=>f[0]==0&&BitConverter.ToUInt16(f,1)==488).Count()).ToArray();
        selectionAlarmCount++;
        if(mailboxRevisionAfter>mailboxRevisionBefore){
            selectionSaveCount++;
            if(mailboxRevisionAfter!=mailboxRevisionBefore+1||mailboxAlarm.Length!=2)throw new InvalidOperationException("Source C4 successful mailbox repair commit before N99+single notice");
        }
        if(fault){
            selectionFaultCount++;
            if(attempts!=1||mailboxRevisionBefore!=mailboxRevisionAfter||mailboxBefore!.ToJsonString()!=mailboxAfter!.ToJsonString()||mailboxAlarm.Length!=3)
                throw new InvalidOperationException("Source C4 mailbox repair failed after prior prefix then N99+feedback");
        }
    }
    if(expectPhase!=null&&s.Phase!=expectPhase||expectRole!=0&&s.Selected?.Id!=expectRole)
        throw new InvalidOperationException("Source actual prelude did not reach "+peer+":"+op+":"+s.Phase);
    operations.Add(new{Kind="prelude",Peer=peer,Now=now,Opcode=op,Body=body,Frames=frames,Phase=s.Phase,Selected=s.Selected?.Id??0,Current=Current(s),DbFault=fault,Attempts=attempts,MailboxBefore=mailboxBefore,MailboxAfter=mailboxAfter,MailboxRevisionBefore=mailboxRevisionBefore,MailboxRevisionAfter=mailboxRevisionAfter,MailboxAlarm=mailboxAlarm});
}
void FaultOn(){using(var q=new MySqlCommand("UPDATE notice_write_probe SET n=0",sql))q.ExecuteNonQuery();using(var q=new MySqlCommand("CREATE TRIGGER inbox_write_fault BEFORE UPDATE ON cn100_documents FOR EACH ROW BEGIN IF OLD.document_key='auction-mailbox' THEN UPDATE notice_write_probe SET n=n+1; SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='C96 document save failure'; END IF; END",sql))q.ExecuteNonQuery();}
void FaultOff(){using var q=new MySqlCommand("DROP TRIGGER inbox_write_fault",sql);q.ExecuteNonQuery();}
int Attempts(){using var q=new MySqlCommand("SELECT n FROM notice_write_probe",sql);return Convert.ToInt32(q.ExecuteScalar());}
long DocumentRev(){using var q=new MySqlCommand("SELECT revision FROM cn100_documents WHERE document_key='auction-mailbox'",sql);return Convert.ToInt64(q.ExecuteScalar());}
JsonNode Doc()=>JsonNode.Parse(Scalar("SELECT payload FROM cn100_documents WHERE document_key='auction-mailbox'"))!;
JsonNode Mail(JsonNode doc,ulong id)=>doc["Mails"]!.AsArray().Single(m=>m!["Id"]!.GetValue<ulong>()==id)!;
int Count(JsonNode doc)=>doc["Mails"]!.AsArray().Count;
int SummaryCount(byte[][] frames)=>frames.Single(f=>f[0]==0&&BitConverter.ToUInt16(f,1)==97)[16];
int Outside(byte[][] frames)=>BitConverter.ToUInt16(frames.Single(f=>f[0]==1&&BitConverter.ToUInt16(f,1)==96),17);
long SourceTime(byte[][] frames,long before,long after){
    var page=frames.FirstOrDefault(f=>f[0]==0&&BitConverter.ToUInt16(f,1)==97);
    if(page==null||page[16]==0)return before;
    // This fixture gives every live mail the same expiry.
    int offset=18+8+4;int len=checked((int)BitConverter.ToUInt32(page,offset));offset+=4+len+4+4+16+153;
    long second=expire-BitConverter.ToUInt32(page,offset);
    if(second<before||second>after)throw new InvalidOperationException("Source C96 clock out of range");
    return second;
}
async Task Open(string name,string peer,byte[] body,string effect,int outside=-1,int summary=-1,bool fault=false){
    var s=sessions[peer].Session;var before=Snapshot();var old=Doc();long revision=DocumentRev(),now=Now();
    int selected=s.Selected?.Id??0;bool currentOwner=Current(s);string phase=s.Phase;
    var other=sessions.Where(kv=>kv.Key!=peer).ToDictionary(kv=>kv.Key,kv=>kv.Value.Stream.ToArray());
    if(fault)FaultOn();
    byte[][] frames;try{frames=await Call(peer,96,body);}finally{if(fault)FaultOff();}
    long observed=SourceTime(frames,now/1000,Now()/1000);
    var after=Snapshot();var doc=Doc();int attempts=fault?Attempts():-1;
    if(effect=="denied"){
        if(frames.Length!=1||frames[0][0]!=1||BitConverter.ToUInt16(frames[0],1)!=96||!frames[0][16..].SequenceEqual(new byte[]{0,20,0})||Fingerprint(before)!=Fingerprint(after))throw new InvalidOperationException("Source C96 denial "+name);
    }else{
        if(frames.Length<3||frames[0][0]!=1||BitConverter.ToUInt16(frames[0],1)!=96||frames[0][16]!=1||
            frames[1][0]!=0||BitConverter.ToUInt16(frames[1],1)!=97||frames[2][0]!=0||BitConverter.ToUInt16(frames[2],1)!=99)throw new InvalidOperationException("Source C96 original frame order "+name);
        if(outside>=0&&Outside(frames)!=outside||summary>=0&&SummaryCount(frames)!=summary)throw new InvalidOperationException($"Source C96 page boundary {name} outside={Outside(frames)} summary={SummaryCount(frames)}");
        if(effect=="save"){
            if(DocumentRev()!=revision+1)throw new InvalidOperationException("Source real header save "+name);
        }else if(Fingerprint(before)!=Fingerprint(after))throw new InvalidOperationException("Source no physical mutation "+name);
        if(fault&&attempts!=1)throw new InvalidOperationException("Source C96 real document fault "+name);
    }
    if(other.Any(kv=>!kv.Value.SequenceEqual(sessions[kv.Key].Stream.ToArray())))throw new InvalidOperationException("C96 other peer notification "+name);
    if((s.Selected?.Id??0)!=selected||Current(s)!=currentOwner||s.Phase!=phase)throw new InvalidOperationException("C96 changed session");
    noticeCount++;operations.Add(new{Kind="open",Name=name,Peer=peer,Body=body,Now=observed*1000,Selected=selected,Current=currentOwner,Phase=phase,Effect=effect,DbFault=fault,Attempts=attempts,Frames=frames,Before=before,After=after});
}
NewPeer("not-bound");await Open("unauth","not-bound",[],"denied");
await Bind("not-bound","aabbccddee99",false);await Open("rejected-auth","not-bound",[1,2,3],"denied");
NewPeer("first");await Bind("first","aabbccddee10",true);await Open("bound-before-roster","first",[],"denied");
await Prelude("first",8,[]);await Open("roster","first",[],"denied");
await Prelude("first",4,[0,0],"Town",role.Id,fault:true);
await Open("receipt-repair-expiry-write-fault","first",[],"fault",outside:13,summary:9,fault:true);
await Open("same-runtime-retry-saves-once","first",[],"save",outside:13,summary:9);
var repaired=Doc();
if((bool)Mail(repaired,1)["Claimed"]! !=true||(bool)Mail(repaired,1)["Read"]! !=true||(bool)Mail(repaired,1)["GoldClaimed"]! !=true||
    (bool)Mail(repaired,2)["Claimed"]! ||(bool)Mail(repaired,2)["GoldClaimed"]!||!(bool)Mail(repaired,2)["Items"]![0]!["Claimed"]!||
    (bool)Mail(repaired,2)["Items"]![1]!["Claimed"]!||(bool)Mail(repaired,3)["GoldClaimed"]!||(bool)Mail(repaired,4)["GoldClaimed"]!||
    Mail(repaired,10)["Items"]!.AsArray().Count!=1||Mail(repaired,11)["Items"]![0]!["RawItem"]==null||Mail(repaired,12)["Items"]!.AsArray().Count!=0||
    repaired["Mails"]!.AsArray().Any(m=>m!["Id"]!.GetValue<ulong>() is 8 or 9)||Count(repaired)!=mails.Count-2)
    throw new InvalidOperationException("Source C96 receipt/legacy proof/expiry preservation");
await Open("arbitrary-body-same-page","first",[0,255,1,2],"read",outside:13,summary:9);
await Open("repeat-empty","first",[],"read",outside:13,summary:9);
await Prelude("first",4,[1,0],"Town",sibling.Id);
if(!(bool)Mail(Doc(),7)["GoldClaimed"]! || !(bool)Mail(Doc(),7)["Read"]!)throw new InvalidOperationException("Source C4 successful independent sibling receipt repair");
await Open("exact-255-summary-limit","first",[],"read",outside:2,summary:255);
await Prelude("first",1715,[]);await Prelude("first",36,[38,0,0,0,1,194,1,234,0,5]);
await Prelude("first",35,[194,1,74,1,2,0,0]);await Prelude("first",36,[38,0,0,0,2,44,1,250,0,5]);
await Prelude("first",16,[3,0,0,0,0],"DungeonSelect",sibling.Id);
await Open("dungeon-select-still-current","first",[1],"read",outside:2,summary:255);
await Prelude("first",37,[],"Dungeon",sibling.Id);
await Open("dungeon-still-current","first",[],"read",outside:2,summary:255);
await Prelude("first",42,[],"Town",sibling.Id);
await Open("returned-town","first",[],"read",outside:2,summary:255);
await Prelude("first",7,[]);await Open("returned-roster","first",[],"denied");
NewPeer("foreign");await Bind("foreign","aabbccddee14",true,foreignOwner,"notice-other-password");
await Prelude("foreign",8,[]);await Prelude("foreign",4,[0,0],"Town",foreign.Id);
await Open("single-letter-over-255","foreign",[],"read",outside:1,summary:255);
await Prelude("foreign",4,[1,0],"Town",escaped.Id);
var lexical=source.FindCharacter(escaped.Id)!.StateJson.Contains("\"mail_receipts\"",StringComparison.Ordinal);
var priorLexicalClaim=(bool)Mail(Doc(),92)["GoldClaimed"]!;
await Open("escaped-receipt-source-lexical-boundary","foreign",[],lexical&&!priorLexicalClaim?"save":"read",outside:0,summary:lexical||priorLexicalClaim?0:1);
if((bool)Mail(Doc(),92)["GoldClaimed"]! != (lexical||priorLexicalClaim))throw new InvalidOperationException("Original source lexical receipt guard");
Console.WriteLine($"CSHARP_INBOX_LEXICAL_RECEIPT observed_literal={lexical} prior_header_claimed={priorLexicalClaim}");
NewPeer("second");await Bind("second","aabbccddee11",true);await Prelude("second",8,[]);await Prelude("second",4,[0,0],"Town",role.Id);
await Open("reselect-persists-repaired","second",[],"read",outside:13,summary:9);
var stale=sessions["second"].Session;
if(!Current(stale)||!online.TryRemove(role.Id,out var detached)||detached!=stale)throw new InvalidOperationException("Exact source retired fixture");
operations.Add(new{Kind="detach",Peer="second",Selected=role.Id,Now=Now()});
await Open("retired-selected","second",[],"denied");
NewPeer("third");await Bind("third","aabbccddee12",true);await Prelude("third",8,[]);await Prelude("third",4,[0,0],"Town",role.Id);
await Open("retired-selected-new-owner","second",[],"denied");
await Open("current-owner-after-replacement","third",[],"read",outside:13,summary:9);
var transports=new List<object>();
for(int failAt=0;failAt<3;failAt++){
    string peer=failAt==0?"third":"failure-"+failAt;
    if(failAt>0){
        var previous=failAt==1?"third":"failure-"+(failAt-1);
        online.TryRemove(role.Id,out _);
        operations.Add(new{Kind="detach",Peer=previous,Selected=role.Id,Now=Now()});
        NewPeer(peer);await Bind(peer,"aabbccddee2"+failAt,true);await Prelude(peer,8,[]);await Prelude(peer,4,[0,0],"Town",role.Id);
    }
    var (s,_) = sessions[peer];var before=Snapshot();long now=Now();
    using var fault=new InboxFaultStream(failAt);s.Stream=fault;
    bool threw=false;try{await(Task)dispatch.Invoke(game,[fault,s,"inbox-fault-source",(ushort)96,Array.Empty<byte>()])!;}catch(IOException){threw=true;}
    var after=Snapshot();
    if(!threw||!s.TransportFailed||fault.Attempts!=failAt+1||fault.CanWrite||Fingerprint(before)!=Fingerprint(after))throw new InvalidOperationException("Actual C96 source send fault "+failAt);
    var prefix=await ReadFrames(fault.ToArray());
    var expectedKeys=new ushort[]{96,97,99};
    if(prefix.Length!=failAt||prefix.Where((f,i)=>BitConverter.ToUInt16(f,1)!=expectedKeys[i]).Any()||BitConverter.ToUInt16(fault.Attempted,1)!=expectedKeys[failAt])throw new InvalidOperationException("Exact source failure prefix "+failAt);
    long observed=SourceTime(prefix.Append(fault.Attempted).ToArray(),now/1000,Now()/1000);
    transports.Add(new{Peer=peer,FailAt=failAt,Now=observed*1000,Prefix=prefix,Attempted=fault.Attempted,Before=before,After=after});
    operations.Add(new{Kind="transport",Peer=peer,FailAt=failAt,Selected=role.Id,Now=observed*1000});
}
foreach(var (s,stream) in sessions.Values){s.Stream=null;unregister.Invoke(game,[s]);stream.Dispose();}
File.WriteAllBytes(output,JsonSerializer.SerializeToUtf8Bytes(new{Initial=initial,Owner=owner,Role=role.Id,Sibling=sibling.Id,Foreign=foreign.Id,Escaped=escaped.Id,Operations=operations,Notices=noticeCount,Transport=transports}));
Console.WriteLine($"CSHARP_C4_MAILBOX_STAGE_PASS selections={selectionAlarmCount} faults={selectionFaultCount} saves={selectionSaveCount}");
Console.WriteLine($"CSHARP_INBOX_SOURCE_PASS opens={noticeCount} transports={transports.Count} operations={operations.Count}");
sealed class InboxFaultStream(int failAt):MemoryStream{
    public int Attempts;public byte[] Attempted=Array.Empty<byte>();
    public override ValueTask WriteAsync(ReadOnlyMemory<byte> buffer,CancellationToken token=default){
        if(Attempts++==failAt){Attempted=buffer.ToArray();throw new IOException("Actual source C96 write fault");}
        return base.WriteAsync(buffer,token);
    }
}
