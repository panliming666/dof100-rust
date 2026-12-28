// Actual normal isolated owner custody only. The prepared ordinary held
// records are a controlled pre-existing fixture, never an acquisition.
using System.Reflection;
using System.Text.Json;
using System.Text.Json.Nodes;
using System.Text.RegularExpressions;
using FreshRoot;
using MySqlConnector;

internal static class OrdinaryCargoToolHolding
{
    private static readonly uint[] Items=[110,68];
    private const uint Silver=110, Gold=68;
    private const int Temp=94, Manual=95, LockedBag=92, LockedCargo=3;
    internal sealed record Fixture(CharRow Role,CharRow Sibling,CharRow Other);
    private static void Need(bool condition)
    {
        if(!condition)throw new InvalidDataException("Original ordinary cargo tool holding boundary");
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
            foreach(var (item,target) in new (uint,int)[]{(Silver,2),(Gold,4)}){
                Need(PassItems.CargoStage(item)==target&&
                    (bool)typeof(GameServer).GetMethod("GrowthSupply",Flags)!.Invoke(null,[(long)item])!&&
                    !GiftCatalog.GrowthItem(item)&&!RegularPotions.Items.ContainsKey(item)&&
                    !RegularPotions.RequiresSeparateAction(item)&&CharStore.CategoryRange(item)==(65,120)&&
                    !CharStore.IsKnownEquipment(item)&&!CharStore.SeparateCopies(item)&&
                    Read<long>("StackCapacity",item)==int.MaxValue&&CharStore.VoucherDays(item)==0&&
                    !Read<bool>("SharedStone",item)&&item!=CharStore.SpiritStone&&!Read<bool>("RaidWeeklyItem",item)&&
                    !CharStore.DailyShopItem(item)&&!CharStore.SpecialWeekly(item)&&!CharStore.MondayCashItem(item)&&
                    !CharStore.MonthlyCashItem(item)&&!JourneySupplies.Journey(item)&&!JourneySupplies.Shop(item)&&
                    !CharStore.IsPlainMoveMaterial(item)&&AccountCargoPolicy.Binding(item)=="[trade]"&&
                    !AccountCargoPolicy.Allows(item,false));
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
            var bag=state["inventory"]!.AsArray();
            var old=CharStore.GetInventory(role);
            int[] places=[80,81,86,87,LockedBag,Temp,Manual];
            Need(!old.Any(r=>places.Contains(r.Slot))&&!bag.Any(r=>places.Contains(r![0]!.GetValue<int>())));
            foreach(int slot in places){
                Need(CharStore.AllowedBagPosition(role,Silver,slot)&&CharStore.AllowedBagPosition(role,Gold,slot)&&
                    !CharStore.LockedInBag(role,slot));
                foreach(string key in new[]{"inventory_locks","unsealed","durability","equipment_craft","change_ability","adventure_item_expiry"})
                    Need(state[key]==null||state[key] is JsonObject values&&!values.ContainsKey(slot.ToString()));
            }
            for(int n=0;n<Items.Length;n++){
                bag.Add(new JsonArray(80+n,Items[n],3));
                bag.Add(new JsonArray(86+n,Items[n],2));
            }
            bag.Add(new JsonArray(LockedBag,Silver,1));
            state["personal_cargo_items"]=new JsonArray(new JsonArray(0,Gold,2),
                new JsonArray(1,1107,1),new JsonArray(2,1107,1),new JsonArray(3,Silver,1),
                new JsonArray(4,1107,1),new JsonArray(5,1107,1),new JsonArray(6,1107,1),new JsonArray(7,1107,1));
            state["inventory_locks"]??=new JsonObject();
            state["inventory_locks"]![LockedBag.ToString()]=true;
            state["inventory_locks"]![(131072+LockedCargo).ToString()]=true;
            var replacement=role with{StateJson=state.ToJsonString()};
            Need(CharStore.GetInventory(replacement).Count==old.Count+5&&CharStore.GetPersonalCargo(replacement).Count==8&&
                CharStore.GetCargoStage(replacement)==0&&CharStore.GetCargoCapacity(replacement)==8&&
                CharStore.LockedInBag(replacement,LockedBag)&&
                (bool)typeof(CharStore).GetMethod("LockedForCraft",Flags)!.Invoke(null,[state,131072+LockedCargo])!);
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
            Console.WriteLine("CSHARP_ORDINARY_CARGO_TOOL_HOLDING_FAIL phase="+phase);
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
                if(fault)sql("CREATE TRIGGER cargo_tool_holding_fault BEFORE UPDATE ON cn100_world FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='isolated custody rollback'");
                byte[][] frames;
                try{frames=await client!.Exchange(opcode,body);}
                finally{if(fault)sql("DROP TRIGGER cargo_tool_holding_fault");}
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
            await Check("locked-bag",19,OrdinaryWearFixture.Move(LockedBag,Silver,Temp,0,1),false,false);
            await Check("locked-cargo",19,Cargo(2,LockedCargo,Silver,1,0,Temp),false,false);
            await Check("full-cargo",19,Cargo(0,80,Silver,1,2,ushort.MaxValue),false,false);
            await Check("closed-cargo",19,Cargo(0,80,Silver,1,2,8),false,false);
            await Check("bag-rollback",19,OrdinaryWearFixture.Move(80,Silver,86,Silver),false,false,fault:true);
            for(int n=0;n<Items.Length;n++){
                uint item=Items[n];ushort first=(ushort)(80+n),second=(ushort)(86+n);
                await Check("bag-swap-"+n,19,OrdinaryWearFixture.Move(first,item,second,item),true,true,
                    ()=>{(bag[first],bag[second])=(bag[second],bag[first]);});
                await Check("bag-split-"+n,19,OrdinaryWearFixture.Move(first,item,Temp,0,1),true,true,
                    ()=>MoveExpected(bag,first,bag,Temp,1));
                await Check("bag-merge-"+n,19,OrdinaryWearFixture.Move(Temp,item,first,item,1),true,true,
                    ()=>MoveExpected(bag,Temp,bag,first,1));
                await Check("bag-repeat-empty-"+n,19,OrdinaryWearFixture.Move(Temp,item,first,item,1),false,false);
            }
            await Check("cargo-withdraw-rollback",19,Cargo(2,0,Gold,1,0,Manual),false,false,fault:true);
            await Check("gold-manual-empty",19,Cargo(2,0,Gold,1,0,Manual),true,true,
                ()=>MoveExpected(cargo,0,bag,Manual,1));
            await Check("gold-manual-stack",19,Cargo(2,0,Gold,1,0,81),true,true,
                ()=>MoveExpected(cargo,0,bag,81,1));
            await Check("cargo-deposit-rollback",19,Cargo(0,80,Silver,1,2,0),false,false,fault:true);
            await Check("silver-deposit-empty",19,Cargo(0,80,Silver,1,2,0),true,true,
                ()=>MoveExpected(bag,80,cargo,0,1));
            await Check("silver-deposit-stack",19,Cargo(0,80,Silver,1,2,0),true,true,
                ()=>MoveExpected(bag,80,cargo,0,1));
            await Check("silver-withdraw-manual-empty",19,Cargo(2,0,Silver,1,0,80),true,true,
                ()=>MoveExpected(cargo,0,bag,80,1));
            await Check("silver-withdraw-stack",19,Cargo(2,0,Silver,1,0,80),true,true,
                ()=>MoveExpected(cargo,0,bag,80,1));
            await Check("gold-deposit-auto-empty",19,Cargo(0,81,Gold,1,2,ushort.MaxValue),true,true,
                ()=>MoveExpected(bag,81,cargo,0,1));
            await Check("gold-deposit-auto-stack",19,Cargo(0,Manual,Gold,1,2,ushort.MaxValue),true,true,
                ()=>MoveExpected(bag,Manual,cargo,0,1));
            var current=store.FindCharacter(fixture.Role.Id);
            Need(current!=null);
            int auto=CharStore.GetInventory(current!).First(r=>r.ItemId==Gold&&r.Count<int.MaxValue&&
                CharStore.AllowedBagPosition(current!,Gold,r.Slot)&&!CharStore.LockedInBag(current!,r.Slot)).Slot;
            Need(auto==81);
            await Check("gold-withdraw-auto-stack",19,Cargo(2,0,Gold,1,0,ushort.MaxValue),true,true,
                ()=>MoveExpected(cargo,0,bag,auto,1));
            await Check("gold-withdraw-manual-empty",19,Cargo(2,0,Gold,1,0,Manual),true,true,
                ()=>MoveExpected(cargo,0,bag,Manual,1),reselect:true);
            await Check("cargo-reconnect-repeat",19,Cargo(2,0,Gold,1,0,Manual),false,false,reconnect:true);
            phase="private-fixture";
            var final=Selected(Snapshot(capture()),fixture.Role.Id);
            Need(cases.Count==26&&Conserved(beforeAll,final)&&SameRows(bag,Bag(final))&&SameRows(cargo,Warehouse(final))&&
                Bag(final).Values.Where(r=>r.Item==Silver).Sum(r=>r.Count)==6&&
                Warehouse(final).Values.Where(r=>r.Item==Silver).Sum(r=>r.Count)==1&&
                Bag(final).Values.Where(r=>r.Item==Gold).Sum(r=>r.Count)==7&&
                !Warehouse(final).Values.Any(r=>r.Item==Gold)&&CharStore.GetCargoStage(final)==0&&CharStore.GetCargoCapacity(final)==8);
            File.WriteAllBytes(output,JsonSerializer.SerializeToUtf8Bytes(new{
                SourceCommit=sourceCommit,RustCommit=rustCommit,OrdinaryCargoToolHolding=true,ControlledExistingHoldings=true,
                Complete=true,Role=fixture.Role,Sibling=fixture.Sibling,Other=fixture.Other,
                Initial=Projection(beforeAll),Cases=cases,Final=Projection(final)
            }));
            Console.WriteLine("CSHARP_ORDINARY_CARGO_TOOL_HOLDING_PASS templates=2 cases=26 success=16 rejected=10 rollback=3 controlled-held=1");
        }catch{
            Console.WriteLine("CSHARP_ORDINARY_CARGO_TOOL_HOLDING_FAIL phase="+phase);
            throw;
        }finally{client?.Dispose();}
    }
}
