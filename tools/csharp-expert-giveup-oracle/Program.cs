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
const string owner="expert_giveup_owner";
if(store.Counts()!=(0,0)||!store.CreateAccount(owner,"economy-test-only"))throw new InvalidOperationException("Fresh source DB");
var roles=new[]{store.CreateCharacter(owner,"锁定职业",0,0,0)!,store.CreateCharacter(owner,"正常炼金",0,1,0)!,store.CreateCharacter(owner,"控偶职业",0,2,0)!,store.CreateCharacter(owner,"分解职业",0,3,0)!,store.CreateCharacter(owner,"金币不足",0,4,0)!,store.CreateCharacter(owner,"旧道具标记",0,5,0)!,store.CreateCharacter(owner,"放弃上限",0,6,0)!};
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
    await(Task)core.Invoke(host,[stream,session,"expert-giveup-source",op,body,null,null])!;
    using var capture=new MemoryStream(stream.ToArray(),writable:false);
    var frames=new List<byte[]>();while(capture.Position<capture.Length)frames.Add(await Wire.ReadServerFrameAsync(capture,CancellationToken.None));return frames.ToArray();
}
var professions=new[]{2,2,4,3,1,1,1};
var giveups=new[]{0,0,1,2,3,254,255};
var gold=new[]{1000,1000,10000,100000,999999,1000000,1000000};
var withSkills=typeof(CharStore).GetMethod("WithSkillsAndSpSpent",BindingFlags.Static|BindingFlags.NonPublic)!;
for(int i=0;i<roles.Length;i++){
    var current=store.SetLevel(owner,roles[i].Id,30)!;
    var path=ExpertJobs.Paths.Single(p=>p.Id==professions[i]);
    var state=JsonNode.Parse(current.StateJson)!.AsObject();
    state["tutorial_finished"]=true;state["gold"]=gold[i];
    state["accepted_quests"]=new JsonArray(path.Quests[2],3181);
    state["completed_quests"]=new JsonArray(path.Quests[0],path.Quests[1],3145);
    if(i==1){state["accepted_quests"]=new JsonArray(path.Quests[2],11007,3181);state["completed_quests"]=new JsonArray(path.Quests[0],path.Quests[1],2702,3145);}
    state["npc_quest_ready"]=new JsonObject{[path.Quests[2].ToString()]=true,["3181"]=true};
    state["expert_job"]=new JsonObject{["id"]=professions[i],["exp"]=5,["level"]=1,["durability"]=professions[i] is 1 or 3?300:0,["machine_level"]=professions[i] is 1 or 3?1:0,["giveups"]=giveups[i],["recipes"]=path.Recipe>0?new JsonArray(path.Recipe):new JsonArray()};
    if(i is 0 or 1 or 4){state["inventory"]=new JsonArray(new JsonArray(65,path.Tool,1),new JsonArray(66,path.Tool,1));state["expert_job"]!["lesson_tool_slot"]=65;}
    if(i==0)state["inventory_locks"]=new JsonObject{["65"]=true};
    if(i==2)state["inventory"]=new JsonArray(new JsonArray(65,path.Tool,1));
    if(i==5){state["inventory"]=new JsonArray(new JsonArray(65,8474,1),new JsonArray(66,path.Tool,1));state["expert_job"]!["lesson_tool_slot"]=65;}
    var skillset=CharStore.GetSkills(current);ExpertJobs.LearnSkill(current,path,skillset);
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
    var detail=frames.Where(f=>f[0]==0&&BitConverter.ToUInt16(f,1)==205).ToArray();
    if(detail.Length!=1)throw new InvalidOperationException("Source profession selection packet "+index+" count "+detail.Length);
    selections.Add(new{Index=index,Frames=detail,After=Snapshot()});
}
async Task Step(string name,byte[] body,int count,bool saved=false,bool sqlFault=false){
    long rev=Revision();string raw=Physical();var before=Snapshot();
    if(sqlFault)Sql("CREATE TRIGGER expert_giveup_fault BEFORE UPDATE ON cn100_world FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='isolated expert giveup failure'");
    byte[][] frames;
    try{frames=await Dispatch(game,actor,wire,239,body);}finally{if(sqlFault)Sql("DROP TRIGGER expert_giveup_fault");}
    if(frames.Length!=count)throw new InvalidOperationException($"Source frame count {name}: {frames.Length} expected {count}");
    if(saved){if(Revision()!=rev+1)throw new InvalidOperationException("Source commit "+name);commits++;}
    else if(Physical()!=raw)throw new InvalidOperationException("Rejected/readonly source mutated "+name);
    steps.Add(new{Name=name,Role=actor.Selected!.Slot,Opcode=239,Body=body,Frames=frames,Before=before,After=Snapshot(),Saved=saved,SqlFault=sqlFault});
}
await Select(0);
await Step("malformed-body",[1],1);
await Step("locked-tagged-extractor",[],3);
await Select(1);
await Step("giveup-tagged-extractor-keep-copy",[],11,true);
await Step("no-profession-repeat",[],1);
await Select(2);
await Step("giveup-untagged-tool-preserved",[],10,true);
await Select(3);
await Step("sql-fault-giveup",[],3,sqlFault:true);
await Step("giveup-after-fault",[],10,true);
await Select(4);
await Step("insufficient-million-gold",[],3);
await Select(5);
await Step("stale-tag-not-scanned-max-giveup",[],10,true);
await Step("max-giveup-no-profession",[],1);
await Select(6);
await Step("giveup-counter-limit",[],3);
await Select(1);await Select(2);await Select(3);await Select(5);
var final=Snapshot();
File.WriteAllBytes(args[0],JsonSerializer.SerializeToUtf8Bytes(new{SourceCommit=source,RustCommit=rust,Initial=initial,Now=now,Steps=steps,Selections=selections,Commits=commits,Final=final}));
Console.WriteLine($"CSHARP_EXPERT_GIVEUP_PASS steps={steps.Count} commits={commits} selections={selections.Count}");
