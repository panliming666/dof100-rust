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
if(options.Server!="127.0.0.1"||options.Port!=33360||options.UserID!="cn100_audit"||string.IsNullOrEmpty(options.Password)||!Regex.IsMatch(options.Database,"^dnf100_mail_silent_source_[0-9]+$"))throw new InvalidDataException("Dedicated mailbox state loopback fixture required");
string output=Path.GetFullPath(args[0]),dir=Path.GetDirectoryName(output)!;
Directory.CreateDirectory(dir);

var cfg=new AppConfig();CharStore.InitializeMySql(cfg);
var log=new FileLog(Path.Combine(dir,"mail-silent-source-log"));
string root=Path.Combine(dir,"mail-silent-source-world");var store=new CharStore(cfg,log,root);
const BindingFlags Hidden=BindingFlags.NonPublic|BindingFlags.Instance;
const string owner="state_owner",foreignOwner="state_foreign";
if(!store.CreateAccount(owner,"mail-silent-only")||!store.CreateAccount(foreignOwner,"mail-silent-only"))throw new InvalidDataException("Fresh accounts");
var role=store.CreateCharacter(owner,"邮件状态一",0,0,0)!;
var sibling=store.CreateCharacter(owner,"邮件状态二",0,1,0)!;
var foreign=store.CreateCharacter(foreignOwner,"独立邮件状态",0,0,0)!;
var commit=typeof(CharStore).GetMethod("CommitCharacterState",Hidden,null,[typeof(CharRow),typeof(string),typeof(int)],null)!;
foreach(var r in new[]{role,sibling,foreign}){
    var state=JsonNode.Parse(r.StateJson)!.AsObject();
    state["tutorial_finished"]=true;state["accepted_quests"]=new JsonArray();state["completed_quests"]=new JsonArray();state["inventory"]=new JsonArray();
    state["level"]=60;state["exp"]=CharStore.TotalExpForLevel(60);state["gold"]=123456;state["cera"]=0;
    if(commit.Invoke(store,[store.FindCharacter(r.Id),state.ToJsonString(),60])==null)throw new InvalidDataException("Source role setup");
}
if(store.AddInventoryItem(owner,role.Id,3037,10).Row==null)throw new InvalidDataException("Source positive fixed pool setup");
long created=DateTimeOffset.UtcNow.ToUnixTimeSeconds()-100,expiry=created+100000;
JsonObject Mail(ulong id,int to,string account,long gold=0,long cera=0,int item=0,bool claimed=false,bool goldClaimed=false,bool attachmentClaimed=false,bool expired=false){
    var attachments=new JsonArray();
    if(item>0)attachments.Add(new JsonObject{["RawItem"]=null,["Transfer"]=null,["ItemId"]=item,["Count"]=2,["Claimed"]=attachmentClaimed||claimed});
    return new JsonObject{["Id"]=id,["ToCharId"]=to,["ToAccount"]=account,["Sender"]="原邮件状态测试",["Title"]="状态编辑",["Body"]="真实邮件正文 "+id,["Gold"]=gold,["Cera"]=cera,["Items"]=attachments,["CreatedAt"]=expired?created-30*86400L-1:created,["ExpiresAt"]=expired?created-1:expiry,["Read"]=false,["Claimed"]=claimed,["GoldClaimed"]=goldClaimed||claimed,["Saved"]=false};
}
var mails=new JsonArray(
    Mail(1,role.Id,owner),Mail(2,role.Id,owner,gold:100),Mail(3,role.Id,owner,cera:20),Mail(4,role.Id,owner,item:3142),
    Mail(5,role.Id,owner,gold:50,item:3142,claimed:true),Mail(6,role.Id,owner,gold:50,goldClaimed:true),
    Mail(7,role.Id,owner,item:3142,attachmentClaimed:true),Mail(8,role.Id,""),Mail(9,role.Id,foreignOwner),
    Mail(10,role.Id,owner,expired:true),Mail(11,sibling.Id,owner),Mail(12,foreign.Id,foreignOwner),Mail(14,role.Id,owner),Mail(15,role.Id,owner));
for(ulong k=20;k<120;k++)mails.Add(Mail(k,role.Id,owner));
var auctionType=typeof(GameServer).GetNestedType("AuctionState",BindingFlags.NonPublic)!;
var sourceDocument=new JsonObject{["NextId"]=120,["Mails"]=mails,["BotGoldPool"]=5000000000L};
store.ReadNativeDocument("auction-mailbox");store.SaveNativeDocument("auction-mailbox",JsonSerializer.SerializeToUtf8Bytes(JsonSerializer.Deserialize(sourceDocument.ToJsonString(),auctionType),auctionType));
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
var pending=new AuthPending();var auth=new AuthHttpHost(store,log,pending);using var stop=new CancellationTokenSource();var authLoop=auth.RunAsync(stop.Token);
var listener=new TcpListener(IPAddress.Loopback,0);listener.Start();var game=new GameServer(cfg,store,log,pending);var gameLoop=game.RunAsync(listener,stop.Token);
var operations=new List<object>();int peerIndex=0,cases=0;
static ushort Opcode(byte[] f)=>BinaryPrimitives.ReadUInt16LittleEndian(f.AsSpan(1));
JsonNode Doc(Physical p)=>JsonNode.Parse(p.Documents.Single(d=>d.Key=="auction-mailbox").Raw)!;
JsonNode? Find(Physical p,ulong id)=>Doc(p)["Mails"]!.AsArray().FirstOrDefault(m=>m!["Id"]!.GetValue<ulong>()==id);
long Revision(Physical p)=>p.Documents.Single(d=>d.Key=="auction-mailbox").Revision;
void Sql(string statement){using var conn=new MySqlConnection(connection);conn.Open();using var cmd=new MySqlCommand(statement,conn);cmd.ExecuteNonQuery();}
long Now()=>DateTimeOffset.UtcNow.ToUnixTimeMilliseconds();
byte[] StateBody(ushort state,params ulong[] ids){return BitConverter.GetBytes((uint)ids.Length).Concat(ids.SelectMany(id=>BitConverter.GetBytes(id))).Concat(BitConverter.GetBytes(state)).ToArray();}
async Task<NativeClient> Open(string account,string label){
    string mac="aabbccddee"+(++peerIndex+10).ToString("x2");
    byte[] loginBody=JsonSerializer.SerializeToUtf8Bytes(new{account,password="mail-silent-only",mac});
    using(var http=new TcpClient()){
        await http.ConnectAsync(IPAddress.Loopback,AuthHttpHost.Port);using var stream=http.GetStream();using var timeout=new CancellationTokenSource(TimeSpan.FromSeconds(20));
        await stream.WriteAsync(Encoding.ASCII.GetBytes($"POST /auth/login HTTP/1.1\r\nHost: localhost\r\nContent-Length: {loginBody.Length}\r\nConnection: close\r\n\r\n"),timeout.Token);await stream.WriteAsync(loginBody,timeout.Token);
        using var memory=new MemoryStream();await stream.CopyToAsync(memory,timeout.Token);
        if(!Encoding.UTF8.GetString(memory.ToArray()).StartsWith("HTTP/1.1 200 "))throw new InvalidDataException("Source actual HTTP auth");
    }
    var c=new NativeClient();await c.Client.ConnectAsync((IPEndPoint)listener.LocalEndpoint);
    using var token=new CancellationTokenSource(TimeSpan.FromSeconds(20));var welcome=await c.Read(token.Token);
    if(welcome[0]!=1||Opcode(welcome)!=1)throw new InvalidDataException("Source welcome");
    operations.Add(new{Kind="connect",Peer=label,Now=Now()});
    var report=new byte[8].Concat(Encoding.ASCII.GetBytes(mac)).ToArray();await c.Send(585,report,token.Token);
    operations.Add(new{Kind="bind",Peer=label,Now=Now(),LoginBody=loginBody,Body=report});
    var mid=new List<byte>();Wire.PutU32(mid,(uint)account.Length);mid.AddRange(Encoding.ASCII.GetBytes(account));mid.Add(0);Wire.PutU32(mid,0);mid.Add(0);Wire.PutU32(mid,0);Wire.PutU32(mid,512);mid.AddRange(new byte[512+12+2]);
    var login=await c.Exchange(1,mid.ToArray());if(!login.Any(f=>f[0]==1&&Opcode(f)==1&&f[16]==1))throw new InvalidDataException("Source C1 login");
    operations.Add(new{Kind="prelude",Peer=label,Now=Now(),Opcode=(ushort)1,Body=mid.ToArray(),Frames=login});
    var roster=await c.Exchange(8,[]);if(!roster.Any(f=>Opcode(f)==2))throw new InvalidDataException("Source C8 roster");
    operations.Add(new{Kind="prelude",Peer=label,Now=Now(),Opcode=(ushort)8,Body=Array.Empty<byte>(),Frames=roster});
    return c;
}
async Task Select(NativeClient c,int slot,string label){
    var body=BitConverter.GetBytes((ushort)slot);var frames=await c.Exchange(4,body);
    if(!frames.Any(f=>f[0]==1&&Opcode(f)==4&&f[16]==1))throw new InvalidDataException("Source real C4");
    operations.Add(new{Kind="prelude",Peer=label,Now=Now(),Opcode=(ushort)4,Body=body,Frames=frames});
}
async Task Release(NativeClient c,string label){
    var frames=await c.Exchange(7,[]);
    operations.Add(new{Kind="prelude",Peer=label,Now=Now(),Opcode=(ushort)7,Body=Array.Empty<byte>(),Frames=frames});
}
async Task Prelude(NativeClient c,string label,ushort op,byte[] body,bool success=false){
    var frames=await c.Exchange(op,body);
    if(success&&!frames.Any(f=>f[0]==1&&Opcode(f)==op&&f[16]==1))throw new InvalidDataException("Source real phase prelude "+op);
    operations.Add(new{Kind="prelude",Peer=label,Now=Now(),Opcode=op,Body=body,Frames=frames});
}
long ExactTime(byte[][] frames,long start,long end){
    var page=frames.FirstOrDefault(f=>f[0]==0&&Opcode(f)==97);
    if(page==null||page[16]==0)return start;
    int at=18+8+4;at+=4+checked((int)BitConverter.ToUInt32(page,at))+4+4+16+153;
    long now=expiry-BitConverter.ToUInt32(page,at);
    if(now<start||now>end)throw new InvalidDataException("Source exact mailbox clock");
    return now;
}
Sql("CREATE TABLE state_write_probe(n BIGINT NOT NULL) ENGINE=MyISAM");Sql("INSERT INTO state_write_probe VALUES(0)");
int Attempts(){using var conn=new MySqlConnection(connection);conn.Open();using var cmd=new MySqlCommand("SELECT n FROM state_write_probe",conn);return Convert.ToInt32(cmd.ExecuteScalar());}
async Task Check(NativeClient c,string label,int selected,string name,byte[] body,ushort state,ulong[]? applied,int delta,int faultAttempts=-1){
    var before=Capture();long start=Now()/1000;
    bool fault=faultAttempts>=0;
    if(fault){Sql("UPDATE state_write_probe SET n=0");Sql("CREATE TRIGGER actual_state_fault BEFORE UPDATE ON cn100_documents FOR EACH ROW BEGIN IF NEW.document_key='auction-mailbox' THEN UPDATE state_write_probe SET n=n+1; SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='actual C134 header failure'; END IF; END");}
    byte[][] frames;try{frames=await c.Exchange(134,body);}finally{if(fault)Sql("DROP TRIGGER actual_state_fault");}
    var after=Capture();long now=ExactTime(frames,start,Now()/1000);int attempts=fault?Attempts():-1;
    if(attempts!=faultAttempts)throw new InvalidDataException("Source actual C134 SQL save attempts "+name);
    if(applied==null){
        if(frames.Length!=1||frames[0][0]!=1||Opcode(frames[0])!=134||!frames[0][16..].SequenceEqual(new byte[]{0,20,0}))throw new InvalidDataException("Source C134 reject "+name);
    }else{
        if(frames.Length<3||frames[0][0]!=1||Opcode(frames[0])!=134||frames[1][0]!=0||Opcode(frames[1])!=97||frames[2][0]!=0||Opcode(frames[2])!=99)throw new InvalidDataException("Source C134 exact ACK/list/alarm order");
        var ack=new List<byte>{1};ack.AddRange(BitConverter.GetBytes((uint)applied.Length));
        foreach(var id in applied){ack.AddRange(BitConverter.GetBytes(id));ack.AddRange(BitConverter.GetBytes(state));}
        if(!frames[0][16..].SequenceEqual(ack))throw new InvalidDataException("Source C134 expected applied records "+name);
    }
    if(Revision(after)-Revision(before)!=delta||before.Revision!=after.Revision||before.Globals!=after.Globals||!before.Accounts.SequenceEqual(after.Accounts)||!before.Characters.SequenceEqual(after.Characters))
        throw new InvalidDataException("Source C134 header-only actual physical changes "+name);
    if(delta==0&&!before.Documents.SequenceEqual(after.Documents))throw new InvalidDataException("No source document write "+name);
    operations.Add(new{Kind="state",Peer=label,Selected=selected,Name=name,Body=body,Now=now*1000,Before=before,After=after,Frames=frames,State=state,Applied=applied,Attempts=attempts});
    cases++;
}
void Credit(ulong mailId,bool wallet){
    var before=Capture();var prior=store.FindCharacter(role.Id)!;long now=DateTimeOffset.UtcNow.ToUnixTimeSeconds();
    (int Index,long Item,long Count,byte[]? Raw)[] attachments=wallet?[]:[(0,3142L,2L,null)];
    var credited=store.ReceiveMail(prior,mailId,created,expiry,now,attachments,wallet?100:0,0,out var issue);
    if(credited==null||CharStore.GetGold(credited)!=CharStore.GetGold(prior)+(wallet?100:0))throw new InvalidDataException("Actual source independent durable receipt "+issue.Reason);
    var after=Capture();
    if(!before.Documents.SequenceEqual(after.Documents)||after.Revision!=before.Revision+1)throw new InvalidDataException("Source receipt transaction independent of headers");
    operations.Add(new{Kind="credit",Peer="owner",Selected=role.Id,Now=Now(),Before=before,After=after,Wallet=wallet});
}
try{
    using(var c=await Open(owner,"owner")){
        await Check(c,"owner",0,"unselected",StateBody(2,1),2,null,0);
        await Select(c,0,"owner");int id=role.Id;
        await Check(c,"owner",id,"empty",[],2,null,0);
        await Check(c,"owner",id,"zero-count",StateBody(2),2,null,0);
        await Check(c,"owner",id,"count101",StateBody(2,Enumerable.Range(20,101).Select(i=>(ulong)i).ToArray()),2,null,0);
        await Check(c,"owner",id,"bad-state",StateBody(1,1),1,null,0);
        await Check(c,"owner",id,"wrong-length-truncated",StateBody(2,1)[..^1],2,null,0);
        await Check(c,"owner",id,"wrong-length-trailing",StateBody(2,1).Concat(new byte[]{0}).ToArray(),2,null,0);
        await Check(c,"owner",id,"read-duplicate-legacy-empty-foreign-expired",StateBody(2,1,1,2,8,9,10,11,12,999),2,[1,2,8],1);
        await Check(c,"owner",id,"save-header-claimed/unclaimed",StateBody(3,1,3,4,5,6,7,8,9,10,11,12),3,[1,3,4,5,6,7,8],1);
        await Check(c,"owner",id,"read-already-read-still-original-save",StateBody(2,1,2,8),2,[1,2,8],1);
        await Check(c,"owner",id,"delete-only-empty-or-claimed",StateBody(0,1,2,3,4,5,6,7,8,9,10,11,12),0,[1,5,8],1);
        await Check(c,"owner",id,"deleted-repeat-no-write",StateBody(0,1,5,8),0,[],0);
        if(Find(Capture(),2)==null||Find(Capture(),3)==null||Find(Capture(),4)==null||Find(Capture(),6)==null||Find(Capture(),7)==null||Find(Capture(),10)==null)throw new InvalidDataException("Source pending/expired mail kept");
        var ids=Enumerable.Range(20,100).Select(i=>(ulong)i).ToArray();
        await Check(c,"owner",id,"exact-100-save",StateBody(3,ids),3,ids,1);
        await Check(c,"owner",id,"exact-100-save-repeat",StateBody(3,ids),3,ids,1);
        await Check(c,"owner",id,"exact-100-read",StateBody(2,ids),2,ids,1);
        await Check(c,"owner",id,"exact-100-delete",StateBody(0,ids),0,ids,1);
        await Check(c,"owner",id,"single-header-sql-fault",StateBody(2,3),2,[],0,faultAttempts:1);
        await Check(c,"owner",id,"single-header-retry",StateBody(2,3),2,[3],1);
        Credit(2,true);
        await Check(c,"owner",id,"receipt-align-and-edit-double-header-fault",StateBody(3,2,3),3,[],0,faultAttempts:2);
        if(Find(Capture(),2)!["Claimed"]!.GetValue<bool>())throw new InvalidDataException("Failed source headers physical retained");
        await Check(c,"owner",id,"same-runtime-retry-receipt-and-edit",StateBody(3,2,3),3,[2,3],1);
        if(!Find(Capture(),2)!["Claimed"]!.GetValue<bool>()||!Find(Capture(),2)!["GoldClaimed"]!.GetValue<bool>())throw new InvalidDataException("Original durable receipt applied");
        await Check(c,"owner",id,"delete-fully-claimed-after-real-receipt",StateBody(0,2),0,[2],1);
        Credit(4,false);
        await Check(c,"owner",id,"actual-item-receipt-align-with-read",StateBody(2,4),2,[4],1);
        await Check(c,"owner",id,"delete-fully-claimed-attachment",StateBody(0,4),0,[4],1);
        // C134 intentionally does not adopt the source external grant row.
        // Re-enter to use the original fresh角色 before the dungeon phase.
        await Release(c,"owner");await Select(c,0,"owner");
        await Prelude(c,"owner",1715,[]);await Prelude(c,"owner",36,[38,0,0,0,1,194,1,234,0,5]);await Prelude(c,"owner",35,[194,1,74,1,2,0,0]);await Prelude(c,"owner",36,[38,0,0,0,2,44,1,250,0,5]);await Prelude(c,"owner",16,[3,0,0,0,0],true);
        await Check(c,"owner",id,"dungeon-select-still-current-read",StateBody(2,15),2,[15],1);
        await Prelude(c,"owner",37,[],true);
        await Check(c,"owner",id,"dungeon-still-current-save",StateBody(3,15),3,[15],1);
        await Prelude(c,"owner",42,[],true);
        await Check(c,"owner",id,"returned-town-delete",StateBody(0,15),0,[15],1);
        await Release(c,"owner");await Select(c,1,"owner");
        await Check(c,"owner",sibling.Id,"sibling-own-state-not-other-role",StateBody(2,11,3),2,[11],1);
        await Release(c,"owner");
    }
    using(var c=await Open(foreignOwner,"foreign")){await Select(c,0,"foreign");
        await Check(c,"foreign",foreign.Id,"foreign-own-state-not-owner",StateBody(3,12,3,9),3,[12],1);await Release(c,"foreign");}
    using var old=await Open(owner,"old");await Select(old,0,"old");
    var online=(System.Collections.Concurrent.ConcurrentDictionary<int,GameSession>)typeof(GameServer).GetField("_online",Hidden)!.GetValue(game)!;
    if(!online.TryRemove(role.Id,out var detached)||detached.Selected?.Id!=role.Id)throw new InvalidDataException("Source actual selected owner detached fixture");
    operations.Add(new{Kind="detach",Peer="old",Selected=role.Id,Now=Now()});
    using var newer=await Open(owner,"new");await Select(newer,0,"new");
    await Check(old,"old",role.Id,"retired-selected-owner-rejected",StateBody(2,14),2,null,0);
    var rstBefore=Capture();long rstNow=Now();byte[] rstBody=StateBody(2,14);
    Sql("CREATE TRIGGER state_rst_delay BEFORE UPDATE ON cn100_documents FOR EACH ROW BEGIN IF NEW.document_key='auction-mailbox' THEN DO SLEEP(2); END IF; END");
    try{
        using var timeout=new CancellationTokenSource(TimeSpan.FromSeconds(20));await newer.Send(134,rstBody,timeout.Token);
        bool blocked=false;
        for(int i=0;i<150;i++){using var conn=new MySqlConnection(connection);conn.Open();using var cmd=new MySqlCommand("SELECT COUNT(*) FROM information_schema.PROCESSLIST WHERE STATE='User sleep' AND DB=DATABASE()",conn);if(Convert.ToInt64(cmd.ExecuteScalar())>0){blocked=true;break;}await Task.Delay(10);}
        if(!blocked)throw new InvalidDataException("Actual C134 source SQL delay");
        newer.Client.Client.LingerState=new LingerOption(true,0);newer.Dispose();
        await Task.Delay(2500);
        for(int i=0;i<400&&online.ContainsKey(role.Id);i++)await Task.Delay(10);
        if(online.ContainsKey(role.Id))throw new InvalidDataException("Source actual failed writer not retired");
        var after=Capture();
        if(!Find(after,14)!["Read"]!.GetValue<bool>()||Revision(after)!=Revision(rstBefore)+1||
            !File.ReadAllText(Path.Combine(dir,"mail-silent-source-log","log","server.log")).Contains("native-send-disconnected opcode=134 account=state_owner"))throw new InvalidDataException("Source C134 header commit before actual failed send");
        operations.Add(new{Kind="rst",Peer="new",Selected=role.Id,Now=rstNow,Body=rstBody,Before=rstBefore,After=after});
    }finally{Sql("DROP TRIGGER state_rst_delay");}
    using(var c=await Open(owner,"reconnect")){await Select(c,0,"reconnect");
        await Check(c,"reconnect",role.Id,"reconnect-retained-read-repeat-save",StateBody(2,14),2,[14],1);await Release(c,"reconnect");}
    // Source owns a distinct synthetic sibling. An independent trusted store
    // transaction deletes the row while its already authorized session remains.
    // This fixture is isolated to a freshly initialized Actions SQL schema.
    using(var c=await Open(owner,"deleted-selected")){
        await Select(c,1,"deleted-selected");
        if(!online.TryGetValue(sibling.Id,out var live)||live.Selected?.Id!=sibling.Id)throw new InvalidDataException("Source actual selected sibling");
        var beforeDelete=Capture();
        if(!store.DeleteCharacter(owner,sibling.Id)||store.FindCharacter(sibling.Id)!=null)throw new InvalidDataException("Source actual independent deletion");
        var afterDelete=Capture();
        if(beforeDelete.Revision+1!=afterDelete.Revision||!beforeDelete.Accounts.SequenceEqual(afterDelete.Accounts)||!beforeDelete.Documents.SequenceEqual(afterDelete.Documents)||afterDelete.Characters.Length!=beforeDelete.Characters.Length-1)
            throw new InvalidDataException("Source original external deletion physical boundary");
        operations.Add(new{Kind="external-delete",Peer="deleted-selected",Selected=sibling.Id,Now=Now(),Before=beforeDelete,After=afterDelete});
        foreach(var probe in new (ushort Op,byte[] Body)[]{(134,StateBody(2,11)),(134,StateBody(0,11)),(96,Array.Empty<byte>()),(96,new byte[]{1,2,3})}){
            var before=Capture();var frames=await c.Exchange(probe.Op,probe.Body);var after=Capture();
            if(frames.Length!=0||before.Revision!=after.Revision||before.Globals!=after.Globals||!before.Accounts.SequenceEqual(after.Accounts)||!before.Characters.SequenceEqual(after.Characters)||!before.Documents.SequenceEqual(after.Documents))
                throw new InvalidDataException("Source selected-but-missing C"+probe.Op+" exact silent and no physical writes");
            if(!online.TryGetValue(sibling.Id,out var still)||!ReferenceEquals(still,live))throw new InvalidDataException("Source selected ownership still live");
            operations.Add(new{Kind="silent",Peer="deleted-selected",Selected=sibling.Id,Name="selected-role-deleted-C"+probe.Op,Now=Now(),Opcode=probe.Op,Body=probe.Body,Frames=frames,Before=before,After=after});
        }
        await Check(c,"deleted-selected",sibling.Id,"malformed-before-missing-row-guard",[],2,null,0);
        await Check(c,"deleted-selected",sibling.Id,"bad-state-before-missing-row-guard",StateBody(1,11),1,null,0);
        await Release(c,"deleted-selected");
    }
    using(var c=await Open(owner,"post-delete")){
        var missing=await c.Exchange(4,BitConverter.GetBytes((ushort)1));
        if(missing.Any(f=>f[0]==1&&Opcode(f)==4&&f[16]==1))throw new InvalidDataException("Deleted synthetic role cannot reselect");
        var stable=Capture();
        operations.Add(new{Kind="missing-select",Peer="post-delete",Now=Now(),Opcode=(ushort)4,Body=BitConverter.GetBytes((ushort)1),Frames=missing,After=stable});
        await Select(c,0,"post-delete");
        await Check(c,"post-delete",role.Id,"other-role-retains-own-mail-not-deleted-role",StateBody(2,11,14),2,[14],1);
        await Release(c,"post-delete");
    }
}finally{auth.Stop();stop.Cancel();listener.Stop();await authLoop;await gameLoop;}
File.WriteAllBytes(output,JsonSerializer.SerializeToUtf8Bytes(new{Initial=initial,Owner=owner,Role=role.Id,Sibling=sibling.Id,Foreign=foreign.Id,Operations=operations,Cases=cases,SourceCommit=Pin,RustCommit=rust,Complete=true}));
Console.WriteLine($"CSHARP_MAIL_SILENT_SOURCE_PASS cases={cases} silent=4 external_delete=1 rst=1 TCP=actual SQL=actual");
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
