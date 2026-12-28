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
string Required(string key)=>Environment.GetEnvironmentVariable(key)??throw new InvalidOperationException("Missing isolated environment");
bool RandomSuffix(string value,string prefix,int n)=>value.StartsWith(prefix)&&value.Length==prefix.Length+n&&value[prefix.Length..].All(c=>c is >= '0' and <= '9' or >= 'a' and <= 'f');
var sqlUser=Required("RUST_PERSONAL_CARGO_SQL_USER");
var owner=Required("RUST_PERSONAL_CARGO_TEST_ACCOUNT");
var loginPassword=Required("RUST_PERSONAL_CARGO_LOGIN_PASSWORD");
if(!RandomSuffix(sqlUser,"cn100_audit_",12)||!RandomSuffix(owner,"personal_",8)||!RandomSuffix(loginPassword,"",48)||!RandomSuffix(options.Password,"",48))
    throw new InvalidOperationException("Invalid isolated credentials");
if(options.Server!="127.0.0.1"||options.Port!=33360||options.UserID!=sqlUser||
    !options.Database.StartsWith("dnf100_personal_source_")||options.Database.Length<="dnf100_personal_source_".Length||
    !options.Database["dnf100_personal_source_".Length..].All(char.IsAsciiDigit))
    throw new InvalidOperationException("Isolated personal-cargo source schema required");
var config=new AppConfig();CharStore.InitializeMySql(config);
var log=new FileLog(Path.Combine(Path.GetDirectoryName(output)!,"source-log"));
var store=new CharStore(config,log,Path.Combine(Path.GetDirectoryName(output)!,"source-world"));
if(store.Counts()!=(0,0)||!store.CreateAccount(owner,loginPassword))throw new InvalidOperationException("Fresh source schema required");
var role=store.CreateCharacter(owner,"个人仓库",0,0,0)!;
var sibling=store.CreateCharacter(owner,"其他角色",0,1,0)!;
var capacity=typeof(CharStore).GetMethod("StackCapacity",BindingFlags.Static|BindingFlags.NonPublic)!;
foreach(long item in new long[]{10002610,10002617}){
    if((long)capacity.Invoke(null,[item])! !=1000||CharStore.CategoryRange(item).Start!=121||CharStore.IsPlainMoveMaterial(item)||CharStore.SeparateCopies(item))
        throw new InvalidOperationException("Source finite bound material contract changed "+item);
}
foreach(var (item,start,cap) in new (long Item,int Start,long Capacity)[]{(2680313,121,1000),(3019,121,int.MaxValue),(3227,233,int.MaxValue)}){
    if((long)capacity.Invoke(null,[item])! !=cap||CharStore.CategoryRange(item).Start!=start||!CharStore.IsPlainMoveMaterial(item)||!AccountCargoPolicy.Allows(item,false))
        throw new InvalidOperationException("Pinned catalog representative changed "+item);
}
foreach(long item in new long[]{8474,1107,1113}){
    if(!RegularPotions.Items.TryGetValue(item,out var potion)||potion.Keep||potion.Title!=0||potion.Second!=0||
       RegularPotions.RequiresSeparateAction(item)||CharStore.CategoryRange(item)!=(65,120)||
       (long)capacity.Invoke(null,[item])! !=int.MaxValue||CharStore.SeparateCopies(item)||CharStore.VoucherDays(item)!=0||
       CharStore.DailyShopItem(item)||CharStore.SpecialWeekly(item)||CharStore.MondayCashItem(item)||CharStore.MonthlyCashItem(item)||
       (bool)typeof(CharStore).GetMethod("RaidWeeklyItem",BindingFlags.Static|BindingFlags.NonPublic)!.Invoke(null,[item])!||
       (bool)typeof(CharStore).GetMethod("SharedStone",BindingFlags.Static|BindingFlags.NonPublic)!.Invoke(null,[item])!)
        throw new InvalidOperationException("Ordinary recovery source metadata changed");
}
var seed=JsonNode.Parse(role.StateJson)!.AsObject();
var bag=seed["inventory"]!.AsArray();
for(int i=bag.Count-1;i>=0;i--){
    int slot=bag[i]![0]!.GetValue<int>();
    if(slot is 12 or 13 or 14 or 15 or 16 or 25 or 26 or 27 or 65 or 66 or 67 or 68 or 70 or 72 or 73 or >=80 and <=84 or >=121 and <=134 or >=235 and <=236)bag.RemoveAt(i);
}
bag.Add(new JsonArray(80,8474,6));bag.Add(new JsonArray(81,1107,8));bag.Add(new JsonArray(82,1113,9));bag.Add(new JsonArray(83,1113,2));
bag.Add(new JsonArray(65,6002,6));bag.Add(new JsonArray(121,3027,10));bag.Add(new JsonArray(122,3030,8));
bag.Add(new JsonArray(125,10002610,1000));bag.Add(new JsonArray(126,10002610,10));bag.Add(new JsonArray(128,10002617,30));
bag.Add(new JsonArray(130,2680313,1000));bag.Add(new JsonArray(131,2680313,5));bag.Add(new JsonArray(132,3019,7));bag.Add(new JsonArray(235,3227,12));
seed["personal_cargo_items"]=new JsonArray(new JsonArray(0,3027,5),new JsonArray(2,3142,7));
bag.Add(new JsonArray(12,10401,1));bag.Add(new JsonArray(13,10401,1));
bag.Add(new JsonArray(14,10401,1));bag.Add(new JsonArray(15,10401,1));
var gearFixtures=new (ushort Slot,uint Item,int Wear,int Durability)[]{(25,14000,12,21),(26,20000,21,0),(27,27000,11,45)};
foreach(var g in gearFixtures){
    if(!CharStore.IsKnownEquipment(g.Item)||!CharStore.SeparateCopies(g.Item)||CharStore.CategoryRange(g.Item).Start!=9||
       EquipmentMetadata.WornSlot(g.Item)!=g.Wear||EquipmentMetadata.Rarity(g.Item) is <0 or >1||
       AccountCargoPolicy.Binding(g.Item)!="[free]"||CharStore.VoucherDays(g.Item)!=0||RepairCatalog.MaxDurability((int)g.Item)!=g.Durability)
        throw new InvalidOperationException("Source ordinary gear fixture changed");
    bag.Add(new JsonArray(g.Slot,g.Item,1));
}
var equipment=seed["equipment"]!.AsArray();
for(int i=equipment.Count-1;i>=0;i--)if(equipment[i]![0]!.GetValue<int>()==16)equipment.RemoveAt(i);
equipment.Add(new JsonArray(16,10401));
JsonObject Seal(int id)=>new(){["count"]=1,["ids"]=new JsonArray(id),["w1"]=new JsonArray(2),["w2"]=new JsonArray(3)};
seed["unsealed"]=new JsonObject{["12"]=Seal(1),["16"]=Seal(2),["131076"]=Seal(3)};
seed["durability"]=new JsonObject{["12"]=10,["16"]=8,["131076"]=9,["25"]=11,["27"]=17};
seed["equipment_craft"]=new JsonObject{["12"]=new JsonObject{["Item"]=10401,["Upgrade"]=3},
    ["14"]=new JsonObject{["Item"]=10401,["GrowthUntil"]=DateTimeOffset.UtcNow.ToUnixTimeSeconds()+36000},
    ["131076"]=new JsonObject{["Item"]=10401,["Upgrade"]=1}};
seed["change_ability"]=new JsonObject{["12"]=new JsonArray(10401,65537),["131076"]=new JsonArray(10401,65538)};
seed["inventory_locks"]=new JsonObject{["15"]=true,["71"]=true,["72"]=true,["131077"]=true,["83"]=true};
const int prototype=10302653;
long deadlineA=DateTimeOffset.UtcNow.ToUnixTimeSeconds()+36000;
long deadlineB=deadlineA+3600,deadlineC=deadlineA+7200,expired=deadlineA-72000;
bag.Add(new JsonArray(66,prototype,1));bag.Add(new JsonArray(67,prototype,2));
bag.Add(new JsonArray(68,prototype,1));bag.Add(new JsonArray(70,prototype,1));
bag.Add(new JsonArray(72,prototype,1));
var cargo=seed["personal_cargo_items"]!.AsArray();
cargo.Add(new JsonArray(5,prototype,1));cargo.Add(new JsonArray(6,prototype,2));cargo.Add(new JsonArray(7,prototype,1));
seed["adventure_item_expiry"]=new JsonObject{["66"]=new JsonArray(prototype,deadlineA),
    ["67"]=new JsonArray(prototype,deadlineB),["70"]=new JsonArray(prototype,expired),
    ["72"]=new JsonArray(prototype,deadlineA),["131077"]=new JsonArray(prototype,deadlineA),
    ["131078"]=new JsonArray(prototype,deadlineC),["131079"]=new JsonArray(prototype,expired)};
role=(CharRow?)typeof(CharStore).GetMethod("CommitCharacterState",Private,null,[typeof(CharRow),typeof(string)],null)!.Invoke(store,[role,seed.ToJsonString()])??throw new InvalidOperationException("Source seed failed");
using var sql=new MySqlConnection(connection);sql.Open();
JsonNode Read(string command){using var q=new MySqlCommand(command,sql);return JsonNode.Parse((string)q.ExecuteScalar()!)!;}
JsonNode Physical(int id)=>Read("SELECT snapshot_json FROM cn100_characters WHERE character_id="+id);
long Rev(){using var cmd=new MySqlCommand("SELECT revision FROM cn100_world WHERE singleton=1",sql);return Convert.ToInt64(cmd.ExecuteScalar());}
JsonNode World()=>Read("SELECT globals_json FROM cn100_world WHERE singleton=1");
JsonNode initialAccount;
using(var accountQuery=new MySqlCommand("SELECT snapshot_json FROM cn100_accounts WHERE account_id=@owner",sql)){
    accountQuery.Parameters.AddWithValue("@owner",owner);
    initialAccount=JsonNode.Parse((string)accountQuery.ExecuteScalar()!)!;
}
var initial=new{Revision=Rev(),Globals=World(),Role=Physical(role.Id),Sibling=Physical(sibling.Id)};
void Exec(string command){using var q=new MySqlCommand(command,sql);q.ExecuteNonQuery();}
var game=new GameServer(config,store,log,new AuthPending());
using var stream=new MemoryStream();
var session=new GameSession{Authed=true,Account=owner,Roster=store.ListCharacters(owner),Phase="Roster",Stream=stream,GamePort=10019,Perks=SoloPerks.Legacy,IsLoopback=true};
var dispatch=typeof(GameServer).GetMethod("DispatchAsync",Private)!;
var current=typeof(GameServer).GetMethod("CurrentPlayer",Private)!;
var unregister=typeof(GameServer).GetMethod("UnregisterOnline",Private)!;
var cases=new List<object>();
async Task<byte[][]> Call(ushort op,byte[] body){
    stream.SetLength(0);stream.Position=0;await(Task)dispatch.Invoke(game,[stream,session,"personal-cargo-source",op,body])!;
    stream.Position=0;var frames=new List<byte[]>();while(stream.Position<stream.Length)frames.Add(await Wire.ReadServerFrameAsync(stream,CancellationToken.None));return frames.ToArray();
}
byte[] Move(byte from,ushort source,uint item,uint count,byte to,ushort target){
    var b=new List<byte>{from};b.AddRange(BitConverter.GetBytes(source));b.AddRange(BitConverter.GetBytes(item));b.AddRange(BitConverter.GetBytes(count));
    b.Add(to);b.AddRange(BitConverter.GetBytes(target));b.AddRange(new byte[14]);return b.ToArray();
}
await Call(4,[0,0]);if(!(bool)current.Invoke(game,[session])!||session.Phase!="Town")throw new InvalidOperationException("Source C4 failed");
async Task Check(string name,byte[] body,bool fault=false,bool reselect=false,bool? success=null){
    Console.WriteLine("PERSONAL_CARGO_CASE "+name);
    if(reselect){await Call(7,[]);await Call(4,[0,0]);if(!(bool)current.Invoke(game,[session])!)throw new InvalidOperationException("Source reselect failed");}
    long now=DateTimeOffset.UtcNow.ToUnixTimeSeconds();
    var before=new{Revision=Rev(),Role=Physical(role.Id),Sibling=Physical(sibling.Id)};
    if(fault)Exec("CREATE TRIGGER personal_cargo_fault BEFORE UPDATE ON cn100_world FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='personal rollback fixture'");
    byte[][] frames;
    try{frames=await Call(19,body);}finally{if(fault)Exec("DROP TRIGGER personal_cargo_fault");}
    var after=new{Revision=Rev(),Role=Physical(role.Id),Sibling=Physical(sibling.Id)};
    if(success.HasValue){
        if(frames.Length==0||frames[0].Length<17||frames[0][16]!=(success.Value?1:0)||
            after.Revision!=before.Revision+(success.Value?1:0)||
            !JsonNode.DeepEquals(before.Sibling,after.Sibling)||
            (!success.Value&&!JsonNode.DeepEquals(before.Role,after.Role)))
            throw new InvalidOperationException("Source outcome mismatch "+name);
    }
    cases.Add(new{Name=name,Body=body,Fault=fault,Reselect=reselect,Now=now,Before=before,After=after,Frames=frames});
}
await Check("prototype-expired-bag",Move(0,70,prototype,1,2,4),success:false);
await Check("prototype-expired-cargo",Move(2,7,prototype,1,0,73),success:false);
await Check("deposit-stack",Move(0,121,3027,3,2,0));
await Check("deposit-auto-stack",Move(0,121,3027,2,2,ushort.MaxValue));
await Check("deposit-stale-count-resync",Move(0,121,3027,99,2,0));
await Check("deposit-wrong-template",Move(0,121,3030,2,2,0));
await Check("deposit-full-remove",Move(0,122,3030,8,2,1));
await Check("withdraw-plain-redirect",Move(2,0,3027,4,0,123));
await Check("withdraw-auto-place",Move(2,1,3030,8,0,ushort.MaxValue));
await Check("withdraw-partial-place",Move(2,2,3142,2,0,124));
await Check("deposit-consumable",Move(0,65,6002,3,2,ushort.MaxValue));
await Check("withdraw-auto-existing",Move(2,1,6002,2,0,ushort.MaxValue));
await Check("deposit-incompatible-target",Move(0,65,6002,2,2,0));
await Check("deposit-zero-count",Move(0,65,6002,0,2,3));
await Check("deposit-out-of-capacity",Move(0,65,6002,1,2,8));
await Check("deposit-failed-save",Move(0,65,6002,2,2,1),fault:true);
await Check("deposit-after-failed-save",Move(0,65,6002,2,2,1));
await Check("withdraw-reselect",Move(2,1,6002,1,0,65),reselect:true);
await Check("silent-short-body",[0,2]);
await Check("gear-locked-bag",Move(0,15,10401,1,2,4));
await Check("gear-locked-cargo",Move(0,12,10401,1,2,5));
await Check("gear-temporary-rejected",Move(0,14,10401,1,2,4));
await Check("gear-deposit-stale-count",Move(0,12,10401,2,2,4));
await Check("gear-deposit-rollback",Move(0,12,10401,1,2,4),fault:true);
await Check("gear-deposit-with-attributes",Move(0,12,10401,1,2,4));
await Check("gear-no-stack",Move(0,13,10401,1,2,4));
await Check("gear-deposit-auto",Move(0,13,10401,1,2,ushort.MaxValue));
await Check("gear-withdraw-wrong-tab",Move(2,4,10401,1,0,65));
await Check("gear-withdraw-legacy-worn",Move(2,4,10401,1,0,16),reselect:true);
await Check("gear-withdraw-auto",Move(2,3,10401,1,0,ushort.MaxValue));
foreach(var g in gearFixtures){
    await Check($"ordinary-gear-{g.Wear}-rollback",Move(0,g.Slot,g.Item,1,2,4),fault:true,success:false);
    await Check($"ordinary-gear-{g.Wear}-deposit",Move(0,g.Slot,g.Item,1,2,4),success:true);
    await Check($"ordinary-gear-{g.Wear}-withdraw",Move(2,4,g.Item,1,0,g.Slot),reselect:true,success:true);
    var currentState=JsonNode.Parse(Physical(role.Id)["StateJson"]!.GetValue<string>())!;
    var bagRow=currentState["inventory"]!.AsArray().Single(r=>r![0]!.GetValue<int>()==g.Slot)!;
    if(bagRow[1]!.GetValue<long>()!=g.Item||bagRow[2]!.GetValue<long>()!=1||
        (g.Durability==0?currentState["durability"]![g.Slot.ToString()]!=null:
            currentState["durability"]![g.Slot.ToString()]!.GetValue<int>()!=(g.Slot==25?11:17)))
        throw new InvalidOperationException("Source ordinary instance round trip mismatch");
}
void Dates(string name,params (int Slot,long? Deadline)[] checks){
    var physical=JsonNode.Parse(Physical(role.Id)["StateJson"]!.GetValue<string>())!.AsObject();
    foreach(var (slot,deadline) in checks){
        var actual=physical["adventure_item_expiry"]?[slot.ToString()];
        var expected=deadline.HasValue?new JsonArray(prototype,deadline.Value):null;
        if(!JsonNode.DeepEquals(actual,expected))throw new InvalidOperationException("Source expiry mismatch "+name+" slot="+slot);
    }
}
await Check("prototype-locked-bag-source",Move(0,72,prototype,1,2,4),success:false);
await Check("prototype-locked-cargo-target",Move(0,66,prototype,1,2,5),success:false);
await Check("prototype-locked-cargo-source",Move(2,5,prototype,1,0,73),success:false);
await Check("prototype-locked-bag-target",Move(2,6,prototype,1,0,71),success:false);
await Check("prototype-wrong-tab",Move(2,6,prototype,1,0,9),success:false);
await Check("prototype-closed-slot",Move(0,66,prototype,1,2,8),success:false);
await Check("prototype-over-capacity",Move(0,67,prototype,2,2,4),success:false);
await Check("prototype-single-deposit",Move(0,66,prototype,1,2,4),success:true);
Dates("single deposit",(66,null),(131076,deadlineA));
await Check("prototype-single-withdraw",Move(2,4,prototype,1,0,66),reselect:true,success:true);
Dates("single withdraw",(66,deadlineA),(131076,null));
await Check("prototype-split-rollback",Move(0,67,prototype,1,2,4),fault:true,success:false);
Dates("rollback",(67,deadlineB),(131076,null));
await Check("prototype-legacy-bag-split",Move(0,67,prototype,1,2,4),success:true);
Dates("legacy bag split",(67,deadlineB),(131076,deadlineB));
await Check("prototype-legacy-cargo-split",Move(2,6,prototype,1,0,73),reselect:true,success:true);
Dates("legacy cargo split",(73,deadlineC),(131078,deadlineC));
await Check("prototype-cannot-merge",Move(0,67,prototype,1,2,4),success:false);
Dates("cannot merge",(67,deadlineB),(131076,deadlineB));
await Check("prototype-remainder-deposit",Move(0,67,prototype,1,2,3),success:true);
Dates("remainder",(67,null),(131075,deadlineB),(131076,deadlineB));
await Check("prototype-unstamped-auto-deposit",Move(0,68,prototype,1,2,ushort.MaxValue),success:true);
Dates("unstamped deposit",(68,null),(131079,null));
await Check("prototype-unstamped-withdraw",Move(2,7,prototype,1,0,68),reselect:true,success:true);
Dates("unstamped withdraw",(68,null),(131079,null));
long BagCount(int slot,long item)=>CharStore.GetInventory(store.FindCharacter(role.Id)).Where(r=>r.Slot==slot&&r.ItemId==item).Sum(r=>r.Count);
long CargoCount(int slot,long item)=>CharStore.GetPersonalCargo(store.FindCharacter(role.Id)).Where(r=>r.Slot==slot&&r.ItemId==item).Sum(r=>r.Count);
await Check("finite-material-deposit-at-cap",Move(0,125,10002610,1000,2,7),success:true);
if(CargoCount(7,10002610)!=1000||BagCount(125,10002610)!=0)throw new InvalidOperationException("Source finite deposit conservation");
await Check("finite-material-deposit-over-cap",Move(0,126,10002610,1,2,7),success:false);
await Check("finite-material-withdraw-large-split",Move(2,7,10002610,990,0,125),success:true);
await Check("finite-material-withdraw-existing-stack",Move(2,7,10002610,5,0,126),success:true);
await Check("finite-material-explicit-no-redirect",Move(2,7,10002610,5,0,127),success:true);
if(BagCount(125,10002610)!=990||BagCount(126,10002610)!=15||BagCount(127,10002610)!=5||CargoCount(7,10002610)!=0)
    throw new InvalidOperationException("Source finite nonplain withdrawal conservation");
await Check("finite-second-material-deposit",Move(0,128,10002617,20,2,7),success:true);
await Check("finite-second-material-withdraw-no-redirect",Move(2,7,10002617,10,0,129),success:true);
if(BagCount(128,10002617)!=10||BagCount(129,10002617)!=10||CargoCount(7,10002617)!=10)
    throw new InvalidOperationException("Source second finite material conservation");
await Check("catalog-drain-fixture",Move(2,7,10002617,10,0,129),success:true);
await Check("catalog-finite-deposit-at-cap",Move(0,130,2680313,1000,2,7),success:true);
await Check("catalog-finite-deposit-over-cap",Move(0,131,2680313,1,2,7),success:false);
await Check("catalog-finite-withdraw-redirect",Move(2,7,2680313,990,0,130),success:true);
if(BagCount(130,2680313)!=0||BagCount(131,2680313)!=995||CargoCount(7,2680313)!=10)
    throw new InvalidOperationException("Source catalog finite redirect conservation");
await Check("catalog-finite-fill-existing",Move(2,7,2680313,5,0,131),success:true);
await Check("catalog-finite-empty-fallback",Move(2,7,2680313,5,0,130),success:true);
if(BagCount(130,2680313)!=5||BagCount(131,2680313)!=1000||CargoCount(7,2680313)!=0)
    throw new InvalidOperationException("Source catalog finite fallback conservation");
await Check("catalog-material-deposit",Move(0,132,3019,3,2,7),success:true);
await Check("catalog-material-redirect",Move(2,7,3019,2,0,133),success:true);
await Check("catalog-material-drain",Move(2,7,3019,1,0,132),success:true);
if(BagCount(132,3019)!=7||BagCount(133,3019)!=0||CargoCount(7,3019)!=0)
    throw new InvalidOperationException("Source catalog material conservation");
await Check("catalog-expert-deposit",Move(0,235,3227,5,2,7),success:true);
await Check("catalog-expert-redirect",Move(2,7,3227,2,0,236),success:true);
if(BagCount(235,3227)!=9||BagCount(236,3227)!=0||CargoCount(7,3227)!=3)
    throw new InvalidOperationException("Source catalog expert material conservation");
await Check("recovery-drain-existing",Move(2,7,3227,3,0,235),success:true);
await Check("recovery-locked-source",Move(0,83,1113,1,2,7),success:false);
await Check("recovery-closed-cargo",Move(0,80,8474,1,2,8),success:false);
await Check("recovery-rollback",Move(0,80,8474,2,2,7),fault:true,success:false);
await Check("recovery-partial-deposit",Move(0,80,8474,2,2,7),success:true);
await Check("recovery-stale-count",Move(0,80,8474,99,2,7),success:false);
await Check("recovery-wrong-bag-tab",Move(2,7,8474,1,0,121),success:false);
await Check("recovery-empty-explicit-withdraw",Move(2,7,8474,1,0,84),success:true);
await Check("recovery-return-existing",Move(2,7,8474,1,0,80),reselect:true,success:true);
if(BagCount(80,8474)!=5||BagCount(84,8474)!=1||CargoCount(7,8474)!=0)throw new InvalidOperationException("Recovery partial conservation");
await Check("recovery-hp-deposit",Move(0,81,1107,8,2,7),success:true);
await Check("recovery-hp-withdraw",Move(2,7,1107,8,0,81),success:true);
await Check("recovery-mp-deposit",Move(0,82,1113,9,2,7),success:true);
await Check("recovery-mp-incompatible-lock",Move(2,7,1113,1,0,83),success:false);
await Check("recovery-mp-withdraw",Move(2,7,1113,9,0,82),success:true);
if(BagCount(81,1107)!=8||BagCount(82,1113)!=9||BagCount(83,1113)!=2||CargoCount(7,1113)!=0)
    throw new InvalidOperationException("Recovery HP/MP final conservation");
session.Stream=null;unregister.Invoke(game,[session]);
File.WriteAllBytes(output,JsonSerializer.SerializeToUtf8Bytes(new{InitialAccount=initialAccount,Initial=initial,Cases=cases}));
Console.WriteLine($"CSHARP_PERSONAL_CARGO_SOURCE_PASS cases={cases.Count}");
