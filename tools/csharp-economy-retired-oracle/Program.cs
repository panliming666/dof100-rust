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
const string owner="economy_retired";
if(store.Counts()!=(0,0)||!store.CreateAccount(owner,"economy-test-only"))throw new InvalidOperationException("Fresh source DB");
var role=store.CreateCharacter(owner,"退役保留",0,0,0)!;
var sibling=store.CreateCharacter(owner,"旁源角色",0,1,0)!;
var state=JsonNode.Parse(role.StateJson)!.AsObject();
state["gold"]=300;state["ex_equip_slot_stat"]=19;
state["inventory"]=new JsonArray(new JsonArray(9,20195,1),new JsonArray(65,490703887,1),new JsonArray(121,490700411,1));
var commit=typeof(CharStore).GetMethod("CommitCharacterState",Private,null,[typeof(CharRow),typeof(string)],null)!;
var seeded=(CharRow?)commit.Invoke(store,[role,state.ToJsonString()])??throw new InvalidOperationException("Source seed");
var game=new GameServer(config,store,log,new AuthPending());
var core=typeof(GameServer).GetMethod("DispatchCoreAsync",Private)!;
var register=typeof(GameServer).GetMethod("RegisterOnline",Private)!;
var online=(ConcurrentDictionary<int,GameSession>)typeof(GameServer).GetField("_online",Private)!.GetValue(game)!;
using var sql=new MySqlConnection(connection);sql.Open();
string Scalar(string command){using var q=new MySqlCommand(command,sql);return Convert.ToString(q.ExecuteScalar())!;}
CharRow Physical(int id)=>JsonSerializer.Deserialize<CharRow>(Scalar("SELECT snapshot_json FROM cn100_characters WHERE character_id="+id))!;
long Revision()=>long.Parse(Scalar("SELECT revision FROM cn100_world WHERE singleton=1"));
JsonNode Globals()=>JsonNode.Parse(Scalar("SELECT globals_json FROM cn100_world WHERE singleton=1"))!;
JsonNode Account()=>JsonNode.Parse(Scalar("SELECT snapshot_json FROM cn100_accounts WHERE account_id='economy_retired'"))!;
object Snapshot()=>new{Role=Physical(role.Id),Sibling=Physical(sibling.Id),Account=Account(),Revision=Revision(),Globals=Globals()};
using var oldStream=new MemoryStream();using var newStream=new MemoryStream();
GameSession Session(Stream stream)=>new(){Authed=true,Account=owner,Selected=seeded,Roster=store.ListCharacters(owner),Phase="Town",Town=38,Area=1,Stream=stream,Perks=SoloPerks.Legacy,GamePort=10019,IsLoopback=true};
var old=Session(oldStream);var active=Session(newStream);
register.Invoke(game,[old]);
if(!online.TryRemove(seeded.Id,out var removed)||removed!=old)throw new InvalidOperationException("Retired owner fixture");
register.Invoke(game,[active]);
if(!ReferenceEquals(online[seeded.Id],active)||old.Selected?.Id!=seeded.Id)throw new InvalidOperationException("Active owner fixture");
var initial=Snapshot();var now=DateTimeOffset.UtcNow.ToUnixTimeSeconds();
byte[] action=new byte[19];action[0]=65;action[7]=230;
var commands=new (ushort Opcode,byte[] Body)[]{
    (393,[9,0,255,255]),(393,[9,0,255]),
    (857,[65,0,33,0]),(857,[121,0,11,0]),(857,[65]),
    (507,action),(507,action[..^1])
};
async Task<byte[][]> Dispatch(GameSession session,MemoryStream stream,ushort op,byte[] body){
    stream.SetLength(0);stream.Position=0;
    await(Task)core.Invoke(game,[stream,session,"economy-retired-source",op,body,null,null])!;
    stream.Position=0;var frames=new List<byte[]>();
    while(stream.Position<stream.Length)frames.Add(await Wire.ReadServerFrameAsync(stream,CancellationToken.None));
    return frames.ToArray();
}
var retired=new List<object>();var unselected=new List<object>();var current=new List<object>();
foreach(var (op,body) in commands){
    var before=Snapshot();
    var frames=await Dispatch(old,oldStream,op,body);
    if(frames.Length!=1||!frames[0].AsSpan(16).SequenceEqual(new byte[]{0,20,0}))
        throw new InvalidDataException("Actual source outer retired failure "+op);
    if(!JsonNode.DeepEquals(JsonSerializer.SerializeToNode(before),JsonSerializer.SerializeToNode(Snapshot())))throw new InvalidDataException("Retired source mutation");
    retired.Add(new{Opcode=op,Body=body,Frames=frames});
}
await Dispatch(old,oldStream,7,[]);
if(old.Selected!=null||!ReferenceEquals(online[seeded.Id],active))throw new InvalidDataException("Source C7 teardown");
foreach(var (op,body) in commands){
    var before=Snapshot();
    var frames=await Dispatch(old,oldStream,op,body);
    if(op==393 && frames.Length!=0 || op!=393 && frames.Length!=1)throw new InvalidDataException("Source unselected shape "+op);
    if(!JsonNode.DeepEquals(JsonSerializer.SerializeToNode(before),JsonSerializer.SerializeToNode(Snapshot())))throw new InvalidDataException("Unselected source mutation");
    unselected.Add(new{Opcode=op,Body=body,Frames=frames});
}
foreach(var (op,body) in new (ushort Opcode,byte[] Body)[]{(393,[9,0,255,255]),(857,[121,0,11,0]),(507,action)}){
    long before=Revision();var frames=await Dispatch(active,newStream,op,body);
    if(Revision()!=before+1||frames.Length!=(op==393?2:7))throw new InvalidDataException("Active source command not committed "+op);
    current.Add(new{Opcode=op,Body=body,Frames=frames,After=Snapshot()});
}
File.WriteAllBytes(args[0],JsonSerializer.SerializeToUtf8Bytes(new{SourceCommit=source,RustCommit=rust,Initial=initial,Now=now,Retired=retired,Unselected=unselected,Current=current}));
Console.WriteLine("CSHARP_ECONOMY_RETIRED_OUTER_PASS retired=7 unselected=7 current=3");
