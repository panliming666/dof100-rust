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
const string owner="instant_emote_owner";
if(store.Counts()!=(0,0)||!store.CreateAccount(owner,"economy-test-only"))throw new InvalidOperationException("Fresh source DB");
var role=store.CreateCharacter(owner,"表情主角色",0,0,0)!;
var sibling=store.CreateCharacter(owner,"表情旁角色",0,1,0)!;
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
byte[] Ticket(int slot,byte list=0,uint metadata=0){
    var body=new byte[19];BitConverter.GetBytes((ushort)slot).CopyTo(body,0);body[2]=list;BitConverter.GetBytes(metadata).CopyTo(body,3);BitConverter.GetBytes(203u).CopyTo(body,7);return body;
}
byte[] SkinChoice(int kind,params int[] ids){var b=new byte[44];BitConverter.GetBytes(kind).CopyTo(b,0);for(int i=0;i<ids.Length;i++)BitConverter.GetBytes(ids[i]).CopyTo(b,4+i*4);return b;}
byte[] Choice(int face,bool trailing=false){var b=new byte[44];BitConverter.GetBytes(3).CopyTo(b,0);BitConverter.GetBytes(face).CopyTo(b,4);if(trailing)b[^1]=1;return b;}
GameSession Session(Stream stream,CharRow? selected,bool authed=true,string phase="Town")=>new(){Authed=authed,Account=authed?owner:null,Selected=selected,Roster=authed?store.ListCharacters(owner):[],Phase=phase,Town=38,Area=1,Stream=stream,Perks=SoloPerks.Legacy,GamePort=10019,IsLoopback=true};
async Task<byte[][]> Dispatch(GameServer host,GameSession session,MemoryStream stream,ushort op,byte[] body){
    stream.SetLength(0);stream.Position=0;
    await(Task)core.Invoke(host,[stream,session,"instant-emote-source",op,body,null,null])!;
    using var capture=new MemoryStream(stream.ToArray(),writable:false);
    var frames=new List<byte[]>();while(capture.Position<capture.Length)frames.Add(await Wire.ReadServerFrameAsync(capture,CancellationToken.None));return frames.ToArray();
}
async Task<byte[][]> Prefix(MemoryStream stream){using var capture=new MemoryStream(stream.ToArray(),writable:false);var frames=new List<byte[]>();while(capture.Position<capture.Length)frames.Add(await Wire.ReadServerFrameAsync(capture,CancellationToken.None));return frames.ToArray();}

var state=original.DeepClone().AsObject();state["tutorial_finished"]=true;state["accepted_quests"]=new JsonArray(3181);state["completed_quests"]=new JsonArray();state["gold"]=500;
state["inventory"]=new JsonArray(new JsonArray(3,490020245,2),new JsonArray(65,490020246,1),new JsonArray(66,490020247,1),new JsonArray(67,490020248,1),new JsonArray(68,490020249,1),new JsonArray(69,490020250,1),new JsonArray(120,490020251,1),new JsonArray(71,490020245,1),new JsonArray(72,490703887,1),new JsonArray(73,490020246,1),new JsonArray(121,490020246,1),new JsonArray(363,3033,20));
state["inventory_expansion_stage"]=3;state["sort_lock"]=new JsonObject{["73"]=false};state["durability"]=new JsonObject{["65"]=3,["74"]=7,["66"]=4};
if(commit.Invoke(store,[store.FindCharacter(role.Id)!,state.ToJsonString()])==null)throw new InvalidOperationException("Source seed");
var warmGame=new GameServer(config,store,log,new AuthPending());
using(var warmWire=new MemoryStream()){
    var warm=Session(warmWire,null,true,"CharacterList");
    var warmFrames=await Dispatch(warmGame,warm,warmWire,4,[0,0]);
    if(warm.Selected?.Id!=role.Id||!warmFrames.Any(f=>f[0]==1&&BitConverter.ToUInt16(f,1)==4&&f[16]==1))throw new InvalidOperationException("Source original warm C4");
    await Dispatch(warmGame,warm,warmWire,7,[]);
    if(warm.Selected!=null)throw new InvalidOperationException("Source original warm C7");
}
var initial=Snapshot();long now=DateTimeOffset.UtcNow.ToUnixTimeSeconds();
var game=new GameServer(config,store,log,new AuthPending());using var wire=new MemoryStream();var actor=Session(wire,null,true,"CharacterList");
async Task<byte[][]> Select(){var f=await Dispatch(game,actor,wire,4,[0,0]);if(actor.Selected?.Id!=role.Id||!f.Any(x=>x[0]==1&&BitConverter.ToUInt16(x,1)==4&&x[16]==1))throw new InvalidOperationException("Source C4");return f;}
await Select();
var steps=new List<object>();int commits=0;
async Task Step(string name,ushort op,byte[] body,int count,bool saved=false,bool sqlFault=false){
    long rev=Revision();string raw=Physical();var before=Snapshot();
    if(sqlFault)Sql("CREATE TRIGGER emote_fault BEFORE UPDATE ON cn100_world FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='isolated emote failure'");
    byte[][] frames;
    try{frames=await Dispatch(game,actor,wire,op,body);}finally{if(sqlFault)Sql("DROP TRIGGER emote_fault");}
    if(frames.Length!=count)throw new InvalidOperationException($"Source frame count {name}: {frames.Length} expected {count}");
    if(saved){if(Revision()!=rev+1)throw new InvalidOperationException("Source commit "+name);commits++;}
    else if(Physical()!=raw)throw new InvalidOperationException("Rejected/readonly source mutated "+name);
    steps.Add(new{Name=name,Opcode=op,Body=body,Frames=frames,Before=before,After=Snapshot(),Saved=saved,SqlFault=sqlFault});
}
await Step("not-chosen-display",1551,BitConverter.GetBytes(410000054),0);
await Step("wrong-action-list",507,Ticket(3,1),5);
await Step("wrong-action-metadata",507,Ticket(3,0,1),5);
await Step("wrong-bag",507,Ticket(121),5);
await Step("locked-before-ownership",507,Ticket(73),5);
await Step("unrelated-item",507,Ticket(72),0);
await Step("empty-slot",507,Ticket(90),5);
await Step("mislength",507,Ticket(3)[..^1],0);
await Step("sql-world-fault",507,Ticket(3),5,sqlFault:true);
await Step("quickbar-partial",507,Ticket(3),7,true);
await Step("duplicate-account-owned",507,Ticket(3),5);
await Step("second-copy",507,Ticket(71),5);
await Step("choose-invalid-face",1565,Choice(999999999),4);
await Step("choose-invalid-tail",1565,Choice(410000054,true),4);
await Step("choose-voucher",1565,Choice(410000054),2,true);
await Step("skin-invalid-kind",1565,SkinChoice(5),3);
await Step("skin-short-body",1565,SkinChoice(0,20000,50000)[..^1],4);
await Step("skin-wrong-frame-order",1565,SkinChoice(0,50000,20000),4);
await Step("skin-frame-pair",1565,SkinChoice(0,20000,50000),2,true);
await Step("skin-repeat-same-pair",1565,SkinChoice(0,20000,50000),2);
await Step("skin-wrong-job-cut",1565,SkinChoice(1,430000162),4);
await Step("skin-cut-style-array",1565,SkinChoice(1,30000,0,30001),2,true);
await Step("skin-font-invalid",1565,SkinChoice(2,-1),4);
await Step("skin-font-db-fault",1565,SkinChoice(2,1),4,sqlFault:true);
await Step("skin-font",1565,SkinChoice(2,1),2,true);
var weapon=WeaponRules.AppearanceIds(actor.Selected!.Job,WeaponRules.HasWeaponSkill(actor.Selected!)).First(id=>WeaponRules.AppearanceAllowed(actor.Selected!,id));
await Step("skin-weapon",1565,SkinChoice(4,weapon),3,true);
await Step("skin-weapon-repeat",1565,SkinChoice(4,weapon),3);
await Step("skin-weapon-invalid",1565,SkinChoice(4,-1),4);

await Step("chosen-display",1551,BitConverter.GetBytes(410000054),1);
await Step("chosen-repeat",1551,BitConverter.GetBytes(410000054),1);
await Step("bad-length-display",1551,[1,2,3],0);
for(int i=0;i<5;i++)await Step("voucher-"+i,507,Ticket(65+i),7,true);
await Step("expanded-voucher",507,Ticket(120),7,true);
await Step("already-empty",507,Ticket(120),5);
await Dispatch(game,actor,wire,7,[]);
var roster=Snapshot();var relogSkin=(await Select()).Where(f=>f[0]==0&&(BitConverter.ToUInt16(f,1) is 1545 or 1546)).ToArray();
if(relogSkin.Length!=10)throw new InvalidOperationException("Actual source relog skin views");
await Step("relogin-display",1551,BitConverter.GetBytes(410000054),1);
await Step("relogin-duplicate",507,Ticket(3),5);
// A real second role enters its own private room, then the public area.
using var peerWire=new MemoryStream();var peer=Session(peerWire,null,true,"CharacterList");
var peerEntry=await Dispatch(game,peer,peerWire,4,[1,0]);
if(peer.Selected?.Id!=sibling.Id||!peerEntry.Any(f=>f[0]==1&&BitConverter.ToUInt16(f,1)==4&&f[16]==1))throw new InvalidOperationException("Source sibling C4");
var syncTown=typeof(GameServer).GetMethod("SyncTownPresenceAsync",Private)!;
async Task Sync(GameSession session,ushort op,byte[] body) => await(Task)syncTown.Invoke(game,[session,op,body,false])!;
await Sync(actor,4,[0,0]);await Sync(peer,4,[1,0]);
byte[] Area(byte area,ushort x,ushort y){var b=new byte[20];BitConverter.GetBytes(38u).CopyTo(b,0);b[4]=area;BitConverter.GetBytes(x).CopyTo(b,5);BitConverter.GetBytes(y).CopyTo(b,7);b[9]=5;return b;}
var peers=new List<object>();
async Task Peer(string name,string move,byte[] area,bool sees){
    if(move=="sender"){await Dispatch(game,actor,wire,36,area);await Sync(actor,36,area);}
    else if(move=="viewer"){await Dispatch(game,peer,peerWire,36,area);await Sync(peer,36,area);}
    wire.SetLength(0);wire.Position=0;peerWire.SetLength(0);peerWire.Position=0;
    string before=Physical();
    var own=await Dispatch(game,actor,wire,1551,BitConverter.GetBytes(410000054));
    var received=await Prefix(peerWire);
    if(own.Length!=1||BitConverter.ToUInt16(own[0],1)!=1523||received.Length!=(sees?1:0)||received.Any(f=>BitConverter.ToUInt16(f,1)!=1523)||before!=Physical())
        throw new InvalidOperationException("Source actual scene playback "+name);
    peers.Add(new{Name=name,Move=move,Area=area,Own=own,Peer=received});
}
await Peer("private-room-excluded","none",[],false);
await Peer("public-sender-private-viewer","sender",Area(0,622,196),false);
await Peer("known-public-viewer","viewer",Area(0,630,200),true);
await Peer("viewer-leaves","viewer",Area(1,450,234),false);
await Peer("viewer-rejoins","viewer",Area(0,630,200),true);
await Peer("sender-leaves","sender",Area(1,450,234),false);
// Original solo dungeon route from the actual public entrance.
foreach(var (op,body) in new (ushort,byte[])[]{(1715,[]),(36,[38,0,0,0,1,194,1,234,0,5]),(35,[194,1,74,1,2,0,0]),(36,[38,0,0,0,2,44,1,250,0,5]),(16,[3,0,0,0,0]),(37,[])})await Dispatch(game,actor,wire,op,body);
if(actor.Phase!="Dungeon"||actor.DungeonId!=3)throw new InvalidOperationException("Actual source ordinary dungeon");
var dungeon=new List<object>();
async Task Dungeon(string name,ushort op,byte[] body,int count){
    string before=Physical();peerWire.SetLength(0);peerWire.Position=0;
    var own=await Dispatch(game,actor,wire,op,body);
    var received=await Prefix(peerWire);
    if(own.Length!=count||received.Length!=0||before!=Physical())throw new InvalidOperationException("Actual original dungeon "+name);
    dungeon.Add(new{Name=name,Opcode=op,Body=body,Frames=own});
}
await Dungeon("dungeon-own-face",1551,BitConverter.GetBytes(410000054),1);
await Dungeon("dungeon-voucher-denied",507,Ticket(3),5);
await Dungeon("dungeon-choice-denied",1565,Choice(410000055),4);
var online=(ConcurrentDictionary<int,GameSession>)typeof(GameServer).GetField("_online",Private)!.GetValue(game)!;
if(!online.TryRemove(role.Id,out var retired)||retired!=actor||actor.Selected?.Id!=role.Id)throw new InvalidOperationException("Actual old Selected retirement");
using var freshWire=new MemoryStream();var fresh=Session(freshWire,null,true,"CharacterList");
var freshEntry=await Dispatch(game,fresh,freshWire,4,[0,0]);
if(fresh.Selected?.Id!=role.Id||!freshEntry.Any(f=>f[0]==1&&BitConverter.ToUInt16(f,1)==4&&f[16]==1)||online[role.Id]!=fresh)throw new InvalidOperationException("Actual new owner C4");
var retiredCases=new List<object>();
foreach(var (op,body) in new (ushort,byte[])[]{(507,Ticket(3)),(1565,Choice(410000054)),(1551,BitConverter.GetBytes(410000054))}){
    string before=Physical();var frames=await Dispatch(game,actor,wire,op,body);
    if(frames.Length!=1||frames[0][0]!=1||BitConverter.ToUInt16(frames[0],1)!=op||!frames[0].AsSpan(16).SequenceEqual(new byte[]{0,20,0})||before!=Physical())throw new InvalidOperationException("Actual retired outer guard");
    retiredCases.Add(new{Opcode=op,Body=body,Frames=frames});
}
var names=Enumerable.Range(490020245,7).Select(i=>new{Item=i,Face=InstantEmotes.Skin(i),Range=CharStore.CategoryRange(i).Start,Name=AeternaCN.ItemName(i)}).ToArray();
File.WriteAllBytes(args[0],JsonSerializer.SerializeToUtf8Bytes(new{SourceCommit=source,RustCommit=rust,Initial=initial,Now=now,Steps=steps,Names=names,Commits=commits,Peers=peers,Dungeon=dungeon,Retired=retiredCases,RelogSkin=relogSkin}));
Console.WriteLine($"CSHARP_INSTANT_EMOTES_PASS steps={steps.Count} commits={commits} names={names.Length} peers={peers.Count} dungeon={dungeon.Count} retired={retiredCases.Count}");
