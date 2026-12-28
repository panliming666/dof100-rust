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
var owner=Environment.GetEnvironmentVariable("PURIFY_ORDINARY_TEST_OWNER")??throw new InvalidOperationException("Temporary game identity required");
var gamePassword=Environment.GetEnvironmentVariable("PURIFY_ORDINARY_TEST_PASSWORD")??throw new InvalidOperationException("Temporary game credential required");
if(!Regex.IsMatch(owner,"^pur_[a-f0-9]{12}$")||!Regex.IsMatch(gamePassword,"^[a-f0-9]{48}$")||store.Counts()!=(0,0)||!store.CreateAccount(owner,gamePassword))throw new InvalidOperationException("Fresh source DB or temporary credential rejected");
var roles=new[]{store.CreateCharacter(owner,"净化",0,0,0)!,store.CreateCharacter(owner,"门槛",0,1,0)!};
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
    await(Task)core.Invoke(host,[stream,session,"purify-ordinary-source",op,body,null,null])!;
    using var capture=new MemoryStream(stream.ToArray(),writable:false);
    var frames=new List<byte[]>();while(capture.Position<capture.Length)frames.Add(await Wire.ReadServerFrameAsync(capture,CancellationToken.None));return frames.ToArray();
}
long[] materials=[1183,10160357,10315008,10315491,10315753,10316333,10316416,10317889,10319652,10320643,10320922];
uint Target(int i)=>i==2?10000u:i==3?100050882u:101011020u;
for(int i=0;i<roles.Length;i++){
    var current=store.SetLevel(owner,roles[i].Id,i==0?100:30)!;
    var state=JsonNode.Parse(current.StateJson)!.AsObject();
    state["tutorial_finished"]=true;state["accepted_quests"]=new JsonArray(3181);state["completed_quests"]=new JsonArray();state["gold"]=10000;
    var inv=new JsonArray();var craft=new JsonObject();void Add(int slot,long item,int count)=>inv.Add(new JsonArray(slot,item,count));
    if(i==0){
      for(int index=0;index<materials.Length;index++){
        uint item=Target(index);int slot=9+index;
        Add(slot,item,1);Add(65+index,materials[index],index==0?2:1);
        craft[slot.ToString()]=JsonSerializer.SerializeToNode(new CharStore.CraftState(item,Type:129+index%4,Value:12+index,Upgrade:7,Quality:(uint)(60+index),
            EnchantCard:index==2||index==3?0u:3600u,EnchantStage:index==2||index==3?(byte)0:(byte)1,
            Emblems:index==3?[2500020u]:null,Forge:index==2||index==3?(byte)0:(byte)2));
      }
      Add(20,101011020,1);Add(21,101011020,1);Add(22,101011020,1);Add(23,101011020,1);
      Add(76,1183,1);Add(77,1183,1);
      craft["20"]=JsonSerializer.SerializeToNode(new CharStore.CraftState(101011020,Type:129,Value:10));
      craft["21"]=JsonSerializer.SerializeToNode(new CharStore.CraftState(101011020,Type:1,Value:10));
      craft["22"]=JsonSerializer.SerializeToNode(new CharStore.CraftState(101011020,Type:130,Value:10,GrowthUntil:DateTimeOffset.UtcNow.ToUnixTimeSeconds()+3600));
      craft["23"]=JsonSerializer.SerializeToNode(new CharStore.CraftState(101011020,Type:132,Value:22,Upgrade:7,Forge:3,Quality:80,Reinforce11:2));
      state["inventory_locks"]=new JsonObject{["20"]=true,["76"]=true};
      state["durability"]=new JsonObject{["9"]=Math.Max(0,RepairCatalog.MaxDurability(101011020)-1)};
    }else{
      Add(9,101011020,1);
      craft["9"]=JsonSerializer.SerializeToNode(new CharStore.CraftState(101011020,Type:129,Value:12));
    }
    state["inventory"]=inv;state["equipment_craft"]=craft;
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
byte[] Purify(ushort target,uint item,ushort material,uint code)=>[..BitConverter.GetBytes(target),..BitConverter.GetBytes(item),..BitConverter.GetBytes(material),..BitConverter.GetBytes(code)];
async Task Step(string name,ushort op,byte[] body,bool saved=false,bool sqlFault=false,int? count=null){
    var before=Snapshot();var physical=Physical();var revision=Revision();var previous=actor.Selected!;
    if(sqlFault)Sql("CREATE TRIGGER purify_ordinary_fault BEFORE UPDATE ON cn100_world FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='isolated ordinary purification failure'");
    byte[][] frames;
    try{frames=await Dispatch(game,actor,wire,op,body);}finally{if(sqlFault)Sql("DROP TRIGGER purify_ordinary_fault");}
    if(count.HasValue && frames.Length!=count.Value)throw new InvalidOperationException("Source frame count "+name);
    if(saved){
        if(Revision()!=revision+1||frames.Length<3||frames[0][0]!=1||BitConverter.ToUInt16(frames[0],1)!=204||frames[0][16]!=1)throw new InvalidOperationException("Source purification commit/ACK "+name);
        var after=actor.Selected!;int target=BitConverter.ToUInt16(body,0),material=BitConverter.ToUInt16(body,6);uint id=BitConverter.ToUInt32(body,8);
        var input=CharStore.GetCraftState(previous)[target];var output=CharStore.GetCraftState(after)[target];
        if(!JsonNode.DeepEquals(JsonSerializer.SerializeToNode(input with{Type=input.Type&127}),JsonSerializer.SerializeToNode(output))||
           CharStore.GetInventory(previous).Where(i=>i.Slot==material&&i.ItemId==id).Sum(i=>i.Count)-CharStore.GetInventory(after).Where(i=>i.Slot==material&&i.ItemId==id).Sum(i=>i.Count)!=1)
           throw new InvalidOperationException("Source ordinary aura preservation or actual material cost "+name);
        commits++;
    }else if(Physical()!=physical)throw new InvalidOperationException("Source non-committing operation changed state "+name);
    steps.Add(new{Name=name,Role=actor.Selected!.Slot,Opcode=op,Body=body,Frames=frames,Before=before,After=Snapshot(),Saved=saved,SqlFault=sqlFault});
}
await Select(0);
await Step("ordinary-purification-window-no-debit",44,Use(65,2,1183),count:2);
await Step("wrong-opening-material-identity",44,Use(65,2,10160357),count:1);
await Step("wrong-length",204,new byte[11],count:1);
await Step("wrong-owned-target-code",204,Purify(9,101000021,65,1183),count:1);
await Step("wrong-owned-material-code",204,Purify(9,101011020,65,10160357),count:1);
await Step("locked-target",204,Purify(20,101011020,65,1183),count:1);
await Step("locked-material",204,Purify(9,101011020,76,1183),count:1);
await Step("already-normal-type",204,Purify(21,101011020,65,1183),count:1);
await Step("timed-growth-gear",204,Purify(22,101011020,65,1183),count:1);
await Step("absent-material",204,Purify(9,101011020,78,1183),count:1);
for(int i=0;i<materials.Length;i++)await Step("ordinary-existing-material-"+i,204,Purify((ushort)(9+i),Target(i),(ushort)(65+i),(uint)materials[i]),true);
await Step("repeated-original-no-debit",204,Purify(9,101011020,65,1183),count:1);
await Step("sql-failure-preserves-existing-aura-and-book",204,Purify(23,101011020,77,1183),sqlFault:true,count:1);
await Step("ordinary-retry-after-sql-rollback",204,Purify(23,101011020,77,1183),true);
await Select(1);await Step("other-role-cannot-use-missing-book",204,Purify(9,101011020,65,1183),count:1);
await Select(0);await Select(1);
var final=Snapshot();
var ordinary=EquipmentCraftCatalog.Data.Value.Purify.Where(v=>v.Key<100000000).OrderBy(v=>v.Key).ToDictionary(v=>v.Key,v=>v.Value);
if(ordinary.Count!=11||ordinary.Any(v=>v.Value!=1||FestivalSupplies.EventOf(v.Key)!=0||CharStore.VoucherDays(v.Key)!=0||CharStore.CategoryRange(v.Key)!=(65,120)))throw new InvalidOperationException("Original ordinary legacy book rule changed");
Dictionary<long,int[]> Catalog(string name){
    using var resource=typeof(EquipmentMetadata).Assembly.GetManifestResourceStream("FreshRoot."+name)!;
    using var bytes=new System.IO.Compression.GZipStream(resource,System.IO.Compression.CompressionMode.Decompress);
    return JsonSerializer.Deserialize<Dictionary<long,int[]>>(bytes)!;
}
var knownWear=Catalog("wear-sale.json.gz");var knownMeta=Catalog("equipment-meta.json.gz");
using var digestBytes=new MemoryStream();using var writer=new BinaryWriter(digestBytes);int targetCount=0;
foreach(long id in knownWear.Keys.Order()){
    if(!knownMeta.ContainsKey(id))continue;
    int part=EquipmentMetadata.WornSlot(id),level=EquipmentMetadata.Level(id),rarity=EquipmentMetadata.Rarity(id);
    if(part is <11 or 17 or >23||level is <1 or >100||rarity is <0 or >7||RemodelCN.Group(id)!=0||AmalgamationCN.Group(id)!=0||PcRoomRental.IsRental(id)||PrivilegeRentals.Contains(id))continue;
    writer.Write((uint)id);targetCount++;
}
writer.Flush();var targetHash=Convert.ToHexString(System.Security.Cryptography.SHA256.HashData(digestBytes.ToArray()));
var metadata=new{SourceCommit=source,Materials=ordinary};
File.WriteAllBytes(args[0],JsonSerializer.SerializeToUtf8Bytes(new{SourceCommit=source,RustCommit=rust,Initial=initial,Now=now,Steps=steps,Selections=selections,Commits=commits,Final=final,Metadata=metadata,TargetCount=targetCount,TargetHash=targetHash}));
Console.WriteLine($"CSHARP_PURIFY_ORDINARY_PASS steps={steps.Count} commits={commits} selections={selections.Count} materials={ordinary.Count} targets={targetCount}");
