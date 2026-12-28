// Actual normal isolated owner custody only. The prepared ordinary held
// records are a controlled pre-existing fixture, never an acquisition.
using System.Reflection;
using System.Text.Json;
using System.Text.Json.Nodes;
using System.Text.RegularExpressions;
using FreshRoot;
using MySqlConnector;

internal static class OrdinaryHeldCustody
{
    private static readonly uint[] Items=[2660671,1110,1111,1116,1117,8];
    private const int Temp=94, LockedBag=92, LockedCargo=3;
    internal sealed record Fixture(CharRow Role,CharRow Sibling,CharRow Other);
    private static void Need(bool condition)
    {
        if(!condition)throw new InvalidDataException("Original ordinary held custody boundary");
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
                bool potion=item is 8 or 2660671;
                var rule=potion?RegularPotions.Items.GetValueOrDefault(item):ExpertSupplies.Rule(item);
                Need(rule!=null&&!rule.Keep&&rule.Title==0&&rule.Second==0&&
                    !RegularPotions.RequiresSeparateAction(item)&&CharStore.CategoryRange(item)==(65,120)&&
                    !CharStore.IsKnownEquipment(item)&&!CharStore.SeparateCopies(item)&&
                    Read<long>("StackCapacity",item)==int.MaxValue&&CharStore.VoucherDays(item)==0&&
                    !Read<bool>("SharedStone",item)&&item!=CharStore.SpiritStone&&
                    !Read<bool>("RaidWeeklyItem",item)&&!CharStore.DailyShopItem(item)&&
                    !CharStore.SpecialWeekly(item)&&!CharStore.MondayCashItem(item)&&!CharStore.MonthlyCashItem(item)&&
                    !JourneySupplies.Journey(item)&&!JourneySupplies.Shop(item)&&
                    !Read<bool>("PlainSortMaterial",item)&&
                    AccountCargoPolicy.Binding(item)==(potion?"[account]":"[free]"));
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
            var places=Enumerable.Range(80,13).Append(Temp).ToArray();
            Need(!old.Any(r=>places.Contains(r.Slot))&&
                !bag.Any(r=>places.Contains(r![0]!.GetValue<int>())));
            foreach(int slot in places){
                Need(CharStore.AllowedBagPosition(role,8,slot)&&!CharStore.LockedInBag(role,slot));
                foreach(string key in new[]{"inventory_locks","unsealed","durability","equipment_craft","change_ability","adventure_item_expiry"})
                    Need(state[key]==null||state[key] is JsonObject values&&!values.ContainsKey(slot.ToString()));
            }
            for(int i=0;i<Items.Length;i++){
                bag.Add(new JsonArray(80+i,Items[i],3));
                bag.Add(new JsonArray(86+i,Items[i],2));
            }
            bag.Add(new JsonArray(LockedBag,8,1));
            state["personal_cargo_items"]=new JsonArray(
                new JsonArray(0,1117,2),new JsonArray(1,1116,1),
                new JsonArray(2,1111,1),new JsonArray(3,1110,2),
                new JsonArray(4,2660671,1),new JsonArray(5,2660671,2),
                new JsonArray(6,1117,1),new JsonArray(7,1116,2));
            state["inventory_locks"]??=new JsonObject();
            state["inventory_locks"]![LockedBag.ToString()]=true;
            state["inventory_locks"]![(131072+LockedCargo).ToString()]=true;
            var replacement=role with{StateJson=state.ToJsonString()};
            Need(CharStore.GetInventory(replacement).Count==old.Count+13&&
                CharStore.GetPersonalCargo(replacement).Count==8&&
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
            Console.WriteLine("CSHARP_ORDINARY_HELD_CUSTODY_FAIL phase="+phase);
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
                if(fault)sql("CREATE TRIGGER held_custody_fault BEFORE UPDATE ON cn100_world FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='isolated custody rollback'");
                byte[][] frames;
                try{frames=await client!.Exchange(opcode,body);}
                finally{if(fault)sql("DROP TRIGGER held_custody_fault");}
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
            await Check("locked-bag",19,OrdinaryWearFixture.Move(LockedBag,8,Temp,0,1),false,false);
            await Check("full-cargo",19,Cargo(0,85,8,1,2,ushort.MaxValue),false,false);
            await Check("locked-cargo",19,Cargo(2,LockedCargo,1110,1,0,81),false,false);
            await Check("closed-cargo",19,Cargo(0,80,2660671,1,2,8),false,false);
            await Check("bag-rollback",19,OrdinaryWearFixture.Move(80,2660671,86,2660671),false,false,fault:true);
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
            await Check("cargo-rollback",19,Cargo(0,80,2660671,1,2,4),false,false,fault:true);
            // Retain locked cargo position; choose the separate ordinary
            // duplicate in an unlocked location for each explicit transfer.
            foreach(var (n,target) in new (int,int)[]{(0,4),(1,3),(2,2),(3,1),(4,0)}){
                uint item=Items[n];ushort first=(ushort)(80+n),at=(ushort)target;
                // The original locked 1110 is only a negative case. Its
                // lawful already-held bag copy uses the actual freed slot.
                if(n==1){
                    await Check("free-ordinary-slot",19,Cargo(2,7,1116,2,0,83),true,true,
                        ()=>MoveExpected(cargo,7,bag,83,2));
                    at=7;
                }
                await Check("cargo-deposit-"+n,19,Cargo(0,first,item,1,2,at),true,true,
                    ()=>MoveExpected(bag,first,cargo,at,1));
                await Check("cargo-withdraw-"+n,19,Cargo(2,at,item,1,0,first),true,true,
                    ()=>MoveExpected(cargo,at,bag,first,1));
            }
            await Check("group2-deposit",19,Cargo(0,85,8,1,2,7),true,true,
                ()=>MoveExpected(bag,85,cargo,7,1));
            await Check("group2-withdraw",19,Cargo(2,7,8,1,0,85),true,true,
                ()=>MoveExpected(cargo,7,bag,85,1),reselect:true);
            await Check("group2-deposit-sort",19,Cargo(0,85,8,1,2,7),true,true,
                ()=>MoveExpected(bag,85,cargo,7,1));
            await Check("sort-rollback",20,Sort(),false,false,fault:true);
            await Check("sort-original-order",20,Sort(),true,true,()=>{
                var available=new Queue<int>(Enumerable.Range(0,8).Where(s=>s!=LockedCargo));
                cargo=cargo.OrderBy(p=>p.Value.Item).ThenBy(p=>p.Key)
                    .ToDictionary(p=>p.Key==LockedCargo?LockedCargo:available.Dequeue(),p=>p.Value);
            });
            await Check("sort-reselect-noop",20,Sort(),true,false,reselect:true);
            await Check("sort-reconnect-noop",20,Sort(),true,false,reconnect:true);
            phase="private-fixture";
            var final=Selected(Snapshot(capture()),fixture.Role.Id);
            Need(Conserved(beforeAll,final)&&cargo.Count==8&&cargo[LockedCargo]==(1110L,2L));
            File.WriteAllBytes(output,JsonSerializer.SerializeToUtf8Bytes(new{
                SourceCommit=sourceCommit,RustCommit=rustCommit,OrdinaryHeldCustody=true,
                ControlledExistingHoldings=true,Role=fixture.Role,Sibling=fixture.Sibling,Other=fixture.Other,
                Initial=Projection(beforeAll),Cases=cases,Final=Projection(final),Complete=true
            }));
            Console.WriteLine("CSHARP_ORDINARY_HELD_CUSTODY_PASS templates=6 cases="+cases.Count+" controlled-held=1");
        }catch{
            Console.WriteLine("CSHARP_ORDINARY_HELD_CUSTODY_FAIL phase="+phase);
            throw;
        }finally{client?.Dispose();}
    }
}
