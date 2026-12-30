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

// Original-only A030 first welcome reward. Actual normal own closed
// entry precedes actual source roster designation and real active C4.
// No source seed, fake time, conversion, progression or attachment claim.
const BindingFlags Private=BindingFlags.Instance|BindingFlags.NonPublic;
const string Pin="fd72e69992bcdf9cf46257469944832420df8a28";
void Need(bool ok,string stage){if(!ok)throw new InvalidOperationException("Original actual first growth welcome invariant: "+stage);}
bool priorZeroOnly=args.Length==2&&args[1]=="--existing-own-zero-only";
Need(priorZeroOnly&&Environment.GetEnvironmentVariable("SOURCE_COMMIT")==Pin,"exact source/private directory and prior-zero-only scope");
Need(Regex.IsMatch(Environment.GetEnvironmentVariable("RUST_COMMIT")??"","^[0-9a-f]{40}$"),"exact native reference");
string Env(string key)=>Environment.GetEnvironmentVariable(key)??throw new InvalidOperationException("Generated fixture required");
string connection=Env("CN100_MYSQL_CONNECTION"),dbUser=Env("RUST_AUTH_TEST_USER");
var options=new MySqlConnectionStringBuilder(connection);
Need(Regex.IsMatch(dbUser,"^audit_[0-9a-f]{12}$")&&options.Server=="127.0.0.1"&&options.Port==33360&&options.UserID==dbUser&&Regex.IsMatch(options.Database,"^dnf100_growth_welcome_source_[0-9]+$"),"isolated original MySQL");
var owner=Env("CN100_TEST_GAME_OWNER");var password=Env("CN100_TEST_GAME_PASSWORD");var mac=Env("CN100_TEST_GAME_MAC");
Need(Regex.IsMatch(owner,"^fixture_[0-9a-f]{12}$")&&Regex.IsMatch(password,"^[0-9a-f]{48}$")&&Regex.IsMatch(mac,"^[0-9a-f]{12}$"),"generated original owner");
if(!OperatingSystem.IsLinux())throw new InvalidOperationException("Private fixture Linux only");
string suppliedTemp=Env("RUNNER_TEMP"),temp=Path.GetFullPath(suppliedTemp);
var dir=Path.GetFullPath(args[0]);var privateDir=new DirectoryInfo(dir);
Need(Path.IsPathFullyQualified(args[0])&&args[0]==dir&&Path.IsPathFullyQualified(suppliedTemp)&&suppliedTemp==temp&&
    Directory.Exists(temp)&&new DirectoryInfo(temp).LinkTarget==null&&privateDir.Exists&&privateDir.LinkTarget==null&&
    privateDir.Parent?.FullName==temp&&Regex.IsMatch(privateDir.Name,"^growth-welcome-[a-zA-Z0-9]{6}$")&&
    !Directory.Exists(Path.Combine(dir,"world")),"private new fixture directory");
Need((File.GetUnixFileMode(dir)&(UnixFileMode.GroupRead|UnixFileMode.GroupWrite|UnixFileMode.GroupExecute|UnixFileMode.OtherRead|UnixFileMode.OtherWrite|UnixFileMode.OtherExecute))==0,"private fixture directory");
var config=new AppConfig();CharStore.InitializeMySql(config);
var log=new FileLog(Path.Combine(dir,"log"));var store=new CharStore(config,log,Path.Combine(dir,"world"));
Need(store.Counts()==(0,0)&&store.CreateAccount(owner,password),"fresh original account");
byte grow=CharStore.NormalizeCareer(2,1);
Need(grow==1&&SkillBranches.HasBranch(2,grow),"ordinary original creation branch");
var role=store.CreateCharacter(owner,"成长礼盒甲",2,0,grow)??throw new InvalidOperationException("Original ordinary creation denied");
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
const ushort Event=2107;
Need(!initial.MasterEnabled&&!initial.Events.Single(e=>e.Id==Event).Enabled&&!BladeSongCatalog.IsOpen(initial),"original factory growth activity closed");
byte[] Body(byte[] frame){
    Need(frame[15] is 0 or 1,"source frame encoding");
    return frame[15]==1?Wire.ZlibDecompress(frame[16..]):frame[16..];
}
var gameLoop=game.RunAsync(listener,stop.Token);
var online=(ConcurrentDictionary<int,GameSession>)typeof(GameServer).GetField("_online",Private)!.GetValue(game)!;
static ushort Op(byte[] f)=>BinaryPrimitives.ReadUInt16LittleEndian(f.AsSpan(1));
static bool Key(byte[] f,byte c,ushort op)=>f[0]==c&&Op(f)==op;
void Same(JsonNode before,JsonNode after)=>Need(JsonNode.DeepEquals(before,after),"read-only panel durable state");
GameSession Current(){
    Need(online.Count==1&&online.TryGetValue(role.Id,out _),"only one original generated online owner");
    var actor=online[role.Id];
    Need(actor.Account==owner&&actor.Selected?.Id==role.Id&&actor.Authed&&actor.Phase=="Town"&&actor.IsLoopback,"actual current same owner");
    return actor;
}
async Task<Peer> Connect(){var peer=new Peer();await peer.Client.ConnectAsync((IPEndPoint)listener.LocalEndpoint);using var timeout=new CancellationTokenSource(TimeSpan.FromSeconds(20));if(!Key(await peer.Read(timeout.Token),1,1))throw new InvalidOperationException("Original connection greeting required");return peer;}
async Task<Peer> Authenticate(string label){
    Console.WriteLine("CSHARP_GROWTH_WELCOME_STAGE:"+label);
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

JsonNode Globals(JsonNode snapshot)=>JsonNode.Parse(snapshot["Globals"]!.GetValue<string>())!;
long Number(JsonNode v,string key)=>v[key]!.GetValue<long>();
JsonNode? AuctionDoc(JsonNode snapshot)=>snapshot["Documents"]!.AsArray().SingleOrDefault(x=>x!["Key"]!.GetValue<string>()=="auction-mailbox");
JsonNode OwnState(JsonNode snapshot)=>Globals(snapshot)["BladeSong"]![owner]!;
void NoDesignation(JsonNode snapshot){
    var globals=Globals(snapshot);
    Need(globals["BladeSong"]?.AsObject().Count==0,"actual source has no designated growth character");
    Need(snapshot["Accounts"]!.AsArray().Count==1&&snapshot["Characters"]!.AsArray().Count==1,"sole actual generated owner");
}
void NoWelcomePackets(byte[][] frames){
    var name=(string)typeof(GameServer).GetMethod("GrowthName",BindingFlags.Static|BindingFlags.NonPublic)!.Invoke(null,new object[]{(long)BladeSongCatalog.GrowthWelcomeBox})!;
    Need(!string.IsNullOrEmpty(name),"original fixed growth reward label");
    byte[] note=Encoding.GetEncoding(54936).GetBytes($"成长加速 · 指定角色 · {name} ×1 已寄到当前角色邮箱，请查收附件。");
    foreach(byte kind in new byte[]{2,3}){
        byte[] expected=[kind,..BitConverter.GetBytes(note.Length),..note];
        Need(!frames.Any(f=>Key(f,0,488)&&Body(f).SequenceEqual(expected)),"no repeated source welcome reward feedback");
    }
}
void FirstWelcomePackets(byte[][] frames,bool eligible){
    var account=new byte[14];if(eligible){account[1]=1;BinaryPrimitives.WriteInt32LittleEndian(account.AsSpan(6),1);}
    var prompt=frames.Where(f=>Key(f,0,1605)).ToArray();
    Need(prompt.Length==1&&Body(prompt[0]).SequenceEqual(account),"actual current source ephemeral eligibility packet only");
    var preference=frames.Where(f=>Key(f,0,1606)).ToArray();
    Need(preference.Length==1&&Body(preference[0]).SequenceEqual(new byte[12]),"actual default unconfirmed source acceleration preference");
    var info=new byte[43];info[0]=1;var views=frames.Where(f=>Key(f,0,1589)||Key(f,0,2085)).ToArray();
    Need(views.Length==2&&Key(views[0],0,1589)&&Body(views[0]).SequenceEqual(info)&&Key(views[1],0,2085)&&Body(views[1]).SequenceEqual(new byte[808]),"actual first selected source growth info and zero missions");
    var name=(string)typeof(GameServer).GetMethod("GrowthName",BindingFlags.Static|BindingFlags.NonPublic)!.Invoke(null,new object[]{(long)BladeSongCatalog.GrowthWelcomeBox})!;
    Need(!string.IsNullOrEmpty(name),"original fixed growth reward label");
    byte[] note=Encoding.GetEncoding(54936).GetBytes($"成长加速 · 指定角色 · {name} ×1 已寄到当前角色邮箱，请查收附件。");
    int last=-1;
    foreach(byte kind in new byte[]{2,3}){
        byte[] expected=[kind,..BitConverter.GetBytes(note.Length),..note];
        var found=Enumerable.Range(0,frames.Length).Where(i=>Key(frames[i],0,488)&&Body(frames[i]).SequenceEqual(expected)).ToArray();
        Need(found.Length==1&&found[0]>last,"actual one exact source welcome feedback pair in order");last=found[0];
    }
    Need(frames.Any(f=>Key(f,0,99)&&Body(f).SequenceEqual(new byte[]{1,0})),"actual current own new unread mail alarm");
}
async Task<byte[][]> SelectAndReady(Peer peer,string stage,bool active,bool first){
    Console.WriteLine("CSHARP_GROWTH_WELCOME_STAGE:"+stage);
    var selected=await peer.Exchange(4,[0,0]);
    Need(selected.Any(f=>Key(f,1,4)&&f[16]==1)&&selected.Any(f=>Key(f,0,1)),"actual original own selection");
    var actor=Current();
    Need(actor.EntryQuestSyncPending&&!actor.ChannelReconnect&&!actor.ChannelEntryAreaPending,"actual Town entry before ready");
    if(first){
        var offer=typeof(GameServer).GetMethod("CanOfferAcceleration",Private)!;
        bool eligible=(bool)offer.Invoke(game,new object[]{actor})!;
        FirstWelcomePackets(selected,eligible);
    }else{
        NoWelcomePackets(selected);
        if(active){var info=new byte[43];info[0]=1;info[4]=1;
            var views=selected.Where(f=>Key(f,0,1589)||Key(f,0,2085)).ToArray();
            Need(views.Length==2&&Key(views[0],0,1589)&&Body(views[0]).SequenceEqual(info)&&Key(views[1],0,2085)&&Body(views[1]).SequenceEqual(new byte[808]),"actual repeated source selected view, no progress");
        }else Need(!selected.Any(f=>Key(f,0,1589)||Key(f,0,2085)),"closed growth view absent");
    }
    var before=Capture();var ready=await peer.Exchange(1715,new byte[16]);
    Need(ready.Any(f=>Key(f,1,1715)&&Body(f).SequenceEqual(new byte[]{1,0,0,0,0}))&&ReferenceEquals(Current(),actor)&&actor.BackpackInitSent&&!actor.EntryQuestSyncPending,"actual original own ready completed");
    NoWelcomePackets(ready);Same(before,Capture());
    return selected;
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
void Configure(bool master){
    Console.WriteLine("CSHARP_GROWTH_WELCOME_STAGE:"+(master?"operator-enable":"operator-close"));
    var before=Capture();var prior=game.Activities.Read();var original=prior.Events.Single(e=>e.Id==Event);
    var updated=game.Activities.Update(prior.Revision,master,prior.Events.Select(e=>e with{Enabled=master&&e.Id==Event}).ToArray());
    var actual=updated.Events.Single(e=>e.Id==Event);
    Need(updated.Revision==prior.Revision+1&&updated.MasterEnabled==master&&actual.Enabled==master&&actual.StartUtc==null&&actual.EndUtc==null&&original.StartUtc==null&&original.EndUtc==null&&updated.Events.Any(e=>e.Id==2403&&!e.Enabled)&&updated.Events.Where(e=>e.Enabled).All(e=>e.Id==Event),"isolated existing operator settings only");
    Need(BladeSongCatalog.IsOpen(updated)==master,"actual isolated original growth control");
    Same(before,Capture());
}
int Day()=>DateOnly.FromDateTime(DateTimeOffset.UtcNow.ToOffset(TimeSpan.FromHours(8)).DateTime.AddHours(-6)).DayNumber;
async Task Register(Peer peer){
    Console.WriteLine("CSHARP_GROWTH_WELCOME_STAGE:actual-designation");
    Need(online.Count==0&&BladeSongCatalog.IsOpen(game.Activities.Read()),"actual current authenticated roster only");
    byte[] request=new[]{368u,1u,0u,0u}.SelectMany(value=>BitConverter.GetBytes(value)).ToArray();
    var frames=await peer.Exchange(681,request);
    var actual=frames.Where(f=>Key(f,1,681)||Key(f,0,1588)).ToArray();
    byte[] ack=new byte[45];ack[0]=1;BinaryPrimitives.WriteUInt32LittleEndian(ack.AsSpan(1),368);
    byte[] roster=new byte[9];roster[1]=1;BinaryPrimitives.WriteUInt16LittleEndian(roster.AsSpan(6),1);
    Need(actual.Length==2&&Key(actual[0],0,1588)&&Body(actual[0]).SequenceEqual(roster)&&Key(actual[1],1,681)&&Body(actual[1]).SequenceEqual(ack),"actual source own first designation");
    NoWelcomePackets(frames);Need(!frames.Any(f=>Key(f,0,99)||Key(f,0,1589)||Key(f,0,2085)),"roster does not earn prior welcome");
}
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
    // ordinary own role is physically zero Cera. Its independently real
    // closed first login may already have normalized own zero. Require
    // only the exact own zero now, never foreign/nonzero or other fields.
    var durableRole=JsonSerializer.Deserialize<CharRow>(baseline["Characters"]!.AsArray().Single()!.GetValue<string>())
        ??throw new InvalidOperationException("Actual original durable role required");
    Need(baseline["Accounts"]!.AsArray().Count==1&&durableRole.Id==role.Id&&durableRole.AccountId==owner&&
        durableRole.Slot==0&&durableRole.Job==2&&durableRole.Level==1&&CharStore.GetCera(durableRole)==0,
        "actual sole ordinary current own durable zero Cera before source canonicalization");
    var priorWallet=beforeGlobals["AccountCera"]!.AsObject();
    var nextWallet=afterGlobals["AccountCera"]!.AsObject();
    Need((priorWallet.Count==0 || priorWallet.Count==1&&priorWallet[owner]?.GetValue<int>()==0)&&nextWallet.Count==1&&
        nextWallet[owner]?.GetValue<int>()==0,"exact source own zero Cera, never nonzero or foreign");
    priorWallet[owner]=0;
    // Fixed public FileDb field names only. Never output actual values,
    // account/character identities, raw state, or an unknown field name.
    if(!JsonNode.DeepEquals(beforeGlobals,afterGlobals)){
        string[] fields=["NextCharId","LatestAuctionChange","JourneyKills","SharedCollectBoxes","BattlePass","BladeSong","DevilServices","RoomControl","PcRoomClaims","RubyChests","PremiumExpirations","AccountCargoItems","AccountCera","AccountFixedMaterials","AccountFixedMaterialBlocks","OperatingLimits","AccountCargoCapacity","AdventureGroups","AdventureAccounts","Guilds","SocialAccounts","NativeOptions","AccountTutorialFlags"];
        var a=beforeGlobals.AsObject();var b=afterGlobals.AsObject();
        bool Changed(string key)=>a.ContainsKey(key)!=b.ContainsKey(key)||!JsonNode.DeepEquals(a[key],b[key]);
        foreach(string field in fields)if(Changed(field))Console.WriteLine("CSHARP_GROWTH_WELCOME_GLOBAL_DIFF:"+field);
        if(a.Select(pair=>pair.Key).Concat(b.Select(pair=>pair.Key)).Distinct().Any(key=>!fields.Contains(key)&&Changed(key)))
            Console.WriteLine("CSHARP_GROWTH_WELCOME_GLOBAL_DIFF:Other");
    }
    Same(beforeGlobals,afterGlobals);
}

JsonNode ExpectedMarket(JsonNode registered){
    // Read original current source default/closed marketplace only; no
    // caller payload, state write, mail insertion or RNG to earn reward.
    var market=typeof(GameServer).GetField("_auctionState",Private)!.GetValue(game)??throw new InvalidDataException("Actual source default market required");
    var result=JsonSerializer.SerializeToNode(market,market.GetType())!;
    Need(Number(result,"NextId")==1&&result["Mails"]!.AsArray().Count==0&&result["BladeSongDeliveries"]!.AsObject().Count==0,"actual original empty mail/delivery state");
    if(AuctionDoc(registered) is {} doc)Same(JsonNode.Parse(doc["Raw"]!.GetValue<string>())!,result);
    return result;
}
void VerifyWelcome(JsonNode registered,JsonNode after,JsonNode market,long began,long ended){
    Need(Number(after,"Revision")==Number(registered,"Revision")+2,"exact original two own growth flag commits");
    Same(registered["Accounts"]!,after["Accounts"]!);Same(registered["Characters"]!,after["Characters"]!);
    var prior=Globals(registered);var next=Globals(after);
    var own=prior["BladeSong"]![owner]!;
    Need(Number(own,"Revision")==1&&own["GrowthWelcomePending"]!.GetValue<bool>()&&own["InfoFirstPending"]!.GetValue<bool>()&&!own["FirstRewardSent"]!.GetValue<bool>(),"actual own one pending first source record");
    own["Revision"]=3;own["GrowthWelcomePending"]=false;own["InfoFirstPending"]=false;own["FirstRewardSent"]=true;
    Same(prior,next);
    var afterDoc=AuctionDoc(after)??throw new InvalidOperationException("Actual first own welcome source document required");
    var beforeDoc=AuctionDoc(registered);
    Need(Number(afterDoc,"Revision")==((beforeDoc==null)?0:Number(beforeDoc,"Revision"))+1,"exact source one mail+receipt document revision");
    var actual=JsonNode.Parse(afterDoc["Raw"]!.GetValue<string>())!;
    Need(actual["Mails"]!.AsArray().Count==1,"sole actual source own welcome mail");
    var mailed=actual["Mails"]![0]!;
    long created=Number(mailed,"CreatedAt"),expiryBase=Number(mailed,"ExpiresAt")-30*86400;
    Need(created>=began&&created<=ended&&expiryBase>=created&&expiryBase<=ended,"real source current welcome mail times");
    Need(BladeSongCatalog.GrowthWelcomeBox==490025807&&BladeSongCatalog.GrowthTitle=="成长加速作战！","exact original fixed welcome catalog");
    var expectedMail=JsonSerializer.SerializeToNode(new{
        Id=1,ToCharId=role.Id,ToAccount=owner,Sender=BladeSongCatalog.GrowthTitle,Title=BladeSongCatalog.GrowthTitle,Body=BladeSongCatalog.GrowthMailBody,
        Gold=0,Cera=0,Items=new[]{new{RawItem=(string?)null,Transfer=(object?)null,ItemId=BladeSongCatalog.GrowthWelcomeBox,Count=1,Claimed=false}},
        CreatedAt=created,ExpiresAt=expiryBase+30*86400,Read=false,Claimed=false,GoldClaimed=false,Saved=false
    })!;
    Same(expectedMail,mailed);
    market["NextId"]=2;market["BladeSongDeliveries"]![owner+"/welcome"]="";market["Mails"]!.AsArray().Add(expectedMail.DeepClone());Same(market,actual);
    JsonNode[] Other(JsonNode image)=>image["Documents"]!.AsArray().Where(x=>x!["Key"]!.GetValue<string>()!="auction-mailbox").Select(x=>x!).ToArray();
    var a=Other(registered);var b=Other(after);
    Need(a.Length==b.Length&&a.Zip(b).All(pair=>JsonNode.DeepEquals(pair.First,pair.Second)),"no other original source document");
}
try{
    int day=Day();Need(day>0&&DateOnly.FromDateTime(DateTimeOffset.UtcNow.AddMinutes(4).ToOffset(TimeSpan.FromHours(8)).DateTime.AddHours(-6)).DayNumber==day,"same real source service-day margin");
    Configure(false);
    using(var initialOwner=await Authenticate("closed-auth")){
        await SelectAndReady(initialOwner,"closed-entry",false,false);
        NoDesignation(Capture());await Exit(initialOwner);
    }
    var baseline=Capture();NoDesignation(baseline);JsonNode final;
    if(priorZeroOnly){
        var globals=Globals(baseline);
        var wallet=globals["AccountCera"]!.AsObject();
        var adventure=globals["AdventureAccounts"]!.AsObject();
        Need(wallet.Count==1&&wallet[owner]?.GetValue<int>()==0&&adventure.Count==1&&
            Number(adventure[owner]!,"LoginDay")==day&&Number(adventure[owner]!,"LoginDays")==1,
            "actual first closed C4 prior durable own zero and same-day Adventure login");
    }
    using(var peer=await Authenticate("registration-auth")){
        Same(baseline,Capture());Configure(true);Same(baseline,Capture());
        var defaultState=JsonSerializer.SerializeToNode(store.GetBladeSong(owner))!;
        var start=DateTimeOffset.UtcNow;await Register(peer);
        var registered=Capture();VerifyRegistration(baseline,registered,defaultState,start,DateTimeOffset.UtcNow);
        if(priorZeroOnly){
            // The independently observed existing wallet must be retained, not normalized by this write.
            Same(Globals(baseline)["AccountCera"]!,Globals(registered)["AccountCera"]!);
            Same(Globals(baseline)["AdventureAccounts"]!,Globals(registered)["AdventureAccounts"]!);
            Configure(false);Same(registered,Capture());await Exit(peer);Same(registered,Capture());
            Need(day==Day()&&online.Count==0,"same actual service day and normal retirement");
            Console.WriteLine("CSHARP_A032_PRIOR_ZERO_PASS actual_auth=2 actual_closed_c4_ready=1 actual_same_day_adventure_login=1 prior_own_zero=1 own_designation=1 own_zero_unchanged=1 no_welcome_progress_or_asset=true");
            return;
        }
        var market=ExpectedMarket(registered);
        long began=DateTimeOffset.UtcNow.ToUnixTimeSeconds();
        await SelectAndReady(peer,"actual-first-welcome-entry",true,true);
        final=Capture();VerifyWelcome(registered,final,market,began,DateTimeOffset.UtcNow.ToUnixTimeSeconds());
        var returned=await peer.Exchange(7,[]);Need(returned.Any(f=>Key(f,1,7))&&online.Count==0,"actual normal return to roster");Same(final,Capture());
        await SelectAndReady(peer,"same-day-reselect",true,false);Same(final,Capture());
        Configure(false);Same(final,Capture());await Exit(peer);Same(final,Capture());
    }
    using(var fresh=await Authenticate("fresh-closed-auth")){
        await SelectAndReady(fresh,"fresh-closed-entry",false,false);Same(final,Capture());
        Configure(true);var returned=await fresh.Exchange(7,[]);Need(returned.Any(f=>Key(f,1,7))&&online.Count==0,"actual fresh roster reselect");Same(final,Capture());
        await SelectAndReady(fresh,"fresh-active-entry",true,false);Same(final,Capture());
        Configure(false);await Exit(fresh);Same(final,Capture());
    }
    Need(day==Day()&&online.Count==0,"same actual service day and source owner retired");
    Need(OwnState(final)["FirstRewardSent"]!.GetValue<bool>()&&!OwnState(final)["AccelerationConfirmed"]!.GetValue<bool>(),"actual welcome retained and conversion not confirmed");
    Console.WriteLine("CSHARP_A030_GROWTH_WELCOME_PASS actual_auth=3 actual_designation=1 own_first_unclaimed_welcome=1 actual_reselect_unchanged=2 actual_fresh_closed=1 source_receipt=1 no_conversion_progress_attachment_or_other_assets=true");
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

