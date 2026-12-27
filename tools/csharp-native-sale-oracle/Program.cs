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
const string owner="native_sale_owner";
if(store.Counts()!=(0,0)||!store.CreateAccount(owner,"economy-test-only"))throw new InvalidOperationException("Fresh source DB");
var role=store.CreateCharacter(owner,"出售主角色",0,0,0)!;
var sibling=store.CreateCharacter(owner,"出售旁角色",0,1,0)!;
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

CharRow Seed(Action<JsonObject>? edit=null){
    var state=original.DeepClone().AsObject();state["tutorial_finished"]=true;state["accepted_quests"]=new JsonArray(3181);state["completed_quests"]=new JsonArray();state["gold"]=500;
    state["inventory"]=new JsonArray(new JsonArray(3,1107,2),new JsonArray(9,20195,1),new JsonArray(10,20195,1),new JsonArray(65,3038,3),new JsonArray(66,3042,1),new JsonArray(67,1065,15),new JsonArray(68,490703887,2),new JsonArray(69,10319585,2),new JsonArray(70,10160931,1),new JsonArray(71,10312870,1),new JsonArray(72,490985050,1),new JsonArray(73,490985081,1),new JsonArray(74,10303908,1),new JsonArray(75,10158700,5),new JsonArray(76,4726,1),new JsonArray(363,3033,20),new JsonArray(367,3037,30));
    edit?.Invoke(state);
    return (CharRow?)commit.Invoke(store,[store.FindCharacter(role.Id)!,state.ToJsonString()])??throw new InvalidOperationException("Source seed");
}
byte[] Request(params (byte List,ushort Slot,uint Count,int Offset)[] lines){
    var b=new List<byte>();Wire.PutU32(b,123);Wire.PutU32(b,456);b.Add((byte)lines.Length);
    foreach(var l in lines){b.Add(l.List);Wire.PutU16(b,l.Slot);Wire.PutU32(b,l.Count);Wire.PutU32(b,unchecked((uint)(l.List+l.Slot+l.Count)*2+(uint)l.Offset));}
    return b.ToArray();
}
byte[] One(ushort slot,uint count=1,int offset=0)=>Request((0,slot,count,offset));
GameSession Session(Stream stream,CharRow? selected,bool authed=true,string phase="Town")=>new(){Authed=authed,Account=authed?owner:null,Selected=selected,Roster=authed?store.ListCharacters(owner):[],Phase=phase,Town=38,Area=1,Stream=stream,Perks=SoloPerks.Legacy,GamePort=10019,IsLoopback=true};
async Task<byte[][]> Dispatch(GameServer host,GameSession session,MemoryStream stream,ushort op,byte[] body){
    stream.SetLength(0);stream.Position=0;
    await(Task)core.Invoke(host,[stream,session,"native-sale-source",op,body,null,null])!;
    using var capture=new MemoryStream(stream.ToArray(),writable:false);
    var frames=new List<byte[]>();while(capture.Position<capture.Length)frames.Add(await Wire.ReadServerFrameAsync(capture,CancellationToken.None));return frames.ToArray();
}
async Task<byte[][]> Prefix(MemoryStream stream){using var capture=new MemoryStream(stream.ToArray(),writable:false);var frames=new List<byte[]>();while(capture.Position<capture.Length)frames.Add(await Wire.ReadServerFrameAsync(capture,CancellationToken.None));return frames.ToArray();}

var cases=new List<object>();int commits=0,faults=0;
async Task Case(string name,byte[] body,bool ok,Action<JsonObject>? edit=null,bool authed=true,int failAfter=-1,bool saveFault=false,bool stale=false,string phase="Town",int rejectedFrames=1){
    var seed=Seed(edit);var host=new GameServer(config,store,log,new AuthPending());using var stream=new FaultStream(failAfter);
    var actor=Session(stream,authed?seed:null,authed,phase);
    if(phase=="Dungeon"){actor.DungeonId=3;actor.MapId=58548;}
    if(authed)register.Invoke(host,[actor]);
    if(stale){var state=JsonNode.Parse(seed.StateJson)!.AsObject();state["gold"]=701;if(commit.Invoke(store,[seed,state.ToJsonString()])==null)throw new InvalidOperationException("Source fresh physical row");}
    var before=Snapshot();string raw=Physical();long rev=Revision();
    if(saveFault)Sql("CREATE TRIGGER native_sale_fault BEFORE UPDATE ON cn100_world FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='native sale isolated world save fault'");
    byte[][] frames;bool failed=false;
    try{try{frames=await Dispatch(host,actor,stream,22,body);}catch(IOException)when(failAfter>=0){failed=true;frames=await Prefix(stream);}}
    finally{if(saveFault)Sql("DROP TRIGGER native_sale_fault");}
    if((failAfter>=0)!=failed||failed&&(stream.Attempts!=failAfter+1||frames.Length!=failAfter||!actor.TransportFailed))throw new InvalidOperationException("Actual source send fault "+name);
    if(ok){
        if(Revision()!=rev+1)throw new InvalidOperationException("Source successful sale did not save "+name);
        if(failAfter<0&&(frames.Length!=2||frames[0][16]!=1||BitConverter.ToUInt16(frames[1],1)!=13))throw new InvalidOperationException("Source successful sale reply "+name);
        commits++;
    }else if(Physical()!=raw||frames.Length!=rejectedFrames||frames[0][16]!=0)throw new InvalidOperationException("Source rejected sale changed state or shape "+name);
    if(failed)faults++;
    cases.Add(new{Name=name,Body=body,Before=before,After=Snapshot(),Selected=authed?seed:null,Frames=frames,Committed=ok,Authed=authed,FailAfter=failAfter,SaveFault=saveFault,Now=DateTimeOffset.UtcNow.ToUnixTimeSeconds()});
}
await Case("stack-partial",One(65,2),true);
await Case("stack-full",One(66),true);
await Case("quickbar",One(3),true);
await Case("known-fallback",One(67,4),true);
await Case("known-ticket-fallback",One(68),true);
await Case("gear-actual-price",One(9),true);
await Case("sale-mixed-order",Request((0,67,2,0),(0,9,1,1),(0,65,3,0)),true);
await Case("gear-metadata-cleanup",One(9),true,s=>{
    s["durability"]=new JsonObject{["9"]=5,["11"]=7,["10"]=4};
    s["unsealed"]=new JsonObject{["9"]=new JsonObject{["count"]=1,["ids"]=new JsonArray(1),["w1"]=new JsonArray(2),["w2"]=new JsonArray(3)},["10"]=new JsonObject()};
    s["change_ability"]=new JsonObject{["9"]=new JsonArray(20195,5),["10"]=new JsonArray(20195,6)};
    s["equipment_craft"]=new JsonObject{["10"]=JsonSerializer.SerializeToNode(new CharStore.CraftState(20195,Upgrade:5)),["11"]=JsonSerializer.SerializeToNode(new CharStore.CraftState(20195)),["9"]=JsonSerializer.SerializeToNode(new CharStore.CraftState(20195)),["65548"]=JsonSerializer.SerializeToNode(new CharStore.CraftState(20195))};
});
await Case("nong-ear-metadata-retained",One(66),true,s=>{s["durability"]=new JsonObject{["66"]=7};s["equipment_craft"]=new JsonObject{["66"]=JsonSerializer.SerializeToNode(new CharStore.CraftState(3042))};});
await Case("big-gold-bar",One(69,2),true);
await Case("gold-overflow",One(65),false,s=>s["gold"]=int.MaxValue-50);
await Case("zero-price-one",One(70),false);
await Case("zero-price-two",One(71),false);
await Case("mod-hidden-coin",One(72),false);
await Case("mod-protected-gift",One(73),false);
await Case("adventure-product",One(74),false);
await Case("terranium-no-window",One(75),false,rejectedFrames:3);
await Case("terranium-mixed-no-window",Request((0,75,1,0),(0,65,1,0)),false,rejectedFrames:3);
await Case("quest-template-wrong-tab",One(76),false);
await Case("quest-tab-protected",One(177),false,s=>((JsonArray)s["inventory"]!).Add(new JsonArray(177,3038,1)));
await Case("fixed-cube-protected",One(363),false);
await Case("fixed-cube-protected-mixed",Request((0,65,1,0),(0,367,1,0)),false);
await Case("locked",One(65),false,s=>s["sort_lock"]=new JsonObject{["65"]=false});
await Case("ambiguous-position",One(65),false,s=>((JsonArray)s["inventory"]!).Add(new JsonArray(65,3038,1)));
await Case("gear-stack",One(9),false,s=>((JsonArray)((JsonArray)s["inventory"]!)[1]!)[2]=2);
await Case("fusion",One(9),false,s=>s["equipment_craft"]=new JsonObject{["9"]=JsonSerializer.SerializeToNode(new CharStore.CraftState(20195,Fusion:new CharStore.FusionPart(20195,null,null,null,"")))});
await Case("wrong-count",One(65,4),false);
await Case("zero-count",One(65,0),false);
await Case("wrong-slot",One(99),false);
await Case("reserved-slot",One(1),false);
await Case("duplicate-slot",Request((0,65,1,0),(0,65,1,0)),false);
await Case("wrong-list",Request((2,65,1,0)),false);
await Case("wrong-checksum",One(65,1,2),false);
await Case("empty-request",Request(),false);
await Case("short-header",[1,2,3],false);
await Case("wrong-length",One(65)[..^1],false);
await Case("unauth",One(65),false,authed:false);
await Case("genuine-fresh-find",One(65),true,stale:true);
await Case("dungeon-source-route",One(65),true,phase:"Dungeon");
await Case("ack-send-fault",One(65),true,failAfter:0);
await Case("bag-send-fault",One(65),true,failAfter:1);
await Case("world-save-fault",One(65),false,saveFault:true);
// True C4/C7 warm clears independent sampled Arad states before TCP replay.
var tcpSeed=Seed();
var warmGame=new GameServer(config,store,log,new AuthPending());using(var warmWire=new MemoryStream()){
    var warm=Session(warmWire,null,true,"CharacterList");var f=await Dispatch(warmGame,warm,warmWire,4,[0,0]);
    if(warm.Selected?.Id!=role.Id||!f.Any(x=>x[0]==1&&BitConverter.ToUInt16(x,1)==4&&x[16]==1))throw new InvalidOperationException("Original warm C4");
    await Dispatch(warmGame,warm,warmWire,7,[]);
}
var initial=Snapshot();long tcpNow=DateTimeOffset.UtcNow.ToUnixTimeSeconds();
var game=new GameServer(config,store,log,new AuthPending());
var online=(ConcurrentDictionary<int,GameSession>)typeof(GameServer).GetField("_online",Private)!.GetValue(game)!;
using var wire1=new MemoryStream();using var wire2=new MemoryStream();var old=Session(wire1,null,true,"CharacterList");var active=Session(wire2,null,true,"CharacterList");
async Task Select(GameSession actor,MemoryStream wire){var f=await Dispatch(game,actor,wire,4,[0,0]);if(actor.Selected?.Id!=role.Id||!f.Any(x=>x[0]==1&&BitConverter.ToUInt16(x,1)==4&&x[16]==1))throw new InvalidOperationException("Actual C4");}
await Select(old,wire1);
var tcp=new List<object>();
async Task Step(string peer,GameSession actor,MemoryStream wire,byte[] body){var before=Snapshot();var frames=await Dispatch(game,actor,wire,22,body);tcp.Add(new{Peer=peer,Body=body,Frames=frames,Before=before,After=Snapshot()});}
await Step("Old",old,wire1,One(65,1,1));
if(!online.TryRemove(role.Id,out var retired)||retired!=old||old.Selected?.Id!=role.Id)throw new InvalidOperationException("Actual old Selected");
await Select(active,wire2);
await Step("Retired",old,wire1,One(65,1));
await Dispatch(game,old,wire1,7,[]);
await Step("AfterC7",old,wire1,One(65,1));
await Step("Active",active,wire2,Request((0,65,2,0),(0,9,1,0),(0,69,1,1)));
await Step("Active",active,wire2,One(65));
await Step("Active",active,wire2,One(75));
await Dispatch(game,active,wire2,7,[]);await Select(active,wire2);
await Step("Relog",active,wire2,One(66));
File.WriteAllBytes(args[0],JsonSerializer.SerializeToUtf8Bytes(new{SourceCommit=source,RustCommit=rust,Cases=cases,Commits=commits,Faults=faults,TcpInitial=initial,TcpNow=tcpNow,Tcp=tcp}));
Console.WriteLine($"CSHARP_NATIVE_SALE_PASS cases={cases.Count} commits={commits} faults={faults} tcp={tcp.Count}");
sealed class FaultStream(int failAfter):MemoryStream{
    public int Attempts;
    public override ValueTask WriteAsync(ReadOnlyMemory<byte> buffer,CancellationToken token=default){if(Attempts++==failAfter)throw new IOException("Native sale source send fault");return base.WriteAsync(buffer,token);}
}
