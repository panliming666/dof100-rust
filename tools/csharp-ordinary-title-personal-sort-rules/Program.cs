// Pure fixed-source personal-cargo sorting components for already-held
// ordinary nonrepairable title instances. No store, grant, equip or sale.
// SortPersonalCargo is a real instance method; do not invoke it without a
// store. Exercise its original static compaction and attribute sub-plans
// using the exact legitimate detached normal row/order/lock shape.
using System.Reflection;
using System.Text.Json.Nodes;
using FreshRoot;
using Bag=System.Collections.Generic.List<(int Slot,long ItemId,long Count)>;

const string Pin="68d38fbd5e2a26e6cbef6a500325a27299ddac1f";
const BindingFlags Private=BindingFlags.Static|BindingFlags.NonPublic;
string phase="source-pin";
void Need(bool ok){if(!ok)throw new InvalidDataException();}
try{
    Need(args.Length==0&&Environment.GetEnvironmentVariable("SOURCE_COMMIT")==Pin);
    const long title=400330062;
    phase="existing-title-metadata";
    Need(EquipmentMetadata.WornSlot(title)==17&&EquipmentMetadata.Rarity(title)==2&&
        EquipmentMetadata.Level(title)==1&&RepairCatalog.MaxDurability((int)title)==0&&
        CharStore.CategoryRange(title)==(9,64)&&CharStore.SeparateCopies(title)&&
        CharStore.VoucherDays(title)==0&&!CharStore.IsPlainMoveMaterial(title)&&
        AccountCargoPolicy.Binding(title)=="[trade]"&&!AccountCargoPolicy.Allows(title,false));
    var compact=typeof(CharStore).GetMethod("CoalescePlainSortRows",Private)!;
    var attributes=typeof(CharStore).GetMethod("MoveSortedAttributes",Private)!;
    var locked=typeof(CharStore).GetMethod("LockedForCraft",Private)!;
    bool Locked(JsonObject root,int slot)=>(bool)locked.Invoke(null,[root,131072+slot])!;
    var raw=JsonNode.Parse(CharStore.NewState(0))!.AsObject();
    raw["inventory"]=new JsonArray(new JsonArray(65,1107,1));
    raw["personal_cargo_items"]=new JsonArray(new JsonArray(6,title,1),new JsonArray(5,title,1),
        new JsonArray(3,title,1),new JsonArray(2,1107,2));
    raw["inventory_locks"]=new JsonObject{["131075"]=true};
    var row=new CharRow(1,"",0,"",1,0,raw.ToJsonString());
    string original=row.StateJson;
    phase="original-stable-order-and-no-compaction";
    int capacity=CharStore.GetCargoCapacity(row);
    Need(capacity==8&&Locked(raw,3)&&!Locked(raw,5)&&!Locked(raw,6));
    // The actual source's ordering precedes its original pure compaction.
    // Both equal templates are independent singletons; the locked title
    // remains a separate original slot even when its ID matches.
    var ordered=CharStore.GetPersonalCargo(row).OrderBy(r=>r.ItemId).ThenBy(r=>r.Slot).ToList();
    Need(ordered.SequenceEqual(new[]{(2,1107L,2L),(3,title,1L),(5,title,1L),(6,title,1L)}));
    object?[] argsForCompact=[row,raw,ordered,true,0,capacity-1,false];
    var unmerged=(Bag)compact.Invoke(null,argsForCompact)!;
    Need(argsForCompact[6] is false&&ReferenceEquals(unmerged,ordered)&&unmerged.SequenceEqual(ordered));
    // This exact expected mapping follows the existing normal caller's
    // lowest unlocked positions in source ID/old-slot order; it is not
    // a new permission or a substitute for the store's live sorter.
    var available=new Queue<int>(Enumerable.Range(0,capacity).Where(slot=>!Locked(raw,slot)));
    var map=ordered.ToDictionary(r=>131072+r.Slot,r=>Locked(raw,r.Slot)?131072+r.Slot:131072+available.Dequeue());
    Need(map.Count==4&&map[131074]==131072&&map[131075]==131075&&map[131077]==131073&&map[131078]==131074);
    phase="original-attribute-preserving-component";
    var candidate=JsonNode.Parse(original)!.AsObject();
    candidate["personal_cargo_items"]=new JsonArray(unmerged.Select(r=>(JsonNode)new JsonArray(map[131072+r.Slot]-131072,r.ItemId,r.Count)).ToArray());
    Need((bool)attributes.Invoke(null,[row,candidate,map])!);
    var next=row with{StateJson=candidate.ToJsonString()};
    var actual=CharStore.GetPersonalCargo(next).OrderBy(r=>r.Slot).ToArray();
    Need(actual.SequenceEqual(new[]{(0,1107L,2L),(1,title,1L),(2,title,1L),(3,title,1L)})&&
        Locked(candidate,3)&&!Locked(candidate,1)&&!Locked(candidate,2)&&
        CharStore.GetInventory(next).SequenceEqual(CharStore.GetInventory(row)));
    var body=Packets.PersonalCargo13(next);
    Need(body.Length==5+4*153+1&&BitConverter.ToUInt16(body,1)==8&&BitConverter.ToUInt16(body,3)==4);
    foreach(int slot in new[]{1,2,3}){
        int at=5+slot*153;
        Need(BitConverter.ToUInt16(body,at)==slot&&BitConverter.ToUInt32(body,at+2)==title&&
            BitConverter.ToUInt32(body,at+6)==1&&BitConverter.ToUInt16(body,at+11)==0);
    }
    var beforeRest=JsonNode.Parse(original)!.AsObject();
    var afterRest=JsonNode.Parse(next.StateJson)!.AsObject();
    beforeRest.Remove("personal_cargo_items");afterRest.Remove("personal_cargo_items");
    Need(JsonNode.DeepEquals(beforeRest,afterRest)&&row.StateJson==original&&raw.ToJsonString()==original);
    phase="original-repeat-identity-map";
    var sorted=CharStore.GetPersonalCargo(next).OrderBy(r=>r.ItemId).ThenBy(r=>r.Slot).ToList();
    object?[] repeatArgs=[next,candidate,sorted,true,0,capacity-1,false];
    var repeat=(Bag)compact.Invoke(null,repeatArgs)!;
    var remaining=new Queue<int>(Enumerable.Range(0,capacity).Where(slot=>!Locked(candidate,slot)));
    var repeated=repeat.ToDictionary(r=>r.Slot,r=>Locked(candidate,r.Slot)?r.Slot:remaining.Dequeue());
    Need(repeatArgs[6] is false&&ReferenceEquals(repeat,sorted)&&repeated.All(kv=>kv.Key==kv.Value));
    Console.WriteLine("CSHARP_ORDINARY_TITLE_PERSONAL_SORT_RULES_PASS templates=1 title-instances=3 locked=1 compaction=0 stable-map=4 repeat-identity=1 commits=0");
    return 0;
}catch{
    Console.WriteLine("CSHARP_ORDINARY_TITLE_PERSONAL_SORT_RULES_FAIL phase="+phase);
    return 1;
}
