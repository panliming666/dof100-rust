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
if(options.Server!="127.0.0.1"||options.Port!=33360||options.UserID!="cn100_audit"||string.IsNullOrEmpty(options.Password)||!Regex.IsMatch(options.Database,"^dnf100_mail_null_source_[0-9]+$"))throw new InvalidDataException("Dedicated mailbox state loopback fixture required");
string output=Path.GetFullPath(args[0]),dir=Path.GetDirectoryName(output)!;
Directory.CreateDirectory(dir);

var cfg=new AppConfig();CharStore.InitializeMySql(cfg);
var log=new FileLog(Path.Combine(dir,"mail-null-source-log"));
string root=Path.Combine(dir,"mail-null-source-world");var store=new CharStore(cfg,log,root);
const BindingFlags Hidden=BindingFlags.NonPublic|BindingFlags.Instance;
const string owner="state_owner",foreignOwner="state_foreign";
if(!store.CreateAccount(owner,"mail-null-only")||!store.CreateAccount(foreignOwner,"mail-null-only"))throw new InvalidDataException("Fresh accounts");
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
JsonObject Mail(ulong id,int to,string? account,long gold=0,long cera=0,int item=0,bool claimed=false,bool goldClaimed=false,bool attachmentClaimed=false,bool expired=false){
    var attachments=new JsonArray();
    if(item>0)attachments.Add(new JsonObject{["RawItem"]=null,["Transfer"]=null,["ItemId"]=item,["Count"]=2,["Claimed"]=attachmentClaimed||claimed});
    return new JsonObject{["Id"]=id,["ToCharId"]=to,["ToAccount"]=account,["Sender"]="原邮件状态测试",["Title"]="状态编辑",["Body"]="真实邮件正文 "+id,["Gold"]=gold,["Cera"]=cera,["Items"]=attachments,["CreatedAt"]=expired?created-30*86400L-1:created,["ExpiresAt"]=expired?created-1:expiry,["Read"]=false,["Claimed"]=claimed,["GoldClaimed"]=goldClaimed||claimed,["Saved"]=false};
}
var mails=new JsonArray(
    Mail(1,role.Id,null),Mail(2,role.Id,null,gold:100),Mail(3,role.Id,owner),Mail(4,role.Id,""),
    Mail(5,role.Id,foreignOwner),Mail(6,sibling.Id,null),Mail(7,foreign.Id,null),Mail(8,role.Id,null,expired:true),
    Mail(9,role.Id,owner,claimed:true),Mail(10,sibling.Id,foreignOwner),Mail(11,foreign.Id,owner),
    Mail(12,role.Id,null,item:3142),Mail(13,role.Id,null),Mail(14,foreign.Id,foreignOwner));
var auctionType=typeof(GameServer).GetNestedType("AuctionState",BindingFlags.NonPublic)!;
var sourceDocument=new JsonObject{["NextId"]=15,["Mails"]=mails,["BotGoldPool"]=5000000000L};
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
foreach(ulong id in new ulong[]{1,2,6,7,8,12,13}){
    var initialMail=(JsonObject)Find(initial,id)!;if(!initialMail.ContainsKey("ToAccount")||initialMail["ToAccount"]!=null)throw new InvalidDataException("Source actual physical row must contain explicit JSON null account");
}
long Revision(Physical p)=>p.Documents.Single(d=>d.Key=="auction-mailbox").Revision;
void Sql(string statement){using var conn=new MySqlConnection(connection);conn.Open();using var cmd=new MySqlCommand(statement,conn);cmd.ExecuteNonQuery();}
long Now()=>DateTimeOffset.UtcNow.ToUnixTimeMilliseconds();
byte[] StateBody(ushort state,params ulong[] ids){return BitConverter.GetBytes((uint)ids.Length).Concat(ids.SelectMany(id=>BitConverter.GetBytes(id))).Concat(BitConverter.GetBytes(state)).ToArray();}
async Task<NativeClient> Open(string account,string label){
    string mac="aabbccddee"+(++peerIndex+10).ToString("x2");
    byte[] loginBody=JsonSerializer.SerializeToUtf8Bytes(new{account,password="mail-null-only",mac});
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
async Task Select(NativeClient c,int slot,string label,int unread){
    var before=Capture();
    var body=BitConverter.GetBytes((ushort)slot);var frames=await c.Exchange(4,body);
    if(!frames.Any(f=>f[0]==1&&Opcode(f)==4&&f[16]==1))throw new InvalidDataException("Source real C4");
    var alarm=frames.Single(f=>f[0]==0&&Opcode(f)==99);
    if(!alarm[16..].SequenceEqual(BitConverter.GetBytes((ushort)unread)))throw new InvalidDataException("Original null recipient C4 alarm "+label);
    var after=Capture();
    if(!before.Documents.SequenceEqual(after.Documents))throw new InvalidDataException("C4 does not mutate unclaimed legacy null header");
    operations.Add(new{Kind="select",Peer=label,Now=Now(),Opcode=(ushort)4,Body=body,Frames=frames,Before=before,After=after,Unread=unread});
}
async Task Release(NativeClient c,string label){
    var frames=await c.Exchange(7,[]);
    operations.Add(new{Kind="prelude",Peer=label,Now=Now(),Opcode=(ushort)7,Body=Array.Empty<byte>(),Frames=frames});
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
async Task Page(NativeClient c,string label,int selected,string name,int unread,int delta,bool fault=false){
    var before=Capture();long start=Now()/1000;
    if(fault){Sql("UPDATE state_write_probe SET n=0");Sql("CREATE TRIGGER actual_state_fault BEFORE UPDATE ON cn100_documents FOR EACH ROW BEGIN IF NEW.document_key='auction-mailbox' THEN UPDATE state_write_probe SET n=n+1; SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='actual C96 null header failure'; END IF; END");}
    byte[][] frames;try{frames=await c.Exchange(96,[]);}finally{if(fault)Sql("DROP TRIGGER actual_state_fault");}
    var after=Capture();int attempts=fault?Attempts():-1;long now=ExactTime(frames,start,Now()/1000);
    if(frames.Length<3||frames[0][0]!=1||Opcode(frames[0])!=96||!frames[0][16..].SequenceEqual(new byte[]{1,0,0})||
        frames[1][0]!=0||Opcode(frames[1])!=97||frames[2][0]!=0||Opcode(frames[2])!=99||
        !frames[2][16..].SequenceEqual(BitConverter.GetBytes((ushort)unread))||attempts!=(fault?1:-1))throw new InvalidDataException("Source C96 legacy null exact page "+name);
    if(Revision(after)-Revision(before)!=delta||before.Revision!=after.Revision||before.Globals!=after.Globals||!before.Accounts.SequenceEqual(after.Accounts)||!before.Characters.SequenceEqual(after.Characters))
        throw new InvalidDataException("Source C96 header-only actual physical changes "+name);
    if(delta==0&&!before.Documents.SequenceEqual(after.Documents))throw new InvalidDataException("No source document write "+name);
    operations.Add(new{Kind="page",Peer=label,Selected=selected,Name=name,Body=Array.Empty<byte>(),Now=now*1000,Before=before,After=after,Frames=frames,Attempts=attempts});
    cases++;
}
try{
    using(var c=await Open(owner,"owner")){
        await Check(c,"owner",0,"unselected",StateBody(2,1),2,null,0);
        await Select(c,0,"owner",7);int id=role.Id;
        await Page(c,"owner",id,"null-recipient-expired-cleanup-sql-fault",7,0,true);
        await Page(c,"owner",id,"null-recipient-expired-cleanup-retry",7,1);
        if(Find(Capture(),8)!=null)throw new InvalidDataException("Source expired null removed only on C96");
        await Check(c,"owner",id,"read-mixed-null-empty-exact-owner-and-foreign",StateBody(2,1,2,3,4,5,6,7,8,12,13),2,[1,2,3,4,12,13],1);
        await Check(c,"owner",id,"save-null-actual-sql-failure",StateBody(3,1,2,12),3,[],0,faultAttempts:1);
        await Check(c,"owner",id,"save-null-retry",StateBody(3,1,2,12),3,[1,2,12],1);
        await Check(c,"owner",id,"delete-NULL-empty-only-unclaimed-assets-retained",StateBody(0,1,2,4,5,6,7,12,13),0,[1,4,13],1);
        await Check(c,"owner",id,"delete-repeat-null-no-write",StateBody(0,1,4,13),0,[],0);
        if(Find(Capture(),2)==null||Find(Capture(),12)==null||Find(Capture(),5)==null||Find(Capture(),6)==null||Find(Capture(),7)==null)throw new InvalidDataException("Source null assets and foreign untouched");
        await Page(c,"owner",id,"null-assets-still-visible-after-read-delete",1,0);
        await Release(c,"owner");await Select(c,1,"owner",1);
        await Page(c,"owner",sibling.Id,"sibling-null-only-not-wrong-account",1,0);
        await Check(c,"owner",sibling.Id,"only-sibling-null-read",StateBody(2,2,6,7,10),2,[6],1);
        await Release(c,"owner");
    }
    using(var c=await Open(foreignOwner,"foreign")){await Select(c,0,"foreign",2);
        await Page(c,"foreign",foreign.Id,"foreign-null-and-foreign-exact-only",2,0);
        await Check(c,"foreign",foreign.Id,"foreign-own-null-not-owner",StateBody(3,2,6,7,11,14),3,[7,14],1);
        await Release(c,"foreign");}
    using(var c=await Open(owner,"reconnect")){await Select(c,0,"reconnect",1);
        await Page(c,"reconnect",role.Id,"reconnect-retains-null-headers-and-asset-pending",1,0);
        await Check(c,"reconnect",role.Id,"reconnect-null-read-repeat",StateBody(2,2,12),2,[2,12],1);
        await Release(c,"reconnect");}
}finally{auth.Stop();stop.Cancel();listener.Stop();await authLoop;await gameLoop;}
File.WriteAllBytes(output,JsonSerializer.SerializeToUtf8Bytes(new{Initial=initial,Owner=owner,Role=role.Id,Sibling=sibling.Id,Foreign=foreign.Id,Operations=operations,Cases=cases,SourceCommit=Pin,RustCommit=rust,Complete=true}));
Console.WriteLine($"CSHARP_MAIL_NULL_SOURCE_PASS cases={cases} TCP=actual SQL=actual");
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
