using FreshRoot;
using MySqlConnector;
using System.Collections.Concurrent;
using System.Reflection;
using System.Text.Json;
using System.Text.Json.Nodes;
using System.Text.RegularExpressions;
if(args.Length==1&&args[0]=="--ordinary-rune-retune-source"){await OrdinaryRuneRetuneSource.Run();return;}
if(args.Length==1&&args[0]=="--ordinary-rune-reforge-source"){await OrdinaryRuneReforgeSource.Run();return;}
if(args.Length==2&&args[0]=="--ordinary-rune-reforge-native"){await OrdinaryRuneReforgeSource.Run(args[1]);return;}
if(args.Length==1&&args[0]=="--ordinary-rune-alternating-source"){await OrdinaryRuneAlternatingSource.Run();return;}
if(args.Length==2&&args[0]=="--ordinary-rune-alternating-native"){await OrdinaryRuneAlternatingSource.Run(args[1]);return;}
if(args.Length==1&&args[0]=="--ordinary-rune-retune-second-source"){await OrdinaryRuneRetuneSource.Run(secondTemplate:true);return;}
if(args.Length==2&&args[0]=="--ordinary-rune-retune-native"){await OrdinaryRuneRetuneSource.Run(args[1]);return;}
if(args.Length==2&&args[0]=="--ordinary-rune-retune-second-native"){await OrdinaryRuneRetuneSource.Run(args[1],secondTemplate:true);return;}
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
const string owner="rune_moves_owner";
if(store.Counts()!=(0,0)||!store.CreateAccount(owner,"economy-test-only"))throw new InvalidOperationException("Fresh source DB");
var roles=new[]{store.CreateCharacter(owner,"护石原实例",0,0,0)!,store.CreateCharacter(owner,"符文满背包",0,1,0)!,store.CreateCharacter(owner,"低等级",0,2,0)!,store.CreateCharacter(owner,"特殊装备",0,3,0)!};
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
    await(Task)core.Invoke(host,[stream,session,"rune-moves-source",op,body,null,null])!;
    using var capture=new MemoryStream(stream.ToArray(),writable:false);
    var frames=new List<byte[]>();while(capture.Position<capture.Length)frames.Add(await Wire.ReadServerFrameAsync(capture,CancellationToken.None));return frames.ToArray();
}
for(int i=0;i<roles.Length;i++){
    var current=store.SetLevel(owner,roles[i].Id,i==2?90:100)!;
    var state=JsonNode.Parse(current.StateJson)!.AsObject();
    state["tutorial_finished"]=true;state["accepted_quests"]=new JsonArray(3181);state["completed_quests"]=new JsonArray();
    state["gold"]=10000;state["grow_type"]=1;
    var bag=new List<CharStore.TalismanItem>();var worn=new List<CharStore.TalismanItem>();
    void Stone(int slot,uint item,params byte[] sockets)=>bag.Add(new(slot,item,sockets));
    void Rune(int slot,uint item)=>bag.Add(new(slot,item,[]));
    if(i==0){
      Stone(0,100400002,1,2,3);Stone(1,100400002,3,4,5);Stone(2,100400003,2,3,4);
      Stone(3,100400107,1,2,3);Stone(4,100400004,1,1,2);
      Rune(80,10605126);Rune(81,10605127);Rune(82,10605129);Rune(83,10605132);Rune(84,10324860);
    }else if(i==1){
      worn.Add(new(34,100400002,[1,2,3]));Rune(320,10605126);
      foreach(int slot in Enumerable.Range(80,240))Rune(slot,10605129);
    }else{Stone(0,100400002,1,2,3);}
    if(i==3)state["equipment"]=new JsonArray(new JsonArray(11,101010964));
    state["inventory"]=new JsonArray();
    state["talisman_inventory"]=JsonSerializer.SerializeToNode(bag);
    state["worn_talisman"]=JsonSerializer.SerializeToNode(worn);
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
var initial=Snapshot();long now=DateTimeOffset.UtcNow.ToUnixTimeSeconds();
var game=new GameServer(config,store,log,new AuthPending());using var wire=new MemoryStream();var actor=Session(wire,null,true,"CharacterList");
var steps=new List<object>();var selections=new List<object>();int commits=0;
async Task Select(byte index){
    if(actor.Selected!=null)await Dispatch(game,actor,wire,7,[]);
    var frames=await Dispatch(game,actor,wire,4,[index,0]);
    if(!frames.Any(f=>f[0]==1&&BitConverter.ToUInt16(f,1)==4&&f[16]==1))throw new InvalidOperationException("Source select "+index);
    var detail=frames.Where(f=>f[0]==0&&(BitConverter.ToUInt16(f,1)==13&&f[16]==46||
        BitConverter.ToUInt16(f,1)==14&&f.Length==172&&f[16]==3&&BitConverter.ToUInt16(f,19) is >=34 and <=36)).ToArray();
    if(detail.Length!=1+CharStore.GetWornTalismans(actor.Selected!).Count)throw new InvalidOperationException("Source stone selection packets "+index+" count "+detail.Length);
    selections.Add(new{Index=index,Frames=detail,After=Snapshot()});
}
byte[] Move(byte from,ushort slot,uint first,byte to,ushort target,uint second=0,uint count=1)=>[from,..BitConverter.GetBytes(slot),..BitConverter.GetBytes(first),..BitConverter.GetBytes(count),to,..BitConverter.GetBytes(target),..BitConverter.GetBytes(second),..new byte[10]];
byte[] Socket(ushort socket,ushort bag,uint item)=>[..BitConverter.GetBytes(socket),..BitConverter.GetBytes(bag),..BitConverter.GetBytes(item)];
async Task Step(string name,ushort op,byte[] body,int count,bool saved=false,bool sqlFault=false){
    long rev=Revision();string raw=Physical();var before=Snapshot();
    if(sqlFault)Sql("CREATE TRIGGER rune_moves_fault BEFORE UPDATE ON cn100_world FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='isolated rune move failure'");
    byte[][] frames;
    try{frames=await Dispatch(game,actor,wire,op,body);}finally{if(sqlFault)Sql("DROP TRIGGER rune_moves_fault");}
    if(frames.Length!=count)throw new InvalidOperationException($"Source frame count {name}: {frames.Length} expected {count}; branch={CharStore.GetGrowType(actor.Selected!)} role={actor.Selected!.Job}/{actor.Selected.Level}; frames={string.Join(",",frames.Select(f=>Convert.ToHexString(f.Take(24).ToArray())))}");
    if(saved){if(Revision()!=rev+1)throw new InvalidOperationException("Source commit "+name);commits++;}
    else if(Physical()!=raw)throw new InvalidOperationException("Rejected/readonly source mutated "+name);
    steps.Add(new{Name=name,Role=actor.Selected!.Slot,Opcode=op,Body=body,Frames=frames,Before=before,After=Snapshot(),Saved=saved,SqlFault=sqlFault});
}
await Select(0);
await Step("invalid-rune-request-length",1651,[],1);
await Step("empty-socket-remove",1652,BitConverter.GetBytes((ushort)328),1);
await Step("multi-copy-move-denied",19,Move(46,0,100400002,46,1,100400002,count:2),1);
await Step("same-item-distinct-sockets",19,Move(46,0,100400002,46,1,100400002,count:0),2,true);
await Step("auto-wear-original-copy",19,Move(46,0,100400002,3,ushort.MaxValue),3,true);
await Step("same-skill-stone-denied",19,Move(46,1,100400002,3,35),1);
await Step("wear-distinct-skill-list17",19,Move(46,2,100400003,17,35),3,true);
await Step("wrong-job-stone",19,Move(46,3,100400107,3,36),1);
await Step("invalid-socket-color-set",19,Move(46,4,100400004,3,36),1);
await Step("invalid-bag-family",19,Move(46,3,100400107,46,100),1);
await Step("wrong-job-rune",1651,Socket(320,84,10324860),1);
await Step("rune-first-socket",1651,Socket(320,80,10605126),3,true);
await Step("duplicate-organization-skill",1651,Socket(321,81,10605127),1);
await Step("rune-second-camp",1651,Socket(321,82,10605129),3,true);
await Step("move-rune-between-sockets",19,Move(46,321,10605129,46,322),3,true);
await Step("remove-rune-to-first-free",1652,BitConverter.GetBytes((ushort)322),3,true);
await Step("swap-same-skill-own-copy",19,Move(46,1,100400002,3,34,100400002),3,true);
await Step("takeoff-returns-runes",19,Move(3,34,100400002,46,ushort.MaxValue),3,true);
await Step("rune-without-parent",1651,Socket(320,81,10605127),1);
await Step("same-slot-denied",19,Move(46,1,100400002,46,1,100400002),1);
await Step("stale-source-item",19,Move(46,1,100400003,46,5),1);
await Step("sql-fault-remains-original",19,Move(46,1,100400002,46,5),1,sqlFault:true);
await Select(1);await Step("full-rune-bag-no-takeoff",19,Move(3,34,100400002,46,ushort.MaxValue),1);
await Select(2);await Step("level-too-low",19,Move(46,0,100400002,3,34),1);
await Select(3);await Step("rarity-five-equipped",19,Move(46,0,100400002,3,34),1);
await Select(0);await Select(1);
var final=Snapshot();
using var runeResource=typeof(RuneBook).Assembly.GetManifestResourceStream("FreshRoot.rune-book.json.gz")!;
using var runeStream=new System.IO.Compression.GZipStream(runeResource,System.IO.Compression.CompressionMode.Decompress);
var sourceRows=JsonNode.Parse(runeStream)!["Items"]!.Deserialize<int[][]>()!;
var catalog=sourceRows.OrderBy(r=>r[0]).Select(r=>{
    var entry=RuneBook.Find(r[0])??throw new InvalidOperationException("Missing RuneBook entry");
    if(entry.Item!=r[0]||entry.Family!=r[1]||entry.Rarity!=r[2]||entry.Job!=r[3]||entry.Grow!=r[4]||entry.Skill!=r[5]||entry.Level!=r[6]||entry.Camp!=r[7])throw new InvalidOperationException("RuneBook metadata changed");
    return r;
}).ToArray();
using var gearResource=typeof(EquipmentMetadata).Assembly.GetManifestResourceStream("FreshRoot.equipment-meta.json.gz")!;
using var gearStream=new System.IO.Compression.GZipStream(gearResource,System.IO.Compression.CompressionMode.Decompress);
var gear=JsonSerializer.Deserialize<Dictionary<int,int[]>>(gearStream)!;
var rarity5=gear.Keys.Concat(ModCatalog.Data.Kinds.Keys.Select(x=>checked((int)x))).Distinct().Where(id=>EquipmentMetadata.Rarity(id)==5).Order().ToArray();
File.WriteAllBytes(args[0],JsonSerializer.SerializeToUtf8Bytes(new{SourceCommit=source,RustCommit=rust,Initial=initial,Now=now,Steps=steps,Selections=selections,Commits=commits,Final=final,Entries=catalog,Rarity5=rarity5}));
Console.WriteLine($"CSHARP_RUNE_MOVES_PASS steps={steps.Count} commits={commits} selections={selections.Count} entries={catalog.Length}");
