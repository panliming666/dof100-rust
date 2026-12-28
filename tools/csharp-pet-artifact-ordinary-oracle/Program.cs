using FreshRoot;
using MySqlConnector;
using System.Collections.Concurrent;
using System.Reflection;
using System.Text.Json;
using System.Text.Json.Nodes;
using System.Text.RegularExpressions;
System.Text.Encoding.RegisterProvider(System.Text.CodePagesEncodingProvider.Instance);
const BindingFlags Private=BindingFlags.Instance|BindingFlags.NonPublic;
if(args.Length!=1)throw new ArgumentException("Explicit evidence output");
var source=Environment.GetEnvironmentVariable("SOURCE_COMMIT")!;
var rust=Environment.GetEnvironmentVariable("RUST_COMMIT")!;
if(source!="68d38fbd5e2a26e6cbef6a500325a27299ddac1f"||!Regex.IsMatch(rust,"^[a-f0-9]{40}$"))throw new InvalidOperationException("Pinned source and rust commits");
var connection=Environment.GetEnvironmentVariable("CN100_MYSQL_CONNECTION")!;
var options=new MySqlConnectionStringBuilder(connection);
var dbUser=Environment.GetEnvironmentVariable("CN100_DB_USER")??throw new InvalidOperationException("Temporary database identity required");
if(!Regex.IsMatch(dbUser,"^audit_[a-f0-9]{12}$")||options.Server!="127.0.0.1"||options.Port!=33360||options.UserID!=dbUser||
    !Regex.IsMatch(options.Database,"^dnf100_game_source_[0-9]+$"))throw new InvalidOperationException("Dedicated source DB");
var dir=Path.GetDirectoryName(Path.GetFullPath(args[0]))!;Directory.CreateDirectory(dir);
var config=new AppConfig();CharStore.InitializeMySql(config);
var log=new FileLog(Path.Combine(dir,"source-log"));
var store=new CharStore(config,log,Path.Combine(dir,"source-world"));
var owner=Environment.GetEnvironmentVariable("PET_ARTIFACT_ORDINARY_TEST_OWNER")??throw new InvalidOperationException("Temporary game identity required");
var gamePassword=Environment.GetEnvironmentVariable("PET_ARTIFACT_ORDINARY_TEST_PASSWORD")??throw new InvalidOperationException("Temporary game credential required");
if(!Regex.IsMatch(owner,"^pat_[a-f0-9]{12}$")||!Regex.IsMatch(gamePassword,"^[a-f0-9]{48}$")||store.Counts()!=(0,0)||!store.CreateAccount(owner,gamePassword))throw new InvalidOperationException("Fresh source DB or temporary credential rejected");
var roles=new[]{store.CreateCharacter(owner,"宠装",0,0,0)!,store.CreateCharacter(owner,"门槛",0,1,0)!};
var commit=typeof(CharStore).GetMethod("CommitCharacterState",Private,null,[typeof(CharRow),typeof(string)],null)!;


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
for(int i=0;i<roles.Length;i++){
    var current=store.SetLevel(owner,roles[i].Id,i==0?100:60)!;
    var state=JsonNode.Parse(current.StateJson)!.AsObject();
    state["tutorial_finished"]=true;state["accepted_quests"]=new JsonArray(3181);state["completed_quests"]=new JsonArray();
    state["gold"]=12345;state["equipment"]=new JsonArray();state["inventory"]=new JsonArray(new JsonArray(121,10319635,2));
    var pets=new List<PetItem>{new(1000,63002,4001+(uint)i,"小龙",40,1642,64,10006119,1){ExpHundredths=5}};
    if(i==0){
       pets.Add(new(160,63501,111));pets.Add(new(161,63501,222));pets.Add(new(162,64015,333));pets.Add(new(163,63514,444));pets.Add(new(164,64501,555));pets.Add(new(167,64503,777));
    }else pets.Add(new(164,64506,888));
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
    var before=Snapshot();var physical=Physical();var revision=Revision();
    var previous=store.FindCharacter(roles[role].Id)!;
    if(sqlFault)Sql("CREATE TRIGGER pet_artifact_ordinary_fault BEFORE UPDATE ON cn100_world FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='isolated ordinary pet artifact relocation failure'");
    CharStore.PetMove? move;
    try{move=store.MovePet(previous,from,sourceSlot,first,to,destination,second,1);}finally{if(sqlFault)Sql("DROP TRIGGER pet_artifact_ordinary_fault");}
    if((move!=null)!=saved)throw new InvalidOperationException("Source artifact movement result "+name);
    byte[]? bagPacket=null,wornPacket=null,ack=null,details=null,weaponPacket=null;
    if(saved){
        var after=move!.Row;
        if(Revision()!=revision+1 || CharStore.GetGold(previous)!=CharStore.GetGold(after))throw new InvalidOperationException("Source one atomic commit "+name);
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
var final=Snapshot();
var rules=PetArtifacts.Items.Where(v=>v.Key<100000 && v.Value.ExperienceRate==0 && v.Value.First==0 && v.Value.Second==0).OrderBy(v=>v.Key)
    .Select(v=>new object[]{v.Key,v.Value.Group.ToString(),v.Value.OwnerLevel,v.Value.PetLevel,v.Value.Fame,v.Value.ExperienceRate,v.Value.First,v.Value.Second}).ToArray();
if(rules.Length!=50 || PetArtifacts.Items.Where(v=>v.Key<100000 && v.Value.ExperienceRate==0 && v.Value.First==0 && v.Value.Second==0).Any(v=>FestivalSupplies.EventOf(v.Key)!=0 || CharStore.VoucherDays(v.Key)!=0))throw new InvalidOperationException("Source ordinary artifact catalog changed");
File.WriteAllBytes(args[0],JsonSerializer.SerializeToUtf8Bytes(new{SourceCommit=source,RustCommit=rust,Initial=initial,Now=now,Steps=steps,Commits=commits,Final=final,Rules=rules}));
Console.WriteLine($"CSHARP_PET_ARTIFACT_ORDINARY_PASS steps={steps.Count} commits={commits} rules={rules.Length}");
