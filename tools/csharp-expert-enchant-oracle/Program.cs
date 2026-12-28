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
const string owner="expert_enchant_owner";
if(store.Counts()!=(0,0)||!store.CreateAccount(owner,"economy-test-only"))throw new InvalidOperationException("Fresh source DB");
var roles=new[]{store.CreateCharacter(owner,"附魔原装备",0,0,0)!,store.CreateCharacter(owner,"等级不足",0,1,0)!,store.CreateCharacter(owner,"机器耗尽",0,2,0)!,store.CreateCharacter(owner,"其他职业",0,3,0)!,store.CreateCharacter(owner,"初级附魔",0,4,0)!,store.CreateCharacter(owner,"材料不足",0,5,0)!};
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
    await(Task)core.Invoke(host,[stream,session,"expert-enchant-source",op,body,null,null])!;
    using var capture=new MemoryStream(stream.ToArray(),writable:false);
    var frames=new List<byte[]>();while(capture.Position<capture.Length)frames.Add(await Wire.ReadServerFrameAsync(capture,CancellationToken.None));return frames.ToArray();
}
var professions=new[]{1,1,1,2,1,1};
var withSkills=typeof(CharStore).GetMethod("WithSkillsAndSpSpent",BindingFlags.Static|BindingFlags.NonPublic)!;
for(int i=0;i<roles.Length;i++){
    var current=store.SetLevel(owner,roles[i].Id,i==4?30:80)!;
    var state=JsonNode.Parse(current.StateJson)!.AsObject();
    state["tutorial_finished"]=true;state["accepted_quests"]=new JsonArray(3181);state["completed_quests"]=new JsonArray();state["gold"]=10000;
    int rank=i==4?1:i==1?9:11,exp=i==4?0:i==1?811:1195;
    var recipes=i==4?new[]{10015129}:new[]{10015129,10015132};
    if(i==3)recipes=[2600149];
    state["expert_job"]=new JsonObject{["id"]=professions[i],["exp"]=exp,["level"]=rank,["durability"]=i==2||i==3?0:700,["machine_level"]=professions[i]==1?rank:0,["giveups"]=0,["recipes"]=JsonSerializer.SerializeToNode(recipes)};
    if(i==4){state["accepted_quests"]=new JsonArray(3181,11009);state["completed_quests"]=new JsonArray(2702,11007,11019,3145);}
    var inv=new JsonArray();
    void Add(int slot,long item,long count)=>inv.Add(new JsonArray(slot,item,count));
    Add(9,101011020,1);
    if(i==0)Add(368,3262,30);
    else foreach(var e in CharStore.GetInventory(current).Where(e=>e.Slot is >=363 and <=374))Add(e.Slot,e.ItemId,e.Count);
    if(i==4){Add(234,3624,1);Add(233,3227,10);Add(121,3166,40);}
    else{Add(234,3600,2);Add(233,3227,i==5?1:100);Add(121,3167,100);}
    if(i==0){
      Add(10,101030784,1);Add(11,101011020,1);Add(235,3602,1);Add(236,3600,1);
      state["inventory_locks"]=new JsonObject{["11"]=true,["236"]=true};
      state["equipment_craft"]=new JsonObject{["9"]=JsonSerializer.SerializeToNode(new CharStore.CraftState(101011020,Type:1,Value:3,Upgrade:7,Quality:90,EnchantCard:3624,EnchantStage:1,Forge:3))};
    }
    state["inventory"]=inv;
    var skillset=CharStore.GetSkills(current);ExpertJobs.LearnSkill(current,ExpertJobs.Paths.Single(p=>p.Id==professions[i]),skillset);
    string seeded=(string)withSkills.Invoke(null,[state.ToJsonString(),skillset,CharStore.GetSpSpent(current)])!;
    if(commit.Invoke(store,[store.FindCharacter(current.Id)!,seeded])==null)throw new InvalidOperationException("Source seed "+i);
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
    var detail=frames.Where(f=>f[0]==0&&(BitConverter.ToUInt16(f,1)==205||BitConverter.ToUInt16(f,1)==13&&f.Length>172&&f[16]==0)).ToArray();
    if(detail.Length!=2)throw new InvalidOperationException("Source profession selection packets "+index+" count "+detail.Length);
    selections.Add(new{Index=index,Frames=detail,After=Snapshot()});
}
byte[] Enchant(int recipe,ushort a,ushort b,ushort? id=null)=>[..BitConverter.GetBytes(id??(ushort)actor.Selected!.Id),..BitConverter.GetBytes(recipe),2,0,..BitConverter.GetBytes(a),0,..BitConverter.GetBytes(b)];
string _storeInfo(CharRow current)=>JsonSerializer.Serialize(new{
    current.Id,current.Level, Job=ExpertJobs.Current(current), State=ExpertJobs.State(current),
    Inventory=CharStore.GetInventory(current).Select(i=>new{i.Slot,i.ItemId,i.Count}),
    Craft=CharStore.GetCraftState(current),
    CardAllowed=CharStore.AllowedBagPosition(current,3600,234),
    TargetSlot=EquipmentMetadata.WornSlot(101011020),TargetAllowed=WeaponCraftCN.AllowEnchant(101011020),
    Locks=JsonNode.Parse(current.StateJson)!["inventory_locks"],
    Gold=CharStore.GetGold(current)
});
async Task Step(string name,byte[] body,int count,bool saved=false,bool sqlFault=false,bool random=false){
    long rev=Revision();string raw=Physical();var before=Snapshot();
    if(sqlFault)Sql("CREATE TRIGGER expert_enchant_fault BEFORE UPDATE ON cn100_world FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='isolated expert enchant failure'");
    byte[][] frames;
    try{frames=await Dispatch(game,actor,wire,593,body);}finally{if(sqlFault)Sql("DROP TRIGGER expert_enchant_fault");}
    if(frames.Length!=count){
        var current=actor.Selected!;
        Console.Error.WriteLine($"Unexpected source frame {_storeInfo(current)}");
        throw new InvalidOperationException($"Source frame count {name}: {frames.Length} expected {count}");
    }
    if(saved){if(Revision()!=rev+1)throw new InvalidOperationException("Source commit "+name);commits++;}
    else if(Physical()!=raw)throw new InvalidOperationException("Rejected/readonly source mutated "+name);
    if(random){int gain=JsonNode.Parse(actor.Selected!.StateJson)!["expert_job"]!["exp"]!.GetValue<int>();if(gain is <3 or >6)throw new InvalidOperationException("Source random enchant gain "+gain);}
    steps.Add(new{Name=name,Role=actor.Selected!.Slot,Opcode=593,Body=body,Frames=frames,Before=before,After=Snapshot(),Saved=saved,SqlFault=sqlFault,Random=random});
}
await Select(0);
await Step("invalid-length",[],1);
await Step("wrong-character",Enchant(10015132,234,9,ushort.MaxValue),1);
var fixedField=Enchant(10015132,234,9);fixedField[6]=1;
await Step("wrong-action",fixedField,1);
await Step("same-slot",Enchant(10015132,234,234),1);
await Step("wrong-recipe",Enchant(10015129,234,9),1);
await Step("wrong-part",Enchant(10015132,235,9),1);
await Step("forbidden-equipment",Enchant(10015132,234,10),1);
await Step("locked-equipment",Enchant(10015132,234,11),1);
await Step("locked-card",Enchant(10015132,236,9),1);
await Step("apply-existing-equipment-reversed",Enchant(10015132,9,234),8,true);
await Step("sql-failure",Enchant(10015132,234,9),1,sqlFault:true);
await Select(1);await Step("below-guaranteed",Enchant(10015132,234,9),1);
await Select(2);await Step("no-uses",Enchant(10015132,234,9),1);
await Select(3);await Step("wrong-profession",Enchant(10015132,234,9),1);
await Select(4);await Step("beginner-enchant-random-exp",Enchant(10015129,234,9),8,true,random:true);
await Select(5);await Step("insufficient-material-no-card-debit",Enchant(10015132,234,9),1);
await Select(0);await Select(4);
var final=Snapshot();
using var compressed=typeof(EquipmentMetadata).Assembly.GetManifestResourceStream("FreshRoot.wear-sale.json.gz")!;
using var uncompressed=new System.IO.Compression.GZipStream(compressed,System.IO.Compression.CompressionMode.Decompress);
var targets=JsonSerializer.Deserialize<Dictionary<long,int[]>>(uncompressed)!;
using var bytes=new MemoryStream();using var writer=new BinaryWriter(bytes);
int targetCount=0;
foreach(var id in targets.Keys.Order()){
   int part=EquipmentMetadata.WornSlot(id);
   if(part is <11 or >23)continue;
   writer.Write((uint)id);writer.Write((byte)part);writer.Write((byte)(WeaponCraftCN.AllowEnchant(id)?1:0));targetCount++;
}
writer.Flush();
string targetHash=Convert.ToHexString(System.Security.Cryptography.SHA256.HashData(bytes.ToArray()));
var metadata=new { SourceCommit=source, Formulas=EnchantCards.Formulas, Cards=EnchantCards.Items, Experience=EnchantCards.Experience.Select(e=>new[]{e.From,e.To})};
File.WriteAllBytes(args[0],JsonSerializer.SerializeToUtf8Bytes(new{SourceCommit=source,RustCommit=rust,Initial=initial,Now=now,Steps=steps,Selections=selections,Commits=commits,Final=final,Metadata=metadata,TargetCount=targetCount,TargetHash=targetHash}));
Console.WriteLine($"CSHARP_EXPERT_ENCHANT_PASS steps={steps.Count} commits={commits} selections={selections.Count} targets={targetCount}");
