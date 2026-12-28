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
const string owner="avatar_move_owner";
if(store.Counts()!=(0,0)||!store.CreateAccount(owner,"economy-test-only"))throw new InvalidOperationException("Fresh source DB");
var role=store.CreateCharacter(owner,"装扮主角色",0,0,0)!;
var sibling=store.CreateCharacter(owner,"装扮旁角色",0,1,0)!;
var original=JsonNode.Parse(role.StateJson)!.AsObject();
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
    await(Task)core.Invoke(host,[stream,session,"avatar-moves-source",op,body,null,null])!;
    using var capture=new MemoryStream(stream.ToArray(),writable:false);
    var frames=new List<byte[]>();while(capture.Position<capture.Length)frames.Add(await Wire.ReadServerFrameAsync(capture,CancellationToken.None));return frames.ToArray();
}
byte[] Move(byte from,ushort first,uint item,byte to,ushort second,uint other,uint count=1){
    var body=new byte[28];body[0]=from;BitConverter.GetBytes(first).CopyTo(body,1);BitConverter.GetBytes(item).CopyTo(body,3);BitConverter.GetBytes(count).CopyTo(body,7);
    body[11]=to;BitConverter.GetBytes(second).CopyTo(body,12);BitConverter.GetBytes(other).CopyTo(body,14);return body;
}
var state=original.DeepClone().AsObject();state["tutorial_finished"]=true;state["accepted_quests"]=new JsonArray(3181);state["completed_quests"]=new JsonArray();
state["avatar_inventory"]=new JsonArray(new JsonArray(0,39000,3,101,1,1),new JsonArray(1,39032,3,102,1,1),new JsonArray(2,39100,1,1,1,1),new JsonArray(3,402500082,3,103,1,1),new JsonArray(4,39020,3,104,2,1),new JsonArray(5,39020,3,105,3,1),new JsonArray(7,40200,3,107,1,1),new JsonArray(125,39040,3,125,1,1),new JsonArray(400,39052,3,400,1,1));
state["avatar_dyes"]=new JsonObject{
 ["0"]=new JsonObject{["Item"]=39000,["Period"]=3,["Started"]=101,["Color"]=24},
 ["1"]=new JsonObject{["Item"]=39032,["Period"]=3,["Started"]=102,["Color"]=16},
 ["125"]=new JsonObject{["Item"]=39040,["Period"]=3,["Started"]=125,["Color"]=10},
 ["400"]=new JsonObject{["Item"]=39052,["Period"]=3,["Started"]=400,["Color"]=23}
};
state["skill_switch_cn"]=new JsonObject{["Skill"]=0,["Parts"]=new JsonArray(new JsonObject{["Target"]=0,["List"]=1,["Slot"]=0,["Item"]=39000,["Mark"]=101,["Period"]=3,["Ability"]=1})};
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
    if(sqlFault)Sql("CREATE TRIGGER avatar_move_fault BEFORE UPDATE ON cn100_world FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='isolated move failure'");
    byte[][] frames;
    try{frames=await Dispatch(game,actor,wire,19,body);}finally{if(sqlFault)Sql("DROP TRIGGER avatar_move_fault");}
    if(frames.Length!=count)throw new InvalidOperationException($"Source frame count {name}: {frames.Length} expected {count}");
    if(saved){if(Revision()!=rev+1)throw new InvalidOperationException("Source commit "+name);commits++;}
    else if(Physical()!=raw)throw new InvalidOperationException("Rejected/readonly source mutated "+name);
    steps.Add(new{Name=name,Opcode=19,Body=body,Frames=frames,Before=before,After=Snapshot(),Saved=saved,SqlFault=sqlFault});
}
await Step("same-slot",Move(1,0,39000,1,0,39000),1);
await Step("wrong-item",Move(1,0,39032,1,1,39032),1);
await Step("excess-count",Move(1,0,39000,1,1,39032,2),1);
await Step("empty-swap",Move(1,10,0,1,11,0),1);
await Step("swap-dyes",Move(1,0,39000,1,1,39032),3,true);
await Step("move-to-empty",Move(1,1,39000,1,6,0),3,true);
await Step("auto-wear-dye",Move(1,6,39000,3,ushort.MaxValue,0),5,true);
await Step("swap-worn-dyes",Move(1,0,39032,3,0,39000),5,true);
await Step("auto-unequip-dye",Move(3,0,39032,1,ushort.MaxValue,0),5,true);
await Step("expired-avatar",Move(1,2,39100,3,0,0),1);
await Step("wrong-job",Move(1,3,402500082,3,3,0),1);
await Step("wrong-part",Move(1,7,40200,3,0,0),1);
await Step("capacity-high-slot",Move(1,125,39040,1,10,0),3,true);
await Step("old-legacy-slot",Move(1,400,39052,1,11,0),3,true);
await Step("stack-wear",Move(1,4,39020,3,0,0),5,true);
await Step("stack-with-return-slot",Move(1,5,39020,3,0,39020),6,true);
await Step("sql-fault",Move(1,0,39000,1,12,0),1,sqlFault:true);
await Step("after-fault",Move(1,0,39000,1,12,0),3,true);
await Step("list17-worn-alias",Move(1,12,39000,17,0,39020),5,true);
var beforeRelog=Snapshot();
await Dispatch(game,actor,wire,7,[]);
var relog=await Dispatch(game,actor,wire,4,[0,0]);
if(!relog.Any(f=>f[0]==1&&BitConverter.ToUInt16(f,1)==4&&f[16]==1))throw new InvalidOperationException("Source relog C4");
var avatarRows=relog.Where(f=>f.Length>21&&f[0]==0&&BitConverter.ToUInt16(f,1)==13&&f[16]==1).ToArray();
if(avatarRows.Length!=1)throw new InvalidOperationException("Source relog avatar bag "+avatarRows.Length);
var final=Snapshot();
File.WriteAllBytes(args[0],JsonSerializer.SerializeToUtf8Bytes(new{SourceCommit=source,RustCommit=rust,Initial=initial,Now=now,Steps=steps,Commits=commits,BeforeRelog=beforeRelog,Final=final,AvatarRows=avatarRows}));
Console.WriteLine($"CSHARP_AVATAR_MOVES_PASS steps={steps.Count} commits={commits}");
