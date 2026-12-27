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
if(options.Server!="127.0.0.1"||options.Port!=33360||options.UserID!="cn100_audit"||string.IsNullOrEmpty(options.Password)||!Regex.IsMatch(options.Database,"^dnf100_weekly_mail_source_[0-9]+$"))throw new InvalidDataException("Dedicated loopback fixture required");
string output=Path.GetFullPath(args[0]),dir=Path.GetDirectoryName(output)!;
Directory.CreateDirectory(dir);

var cfg=new AppConfig();CharStore.InitializeMySql(cfg);
var log=new FileLog(Path.Combine(dir,"weekly-mail-source-log"));
string root=Path.Combine(dir,"weekly-mail-source-world"),stateDir=Path.Combine(root,"state");Directory.CreateDirectory(stateDir);
var defaults=new ActivityControl(stateDir).Read();
var settings=defaults with {Revision=7,MasterEnabled=true,Events=defaults.Events.Select(e=>e with {Enabled=e.Id==2208,StartUtc=e.Id==2208?DateTimeOffset.UtcNow.AddDays(-14).ToOffset(TimeSpan.FromHours(8)):null,EndUtc=e.Id==2208?DateTimeOffset.UtcNow.AddDays(-7):null}).ToArray()};
File.WriteAllText(Path.Combine(stateDir,"activities.json"),JsonSerializer.Serialize(settings));
var store=new CharStore(cfg,log,root);
const BindingFlags Hidden=BindingFlags.NonPublic|BindingFlags.Instance;
var commit=typeof(CharStore).GetMethod("CommitCharacterState",Hidden,null,[typeof(CharRow),typeof(string),typeof(int)],null)!;
var items=new long[]{490022652,490022653,490022654,490022655,490022656,490022657,490022658,490022661,490022662};
var cap=typeof(CharStore).GetMethod("StackCapacity",BindingFlags.NonPublic|BindingFlags.Static)!;
var shared=typeof(CharStore).GetMethod("SharedStone",BindingFlags.NonPublic|BindingFlags.Static)!;
var passName=typeof(GameServer).GetMethod("PassGrantName",BindingFlags.NonPublic|BindingFlags.Static)!;
var metadata=items.Select(id=>new{Item=id,Range=CharStore.CategoryRange(id).Start,Capacity=(long)cap.Invoke(null,[id])!,Separate=CharStore.SeparateCopies(id),
    Voucher=CharStore.VoucherDays(id),Shared=(bool)shared.Invoke(null,[id])!,Durability=RepairCatalog.MaxDurability((int)id),Name=(string)passName.Invoke(null,[id])!}).ToArray();
foreach(var m in metadata){Console.WriteLine($"SOURCE_WEEKLY_MAIL_ITEM id={m.Item} range={m.Range} cap={m.Capacity} separate={m.Separate} voucher={m.Voucher} shared={m.Shared} durability={m.Durability} name={m.Name}");
    if(m.Range!=65||m.Capacity!=int.MaxValue||m.Separate||m.Voucher!=0||m.Shared||m.Durability!=0)throw new InvalidDataException("Unsupported attendance item source placement "+m.Item);}
var roles=new Dictionary<string,List<CharRow>>();
foreach(var (owner,count) in new[]{("normal",2),("bulk",1),("last",1),("expired",1),("rst",1)})
{
    if(!store.CreateAccount(owner,"tcp-test-only"))throw new InvalidDataException("Source account");
    var rows=roles[owner]=[];
    for(int slot=0;slot<count;slot++){
        int level=60;var row=store.CreateCharacter(owner,$"周签邮{roles.Count:D2}{slot:D2}",0,slot,0)??throw new InvalidDataException("Source role");
        var state=JsonNode.Parse(row.StateJson)!.AsObject();state["tutorial_finished"]=true;state["accepted_quests"]=new JsonArray();state["completed_quests"]=new JsonArray();state["gold"]=123456;state["level"]=level;state["exp"]=CharStore.TotalExpForLevel(level);
        var bag=new JsonArray();
        if(owner=="normal"&&slot==0)bag.Add(new JsonArray(65,490022652,2));
        if(owner=="bulk"){
            for(int p=3;p<=8;p++)bag.Add(new JsonArray(p,6002,1));
            for(int p=65;p<=96;p++)bag.Add(p==65?new JsonArray(p,490022655,int.MaxValue-1):new JsonArray(p,6002,1));
            state["inventory_locks"]=new JsonObject{["3"]=true};
        }
        if(owner=="last")for(int p=3;p<=8;p++)bag.Add(new JsonArray(p,6002,1));
        state["inventory"]=bag;
        rows.Add((CharRow?)commit.Invoke(store,[store.FindCharacter(row.Id),state.ToJsonString(),level])??throw new InvalidDataException("Source role save"));
    }
}
if(store.AddInventoryItem("normal",roles["normal"][0].Id,3037,10).Row==null)throw new InvalidDataException("Actual source positive shared fixed material seed");
int day=(int)typeof(GameServer).GetMethod("FestivalDay",BindingFlags.Static|BindingFlags.NonPublic)!.Invoke(null,[DateTimeOffset.UtcNow])!,week=(day-3)/7;
var auctionType=typeof(GameServer).GetNestedType("AuctionState",BindingFlags.NonPublic)!;
var festivalType=typeof(GameServer).GetNestedType("Festival",BindingFlags.NonPublic)!;
var auction=JsonSerializer.SerializeToNode(Activator.CreateInstance(auctionType,true),auctionType)!.AsObject();
foreach(var owner in roles.Keys){
    var f=JsonSerializer.SerializeToNode(Activator.CreateInstance(festivalType,true),festivalType)!.AsObject();
    var card=f["Weekly03"]!;card["First"]=week-6;card["Week"]=week;card["Stamps"]=owner=="bulk"?3:owner=="last"?6:0;card["Proper"]=owner is "normal" or "bulk"?44:4;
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

var pending=new AuthPending();var auth=new AuthHttpHost(store,log,pending);var stop=new CancellationTokenSource();var authLoop=auth.RunAsync(stop.Token);
var listener=new TcpListener(IPAddress.Loopback,0);listener.Start();var game=new GameServer(cfg,store,log,pending);var gameLoop=game.RunAsync(listener,stop.Token);
var deliveries=new List<object>();var operations=new List<object>();bool recording=false;int peerIndex=0,claims=0;
static ushort Opcode(byte[] f)=>BinaryPrimitives.ReadUInt16LittleEndian(f.AsSpan(1));
JsonNode Doc(Physical p)=>JsonNode.Parse(p.Documents.Single(d=>d.Key=="auction-mailbox").Raw)!;
IEnumerable<JsonNode> Letters(Physical p,string owner)=>Doc(p)["Mails"]!.AsArray().Where(x=>x!["ToAccount"]!.GetValue<string>()==owner).Select(x=>x!);
JsonNode Letter(Physical p,string owner,long item)=>Letters(p,owner).Single(m=>m["Items"]!.AsArray().Any(x=>x!["ItemId"]!.GetValue<long>()==item));
ulong MailId(string owner,long item)=>Letter(Capture(),owner,item)["Id"]!.GetValue<ulong>();
void Sql(string statement){using var conn=new MySqlConnection(connection);conn.Open();using var cmd=new MySqlCommand(statement,conn);cmd.ExecuteNonQuery();}
long Now()=>DateTimeOffset.UtcNow.ToUnixTimeMilliseconds();
async Task<NativeClient> Open(string account,string label){
    string mac="aabbccddee"+(++peerIndex+10).ToString("x2");
    byte[] loginBody=JsonSerializer.SerializeToUtf8Bytes(new{account,password="tcp-test-only",mac});
    byte[] loginReply;
    using(var http=new TcpClient()){
        await http.ConnectAsync(IPAddress.Loopback,AuthHttpHost.Port);using var stream=http.GetStream();using var timeout=new CancellationTokenSource(TimeSpan.FromSeconds(20));
        await stream.WriteAsync(Encoding.ASCII.GetBytes($"POST /auth/login HTTP/1.1\r\nHost: localhost\r\nContent-Length: {loginBody.Length}\r\nConnection: close\r\n\r\n"),timeout.Token);await stream.WriteAsync(loginBody,timeout.Token);
        using var memory=new MemoryStream();await stream.CopyToAsync(memory,timeout.Token);loginReply=memory.ToArray();
        if(!Encoding.UTF8.GetString(loginReply).StartsWith("HTTP/1.1 200 "))throw new InvalidDataException("Original HTTP login rejected");
    }
    var c=new NativeClient();await c.Client.ConnectAsync((IPEndPoint)listener.LocalEndpoint);
    using var token=new CancellationTokenSource(TimeSpan.FromSeconds(20));var welcome=await c.Read(token.Token);
    if(welcome[0]!=1||Opcode(welcome)!=1)throw new InvalidDataException("Source welcome missing");
    if(recording)operations.Add(new{Kind="connect",Peer=label,Now=Now()});
    var report=new byte[8].Concat(Encoding.ASCII.GetBytes(mac)).ToArray();await c.Send(585,report,token.Token);
    if(recording)operations.Add(new{Kind="bind",Peer=label,Now=Now(),LoginBody=loginBody,Body=report});
    var mid=new List<byte>();Wire.PutU32(mid,(uint)account.Length);mid.AddRange(Encoding.ASCII.GetBytes(account));mid.Add(0);Wire.PutU32(mid,0);mid.Add(0);Wire.PutU32(mid,0);Wire.PutU32(mid,512);mid.AddRange(new byte[512+12+2]);
    var login=await c.Exchange(1,mid.ToArray());if(!login.Any(f=>f[0]==1&&Opcode(f)==1&&f[16]==1))throw new InvalidDataException("Source TCP login rejected");
    if(recording)operations.Add(new{Kind="prelude",Peer=label,Now=Now(),Opcode=(ushort)1,Body=mid.ToArray(),Frames=login});
    var roster=await c.Exchange(8,[]);if(!roster.Any(f=>Opcode(f)==2))throw new InvalidDataException("Source roster missing");
    if(recording)operations.Add(new{Kind="prelude",Peer=label,Now=Now(),Opcode=(ushort)8,Body=Array.Empty<byte>(),Frames=roster});
    return c;
}
async Task Select(NativeClient c,int slot,string label){
    var body=BitConverter.GetBytes((ushort)slot);var frames=await c.Exchange(4,body);
    if(!frames.Any(f=>f[0]==1&&Opcode(f)==4&&f[16]==1))throw new InvalidDataException("Source C4");
    if(recording)operations.Add(new{Kind="prelude",Peer=label,Now=Now(),Opcode=(ushort)4,Body=body,Frames=frames});
}
async Task Release(NativeClient c,string label){
    var frames=await c.Exchange(7,[]);
    if(recording)operations.Add(new{Kind="prelude",Peer=label,Now=Now(),Opcode=(ushort)7,Body=Array.Empty<byte>(),Frames=frames});
}
async Task Deliver(NativeClient c,string owner,ushort opcode,long[] expected){
    var before=Capture();byte[] body=opcode==1107?new byte[13]:BitConverter.GetBytes(2208u).Concat(new byte[12]).ToArray();
    var frames=await c.Exchange(opcode,body);var after=Capture();
    var oldIds=Letters(before,owner).Select(m=>m["Id"]!.GetValue<ulong>()).ToHashSet();
    var added=Letters(after,owner).Where(m=>!oldIds.Contains(m["Id"]!.GetValue<ulong>())).ToArray();
    if(added.Length!=expected.Length||!added.Select(m=>m["Items"]![0]!["ItemId"]!.GetValue<long>()).SequenceEqual(expected))
        throw new InvalidDataException("Actual weekly source mail delivery "+owner+" "+opcode);
    foreach(var m in added){
        var item=m["Items"]![0]!;long id=item["ItemId"]!.GetValue<long>();
        if(m["Sender"]!.GetValue<string>()!="赛丽亚"||m["Title"]!.GetValue<string>()!="周周惊喜乐开怀"||
            m["Body"]!.GetValue<string>()!="[周周惊喜乐开怀] 签到奖励已送达，请查收。"||m["Gold"]!.GetValue<long>()!=0||m["Cera"]!.GetValue<long>()!=0||
            m["Items"]!.AsArray().Count!=1||item["Count"]!.GetValue<long>()!=(id==490022661?2:1)||item["RawItem"]!=null||item["Transfer"]!=null||item["Claimed"]!.GetValue<bool>()||
            m["ExpiresAt"]!.GetValue<long>()-m["CreatedAt"]!.GetValue<long>()!=30*86400)
            throw new InvalidDataException("Actual source delivery shape");
    }
    if(!before.Characters.SequenceEqual(after.Characters))throw new InvalidDataException("Delivery unexpectedly wrote bag assets");
    deliveries.Add(new{Owner=owner,Opcode=opcode,Body=body,Frames=frames,Before=before,After=after,Items=expected});
}
async Task StopGame(){
    auth.Stop();stop.Cancel();listener.Stop();await authLoop;await gameLoop;stop.Dispose();
}
try{
    using(var c=await Open("normal","producer-normal")){await Select(c,0,"producer-normal");foreach(long id in new[]{490022652L,490022653L,490022654L})await Deliver(c,"normal",1107,[id]);await Release(c,"producer-normal");}
    using(var c=await Open("bulk","producer-bulk")){await Select(c,0,"producer-bulk");foreach(long id in new[]{490022655L,490022656L,490022657L})await Deliver(c,"bulk",1107,[id]);await Deliver(c,"bulk",681,[490022662,490022661]);await Release(c,"producer-bulk");}
    using(var c=await Open("last","producer-last")){await Select(c,0,"producer-last");await Deliver(c,"last",1107,[490022658]);await Release(c,"producer-last");}
    using(var c=await Open("expired","producer-expired")){await Select(c,0,"producer-expired");await Deliver(c,"expired",1107,[490022652]);await Release(c,"producer-expired");}
    using(var c=await Open("rst","producer-rst")){await Select(c,0,"producer-rst");await Deliver(c,"rst",1107,[490022652]);await Release(c,"producer-rst");}
    var active=game.Activities.Read();game.Activities.Update(active.Revision,false,active.Events);
}finally{await StopGame();}
// The source-generated 30-day expired letter is aged as a fixture, without
// modifying any recipient, attachment or weekly fact. Restart the source host
// to use the same durable initial document that the Rust run will import.
var aged=JsonNode.Parse(store.ReadNativeDocument("auction-mailbox")!)!.AsObject();
var expiredLetter=aged["Mails"]!.AsArray().Single(m=>m!["ToAccount"]!.GetValue<string>()=="expired")!;
expiredLetter["CreatedAt"]=expiredLetter["CreatedAt"]!.GetValue<long>()-31*86400L;
expiredLetter["ExpiresAt"]=expiredLetter["ExpiresAt"]!.GetValue<long>()-31*86400L;
store.SaveNativeDocument("auction-mailbox",JsonSerializer.SerializeToUtf8Bytes(JsonSerializer.Deserialize(aged.ToJsonString(),auctionType),auctionType));
var initial=Capture();
pending=new AuthPending();auth=new AuthHttpHost(store,log,pending);stop=new CancellationTokenSource();authLoop=auth.RunAsync(stop.Token);
listener=new TcpListener(IPAddress.Loopback,0);listener.Start();game=new GameServer(cfg,store,log,pending);gameLoop=game.RunAsync(listener,stop.Token);
recording=true;peerIndex=0;
byte[] Extract(params ulong[] ids){var b=new List<byte>(BitConverter.GetBytes((uint)ids.Length));foreach(ulong id in ids)b.AddRange(BitConverter.GetBytes(id));return b.ToArray();}
long ExactTime(Physical before,Physical after,byte[][] frames,long start,long end){
    var page=frames.FirstOrDefault(f=>f[0]==0&&Opcode(f)==97);
    if(page==null||page[16]==0)return start;
    int at=18+8+4;int len=checked((int)BitConverter.ToUInt32(page,at));at+=4+len+4+4+16+153;
    ulong id=BitConverter.ToUInt64(page,at+4);
    var letter=Doc(after)["Mails"]!.AsArray().FirstOrDefault(m=>m!["Id"]!.GetValue<ulong>()==id)
        ??Doc(before)["Mails"]!.AsArray().Single(m=>m!["Id"]!.GetValue<ulong>()==id);
    long now=letter!["ExpiresAt"]!.GetValue<long>()-BitConverter.ToUInt32(page,at);
    if(now<start||now>end)throw new InvalidDataException("Source exact mailbox clock");
    return now;
}
async Task Claim(NativeClient c,string label,string owner,int roleId,string name,byte[] body,int taken,bool worldFault=false,bool headerFault=false,ushort opcode=95,int? docDelta=null){
    var before=Capture();long start=Now()/1000;
    if(worldFault)Sql("CREATE TRIGGER weekly_mail_world_fault BEFORE UPDATE ON cn100_world FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='actual attendance receipt world failure'");
    if(headerFault)Sql("CREATE TRIGGER weekly_mail_header_fault BEFORE UPDATE ON cn100_documents FOR EACH ROW BEGIN IF NEW.document_key='auction-mailbox' THEN SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='actual attendance mail header failure'; END IF; END");
    byte[][] frames;try{frames=await c.Exchange(opcode,body);}finally{if(worldFault)Sql("DROP TRIGGER weekly_mail_world_fault");if(headerFault)Sql("DROP TRIGGER weekly_mail_header_fault");}
    var after=Capture();long now=ExactTime(before,after,frames,start,Now()/1000);
    var ack=frames.Single(f=>f[0]==1&&Opcode(f)==opcode);
    if(opcode==95&&(taken<0?!ack[16..].SequenceEqual(new byte[]{0,20,0}):ack[16]!=1||BitConverter.ToUInt32(ack,17)!=taken))
        throw new InvalidDataException("Source C95 expected count "+name);
    if(opcode==96&&ack[16]!=1)throw new InvalidDataException("Source C96 retry "+name);
    var worldDelta=after.Revision-before.Revision;
    if(worldDelta!=Math.Max(taken,0))throw new InvalidDataException($"Source mail real grant count vs SQL revision {name} got {worldDelta}");
    long delta=after.Documents.Single(d=>d.Key=="auction-mailbox").Revision-before.Documents.Single(d=>d.Key=="auction-mailbox").Revision;
    if(docDelta.HasValue&&delta!=docDelta.Value)throw new InvalidDataException("Source mail header delta "+name+" got "+delta);
    if(taken<=0&&!before.Characters.SequenceEqual(after.Characters))throw new InvalidDataException("Read/failure changed source role "+name);
    operations.Add(new{Kind="claim",Peer=label,Owner=owner,Selected=roleId,Name=name,Opcode=opcode,Body=body,Now=now*1000,Taken=taken,WorldFault=worldFault,HeaderFault=headerFault,Before=before,After=after,Frames=frames});
    claims++;
}
try{
    using(var c=await Open("expired","expired")){await Select(c,0,"expired");
        await Claim(c,"expired","expired",roles["expired"][0].Id,"expired-original-30-day-mail",Extract(MailId("expired",490022652)),0,docDelta:0);await Release(c,"expired");}
    using(var c=await Open("normal","normal")){
        await Select(c,1,"normal");ulong w1=MailId("normal",490022652),w2=MailId("normal",490022653),w3=MailId("normal",490022654);
        await Claim(c,"normal","normal",roles["normal"][1].Id,"sibling-cannot-claim",Extract(w1),0,docDelta:0);
        await Select(c,0,"normal");int id=roles["normal"][0].Id;
        await Claim(c,"normal","normal",id,"actual-week1-merge-plus-week2-quick",Extract(w1*1000+1,w2,w2),2,docDelta:1);
        await Claim(c,"normal","normal",id,"weekly-third-trailing-body",Extract(w3).Concat(new byte[]{255,0,7}).ToArray(),1,docDelta:1);
        await Claim(c,"normal","normal",id,"repeat-completed",Extract(w1,w2,w3),0,docDelta:0);
        await Release(c,"normal");await Select(c,0,"normal");
        await Claim(c,"normal","normal",id,"reselect-no-double-grant",Extract(w1*1000+1,w2*1000+1),0,docDelta:0);
        await Release(c,"normal");
    }
    using(var c=await Open("bulk","bulk")){
        await Select(c,0,"bulk");int id=roles["bulk"][0].Id;ulong a=MailId("bulk",490022655),b=MailId("bulk",490022656),d=MailId("bulk",490022657),choice=MailId("bulk",490022662),stone=MailId("bulk",490022661);
        await Claim(c,"bulk","bulk",id,"full-bag-existing-stack-cap-then-deferred",Extract(a,b),1,docDelta:1);
        var prior=Capture();var freed=store.RemoveInventoryItem("bulk",id,6002,36);
        if(!freed.Ok||freed.Removed!=36||freed.Remaining!=1)throw new InvalidDataException("Actual source external bag-space removal");
        operations.Add(new{Kind="free",Peer="bulk",Selected=id,Before=prior,After=Capture(),Now=Now(),Owner="bulk"});
        await Claim(c,"bulk","bulk",id,"world-failure-retains-week5",Extract(b),0,worldFault:true,docDelta:0);
        await Claim(c,"bulk","bulk",id,"retry-week5-skips-locked-quick-slot",Extract(b),1,docDelta:1);
        await Claim(c,"bulk","bulk",id,"header-failure-after-week6-grant",Extract(d*1000+1),1,headerFault:true,docDelta:0);
        await Claim(c,"bulk","bulk",id,"C96-retries-header-not-asset",[],0,opcode:96,docDelta:1);
        await Claim(c,"bulk","bulk",id,"week6-repeat-no-duplicate",Extract(d),0,docDelta:0);
        await Claim(c,"bulk","bulk",id,"both-real-cumulative-rewards",Extract(choice,stone*1000+1,choice),2,docDelta:1);
        await Claim(c,"bulk","bulk",id,"malformed",[], -1,docDelta:0);
        await Release(c,"bulk");
    }
    using(var c=await Open("last","last")){await Select(c,0,"last");int id=roles["last"][0].Id;
        await Claim(c,"last","last",id,"week7-after-event-closed-quickbar-full",Extract(MailId("last",490022658)),1,docDelta:1);await Release(c,"last");}

    ulong rstMail=MailId("rst",490022652);int rstId=roles["rst"][0].Id;
    using(var c=await Open("rst","rst")){
        await Select(c,0,"rst");var before=Capture();long now=Now();byte[] body=Extract(rstMail);
        Sql("CREATE TRIGGER weekly_mail_rst_delay BEFORE UPDATE ON cn100_world FOR EACH ROW BEGIN DO SLEEP(2); END");
        try{
            using var timeout=new CancellationTokenSource(TimeSpan.FromSeconds(20));await c.Send(95,body,timeout.Token);
            bool blocked=false;
            for(int i=0;i<150;i++){
                using var conn=new MySqlConnection(connection);conn.Open();using var q=new MySqlCommand("SELECT COUNT(*) FROM information_schema.PROCESSLIST WHERE STATE='User sleep' AND DB=DATABASE()",conn);
                if(Convert.ToInt64(q.ExecuteScalar())>0){blocked=true;break;}await Task.Delay(10);
            }
            if(!blocked)throw new InvalidDataException("Actual C95 source world save delay");
            c.Client.Client.LingerState=new LingerOption(true,0);c.Dispose();
            await Task.Delay(2500);
            var online=(System.Collections.Concurrent.ConcurrentDictionary<int,GameSession>)typeof(GameServer).GetField("_online",Hidden)!.GetValue(game)!;
            for(int i=0;i<400&&online.ContainsKey(rstId);i++)await Task.Delay(10);
            if(online.ContainsKey(rstId))throw new InvalidDataException("Source actual RST owner still online");
            var after=Capture();
            if(!Letter(after,"rst",490022652)["Claimed"]!.GetValue<bool>()||
                !CharStore.GetInventory(store.FindCharacter(rstId)!).Any(r=>r.ItemId==490022652&&r.Count==1)||
                !File.ReadAllText(Path.Combine(dir,"weekly-mail-source-log","log","server.log")).Contains("native-send-disconnected opcode=95 account=rst"))
                throw new InvalidDataException("Source C95 durable asset and real failed ACK after save");
            operations.Add(new{Kind="rst",Peer="rst",Selected=rstId,Owner="rst",Name="actual-disconnected-after-world-commit",Body=body,Now=now,Before=before,After=after});
        }finally{Sql("DROP TRIGGER weekly_mail_rst_delay");}
    }
    using(var c=await Open("rst","rst-reconnect")){await Select(c,0,"rst-reconnect");
        await Claim(c,"rst-reconnect","rst",rstId,"reconnect-after-rst-no-second-asset",Extract(rstMail),0,docDelta:0);await Release(c,"rst-reconnect");}
}finally{await StopGame();}
if(deliveries.Count!=10||claims!=16)throw new InvalidDataException("Source incomplete fixture deliveries="+deliveries.Count+" claims="+claims);
File.WriteAllBytes(output,JsonSerializer.SerializeToUtf8Bytes(new{Initial=initial,Deliveries=deliveries,Operations=operations,Metadata=metadata,Claims=claims,SourceCommit=Pin,RustCommit=rust,Complete=true}));
Console.WriteLine($"CSHARP_WEEKLY_MAIL_SOURCE_PASS deliveries={deliveries.Count} claims={claims} metadata={metadata.Length} rst=1 TCP=actual SQL=actual");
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
