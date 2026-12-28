// Fixed source pure read and placement predicates for four already declared
// ordinary alchemy restoration products. No production, acquisition,
// consumption, transfer, account, store, session, or credentials.
using System.Reflection;
using System.Text.Json.Nodes;
using FreshRoot;

const string Pin="68d38fbd5e2a26e6cbef6a500325a27299ddac1f";
const BindingFlags Private=BindingFlags.Static|BindingFlags.NonPublic;
string phase="source-pin";
void Need(bool condition){if(!condition)throw new InvalidDataException();}
T Read<T>(string method,long item)=>(T)typeof(CharStore).GetMethod(method,Private)!.Invoke(null,[item])!;
try{
    Need(args.Length==0&&Environment.GetEnvironmentVariable("SOURCE_COMMIT")==Pin);
    foreach(var (item,level,key) in new (long Item,int Level,int Key)[]{
        (1110,36,0),(1111,46,0),(1116,36,1),(1117,46,1)
    }){
        phase="ordinary-product-metadata";
        var rule=ExpertSupplies.Rule(item);
        Need(rule!=null&&rule.Level==level&&rule.Delay==10000&&rule.Key==key&&
            !rule.Keep&&rule.Title==0&&rule.Second==0&&
            !RegularPotions.Items.ContainsKey(item)&&!RegularPotions.RequiresSeparateAction(item));
        Need(CharStore.CategoryRange(item)==(65,120)&&!CharStore.IsKnownEquipment(item)&&
            !CharStore.SeparateCopies(item)&&Read<long>("StackCapacity",item)==int.MaxValue&&
            CharStore.VoucherDays(item)==0&&!Read<bool>("SharedStone",item)&&
            item!=CharStore.SpiritStone&&!Read<bool>("RaidWeeklyItem",item)&&
            !CharStore.DailyShopItem(item)&&!CharStore.SpecialWeekly(item)&&
            !CharStore.MondayCashItem(item)&&!CharStore.MonthlyCashItem(item)&&
            !JourneySupplies.Journey(item)&&!JourneySupplies.Shop(item)&&
            !Read<bool>("PlainSortMaterial",item));
        phase="ordinary-existing-location";
        var state=JsonNode.Parse(CharStore.NewState(0))!.AsObject();
        state["inventory"]=new JsonArray(new JsonArray(65,item,2));
        state["personal_cargo_items"]=new JsonArray(new JsonArray(0,item,1));
        // A detached historical holding shape only. Level does not grant
        // anything; the ordinary source location predicates just read it.
        var row=new CharRow(1,"",0,"",1,0,state.ToJsonString());
        var original=row.StateJson;
        Need(CharStore.GetInventory(row).SequenceEqual(new[]{(65,item,2L)})&&
            CharStore.GetPersonalCargo(row).SequenceEqual(new[]{(0,item,1L)})&&
            CharStore.GetCargoCapacity(row)==8&&CharStore.BagRange(row,item)==(65,96));
        foreach(int slot in new[]{3,8,65,96})Need(CharStore.AllowedBagPosition(row,item,slot));
        foreach(int slot in new[]{1,9,64,97,177})Need(!CharStore.AllowedBagPosition(row,item,slot));
        phase="ordinary-lock";
        var locked=typeof(CharStore).GetMethod("LockedForCraft",Private)!;
        Need(!CharStore.LockedInBag(row,65)&&!(bool)locked.Invoke(null,[state,131072])!);
        var copy=JsonNode.Parse(original)!.AsObject();
        copy["inventory_locks"]=new JsonObject{["65"]=true,["131072"]=true};
        Need(CharStore.LockedInBag(row with{StateJson=copy.ToJsonString()},65)&&
            (bool)locked.Invoke(null,[copy,131072])!&&row.StateJson==original);
    }
    Console.WriteLine("CSHARP_ORDINARY_ALCHEMY_INVENTORY_RULES_PASS templates=4 category=65 cap=2147483647 permanent=4 bag-cargo-read=8 lock=8 no-drag-merge=4");
    return 0;
}catch{
    Console.WriteLine("CSHARP_ORDINARY_ALCHEMY_INVENTORY_RULES_FAIL phase="+phase);
    return 1;
}
