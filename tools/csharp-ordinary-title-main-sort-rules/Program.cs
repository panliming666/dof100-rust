// Source-only ordinary existing title equipment-tab sort components.
// No live character, grant, equipment-change, store, registration or session.
// The actual SortInventory method is a store instance method, not called
// here; exercise its original static parser/read/attribute/state helpers for
// a detached legitimate ordinary empty-metadata title arrangement.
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
    phase="original-normal-sort-command";
    // The exact original ordinary C20 request shape has fields list,
    // category and order. Parse each through the actual pure source method.
    byte[] body=[6,0,0,0,16,0,24,1,32,0];
    Need(body.Length is >=10 and <=22&&BitConverter.ToUInt32(body,0)==body.Length-4);
    var parse=typeof(GameServer).GetMethod("SortField",Private)!;
    int at=4;
    uint Field(byte tag){
        object?[] input=[body,at,tag];
        uint value=(uint)parse.Invoke(null,input)!;
        at=(int)input[1]!;
        return value;
    }
    uint list=Field(16),category=Field(24),order=Field(32);
    Need(list==0&&category==1&&order==0&&at==body.Length);
    phase="existing-bare-title-metadata";
    Need(EquipmentMetadata.WornSlot(title)==17&&CharStore.WornSlotForEquipment(title)==17&&
        EquipmentMetadata.Level(title)==1&&EquipmentMetadata.Rarity(title)==2&&RepairCatalog.MaxDurability((int)title)==0&&
        CharStore.CategoryRange(title)==(9,64)&&CharStore.SeparateCopies(title)&&
        CharStore.VoucherDays(title)==0&&!CharStore.IsPlainMoveMaterial(title)&&
        AccountCargoPolicy.Binding(title)=="[trade]"&&!AccountCargoPolicy.Allows(title,false));
    var attrs=typeof(CharStore).GetMethod("MoveSortedAttributes",Private)!;
    var write=typeof(CharStore).GetMethod("WithInventory",Private)!;
    var dates=typeof(CharStore).GetMethod("MoveAdventureTimes",Private)!;
    var locked=typeof(CharStore).GetMethod("LockedForCraft",Private)!;
    bool Locked(JsonObject root,int slot)=>(bool)locked.Invoke(null,[root,slot])!;
    var raw=JsonNode.Parse(CharStore.NewState(0))!.AsObject();
    raw["inventory"]=new JsonArray(new JsonArray(18,title,1),new JsonArray(16,title,1),
        new JsonArray(12,title,1),new JsonArray(3,title,1),new JsonArray(65,1107,2));
    raw["inventory_locks"]=new JsonObject{["12"]=true};
    var row=new CharRow(1,"",0,"",1,0,raw.ToJsonString());
    string original=row.StateJson;
    phase="source-open-equipment-range-and-stable-key-order";
    Need(CharStore.GetExpansionExtraSlots(row)==0&&CharStore.BagRange(row,title)==(9,40)&&
        CharStore.AllowedBagPosition(row,title,3)&&Locked(raw,12)&&CharStore.LockedInBag(row,12)&&
        !Locked(raw,16)&&!Locked(raw,18)&&!SkillSwitchCN.Has(row)&&raw["adventure_item_expiry"]==null);
    // Fixed source equipment-tab C20 uses 9..40 + original expansion
    // for the ordinary opened range and excludes locked positions.
    // Restrict this fixture to already legal positions; it deliberately
    // does not exercise recovery from previously inaccessible slots.
    Dictionary<int,int> Map(CharRow before,JsonObject root){
        int first=9,last=Math.Min(first+31+CharStore.GetExpansionExtraSlots(before),first+55);
        var positions=Enumerable.Range(first,last-first+1).Where(slot=>!Locked(root,slot)).ToArray();
        var movable=positions.ToHashSet();
        var inventory=CharStore.GetInventory(before);
        Need(inventory.Where(i=>i.ItemId==title).All(r=>r.Count==1&&
            CharStore.AllowedBagPosition(before,title,r.Slot))&&
            !inventory.Any(r=>r.Slot>last&&r.Slot<=64));
        var selected=inventory.Where(r=>movable.Contains(r.Slot)).OrderBy(r=>r.Slot).Take(positions.Length)
            .OrderBy(r=>CharStore.WornSlotForEquipment(r.ItemId))
            .ThenByDescending(r=>EquipmentMetadata.Level(r.ItemId))
            .ThenByDescending(r=>EquipmentMetadata.Rarity(r.ItemId))
            .ThenBy(r=>r.ItemId).ThenBy(r=>r.Slot).ToArray();
        Need(selected.Length==2&&selected.All(r=>r.ItemId==title&&r.Count==1));
        return selected.Select((r,index)=>(r.Slot,To:positions[index])).ToDictionary(p=>p.Slot,p=>p.To);
    }
    var map=Map(row,raw);
    Need(map.Count==2&&map[16]==9&&map[18]==10&&!map.ContainsKey(3)&&!map.ContainsKey(12));
    // Category 1 never invokes the source material-coalescing branch
    // (only categories 3 and 10 do). Keep the same separate singletons.
    phase="original-static-attribute-and-inventory-plan";
    var candidate=JsonNode.Parse(original)!.AsObject();
    Need((bool)attrs.Invoke(null,[row,candidate,map])!);
    Bag next=CharStore.GetInventory(row).Select(r=>map.TryGetValue(r.Slot,out int slot)?(slot,r.ItemId,r.Count):r).ToList();
    string saved=(string)write.Invoke(null,[candidate.ToJsonString(),next])!;
    saved=(string)dates.Invoke(null,[row,saved,map])!;
    var result=row with{StateJson=saved};
    var actual=CharStore.GetInventory(result).OrderBy(r=>r.Slot).ToArray();
    Need(actual.SequenceEqual(new[]{(3,title,1L),(9,title,1L),(10,title,1L),(12,title,1L),(65,1107L,2L)})&&
        CharStore.LockedInBag(result,12)&&!CharStore.LockedInBag(result,9)&&!CharStore.LockedInBag(result,10)&&
        !SkillSwitchCN.Has(result));
    var oldRest=JsonNode.Parse(original)!.AsObject();
    var newRest=JsonNode.Parse(saved)!.AsObject();
    oldRest.Remove("inventory");newRest.Remove("inventory");
    Need(JsonNode.DeepEquals(oldRest,newRest)&&row.StateJson==original&&raw.ToJsonString()==original);
    phase="source-bag-display-singletons";
    var bytes=Packets.ItemMain13Town((uint)Math.Max(0,CharStore.GetGold(result)),CharStore.GetInventory(result),
        CharStore.GetExpansionExtraSlots(result),CharStore.GetUnsealed(result),CharStore.GetDurability(result));
    int rows=BitConverter.ToUInt16(bytes,3);
    Need(bytes[0]==0&&BitConverter.ToUInt16(bytes,1)==0&&rows==7&&bytes.Length==5+153*rows);
    int titleRows=0;
    for(int i=0;i<rows;i++){
        int offset=5+153*i;if(BitConverter.ToUInt32(bytes,offset+2)!=title)continue;
        Need(new[]{3,9,10,12}.Contains((int)BitConverter.ToUInt16(bytes,offset))&&
            BitConverter.ToUInt32(bytes,offset+6)==1&&BitConverter.ToUInt16(bytes,offset+11)==0);
        titleRows++;
    }
    Need(titleRows==4);
    phase="source-identity-repeat";
    var repeat=Map(result,JsonNode.Parse(saved)!.AsObject());
    Need(repeat.All(p=>p.Key==p.Value));
    Console.WriteLine("CSHARP_ORDINARY_TITLE_MAIN_SORT_RULES_PASS command=20 category=1 title-instances=4 movable=2 locked=1 quick-untouched=1 repeat-identity=1 commits=0");
    return 0;
}catch{
    Console.WriteLine("CSHARP_ORDINARY_TITLE_MAIN_SORT_RULES_FAIL phase="+phase);
    return 1;
}
