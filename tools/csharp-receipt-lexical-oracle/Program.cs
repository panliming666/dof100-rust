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
    !check.Database.StartsWith("dnf100_receipt_source_")||check.Database.Length<="dnf100_receipt_source_".Length||
    !check.Database["dnf100_receipt_source_".Length..].All(char.IsAsciiDigit))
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
    
    if(id==escaped.Id)state["mail_receipts"]=new JsonObject{[$"92/{created}/wallet"]=created+100000};
    var stateJson=state.ToJsonString();
    if(id==escaped.Id)stateJson=stateJson.Replace("\"mail_receipts\"","\"mail_\\u0072eceipts\"",StringComparison.Ordinal);
    raw["StateJson"]=stateJson;
    using var q=new MySqlCommand("UPDATE cn100_characters SET snapshot_json=@row WHERE character_id=@id",sql);q.Parameters.AddWithValue("row",raw.ToJsonString());q.Parameters.AddWithValue("id",id);q.ExecuteNonQuery();
}
SeedRole(role.Id);SeedRole(sibling.Id);SeedRole(foreign.Id);SeedRole(escaped.Id);
var world=JsonNode.Parse(Scalar("SELECT globals_json FROM cn100_world WHERE singleton=1"))!.AsObject();
world["AccountFixedMaterials"]??=new JsonObject();
world["AccountFixedMaterials"]![owner]=new JsonObject{["Version"]=1,["Revision"]=1,["Counts"]=new JsonArray(0,0,0,0,10,0,0,0,0,0,0,0)};
using(var q=new MySqlCommand("UPDATE cn100_world SET globals_json=@raw WHERE singleton=1",sql)){q.Parameters.AddWithValue("raw",world.ToJsonString());q.ExecuteNonQuery();}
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
    Letter(92,escaped.Id,foreignOwner,created,expire,gold:100)
);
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
async Task Prelude(string peer,ushort op,byte[] body,string? expectPhase=null,int expectRole=0,bool fault=false){
    long now=Now();if(fault)FaultOn();byte[][] frames;try{frames=await Call(peer,op,body);}finally{if(fault)FaultOff();}var s=sessions[peer].Session;
    if(expectPhase!=null&&s.Phase!=expectPhase||expectRole!=0&&s.Selected?.Id!=expectRole)
        throw new InvalidOperationException("Source actual prelude did not reach "+peer+":"+op+":"+s.Phase);
    operations.Add(new{Kind="prelude",Peer=peer,Now=now,Opcode=op,Body=body,Frames=frames,Phase=s.Phase,Selected=s.Selected?.Id??0,Current=Current(s),DbFault=fault});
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
NewPeer("foreign");await Bind("foreign","aabbccddee14",true,foreignOwner,"notice-other-password");
await Prelude("foreign",8,[]);await Prelude("foreign",4,[1,0],"Town",escaped.Id);
var oldEscaped=source.FindCharacter(escaped.Id)!;
if(oldEscaped.StateJson.Contains("\"mail_receipts\"",StringComparison.Ordinal)||JsonNode.Parse(oldEscaped.StateJson)?["mail_receipts"] is not JsonObject)
    throw new InvalidOperationException("Source real selected zero pool retains escaped receipt");
await Open("escaped-zero-pool-does-not-claim","foreign",[],"read",outside:0,summary:1);
await Open("escaped-repeated-arbitrary-request","foreign",[0,255,1,2],"read",outside:0,summary:1);
if((bool)Mail(Doc(),92)["GoldClaimed"]! ||(bool)Mail(Doc(),92)["Read"]!)throw new InvalidOperationException("Escaped source receipt cannot remove pending mail");
NewPeer("third");await Bind("third","aabbccddee12",true);await Prelude("third",8,[]);await Prelude("third",4,[0,0],"Town",role.Id);
await Open("before-real-grant","third",[],"read",outside:0,summary:1);
void Credit(bool wallet,bool escapedPhysical){
    var before=Snapshot();var row=source.FindCharacter(role.Id)!;
    long oldGold=CharStore.GetGold(row);
    long now=DateTimeOffset.UtcNow.ToUnixTimeSeconds();
    (int Index,long Item,long Count,byte[]? Raw)[] attachments=wallet?[]:[(0,3142L,1L,null)];
    var after=source.ReceiveMail(row,1,created,expire,now,attachments,wallet?900:0,0,out var issue);
    if(after==null||CharStore.GetGold(after)!=oldGold+(wallet?900:0))throw new InvalidOperationException("Actual source grant before independent header update "+issue.Reason);
    var state=JsonNode.Parse(after.StateJson)!;
    string key=$"1/{created}/"+(wallet?"wallet":"0");
    if(state["mail_receipts"]?[key]?.GetValue<long>()!=expire)throw new InvalidOperationException("Actual source atomically recorded receipt");
    if(escapedPhysical){
        var raw=JsonNode.Parse(Scalar("SELECT snapshot_json FROM cn100_characters WHERE character_id="+role.Id))!.AsObject();
        var physical=raw["StateJson"]!.GetValue<string>();
        var encoded=physical.Replace("\"mail_receipts\"","\"mail_\\u0072eceipts\"",StringComparison.Ordinal);
        if(encoded==physical)throw new InvalidOperationException("Canonical source grant receipt absent");
        raw["StateJson"]=encoded;
        using(var q=new MySqlCommand("UPDATE cn100_characters SET snapshot_json=@row WHERE character_id=@id",sql)){q.Parameters.AddWithValue("row",raw.ToJsonString());q.Parameters.AddWithValue("id",role.Id);q.ExecuteNonQuery();}
        var reload=new CharStore(cfg,log,dir);
        var logical=reload.FindCharacter(role.Id)!;
        if(!logical.StateJson.Contains("\"mail_receipts\"",StringComparison.Ordinal))throw new InvalidOperationException("Source positive fixed view must normalize logical receipt");
        var storedAfterReload=JsonNode.Parse(Scalar("SELECT snapshot_json FROM cn100_characters WHERE character_id="+role.Id))!["StateJson"]!.GetValue<string>();
        if(storedAfterReload.Contains("\"mail_receipts\"",StringComparison.Ordinal))throw new InvalidOperationException("Source physical escaped receipt fixture was normalized on disk");
    }
    operations.Add(new{Kind="credit",Peer="third",Selected=role.Id,Now=Now(),Wallet=wallet,EscapedPhysical=escapedPhysical,Before=before,After=Snapshot(),LogicalLiteral=source.FindCharacter(role.Id)!.StateJson.Contains("\"mail_receipts\"",StringComparison.Ordinal)});
}
Credit(true,true);
await Open("positive-source-logical-receipt-failed-header","third",[],"fault",outside:0,summary:1,fault:true);
if((bool)Mail(Doc(),1)["GoldClaimed"]!)throw new InvalidOperationException("Failed header write must retain physical pending wallet");
await Open("positive-logical-receipt-retry-no-second-credit","third",[],"save",outside:0,summary:1);
if(!(bool)Mail(Doc(),1)["GoldClaimed"]! ||(bool)Mail(Doc(),1)["Claimed"]! ||!(bool)Mail(Doc(),1)["Read"]!)throw new InvalidOperationException("Source partial wallet repair");
Credit(false,false);
await Open("actual-item-receipt-finishes-mail","third",[],"save",outside:0,summary:0);
if(!(bool)Mail(Doc(),1)["Claimed"]! ||!(bool)Mail(Doc(),1)["Items"]![0]!["Claimed"]! ||!(bool)Mail(Doc(),1)["GoldClaimed"]!)throw new InvalidOperationException("Source full durable grant repair");
await Open("duplicate-open-no-physical-change","third",[],"read",outside:0,summary:0);
await Prelude("third",7,[]);await Prelude("third",8,[]);await Prelude("third",4,[0,0],"Town",role.Id);
await Open("reselection-retains-header","third",[],"read",outside:0,summary:0);
await Open("other-escaped-owner-still-unclaimed","foreign",[],"read",outside:0,summary:1);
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
Console.WriteLine($"CSHARP_RECEIPT_SOURCE_PASS opens={noticeCount} transports={transports.Count} operations={operations.Count}");
sealed class InboxFaultStream(int failAt):MemoryStream{
    public int Attempts;public byte[] Attempted=Array.Empty<byte>();
    public override ValueTask WriteAsync(ReadOnlyMemory<byte> buffer,CancellationToken token=default){
        if(Attempts++==failAt){Attempted=buffer.ToArray();throw new IOException("Actual source C96 write fault");}
        return base.WriteAsync(buffer,token);
    }
}
