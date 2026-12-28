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
var owner=Environment.GetEnvironmentVariable("CARVE_TEST_OWNER")??throw new InvalidOperationException("Temporary game identity required");
var gamePassword=Environment.GetEnvironmentVariable("CARVE_TEST_PASSWORD")??throw new InvalidOperationException("Temporary game credential required");
if(!Regex.IsMatch(owner,"^crv_[a-f0-9]{12}$")||!Regex.IsMatch(gamePassword,"^[a-f0-9]{48}$")||store.Counts()!=(0,0)||!store.CreateAccount(owner,gamePassword))throw new InvalidOperationException("Fresh source DB or temporary credential rejected");
var roles=new[]{store.CreateCharacter(owner,"铭刻",0,0,0)!,store.CreateCharacter(owner,"门槛",0,1,0)!};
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
    await(Task)core.Invoke(host,[stream,session,"carve-ordinary-source",op,body,null,null])!;
    using var capture=new MemoryStream(stream.ToArray(),writable:false);
    var frames=new List<byte[]>();while(capture.Position<capture.Length)frames.Add(await Wire.ReadServerFrameAsync(capture,CancellationToken.None));return frames.ToArray();
}
for(int i=0;i<roles.Length;i++){
    var current=store.SetLevel(owner,roles[i].Id,i==0?100:16)!;
    var state=JsonNode.Parse(current.StateJson)!.AsObject();
    state["tutorial_finished"]=true;state["accepted_quests"]=new JsonArray(3181);state["completed_quests"]=i==0?new JsonArray(3156,3159):new JsonArray();state["gold"]=10000;
    var inv=new JsonArray();void Add(int slot,long item,int count)=>inv.Add(new JsonArray(slot,item,count));
    if(i==0){
      Add(9,100050792,1);Add(10,100050882,1);Add(11,101000783,1);Add(12,101000856,1);
      Add(13,101000788,1);Add(14,101000858,1);Add(15,100390324,1);Add(16,400050181,1);
      Add(17,100050885,1);Add(18,100050793,1);Add(19,100050793,1);Add(20,100050793,1);
      Add(21,101000789,1);Add(22,100050885,1);Add(23,101011021,1);Add(24,100050793,1);
      Add(121,10312876,30);Add(122,10312876,100);Add(123,10312876,25);Add(124,10312876,45);Add(125,10312876,50);
      Add(126,10313617,9);Add(127,10313617,100);Add(128,10313617,6);Add(129,10313617,32);
      state["inventory_locks"]=new JsonObject{["17"]=true,["122"]=true,["127"]=true};
      state["durability"]=new JsonObject{["9"]=Math.Max(0,RepairCatalog.MaxDurability(100050792)-1),["10"]=Math.Max(0,RepairCatalog.MaxDurability(100050882)-2)};
      state["last_public_town"]=JsonSerializer.SerializeToNode(new TownResume(40,0,480,190,5));
      state["equipment_craft"]=new JsonObject{
          ["9"]=JsonSerializer.SerializeToNode(new CharStore.CraftState(100050792,Upgrade:12,Quality:80,Emblems:[2500020],Reinforce11:2,Reinforce12:4,Inherited:true)),
          ["10"]=JsonSerializer.SerializeToNode(new CharStore.CraftState(100050882,Type:1,Value:12,Upgrade:7,Quality:40,Emblems:[2500023],Reinforce11:3)),
          ["11"]=JsonSerializer.SerializeToNode(new CharStore.CraftState(101000783,Type:1,Value:5,Upgrade:13,Quality:90,EnchantCard:3600,EnchantStage:1,Forge:7)),
          ["13"]=JsonSerializer.SerializeToNode(new CharStore.CraftState(101000788,Upgrade:13,Quality:70,Forge:7)),
          ["14"]=JsonSerializer.SerializeToNode(new CharStore.CraftState(101000858,Quality:30)),
          ["19"]=JsonSerializer.SerializeToNode(new CharStore.CraftState(100050793,Upgrade:7,NoDisassembly:true)),
          ["20"]=JsonSerializer.SerializeToNode(new CharStore.CraftState(100050793,Upgrade:7,GrowthUntil:DateTimeOffset.UtcNow.ToUnixTimeSeconds()+3600)),
          ["21"]=JsonSerializer.SerializeToNode(new CharStore.CraftState(101000789,Upgrade:14,Forge:8)),
          ["22"]=JsonSerializer.SerializeToNode(new CharStore.CraftState(100050885,NoEpicExchange:true)),
          ["24"]=JsonSerializer.SerializeToNode(new CharStore.CraftState(100050793,Upgrade:3))
      };
    }else{
      Add(9,100050792,1);Add(10,100050882,1);Add(121,10312876,100);Add(126,10313617,30);
      state["equipment_craft"]=new JsonObject{["9"]=JsonSerializer.SerializeToNode(new CharStore.CraftState(100050792,Upgrade:3))};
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
var steps=new List<object>();var selections=new List<object>();int commits=0;int movements=0;
async Task Select(byte index){
    if(actor.Selected!=null)await Dispatch(game,actor,wire,7,[]);
    var frames=await Dispatch(game,actor,wire,4,[index,0]);
    if(!frames.Any(f=>f[0]==1&&BitConverter.ToUInt16(f,1)==4&&f[16]==1))throw new InvalidOperationException("Source select "+index);
    var detail=frames.Where(f=>f[0]==0&&BitConverter.ToUInt16(f,1)==13&&(f[16]==3||f[16]==0&&f.Length>172)).ToArray();
    if(!detail.Any(f=>f[16]==3)||!detail.Any(f=>f[16]==0))throw new InvalidOperationException("Missing equipment selection "+index);
    selections.Add(new{Index=index,Frames=detail,After=Snapshot()});
}
async Task Step(string name,ushort op,byte[] body,bool saved=false,bool sqlFault=false){
    var before=Snapshot();var physical=Physical();var revision=Revision();var previous=actor.Selected!;
    if(sqlFault)Sql("CREATE TRIGGER carve_ordinary_fault BEFORE UPDATE ON cn100_world FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='isolated carving failure'");
    byte[][] frames;
    try{frames=await Dispatch(game,actor,wire,op,body);}finally{if(sqlFault)Sql("DROP TRIGGER carve_ordinary_fault");}
    var acks=frames.Where(f=>f[0]==1&&BitConverter.ToUInt16(f,1)==1721).ToArray();
    if(acks.Length!=1||acks[0][16]!=(saved?1:0)||frames.Count(f=>f[0]==0&&BitConverter.ToUInt16(f,1)==488)!=2)throw new InvalidOperationException("Original carving ACK/feedback "+name);
    if(saved){
        if(Revision()!=revision+1)throw new InvalidOperationException("Source one commit "+name);
        var after=actor.Selected!;int from=BitConverter.ToUInt16(body,1),to=BitConverter.ToUInt16(body,7);
        var oldCraft=CharStore.GetCraftState(previous);var newCraft=CharStore.GetCraftState(after);
        var donor=oldCraft[from];var expected=CharStore.CarveCost(donor,false,body[13]==1,body[14]==1);
        var cleared=newCraft[from];var received=newCraft[to];
        if(cleared.Item!=donor.Item||cleared.Quality!=donor.Quality||cleared.Type!=0||cleared.Value!=0||cleared.Upgrade!=0||cleared.Forge!=0||cleared.EnchantCard!=0||cleared.Emblems!=null||cleared.Inherited||cleared.Reinforce11!=donor.Reinforce11||cleared.Reinforce12!=donor.Reinforce12||
           received.Item!=BitConverter.ToUInt32(body,9)||received.Quality!=(oldCraft.TryGetValue(to,out var priorTarget)?priorTarget.Quality:0)||received.Upgrade!=expected.Level||received.Forge!=expected.Forge||received.Type!=donor.Type||received.EnchantCard!=donor.EnchantCard||!received.Inherited||received.Reinforce11!=0||received.Reinforce12!=0||
           CharStore.GetInventory(previous).Where(v=>v.ItemId==10312876).Sum(v=>v.Count)-CharStore.GetInventory(after).Where(v=>v.ItemId==10312876).Sum(v=>v.Count)!=50||
           CharStore.GetInventory(previous).Where(v=>v.ItemId==10313617).Sum(v=>v.Count)-CharStore.GetInventory(after).Where(v=>v.ItemId==10313617).Sum(v=>v.Count)!=expected.Stones)
            throw new InvalidOperationException("Original carving instance and exact fee "+name);
        commits++;
    }else if(Physical()!=physical)throw new InvalidOperationException("Source rejected carving changed state "+name);
    steps.Add(new{Name=name,Role=actor.Selected!.Slot,Opcode=op,Body=body,Frames=frames,Before=before,After=Snapshot(),Saved=saved,SqlFault=sqlFault,Movement=false});
}
async Task Movement(string name,ushort op,byte[] body,int town,int area,int x,int y){
    var before=Snapshot();var rev=Revision();var frames=await Dispatch(game,actor,wire,op,body);
    if(actor.Phase!="Town"||actor.Town!=town||actor.Area!=area||actor.X!=x||actor.Y!=y)throw new InvalidOperationException("Original public movement location "+name);
    if(Revision()<rev||Revision()>rev+1)throw new InvalidOperationException("Unexpected movement persistence count");
    steps.Add(new{Name=name,Role=actor.Selected!.Slot,Opcode=op,Body=body,Frames=frames,Before=before,After=Snapshot(),Saved=false,SqlFault=false,Movement=true});movements++;
}
byte[] Carve(ushort from,uint material,ushort to,uint target,byte level=1,byte forge=1,byte mode=0,byte badge=1){
    var b=new byte[16];b[0]=mode;BitConverter.GetBytes(from).CopyTo(b,1);BitConverter.GetBytes(material).CopyTo(b,3);BitConverter.GetBytes(to).CopyTo(b,7);BitConverter.GetBytes(target).CopyTo(b,9);b[13]=level;b[14]=forge;b[15]=badge;return b;
}
// Existing repository ordinary public town-resume fixture, lawful public locations only.
byte[] ExitRoom()=>Convert.FromBase64String("JgAAAABuAsQABQAAAAAAAAAAAAA=");
byte[] Area(int town,byte area,int x,int y){var b=ExitRoom();BitConverter.GetBytes((uint)town).CopyTo(b,0);b[4]=area;BitConverter.GetBytes((ushort)x).CopyTo(b,5);BitConverter.GetBytes((ushort)y).CopyTo(b,7);b[9]=5;return b;}
byte[] Walk(int x,int y){var b=new byte[7];BitConverter.GetBytes((ushort)x).CopyTo(b,0);BitConverter.GetBytes((ushort)y).CopyTo(b,2);b[4]=5;return b;}
await Select(0);
await Step("wrong-current-town",1721,Carve(9,100050792,10,100050882));
await Movement("ordinary-public-entrance",36,ExitRoom(),40,0,470,180);
await Step("wrong-current-area",1721,Carve(9,100050792,10,100050882));
await Movement("ordinary-west-coast",36,Area(40,1,300,250),40,1,300,250);
await Step("outside-norton-npc-distance",1721,Carve(9,100050792,10,100050882));
await Movement("normal-norton-walk",35,Walk(1330,220),40,1,1330,220);
await Step("wrong-length",1721,new byte[15]);
await Step("equipment-upgrade-mode-closed-here",1721,Carve(9,100050792,10,100050882,mode:1));
await Step("wrong-badge-flag",1721,Carve(9,100050792,10,100050882,badge:0));
await Step("same-original-instance",1721,Carve(9,100050792,9,100050792));
await Step("wrong-part",1721,Carve(9,100050792,15,100390324));
await Step("wrong-donor-level",1721,Carve(10,100050882,22,100050885));
await Step("wrong-owned-receiver-identity",1721,Carve(9,100050792,10,100050885));
await Step("locked-receiver",1721,Carve(9,100050792,17,100050885));
await Step("original-no-transferable-craft",1721,Carve(18,100050793,10,100050882));
await Step("non-disassembly-donor",1721,Carve(19,100050793,10,100050882));
await Step("timed-donor",1721,Carve(20,100050793,10,100050882));
await Step("restricted-no-exchange-receiver",1721,Carve(9,100050792,22,100050885));
await Step("rental-template-receiver",1721,Carve(9,100050792,16,400050181));
await Step("wrong-weapon-subtype",1721,Carve(11,101000783,23,101011021));
await Step("ordinary-armor-carving-preserve-level-split-materials",1721,Carve(9,100050792,10,100050882),true);
await Step("repeated-empty-original-no-debit",1721,Carve(9,100050792,10,100050882));
await Step("insufficient-unlocked-stones",1721,Carve(21,101000789,14,101000858));
await Step("ordinary-weapon-carving-cap-level-and-forge",1721,Carve(11,101000783,12,101000856,0,0),true);
await Step("sql-fault-preserves-instances-and-both-costs",1721,Carve(13,101000788,14,101000858),sqlFault:true);
await Movement("ordinary-alliance-camp-norton",36,Area(40,3,599,180),40,3,599,180);
await Step("ordinary-second-norton-keep-both",1721,Carve(13,101000788,14,101000858),true);
await Step("only-locked-materials-remain",1721,Carve(24,100050793,10,100050882));
await Select(1);await Step("character-without-quest-at-no-npc",1721,Carve(9,100050792,10,100050882));
await Select(0);await Select(1);
var final=Snapshot();
if(CharStore.CategoryRange(10312876)!=(121,176)||CharStore.CategoryRange(10313617)!=(121,176))throw new InvalidOperationException("Original ordinary carving fee categories changed");
Dictionary<long,int[]> Catalog(string name){
    using var resource=typeof(EquipmentMetadata).Assembly.GetManifestResourceStream("FreshRoot."+name)!;
    using var bytes=new System.IO.Compression.GZipStream(resource,System.IO.Compression.CompressionMode.Decompress);
    return JsonSerializer.Deserialize<Dictionary<long,int[]>>(bytes)!;
}
var knownWear=Catalog("wear-sale.json.gz");
var knownMeta=Catalog("equipment-meta.json.gz");
var ranges=(uint[])typeof(CarvingCN).GetField("Ranges",BindingFlags.Static|BindingFlags.NonPublic)!.GetValue(null)!;
var rows=new List<(uint Item,byte Kind,byte Level,byte Part,byte Flags)>();
for(int i=0;i<ranges.Length;i+=3)for(uint item=ranges[i];item<=ranges[i+1];item++){
    if(!knownWear.ContainsKey(item)||!knownMeta.ContainsKey(item))continue;
    int level=EquipmentMetadata.Level(item),part=EquipmentMetadata.WornSlot(item);
    if(level is <95 or >100||part is <11 or 17 or >23)continue;
    bool restricted=RemodelCN.Group(item)!=0||PcRoomRental.IsRental(item)||PrivilegeRentals.Contains(item);
    byte flags=(byte)((restricted?1:0)|(AmalgamationCN.Group(item)!=0?2:0));
    rows.Add((item,(byte)ranges[i+2],(byte)level,(byte)part,flags));
}
using var digestBytes=new MemoryStream();using var writer=new BinaryWriter(digestBytes);
foreach(var r in rows.OrderBy(v=>v.Item)){
    writer.Write(r.Item);writer.Write(r.Kind);writer.Write(r.Level);writer.Write(r.Part);writer.Write(r.Flags);
}
writer.Flush();var targetHash=Convert.ToHexString(System.Security.Cryptography.SHA256.HashData(digestBytes.ToArray()));
int donors=rows.Count(x=>x.Level==95),eligible=rows.Count(x=>x.Flags==0);
File.WriteAllBytes(args[0],JsonSerializer.SerializeToUtf8Bytes(new{SourceCommit=source,RustCommit=rust,Initial=initial,Now=now,Steps=steps,Selections=selections,Commits=commits,Final=final,Movements=movements,TargetCount=rows.Count,DonorCount=donors,EligibleCount=eligible,TargetHash=targetHash}));
Console.WriteLine($"CSHARP_CARVE_ORDINARY_PASS steps={steps.Count} commits={commits} selections={selections.Count} movements={movements} templates={rows.Count} donors={donors} eligible={eligible}");
