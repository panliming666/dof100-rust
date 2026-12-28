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
const string owner="collect_box_owner";
if(store.Counts()!=(0,0)||!store.CreateAccount(owner,"economy-test-only"))throw new InvalidOperationException("Fresh source DB");
var role=store.CreateCharacter(owner,"收集主角色",0,0,0)!;
var sibling=store.CreateCharacter(owner,"收集旁角色",0,1,0)!;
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
    await(Task)core.Invoke(host,[stream,session,"collect-box-source",op,body,null,null])!;
    using var capture=new MemoryStream(stream.ToArray(),writable:false);
    var frames=new List<byte[]>();while(capture.Position<capture.Length)frames.Add(await Wire.ReadServerFrameAsync(capture,CancellationToken.None));return frames.ToArray();
}
byte[] Insert(byte group,ushort slot,int item){var b=new byte[8];b[0]=group;BitConverter.GetBytes(slot).CopyTo(b,2);BitConverter.GetBytes(item).CopyTo(b,4);return b;}
byte[] Remove(byte group,int item)=>new byte[]{group}.Concat(BitConverter.GetBytes(item)).ToArray();
var state=original.DeepClone().AsObject();state["tutorial_finished"]=true;state["accepted_quests"]=new JsonArray(3181);state["completed_quests"]=new JsonArray();state["gold"]=500;
state["inventory"]=new JsonArray(new JsonArray(65,10007322,2),new JsonArray(66,10007327,1),new JsonArray(67,490708048,1),new JsonArray(233,490000282,2),new JsonArray(363,3033,20));
state["sort_lock"]=new JsonObject{["66"]=false};
if(commit.Invoke(store,[store.FindCharacter(role.Id)!,state.ToJsonString()])==null)throw new InvalidOperationException("Source seed");
var warmGame=new GameServer(config,store,log,new AuthPending());
using(var warmWire=new MemoryStream()){
    var warm=Session(warmWire,null,true,"CharacterList");
    foreach(byte index in new byte[]{0,1}){
        var frames=await Dispatch(warmGame,warm,warmWire,4,[index,0]);
        if(!frames.Any(f=>f[0]==1&&BitConverter.ToUInt16(f,1)==4&&f[16]==1))throw new InvalidOperationException("Source warm C4");
        await Dispatch(warmGame,warm,warmWire,7,[]);
    }
}
var initial=Snapshot();long now=DateTimeOffset.UtcNow.ToUnixTimeSeconds();
var game=new GameServer(config,store,log,new AuthPending());using var wire=new MemoryStream();var actor=Session(wire,null,true,"CharacterList");
async Task<byte[][]> Select(byte idx){
    var f=await Dispatch(game,actor,wire,4,[idx,0]);
    if(!f.Any(x=>x[0]==1&&BitConverter.ToUInt16(x,1)==4&&x[16]==1))throw new InvalidOperationException("Source C4");
    var ready=await Dispatch(game,actor,wire,63,[]);
    return ready.Where(x=>x[0]==0&&BitConverter.ToUInt16(x,1)==1018).ToArray();
}
await Select(0);
var steps=new List<object>();int commits=0;
async Task Step(string name,ushort op,byte[] body,int count,bool saved=false,bool sqlFault=false){
    long rev=Revision();string raw=Physical();var before=Snapshot();
    if(sqlFault)Sql("CREATE TRIGGER box_fault BEFORE UPDATE ON cn100_world FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='isolated box failure'");
    byte[][] frames;
    try{frames=await Dispatch(game,actor,wire,op,body);}finally{if(sqlFault)Sql("DROP TRIGGER box_fault");}
    if(frames.Length!=count)throw new InvalidOperationException($"Source frame count {name}: {frames.Length} expected {count}");
    if(saved){if(Revision()!=rev+1)throw new InvalidOperationException("Source commit "+name);commits++;}
    else if(Physical()!=raw)throw new InvalidOperationException("Rejected/readonly source mutated "+name);
    steps.Add(new{Name=name,Opcode=op,Body=body,Frames=frames,Before=before,After=Snapshot(),Saved=saved,SqlFault=sqlFault});
}
await Step("default-theme-repeat",1015,[12],2);
await Step("invalid-theme",1015,[0],4);
await Step("select-personal",1015,[1],2,true);
await Step("malformed-insert",1016,[1,0],4);
await Step("locked-stack",1016,Insert(1,66,10007327),4);
await Step("wrong-group-item",1016,Insert(1,67,490708048),4);
await Step("insert-personal",1016,Insert(1,65,10007322),3,true);
await Step("duplicate-personal",1016,Insert(1,65,10007322),4);
await Step("remove-missing",1017,Remove(1,10007327),4);
await Step("remove-personal",1017,Remove(1,10007322),3,true);
await Step("reinsert-personal",1016,Insert(1,65,10007322),3,true);
await Step("sql-select-failure",1015,[2],4,sqlFault:true);
await Step("select-shared",1015,[10],2,true);
await Step("insert-shared",1016,Insert(10,67,490708048),3,true);
await Step("legacy-extend",1018,Insert(10,67,490708048),4);
await Step("select-card",1015,[3],2,true);
await Step("insert-card",1016,Insert(3,233,490000282),3,true);
await Step("remove-card",1017,Remove(3,490000282),3,true);
await Step("select-shared-again",1015,[10],2,true);
await Dispatch(game,actor,wire,7,[]);
var relog=await Select(0);
if(relog.Length!=12)throw new InvalidOperationException("Source role relog boxes");
await Dispatch(game,actor,wire,7,[]);
var siblingBoxes=await Select(1);
if(siblingBoxes.Length!=12)throw new InvalidOperationException("Source sibling shared boxes");
var final=Snapshot();
File.WriteAllBytes(args[0],JsonSerializer.SerializeToUtf8Bytes(new{SourceCommit=source,RustCommit=rust,Initial=initial,Now=now,Steps=steps,Commits=commits,Relog=relog,Sibling=siblingBoxes,Final=final}));
Console.WriteLine($"CSHARP_COLLECT_BOX_PASS steps={steps.Count} commits={commits} relog={relog.Length} sibling={siblingBoxes.Length}");
