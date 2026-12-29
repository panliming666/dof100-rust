// Actual normal isolated owner custody only. The prepared ordinary held
// records are a controlled pre-existing fixture, never an acquisition.
using System.Reflection;
using System.Text.Json;
using System.Text.Json.Nodes;
using System.Text.RegularExpressions;
using FreshRoot;
using MySqlConnector;

internal static class OrdinaryDurableCharmMaterialSort
{
    private static string Group=>Environment.GetEnvironmentVariable("CN100_TEST_CHARM_MATERIAL_SORT_GROUP") switch{
        "a"=>"a","b"=>"b","c"=>"c","d"=>"d",_=>throw new InvalidDataException("Unknown isolated charm/material group")};
    private static readonly long[] Items=[400360007,400360011,400360012,400360018,400360019,400360020,400360021,400360022,400360023,400360024,400360025,400360026,400360027];
    private static readonly long[] Materials=[3027,3028,3030,3142,3151,3156,2680313,3227];
    private static int LockSlot=>Group switch{"a"=>7,"b"=>3,"c"=>6,_=>7};
    private static int CharmRows=>Group=="c"?5:4;
    private static int ExplicitRows=>Group=="a"?0:3;
    private static int ImplicitRows=>CharmRows-ExplicitRows;
    private static int Compaction=>Group=="b"?0:1;
    private static int Fallback=>Group=="b"?1:0;
    private static Dictionary<int,int> InitialWear()=>Group switch{
        "a"=>new(),"b"=>new(){[0]=0,[2]=37,[3]=65},
        "c"=>new(){[3]=0,[5]=37,[6]=65},_=>new(){[5]=0,[6]=37,[7]=65}};
    private static Dictionary<int,int> FinalWear()=>Group switch{
        "a"=>new(),"b"=>new(){[7]=0,[6]=37,[3]=65},
        "c"=>new(){[5]=0,[4]=37,[6]=65},_=>new(){[4]=0,[6]=37,[7]=65}};
    private static (int Slot,long Item,long Count)[] InitialRows()=>Group switch{
        "a"=>[(0,Items[2],1),(1,Items[0],1),(2,Items[1],1),(3,3027,2),(4,3027,3),(5,3028,4),(6,3030,1),(7,Items[3],1)],
        "b"=>[(0,Items[6],1),(1,Items[4],1),(2,Items[5],1),(3,Items[7],1),(4,3142,1),(5,3151,2),(6,3151,3),(7,3156,4)],
        "c"=>[(0,3227,4),(1,2680313,995),(2,2680313,10),(3,Items[10],1),(4,Items[8],1),(5,Items[9],1),(6,Items[11],1),(7,Items[12],1)],
        _=>[(0,3027,1),(1,3030,2),(2,3151,int.MaxValue-1L),(3,3151,3),(4,Items[12],1),(5,Items[0],1),(6,Items[12],1),(7,Items[1],1)]};
    private static (int Slot,long Item,long Count)[] SortedRows()=>Group switch{
        "a"=>[(0,3027,5),(1,3028,4),(2,3030,1),(3,Items[0],1),(4,Items[1],1),(5,Items[2],1),(7,Items[3],1)],
        "b"=>[(0,3142,1),(1,3151,2),(2,3151,3),(4,3156,4),(5,Items[4],1),(6,Items[5],1),(7,Items[6],1),(3,Items[7],1)],
        "c"=>[(0,3227,4),(1,2680313,1000),(2,2680313,5),(3,Items[8],1),(4,Items[9],1),(5,Items[10],1),(6,Items[11],1),(7,Items[12],1)],
        _=>[(0,3027,1),(1,3030,2),(2,3151,int.MaxValue),(3,3151,2),(4,Items[0],1),(7,Items[1],1),(5,Items[12],1),(6,Items[12],1)]};
    private static bool SameCargoWear(CharRow row,Dictionary<int,int> expected)=>
        CharStore.GetDurability(row).Where(x=>x.Key>=131072&&x.Key<196608).OrderBy(x=>x.Key)
        .SequenceEqual(expected.Select(x=>new KeyValuePair<int,int>(131072+x.Key,x.Value)).OrderBy(x=>x.Key));
    internal sealed record Fixture(CharRow Role,CharRow Sibling,CharRow Other);
    private static void Need(bool condition)
    {
        if(!condition)throw new InvalidDataException("Original ordinary charm/material personal sort boundary");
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
            foreach(long item in InitialRows().Select(r=>r.Item).Distinct()){
                if(Items.Contains(item)){
                    Need(GiftCatalog.IsNativeCharm(item)&&RepairCatalog.MaxDurability((int)item)==100&&
                        CharStore.CategoryRange(item)==(9,64)&&CharStore.SeparateCopies(item)&&CharStore.VoucherDays(item)==0&&
                        AccountCargoPolicy.Binding(item)=="[trade]"&&!AccountCargoPolicy.Allows(item,false)&&!Read<bool>("PlainSortMaterial",item));
                }else{
                    Need(Materials.Contains(item)&&CharStore.CategoryRange(item)==(item==3227?(233,288):(121,176))&&
                        !CharStore.SeparateCopies(item)&&CharStore.VoucherDays(item)==0&&
                        Read<long>("StackCapacity",item)==(item==2680313?1000L:int.MaxValue)&&
                        Read<bool>("PlainSortMaterial",item)&&!Read<bool>("SharedStone",item)&&
                        AccountCargoPolicy.Binding(item)=="[free]");
                }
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
            Need(!old.Any(r=>r.Slot==65)&&!bag.Any(r=>r![0]!.GetValue<int>()==65)&&
                CharStore.AllowedBagPosition(role,1107,65)&&!CharStore.LockedInBag(role,65)&&
                !state.ContainsKey("skill_switch_cn"));
            foreach(int key in new[]{65,131072,131073,131074,131075,131076,131077,131078,131079}){
                foreach(string name in new[]{"inventory_locks","unsealed","durability","equipment_craft","change_ability","adventure_item_expiry"})
                    Need(state[name]==null||state[name] is JsonObject values&&!values.ContainsKey(key.ToString()));
            }
            bag.Add(new JsonArray(65,1107,1));
            state["personal_cargo_items"]=new JsonArray(InitialRows().Select(r=>(JsonNode)new JsonArray(r.Slot,r.Item,r.Count)).ToArray());
            state["inventory_locks"]??=new JsonObject();
            state["inventory_locks"]![(131072+LockSlot).ToString()]=true;
            if(InitialWear().Count>0){
                state["durability"]??=new JsonObject();
                foreach(var pair in InitialWear()){
                    Need(InitialRows().Any(r=>r.Slot==pair.Key&&Items.Contains(r.Item)&&r.Count==1));
                    state["durability"]![(131072+pair.Key).ToString()]=pair.Value;
                }
            }
            var replacement=role with{StateJson=state.ToJsonString()};
            Need(CharStore.GetInventory(replacement).Count==old.Count+1&&
                CharStore.GetPersonalCargo(replacement).OrderBy(r=>r.Slot).SequenceEqual(
                    InitialRows().OrderBy(r=>r.Slot))&&
                (bool)typeof(CharStore).GetMethod("LockedForCraft",Flags)!.Invoke(null,[state,131072+LockSlot])!&&
                SameCargoWear(replacement,InitialWear()));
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
            Console.WriteLine("CSHARP_ORDINARY_DURABLE_CHARM_MATERIAL_SORT_FAIL phase="+phase);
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
        Locks=JsonNode.Parse(row.StateJson)!["inventory_locks"]?.DeepClone(),
        Durability=JsonNode.Parse(row.StateJson)!["durability"]?.DeepClone()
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
        foreach(string key in new[]{"personal_cargo_items","durability"}){a.Remove(key);b.Remove(key);}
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
            var expectedDur=JsonNode.Parse(beforeAll.StateJson)!["durability"]?.DeepClone();
            Need(SameCargoWear(beforeAll,InitialWear()));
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
                Need(SameRows(bag,Bag(prior))&&SameRows(cargo,Warehouse(prior))&&JsonNode.DeepEquals(JsonNode.Parse(prior.StateJson)!["durability"],expectedDur));
                long now=DateTimeOffset.UtcNow.ToUnixTimeMilliseconds();
                if(fault)sql("CREATE TRIGGER durable_charm_material_sort_fault BEFORE UPDATE ON cn100_world FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='isolated custody rollback'");
                byte[][] frames;
                try{frames=await client!.Exchange(opcode,body);}
                finally{if(fault)sql("DROP TRIGGER durable_charm_material_sort_fault");}
                var after=Snapshot(capture());var current=Selected(after,fixture.Role.Id);
                var ack=frames.Where(f=>Key(f,1,opcode)).ToArray();
                Need(ack.Length==1&&ack[0].Length>=17&&ack[0][16]==(success?1:0));
                CheckPhysical(before,after,fixture.Role.Id,changed);
                apply?.Invoke();
                Need(SameRows(bag,Bag(current))&&SameRows(cargo,Warehouse(current))&&
                    Conserved(beforeAll,current)&&JsonNode.DeepEquals(JsonNode.Parse(current.StateJson)!["durability"],expectedDur)&&store.FindCharacter(current.Id)==current);
                if(name=="sort-original-stable"){
                    Need(SameCargoWear(current,FinalWear())&&JsonNode.DeepEquals(JsonNode.Parse(current.StateJson)!["personal_cargo_items"],
                        new JsonArray(SortedRows().Select(r=>(JsonNode)new JsonArray(r.Slot,r.Item,r.Count)).ToArray())));
                }
                cases.Add(new{Name=name,Opcode=opcode,Body=body,Success=success,Changed=changed,
                    Fault=fault,Reselect=reselect,Reconnect=reconnect,Now=now,
                    Before=Projection(prior),After=Projection(current),Frames=frames});
            }
            await Check("sort-invalid-order",20,Sort(1),false,false);
            await Check("sort-rollback",20,Sort(),false,false,fault:true);
            await Check("sort-original-stable",20,Sort(),true,true,
                ()=>{cargo.Clear();foreach(var r in SortedRows())cargo[r.Slot]=(r.Item,r.Count);
                    if(InitialWear().Count>0){
                        Need(expectedDur is JsonObject);
                        var map=expectedDur!.AsObject();
                        foreach(var pair in InitialWear())map.Remove((131072+pair.Key).ToString());
                        foreach(var pair in FinalWear())map[(131072+pair.Key).ToString()]=pair.Value;
                    }});
            await Check("sort-reselect-reconnect-noop",20,Sort(),true,false,reselect:true,reconnect:true);
            phase="private-fixture";
            var final=Selected(Snapshot(capture()),fixture.Role.Id);
            Need(cases.Count==4&&Conserved(beforeAll,final)&&SameRows(bag,Bag(final))&&SameRows(cargo,Warehouse(final))&&
                Warehouse(final).Count==SortedRows().Length&&Warehouse(final).Values.Count(r=>Items.Contains(r.Item)&&r.Count==1)==CharmRows&&
                Warehouse(final).Values.Count(r=>Materials.Contains(r.Item)&&r.Count>0)==SortedRows().Length-CharmRows&&
                Warehouse(final).OrderBy(x=>x.Key).Select(x=>(x.Key,x.Value.Item,x.Value.Count)).SequenceEqual(SortedRows().OrderBy(r=>r.Slot))&&
                CharStore.GetCargoStage(final)==0&&CharStore.GetCargoCapacity(final)==8&&SameCargoWear(final,FinalWear())&&
                (bool)typeof(CharStore).GetMethod("LockedForCraft",BindingFlags.Static|BindingFlags.NonPublic)!
                    .Invoke(null,[JsonNode.Parse(final.StateJson)!.AsObject(),131072+LockSlot])!);
            Need(JsonNode.DeepEquals(JsonNode.Parse(final.StateJson)!["personal_cargo_items"],
                new JsonArray(SortedRows().Select(r=>(JsonNode)new JsonArray(r.Slot,r.Item,r.Count)).ToArray())));
            var frame=Packets.PersonalCargo13(final);
            var ordered=SortedRows().OrderBy(r=>r.Slot).ToArray();
            Need(frame.Length==5+ordered.Length*153+1&&BitConverter.ToUInt16(frame,1)==8&&BitConverter.ToUInt16(frame,3)==ordered.Length);
            for(int i=0;i<ordered.Length;i++){
                var (slot,item,count)=ordered[i];
                int at=5+i*153;
                int value=Items.Contains(item)?FinalWear().GetValueOrDefault(slot,100):0;
                Need(BitConverter.ToUInt16(frame,at)==slot&&BitConverter.ToUInt32(frame,at+2)==item&&
                    BitConverter.ToUInt32(frame,at+6)==count&&BitConverter.ToUInt16(frame,at+11)==value&&
                    CharStore.GetDurabilityFor(final,(int)item,131072+slot)==value);
            }
            File.WriteAllBytes(output,JsonSerializer.SerializeToUtf8Bytes(new{
                SourceCommit=sourceCommit,RustCommit=rustCommit,OrdinaryDurableCharmMaterialSort=true,Group=Group,ControlledExistingHoldings=true,
                Complete=true,Role=fixture.Role,Sibling=fixture.Sibling,Other=fixture.Other,
                Initial=Projection(beforeAll),Cases=cases,Final=Projection(final)
            }));
            Console.WriteLine("CSHARP_ORDINARY_DURABLE_CHARM_MATERIAL_SORT_PASS group="+Group+" rows=8 final="+SortedRows().Length+" charm-rows="+CharmRows+" locked=1 explicit="+ExplicitRows+" implicit="+ImplicitRows+" compaction="+Compaction+" fallback="+Fallback+" cases=4 success=2 rejected=2 rollback=1 controlled-held=1");
        }catch{
            Console.WriteLine("CSHARP_ORDINARY_DURABLE_CHARM_MATERIAL_SORT_FAIL phase="+phase);
            throw;
        }finally{client?.Dispose();}
    }
}
