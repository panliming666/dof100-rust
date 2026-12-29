using System.Net.Sockets;
using System.Text;
using System.Text.Json;
using System.Text.RegularExpressions;
using FreshRoot;
using MySqlConnector;

if(args.Length==2&&args[0]=="--creature-hatch"){await NativeCreatureHatchOracle.Run(args[1]);return;}

if(args.Length==2&&args[0]=="--skill-sort"){await NativeSkillSortOracle.Run(args[1]);return;}
if(args.Length==2&&args[0]=="--skill-preset"){await NativeSkillPresetOracle.Run(args[1]);return;}

if(args.Length==1&&args[0]=="--ordinary-ticket-storage-observation-pure"){NativeOrdinaryTicketStorageObservation.Pure();return;}
if(args.Length==1&&args[0]=="--ordinary-gift-bulk-reject-pure"){NativeOrdinaryGiftChoiceObservation.BulkRejectPure();return;}
if(args.Length==1&&args[0]=="--ordinary-gift-choice-observation-pure"){NativeOrdinaryGiftChoiceObservation.Pure();return;}
if(args.Length==1&&args[0]=="--premium-contract-expiry-pure"){NativePremiumMetadata.ContractExpiryPure();return;}
if(args.Length==1&&args[0]=="--ordinary-pet-evolution-catalog-pure"){NativeOrdinaryPetGrowthOracle.EvolutionCatalogPure();return;}
if(args.Length==1&&args[0]=="--ordinary-pet-evolution-boundary-pure"){NativeOrdinaryPetGrowthOracle.EvolutionBoundaryPure();return;}
if(args.Length==1&&args[0]=="--ordinary-pet-task-evolution-boundary-pure"){NativeOrdinaryPetGrowthOracle.TaskEvolutionBoundaryPure();return;}
if(args.Length==1&&args[0]=="--ordinary-pet-worn-details-pure"){NativeOrdinaryPetGrowthOracle.PetWornDetailsDisplayPure();return;}
if(args.Length==1&&args[0]=="--ordinary-pet-supply-deadline-pure"){NativeOrdinaryPetGrowthOracle.PetSupplyDeadlineBoundaryPure();return;}
if(args.Length==1&&args[0]=="--ordinary-pet-core-display-pure"){NativeOrdinaryPetGrowthOracle.PetCoreDisplayPure();return;}
if(args.Length==1&&args[0]=="--ordinary-avatar-tint-exchange-pure"){NativeAppearanceOracle.OrdinaryAvatarTintExchangePure();return;}
if(args.Length==1&&args[0]=="--ordinary-bright-emblem-classification-pure"){NativeAppearanceOracle.OrdinaryBrightEmblemClassificationPure();return;}
if(args.Length==1&&args[0]=="--ordinary-avatar-price-period-pure"){NativeAppearanceOracle.OrdinaryAvatarPricePeriodPure();return;}
if(args.Length==1&&args[0]=="--ordinary-avatar-dye-color-pure"){NativeAppearanceOracle.OrdinaryAvatarDyeColorPure();return;}
if(args.Length==2&&args[0]=="--ordinary-pet-growth-pure"){NativeOrdinaryPetGrowthOracle.Pure(args[1]);return;}
if(args.Length==2&&args[0]=="--ordinary-pet-growth"){await NativeOrdinaryPetGrowthOracle.Run(args[1]);return;}
if(args.Length==2&&args[0]=="--ordinary-pet-evolution-controlled-prior"){await NativeOrdinaryPetGrowthOracle.Run(args[1],evolutionPrior:true);return;}
if(args.Length==2&&args[0]=="--ordinary-pet-evolution-63006"){await NativeOrdinaryPetGrowthOracle.Run(args[1],evolutionPrior:true,evolution63006:true);return;}
if(args.Length==2&&args[0]=="--ordinary-pet-evolution-63006-native"){await NativeOrdinaryPetGrowthOracle.Run(args[1],evolutionPrior:true,evolutionNativeReceipt:true,evolution63006:true,evolution63006Native:true);return;}
if(args.Length==3&&args[0]=="--ordinary-pet-evolution-auto-source-batch"){await NativeOrdinaryPetGrowthOracle.Run(args[1],evolutionPrior:true,evolutionBatch:args[2]);return;}
if(args.Length==3&&args[0]=="--ordinary-pet-evolution-auto-native-batch"){await NativeOrdinaryPetGrowthOracle.Run(args[1],evolutionPrior:true,evolutionNativeReceipt:true,evolutionBatch:args[2],evolutionBatchNative:true);return;}
if(args.Length==2&&args[0]=="--ordinary-pet-evolution-controlled-prior-native"){await NativeOrdinaryPetGrowthOracle.Run(args[1],evolutionPrior:true,evolutionNativeReceipt:true);return;}
if(args.Length==2&&args[0]=="--ordinary-pet-evolution-avatar-fallback"){await NativeOrdinaryPetGrowthOracle.Run(args[1],evolutionPrior:true,evolutionNativeReceipt:true,avatarFallback:true);return;}
if(args.Length==2&&args[0]=="--career-preview-fault"){await NativeCareerPreviewFaultOracle.Run(args[1]);return;}
if(args.Length==2&&args[0]=="--journey-grave-interop"){await NativeJourneyGraveInteropOracle.Run(args[1]);return;}
if(args.Length==2&&args[0]=="--career-preview-return"){await NativeCareerPreviewReturnOracle.Run(args[1]);return;}
if(args.Length==2&&args[0]=="--career-preview"){await NativeCareerPreviewOracle.Run(args[1]);return;}
if(args.Length==2&&args[0]=="--quest-midline"){await NativeQuestCompleteMidlineOracle.Run(args[1]);return;}
if(args.Length==2&&args[0]=="--quest-late"){await NativeQuestCompleteLateOracle.Run(args[1]);return;}
if(args.Length==2&&args[0]=="--quest-shared-cubes"){await NativeQuestSharedCubeOracle.Run(args[1]);return;}
if(args.Length==2&&args[0]=="--quest-expanded"){await NativeQuestCompleteExpandedOracle.Run(args[1]);return;}
if(args.Length==2&&args[0]=="--quest-complete"){await NativeQuestCompleteOracle.Run(args[1]);return;}
if(args.Length==2&&args[0]=="--quest-accept-proof"){
    await NativeQuestAcceptProofOracle.Run(args[1]);
    return;
}

if(args.Length==2&&args[0]=="--quest-accept"){await NativeQuestAcceptOracle.Run(args[1]);return;}
if(args.Length>0&&args[0]=="--focused"){
    if(args.Length!=3)throw new ArgumentException("Expected --focused <selection|combat|cards|ordinary-loot|gate19|gate19-extended|gate32|district-power|resume> <output JSON path>.");
    await NativeFocusedOracle.Run(args[1],args[2]);
    return;
}

if(args.Length==2&&args[0]=="--tutorial-level"){
    await NativeTutorialLevelOracle.Run(args[1]);
    return;
}
if(args.Length==2&&args[0]=="--skill-edit-fixed"){await NativeSkillEditFixedOracle.Run(args[1]);return;}

if(args.Length==2&&args[0]=="--skill-edit-matrix"){await NativeSkillEditMatrixOracle.Run(args[1]);return;}

if(args.Length==2&&args[0]=="--skill-edit-proof"){await NativeSkillEditProofOracle.Run(args[1]);return;}

if(args.Length==2&&args[0]=="--skill-edit"){
    await NativeSkillEditOracle.Run(args[1]);
    return;
}

if(args.Length==2&&args[0]=="--quest-abandon-activity"){
    await NativeQuestAbandonActivityOracle.Run(args[1]);
    return;
}

if(args.Length==2&&args[0]=="--quest-abandon-proof"){
    await NativeQuestAbandonProofOracle.Run(args[1]);
    return;
}

if(args.Length==2&&args[0]=="--quest-abandon"){
    await NativeQuestAbandonOracle.Run(args[1]);
    return;
}

if(args.Length==2&&args[0]=="--training-projection-regression"){await NativeTrainingProjectionRegressionOracle.Run(args[1]);return;}
if(args.Length==2&&args[0]=="--skill-training-proof"){await NativeSkillTrainingProofOracle.Run(args[1]);return;}
if(args.Length==2&&args[0]=="--skill-training-retired"){await NativeSkillTrainingRetiredOracle.Run(args[1]);return;}
if(args.Length==2&&args[0]=="--skill-training"){
    await NativeSkillTrainingOracle.Run(args[1]);
    return;
}

if(args.Length==2&&args[0]=="--skill-reset-retired"){await NativeSkillResetRetiredOracle.Run(args[1]);return;}
if(args.Length==2&&args[0]=="--quest-catalog-display"){await NativeQuestCatalogDisplayOracle.Run(args[1]);return;}
if(args.Length==2&&args[0]=="--daily-quest-reset"){await NativeDailyQuestResetOracle.Run(args[1]);return;}
if(args.Length==2&&args[0]=="--daily-rental-refresh"){await NativeDailyRentalRefreshOracle.Run(args[1]);return;}
if(args.Length==2&&args[0]=="--switch-delete"){await NativeSwitchDeleteOracle.Run(args[1]);return;}
if(args.Length==2&&args[0]=="--switch-skill-sync"){await NativeSwitchSkillSyncOracle.Run(args[1]);return;}
if(args.Length==2&&args[0]=="--switch-commands"){await NativeSwitchCommandsOracle.Run(args[1]);return;}
if(args.Length==2&&args[0]=="--skill-reset-proof"){await NativeSkillResetProofOracle.Run(args[1]);return;}
if(args.Length==2&&args[0]=="--skill-reset"){
    await NativeSkillResetOracle.Run(args[1]);
    return;
}

if(args.Length==2&&args[0]=="--ordinary-catalog"){NativeOrdinaryCatalogOracle.Export(args[1]);return;}
if(args.Length==2&&args[0]=="--gate19-catalog"){NativeGate19CatalogOracle.Export(args[1]);return;}
if(args.Length==2&&args[0]=="--gate19-extended-catalog"){NativeGate19CatalogOracle.ExportExtended(args[1]);return;}
if(args.Length==2&&args[0]=="--gate32-catalog"){NativeGate32CatalogOracle.Export(args[1]);return;}
if(args.Length==2&&args[0]=="--entry-metadata"){
    string path=Path.GetFullPath(args[1]);Directory.CreateDirectory(Path.GetDirectoryName(path)!);
    File.WriteAllBytes(path,JsonSerializer.SerializeToUtf8Bytes(new{Tutorial=NativeTutorialMetadata.Read(),Premium=NativePremiumMetadata.Read(),RoomLoading=NativeRoomLoadingMetadata.Read(),RoomTransition=NativeRoomTransitionOracle.Metadata(),Combat=NativeTutorialCombatOracle.ReadMetadata(),TownExit=NativeTownExitOracle.Metadata(),SkillSwitch=NativeSkillSwitchMetadata.Read(),TownMovement=NativeTownMovementOracle.Metadata(),OrdinaryThreeRoom=NativeOrdinaryThreeRoomOracle.Metadata(),OrdinaryThreeCombat=NativeOrdinaryThreeCombatOracle.Metadata(),Journey=NativeJourneyMetadata.Read(),Selection=NativeSelectionMetadata.Read(),OrdinaryThreeSettlement=NativeOrdinaryThreeSettlementOracle.Metadata(),StoryHunt=NativeStoryHuntMetadata.Read(),OrdinaryThreeCardClaim=NativeOrdinaryThreeCardClaimOracle.Metadata()}));
    return;
}

if(args.Length!=1)throw new ArgumentException("Explicit output JSON path is required.");
string connection=Environment.GetEnvironmentVariable("CN100_MYSQL_CONNECTION")??throw new InvalidOperationException("Isolated source database required.");
var options=new MySqlConnectionStringBuilder(connection);
if(options.Server!="127.0.0.1"||options.Port!=33360||options.UserID!="cn100_audit"||
    !Regex.IsMatch(options.Database,"^dnf100_auth_source_[0-9]+$")||string.IsNullOrEmpty(options.Password))
    throw new InvalidOperationException("Expected dedicated local source fixture.");
string output=Path.GetFullPath(args[0]);Directory.CreateDirectory(Path.GetDirectoryName(output)!);
var cfg=new AppConfig();CharStore.InitializeMySql(cfg);
var log=new FileLog(Path.Combine(Path.GetDirectoryName(output)!,"source-log"));
var store=new CharStore(cfg,log,Path.Combine(Path.GetDirectoryName(output)!,"source-world"));
if(store.Counts()!=(0,0))throw new InvalidOperationException("Source schema must be empty.");
string password=FixtureCredentials.LoginSecret;
if(!store.CreateAccount("existing",password))throw new InvalidOperationException("Source seed account");
string InitialAccountJson;
using(var db=new MySqlConnection(connection)){
    db.Open();using var cmd=new MySqlCommand("SELECT snapshot_json FROM cn100_accounts WHERE account_id='existing'",db);
    InitialAccountJson=(string)cmd.ExecuteScalar()!;
}
var clock=new FixtureClock();var pending=new AuthPending(clock);
var server=new AuthHttpHost(store,log,pending);using var cancel=new CancellationTokenSource();
var loop=server.RunAsync(cancel.Token);
var operations=new List<object>();
async Task Request(string method,string path,byte[] body){
    using var client=new TcpClient();await client.ConnectAsync("127.0.0.1",AuthHttpHost.Port);
    client.ReceiveTimeout=5000;using var stream=client.GetStream();
    byte[] head=Encoding.ASCII.GetBytes($"{method} {path} HTTP/1.1\r\nHost: localhost\r\nContent-Length: {body.Length}\r\nConnection: close\r\n\r\n");
    await stream.WriteAsync(head);await stream.WriteAsync(body);using var response=new MemoryStream();
    await stream.CopyToAsync(response);
    if(response.Length==0)throw new InvalidOperationException("Missing actual source HTTP reply.");
    operations.Add(new{Kind="http",Method=method,Path=path,Body=body,Response=response.ToArray(),Clock=clock.Milliseconds});
}
byte[] Body(string account,string pass,string mac="")=>JsonSerializer.SerializeToUtf8Bytes(new{account,password=pass,mac});
void Take(string report,string? requested=null){bool ok=pending.Take(null,report,requested,out string account,out _);operations.Add(new{Kind="take",Report=report,Requested=requested,Account=ok?account:null,Clock=clock.Milliseconds});}
void Advance(long millis){clock.Milliseconds+=millis;operations.Add(new{Kind="clock",Clock=clock.Milliseconds});}
try{
    await Request("GET","/auth/login",[]);
    await Request("POST","/auth/register",[]);
    await Request("POST","/auth/register","[]"u8.ToArray());
    await Request("POST","/auth/register",Body("ab cd",FixtureCredentials.ShortProbe));
    await Request("POST","/auth/register",Body("existing",FixtureCredentials.ShortProbe));
    await Request("POST","/auth/register",Body("  new_account  ",FixtureCredentials.ShortProbe));
    await Request("POST","/auth/register",Body("q\"'<>&+`\\","test-only"));
    await Request("POST","/auth/register",Body("p32",FixtureCredentials.SupplementaryProbe(32)));
    await Request("POST","/auth/register",Body("p33",FixtureCredentials.SupplementaryProbe(33)));
    await Request("POST","/auth/login",Body("existing",password));
    await Request("POST","/auth/login",Body("missing",FixtureCredentials.ShortProbe,"aa:bb:cc:dd:ee:01"));
    await Request("POST","/auth/login",Body("existing",FixtureCredentials.IncorrectProbe,"aa:bb:cc:dd:ee:01"));
    Take("aabbccddee01");
    await Request("POST","/auth/login",Body("existing",password," AA-BB-CC-DD-EE-01 "));
    Take("aabbccddee01","different_account");
    Take("aa.bb.cc.dd.ee.01");Take("aabbccddee01");
    await Request("POST","/auth/login",Body("existing",password,"aabbccddee02"));
    await Request("POST","/auth/login",Body("new_account",FixtureCredentials.RegistrationSecret,"aabbccddee02"));
    Take("aabbccddee02");Take("aabbccddee02","existing");
    await Request("POST","/auth/login",Body("existing",password,"aabbccddee03"));
    Advance(300000);Take("aabbccddee03");
}finally{server.Stop();cancel.Cancel();await loop;}
object[] accounts;long revision;string globals;
using(var db=new MySqlConnection(connection)){
    db.Open();using var cmd=new MySqlCommand("SELECT snapshot_json FROM cn100_accounts ORDER BY ordinal_value,account_id",db);
    using(var reader=cmd.ExecuteReader()){var rows=new List<object>();while(reader.Read())rows.Add(JsonSerializer.Deserialize<JsonElement>(reader.GetString(0)));accounts=rows.ToArray();}
    using var world=new MySqlCommand("SELECT revision,globals_json FROM cn100_world WHERE singleton=1",db);
    using var w=world.ExecuteReader();if(!w.Read())throw new InvalidOperationException("Missing source world");revision=w.GetInt64(0);globals=w.GetString(1);
}
// Run the actual persistent original creation implementation for every career;
// no synthetic C# reimplementation is used as the expected value.
var roleSteps=new List<object>();
void Create(string account,string name,int job,byte raw){
    byte normalized=CharStore.NormalizeCareer(job,raw);
    var roster=store.ListCharacters(account);int slot=Enumerable.Range(0,cfg.RosterSlots).FirstOrDefault(i=>roster.All(r=>r.Slot!=i),-1);
    var row=slot<0||!SkillBranches.HasBranch(job,normalized)?null:store.CreateCharacter(account,name,job,slot,normalized);
    roster=store.ListCharacters(account);
    byte[] ack;
    if(row==null)ack=Packets.Fail(20);
    else{var b=new List<byte>{1};Wire.PutU16(b,(ushort)roster.FindIndex(r=>r.Id==row.Id));byte[] encoded=CharacterRenameRequest.Codec.GetBytes(row.Name);Wire.PutU32(b,(uint)encoded.Length);b.AddRange(encoded);ack=b.ToArray();}
    long now=row==null?DateTimeOffset.UtcNow.ToUnixTimeSeconds():JsonDocument.Parse(row.StateJson).RootElement.GetProperty("created").GetInt64();
    using var db=new MySqlConnection(connection);db.Open();using var cmd=new MySqlCommand("SELECT revision,globals_json FROM cn100_world WHERE singleton=1",db);
    using var w=cmd.ExecuteReader();if(!w.Read())throw new InvalidOperationException("Source role world");
    roleSteps.Add(new{Account=account,Name=name,Job=job,RawBranch=raw,Slots=cfg.RosterSlots,Now=now,Row=row,Ack=ack,Roster=Packets.Roster(roster,cfg.RosterSlots),Revision=w.GetInt64(0),Globals=JsonSerializer.Deserialize<JsonElement>(w.GetString(1))});
}
for(int job=0;job<16;job++)for(byte raw=0;raw<6;raw++)
    if(SkillBranches.HasBranch(job,CharStore.NormalizeCareer(job,raw)))
        Create(new[]{"existing","new_account","p32"}[job%3],$"r{job}_{raw}",job,raw);
Create("existing","角色A",0,0);Create("new_account","角色a",1,0);
Create("existing","𠀀A",9,1);Create("existing","İName",1,0);
Create("existing","ſRole",1,0);Create("p32","srole",1,0);
Create("p32","R0_0",2,0);
cfg.MaxCharacters=1;Create("existing","full",0,0);cfg.MaxCharacters=50;
// Changed metadata is generated by the original renderer too.
var projections=new List<object>();
var actorRows=new List<CharRow>();
var representative=store.ListCharacters("existing")[0];
foreach(var (level,grow,favorite,rename) in new[]{(100,0x31,3,2682290),(85,0x20,0,2660698),(2,1,2,0)}){
    var state=System.Text.Json.Nodes.JsonNode.Parse(representative.StateJson)!.AsObject();
    state["level"]=level;state["grow_type"]=grow;
    state["character_rename"]=JsonSerializer.SerializeToNode(new RenameEntitlement((uint)rename,1,0,new()));
    var row=representative with{Level=level,StateJson=state.ToJsonString(),FavoriteSlot=(byte)favorite};
    projections.Add(new{Row=row,Roster=Packets.Roster(new[]{row},50)});
    actorRows.Add(row);
}
actorRows.AddRange(new[]{"existing","new_account","p32"}.SelectMany(store.ListCharacters));
{
    var negative=System.Text.Json.Nodes.JsonNode.Parse(representative.StateJson)!.AsObject();
    negative["durability"]=JsonSerializer.SerializeToNode(new Dictionary<string,int>{{"65547",-1}});
    actorRows.Add(representative with{StateJson=negative.ToJsonString()});
}
var actors=new List<object>();var actorGame=new GameServer(cfg,store,log);
var skillCases=new List<object>();
void SkillView(CharRow row){
    var session=new GameSession{Authed=true,Account=row.AccountId,Selected=row,Perks=SoloPerks.Legacy,Phase="Selected",GamePort=10019};
    var body=(byte[])typeof(GameServer).GetMethod("SkillPacketFor",System.Reflection.BindingFlags.Instance|System.Reflection.BindingFlags.NonPublic)!.Invoke(actorGame,[session])!;
    skillCases.Add(new{Row=row,Contract=false,Body=body});
}
var questCases=new List<object>();var questActivities=new ActivityControl(Path.Combine(Path.GetDirectoryName(output)!,"quest-activities"));
void QuestView(CharRow row){
    var available=QuestCatalog.Available(row,questActivities);
    var active=QuestCatalog.EffectiveAccepted(row,CharStore.GetAcceptedQuests(row));
    questCases.Add(new{Row=row,Available=available,Body21=Packets.QuestList(row.Level,available),CompletedIds=QuestCatalog.EffectiveCompleted(row),Completed=QuestCatalog.Completed(row),ActiveIds=active,Active=Packets.ActiveQuestList(active,row)});
}
foreach(var row in actorRows){
    var session=new GameSession{Authed=true,Account=row.AccountId,Selected=row,Perks=SoloPerks.Legacy,Phase="Selected",GamePort=10019};
    byte[] Invoke(string name,params object[] extra)=>(byte[])typeof(GameServer).GetMethod(name,System.Reflection.BindingFlags.Instance|System.Reflection.BindingFlags.NonPublic)!.Invoke(actorGame,new object[]{session}.Concat(extra).ToArray())!;
    actors.Add(new{Row=row,AdventureLevel=store.AdventureFor(row.AccountId).Level,Scene=Invoke("UserInfo637For",(byte)1,false),Selected=Invoke("SelectedUserInfo549For"),Town=Invoke("TownUserInfo549For"),Skill19=Invoke("SkillPacketFor")});
    QuestView(row);
    SkillView(row);
}
for(int variant=0;variant<6;variant++){
    var state=System.Text.Json.Nodes.JsonNode.Parse(representative.StateJson)!.AsObject();state["level"]=100;state["grow_type"]=0x31;
    var skills=state["skills"]!.Deserialize<List<int[]>>()!;
    if(variant<3)foreach(int id in NativeSkillMetadata.Rows()[0].Keys.Take(3))skills.Add([id,2,240+skills.Count]);
    if(variant==0){state["gm_sp"]=50;state["sp_spent"]=100;state["gm_tp"]=20;}
    if(variant==1){state["completed_quests"]=JsonSerializer.SerializeToNode(new uint[]{2674});state["solo_duel_tp"]=2;}
    if(variant==2)skills.Add([86,4,242]);
    if(variant==3){skills.Add([1,0,243]);state["skill_commands"]=JsonSerializer.SerializeToNode(new Dictionary<int,byte[]>{{174,[1,4]},{5,[12,6]}});}
    if(variant==4){state["gm_sp"]=-100000;state["gm_tp"]=-1000;state["sp_spent"]=-1;}
    if(variant==5)skills.Add([174,10,245]);
    state["skills"]=JsonSerializer.SerializeToNode(skills);SkillView(representative with{Level=100,StateJson=state.ToJsonString()});
}
for(int variant=0;variant<6;variant++){
    var state=System.Text.Json.Nodes.JsonNode.Parse(representative.StateJson)!.AsObject();
    uint[] completed=variant switch{0=>[6211,6308,6352],1=>[12384],2=>[12401],3=>[3868,3869],4=>[0,29999,30000,40000,3145,3156],_=>[3868,3873]};
    state["completed_quests"]=JsonSerializer.SerializeToNode(completed);
    if(variant==3)state["faction_question_answers"]=JsonSerializer.SerializeToNode(new Dictionary<string,int>{{"3868",2},{"3869",1}});
    if(variant==5)state["faction_question_answers"]=JsonSerializer.SerializeToNode(new Dictionary<string,int>{{"3868",99}});
    QuestView(representative with{StateJson=state.ToJsonString()});
}
var profiles=new List<object>();
void Profile(string account){
    using var sql=new MySqlConnection(connection);sql.Open();using var cmd=new MySqlCommand("SELECT revision,globals_json FROM cn100_world WHERE singleton=1",sql);
    long rev;JsonElement data;using(var reader=cmd.ExecuteReader()){if(!reader.Read())throw new InvalidOperationException("Profile world");rev=reader.GetInt64(0);data=JsonSerializer.Deserialize<JsonElement>(reader.GetString(1));}
    long now=DateTimeOffset.UtcNow.ToUnixTimeSeconds();var profile=store.GetAdventureProfile(account);
    profiles.Add(new{Account=account,Now=now,Revision=rev,Globals=data,Rows=store.ListCharacters(account),Body=Packets.AdventureInfo(0,profile,false),NameBody=Packets.AdventureName(profile.Name),Level=profile.Progress.Level});
}
foreach(var account in new[]{"existing","new_account","p32"})Profile(account);
if(!store.RegisterAdventureName("existing","联调冒险团",false))throw new InvalidOperationException("Source registered adventure name");
Profile("existing");
// Native-state fixture import exercises the actual original read path for
// collection pins, mastery, saturated progress and service-period rollover.
using(var sql=new MySqlConnection(connection)){
    sql.Open();using var world=new MySqlCommand("SELECT globals_json FROM cn100_world WHERE singleton=1",sql);
    var root=System.Text.Json.Nodes.JsonNode.Parse((string)world.ExecuteScalar()!)!.AsObject();
    var team=root["AdventureAccounts"]!["existing"]!.AsObject();
    var rows=store.ListCharacters("existing").Take(2).ToArray();
    for(int i=0;i<rows.Length;i++){
        var state=System.Text.Json.Nodes.JsonNode.Parse(rows[i].StateJson)!.AsObject();state["level"]=100;state["grow_type"]=i==0?0x31:0x21;state["exp"]=5317313722UL;
        var row=rows[i] with{Level=100,StateJson=state.ToJsonString()};using var update=new MySqlCommand("UPDATE cn100_characters SET snapshot_json=@json WHERE character_id=@id",sql);
        update.Parameters.AddWithValue("@json",JsonSerializer.Serialize(row));update.Parameters.AddWithValue("@id",row.Id);update.ExecuteNonQuery();
    }
    var today=DateTimeOffset.UtcNow.ToOffset(TimeSpan.FromHours(8)).AddHours(-6).Date;
    team["Retired"]=2000000000UL;team["Extra"]=4000000000UL;team["Redeemed"]=1000000000UL;team["Capsule"]=100000000UL;
    team["CapsuleWeek"]=(today-new DateTime(2018,2,22)).Days/7;team["Settled"]=2UL;team["Crystals"]=42;team["Month"]=today.Year*100+today.Month;
    team["Glory"]=18;team["Coins"]=27;team["LoginDays"]=15;
    team["Display"]=JsonSerializer.SerializeToNode(new Dictionary<int,int>{{1,rows[1].Id}});
    team["MasteryByCharacter"]=JsonSerializer.SerializeToNode(new Dictionary<int,ulong>{{rows[0].Id,1000000UL},{rows[1].Id,2040000UL}});
    team["Purchases"]=JsonSerializer.SerializeToNode(new Dictionary<int,int>{{10303912,3},{10303908,1}});
    team["Record"]=JsonSerializer.SerializeToNode(new AdventureRecord(7,9,3,2,4));
    using var save=new MySqlCommand("UPDATE cn100_world SET revision=revision+1,globals_json=@json WHERE singleton=1",sql);save.Parameters.AddWithValue("@json",root.ToJsonString());save.ExecuteNonQuery();
}
store=new CharStore(cfg,log,Path.Combine(Path.GetDirectoryName(output)!,"source-world"));Profile("existing");
using(var sql=new MySqlConnection(connection)){
    sql.Open();using var update=new MySqlCommand("UPDATE cn100_world SET revision=revision+1,globals_json=JSON_SET(globals_json,'$.AdventureAccounts.existing.Month',0,'$.AdventureAccounts.existing.CapsuleWeek',-1) WHERE singleton=1",sql);update.ExecuteNonQuery();
}
store=new CharStore(cfg,log,Path.Combine(Path.GetDirectoryName(output)!,"source-world"));Profile("existing");
var bags=new List<object>();var bagBase=store.ListCharacters("existing")[0];
for(int index=0;index<4;index++){
    var state=System.Text.Json.Nodes.JsonNode.Parse(bagBase.StateJson)!.AsObject();
    if(index>0){
        state["gold"]=12345;state["inventory_expansion_stage"]=2;
        state["inventory"]=JsonSerializer.SerializeToNode(new long[][]{[1,1,3],[9,101011020,1],[65,710,5]});
        state["unsealed"]=JsonSerializer.SerializeToNode(new Dictionary<string,object>{{"9",new{count=3,ids=new[]{1,2,3},w1=new[]{20,30,40},w2=new[]{50,60,70}}}});
        state["durability"]=JsonSerializer.SerializeToNode(new Dictionary<string,int>{{"9",index==3?-1:0}});
    }
    var raw=bagBase with{StateJson=state.ToJsonString()};JsonElement bagGlobals;long revisionBag;
    using(var sql=new MySqlConnection(connection)){
        sql.Open();using var read=new MySqlCommand("SELECT globals_json FROM cn100_world WHERE singleton=1",sql);
        var root=System.Text.Json.Nodes.JsonNode.Parse((string)read.ExecuteScalar()!)!.AsObject();
        long[] counts=new long[12];if(index==2){counts[0]=4;counts[4]=100;counts[10]=2;}
        root["AccountFixedMaterials"]!["existing"]=JsonSerializer.SerializeToNode(new{Version=1,Revision=index,Counts=counts});
        using var update=new MySqlCommand("UPDATE cn100_characters SET snapshot_json=@json WHERE character_id=@id",sql);update.Parameters.AddWithValue("@json",JsonSerializer.Serialize(raw));update.Parameters.AddWithValue("@id",raw.Id);update.ExecuteNonQuery();
        using var save=new MySqlCommand("UPDATE cn100_world SET revision=revision+1,globals_json=@json WHERE singleton=1",sql);save.Parameters.AddWithValue("@json",root.ToJsonString());save.ExecuteNonQuery();
        using var world=new MySqlCommand("SELECT revision,globals_json FROM cn100_world WHERE singleton=1",sql);using var r=world.ExecuteReader();if(!r.Read())throw new InvalidOperationException("Bag world");revisionBag=r.GetInt64(0);bagGlobals=JsonSerializer.Deserialize<JsonElement>(r.GetString(1));
    }
    store=new CharStore(cfg,log,Path.Combine(Path.GetDirectoryName(output)!,"source-world"));
    var projected=store.ListCharacters("existing").Single(r=>r.Id==raw.Id);
    bags.Add(new{Raw=raw,Globals=bagGlobals,Revision=revisionBag,Body=Packets.ItemMain13Town((uint)CharStore.GetGold(projected),CharStore.GetInventory(projected),(ushort)CharStore.GetExpansionExtraSlots(projected),CharStore.GetUnsealed(projected),CharStore.GetDurability(projected))});
}
var accountCases=NativeAdventureAccountOracle.Read(store,store.ListCharacters("existing")[0]);
var skinCases=NativeSkinOracle.Read(representative,actorRows);
var eliteCases=NativeEliteOracle.Read(representative,actorRows);
var weeklyCases=NativeEliteOracle.Weekly(store,representative);
var challengeCases=NativeChallengeOracle.Refresh(store,"existing");
var wornCases=NativeWornOracle.Read(actorRows,representative);
var gameResult=await NativeGameOracle.Run(connection,Path.GetDirectoryName(output)!);
var fatigueCases=NativeFatigueOracle.Read();
File.WriteAllBytes(output,JsonSerializer.SerializeToUtf8Bytes(new{InitialAccount=JsonSerializer.Deserialize<JsonElement>(InitialAccountJson),InitialClock=1798300000000L,Operations=operations,Accounts=accounts,WorldRevision=revision,Globals=JsonSerializer.Deserialize<JsonElement>(globals),RoleSteps=roleSteps,Projections=projections,Actors=actors,Profiles=profiles,Bags=bags,AdventureAccountCases=accountCases,Game=gameResult,Metadata=NativeStaticMetadata.Read(),QuestMetadata=NativeQuestMetadata.Read(),QuestCases=questCases,QuestProgressMetadata=NativeQuestProgressOracle.Metadata(),QuestProgressCases=NativeQuestProgressOracle.Read(representative),SkillMetadata=NativeSkillMetadata.Read(),SkillCases=skillCases,SkinCases=skinCases,EliteCases=eliteCases,WeeklyCases=weeklyCases,ChallengeMetadata=NativeChallengeMetadata.Read(),ChallengeCases=challengeCases,WornCases=wornCases,FatigueCases=fatigueCases,DailyQuestIds=NativeFatigueOracle.DailyIds()}));
Console.WriteLine($"CSHARP_AUTH_SOURCE_PASS operations={operations.Count} accounts={accounts.Length} world={revision}");
Console.WriteLine($"CSHARP_ROLE_SOURCE_PASS steps={roleSteps.Count} projections={projections.Count}");
Console.WriteLine($"CSHARP_ACTOR_SOURCE_PASS rows={actors.Count}");
Console.WriteLine($"CSHARP_ADVENTURE_PROFILE_SOURCE_PASS cases={profiles.Count}");
Console.WriteLine($"CSHARP_QUEST_SOURCE_PASS rows={questCases.Count} availability=actual");

sealed class FixtureClock:TimeProvider{
    public long Milliseconds=1798300000000L;
    public override DateTimeOffset GetUtcNow()=>DateTimeOffset.FromUnixTimeMilliseconds(Milliseconds);
}
