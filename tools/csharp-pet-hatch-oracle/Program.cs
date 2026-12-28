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
const string owner="pet_hatch_owner";
if(store.Counts()!=(0,0)||!store.CreateAccount(owner,"economy-test-only"))throw new InvalidOperationException("Fresh source DB");
var roles=new[]{store.CreateCharacter(owner,"原蛋孵化",0,0,0)!,store.CreateCharacter(owner,"同账号独立蛋",0,1,0)!};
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
    await(Task)core.Invoke(host,[stream,session,"pet-hatch-source",op,body,null,null])!;
    using var capture=new MemoryStream(stream.ToArray(),writable:false);
    var frames=new List<byte[]>();while(capture.Position<capture.Length)frames.Add(await Wire.ReadServerFrameAsync(capture,CancellationToken.None));return frames.ToArray();
}
for(int i=0;i<roles.Length;i++){
    var current=store.SetLevel(owner,roles[i].Id,80)!;
    var state=JsonNode.Parse(current.StateJson)!.AsObject();
    state["tutorial_finished"]=true;state["accepted_quests"]=new JsonArray(3181);state["completed_quests"]=new JsonArray();state["gold"]=10000;
    state["inventory"]=new JsonArray();
    List<PetItem> pets=i==0?[
        new PetItem(0,63006,1001,"Alpha",5,100,75){ExpHundredths=37},
        new PetItem(1,63057,1002,"StartsTwenty",1,4,88),
        new PetItem(2,2681358,1003,"FamilyFix1"),
        new PetItem(3,2747354,1004,"FamilyFix2"),
        new PetItem(4,100330807,1005,"FamilyFix3"),
        new PetItem(5,100980071,1006,"FamilyFix4"),
        new PetItem(6,63157,1007,"Unresolved"),
        new PetItem(7,63003,1008,"Creature"),
        new PetItem(8,63007,1009,"FaultEgg"),
        new PetItem(1000,63001,1010,"Main",32,993,95),
        new PetItem(1027,63500,1011),
        new PetItem(216,24,5)
    ]:[new PetItem(0,63006,2001,"SiblingEgg")];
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
var initial=Snapshot();long now=DateTimeOffset.UtcNow.ToUnixTimeSeconds();
var game=new GameServer(config,store,log,new AuthPending());using var wire=new MemoryStream();var actor=Session(wire,null,true,"CharacterList");
var steps=new List<object>();var selections=new List<object>();int commits=0;
async Task Select(byte index){
    if(actor.Selected!=null)await Dispatch(game,actor,wire,7,[]);
    var frames=await Dispatch(game,actor,wire,4,[index,0]);
    if(!frames.Any(f=>f[0]==1&&BitConverter.ToUInt16(f,1)==4&&f[16]==1))throw new InvalidOperationException("Source select "+index);
    var detail=frames.Where(f=>f[0]==0&&(BitConverter.ToUInt16(f,1)==105||
        BitConverter.ToUInt16(f,1)==13&&f[16] is 3 or 7)).ToArray();
    if(!detail.Any(f=>BitConverter.ToUInt16(f,1)==105)||!detail.Any(f=>BitConverter.ToUInt16(f,1)==13&&f[16]==7))throw new InvalidOperationException("Missing pet selection packets "+index);
    selections.Add(new{Index=index,Frames=detail,After=Snapshot()});
}
byte[] Use(ushort slot,uint serial,uint code)=>[..BitConverter.GetBytes(slot),7,..BitConverter.GetBytes(serial),..BitConverter.GetBytes(code),..new byte[4]];
async Task Step(string name,ushort op,byte[] body,int count,bool saved=false,bool sqlFault=false){
    long rev=Revision();string raw=Physical();var before=Snapshot();
    if(sqlFault)Sql("CREATE TRIGGER pet_hatch_fault BEFORE UPDATE ON cn100_world FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='isolated rune move failure'");
    byte[][] frames;
    try{frames=await Dispatch(game,actor,wire,op,body);}finally{if(sqlFault)Sql("DROP TRIGGER pet_hatch_fault");}
    if(frames.Length!=count)throw new InvalidOperationException($"Source frame count {name}: {frames.Length} expected {count}; role={actor.Selected!.Slot} phase={actor.Phase}; frames={string.Join(",",frames.Select(f=>Convert.ToHexString(f.Take(24).ToArray())))}");
    if(saved){if(Revision()!=rev+1)throw new InvalidOperationException("Source commit "+name);commits++;}
    else if(Physical()!=raw)throw new InvalidOperationException("Rejected/readonly source mutated "+name);
    steps.Add(new{Name=name,Role=actor.Selected!.Slot,Opcode=op,Body=body,Frames=frames,Before=before,After=Snapshot(),Saved=saved,SqlFault=sqlFault});
}
await Select(0);
await Step("wrong-egg-code",44,Use(0,1001,63057),1);
await Step("wrong-container-position",44,Use(160,1001,63006),1);
await Step("missing-egg-code",44,Use(0,1001,0),1);
await Step("existing-creature-not-egg",44,Use(7,1008,63003),1);
await Step("unresolved-native-egg",44,Use(6,1007,63157),1);
await Step("unknown-code",44,Use(0,1001,4294967294u),1);
await Step("ordinary-original-slot-hatch",44,Use(0,1001,63006),5,true);
await Step("old-egg-code-retry",44,Use(0,1001,63006),1);
await Step("starting-level-and-experience-floor",44,Use(1,1002,63057),5,true);
await Step("source-resolved-egg-1",44,Use(2,1003,2681358),5,true);
await Step("source-resolved-egg-2",44,Use(3,1004,2747354),5,true);
await Step("source-resolved-egg-3",44,Use(4,1005,100330807),5,true);
await Step("source-resolved-egg-4",44,Use(5,1006,100980071),5,true);
await Step("sql-failure-original-egg",44,Use(8,1009,63007),1,sqlFault:true);
await Select(1);await Step("same-account-distinct-egg",44,Use(0,2001,63006),5,true);
await Select(0);await Select(1);
var final=Snapshot();
var forms=(Dictionary<uint,PetProgress.Form>)typeof(PetProgress).GetField("Forms",BindingFlags.Static|BindingFlags.NonPublic)!.GetValue(null)!;
var thresholds=(uint[])typeof(PetProgress).GetField("Thresholds",BindingFlags.Static|BindingFlags.NonPublic)!.GetValue(null)!;
var eggs=new SortedDictionary<uint,object?>();
foreach(var (id,form) in forms.Where(p=>p.Value.Egg)){
    var result=PetProgress.Hatch(new PetItem(0,id,1));
    eggs[id]=result==null?null:new{Output=result.Item,Start=result.Level};
}
if(eggs.Count!=568||eggs.Values.Count(v=>v!=null)!=553||thresholds.Length!=55)throw new InvalidOperationException("Native egg mapping changed");
var metadata=new{SourceCommit=source,Thresholds=thresholds,Eggs=eggs};
File.WriteAllBytes(args[0],JsonSerializer.SerializeToUtf8Bytes(new{SourceCommit=source,RustCommit=rust,Initial=initial,Now=now,Steps=steps,Selections=selections,Commits=commits,Final=final,Metadata=metadata}));
Console.WriteLine($"CSHARP_PET_HATCH_PASS steps={steps.Count} commits={commits} selections={selections.Count} eggs={eggs.Count} valid={eggs.Values.Count(v=>v!=null)}");
