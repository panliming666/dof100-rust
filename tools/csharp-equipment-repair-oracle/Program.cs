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
const string owner="repair_owner";
if(store.Counts()!=(0,0)||!store.CreateAccount(owner,"economy-test-only"))throw new InvalidOperationException("Fresh source DB");
var role=store.CreateCharacter(owner,"修理主角色",0,0,0)!;
var sibling=store.CreateCharacter(owner,"修理旁角色",0,1,0)!;
var original=JsonNode.Parse(role.StateJson)!.AsObject();
var commit=typeof(CharStore).GetMethod("CommitCharacterState",Private,null,[typeof(CharRow),typeof(string)],null)!;
var core=typeof(GameServer).GetMethod("DispatchCoreAsync",Private)!;
var register=typeof(GameServer).GetMethod("RegisterOnline",Private)!;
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
    await(Task)core.Invoke(host,[stream,session,"equipment-repair-source",op,body,null,null])!;
    using var capture=new MemoryStream(stream.ToArray(),writable:false);
    var frames=new List<byte[]>();while(capture.Position<capture.Length)frames.Add(await Wire.ReadServerFrameAsync(capture,CancellationToken.None));return frames.ToArray();
}
byte[] Repair(byte list,ushort slot,ushort tool=ushort.MaxValue,ushort automatic=0,byte quick=0){
    var body=new byte[automatic==1?7:8];body[0]=list;BitConverter.GetBytes(slot).CopyTo(body,1);BitConverter.GetBytes(tool).CopyTo(body,3);BitConverter.GetBytes(automatic).CopyTo(body,5);if(body.Length==8)body[7]=quick;return body;
}
var state=original.DeepClone().AsObject();state["tutorial_finished"]=true;state["accepted_quests"]=new JsonArray(3181);state["completed_quests"]=new JsonArray();state["gold"]=250000;
state["inventory"]=new JsonArray(new JsonArray(3,100210696,1),new JsonArray(9,100210696,1),new JsonArray(10,100210696,1),new JsonArray(11,100090536,1),new JsonArray(65,10162253,2),new JsonArray(66,10093456,1),new JsonArray(67,8474,1));
state["equipment"]=new JsonArray(new JsonArray(11,101011020),new JsonArray(12,100160672));
state["durability"]=new JsonObject{["3"]=2,["9"]=0,["10"]=19,["11"]=0,["65547"]=1,["65548"]=5};
state["sort_lock"]=new JsonObject{["3"]=false};
if(CharStore.CategoryRange(10162253).Start!=65||CharStore.CategoryRange(10093456).Start!=65)throw new InvalidOperationException("Source repair tool range");
if(commit.Invoke(store,[store.FindCharacter(role.Id)!,state.ToJsonString()])==null)throw new InvalidOperationException("Source seed");
var warmGame=new GameServer(config,store,log,new AuthPending());
using(var warmWire=new MemoryStream()){
    var warm=Session(warmWire,null,true,"CharacterList");
    var frames=await Dispatch(warmGame,warm,warmWire,4,[0,0]);
    if(!frames.Any(f=>f[0]==1&&BitConverter.ToUInt16(f,1)==4&&f[16]==1))throw new InvalidOperationException("Source warm C4");
    await Dispatch(warmGame,warm,warmWire,7,[]);
}
var initial=Snapshot();long now=DateTimeOffset.UtcNow.ToUnixTimeSeconds();
var game=new GameServer(config,store,log,new AuthPending());using var wire=new MemoryStream();var actor=Session(wire,null,true,"CharacterList");
await Dispatch(game,actor,wire,4,[0,0]);
var steps=new List<object>();int commits=0;
async Task Step(string name,byte[] body,int count,bool saved=false,bool sqlFault=false){
    long rev=Revision();string raw=Physical();var before=Snapshot();
    if(sqlFault)Sql("CREATE TRIGGER repair_fault BEFORE UPDATE ON cn100_world FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='isolated repair failure'");
    byte[][] frames;
    try{frames=await Dispatch(game,actor,wire,23,body);}finally{if(sqlFault)Sql("DROP TRIGGER repair_fault");}
    if(frames.Length!=count)throw new InvalidOperationException($"Source frame count {name}: {frames.Length} expected {count}");
    if(saved){if(Revision()!=rev+1)throw new InvalidOperationException("Source commit "+name);commits++;}
    else if(Physical()!=raw)throw new InvalidOperationException("Rejected/readonly source mutated "+name);
    steps.Add(new{Name=name,Opcode=23,Body=body,Frames=frames,Before=before,After=Snapshot(),Saved=saved,SqlFault=sqlFault});
}
await Step("bad-length",[],1);
await Step("bad-list",Repair(2,3),3);
await Step("missing-bag",Repair(0,8),3);
await Step("not-repairable",Repair(0,67),3);
await Step("auto-wrong-shape",Repair(0,3,automatic:1),1);
await Step("auto-without-service",Repair(0,ushort.MaxValue,automatic:1),1);
await Step("repair-bag",Repair(0,9),3,true);
await Step("repair-bag-full",Repair(0,9),1);
await Step("worn-quick",Repair(3,12,quick:1),3,true);
await Step("restricted-coupon-town",Repair(3,15,tool:66),3);
await Step("coupon-worn",Repair(3,15,tool:65),3,true);
await Step("coupon-target-full",Repair(0,9,tool:65),3);
await Step("missing-worn",Repair(3,14),3);
await Step("ordinary-all-includes-locked-quick",Repair(0,ushort.MaxValue),3,true);
await Step("ordinary-all-full",Repair(0,ushort.MaxValue),1);
await Step("sql-save-failure",Repair(0,10),3,sqlFault:true);
await Step("repair-bag-after-fault",Repair(0,10),3,true);
await Step("insufficient-gold",Repair(0,11),3);
await Step("coupon-last-copy",Repair(0,11,tool:65),3,true);
await Step("coupon-empty",Repair(0,10,tool:65),3);
var beforeRelog=Snapshot();
await Dispatch(game,actor,wire,7,[]);
var relog=await Dispatch(game,actor,wire,4,[0,0]);
if(!relog.Any(f=>f[0]==1&&BitConverter.ToUInt16(f,1)==4&&f[16]==1))throw new InvalidOperationException("Source relog C4");
var final=Snapshot();
File.WriteAllBytes(args[0],JsonSerializer.SerializeToUtf8Bytes(new{SourceCommit=source,RustCommit=rust,Initial=initial,Now=now,Steps=steps,Commits=commits,BeforeRelog=beforeRelog,Final=final}));
Console.WriteLine($"CSHARP_EQUIPMENT_REPAIR_PASS steps={steps.Count} commits={commits}");
