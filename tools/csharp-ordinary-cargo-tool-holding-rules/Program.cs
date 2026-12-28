// Fixed-source pure classification/placement and original drag predicates
// for the two ordinary existing standalone cargo tools. Detached records only;
// no use, purchase, grant, activity, shared cargo, session, or persistence.
using System.Reflection;
using System.Text.Json.Nodes;
using FreshRoot;

const string Pin="68d38fbd5e2a26e6cbef6a500325a27299ddac1f";
const BindingFlags Private=BindingFlags.Static|BindingFlags.NonPublic;
string phase="source-pin";
void Need(bool ok){if(!ok)throw new InvalidDataException();}
T Read<T>(Type type,string name,long item)=>(T)type.GetMethod(name,Private)!.Invoke(null,[item])!;
try{
    Need(args.Length==0&&Environment.GetEnvironmentVariable("SOURCE_COMMIT")==Pin);
    foreach(var (item,target) in new (long Item,int Target)[]{(110,2),(68,4)}){
        phase="standalone-metadata";
        Need(PassItems.CargoStage(item)==target&&Read<bool>(typeof(GameServer),"GrowthSupply",item)&&
            !GiftCatalog.GrowthItem(item)&&!RegularPotions.Items.ContainsKey(item)&&
            !RegularPotions.RequiresSeparateAction(item)&&CharStore.CategoryRange(item)==(65,120)&&
            !CharStore.IsKnownEquipment(item)&&!CharStore.SeparateCopies(item)&&
            Read<long>(typeof(CharStore),"StackCapacity",item)==int.MaxValue&&
            CharStore.VoucherDays(item)==0&&!Read<bool>(typeof(CharStore),"SharedStone",item)&&
            item!=CharStore.SpiritStone&&!Read<bool>(typeof(CharStore),"RaidWeeklyItem",item)&&
            !CharStore.DailyShopItem(item)&&!CharStore.SpecialWeekly(item)&&
            !CharStore.MondayCashItem(item)&&!CharStore.MonthlyCashItem(item)&&
            !JourneySupplies.Journey(item)&&!JourneySupplies.Shop(item)&&
            AccountCargoPolicy.Binding(item)=="[trade]"&&!AccountCargoPolicy.Allows(item,false));
        phase="ordinary-existing-location";
        var state=JsonNode.Parse(CharStore.NewState(0))!.AsObject();
        state["inventory"]=new JsonArray(new JsonArray(65,item,2),new JsonArray(66,item,3));
        state["personal_cargo_items"]=new JsonArray(new JsonArray(0,item,1),new JsonArray(1,item,int.MaxValue));
        var row=new CharRow(1,"",0,"",1,0,state.ToJsonString());
        string original=row.StateJson;
        var bag=CharStore.GetInventory(row);
        var cargo=CharStore.GetPersonalCargo(row);
        Need(bag.SequenceEqual(new[]{(65,item,2L),(66,item,3L)})&&
            cargo.SequenceEqual(new[]{(0,item,1L),(1,item,(long)int.MaxValue)})&&
            CharStore.GetCargoCapacity(row)==8&&CharStore.BagRange(row,item)==(65,96));
        foreach(int slot in new[]{3,8,65,96})Need(CharStore.AllowedBagPosition(row,item,slot));
        foreach(int slot in new[]{1,9,64,97,177})Need(!CharStore.AllowedBagPosition(row,item,slot));
        phase="original-no-material-drag";
        Need(!CharStore.IsPlainMoveMaterial(item)&&
            !CharStore.TryPlainBagDragMerge(row,bag,bag[0],bag[1],out uint moved)&&moved==0&&
            bag.SequenceEqual(new[]{(65,item,2L),(66,item,3L)}));
        phase="original-manual-withdraw-no-redirect";
        Func<int,bool> allowed=slot=>CharStore.AllowedBagPosition(row,item,slot)&&!CharStore.LockedInBag(row,slot);
        Func<int,bool> canStackAt=_=>true; // original non-dated goods branch
        var prefer=typeof(CharStore).GetMethod("PreferPlainWithdrawStack",Private)!;
        Need((int)prefer.Invoke(null,[row,state,cargo[0],bag,1u,67,allowed,canStackAt])! ==67&&
            (int)prefer.Invoke(null,[row,state,cargo[0],bag,1u,3,allowed,canStackAt])! ==3&&
            bag.SequenceEqual(new[]{(65,item,2L),(66,item,3L)})&&
            cargo.SequenceEqual(new[]{(0,item,1L),(1,item,(long)int.MaxValue)}));
        phase="original-lock";
        var locked=typeof(CharStore).GetMethod("LockedForCraft",Private)!;
        Need(!CharStore.LockedInBag(row,65)&&!(bool)locked.Invoke(null,[state,131072])!);
        var copy=JsonNode.Parse(original)!.AsObject();
        copy["inventory_locks"]=new JsonObject{["65"]=true,["131072"]=true};
        Need(CharStore.LockedInBag(row with{StateJson=copy.ToJsonString()},65)&&
            (bool)locked.Invoke(null,[copy,131072])!&&row.StateJson==original&&state.ToJsonString()==original);
    }
    Console.WriteLine("CSHARP_ORDINARY_CARGO_TOOL_HOLDING_RULES_PASS templates=2 category=65 cap=2147483647 permanent=2 stackable=2 bag-cargo-read=8 lock=4 no-drag-merge=2 no-manual-redirect=4 commits=0");
    return 0;
}catch{
    Console.WriteLine("CSHARP_ORDINARY_CARGO_TOOL_HOLDING_RULES_FAIL phase="+phase);
    return 1;
}
