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
const string owner="legacy_expedition";
if(store.Counts()!=(0,0)||!store.CreateAccount(owner,"economy-test-only"))throw new InvalidOperationException("Fresh source DB");
var role=store.CreateCharacter(owner,"旧远征角色",0,0,0)!;
var sibling=store.CreateCharacter(owner,"旁源角色",0,1,0)!;
var state=JsonNode.Parse(role.StateJson)!.AsObject();
state["tutorial_finished"]=true;state["accepted_quests"]=new JsonArray();state["completed_quests"]=new JsonArray();state["gold"]=300;
var commit=typeof(CharStore).GetMethod("CommitCharacterState",Private,null,[typeof(CharRow),typeof(string)],null)!;
var seeded=(CharRow?)commit.Invoke(store,[role,state.ToJsonString()])??throw new InvalidOperationException("Source seed");
var game=new GameServer(config,store,log,new AuthPending());
var core=typeof(GameServer).GetMethod("DispatchCoreAsync",Private)!;
var register=typeof(GameServer).GetMethod("RegisterOnline",Private)!;
var online=(ConcurrentDictionary<int,GameSession>)typeof(GameServer).GetField("_online",Private)!.GetValue(game)!;
using var sql=new MySqlConnection(connection);sql.Open();
string Scalar(string command){using var q=new MySqlCommand(command,sql);return Convert.ToString(q.ExecuteScalar())!;}
string[] Rows(string command){using var q=new MySqlCommand(command,sql);using var r=q.ExecuteReader();var rows=new List<string>();while(r.Read())rows.Add(r.GetString(0));return rows.ToArray();}
object Snapshot()=>new{
    Account=JsonNode.Parse(Scalar("SELECT snapshot_json FROM cn100_accounts WHERE account_id='legacy_expedition'")),
    Characters=Rows("SELECT snapshot_json FROM cn100_characters ORDER BY ordinal_value").Select(x=>JsonNode.Parse(x)).ToArray(),
    Revision=long.Parse(Scalar("SELECT revision FROM cn100_world WHERE singleton=1")),
    Globals=JsonNode.Parse(Scalar("SELECT globals_json FROM cn100_world WHERE singleton=1"))
};
string Physical()=>JsonSerializer.Serialize(new{
    Account=Rows("SELECT snapshot_json FROM cn100_accounts ORDER BY ordinal_value"),
    Roles=Rows("SELECT snapshot_json FROM cn100_characters ORDER BY ordinal_value"),
    World=Rows("SELECT CONCAT(revision,':',globals_json) FROM cn100_world"),
    Documents=Rows("SELECT CONCAT(document_key,':',revision,':',payload) FROM cn100_documents ORDER BY document_key")
});
using var wire=new MemoryStream();
GameSession Session(Stream stream,string phase,bool authed,CharRow? selected)=>new(){Authed=authed,Account=authed?owner:null,Selected=selected,Roster=authed?store.ListCharacters(owner):[],Phase=phase,Town=38,Area=1,Stream=stream,Perks=SoloPerks.Legacy,GamePort=10019,IsLoopback=true};
var old=Session(wire,"Town",true,seeded);var active=Session(wire,"Town",true,seeded);
register.Invoke(game,[old]);if(!online.TryRemove(role.Id,out var retired)||retired!=old)throw new InvalidOperationException("Retired fixture");
register.Invoke(game,[active]);if(!ReferenceEquals(online[role.Id],active)||old.Selected?.Id!=role.Id)throw new InvalidOperationException("Active fixture");
var initial=Snapshot();long now=DateTimeOffset.UtcNow.ToUnixTimeSeconds();
List<byte[]> requests=[[],[0],[1],[2],[6],[255],[0,1],[2,1],[1,1,2],[7,1,2,3,4,5,6],[6,1,2,3,4,5,6,7],[255,1,2],[0,1,2,3,4,5,6]];
for(int area=0;area<=255;area++)requests.Add([1,(byte)area]);
for(int n=2;n<=6;n++){
    var regions=Enumerable.Range(1,n).Select(x=>(byte)x).ToArray();
    requests.Add([(byte)n,..regions]);requests.Add([(byte)n,..regions.Reverse()]);
}
for(byte area=1;area<=6;area++)requests.Add([2,area,area]);
if(requests.Count!=285)throw new InvalidOperationException("Request coverage");
async Task<byte[][]> Dispatch(GameServer host,GameSession session,MemoryStream stream,ushort op,byte[] body){
    stream.SetLength(0);stream.Position=0;
    await(Task)core.Invoke(host,[stream,session,"legacy-expedition-source",op,body,null,null])!;
    stream.Position=0;var result=new List<byte[]>();
    while(stream.Position<stream.Length)result.Add(await Wire.ReadServerFrameAsync(stream,CancellationToken.None));
    return result.ToArray();
}
var cases=new List<object>();
async Task Cases(string name,GameSession session,bool admitted){
    foreach(byte[] body in requests){
        string before=Physical();
        byte[][] frames=await Dispatch(game,session,wire,433,body);
        bool valid=admitted&&body.Length is >=2 and <=7&&body[0]==body.Length-1&&body.Skip(1).All(a=>a is >=1 and <=6)&&body.Skip(1).Distinct().Count()==body.Length-1;
        if(frames.Length!=1||BitConverter.ToUInt16(frames[0],1)!=433||!frames[0].AsSpan(16).SequenceEqual(valid?new byte[]{1,0}:new byte[]{0,20,0})||Physical()!=before)throw new InvalidDataException("Source expedition "+name);
        cases.Add(new{Phase=name,Body=body,Frames=frames});
    }
}
await Cases("PreAuth",Session(wire,"CharacterList",false,null),false);
await Cases("WrongPhase",Session(wire,"Connected",true,null),false);
await Cases("Roster",Session(wire,"CharacterList",true,null),true);
await Cases("Town",active,true);
await Cases("Retired",old,false);
await Dispatch(game,old,wire,7,[]);
if(old.Selected!=null||old.Phase!="CharacterList"||!ReferenceEquals(online[role.Id],active))throw new InvalidOperationException("Source original C7");
await Cases("AfterC7",old,true);
// Exercise the actual source dungeon entry and load before wrong-phase
// queries, not just a synthetic phase string.
active.Area=2;active.X=300;active.Y=250;active.Dir=5;
var entry=await Dispatch(game,active,wire,16,[3,0,0,0,0]);
if(!entry.Any(f=>f[0]==1&&BitConverter.ToUInt16(f,1)==16&&f[16]==1))throw new InvalidOperationException("Source real C16");
var load=await Dispatch(game,active,wire,37,[]);
var loadAck=load.Single(f=>f[0]==1&&BitConverter.ToUInt16(f,1)==37&&f.AsSpan(16).SequenceEqual(new byte[]{1}));
if(active.Phase!="Dungeon")throw new InvalidOperationException("Source real C37");
await Cases("Dungeon",active,false);
int faults=0;
foreach(var (admitted,body) in new (bool,byte[])[]{(true,[1,3]),(true,[2,3,3]),(false,[1,3])}){
    using var broken=new FaultStream();var faultHost=new GameServer(config,store,log,new AuthPending());
    var faultSession=Session(broken,"CharacterList",admitted,null);
    string before=Physical();bool failed=false;
    try{await Dispatch(faultHost,faultSession,broken,433,body);}catch(IOException){failed=true;}
    if(!failed||broken.Attempts!=1||broken.ToArray().Length!=0||!faultSession.TransportFailed||Physical()!=before)throw new InvalidDataException("Source expedition send fault");
    faults++;
}
File.WriteAllBytes(args[0],JsonSerializer.SerializeToUtf8Bytes(new{SourceCommit=source,RustCommit=rust,Initial=initial,Now=now,Cases=cases,Faults=faults,DungeonLoadAck=loadAck}));
Console.WriteLine($"CSHARP_LEGACY_EXPEDITION_PASS cases={cases.Count} sendFaults={faults} dungeon=1");
sealed class FaultStream:MemoryStream{
    public int Attempts;
    public override ValueTask WriteAsync(ReadOnlyMemory<byte> buffer,CancellationToken token=default){Attempts++;throw new IOException("Legacy expedition source send fault");}
}
