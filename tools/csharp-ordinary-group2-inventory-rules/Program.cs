// Fixed source pure metadata/read-boundary observation only. No store, player
// session, database, credential, acquisition, consumption or transfer.
using System.Reflection;
using System.Text.Json.Nodes;
using FreshRoot;

const string Pin="68d38fbd5e2a26e6cbef6a500325a27299ddac1f";
const long Item=8;
const BindingFlags Private=BindingFlags.Static|BindingFlags.NonPublic;
string phase="source-pin";
void Need(bool condition){if(!condition)throw new InvalidDataException();}
T Read<T>(string method)=>(T)typeof(CharStore).GetMethod(method,Private)!.Invoke(null,[Item])!;
try{
    Need(args.Length==0&&Environment.GetEnvironmentVariable("SOURCE_COMMIT")==Pin);
    phase="ordinary-permanent-metadata";
    Need(RegularPotions.Items.TryGetValue(Item,out var rule)&&rule.Level==1&&rule.Delay==10000&&
        rule.Key==2&&!rule.Keep&&rule.Title==0&&rule.Second==0&&!RegularPotions.RequiresSeparateAction(Item));
    Need(CharStore.CategoryRange(Item)==(65,120)&&!CharStore.IsKnownEquipment(Item)&&
        !CharStore.SeparateCopies(Item)&&Read<long>("StackCapacity")==int.MaxValue&&
        CharStore.VoucherDays(Item)==0&&!Read<bool>("SharedStone")&&
        Item!=CharStore.SpiritStone&&!Read<bool>("RaidWeeklyItem")&&!CharStore.DailyShopItem(Item)&&
        !CharStore.SpecialWeekly(Item)&&!CharStore.MondayCashItem(Item)&&!CharStore.MonthlyCashItem(Item)&&
        !JourneySupplies.Journey(Item)&&!JourneySupplies.Shop(Item)&&
        !Read<bool>("PlainSortMaterial")&&AccountCargoPolicy.Binding(Item)=="[account]");
    phase="ordinary-existing-read";
    var state=JsonNode.Parse(CharStore.NewState(0))!.AsObject();
    state["inventory"]=new JsonArray(new JsonArray(65,Item,2));
    state["personal_cargo_items"]=new JsonArray(new JsonArray(0,Item,1));
    // Detached source-shaped old record only; no actual character is created
    // and no role-level or account permission is inferred from it.
    var row=new CharRow(1,"",0,"",1,0,state.ToJsonString());
    var original=row.StateJson;
    Need(CharStore.GetInventory(row).SequenceEqual(new[]{(65,Item,2L)})&&
        CharStore.GetPersonalCargo(row).SequenceEqual(new[]{(0,Item,1L)})&&
        CharStore.GetCargoCapacity(row)==8&&CharStore.BagRange(row,Item)==(65,96));
    foreach(int slot in new[]{3,8,65,96})Need(CharStore.AllowedBagPosition(row,Item,slot));
    foreach(int slot in new[]{1,9,64,97,177})Need(!CharStore.AllowedBagPosition(row,Item,slot));
    phase="ordinary-lock-boundary";
    var locked=typeof(CharStore).GetMethod("LockedForCraft",Private)!;
    Need(!CharStore.LockedInBag(row,65)&&!(bool)locked.Invoke(null,[state,131072])!);
    var copy=JsonNode.Parse(original)!.AsObject();
    copy["inventory_locks"]=new JsonObject{["65"]=true,["131072"]=true};
    Need(CharStore.LockedInBag(row with{StateJson=copy.ToJsonString()},65)&&
        (bool)locked.Invoke(null,[copy,131072])!&&row.StateJson==original);
    Console.WriteLine("CSHARP_ORDINARY_GROUP2_INVENTORY_RULES_PASS category=65 cap=2147483647 permanent=1 split=1 account-bound=1 bag-cargo-read=2 lock=2 no-drag-merge=1");
    return 0;
}catch{
    Console.WriteLine("CSHARP_ORDINARY_GROUP2_INVENTORY_RULES_FAIL phase="+phase);
    return 1;
}
