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
const string owner="town_mood_owner";
if(store.Counts()!=(0,0)||!store.CreateAccount(owner,"economy-test-only"))throw new InvalidOperationException("Fresh source DB");
var role=store.CreateCharacter(owner,"心情主角色",0,0,0)!;
var sibling=store.CreateCharacter(owner,"心情旁角色",0,1,0)!;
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
    await(Task)core.Invoke(host,[stream,session,"town-mood-source",op,body,null,null])!;
    using var capture=new MemoryStream(stream.ToArray(),writable:false);
    var frames=new List<byte[]>();while(capture.Position<capture.Length)frames.Add(await Wire.ReadServerFrameAsync(capture,CancellationToken.None));return frames.ToArray();
}
async Task<byte[][]> Prefix(MemoryStream stream){using var capture=new MemoryStream(stream.ToArray(),writable:false);var frames=new List<byte[]>();while(capture.Position<capture.Length)frames.Add(await Wire.ReadServerFrameAsync(capture,CancellationToken.None));return frames.ToArray();}

var state=original.DeepClone().AsObject();state["tutorial_finished"]=true;state["accepted_quests"]=new JsonArray(3181);state["completed_quests"]=new JsonArray();state.Remove("mood_id");
if(commit.Invoke(store,[store.FindCharacter(role.Id)!,state.ToJsonString()])==null)throw new InvalidOperationException("Source mood seed");
var warmGame=new GameServer(config,store,log,new AuthPending());
using(var warmWire=new MemoryStream()){
    var warm=Session(warmWire,null,true,"CharacterList");
    foreach(byte idx in new byte[]{0,1}){
        var frames=await Dispatch(warmGame,warm,warmWire,4,[idx,0]);
        if(!frames.Any(f=>f[0]==1&&BitConverter.ToUInt16(f,1)==4&&f[16]==1))throw new InvalidOperationException("Source warm C4");
        await Dispatch(warmGame,warm,warmWire,7,[]);
    }
}
var initial=Snapshot();long now=DateTimeOffset.UtcNow.ToUnixTimeSeconds();
var game=new GameServer(config,store,log,new AuthPending());using var wire=new MemoryStream();var actor=Session(wire,null,true,"CharacterList");
await Dispatch(game,actor,wire,4,[0,0]);
byte[] Mood(ushort id)=>BitConverter.GetBytes(id);
var steps=new List<object>();int commits=0;
async Task Step(string name,byte[] body,int count,bool saved=false,bool sqlFault=false){
    long rev=Revision();string raw=Physical();var before=Snapshot();
    if(sqlFault)Sql("CREATE TRIGGER mood_fault BEFORE UPDATE ON cn100_world FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='isolated mood failure'");
    byte[][] frames;
    try{frames=await Dispatch(game,actor,wire,254,body);}finally{if(sqlFault)Sql("DROP TRIGGER mood_fault");}
    if(frames.Length!=count)throw new InvalidOperationException($"Source frame count {name}: {frames.Length} expected {count}");
    if(saved){if(Revision()!=rev+1)throw new InvalidOperationException("Source commit "+name);commits++;}
    else if(Physical()!=raw)throw new InvalidOperationException("Rejected/readonly source mutated "+name);
    steps.Add(new{Name=name,Opcode=254,Body=body,Frames=frames,Before=before,After=Snapshot(),Saved=saved,SqlFault=sqlFault});
}
await Step("bad-length",[0],0);
await Step("unowned-mood",Mood(10),0);
await Step("default-mood-first",Mood(0),3,true);
await Step("default-mood-repeat",Mood(0),3);
await Step("select-mood",Mood(3),3,true);
await Step("sql-save-failure",Mood(4),0,sqlFault:true);
await Step("select-highest-basic",Mood(9),3,true);

using var peerWire=new MemoryStream();var peer=Session(peerWire,null,true,"CharacterList");
var peerEntry=await Dispatch(game,peer,peerWire,4,[1,0]);
if(peer.Selected?.Id!=sibling.Id||!peerEntry.Any(f=>f[0]==1&&BitConverter.ToUInt16(f,1)==4&&f[16]==1))throw new InvalidOperationException("Source sibling C4");
var syncTown=typeof(GameServer).GetMethod("SyncTownPresenceAsync",Private)!;
async Task Sync(GameSession session,ushort op,byte[] body)=>await(Task)syncTown.Invoke(game,[session,op,body,false])!;
await Sync(actor,4,[0,0]);await Sync(peer,4,[1,0]);
byte[] Area(byte area,ushort x,ushort y){var b=new byte[20];BitConverter.GetBytes(38u).CopyTo(b,0);b[4]=area;BitConverter.GetBytes(x).CopyTo(b,5);BitConverter.GetBytes(y).CopyTo(b,7);b[9]=5;return b;}
var peers=new List<object>();
async Task Peer(string name,string move,byte[] area,ushort mood,bool sees,bool saved=true){
    if(move=="sender"){await Dispatch(game,actor,wire,36,area);await Sync(actor,36,area);}
    else if(move=="viewer"){await Dispatch(game,peer,peerWire,36,area);await Sync(peer,36,area);}
    wire.SetLength(0);wire.Position=0;peerWire.SetLength(0);peerWire.Position=0;
    string raw=Physical();long rev=Revision();var before=Snapshot();
    var own=await Dispatch(game,actor,wire,254,Mood(mood));var received=await Prefix(peerWire);
    if(own.Length!=3||received.Length!=(sees?2:0)||received.Any(f=>BitConverter.ToUInt16(f,1)!=2))throw new InvalidOperationException("Source mood peer "+name);
    if(saved){if(Revision()!=rev+1)throw new InvalidOperationException("Source peer commit "+name);commits++;}
    else if(raw!=Physical())throw new InvalidOperationException("Source mood repeat mutated "+name);
    peers.Add(new{Name=name,Move=move,Area=area,Body=Mood(mood),Own=own,Peer=received,Before=before,After=Snapshot(),Saved=saved});
}
await Peer("private-room-excluded","none",[],5,false);
await Peer("public-sender-private-viewer","sender",Area(0,622,196),6,false);
await Peer("known-public-viewer","viewer",Area(0,630,200),7,true);
await Peer("known-viewer-repeat","none",[],7,true,false);
await Peer("viewer-leaves","viewer",Area(1,450,234),8,false);
await Peer("viewer-rejoins","viewer",Area(0,630,200),0,true);
await Peer("sender-leaves","sender",Area(1,450,234),2,false);

await Dispatch(game,actor,wire,7,[]);
var relog=await Dispatch(game,actor,wire,4,[0,0]);
var relogActors=relog.Where(f=>f[0]==0&&BitConverter.ToUInt16(f,1)==2).ToArray();
if(relogActors.Length<2)throw new InvalidOperationException("Source relog mood actor views");
var final=Snapshot();
foreach(var (op,body) in new (ushort,byte[])[]{(1715,[]),(36,[38,0,0,0,1,194,1,234,0,5]),(35,[194,1,74,1,2,0,0]),(36,[38,0,0,0,2,44,1,250,0,5]),(16,[3,0,0,0,0]),(37,[])})await Dispatch(game,actor,wire,op,body);
if(actor.Phase!="Dungeon"||actor.DungeonId!=3)throw new InvalidOperationException("Source actual mood wrong phase");
var invalidPhaseBefore=Physical();
var dungeonFrames=await Dispatch(game,actor,wire,254,Mood(4));
if(dungeonFrames.Length!=0||invalidPhaseBefore!=Physical())throw new InvalidOperationException("Source wrong phase mood mutated");
File.WriteAllBytes(args[0],JsonSerializer.SerializeToUtf8Bytes(new{SourceCommit=source,RustCommit=rust,Initial=initial,Now=now,Steps=steps,Peers=peers,Commits=commits,RelogActors=relogActors,Final=final,DungeonFrames=dungeonFrames}));
Console.WriteLine($"CSHARP_TOWN_MOOD_PASS steps={steps.Count} peers={peers.Count} commits={commits} dungeon=1");
