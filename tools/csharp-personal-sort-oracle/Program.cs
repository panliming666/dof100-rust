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
var sqlUser=Required("RUST_PERSONAL_SORT_SQL_USER");
var owner=Required("RUST_PERSONAL_SORT_TEST_ACCOUNT");
var loginPassword=Required("RUST_PERSONAL_SORT_LOGIN_PASSWORD");
if(!RandomSuffix(sqlUser,"cn100_audit_",12)||!RandomSuffix(owner,"sort_",8)||!RandomSuffix(loginPassword,"",48)||!RandomSuffix(options.Password,"",48))
    throw new InvalidOperationException("Invalid isolated credentials");
if(options.Server!="127.0.0.1"||options.Port!=33360||options.UserID!=sqlUser||
    !options.Database.StartsWith("dnf100_sort_source_")||options.Database.Length<="dnf100_sort_source_".Length||
    !options.Database["dnf100_sort_source_".Length..].All(char.IsAsciiDigit))
    throw new InvalidOperationException("Isolated personal sort source schema required");
var config=new AppConfig();CharStore.InitializeMySql(config);
var log=new FileLog(Path.Combine(Path.GetDirectoryName(output)!,"source-log"));
var dir=Path.Combine(Path.GetDirectoryName(output)!,"source-world");
var store=new CharStore(config,log,dir);
if(store.Counts()!=(0,0)||!store.CreateAccount(owner,loginPassword))throw new InvalidOperationException("Fresh source schema required");
var role=store.CreateCharacter(owner,"整理测试",0,0,0)!;
var sibling=store.CreateCharacter(owner,"其他整理",0,1,0)!;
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
var baseline=World();long revision=Rev();var baseRole=Physical(role.Id);var baseSibling=Physical(sibling.Id);
void Exec(string command){using var q=new MySqlCommand(command,sql);q.ExecuteNonQuery();}
void Role(int id,JsonNode data){using var q=new MySqlCommand("UPDATE cn100_characters SET snapshot_json=@row WHERE character_id=@id",sql);q.Parameters.AddWithValue("row",data.ToJsonString());q.Parameters.AddWithValue("id",id);q.ExecuteNonQuery();}
void Seed(int variant){
    using(var q=new MySqlCommand("UPDATE cn100_world SET revision=@rev,globals_json=@root WHERE singleton=1",sql)){
        q.Parameters.AddWithValue("rev",revision);q.Parameters.AddWithValue("root",baseline.ToJsonString());q.ExecuteNonQuery();}
    var row=baseRole.DeepClone().AsObject();var state=JsonNode.Parse(row["StateJson"]!.GetValue<string>())!.AsObject();
    if(variant==0||variant==1)state["personal_cargo_items"]=new JsonArray(new JsonArray(5,3027,variant==0?2:2147483646),new JsonArray(6,3027,3),new JsonArray(3,3030,4),new JsonArray(7,3142,1));
    else if(variant==2){
        state["personal_cargo_items"]=new JsonArray(new JsonArray(5,10401,1),new JsonArray(4,10302653,1),new JsonArray(3,3027,1),new JsonArray(7,3142,1));
        state["inventory_locks"]=new JsonObject{["131079"]=true};
        state["durability"]=new JsonObject{["131077"]=10};
        state["unsealed"]=new JsonObject{["131077"]=new JsonObject{["count"]=1,["ids"]=new JsonArray(1),["w1"]=new JsonArray(2),["w2"]=new JsonArray(3)}};
        state["adventure_item_expiry"]=new JsonObject{["131076"]=new JsonArray(10302653,DateTimeOffset.UtcNow.ToUnixTimeSeconds()+36000)};
    }
    else if(variant==3)state["personal_cargo_items"]=new JsonArray(new JsonArray(8,3027,1));
    else if(variant==5)state["personal_cargo_items"]=new JsonArray(new JsonArray(5,2680313,995),new JsonArray(6,2680313,10),new JsonArray(3,3227,4),new JsonArray(7,3227,6));
    else if(variant==6)state["personal_cargo_items"]=new JsonArray(new JsonArray(5,10002610,6),new JsonArray(6,10002610,4));
    else if(variant==7){state["personal_cargo_items"]=new JsonArray(new JsonArray(5,3019,2),new JsonArray(6,3019,3));state["unknown_slot_metadata"]=new JsonObject{["131077"]=true};}
    else if(variant==8){
        foreach(var (item,wear,max) in new (long,int,int)[]{(14000,12,21),(20000,21,0),(27000,11,45)}){
            if(!CharStore.IsKnownEquipment(item)||!CharStore.SeparateCopies(item)||CharStore.CategoryRange(item).Start!=9||
               EquipmentMetadata.WornSlot(item)!=wear||EquipmentMetadata.Rarity(item) is <0 or >1||
               AccountCargoPolicy.Binding(item)!="[free]"||CharStore.VoucherDays(item)!=0||RepairCatalog.MaxDurability((int)item)!=max)
                throw new InvalidOperationException("Source ordinary gear fixture changed");
        }
        state["personal_cargo_items"]=new JsonArray(new JsonArray(7,14000,1),new JsonArray(5,14000,1),new JsonArray(4,20000,1),new JsonArray(3,27000,1));
        state["inventory_locks"]=new JsonObject{["131075"]=true};
        state["durability"]=new JsonObject{["131079"]=15,["131077"]=11,["131075"]=17};
        state["equipment_craft"]=new JsonObject{["131077"]=new JsonObject{["Item"]=14000,["Upgrade"]=2}};
    }
    else if(variant==9){
        var capacity=typeof(CharStore).GetMethod("StackCapacity",BindingFlags.Static|BindingFlags.NonPublic)!;
        foreach(long item in new long[]{8474,1107,1113}){
            if(!RegularPotions.Items.TryGetValue(item,out var potion)||potion.Keep||potion.Title!=0||potion.Second!=0||
               RegularPotions.RequiresSeparateAction(item)||CharStore.CategoryRange(item)!=(65,120)||
               (long)capacity.Invoke(null,[item])! !=int.MaxValue||CharStore.SeparateCopies(item)||CharStore.VoucherDays(item)!=0||
               CharStore.IsPlainMoveMaterial(item)||CharStore.DailyShopItem(item)||CharStore.SpecialWeekly(item)||
               CharStore.MondayCashItem(item)||CharStore.MonthlyCashItem(item)||
               (bool)typeof(CharStore).GetMethod("RaidWeeklyItem",BindingFlags.Static|BindingFlags.NonPublic)!.Invoke(null,[item])!||
               (bool)typeof(CharStore).GetMethod("SharedStone",BindingFlags.Static|BindingFlags.NonPublic)!.Invoke(null,[item])!)
                throw new InvalidOperationException("Ordinary recovery sort eligibility changed");
        }
        state["personal_cargo_items"]=new JsonArray(new JsonArray(7,8474,2),new JsonArray(5,1107,4),new JsonArray(4,1113,5),
            new JsonArray(6,1107,3),new JsonArray(3,8474,1),new JsonArray(1,3027,6));
        state["inventory_locks"]=new JsonObject{["131075"]=true};
    }
    else state["personal_cargo_items"]=new JsonArray();
    row["StateJson"]=state.ToJsonString();Role(role.Id,row);Role(sibling.Id,baseSibling);Exec("DELETE FROM cn100_documents");
}
byte[] Body(byte order)=>[6,0,0,0,16,2,24,0,32,order];
var dispatch=typeof(GameServer).GetMethod("DispatchAsync",Private)!;
var current=typeof(GameServer).GetMethod("CurrentPlayer",Private)!;
var unregister=typeof(GameServer).GetMethod("UnregisterOnline",Private)!;
var cases=new List<object>();
for(int variant=0;variant<10;variant++){
    Seed(variant);
    var source=new CharStore(config,log,dir);
    var initial=new{Revision=Rev(),Globals=World(),Role=Physical(role.Id),Sibling=Physical(sibling.Id)};
    var game=new GameServer(config,source,log,new AuthPending());using var stream=new MemoryStream();
    var session=new GameSession{Authed=true,Account=owner,Roster=source.ListCharacters(owner),Phase="Roster",Stream=stream,GamePort=10019,Perks=SoloPerks.Legacy,IsLoopback=true};
    async Task<byte[][]> Call(ushort op,byte[] body){stream.SetLength(0);stream.Position=0;await(Task)dispatch.Invoke(game,[stream,session,"personal-sort-source",op,body])!;
        stream.Position=0;var frames=new List<byte[]>();while(stream.Position<stream.Length)frames.Add(await Wire.ReadServerFrameAsync(stream,CancellationToken.None));return frames.ToArray();}
    async Task Check(string name,byte[] body,bool fault=false,bool reselect=false){
        Console.WriteLine("PERSONAL_SORT_CASE "+name);
        if(reselect){await Call(7,[]);await Call(4,[0,0]);if(!(bool)current.Invoke(game,[session])!)throw new InvalidOperationException("Source reselect");}
        var before=new{Revision=Rev(),Role=Physical(role.Id),Sibling=Physical(sibling.Id)};
        long now=DateTimeOffset.UtcNow.ToUnixTimeSeconds();
        if(fault)Exec("CREATE TRIGGER personal_sort_fault BEFORE UPDATE ON cn100_world FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='sort rollback fixture'");
        byte[][] frames;
        try{frames=await Call(20,body);}finally{if(fault)Exec("DROP TRIGGER personal_sort_fault");}
        var after=new{Revision=Rev(),Role=Physical(role.Id),Sibling=Physical(sibling.Id)};
        cases.Add(new{Variant=variant,Name=name,Body=body,Fault=fault,Reselect=reselect,Now=now,Initial=initial,Before=before,After=after,Frames=frames});
    }
    try{
        await Call(4,[0,0]);if(!(bool)current.Invoke(game,[session])!||session.Phase!="Town")throw new InvalidOperationException("Source C4 failed");
        if(variant==0){
            await Check("merge-plain",Body(0));await Check("already-sorted",Body(0));await Check("bad-order",Body(1));await Check("malformed-tag",[6,0,0,0,16,2,24,0,99,0]);
        }else if(variant==1){await Check("bounded-stack-merge",Body(0));}
        else if(variant==2){await Check("metadata-write-failure",Body(0),fault:true);await Check("metadata-sort",Body(0));await Check("metadata-reselect",Body(0),reselect:true);}
        else if(variant==3){await Check("legacy-over-capacity",Body(0));}
        else if(variant==4){await Check("empty-no-save",Body(0));}
        else if(variant==5){
            await Check("catalog-finite-and-expert-sort",Body(0));
            var sorted=CharStore.GetPersonalCargo(source.FindCharacter(role.Id)!);
            if(!sorted.Where(r=>r.ItemId==2680313).OrderBy(r=>r.Slot).Select(r=>r.Count).SequenceEqual(new long[]{1000,5})||!sorted.Where(r=>r.ItemId==3227).Select(r=>r.Count).SequenceEqual(new long[]{10}))
                throw new InvalidOperationException("Source catalog cargo conservation");
            await Check("catalog-sorted-no-op",Body(0));
        }else if(variant==6){
            await Check("known-nonplain-finite-sort",Body(0));
            if(!CharStore.GetPersonalCargo(source.FindCharacter(role.Id)!).Where(r=>r.ItemId==10002610).OrderBy(r=>r.Slot).Select(r=>r.Count).SequenceEqual(new long[]{6,4}))
                throw new InvalidOperationException("Source nonplain cargo merged unexpectedly");
        }else if(variant==8){
            await Check("ordinary-gear-sort-rollback",Body(0),fault:true);
            await Check("ordinary-gear-sort-preserve-instances",Body(0));
            await Check("ordinary-gear-sort-reselect",Body(0),reselect:true);
            var end=JsonNode.Parse(Physical(role.Id)["StateJson"]!.GetValue<string>())!;
            var inventory=end["personal_cargo_items"]!.AsArray().Select(r=>(r![0]!.GetValue<int>(),r[1]!.GetValue<long>(),r[2]!.GetValue<long>())).OrderBy(r=>r.Item1).ToArray();
            if(!inventory.SequenceEqual(new (int,long,long)[]{(0,14000,1),(1,14000,1),(2,20000,1),(3,27000,1)})||
               end["durability"]!["131072"]!.GetValue<int>()!=11||end["durability"]!["131073"]!.GetValue<int>()!=15||
               end["durability"]!["131074"]!=null||end["durability"]!["131075"]!.GetValue<int>()!=17||
               end["equipment_craft"]!["131072"]!["Upgrade"]!.GetValue<int>()!=2||!end["inventory_locks"]!["131075"]!.GetValue<bool>())
                throw new InvalidOperationException("Original gear sort instance state changed");
        }else if(variant==9){
            long prior=Rev();var old=Physical(role.Id);
            await Check("recovery-invalid-order",Body(1));
            if(Rev()!=prior||!JsonNode.DeepEquals(old,Physical(role.Id)))throw new InvalidOperationException("Rejected recovery sort changed state");
            await Check("recovery-sort-rollback",Body(0),fault:true);
            if(Rev()!=prior||!JsonNode.DeepEquals(old,Physical(role.Id)))throw new InvalidOperationException("Recovery sort rollback changed state");
            await Check("recovery-sort-stable-no-merge",Body(0));
            var end=JsonNode.Parse(Physical(role.Id)["StateJson"]!.GetValue<string>())!;
            var inventory=end["personal_cargo_items"]!.AsArray().Select(r=>(r![0]!.GetValue<int>(),r[1]!.GetValue<long>(),r[2]!.GetValue<long>())).OrderBy(r=>r.Item1).ToArray();
            if(Rev()!=prior+1||!inventory.SequenceEqual(new (int,long,long)[]{(0,1107,4),(1,1107,3),(2,1113,5),(3,8474,1),(4,3027,6),(5,8474,2)})||
               !end["inventory_locks"]!["131075"]!.GetValue<bool>())
                throw new InvalidOperationException("Source recovery sort original conservation and stable order changed");
            var sorted=Physical(role.Id);await Check("recovery-sort-reselect-no-op",Body(0),reselect:true);
            if(Rev()!=prior+1||!JsonNode.DeepEquals(sorted,Physical(role.Id)))throw new InvalidOperationException("Already sorted recovery rows were rewritten");
        }else{
            await Check("catalog-opaque-no-compaction",Body(0));
            if(!CharStore.GetPersonalCargo(source.FindCharacter(role.Id)!).Where(r=>r.ItemId==3019).OrderBy(r=>r.Slot).Select(r=>r.Count).SequenceEqual(new long[]{2,3}))
                throw new InvalidOperationException("Source opaque cargo merged unexpectedly");
        }
    }finally{session.Stream=null;unregister.Invoke(game,[session]);}
}
File.WriteAllBytes(output,JsonSerializer.SerializeToUtf8Bytes(new{InitialAccount=initialAccount,Cases=cases}));
Console.WriteLine($"CSHARP_PERSONAL_SORT_SOURCE_PASS cases={cases.Count}");
