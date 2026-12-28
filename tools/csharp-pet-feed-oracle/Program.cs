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
var dbUser=Environment.GetEnvironmentVariable("CN100_DB_USER")??throw new InvalidOperationException("Temporary database identity required");
if(!Regex.IsMatch(dbUser,"^audit_[a-f0-9]{12}$")||options.Server!="127.0.0.1"||options.Port!=33360||options.UserID!=dbUser||
    !Regex.IsMatch(options.Database,"^dnf100_game_source_[0-9]+$"))throw new InvalidOperationException("Dedicated source DB");
var dir=Path.GetDirectoryName(Path.GetFullPath(args[0]))!;Directory.CreateDirectory(dir);
var config=new AppConfig();CharStore.InitializeMySql(config);
var log=new FileLog(Path.Combine(dir,"source-log"));
var store=new CharStore(config,log,Path.Combine(dir,"source-world"));
var owner=Environment.GetEnvironmentVariable("PET_FEED_TEST_OWNER")??throw new InvalidOperationException("Temporary game identity required");
var gamePassword=Environment.GetEnvironmentVariable("PET_FEED_TEST_PASSWORD")??throw new InvalidOperationException("Temporary game credential required");
if(!Regex.IsMatch(owner,"^feed_[a-f0-9]{12}$")||!Regex.IsMatch(gamePassword,"^[a-f0-9]{48}$")||store.Counts()!=(0,0)||!store.CreateAccount(owner,gamePassword))throw new InvalidOperationException("Fresh source DB or temporary credential rejected");
var roles=new[]{store.CreateCharacter(owner,"宠物栏食品",0,0,0)!,store.CreateCharacter(owner,"主包食品",0,1,0)!,store.CreateCharacter(owner,"喂食事务故障",0,2,0)!,store.CreateCharacter(owner,"无主宠角色",0,3,0)!,store.CreateCharacter(owner,"普通副本喂食",0,4,0)!};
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
    await(Task)core.Invoke(host,[stream,session,"pet-feed-source",op,body,null,null])!;
    using var capture=new MemoryStream(stream.ToArray(),writable:false);
    var frames=new List<byte[]>();while(capture.Position<capture.Length)frames.Add(await Wire.ReadServerFrameAsync(capture,CancellationToken.None));return frames.ToArray();
}
for(int i=0;i<roles.Length;i++){
    var current=store.SetLevel(owner,roles[i].Id,i==4?17:80)!;
    var state=JsonNode.Parse(current.StateJson)!.AsObject();
    state["tutorial_finished"]=true;state["accepted_quests"]=i==4?new JsonArray():new JsonArray(3181);state["completed_quests"]=new JsonArray();state["gold"]=10000;
    var inv=new JsonArray();
    if(i==0){inv.Add(new JsonArray(65,24,2));state["pet_supply_until"]=new JsonObject{["25"]=DateTimeOffset.UtcNow.ToUnixTimeMilliseconds()+60000};}
    if(i==1){inv.Add(new JsonArray(65,24,1));inv.Add(new JsonArray(66,24,2));state["inventory_locks"]=new JsonObject{["66"]=true};}
    if(i==4)inv.Add(new JsonArray(65,24,2));
    state["inventory"]=inv;
    List<PetItem> pets;
    if(i==0)pets=[new PetItem(1000,63001,1101,"Main",32,993,20,10006119,1){ExpHundredths=37},
        new PetItem(0,63003,1102,"Other",15,171,91),new PetItem(1027,63500,1103),new PetItem(216,24,2)];
    else if(i==1)pets=[new PetItem(1000,63001,2101,"Cap",32,993,85),new PetItem(216,24,2)];
    else if(i==2)pets=[new PetItem(1000,63001,3101,"Fault",32,993,30),new PetItem(216,24,1)];
    else if(i==3)pets=[new PetItem(0,63003,4101,"BagOnly",15,171,55),new PetItem(216,24,1)];
    else pets=[new PetItem(1000,63003,5101,"Dungeon",15,171,40),new PetItem(216,24,1)];
    state["pet_inventory"]=JsonSerializer.SerializeToNode(pets);
    if(commit.Invoke(store,[store.FindCharacter(current.Id)!,state.ToJsonString()])==null)throw new InvalidOperationException("Source seed "+i);
}
var warmGame=new GameServer(config,store,log,new AuthPending());
using(var warmWire=new MemoryStream()){
    var warm=Session(warmWire,null,true,"CharacterList");
    for(byte i=0;i<roles.Length;i++){
        var frames=await Dispatch(warmGame,warm,warmWire,4,[i,0]);
        if(!frames.Any(f=>f[0]==1&&BitConverter.ToUInt16(f,1)==4&&f[16]==1))throw new InvalidOperationException("Source warm C4 "+i);
        await Dispatch(warmGame,warm,warmWire,7,[]);
    }
}
var initial=Snapshot();long now=DateTimeOffset.UtcNow.ToUnixTimeMilliseconds();
var game=new GameServer(config,store,log,new AuthPending());using var wire=new MemoryStream();var actor=Session(wire,null,true,"CharacterList");
var steps=new List<object>();var selections=new List<object>();int commits=0;
async Task Select(byte index){
    if(actor.Selected!=null)await Dispatch(game,actor,wire,7,[]);
    long selectedNow=DateTimeOffset.UtcNow.ToUnixTimeMilliseconds();
    var frames=await Dispatch(game,actor,wire,4,[index,0]);
    if(!frames.Any(f=>f[0]==1&&BitConverter.ToUInt16(f,1)==4&&f[16]==1))throw new InvalidOperationException("Source select "+index);
    var detail=frames.Where(f=>f[0]==0&&(BitConverter.ToUInt16(f,1)==105||
        BitConverter.ToUInt16(f,1)==13&&f[16] is 3 or 7)).ToArray();
    if(!detail.Any(f=>BitConverter.ToUInt16(f,1)==105)||!detail.Any(f=>BitConverter.ToUInt16(f,1)==13&&f[16]==7))throw new InvalidOperationException("Missing pet selection packets "+index);
    selections.Add(new{Index=index,Frames=detail,After=Snapshot(),Now=selectedNow});
}
byte[] Use(ushort slot,byte list,uint instance,uint code)=>[..BitConverter.GetBytes(slot),list,..BitConverter.GetBytes(instance),..BitConverter.GetBytes(code),..new byte[4]];
async Task Step(string name,byte[] body,int count,bool saved=false,bool sqlFault=false,bool dungeon=false){
    long rev=Revision();string raw=Physical();var before=Snapshot();
    if(sqlFault)Sql("CREATE TRIGGER pet_feed_fault BEFORE UPDATE ON cn100_world FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='isolated pet feeding failure'");
    byte[][] frames;long start=DateTimeOffset.UtcNow.ToUnixTimeMilliseconds();
    try{frames=await Dispatch(game,actor,wire,44,body);}finally{if(sqlFault)Sql("DROP TRIGGER pet_feed_fault");}
    long end=DateTimeOffset.UtcNow.ToUnixTimeMilliseconds();long? deadline=null;
    if(frames.Length!=count)throw new InvalidOperationException($"Source frame count {name}: {frames.Length} expected {count}; role={actor.Selected!.Slot} phase={actor.Phase}; frames={string.Join(",",frames.Select(f=>Convert.ToHexString(f.Take(24).ToArray())))}");
    if(dungeon&&actor.Phase!="Dungeon")throw new InvalidOperationException("No real source Dungeon phase");
    if(saved){
        if(Revision()!=rev+1)throw new InvalidOperationException("Source commit "+name);
        deadline=JsonNode.Parse(actor.Selected!.StateJson)!["pet_supply_until"]!["24"]!.GetValue<long>();
        if(deadline<start+10000||deadline>end+10000)throw new InvalidOperationException("Source cooldown window "+name);
        commits++;
    }else if(Physical()!=raw)throw new InvalidOperationException("Rejected/readonly source mutated "+name);
    steps.Add(new{Name=name,Role=actor.Selected!.Slot,Opcode=44,Body=body,Frames=frames,Before=before,After=Snapshot(),Saved=saved,SqlFault=sqlFault,Now=start,AfterTime=end,Deadline=deadline,Dungeon=dungeon});
}
var rosterBody=Use(216,7,1,24);string rosterRaw=Physical();
var rosterFrames=await Dispatch(game,actor,wire,44,rosterBody);
if(rosterFrames.Length!=1||Physical()!=rosterRaw||actor.Selected!=null)throw new InvalidOperationException("Source roster pet-food rejection changed state");
var rosterDenied=new{Body=rosterBody,Frames=rosterFrames};
await Select(0);
await Step("invalid-code",Use(216,7,2,25),1);
await Step("missing-food",Use(217,7,1,24),1);
await Step("town-pet-bag-feed",Use(216,7,2,24),6,true);
await Step("town-cross-view-cooldown",Use(65,0,2,24),1);
await Select(1);
await Step("locked-main-food-source",Use(66,0,2,24),1);
await Step("town-main-food-zero-code-cap",Use(65,0,1,0),7,true);
await Step("town-full-pet",Use(216,7,2,24),1);
await Select(2);await Step("sql-save-failure-no-food-or-satiety-change",Use(216,7,1,24),1,sqlFault:true);
await Select(3);await Step("no-equipped-pet",Use(216,7,1,24),1);
await Select(0);await Step("cooldown-persists-after-relog",Use(65,0,2,24),1);
await Select(1);await Step("full-persists-after-relog",Use(216,7,2,24),1);
await Select(4);

// Reuse the already verified ordinary dungeon-3 route through the actual
// movement, entry, and room-load handlers. No fabricated Dungeon phase.
var setup=new List<object>();var beforeDungeon=Snapshot();
var full=typeof(GameServer).GetMethod("DispatchAsync",Private)!;
async Task DungeonCommand(ushort op,byte[] body){
    wire.SetLength(0);wire.Position=0;long start=DateTimeOffset.UtcNow.ToUnixTimeMilliseconds();
    await(Task)full.Invoke(game,[wire,actor,"pet-feed-ordinary-dungeon",op,body])!;
    using var capture=new MemoryStream(wire.ToArray(),writable:false);
    var frames=new List<byte[]>();while(capture.Position<capture.Length)frames.Add(await Wire.ReadServerFrameAsync(capture,CancellationToken.None));
    if(op==16&&!frames.Any(f=>f[0]==1&&BitConverter.ToUInt16(f,1)==16&&f[16]==1))
        throw new InvalidOperationException($"Source ordinary dungeon C16 rejected: {actor.Phase}/{actor.Town}/{actor.Area}");
    setup.Add(new{Opcode=op,Body=body,Frames=frames,Now=start});
}
await DungeonCommand(1715,[]);
await DungeonCommand(36,[38,0,0,0,1,194,1,234,0,5]);
await DungeonCommand(35,[194,1,74,1,2,0,0]);
await DungeonCommand(36,[38,0,0,0,2,44,1,250,0,5]);
await DungeonCommand(16,[3,0,0,0,0]);await DungeonCommand(37,[]);
if(actor.Phase!="Dungeon"||actor.DungeonId!=3)throw new InvalidOperationException($"Source ordinary dungeon not active: {actor.Phase}/{actor.DungeonId}");
var dungeonSetup=new{Before=beforeDungeon,Commands=setup,After=Snapshot()};
await Step("dungeon-pet-bag-feed",Use(216,7,1,24),6,true,dungeon:true);
await Step("dungeon-cross-view-cooldown",Use(65,0,2,24),1,dungeon:true);
long due=JsonNode.Parse(actor.Selected!.StateJson)!["pet_supply_until"]!["24"]!.GetValue<long>();
await Task.Delay((int)Math.Clamp(due-DateTimeOffset.UtcNow.ToUnixTimeMilliseconds()+50,1,10050));
await Step("dungeon-main-feed-after-cooldown",Use(65,0,2,24),7,true,dungeon:true);
var final=Snapshot();
File.WriteAllBytes(args[0],JsonSerializer.SerializeToUtf8Bytes(new{SourceCommit=source,RustCommit=rust,Initial=initial,Now=now,Steps=steps,Selections=selections,Commits=commits,Final=final,DungeonSetup=dungeonSetup,RosterDenied=rosterDenied}));
Console.WriteLine($"CSHARP_PET_FEED_PASS steps={steps.Count} commits={commits} selections={selections.Count} dungeon=3 roster=1");
