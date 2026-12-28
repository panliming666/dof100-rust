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
var owner=Environment.GetEnvironmentVariable("SELECT_ORDINARY_TEST_OWNER")??throw new InvalidOperationException("Temporary game identity required");
var gamePassword=Environment.GetEnvironmentVariable("SELECT_ORDINARY_TEST_PASSWORD")??throw new InvalidOperationException("Temporary game credential required");
if(!Regex.IsMatch(owner,"^sel_[a-f0-9]{12}$")||!Regex.IsMatch(gamePassword,"^[a-f0-9]{48}$")||store.Counts()!=(0,0)||!store.CreateAccount(owner,gamePassword))throw new InvalidOperationException("Fresh source DB or temporary credential rejected");
var roles=new[]{store.CreateCharacter(owner,"改换",0,0,0)!,store.CreateCharacter(owner,"门槛",0,1,0)!};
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
    await(Task)core.Invoke(host,[stream,session,"purgatory-select-source",op,body,null,null])!;
    using var capture=new MemoryStream(stream.ToArray(),writable:false);
    var frames=new List<byte[]>();while(capture.Position<capture.Length)frames.Add(await Wire.ReadServerFrameAsync(capture,CancellationToken.None));return frames.ToArray();
}
for(int i=0;i<roles.Length;i++){
    var current=store.SetLevel(owner,roles[i].Id,i==0?100:80)!;
    var state=JsonNode.Parse(current.StateJson)!.AsObject();
    state["tutorial_finished"]=true;state["accepted_quests"]=new JsonArray(3181);state["completed_quests"]=new JsonArray();
    state["gold"]=i==0?600000:99999;
    var inv=new JsonArray();var craft=new JsonObject();var abilities=new JsonObject();
    void Add(int slot,long item,int option=0){inv.Add(new JsonArray(slot,item,1));if(option!=0)abilities[slot.ToString()]=new JsonArray(item,option);}
    void Material(int slot,long item,int count)=>inv.Add(new JsonArray(slot,item,count));
    if(i==0){
      Add(9,101000860,13);Add(10,100100783,14);Add(11,101000861,23);Add(12,101000860,48);
      Add(13,101000860);Add(14,101000860,13);Add(15,101000860,13);Add(16,101011020);Add(17,100100792,24);
      Material(121,10319635,4);Material(122,10319635,1);Material(123,10319635,100);Material(124,10319635,2);Material(125,10319635,2);Material(126,10312876,20);
      state["inventory_locks"]=new JsonObject{["14"]=true,["123"]=true};
      state["durability"]=new JsonObject{["9"]=Math.Max(0,RepairCatalog.MaxDurability(101000860)-1),["10"]=Math.Max(0,RepairCatalog.MaxDurability(100100783)-2)};
      craft["9"]=JsonSerializer.SerializeToNode(new CharStore.CraftState(101000860,Upgrade:7,Quality:70,EnchantCard:3600,EnchantStage:1,Forge:3));
      craft["10"]=JsonSerializer.SerializeToNode(new CharStore.CraftState(100100783,Type:1,Value:12,Upgrade:7,Quality:40,Emblems:[2500023]));
      craft["11"]=JsonSerializer.SerializeToNode(new CharStore.CraftState(101000861,Upgrade:10,Quality:90));
      craft["12"]=JsonSerializer.SerializeToNode(new CharStore.CraftState(101000860,Quality:30));
      craft["15"]=JsonSerializer.SerializeToNode(new CharStore.CraftState(101000860,GrowthUntil:DateTimeOffset.UtcNow.ToUnixTimeSeconds()+3600));
    }else{Add(9,101000860,5);Material(121,10319635,2);}
    state["inventory"]=inv;state["equipment_craft"]=craft;state["change_ability"]=abilities;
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
byte[] SelectOption(ushort target,ushort material,byte option,byte list=0)=>[list,..BitConverter.GetBytes(target),..BitConverter.GetBytes(material),option];
async Task Step(string name,ushort op,byte[] body,bool saved=false,bool sqlFault=false){
    var before=Snapshot();var physical=Physical();var revision=Revision();var previous=actor.Selected!;
    if(sqlFault)Sql("CREATE TRIGGER purgatory_select_fault BEFORE UPDATE ON cn100_world FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='isolated same-tier change failure'");
    byte[][] frames;
    try{frames=await Dispatch(game,actor,wire,op,body);}finally{if(sqlFault)Sql("DROP TRIGGER purgatory_select_fault");}
    var acks=frames.Where(f=>f[0]==1&&BitConverter.ToUInt16(f,1)==1923).ToArray();
    if(acks.Length!=1||!acks[0].AsSpan(16).SequenceEqual(saved?new byte[]{1,0,0,0,0}:new byte[]{1,19,0,0,0}))throw new InvalidOperationException("Source original selection ACK "+name);
    if(saved){
        if(Revision()!=revision+1)throw new InvalidOperationException("Source one commit "+name);
        var after=actor.Selected!;int target=BitConverter.ToUInt16(body,1),material=BitConverter.ToUInt16(body,3);
        var old=CharStore.GetChangeAbility(previous)[target];var next=CharStore.GetChangeAbility(after)[target];
        if(next.Packed!=body[5]||next.Packed==old.Packed||next.Packed%4!=old.Packed%4||next.Item!=old.Item||
           CharStore.GetGold(previous)-CharStore.GetGold(after)!=100000||
           CharStore.GetInventory(previous).Where(v=>v.Slot==material&&v.ItemId==10319635).Sum(v=>v.Count)-CharStore.GetInventory(after).Where(v=>v.Slot==material&&v.ItemId==10319635).Sum(v=>v.Count)!=2||
           !JsonNode.DeepEquals(JsonNode.Parse(previous.StateJson)!["equipment_craft"],JsonNode.Parse(after.StateJson)!["equipment_craft"]))
            throw new InvalidOperationException("Source same-tier original attribute and fees "+name);
        commits++;
    }else if(Physical()!=physical)throw new InvalidOperationException("Source rejected selection changed state "+name);
    steps.Add(new{Name=name,Role=actor.Selected!.Slot,Opcode=op,Body=body,Frames=frames,Before=before,After=Snapshot(),Saved=saved,SqlFault=sqlFault});
}
await Select(0);
await Step("wrong-length",1923,new byte[5]);
await Step("unsupported-worn-list",1923,SelectOption(9,121,17,3));
await Step("missing-existing-attribute",1923,SelectOption(13,121,17));
await Step("target-no-source-rule",1923,SelectOption(16,121,17));
await Step("locked-target",1923,SelectOption(14,121,17));
await Step("timed-target",1923,SelectOption(15,121,17));
await Step("wrong-material",1923,SelectOption(9,126,17));
await Step("locked-material",1923,SelectOption(9,123,17));
await Step("exact-selected-stack-insufficient",1923,SelectOption(9,122,17));
await Step("same-original-option",1923,SelectOption(9,121,13));
await Step("different-tier",1923,SelectOption(9,121,14));
await Step("invalid-zero",1923,SelectOption(9,121,0));
await Step("armor-out-of-range",1923,SelectOption(17,121,28));
await Step("maximum-voucher-mode-closed",1923,SelectOption(9,121,255));
await Step("normal-weapon-same-tier-residue-one",1923,SelectOption(9,121,17),true);
await Step("repeat-new-option-no-debit",1923,SelectOption(9,121,17));
await Step("normal-armor-same-tier-residue-two",1923,SelectOption(10,121,18),true);
await Step("sql-fault-preserves-original-and-both-costs",1923,SelectOption(11,124,27),sqlFault:true);
await Step("same-tier-residue-three-retry-after-rollback",1923,SelectOption(11,124,27),true);
await Step("same-tier-residue-zero-no-raise",1923,SelectOption(12,125,44),true);
await Select(1);await Step("insufficient-actual-owner-gold",1923,SelectOption(9,121,9));
await Select(0);await Select(1);
var final=Snapshot();
Dictionary<long,int[]> Catalog(string name){
    using var resource=typeof(EquipmentMetadata).Assembly.GetManifestResourceStream("FreshRoot."+name)!;
    using var bytes=new System.IO.Compression.GZipStream(resource,System.IO.Compression.CompressionMode.Decompress);
    return JsonSerializer.Deserialize<Dictionary<long,int[]>>(bytes)!;
}
var wear=Catalog("wear-sale.json.gz");var meta=Catalog("equipment-meta.json.gz");
var rules=new SortedDictionary<long,object[]>();
foreach(long item in wear.Keys.Order()){
    if(!meta.ContainsKey(item)||RemodelCN.AbilitySource(item)!=item||RemodelCN.Group(item)!=0||AmalgamationCN.Group(item)!=0||PcRoomRental.IsRental(item)||PrivilegeRentals.Contains(item))continue;
    var rule=PurgatoryOptions.Find(item);if(rule==null||rule.Type==PurgatoryOptions.Family.Eternal)continue;
    uint max=0;while(rule.Valid(max+1))max++;
    if(max is not (24 or 48))throw new InvalidOperationException("Source normal direct attribute upper range");
    rules[item]=[rule.Type.ToString(),rule.Part,max];
}
if(CharStore.CategoryRange(10319635)!=(121,176)||FestivalSupplies.EventOf(10319635)!=0||CharStore.VoucherDays(10319635)!=0)throw new InvalidOperationException("Original ordinary selection material rules changed");
var metadata=new{SourceCommit=source,Rules=rules};
File.WriteAllBytes(args[0],JsonSerializer.SerializeToUtf8Bytes(new{SourceCommit=source,RustCommit=rust,Initial=initial,Now=now,Steps=steps,Selections=selections,Commits=commits,Final=final,Metadata=metadata}));
Console.WriteLine($"CSHARP_SELECT_ORDINARY_PASS steps={steps.Count} commits={commits} selections={selections.Count} rules={rules.Count}");
