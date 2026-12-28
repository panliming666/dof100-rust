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
bool Temporary(string value,string prefix,int suffix)=>value.StartsWith(prefix,StringComparison.Ordinal)&&value.Length==prefix.Length+suffix&&value[prefix.Length..].All(c=>c is >= '0' and <= '9' or >= 'a' and <= 'f');
var sqlUser=Environment.GetEnvironmentVariable("RUST_MAIN_BAG_MOVE_SQL_USER")??"";
var sqlPassword=Environment.GetEnvironmentVariable("RUST_AUTH_TEST_PASSWORD")??"";
if(options.Server!="127.0.0.1"||options.Port!=33360||!Temporary(sqlUser,"cn100_audit_",12)||
    options.UserID!=sqlUser||!Temporary(sqlPassword,"",48)||options.Password!=sqlPassword||
    !options.Database.StartsWith("dnf100_bagmove_source_")||options.Database.Length<="dnf100_bagmove_source_".Length||
    !options.Database["dnf100_bagmove_source_".Length..].All(char.IsAsciiDigit))
    throw new InvalidOperationException("Isolated bag move source schema required");
var config=new AppConfig();CharStore.InitializeMySql(config);
var log=new FileLog(Path.Combine(Path.GetDirectoryName(output)!,"source-log"));
var dir=Path.Combine(Path.GetDirectoryName(output)!,"source-world");
var seedStore=new CharStore(config,log,dir);
string owner=Environment.GetEnvironmentVariable("RUST_MAIN_BAG_MOVE_TEST_ACCOUNT")??"";
string loginPassword=Environment.GetEnvironmentVariable("RUST_MAIN_BAG_MOVE_LOGIN_PASSWORD")??"";
const int prototype=10302653;
if(!Temporary(owner,"bagmove_",8)||!Temporary(loginPassword,"",48)||
    seedStore.Counts()!=(0,0)||!seedStore.CreateAccount(owner,loginPassword))throw new InvalidOperationException("Fresh source schema required");
var role=seedStore.CreateCharacter(owner,"普通背包",0,0,0)!;
var sibling=seedStore.CreateCharacter(owner,"其他角色",0,1,0)!;
var capacity=typeof(CharStore).GetMethod("StackCapacity",BindingFlags.Static|BindingFlags.NonPublic)!;
foreach(long item in new long[]{1065,6002,6004,3027,3028,3030,3142,3151,3156,3610,3619}){
    if((long)capacity.Invoke(null,[item])! !=int.MaxValue||
        CharStore.IsPlainMoveMaterial(item)!=(item is 3027 or 3028 or 3030 or 3142 or 3151 or 3156))
        throw new InvalidOperationException("Source ordinary stack/merge contract changed "+item);
}
foreach(long item in new long[]{8474,1107,1113}){
    if(!RegularPotions.Items.TryGetValue(item,out var potion)||potion.Keep||potion.Title!=0||potion.Second!=0||
       RegularPotions.RequiresSeparateAction(item)||CharStore.CategoryRange(item)!=(65,120)||
       (long)capacity.Invoke(null,[item])! !=int.MaxValue||CharStore.SeparateCopies(item)||CharStore.VoucherDays(item)!=0||
       CharStore.IsPlainMoveMaterial(item)||CharStore.DailyShopItem(item)||CharStore.SpecialWeekly(item)||
       CharStore.MondayCashItem(item)||CharStore.MonthlyCashItem(item)||
       (bool)typeof(CharStore).GetMethod("RaidWeeklyItem",BindingFlags.Static|BindingFlags.NonPublic)!.Invoke(null,[item])!||
       (bool)typeof(CharStore).GetMethod("SharedStone",BindingFlags.Static|BindingFlags.NonPublic)!.Invoke(null,[item])!)
        throw new InvalidOperationException("Ordinary recovery source metadata changed");
}
foreach(long item in new long[]{10002610,10002617}){
    if((long)capacity.Invoke(null,[item])! !=1000||CharStore.CategoryRange(item).Start!=121||CharStore.IsPlainMoveMaterial(item)||CharStore.SeparateCopies(item))
        throw new InvalidOperationException("Source finite bound material contract changed "+item);
}
foreach(var (item,start,cap) in new (long Item,int Start,long Capacity)[]{(2680313,121,1000),(3019,121,int.MaxValue),(3227,233,int.MaxValue)}){
    if((long)capacity.Invoke(null,[item])! !=cap||CharStore.CategoryRange(item).Start!=start||!CharStore.IsPlainMoveMaterial(item)||!AccountCargoPolicy.Allows(item,false))
        throw new InvalidOperationException("Pinned catalog representative changed "+item);
}
// Validate every admitted catalog row against the pinned executable source,
// not just the five representative armor positions below.
var armorItems=new HashSet<long>();
var armorCounts=new int[5];var accessoryCounts=new int[3];
foreach(bool accessory in new[]{false,true}){
    var catalogPath=Path.Combine(Directory.GetCurrentDirectory(),accessory?
        "apps/native-host/resources/native-entry/ordinary-accessory-move-catalog.tsv.gz":
        "apps/native-host/resources/native-entry/ordinary-armor-move-catalog.tsv.gz");
    using var input=File.OpenRead(catalogPath);
    using var zip=new System.IO.Compression.GZipStream(input,System.IO.Compression.CompressionMode.Decompress);
    using var reader=new StreamReader(zip);
    if(reader.ReadLine()!="schema=1"||reader.ReadLine()!="source_commit=68d38fbd5e2a26e6cbef6a500325a27299ddac1f"||
       reader.ReadLine()!="item\tinternal\tlevel\tdurability\trarity")throw new InvalidOperationException("Equipment catalog header");
    long previous=0;
    var tradeable=typeof(GameServer).GetMethod("IsTradeableItem",BindingFlags.Static|BindingFlags.NonPublic)!;
    var raid=typeof(CharStore).GetMethod("RaidWeeklyItem",BindingFlags.Static|BindingFlags.NonPublic)!;
    var shared=typeof(CharStore).GetMethod("SharedStone",BindingFlags.Static|BindingFlags.NonPublic)!;
    while(reader.ReadLine() is {} line){
        var cells=line.Split('\t');
        if(cells.Length!=5)throw new InvalidOperationException("Invalid equipment catalog row");
        long item=long.Parse(cells[0]);int slot=int.Parse(cells[1]),level=int.Parse(cells[2]),durability=int.Parse(cells[3]),rarity=int.Parse(cells[4]);
        bool correctGroup=accessory?slot is >=21 and <=23&&durability==0:slot is >=12 and <=16&&durability>0;
        if(item<=previous||item<10000||item>=1000000||!correctGroup||rarity is <0 or >1||level is <1 or >100||
            !armorItems.Add(item)||!CharStore.IsKnownEquipment(item)||!CharStore.SeparateCopies(item)||
            CharStore.CategoryRange(item).Start!=9||CharStore.CategoryRange(item).End!=64||
            EquipmentMetadata.WornSlot(item)!=slot||CharStore.WornSlotForEquipment(item)!=slot||
            EquipmentMetadata.Rarity(item)!=rarity||EquipmentMetadata.Level(item)!=level||
            RepairCatalog.MaxDurability((int)item)!=durability||
            AccountCargoPolicy.Binding(item)!="[free]"||CharStore.VoucherDays(item)!=0||
            (bool)raid.Invoke(null,[item])!||(bool)shared.Invoke(null,[item])!||
            !(bool)tradeable.Invoke(null,new object[]{item,""})!||
            AdventureRules.Currency(item)!=TeamCurrency.None||JadeInventory.IsJade(item)||JadeInventory.IsCompass(item)||
            CharStore.IsRune(item)||CharStore.IsTalisman(item)||PetProgress.Known(item)||
            GiftCatalog.IsCreatureArtifact(item)||GiftCatalog.IsCreatureConsumable(item)||
            CharStore.AvatarWornSlot(item)>=0||MedalDaphne.Dedicated(item)||
            !WeaponRules.CanWear(role,item,slot,out int minimum)||minimum!=level)
            throw new InvalidOperationException("Original ordinary equipment catalog changed item="+item);
        previous=item;
        if(accessory)accessoryCounts[slot-21]++;else armorCounts[slot-12]++;
    }
}
if(armorItems.Count!=1682||!armorCounts.SequenceEqual(new[]{294,299,295,299,300})||
    !accessoryCounts.SequenceEqual(new[]{66,63,66})||
    armorItems.Contains(10416)||armorItems.Contains(10420))throw new InvalidOperationException("Original ordinary equipment catalog counts");
Console.WriteLine($"CSHARP_ORDINARY_ARMOR_CATALOG_PASS templates={armorCounts.Sum()} slots={string.Join(',',armorCounts)}");
Console.WriteLine($"CSHARP_ORDINARY_ACCESSORY_CATALOG_PASS templates={accessoryCounts.Sum()} slots={string.Join(',',accessoryCounts)}");
// Explicit original usable-job masks for ordinary weapons. Exclude
// skill-required and unknown families, rather than assuming job equality
// or inferring a branch permission. Verify every admitted row against the
// real source CanWear/CanPutOn across all jobs and two branch states.
var weaponMasks=new SortedDictionary<int,int>();
var weaponPath=Path.Combine(Directory.GetCurrentDirectory(),"apps/native-host/resources/native-entry/ordinary-weapon-move-catalog.tsv.gz");
using(var input=File.OpenRead(weaponPath))
using(var zip=new System.IO.Compression.GZipStream(input,System.IO.Compression.CompressionMode.Decompress))
using(var reader=new StreamReader(zip)){
    if(reader.ReadLine()!="schema=1"||reader.ReadLine()!="source_commit=68d38fbd5e2a26e6cbef6a500325a27299ddac1f"||
       reader.ReadLine()!="item\tinternal\tlevel\tdurability\trarity\tjob_mask")throw new InvalidOperationException("Weapon catalog header");
    long previous=0;
    var tradeable=typeof(GameServer).GetMethod("IsTradeableItem",BindingFlags.Static|BindingFlags.NonPublic)!;
    var raid=typeof(CharStore).GetMethod("RaidWeeklyItem",BindingFlags.Static|BindingFlags.NonPublic)!;
    var shared=typeof(CharStore).GetMethod("SharedStone",BindingFlags.Static|BindingFlags.NonPublic)!;
    var jobStates=Enumerable.Range(0,16).SelectMany(job=>new[]{0,1}.Select(branch=>
        role with{Job=job,Level=100,StateJson=new JsonObject{["grow_type"]=branch,["skills"]=new JsonArray()}.ToJsonString()})).ToArray();
    while(reader.ReadLine() is {} line){
        var cells=line.Split('\t');
        if(cells.Length!=6)throw new InvalidOperationException("Invalid weapon catalog row");
        long item=long.Parse(cells[0]);int slot=int.Parse(cells[1]),level=int.Parse(cells[2]),durability=int.Parse(cells[3]),rarity=int.Parse(cells[4]),mask=int.Parse(cells[5]);
        if(item<=previous||item<10000||item>=1000000||slot!=11||rarity is <0 or >1||level is <1 or >100||durability<=0||mask is <1 or >65535||
            !armorItems.Add(item)||!CharStore.IsKnownEquipment(item)||!CharStore.SeparateCopies(item)||
            CharStore.CategoryRange(item).Start!=9||CharStore.CategoryRange(item).End!=64||
            EquipmentMetadata.WornSlot(item)!=11||CharStore.WornSlotForEquipment(item)!=11||
            EquipmentMetadata.Rarity(item)!=rarity||EquipmentMetadata.Level(item)!=level||
            RepairCatalog.MaxDurability((int)item)!=durability||
            AccountCargoPolicy.Binding(item)!="[free]"||CharStore.VoucherDays(item)!=0||
            (bool)raid.Invoke(null,[item])!||(bool)shared.Invoke(null,[item])!||
            !(bool)tradeable.Invoke(null,new object[]{item,""})!||
            AdventureRules.Currency(item)!=TeamCurrency.None||JadeInventory.IsJade(item)||JadeInventory.IsCompass(item)||
            CharStore.IsRune(item)||CharStore.IsTalisman(item)||PetProgress.Known(item)||
            GiftCatalog.IsCreatureArtifact(item)||GiftCatalog.IsCreatureConsumable(item)||
            CharStore.AvatarWornSlot(item)>=0||MedalDaphne.Dedicated(item))
            throw new InvalidOperationException("Original ordinary weapon catalog changed item="+item);
        foreach(var jobState in jobStates){
            bool expected=(mask&(1<<jobState.Job))!=0;
            if(WeaponRules.CanWear(jobState,item,11,out int minimum)!=expected||minimum!=level||
                seedStore.CanPutOn(jobState,item,11)!=expected)
                throw new InvalidOperationException("Original weapon job/branch rule differs item="+item+" job="+jobState.Job);
        }
        previous=item;weaponMasks[mask]=weaponMasks.GetValueOrDefault(mask)+1;
    }
}
if(armorItems.Count!=2834||weaponMasks.Values.Sum()!=1152||weaponMasks.Count!=7||
    !weaponMasks.OrderBy(p=>p.Key).Select(p=>p.Value).SequenceEqual(new[]{273,91,261,153,1,223,150})||
    armorItems.Contains(28200))throw new InvalidOperationException("Original ordinary weapon catalog group counts");
Console.WriteLine($"CSHARP_ORDINARY_WEAPON_CATALOG_PASS templates={weaponMasks.Values.Sum()} job_masks={weaponMasks.Count} jobs=16 branches=2");
if((long)capacity.Invoke(null,[(long)prototype])! !=1||CharStore.SeparateCopies(prototype))
    throw new InvalidOperationException("Source prototype split contract changed");
using var sql=new MySqlConnection(connection);sql.Open();
JsonNode Read(string command){using var q=new MySqlCommand(command,sql);return JsonNode.Parse((string)q.ExecuteScalar()!)!;}
JsonNode Physical(int id)=>Read("SELECT snapshot_json FROM cn100_characters WHERE character_id="+id);
long Rev(){using var cmd=new MySqlCommand("SELECT revision FROM cn100_world WHERE singleton=1",sql);return Convert.ToInt64(cmd.ExecuteScalar());}
JsonNode World()=>Read("SELECT globals_json FROM cn100_world WHERE singleton=1");
void Exec(string command){using var q=new MySqlCommand(command,sql);q.ExecuteNonQuery();}
void WriteRole(int id,JsonNode data){using var q=new MySqlCommand("UPDATE cn100_characters SET snapshot_json=@row WHERE character_id=@id",sql);q.Parameters.AddWithValue("row",data.ToJsonString());q.Parameters.AddWithValue("id",id);q.ExecuteNonQuery();}
JsonObject State(JsonNode row)=>JsonNode.Parse(row["StateJson"]!.GetValue<string>())!.AsObject();
long deadlineA=DateTimeOffset.UtcNow.ToUnixTimeSeconds()+36000,deadlineB=deadlineA+3600,expired=deadlineA-72000;
var row=Physical(role.Id);var state=State(row);
var inv=state["inventory"]!.AsArray();
for(int i=inv.Count-1;i>=0;i--){
    int slot=inv[i]![0]!.GetValue<int>();
    if(slot is >=3 and <=8 or >=9 and <=40 or >=65 and <=75 or >=90 and <=96 or >=121 and <=143 or >=145 and <=147 or 153 or 161 or >=233 and <=236)inv.RemoveAt(i);
}
void Add(int slot,long item,long count)=>inv.Add(new JsonArray(slot,item,count));
Add(121,3027,10);Add(122,3027,5);Add(123,3030,8);Add(124,3028,6);
Add(125,3027,4);Add(126,3027,6);Add(127,3151,int.MaxValue-2);Add(128,3151,5);
Add(130,3027,2);Add(131,3027,1);Add(134,3156,1);
Add(137,10002610,995);Add(138,10002610,10);Add(139,10002617,15);Add(140,10002617,20);
Add(142,2680313,995);Add(143,2680313,10);Add(145,3019,4);Add(146,3019,7);Add(235,3227,5);Add(236,3227,7);
Add(90,8474,6);Add(91,1107,8);Add(92,1113,9);Add(93,1113,2);
Add(65,6002,6);Add(66,6004,2);Add(233,3610,4);Add(234,3610,2);
Add(68,prototype,2);Add(70,prototype,1);Add(71,prototype,1);Add(73,prototype,1);
Add(9,10401,1);Add(10,10401,1);Add(11,10403,1);Add(12,10419,1);
Add(15,10425,1);Add(16,10400,1);Add(19,10400,1);
Add(22,14000,1);Add(23,16000,1);Add(24,12000,1);Add(25,18000,1);Add(26,10000,1);
Add(27,20000,1);Add(28,22000,1);Add(29,24000,1);Add(30,20261,1);
Add(31,27001,1);Add(32,29001,1);Add(33,27029,1);Add(34,27000,1);Add(35,27850,1);Add(36,27001,1);
var worn=state["equipment"]!.AsArray();
for(int i=worn.Count-1;i>=0;i--)if(worn[i]![0]!.GetValue<int>() is >=11 and <=16 or >=21 and <=23)worn.RemoveAt(i);
worn.Add(new JsonArray(13,10400));worn.Add(new JsonArray(11,27000));
state["inventory_expansion_stage"]=1;
state["inventory_locks"]=new JsonObject{["93"]=true,["132"]=true,["15"]=true,["14"]=true,["19"]=true};
state["equipment_lock"]=new JsonObject{["130"]=false};
state["sort_lock"]=new JsonObject{["131"]=true};
JsonObject Seal(int id)=>new(){["count"]=1,["ids"]=new JsonArray(id),["w1"]=new JsonArray(2),["w2"]=new JsonArray(3)};
state["unsealed"]=new JsonObject{["125"]=Seal(1),["9"]=Seal(2),["10"]=Seal(3),["13"]=Seal(4)};
state["durability"]=new JsonObject{["9"]=10,["10"]=20,["11"]=12,["13"]=8,["12"]=16,["16"]=11,["22"]=13,["23"]=9,["24"]=15,["25"]=7,["26"]=19,["31"]=22,["32"]=30,["33"]=28,["34"]=25,["35"]=19,["36"]=18,["65547"]=17};
state["equipment_craft"]=new JsonObject{["9"]=new JsonObject{["Item"]=10401,["Upgrade"]=3,["OriginalNote"]=new JsonObject{["keep"]=7}},
  ["10"]=new JsonObject{["Item"]=10401,["Upgrade"]=2,["GrowthUntil"]=deadlineA},
  ["11"]=new JsonObject{["Item"]=10403,["Upgrade"]=1},
  ["22"]=new JsonObject{["Item"]=14000,["Upgrade"]=1,["OriginalNote"]=new JsonObject{["keep"]=15}},
  ["23"]=new JsonObject{["Item"]=16000,["GrowthUntil"]=deadlineB},
  ["27"]=new JsonObject{["Item"]=20000,["GrowthUntil"]=deadlineA,["OriginalNote"]=new JsonObject{["keep"]=19}},
  ["28"]=new JsonObject{["Item"]=22000,["Upgrade"]=1},
  ["31"]=new JsonObject{["Item"]=27001,["Upgrade"]=1,["GrowthUntil"]=deadlineB},
  ["34"]=new JsonObject{["Item"]=27000,["Upgrade"]=3},
  ["36"]=new JsonObject{["Item"]=27001,["OriginalNote"]=new JsonObject{["keep"]=36}},
  ["65547"]=new JsonObject{["Item"]=27000,["Upgrade"]=2,["OriginalNote"]=new JsonObject{["keep"]=47}}};
state["change_ability"]=new JsonObject{["9"]=new JsonArray(10401,65537),["10"]=new JsonArray(10401,65538)};
state["skill_switch_cn"]=JsonSerializer.SerializeToNode(new{Skill=0,Parts=new[]{new{Target=14,List=0,Slot=9,Item=10401,Mark=0L,Period=0,Ability=0},new{Target=12,List=3,Slot=12,Item=27000,Mark=0L,Period=0,Ability=0}}});
state["adventure_item_expiry"]=new JsonObject{["68"]=new JsonArray(prototype,deadlineA),
    ["70"]=new JsonArray(prototype,deadlineB),["71"]=new JsonArray(prototype,expired),["125"]=new JsonArray(3027,deadlineB),["12"]=new JsonArray(10419,deadlineB)};
state["personal_cargo_items"]=new JsonArray(new JsonArray(0,3027,1));
row["StateJson"]=state.ToJsonString();WriteRole(role.Id,row);
var root=World().AsObject();
// Explicit actual source account growth contract for this isolated fixture,
// never provided by the client. Level 1 can wear up to level 11, not level 20.
root["PremiumExpirations"]??=new JsonObject();
root["PremiumExpirations"]![owner]=new JsonObject{["22"]=deadlineA};
root["AccountFixedMaterials"]??=new JsonObject();
root["AccountFixedMaterials"]![owner]=new JsonObject{["Version"]=1,["Revision"]=1,["Counts"]=new JsonArray(0,0,0,0,10,0,0,0,0,0,0,0)};
using(var write=new MySqlCommand("UPDATE cn100_world SET globals_json=@root WHERE singleton=1",sql)){
    write.Parameters.AddWithValue("root",root.ToJsonString());write.ExecuteNonQuery();
}
var source=new CharStore(config,log,dir);
JsonNode initialAccount;
using(var accountQuery=new MySqlCommand("SELECT snapshot_json FROM cn100_accounts WHERE account_id=@owner",sql)){
    accountQuery.Parameters.AddWithValue("owner",owner);initialAccount=JsonNode.Parse((string)accountQuery.ExecuteScalar()!)!;
}
var initial=new{Revision=Rev(),Globals=World(),Role=Physical(role.Id),Sibling=Physical(sibling.Id)};
var game=new GameServer(config,source,log,new AuthPending());
using var stream=new MemoryStream();
var session=new GameSession{Authed=true,Account=owner,Roster=source.ListCharacters(owner),Phase="Roster",Stream=stream,GamePort=10019,Perks=SoloPerks.Legacy,IsLoopback=true};
var dispatch=typeof(GameServer).GetMethod("DispatchAsync",Private)!;
var current=typeof(GameServer).GetMethod("CurrentPlayer",Private)!;
var unregister=typeof(GameServer).GetMethod("UnregisterOnline",Private)!;
var cases=new List<object>();
async Task<byte[][]> Call(ushort op,byte[] body){
    stream.SetLength(0);stream.Position=0;await(Task)dispatch.Invoke(game,[stream,session,"main-bag-move-source",op,body])!;
    stream.Position=0;var frames=new List<byte[]>();while(stream.Position<stream.Length)frames.Add(await Wire.ReadServerFrameAsync(stream,CancellationToken.None));return frames.ToArray();
}
byte[] Move(ushort first,uint item,ushort second,uint target,uint count=0){
    var b=new byte[28];BitConverter.GetBytes(first).CopyTo(b,1);BitConverter.GetBytes(item).CopyTo(b,3);
    BitConverter.GetBytes(count).CopyTo(b,7);BitConverter.GetBytes(second).CopyTo(b,12);BitConverter.GetBytes(target).CopyTo(b,14);return b;
}
byte[] Wear(byte firstList,ushort first,uint item,byte secondList,ushort second,uint target,uint count=0){
    var b=Move(first,item,second,target,count);b[0]=firstList;b[11]=secondList;return b;
}
bool Frame(byte[] frame,byte cls,ushort op)=>frame[0]==cls&&BitConverter.ToUInt16(frame,1)==op;
(long Item,long Count)[] Totals(JsonNode physical,bool includeWorn=false){
    var r=physical.Deserialize<CharRow>()!;
    var items=CharStore.GetInventory(r).Select(i=>(Item:i.ItemId,Count:i.Count));
    if(includeWorn)items=items.Concat(CharStore.GetEquipment(r).Select(i=>(Item:(long)i.ItemId,Count:1L)));
    return items.GroupBy(i=>i.Item).Select(g=>(g.Key,g.Sum(i=>i.Count))).OrderBy(i=>i.Key).ToArray();
}
async Task Check(string name,byte[] body,uint? moved=null,bool select=false,bool fault=false,bool resync=false,bool silent=false,bool aba=false,bool reconnect=false,ushort? destination=null){
    Console.WriteLine("MAIN_BAG_MOVE_CASE "+name);
    byte[][] selection=[];
    if(reconnect){
        session.Stream=null;unregister.Invoke(game,[session]);
        session=new GameSession{Authed=true,Account=owner,Roster=source.ListCharacters(owner),Phase="Roster",Stream=stream,GamePort=10019,Perks=SoloPerks.Legacy,IsLoopback=true};
    }
    if(select){
        if(session.Selected!=null)await Call(7,[]);
        selection=(await Call(4,[0,0])).Where(f=>Frame(f,0,13)&&f.Length>16&&f[16]==0).ToArray();
        if(!(bool)current.Invoke(game,[session])!||session.Phase!="Town"||selection.Length!=1)throw new InvalidOperationException("Source C4 bag projection failed");
    }
    if(aba){
        var oldSelected=session.Selected!;
        var oldState=oldSelected.StateJson;
        var oldToken=oldSelected.FixedMaterialRevision;
        var raw=Physical(role.Id).ToJsonString();
        if(source.AddInventoryItem(owner,sibling.Id,3037,1).Row==null||!source.RemoveInventoryItem(owner,sibling.Id,3037,1).Ok)
            throw new InvalidOperationException("Actual source ABA failed");
        var fresh=source.FindCharacter(role.Id)!;
        if(oldState!=fresh.StateJson||oldToken==fresh.FixedMaterialRevision||raw!=Physical(role.Id).ToJsonString())
            throw new InvalidOperationException("Same role and same value must have distinct hidden token");
    }
    long now=DateTimeOffset.UtcNow.ToUnixTimeSeconds();
    var before=new{Revision=Rev(),Globals=World(),Role=Physical(role.Id),Sibling=Physical(sibling.Id)};
    if(fault)Exec("CREATE TRIGGER bag_move_fault BEFORE UPDATE ON cn100_world FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='main bag rollback fixture'");
    byte[][] frames;
    try{frames=await Call(19,body);}finally{if(fault)Exec("DROP TRIGGER bag_move_fault");}
    var after=new{Revision=Rev(),Globals=World(),Role=Physical(role.Id),Sibling=Physical(sibling.Id)};
    bool success=moved.HasValue;
    // The original source publishes active saved buff-switch deltas after
    // the ordinary move packets. A real growth contract can activate a
    // previously retained/inactive equipment reference.
    int regularFrames=frames.Length;
    if(success&&SkillSwitchCN.Has(before.Role.Deserialize<CharRow>()!)){
        var priorSwitch=source.ActiveSwitch(before.Role.Deserialize<CharRow>()!);
        var nextSwitch=source.ActiveSwitch(after.Role.Deserialize<CharRow>()!);
        bool fullSwitch=priorSwitch.Skill!=nextSwitch.Skill;
        var builder=typeof(GameServer).GetMethod("SwitchPacket",BindingFlags.Static|BindingFlags.NonPublic)!;
        var delta=(byte[])builder.Invoke(null,new object?[]{nextSwitch,fullSwitch?null:priorSwitch})!;
        if(fullSwitch||delta[0]!=0){
            if(regularFrames<1||!Frame(frames[^1],0,fullSwitch?(ushort)1361:(ushort)1360)||!frames[^1][16..].SequenceEqual(delta))
                throw new InvalidOperationException("Source active switch delta mismatch "+name);
            regularFrames--;
        }
    }
    bool wornMove=body.Length==28&&((body[0] is 3 or 17)||(body[11] is 3 or 17));
    if(after.Revision!=before.Revision+(success?1:0)||!JsonNode.DeepEquals(before.Sibling,after.Sibling)||
        !JsonNode.DeepEquals(before.Globals,after.Globals)||(!success&&!JsonNode.DeepEquals(before.Role,after.Role)))
        throw new InvalidOperationException("Source world/role commit contract "+name);
    if(silent){if(frames.Length!=0)throw new InvalidOperationException("Source silent C19 "+name);}
    else{
        ushort from=BitConverter.ToUInt16(body,1),to=BitConverter.ToUInt16(body,12);
        uint item=BitConverter.ToUInt32(body,3);
        byte firstList=body.Length==28?body[0]:(byte)0,secondList=body.Length==28?body[11]:(byte)0;
        var expected=success?Packets.MoveItemspaceAck(firstList,from,moved!.Value,secondList,destination??to):Packets.MoveItemspaceFail(2,firstList,secondList,item);
        if(wornMove&&success){
            ushort bag=firstList==0?from:destination??to;
            bool emptied=!CharStore.GetInventory(after.Role.Deserialize<CharRow>()!).Any(i=>i.Slot==bag);
            int at=2;
            ushort actor=firstList==0?destination??to:from;
            bool armor=actor is >=14 and <=18;
            if(regularFrames!=(emptied?6:5)||!Frame(frames[0],1,19)||!frames[0][16..].SequenceEqual(expected)||
                !Frame(frames[1],0,13)||frames[1][16]!=0||
                (emptied&&!Frame(frames[at++],0,14))||
                (!armor&&!Frame(frames[at++],0,2))||
                !Frame(frames[at++],0,2)||!Frame(frames[at++],0,14)||
                (armor&&!Frame(frames[at++],0,19))||at!=regularFrames)
                throw new InvalidOperationException("Source equipped equipment refresh contract "+name);
        }else if(regularFrames!=(success?2:resync?3:1)||!Frame(frames[0],1,19)||!frames[0][16..].SequenceEqual(expected)||
            ((success||resync)&&(!Frame(frames[1],0,13)||frames[1][16]!=0))||
            (resync&&(!Frame(frames[2],0,13)||frames[2][16]!=3)))
            throw new InvalidOperationException("Source C19/N13 contract "+name);
    }
    if(success){
        if(!Totals(before.Role,wornMove).SequenceEqual(Totals(after.Role,wornMove)))throw new InvalidOperationException("Source total items not conserved "+name);
        var a=State(before.Role);var b=State(after.Role);
        a.Remove("inventory");b.Remove("inventory");a.Remove("adventure_item_expiry");b.Remove("adventure_item_expiry");
        bool gearMove=body.Length==28&&(armorItems.Contains(BitConverter.ToUInt32(body,3))||armorItems.Contains(BitConverter.ToUInt32(body,14)));
        if(wornMove){a.Remove("equipment");b.Remove("equipment");}
        if(gearMove)foreach(string key in new[]{"unsealed","durability","equipment_craft","change_ability","skill_switch_cn"}){a.Remove(key);b.Remove(key);}
        if(!JsonNode.DeepEquals(a,b))throw new InvalidOperationException("Source unrelated slot metadata changed "+name);
    }
    cases.Add(new{Name=name,Body=body,Fault=fault,Select=select,Aba=aba,Reconnect=reconnect,Now=now,Before=before,After=after,Frames=frames,SelectedFrames=selection});
}
long Count(int slot,long item)=>CharStore.GetInventory(source.FindCharacter(role.Id)).Where(r=>r.Slot==slot&&r.ItemId==item).Sum(r=>r.Count);
void DateAt(int slot,long? expected){
    var actual=State(Physical(role.Id))["adventure_item_expiry"]?[slot.ToString()];
    if(!JsonNode.DeepEquals(actual,expected.HasValue?new JsonArray(prototype,expected.Value):null))
        throw new InvalidOperationException("Source deadline mismatch slot="+slot);
}
await Check("unselected",Move(121,3027,122,3027));
await Check("expired-hidden",Move(71,prototype,72,0),select:true);
await Check("locked-false-key-source",Move(130,3027,135,0));
await Check("locked-target",Move(121,3027,132,0));
await Check("sort-locked-source",Move(131,3027,135,0));
await Check("same-slot",Move(121,3027,121,3027));
await Check("reserved-wallet-position",Move(0,0,121,3027));
await Check("wrong-tab-material-quickbar",Move(121,3027,4,0));
await Check("stale-src-code",Move(121,3030,122,3027),resync:true);
await Check("stale-dst-code",Move(121,3027,122,0),resync:true);
await Check("both-empty",Move(135,0,136,0));
await Check("drag-merge",Move(121,3027,122,3027),moved:10);
await Check("duplicate-stale-drag",Move(121,3027,122,3027),resync:true);
await Check("empty-first-reverse",Move(121,uint.MaxValue,122,3027),moved:0);
await Check("different-item-swap",Move(123,3030,124,3028),moved:0);
await Check("repeat-stale-swap",Move(123,3030,124,3028),resync:true);
await Check("slot-metadata-prevents-merge",Move(125,3027,126,3027),moved:0);
if(Count(125,3027)!=6||Count(126,3027)!=4||State(Physical(role.Id))["unsealed"]?["125"]==null||
    !JsonNode.DeepEquals(State(Physical(role.Id))["adventure_item_expiry"]?["126"],new JsonArray(3027,deadlineB)))
    throw new InvalidOperationException("Source metadata-preserving swap contract");
await Check("bounded-cap-merge",Move(128,3151,127,3151),moved:2);
if(Count(128,3151)!=3||Count(127,3151)!=int.MaxValue)throw new InvalidOperationException("Source capped merge conservation");
await Check("full-cap-fallback-swap",Move(128,3151,127,3151),moved:0);
if(Count(128,3151)!=int.MaxValue||Count(127,3151)!=3)throw new InvalidOperationException("Source no-room original swap");
await Check("explicit-split",Move(121,3027,129,0,4),moved:4);
await Check("explicit-merge",Move(129,3027,121,3027,2),moved:2);
await Check("insufficient-split",Move(129,3027,121,3027,9));
await Check("explicit-incompatible",Move(121,3027,123,3028,1));
await Check("split-empty-source",Move(122,0,129,3027,1));
await Check("outside-expanded-range",Move(134,3156,161,0));
await Check("within-expanded-range",Move(134,3156,153,0),moved:0);
await Check("consumable-quickbar",Move(65,6002,3,0),moved:0);
await Check("quickbar-split",Move(3,6002,67,0,2),moved:2);
await Check("nonplain-binding-swap",Move(233,3610,234,3610),moved:0);
await Check("prototype-overlimit-drag",Move(68,prototype,69,0));
await Check("prototype-legacy-split",Move(68,prototype,69,0,1),moved:1);
DateAt(68,deadlineA);DateAt(69,deadlineA);
await Check("prototype-no-stack",Move(68,prototype,69,prototype,1));
await Check("prototype-date-swap",Move(69,prototype,70,prototype),moved:0);
DateAt(69,deadlineB);DateAt(70,deadlineA);
await Check("prototype-unstamped-move",Move(73,prototype,74,0),moved:0);
DateAt(73,null);DateAt(74,null);
await Check("save-failure",Move(153,3156,135,0),fault:true);
await Check("save-retry",Move(153,3156,135,0),moved:0);
await Check("locked-after-reselect",Move(130,3027,136,0),select:true);
await Check("silent-short-body",[0,0],silent:true);
await Check("positive-fixed-current",Move(135,3156,136,0),moved:0);
await Check("positive-fixed-aba-old-token-reject",Move(136,3156,135,0),aba:true);
await Check("positive-fixed-aba-current-after-reconnect",Move(136,3156,135,0),moved:0,select:true,reconnect:true);
// These two finite, trade-bound material templates use ordinary explicit
// bag moves, but must never inherit unrestricted drag merging.
await Check("finite-material-drag-swap",Move(137,10002610,138,10002610),moved:0);
if(Count(137,10002610)!=10||Count(138,10002610)!=995)throw new InvalidOperationException("Source finite binding swap contract");
await Check("finite-material-explicit-at-cap",Move(138,10002610,137,10002610,990),moved:990);
if(Count(137,10002610)!=1000||Count(138,10002610)!=5)throw new InvalidOperationException("Source finite stack cap contract");
await Check("finite-material-explicit-over-cap",Move(138,10002610,137,10002610,1));
await Check("finite-material-empty-slot",Move(139,10002617,141,0),moved:0);
await Check("finite-material-explicit-split",Move(140,10002617,141,10002617,10),moved:10);
if(Count(140,10002617)!=10||Count(141,10002617)!=25)throw new InvalidOperationException("Source finite split conservation contract");
await Check("catalog-finite-drag-cap",Move(143,2680313,142,2680313),moved:5);
if(Count(142,2680313)!=1000||Count(143,2680313)!=5)throw new InvalidOperationException("Source catalog finite merge conservation");
await Check("catalog-finite-explicit-over-cap",Move(143,2680313,142,2680313,1));
await Check("catalog-unlimited-drag",Move(145,3019,146,3019),moved:4);
await Check("catalog-unlimited-split",Move(146,3019,147,0,3),moved:3);
if(Count(145,3019)!=0||Count(146,3019)!=8||Count(147,3019)!=3)throw new InvalidOperationException("Source catalog material split conservation");
await Check("catalog-expert-tab-drag",Move(235,3227,236,3227),moved:5);
if(Count(235,3227)!=0||Count(236,3227)!=12)throw new InvalidOperationException("Source catalog expert material conservation");
// Existing instances, including equal templates and stored switch references,
// travel with their original metadata. No new instance is minted by movement.
await Check("gear-stale-empty-source",Move(18,10400,16,10400),resync:true);
await Check("gear-locked-source",Move(15,10425,17,0));
await Check("gear-locked-empty-target",Move(9,10401,14,0));
await Check("gear-quantity-two-rejected",Move(9,10401,17,0,2));
await Check("gear-wrong-tab",Move(9,10401,80,0));
await Check("gear-same-template-instance-exchange",Move(9,10401,10,10401,1),moved:0);
var gearState=State(Physical(role.Id));
if(gearState["equipment_craft"]!["10"]!["Upgrade"]!.GetValue<int>()!=3||
    gearState["equipment_craft"]!["10"]!["OriginalNote"]!["keep"]!.GetValue<int>()!=7||
    gearState["equipment_craft"]!["9"]!["GrowthUntil"]!.GetValue<long>()!=deadlineA||
    gearState["durability"]!["9"]!.GetValue<int>()!=20||gearState["durability"]!["10"]!.GetValue<int>()!=10||
    gearState["skill_switch_cn"]!["Parts"]![0]!["Slot"]!.GetValue<int>()!=10)
    throw new InvalidOperationException("Source identical template instance metadata did not move");
await Check("gear-legacy-worn-attribute-preservation",Move(11,10403,13,0,1),moved:1);
gearState=State(Physical(role.Id));
if(!JsonNode.DeepEquals(gearState["unsealed"]?["65549"],Seal(4))||
   gearState["durability"]!["65549"]!.GetValue<int>()!=8||gearState["durability"]!["13"]!.GetValue<int>()!=12)
    throw new InvalidOperationException("Source original worn attributes lost");
await Check("gear-timed-original-quick-slot",Move(12,10419,5,0),moved:0);
if(!JsonNode.DeepEquals(State(Physical(role.Id))["adventure_item_expiry"]?["5"],new JsonArray(10419,deadlineB)))
    throw new InvalidOperationException("Source original equipment deadline lost");
await Check("gear-other-template-swap",Move(5,10419,13,10403),moved:0);
await Check("gear-expanded-slot",Move(10,10401,48,0,1),moved:1);
await Check("gear-outside-expansion",Move(48,10401,49,0));
await Check("gear-world-rollback",Move(48,10401,17,0),fault:true);
await Check("gear-world-retry",Move(48,10401,17,0),moved:0);
await Check("gear-stale-reselect",Move(48,10401,17,0),resync:true,select:true);
gearState=State(Physical(role.Id));
if(gearState["equipment_craft"]!["17"]!["OriginalNote"]!["keep"]!.GetValue<int>()!=7||
    gearState["skill_switch_cn"]!["Parts"]![0]!["Slot"]!.GetValue<int>()!=17||
    !JsonNode.DeepEquals(gearState["adventure_item_expiry"]?["13"],new JsonArray(10419,deadlineB)))
    throw new InvalidOperationException("Source final instance, ref or deadline mismatch");
// Actual source ordinary armor wear/unequip, both exchange directions.
// Test contract stored in this isolated world, never a client-supplied grant.
await Check("wear-quantity-two-rejected",Wear(0,17,10401,3,14,10400,2));
await Check("wear-invalid-slot",Wear(0,17,10401,3,999,0,1));
await Check("wear-above-actual-contract-level",Wear(0,13,10419,3,14,10400,1));
await Check("wear-locked-existing-bag",Wear(0,19,10400,3,14,10400,1),resync:true);
await Check("wear-eligible-existing-contract",Wear(0,17,10401,3,14,10400,1),moved:1);
var wearState=State(Physical(role.Id));
if(wearState["equipment_craft"]!["65549"]!["OriginalNote"]!["keep"]!.GetValue<int>()!=7||
   wearState["skill_switch_cn"]!["Parts"]![0]!["List"]!.GetValue<int>()!=3||
   wearState["skill_switch_cn"]!["Parts"]![0]!["Slot"]!.GetValue<int>()!=14||
   wearState["durability"]!["17"]!.GetValue<int>()!=8)
    throw new InvalidOperationException("Source equipped original metadata/ref/worn return differs");
await Check("wear-same-id-distinct-instance",Wear(0,9,10401,3,14,10401,1),moved:1);
wearState=State(Physical(role.Id));
if(wearState["equipment_craft"]!["65549"]!["GrowthUntil"]!.GetValue<long>()!=deadlineA||
   wearState["equipment_craft"]!["9"]!["OriginalNote"]!["keep"]!.GetValue<int>()!=7||
   wearState["skill_switch_cn"]!["Parts"]![0]!["List"]!.GetValue<int>()!=0||
   wearState["skill_switch_cn"]!["Parts"]![0]!["Slot"]!.GetValue<int>()!=9)
    throw new InvalidOperationException("Source equipped identical ID copy/ref corrupted");
await Check("wear-auto-unequip",Wear(3,14,10401,0,ushort.MaxValue,0),moved:1,destination:10);
await Check("wear-auto-re-equip",Wear(0,10,10401,3,ushort.MaxValue,0),moved:1,destination:14);
await Check("wear-reverse-empty-bag-unequip",Wear(0,20,0,3,14,10401),moved:1);
await Check("wear-original-list17",Wear(0,20,10401,17,14,0),moved:1);
await Check("wear-mysql-rollback",Wear(3,14,10401,0,21,0),fault:true,resync:true);
await Check("wear-mysql-retry",Wear(3,14,10401,0,21,0),moved:1);
await Check("wear-duplicate-stale-after-reselect",Wear(3,14,10401,0,21,0),select:true,resync:true);
wearState=State(Physical(role.Id));
if(wearState["equipment_craft"]!["21"]!["GrowthUntil"]!.GetValue<long>()!=deadlineA||
   wearState["equipment_craft"]!["9"]!["OriginalNote"]!["keep"]!.GetValue<int>()!=7||
   wearState["skill_switch_cn"]!["Parts"]![0]!["Slot"]!.GetValue<int>()!=9)
    throw new InvalidOperationException("Source final wear physical state differs");
// Other source-confirmed armor types, with distinct source worn actors and
// different original durability. Existing instances only; exact source wear.
await Check("armor-catalog-different-type-bag-swap",Move(22,14000,23,16000,1),moved:0);
await Check("armor-catalog-wrong-actor",Wear(0,22,16000,3,15,0,1));
await Check("armor-catalog-actor18",Wear(0,22,16000,3,18,0,1),moved:1);
await Check("armor-catalog-auto-actor15",Wear(0,23,14000,3,ushort.MaxValue,0),moved:1,destination:15);
await Check("armor-catalog-actor16",Wear(0,24,12000,3,16,0,1),moved:1);
await Check("armor-catalog-actor17",Wear(0,25,18000,3,17,0,1),moved:1);
await Check("armor-catalog-other-chest14",Wear(0,26,10000,3,14,0,1),moved:1);
var allWorn=CharStore.GetEquipment(Physical(role.Id).Deserialize<CharRow>()!);
wearState=State(Physical(role.Id));
foreach(var (slot,item,durability) in new (int Slot,uint Item,int Durability)[]{(12,14000,13),(13,10000,19),(14,16000,9),(15,12000,15),(16,18000,7)}){
    if(!allWorn.Any(r=>r.EquipSlot==slot&&r.ItemId==item)||
       wearState["durability"]![(65536+slot).ToString()]!.GetValue<int>()!=durability)
        throw new InvalidOperationException("Source catalog worn slot/durability changed "+slot);
}
if(wearState["equipment_craft"]!["65550"]!["GrowthUntil"]!.GetValue<long>()!=deadlineB||
   wearState["equipment_craft"]!["65548"]!["OriginalNote"]!["keep"]!.GetValue<int>()!=15)
    throw new InvalidOperationException("Source catalog original armor instance state lost");
await Check("armor-catalog-other-type-sql-rollback",Wear(3,18,16000,0,22,0),fault:true,resync:true);
await Check("armor-catalog-other-type-sql-retry",Wear(3,18,16000,0,22,0),moved:1);
await Check("armor-catalog-unequip-actor15",Wear(3,15,14000,0,23,0),moved:1);
await Check("armor-catalog-unequip-actor16",Wear(3,16,12000,0,24,0),moved:1);
await Check("armor-catalog-unequip-actor17",Wear(3,17,18000,0,25,0),moved:1);
await Check("armor-catalog-unequip-chest14",Wear(3,14,10000,0,26,0),moved:1);
await Check("armor-catalog-stale-other-type-after-reselect",Wear(3,18,16000,0,22,0),select:true,resync:true);
wearState=State(Physical(role.Id));
if(wearState["equipment_craft"]!["22"]!["GrowthUntil"]!.GetValue<long>()!=deadlineB||
   wearState["equipment_craft"]!["23"]!["OriginalNote"]!["keep"]!.GetValue<int>()!=15)
    throw new InvalidOperationException("Source final ordinary armor original fields lost");
// Source-free ordinary nonrepairable jewelry has no invented durability.
// It uses different original actor positions and non-armor refresh frames.
await Check("accessory-bag-different-type-swap",Move(27,20000,28,22000,1),moved:0);
await Check("accessory-wrong-actor",Wear(0,27,22000,3,19,0,1));
await Check("accessory-above-actual-contract-level",Wear(0,30,20261,3,19,0,1));
await Check("accessory-actor19",Wear(0,28,20000,3,19,0,1),moved:1);
await Check("accessory-auto-actor20",Wear(0,27,22000,3,ushort.MaxValue,0),moved:1,destination:20);
await Check("accessory-actor21",Wear(0,29,24000,3,21,0,1),moved:1);
var jewelryWorn=CharStore.GetEquipment(Physical(role.Id).Deserialize<CharRow>()!);
wearState=State(Physical(role.Id));
foreach(var (slot,item) in new (int Slot,uint Item)[]{(21,20000),(22,22000),(23,24000)}){
    if(!jewelryWorn.Any(r=>r.EquipSlot==slot&&r.ItemId==item)||
       wearState["durability"]?[(65536+slot).ToString()]!=null)
        throw new InvalidOperationException("Source jewelry slot/no-durability contract changed "+slot);
}
if(wearState["equipment_craft"]!["65557"]!["GrowthUntil"]!.GetValue<long>()!=deadlineA||
   wearState["equipment_craft"]!["65557"]!["OriginalNote"]!["keep"]!.GetValue<int>()!=19||
   wearState["equipment_craft"]!["65558"]!["Upgrade"]!.GetValue<int>()!=1)
    throw new InvalidOperationException("Source original jewelry instance metadata lost");
await Check("accessory-transaction-rollback",Wear(3,19,20000,0,28,0),fault:true,resync:true);
await Check("accessory-transaction-retry",Wear(3,19,20000,0,28,0),moved:1);
await Check("accessory-reverse-unequip-actor20",Wear(0,27,0,3,20,22000),moved:1);
await Check("accessory-list17-unequip-actor21",Wear(17,21,24000,0,29,0),moved:1);
await Check("accessory-stale-after-reselect",Wear(3,19,20000,0,28,0),select:true,resync:true);
wearState=State(Physical(role.Id));
if(wearState["equipment_craft"]!["28"]!["GrowthUntil"]!.GetValue<long>()!=deadlineA||
   wearState["equipment_craft"]!["28"]!["OriginalNote"]!["keep"]!.GetValue<int>()!=19||
   wearState["equipment_craft"]!["27"]!["Upgrade"]!.GetValue<int>()!=1||
   wearState["durability"]?["28"]!=null||wearState["durability"]?["27"]!=null||wearState["durability"]?["29"]!=null)
    throw new InvalidOperationException("Source final jewelry original fields changed");
// Existing weapons with explicit original job masks. This role is actual
// job 0 level 1, with the persisted source growth contract. It may own
// other jobs' weapons, but cannot equip them through the ordinary route.
await Check("weapon-bag-other-job-owned-swap",Move(31,27001,32,29001,1),moved:0);
await Check("weapon-wrong-job-even-with-contract",Wear(0,31,29001,3,12,27000,1));
await Check("weapon-above-actual-contract-level",Wear(0,33,27029,3,12,27000,1));
await Check("weapon-wrong-actor",Wear(0,32,27001,3,14,0,1));
await Check("weapon-quantity-two-rejected",Wear(0,32,27001,3,12,27000,2));
await Check("weapon-correct-job-and-level-contract",Wear(0,32,27001,3,12,27000,1),moved:1);
var weaponState=State(Physical(role.Id));
var weaponRef=weaponState["skill_switch_cn"]!["Parts"]!.AsArray().Single(p=>p!["Target"]!.GetValue<int>()==12)!;
if(weaponState["equipment_craft"]!["65547"]!["GrowthUntil"]!.GetValue<long>()!=deadlineB||
   weaponState["equipment_craft"]!["32"]!["OriginalNote"]!["keep"]!.GetValue<int>()!=47||
   weaponState["durability"]!["65547"]!.GetValue<int>()!=22||weaponState["durability"]!["32"]!.GetValue<int>()!=17||
   weaponRef["List"]!.GetValue<int>()!=0||weaponRef["Slot"]!.GetValue<int>()!=32)
    throw new InvalidOperationException("Source weapon original instance, deadline or registered reference changed");
await Check("weapon-equal-template-distinct-copies",Wear(0,36,27001,3,12,27001,1),moved:1);
weaponState=State(Physical(role.Id));
if(weaponState["equipment_craft"]!["65547"]!["OriginalNote"]!["keep"]!.GetValue<int>()!=36||
   weaponState["equipment_craft"]!["36"]!["GrowthUntil"]!.GetValue<long>()!=deadlineB)
    throw new InvalidOperationException("Source equal weapon instances merged or lost original fields");
await Check("weapon-different-compatible-job-mask",Wear(0,35,27850,3,12,27001,1),moved:1);
await Check("weapon-transaction-rollback",Wear(3,12,27850,0,37,0),fault:true,resync:true);
await Check("weapon-transaction-retry",Wear(3,12,27850,0,37,0),moved:1);
await Check("weapon-auto-compatible-equip",Wear(0,37,27850,3,ushort.MaxValue,0),moved:1,destination:12);
await Check("weapon-reverse-empty-bag-unequip",Wear(0,38,0,3,12,27850),moved:1);
await Check("weapon-stale-after-reselect",Wear(3,12,27850,0,38,0),select:true,resync:true);
weaponState=State(Physical(role.Id));
if(weaponState["equipment_craft"]!["32"]!["OriginalNote"]!["keep"]!.GetValue<int>()!=47||
   weaponState["equipment_craft"]!["36"]!["GrowthUntil"]!.GetValue<long>()!=deadlineB||
   weaponState["equipment_craft"]!["35"]!["OriginalNote"]!["keep"]!.GetValue<int>()!=36||
   weaponState["durability"]!["38"]!.GetValue<int>()!=19)
    throw new InvalidOperationException("Source final weapon original records lost");
if(Enumerable.Range(90,7).Any(slot=>!CharStore.AllowedBagPosition(source.FindCharacter(role.Id),8474,slot))||
   CharStore.AllowedBagPosition(source.FindCharacter(role.Id),8474,105))
    throw new InvalidOperationException("Recovery fixture must use existing open potion tab slots");
await Check("recovery-locked-source",Move(93,1113,94,0));
await Check("recovery-locked-target",Move(92,1113,93,1113));
await Check("recovery-wrong-tab",Move(90,8474,289,0));
await Check("recovery-closed-tab-slot",Move(90,8474,105,0));
await Check("recovery-excess-count",Move(90,8474,94,0,99));
await Check("recovery-rollback",Move(90,8474,94,0,2),fault:true);
await Check("recovery-partial-split",Move(90,8474,94,0,2),moved:2);
await Check("recovery-explicit-merge",Move(94,8474,90,8474,1),moved:1);
await Check("recovery-same-template-swap",Move(94,8474,90,8474),moved:0);
await Check("recovery-full-drag",Move(94,8474,95,0),moved:0);
await Check("recovery-hp-mp-swap",Move(91,1107,92,1113),moved:0);
await Check("recovery-hp-split-reselect",Move(92,1107,96,0,3),select:true,moved:3);
await Check("recovery-stale-old-location",Move(94,8474,95,8474),resync:true);
if(Count(90,8474)!=1||Count(95,8474)!=5||Count(94,8474)!=0||Count(91,1113)!=9||
   Count(92,1107)!=5||Count(96,1107)!=3||Count(93,1113)!=2)
    throw new InvalidOperationException("Recovery original assets not conserved");
session.Stream=null;unregister.Invoke(game,[session]);
File.WriteAllBytes(output,JsonSerializer.SerializeToUtf8Bytes(new{InitialAccount=initialAccount,Initial=initial,Cases=cases}));
Console.WriteLine($"CSHARP_MAIN_BAG_MOVE_SOURCE_PASS cases={cases.Count}");
