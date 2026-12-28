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
var owner=Environment.GetEnvironmentVariable("REINFORCE_TEST_OWNER")??throw new InvalidOperationException("Temporary game identity required");
var gamePassword=Environment.GetEnvironmentVariable("REINFORCE_TEST_PASSWORD")??throw new InvalidOperationException("Temporary game credential required");
if(!Regex.IsMatch(owner,"^upg_[a-f0-9]{12}$")||!Regex.IsMatch(gamePassword,"^[a-f0-9]{48}$")||store.Counts()!=(0,0)||!store.CreateAccount(owner,gamePassword))throw new InvalidOperationException("Fresh source DB or temporary credential rejected");
var roles=new[]{store.CreateCharacter(owner,"固定强化原装备",0,0,0)!,store.CreateCharacter(owner,"等级门槛",0,1,0)!};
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
    await(Task)core.Invoke(host,[stream,session,"reinforce-fixed-source",op,body,null,null])!;
    using var capture=new MemoryStream(stream.ToArray(),writable:false);
    var frames=new List<byte[]>();while(capture.Position<capture.Length)frames.Add(await Wire.ReadServerFrameAsync(capture,CancellationToken.None));return frames.ToArray();
}
for(int i=0;i<roles.Length;i++){
    var current=store.SetLevel(owner,roles[i].Id,i==0?100:30)!;
    var state=JsonNode.Parse(current.StateJson)!.AsObject();
    state["tutorial_finished"]=true;state["accepted_quests"]=new JsonArray(3181);state["completed_quests"]=new JsonArray();state["gold"]=10000;
    var inv=new JsonArray();void Add(int slot,long item,int count)=>inv.Add(new JsonArray(slot,item,count));
    if(i==0){
      Add(9,101011020,1);Add(10,101011020,1);Add(11,101011020,1);
      Add(12,100050952,1);Add(13,101030784,1);Add(14,101011020,1);Add(15,14000,1);Add(16,14001,1);
      Add(65,7273,2);Add(66,7273,1);Add(67,7274,1);Add(68,7275,1);Add(69,2683418,1);Add(70,7743,2);
      state["equipment"]=new JsonArray(new JsonArray(11,101011020));
      state["inventory_locks"]=new JsonObject{["10"]=true,["66"]=true};
      state["equipment_craft"]=new JsonObject{
          ["9"]=JsonSerializer.SerializeToNode(new CharStore.CraftState(101011020,Quality:70,EnchantCard:3600,EnchantStage:1,Forge:2)),
          ["11"]=JsonSerializer.SerializeToNode(new CharStore.CraftState(101011020,Type:1,Value:5,Upgrade:1)),
          ["14"]=JsonSerializer.SerializeToNode(new CharStore.CraftState(101011020,GrowthUntil:DateTimeOffset.UtcNow.ToUnixTimeSeconds()+3600)),
          ["65547"]=JsonSerializer.SerializeToNode(new CharStore.CraftState(101011020,Upgrade:10,Quality:90,EnchantCard:3600,EnchantStage:1,Forge:3,Reinforce11:2,Reinforce12:4))
      };
    }else{
      Add(9,101000021,1);Add(65,7273,1);
    }
    state["inventory"]=inv;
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
    long selectedNow=DateTimeOffset.UtcNow.ToUnixTimeMilliseconds();
    var frames=await Dispatch(game,actor,wire,4,[index,0]);
    if(!frames.Any(f=>f[0]==1&&BitConverter.ToUInt16(f,1)==4&&f[16]==1))throw new InvalidOperationException("Source select "+index);
    var detail=frames.Where(f=>f[0]==0&&BitConverter.ToUInt16(f,1)==13&&
        (f[16]==3||f[16]==0&&f.Length>172)).ToArray();
    if(!detail.Any(f=>f[16]==3)||!detail.Any(f=>f[16]==0))throw new InvalidOperationException("Missing equipment selection packets "+index);
    selections.Add(new{Index=index,Frames=detail,After=Snapshot()});
}
byte[] Use(ushort slot,uint instance,uint code)=>[..BitConverter.GetBytes(slot),0,..BitConverter.GetBytes(instance),..BitConverter.GetBytes(code),..new byte[4]];
byte[] Upgrade(byte list,ushort slot,uint item,short ticket,short protection=-1)=>[0,list,..BitConverter.GetBytes(slot),..BitConverter.GetBytes(item),..BitConverter.GetBytes(ticket),..BitConverter.GetBytes(protection),..new byte[8]];
async Task Step(string name,ushort op,byte[] body,int count,bool saved=false,bool sqlFault=false){
    long rev=Revision();string raw=Physical();var before=Snapshot();
    if(sqlFault)Sql("CREATE TRIGGER reinforce_fixed_fault BEFORE UPDATE ON cn100_world FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='isolated fixed ticket failure'");
    byte[][] frames;
    try{frames=await Dispatch(game,actor,wire,op,body);}finally{if(sqlFault)Sql("DROP TRIGGER reinforce_fixed_fault");}
    if(frames.Length!=count)throw new InvalidOperationException($"Source frame count {name}: {frames.Length} expected {count}; role={actor.Selected!.Slot}; frames={string.Join(",",frames.Select(f=>Convert.ToHexString(f.Take(24).ToArray())))}");
    if(saved){if(Revision()!=rev+1)throw new InvalidOperationException("Source commit "+name);commits++;}
    else if(Physical()!=raw)throw new InvalidOperationException("Rejected/readonly source mutated "+name);
    steps.Add(new{Name=name,Role=actor.Selected!.Slot,Opcode=op,Body=body,Frames=frames,Before=before,After=Snapshot(),Saved=saved,SqlFault=sqlFault});
}
await Select(0);
await Step("ticket-open-no-debit",44,Use(65,2,7273),2);
await Step("wrong-ticket-open-code",44,Use(65,2,7274),1);
await Step("wrong-target-code",80,Upgrade(0,9,14000,65),1);
await Step("locked-ticket",80,Upgrade(0,9,101011020,66),1);
await Step("locked-gear",80,Upgrade(0,10,101011020,65),1);
await Step("amplified-gear-denied",80,Upgrade(0,11,101011020,65),1);
await Step("remodel-excluded",80,Upgrade(0,12,100050952,65),1);
await Step("forbidden-native-weapon",80,Upgrade(0,13,101030784,65),1);
await Step("timed-growth-gear-denied",80,Upgrade(0,14,101011020,65),1);
await Step("wrong-protection-mode",80,Upgrade(0,9,101011020,65,0),1);
var invalidText=Upgrade(0,9,101011020,65);invalidText[12]=1;
await Step("invalid-text-length",80,invalidText,1);
await Step("permanent-bag-ticket",80,Upgrade(0,9,101011020,65),4,true);
await Step("already-at-target-no-debit",80,Upgrade(0,9,101011020,65),1);
await Step("original-worn-ticket-eleven",80,Upgrade(3,12,101011020,69),5,true);
await Step("lower-ticket-no-downgrade",80,Upgrade(3,12,101011020,67),1);
await Step("original-worn-ticket-twelve",80,Upgrade(3,12,101011020,68),5,true);
await Step("ordinary-armor-first-record",80,Upgrade(0,15,14000,70),4,true);
await Step("sql-fault-unchanged-ticket-and-armor",80,Upgrade(0,16,14001,70),1,sqlFault:true);
await Select(1);await Step("owner-level-below-original-threshold",80,Upgrade(0,9,101000021,65),1);
await Select(0);await Select(1);
var final=Snapshot();
var permanent=ReinforcementTickets.Active.Where(p=>p.Key<100000000&&p.Value.Chance==100&&FestivalSupplies.EventOf(p.Key)==0&&CharStore.VoucherDays(p.Key)==0).OrderBy(p=>p.Key).ToDictionary(p=>p.Key,p=>p.Value.Target);
if(permanent.Count!=21)throw new InvalidOperationException("Permanent deterministic source ticket count changed");
foreach(var id in permanent.Keys){
    var range=CharStore.CategoryRange(id);
    if(range.Start!=65||range.End!=120)throw new InvalidOperationException($"Source ticket {id} category differs {range.Start}/{range.End}");
}
using var wearResource=typeof(EquipmentMetadata).Assembly.GetManifestResourceStream("FreshRoot.wear-sale.json.gz")!;
using var wearStream=new System.IO.Compression.GZipStream(wearResource,System.IO.Compression.CompressionMode.Decompress);
var knownGear=JsonSerializer.Deserialize<Dictionary<long,int[]>>(wearStream)!;
var probe=store.FindCharacter(roles[0].Id)!;
using var bytes=new MemoryStream();using var writer=new BinaryWriter(bytes);int targetCount=0;
foreach(long id in knownGear.Keys.Order()){
    int part=EquipmentMetadata.WornSlot(id);
    if(part is <11 or 17 or >23||EquipmentMetadata.Level(id) is <1 or >100||EquipmentMetadata.Rarity(id) is <0 or >7||!WeaponCraftCN.AllowUpgrade(probe with{Level=100},id))continue;
    int lo=1,hi=100;
    while(lo<hi){int mid=(lo+hi)/2;if(WeaponCraftCN.AllowUpgrade(probe with{Level=mid},id))hi=mid;else lo=mid+1;}
    writer.Write((uint)id);writer.Write((byte)part);writer.Write((byte)lo);targetCount++;
}
writer.Flush();var targetHash=Convert.ToHexString(System.Security.Cryptography.SHA256.HashData(bytes.ToArray()));
var metadata=new{SourceCommit=source,Tickets=permanent};
File.WriteAllBytes(args[0],JsonSerializer.SerializeToUtf8Bytes(new{SourceCommit=source,RustCommit=rust,Initial=initial,Now=now,Steps=steps,Selections=selections,Commits=commits,Final=final,Metadata=metadata,TargetCount=targetCount,TargetHash=targetHash}));
Console.WriteLine($"CSHARP_REINFORCE_FIXED_PASS steps={steps.Count} commits={commits} selections={selections.Count} tickets={permanent.Count} targets={targetCount}");
