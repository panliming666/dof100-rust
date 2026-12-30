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

// Original source only. One fresh owner, two genuine ordinary roles, actual
// normal source authentication and ready Town38/area1 eligibility. One legal
// daily event gift mail, account-scoped receipt, other own role cannot repeat.
// No attachment claim, potion, asset use, injected receipt or production.
const BindingFlags Private=BindingFlags.Instance|BindingFlags.NonPublic;
const string Pin="fd72e69992bcdf9cf46257469944832420df8a28";
void Need(bool ok,string stage){if(!ok)throw new InvalidOperationException("Original Assault cross-role daily invariant: "+stage);}
Need(args.Length==1&&Environment.GetEnvironmentVariable("SOURCE_COMMIT")==Pin,"exact source/private directory");
Need(Regex.IsMatch(Environment.GetEnvironmentVariable("RUST_COMMIT")??"","^[0-9a-f]{40}$"),"exact native reference");
string Env(string key)=>Environment.GetEnvironmentVariable(key)??throw new InvalidOperationException("Generated fixture required");
string connection=Env("CN100_MYSQL_CONNECTION"),dbUser=Env("RUST_AUTH_TEST_USER");
var options=new MySqlConnectionStringBuilder(connection);
Need(Regex.IsMatch(dbUser,"^audit_[0-9a-f]{12}$")&&options.Server=="127.0.0.1"&&options.Port==33360&&options.UserID==dbUser&&Regex.IsMatch(options.Database,"^dnf100_assault_cross_role_source_[0-9]+$"),"isolated original MySQL");
var owner=Env("CN100_TEST_GAME_OWNER");var password=Env("CN100_TEST_GAME_PASSWORD");var mac=Env("CN100_TEST_GAME_MAC");
Need(Regex.IsMatch(owner,"^fixture_[0-9a-f]{12}$")&&Regex.IsMatch(password,"^[0-9a-f]{48}$")&&Regex.IsMatch(mac,"^[0-9a-f]{12}$"),"generated original owner");
var dir=Path.GetFullPath(args[0]);
Need(Directory.Exists(dir)&&Path.GetFileName(dir).StartsWith("assault-cross-role-")&&!Directory.Exists(Path.Combine(dir,"world")),"private new fixture directory");
var config=new AppConfig();CharStore.InitializeMySql(config);
var log=new FileLog(Path.Combine(dir,"log"));var store=new CharStore(config,log,Path.Combine(dir,"world"));
Need(store.Counts()==(0,0)&&store.CreateAccount(owner,password),"fresh original account");
byte grow=CharStore.NormalizeCareer(2,1);
Need(grow==1&&SkillBranches.HasBranch(2,grow),"ordinary original creation branch");
var role=store.CreateCharacter(owner,"合金首领见证",2,0,grow)??throw new InvalidOperationException("Original ordinary creation denied");
Need(role.AccountId==owner&&role.Job==2&&role.Level==1&&role.Slot==0&&CharStore.GetGrowType(role)==grow,"real original ordinary newborn");
var second=store.CreateCharacter(owner,"合金同号见证",2,1,grow)??throw new InvalidOperationException("Original second ordinary creation denied");
Need(second.AccountId==owner&&second.Job==2&&second.Level==1&&second.Slot==1&&CharStore.GetGrowType(second)==grow&&second.Id!=role.Id&&store.Counts()==(1,2),"actual two distinct ordinary same-account newborn roles");
Need(GiftCatalog.Contains(490024725),"original fixed daily gift catalog");
using var sql=new MySqlConnection(connection);sql.Open();
string Scalar(string command){using var q=new MySqlCommand(command,sql);return Convert.ToString(q.ExecuteScalar())!;}
string[] Rows(string command){using var q=new MySqlCommand(command,sql);using var r=q.ExecuteReader();var rows=new List<string>();while(r.Read())rows.Add(r.GetString(0));return rows.ToArray();}
JsonNode Capture(){
    object[] rawDocs;using(var q=new MySqlCommand("SELECT document_key,revision,payload FROM cn100_documents ORDER BY document_key",sql))using(var r=q.ExecuteReader()){var result=new List<object>();while(r.Read())result.Add(new{Key=r.GetString(0),Revision=r.GetInt64(1),Raw=r.GetString(2)});rawDocs=result.ToArray();}
    return JsonSerializer.SerializeToNode(new{Revision=long.Parse(Scalar("SELECT revision FROM cn100_world WHERE singleton=1")),Globals=Scalar("SELECT globals_json FROM cn100_world WHERE singleton=1"),Accounts=Rows("SELECT snapshot_json FROM cn100_accounts ORDER BY ordinal_value,account_id"),Characters=Rows("SELECT snapshot_json FROM cn100_characters ORDER BY ordinal_value,character_id"),Documents=rawDocs})!;
}

var pending=new AuthPending();var authHost=new AuthHttpHost(store,log,pending);using var stop=new CancellationTokenSource();var authLoop=authHost.RunAsync(stop.Token);
var listener=new TcpListener(IPAddress.Loopback,0);listener.Start();
var game=new GameServer(config,store,log,pending);
var initial=game.Activities.Read();
const ushort Event=320;
Need(!initial.MasterEnabled&&!initial.Events.Single(e=>e.Id==Event).Enabled&&!game.Activities.VisibleEventIds().Contains(Event),"original factory activity closed");
Need(role.Job==2&&CharStore.GetGrowType(role)==1,"original ordinary role display, no potion qualification");
var gameLoop=game.RunAsync(listener,stop.Token);
var online=(ConcurrentDictionary<int,GameSession>)typeof(GameServer).GetField("_online",Private)!.GetValue(game)!;
static ushort Op(byte[] f)=>BinaryPrimitives.ReadUInt16LittleEndian(f.AsSpan(1));
static bool Key(byte[] f,byte c,ushort op)=>f[0]==c&&Op(f)==op;
void Same(JsonNode before,JsonNode after)=>Need(JsonNode.DeepEquals(before,after),"read-only panel durable state");
GameSession Current(CharRow selected){
    Need(online.Count==1&&online.TryGetValue(selected.Id,out _),"only one original generated online own role");
    var actor=online[selected.Id];
    Need(actor.Account==owner&&actor.Selected?.Id==selected.Id&&actor.Authed&&actor.Phase=="Town"&&actor.Town==38&&actor.Area==1&&actor.IsLoopback,"actual current same owner in source Seria room");
    return actor;
}
async Task<Peer> Connect(){var peer=new Peer();await peer.Client.ConnectAsync((IPEndPoint)listener.LocalEndpoint);using var timeout=new CancellationTokenSource(TimeSpan.FromSeconds(20));if(!Key(await peer.Read(timeout.Token),1,1))throw new InvalidOperationException("Original connection greeting required");return peer;}
async Task<Peer> Authenticate(string label){
    Console.WriteLine("CSHARP_ASSAULT_CROSS_ROLE_STAGE:"+label);
    byte[] body=JsonSerializer.SerializeToUtf8Bytes(new{account=owner,password,mac});byte[] reply;
    using(var http=new TcpClient()){
        await http.ConnectAsync(IPAddress.Loopback,AuthHttpHost.Port);using var wire=http.GetStream();using var timeout=new CancellationTokenSource(TimeSpan.FromSeconds(20));await wire.WriteAsync(Encoding.ASCII.GetBytes($"POST /auth/login HTTP/1.1\r\nHost: localhost\r\nContent-Length: {body.Length}\r\nConnection: close\r\n\r\n"),timeout.Token);await wire.WriteAsync(body,timeout.Token);using var memory=new MemoryStream();await wire.CopyToAsync(memory,timeout.Token);reply=memory.ToArray();if(!Encoding.ASCII.GetString(reply).StartsWith("HTTP/1.1 200 "))throw new InvalidOperationException("Original password authenticated login required");
    }
    var peer=await Connect();using var token=new CancellationTokenSource(TimeSpan.FromSeconds(20));await peer.Send(585,new byte[8].Concat(Encoding.ASCII.GetBytes(mac)).ToArray(),token.Token);
    var mid=new List<byte>();Wire.PutU32(mid,(uint)owner.Length);mid.AddRange(Encoding.ASCII.GetBytes(owner));mid.Add(0);Wire.PutU32(mid,0);mid.Add(0);Wire.PutU32(mid,0);Wire.PutU32(mid,512);mid.AddRange(new byte[512+12+2]);
    var login=await peer.Exchange(1,mid.ToArray());if(!login.Any(f=>Key(f,1,1)&&f[16]==1))throw new InvalidOperationException("Original authenticated own C1 required");
    var roster=await peer.Exchange(8,[]);if(!roster.Any(f=>Key(f,0,2)))throw new InvalidOperationException("Original authenticated own roster required");
    return peer;
}



int DayNow()=>DateOnly.FromDateTime(DateTimeOffset.UtcNow.ToOffset(TimeSpan.FromHours(8)).DateTime.AddHours(-6)).DayNumber;
JsonNode? OwnReceipt(){
    byte[]? raw=store.ReadNativeDocument("auction-mailbox");
    return raw==null?null:JsonNode.Parse(raw)?["AssaultGiftDays"]?[owner]?.DeepClone();
}
byte[] Body(byte[] frame){
    Need(frame[15] is 0 or 1,"original frame encoding");
    return frame[15]==1?Wire.ZlibDecompress(frame[16..]):frame[16..];
}
async Task SelectReady(Peer peer,CharRow selected,bool enabled){
    Console.WriteLine("CSHARP_ASSAULT_CROSS_ROLE_STAGE:"+(selected.Id==role.Id?"first-entry":"second-entry"));
    Need(game.Activities.VisibleEventIds().Contains(Event)==enabled,"actual source visibility at login");
    byte[] slot=new byte[2];BinaryPrimitives.WriteUInt16LittleEndian(slot,(ushort)selected.Slot);
    var selection=await peer.Exchange(4,slot);
    Need(selection.Any(f=>Key(f,1,4)&&f[16]==1)&&selection.Any(f=>Key(f,0,1)),"actual original selection");
    var actor=Current(selected);
    Need(actor.EntryQuestSyncPending&&!actor.ChannelReconnect&&!actor.ChannelEntryAreaPending,"ordinary Town before ready");
    var ready=await peer.Exchange(1715,new byte[16]);actor=Current(selected);
    Need(actor.BackpackInitSent&&!actor.EntryQuestSyncPending,"real ordinary Town ready");
    var shown=selection.Concat(ready).Where(f=>Key(f,0,1340)).ToArray();
    if(enabled)Need(shown.Length>0&&shown.All(f=>Body(f).SequenceEqual(new byte[]{1})),"actual other own role sees already-claimed account status");
    else Need(shown.Length==0,"closed gift status absent");
}
void Configure(bool open,CharRow selected){
    Console.WriteLine("CSHARP_ASSAULT_CROSS_ROLE_STAGE:"+(open?"operator-enable":"operator-close"));
    var actor=Current(selected);Need(actor.BackpackInitSent&&!actor.EntryQuestSyncPending,"actual existing ready owner before config");
    var before=Capture();var prior=game.Activities.Read();var gift=prior.Events.Single(e=>e.Id==Event);
    var changes=open?prior.Events.Select(e=>e with{Enabled=e.Id==Event}).ToArray():initial.Events;
    var next=game.Activities.Update(prior.Revision,open,changes);
    var actual=next.Events.Single(e=>e.Id==Event);
    Need(next.Revision==prior.Revision+1&&next.MasterEnabled==open&&actual.Enabled==open&&actual.StartUtc==gift.StartUtc&&actual.EndUtc==gift.EndUtc,"actual original operator update");
    if(open)Need(next.Events.Where(e=>e.Enabled).All(e=>e.Id==Event),"only original 320 enabled");
    Need(game.Activities.VisibleEventIds().Contains(Event)==open&&game.Activities.Enabled(Event)==open,"actual source visibility and enabled gate");
    Same(before,Capture());
}
byte[] Legacy(uint argument=0){
    var b=new byte[8];BinaryPrimitives.WriteUInt32LittleEndian(b,Event);BinaryPrimitives.WriteUInt32LittleEndian(b.AsSpan(4),argument);return b;
}
var sourceCases=new List<object>();
void Reply(string label,byte[][] frames,ushort opcode,bool success,int? status){
    var ack=frames.Where(f=>Key(f,1,opcode)).ToArray();
    byte[] expected;
    if(opcode==1405)expected=success?[1]:[0,20,0];
    else{
        Need(opcode==680&&!success,"older request only tested refusal after account receipt");
        expected=new byte[7];BinaryPrimitives.WriteUInt16LittleEndian(expected.AsSpan(1),19);BinaryPrimitives.WriteUInt32LittleEndian(expected.AsSpan(3),Event);
    }
    Need(ack.Length==1&&Body(ack[0]).SequenceEqual(expected),"exact original request ACK");
    var panel=frames.Where(f=>Key(f,0,1340)).ToArray();
    Need(panel.Length==(status.HasValue?1:0),"exact original status count");
    if(status.HasValue)Need(Body(panel[0]).SequenceEqual(new byte[]{(byte)status.Value}),"exact durable own account status");
    Need(!frames.Any(f=>Key(f,0,14)||Key(f,0,53)),"no inventory or wallet credit");
    // Optional same-run packet evidence only, never a positive-state import.
    var relevant=frames.Where(f=>Key(f,1,opcode)||Key(f,0,1340)||Key(f,0,99)||Key(f,0,488))
        .Select(f=>new{Class=(int)f[0],Opcode=(int)Op(f),Body=Body(f).Select(b=>(int)b).ToArray()}).ToArray();
    sourceCases.Add(new{Label=label,Replies=relevant});
}
JsonNode? Auction(JsonNode image){
    var records=image["Documents"]!.AsArray().Where(v=>v!["Key"]!.GetValue<string>()=="auction-mailbox").ToArray();
    Need(records.Length<=1,"one source auction mailbox");
    return records.Length==0?null:JsonNode.Parse(records[0]!["Raw"]!.GetValue<string>());
}
long Number(JsonNode value,string name)=>value[name]!.GetValue<long>();
JsonNode SourceDefault()=>JsonSerializer.SerializeToNode(Activator.CreateInstance(typeof(GameServer).GetNestedType("AuctionState",BindingFlags.NonPublic)!,nonPublic:true)!)!;
void SamePhysical(JsonNode a,JsonNode b){
    foreach(string k in new[]{"Revision","Globals","Accounts","Characters"})Same(a[k]!,b[k]!);
    JsonArray Other(JsonNode image)=>new(image["Documents"]!.AsArray().Where(v=>v!["Key"]!.GetValue<string>()!="auction-mailbox").Select(v=>v!.DeepClone()).ToArray());
    Same(Other(a),Other(b));
}
void FirstMail(JsonNode image,DateTimeOffset start,DateTimeOffset end,int day){
    var auction=Auction(image)!;
    var days=auction["AssaultGiftDays"]!.AsObject();
    Need(days.Count==1&&days[owner]!.GetValue<int>()==day,"exact own account daily receipt");
    var mails=auction["Mails"]!.AsArray();Need(mails.Count==1,"one actual source unclaimed own mail");
    var m=mails[0]!;
    Need(m["ToAccount"]!.GetValue<string>()==owner&&Number(m,"ToCharId")==role.Id&&
        m["Sender"]!.GetValue<string>()=="AT-SO步行者"&&m["Title"]!.GetValue<string>()=="合金战士初上阵"&&
        m["Body"]!.GetValue<string>()=="合金战士初上阵活动奖励已送达， 请注意查收。"&&
        Number(m,"Gold")==0&&Number(m,"Cera")==0&&!m["Read"]!.GetValue<bool>()&&!m["Claimed"]!.GetValue<bool>()&&!m["GoldClaimed"]!.GetValue<bool>()&&!m["Saved"]!.GetValue<bool>(),"actual first role only original mail");
    long created=Number(m,"CreatedAt"),expiryBase=Number(m,"ExpiresAt")-30*86400;
    Need(created>=start.ToUnixTimeSeconds()&&created<=end.ToUnixTimeSeconds()&&expiryBase>=created&&expiryBase<=end.ToUnixTimeSeconds(),"original real mail time and expiry");
    Need(m["Items"]!.AsArray().Count==1&&Number(m["Items"]![0]!,"ItemId")==490024725&&Number(m["Items"]![0]!,"Count")==1&&
        !m["Items"]![0]!["Claimed"]!.GetValue<bool>(),"one exact original gift box, not opened");
}
void ExactClaim(JsonNode before,JsonNode after,int day,DateTimeOffset start,DateTimeOffset end){
    SamePhysical(before,after);FirstMail(after,start,end,day);
    var original=Auction(before)??SourceDefault(); // passive source constructor only, never persisted by test
    var expected=original.DeepClone();var actual=Auction(after)!;
    Need(original["AssaultGiftDays"]!.AsObject().Count==0&&original["Mails"]!.AsArray().Count==0,"fresh source daily receipt and mailbox");
    long next=Number(original,"NextId");Need(Number(actual,"NextId")==next+1&&Number(actual["Mails"]![0]!,"Id")==next,"exact one source mail allocation");
    expected["NextId"]=actual["NextId"]!.DeepClone();expected["AssaultGiftDays"]![owner]=day;
    expected["Mails"]=actual["Mails"]!.DeepClone();Same(expected,actual);
    long? DocRev(JsonNode image)=>image["Documents"]!.AsArray().FirstOrDefault(v=>v!["Key"]!.GetValue<string>()=="auction-mailbox")?["Revision"]?.GetValue<long>();
    Need(DocRev(after)==(DocRev(before)??0)+1,"one original durable claim document commit");
}
async Task Exit(Peer peer,CharRow selected){
    using var token=new CancellationTokenSource(TimeSpan.FromSeconds(20));
    await peer.Send(3,[0],token.Token);var ack=await peer.Read(token.Token);
    Need(Key(ack,1,3)&&ack.AsSpan(16).SequenceEqual(new byte[]{1,0,0,0,0}),"normal original exit");
    byte[] one=new byte[1];Need(await peer.Client.GetStream().ReadAsync(one,token.Token)==0,"normal socket closed");
    long retirement=Environment.TickCount64;
    while(online.ContainsKey(selected.Id)&&Environment.TickCount64-retirement<5000)await Task.Delay(20);
    Need(online.Count==0,"normal owner retired");
}
try{
    int day=DayNow();
    DateTimeOffset grantedStart=default,grantedEnd=default;
    JsonNode granted;
    using(var first=await Authenticate("first-auth")){
        await SelectReady(first,role,false);
        var closed=Capture();Need(OwnReceipt()==null,"no original account daily receipt");
        Reply("closed",await first.Exchange(1405,[]),1405,false,null);Same(closed,Capture());
        Configure(true,role);
        var enabled=await first.Exchange(1715,new byte[16]);
        Need(enabled.Any(f=>Key(f,1,1715)&&f[16]==1)&&enabled.Count(f=>Key(f,0,1340)&&Body(f).SequenceEqual(new byte[]{0}))==1&&OwnReceipt()==null,"actual unclaimed source panel");
        var baseline=Capture();Same(closed,baseline);
        Reply("invalid",await first.Exchange(1405,[1]),1405,false,0);Same(baseline,Capture());
        void Sql(string command){using var q=new MySqlCommand(command,sql);q.ExecuteNonQuery();}
        Console.WriteLine("CSHARP_ASSAULT_CROSS_ROLE_STAGE:rollback");
        Sql("CREATE TRIGGER assault_cross_role_insert_fault AFTER INSERT ON cn100_documents FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='isolated claim rollback'");
        Sql("CREATE TRIGGER assault_cross_role_update_fault AFTER UPDATE ON cn100_documents FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='isolated claim rollback'");
        try{
            Reply("rollback",await first.Exchange(1405,[]),1405,false,0);Same(baseline,Capture());Need(OwnReceipt()==null,"failed save no account receipt");
        }finally{Sql("DROP TRIGGER assault_cross_role_insert_fault");Sql("DROP TRIGGER assault_cross_role_update_fault");}
        Console.WriteLine("CSHARP_ASSAULT_CROSS_ROLE_STAGE:actual-first-claim");
        grantedStart=DateTimeOffset.UtcNow;
        Reply("first-claim",await first.Exchange(1405,[]),1405,true,1);grantedEnd=DateTimeOffset.UtcNow;
        granted=Capture();ExactClaim(baseline,granted,day,grantedStart,grantedEnd);
        Reply("first-repeat",await first.Exchange(1405,[]),1405,false,1);Same(granted,Capture());
        await Exit(first,role);
    }
    using(var other=await Authenticate("second-auth")){
        await SelectReady(other,second,true);Need(DayNow()==day&&OwnReceipt()!.GetValue<int>()==day,"durable same-day account receipt for other actual own role");
        var otherBaseline=Capture();
        Same(Auction(granted)!,Auction(otherBaseline)!);FirstMail(otherBaseline,grantedStart,grantedEnd,day);
        Console.WriteLine("CSHARP_ASSAULT_CROSS_ROLE_STAGE:second-role-denials");
        Reply("second-legacy",await other.Exchange(680,Legacy()),680,false,1);Same(otherBaseline,Capture());
        Reply("second-native",await other.Exchange(1405,[]),1405,false,1);Same(otherBaseline,Capture());
        await Exit(other,second);
    }
    using(var fresh=await Authenticate("fresh-first-auth")){
        await SelectReady(fresh,role,true);Need(DayNow()==day&&OwnReceipt()!.GetValue<int>()==day,"same day receipt persists after authentic relogin");
        var freshBaseline=Capture();Same(Auction(granted)!,Auction(freshBaseline)!);
        Reply("fresh-legacy",await fresh.Exchange(680,Legacy()),680,false,1);Same(freshBaseline,Capture());
        FirstMail(freshBaseline,grantedStart,grantedEnd,day);
        Configure(false,role);
        var reclosed=await fresh.Exchange(1715,new byte[16]);Need(!reclosed.Any(f=>Key(f,0,1340)),"reclosed status absent");
        Same(freshBaseline,Capture());Reply("reclosed",await fresh.Exchange(1405,[]),1405,false,null);Same(freshBaseline,Capture());
        await Exit(fresh,role);
    }
    Need(online.Count==0&&DayNow()==day,"all generated own roles retired same day");
    var receiptPath=Environment.GetEnvironmentVariable("A027_SOURCE_RECEIPT");
    if(receiptPath!=null){
        string expected=Path.Combine(dir,"assault-cross-role.json");
        Need(Path.GetFullPath(receiptPath)==expected&&!File.Exists(expected)&&sourceCases.Count==9,"exclusive private exact source packet receipt");
        using var receipt=new FileStream(expected,FileMode.CreateNew,FileAccess.Write,FileShare.None);
        JsonSerializer.Serialize(receipt,new{SourceCommit=Pin,RustCommit=Env("RUST_COMMIT"),Scope="original-own-two-role-assault-gift-daily-receipt",
            ActualSourceTcp=true,GeneratedOwnAccount=true,WholePhysicalVerified=true,ServiceDay=day,Cases=sourceCases});
    }
    Console.WriteLine("CSHARP_ASSAULT_CROSS_ROLE_PASS real_auth=3 own_roles=2 one_account_receipt=1 first_role_mail=1 item=490024725 count=1 rollback=1 cross_role_native_denied=1 cross_role_legacy_denied=1 fresh_denied=1 no_attachment_claim_potion_wallet_bag=true");
}finally{authHost.Stop();stop.Cancel();listener.Stop();await authLoop;await gameLoop;}
sealed class Peer:IDisposable
{
    public TcpClient Client{get;}=new();
    ushort sequence;
    public async Task<byte[]> Read(CancellationToken token)=>await Wire.ReadServerFrameAsync(Client.GetStream(),token);
    public async Task Send(ushort opcode,byte[] body,CancellationToken token){byte[] frame=new byte[13+body.Length];frame[0]=1;BinaryPrimitives.WriteUInt16LittleEndian(frame.AsSpan(1),opcode);BinaryPrimitives.WriteInt32LittleEndian(frame.AsSpan(3),frame.Length);BinaryPrimitives.WriteUInt16LittleEndian(frame.AsSpan(11),sequence++);body.CopyTo(frame,13);BinaryPrimitives.WriteUInt32LittleEndian(frame.AsSpan(7),Wire.Checksum(frame.AsSpan(11)));await Client.GetStream().WriteAsync(frame,token);}
    public async Task<byte[][]> Exchange(ushort opcode,byte[] body){using var token=new CancellationTokenSource(TimeSpan.FromSeconds(30));await Send(opcode,body,token.Token);await Send(637,[],token.Token);var frames=new List<byte[]>();for(int i=0;i<512;i++){var f=await Read(token.Token);if(f[0]==1&&BinaryPrimitives.ReadUInt16LittleEndian(f.AsSpan(1))==637)return frames.ToArray();frames.Add(f);}throw new InvalidOperationException("Source read-only barrier missing");}
    public void Dispose()=>Client.Dispose();
}
