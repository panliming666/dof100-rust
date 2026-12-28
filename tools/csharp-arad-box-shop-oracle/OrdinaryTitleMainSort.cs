// Actual normal isolated owner custody only. The prepared ordinary held
// records are a controlled pre-existing fixture, never an acquisition.
using System.Reflection;
using System.Text.Json;
using System.Text.Json.Nodes;
using System.Text.RegularExpressions;
using FreshRoot;
using MySqlConnector;

internal static class OrdinaryTitleMainSort
{
    private const uint Title=400330062;
    internal sealed record Fixture(CharRow Role,CharRow Sibling,CharRow Other);
    private static void Need(bool condition)
    {
        if(!condition)throw new InvalidDataException("Original ordinary title main sort boundary");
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
            Need(EquipmentMetadata.WornSlot(Title)==17&&EquipmentMetadata.Rarity(Title)==2&&
                EquipmentMetadata.Level(Title)==1&&RepairCatalog.MaxDurability((int)Title)==0&&
                CharStore.CategoryRange(Title)==(9,64)&&CharStore.SeparateCopies(Title)&&
                CharStore.VoucherDays(Title)==0&&!Read<bool>("SharedStone",Title)&&
                Title!=CharStore.SpiritStone&&!Read<bool>("RaidWeeklyItem",Title)&&
                !CharStore.DailyShopItem(Title)&&!CharStore.SpecialWeekly(Title)&&
                !CharStore.MondayCashItem(Title)&&!CharStore.MonthlyCashItem(Title)&&
                AccountCargoPolicy.Binding(Title)=="[trade]"&&!AccountCargoPolicy.Allows(Title,false));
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
            int[] held=[3,12,16,18,65];
            Need(!old.Any(r=>held.Contains(r.Slot)||r.Slot is >=9 and <=64)&&
                !bag.Any(r=>held.Contains(r![0]!.GetValue<int>())||r![0]!.GetValue<int>() is >=9 and <=64)&&
                CharStore.GetExpansionExtraSlots(role)==0&&CharStore.BagRange(role,Title)==(9,40)&&
                !state.ContainsKey("skill_switch_cn")&&state["adventure_item_expiry"]==null);
            foreach(int slot in new[]{3,9,10,12,16,18,65}){
                Need(CharStore.AllowedBagPosition(role,slot==65?1107:Title,slot)&&!CharStore.LockedInBag(role,slot));
                foreach(string name in new[]{"inventory_locks","unsealed","durability","equipment_craft","change_ability","adventure_item_expiry"})
                    Need(state[name]==null||state[name] is JsonObject values&&!values.ContainsKey(slot.ToString()));
            }
            foreach(int slot in new[]{18,16,12,3})bag.Add(new JsonArray(slot,Title,1));
            bag.Add(new JsonArray(65,1107,2));
            state["inventory_locks"]??=new JsonObject();
            state["inventory_locks"]!["12"]=true;
            var replacement=role with{StateJson=state.ToJsonString()};
            Need(CharStore.GetInventory(replacement).Count==old.Count+5&&
                CharStore.GetInventory(replacement).Count(r=>r.ItemId==Title&&r.Count==1)==4&&
                CharStore.GetPersonalCargo(replacement).Count==0&&CharStore.LockedInBag(replacement,12));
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
            Console.WriteLine("CSHARP_ORDINARY_TITLE_MAIN_SORT_FAIL phase="+phase);
            throw;
        }
    }

    private static byte[] Sort(byte order=0)=>[6,0,0,0,16,0,24,1,32,order];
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
        foreach(string key in new[]{"inventory"}){a.Remove(key);b.Remove(key);}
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
                if(fault)sql("CREATE TRIGGER title_main_sort_fault BEFORE UPDATE ON cn100_world FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='isolated custody rollback'");
                byte[][] frames;
                try{frames=await client!.Exchange(opcode,body);}
                finally{if(fault)sql("DROP TRIGGER title_main_sort_fault");}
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
            Need(!SkillSwitchCN.Has(beforeAll)&&CharStore.GetExpansionExtraSlots(beforeAll)==0&&
                CharStore.LockedInBag(beforeAll,12)&&Bag(beforeAll).ContainsKey(3)&&Warehouse(beforeAll).Count==0);
            await Check("sort-invalid-order",20,Sort(1),false,false);
            await Check("sort-rollback",20,Sort(),false,false,fault:true);
            await Check("sort-original-stable",20,Sort(),true,true,
                ()=>{var first=bag[16];var second=bag[18];bag.Remove(16);bag.Remove(18);bag.Add(9,first);bag.Add(10,second);});
            await Check("sort-repeat-noop",20,Sort(),true,false);
            await Check("sort-reselect-noop",20,Sort(),true,false,reselect:true);
            await Check("sort-reconnect-noop",20,Sort(),true,false,reconnect:true);
            phase="private-fixture";
            var final=Selected(Snapshot(capture()),fixture.Role.Id);
            Need(cases.Count==6&&Conserved(beforeAll,final)&&SameRows(bag,Bag(final))&&SameRows(cargo,Warehouse(final))&&
                Bag(final).Count(r=>r.Value.Item==Title&&r.Value.Count==1)==4&&
                Bag(final).Where(r=>r.Value.Item==Title).Select(r=>r.Key).Order().SequenceEqual(new[]{3,9,10,12})&&
                CharStore.LockedInBag(final,12)&&!SkillSwitchCN.Has(final)&&CharStore.GetExpansionExtraSlots(final)==0);
            var bytes=Packets.ItemMain13Town((uint)Math.Max(0,CharStore.GetGold(final)),CharStore.GetInventory(final),
                CharStore.GetExpansionExtraSlots(final),CharStore.GetUnsealed(final),CharStore.GetDurability(final));
            int wireRows=BitConverter.ToUInt16(bytes,3);
            Need(bytes[0]==0&&BitConverter.ToUInt16(bytes,1)==0&&bytes.Length==5+153*wireRows);
            int titleRows=0;
            for(int i=0;i<wireRows;i++){
                int off=5+i*153;if(BitConverter.ToUInt32(bytes,off+2)!=Title)continue;
                Need(new[]{3,9,10,12}.Contains((int)BitConverter.ToUInt16(bytes,off))&&
                    BitConverter.ToUInt32(bytes,off+6)==1&&BitConverter.ToUInt16(bytes,off+11)==0);
                titleRows++;
            }
            Need(titleRows==4);
            File.WriteAllBytes(output,JsonSerializer.SerializeToUtf8Bytes(new{
                SourceCommit=sourceCommit,RustCommit=rustCommit,OrdinaryTitleMainSort=true,ControlledExistingHoldings=true,
                Complete=true,Role=fixture.Role,Sibling=fixture.Sibling,Other=fixture.Other,
                Initial=Projection(beforeAll),Cases=cases,Final=Projection(final)
            }));
            Console.WriteLine("CSHARP_ORDINARY_TITLE_MAIN_SORT_PASS templates=1 cases=6 success=4 rejected=2 rollback=1 title-instances=4 quick-untouched=1 controlled-held=1");
        }catch{
            Console.WriteLine("CSHARP_ORDINARY_TITLE_MAIN_SORT_FAIL phase="+phase);
            throw;
        }finally{client?.Dispose();}
    }
}
