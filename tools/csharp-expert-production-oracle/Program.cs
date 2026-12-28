using FreshRoot;
using MySqlConnector;
using System.Collections.Concurrent;
using System.Reflection;
using System.Text.Json;
using System.Text.Json.Nodes;
using System.Text.RegularExpressions;
const BindingFlags Private=BindingFlags.Instance|BindingFlags.NonPublic;
if(args.Length!=1)throw new ArgumentException("Explicit evidence output");
var source=Environment.GetEnvironmentVariable("SOURCE_COMMIT")!;
var rust=Environment.GetEnvironmentVariable("RUST_COMMIT")!;
if(source!="68d38fbd5e2a26e6cbef6a500325a27299ddac1f"||!Regex.IsMatch(rust,"^[a-f0-9]{40}$"))throw new InvalidOperationException("Pinned source and rust commits");
var connection=Environment.GetEnvironmentVariable("CN100_MYSQL_CONNECTION")!;
var options=new MySqlConnectionStringBuilder(connection);
if(options.Server!="127.0.0.1"||options.Port!=33360||options.UserID!="cn100_audit"||
    !Regex.IsMatch(options.Database,"^dnf100_game_source_[0-9]+$"))throw new InvalidOperationException("Dedicated source DB");
var dir=Path.GetDirectoryName(Path.GetFullPath(args[0]))!;Directory.CreateDirectory(dir);
var config=new AppConfig();CharStore.InitializeMySql(config);
var log=new FileLog(Path.Combine(dir,"source-log"));
var store=new CharStore(config,log,Path.Combine(dir,"source-world"));
const string owner="expert_production_owner";
if(store.Counts()!=(0,0)||!store.CreateAccount(owner,"economy-test-only"))throw new InvalidOperationException("Fresh source DB");
var roles=new[]{store.CreateCharacter(owner,"附魔生产",0,0,0)!,store.CreateCharacter(owner,"炼金生产",0,1,0)!,store.CreateCharacter(owner,"控偶生产",0,2,0)!,store.CreateCharacter(owner,"提取器制作",0,3,0)!,store.CreateCharacter(owner,"满背包角色",0,4,0)!,store.CreateCharacter(owner,"经验角色",0,5,0)!};
var commit=typeof(CharStore).GetMethod("CommitCharacterState",Private,null,[typeof(CharRow),typeof(string)],null)!;
var core=typeof(GameServer).GetMethod("DispatchCoreAsync",Private)!;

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
GameSession Session(Stream stream,CharRow? selected,bool authed=true,string phase="Town")=>new(){Authed=authed,Account=authed?owner:null,Selected=selected,Roster=authed?store.ListCharacters(owner):[],Phase=phase,Town=38,Area=1,Stream=stream,Perks=SoloPerks.Legacy,GamePort=10019,IsLoopback=true};
async Task<byte[][]> Dispatch(GameServer host,GameSession session,MemoryStream stream,ushort op,byte[] body){
    stream.SetLength(0);stream.Position=0;
    await(Task)core.Invoke(host,[stream,session,"expert-production-source",op,body,null,null])!;
    using var capture=new MemoryStream(stream.ToArray(),writable:false);
    var frames=new List<byte[]>();while(capture.Position<capture.Length)frames.Add(await Wire.ReadServerFrameAsync(capture,CancellationToken.None));return frames.ToArray();
}
var professions=new[]{1,2,4,1,1,2};
var withSkills=typeof(CharStore).GetMethod("WithSkillsAndSpSpent",BindingFlags.Static|BindingFlags.NonPublic)!;
for(int i=0;i<roles.Length;i++){
    var current=store.SetLevel(owner,roles[i].Id,i==5?30:80)!;
    var state=JsonNode.Parse(current.StateJson)!.AsObject();
    state["tutorial_finished"]=true;state["accepted_quests"]=new JsonArray(3181);state["completed_quests"]=new JsonArray();state["gold"]=10000;
    if(i==2){state["accepted_quests"]=new JsonArray(3181,11018);state["completed_quests"]=new JsonArray(2712,11016,11017);}
    int rank=i==5?1:11,exp=i==5?0:1195;
    var recipes=i switch {0=>new[]{10015129,2600141},1=>new[]{2600149,2600054,2600401},2=>new[]{2600083,2600084},3 or 4=>new[]{10015129,2600512},_=>new[]{2600149,2600054}};
    state["expert_job"]=new JsonObject{["id"]=professions[i],["exp"]=exp,["level"]=rank,["durability"]=professions[i]==1?700:0,["machine_level"]=professions[i]==1?rank:0,["giveups"]=0,["recipes"]=JsonSerializer.SerializeToNode(recipes)};
    var inv=new JsonArray();
    void Add(int slot,long item,long count)=>inv.Add(new JsonArray(slot,item,count));
    if(i==0){Add(233,2610030,5);Add(363,3033,80);Add(365,3035,60);Add(367,3037,1000);}
    else{
      foreach(var e in CharStore.GetInventory(current).Where(e=>e.Slot is >=363 and <=374))Add(e.Slot,e.ItemId,e.Count);
      if(i==1){Add(65,2600000,2);Add(121,3302,3);Add(233,2610024,5);Add(234,2610024,10);state["inventory_locks"]=new JsonObject{["233"]=true};}
      if(i==2)Add(233,2610042,5);
      if(i==3)Add(121,3167,30);
      if(i==4){Add(121,3167,30);foreach(int slot in Enumerable.Range(3,6).Concat(Enumerable.Range(65,32)))Add(slot,8474,1);}
      if(i==5)Add(233,2610024,3);
    }
    state["inventory"]=inv;
    var skillset=CharStore.GetSkills(current);ExpertJobs.LearnSkill(current,ExpertJobs.Paths.Single(p=>p.Id==professions[i]),skillset);
    string seeded=(string)withSkills.Invoke(null,[state.ToJsonString(),skillset,CharStore.GetSpSpent(current)])!;
    if(commit.Invoke(store,[store.FindCharacter(current.Id)!,seeded])==null)throw new InvalidOperationException("Source seed "+i);
}
var warmGame=new GameServer(config,store,log,new AuthPending());
using(var warmWire=new MemoryStream()){
    var warm=Session(warmWire,null,true,"CharacterList");
    for(byte i=0;i<roles.Length;i++){
        var frames=await Dispatch(warmGame,warm,warmWire,4,[i,0]);
        if(!frames.Any(f=>f[0]==1&&BitConverter.ToUInt16(f,1)==4&&f[16]==1))throw new InvalidOperationException("Source warm C4 "+i);
        await Dispatch(warmGame,warm,warmWire,7,[]);
    }
}
var initial=Snapshot();long now=DateTimeOffset.UtcNow.ToUnixTimeSeconds();
var game=new GameServer(config,store,log,new AuthPending());using var wire=new MemoryStream();var actor=Session(wire,null,true,"CharacterList");
var steps=new List<object>();var selections=new List<object>();int commits=0;
async Task Select(byte index){
    if(actor.Selected!=null)await Dispatch(game,actor,wire,7,[]);
    var frames=await Dispatch(game,actor,wire,4,[index,0]);
    if(!frames.Any(f=>f[0]==1&&BitConverter.ToUInt16(f,1)==4&&f[16]==1))throw new InvalidOperationException("Source select "+index);
    var detail=frames.Where(f=>f[0]==0&&(BitConverter.ToUInt16(f,1)==205||BitConverter.ToUInt16(f,1)==13&&f.Length>172&&f[16]==0)).ToArray();
    if(detail.Length!=2)throw new InvalidOperationException("Source profession selection packets "+index+" count "+detail.Length);
    selections.Add(new{Index=index,Frames=detail,After=Snapshot()});
}
byte[] Produce(int recipe,ushort count,ushort catalyst=ushort.MaxValue)=>[..BitConverter.GetBytes(recipe),..BitConverter.GetBytes(count),..BitConverter.GetBytes(catalyst)];
async Task Step(string name,byte[] body,int count,bool saved=false,bool sqlFault=false,bool random=false){
    long rev=Revision();string raw=Physical();var before=Snapshot();
    if(sqlFault)Sql("CREATE TRIGGER expert_production_fault BEFORE UPDATE ON cn100_world FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='isolated expert production failure'");
    byte[][] frames;
    try{frames=await Dispatch(game,actor,wire,238,body);}finally{if(sqlFault)Sql("DROP TRIGGER expert_production_fault");}
    if(frames.Length!=count)throw new InvalidOperationException($"Source frame count {name}: {frames.Length} expected {count}");
    if(saved){if(Revision()!=rev+1)throw new InvalidOperationException("Source commit "+name);commits++;}
    else if(Physical()!=raw)throw new InvalidOperationException("Rejected/readonly source mutated "+name);
    if(random){int gain=frames.Single(f=>f[0]==1&&BitConverter.ToUInt16(f,1)==238)[^1];if(gain is <1 or >2)throw new InvalidOperationException("Source random production gain "+gain);}
    steps.Add(new{Name=name,Role=actor.Selected!.Slot,Opcode=238,Body=body,Frames=frames,Before=before,After=Snapshot(),Saved=saved,SqlFault=sqlFault,Random=random});
}
await Select(0);
await Step("invalid-length",[],1);
await Step("invalid-catalyst",Produce(2600141,1,0),1);
await Step("unlearned-recipe",Produce(2600142,1),1);
await Step("wrong-profession",Produce(2600054,1),1);
await Step("zero-count",Produce(2600141,0),1);
await Step("excess-count",Produce(2600141,1000),1);
await Step("fixed-cost-sql-fault",Produce(2600141,3),1,sqlFault:true);
await Step("fixed-cost-produce",Produce(2600141,3),6,true);
await Step("insufficient-input",Produce(2600141,3),1);
await Select(1);
await Step("merge-ordinary-output",Produce(2600054,2),5,true);
await Step("fixed-exchange-sql-fault",Produce(2600401,2),1,sqlFault:true);
await Step("fixed-exchange-both-colors",Produce(2600401,2),6,true);
await Step("insufficient-exchange-input",Produce(2600401,999),1);
await Select(2);
await Step("doll-practice",Produce(2600084,2),5,true);
await Select(3);
await Step("separate-tool-copies",Produce(2600512,2),7,true);
await Select(4);
await Step("full-bag-no-debit",Produce(2600512,1),1);
await Select(5);
await Step("bounded-random-experience",Produce(2600054,1),6,true,random:true);
await Select(0);await Select(1);await Select(2);await Select(3);await Select(5);
var final=Snapshot();
var dragon=(Dictionary<int,ExpertJobs.Formula>)typeof(ExpertJobs).GetField("DragonBeads",BindingFlags.Static|BindingFlags.NonPublic)!.GetValue(null)!;
var stack=typeof(CharStore).GetMethod("StackCapacity",BindingFlags.Static|BindingFlags.NonPublic)!;
var products=new SortedDictionary<long,object>();
foreach(var id in ExpertJobs.Recipes.Values.Concat(dragon.Values).Select(f=>(long)f.Product).Distinct()){
    if(QuestRewards.IsEquipment(id)||EquipmentMetadata.WornSlot(id)>=0)throw new InvalidOperationException("Source gear product "+id);
    var range=CharStore.CategoryRange(id);
    products[id]=new{range.Start,range.End,Capacity=(long)stack.Invoke(null,[id])!,Separate=CharStore.SeparateCopies(id)};
}
File.WriteAllBytes(args[0],JsonSerializer.SerializeToUtf8Bytes(new{SourceCommit=source,RustCommit=rust,Initial=initial,Now=now,Steps=steps,Selections=selections,Commits=commits,Final=final,Products=products}));
Console.WriteLine($"CSHARP_EXPERT_PRODUCTION_PASS steps={steps.Count} commits={commits} selections={selections.Count} products={products.Count}");
