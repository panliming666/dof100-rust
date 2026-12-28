// Pure original source rules for one already-held ordinary fatigue item.
// All snapshots below are detached test data. The current real clock is read
// once, never overridden; no store/session/transaction, acquisition, service
// activation, Pass or other fatigue item is used.
using System.Reflection;
using System.Text.Json.Nodes;
using FreshRoot;

const string Pin="68d38fbd5e2a26e6cbef6a500325a27299ddac1f";
const long Item=416;
const BindingFlags Private=BindingFlags.Static|BindingFlags.NonPublic;
string phase="source-pin";
void Need(bool condition){if(!condition)throw new InvalidDataException();}
T Read<T>(Type type,string method,long item)=>(T)type.GetMethod(method,Private)!.Invoke(null,[item])!;
try{
    Need(args.Length==0&&Environment.GetEnvironmentVariable("SOURCE_COMMIT")==Pin);
    phase="ordinary-permanent-metadata";
    Need(FatiguePotions.Handles(Item)&&FatiguePotions.Available.TryGetValue(Item,out var rule)&&
        rule.Amount==50&&rule.Daily==3&&rule.CooldownMs==1000&&rule.MinLevel==1&&rule.MaxLevel==100&&rule.Below==106&&
        !FatiguePotions.CashShop(Item)&&Read<bool>(typeof(GameServer),"GrowthSupply",Item)&&
        !GiftCatalog.GrowthItem(Item)&&!RegularPotions.Items.ContainsKey(Item)&&!RegularPotions.RequiresSeparateAction(Item)&&
        CharStore.CategoryRange(Item)==(65,120)&&!CharStore.IsKnownEquipment(Item)&&!CharStore.SeparateCopies(Item)&&
        Read<long>(typeof(CharStore),"StackCapacity",Item)==int.MaxValue&&CharStore.VoucherDays(Item)==0&&
        !Read<bool>(typeof(CharStore),"SharedStone",Item)&&Item!=CharStore.SpiritStone&&
        !Read<bool>(typeof(CharStore),"RaidWeeklyItem",Item)&&!CharStore.DailyShopItem(Item)&&
        !CharStore.SpecialWeekly(Item)&&!CharStore.MondayCashItem(Item)&&!CharStore.MonthlyCashItem(Item)&&
        !JourneySupplies.Journey(Item)&&!JourneySupplies.Shop(Item)&&AccountCargoPolicy.Binding(Item)=="[trade]");
    DateTimeOffset clock=DateTimeOffset.UtcNow;
    long now=clock.ToUnixTimeMilliseconds();
    string day=CharStore.FatigueDay(clock);
    string previousDay=CharStore.FatigueDay(clock.AddDays(-1));
    string futureDay=CharStore.FatigueDay(clock.AddDays(1));
    var remove=typeof(CharStore).GetMethod("PrepareBagRemoval",Private)!;
    var inventory=typeof(CharStore).GetMethod("WithInventory",Private)!;
    var restore=typeof(CharStore).GetMethod("TryRestoreFatigue",Private)!;
    JsonObject Receipt(string date,int count,long ready)=>new(){["day"]=date,["count"]=count,["ready"]=ready};
    CharRow Row(int left,int level=1,int count=2,JsonNode? receipt=null,bool locked=false){
        var state=JsonNode.Parse(CharStore.NewState(0,Math.Clamp(level,1,100)))!.AsObject();
        state["level"]=level;state["fatigue"]=left;state["fatigue_day"]=day;state["fatigue_limit"]=156;
        state["gold"]=7;state["cera"]=0;
        state["inventory"]=new JsonArray(new JsonArray(65,Item,count),new JsonArray(66,1107,3));
        state["personal_cargo_items"]=new JsonArray(new JsonArray(0,8474,2));
        state["fatigue_potions"]=new JsonObject{["8132"]=Receipt(previousDay,1,now-1000)};
        if(receipt!=null)state["fatigue_potions"]!["416"]=receipt.DeepClone();
        if(locked)state["inventory_locks"]=new JsonObject{["65"]=true};
        return new CharRow(1,"",0,"",level,0,state.ToJsonString());
    }
    (JsonObject? Root,object? Bag) Remove(CharRow row,int slot,long item){
        object?[] call=[row,new (uint,int,long,long)[]{(0u,slot,item,1L)},null];
        return ((JsonObject?)remove.Invoke(null,call),call[2]);
    }
    (bool Success,JsonObject? Candidate) Observe(CharRow row){
        string original=row.StateJson;
        Need(CharStore.GetFatigueLimit(row)==156&&CharStore.FatigueDay(clock)==day);
        var removed=Remove(row,65,Item);
        if(removed.Root==null){Need(row.StateJson==original);return(false,null);}
        var state=(string)inventory.Invoke(null,[removed.Root.ToJsonString(),removed.Bag])!;
        string normalized=CharStore.NormalizeFatigueState(state,clock);
        // Every source fixture is already the current natural day. Do not
        // mix automatic prior-day reset/quest migration into this scope.
        Need(normalized==state);
        var candidate=JsonNode.Parse(normalized)!.AsObject();
        bool success=(bool)restore.Invoke(null,[row,candidate,Item,clock])!;
        Need(row.StateJson==original);
        return(success,candidate);
    }
    phase="existing-current-day-success";
    int successes=0,rejected=0;
    foreach(var (left,level,quantity,receipt,nextCount) in new (int,int,int,JsonNode?,int)[]{
        (55,1,1,null,1),(105,1,2,null,1),(0,100,2,null,1),
        (40,1,2,Receipt(day,2,now-1),3),
        (20,1,2,Receipt(previousDay,3,now-1),1),
        (10,1,2,Receipt(day,1,now),2)
    }){
        var row=Row(left,level,quantity,receipt);
        var original=JsonNode.Parse(row.StateJson)!.AsObject();
        Need(CharStore.AllowedBagPosition(row,Item,65)&&!CharStore.LockedInBag(row,65));
        var result=Observe(row);
        Need(result.Success&&result.Candidate!=null);
        var actual=result.Candidate!;
        var next=row with{StateJson=actual.ToJsonString()};
        Need(CharStore.GetInventory(next).Where(r=>r.ItemId==Item).Sum(r=>r.Count)==quantity-1&&
            CharStore.GetInventory(next).Single(r=>r.Slot==66)==(66,1107L,3L)&&
            CharStore.GetPersonalCargo(next).SequenceEqual(CharStore.GetPersonalCargo(row))&&
            actual["fatigue"]!.GetValue<int>()==left+50&&
            JsonNode.DeepEquals(actual["fatigue_potions"]!["416"],Receipt(day,nextCount,now+1000))&&
            JsonNode.DeepEquals(actual["fatigue_potions"]!["8132"],original["fatigue_potions"]!["8132"]));
        original.Remove("inventory");original.Remove("fatigue");original["fatigue_potions"]!.AsObject().Remove("416");
        actual.Remove("inventory");actual.Remove("fatigue");actual["fatigue_potions"]!.AsObject().Remove("416");
        Need(JsonNode.DeepEquals(original,actual));successes++;
    }
    phase="ordinary-rejected-receipts-and-balance";
    foreach(var row in new[]{
        Row(106),Row(156),Row(-1),Row(0,0),Row(0,101),
        Row(0,receipt:Receipt(day,3,now-1)),
        Row(0,receipt:Receipt(day,0,now+1)),
        Row(0,receipt:Receipt(futureDay,0,now-1)),
        Row(0,receipt:Receipt(day,-1,now-1)),
        Row(0,receipt:new JsonObject{["day"]=day,["count"]=0,["ready"]="bad"}),
        Row(0,receipt:new JsonObject{["day"]=day,["count"]=0}),
        Row(0,locked:true)
    }){
        string original=row.StateJson;
        Need(!Observe(row).Success&&row.StateJson==original);
        rejected++;
    }
    phase="ordinary-protected-holding";
    var held=Row(0);
    Need(Remove(held,65,8474).Root==null&&Remove(held,67,Item).Root==null);
    int slots=0;
    foreach(int slot in new[]{3,8,65,96}){Need(CharStore.AllowedBagPosition(held,Item,slot));slots++;}
    foreach(int slot in new[]{1,9,64,97,177}){Need(!CharStore.AllowedBagPosition(held,Item,slot));slots++;}
    Console.WriteLine($"CSHARP_ORDINARY_FATIGUE_416_RULES_PASS template=1 candidates={successes} rejected={rejected} slots={slots} wrong-or-absent=2 amount=50 daily=3 cooldown=1000 threshold=106 limit=156 commits=0");
    return 0;
}catch{
    Console.WriteLine("CSHARP_ORDINARY_FATIGUE_416_RULES_FAIL phase="+phase);
    return 1;
}
