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
var owner=Environment.GetEnvironmentVariable("ROGER_ORDINARY_TEST_OWNER")??throw new InvalidOperationException("Temporary game identity required");
var gamePassword=Environment.GetEnvironmentVariable("ROGER_ORDINARY_TEST_PASSWORD")??throw new InvalidOperationException("Temporary game credential required");
if(!Regex.IsMatch(owner,"^rgo_[a-f0-9]{12}$")||!Regex.IsMatch(gamePassword,"^[a-f0-9]{48}$")||store.Counts()!=(0,0)||!store.CreateAccount(owner,gamePassword))throw new InvalidOperationException("Fresh source DB or temporary credential rejected");
var roles=Enumerable.Range(0,6).Select(i=>store.CreateCharacter(owner,$"生产{i}",0,i,0)!).ToArray();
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


var ids=Enumerable.Range(5057,29).Concat(new[]{5101,5102}).ToArray();
var recipes=ids.Select(id=>(Id:id,Recipe:LevelShops.RogerProduct((uint)id)!)).ToArray();
var metadata=recipes.Select(v=>new object[]{v.Id,v.Recipe.Ingredient,v.Recipe.Required,v.Recipe.Gold,v.Recipe.Result}).ToArray();
foreach(var (_,r) in recipes){
    if(!LevelShops.ProductionMaterial(r.Ingredient)||!LevelShops.ProductionMaterial(r.Result)||
       CharStore.CategoryRange(r.Ingredient)!=(121,176)||CharStore.CategoryRange(r.Result)!=(121,176)||
       r.Required<=0||r.Gold<=0||CharStore.VoucherDays(r.Ingredient)!=0||CharStore.VoucherDays(r.Result)!=0)
        throw new InvalidOperationException("Original ordinary production rule changed");
}
for(int i=0;i<roles.Length;i++){
    var current=store.SetLevel(owner,roles[i].Id,i==3?62:i==1||i==2?63:100)!;
    var state=JsonNode.Parse(current.StateJson)!.AsObject();
    state["tutorial_finished"]=true;state["accepted_quests"]=new JsonArray();state["completed_quests"]=i==1||i==3?new JsonArray(3515):new JsonArray(3156,3159);
    state["gold"]=i==2?49:1000000;state["equipment"]=new JsonArray();
    var bag=new JsonArray();
    void Add(int pos,int item,int count=1)=>bag.Add(new JsonArray(pos,item,count));
    if(i==0){
        state["inventory_expansion_stage"]=3;
        int pos=121;foreach(var item in recipes.Select(v=>v.Recipe.Ingredient).Distinct().Order())Add(pos++,item,100);
        Add(pos,3134,4);
    }else if(i==1){
        Add(121,3228,4);Add(122,3228,6);Add(123,3241,7);Add(124,3030,2);
        state["sort_lock"]=new JsonObject{["124"]=true};
    }else if(i==2||i==3){
        Add(121,3030,3);
    }else if(i==4){
        Add(121,3228,11);for(int pos=122;pos<=152;pos++)Add(pos,3135);
    }else{
        Add(121,3030);Add(122,3134,int.MaxValue);
        for(int pos=123;pos<=152;pos++)Add(pos,3135);
    }
    state["inventory"]=bag;
    if(commit.Invoke(store,[store.FindCharacter(current.Id)!,state.ToJsonString()])==null)throw new InvalidOperationException("Source seed "+i);
}
var initial=Snapshot();long now=DateTimeOffset.UtcNow.ToUnixTimeSeconds();
var steps=new List<object>();int commits=0;
void Step(string name,int role,uint town,uint area,uint recipe,ushort quantity,bool saved=false,bool sqlFault=false){
    var before=Snapshot();var physical=Physical();var revision=Revision();
    var previous=store.FindCharacter(roles[role].Id)!;
    if(sqlFault)Sql("CREATE TRIGGER roger_ordinary_fault BEFORE UPDATE ON cn100_world FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='isolated ordinary material conversion failure'");
    CharStore.RogerProductPlan? result=null;CharRow? after=null;string reason="请回到城镇的罗杰或梅尔文生产窗口。";
    try{
        if(RogerProduction.AtProduction(previous,true,"Town",false,0,0,false,town,area)&&TownResume.RegionAccessAllowed(previous,town,area))
            result=store.CommitRogerProduct(previous,town,area,new RogerProduction.Request(recipe,quantity),out after,out reason);
    }finally{if(sqlFault)Sql("DROP TRIGGER roger_ordinary_fault");}
    if((result!=null&&after!=null)!=saved)throw new InvalidOperationException("Source ordinary production status "+name);
    if(saved){
        var r=LevelShops.RogerProduct(recipe)!;
        var totals=CharStore.GetInventory(previous).GroupBy(v=>v.ItemId).ToDictionary(g=>g.Key,g=>g.Sum(v=>v.Count));
        long debit=(long)r.Required*quantity;
        totals[r.Ingredient]-=debit;if(totals[r.Ingredient]==0)totals.Remove(r.Ingredient);
        totals[r.Result]=totals.GetValueOrDefault(r.Result)+quantity;
        var actual=CharStore.GetInventory(after!).GroupBy(v=>v.ItemId).ToDictionary(g=>g.Key,g=>g.Sum(v=>v.Count));
        if(!actual.OrderBy(v=>v.Key).SequenceEqual(totals.OrderBy(v=>v.Key)) || Revision()!=revision+1 ||
            CharStore.GetGold(previous)-CharStore.GetGold(after!)!=(long)r.Gold*quantity||
            result!.Quantity!=quantity||result.Item!=r.Result)throw new InvalidOperationException("Source original recipe conservation "+name);
        commits++;
    }else if(physical!=Physical())throw new InvalidOperationException("Source rejection mutated durable state "+name);
    steps.Add(new{Name=name,Role=role,Town=town,Area=area,Recipe=recipe,Quantity=quantity,Saved=saved,SqlFault=sqlFault,Before=before,After=Snapshot(),Reason=reason,Ack=result==null?null:Convert.ToBase64String(result.Ack)});
}
Step("atomic-save-fault",0,40,0,5057,2,sqlFault:true);
foreach(var id in ids)Step("fixed-recipe-"+id,0,40,0,(uint)id,(ushort)(id==5057?2:1),true);
Step("legal-repeat-pays-again",0,40,0,5057,1,true);
Step("melvin-existing-qualified-split-merge",1,6,0,5101,1,true);
Step("roger-source-alternate-area",0,40,3,5058,1,true);
Step("melvin-no-completed-prerequisite",2,6,0,5057,1);
Step("melvin-level-62",3,6,0,5057,1);
Step("wrong-public-area",0,40,1,5057,1);
Step("gold-insufficient",2,40,0,5057,1);
Step("locked-input",1,6,0,5057,1);
Step("full-material-bag",4,40,0,5101,1);
Step("full-existing-stack-exact-consume-reuse",5,40,0,5057,1,true);
Step("unknown-recipe",0,40,0,9999,1);
Step("invalid-zero-quantity",0,40,0,5057,0);
var final=Snapshot();
File.WriteAllBytes(args[0],JsonSerializer.SerializeToUtf8Bytes(new{SourceCommit=source,RustCommit=rust,Initial=initial,Now=now,Steps=steps,Commits=commits,Final=final,Metadata=metadata}));
Console.WriteLine($"CSHARP_ROGER_ORDINARY_PASS steps={steps.Count} commits={commits} recipes={recipes.Length}");
