using FreshRoot;
using MySqlConnector;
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
if(options.Server!="127.0.0.1"||options.Port!=33360||options.UserID!="cn100_audit"||!Regex.IsMatch(options.Database,"^dnf100_game_source_[0-9]+$"))throw new InvalidOperationException("Dedicated source DB");
var dir=Path.GetDirectoryName(Path.GetFullPath(args[0]))!;Directory.CreateDirectory(dir);
var config=new AppConfig();CharStore.InitializeMySql(config);
var log=new FileLog(Path.Combine(dir,"source-log"));
var store=new CharStore(config,log,Path.Combine(dir,"source-world"));
const string owner="ordinary_state_owner";
if(store.Counts()!=(0,0)||!store.CreateAccount(owner,"state-test-only"))throw new InvalidOperationException("Fresh synthetic source DB");
var role=store.CreateCharacter(owner,"状态主角",0,0,0)??throw new InvalidOperationException("Original role");
var state=JsonNode.Parse(role.StateJson)!.AsObject();
state["tutorial_finished"]=true;state["accepted_quests"]=new JsonArray();state["completed_quests"]=new JsonArray();
state["level"]=10;state["exp"]=CharStore.TotalExpForLevel(10);
state["town_rest_seconds"]=0;
var commit=typeof(CharStore).GetMethod("CommitCharacterState",Private,null,[typeof(CharRow),typeof(string),typeof(int)],null)!;
role=(CharRow?)commit.Invoke(store,[role,state.ToJsonString(),10])??throw new InvalidOperationException("Ordinary fixture");
var dispatch=typeof(GameServer).GetMethod("DispatchAsync",Private)!;
var unregister=typeof(GameServer).GetMethod("UnregisterOnline",Private)!;
var appearance=typeof(GameServer).GetMethod("CompleteInitialTownAppearanceAsync",Private)!;
using var sql=new MySqlConnection(connection);sql.Open();
string[] Rows(string command){using var q=new MySqlCommand(command,sql);using var r=q.ExecuteReader();var rows=new List<string>();while(r.Read())rows.Add(r.GetString(0));return rows.ToArray();}
object Snapshot()=>new{Accounts=Rows("SELECT snapshot_json FROM cn100_accounts ORDER BY ordinal_value").Select(x=>JsonNode.Parse(x)).ToArray(),Characters=Rows("SELECT snapshot_json FROM cn100_characters ORDER BY ordinal_value").Select(x=>JsonNode.Parse(x)).ToArray(),Revision=long.Parse(Rows("SELECT CAST(revision AS CHAR) FROM cn100_world WHERE singleton=1").Single()),Globals=JsonNode.Parse(Rows("SELECT globals_json FROM cn100_world WHERE singleton=1").Single())};
string Physical()=>JsonSerializer.Serialize(new{Accounts=Rows("SELECT snapshot_json FROM cn100_accounts ORDER BY ordinal_value"),Characters=Rows("SELECT snapshot_json FROM cn100_characters ORDER BY ordinal_value"),World=Rows("SELECT CONCAT(revision,':',globals_json) FROM cn100_world"),Documents=Rows("SELECT CONCAT(document_key,':',revision,':',payload) FROM cn100_documents ORDER BY document_key")});
GameSession Session(Stream stream)=>new(){Authed=true,Account=owner,Roster=store.ListCharacters(owner),Phase="Roster",Stream=stream,GamePort=10019,Perks=SoloPerks.Legacy,IsLoopback=true};
async Task<byte[][]> Call(GameServer host,GameSession session,MemoryStream stream,ushort op,byte[] body){
    stream.SetLength(0);stream.Position=0;
    await(Task)dispatch.Invoke(host,[stream,session,"ordinary-state-source",op,body])!;
    stream.Position=0;var result=new List<byte[]>();
    while(stream.Position<stream.Length)result.Add(await Wire.ReadServerFrameAsync(stream,CancellationToken.None));
    stream.SetLength(0);stream.Position=0;return result.ToArray();
}
async Task Select(GameServer host,GameSession session,MemoryStream stream){
    var frames=await Call(host,session,stream,4,[0,0]);
    if(session.Selected?.Id!=role.Id||!frames.Any(f=>f[0]==1&&BitConverter.ToUInt16(f,1)==4&&f[16]==1))throw new InvalidOperationException("Original C4");
    await(Task)appearance.Invoke(host,[stream,session,(ushort)4,new byte[]{0,0}])!;
    stream.SetLength(0);stream.Position=0;
}
var warm=new GameServer(config,store,log,new AuthPending());
using(var w=new MemoryStream()){var s=Session(w);await Select(warm,s,w);await Call(warm,s,w,7,[]);s.Stream=null;unregister.Invoke(warm,[s]);}
var initial=Snapshot();
if(Rows("SELECT document_key FROM cn100_documents ORDER BY document_key").Length!=0)throw new InvalidOperationException("Unexpected source fixture document");
long now=DateTimeOffset.UtcNow.ToUnixTimeMilliseconds();
var host=new GameServer(config,store,log,new AuthPending());using var memory=new MemoryStream();var actor=Session(memory);
var cases=new List<object>();byte[][] requests=[[],[1],[0,42],[1,7],[1,7],[2,9,11]];
async Task Cases(string label,bool admitted){
    foreach(var body in requests){string before=Physical();var phase=actor.Phase;var dungeon=actor.DungeonId;var map=actor.MapId;
        var frames=await Call(host,actor,memory,191,body);
        bool valid=admitted&&body.Length>=2;
        if(frames.Length!=(valid?(body[0]==1?2:1):0))throw new InvalidOperationException("Original C191 frame count "+label);
        if(valid){var id=BitConverter.GetBytes((ushort)role.Id);
            if(frames[0][0]!=0||BitConverter.ToUInt16(frames[0],1)!=170||!frames[0].AsSpan(16).SequenceEqual(new byte[]{id[0],id[1],body[0],body[1]}))throw new InvalidOperationException("Original N170");
            if(body[0]==1&&(frames[1][0]!=0||BitConverter.ToUInt16(frames[1],1)!=3||!frames[1].AsSpan(16).SequenceEqual(new byte[]{1,id[0],id[1],1})))throw new InvalidOperationException("Original N3");
        }
        if(before!=Physical()||phase!=actor.Phase||dungeon!=actor.DungeonId||map!=actor.MapId)throw new InvalidOperationException("C191 must not change ordinary physical/session state");
        cases.Add(new{Label=label,Phase=phase,Dungeon=dungeon,Map=map,Body=body,Frames=frames});
    }
}
try{
    await Cases("Roster",false);await Select(host,actor,memory);await Call(host,actor,memory,1715,[]);
    if(actor.Phase!="Town")throw new InvalidOperationException("Original selected Town");
    await Cases("Town",true);
    foreach(var (op,body) in new (ushort,byte[])[]{(36,[38,0,0,0,1,194,1,234,0,5]),(35,[194,1,74,1,2,0,0]),(36,[38,0,0,0,2,44,1,250,0,5])})await Call(host,actor,memory,op,body);
    await Call(host,actor,memory,16,[3,0,0,0,0]);
    if(actor.Phase!="DungeonSelect"||actor.DungeonId!=3||actor.ActiveDungeonRoute!=null)throw new InvalidOperationException("Original actual ordinary C16");
    await Cases("DungeonSelect",true);await Call(host,actor,memory,37,[]);
    if(actor.Phase!="Dungeon"||actor.DungeonId!=3)throw new InvalidOperationException("Original actual C37");
    await Cases("Dungeon",true);await Call(host,actor,memory,42,[]);
    if(actor.Phase!="Town")throw new InvalidOperationException("Original actual C42");
    await Cases("Returned",true);await Call(host,actor,memory,7,[]);
    if(actor.Selected!=null)throw new InvalidOperationException("Original actual C7");
    await Cases("Deselected",false);
}finally{actor.Stream=null;unregister.Invoke(host,[actor]);}
Console.WriteLine("CSHARP_ORDINARY_USER_STATE_PASS cases=36 frames=24 phases=6 actual-C4-C16-C37-C42-C7=true ordinary-read-only=true");
File.WriteAllText(args[0],JsonSerializer.Serialize(new{SourceCommit=source,RustCommit=rust,Owner=owner,RoleId=role.Id,Initial=initial,Now=now,Cases=cases}));
