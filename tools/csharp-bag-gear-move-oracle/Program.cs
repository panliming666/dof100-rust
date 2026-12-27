using System.Reflection;
using System.Text;
using System.Text.Json;
using System.Text.Json.Nodes;
using FreshRoot;
using MySqlConnector;

const BindingFlags Private=BindingFlags.Instance|BindingFlags.NonPublic;
if(args.Length!=1)throw new ArgumentException("Explicit output");
Encoding.RegisterProvider(CodePagesEncodingProvider.Instance);
var output=Path.GetFullPath(args[0]);Directory.CreateDirectory(Path.GetDirectoryName(output)!);
var connection=Environment.GetEnvironmentVariable("CN100_MYSQL_CONNECTION")!;
var options=new MySqlConnectionStringBuilder(connection);
if(options.Server!="127.0.0.1"||options.Port!=33360||options.UserID!="cn100_audit"||
    !options.Database.StartsWith("dnf100_baggear_source_")||options.Database.Length<="dnf100_baggear_source_".Length||
    !options.Database["dnf100_baggear_source_".Length..].All(char.IsAsciiDigit))
    throw new InvalidOperationException("Isolated bag gear source schema required");
var config=new AppConfig();CharStore.InitializeMySql(config);
var log=new FileLog(Path.Combine(Path.GetDirectoryName(output)!,"source-log"));
var dir=Path.Combine(Path.GetDirectoryName(output)!,"source-world");
var seedStore=new CharStore(config,log,dir);
const string owner="baggear_test";
if(seedStore.Counts()!=(0,0)||!seedStore.CreateAccount(owner,"test-bag-gear"))throw new InvalidOperationException("Fresh source schema required");
var role=seedStore.CreateCharacter(owner,"装备交换",0,0,0)!;
var sibling=seedStore.CreateCharacter(owner,"其他角色",0,1,0)!;
foreach(long item in new long[]{10401,12400,14400}){
    if(CharStore.CategoryRange(item).Start!=9||!CharStore.SeparateCopies(item))
        throw new InvalidOperationException("Source low equipment classification "+item);
}
if(CharStore.WornSlotForEquipment(10401)!=13||CharStore.ActorSlotForEquipSlot(13)!=14||
    CharStore.WornSlotForEquipment(12400)!=15||CharStore.ActorSlotForEquipSlot(15)!=16||
    !CharStore.GetEquipment(role).Any(i=>i.EquipSlot==16))
    throw new InvalidOperationException("Source equipment reference/legacy worn fixture");
using var sql=new MySqlConnection(connection);sql.Open();
JsonNode Read(string command){using var q=new MySqlCommand(command,sql);return JsonNode.Parse((string)q.ExecuteScalar()!)!;}
JsonNode Physical(int id)=>Read("SELECT snapshot_json FROM cn100_characters WHERE character_id="+id);
long Rev(){using var cmd=new MySqlCommand("SELECT revision FROM cn100_world WHERE singleton=1",sql);return Convert.ToInt64(cmd.ExecuteScalar());}
JsonNode World()=>Read("SELECT globals_json FROM cn100_world WHERE singleton=1");
void Exec(string command){using var q=new MySqlCommand(command,sql);q.ExecuteNonQuery();}
void WriteRole(int id,JsonNode data){using var q=new MySqlCommand("UPDATE cn100_characters SET snapshot_json=@row WHERE character_id=@id",sql);q.Parameters.AddWithValue("row",data.ToJsonString());q.Parameters.AddWithValue("id",id);q.ExecuteNonQuery();}
JsonObject State(JsonNode row)=>JsonNode.Parse(row["StateJson"]!.GetValue<string>())!.AsObject();
JsonObject Seal(int id)=>new(){["count"]=1,["ids"]=new JsonArray(id),["w1"]=new JsonArray(2),["w2"]=new JsonArray(3)};
JsonObject Craft(int item,int upgrade,string mark)=>new(){["Item"]=item,["Upgrade"]=upgrade,["FutureProof"]=mark};
JsonObject Part(int target,int slot,int item)=>new(){["Target"]=target,["List"]=0,["Slot"]=slot,["Item"]=item,["Mark"]=0,["Period"]=0,["Ability"]=0};
long dateA=DateTimeOffset.UtcNow.ToUnixTimeSeconds()+36000,dateB=dateA+3600;
var row=Physical(role.Id);var state=State(row);
var bag=state["inventory"]!.AsArray();
for(int i=bag.Count-1;i>=0;i--)if(bag[i]![0]!.GetValue<int>() is 4 or >=12 and <=22 or 48 or 49 or 65)bag.RemoveAt(i);
bag.Add(new JsonArray(12,10401,1));bag.Add(new JsonArray(13,10401,1));bag.Add(new JsonArray(14,12400,1));
bag.Add(new JsonArray(15,10401,1));bag.Add(new JsonArray(20,10401,2));bag.Add(new JsonArray(65,14400,1));
state["inventory_expansion_stage"]=1;
state["inventory_locks"]=new JsonObject{["15"]=true};
state["equipment_lock"]=new JsonObject{["18"]=false};
state["sort_lock"]=new JsonObject{["19"]=true};
state["unsealed"]=new JsonObject{["12"]=Seal(1),["13"]=Seal(2),["14"]=Seal(3),["16"]=Seal(4),["65"]=Seal(5)};
state["durability"]=new JsonObject{["12"]=10,["13"]=20,["14"]=15,["16"]=7,["65"]=9};
state["equipment_craft"]=new JsonObject{["12"]=Craft(10401,3,"copy-a"),["13"]=Craft(10401,4,"copy-b"),["14"]=Craft(12400,5,"copy-c"),["65"]=Craft(14400,2,"legacy")};
state["change_ability"]=new JsonObject{["12"]=new JsonArray(10401,65537),["13"]=new JsonArray(10401,65538),["14"]=new JsonArray(12400,65539),["65"]=new JsonArray(14400,65540)};
state["adventure_item_expiry"]=new JsonObject{["12"]=new JsonArray(10401,dateA),["13"]=new JsonArray(10401,dateB)};
state["skill_switch_cn"]=new JsonObject{["Skill"]=0,["Parts"]=new JsonArray(Part(14,12,10401),Part(16,14,12400))};
state["personal_cargo_items"]=new JsonArray(new JsonArray(0,3027,1));
row["StateJson"]=state.ToJsonString();WriteRole(role.Id,row);
var source=new CharStore(config,log,dir);
var initialAccount=Read("SELECT snapshot_json FROM cn100_accounts WHERE account_id='baggear_test'");
var initial=new{Revision=Rev(),Globals=World(),Role=Physical(role.Id),Sibling=Physical(sibling.Id)};
var game=new GameServer(config,source,log,new AuthPending());
using var stream=new MemoryStream();
var session=new GameSession{Authed=true,Account=owner,Roster=source.ListCharacters(owner),Phase="Roster",Stream=stream,GamePort=10019,Perks=SoloPerks.Legacy,IsLoopback=true};
var dispatch=typeof(GameServer).GetMethod("DispatchAsync",Private)!;
var current=typeof(GameServer).GetMethod("CurrentPlayer",Private)!;
var unregister=typeof(GameServer).GetMethod("UnregisterOnline",Private)!;
var cases=new List<object>();
async Task<byte[][]> Call(ushort op,byte[] body){
    stream.SetLength(0);stream.Position=0;await(Task)dispatch.Invoke(game,[stream,session,"bag-gear-source",op,body])!;
    stream.Position=0;var frames=new List<byte[]>();while(stream.Position<stream.Length)frames.Add(await Wire.ReadServerFrameAsync(stream,CancellationToken.None));return frames.ToArray();
}
byte[] Move(ushort first,uint item,ushort second,uint target,uint count=0){
    var b=new byte[28];BitConverter.GetBytes(first).CopyTo(b,1);BitConverter.GetBytes(item).CopyTo(b,3);
    BitConverter.GetBytes(count).CopyTo(b,7);BitConverter.GetBytes(second).CopyTo(b,12);BitConverter.GetBytes(target).CopyTo(b,14);return b;
}
bool Frame(byte[] frame,byte cls,ushort op)=>frame[0]==cls&&BitConverter.ToUInt16(frame,1)==op;
(long Item,long Count)[] Totals(JsonNode physical)=>CharStore.GetInventory(physical.Deserialize<CharRow>()!).GroupBy(r=>r.ItemId)
    .Select(g=>(g.Key,g.Sum(r=>r.Count))).OrderBy(r=>r.Key).ToArray();
async Task Check(string name,byte[] body,uint? moved=null,bool select=false,bool fault=false,bool resync=false,bool silent=false,byte[]? switchDelta=null){
    byte[][] selection=[];
    if(select){
        if(session.Selected!=null)await Call(7,[]);
        selection=(await Call(4,[0,0])).Where(f=>Frame(f,0,13)&&f.Length>16&&f[16]==0).ToArray();
        if(!(bool)current.Invoke(game,[session])!||session.Phase!="Town"||selection.Length!=1)throw new InvalidOperationException("Source C4 gear bag projection failed");
    }
    long now=DateTimeOffset.UtcNow.ToUnixTimeSeconds();
    var before=new{Revision=Rev(),Globals=World(),Role=Physical(role.Id),Sibling=Physical(sibling.Id)};
    if(fault)Exec("CREATE TRIGGER bag_gear_fault BEFORE UPDATE ON cn100_world FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='bag gear rollback fixture'");
    byte[][] frames;
    try{frames=await Call(19,body);}finally{if(fault)Exec("DROP TRIGGER bag_gear_fault");}
    var after=new{Revision=Rev(),Globals=World(),Role=Physical(role.Id),Sibling=Physical(sibling.Id)};
    bool success=moved.HasValue;
    if(after.Revision!=before.Revision+(success?1:0)||!JsonNode.DeepEquals(before.Sibling,after.Sibling)||
        !JsonNode.DeepEquals(before.Globals,after.Globals)||(!success&&!JsonNode.DeepEquals(before.Role,after.Role)))
        throw new InvalidOperationException("Source world/role commit contract "+name);
    if(silent){if(frames.Length!=0)throw new InvalidOperationException("Source silent C19 "+name);}
    else{
        ushort from=BitConverter.ToUInt16(body,1),to=BitConverter.ToUInt16(body,12);uint item=BitConverter.ToUInt32(body,3);
        var expected=success?Packets.MoveItemspaceAck(0,from,moved!.Value,0,to):Packets.MoveItemspaceFail(2,0,0,item);
        if(frames.Length!=(success?2+(switchDelta!=null?1:0):resync?3:1)||!Frame(frames[0],1,19)||!frames[0][16..].SequenceEqual(expected)||
            ((success||resync)&&(!Frame(frames[1],0,13)||frames[1][16]!=0))||(resync&&(!Frame(frames[2],0,13)||frames[2][16]!=3))||
            (switchDelta!=null&&(!Frame(frames[2],0,1360)||!frames[2][16..].SequenceEqual(switchDelta))))
            throw new InvalidOperationException("Source C19 bag-only gear contract "+name);
    }
    if(success){
        if(!Totals(before.Role).SequenceEqual(Totals(after.Role)))throw new InvalidOperationException("Source total equipment not conserved "+name);
        var a=State(before.Role);var b=State(after.Role);
        foreach(string key in new[]{"inventory","unsealed","durability","equipment_craft","change_ability","adventure_item_expiry","skill_switch_cn"}){a.Remove(key);b.Remove(key);}
        if(!JsonNode.DeepEquals(a,b))throw new InvalidOperationException("Source unrelated character/equipment changed "+name);
    }
    cases.Add(new{Name=name,Body=body,Fault=fault,Select=select,Now=now,Before=before,After=after,Frames=frames,SelectedFrames=selection});
}
JsonObject Current()=>State(Physical(role.Id));
void SlotRef(int target,int slot){
    var parts=Current()["skill_switch_cn"]?["Parts"] as JsonArray??throw new InvalidOperationException("Source switch references lost");
    var part=parts.Single(p=>p!["Target"]!.GetValue<int>()==target)!;
    if(part["List"]!.GetValue<int>()!=0||part["Slot"]!.GetValue<int>()!=slot)
        throw new InvalidOperationException("Source switch reference wrong target="+target+" slot="+slot);
}
void CopyAt(int slot,int item,int upgrade,string mark,int seal,int durability,int ability,long? date=null){
    var st=Current();string key=slot.ToString();
    if(!JsonNode.DeepEquals(st["equipment_craft"]?[key],Craft(item,upgrade,mark))||
        !JsonNode.DeepEquals(st["unsealed"]?[key],Seal(seal))||
        st["durability"]?[key]?.GetValue<int>()!=durability||
        !JsonNode.DeepEquals(st["change_ability"]?[key],new JsonArray(item,ability))||
        (date.HasValue&&!JsonNode.DeepEquals(st["adventure_item_expiry"]?[key],new JsonArray(item,date.Value))))
        throw new InvalidOperationException("Source original equipment instance metadata slot="+slot);
}
await Check("unselected",Move(12,10401,13,10401));
await Check("locked-source",Move(15,10401,17,0),select:true);
await Check("false-key-lock-target",Move(12,10401,18,0));
await Check("sort-locked-target",Move(12,10401,19,0));
await Check("nonstackable-count",Move(12,10401,13,10401,2));
await Check("legacy-invalid-gear-stack",Move(20,10401,17,0,1));
await Check("wrong-tab",Move(12,10401,65,14400));
await Check("outside-expanded-gear-tab",Move(12,10401,49,0));
await Check("stale-src",Move(12,12400,13,10401),resync:true);
await Check("stale-dst",Move(12,10401,13,0),resync:true);
await Check("same-slot",Move(12,10401,12,10401));
await Check("same-template-swap",Move(12,10401,13,10401),moved:0);
CopyAt(12,10401,4,"copy-b",2,20,65538,dateB);CopyAt(13,10401,3,"copy-a",1,10,65537,dateA);SlotRef(14,13);
await Check("same-template-swap-again",Move(12,10401,13,10401),moved:0);
CopyAt(12,10401,3,"copy-a",1,10,65537,dateA);SlotRef(14,12);
await Check("two-distinct-equipped-templates-swap",Move(12,10401,14,12400,1),moved:0,switchDelta:[1,1,16,0,12,0]);
CopyAt(14,10401,3,"copy-a",1,10,65537,dateA);CopyAt(12,12400,5,"copy-c",3,15,65539);SlotRef(14,14);SlotRef(16,12);
await Check("repeat-stale-swap",Move(12,10401,14,12400,1),resync:true);
await Check("legacy-worn-rehome",Move(14,10401,16,0,1),moved:1);
CopyAt(16,10401,3,"copy-a",1,10,65537,dateA);SlotRef(14,16);
if(!JsonNode.DeepEquals(Current()["unsealed"]?["65552"],Seal(4))||Current()["durability"]?["65552"]?.GetValue<int>()!=7)
    throw new InvalidOperationException("Source legacy worn seal/durability not preserved");
await Check("empty-first-reverse",Move(14,uint.MaxValue,16,10401,1),moved:0);
CopyAt(14,10401,3,"copy-a",1,10,65537,dateA);SlotRef(14,14);
await Check("gear-quickbar",Move(14,10401,4,0),moved:0);
CopyAt(4,10401,3,"copy-a",1,10,65537,dateA);SlotRef(14,4);
await Check("expanded-gear-position",Move(4,10401,48,0),moved:0);
CopyAt(48,10401,3,"copy-a",1,10,65537,dateA);SlotRef(14,48);
await Check("legacy-misfiled-gear-recovery",Move(65,14400,21,0),moved:0);
CopyAt(21,14400,2,"legacy",5,9,65540);
await Check("save-failure",Move(48,10401,17,0),fault:true);
CopyAt(48,10401,3,"copy-a",1,10,65537,dateA);SlotRef(14,48);
await Check("save-retry",Move(48,10401,17,0),moved:0);
CopyAt(17,10401,3,"copy-a",1,10,65537,dateA);SlotRef(14,17);
await Check("locked-after-reselect",Move(15,10401,22,0),select:true);
await Check("stale-after-reselect",Move(48,10401,17,0),resync:true);
await Check("empty-first-explicit-reverse",Move(22,0,17,10401,1),moved:0);
CopyAt(22,10401,3,"copy-a",1,10,65537,dateA);SlotRef(14,22);SlotRef(16,12);
await Check("silent-short-body",[0,0],silent:true);
session.Stream=null;unregister.Invoke(game,[session]);
File.WriteAllBytes(output,JsonSerializer.SerializeToUtf8Bytes(new{InitialAccount=initialAccount,Initial=initial,Cases=cases}));
Console.WriteLine($"CSHARP_BAG_GEAR_MOVE_SOURCE_PASS cases={cases.Count}");
