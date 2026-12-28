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
const string owner="return_title_query";
if(store.Counts()!=(0,0)||!store.CreateAccount(owner,"economy-test-only"))throw new InvalidOperationException("Fresh source DB");
var roles=Enumerable.Range(0,4).Select(i=>store.CreateCharacter(owner,"称号查询"+i,0,i,0)!).ToArray();
if(roles.Any(x=>x==null))throw new InvalidOperationException("Source role fixture");
var originals=roles.Select(x=>JsonNode.Parse(x.StateJson)!.AsObject()).ToArray();
var commit=typeof(CharStore).GetMethod("CommitCharacterState",Private,null,[typeof(CharRow),typeof(string),typeof(int)],null)!;
var core=typeof(GameServer).GetMethod("DispatchCoreAsync",Private)!;
var register=typeof(GameServer).GetMethod("RegisterOnline",Private)!;
var sync=typeof(GameServer).GetMethod("SyncTownPresenceAsync",Private)!;
using var sql=new MySqlConnection(connection);sql.Open();
string Scalar(string command){using var q=new MySqlCommand(command,sql);return Convert.ToString(q.ExecuteScalar())!;}
void Sql(string command){using var q=new MySqlCommand(command,sql);q.ExecuteNonQuery();}
string[] Rows(string command){using var q=new MySqlCommand(command,sql);using var r=q.ExecuteReader();var rows=new List<string>();while(r.Read())rows.Add(r.GetString(0));return rows.ToArray();}
object Snapshot()=>new{Accounts=Rows("SELECT snapshot_json FROM cn100_accounts ORDER BY ordinal_value").Select(x=>JsonNode.Parse(x)).ToArray(),Characters=Rows("SELECT snapshot_json FROM cn100_characters ORDER BY ordinal_value").Select(x=>JsonNode.Parse(x)).ToArray(),Revision=long.Parse(Scalar("SELECT revision FROM cn100_world WHERE singleton=1")),Globals=JsonNode.Parse(Scalar("SELECT globals_json FROM cn100_world WHERE singleton=1"))};
string Physical()=>JsonSerializer.Serialize(new{
    Account=Rows("SELECT snapshot_json FROM cn100_accounts ORDER BY ordinal_value"),
    Roles=Rows("SELECT snapshot_json FROM cn100_characters ORDER BY ordinal_value"),
    World=Rows("SELECT CONCAT(revision,':',globals_json) FROM cn100_world"),
    Documents=Rows("SELECT CONCAT(document_key,':',revision,':',payload) FROM cn100_documents ORDER BY document_key")
});
CharRow Seed(int index,int level,Action<JsonObject>? edit=null){
    var state=originals[index].DeepClone().AsObject();
    state["tutorial_finished"]=true;state["accepted_quests"]=new JsonArray();state["completed_quests"]=new JsonArray();
    state["level"]=level;state["exp"]=CharStore.TotalExpForLevel(level);state["gold"]=300;
    state.Remove("title_actions");edit?.Invoke(state);
    return (CharRow?)commit.Invoke(store,[store.FindCharacter(roles[index].Id)!,state.ToJsonString(),level])??throw new InvalidOperationException("Original fixture seed");
}
Seed(0,10);Seed(1,10,s=>s["title_actions"]=new JsonObject{["6539"]=1});
Seed(2,10,s=>s["completed_quests"]=new JsonArray(6539));Seed(3,9,s=>s["title_actions"]=new JsonObject{["6539"]=1});
GameSession Session(Stream stream,string phase,bool authed,CharRow? selected)=>new(){Authed=authed,Account=authed?owner:null,Selected=selected,Roster=authed?store.ListCharacters(owner):[],Phase=phase,Town=38,Area=1,Stream=stream,Perks=SoloPerks.Legacy,GamePort=10019,IsLoopback=true};
void Clear(MemoryStream stream){stream.SetLength(0);stream.Position=0;}
async Task<byte[][]> Dispatch(GameServer host,GameSession session,MemoryStream stream,ushort op,byte[] body){
    Clear(stream);await(Task)core.Invoke(host,[stream,session,"return-title-query-source",op,body,null,null])!;
    stream.Position=0;var result=new List<byte[]>();
    while(stream.Position<stream.Length)result.Add(await Wire.ReadServerFrameAsync(stream,CancellationToken.None));
    Clear(stream);return result.ToArray();
}
async Task Select(GameServer host,GameSession session,MemoryStream stream,byte role){
    var frames=await Dispatch(host,session,stream,4,[role,0]);
    if(session.Selected?.Id!=roles[role].Id||!frames.Any(f=>f[0]==1&&BitConverter.ToUInt16(f,1)==4&&f[16]==1))throw new InvalidOperationException("Actual original C4");
    await(Task)sync.Invoke(host,[session,(ushort)4,new byte[]{role,0},false])!;Clear(stream);
}
var warm=new GameServer(config,store,log,new AuthPending());
for(byte index=0;index<4;index++)using(var w=new MemoryStream()){
    var a=Session(w,"CharacterList",true,null);
    await Select(warm,a,w,index);await Dispatch(warm,a,w,7,[]);
}
var initial=Snapshot();long now=DateTimeOffset.UtcNow.ToUnixTimeSeconds();
byte[] Query(uint title=6539,ushort amount=1,uint delta=0){
    var b=new byte[10];BitConverter.GetBytes(title).CopyTo(b,0);BitConverter.GetBytes(amount).CopyTo(b,4);BitConverter.GetBytes(delta).CopyTo(b,6);return b;
}
var valid=Query();
List<byte[]> requests=[valid,[],[1],[0,0,0],[0,0,0,0],Query(6539)[..5],Query(6539)[..9],[..valid,0],[..valid,1,2,3,4],Query(6538),Query(6540),Query(0),Query(uint.MaxValue),Query(6539,0),Query(6539,2),Query(6539,ushort.MaxValue),Query(6539,1,1),Query(6539,1,uint.MaxValue),Query(6539,1,65536),valid];
if(requests.Count!=20)throw new InvalidOperationException("Request coverage");
var cases=new List<object>();int good=0;
async Task Cases(GameServer host,GameSession a,MemoryStream w,string phase,bool admitted,ushort left=0,bool retired=false){
    foreach(var b in requests){
        string before=Physical();var frames=await Dispatch(host,a,w,409,b);
        uint id=b.Length>=4?BitConverter.ToUInt32(b):0;
        bool ok=admitted && b.SequenceEqual(valid);
        byte[] expected=retired?new byte[]{0,20,0}:ok?[1,..BitConverter.GetBytes(id),..BitConverter.GetBytes(left),0,0,0,0]:[0,20,0,..BitConverter.GetBytes(id)];
        if(frames.Length!=1||frames[0][0]!=1||BitConverter.ToUInt16(frames[0],1)!=409||!frames[0].AsSpan(16).SequenceEqual(expected)||Physical()!=before)throw new InvalidOperationException("Original C409 "+phase);
        if(ok)good++;
        cases.Add(new{Phase=phase,Body=b,Frames=frames});
    }
}
var game=new GameServer(config,store,log,new AuthPending());
using var wire=new MemoryStream();
var active=Session(wire,"CharacterList",true,null);
await Cases(game,Session(wire,"CharacterList",false,null),wire,"PreAuth",false);
await Cases(game,active,wire,"Roster",false);
await Select(game,active,wire,0);
await Cases(game,active,wire,"TownMissing",true,1);
Sql("CREATE TRIGGER return_title_no_world_write BEFORE UPDATE ON cn100_world FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='read-only C409'");
try{await Cases(game,active,wire,"TownWriteBlocked",true,1);}finally{Sql("DROP TRIGGER return_title_no_world_write");}
for(byte index=1;index<4;index++){
    await Dispatch(game,active,wire,7,[]);await Select(game,active,wire,index);
    await Cases(game,active,wire,index==1?"TownRecorded":index==2?"TownCompleted":"TownLowLevel",index!=3,0);
}
await Dispatch(game,active,wire,7,[]);
await Cases(game,active,wire,"AfterC7",false);
await Select(game,active,wire,0);await Cases(game,active,wire,"TownRelog",true,1);
// The old actual selected session keeps Selected while the original registry retires it.
var online=(ConcurrentDictionary<int,GameSession>)typeof(GameServer).GetField("_online",Private)!.GetValue(game)!;
if(!online.TryRemove(roles[0].Id,out var retired)||retired!=active||active.Selected?.Id!=roles[0].Id)throw new InvalidOperationException("Actual source retired Selected");
using var freshWire=new MemoryStream();var fresh=Session(freshWire,"CharacterList",true,null);
await Select(game,fresh,freshWire,0);
await Cases(game,active,wire,"Retired",false,retired:true);
await Cases(game,fresh,freshWire,"Replacement",true,1);
// Actual ordinary dungeon entry and room load before wrong-phase queries.
fresh.Area=2;fresh.X=300;fresh.Y=250;fresh.Dir=5;
var entry=await Dispatch(game,fresh,freshWire,16,[3,0,0,0,0]);
if(!entry.Any(f=>f[0]==1&&BitConverter.ToUInt16(f,1)==16&&f[16]==1))throw new InvalidOperationException("Source real C16");
var load=await Dispatch(game,fresh,freshWire,37,[]);
var loadAck=load.Single(f=>f[0]==1&&BitConverter.ToUInt16(f,1)==37&&f.AsSpan(16).SequenceEqual(new byte[]{1}));
if(fresh.Phase!="Dungeon")throw new InvalidOperationException("Source real C37");
await Cases(game,fresh,freshWire,"Dungeon",false);
// Direct source checks on typed legacy counters, without making the unsupported
// malformed records selectable through C4. Every fixture is real MySQL.
var direct=new List<object>();
var variants=new (string Name,Action<JsonObject> Edit,ushort Remaining)[]{
    ("negative",s=>s["title_actions"]=new JsonObject{["6539"]=-1},1),
    ("numeric-string",s=>s["title_actions"]=new JsonObject{["6539"]="1"},1),
    ("fractional",s=>s["title_actions"]=new JsonObject{["6539"]=1.5},1),
    ("i32-overflow",s=>s["title_actions"]=new JsonObject{["6539"]=2147483648L},1),
    ("old-counter-max",s=>s["title_actions"]=new JsonObject{["6539"]=int.MaxValue},0),
    ("other-counter",s=>s["title_actions"]=new JsonObject{["6540"]=1},1),
    ("opaque-container",s=>s["title_actions"]="opaque",1),
    ("completed-with-other-actions",s=>{s["title_actions"]=new JsonObject{["6539"]=-1,["6540"]=5};s["completed_quests"]=new JsonArray(6539);},0)
};
foreach(var variant in variants){
    var row=Seed(0,10,variant.Edit);
    var host=new GameServer(config,store,log,new AuthPending());using var w=new MemoryStream();
    var a=Session(w,"Town",true,row);register.Invoke(host,[a]);
    string before=Physical();var frames=await Dispatch(host,a,w,409,valid);
    byte[] expected=[1,..BitConverter.GetBytes(6539u),..BitConverter.GetBytes(variant.Remaining),0,0,0,0];
    if(frames.Length!=1||!frames[0].AsSpan(16).SequenceEqual(expected)||Physical()!=before)throw new InvalidOperationException("Original legacy counter "+variant.Name);
    direct.Add(new{variant.Name,Selected=row,Body=valid,Frames=frames});
}
int faults=0;
foreach(var body in new[]{valid,Query(6539,2),new byte[]{1}}){
    var row=Seed(0,10);
    using var broken=new FaultStream();var host=new GameServer(config,store,log,new AuthPending());
    var a=Session(broken,"Town",true,row);register.Invoke(host,[a]);
    string before=Physical();bool failed=false;
    try{await Dispatch(host,a,broken,409,body);}catch(IOException){failed=true;}
    if(!failed||broken.Attempts!=1||broken.ToArray().Length!=0||!a.TransportFailed||Physical()!=before)throw new InvalidOperationException("Original query send fault");
    faults++;
}
File.WriteAllBytes(args[0],JsonSerializer.SerializeToUtf8Bytes(new{SourceCommit=source,RustCommit=rust,Initial=initial,Now=now,Cases=cases,Good=good,Direct=direct,Faults=faults,DungeonLoadAck=loadAck}));
Console.WriteLine($"CSHARP_TITLE_RETURN_QUERY_PASS cases={cases.Count} good={good} direct={direct.Count} sendFaults={faults} dungeon=1 retired=1 writeBlocked=1");
sealed class FaultStream:MemoryStream{
    public int Attempts;
    public override ValueTask WriteAsync(ReadOnlyMemory<byte> buffer,CancellationToken token=default){Attempts++;throw new IOException("Return title source send fault");}
}
