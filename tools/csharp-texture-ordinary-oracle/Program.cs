using FreshRoot;
using MySqlConnector;
using System.Collections.Concurrent;
using System.Reflection;
using System.Text.Json;
using System.Text.Json.Nodes;
using System.Text.RegularExpressions;
System.Text.Encoding.RegisterProvider(System.Text.CodePagesEncodingProvider.Instance);
const BindingFlags Private=BindingFlags.Instance|BindingFlags.NonPublic;
const string Source="68d38fbd5e2a26e6cbef6a500325a27299ddac1f";
int[] costItems=[3137,3141,3146,3160,3150];
var sourceCatalog=EquipmentAdjustments.Data.Value;
var selectedRows=sourceCatalog.Texture
    .Where(v=>EquipmentMetadata.Rarity(v.Key)==4&&EquipmentMetadata.Level(v.Key) is 85 or 95)
    .OrderBy(v=>v.Key).ToArray();
var metadataRows=selectedRows.Select(v=>new object[]{v.Key,EquipmentMetadata.Level(v.Key),EquipmentMetadata.WornSlot(v.Key),v.Value}).ToArray();
for(int i=0;i<5;i++){
    var costs=sourceCatalog.TextureCosts[i];
    if(costs.Count!=3||costs.GetValueOrDefault(0)!=500000||costs.GetValueOrDefault(10099775)!=1||costs.GetValueOrDefault(costItems[i])!=80||
       CharStore.CategoryRange(costItems[i])!=(121,176))throw new InvalidOperationException("Pinned ordinary source costs changed");
}
if(selectedRows.Length!=700||selectedRows.Count(v=>EquipmentMetadata.Level(v.Key)==85)!=300||
   selectedRows.Count(v=>EquipmentMetadata.Level(v.Key)==95)!=400)throw new InvalidOperationException("Pinned old ordinary source catalog scope");
foreach(var (item,variants) in selectedRows){
    int level=EquipmentMetadata.Level(item),part=EquipmentMetadata.WornSlot(item);
    if(variants.Length!=5||variants.Distinct().Count()!=5||!variants.Contains(item)||part is <12 or >16||
       variants.Any(id=>EquipmentMetadata.Rarity(id)!=4||EquipmentMetadata.Level(id)!=level||EquipmentMetadata.WornSlot(id)!=part||
            CharStore.WornSlotForEquipment(id)!=part||CharStore.CategoryRange(id)!=(9,64)||CharStore.VoucherDays(id)!=0))
        throw new InvalidOperationException("Pinned old ordinary texture metadata mismatch");
}
var metadata=new{SourceCommit=Source,Costs=costItems,Rows=metadataRows};
if(args.Length==2&&args[0]=="--metadata"){
    var expected=JsonNode.Parse(File.ReadAllText(args[1]));
    if(!JsonNode.DeepEquals(expected,JsonSerializer.SerializeToNode(metadata)))throw new InvalidOperationException("Rust catalog differs from real pure C# source");
    Console.WriteLine("CSHARP_TEXTURE_METADATA_PASS rows=700 old85=300 old95=400 materials=5");
    return;
}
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
var owner=Environment.GetEnvironmentVariable("TEXTURE_ORDINARY_TEST_OWNER")??throw new InvalidOperationException("Temporary game identity required");
var gamePassword=Environment.GetEnvironmentVariable("TEXTURE_ORDINARY_TEST_PASSWORD")??throw new InvalidOperationException("Temporary game credential required");
if(!Regex.IsMatch(owner,"^txo_[a-f0-9]{12}$")||!Regex.IsMatch(gamePassword,"^[a-f0-9]{48}$")||store.Counts()!=(0,0)||!store.CreateAccount(owner,gamePassword))throw new InvalidOperationException("Fresh source DB or temporary credential rejected");
var roles=Enumerable.Range(0,4).Select(i=>store.CreateCharacter(owner,$"材质{i}",0,i,0)!).ToArray();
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


var pieces=Enumerable.Range(0,5).Select(t=>selectedRows.First(v=>EquipmentMetadata.WornSlot(v.Key)==12+t&&
    EquipmentMetadata.Level(v.Key)==(t<2?85:95)&&v.Value[t]!=v.Key)).ToArray();
for(int i=0;i<roles.Length;i++){
    var current=store.SetLevel(owner,roles[i].Id,100)!;
    var state=JsonNode.Parse(current.StateJson)!.AsObject();
    state["tutorial_finished"]=true;state["accepted_quests"]=new JsonArray();state["completed_quests"]=new JsonArray();
    state["gold"]=i==2?499999:3000000;state["equipment"]=new JsonArray();
    var inventory=new JsonArray();
    void Add(int pos,long item,int count=1)=>inventory.Add(new JsonArray(pos,item,count));
    if(i==0){
        for(int t=0;t<5;t++){Add(9+t,pieces[t].Key);Add(121+t,costItems[t],t==0?2:80);}
        Add(126,costItems[0],30);Add(127,costItems[0],50);Add(373,10099775,5);
        state["sort_lock"]=new JsonObject{["121"]=true};
        state["durability"]=new JsonObject{["9"]=RepairCatalog.MaxDurability((int)pieces[0].Key)-4};
        state["equipment_craft"]=new JsonObject{["9"]=JsonSerializer.SerializeToNode(new CharStore.CraftState(pieces[0].Key,Upgrade:3,BoundByWear:true))};
        state["skill_switch_cn"]=JsonSerializer.SerializeToNode(new SkillSwitchCN.Loadout(0,[new((byte)CharStore.ActorSlotForEquipSlot(EquipmentMetadata.WornSlot(pieces[0].Key)),0,9,pieces[0].Key)]));
    }else{
        foreach(var e in CharStore.GetInventory(current).Where(e=>e.Slot is >=363 and <=374))Add(e.Slot,e.ItemId,(int)e.Count);
        Add(9,pieces[0].Key);
        if(i!=1)Add(121,costItems[0],80);
        if(i==1){Add(10,pieces[0].Key);state["sort_lock"]=new JsonObject{["9"]=true};}
    }
    state["inventory"]=inventory;
    if(commit.Invoke(store,[store.FindCharacter(current.Id)!,state.ToJsonString()])==null)throw new InvalidOperationException("Source seed "+i);
}
if(store.ActiveSwitch(store.FindCharacter(roles[0].Id)!).Parts.Length!=1)throw new InvalidOperationException("Source existing registration not valid");
var initial=Snapshot();long now=DateTimeOffset.UtcNow.ToUnixTimeSeconds();
var steps=new List<object>();int commits=0;
var host=new GameServer(config,store,log,new AuthPending());
var craftProjection=typeof(GameServer).GetMethod("ProjectCraftPacket",Private)!;
var switchProjection=typeof(GameServer).GetMethod("SwitchPacket",BindingFlags.Static|BindingFlags.NonPublic)!;
void Step(string name,int role,ushort slot,byte texture,bool saved=false,bool sqlFault=false){
    var before=Snapshot();var physical=Physical();var revision=Revision();
    var previous=store.FindCharacter(roles[role].Id)!;
    if(sqlFault)Sql("CREATE TRIGGER texture_ordinary_fault BEFORE UPDATE ON cn100_world FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='isolated ordinary texture failure'");
    CharStore.AdjustmentResult? result;string reason;
    try{result=store.ChangeTexture(previous,slot,texture,0,out reason);}finally{if(sqlFault)Sql("DROP TRIGGER texture_ordinary_fault");}
    if((result!=null)!=saved)throw new InvalidOperationException("Source texture status "+name);
    var delta=new List<string>();string? gold=null,switchView=null;
    if(saved){
        var after=result!.Row;
        var original=CharStore.GetInventory(previous).Single(v=>v.Slot==slot);
        long output=sourceCatalog.Texture[original.ItemId][texture];
        var totals=CharStore.GetInventory(previous).GroupBy(v=>v.ItemId).ToDictionary(g=>g.Key,g=>g.Sum(v=>v.Count));
        foreach(var (cost,amount) in new (long,long)[]{(original.ItemId,1),(10099775,1),(costItems[texture],80)}){
            totals[cost]-=amount;if(totals[cost]==0)totals.Remove(cost);
        }
        totals[output]=totals.GetValueOrDefault(output)+1;
        var actual=CharStore.GetInventory(after).GroupBy(v=>v.ItemId).ToDictionary(g=>g.Key,g=>g.Sum(v=>v.Count));
        if(!actual.OrderBy(v=>v.Key).SequenceEqual(totals.OrderBy(v=>v.Key)) || Revision()!=revision+1 ||
            CharStore.GetGold(previous)-CharStore.GetGold(after)!=500000 ||
            !CharStore.GetInventory(after).Any(v=>v.Slot==slot&&v.ItemId==output&&v.Count==1))
            throw new InvalidOperationException("Source ordinary texture conservation "+name);
        var oldCraft=CharStore.GetCraftState(previous).GetValueOrDefault(slot);
        if(oldCraft!=null&&CharStore.GetCraftState(after).GetValueOrDefault(slot)!=(oldCraft with{Item=output}))
            throw new InvalidOperationException("Source original craft attributes "+name);
        if(CharStore.GetDurability(previous).GetValueOrDefault(slot)!=CharStore.GetDurability(after).GetValueOrDefault(slot)||
           CharStore.GetEquipment(previous).SequenceEqual(CharStore.GetEquipment(after))==false)
            throw new InvalidOperationException("Source unchanged wear/durability "+name);
        var session=new GameSession{Authed=true,Account=owner,Selected=after,Phase="Town",Perks=SoloPerks.Legacy,GamePort=10019,IsLoopback=true};
        var oldBag=CharStore.GetInventory(previous);var nextBag=CharStore.GetInventory(after);
        foreach(int pos in oldBag.Select(v=>v.Slot).Union(nextBag.Select(v=>v.Slot)).Order()){
            var a=oldBag.SingleOrDefault(v=>v.Slot==pos);var z=nextBag.SingleOrDefault(v=>v.Slot==pos);
            if(a==z)continue;
            var raw=Packets.UpdateItem14(pos,z.ItemId>0?z.ItemId:uint.MaxValue,z.Count,CharStore.GetUnsealed(after),CharStore.GetDurability(after));
            var projected=(byte[])craftProjection.Invoke(host,[session,(byte)0,(ushort)14,raw])!;
            delta.Add(Convert.ToBase64String(projected));
        }
        gold=Convert.ToBase64String(Packets.GoldWallet14((uint)CharStore.GetGold(after)));
        if(SkillSwitchCN.Has(previous)){
            var active=store.ActiveSwitch(after);
            if(active.Parts.Length!=1 || (slot==9&&active.Parts[0].Item!=output))
                throw new InvalidOperationException("Source exact registration preservation "+name);
            switchView=Convert.ToBase64String((byte[])switchProjection.Invoke(null,[active,null])!);
        }
        commits++;
    }else if(physical!=Physical())throw new InvalidOperationException("Source failure mutated durable state "+name);
    steps.Add(new{Name=name,Role=role,Slot=slot,Texture=texture,Saved=saved,SqlFault=sqlFault,Before=before,After=Snapshot(),Reason=reason,Delta=delta,Gold=gold,Switch=switchView});
}
Step("atomic-save-fault",0,9,0,sqlFault:true);
for(byte t=0;t<5;t++)Step("old-fixed-texture-"+t,0,(ushort)(9+t),t,true);
Step("same-current-texture",0,9,0);
Step("locked-armor",1,9,0);
Step("missing-ordinary-material",1,10,0);
Step("gold-insufficient",2,9,0);
Step("shared-soul-exhausted-other-role",3,9,0);
Step("invalid-texture",3,9,5);
var final=Snapshot();
File.WriteAllBytes(args[0],JsonSerializer.SerializeToUtf8Bytes(new{SourceCommit=source,RustCommit=rust,Initial=initial,Now=now,Steps=steps,Commits=commits,Final=final,Metadata=metadata}));
Console.WriteLine($"CSHARP_TEXTURE_ORDINARY_PASS steps={steps.Count} commits={commits} rows={metadataRows.Length}");
