// Fixed source personal-cargo attribute sub-plan for an ordinary already
// held durable charm. The original source's private instance PlanPersonalCargo
// is deliberately not called: it belongs to a real store. Only its static
// pure WithInventory and MoveSortedAttributes operations are exercised with
// detached, source-valid existing rows and an empty legal destination.
using System.Reflection;
using System.Text.Json.Nodes;
using FreshRoot;

const string Pin="68d38fbd5e2a26e6cbef6a500325a27299ddac1f";
const BindingFlags Private=BindingFlags.Static|BindingFlags.NonPublic;
string phase="source-pin";
void Need(bool ok){if(!ok)throw new InvalidDataException();}
var write=typeof(CharStore).GetMethod("WithInventory",Private)!;
var attributes=typeof(CharStore).GetMethod("MoveSortedAttributes",Private)!;
var locked=typeof(CharStore).GetMethod("LockedForCraft",Private)!;
bool Locked(JsonObject state,int key)=>(bool)locked.Invoke(null,[state,key])!;
void OtherFields(CharRow before,CharRow after){
    Need((before with{StateJson=after.StateJson})==after);
    var left=JsonNode.Parse(before.StateJson)!.AsObject();
    var right=JsonNode.Parse(after.StateJson)!.AsObject();
    foreach(string name in new[]{"inventory","personal_cargo_items","durability"}){
        left.Remove(name);right.Remove(name);
    }
    Need(JsonNode.DeepEquals(left,right));
}
void CargoDisplay(CharRow row,int slot,long item,int durability){
    var rows=CharStore.GetPersonalCargo(row).OrderBy(r=>r.Slot).ToArray();
    var bytes=Packets.PersonalCargo13(row);
    Need(bytes.Length==5+rows.Length*153+1&&bytes[0]==2&&BitConverter.ToUInt16(bytes,1)==CharStore.GetCargoCapacity(row)&&
        BitConverter.ToUInt16(bytes,3)==rows.Length&&bytes[^1]==0);
    int index=Array.FindIndex(rows,r=>r.Slot==slot);
    Need(index>=0&&rows[index]==(slot,item,1L));
    int start=5+index*153;
    Need(BitConverter.ToUInt16(bytes,start)==slot&&BitConverter.ToUInt32(bytes,start+2)==item&&
        BitConverter.ToUInt32(bytes,start+6)==1&&BitConverter.ToUInt16(bytes,start+11)==durability);
}
// The fixture selects exact normal positions from known source-held rows.
// This is not a replacement for the live owner/count/lock/store authorization.
CharRow Candidate(CharRow before,bool deposit,int bagSlot,int cargoSlot,long item){
    var raw=JsonNode.Parse(before.StateJson)!.AsObject();
    var bag=CharStore.GetInventory(before);
    var cargo=CharStore.GetPersonalCargo(before);
    Need(CharStore.CategoryRange(item)==(9,64)&&CharStore.SeparateCopies(item)&&
        CharStore.AllowedBagPosition(before,item,bagSlot)&&cargoSlot>=0&&cargoSlot<CharStore.GetCargoCapacity(before)&&
        !CharStore.LockedInBag(before,bagSlot)&&!Locked(raw,131072+cargoSlot));
    var source=deposit?bag:cargo;
    var target=deposit?cargo:bag;
    int from=deposit?bagSlot:cargoSlot;
    int to=deposit?cargoSlot:bagSlot;
    Need(source.Count(r=>r.Slot==from)==1&&!target.Any(r=>r.Slot==to)&&
        source.Single(r=>r.Slot==from)==(from,item,1L));
    var held=source.Single(r=>r.Slot==from);
    source.Remove(held);target.Add((to,held.ItemId,held.Count));
    // These detached lists mirror only this particular known one-unit case.
    // The real source planner serializes the bag and cargo before calling
    // the exact same static position-attribute function.
    var candidate=JsonNode.Parse((string)write.Invoke(null,[before.StateJson,bag])!)!.AsObject();
    candidate["personal_cargo_items"]=new JsonArray(cargo.OrderBy(r=>r.Slot)
        .Select(r=>(JsonNode)new JsonArray(r.Slot,r.ItemId,r.Count)).ToArray());
    int fromKey=deposit?bagSlot:131072+cargoSlot;
    int toKey=deposit?131072+cargoSlot:bagSlot;
    Need((bool)attributes.Invoke(null,[before,candidate,new Dictionary<int,int>{[fromKey]=toKey}])!);
    var after=before with{StateJson=candidate.ToJsonString()};
    Need(CharStore.GetInventory(after).OrderBy(r=>r.Slot).SequenceEqual(bag.OrderBy(r=>r.Slot))&&
        CharStore.GetPersonalCargo(after).OrderBy(r=>r.Slot).SequenceEqual(cargo.OrderBy(r=>r.Slot)));
    OtherFields(before,after);
    return after;
}
// Independent detached original personal sorting observation for the same
// thirteen already observed individual durable charms. No live store call,
// wear, repair, item acquisition, expansion, or additional template family.
if(args.Length==1&&args[0]=="--sort-only"){
  try{
    Need(Environment.GetEnvironmentVariable("SOURCE_COMMIT")==Pin);
    long[] items=[400360007,400360011,400360012,400360018,400360019,400360020,400360021,400360022,400360023,400360024,400360025,400360026,400360027];
    var compact=typeof(CharStore).GetMethod("CoalescePlainSortRows",Private)!;
    var plain=typeof(CharStore).GetMethod("PlainSortMaterial",Private)!;
    phase="original-charm-sort-metadata";
    Need(items.Distinct().Count()==13);
    foreach(long item in items){
        Need(GiftCatalog.IsNativeCharm(item)&&RepairCatalog.MaxDurability((int)item)==100&&
            CharStore.CategoryRange(item)==(9,64)&&CharStore.SeparateCopies(item)&&
            CharStore.VoucherDays(item)==0&&AccountCargoPolicy.Binding(item)=="[trade]"&&
            !AccountCargoPolicy.Allows(item,false)&&!(bool)plain.Invoke(null,[item])!);
    }
    int cases=0,totalRows=0,lockedRows=0,implicitRows=0,repeatMaps=0;
    void Check((int Slot,long Item,long Count)[] input,Dictionary<int,int> originalDurability,
        Dictionary<int,int> expectedMap,(int Slot,long Item,long Count)[] expected,
        Dictionary<int,int> expectedDurability){
        phase="original-charm-sort-layout";
        var raw=JsonNode.Parse(CharStore.NewState(0))!.AsObject();
        raw["inventory"]=new JsonArray(new JsonArray(65,1107,2));
        raw["personal_cargo_items"]=new JsonArray(input.Select(r=>(JsonNode)new JsonArray(r.Slot,r.Item,r.Count)).ToArray());
        raw["inventory_locks"]=new JsonObject{["131075"]=true};
        raw["durability"]=new JsonObject();
        foreach(var pair in originalDurability)raw["durability"]![pair.Key.ToString()]=pair.Value;
        var original=new CharRow(1,"",0,"",1,0,raw.ToJsonString());
        string originalText=original.StateJson;
        int capacity=CharStore.GetCargoCapacity(original);
        Need(capacity==8&&input.Length==4&&expected.Length==4&&
            input.All(r=>items.Contains(r.Item)&&r.Count==1&&r.Slot>=0&&r.Slot<capacity)&&
            Enumerable.Range(0,capacity).Where(slot=>Locked(raw,131072+slot)).SequenceEqual(new[]{3}));
        var ordered=CharStore.GetPersonalCargo(original).OrderBy(r=>r.ItemId).ThenBy(r=>r.Slot).ToList();
        Need(ordered.SequenceEqual(input.OrderBy(r=>r.Item).ThenBy(r=>r.Slot)));
        object?[] compactArgs=[original,raw,ordered,true,0,capacity-1,false];
        var unmerged=(List<(int Slot,long ItemId,long Count)>)compact.Invoke(null,compactArgs)!;
        Need(compactArgs[6] is false&&ReferenceEquals(unmerged,ordered)&&unmerged.SequenceEqual(ordered));
        var available=new Queue<int>(Enumerable.Range(0,capacity).Where(slot=>!Locked(raw,131072+slot)));
        var mapping=ordered.ToDictionary(r=>131072+r.Slot,r=>Locked(raw,131072+r.Slot)?131072+r.Slot:131072+available.Dequeue());
        Need(mapping.Count==4&&mapping.All(pair=>expectedMap.GetValueOrDefault(pair.Key-131072,-1)==pair.Value-131072)&&
            mapping[131075]==131075);
        phase="original-charm-sort-attributes";
        var candidate=JsonNode.Parse(originalText)!.AsObject();
        candidate["personal_cargo_items"]=new JsonArray(unmerged.Select(r=>(JsonNode)new JsonArray(mapping[131072+r.Slot]-131072,r.ItemId,r.Count)).ToArray());
        Need((bool)attributes.Invoke(null,[original,candidate,mapping])!);
        var after=original with{StateJson=candidate.ToJsonString()};
        var actual=CharStore.GetPersonalCargo(after).OrderBy(r=>r.Slot).ToArray();
        Need(actual.SequenceEqual(expected)&&CharStore.GetInventory(after).SequenceEqual(CharStore.GetInventory(original))&&
            CharStore.GetCargoCapacity(after)==capacity&&
            Enumerable.Range(0,capacity).Where(slot=>Locked(candidate,131072+slot)).SequenceEqual(new[]{3}));
        var durability=CharStore.GetDurability(after);
        Need(durability.OrderBy(x=>x.Key).SequenceEqual(expectedDurability.OrderBy(x=>x.Key))&&durability[131075]==65);
        var expectedRaw=new JsonObject();
        foreach(var pair in expectedDurability)expectedRaw[pair.Key.ToString()]=pair.Value;
        Need(JsonNode.DeepEquals(candidate["durability"],expectedRaw));
        foreach(var r in actual){
            int key=131072+r.Slot;
            int value=expectedDurability.GetValueOrDefault(key,100);
            Need(CharStore.GetDurabilityFor(after,(int)r.ItemId,key)==value);
            if(value==100){
                Need(!durability.ContainsKey(key)&&!((JsonObject)candidate["durability"]!).ContainsKey(key.ToString()));
                implicitRows++;
            }
            CargoDisplay(after,r.Slot,r.ItemId,value);
        }
        OtherFields(original,after);
        Need(original.StateJson==originalText&&raw.ToJsonString()==originalText);
        phase="original-charm-sort-repeat";
        var sorted=CharStore.GetPersonalCargo(after).OrderBy(r=>r.ItemId).ThenBy(r=>r.Slot).ToList();
        object?[] repeatArgs=[after,candidate,sorted,true,0,capacity-1,false];
        var repeat=(List<(int Slot,long ItemId,long Count)>)compact.Invoke(null,repeatArgs)!;
        var remaining=new Queue<int>(Enumerable.Range(0,capacity).Where(slot=>!Locked(candidate,131072+slot)));
        var repeated=repeat.ToDictionary(r=>r.Slot,r=>Locked(candidate,131072+r.Slot)?r.Slot:remaining.Dequeue());
        Need(repeatArgs[6] is false&&ReferenceEquals(repeat,sorted)&&repeated.Count==4&&repeated.All(kv=>kv.Key==kv.Value));
        cases++;totalRows+=actual.Length;lockedRows++;repeatMaps++;
    }
    foreach(long item in items)
        Check([(7,item,1),(6,item,1),(5,item,1),(3,item,1)],
            new(){[131079]=0,[131078]=37,[131075]=65},
            new(){[5]=0,[6]=1,[7]=2,[3]=3},
            [(0,item,1),(1,item,1),(2,item,1),(3,item,1)],
            new(){[131073]=37,[131074]=0,[131075]=65});
    // Distinct exact source-known templates crossing occupied positions.
    // Both copies of the low template remain independent, including the lock.
    Check([(0,items[^1],1),(1,items[0],1),(2,items[6],1),(3,items[0],1)],
        new(){[131072]=0,[131073]=37,[131075]=65},
        new(){[0]=2,[1]=0,[2]=1,[3]=3},
        [(0,items[0],1),(1,items[6],1),(2,items[^1],1),(3,items[0],1)],
        new(){[131072]=37,[131074]=0,[131075]=65});
    Need(cases==14&&totalRows==56&&lockedRows==14&&implicitRows==14&&repeatMaps==14);
    Console.WriteLine("CSHARP_ORDINARY_DURABLE_CHARM_SORT_RULES_PASS templates=13 groups=14 individual-rows=56 locked=14 implicit-preserved=14 compaction=0 stable-map=56 repeat-identity=14 commits=0");
    return 0;
  }catch{
    Console.WriteLine("CSHARP_ORDINARY_DURABLE_CHARM_SORT_RULES_FAIL phase="+phase);
    return 1;
  }
}

try{
    Need(args.Length==0&&Environment.GetEnvironmentVariable("SOURCE_COMMIT")==Pin);
    long[] items=[400360007,400360011,400360012,400360018,400360019,400360020,400360021,400360022,400360023,400360024,400360025,400360026,400360027];
    foreach(long item in items){
        phase="original-existing-single-instance-rule";
        Need(GiftCatalog.IsNativeCharm(item)&&RepairCatalog.MaxDurability((int)item)==100&&
            CharStore.CategoryRange(item)==(9,64)&&CharStore.SeparateCopies(item)&&
            CharStore.VoucherDays(item)==0&&AccountCargoPolicy.Binding(item)=="[trade]"&&
            !AccountCargoPolicy.Allows(item,false));
        var raw=JsonNode.Parse(CharStore.NewState(0))!.AsObject();
        raw["inventory"]=new JsonArray(new JsonArray(9,item,1),new JsonArray(10,item,1),
            new JsonArray(11,item,1),new JsonArray(65,1107,2));
        raw["personal_cargo_items"]=new JsonArray(new JsonArray(7,item,1));
        // Existing individual copies at zero, partial, and implicit maximum.
        raw["durability"]=new JsonObject{["9"]=0,["10"]=37,["131079"]=65};
        var original=new CharRow(1,"",0,"",1,0,raw.ToJsonString());
        string originalText=original.StateJson;
        var current=original;
        phase="original-deposit-attribute-subplan";
        foreach(var (bagSlot,cargoSlot,expected) in new[]{(9,0,0),(10,1,37),(11,2,100)}){
            string prior=current.StateJson;
            var saved=Candidate(current,true,bagSlot,cargoSlot,item);
            var durability=CharStore.GetDurability(saved);
            Need(current.StateJson==prior&&!durability.ContainsKey(bagSlot)&&
                CharStore.GetDurabilityFor(saved,(int)item,131072+cargoSlot)==expected&&
                (expected==100?!durability.ContainsKey(131072+cargoSlot):
                    durability.GetValueOrDefault(131072+cargoSlot,-1)==expected)&&
                durability[131079]==65&&CharStore.GetPersonalCargo(saved).Single(r=>r.Slot==7)==(7,item,1L));
            CargoDisplay(saved,cargoSlot,item,expected);
            CargoDisplay(saved,7,item,65);
            current=saved;
        }
        phase="original-withdraw-attribute-subplan";
        foreach(var (bagSlot,cargoSlot,expected) in new[]{(9,0,0),(10,1,37),(11,2,100)}){
            string prior=current.StateJson;
            var saved=Candidate(current,false,bagSlot,cargoSlot,item);
            var durability=CharStore.GetDurability(saved);
            Need(current.StateJson==prior&&!durability.ContainsKey(131072+cargoSlot)&&
                CharStore.GetDurabilityFor(saved,(int)item,bagSlot)==expected&&
                (expected==100?!durability.ContainsKey(bagSlot):durability.GetValueOrDefault(bagSlot,-1)==expected)&&
                durability[131079]==65&&CharStore.GetPersonalCargo(saved).Single(r=>r.Slot==7)==(7,item,1L));
            var bytes=Packets.UpdateItem14(bagSlot,item,1,CharStore.GetUnsealed(saved),durability);
            Need(bytes.Length==156&&BitConverter.ToUInt16(bytes,14)==expected);
            CargoDisplay(saved,7,item,65);
            current=saved;
        }
        Need(JsonNode.DeepEquals(JsonNode.Parse(current.StateJson),JsonNode.Parse(originalText)));
        phase="original-lock-preconditions-and-invalid-attribute-map";
        var lockState=JsonNode.Parse(originalText)!.AsObject();
        lockState["inventory_locks"]=new JsonObject{["9"]=true,["131072"]=true};
        Need(CharStore.LockedInBag(original with{StateJson=lockState.ToJsonString()},9)&&Locked(lockState,131072));
        var malformed=JsonNode.Parse(originalText)!.AsObject();
        malformed["durability"]=new JsonArray(1);
        Need(!(bool)attributes.Invoke(null,[original,malformed,new Dictionary<int,int>{[9]=131072}])!&&
            original.StateJson==originalText&&raw.ToJsonString()==originalText);
    }
    Console.WriteLine("CSHARP_ORDINARY_DURABLE_CHARM_CARGO_RULES_PASS templates=13 deposit-attribute-plans=39 withdraw-attribute-plans=39 lock-preconditions=26 invalid-map-reject=13 commits=0");
    return 0;
}catch{
    Console.WriteLine("CSHARP_ORDINARY_DURABLE_CHARM_CARGO_RULES_FAIL phase="+phase);
    return 1;
}
