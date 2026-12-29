// Actual normal isolated owner custody only. The prepared ordinary held
// records are a controlled pre-existing fixture, never an acquisition.
using System.Reflection;
using System.Text.Json;
using System.Text.Json.Nodes;
using System.Text.RegularExpressions;
using FreshRoot;
using MySqlConnector;

internal static class OrdinaryLegacyCargoCapacity
{
    private static readonly uint[] Items=[8474,1107,1113,8];
    internal sealed record Fixture(CharRow Role,CharRow Sibling,CharRow Other);
    private static void Need(bool condition)
    {
        if(!condition)throw new InvalidDataException("Original ordinary old cargo capacity boundary");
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
            foreach(uint item in Items){
                Need(CharStore.CategoryRange(item)==(65,120)&&
                    !CharStore.IsKnownEquipment(item)&&!CharStore.SeparateCopies(item)&&
                    Read<long>("StackCapacity",item)==int.MaxValue&&CharStore.VoucherDays(item)==0&&
                    !Read<bool>("SharedStone",item)&&item!=CharStore.SpiritStone&&!Read<bool>("RaidWeeklyItem",item)&&
                    !CharStore.DailyShopItem(item)&&!CharStore.SpecialWeekly(item)&&
                    !CharStore.MondayCashItem(item)&&!CharStore.MonthlyCashItem(item)&&
                    !CharStore.IsPlainMoveMaterial(item));
            }
            phase="ordinary-existing-fixture";
            var sibling=store.CreateCharacter(owner,"仓储同户",role.Job,1,CharStore.GetGrowType(role))
                ??throw new InvalidDataException();
            Need(store.CreateAccount(otherOwner,otherPassword));
            var other=store.CreateCharacter(otherOwner,"仓储异户",role.Job,0,CharStore.GetGrowType(role))
                ??throw new InvalidDataException();
            Need(store.Counts()==(2,3)&&CharStore.GetCargoCapacity(role)==8&&
                CharStore.GetPersonalCargo(role).Count==0);
            var state=JsonNode.Parse(role.StateJson)!.AsObject();
            var old=CharStore.GetInventory(role);
            int[] targets=[80,81,82,83,84];
            Need(CharStore.GetCargoStage(role)==0&&!old.Any(r=>targets.Contains(r.Slot)));
            foreach(int slot in targets){
                Need(Items.All(item=>CharStore.AllowedBagPosition(role,item,slot))&&!CharStore.LockedInBag(role,slot));
                foreach(string key in new[]{"inventory_locks","unsealed","durability","equipment_craft","change_ability","adventure_item_expiry"})
                    Need(state[key]==null||state[key] is JsonObject values&&!values.ContainsKey(slot.ToString()));
            }
            // Prior valid old rows carried through a past capacity state.
            // The controlled isolated test starts at the actual existing
            // stage 0; no expansion, shrink, purchase, use, or award.
            var rows=new JsonArray();
            for(int i=0;i<Items.Length;i++){
                rows.Add(new JsonArray(8+i,Items[i],2));
                rows.Add(new JsonArray(i,Items[i],3));
            }
            state["personal_cargo_items"]=rows;
            var replacement=role with{StateJson=state.ToJsonString()};
            Need(CharStore.GetCargoStage(replacement)==0&&CharStore.GetCargoCapacity(replacement)==8&&
                CharStore.GetInventory(replacement).SequenceEqual(old)&&
                CharStore.GetPersonalCargo(replacement).Count==8&&
                Items.Select((item,i)=>(item,i)).All(x=>CharStore.GetPersonalCargo(replacement)
                    .Any(r=>r.Slot==8+x.i&&r.ItemId==x.item&&r.Count==2)&&
                    CharStore.GetPersonalCargo(replacement)
                    .Any(r=>r.Slot==x.i&&r.ItemId==x.item&&r.Count==3)));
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
            Console.WriteLine("CSHARP_ORDINARY_LEGACY_CARGO_CAPACITY_FAIL phase="+phase);
            throw;
        }
    }

    private static byte[] Cargo(byte from,ushort source,uint item,uint count,byte to,ushort target)
    {
        var b=new List<byte>{from};
        b.AddRange(BitConverter.GetBytes(source));b.AddRange(BitConverter.GetBytes(item));
        b.AddRange(BitConverter.GetBytes(count));b.Add(to);b.AddRange(BitConverter.GetBytes(target));
        b.AddRange(new byte[14]);return b.ToArray();
    }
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
        Locks=JsonNode.Parse(row.StateJson)!["inventory_locks"]?.DeepClone(),
        Capacity=CharStore.GetCargoCapacity(row),
        Display=Packets.PersonalCargo13(row)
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
        foreach(string key in new[]{"inventory","personal_cargo_items"}){a.Remove(key);b.Remove(key);}
        Need(JsonNode.DeepEquals(a,b));
    }
    private static void MoveExpected(Dictionary<int,(long Item,long Count)> from,int source,
        Dictionary<int,(long Item,long Count)> to,int target,long count)
    {
        var x=from[source];
        Need(count>0&&x.Count>=count&&(!to.TryGetValue(target,out var y)||y.Item==x.Item));
        if(x.Count==count)from.Remove(source);else from[source]=(x.Item,x.Count-count);
        to[target]=(x.Item,to.GetValueOrDefault(target).Count+count);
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
            Need(CharStore.GetCargoStage(beforeAll)==0&&CharStore.GetCargoCapacity(beforeAll)==8&&
                cargo.Count==8&&cargo.Keys.Count(k=>k>=8)==4);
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
                if(fault)sql("CREATE TRIGGER legacy_cargo_capacity_fault BEFORE UPDATE ON cn100_world FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='isolated custody rollback'");
                byte[][] frames;
                try{frames=await client!.Exchange(opcode,body);}
                finally{if(fault)sql("DROP TRIGGER legacy_cargo_capacity_fault");}
                var after=Snapshot(capture());var current=Selected(after,fixture.Role.Id);
                var ack=frames.Where(f=>Key(f,1,opcode)).ToArray();
                Need(ack.Length==1&&ack[0].Length>=17&&ack[0][16]==(success?1:0));
                CheckPhysical(before,after,fixture.Role.Id,changed);
                apply?.Invoke();
                Need(SameRows(bag,Bag(current))&&SameRows(cargo,Warehouse(current))&&
                    CharStore.GetCargoCapacity(current)==8&&CharStore.GetCargoStage(current)==0&&
                    Items.Select((item,i)=>(item,i)).All(x=>Warehouse(current)[8+x.i]==((long)x.item,2L))&&
                    Conserved(beforeAll,current)&&store.FindCharacter(current.Id)==current);
                cases.Add(new{Name=name,Opcode=opcode,Body=body,Success=success,Changed=changed,
                    Fault=fault,Reselect=reselect,Reconnect=reconnect,Now=now,
                    Before=Projection(prior),After=Projection(current),Frames=frames});
            }
            // Both explicit and original automatic withdraw from an old
            // above-capacity source row must fail, with the actual SQL world
            // image unchanged. An ordinary in-range movement still works.
            for(int i=0;i<Items.Length;i++){
                uint item=Items[i];ushort over=(ushort)(8+i),inside=(ushort)i,target=(ushort)(80+i);
                await Check("old-explicit-"+i,19,Cargo(2,over,item,1,0,target),false,false);
                await Check("old-auto-"+i,19,Cargo(2,over,item,1,0,ushort.MaxValue),false,false);
                if(i==0)await Check("normal-rollback",19,Cargo(2,inside,item,1,0,target),false,false,fault:true);
                await Check("normal-in-range-"+i,19,Cargo(2,inside,item,1,0,target),true,true,
                    ()=>MoveExpected(cargo,inside,bag,target,1));
            }
            await Check("old-reselect",19,Cargo(2,8,Items[0],1,0,84),false,false,reselect:true);
            await Check("old-reconnect",19,Cargo(2,11,Items[3],1,0,84),false,false,reconnect:true);
            phase="private-fixture";
            var final=Selected(Snapshot(capture()),fixture.Role.Id);
            Need(cases.Count==15&&Conserved(beforeAll,final)&&SameRows(bag,Bag(final))&&SameRows(cargo,Warehouse(final))&&
                CharStore.GetCargoStage(final)==0&&CharStore.GetCargoCapacity(final)==8&&
                Items.Select((item,i)=>(item,i)).All(x=>Warehouse(final)[8+x.i]==((long)x.item,2L)&&
                    Warehouse(final)[x.i]==((long)x.item,2L)&&Bag(final)[80+x.i]==((long)x.item,1L)));
            File.WriteAllBytes(output,JsonSerializer.SerializeToUtf8Bytes(new{
                SourceCommit=sourceCommit,RustCommit=rustCommit,OrdinaryLegacyCargoCapacity=true,ControlledExistingHoldings=true,
                Complete=true,Role=fixture.Role,Sibling=fixture.Sibling,Other=fixture.Other,
                Initial=Projection(beforeAll),Cases=cases,Final=Projection(final)
            }));
            Console.WriteLine("CSHARP_ORDINARY_LEGACY_CARGO_CAPACITY_ACTUAL_PASS templates=4 cases=15 success=4 rejected=11 rollback=1 old-visible=4 controlled-held=1");
        }catch{
            Console.WriteLine("CSHARP_ORDINARY_LEGACY_CARGO_CAPACITY_FAIL phase="+phase);
            throw;
        }finally{client?.Dispose();}
    }
}
