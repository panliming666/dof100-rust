using FreshRoot;
using MySqlConnector;
using System.Buffers.Binary;
using System.Collections.Concurrent;
using System.Net;
using System.Net.Sockets;
using System.Reflection;
using System.Text;
using System.Text.Json;
using System.Text.Json.Nodes;
using System.Text.RegularExpressions;

// Source-only ordinary paid permanent grade-one avatar disjoint fixture. No production edits,
// activity opening, new item authority or external server. Snapshot evidence
// is private synthetic data and must never be uploaded or printed.
const BindingFlags Hidden=BindingFlags.Instance|BindingFlags.NonPublic;
const uint item=39000, product=120038;
const int price=1320;
bool paidOnly=args.Length==2&&args[1]=="--paid-only";
string phase="arguments";
try{
if(args.Length!=1&&!paidOnly)throw new ArgumentException("Explicit private evidence output required");
phase="pins";
var source=Environment.GetEnvironmentVariable("SOURCE_COMMIT")!;
var rust=Environment.GetEnvironmentVariable("RUST_COMMIT")!;
if(source!="fd72e69992bcdf9cf46257469944832420df8a28"||!Regex.IsMatch(rust,"^[a-f0-9]{40}$"))
    throw new InvalidDataException("Pinned source and native commits");
phase="fixture-config";
var connection=Environment.GetEnvironmentVariable("CN100_MYSQL_CONNECTION")!;
var dbUser=Environment.GetEnvironmentVariable("RUST_AUTH_TEST_USER")!;
var owner=Environment.GetEnvironmentVariable("CN100_TEST_GAME_OWNER")!;
var password=Environment.GetEnvironmentVariable("CN100_TEST_GAME_PASSWORD")!;
var mac=Environment.GetEnvironmentVariable("CN100_TEST_GAME_MAC")!;
var options=new MySqlConnectionStringBuilder(connection);
if(options.Server!="127.0.0.1"||options.Port!=33360||options.UserID!=dbUser||
    !Regex.IsMatch(dbUser,"^cn100_audit_[0-9a-f]{12}$")||
    !Regex.IsMatch(options.Database,"^dnf100_avatar_disjoint_paid_source_[0-9]+$")||
    !Regex.IsMatch(options.Password,"^[0-9a-f]{48}$")||
    !Regex.IsMatch(owner,"^fixture_[0-9a-f]{12}$")||
    !Regex.IsMatch(password,"^[0-9a-f]{48}$")||!Regex.IsMatch(mac,"^[0-9a-f]{12}$"))
    throw new InvalidDataException("Dedicated source fixture only");
phase="source-init";
Encoding.RegisterProvider(CodePagesEncodingProvider.Instance);
var dir=Path.GetDirectoryName(Path.GetFullPath(args[0]))!;
Directory.CreateDirectory(dir);
var config=new AppConfig();
CharStore.InitializeMySql(config);
var log=new FileLog(Path.Combine(dir,"source-log"));
var worldDir=Path.Combine(dir,"source-world");
var store=new CharStore(config,log,worldDir);
if(store.Counts()!=(0,0)||!store.CreateAccount(owner,password))
    throw new InvalidDataException("Fresh generated source account required");

phase="source-definition";
if(!CashShopCatalog.TryGetAvatar(product,out var offer)||offer==null||offer.Item!=item||offer.Period!=3||offer.Cera!=price||GiftCatalog.AvatarSlot(item)!=0||MayRewardsCN.PandaOutfit(item))
    throw new InvalidDataException("Original ordinary permanent avatar offer");
var lazy=typeof(EmblemRecipesCN).GetField("Source",BindingFlags.Static|BindingFlags.NonPublic)!.GetValue(null)!;
var rules=JsonSerializer.SerializeToElement(lazy.GetType().GetProperty("Value")!.GetValue(lazy)!);
var group=rules.GetProperty("Weighted").GetProperty("490701272");
var picks=group.GetProperty("Picks").EnumerateArray().ToArray();
var pool=rules.GetProperty("Pools").GetProperty("490701269").EnumerateArray().Select(v=>v.GetUInt32()).ToArray();
if(group.GetProperty("Draws").GetInt32()!=4||picks.Length!=1||picks[0].GetProperty("Booster").GetInt32()!=490701269||picks[0].GetProperty("Weight").GetInt32()!=100||pool.Length!=40||pool.Distinct().Count()!=40||
   rules.GetProperty("Extra").TryGetProperty("490701272",out _)||rules.GetProperty("Extra").TryGetProperty("490701269",out _)||pool.Any(id=>id==EmblemRecipesCN.Fragments||rules.GetProperty("Grades").GetProperty(id.ToString()).GetInt32()!=2||FestivalSupplies.EventOf(id)!=0||CharStore.CategoryRange(id)!=(289,344)))
    throw new InvalidDataException("Original grade-one ordinary four-draw pool");
phase="source-role";
// Only a controlled prior plain balance is set using original save. The
// avatar, emblems, quests, activities and title actions are not seeded.
var created=store.CreateCharacter(owner,"AvatarFixture",0,0,0)!;
if(created.Job!=0||created.Level!=1||CharStore.GetCera(created)!=0||CharStore.GetAvatarInventory(created).Count!=0||!AvatarOptionRules.CanWear(created,item,0)||!AvatarOptionRules.CanPurchase(created,item,0)||AvatarServices.DisjointGrade(created,item,0)!=1||CharStore.GetInventory(created).Any(i=>pool.Contains((uint)i.ItemId)))
    throw new InvalidDataException("Original normal creation and eligible ordinary avatar metadata");
var wallet=JsonNode.Parse(created.StateJson)!.AsObject();wallet["cera"]=price;
var commit=typeof(CharStore).GetMethod("CommitCharacterState",Hidden,null,[typeof(CharRow),typeof(string),typeof(int)],null)!;
created=(CharRow?)commit.Invoke(store,[created,wallet.ToJsonString(),created.Level])??throw new InvalidDataException("Original controlled wallet save");
if(CharStore.GetCera(created)!=price||CharStore.GetAvatarInventory(created).Count!=0)throw new InvalidDataException("Controlled prior balance only");

phase="source-sql";
using var sql=new MySqlConnection(connection);
sql.Open();
string Scalar(string command){using var q=new MySqlCommand(command,sql);return q.ExecuteScalar()?.ToString()??throw new InvalidDataException("Source scalar missing");}
string[] Rows(string command){using var q=new MySqlCommand(command,sql);using var r=q.ExecuteReader();var rows=new List<string>();while(r.Read())rows.Add(r.GetString(0));return rows.ToArray();}
object Capture(){
    var accounts=Rows("SELECT snapshot_json FROM cn100_accounts ORDER BY ordinal_value,account_id");
    var roles=Rows("SELECT snapshot_json FROM cn100_characters ORDER BY ordinal_value,character_id");
    var docs=new List<object>();
    using(var q=new MySqlCommand("SELECT document_key,revision,payload FROM cn100_documents ORDER BY document_key",sql))
    using(var r=q.ExecuteReader())while(r.Read())docs.Add(new{Key=r.GetString(0),Revision=r.GetInt64(1),Raw=r.GetString(2)});
    return new{Revision=long.Parse(Scalar("SELECT revision FROM cn100_world WHERE singleton=1")),Globals=Scalar("SELECT globals_json FROM cn100_world WHERE singleton=1"),Accounts=accounts,Characters=roles,Documents=docs};
}
string Physical()=>JsonSerializer.Serialize(Capture());
long Revision()=>long.Parse(Scalar("SELECT revision FROM cn100_world WHERE singleton=1"));
CharRow Row()=>store.FindCharacter(created.Id)??throw new InvalidDataException("Source current row");
JsonObject State()=>JsonNode.Parse(Row().StateJson)!.AsObject();
long Now()=>DateTimeOffset.UtcNow.ToUnixTimeMilliseconds();
void Sql(string command){using var q=new MySqlCommand(command,sql);q.ExecuteNonQuery();}
byte[] Buy(byte period=3){var body=new byte[19];body[2]=1;body[6]=period;BitConverter.GetBytes(product).CopyTo(body,7);return body;}
byte[] Disjoint(ushort slot,uint template=item)=>[..BitConverter.GetBytes(slot),..BitConverter.GetBytes(template)];
JsonNode Snap(object value)=>JsonSerializer.SerializeToNode(value)!;
void Need(bool value){if(!value)throw new InvalidDataException("Original ordinary paid avatar lifecycle");}
var entries=new List<object>();
var cases=new List<object>();

phase="source-listeners";
AuthPending pending=new();
var stop=new CancellationTokenSource();
var auth=new AuthHttpHost(store,log,pending,IPAddress.Loopback);
var authLoop=auth.RunAsync(stop.Token);
var listener=new TcpListener(IPAddress.Loopback,0);
listener.Start();
var game=new GameServer(config,store,log,pending);
var gameLoop=game.RunAsync(listener,stop.Token);
GameSession CurrentSession(){
    var online=(ConcurrentDictionary<int,GameSession>)typeof(GameServer).GetField("_online",Hidden)!.GetValue(game)!;
    if(!online.TryGetValue(created.Id,out var session)||session.Account!=owner||session.Selected?.Id!=created.Id)
        throw new InvalidDataException("Original current owner session");
    return session;
}
ushort seq=0;
byte[] Packet(ushort op,byte[] body){
    var frame=new byte[13+body.Length];frame[0]=1;
    BinaryPrimitives.WriteUInt16LittleEndian(frame.AsSpan(1),op);
    BinaryPrimitives.WriteInt32LittleEndian(frame.AsSpan(3),frame.Length);
    BinaryPrimitives.WriteUInt16LittleEndian(frame.AsSpan(11),seq++);
    body.CopyTo(frame,13);
    BinaryPrimitives.WriteUInt32LittleEndian(frame.AsSpan(7),Wire.Checksum(frame.AsSpan(11)));
    return frame;
}
async Task<byte[]> Read(NetworkStream stream){
    using var timeout=new CancellationTokenSource(TimeSpan.FromSeconds(30));
    return await Wire.ReadServerFrameAsync(stream,timeout.Token);
}
bool Key(byte[] f,byte cls,ushort op)=>f[0]==cls&&BitConverter.ToUInt16(f,1)==op;
async Task<byte[][]> Barrier(NetworkStream stream,ushort op,byte[] body,int notices=1){
    await stream.WriteAsync(Packet(op,body).Concat(Packet(469,[])).ToArray());
    var frames=new List<byte[]>();int seen=0;
    for(int i=0;i<500;i++){var f=await Read(stream);frames.Add(f);if(Key(f,0,402)&&++seen==notices)break;}
    if(seen!=notices||!Key(frames[^1],0,402))throw new InvalidDataException("Source ordinary barrier");
    return frames.ToArray();
}
async Task<TcpClient> Join(string label){
    seq=0;
    var body=JsonSerializer.SerializeToUtf8Bytes(new{account=owner,password,mac});
    using(var tcp=new TcpClient()){
        await tcp.ConnectAsync(IPAddress.Loopback,AuthHttpHost.Port);
        using var stream=tcp.GetStream();
        var request=Encoding.ASCII.GetBytes($"POST /auth/login HTTP/1.1\r\nHost: localhost\r\nContent-Length: {body.Length}\r\nConnection: close\r\n\r\n");
        await stream.WriteAsync(request);await stream.WriteAsync(body);
        using var response=new MemoryStream();await stream.CopyToAsync(response);
        if(!Encoding.ASCII.GetString(response.ToArray()).StartsWith("HTTP/1.1 200"))
            throw new InvalidDataException("Source generated owner auth");
    }
    var client=new TcpClient();await client.ConnectAsync((IPEndPoint)listener.LocalEndpoint);
    var wire=client.GetStream();
    if(!Key(await Read(wire),1,1))throw new InvalidDataException("Source greeting");
    await wire.WriteAsync(Packet(585,new byte[8].Concat(Encoding.ASCII.GetBytes(mac)).ToArray()).Concat(Packet(8,[])).ToArray());
    var roster=new List<byte[]>();
    for(int i=0;i<30;i++){var f=await Read(wire);roster.Add(f);if(Key(f,0,1767))break;}
    if(!roster.Any(f=>Key(f,0,2))||!Key(roster[^1],0,1767))
        throw new InvalidDataException("Source actual roster");
    var mid=new List<byte>();var name=Encoding.ASCII.GetBytes(owner);
    Wire.PutU32(mid,(uint)name.Length);mid.AddRange(name);mid.Add(0);Wire.PutU32(mid,0);
    mid.Add(0);Wire.PutU32(mid,0);Wire.PutU32(mid,512);mid.AddRange(new byte[512+12+2]);
    await wire.WriteAsync(Packet(1,mid.ToArray()));
    var login=await Read(wire);
    if(!Key(login,1,1)||login[16]!=1)throw new InvalidDataException("Source actual C1 owner");
    var selection=await Barrier(wire,4,[0,0],2);
    if(!selection.Any(f=>Key(f,1,4)&&f[16]==1))throw new InvalidDataException("Source actual C4 owner");
    var ready=await Barrier(wire,1715,new byte[16]);
    var online=(ConcurrentDictionary<int,GameSession>)typeof(GameServer).GetField("_online",Hidden)!.GetValue(game)!;
    if(!online.TryGetValue(created.Id,out var session)||session.Account!=owner||session.Selected?.Id!=created.Id||
        session.Phase!="Town"||!session.BackpackInitSent||session.EntryQuestSyncPending)
        throw new InvalidDataException("Source current ordinary avatar owner");
    if(game.Activities.Read().MasterEnabled)throw new InvalidDataException("Original default activities must remain disabled");
    entries.Add(new{Label=label,Selection=selection,Ready=ready,After=Capture()});
    return client;
}
async Task Exit(TcpClient client){
    var wire=client.GetStream();await wire.WriteAsync(Packet(3,[0]));
    var f=await Read(wire);
    if(!Key(f,1,3))throw new InvalidDataException("Source clean exit");
    using var timeout=new CancellationTokenSource(TimeSpan.FromSeconds(15));
    if(await wire.ReadAsync(new byte[1],timeout.Token)!=0)throw new InvalidDataException("Source exit did not close");
}
async Task Restart(){
    auth.Stop();stop.Cancel();listener.Stop();
    await authLoop;await gameLoop;stop.Dispose();
    store=new CharStore(config,log,worldDir);pending=new AuthPending();
    auth=new AuthHttpHost(store,log,pending,IPAddress.Loopback);stop=new CancellationTokenSource();
    authLoop=auth.RunAsync(stop.Token);listener=new TcpListener(IPAddress.Loopback,0);listener.Start();
    game=new GameServer(config,store,log,pending);gameLoop=game.RunAsync(listener,stop.Token);
}
async Task<byte[][]> Step(TcpClient client,string label,ushort op,byte[] body,bool saved,Action verify){
    var before=Capture();var raw=Physical();var revision=Revision();var at=Now();
    var frames=await Barrier(client.GetStream(),op,body);
    var ack=frames.Single(f=>Key(f,1,op));
    Need((ack[16]==1)==saved);
    if(saved)Need(Revision()==revision+1);
    else Need(Physical()==raw);
    verify();
    cases.Add(new{Label=label,Opcode=op,Body=body,Frames=frames,Before=before,After=Capture(),Now=at,End=Now(),Saved=saved});
    return frames;
}

phase="initial";
try{
    var initial=Capture();
    using(var client=await Join("first")){
        var current=CurrentSession();
        Need(current.Selected!.Job==0&&current.Selected.Level==1&&!game.Activities.Read().MasterEnabled&&CharStore.GetCera(Row())==price&&CharStore.GetAvatarInventory(Row()).Count==0);
        var beforeBuy=Row();var beforeBuyState=State();
        phase="wrong-period";
        await Step(client,"wrong-period",64,Buy(1),false,()=>Need(CharStore.GetCera(Row())==price&&CharStore.GetAvatarInventory(Row()).Count==0));
        phase="paid-avatar";
        long start=Now()/1000;var physicalBeforePay=Snap(Capture());
        var paidFrames=await Step(client,"paid-avatar",64,Buy(),true,()=>{
            var avatars=CharStore.GetAvatarInventory(Row());Need(CharStore.GetCera(Row())==0&&avatars.Count==1&&avatars[0].Slot==0&&avatars[0].ItemId==item&&avatars[0].Period==3&&avatars[0].Count==1&&avatars[0].Ability==0&&avatars[0].PurchasedAt>=start&&avatars[0].PurchasedAt<=Now()/1000&&CharStore.GetInventory(Row()).SequenceEqual(CharStore.GetInventory(beforeBuy))&&CharStore.GetGold(Row())==CharStore.GetGold(beforeBuy));
            var expected=(JsonObject)beforeBuyState.DeepClone();expected["cera"]=0;expected["avatar_inventory"]=State()["avatar_inventory"]!.DeepClone();
            Need(JsonNode.DeepEquals(expected,State()));
        });
        Need(paidFrames.Any(f=>Key(f,0,916))&&paidFrames.Any(f=>Key(f,0,53)));
        var physicalAfterPay=Snap(Capture());
        var expectedGlobals=JsonNode.Parse(physicalBeforePay["Globals"]!.GetValue<string>())!.AsObject();
        Need(expectedGlobals["AccountCera"]?[owner]?.GetValue<int>()==price);
        expectedGlobals["AccountCera"]![owner]=0;
        Need(JsonNode.DeepEquals(expectedGlobals,JsonNode.Parse(physicalAfterPay["Globals"]!.GetValue<string>()))&&JsonNode.DeepEquals(physicalBeforePay["Accounts"],physicalAfterPay["Accounts"])&&JsonNode.DeepEquals(physicalBeforePay["Documents"],physicalAfterPay["Documents"]));
        var held=CharStore.GetAvatarInventory(Row()).Single();ushort slot=checked((ushort)held.Slot);
        var paidRow=Row();
        Need(AvatarServices.DisjointGrade(paidRow,item,held.Ability)==1&&CharStore.AvatarTints(paidRow).Count==0&&CharStore.GetInventory(paidRow).All(i=>!pool.Contains((uint)i.ItemId)));
        phase="second-unfunded";
        await Step(client,"second-unfunded",64,Buy(),false,()=>Need(CharStore.GetAvatarInventory(Row()).SequenceEqual(CharStore.GetAvatarInventory(paidRow))));
        if(paidOnly){
            phase="paid-relogin";
            await Exit(client);await Restart();
            using var fresh=await Join("paid-fresh");
            Need(CharStore.GetAvatarInventory(Row()).SequenceEqual(CharStore.GetAvatarInventory(paidRow))&&CharStore.GetCera(Row())==0);
            await Step(fresh,"fresh-unfunded",64,Buy(),false,()=>Need(CharStore.GetAvatarInventory(Row()).SequenceEqual(CharStore.GetAvatarInventory(paidRow))));
            await Exit(fresh);
        }else{
        phase="malformed-disjoint";
        await Step(client,"malformed-disjoint",202,Disjoint(slot)[..5],false,()=>Need(CharStore.GetAvatarInventory(Row()).SequenceEqual(CharStore.GetAvatarInventory(paidRow))));
        phase="wrong-avatar";
        await Step(client,"wrong-avatar",202,Disjoint(slot,item+1),false,()=>Need(CharStore.GetAvatarInventory(Row()).SequenceEqual(CharStore.GetAvatarInventory(paidRow))));
        phase="source-rollback";
        Sql("CREATE TRIGGER avatar_disjoint_fault BEFORE UPDATE ON cn100_world FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='synthetic avatar disjoint failure'");
        try{
            await Step(client,"source-rollback",202,Disjoint(slot),false,()=>Need(CharStore.GetAvatarInventory(Row()).SequenceEqual(CharStore.GetAvatarInventory(paidRow))));
        }finally{Sql("DROP TRIGGER avatar_disjoint_fault");}
        phase="disjoint";
        var before=Capture();var prior=State();var bag=CharStore.GetInventory(paidRow);
        var frames=await Step(client,"disjoint",202,Disjoint(slot),true,()=>{
            var after=Row();var currentBag=CharStore.GetInventory(after);
            var added=currentBag.Where(i=>pool.Contains((uint)i.ItemId)).ToArray();
            Need(CharStore.GetCera(after)==0&&CharStore.GetGold(after)==CharStore.GetGold(paidRow)&&CharStore.GetAvatarInventory(after).Count==0&&added.Length is >=1 and <=4&&added.Sum(i=>i.Count)==4&&added.Select(i=>i.ItemId).Distinct().Count()==added.Length&&added.Select(i=>i.Slot).SequenceEqual(Enumerable.Range(289,added.Length))&&currentBag.Where(i=>!pool.Contains((uint)i.ItemId)).SequenceEqual(bag));
            var expected=(JsonObject)prior.DeepClone();expected["avatar_inventory"]=new JsonArray();expected["inventory"]=State()["inventory"]!.DeepClone();
            Need(JsonNode.DeepEquals(expected,State())&&CharStore.AvatarTints(after).Count==0&&!game.Activities.Read().MasterEnabled);
        });
        phase="disjoint-wire";
        var ack=frames.Single(f=>Key(f,1,202)).AsSpan(16).ToArray();
        var gained=CharStore.GetInventory(Row()).Where(i=>pool.Contains((uint)i.ItemId)).ToArray();
        Need(ack.Length==5+10*gained.Length&&BitConverter.ToUInt16(ack,1)==slot&&BitConverter.ToUInt16(ack,3)==gained.Length);
        for(int i=0;i<gained.Length;i++){int at=5+i*10;Need(BitConverter.ToUInt16(ack,at)==gained[i].Slot&&BitConverter.ToUInt32(ack,at+2)==gained[i].ItemId&&BitConverter.ToUInt32(ack,at+6)==gained[i].Count);}
        Need(frames.Any(f=>Key(f,0,14))&&JsonNode.DeepEquals(Snap(before)["Accounts"],Snap(Capture())["Accounts"])&&JsonNode.DeepEquals(Snap(before)["Documents"],Snap(Capture())["Documents"])&&JsonNode.DeepEquals(Snap(before)["Globals"],Snap(Capture())["Globals"]));

        phase="repeat";
        await Step(client,"repeat",202,Disjoint(slot),false,()=>Need(CharStore.GetAvatarInventory(Row()).Count==0));
        phase="relogin";
        await Exit(client);await Restart();
        using var fresh=await Join("fresh");Need(CharStore.GetAvatarInventory(Row()).Count==0&&CharStore.GetCera(Row())==0&&CharStore.GetInventory(Row()).Where(i=>pool.Contains((uint)i.ItemId)).SequenceEqual(gained));
        await Step(fresh,"fresh-repeat",202,Disjoint(slot),false,()=>Need(CharStore.GetAvatarInventory(Row()).Count==0));
        await Exit(fresh);
        }
    }
    phase="evidence";
    File.WriteAllBytes(args[0],JsonSerializer.SerializeToUtf8Bytes(new{SourceCommit=source,RustCommit=rust,Owner=owner,Initial=initial,Entries=entries,Cases=cases,Final=Capture(),ControlledBalanceOnly=true,PaidOrdinaryAvatar=true,PaidOnly=paidOnly,Complete=true}));
}
finally{
    auth.Stop();stop.Cancel();listener.Stop();await authLoop;await gameLoop;stop.Dispose();
}
    if(paidOnly)Console.WriteLine("CSHARP_AVATAR_PAID_ONLY_PASS controlled-balance=1 paid-C64=1 ordinary-grade1=1 repeat=1 reload=1");
    else Console.WriteLine("CSHARP_AVATAR_DISJOINT_PAID_PASS controlled-balance=1 paid-C64=1 ordinary-grade1=1 C202=1 draws=4 source-pool=40 rollback=1 repeat=1 reload=1 title-pass-noop=1");
}
catch(Exception ex){
    // Output only fixed exception class names, never original messages,
    // connection parameters, stack traces, or private state.
    var cause=ex is TargetInvocationException {InnerException: not null} ? ex.InnerException : ex;
    var kind=cause switch{
        MySqlException => "mysqlexception",
        InvalidDataException => "invaliddataexception",
        ArgumentException => "argumentexception",
        TargetParameterCountException => "targetparametercountexception",
        InvalidOperationException => "invalidoperationexception",
        NullReferenceException => "nullreferenceexception",
        SocketException => "socketexception",
        OperationCanceledException => "operationcanceledexception",
        IOException => "ioexception",
        FormatException => "formatexception",
        TypeInitializationException => "typeinitializationexception",
        _ => "other"
    };
    Console.WriteLine($"CSHARP_AVATAR_DISJOINT_PAID_FAIL phase={phase} kind={kind}");
    Environment.ExitCode=1;
}
