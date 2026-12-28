// Actual normal isolated owner custody only. The prepared ordinary held
// records are a controlled pre-existing fixture, never an acquisition.
using System.Reflection;
using System.Text.Json;
using System.Text.Json.Nodes;
using System.Text.RegularExpressions;
using FreshRoot;
using MySqlConnector;

internal static class OrdinaryDurableCharmCustody
{
    private static readonly uint[] Items=[400360007,400360011,400360012,400360018,400360019,400360020,
        400360021,400360022,400360023,400360024,400360025,400360026,400360027];
    private const int LockedBag=23, LockedCargo=1, Copy=22, Temp=24, Extra=25;
    internal sealed record Fixture(CharRow Role,CharRow Sibling,CharRow Other);
    private static void Need(bool condition)
    {
        if(!condition)throw new InvalidDataException("Original ordinary durable charm custody boundary");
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
                Need(GiftCatalog.IsNativeCharm(item)&&CharStore.WornSlotForEquipment(item)==-1&&
                    RepairCatalog.MaxDurability((int)item)==100&&CharStore.CategoryRange(item)==(9,64)&&
                    CharStore.SeparateCopies(item)&&CharStore.VoucherDays(item)==0&&
                    !Read<bool>("SharedStone",item)&&item!=CharStore.SpiritStone&&
                    !Read<bool>("RaidWeeklyItem",item)&&!CharStore.DailyShopItem(item)&&
                    !CharStore.SpecialWeekly(item)&&!CharStore.MondayCashItem(item)&&!CharStore.MonthlyCashItem(item)&&
                    AccountCargoPolicy.Binding(item)=="[trade]"&&!AccountCargoPolicy.Allows(item,false));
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
            var places=Enumerable.Range(9,17).Append(3).ToArray();
            Need(!old.Any(r=>places.Contains(r.Slot))&&!bag.Any(r=>places.Contains(r![0]!.GetValue<int>()))&&
                !state.ContainsKey("skill_switch_cn"));
            foreach(int slot in places){
                Need(CharStore.AllowedBagPosition(role,Items[0],slot)&&!CharStore.LockedInBag(role,slot));
                foreach(string key in new[]{"inventory_locks","unsealed","durability","equipment_craft","change_ability","adventure_item_expiry"})
                    Need(state[key]==null||state[key] is JsonObject values&&!values.ContainsKey(slot.ToString()));
            }
            state["durability"]??=new JsonObject();
            for(int n=0;n<Items.Length;n++){
                int slot=9+n;bag.Add(new JsonArray(slot,Items[n],1));
                if(n%3!=2)state["durability"]![slot.ToString()]=n%3==0?0:37;
            }
            bag.Add(new JsonArray(Copy,Items[0],1));
            state["durability"]![Copy.ToString()]=37;
            bag.Add(new JsonArray(LockedBag,Items[1],1));
            state["personal_cargo_items"]=new JsonArray(new JsonArray(0,Items[0],1),new JsonArray(1,Items[1],1),
                new JsonArray(2,1107,1),new JsonArray(3,1107,1),new JsonArray(4,1107,1),
                new JsonArray(5,1107,1),new JsonArray(6,1107,1),new JsonArray(7,1107,1));
            Need(state["durability"]!["131072"]==null&&state["durability"]!["131073"]==null);
            state["durability"]!["131072"]=0;
            state["durability"]!["131073"]=37;
            state["inventory_locks"]??=new JsonObject();
            state["inventory_locks"]![LockedBag.ToString()]=true;
            state["inventory_locks"]![(131072+LockedCargo).ToString()]=true;
            var replacement=role with{StateJson=state.ToJsonString()};
            Need(CharStore.GetInventory(replacement).Count==old.Count+15&&
                CharStore.GetPersonalCargo(replacement).Count==8&&
                CharStore.GetInventory(replacement).Count(r=>Items.Contains((uint)r.ItemId)&&r.Count==1)==15&&
                CharStore.GetPersonalCargo(replacement).Count(r=>Items.Contains((uint)r.ItemId)&&r.Count==1)==2&&
                CharStore.LockedInBag(replacement,LockedBag)&&
                (bool)typeof(CharStore).GetMethod("LockedForCraft",Flags)!.Invoke(null,[state,131072+LockedCargo])!);
            Durability(replacement);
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
            Console.WriteLine("CSHARP_ORDINARY_DURABLE_CHARM_CUSTODY_FAIL phase="+phase);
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
    private static Dictionary<int,int> Durability(CharRow row){
        var raw=JsonNode.Parse(row.StateJson)!["durability"] as JsonObject??throw new InvalidDataException();
        var original=new Dictionary<int,int>();
        foreach(var entry in raw){
            Need(int.TryParse(entry.Key,out int slot)&&slot>=0&&slot.ToString()==entry.Key&&
                entry.Value is JsonValue v&&v.TryGetValue<int>(out int current)&&current>=0);
            original.Add(slot,entry.Value!.GetValue<int>());
        }
        Need(original.OrderBy(x=>x.Key).SequenceEqual(CharStore.GetDurability(row).OrderBy(x=>x.Key)));
        foreach(var r in CharStore.GetInventory(row).Where(r=>Items.Contains((uint)r.ItemId))){
            int value=original.GetValueOrDefault(r.Slot,100);
            Need(r.Count==1&&value is >=0 and <=100&&CharStore.GetDurabilityFor(row,(int)r.ItemId,r.Slot)==value);
            var bytes=Packets.UpdateItem14(r.Slot,r.ItemId,1,CharStore.GetUnsealed(row),original);
            Need(bytes.Length==156&&BitConverter.ToUInt16(bytes,14)==value);
        }
        var cargo=CharStore.GetPersonalCargo(row).OrderBy(r=>r.Slot).ToArray();
        var body=Packets.PersonalCargo13(row);
        Need(body.Length==5+cargo.Length*153+1&&BitConverter.ToUInt16(body,3)==cargo.Length);
        for(int i=0;i<cargo.Length;i++){
            var r=cargo[i];if(!Items.Contains((uint)r.ItemId))continue;
            int value=original.GetValueOrDefault(131072+r.Slot,100);
            int at=5+i*153;
            Need(r.Count==1&&value is >=0 and <=100&&BitConverter.ToUInt16(body,at)==r.Slot&&
                BitConverter.ToUInt32(body,at+2)==r.ItemId&&BitConverter.ToUInt32(body,at+6)==1&&
                BitConverter.ToUInt16(body,at+11)==value);
        }
        return original;
    }
    private static object Projection(CharRow row)=>new{
        Bag=Rows(Bag(row)),Cargo=Rows(Warehouse(row)),Durability=Durability(row),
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
        foreach(string key in new[]{"inventory","personal_cargo_items","durability"}){a.Remove(key);b.Remove(key);}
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
            var durability=Durability(beforeAll);
            Need(durability.OrderBy(x=>x.Key).SequenceEqual(Durability(fixture.Role).OrderBy(x=>x.Key)));
            void MoveIndividual(bool fromCargo,int from,bool toCargo,int to){
                var source=fromCargo?cargo:bag;var target=toCargo?cargo:bag;
                Need(source[from].Count==1&&Items.Contains((uint)source[from].Item)&&!target.ContainsKey(to));
                int fromKey=fromCargo?131072+from:from,toKey=toCargo?131072+to:to;
                Need(!durability.ContainsKey(toKey));
                MoveExpected(source,from,target,to,1);
                if(durability.Remove(fromKey,out int value))durability.Add(toKey,value);
            }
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
                Need(SameRows(bag,Bag(prior))&&SameRows(cargo,Warehouse(prior))&&
                    durability.OrderBy(x=>x.Key).SequenceEqual(Durability(prior).OrderBy(x=>x.Key)));
                long now=DateTimeOffset.UtcNow.ToUnixTimeMilliseconds();
                if(fault)sql("CREATE TRIGGER durable_charm_custody_fault BEFORE UPDATE ON cn100_world FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='isolated custody rollback'");
                byte[][] frames;
                try{frames=await client!.Exchange(opcode,body);}
                finally{if(fault)sql("DROP TRIGGER durable_charm_custody_fault");}
                var after=Snapshot(capture());var current=Selected(after,fixture.Role.Id);
                var ack=frames.Where(f=>Key(f,1,opcode)).ToArray();
                Need(ack.Length==1&&ack[0].Length>=17&&ack[0][16]==(success?1:0));
                CheckPhysical(before,after,fixture.Role.Id,changed);
                apply?.Invoke();
                Need(SameRows(bag,Bag(current))&&SameRows(cargo,Warehouse(current))&&
                    durability.OrderBy(x=>x.Key).SequenceEqual(Durability(current).OrderBy(x=>x.Key))&&
                    Conserved(beforeAll,current)&&store.FindCharacter(current.Id)==current);
                cases.Add(new{Name=name,Opcode=opcode,Body=body,Success=success,Changed=changed,
                    Fault=fault,Reselect=reselect,Reconnect=reconnect,Now=now,
                    Before=Projection(prior),After=Projection(current),Frames=frames});
            }
            await Check("locked-bag",19,OrdinaryWearFixture.Move(LockedBag,Items[1],Temp,0,1),false,false);
            await Check("locked-cargo",19,Cargo(2,LockedCargo,Items[1],1,0,Temp),false,false);
            await Check("full-cargo",19,Cargo(0,9,Items[0],1,2,ushort.MaxValue),false,false);
            await Check("bag-quantity",19,OrdinaryWearFixture.Move(9,Items[0],Temp,0,2),false,false);
            await Check("closed-bag",19,OrdinaryWearFixture.Move(9,Items[0],41,0,1),false,false);
            await Check("bag-rollback",19,OrdinaryWearFixture.Move(9,Items[0],Temp,0,1),false,false,fault:true);
            await Check("bag-same-template",19,OrdinaryWearFixture.Move(9,Items[0],Copy,Items[0],1),true,true,
                ()=>{(bag[9],bag[Copy])=(bag[Copy],bag[9]);(durability[9],durability[Copy])=(durability[Copy],durability[9]);});
            await Check("bag-move",19,OrdinaryWearFixture.Move(9,Items[0],Temp,0,1),true,true,
                ()=>MoveIndividual(false,9,false,Temp));
            await Check("bag-repeat",19,OrdinaryWearFixture.Move(9,Items[0],Temp,0,1),false,false);
            await Check("bag-quick",19,OrdinaryWearFixture.Move(Temp,Items[0],3,0),true,true,
                ()=>MoveIndividual(false,Temp,false,3));
            await Check("bag-return",19,OrdinaryWearFixture.Move(3,Items[0],9,0,1),true,true,
                ()=>MoveIndividual(false,3,false,9));
            await Check("cargo-withdraw-rollback",19,Cargo(2,0,Items[0],1,0,Extra),false,false,fault:true);
            await Check("cargo-withdraw",19,Cargo(2,0,Items[0],1,0,Extra),true,true,
                ()=>MoveIndividual(true,0,false,Extra));
            await Check("cargo-deposit-rollback",19,Cargo(0,9,Items[0],1,2,0),false,false,fault:true);
            await Check("cargo-quantity",19,Cargo(0,9,Items[0],2,2,0),false,false);
            for(int n=0;n<Items.Length;n++){
                uint item=Items[n];ushort slot=(ushort)(9+n);
                await Check("cargo-deposit-"+n,19,Cargo(0,slot,item,1,2,n==0?ushort.MaxValue:(ushort)0),true,true,
                    ()=>MoveIndividual(false,slot,true,0));
                if(n==0)
                    await Check("cargo-same-template-reject",19,Cargo(0,Copy,item,1,2,0),false,false);
                var selected=store.FindCharacter(fixture.Role.Id);
                Need(selected!=null);
                int auto=Enumerable.Range(9,32).FirstOrDefault(p=>!bag.ContainsKey(p)&&
                    CharStore.AllowedBagPosition(selected!,item,p)&&!CharStore.LockedInBag(selected!,p),-1);
                Need(auto==slot);
                await Check("cargo-withdraw-"+n,19,Cargo(2,0,item,1,0,n==0||n==12?ushort.MaxValue:slot),true,true,
                    ()=>MoveIndividual(true,0,false,slot),reselect:n==12);
            }
            await Check("cargo-reconnect-repeat",19,Cargo(2,0,Items[0],1,0,Temp),false,false,reconnect:true);
            phase="private-fixture";
            var final=Selected(Snapshot(capture()),fixture.Role.Id);
            Need(cases.Count==43&&Conserved(beforeAll,final)&&SameRows(bag,Bag(final))&&SameRows(cargo,Warehouse(final))&&
                durability.OrderBy(x=>x.Key).SequenceEqual(Durability(final).OrderBy(x=>x.Key))&&
                Bag(final).Count(r=>Items.Contains((uint)r.Value.Item)&&r.Value.Count==1)==16&&
                Warehouse(final).Count(r=>Items.Contains((uint)r.Value.Item)&&r.Value.Count==1)==1);
            File.WriteAllBytes(output,JsonSerializer.SerializeToUtf8Bytes(new{
                SourceCommit=sourceCommit,RustCommit=rustCommit,OrdinaryDurableCharmCustody=true,ControlledExistingHoldings=true,
                Complete=true,Role=fixture.Role,Sibling=fixture.Sibling,Other=fixture.Other,
                Initial=Projection(beforeAll),Cases=cases,Final=Projection(final)
            }));
            Console.WriteLine("CSHARP_ORDINARY_DURABLE_CHARM_CUSTODY_PASS templates=13 cases=43 success=31 rejected=12 rollback=3 controlled-held=1");
        }catch{
            Console.WriteLine("CSHARP_ORDINARY_DURABLE_CHARM_CUSTODY_FAIL phase="+phase);
            throw;
        }finally{client?.Dispose();}
    }
}
