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
