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
var owner=Environment.GetEnvironmentVariable("LAND_ASSEMBLY_ORDINARY_TEST_OWNER")??throw new InvalidOperationException("Temporary game identity required");
var gamePassword=Environment.GetEnvironmentVariable("LAND_ASSEMBLY_ORDINARY_TEST_PASSWORD")??throw new InvalidOperationException("Temporary game credential required");
if(!Regex.IsMatch(owner,"^lja_[a-f0-9]{12}$")||!Regex.IsMatch(gamePassword,"^[a-f0-9]{48}$")||store.Counts()!=(0,0)||!store.CreateAccount(owner,gamePassword))throw new InvalidOperationException("Fresh source DB or temporary credential rejected");
var roles=Enumerable.Range(0,4).Select(i=>store.CreateCharacter(owner,$"组装{i}",0,i,0)!).ToArray();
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

var recipes=Enumerable.Range(10092904,9).Select(id=>(Drawing:id,Recipe:LostLandCN.Drawing(id)!)).ToArray();
foreach(var (drawing,recipe) in recipes){
    if(CharStore.CategoryRange(drawing)!=(65,120)||CharStore.CategoryRange(recipe.Equipment)!=(9,64)||
       recipe.Ingredients.Any(item=>CharStore.CategoryRange(item)!=(121,176))||
       EquipmentMetadata.Rarity(recipe.Equipment)!=3||EquipmentMetadata.Level(recipe.Equipment)!=70||
       FestivalSupplies.EventOf(drawing)!=0||CharStore.VoucherDays(drawing)!=0)
        throw new InvalidOperationException("Pinned ordinary recipe metadata changed");
}
var metadata=recipes.Select(v=>new object[]{v.Drawing,v.Recipe.Equipment,v.Recipe.Ingredients,v.Recipe.Name}).ToArray();
for(int i=0;i<roles.Length;i++){
    var current=store.SetLevel(owner,roles[i].Id,100)!;
    var state=JsonNode.Parse(current.StateJson)!.AsObject();
    state["tutorial_finished"]=true;state["accepted_quests"]=new JsonArray();state["completed_quests"]=new JsonArray();
    state["gold"]=12345;state["equipment"]=new JsonArray();
    var inventory=new JsonArray();
    void Add(int pos,int item,int amount=1)=>inventory.Add(new JsonArray(pos,item,amount));
    var first=recipes[0];
    if(i==0){
        Add(9,first.Recipe.Equipment);
        for(int j=0;j<recipes.Length;j++)Add(65+j,recipes[j].Drawing);
        foreach(var item in recipes.SelectMany(x=>x.Recipe.Ingredients).Distinct().Order())Add(121+item-10092857,item);
        Add(148,first.Recipe.Ingredients[0],2);
        state["sort_lock"]=new JsonObject{["121"]=true};
    }else if(i==1){
        for(int pos=9;pos<=40;pos++)Add(pos,first.Recipe.Equipment);
        Add(65,first.Drawing);
        for(int j=0;j<3;j++)Add(121+j,first.Recipe.Ingredients[j]);
    }else if(i==2){
        Add(65,first.Drawing);Add(66,first.Drawing);Add(67,10006118);
        for(int j=0;j<2;j++)Add(121+j,first.Recipe.Ingredients[j]);
        state["sort_lock"]=new JsonObject{["65"]=true};
    }else{
        state["inventory_expansion_stage"]=3;
        for(int pos=9;pos<=63;pos++)Add(pos,first.Recipe.Equipment);
        Add(3,first.Drawing);
        for(int j=0;j<3;j++)Add(174+j,first.Recipe.Ingredients[j]);
    }
    state["inventory"]=inventory;
    if(commit.Invoke(store,[store.FindCharacter(current.Id)!,state.ToJsonString()])==null)throw new InvalidOperationException("Source seed "+i);
}
var initial=Snapshot();long now=DateTimeOffset.UtcNow.ToUnixTimeSeconds();
var steps=new List<object>();int commits=0;
void Step(string name,int role,int slot,bool saved=false,bool sqlFault=false){
    var before=Snapshot();var physical=Physical();var revision=Revision();
    var previous=store.FindCharacter(roles[role].Id)!;
    if(sqlFault)Sql("CREATE TRIGGER land_assembly_ordinary_fault BEFORE UPDATE ON cn100_world FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='isolated ordinary assembly failure'");
    CharStore.AssemblyReceipt? result;string reason;
    try{result=store.AssembleLandJewelry(previous,slot,out reason);}finally{if(sqlFault)Sql("DROP TRIGGER land_assembly_ordinary_fault");}
    if((result!=null)!=saved)throw new InvalidOperationException("Source assembly status "+name);
    if(saved){
        var item=CharStore.GetInventory(previous).Single(v=>v.Slot==slot);
        var recipe=LostLandCN.Drawing(item.ItemId)!;
        var totals=CharStore.GetInventory(previous).GroupBy(v=>v.ItemId).ToDictionary(g=>g.Key,g=>g.Sum(v=>v.Count));
        foreach(var cost in recipe.Ingredients.Select(v=>(long)v).Prepend(item.ItemId)){totals[cost]--;if(totals[cost]==0)totals.Remove(cost);}
        var product=(long)recipe.Equipment;totals[product]=totals.GetValueOrDefault(product)+1;
        var actual=CharStore.GetInventory(result!.Row).GroupBy(v=>v.ItemId).ToDictionary(g=>g.Key,g=>g.Sum(v=>v.Count));
        if(!actual.OrderBy(v=>v.Key).SequenceEqual(totals.OrderBy(v=>v.Key)) || Revision()!=revision+1 ||
            CharStore.GetGold(previous)!=CharStore.GetGold(result.Row))throw new InvalidOperationException("Source resource conservation "+name);
        commits++;
    }else if(physical!=Physical())throw new InvalidOperationException("Source failure mutated durable state "+name);
    steps.Add(new{Name=name,Role=role,Slot=slot,Saved=saved,SqlFault=sqlFault,Before=before,After=Snapshot(),Reason=reason,Ack=result==null?null:Convert.ToBase64String(result.Packet),ProductName=result?.Name});
}
Step("atomic-save-failure",0,65,sqlFault:true);
for(int i=0;i<9;i++)Step("fixed-recipe-"+i,0,65+i,true);
Step("spent-drawing-repeat",0,65);
Step("full-equipment-bag",1,65);
Step("locked-drawing",2,65);
Step("missing-third-fragment",2,66);
Step("unknown-existing-item",2,67);
Step("expanded-bag-first-free-64",3,3,true);
var final=Snapshot();
File.WriteAllBytes(args[0],JsonSerializer.SerializeToUtf8Bytes(new{SourceCommit=source,RustCommit=rust,Initial=initial,Now=now,Steps=steps,Commits=commits,Final=final,Metadata=metadata}));
Console.WriteLine($"CSHARP_LAND_ASSEMBLY_ORDINARY_PASS steps={steps.Count} commits={commits} recipes={recipes.Length}");
