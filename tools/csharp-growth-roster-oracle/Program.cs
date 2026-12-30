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

// Original source only: genuine generated own ordinary role, real source
// authentication and CharacterList C8 (never C4). Exact lawful original
// 2107 growth selection roster registration only, no run, conversion,
// reward, task progress, deletion, or synthetic role/state.
const BindingFlags Private=BindingFlags.Instance|BindingFlags.NonPublic;
const string Pin="fd72e69992bcdf9cf46257469944832420df8a28";
void Need(bool ok,string stage){if(!ok)throw new InvalidOperationException("Original growth roster designation invariant: "+stage);}
Need(args.Length==1&&Environment.GetEnvironmentVariable("SOURCE_COMMIT")==Pin,"exact source/private directory");
Need(Regex.IsMatch(Environment.GetEnvironmentVariable("RUST_COMMIT")??"","^[0-9a-f]{40}$"),"exact native reference");
string Env(string key)=>Environment.GetEnvironmentVariable(key)??throw new InvalidOperationException("Generated fixture required");
string connection=Env("CN100_MYSQL_CONNECTION"),dbUser=Env("RUST_AUTH_TEST_USER");
var options=new MySqlConnectionStringBuilder(connection);
Need(Regex.IsMatch(dbUser,"^audit_[0-9a-f]{12}$")&&options.Server=="127.0.0.1"&&options.Port==33360&&options.UserID==dbUser&&Regex.IsMatch(options.Database,"^dnf100_growth_roster_source_[0-9]+$"),"isolated original MySQL");
var owner=Env("CN100_TEST_GAME_OWNER");var password=Env("CN100_TEST_GAME_PASSWORD");var mac=Env("CN100_TEST_GAME_MAC");
Need(Regex.IsMatch(owner,"^fixture_[0-9a-f]{12}$")&&Regex.IsMatch(password,"^[0-9a-f]{48}$")&&Regex.IsMatch(mac,"^[0-9a-f]{12}$"),"generated original owner");
if(!OperatingSystem.IsLinux())throw new InvalidOperationException("Private fixture Linux only");
string suppliedTemp=Env("RUNNER_TEMP"),temp=Path.GetFullPath(suppliedTemp);
var dir=Path.GetFullPath(args[0]);var privateDir=new DirectoryInfo(dir);
Need(Path.IsPathFullyQualified(args[0])&&args[0]==dir&&Path.IsPathFullyQualified(suppliedTemp)&&suppliedTemp==temp&&
    Directory.Exists(temp)&&new DirectoryInfo(temp).LinkTarget==null&&privateDir.Exists&&privateDir.LinkTarget==null&&
    privateDir.Parent?.FullName==temp&&Regex.IsMatch(privateDir.Name,"^growth-roster-[a-zA-Z0-9]{6}$")&&
    !Directory.Exists(Path.Combine(dir,"world")),"private new fixture directory");
Need((File.GetUnixFileMode(dir)&(UnixFileMode.GroupRead|UnixFileMode.GroupWrite|UnixFileMode.GroupExecute|UnixFileMode.OtherRead|UnixFileMode.OtherWrite|UnixFileMode.OtherExecute))==0,"private fixture directory");
var config=new AppConfig();CharStore.InitializeMySql(config);
var log=new FileLog(Path.Combine(dir,"log"));var store=new CharStore(config,log,Path.Combine(dir,"world"));
Need(store.Counts()==(0,0)&&store.CreateAccount(owner,password),"fresh original account");
byte grow=CharStore.NormalizeCareer(2,1);
Need(grow==1&&SkillBranches.HasBranch(2,grow),"ordinary original creation branch");
var role=store.CreateCharacter(owner,"成长指定证",2,0,grow)??throw new InvalidOperationException("Original ordinary creation denied");
Need(role.AccountId==owner&&role.Job==2&&role.Level==1&&role.Slot==0&&CharStore.GetGrowType(role)==grow,"real original ordinary newborn");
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
const ushort GrowthEvent=2107;
Need(!initial.MasterEnabled&&!initial.Events.Single(e=>e.Id==GrowthEvent).Enabled,"original factory master and event closed");
Need(!BladeSongCatalog.IsOpen(initial),"source original growth gate closed");
var gameLoop=game.RunAsync(listener,stop.Token);
var online=(ConcurrentDictionary<int,GameSession>)typeof(GameServer).GetField("_online",Private)!.GetValue(game)!;
static ushort Op(byte[] f)=>BinaryPrimitives.ReadUInt16LittleEndian(f.AsSpan(1));
static bool Key(byte[] f,byte c,ushort op)=>f[0]==c&&Op(f)==op;
void Same(JsonNode before,JsonNode after)=>Need(JsonNode.DeepEquals(before,after),"read-only panel durable state");
void CurrentRoster(){
    var roster=store.ListCharacters(owner).ToArray();
    Need(online.Count==0&&roster.Length==1&&roster[0].Id==role.Id&&roster[0].AccountId==owner,"actual own sole roster with no selected online actor");
}
async Task<Peer> Connect(){var peer=new Peer();await peer.Client.ConnectAsync((IPEndPoint)listener.LocalEndpoint);using var timeout=new CancellationTokenSource(TimeSpan.FromSeconds(20));if(!Key(await peer.Read(timeout.Token),1,1))throw new InvalidOperationException("Original connection greeting required");return peer;}
async Task<Peer> Authenticate(string label){
    Console.WriteLine("CSHARP_GROWTH_ROSTER_STAGE:"+label);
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

async Task Exit(Peer peer){
    using var token=new CancellationTokenSource(TimeSpan.FromSeconds(20));
    await peer.Send(3,[0],token.Token);
    var ack=await peer.Read(token.Token);
    Need(Key(ack,1,3)&&ack.AsSpan(16).SequenceEqual(new byte[]{1,0,0,0,0}),"normal original exit");
    byte[] one=new byte[1];Need(await peer.Client.GetStream().ReadAsync(one,token.Token)==0,"normal socket closed");
    long retirement=Environment.TickCount64;
    while(online.ContainsKey(role.Id)&&Environment.TickCount64-retirement<5000)await Task.Delay(20);
    Need(online.Count==0,"normal owner retired");
}
void Configure(bool enabled){
    Console.WriteLine("CSHARP_GROWTH_ROSTER_STAGE:"+(enabled?"operator-enable":"operator-close"));
    var before=Capture();
    var prior=game.Activities.Read();
    var original=prior.Events.Single(e=>e.Id==GrowthEvent);
    var updated=game.Activities.Update(prior.Revision,enabled,prior.Events.Select(e=>e with{Enabled=enabled&&e.Id==GrowthEvent}).ToArray());
    var actual=updated.Events.Single(e=>e.Id==GrowthEvent);
    Need(updated.Revision==prior.Revision+1&&updated.MasterEnabled==enabled&&actual.Enabled==enabled&&
        actual.StartUtc==null&&actual.EndUtc==null&&original.StartUtc==null&&original.EndUtc==null&&updated.Events.Any(e=>e.Id==2403&&!e.Enabled)&&updated.Events.Where(e=>e.Enabled).All(e=>e.Id==GrowthEvent),"original isolated operator config only");
    Need(BladeSongCatalog.IsOpen(updated)==enabled,"actual original growth registration gate only");
    Same(before,Capture());
}
// All requests remain in CharacterList. No source role warm entry or
// pending welcome-reward processing is run by this fixture.
byte[] Request(uint index){
    var bytes=new byte[16];BinaryPrimitives.WriteUInt32LittleEndian(bytes,368);
    BinaryPrimitives.WriteUInt32LittleEndian(bytes.AsSpan(4),1);
    BinaryPrimitives.WriteUInt32LittleEndian(bytes.AsSpan(8),index);
    return bytes;
}
void Reply(byte[][] frames,bool ok){
    CurrentRoster();
    var actual=frames.Where(f=>Key(f,1,681)||Key(f,0,1588)).ToArray();
    byte[] ack=new byte[ok?45:47];ack[0]=(byte)(ok?1:0);
    if(!ok)BinaryPrimitives.WriteUInt16LittleEndian(ack.AsSpan(1),19);
    BinaryPrimitives.WriteUInt32LittleEndian(ack.AsSpan(ok?1:3),368);
    if(ok){
        byte[] roster=new byte[9];roster[1]=1;BinaryPrimitives.WriteUInt16LittleEndian(roster.AsSpan(6),1);
        Need(actual.Length==2&&Key(actual[0],0,1588)&&actual[0][15]==0&&actual[0].AsSpan(16).SequenceEqual(roster)&&Key(actual[1],1,681)&&actual[1][15]==0&&actual[1].AsSpan(16).SequenceEqual(ack),"original exact own designated N1588 and success ACK");
    }else Need(actual.Length==1&&Key(actual[0],1,681)&&actual[0][15]==0&&actual[0].AsSpan(16).SequenceEqual(ack),"original closed or invalid roster reject ACK");
    Need(!frames.Any(f=>f[0]==0&&Op(f) is 99 or 14 or 53 or 1589 or 2085 or 1587),"no Town progression/reward/asset or acceleration projection");
}
long Number(JsonNode v,string key)=>v[key]!.GetValue<long>();
void VerifyRegistration(JsonNode baseline,JsonNode after,JsonNode expectedState,DateTimeOffset start,DateTimeOffset end){
    Need(Number(after,"Revision")==Number(baseline,"Revision")+1,"one source world revision");
    foreach(string key in new[]{"Accounts","Characters","Documents"})Same(baseline[key]!,after[key]!);
    var beforeGlobals=JsonNode.Parse(baseline["Globals"]!.GetValue<string>())!;
    var afterGlobals=JsonNode.Parse(after["Globals"]!.GetValue<string>())!;
    Need(beforeGlobals["BladeSong"]!.AsObject().Count==0&&afterGlobals["BladeSong"]!.AsObject().Count==1,"only one generated own source registration");
    var state=afterGlobals["BladeSong"]![owner]!;
    long at=Number(state,"RegisteredAt");
    Need(at>=start.ToUnixTimeSeconds()&&at<=end.ToUnixTimeSeconds(),"actual source registration wall time");
    Need(Number(expectedState,"Revision")==0&&Number(expectedState,"CharId")==0&&Number(expectedState,"RosterIndex")==-1&&Number(expectedState,"InitialLevel")==0&&
        expectedState["Missions"]!.AsArray().Count==100&&expectedState["Missions"]!.AsArray().All(m=>Number(m!,"Progress")==0&&!m!["Claimed"]!.GetValue<bool>()),"actual original clean source default");
    // Test-only expected projection of the original public state read. No
    // RegisterCharacter/SaveBladeSong call and no import into the source.
    expectedState["Revision"]=1;expectedState["CharId"]=role.Id;expectedState["RosterIndex"]=0;expectedState["InitialLevel"]=1;
    expectedState["RegisteredAt"]=at;expectedState["RequiresAccelerationChoice"]=true;expectedState["AccelerationConfirmed"]=false;
    expectedState["AccelerationPrompt"]=0;expectedState["InfoFirstPending"]=true;expectedState["GrowthWelcomePending"]=true;
    Same(expectedState,state);
    Need(!state["FirstRewardSent"]!.GetValue<bool>()&&state["AdditionalCharacters"]==null&&!state["AccelerationConfirmed"]!.GetValue<bool>()&&
        Number(state,"ClaimedLevelReward")==0&&Number(state,"TrainLevel")==0&&Number(state,"TrainExp")==0&&state["GrowthEntries"]!.AsObject().Count==0,"no actual reward/choice/progress or other member");
    beforeGlobals["BladeSong"]![owner]=expectedState;
    // Source CommitMySqlWorld reads the durable baseline and calls
    // PrepareAccountCera, then PrepareMissingAccountCera. The actual
    // source diagnostic retry showed only AccountCera changed. This
    // ordinary freshly created current own role is physically zero Cera:
    // require the exact missing own zero -> authoritative own zero entry,
    // no foreign account or nonzero currency and no other global change.
    var durableRole=JsonSerializer.Deserialize<CharRow>(baseline["Characters"]!.AsArray().Single()!.GetValue<string>())
        ??throw new InvalidOperationException("Actual original durable role required");
    Need(baseline["Accounts"]!.AsArray().Count==1&&durableRole.Id==role.Id&&durableRole.AccountId==owner&&
        durableRole.Slot==0&&durableRole.Job==2&&durableRole.Level==1&&CharStore.GetCera(durableRole)==0,
        "actual sole ordinary current own durable zero Cera before source canonicalization");
    var priorWallet=beforeGlobals["AccountCera"]!.AsObject();
    var nextWallet=afterGlobals["AccountCera"]!.AsObject();
    Need(priorWallet.Count==0&&!priorWallet.ContainsKey(owner)&&nextWallet.Count==1&&
        nextWallet[owner]?.GetValue<int>()==0,"exact source own missing zero Cera -> own zero authority only");
    priorWallet[owner]=0;
    // Fixed public FileDb field names only. Never output actual values,
    // account/character identities, raw state, or an unknown field name.
    if(!JsonNode.DeepEquals(beforeGlobals,afterGlobals)){
        string[] fields=["NextCharId","LatestAuctionChange","JourneyKills","SharedCollectBoxes","BattlePass","BladeSong","DevilServices","RoomControl","PcRoomClaims","RubyChests","PremiumExpirations","AccountCargoItems","AccountCera","AccountFixedMaterials","AccountFixedMaterialBlocks","OperatingLimits","AccountCargoCapacity","AdventureGroups","AdventureAccounts","Guilds","SocialAccounts","NativeOptions","AccountTutorialFlags"];
        var a=beforeGlobals.AsObject();var b=afterGlobals.AsObject();
        bool Changed(string key)=>a.ContainsKey(key)!=b.ContainsKey(key)||!JsonNode.DeepEquals(a[key],b[key]);
        foreach(string field in fields)if(Changed(field))Console.WriteLine("CSHARP_GROWTH_ROSTER_GLOBAL_DIFF:"+field);
        if(a.Select(pair=>pair.Key).Concat(b.Select(pair=>pair.Key)).Distinct().Any(key=>!fields.Contains(key)&&Changed(key)))
            Console.WriteLine("CSHARP_GROWTH_ROSTER_GLOBAL_DIFF:Other");
    }
    Same(beforeGlobals,afterGlobals);
}
int ServiceDay()=>DateOnly.FromDateTime(DateTimeOffset.UtcNow.ToOffset(TimeSpan.FromHours(8)).DateTime.AddHours(-6)).DayNumber;
try{
    Configure(false);int day=ServiceDay();
    using var peer=await Authenticate("closed-auth");CurrentRoster();
    var closedBaseline=Capture();
    var defaultState=JsonSerializer.SerializeToNode(store.GetBladeSong(owner))!;
    Reply(await peer.Exchange(681,Request(0)),false);Same(closedBaseline,Capture());
    Configure(true);Same(closedBaseline,Capture());
    Reply(await peer.Exchange(681,Request(1)),false);Same(closedBaseline,Capture());
    var before=Capture();var at=DateTimeOffset.UtcNow;
    Console.WriteLine("CSHARP_GROWTH_ROSTER_STAGE:actual-designation");
    Reply(await peer.Exchange(681,Request(0)),true);
    var registered=Capture();VerifyRegistration(before,registered,defaultState,at,DateTimeOffset.UtcNow);
    Reply(await peer.Exchange(681,Request(0)),true);Same(registered,Capture());
    Reply(await peer.Exchange(681,Request(uint.MaxValue)),false);Same(registered,Capture());
    Configure(false);Reply(await peer.Exchange(681,Request(0)),false);Same(registered,Capture());
    await Exit(peer);
    using var fresh=await Authenticate("fresh-closed-auth");CurrentRoster();
    Reply(await fresh.Exchange(681,Request(0)),false);Same(registered,Capture());
    Configure(true);
    Reply(await fresh.Exchange(681,Request(0)),true);Same(registered,Capture());
    Configure(false);await Exit(fresh);
    Need(ServiceDay()==day&&online.Count==0,"same actual day and no selected actor");
    Same(registered,Capture());
    Console.WriteLine("CSHARP_A032_GROWTH_ROSTER_PASS actual_auth=2 source_roster_designation=1 repeated_success=2 closed_denied=3 invalid_index_denied=2 own_world_revision=1 no_c4_progress_reward_delete=true");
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
