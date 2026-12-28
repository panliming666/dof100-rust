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
const string owner="pet_moves_owner";
if(store.Counts()!=(0,0)||!store.CreateAccount(owner,"economy-test-only"))throw new InvalidOperationException("Fresh source DB");
var roles=new[]{store.CreateCharacter(owner,"宠物原实例",0,0,0)!,store.CreateCharacter(owner,"未开幻化栏",0,1,0)!};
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
    await(Task)core.Invoke(host,[stream,session,"pet-moves-source",op,body,null,null])!;
    using var capture=new MemoryStream(stream.ToArray(),writable:false);
    var frames=new List<byte[]>();while(capture.Position<capture.Length)frames.Add(await Wire.ReadServerFrameAsync(capture,CancellationToken.None));return frames.ToArray();
}
for(int i=0;i<roles.Length;i++){
    var current=store.SetLevel(owner,roles[i].Id,80)!;
    var state=JsonNode.Parse(current.StateJson)!.AsObject();
    state["tutorial_finished"]=true;state["accepted_quests"]=new JsonArray(3181);state["completed_quests"]=new JsonArray();state["gold"]=10000;
    state["inventory"]=new JsonArray();
    List<PetItem> pets;
    if(i==0){
      state["accepted_quests"]=new JsonArray(3181,2102);
      state["pet_quest_serial"]=new JsonObject{["2102"]=1001};
      state["ex_equip_slot_stat"]=32;
      pets=[
        new PetItem(0,63001,1002,"Beta",32,1011,55,10006119,1){ExpHundredths=37},
        new PetItem(1,63001,1003,"Gamma",33,1073,75),
        new PetItem(2,63006,1004,"Egg"),
        new PetItem(3,63003,1005,"SkinNew",20,350,90),
        new PetItem(1000,63001,1001,"Alpha",32,993,80),
        new PetItem(1001,63008,1006,"SkinOld",15,171,100),
        new PetItem(1027,63500,1007),
        new PetItem(160,63501,1008),
        new PetItem(216,24,5)
      ];
      state["jade_inventory"]=JsonSerializer.SerializeToNode(new[]{new JadeItem(3,400410000,MiangCatalog.Current.CreateOddRaw(400410000,15,new Random(123)))});
      state[SkillSwitchCN.Key]=JsonSerializer.SerializeToNode(new SkillSwitchCN.Loadout(0,[new SkillSwitchCN.Part(26,7,0,63001,1002)]));
    }else{
      state["ex_equip_slot_stat"]=0;
      pets=[new PetItem(0,63008,2001,"Solo",15,171,90)];
    }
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
        BitConverter.ToUInt16(f,1)==13&&f[16] is 3 or 7 or 47)).ToArray();
    if(!detail.Any(f=>BitConverter.ToUInt16(f,1)==105)||!detail.Any(f=>BitConverter.ToUInt16(f,1)==13&&f[16]==7))throw new InvalidOperationException("Missing pet selection packets "+index);
    selections.Add(new{Index=index,Frames=detail,After=Snapshot()});
}
byte[] Move(byte from,ushort slot,uint first,byte to,ushort target,uint second=0,uint count=1)=>[from,..BitConverter.GetBytes(slot),..BitConverter.GetBytes(first),..BitConverter.GetBytes(count),to,..BitConverter.GetBytes(target),..BitConverter.GetBytes(second),..new byte[10]];
async Task Step(string name,ushort op,byte[] body,int count,bool saved=false,bool sqlFault=false){
    long rev=Revision();string raw=Physical();var before=Snapshot();
    if(sqlFault)Sql("CREATE TRIGGER pet_moves_fault BEFORE UPDATE ON cn100_world FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='isolated rune move failure'");
    byte[][] frames;
    try{frames=await Dispatch(game,actor,wire,op,body);}finally{if(sqlFault)Sql("DROP TRIGGER pet_moves_fault");}
    if(frames.Length!=count)throw new InvalidOperationException($"Source frame count {name}: {frames.Length} expected {count}; role={actor.Selected!.Slot} phase={actor.Phase}; frames={string.Join(",",frames.Select(f=>Convert.ToHexString(f.Take(24).ToArray())))}");
    if(saved){if(Revision()!=rev+1)throw new InvalidOperationException("Source commit "+name);commits++;}
    else if(Physical()!=raw)throw new InvalidOperationException("Rejected/readonly source mutated "+name);
    steps.Add(new{Name=name,Role=actor.Selected!.Slot,Opcode=op,Body=body,Frames=frames,Before=before,After=Snapshot(),Saved=saved,SqlFault=sqlFault});
}
await Select(0);
await Step("egg-main-denied",19,Move(7,2,63006,3,26,63001),1);
await Step("egg-skin-denied",19,Move(7,2,63006,3,33,63008),1);
await Step("multi-copy-move-denied",19,Move(7,0,63001,7,1,63001,count:2),1);
await Step("stale-source-code",19,Move(7,0,63003,7,1,63001),1);
await Step("empty-empty-denied",19,Move(7,7,0,7,8,0),1);
await Step("same-template-different-serial-swap",19,Move(7,0,63001,7,1,63001,count:0),8,true);
await Step("registered-copy-auto-main",19,Move(7,1,63001,3,ushort.MaxValue),10,true);
await Step("skin-swap-preserve-old-form",19,Move(7,3,63003,3,33,63008),10,true);
await Step("main-off-first-free",19,Move(3,26,63001,7,ushort.MaxValue),10,true);
await Step("reverse-empty-main-slot",19,Move(3,26,0,7,4,63001),10,true);
await Step("egg-original-instance-bag-only",19,Move(7,2,63006,7,5),8,true);
await Step("same-slot-denied",19,Move(7,0,63001,7,0,63001),1);
await Step("stale-target-code",19,Move(7,0,63001,7,1,63003),1);
await Step("sql-fault-no-copy-move",19,Move(7,0,63001,7,6),1,sqlFault:true);
await Select(1);
await Step("locked-skin-slot-denied",19,Move(7,0,63008,3,33),1);
await Step("main-equip-explicit",19,Move(7,0,63008,3,26),10,true);
await Select(0);await Select(1);
var final=Snapshot();
var forms=(Dictionary<uint,PetProgress.Form>)typeof(PetProgress).GetField("Forms",BindingFlags.Static|BindingFlags.NonPublic)!.GetValue(null)!;
var known=forms.OrderBy(p=>p.Key).ToDictionary(p=>p.Key,p=>p.Value.Egg);
if(known.Count!=1999||known.Values.Count(v=>v)!=568)throw new InvalidOperationException("Native pet catalogue has different scope");
var jades=MiangCatalog.Current.Data.OddDefinitions.Keys.Where(id=>MiangCatalog.Current.IsOdd(id)).Order().ToArray();
if(jades.Length!=26)throw new InvalidOperationException("Source jade catalogue changed");
File.WriteAllBytes(args[0],JsonSerializer.SerializeToUtf8Bytes(new{SourceCommit=source,RustCommit=rust,Initial=initial,Now=now,Steps=steps,Selections=selections,Commits=commits,Final=final,Pets=known,Jades=jades}));
Console.WriteLine($"CSHARP_PET_MOVES_PASS steps={steps.Count} commits={commits} selections={selections.Count} pets={known.Count}");
