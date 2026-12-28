using System.Reflection;
using System.IO.Compression;
using System.Text;
using System.Text.Json;
using System.Text.Json.Nodes;
using FreshRoot;
using MySqlConnector;

const BindingFlags Private = BindingFlags.Instance | BindingFlags.NonPublic;
if (args.Length != 1) throw new ArgumentException("Expected one output path.");
Encoding.RegisterProvider(CodePagesEncodingProvider.Instance);
var connection = Environment.GetEnvironmentVariable("CN100_MYSQL_CONNECTION")
    ?? throw new InvalidOperationException("Isolated source schema required");
var options = new MySqlConnectionStringBuilder(connection);
string Required(string key)=>Environment.GetEnvironmentVariable(key)??throw new InvalidOperationException("Missing isolated fixture environment");
bool RandomSuffix(string value,string prefix,int n)=>value.StartsWith(prefix)&&value.Length==prefix.Length+n&&value[prefix.Length..].All(c=>c is >= '0' and <= '9' or >= 'a' and <= 'f');
var sqlUser=Required("RUST_MAILBOX_SQL_USER");
var account=Required("RUST_MAILBOX_TEST_ACCOUNT");
var loginPassword=Required("RUST_MAILBOX_LOGIN_PASSWORD");
var otherAccount=Required("RUST_MAILBOX_OTHER_ACCOUNT");
var otherPassword=Required("RUST_MAILBOX_OTHER_PASSWORD");
if(!RandomSuffix(otherAccount,"mailforeign_",8)||!RandomSuffix(otherPassword,"",48)||otherAccount==account)
    throw new InvalidOperationException("Independent isolated mail owner required");
if (!RandomSuffix(sqlUser,"cn100_audit_",12)||!RandomSuffix(account,"mailbox_",8)||!RandomSuffix(loginPassword,"",48)||!RandomSuffix(options.Password,"",48))
    throw new InvalidOperationException("Invalid isolated credentials");
if (options.Server != "127.0.0.1" || options.Port != 33360 || options.UserID != sqlUser ||
    !options.Database.StartsWith("dnf100_mail_source_") || options.Database.Length <= "dnf100_mail_source_".Length ||
    !options.Database["dnf100_mail_source_".Length..].All(char.IsAsciiDigit))
    throw new InvalidOperationException("Dedicated mailbox fixture required");
var output = Path.GetFullPath(args[0]);
Directory.CreateDirectory(Path.GetDirectoryName(output)!);
var config = new AppConfig();
CharStore.InitializeMySql(config);
var log = new FileLog(Path.Combine(Path.GetDirectoryName(output)!, "source-log"));
var store = new CharStore(config, log, Path.Combine(Path.GetDirectoryName(output)!, "source-world"));
if (store.Counts() != (0, 0) || !store.CreateAccount(account, loginPassword))
    throw new InvalidOperationException("Empty fixture required");
var role = store.CreateCharacter(account, "邮箱测试", 0, 0, 0)!;
if(role == null) throw new InvalidOperationException("Source create failed");
var sibling=store.CreateCharacter(account, "邮箱同账号", 0, 1, 0) ?? throw new InvalidOperationException("Source sibling creation");
if(!store.CreateAccount(otherAccount,otherPassword))throw new InvalidOperationException("Independent mail owner creation failed");
var other=store.CreateCharacter(otherAccount,"邮箱异户",0,0,0)??throw new InvalidOperationException("Independent recipient creation failed");
var seed=JsonNode.Parse(role.StateJson)!.AsObject();
var bag=seed["inventory"]!.AsArray();for(int i=bag.Count-1;i>=0;i--){var slot=bag[i]![0]!.GetValue<int>();if(slot is >=121 and <=152 or 235 or 90 or 91)bag.RemoveAt(i);}
bag.Add(new JsonArray(90,1107,int.MaxValue-4L));bag.Add(new JsonArray(91,8474,1));
bag.Add(new JsonArray(121,10002610,997));bag.Add(new JsonArray(122,10002617,990));
bag.Add(new JsonArray(123,2680313,997));bag.Add(new JsonArray(124,3019,2));bag.Add(new JsonArray(235,3227,4));
for(int slot=125;slot<152;slot++)bag.Add(new JsonArray(slot,3142,10));
// Dedicated, source-validated stock with only two cells free.
const long rawStoneId=100400000;
if(!CharStore.IsTalisman(rawStoneId)||CharStore.IsRune(rawStoneId))
    throw new InvalidOperationException("Original dedicated class changed");
var stoneName=typeof(GameServer).GetMethod("PassGrantName",BindingFlags.Static|BindingFlags.NonPublic)!;
var stoneFailureName=typeof(GameServer).GetMethod("FestivalName",BindingFlags.Static|BindingFlags.NonPublic)!;
if((string)stoneName.Invoke(null,[rawStoneId])! != $"物品 {rawStoneId}" ||
   (string)stoneFailureName.Invoke(null,[rawStoneId])! != $"物品 {rawStoneId}")
    throw new InvalidOperationException("Original stone receipt name changed");
var stones=new JsonArray();
for(int slot=0;slot<78;slot++)stones.Add(JsonSerializer.SerializeToNode(new {Slot=slot,Item=(uint)rawStoneId,Sockets=new byte[]{1,2,3}}));
seed["talisman_inventory"]=stones;
const long petFood=24;
foreach(long food in new long[]{24,25,26})
    if(!GiftCatalog.IsCreatureConsumable(food)||PetProgress.Known(food)||GiftCatalog.IsCreatureArtifact(food) ||
       (string)stoneFailureName.Invoke(null,[food])! != $"物品 {food}")
        throw new InvalidOperationException("Original plain pet food classification/name changed");
const long plainGear=10401;
// Every admitted template is checked against the same real original source
// categories (not only the four representative attachments below).
int admittedGear=0;
var tradeableGear=typeof(GameServer).GetMethod("IsTradeableItem",BindingFlags.Static|BindingFlags.NonPublic)!;
using var compressed=File.OpenRead(Required("RUST_MAILBOX_GEAR_CATALOG"));
using var catalogStream=new GZipStream(compressed,CompressionMode.Decompress);
using var catalogReader=new StreamReader(catalogStream);
if(catalogReader.ReadLine()!="schema=1"||catalogReader.ReadLine()!="source_commit=68d38fbd5e2a26e6cbef6a500325a27299ddac1f"||catalogReader.ReadLine()!="item\tinternal\tdurability")
    throw new InvalidOperationException("Ordinary mail catalog header");
long lastGear=0;
var gearCounts=new Dictionary<int,int>();
while(catalogReader.ReadLine() is string line){
    var fields=line.Split('\t');
    long gear=long.Parse(fields[0]);
    int slot=int.Parse(fields[1]), durability=int.Parse(fields[2]);
    if(fields.Length!=3||gear<=lastGear||gear<10000||gear>=1000000||
       !CharStore.IsKnownEquipment(gear)||!CharStore.SeparateCopies(gear)||
       CharStore.CategoryRange(gear).Start!=9 || EquipmentMetadata.Rarity(gear) is <0 or >1 ||
       EquipmentMetadata.WornSlot(gear)!=slot || AccountCargoPolicy.Binding(gear)!="[free]" ||
       CharStore.VoucherDays(gear)!=0 || RepairCatalog.MaxDurability((int)gear)!=durability ||
       (slot is >=21 and <=23?durability!=0:slot is <11 or >16||durability<=0) ||
       !(bool)tradeableGear.Invoke(null,new object[]{gear,""})! ||
       AdventureRules.Currency(gear)!=TeamCurrency.None||JadeInventory.IsJade(gear)||JadeInventory.IsCompass(gear)||
       CharStore.IsRune(gear)||CharStore.IsTalisman(gear)||PetProgress.Known(gear)||GiftCatalog.IsCreatureArtifact(gear)||
       GiftCatalog.IsCreatureConsumable(gear)||CharStore.AvatarWornSlot(gear)>=0||MedalDaphne.Dedicated(gear)||
       (string)stoneName.Invoke(null,[gear])! != $"物品 {gear}" ||
       (string)stoneFailureName.Invoke(null,[gear])! != $"物品 {gear}")
        throw new InvalidOperationException("Original ordinary equipment classification/name changed: "+gear);
    admittedGear++;lastGear=gear;
    gearCounts[slot]=gearCounts.GetValueOrDefault(slot)+1;
}
if(admittedGear!=2834||gearCounts.Where(p=>p.Key is >=21 and <=23).Sum(p=>p.Value)!=195||gearCounts[11]!=1152)
    throw new InvalidOperationException("Source ordinary gear group size changed");
Console.WriteLine($"CSHARP_PLAIN_MAIL_GEAR_CATALOG_PASS templates={admittedGear} accessories=195 weapons=1152 armor=1487");
for(int i=bag.Count-1;i>=0;i--){int slot=bag[i]![0]!.GetValue<int>();if(slot is >=9 and <=64)bag.RemoveAt(i);}
for(int slot=9;slot<=24;slot++)bag.Add(new JsonArray(slot,plainGear,1));
long gearExpiry=DateTimeOffset.UtcNow.ToUnixTimeSeconds()+604800;
seed["inventory_locks"]=new JsonObject{["9"]=true,["38"]=true,["91"]=true};
seed["durability"]=new JsonObject{["9"]=10,["10"]=8};
seed["equipment_craft"]=new JsonObject{["9"]=new JsonObject{["Item"]=plainGear,["Upgrade"]=3},
    ["10"]=new JsonObject{["Item"]=plainGear,["GrowthUntil"]=gearExpiry}};
seed["unsealed"]=new JsonObject{["9"]=new JsonObject{["count"]=1,["ids"]=new JsonArray(1),["w1"]=new JsonArray(2),["w2"]=new JsonArray(3)}};
seed["change_ability"]=new JsonObject{["9"]=new JsonArray(plainGear,65537)};
var foodInventory=new JsonArray();
for(int slot=216;slot<271;slot++){
    if(!PetInventory.IsFoodSlot(slot))throw new InvalidOperationException("Source food slot changed");
    foodInventory.Add(JsonSerializer.SerializeToNode(new PetItem(slot,(uint)(25+slot%2),7)));
}
seed["pet_inventory"]=foodInventory;
role=(CharRow?)typeof(CharStore).GetMethod("CommitCharacterState",Private,null,[typeof(CharRow),typeof(string)],null)!.Invoke(store,[role,seed.ToJsonString()])??throw new InvalidOperationException("Full bag setup rejected");
long now = DateTimeOffset.UtcNow.ToUnixTimeSeconds();
JsonObject Letter(ulong id, int to, long created, long expiry, long gold=0, long cera=0, long item=0, bool claimed=false)
{
    var items = new JsonArray();
    if (item > 0) items.Add(JsonSerializer.SerializeToNode(new
        { RawItem=(byte[]?)null, Transfer=(object?)null, ItemId=item, Count=3L, Claimed=claimed }));
    return JsonSerializer.SerializeToNode(new {
        Id=id, ToCharId=to, ToAccount=account, Sender="邮箱测试", Title="验收",
        Body="正文", Gold=gold, Cera=cera, Items=items, CreatedAt=created, ExpiresAt=expiry,
        Read=false, Claimed=claimed, GoldClaimed=false, Saved=false
    })!.AsObject();
}
var mails = new JsonArray(
    Letter(1,role.Id,now-1,now+100000,10,0,101030782),
    Letter(2,role.Id,now-2,now+100000,0,20),
    Letter(3,role.Id,now-3,now+100000),
    Letter(4,role.Id,now-4,now+100000,item:63000),
    Letter(5,role.Id,now-5,now+100000,item:3030,claimed:true),
    Letter(6,role.Id+1,now-6,now+100000,10),
    Letter(7,role.Id,now-10,now-1,10)
);
for(ulong k=8;k<58;k++) mails.Add(Letter(k,role.Id,now-(long)k,now+100000));
mails.Add(Letter(58,role.Id,now-58,now+100000,15));
mails.Add(Letter(59,role.Id,now-59,now+100000,0,25));
mails.Add(Letter(60,role.Id,now-60,now+100000,100,2));
mails.Add(Letter(61,role.Id,now-61,now+100000,2147483647));
mails.Add(Letter(62,role.Id,now-62,now+100000,item:3030));
mails.Add(Letter(63,role.Id,now-63,now+100000,5,0,6002));
var multi=Letter(64,role.Id,now-64,now+100000,9,3,3142);
multi["Items"]!.AsArray().Add(JsonSerializer.SerializeToNode(new{RawItem=(byte[]?)null,Transfer=(object?)null,ItemId=3610L,Count=2L,Claimed=false}));mails.Add(multi);
var whole=Letter(65,role.Id,now-65,now+100000,3,0,6004);
whole["Items"]!.AsArray().Add(JsonSerializer.SerializeToNode(new{RawItem=(byte[]?)null,Transfer=(object?)null,ItemId=3142L,Count=4L,Claimed=false}));mails.Add(whole);
var invalid=Letter(66,role.Id,now-66,now+100000,item:3142);invalid["Items"]![0]!["Count"]=2147483648L;mails.Add(invalid);
mails.Add(Letter(67,role.Id,now-67,now+100000,item:3027));
mails.Add(Letter(68,role.Id,now-68,now+100000,item:6002));
var cap=typeof(CharStore).GetMethod("StackCapacity",BindingFlags.Static|BindingFlags.NonPublic)!;
foreach(long item in new long[]{10002610,10002617})
    if((long)cap.Invoke(null,[item])! !=1000||CharStore.CategoryRange(item).Start!=121||CharStore.SeparateCopies(item))
        throw new InvalidOperationException("Source finite material boundary changed "+item);
foreach(var (id,item,count) in new (ulong Id,long Item,long Count)[]{(69,10002610,3),(70,10002610,1),(71,10002617,10),(72,10002617,1001)}){
    var message=Letter(id,role.Id,now-(long)id,now+100000,item:item);message["Items"]![0]!["Count"]=count;mails.Add(message);
}

foreach(var (id,item,count) in new (ulong Id,long Item,long Count)[]{(73,2680313,3),(74,2680313,1),(75,2680313,1001),(76,3019,5),(77,3227,3),(78,3227,1)}){
    if(!CharStore.IsPlainMoveMaterial(item))throw new InvalidOperationException("Source plain mail representative changed");
    var message=Letter(id,role.Id,now-(long)id,now+100000,item:item);message["Items"]![0]!["Count"]=count;mails.Add(message);
}
foreach(var (id,camps) in new (ulong Id,byte[] Camps)[]{(79,[5,3,1]),(80,[2,2,1]),(81,[4,2,5]),(82,[1,3,4]),(83,[1,2,4]),(84,[2,4,5])}){
    var message=Letter(id,id==84?sibling.Id:role.Id,now-(long)id,id==83?now-1:now+100000,item:rawStoneId);
    byte[] raw=new byte[153];BitConverter.GetBytes((uint)rawStoneId).CopyTo(raw,2);
    BitConverter.GetBytes(999999998u).CopyTo(raw,6);camps.CopyTo(raw,114);
    message["Items"]![0]!["Count"]=1L;
    message["Items"]![0]!["RawItem"]=JsonSerializer.SerializeToNode(raw);
    mails.Add(message);
}
foreach(var (id,count) in new (ulong Id,long Count)[]{(85,1),(86,int.MaxValue-1L),(87,1),(88,1),(89,1),(90,2147483648L)}){
    var message=Letter(id,id==89?sibling.Id:role.Id,now-(long)id,id==88?now-1:now+100000,item:petFood);
    message["Items"]![0]!["Count"]=count;
    mails.Add(message);
}
foreach(var (id,food,count) in new (ulong Id,long Food,long Count)[]{(91,25,int.MaxValue-7L),(92,25,1),(93,26,5),(94,26,int.MaxValue-12L),(95,26,1),(96,25,1),(97,26,1)}){
    var message=Letter(id,id==97?sibling.Id:role.Id,now-(long)id,id==96?now-1:now+100000,item:food);
    message["Items"]![0]!["Count"]=count;
    mails.Add(message);
}
foreach(var (id,count) in new (ulong Id,long Count)[]{(98,3),(99,1),(100,2),(101,1),(102,1),(103,1),(104,1)}){
    var message=Letter(id,id==104?sibling.Id:role.Id,now-(long)id,id==103?now-1:now+100000,item:plainGear);
    message["Items"]![0]!["Count"]=count;
    mails.Add(message);
}
foreach(var (id,gear,count) in new (ulong Id,long Gear,long Count)[]{(105,10400,1),(106,10403,1),(107,10419,1),(108,10425,2),(109,10425,1)}){
    var message=Letter(id,role.Id,now-(long)id,now+100000,item:gear);
    message["Items"]![0]!["Count"]=count;
    mails.Add(message);
}
long[] representatives=[14000,16000,12000,18000,20000,22000,24000,27000];
for(int j=0;j<representatives.Length;j++){
    ulong id=(ulong)(110+j);
    var message=Letter(id,role.Id,now-(long)id,now+100000,item:representatives[j]);message["Items"]![0]!["Count"]=1L;mails.Add(message);
}
foreach(long item in new long[]{8474,1107,1113}){
    if(!RegularPotions.Items.TryGetValue(item,out var potion)||potion.Keep||potion.Title!=0||potion.Second!=0||
       RegularPotions.RequiresSeparateAction(item)||CharStore.CategoryRange(item)!=(65,120)||
       (long)cap.Invoke(null,[item])! !=int.MaxValue||CharStore.SeparateCopies(item)||CharStore.VoucherDays(item)!=0||
       CharStore.DailyShopItem(item)||CharStore.SpecialWeekly(item)||CharStore.MondayCashItem(item)||CharStore.MonthlyCashItem(item)||
       (bool)typeof(CharStore).GetMethod("RaidWeeklyItem",BindingFlags.Static|BindingFlags.NonPublic)!.Invoke(null,[item])!||
       (bool)typeof(CharStore).GetMethod("SharedStone",BindingFlags.Static|BindingFlags.NonPublic)!.Invoke(null,[item])!||
       AdventureRules.Currency(item)!=TeamCurrency.None||JadeInventory.IsJade(item)||JadeInventory.IsCompass(item)||
       CharStore.IsRune(item)||CharStore.IsTalisman(item)||PetProgress.Known(item)||GiftCatalog.IsCreatureArtifact(item)||
       GiftCatalog.IsCreatureConsumable(item)||CharStore.AvatarWornSlot(item)>=0||MedalDaphne.Dedicated(item)||
       (string)stoneName.Invoke(null,[item])! != $"物品 {item}" ||
       (string)stoneFailureName.Invoke(null,[item])! != $"物品 {item}")
        throw new InvalidOperationException("Original recovery attachment eligibility/name changed");
}
foreach(var (id,item,count) in new (ulong Id,long Item,long Count)[]{(118,8474,3),(119,1107,4),(120,1113,5),(121,8474,2),(122,1113,2147483648L),(123,1107,1),(124,1107,1),(125,1113,1)}){
    var message=Letter(id,id==124?sibling.Id:id==125?other.Id:role.Id,now-(long)id,id==123?now-1:now+100000,item:item);
    if(id==125)message["ToAccount"]=otherAccount;
    message["Items"]![0]!["Count"]=count;mails.Add(message);
}
var state = new JsonObject {["NextId"]=126,["Mails"]=mails,["BotGoldPool"]=5000000000L};
if (store.ReadNativeDocument("auction-mailbox") != null) throw new InvalidOperationException("Fresh source mailbox required");
store.SaveNativeDocument("auction-mailbox",JsonSerializer.SerializeToUtf8Bytes(state));
var game = new GameServer(config,store,log,new AuthPending());
using var stream=new MemoryStream();
var session=new GameSession { Authed=true,Account=account,Roster=store.ListCharacters(account),Phase="Roster",
    Stream=stream,GamePort=10019,Perks=SoloPerks.Legacy,IsLoopback=true };
var dispatch=typeof(GameServer).GetMethod("DispatchAsync",Private)!;
async Task<byte[][]> Call(ushort op,byte[] body)
{
    stream.SetLength(0);stream.Position=0;
    await (Task)dispatch.Invoke(game,[stream,session,"mailbox-source",op,body])!;
    stream.Position=0;var frames=new List<byte[]>();
    while(stream.Position<stream.Length)frames.Add(await Wire.ReadServerFrameAsync(stream,CancellationToken.None));
    return frames.ToArray();
}
JsonElement Document()=>JsonSerializer.Deserialize<JsonElement>(store.ReadNativeDocument("auction-mailbox")!);
long Revision(){using var sql=new MySqlConnection(connection);sql.Open();using var cmd=new MySqlCommand("SELECT revision FROM cn100_documents WHERE document_key='auction-mailbox'",sql);return Convert.ToInt64(cmd.ExecuteScalar());}
void WorldFault(bool enable){using var sql=new MySqlConnection(connection);sql.Open();using var cmd=new MySqlCommand(enable?"CREATE TRIGGER mailbox_wallet_fault BEFORE UPDATE ON cn100_world FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='wallet fixture rollback'":"DROP TRIGGER IF EXISTS mailbox_wallet_fault",sql);cmd.ExecuteNonQuery();}
long WorldRevision(){using var sql=new MySqlConnection(connection);sql.Open();using var cmd=new MySqlCommand("SELECT revision FROM cn100_world WHERE singleton=1",sql);return Convert.ToInt64(cmd.ExecuteScalar());}
void Fault(bool enable){using var sql=new MySqlConnection(connection);sql.Open();using var cmd=new MySqlCommand(enable?
    "CREATE TRIGGER mailbox_state_fault BEFORE UPDATE ON cn100_documents FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='mailbox fixture rollback'"
    :"DROP TRIGGER IF EXISTS mailbox_state_fault",sql);cmd.ExecuteNonQuery();}
await Call(4,[0,0]);
if (!(bool)typeof(GameServer).GetMethod("CurrentPlayer",Private)!.Invoke(game,[session])!)
    throw new InvalidOperationException("C4 failed");
var initial = Document();
var initialRevision = Revision();
var cases = new List<object>();
byte[] State(ushort value,params ulong[] ids)
{
    var data=new List<byte>();data.AddRange(BitConverter.GetBytes((uint)ids.Length));
    foreach(var id in ids)data.AddRange(BitConverter.GetBytes(id));
    data.AddRange(BitConverter.GetBytes(value));return data.ToArray();
}
byte[] Extract(params ulong[] ids){var b=new List<byte>(BitConverter.GetBytes((uint)ids.Length));foreach(ulong id in ids)b.AddRange(BitConverter.GetBytes(id));return b.ToArray();}
async Task Check(string name,ushort op,byte[] body,bool fault=false,bool worldFault=false,bool reselect=false)
{
    Console.WriteLine("MAILBOX_CASE "+name);
    if(reselect){await Call(7,[]);await Call(4,[0,0]);if(!(bool)typeof(GameServer).GetMethod("CurrentPlayer",Private)!.Invoke(game,[session])!)throw new InvalidOperationException("Source reselect failed");}
    long before=DateTimeOffset.UtcNow.ToUnixTimeSeconds();
    var oldRevision=Revision();var worldBefore=WorldRevision();
    if(fault)Fault(true);if(worldFault)WorldFault(true);
    byte[][] frames;
    try{frames=await Call(op,body);}finally{if(fault)Fault(false);if(worldFault)WorldFault(false);}
    long after=DateTimeOffset.UtcNow.ToUnixTimeSeconds();
    // Derive exact command clock from original expiry seconds in first
    // visible summary (the fixture's active letters all have same expiry).
    var page=frames.FirstOrDefault(f=>f[0]==0&&BitConverter.ToUInt16(f,1)==97);
    long observed=before;
    if(page!=null&&page[16]>0){
        int offset=18+8+4;int len=checked((int)BitConverter.ToUInt32(page,offset));offset+=4+len+4+4+16+153;
        observed=(now+100000)-BitConverter.ToUInt32(page,offset);
        if(observed<before||observed>after)throw new InvalidOperationException("Source remaining seconds not within command clock");
    }
    if(!JsonNode.DeepEquals(JsonSerializer.SerializeToNode(other),JsonSerializer.SerializeToNode(store.FindCharacter(other.Id))))throw new InvalidOperationException("Independent recipient changed");
    cases.Add(new {Name=name,Opcode=op,Body=body,Now=observed,Frames=frames,Fault=fault,
        Document=Document(),BeforeRevision=oldRevision,AfterRevision=Revision(),WorldFault=worldFault,Reselect=reselect,WorldDelta=WorldRevision()-worldBefore,Selected=store.FindCharacter(role.Id),Sibling=store.FindCharacter(sibling.Id)});
}
await Check("open",96,[]);
await Check("read-and-duplicate",134,State(2,1,1,2,6,999));
await Check("save-header-and-foreign",134,State(3,1,6));
await Check("delete-empty-only",134,State(0,1,2,3,5,6));
await Check("bad-state",134,State(9,1));
await Check("write-failure",134,State(2,4),fault:true);
await Check("retry",134,State(2,4));
await Check("open-after-edits",96,[]);
await Check("wallet-gold-and-cera",95,Extract(58,59,59,6));
await Check("wallet-repeat",95,Extract(58,59));
await Check("wallet-overflow",95,Extract(61));
await Check("wallet-world-fail",95,Extract(60),worldFault:true);
await Check("wallet-both-retry",95,Extract(60));
await Check("wallet-reselect-repeat",95,Extract(58,59,60),reselect:true);
await Check("plain-last-slot",95,Extract(62001));
await Check("plain-quickbar-wallet",95,Extract(63001));
await Check("plain-second-before-wallet",95,Extract(64002));
await Check("plain-first-and-wallet",95,Extract(64001));
await Check("plain-whole-and-stale",95,Extract(65,65001,62,65));
await Check("plain-invalid-count",95,Extract(66001));
await Check("plain-full-tab",95,Extract(67001));
await Check("plain-world-fault",95,Extract(68001),worldFault:true);
await Check("plain-world-retry",95,Extract(68001));
await Check("plain-reselect-stale",95,Extract(62001,63001,64001,64002,65,68001),reselect:true);
await Check("plain-bad-request",95,[]);
await Check("finite-first-exact-cap",95,Extract(69001));
await Check("finite-first-repeat",95,Extract(69001));
await Check("finite-first-full-stack",95,Extract(70001));
await Check("finite-second-exact-cap",95,Extract(71001));
await Check("finite-second-over-cap",95,Extract(72001));
await Check("finite-second-reselect-repeat",95,Extract(71001),reselect:true);
await Check("catalog-finite-exact-cap",95,Extract(73001));
await Check("catalog-finite-full-remains",95,Extract(74001));
await Check("catalog-finite-over-cap-remains",95,Extract(75001));
await Check("catalog-material-existing-stack",95,Extract(76001));
await Check("catalog-expert-existing-stack",95,Extract(77001));
await Check("catalog-expert-world-fault",95,Extract(78001),worldFault:true);
await Check("catalog-expert-world-retry",95,Extract(78001));
await Check("catalog-reselect-stale",95,Extract(73001,76001,77001,78001),reselect:true);
await Check("raw-stone-preserve-sockets",95,Extract(79001));
await Check("raw-stone-invalid-sockets",95,Extract(80001));
await Check("raw-stone-world-fault",95,Extract(81001),worldFault:true);
await Check("raw-stone-world-retry",95,Extract(81001));
await Check("raw-stone-full-remains",95,Extract(82001));
await Check("raw-stone-reselect-stale",95,Extract(79001,81001,83001,84001),reselect:true);
await Check("pet-food-world-fault",95,Extract(85001),worldFault:true);
await Check("pet-food-new-last-cell",95,Extract(85001));
await Check("pet-food-exact-cap",95,Extract(86001));
await Check("pet-food-overflow-retained",95,Extract(87001));
await Check("pet-food-invalid-count",95,Extract(90001));
await Check("pet-food-stale-expired-foreign",95,Extract(85001,86001,88001,89001),reselect:true);
await Check("pet-food25-existing-exact-cap",95,Extract(91001));
await Check("pet-food25-overflow-retained",95,Extract(92001));
await Check("pet-food26-world-fault",95,Extract(93001),worldFault:true);
await Check("pet-food26-world-retry",95,Extract(93001));
await Check("pet-food26-existing-exact-cap",95,Extract(94001));
await Check("pet-food26-overflow-retained",95,Extract(95001));
await Check("pet-food25-26-reselect-foreign-expired",95,Extract(91001,93001,94001,96001,97001),reselect:true);
await Check("ordinary-mail-armor-accessory-weapon-world-fault",95,Extract(110001,111001,112001,113001,114001,115001,116001,117001),worldFault:true);
await Check("ordinary-mail-armor-accessory-weapon-retry",95,Extract(110001,111001,112001,113001,114001,115001,116001,117001));
await Check("ordinary-mail-armor-accessory-weapon-stale",95,Extract(110001,111001,112001,113001,114001,115001,116001,117001),reselect:true);
await Check("plain-gear-catalog-low-and-rarity1",95,Extract(105001,106001));
await Check("plain-gear-catalog-rarity1-world-fault",95,Extract(107001),worldFault:true);
await Check("plain-gear-catalog-rarity1-retry",95,Extract(107001));
await Check("plain-gear-catalog-two-distinct-copies",95,Extract(108001));
await Check("plain-gear-three-copies-no-partial",95,Extract(98001));
await Check("plain-gear-world-fault",95,Extract(99001),worldFault:true);
await Check("plain-gear-first-copy-retry",95,Extract(99001));
await Check("plain-gear-two-copies-no-partial",95,Extract(100001));
await Check("plain-gear-last-copy",95,Extract(101001));
await Check("plain-gear-full-retained",95,Extract(102001));
await Check("plain-gear-reselect-expired-foreign",95,Extract(99001,101001,103001,104001),reselect:true);
await Check("plain-gear-catalog-full-and-stale",95,Extract(105001,106001,107001,108001,109001),reselect:true);
await Check("recovery-world-fault",95,Extract(118001),worldFault:true);
await Check("recovery-locked-old-new-stack",95,Extract(118001));
await Check("recovery-hp-exact-cap",95,Extract(119001));
await Check("recovery-mp-new-stack",95,Extract(120001));
await Check("recovery-second-original-stack",95,Extract(121001));
await Check("recovery-invalid-count",95,Extract(122001));
await Check("recovery-repeat-expired-foreign",95,Extract(118001,119001,120001,121001,123001,124001,125001),reselect:true);
var finalRole=store.FindCharacter(role.Id)!;
var recoveryBag=CharStore.GetInventory(finalRole);
if(recoveryBag.Where(r=>r.ItemId==8474).Sum(r=>r.Count)!=6||recoveryBag.Where(r=>r.ItemId==1107).Sum(r=>r.Count)!=int.MaxValue||
   recoveryBag.Where(r=>r.ItemId==1113).Sum(r=>r.Count)!=5||!recoveryBag.Any(r=>r.Slot==91&&r.ItemId==8474&&r.Count==1)||
   !recoveryBag.Any(r=>r.Slot==90&&r.ItemId==1107&&r.Count==int.MaxValue))
    throw new InvalidOperationException("Recovery mail original asset/lock conservation");
var finalGear=CharStore.GetInventory(finalRole).Where(r=>r.ItemId==plainGear).ToArray();
var finalGearState=JsonNode.Parse(finalRole.StateJson)!;
foreach(var (slot,gear) in new (int Slot,long Gear)[]{(33,10400),(34,10403),(35,10419),(36,10425),(37,10425)}){
    if(!CharStore.GetInventory(finalRole).Any(r=>r.Slot==slot&&r.ItemId==gear&&r.Count==1)||
       finalGearState["durability"]![slot.ToString()]!.GetValue<int>()!=33)
        throw new InvalidOperationException("Source ordinary equipment group instance placement changed");
}
for(int j=0;j<representatives.Length;j++){
    int slot=25+j;long gear=representatives[j];int max=RepairCatalog.MaxDurability((int)gear);
    if(!CharStore.GetInventory(finalRole).Any(r=>r.Slot==slot&&r.ItemId==gear&&r.Count==1)||
       (max==0?finalGearState["durability"]![slot.ToString()]!=null:finalGearState["durability"]![slot.ToString()]!.GetValue<int>()!=max))
        throw new InvalidOperationException("Source broad ordinary mail placement/durability changed");
}
if(finalGear.Length!=18||finalGear.Any(r=>r.Count!=1)||finalGear.Any(r=>r.Slot==38)||
   !finalGear.Any(r=>r.Slot==39)||!finalGear.Any(r=>r.Slot==40)||
    finalGearState["durability"]!["39"]!.GetValue<int>()!=RepairCatalog.MaxDurability((int)plainGear)||
    finalGearState["durability"]!["40"]!.GetValue<int>()!=RepairCatalog.MaxDurability((int)plainGear)||
    finalGearState["durability"]!["9"]!.GetValue<int>()!=10||
    finalGearState["durability"]!["10"]!.GetValue<int>()!=8||
    finalGearState["equipment_craft"]!["9"]!["Upgrade"]!.GetValue<int>()!=3||
    finalGearState["equipment_craft"]!["10"]!["GrowthUntil"]!.GetValue<long>()!=gearExpiry||
    !finalGearState["inventory_locks"]!["38"]!.GetValue<bool>())
    throw new InvalidOperationException("Source equipment attachments changed original instance state");
var finalPets=PetInventory.Read(finalRole);
if(finalPets.Count!=56||finalPets.Single(p=>p.Slot==271).Item!=petFood||
    finalPets.Single(p=>p.Slot==271).Serial!=int.MaxValue||
    finalPets.Single(p=>p.Slot==216).Serial!=int.MaxValue||
    finalPets.Single(p=>p.Slot==217).Serial!=int.MaxValue||
    finalPets.Where(p=>p.Slot<271).Any(p=>p.Item!=(uint)(25+p.Slot%2)||
        p.Serial!=(p.Slot is 216 or 217?int.MaxValue:7)))
    throw new InvalidOperationException("Source pet food inventory conservation changed");
var finalStones=JsonNode.Parse(finalRole.StateJson)!["talisman_inventory"]!.AsArray();
if(finalStones.Count!=80 ||
   finalStones.Single(st=>st!["Slot"]!.GetValue<int>()==78)!["Sockets"]!.GetValue<string>()!=Convert.ToBase64String(new byte[]{5,3,1}) ||
   finalStones.Single(st=>st!["Slot"]!.GetValue<int>()==79)!["Sockets"]!.GetValue<string>()!=Convert.ToBase64String(new byte[]{4,2,5}))
    throw new InvalidOperationException("Source dedicated attachment state not preserved");
if(CharStore.GetInventory(finalRole).Where(r=>r.ItemId==10002610).Sum(r=>r.Count)!=1000||
   CharStore.GetInventory(finalRole).Where(r=>r.ItemId==10002617).Sum(r=>r.Count)!=1000||
   CharStore.GetInventory(finalRole).Where(r=>r.ItemId==2680313).Sum(r=>r.Count)!=1000||
   CharStore.GetInventory(finalRole).Where(r=>r.ItemId==3019).Sum(r=>r.Count)!=7||
   CharStore.GetInventory(finalRole).Where(r=>r.ItemId==3227).Sum(r=>r.Count)!=8)
    throw new InvalidOperationException("Source finite attachment conservation changed");
var finalMails=JsonNode.Parse(Document().GetRawText())!["Mails"]!.AsArray();
foreach(ulong id in new ulong[]{70,72,74,75,80,82,84,87,89,90,92,95,97,98,100,102,104,109,122,124,125})
    if(finalMails.Single(m=>m!["Id"]!.GetValue<ulong>()==id)!["Items"]![0]!["Claimed"]!.GetValue<bool>())
        throw new InvalidOperationException("Source failed finite attachment became claimed");

typeof(GameServer).GetMethod("UnregisterOnline",Private)!.Invoke(game,[session]);
File.WriteAllBytes(output,JsonSerializer.SerializeToUtf8Bytes(new {Role=role,Sibling=sibling,Other=other,Initial=initial,InitialRevision=initialRevision,Cases=cases}));
Console.WriteLine($"CSHARP_MAILBOX_SOURCE_PASS cases={cases.Count}");
