// Fixed-source pure predicates for existing individual objects in an ordinary
// owner's backpack/personal cargo. Detached holdings only: this does not
// create objects, permit equipping, grant a title, activate effects, or save.
using System.Reflection;
using System.Text.Json.Nodes;
using FreshRoot;
const string Pin="68d38fbd5e2a26e6cbef6a500325a27299ddac1f";
const BindingFlags Private=BindingFlags.Static|BindingFlags.NonPublic;
string phase="source-pin";
void Need(bool ok){if(!ok)throw new InvalidDataException();}
T Read<T>(string method,long item)=>(T)typeof(CharStore).GetMethod(method,Private)!.Invoke(null,[item])!;
try{
    bool titleOnly=args.SequenceEqual(new[]{"--title-only"});
    Need((args.Length==0||titleOnly)&&Environment.GetEnvironmentVariable("SOURCE_COMMIT")==Pin);
    long[] charms=[400360007,400360011,400360012,400360018,400360019,400360020,400360021,400360022,400360023,400360024,400360025,400360026,400360027];
    const long title=400330062;
    foreach(long item in titleOnly?new[]{title}:charms.Prepend(title)){
        phase=item==title?"title-metadata":"charm-metadata";
        Need(item==title?EquipmentMetadata.WornSlot(item)==17&&EquipmentMetadata.Rarity(item)==2&&EquipmentMetadata.Level(item)==1:
            GiftCatalog.IsNativeCharm(item)&&EquipmentMetadata.WornSlot(item)==-1);
        phase=item==title?"title-individual":"charm-individual";
        Need(CharStore.CategoryRange(item)==(9,64)&&CharStore.SeparateCopies(item));
        phase=item==title?"title-durability":"charm-durability";
        Need(RepairCatalog.MaxDurability((int)item)==0);
        phase=item==title?"title-permanent":"charm-permanent";
        Need(CharStore.VoucherDays(item)==0&&!Read<bool>("SharedStone",item)&&
            item!=CharStore.SpiritStone&&!Read<bool>("RaidWeeklyItem",item)&&
            !CharStore.DailyShopItem(item)&&!CharStore.SpecialWeekly(item)&&
            !CharStore.MondayCashItem(item)&&!CharStore.MonthlyCashItem(item));
        phase=item==title?"title-binding":"charm-binding";
        Need(!Read<bool>("PlainSortMaterial",item)&&
            AccountCargoPolicy.Binding(item)=="[trade]"&&!AccountCargoPolicy.Allows(item,false));
        phase=item==title?"title-existing-location":"charm-existing-location";
        var state=JsonNode.Parse(CharStore.NewState(0))!.AsObject();
        state["inventory"]=new JsonArray(new JsonArray(9,item,1));
        state["personal_cargo_items"]=new JsonArray(new JsonArray(0,item,1));
        var row=new CharRow(1,"",0,"",1,0,state.ToJsonString());
        string original=row.StateJson;
        Need(CharStore.GetInventory(row).SequenceEqual(new[]{(9,item,1L)})&&
             CharStore.GetPersonalCargo(row).SequenceEqual(new[]{(0,item,1L)})&&
             CharStore.GetCargoCapacity(row)==8&&CharStore.BagRange(row,item)==(9,40));
        foreach(int slot in new[]{3,8,9,10,40})Need(CharStore.AllowedBagPosition(row,item,slot));
        foreach(int slot in new[]{1,41,64,65,177})Need(!CharStore.AllowedBagPosition(row,item,slot));
        phase=item==title?"title-neutral-state":"charm-neutral-state";
        Need(CharStore.GetCraftState(row).Count==0&&CharStore.GetUnsealed(row).Count==0&&
             CharStore.GetChangeAbility(row).Count==0&&CharStore.GetDurabilityFor(row,(int)item,9)==0);
        var locked=typeof(CharStore).GetMethod("LockedForCraft",Private)!;
        Need(!CharStore.LockedInBag(row,9)&&!(bool)locked.Invoke(null,[state,131072])!);
        var copy=JsonNode.Parse(original)!.AsObject();
        copy["inventory_locks"]=new JsonObject{["9"]=true,["131072"]=true};
        Need(CharStore.LockedInBag(row with{StateJson=copy.ToJsonString()},9)&&
             (bool)locked.Invoke(null,[copy,131072])!&&row.StateJson==original);
    }
    Console.WriteLine(titleOnly
        ?"CSHARP_ORDINARY_BARE_TITLE_RULES_PASS title=1 individual=1 permanent=1 bag-cargo-read=2 lock=2 writes=0"
        :"CSHARP_ORDINARY_BARE_INSTANCE_RULES_PASS title=1 charms=13 individual=14 permanent=14 bag-cargo-read=28 lock=28 writes=0");
    return 0;
}catch{
    Console.WriteLine("CSHARP_ORDINARY_BARE_INSTANCE_RULES_FAIL phase="+phase);
    return 1;
}
