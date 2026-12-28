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
var owner=Environment.GetEnvironmentVariable("ORDINARY_PET_ITEMS_TEST_OWNER")??throw new InvalidOperationException("Temporary game identity required");
var gamePassword=Environment.GetEnvironmentVariable("ORDINARY_PET_ITEMS_TEST_PASSWORD")??throw new InvalidOperationException("Temporary game credential required");
if(!Regex.IsMatch(owner,"^opi_[a-f0-9]{12}$")||!Regex.IsMatch(gamePassword,"^[a-f0-9]{48}$")||store.Counts()!=(0,0)||!store.CreateAccount(owner,gamePassword))throw new InvalidOperationException("Fresh source DB or temporary credential rejected");
var roles=new[]{store.CreateCharacter(owner,"宠珠",0,0,0)!,store.CreateCharacter(owner,"门槛",0,1,0)!};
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
var rule=PetBeads.Rules.Value[10006118];
if(rule.Card!=10006119||rule.MinimumLevel!=1||rule.Targets.Length!=0||rule.Materials.Length!=0||FestivalSupplies.EventOf(10006118)!=0||CharStore.VoucherDays(10006118)!=0)
    throw new InvalidOperationException("Original fixed ordinary bead rule changed");
for(int i=0;i<roles.Length;i++){
    var current=store.SetLevel(owner,roles[i].Id,100)!;
    var state=JsonNode.Parse(current.StateJson)!.AsObject();
    state["tutorial_finished"]=true;state["accepted_quests"]=new JsonArray(3181);state["completed_quests"]=new JsonArray();
    state["gold"]=12345;state["equipment"]=new JsonArray();
    var inventory=new JsonArray();
    inventory.Add(new JsonArray(65,10006118,2));
    inventory.Add(new JsonArray(121,10319635,2));
    state["inventory"]=inventory;
    var pets=new List<PetItem>{
       new(1000,63000,(uint)(101+i*10),"小龙",10,71,77,0,0){ExpHundredths=19},
       new(0,63002,(uint)(102+i*10),"旁宠",40,1642,89),
       new(1,63006,(uint)(103+i*10),"蛋")
    };
    if(i==0){pets.Add(new(216,24,10));pets.Add(new(217,24,4));pets.Add(new(218,25,7));pets.Add(new(219,26,3));pets.Add(new(221,24,int.MaxValue-1));pets.Add(new(222,24,2));}
    else pets.Add(new(216,25,2));
    state["pet_inventory"]=JsonSerializer.SerializeToNode(pets);
    if(i==1)state["sort_lock"]=new JsonObject{["65"]=true};
    if(commit.Invoke(store,[store.FindCharacter(current.Id)!,state.ToJsonString()])==null)throw new InvalidOperationException("Source seed "+i);
}
var initial=Snapshot();long now=DateTimeOffset.UtcNow.ToUnixTimeSeconds();
var steps=new List<object>();int commits=0;
var host=new GameServer(config,store,log,new AuthPending());
var craftProjection=typeof(GameServer).GetMethod("ProjectCraftPacket",Private)!;
void Step(string name,int role,ushort material,byte list,ushort target,uint context=0,bool saved=false,bool sqlFault=false){
    var before=Snapshot();var physical=Physical();var revision=Revision();
    var previous=store.FindCharacter(roles[role].Id)!;
    if(sqlFault)Sql("CREATE TRIGGER pet_bead_ordinary_fault BEFORE UPDATE ON cn100_world FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='isolated fixed ordinary pet bead failure'");
    CharRow? after;
    try{after=store.EnchantPet(previous,material,list,target,context);}finally{if(sqlFault)Sql("DROP TRIGGER pet_bead_ordinary_fault");}
    if((after!=null)!=saved)throw new InvalidOperationException("Source ordinary bead status "+name);
    byte[]? delta=null,details=null,bag=null,worn=null,weaponPacket=null,ack=null;
    if(saved){
        var old=PetInventory.Read(previous);var next=PetInventory.Read(after!);var key=list==3?1000:target;
        var at=old.FindIndex(p=>p.Slot==key);
        old[at]=old[at] with{EnchantCard=rule.Card,EnchantStage=0};
        if(Revision()!=revision+1 || !old.SequenceEqual(next) || CharStore.GetGold(previous)!=CharStore.GetGold(after!) ||
           CharStore.GetInventory(previous).Where(v=>v.Slot==material&&v.ItemId==10006118).Sum(v=>v.Count)-
           CharStore.GetInventory(after!).Where(v=>v.Slot==material&&v.ItemId==10006118).Sum(v=>v.Count)!=1)
            throw new InvalidOperationException("Source original pet and exact bead conservation "+name);
        var session=new GameSession{Authed=true,Account=owner,Selected=after,Roster=store.ListCharacters(owner),Phase="Town",Town=38,Area=1,Perks=SoloPerks.Legacy,GamePort=10019,IsLoopback=true};
        var remaining=CharStore.GetInventory(after!).FirstOrDefault(v=>v.Slot==material);
        delta=(byte[])craftProjection.Invoke(host,[session,(byte)0,(ushort)14,Packets.UpdateItem14(material,remaining.ItemId>0?remaining.ItemId:uint.MaxValue,remaining.Count,CharStore.GetUnsealed(after!),CharStore.GetDurability(after!))])!;
        details=PetInventory.Details(next);bag=PetInventory.Bag(next);
        worn=(byte[])craftProjection.Invoke(host,[session,(byte)0,(ushort)13,Packets.WornSnapshot13(after!)])!;
        var weapon=CharStore.GetEquipment(after!).FirstOrDefault(e=>e.EquipSlot==11);
        weaponPacket=(byte[])craftProjection.Invoke(host,[session,(byte)0,(ushort)14,Packets.WornUpdate14(12,11,weapon.ItemId,CharStore.GetUnsealed(after!),CharStore.GetDurability(after!))])!;
        ack=[1,list,..BitConverter.GetBytes(target)];
        commits++;
    }else if(Physical()!=physical)throw new InvalidOperationException("Rejected ordinary bead changed state "+name);
    steps.Add(new{Kind="Bead",Name=name,Role=role,Material=material,List=list,Target=target,Context=context,Before=before,After=Snapshot(),Saved=saved,SqlFault=sqlFault,Delta=delta,Details=details,Bag=bag,Worn=worn,Weapon=weaponPacket,Ack=ack});
}
Step("locked-selected-bead",1,65,3,26);
Step("ordinary-existing-worn-eligible",0,65,3,26,saved:true);
Step("repeat-worn-same-fixed-card",0,65,3,26);
Step("isolated-sql-fault-bag-pet",0,65,7,0,sqlFault:true);
Step("ordinary-existing-bag-eligible-retry",0,65,7,0,saved:true);
Step("last-bead-exhausted",0,65,7,0);
Dictionary<uint,long> FoodTotals(CharRow row)=>PetInventory.Read(row).Where(p=>PetInventory.IsFoodSlot(p.Slot)).GroupBy(p=>p.Item).ToDictionary(g=>g.Key,g=>g.Sum(v=>(long)v.Serial));
void Food(string name,int role,ushort from,uint first,ushort to,uint second,uint count,bool saved=false,bool sqlFault=false){
    var before=Snapshot();var physical=Physical();var revision=Revision();
    var previous=store.FindCharacter(roles[role].Id)!;
    if(sqlFault)Sql("CREATE TRIGGER pet_food_ordinary_fault BEFORE UPDATE ON cn100_world FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='isolated ordinary pet food relocation failure'");
    CharStore.PetMove? result;
    try{result=store.MovePet(previous,7,from,first,7,to,second,count);}finally{if(sqlFault)Sql("DROP TRIGGER pet_food_ordinary_fault");}
    if((result!=null)!=saved)throw new InvalidOperationException("Source ordinary food movement "+name);
    byte[]? bag=null,details=null,worn=null,ack=null,weaponPacket=null;
    if(saved){
        var after=result!.Row;var prior=PetInventory.Read(previous);var next=PetInventory.Read(after);
        if(Revision()!=revision+1 || CharStore.GetGold(previous)!=CharStore.GetGold(after) ||
           !FoodTotals(previous).OrderBy(v=>v.Key).SequenceEqual(FoodTotals(after).OrderBy(v=>v.Key)) ||
           !prior.Where(p=>!PetInventory.IsFoodSlot(p.Slot)).SequenceEqual(next.Where(p=>!PetInventory.IsFoodSlot(p.Slot))) ||
           !CharStore.GetInventory(previous).SequenceEqual(CharStore.GetInventory(after)))
            throw new InvalidOperationException("Source original food stack/non-food conservation "+name);
        var session=new GameSession{Authed=true,Account=owner,Selected=after,Roster=store.ListCharacters(owner),Phase="Town",Town=38,Area=1,Perks=SoloPerks.Legacy,GamePort=10019,IsLoopback=true};
        details=PetInventory.Details(next);bag=PetInventory.Bag(next);
        worn=(byte[])craftProjection.Invoke(host,[session,(byte)0,(ushort)13,Packets.WornSnapshot13(after)])!;
        var weapon=CharStore.GetEquipment(after).FirstOrDefault(e=>e.EquipSlot==11);
        weaponPacket=(byte[])craftProjection.Invoke(host,[session,(byte)0,(ushort)14,Packets.WornUpdate14(12,11,weapon.ItemId,CharStore.GetUnsealed(after),CharStore.GetDurability(after))])!;
        ack=Packets.MoveItemspaceAck(7,from,count,7,result.Destination);
        commits++;
    }else if(Physical()!=physical)throw new InvalidOperationException("Source rejected food movement changed state "+name);
    steps.Add(new{Kind="Food",Name=name,Role=role,Source=from,First=first,Target=to,Second=second,Count=count,Before=before,After=Snapshot(),Saved=saved,SqlFault=sqlFault,Details=details,Bag=bag,Worn=worn,Weapon=weaponPacket,Ack=ack});
}
Food("explicit-whole-stack-empty",0,218,25,223,0,0,true);
Food("split-to-empty",0,216,24,224,0,3,true);
Food("same-template-merge",0,216,24,217,24,5,true);
Food("merge-overflow",0,222,24,221,24,2);
Food("merge-exact-int-max",0,222,24,221,24,1,true);
Food("different-template-whole-swap",0,223,25,219,26,7,true);
Food("same-template-zero-count-swap-not-merge",0,216,24,224,24,0,true);
Food("auto-first-empty-whole-stack",0,219,25,ushort.MaxValue,0,0,true);
Food("auto-first-empty-split",0,217,24,ushort.MaxValue,0,2,true);
Food("stale-food-source-template",0,216,25,226,0,1);
Food("stale-food-destination-template",0,216,24,224,25,1);
Food("partial-unlike-food-invalid",0,216,24,218,25,1);
Food("food-quantity-too-large",0,224,24,226,0,3);
Food("cross-category-not-food",0,216,24,160,0,1);
Food("isolated-food-sql-fault",0,224,24,226,0,1,sqlFault:true);
Food("isolated-food-retry",0,224,24,226,0,1,true);
Food("other-character-no-actual-food-template",1,216,24,217,0,1);
var final=Snapshot();
File.WriteAllBytes(args[0],JsonSerializer.SerializeToUtf8Bytes(new{SourceCommit=source,RustCommit=rust,Initial=initial,Now=now,Steps=steps,Commits=commits,Final=final}));
Console.WriteLine($"CSHARP_ORDINARY_PET_ITEMS_PASS steps={steps.Count} commits={commits}");
