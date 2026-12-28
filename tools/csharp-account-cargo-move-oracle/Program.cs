using System.Reflection;
using System.IO.Compression;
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
var sqlUser=Required("RUST_ACCOUNT_MOVE_SQL_USER");
var owner=Required("RUST_ACCOUNT_MOVE_TEST_ACCOUNT");
var otherOwner=Required("RUST_ACCOUNT_MOVE_OTHER_ACCOUNT");
var loginPassword=Required("RUST_ACCOUNT_MOVE_LOGIN_PASSWORD");
var otherPassword=Required("RUST_ACCOUNT_MOVE_OTHER_PASSWORD");
if(!RandomSuffix(sqlUser,"cn100_audit_",12)||!RandomSuffix(owner,"acmove_",8)||!RandomSuffix(otherOwner,"acpeer_",8)||
    !RandomSuffix(loginPassword,"",48)||!RandomSuffix(otherPassword,"",48)||!RandomSuffix(options.Password,"",48))
    throw new InvalidOperationException("Invalid isolated credentials");
if(options.Server!="127.0.0.1"||options.Port!=33360||options.UserID!=sqlUser||
    !options.Database.StartsWith("dnf100_acmove_source_")||options.Database.Length<="dnf100_acmove_source_".Length||
    !options.Database["dnf100_acmove_source_".Length..].All(char.IsAsciiDigit))
    throw new InvalidOperationException("Isolated account cargo move source schema required");
var config=new AppConfig();CharStore.InitializeMySql(config);
var log=new FileLog(Path.Combine(Path.GetDirectoryName(output)!,"source-log"));
var dir=Path.Combine(Path.GetDirectoryName(output)!,"source-world");
var seedStore=new CharStore(config,log,dir);
const int prototype=10302653;
if(seedStore.Counts()!=(0,0)||!seedStore.CreateAccount(owner,loginPassword)||!seedStore.CreateAccount(otherOwner,otherPassword))
    throw new InvalidOperationException("Fresh source schema required");
var role=seedStore.CreateCharacter(owner,"共享仓库",0,0,0)!;
var sibling=seedStore.CreateCharacter(owner,"另一角色",0,1,0)!;
var other=seedStore.CreateCharacter(otherOwner,"独立账号",0,0,0)!;
var capacity=typeof(CharStore).GetMethod("StackCapacity",BindingFlags.Static|BindingFlags.NonPublic)!;
foreach(long item in new long[]{1065,6002,6004,3027,3028,3030,3142,3151,3156,3610,3619}){
    if((long)capacity.Invoke(null,[item])! !=int.MaxValue||
        AccountCargoPolicy.Allows(item,false)!=(item is not (3610 or 3619)))
        throw new InvalidOperationException("Source ordinary binding/capacity changed "+item);
}
foreach(long item in new long[]{8474,1107,1113}){
    bool free=item!=8474;
    if(!RegularPotions.Items.TryGetValue(item,out var potion)||potion.Keep||potion.Title!=0||potion.Second!=0||
       RegularPotions.RequiresSeparateAction(item)||CharStore.CategoryRange(item)!=(65,120)||
       (long)capacity.Invoke(null,[item])! !=int.MaxValue||CharStore.SeparateCopies(item)||CharStore.VoucherDays(item)!=0||
       CharStore.DailyShopItem(item)||CharStore.SpecialWeekly(item)||CharStore.MondayCashItem(item)||CharStore.MonthlyCashItem(item)||
       (bool)typeof(CharStore).GetMethod("RaidWeeklyItem",BindingFlags.Static|BindingFlags.NonPublic)!.Invoke(null,[item])!||
       (bool)typeof(CharStore).GetMethod("SharedStone",BindingFlags.Static|BindingFlags.NonPublic)!.Invoke(null,[item])!||
       AccountCargoPolicy.Binding(item)!=(free?"[free]":"[trade]")||AccountCargoPolicy.Allows(item,false)!=free)
        throw new InvalidOperationException("Shared recovery source metadata changed");
}
foreach(long item in new long[]{10002610,10002617}){
    if((long)capacity.Invoke(null,[item])! !=1000||CharStore.CategoryRange(item).Start!=121||CharStore.IsPlainMoveMaterial(item)||AccountCargoPolicy.Allows(item,false)||AccountCargoPolicy.Allows(item,true))
        throw new InvalidOperationException("Source finite legacy material boundary changed "+item);
}
foreach(var (item,start,cap) in new (long Item,int Start,long Capacity)[]{(2680313,121,1000),(3019,121,int.MaxValue),(3227,233,int.MaxValue)}){
    if((long)capacity.Invoke(null,[item])! !=cap||CharStore.CategoryRange(item).Start!=start||!CharStore.IsPlainMoveMaterial(item)||!AccountCargoPolicy.Allows(item,false))
        throw new InvalidOperationException("Pinned catalog representative changed "+item);
}
if(AccountCargoPolicy.Allows(0,false)||AccountCargoPolicy.Allows(prototype,false)||(long)capacity.Invoke(null,[(long)prototype])! !=1)
    throw new InvalidOperationException("Source prototype boundary changed");
using(var file=File.OpenRead(Required("RUST_ACCOUNT_MOVE_GEAR_CATALOG")))
using(var compressed=new GZipStream(file,CompressionMode.Decompress))
using(var reader=new StreamReader(compressed)){
    if(reader.ReadLine()!="schema=1"||reader.ReadLine()!="source_commit=68d38fbd5e2a26e6cbef6a500325a27299ddac1f"||reader.ReadLine()!="item\tinternal\tdurability")
        throw new InvalidOperationException("Source ordinary shared gear directory header");
    int rows=0;long last=0;
    while(reader.ReadLine() is string line){
        string[] fields=line.Split('\t');long item=long.Parse(fields[0]);int slot=int.Parse(fields[1]),durability=int.Parse(fields[2]);
        if(fields.Length!=3||item<=last||!CharStore.IsKnownEquipment(item)||!CharStore.SeparateCopies(item)||
            CharStore.CategoryRange(item).Start!=9||EquipmentMetadata.WornSlot(item)!=slot||EquipmentMetadata.Rarity(item) is <0 or >1||
            AccountCargoPolicy.Binding(item)!="[free]"||!AccountCargoPolicy.Allows(item,false)||!AccountCargoPolicy.Allows(item,true)||
            CharStore.VoucherDays(item)!=0||RepairCatalog.MaxDurability((int)item)!=durability)
            throw new InvalidOperationException("Source ordinary shared gear directory");
        last=item;rows++;
    }
    if(rows!=2834)throw new InvalidOperationException("Source ordinary shared gear count");
    Console.WriteLine("CSHARP_ACCOUNT_CARGO_ORDINARY_GEAR_CATALOG_PASS templates=2834");
}
using var sql=new MySqlConnection(connection);sql.Open();
JsonNode Read(string command){using var q=new MySqlCommand(command,sql);return JsonNode.Parse((string)q.ExecuteScalar()!)!;}
JsonNode Physical(int id)=>Read("SELECT snapshot_json FROM cn100_characters WHERE character_id="+id);
long Rev(){using var cmd=new MySqlCommand("SELECT revision FROM cn100_world WHERE singleton=1",sql);return Convert.ToInt64(cmd.ExecuteScalar());}
JsonNode World()=>Read("SELECT globals_json FROM cn100_world WHERE singleton=1");
void Exec(string command){using var q=new MySqlCommand(command,sql);q.ExecuteNonQuery();}
void WriteRole(int id,JsonNode data){using var q=new MySqlCommand("UPDATE cn100_characters SET snapshot_json=@row WHERE character_id=@id",sql);q.Parameters.AddWithValue("row",data.ToJsonString());q.Parameters.AddWithValue("id",id);q.ExecuteNonQuery();}
JsonObject State(JsonNode row)=>JsonNode.Parse(row["StateJson"]!.GetValue<string>())!.AsObject();
JsonObject Seal(int id)=>new(){["count"]=1,["ids"]=new JsonArray(id),["w1"]=new JsonArray(2),["w2"]=new JsonArray(3)};
long deadline=DateTimeOffset.UtcNow.ToUnixTimeSeconds()+36000,old=deadline-72000,personalDeadline=deadline+3600;
var r=Physical(role.Id);var state=State(r);state["gold"]=123456;
var bag=state["inventory"]!.AsArray();
for(int i=bag.Count-1;i>=0;i--)if(bag[i]![0]!.GetValue<int>() is 25 or 26 or 27 or 28 or 65 or 67 or >=80 and <=84 or >=121 and <=128 or 233)bag.RemoveAt(i);
bag.Add(new JsonArray(80,1107,8));bag.Add(new JsonArray(81,1113,9));bag.Add(new JsonArray(82,8474,6));bag.Add(new JsonArray(83,1113,2));
bag.Add(new JsonArray(65,6002,6));bag.Add(new JsonArray(67,prototype,1));
bag.Add(new JsonArray(121,3027,10));bag.Add(new JsonArray(122,3030,8));bag.Add(new JsonArray(124,3610,4));
bag.Add(new JsonArray(125,3027,1));bag.Add(new JsonArray(128,3028,1));
bag.Add(new JsonArray(25,14000,1));bag.Add(new JsonArray(26,20000,1));bag.Add(new JsonArray(27,27000,1));bag.Add(new JsonArray(28,14000,1));
state["personal_cargo_items"]=new JsonArray(new JsonArray(0,3151,9),new JsonArray(3,10401,1),new JsonArray(6,prototype,1));
state["unsealed"]=new JsonObject{["131075"]=Seal(1),["25"]=Seal(3)};
state["durability"]=new JsonObject{["131075"]=11,["25"]=11,["27"]=17};
state["equipment_craft"]=new JsonObject{["131075"]=new JsonObject{["Item"]=10401,["Upgrade"]=2},
    ["128"]=new JsonObject{["Item"]=3028,["BoundByWear"]=true},
    ["25"]=new JsonObject{["Item"]=14000,["Upgrade"]=2},["27"]=new JsonObject{["Item"]=27000,["Upgrade"]=1},
    ["28"]=new JsonObject{["Item"]=14000,["BoundByWear"]=true}};
state["change_ability"]=new JsonObject{["131075"]=new JsonArray(10401,65537),["25"]=new JsonArray(14000,65537)};
state["adventure_item_expiry"]=new JsonObject{["67"]=new JsonArray(prototype,deadline),["131078"]=new JsonArray(prototype,personalDeadline)};
state["inventory_locks"]=new JsonObject{["83"]=true,["125"]=true,["126"]=true,["131076"]=true,["131077"]=true};
r["StateJson"]=state.ToJsonString();WriteRole(role.Id,r);
foreach(var who in new[]{sibling,other}){
    var row=Physical(who.Id);var st=State(row);var inv=st["inventory"]!.AsArray();
    for(int i=inv.Count-1;i>=0;i--)if((inv[i]![0]!.GetValue<int>() is 25 or 26 or 27 or 67 or >=80 and <=84 or 121 or 122 or 123) || (who.Id==other.Id && (inv[i]![0]!.GetValue<int>() is >=125 and <=132 or >=235 and <=236)))inv.RemoveAt(i);
    inv.Add(new JsonArray(121,3027,who.Id==sibling.Id?1:2));
    if(who.Id==other.Id){inv.Add(new JsonArray(125,10002610,990));inv.Add(new JsonArray(128,2680313,1000));inv.Add(new JsonArray(129,2680313,5));inv.Add(new JsonArray(130,3019,7));inv.Add(new JsonArray(235,3227,12));}
    st["personal_cargo_items"]=new JsonArray(new JsonArray(1,3156,who.Id==sibling.Id?3:4));
    row["StateJson"]=st.ToJsonString();WriteRole(who.Id,row);
}
var root=World().AsObject();
root["AccountFixedMaterials"]??=new JsonObject();
root["AccountFixedMaterials"]![owner]=new JsonObject{["Version"]=1,["Revision"]=1,["Counts"]=new JsonArray(0,0,0,0,10,0,0,0,0,0,0,0)};
root["AccountCargoCapacity"]??=new JsonObject();root["AccountCargoCapacity"]![owner]=8;root["AccountCargoCapacity"]![otherOwner]=8;
root["AccountCargoItems"]??=new JsonObject();
root["AccountCargoItems"]![owner]=new JsonObject{["Capacity"]=8,["Gold"]=12345,
    ["Items"]=new JsonArray(new JsonArray(0,3027,5),new JsonArray(2,3142,7),new JsonArray(3,3610,2),
        new JsonArray(4,3028,3),new JsonArray(6,prototype,1),new JsonArray(7,prototype,1)),
    ["Attributes"]=new JsonObject{["unsealed"]=new JsonObject{["131076"]=Seal(2)},
        ["adventure_item_expiry"]=new JsonObject{["131078"]=new JsonArray(prototype,deadline),["131079"]=new JsonArray(prototype,old)}}}.ToJsonString();
root["AccountCargoItems"]![otherOwner]=new JsonObject{["Capacity"]=8,["Gold"]=777,
    ["Items"]=new JsonArray(new JsonArray(0,3027,100),new JsonArray(1,10002610,1000),new JsonArray(2,10002617,30)),["UnknownMetadata"]=new JsonObject{["Mark"]=1}}.ToJsonString();
using(var write=new MySqlCommand("UPDATE cn100_world SET globals_json=@root WHERE singleton=1",sql)){
    write.Parameters.AddWithValue("root",root.ToJsonString());write.ExecuteNonQuery();
}
var source=new CharStore(config,log,dir);
JsonNode Account(string id){using var cmd=new MySqlCommand("SELECT snapshot_json FROM cn100_accounts WHERE account_id=@owner",sql);cmd.Parameters.AddWithValue("@owner",id);return JsonNode.Parse((string)cmd.ExecuteScalar()!)!;}
var accounts=new[]{Account(owner),Account(otherOwner)};
var initial=new{Revision=Rev(),Globals=World(),Role=Physical(role.Id),Sibling=Physical(sibling.Id),Other=Physical(other.Id)};
var game=new GameServer(config,source,log,new AuthPending());
using var stream=new MemoryStream();
GameSession Session(string owner)=>new(){Authed=true,Account=owner,Roster=source.ListCharacters(owner),Phase="Roster",Stream=stream,GamePort=10019,Perks=SoloPerks.Legacy,IsLoopback=true};
var session=Session(owner);
var dispatch=typeof(GameServer).GetMethod("DispatchAsync",Private)!;
var current=typeof(GameServer).GetMethod("CurrentPlayer",Private)!;
var unregister=typeof(GameServer).GetMethod("UnregisterOnline",Private)!;
var cases=new List<object>();
async Task<byte[][]> Call(ushort op,byte[] body){
    stream.SetLength(0);stream.Position=0;await(Task)dispatch.Invoke(game,[stream,session,"account-cargo-move-source",op,body])!;
    stream.Position=0;var frames=new List<byte[]>();while(stream.Position<stream.Length)frames.Add(await Wire.ReadServerFrameAsync(stream,CancellationToken.None));return frames.ToArray();
}
byte[] Move(byte from,ushort slot,uint item,uint count,byte to,ushort target){
    var b=new byte[28];b[0]=from;BitConverter.GetBytes(slot).CopyTo(b,1);BitConverter.GetBytes(item).CopyTo(b,3);
    BitConverter.GetBytes(count).CopyTo(b,7);b[11]=to;BitConverter.GetBytes(target).CopyTo(b,12);return b;
}
bool Frame(byte[] frame,byte cls,ushort op)=>frame[0]==cls&&BitConverter.ToUInt16(frame,1)==op;
JsonObject Cargo(JsonNode globals,string owner)=>JsonNode.Parse(globals["AccountCargoItems"]![owner]!.GetValue<string>())!.AsObject();
long Quantity(JsonNode? rows,int slot,long item)=>(rows as JsonArray??new()).Where(v=>v is JsonArray&&v[0]!.GetValue<int>()==slot&&v[1]!.GetValue<long>()==item).Sum(v=>v![2]!.GetValue<long>());
JsonObject Canonical(JsonObject root,string key){
    var result=new JsonObject();if(root[key] is JsonObject map)foreach(var (k,v) in map)
        if(int.TryParse(k,out int pos)&&pos>=131072&&pos<196608)result[k]=v?.DeepClone();
    return result;
}
async Task Check(string name,byte[] body,ushort? target=null,int select=-1,bool fault=false,bool resync=false,bool silent=false,string? account=null,bool aba=false,bool reconnect=false){
    account??=owner;Console.WriteLine("ACCOUNT_MOVE_CASE "+name);
    byte[][] selectedFrames=[];
    if(session.Account!=account||reconnect){session.Stream=null;unregister.Invoke(game,[session]);session=Session(account);}
    if(select>=0){
        if(session.Selected!=null)await Call(7,[]);
        selectedFrames=(await Call(4,[(byte)select,0])).Where(f=>Frame(f,0,13)&&f.Length>16&&f[16]==12).ToArray();
        if(!(bool)current.Invoke(game,[session])!||session.Phase!="Town"||selectedFrames.Length!=1)
            throw new InvalidOperationException("Source C4 account cargo projection failed");
    }
    if(aba){
        var oldSelected=session.Selected!;
        var oldState=oldSelected.StateJson;
        var oldToken=oldSelected.FixedMaterialRevision;
        var oldPhysical=Physical(role.Id).ToJsonString();
        if(source.AddInventoryItem(owner,sibling.Id,3037,1).Row==null||!source.RemoveInventoryItem(owner,sibling.Id,3037,1).Ok)
            throw new InvalidOperationException("Actual source ABA failed");
        var fresh=source.FindCharacter(role.Id)!;
        if(oldSelected.Id!=role.Id||oldState!=fresh.StateJson||oldToken==fresh.FixedMaterialRevision||oldPhysical!=Physical(role.Id).ToJsonString())
            throw new InvalidOperationException("Role bytes and fixed balance must be unchanged with distinct hidden token");
    }
    long now=DateTimeOffset.UtcNow.ToUnixTimeSeconds();
    var before=new{Revision=Rev(),Globals=World(),Role=Physical(role.Id),Sibling=Physical(sibling.Id),Other=Physical(other.Id)};
    if(fault)Exec("CREATE TRIGGER account_move_fault BEFORE UPDATE ON cn100_world FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='account move rollback fixture'");
    byte[][] frames;
    try{frames=await Call(19,body);}finally{if(fault)Exec("DROP TRIGGER account_move_fault");}
    var after=new{Revision=Rev(),Globals=World(),Role=Physical(role.Id),Sibling=Physical(sibling.Id),Other=Physical(other.Id)};
    bool success=target.HasValue;
    var prior=Cargo(before.Globals,account);var next=Cargo(after.Globals,account);
    if(after.Revision!=before.Revision+(success?1:0)||!JsonNode.DeepEquals(prior["Gold"],next["Gold"])
        ||!JsonNode.DeepEquals(before.Globals["AccountCargoCapacity"],after.Globals["AccountCargoCapacity"])
        ||!JsonNode.DeepEquals(Cargo(before.Globals,account==owner?otherOwner:owner),Cargo(after.Globals,account==owner?otherOwner:owner)))
        throw new InvalidOperationException("Source account cargo world/owner contract "+name);
    if(silent){if(frames.Length!=0)throw new InvalidOperationException("Source silent C19 "+name);}
    else{
        byte src=body[0],dst=body[11];ushort srcSlot=BitConverter.ToUInt16(body,1);uint item=BitConverter.ToUInt32(body,3),count=BitConverter.ToUInt32(body,7);
        if(session.Selected!=null){if(src is 36 or 37)src=0;if(dst is 36 or 37)dst=0;}
        var expected=success?Packets.MoveItemspaceAck(src,srcSlot,count,dst,target!.Value):Packets.MoveItemspaceFail(2,src,dst,item);
        if(frames.Length!=(success||resync?3:1)||!Frame(frames[0],1,19)||!frames[0][16..].SequenceEqual(expected)||
            ((success||resync)&&(!Frame(frames[1],0,13)||frames[1][16]!=0||!Frame(frames[2],0,13)||frames[2][16]!=12)))
            throw new InvalidOperationException("Source C19/N13 contract "+name);
        if(success){
            int active=session.Selected!.Id;
            JsonNode oldRow=active==role.Id?before.Role:active==sibling.Id?before.Sibling:before.Other;
            JsonNode newRow=active==role.Id?after.Role:active==sibling.Id?after.Sibling:after.Other;
            var a=State(oldRow);var b=State(newRow);
            if(!JsonNode.DeepEquals(a["personal_cargo_items"],b["personal_cargo_items"]))
                throw new InvalidOperationException("Source personal cargo changed "+name);
            foreach(string key in new[]{"unsealed","durability","equipment_craft","change_ability","adventure_item_expiry"})
                if(!JsonNode.DeepEquals(Canonical(a,key),Canonical(b,key)))throw new InvalidOperationException("Source personal cargo attributes changed "+name);
            bool deposit=src==0;
            var fromOld=deposit?a["inventory"]:prior["Items"];var fromNew=deposit?b["inventory"]:next["Items"];
            var toOld=deposit?prior["Items"]:a["inventory"];var toNew=deposit?next["Items"]:b["inventory"];
            if(Quantity(fromNew,srcSlot,item)!=Quantity(fromOld,srcSlot,item)-count||
                Quantity(toNew,target!.Value,item)!=Quantity(toOld,target.Value,item)+count)
                throw new InvalidOperationException("Source asset count conservation "+name);
        }
    }
    int activeId=session.Selected?.Id??0;
    foreach(var (id,a,b) in new[]{(role.Id,before.Role,after.Role),(sibling.Id,before.Sibling,after.Sibling),(other.Id,before.Other,after.Other)})
        if((!success||id!=activeId)&&!JsonNode.DeepEquals(a,b))throw new InvalidOperationException("Source other/failed character mutation "+name);
    if(!success&&!JsonNode.DeepEquals(before.Globals,after.Globals))throw new InvalidOperationException("Source rejected world mutation "+name);
    cases.Add(new{Name=name,Body=body,Fault=fault,Select=select,Account=account,Aba=aba,Reconnect=reconnect,Now=now,Before=before,After=after,Frames=frames,SelectedFrames=selectedFrames});
}
await Check("unselected",Move(0,121,3027,1,12,0));
await Check("expired-account-withdraw",Move(12,7,prototype,1,0,67),select:0);
await Check("gold-no-gameplay-deposit",Move(0,0,0,1,12,0));
await Check("gold-no-gameplay-withdraw",Move(12,0,0,1,0,0));
await Check("gold-zero-rejected",Move(0,0,0,0,12,0));
await Check("gold-overflow-deposit-rejected",Move(0,0,0,uint.MaxValue,12,0));
await Check("gold-overflow-withdraw-rejected",Move(12,0,0,uint.MaxValue,0,0));
await Check("gold-repeat-rejected",Move(0,0,0,1,12,0));
if(State(Physical(role.Id))["gold"]!.GetValue<int>()!=123456||Cargo(World(),owner)["Gold"]!.GetValue<long>()!=12345)
    throw new InvalidOperationException("Native C19 changed source gold wallets");
await Check("bound-deposit",Move(0,124,3610,1,12,1));
await Check("prototype-binding",Move(0,67,prototype,1,12,1));
await Check("locked-bag-source",Move(0,125,3027,1,12,0));
await Check("locked-account-target",Move(0,121,3027,1,12,5));
await Check("locked-account-source",Move(12,4,3028,1,0,123));
await Check("locked-bag-target",Move(12,0,3027,1,0,126));
await Check("bound-by-wear",Move(0,128,3028,1,12,4));
await Check("wrong-template",Move(0,121,3030,1,12,0));
await Check("wrong-route",Move(12,0,3027,1,2,0));
await Check("stale-count-resync",Move(0,121,3027,99,12,0),resync:true);
await Check("stale-count-locked-target",Move(0,121,3027,99,12,5));
await Check("deposit-stack",Move(0,121,3027,3,12,0),target:0);
await Check("deposit-auto",Move(0,121,3027,2,12,ushort.MaxValue),target:0);
await Check("deposit-whole",Move(0,122,3030,8,12,1),target:1);
await Check("withdraw-redirect",Move(12,0,3027,4,0,123),target:121);
await Check("withdraw-auto-gear-tab",Move(12,1,3030,8,0,ushort.MaxValue),target:122);
await Check("consumable-deposit",Move(0,65,6002,3,12,ushort.MaxValue),target:1);
await Check("wrong-stack",Move(0,65,6002,1,12,0));
await Check("consumable-withdraw",Move(12,1,6002,2,0,ushort.MaxValue),target:65);
await Check("zero-count",Move(0,65,6002,0,12,1));
await Check("closed-slot",Move(0,65,6002,1,12,8));
await Check("rollback",Move(0,65,6002,2,12,1),fault:true);
await Check("retry",Move(0,65,6002,2,12,1),target:1);
await Check("legacy-bound-withdraw",Move(12,3,3610,2,0,233),target:233);
await Check("sibling-withdraw",Move(12,0,3027,2,0,121),target:121,select:1);
await Check("sibling-cargo-lock-local",Move(12,4,3028,1,0,122),target:122);
await Check("sibling-deposit-back",Move(0,122,3028,1,12,4),target:4);
await Check("legacy-prototype-single-withdraw",Move(12,6,prototype,1,0,67),target:67);
if(!JsonNode.DeepEquals(State(Physical(sibling.Id))["adventure_item_expiry"]?["67"],new JsonArray(prototype,deadline))||
    Cargo(World(),owner)["Attributes"]?["adventure_item_expiry"]?["131078"]!=null)
    throw new InvalidOperationException("Source original account expiry not transferred");
await Check("prototype-no-redeposit",Move(0,67,prototype,1,12,6));
await Check("original-role-reselect",Move(12,0,3027,4,0,121),target:121,select:0);
await Check("repeat-empty-row",Move(12,0,3027,1,0,121));
await Check("legacy-list-alias",Move(37,65,6002,1,12,1),target:1);
await Check("short-body",[0,12],silent:true);
await Check("foreign-owner-independent-no-redirect",Move(12,0,3027,1,0,123),target:123,select:0,account:otherOwner);
await Check("positive-fixed-current",Move(0,65,6002,1,12,1),target:1,select:0,account:owner);
await Check("positive-fixed-aba-old-token-reject",Move(0,121,3027,1,12,0),aba:true);
await Check("positive-fixed-aba-current-after-reconnect",Move(0,121,3027,1,12,0),target:0,select:0,reconnect:true);
// Bound material remains local to its selected character on rejected deposit.
// The positive paths recover already-present legacy account-warehouse stacks.
await Check("finite-bound-deposit-rejected",Move(0,125,10002610,1,12,3),select:0,account:otherOwner);
await Check("finite-legacy-withdraw-at-cap",Move(12,1,10002610,10,0,125),target:125,account:otherOwner);
await Check("finite-legacy-withdraw-over-cap",Move(12,1,10002610,1,0,125),account:otherOwner);
await Check("finite-legacy-withdraw-empty",Move(12,1,10002610,20,0,126),target:126,account:otherOwner);
await Check("finite-second-legacy-withdraw",Move(12,2,10002617,10,0,127),target:127,account:otherOwner);
await Check("finite-second-bound-redeposit-rejected",Move(0,127,10002617,1,12,2),account:otherOwner);
await Check("catalog-finite-deposit-at-cap",Move(0,128,2680313,1000,12,3),target:3,account:otherOwner);
await Check("catalog-finite-deposit-over-cap",Move(0,129,2680313,1,12,3),account:otherOwner);
await Check("catalog-finite-withdraw-split",Move(12,3,2680313,990,0,128),target:128,account:otherOwner);
await Check("catalog-finite-withdraw-at-cap",Move(12,3,2680313,10,0,128),target:128,account:otherOwner);
await Check("catalog-material-deposit",Move(0,130,3019,3,12,3),target:3,account:otherOwner);
await Check("catalog-material-withdraw-opaque-projection",Move(12,3,3019,1,0,131),target:131,account:otherOwner);
await Check("catalog-expert-deposit",Move(0,235,3227,5,12,4),target:4,account:otherOwner);
await Check("catalog-expert-withdraw-opaque-projection",Move(12,4,3227,2,0,236),target:236,account:otherOwner);
await Check("ordinary-gear-locked-target",Move(0,25,14000,1,12,5),select:0,account:owner);
await Check("ordinary-gear-bound-instance",Move(0,28,14000,1,12,3));
await Check("ordinary-gear-not-stack",Move(0,25,14000,2,12,3));
await Check("ordinary-armor-world-fault",Move(0,25,14000,1,12,3),fault:true);
await Check("ordinary-armor-deposit",Move(0,25,14000,1,12,3),target:3);
await Check("ordinary-armor-sibling-withdraw",Move(12,3,14000,1,0,25),target:25,select:1);
await Check("ordinary-armor-sibling-deposit",Move(0,25,14000,1,12,3),target:3);
await Check("ordinary-foreign-owner-cannot-withdraw",Move(12,3,14000,1,0,25),select:0,account:otherOwner);
await Check("ordinary-armor-owner-withdraw",Move(12,3,14000,1,0,25),target:25,select:0,account:owner);
await Check("ordinary-accessory-deposit",Move(0,26,20000,1,12,3),target:3);
await Check("ordinary-accessory-sibling-withdraw",Move(12,3,20000,1,0,26),target:26,select:1);
await Check("ordinary-weapon-deposit",Move(0,27,27000,1,12,3),target:3,select:0);
await Check("ordinary-weapon-sibling-withdraw",Move(12,3,27000,1,0,27),target:27,select:1);
await Check("ordinary-weapon-repeat-empty",Move(12,3,27000,1,0,27));
var roleFinal=State(Physical(role.Id));var siblingFinal=State(Physical(sibling.Id));
if(Quantity(roleFinal["inventory"],25,14000)!=1||Quantity(siblingFinal["inventory"],26,20000)!=1||Quantity(siblingFinal["inventory"],27,27000)!=1||
    roleFinal["durability"]!["25"]!.GetValue<int>()!=11||siblingFinal["durability"]!["26"]!=null||siblingFinal["durability"]!["27"]!.GetValue<int>()!=17||
    roleFinal["equipment_craft"]!["25"]!["Upgrade"]!.GetValue<int>()!=2||siblingFinal["equipment_craft"]!["27"]!["Upgrade"]!.GetValue<int>()!=1||
    !JsonNode.DeepEquals(roleFinal["unsealed"]!["25"],Seal(3))||!JsonNode.DeepEquals(roleFinal["change_ability"]!["25"],new JsonArray(14000,65537))||
    Cargo(World(),owner)["Items"]!.AsArray().Any(r=>r![0]!.GetValue<int>()==3))
    throw new InvalidOperationException("Source ordinary account instance state");
await Check("recovery-trade-bound-rejected",Move(0,82,8474,1,12,3),select:0,account:owner);
await Check("recovery-locked-source",Move(0,83,1113,1,12,3));
await Check("recovery-closed-cargo",Move(0,80,1107,1,12,8));
await Check("recovery-rollback",Move(0,80,1107,4,12,3),fault:true);
await Check("recovery-hp-deposit",Move(0,80,1107,4,12,3),target:3);
await Check("recovery-stale-count",Move(0,80,1107,99,12,3),resync:true);
await Check("recovery-foreign-withdraw-rejected",Move(12,3,1107,1,0,80),select:0,account:otherOwner);
await Check("recovery-sibling-wrong-tab",Move(12,3,1107,1,0,121),select:1,account:owner);
await Check("recovery-hp-sibling-withdraw",Move(12,3,1107,2,0,80),target:80);
await Check("recovery-hp-sibling-deposit",Move(0,80,1107,1,12,3),target:3);
await Check("recovery-hp-owner-explicit-no-redirect",Move(12,3,1107,1,0,84),target:84,select:0);
await Check("recovery-hp-owner-withdraw-remaining",Move(12,3,1107,2,0,80),target:80);
await Check("recovery-mp-deposit",Move(0,81,1113,9,12,3),target:3);
await Check("recovery-mp-sibling-withdraw",Move(12,3,1113,9,0,81),target:81,select:1);
roleFinal=State(Physical(role.Id));siblingFinal=State(Physical(sibling.Id));
if(Quantity(roleFinal["inventory"],80,1107)!=6||Quantity(roleFinal["inventory"],84,1107)!=1||
   Quantity(siblingFinal["inventory"],80,1107)!=1||Quantity(roleFinal["inventory"],81,1113)!=0||
   Quantity(siblingFinal["inventory"],81,1113)!=9||Quantity(roleFinal["inventory"],83,1113)!=2||
   Quantity(roleFinal["inventory"],82,8474)!=6||
   Cargo(World(),owner)["Items"]!.AsArray().Any(r=>r![0]!.GetValue<int>()==3))
    throw new InvalidOperationException("Shared recovery original asset conservation");
session.Stream=null;unregister.Invoke(game,[session]);
File.WriteAllBytes(output,JsonSerializer.SerializeToUtf8Bytes(new{Accounts=accounts,Initial=initial,Cases=cases}));
Console.WriteLine($"CSHARP_ACCOUNT_CARGO_MOVE_SOURCE_PASS cases={cases.Count}");
