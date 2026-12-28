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
const string owner="expert_recipe_owner";
if(store.Counts()!=(0,0)||!store.CreateAccount(owner,"economy-test-only"))throw new InvalidOperationException("Fresh source DB");
var roles=new[]{store.CreateCharacter(owner,"炼金角色",0,0,0)!,store.CreateCharacter(owner,"控偶角色",0,1,0)!,store.CreateCharacter(owner,"附魔角色",0,2,0)!};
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
    await(Task)core.Invoke(host,[stream,session,"expert-recipe-source",op,body,null,null])!;
    using var capture=new MemoryStream(stream.ToArray(),writable:false);
    var frames=new List<byte[]>();while(capture.Position<capture.Length)frames.Add(await Wire.ReadServerFrameAsync(capture,CancellationToken.None));return frames.ToArray();
}
var professions=new[]{2,4,1};
var withSkills=typeof(CharStore).GetMethod("WithSkillsAndSpSpent",BindingFlags.Static|BindingFlags.NonPublic)!;
for(int i=0;i<roles.Length;i++){
    var current=store.SetLevel(owner,roles[i].Id,30)!;
    if(current.Level!=30)throw new InvalidOperationException("Source fixture level");
    var state=JsonNode.Parse(current.StateJson)!.AsObject();
    state["tutorial_finished"]=true;state["accepted_quests"]=new JsonArray(3181);state["completed_quests"]=new JsonArray();
    state["expert_job"]=new JsonObject{["id"]=professions[i],["exp"]=0,["level"]=1,["durability"]=i==2?300:0,["machine_level"]=i==2?1:0,["giveups"]=0,["recipes"]=new JsonArray(ExpertJobs.Paths.Single(p=>p.Id==professions[i]).Recipe)};
    if(i==0){
        state["inventory"]=new JsonArray(new JsonArray(65,2600054,2),new JsonArray(66,2600056,1),new JsonArray(67,2600084,1),new JsonArray(68,2600055,1),new JsonArray(69,2600055,1),new JsonArray(70,10015129,1),new JsonArray(71,2600639,1),new JsonArray(121,2600055,1));
        state["inventory_locks"]=new JsonObject{["68"]=true};
    }else if(i==1)state["inventory"]=new JsonArray(new JsonArray(65,2600084,1),new JsonArray(66,2600087,1));
    else state["inventory"]=new JsonArray(new JsonArray(3,2600142,1),new JsonArray(65,2600141,1));
    var skillset=CharStore.GetSkills(current);ExpertJobs.LearnSkill(current,ExpertJobs.Paths.Single(p=>p.Id==professions[i]),skillset);
    string seeded=(string)withSkills.Invoke(null,[state.ToJsonString(),skillset,CharStore.GetSpSpent(current)])!;
    if(commit.Invoke(store,[store.FindCharacter(current.Id)!,seeded])==null)throw new InvalidOperationException("Source seed");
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
    var detail=frames.Where(f=>f[0]==0&&BitConverter.ToUInt16(f,1)==205).ToArray();
    if(detail.Length!=1)throw new InvalidOperationException("Source profession selection packet "+index+" count "+detail.Length);
    selections.Add(new{Index=index,Frames=detail,After=Snapshot()});
}
byte[] Use(ushort slot,uint code)=>[..BitConverter.GetBytes(slot),..BitConverter.GetBytes(123u),..BitConverter.GetBytes(code)];
async Task Step(string name,ushort slot,uint code,int count,bool saved=false,bool sqlFault=false){
    byte[] body=Use(slot,code);long rev=Revision();string raw=Physical();var before=Snapshot();
    if(sqlFault)Sql("CREATE TRIGGER expert_recipe_fault BEFORE UPDATE ON cn100_world FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='isolated expert recipe failure'");
    byte[][] frames;
    try{frames=await Dispatch(game,actor,wire,44,body);}finally{if(sqlFault)Sql("DROP TRIGGER expert_recipe_fault");}
    if(frames.Length!=count)throw new InvalidOperationException($"Source frame count {name}: {frames.Length} expected {count}");
    if(saved){if(Revision()!=rev+1)throw new InvalidOperationException("Source commit "+name);commits++;}
    else if(Physical()!=raw)throw new InvalidOperationException("Rejected/readonly source mutated "+name);
    steps.Add(new{Name=name,Role=actor.Selected!.Slot,Opcode=44,Body=body,Frames=frames,Before=before,After=Snapshot(),Saved=saved,SqlFault=sqlFault});
}
await Select(0);
await Step("wrong-instance-code",65,2600055,1);
await Step("missing-item",99,2600054,1);
await Step("locked-recipe",68,2600055,1);
await Step("rank-gate",66,2600056,1);
await Step("wrong-profession",67,2600084,1);
await Step("wrong-category",121,2600055,1);
await Step("known-no-formula-auto",70,10015129,1);
await Step("known-no-formula-special",71,2600639,1);
await Step("alchemy-learn",65,2600054,4,true);
await Step("duplicate-recipe",65,2600054,1);
await Step("sql-failure",69,2600055,1,sqlFault:true);
await Step("learn-after-failure",69,2600055,4,true);
await Step("consumed-last-copy",69,2600055,1);
await Select(1);
await Step("doll-learn",65,2600084,4,true);
await Step("doll-rank-gate",66,2600087,1);
await Select(2);
await Step("enchant-learn",65,2600141,4,true);
await Step("enchant-quick-learn",3,2600142,4,true);
await Step("empty-quickbar",3,2600142,1);
await Select(0);await Select(1);await Select(2);
var final=Snapshot();
var special=(HashSet<long>)typeof(ExpertJobs).GetField("SpecialRecipes",BindingFlags.Static|BindingFlags.NonPublic)!.GetValue(null)!;
var dragon=(Dictionary<int,ExpertJobs.Formula>)typeof(ExpertJobs).GetField("DragonBeads",BindingFlags.Static|BindingFlags.NonPublic)!.GetValue(null)!;
var known=ExpertJobs.Recipes.Keys.Select(i=>(long)i).Concat(special).Concat(ExpertJobs.AutoEnchant.Select(r=>(long)r.Recipe)).Concat(dragon.Keys.Select(i=>(long)i)).Distinct().Order().ToArray();
var formulas=new SortedDictionary<long,ExpertJobs.Formula>();
foreach(long id in known){if(!ExpertJobs.IsRecipe(id)||CharStore.CategoryRange(id).Start!=65)throw new InvalidOperationException("Source recipe kind "+id);if(ExpertJobs.FormulaFor((int)id,out var formula))formulas.Add(id,formula);}
File.WriteAllBytes(args[0],JsonSerializer.SerializeToUtf8Bytes(new{SourceCommit=source,RustCommit=rust,Initial=initial,Now=now,Steps=steps,Selections=selections,Commits=commits,Final=final,Known=known,Formulas=formulas}));
Console.WriteLine($"CSHARP_EXPERT_RECIPE_PASS steps={steps.Count} commits={commits} selections={selections.Count} formulas={formulas.Count} known={known.Length}");
