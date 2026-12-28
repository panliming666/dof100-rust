// Fixed-source pure existing standalone warehouse tool rules and write
// candidate observation, never opening Pass rewards, boxes, purchase,
// activity, login, account privileges, or any actual storage transaction.
using System.Reflection;
using System.Text.Json.Nodes;
using FreshRoot;

const string Pin="68d38fbd5e2a26e6cbef6a500325a27299ddac1f";
const BindingFlags Private=BindingFlags.Static|BindingFlags.NonPublic;
string phase="source-pin";
void Need(bool condition){if(!condition)throw new InvalidDataException();}
T Read<T>(Type type,string method,long item)=>(T)type.GetMethod(method,Private)!.Invoke(null,[item])!;
try{
    Need(args.Length==0&&Environment.GetEnvironmentVariable("SOURCE_COMMIT")==Pin);
    var remove=typeof(CharStore).GetMethod("PrepareBagRemoval",Private)!;
    var inventory=typeof(CharStore).GetMethod("WithInventory",Private)!;
    var stageWriter=typeof(CharStore).GetMethod("WithCargoStage",Private)!;
    CharRow Row(long item,int stage,int count=1,int slot=65,bool locked=false){
        var state=JsonNode.Parse(CharStore.NewState(0))!.AsObject();
        state["inventory"]=new JsonArray(new JsonArray(slot,item,count),new JsonArray(66,1107,3));
        state["personal_cargo_items"]=new JsonArray(new JsonArray(0,8474,2));
        state["personal_cargo_expansion_stage"]=stage;
        state["gold"]=7;state["cera"]=0;
        if(locked)state["inventory_locks"]=new JsonObject{[slot.ToString()]=true};
        return new CharRow(1,"",0,"",1,0,state.ToJsonString());
    }
    (JsonObject? Root,object? Remaining) Remove(CharRow row,int slot,long item){
        object?[] call=[row,new (uint,int,long,long)[]{(0u,slot,item,1L)},null];
        return ((JsonObject?)remove.Invoke(null,call),call[2]);
    }
    int candidates=0,atOrAbove=0,locked=0,wrongOrAbsent=0,slots=0;
    foreach(var (item,target) in new (long Item,int Target)[]{(110,2),(68,4)}){
        phase="ordinary-tool-metadata";
        Need(PassItems.CargoStage(item)==target&&
            Read<bool>(typeof(GameServer),"GrowthSupply",item)&&!GiftCatalog.GrowthItem(item)&&
            !RegularPotions.Items.ContainsKey(item)&&
            !RegularPotions.RequiresSeparateAction(item)&&
            CharStore.CategoryRange(item)==(65,120)&&!CharStore.IsKnownEquipment(item)&&
            !CharStore.SeparateCopies(item)&&Read<long>(typeof(CharStore),"StackCapacity",item)==int.MaxValue&&
            CharStore.VoucherDays(item)==0&&!Read<bool>(typeof(CharStore),"SharedStone",item)&&
            item!=CharStore.SpiritStone&&!Read<bool>(typeof(CharStore),"RaidWeeklyItem",item)&&
            !CharStore.DailyShopItem(item)&&!CharStore.SpecialWeekly(item)&&
            !CharStore.MondayCashItem(item)&&!CharStore.MonthlyCashItem(item)&&
            !JourneySupplies.Journey(item)&&!JourneySupplies.Shop(item)&&AccountCargoPolicy.Binding(item)=="[trade]");
        phase="ordinary-tool-open-slots";
        var baseline=Row(item,0);
        foreach(int pos in new[]{3,8,65,96}){Need(CharStore.AllowedBagPosition(baseline,item,pos));slots++;}
        foreach(int pos in new[]{1,9,64,97,177}){Need(!CharStore.AllowedBagPosition(baseline,item,pos));slots++;}
        phase="ordinary-existing-tool-candidate";
        for(int stage=0;stage<target;stage++)
        foreach(int count in new[]{1,2}){
            var row=Row(item,stage,count);
            string state=row.StateJson;
            Need(CharStore.GetCargoStage(row)==stage&&CharStore.GetCargoCapacity(row)==8+16*stage&&
                CharStore.AllowedBagPosition(row,item,65)&&!CharStore.LockedInBag(row,65));
            // Original ConsumeGrowthSupply calls the following three pure
            // helpers before its one real CommitCharacterState. Observe the
            // actual candidate only; the storage commit is never invoked.
            var candidate=Remove(row,65,item);
            Need(candidate.Root!=null&&candidate.Remaining!=null);
            var remaining=(string)inventory.Invoke(null,[candidate.Root!.ToJsonString(),candidate.Remaining])!;
            var next=(string)stageWriter.Invoke(null,[remaining,target])!;
            var projected=row with{StateJson=next};
            Need(CharStore.GetCargoStage(projected)==target&&CharStore.GetCargoCapacity(projected)==8+16*target&&
                CharStore.GetInventory(projected).Sum(r=>r.ItemId==item?r.Count:0)==count-1&&
                CharStore.GetInventory(projected).Single(r=>r.Slot==66)==(66,1107L,3L)&&
                CharStore.GetPersonalCargo(projected).SequenceEqual(CharStore.GetPersonalCargo(row)));
            var old=JsonNode.Parse(state)!.AsObject();var after=JsonNode.Parse(next)!.AsObject();
            foreach(string key in new[]{"inventory","personal_cargo_expansion_stage"}){old.Remove(key);after.Remove(key);}
            Need(JsonNode.DeepEquals(old,after)&&row.StateJson==state);
            candidates++;
        }
        phase="ordinary-already-large";
        foreach(int stage in new[]{target,target+1,16}){
            var row=Row(item,stage);
            var state=row.StateJson;
            // Actual ConsumeGrowthSupply rejects GetCargoStage(row)>=target
            // before its commit. No synthetic call advances the value here.
            Need(CharStore.GetCargoStage(row)>=target&&
                CharStore.GetCargoCapacity(row)==8+16*stage&&
                CharStore.GetInventory(row).Single(r=>r.Slot==65).Count==1&&row.StateJson==state);
            atOrAbove++;
        }
        phase="ordinary-protected-holding";
        var lockedRow=Row(item,0,locked:true);
        Need(CharStore.LockedInBag(lockedRow,65)&&Remove(lockedRow,65,item).Root==null);
        locked++;
        Need(Remove(baseline,65,8474).Root==null&&Remove(baseline,67,item).Root==null);
        wrongOrAbsent+=2;
    }
    Console.WriteLine($"CSHARP_ORDINARY_CARGO_TOOL_RULES_PASS templates=2 stage-targets=2 candidates={candidates} at-or-above={atOrAbove} locked={locked} wrong-or-absent={wrongOrAbsent} slots={slots} commits=0");
    return 0;
}catch{
    Console.WriteLine("CSHARP_ORDINARY_CARGO_TOOL_RULES_FAIL phase="+phase);
    return 1;
}
