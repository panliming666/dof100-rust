using FreshRoot;
using MySqlConnector;
using System.Collections.Concurrent;
using System.Reflection;
using System.Text.Json;
using System.Text.Json.Nodes;
using System.Text.RegularExpressions;
string sourcePhase="metadata";
try{
System.Text.Encoding.RegisterProvider(System.Text.CodePagesEncodingProvider.Instance);
const BindingFlags Private=BindingFlags.Instance|BindingFlags.NonPublic;
uint[] legacyLow=[2747155,2747156,2747170,2747171,2747185,2747186];
var expectedColors=new[]{PetArtifacts.Color.Red,PetArtifacts.Color.Red,PetArtifacts.Color.Blue,PetArtifacts.Color.Blue,PetArtifacts.Color.Green,PetArtifacts.Color.Green};
var sourceLowPet=PetProgress.New(1000,63000,4003);
var levelTen=new CharRow(1,"pure",0,"纯目录",10,0,"{}");
var levelNine=levelTen with {Level=9};
var form=PetProgress.Definition(sourceLowPet.Item);
if(form is not {Egg:false,Start:1,Max:>0,Kind:not(178 or 377)}||sourceLowPet.Level!=1||
   legacyLow.Distinct().Count()!=6)throw new InvalidOperationException("Source old valid adult pet");
for(int i=0;i<legacyLow.Length;i++){
    var id=legacyLow[i];
    if(!PetArtifacts.Items.TryGetValue(id,out var rule)||rule.Group!=expectedColors[i]||
       rule.OwnerLevel!=10||rule.PetLevel!=0||rule.Fame!=(i is 2 or 3?21:30)||
       rule.ExperienceRate!=0||rule.First!=0||rule.Second!=0||
       FestivalSupplies.EventOf(id)!=0||CharStore.VoucherDays(id)!=0||
       !rule.Allows(levelTen,sourceLowPet)||rule.Allows(levelNine,sourceLowPet)||
       rule.Allows(levelTen,sourceLowPet with{Serial=0})||rule.Allows(levelTen,sourceLowPet with{Slot=0})||
       rule.Allows(levelTen,null))throw new InvalidOperationException("Original legacy low ordinary artifact rule");
}
var selectedRules=PetArtifacts.Items.Where(v=>(v.Key<100000||legacyLow.Contains(v.Key)) && v.Value.ExperienceRate==0 && v.Value.First==0 && v.Value.Second==0).OrderBy(v=>v.Key).ToArray();
var rules=selectedRules.Select(v=>new object[]{v.Key,v.Value.Group.ToString(),v.Value.OwnerLevel,v.Value.PetLevel,v.Value.Fame,v.Value.ExperienceRate,v.Value.First,v.Value.Second}).ToArray();
if(rules.Length!=56||selectedRules.Any(v=>FestivalSupplies.EventOf(v.Key)!=0||CharStore.VoucherDays(v.Key)!=0))throw new InvalidOperationException("Source ordinary artifact catalog changed");
if(args.Length==1&&args[0]=="--metadata"){
    Console.WriteLine("CSHARP_PET_ARTIFACT_ORDINARY_PURE_PASS rules=56 low=6 colors=3 owner=10");
    return;
}
if(args.Length!=1)throw new ArgumentException("Explicit evidence output");
sourcePhase="environment";
var source=Environment.GetEnvironmentVariable("SOURCE_COMMIT")!;
var rust=Environment.GetEnvironmentVariable("RUST_COMMIT")!;
if(source!="68d38fbd5e2a26e6cbef6a500325a27299ddac1f"||!Regex.IsMatch(rust,"^[a-f0-9]{40}$"))throw new InvalidOperationException("Pinned source and rust commits");
var connection=Environment.GetEnvironmentVariable("CN100_MYSQL_CONNECTION")!;
var options=new MySqlConnectionStringBuilder(connection);
var dbUser=Environment.GetEnvironmentVariable("CN100_DB_USER")??throw new InvalidOperationException("Temporary database identity required");
if(!Regex.IsMatch(dbUser,"^audit_[a-f0-9]{12}$")||options.Server!="127.0.0.1"||options.Port!=33360||options.UserID!=dbUser||
    !Regex.IsMatch(options.Database,"^dnf100_game_source_[0-9]+$"))throw new InvalidOperationException("Dedicated source DB");
var dir=Path.GetDirectoryName(Path.GetFullPath(args[0]))!;Directory.CreateDirectory(dir);
sourcePhase="source-database-initialize";
var config=new AppConfig();CharStore.InitializeMySql(config);
var log=new FileLog(Path.Combine(dir,"source-log"));
var store=new CharStore(config,log,Path.Combine(dir,"source-world"));
sourcePhase="source-account";
var owner=Environment.GetEnvironmentVariable("PET_ARTIFACT_ORDINARY_TEST_OWNER")??throw new InvalidOperationException("Temporary game identity required");
var gamePassword=Environment.GetEnvironmentVariable("PET_ARTIFACT_ORDINARY_TEST_PASSWORD")??throw new InvalidOperationException("Temporary game credential required");
if(!Regex.IsMatch(owner,"^pat_[a-f0-9]{12}$")||!Regex.IsMatch(gamePassword,"^[a-f0-9]{48}$")||store.Counts()!=(0,0)||!store.CreateAccount(owner,gamePassword))throw new InvalidOperationException("Fresh source DB or temporary credential rejected");
sourcePhase="source-role-create";
var roles=new[]{store.CreateCharacter(owner,"宠装",0,0,0)!,store.CreateCharacter(owner,"门槛",0,1,0)!,store.CreateCharacter(owner,"旧装",0,2,0)!,store.CreateCharacter(owner,"低阶",0,3,0)!};
var commit=typeof(CharStore).GetMethod("CommitCharacterState",Private,null,[typeof(CharRow),typeof(string)],null)!;


sourcePhase="source-database-open";
using var sql=new MySqlConnection(connection);sql.Open();
string Scalar(string command){using var q=new MySqlCommand(command,sql);return Convert.ToString(q.ExecuteScalar())!;}
void Sql(string command){using var q=new MySqlCommand(command,sql);q.ExecuteNonQuery();}
string[] Rows(string command){using var q=new MySqlCommand(command,sql);using var r=q.ExecuteReader();var rows=new List<string>();while(r.Read())rows.Add(r.GetString(0));return rows.ToArray();}
object Snapshot()=>new{
    Accounts=Rows("SELECT snapshot_json FROM cn100_accounts ORDER BY ordinal_value").Select(s=>JsonNode.Parse(s)).ToArray(),
    Characters=Rows("SELECT snapshot_json FROM cn100_characters ORDER BY ordinal_value").Select(s=>JsonNode.Parse(s)).ToArray(),
    Revision=long.Parse(Scalar("SELECT revision FROM cn100_world WHERE singleton=1")),
    Globals=JsonNode.Parse(Scalar("SELECT globals_json FROM cn100_world WHERE singleton=1"))
};
string Physical()=>JsonSerializer.Serialize(new{
    Account=Rows("SELECT snapshot_json FROM cn100_accounts ORDER BY ordinal_value"),
    Roles=Rows("SELECT snapshot_json FROM cn100_characters ORDER BY ordinal_value"),
    World=Rows("SELECT CONCAT(revision,':',globals_json) FROM cn100_world"),
    Documents=Rows("SELECT CONCAT(document_key,':',revision,':',payload) FROM cn100_documents ORDER BY document_key")
});
long Revision()=>long.Parse(Scalar("SELECT revision FROM cn100_world WHERE singleton=1"));
sourcePhase="source-existing-assets";
for(int i=0;i<roles.Length;i++){
    var expectedLevel=i switch{0=>100,1=>60,2=>10,_=>9};
    var current=store.SetLevel(owner,roles[i].Id,expectedLevel)!;
    if(current.Level!=expectedLevel)throw new InvalidOperationException("Original legal role fixture level");
    var state=JsonNode.Parse(current.StateJson)!.AsObject();
    state["tutorial_finished"]=true;state["accepted_quests"]=i<2?new JsonArray(3181):new JsonArray();state["completed_quests"]=new JsonArray();
    state["gold"]=12345;state["equipment"]=new JsonArray();state["inventory"]=new JsonArray(new JsonArray(121,10319635,2));
    var pets=i<2?new List<PetItem>{new(1000,63002,4001+(uint)i,"小龙",40,1642,64,10006119,1){ExpHundredths=5}}:
        new List<PetItem>{PetProgress.New(1000,63000,4001+(uint)i) with{Name="旧宠",Satiety=64}};
    if(i==0){
       pets.Add(new(160,63501,111));pets.Add(new(161,63501,222));pets.Add(new(162,64015,333));pets.Add(new(163,63514,444));pets.Add(new(164,64501,555));pets.Add(new(167,64503,777));
    }else if(i==1) pets.Add(new(164,64506,888));
    else if(i==2)for(int a=0;a<legacyLow.Length;a++)pets.Add(new(160+a,legacyLow[a],711u+(uint)a));
    else pets.Add(new(160,legacyLow[0],811));
    var definition=PetProgress.Definition(63002);
    if(definition is null || definition.Egg || definition.Kind is 178 or 377)throw new InvalidOperationException("Source main pet form");
    state["pet_inventory"]=JsonSerializer.SerializeToNode(pets);
    if(commit.Invoke(store,[store.FindCharacter(current.Id)!,state.ToJsonString()])==null)throw new InvalidOperationException("Source seed "+i);
}
var initial=Snapshot();long now=DateTimeOffset.UtcNow.ToUnixTimeSeconds();
var steps=new List<object>();int commits=0;
var host=new GameServer(config,store,log,new AuthPending());
var craftProjection=typeof(GameServer).GetMethod("ProjectCraftPacket",Private)!;
string[] Assets(CharRow row)=>PetInventory.Read(row).Select(v=>JsonSerializer.Serialize(v with{Slot=0})).Order().ToArray();
void Step(string name,int role,byte from,ushort sourceSlot,uint first,byte to,ushort destination,uint second,bool saved=false,bool sqlFault=false){
    sourcePhase=name+"-before";
    var before=Snapshot();var physical=Physical();var revision=Revision();
    var previous=store.FindCharacter(roles[role].Id)!;
    if(sqlFault)Sql("CREATE TRIGGER pet_artifact_ordinary_fault BEFORE UPDATE ON cn100_world FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='isolated ordinary pet artifact relocation failure'");
    CharStore.PetMove? move;
    sourcePhase=name+"-move";
    try{move=store.MovePet(previous,from,sourceSlot,first,to,destination,second,1);}finally{if(sqlFault)Sql("DROP TRIGGER pet_artifact_ordinary_fault");}
    sourcePhase=name+"-verify";
    if((move!=null)!=saved)throw new InvalidOperationException("Source artifact movement result "+name);
    byte[]? bagPacket=null,wornPacket=null,ack=null,details=null,weaponPacket=null;
    if(saved){
        var after=move!.Row;
        if(Revision()!=revision+1 || CharStore.GetGold(previous)!=CharStore.GetGold(after) || CharStore.GetCera(previous)!=CharStore.GetCera(after))throw new InvalidOperationException("Source one atomic commit "+name);
        if(!Assets(previous).SequenceEqual(Assets(after)) || !CharStore.GetInventory(previous).SequenceEqual(CharStore.GetInventory(after)) ||
           PetInventory.Read(previous).Single(p=>p.Slot==1000)!=PetInventory.Read(after).Single(p=>p.Slot==1000))
            throw new InvalidOperationException("Source original pet/gear conservation "+name);
        var session=new GameSession{Authed=true,Account=owner,Selected=after,Roster=store.ListCharacters(owner),Phase="Town",Town=38,Area=1,Perks=SoloPerks.Legacy,GamePort=10019,IsLoopback=true};
        var pets=PetInventory.Read(after);details=PetInventory.Details(pets);bagPacket=PetInventory.Bag(pets);
        wornPacket=(byte[])craftProjection.Invoke(host,[session,(byte)0,(ushort)13,Packets.WornSnapshot13(after)])!;
        var weapon=CharStore.GetEquipment(after).FirstOrDefault(e=>e.EquipSlot==11);
        weaponPacket=(byte[])craftProjection.Invoke(host,[session,(byte)0,(ushort)14,Packets.WornUpdate14(12,11,weapon.ItemId,CharStore.GetUnsealed(after),CharStore.GetDurability(after))])!;
        ack=Packets.MoveItemspaceAck(from,sourceSlot,1,to,move.Destination);
        commits++;
    }else if(Physical()!=physical)throw new InvalidOperationException("Source rejected artifact movement changed state "+name);
    steps.Add(new{Name=name,Role=role,From=from,Source=sourceSlot,First=first,To=to,Target=destination,Second=second,Before=before,After=Snapshot(),Saved=saved,SqlFault=sqlFault,Ack=ack,Details=details,BagPacket=bagPacket,WornPacket=wornPacket,WeaponPacket=weaponPacket});
}
Step("first-auto-equip-closed",0,7,160,63501,3,ushort.MaxValue,0);
Step("insufficient-main-pet-level",0,7,163,63514,3,29,0);
Step("insufficient-owner-level",1,7,164,64506,3,28,0);
Step("stale-source-template",0,7,160,63502,3,29,0);
Step("stale-destination-template",0,7,160,63501,7,161,0);
Step("same-cell",0,7,160,63501,7,160,63501);
Step("cross-category",0,7,160,63501,7,216,0);
Step("same-template-distinct-original-instances",0,7,160,63501,7,161,63501,true);
Step("explicit-bag-empty-cell",0,7,161,63501,7,166,0,true);
Step("red-explicit-nonfixed-slot",0,7,160,63501,3,29,0,true);
Step("duplicate-color-other-slot",0,7,166,63501,3,27,0);
Step("same-color-auto-original-swap",0,7,166,63501,3,ushort.MaxValue,0,true);
Step("different-color-cannot-overwrite",0,7,162,64015,3,29,63501);
Step("blue-explicit-existing-slot",0,7,162,64015,3,27,0,true);
Step("isolated-sql-fault-before-green",0,7,164,64501,3,28,0,sqlFault:true);
Step("green-explicit-retry",0,7,164,64501,3,28,0,true);
Step("explicit-unequip-to-empty-bag",0,3,27,64015,7,162,0,true);
Step("automatic-unequip-to-empty-bag",0,3,29,63501,7,ushort.MaxValue,0,true);
Step("reverse-same-color-bag-swap",0,3,28,64501,7,167,64503,true);
Step("other-character-missing-artifact",1,7,160,63501,7,166,0);
Step("automatic-bag-first-empty",0,7,166,63501,7,ushort.MaxValue,0,true);
// The new six exact source templates are pre-held synthetic test objects;
// no NPC purchase, reward, acquisition or eligibility is opened.
Step("low-insufficient-owner",3,7,160,2747155,3,29,0);
Step("low-first-auto-closed",2,7,160,2747155,3,ushort.MaxValue,0);
Step("low-stale-template",2,7,160,2747156,3,29,0);
Step("low-bag-existing-swap",2,7,160,2747155,7,161,2747156,true);
Step("low-red-wear",2,7,160,2747156,3,29,0,true);
Step("low-duplicate-color-closed",2,7,161,2747155,3,27,0);
Step("low-red-original-replace",2,7,161,2747155,3,ushort.MaxValue,0,true);
Step("low-blue-wear",2,7,162,2747170,3,27,0,true);
Step("low-blue-original-replace",2,7,163,2747171,3,ushort.MaxValue,0,true);
Step("low-green-rollback",2,7,164,2747185,3,28,0,sqlFault:true);
Step("low-green-wear-retry",2,7,164,2747185,3,28,0,true);
Step("low-green-original-replace",2,7,165,2747186,3,ushort.MaxValue,0,true);
Step("low-red-unequip",2,3,29,2747155,7,160,0,true);
Step("low-blue-unequip",2,3,27,2747171,7,162,0,true);
Step("low-green-unequip",2,3,28,2747186,7,164,0,true);
Step("low-other-character-missing",1,7,160,2747155,3,29,0);
sourcePhase="source-reopen";
var final=Snapshot();
var finalPhysical=Physical();
var envelope=new CharStore(config,log,Path.Combine(dir,"source-world-reopen"));
var reselected=envelope.ListCharacters(owner).Single(v=>v.Id==roles[2].Id);
if(reselected!=store.FindCharacter(roles[2].Id)||Physical()!=finalPhysical)
    throw new InvalidOperationException("Original reopened role persisted without mutation");
if(steps.Count!=37||commits!=20)throw new InvalidOperationException("Original ordinary low artifact full case count");
File.WriteAllBytes(args[0],JsonSerializer.SerializeToUtf8Bytes(new{SourceCommit=source,RustCommit=rust,Initial=initial,Now=now,Steps=steps,Commits=commits,Final=final,Rules=rules}));
Console.WriteLine($"CSHARP_PET_ARTIFACT_ORDINARY_PASS steps={steps.Count} commits={commits} rules={rules.Length} low=6");

}
catch(Exception error)
{
    // Always retain only the fixed source phase and local line; no SQL,
    // original records, connection values, or exception messages are printed.
    string category=error switch {MySqlException=>"mysql",TargetInvocationException=>"reflection",
        InvalidOperationException=>"invalid-operation",ArgumentException=>"argument",IOException=>"io",
        JsonException=>"json",_=>"other"};
    var frame=new System.Diagnostics.StackTrace(error,true).GetFrames()
        .FirstOrDefault(f=>Path.GetFileName(f.GetFileName())=="Program.cs"&&f.GetFileLineNumber()>0);
    if(!Regex.IsMatch(sourcePhase,"^[a-z0-9-]{1,80}$"))sourcePhase="unknown";
    Console.WriteLine($"CSHARP_PET_ARTIFACT_ORDINARY_DIAGNOSTIC phase={sourcePhase} category={category} line={frame?.GetFileLineNumber()??0}");
    Environment.ExitCode=1;
}
