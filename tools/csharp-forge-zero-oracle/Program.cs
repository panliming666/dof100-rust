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
var owner=Environment.GetEnvironmentVariable("FORGE_TEST_OWNER")??throw new InvalidOperationException("Temporary game identity required");
var gamePassword=Environment.GetEnvironmentVariable("FORGE_TEST_PASSWORD")??throw new InvalidOperationException("Temporary game credential required");
if(!Regex.IsMatch(owner,"^frg_[a-f0-9]{12}$")||!Regex.IsMatch(gamePassword,"^[a-f0-9]{48}$")||store.Counts()!=(0,0)||!store.CreateAccount(owner,gamePassword))throw new InvalidOperationException("Fresh source DB or temporary credential rejected");
var roles=new[]{store.CreateCharacter(owner,"首次锻造原装备",0,0,0)!,store.CreateCharacter(owner,"锻造门槛",0,1,0)!};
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
    await(Task)core.Invoke(host,[stream,session,"forge-zero-source",op,body,null,null])!;
    using var capture=new MemoryStream(stream.ToArray(),writable:false);
    var frames=new List<byte[]>();while(capture.Position<capture.Length)frames.Add(await Wire.ReadServerFrameAsync(capture,CancellationToken.None));return frames.ToArray();
}
for(int i=0;i<roles.Length;i++){
    var current=store.SetLevel(owner,roles[i].Id,i==0?100:74)!;
    var state=JsonNode.Parse(current.StateJson)!.AsObject();
    state["tutorial_finished"]=true;state["accepted_quests"]=new JsonArray(3181);state["completed_quests"]=i==0?new JsonArray(3616):new JsonArray();state["gold"]=10000;
    var inv=new JsonArray();void Add(int slot,long item,int count)=>inv.Add(new JsonArray(slot,item,count));
    if(i==0){
      Add(9,101011020,1);Add(10,101011020,1);Add(11,101011020,1);
      Add(12,101011020,1);Add(13,101030784,1);Add(14,101011020,1);Add(15,100050952,1);Add(16,14000,1);Add(17,101011020,1);
      Add(121,3326,150);Add(122,3326,1);Add(123,3326,100);Add(124,3326,51);
      state["equipment"]=new JsonArray(new JsonArray(11,101011020));
      state["inventory_locks"]=new JsonObject{["11"]=true,["123"]=true};
      state["durability"]=new JsonObject{["10"]=RepairCatalog.MaxDurability(101011020)-1};
      state["last_public_town"]=JsonSerializer.SerializeToNode(new TownResume(11,0,2000,240,5));
      state["equipment_craft"]=new JsonObject{
          ["9"]=JsonSerializer.SerializeToNode(new CharStore.CraftState(101011020,Upgrade:7,Quality:70,EnchantCard:3600,EnchantStage:1)),
          ["12"]=JsonSerializer.SerializeToNode(new CharStore.CraftState(101011020,Forge:1)),
          ["14"]=JsonSerializer.SerializeToNode(new CharStore.CraftState(101011020,GrowthUntil:DateTimeOffset.UtcNow.ToUnixTimeSeconds()+3600)),
          ["65547"]=JsonSerializer.SerializeToNode(new CharStore.CraftState(101011020,Type:1,Value:5,Upgrade:10,Quality:90,EnchantCard:3600,EnchantStage:1,Reinforce11:2,Reinforce12:4))
      };
    }else{Add(9,101011020,1);Add(121,3326,100);}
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
var steps=new List<object>();var selections=new List<object>();int commits=0;int movements=0;
async Task Select(byte index){
    if(actor.Selected!=null)await Dispatch(game,actor,wire,7,[]);
    var frames=await Dispatch(game,actor,wire,4,[index,0]);
    if(!frames.Any(f=>f[0]==1&&BitConverter.ToUInt16(f,1)==4&&f[16]==1))throw new InvalidOperationException("Source select "+index);
    var detail=frames.Where(f=>f[0]==0&&BitConverter.ToUInt16(f,1)==13&&(f[16]==3||f[16]==0&&f.Length>172)).ToArray();
    if(!detail.Any(f=>f[16]==3)||!detail.Any(f=>f[16]==0))throw new InvalidOperationException("Missing equipment selection "+index);
    selections.Add(new{Index=index,Frames=detail,After=Snapshot()});
}
async Task Step(string name,ushort op,byte[] body,int count,bool saved=false,bool sqlFault=false){
    var before=Snapshot();var physical=Physical();var revision=Revision();
    if(sqlFault)Sql("CREATE TRIGGER forge_zero_fault BEFORE UPDATE ON cn100_world FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='isolated first forge failure'");
    byte[][] frames;
    try{frames=await Dispatch(game,actor,wire,op,body);}finally{if(sqlFault)Sql("DROP TRIGGER forge_zero_fault");}
    if(frames.Length!=count)throw new InvalidOperationException($"Source frame count {name}: {frames.Length} expected {count}");
    if(saved){if(Revision()!=revision+1)throw new InvalidOperationException("Source one commit "+name);commits++;}
    else if(Physical()!=physical)throw new InvalidOperationException("Source rejected action changed state "+name);
    steps.Add(new{Name=name,Role=actor.Selected!.Slot,Opcode=op,Body=body,Frames=frames,Before=before,After=Snapshot(),Saved=saved,SqlFault=sqlFault,Movement=false});
}
async Task Movement(string name,ushort op,byte[] body,int town,int area,int x,int y){
    var before=Snapshot();var rev=Revision();var frames=await Dispatch(game,actor,wire,op,body);
    if(actor.Phase!="Town"||actor.Town!=town||actor.Area!=area||actor.X!=x||actor.Y!=y)
        throw new InvalidOperationException("Original public movement did not reach legal test location "+name);
    if(Revision()<rev||Revision()>rev+1)throw new InvalidOperationException("Unexpected movement persistence count");
    steps.Add(new{Name=name,Role=actor.Selected!.Slot,Opcode=op,Body=body,Frames=frames,Before=before,After=Snapshot(),Saved=false,SqlFault=false,Movement=true});
    movements++;
}
byte[] Forge(byte list,ushort slot,uint item,ushort material,byte mode=0){
    var b=new byte[14];b[0]=list;BitConverter.GetBytes(slot).CopyTo(b,1);BitConverter.GetBytes(item).CopyTo(b,3);BitConverter.GetBytes(material).CopyTo(b,7);b[^1]=mode;return b;
}
// Reuse the repository's existing source town-resume catalog fixture for
// ordinary public entry, then use its supported adjacent area and street walk.
byte[] ExitRoom()=>Convert.FromBase64String("JgAAAABuAsQABQAAAAAAAAAAAAA=");
byte[] Area(int town,byte area,int x,int y){
    var b=ExitRoom();BitConverter.GetBytes((uint)town).CopyTo(b,0);b[4]=area;
    BitConverter.GetBytes((ushort)x).CopyTo(b,5);BitConverter.GetBytes((ushort)y).CopyTo(b,7);b[9]=5;return b;
}
byte[] Walk(int x,int y){var b=new byte[7];BitConverter.GetBytes((ushort)x).CopyTo(b,0);BitConverter.GetBytes((ushort)y).CopyTo(b,2);b[4]=5;return b;}
await Select(0);
await Step("wrong-current-town",430,Forge(0,9,101011020,121),1);
await Movement("ordinary-public-entrance",36,ExitRoom(),11,0,2012,220);
await Step("wrong-current-area",430,Forge(0,9,101011020,121),1);
await Movement("public-adjacent-workshop",36,Area(11,1,320,250),11,1,320,250);
await Step("outside-workshop-npc-distance",430,Forge(0,9,101011020,121),1);
await Movement("normal-workshop-walk",35,Walk(1233,250),11,1,1233,250);
await Step("wrong-target-item",430,Forge(0,9,14000,121),1);
await Step("portable-mode-not-energy",430,Forge(0,9,101011020,121,1),1);
await Step("missing-energy-position",430,Forge(0,9,101011020,125),1);
await Step("not-enough-energy",430,Forge(0,9,101011020,122),1);
await Step("locked-energy",430,Forge(0,9,101011020,123),1);
await Step("damaged-gear",430,Forge(0,10,101011020,121),1);
await Step("locked-gear",430,Forge(0,11,101011020,121),1);
await Step("forbidden-native-weapon",430,Forge(0,13,101030784,121),1);
await Step("timed-growth-gear",430,Forge(0,14,101011020,121),1);
await Step("remodel-ineligible-gear",430,Forge(0,15,100050952,121),1);
await Step("armor-is-not-weapon",430,Forge(0,16,14000,121),1);
await Step("ordinary-owned-bag-weapon",430,Forge(0,9,101011020,121),3,true);
await Step("ordinary-owned-worn-weapon",430,Forge(3,12,101011020,121),4,true);
await Step("sql-fault-atomic-energy-and-gear",430,Forge(0,17,101011020,124),1,sqlFault:true);
await Select(1);await Step("character-level-and-quest-ineligible",430,Forge(0,9,101011020,121),1);
await Select(0);await Select(1);
var final=Snapshot();
if(WeaponCraftCN.Success[0]!=10000||CharStore.CategoryRange(3326)!=(121,176))throw new InvalidOperationException("Original first forge or energy rules changed");
Dictionary<long,int[]> Catalog(string name){
    using var resource=typeof(EquipmentMetadata).Assembly.GetManifestResourceStream("FreshRoot."+name)!;
    using var bytes=new System.IO.Compression.GZipStream(resource,System.IO.Compression.CompressionMode.Decompress);
    return JsonSerializer.Deserialize<Dictionary<long,int[]>>(bytes)!;
}
var knownWeapon=Catalog("weapon-craft-cn.json.gz");
var knownWear=Catalog("wear-sale.json.gz");
var knownMeta=Catalog("equipment-meta.json.gz");
var probe=store.FindCharacter(roles[0].Id)!;
using var digestBytes=new MemoryStream();using var writer=new BinaryWriter(digestBytes);int targetCount=0;
foreach(long id in knownWeapon.Keys.Order()){
    if(!knownWear.ContainsKey(id)||!knownMeta.ContainsKey(id))continue;
    int cost=WeaponCraftCN.Cost(probe with{Level=100},id,0,false);
    if(cost<=0)continue;
    int lo=1,hi=100;
    while(lo<hi){int mid=(lo+hi)/2;if(WeaponCraftCN.Cost(probe with{Level=mid},id,0,false)>0)hi=mid;else lo=mid+1;}
    writer.Write((uint)id);writer.Write((byte)lo);writer.Write((byte)cost);targetCount++;
}
writer.Flush();var targetHash=Convert.ToHexString(System.Security.Cryptography.SHA256.HashData(digestBytes.ToArray()));
File.WriteAllBytes(args[0],JsonSerializer.SerializeToUtf8Bytes(new{SourceCommit=source,RustCommit=rust,Initial=initial,Now=now,Steps=steps,Selections=selections,Commits=commits,Final=final,Movements=movements,TargetCount=targetCount,TargetHash=targetHash}));
Console.WriteLine($"CSHARP_FORGE_ZERO_PASS steps={steps.Count} commits={commits} selections={selections.Count} movements={movements} targets={targetCount}");
