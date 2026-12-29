// Actual normal isolated owner custody only. The prepared ordinary held
// records are a controlled pre-existing fixture, never an acquisition.
using System.Reflection;
using System.Text.Json;
using System.Text.Json.Nodes;
using System.Text.RegularExpressions;
using FreshRoot;
using MySqlConnector;

internal static class OrdinaryCargoMixedPersonalSort
{
    private const uint Silver=110, Gold=68, Recovery=1107, Title=400330062;
    internal sealed record Fixture(CharRow Role,CharRow Sibling,CharRow Other);
    private static void Need(bool condition)
    {
        if(!condition)throw new InvalidDataException("Original ordinary cargo tool personal sort boundary");
    }
    private static bool Key(byte[] f,byte kind,ushort opcode)
        =>f.Length>=16&&f[0]==kind&&BitConverter.ToUInt16(f,1)==opcode;

    internal static Fixture Prepare(CharStore store,CharRow role,string owner,
        string otherOwner,string otherPassword,string connection)
    {
        string phase="metadata";
        try{
            Need(store.Counts()==(1,1)&&role.AccountId==owner&&role.Level==1&&
                 otherOwner!=owner&&Regex.IsMatch(otherOwner,"^fixture_[0-9a-f]{12}$")&&
                 Regex.IsMatch(otherPassword,"^[0-9a-f]{48}$"));
            const BindingFlags Flags=BindingFlags.Static|BindingFlags.NonPublic;
            T Read<T>(string name,long item)=>(T)typeof(CharStore).GetMethod(name,Flags)!.Invoke(null,[item])!;
            foreach(long item in new long[]{Gold,Silver}){
                Need(CharStore.CategoryRange(item)==(65,120)&&
                    !CharStore.IsKnownEquipment(item)&&!CharStore.SeparateCopies(item)&&
                    Read<long>("StackCapacity",item)==int.MaxValue&&CharStore.VoucherDays(item)==0&&
                    !Read<bool>("SharedStone",item)&&item!=CharStore.SpiritStone&&!Read<bool>("RaidWeeklyItem",item)&&
                    !CharStore.DailyShopItem(item)&&!CharStore.SpecialWeekly(item)&&!CharStore.MondayCashItem(item)&&
                    !CharStore.MonthlyCashItem(item)&&!CharStore.IsPlainMoveMaterial(item)&&
                    AccountCargoPolicy.Binding(item)=="[trade]"&&!AccountCargoPolicy.Allows(item,false));
            }
            Need(EquipmentMetadata.WornSlot(Title)==17&&EquipmentMetadata.Rarity(Title)==2&&
                EquipmentMetadata.Level(Title)==1&&RepairCatalog.MaxDurability((int)Title)==0&&
                CharStore.CategoryRange(Title)==(9,64)&&CharStore.SeparateCopies(Title)&&
                CharStore.VoucherDays(Title)==0&&!Read<bool>("SharedStone",Title)&&
                AccountCargoPolicy.Binding(Title)=="[trade]"&&!AccountCargoPolicy.Allows(Title,false)&&
                CharStore.CategoryRange(Recovery)==(65,120)&&!CharStore.SeparateCopies(Recovery)&&
                CharStore.VoucherDays(Recovery)==0&&Read<long>("StackCapacity",Recovery)>=3);
            phase="ordinary-existing-fixture";
            var sibling=store.CreateCharacter(owner,"仓储同户",role.Job,1,CharStore.GetGrowType(role))
                ??throw new InvalidDataException();
            Need(store.CreateAccount(otherOwner,otherPassword));
            var other=store.CreateCharacter(otherOwner,"仓储异户",role.Job,0,CharStore.GetGrowType(role))
                ??throw new InvalidDataException();
            Need(store.Counts()==(2,3)&&CharStore.GetCargoCapacity(role)==8&&
                CharStore.GetPersonalCargo(role).Count==0);
            var state=JsonNode.Parse(role.StateJson)!.AsObject();
            var bag=state["inventory"]!.AsArray();
            var old=CharStore.GetInventory(role);
            Need(!old.Any(r=>r.Slot==65)&&!bag.Any(r=>r![0]!.GetValue<int>()==65)&&
                CharStore.AllowedBagPosition(role,1107,65)&&!CharStore.LockedInBag(role,65)&&
                !state.ContainsKey("skill_switch_cn"));
            foreach(int key in new[]{65,131072,131073,131074,131075,131076,131077,131078,131079}){
                foreach(string name in new[]{"inventory_locks","unsealed","durability","equipment_craft","change_ability","adventure_item_expiry"})
                    Need(state[name]==null||state[name] is JsonObject values&&!values.ContainsKey(key.ToString()));
            }
            bag.Add(new JsonArray(65,1107,1));
            state["personal_cargo_items"]=new JsonArray(new JsonArray(7,Gold,3),new JsonArray(6,Gold,2),
                new JsonArray(5,Silver,4),new JsonArray(4,Silver,1),new JsonArray(3,Recovery,2),
                new JsonArray(2,Recovery,3),new JsonArray(1,Title,1),new JsonArray(0,Title,1));
            state["inventory_locks"]??=new JsonObject();
            state["inventory_locks"]!["131072"]=true;
            state["inventory_locks"]!["131076"]=true;
            var replacement=role with{StateJson=state.ToJsonString()};
            Need(CharStore.GetInventory(replacement).Count==old.Count+1&&
                CharStore.GetPersonalCargo(replacement).OrderBy(r=>r.Slot).SequenceEqual(
                    new[]{(0,(long)Title,1L),(1,(long)Title,1L),(2,(long)Recovery,3L),(3,(long)Recovery,2L),
                        (4,(long)Silver,1L),(5,(long)Silver,4L),(6,(long)Gold,2L),(7,(long)Gold,3L)})&&
                (bool)typeof(CharStore).GetMethod("LockedForCraft",Flags)!.Invoke(null,[state,131072])!&&
                (bool)typeof(CharStore).GetMethod("LockedForCraft",Flags)!.Invoke(null,[state,131076])!);
            // Exactly one existing synthetic record in the already validated
            // dedicated empty source test database; no production grant.
            using var sql=new MySqlConnection(connection);sql.Open();
            string previous;
            using(var read=new MySqlCommand("SELECT snapshot_json FROM cn100_characters WHERE character_id=@id AND account_id=@owner",sql)){
                read.Parameters.AddWithValue("id",role.Id);read.Parameters.AddWithValue("owner",owner);
                previous=(string)read.ExecuteScalar()!;
            }
            Need(JsonSerializer.Deserialize<CharRow>(previous)==role);
            using(var write=new MySqlCommand("UPDATE cn100_characters SET snapshot_json=@record WHERE character_id=@id AND account_id=@owner AND snapshot_json=@previous",sql)){
                write.Parameters.AddWithValue("record",JsonSerializer.Serialize(replacement));
                write.Parameters.AddWithValue("id",role.Id);write.Parameters.AddWithValue("owner",owner);
                write.Parameters.AddWithValue("previous",previous);
                Need(write.ExecuteNonQuery()==1);
            }
            return new(replacement,sibling,other);
        }catch{
            Console.WriteLine("CSHARP_ORDINARY_CARGO_MIXED_PERSONAL_SORT_FAIL phase="+phase);
            throw;
        }
    }

    private static byte[] Sort(byte order=0)=>[6,0,0,0,16,2,24,0,32,order];
    private static JsonNode Snapshot(object value)=>JsonSerializer.SerializeToNode(value)!;
    private static CharRow[] Characters(JsonNode capture)
        =>capture["Characters"]!.AsArray().Select(x=>JsonSerializer.Deserialize<CharRow>(x!.GetValue<string>())!).ToArray();
    private static CharRow Selected(JsonNode capture,int id)=>Characters(capture).Single(r=>r.Id==id);
    private static Dictionary<int,(long Item,long Count)> Bag(CharRow row)
        =>CharStore.GetInventory(row).ToDictionary(x=>x.Slot,x=>(x.ItemId,x.Count));
    private static Dictionary<int,(long Item,long Count)> Warehouse(CharRow row)
        =>CharStore.GetPersonalCargo(row).ToDictionary(x=>x.Slot,x=>(x.ItemId,x.Count));
    private static long[][] Rows(Dictionary<int,(long Item,long Count)> rows)
        =>rows.OrderBy(x=>x.Key).Select(x=>new[]{(long)x.Key,x.Value.Item,x.Value.Count}).ToArray();
    private static bool SameRows(Dictionary<int,(long Item,long Count)> a,Dictionary<int,(long Item,long Count)> b)
        =>a.OrderBy(x=>x.Key).SequenceEqual(b.OrderBy(x=>x.Key));
    private static object Projection(CharRow row)=>new{
        Bag=Rows(Bag(row)),Cargo=Rows(Warehouse(row)),
        Locks=JsonNode.Parse(row.StateJson)!["inventory_locks"]?.DeepClone()
    };
    private static bool Conserved(CharRow a,CharRow b)
    {
        var ab=Bag(a).Values.Concat(Warehouse(a).Values).GroupBy(x=>x.Item)
            .Select(g=>(g.Key,Count:g.Sum(x=>x.Count))).OrderBy(x=>x.Key);
        var bb=Bag(b).Values.Concat(Warehouse(b).Values).GroupBy(x=>x.Item)
            .Select(g=>(g.Key,Count:g.Sum(x=>x.Count))).OrderBy(x=>x.Key);
        return ab.SequenceEqual(bb);
    }
    private static void CheckPhysical(JsonNode before,JsonNode after,int owner,bool changed)
    {
        Need(after["Revision"]!.GetValue<long>()==before["Revision"]!.GetValue<long>()+(changed?1:0));
        if(!changed){Need(JsonNode.DeepEquals(before,after));return;}
        foreach(string key in new[]{"Globals","Accounts","Documents"})
            Need(JsonNode.DeepEquals(before[key],after[key]));
        var old=Selected(before,owner);var next=Selected(after,owner);
        Need((old with{StateJson=next.StateJson})==next&&Conserved(old,next)&&
            Characters(before).Where(r=>r.Id!=owner).SequenceEqual(Characters(after).Where(r=>r.Id!=owner)));
        var a=JsonNode.Parse(old.StateJson)!.AsObject();var b=JsonNode.Parse(next.StateJson)!.AsObject();
        foreach(string key in new[]{"personal_cargo_items"}){a.Remove(key);b.Remove(key);}
        Need(JsonNode.DeepEquals(a,b));
    }
    internal static async Task ObserveAsync(CharStore store,GameServer game,Fixture fixture,string output,
        string sourceCommit,string rustCommit,Func<Task<NativeClient>> open,Func<object> capture,
        Action<string> sql,Func<NativeClient,Task> exit)
    {
        string phase="select";
        NativeClient? client=null;
        try{
            client=await open();
            async Task Select(NativeClient c){
                var setup=await c.Exchange(4,[0,0]);
                Need(setup.Any(f=>Key(f,1,4)&&f[16]==1)&&game.IsOnline(fixture.Role.Id)&&
                    !game.IsOnline(fixture.Sibling.Id)&&!game.IsOnline(fixture.Other.Id));
            }
            await Select(client);
            var beforeAll=Selected(Snapshot(capture()),fixture.Role.Id);
            Need(Conserved(fixture.Role,beforeAll)&&SameRows(Bag(fixture.Role),Bag(beforeAll))&&
                SameRows(Warehouse(fixture.Role),Warehouse(beforeAll)));
            var bag=Bag(beforeAll);var cargo=Warehouse(beforeAll);
            var cases=new List<object>();
            async Task Check(string name,ushort opcode,byte[] body,bool success,bool changed,
                Action? apply=null,bool fault=false,bool reselect=false,bool reconnect=false){
                phase=name;
                if(reselect){
                    var list=await client!.Exchange(7,[]);
                    Need(list.Any(f=>Key(f,1,7)&&f[16]==1));
                    await Select(client!);
                }
                if(reconnect){
                    await exit(client!);client=await open();await Select(client);
                }
                var before=Snapshot(capture());var prior=Selected(before,fixture.Role.Id);
                Need(SameRows(bag,Bag(prior))&&SameRows(cargo,Warehouse(prior)));
                long now=DateTimeOffset.UtcNow.ToUnixTimeMilliseconds();
                if(fault)sql("CREATE TRIGGER cargo_mixed_personal_sort_fault BEFORE UPDATE ON cn100_world FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='isolated custody rollback'");
                byte[][] frames;
                try{frames=await client!.Exchange(opcode,body);}
                finally{if(fault)sql("DROP TRIGGER cargo_mixed_personal_sort_fault");}
                var after=Snapshot(capture());var current=Selected(after,fixture.Role.Id);
                var ack=frames.Where(f=>Key(f,1,opcode)).ToArray();
                Need(ack.Length==1&&ack[0].Length>=17&&ack[0][16]==(success?1:0));
                CheckPhysical(before,after,fixture.Role.Id,changed);
                apply?.Invoke();
                Need(SameRows(bag,Bag(current))&&SameRows(cargo,Warehouse(current))&&
                    Conserved(beforeAll,current)&&store.FindCharacter(current.Id)==current);
                cases.Add(new{Name=name,Opcode=opcode,Body=body,Success=success,Changed=changed,
                    Fault=fault,Reselect=reselect,Reconnect=reconnect,Now=now,
                    Before=Projection(prior),After=Projection(current),Frames=frames});
            }
            await Check("sort-invalid-order",20,Sort(1),false,false);
            await Check("sort-rollback",20,Sort(),false,false,fault:true);
            await Check("sort-original-stable",20,Sort(),true,true,
                ()=>{cargo.Clear();cargo[0]=(Title,1);cargo[1]=(Gold,2);cargo[2]=(Gold,3);cargo[3]=(Silver,4);
                    cargo[4]=(Silver,1);cargo[5]=(Recovery,3);cargo[6]=(Recovery,2);cargo[7]=(Title,1);});
            await Check("sort-repeat-noop",20,Sort(),true,false);
            await Check("sort-reselect-noop",20,Sort(),true,false,reselect:true);
            await Check("sort-reconnect-noop",20,Sort(),true,false,reconnect:true);
            phase="private-fixture";
            var final=Selected(Snapshot(capture()),fixture.Role.Id);
            Need(cases.Count==6&&Conserved(beforeAll,final)&&SameRows(bag,Bag(final))&&SameRows(cargo,Warehouse(final))&&
                Warehouse(final).Count==8&&Warehouse(final).Values.Where(r=>r.Item==Gold).Sum(r=>r.Count)==5&&
                Warehouse(final).Values.Where(r=>r.Item==Silver).Sum(r=>r.Count)==5&&
                Warehouse(final).Values.Where(r=>r.Item==Recovery).Sum(r=>r.Count)==5&&
                Warehouse(final).Values.Count(r=>r.Item==Title&&r.Count==1)==2&&
                CharStore.GetCargoStage(final)==0&&CharStore.GetCargoCapacity(final)==8&&
                (bool)typeof(CharStore).GetMethod("LockedForCraft",BindingFlags.Static|BindingFlags.NonPublic)!
                    .Invoke(null,[JsonNode.Parse(final.StateJson)!.AsObject(),131072])!&&
                (bool)typeof(CharStore).GetMethod("LockedForCraft",BindingFlags.Static|BindingFlags.NonPublic)!
                    .Invoke(null,[JsonNode.Parse(final.StateJson)!.AsObject(),131076])!);
            Need(JsonNode.DeepEquals(JsonNode.Parse(final.StateJson)!["personal_cargo_items"],
                JsonNode.Parse("[[1,68,2],[2,68,3],[4,110,1],[3,110,4],[5,1107,3],[6,1107,2],[0,400330062,1],[7,400330062,1]]")));
            var frame=Packets.PersonalCargo13(final);
            Need(frame.Length==5+8*153+1&&BitConverter.ToUInt16(frame,1)==8&&BitConverter.ToUInt16(frame,3)==8);
            foreach(var (slot,item,count) in new[]{(0,Title,1u),(1,Gold,2u),(2,Gold,3u),(3,Silver,4u),(4,Silver,1u),(5,Recovery,3u),(6,Recovery,2u),(7,Title,1u)}){
                int at=5+slot*153;
                Need(BitConverter.ToUInt16(frame,at)==slot&&BitConverter.ToUInt32(frame,at+2)==item&&
                    BitConverter.ToUInt32(frame,at+6)==count&&BitConverter.ToUInt16(frame,at+11)==0);
            }
            File.WriteAllBytes(output,JsonSerializer.SerializeToUtf8Bytes(new{
                SourceCommit=sourceCommit,RustCommit=rustCommit,OrdinaryCargoMixedPersonalSort=true,ControlledExistingHoldings=true,
                Complete=true,Role=fixture.Role,Sibling=fixture.Sibling,Other=fixture.Other,
                Initial=Projection(beforeAll),Cases=cases,Final=Projection(final)
            }));
            Console.WriteLine("CSHARP_ORDINARY_CARGO_MIXED_PERSONAL_SORT_PASS templates=4 rows=8 title-instances=2 locked=2 cases=6 success=4 rejected=2 rollback=1 controlled-held=1");
        }catch{
            Console.WriteLine("CSHARP_ORDINARY_CARGO_MIXED_PERSONAL_SORT_FAIL phase="+phase);
            throw;
        }finally{client?.Dispose();}
    }
}
