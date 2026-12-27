using System.Globalization;
using System.Reflection;
using System.Text.Json;
using System.Text.Json.Nodes;
using FreshRoot;

// Calls the pinned original predicates and inventory readers, including both
// native JSON representations of the per-slot expiration check.
internal static class NativeCargoPeriodOracle
{
    private const BindingFlags Static=BindingFlags.Static|BindingFlags.NonPublic|BindingFlags.Public;
    private static bool Flag(string name,long item)=>(bool)typeof(CharStore).GetMethod(name,Static,null,[typeof(long)],null)!.Invoke(null,[item])!;
    private static int Kind(long item){
        int mask=item==CharStore.SpiritStone?1:0;
        foreach(var pair in new[]{("RaidWeeklyItem",2),("DailyShopItem",4),("SpecialWeekly",8),("MondayCashItem",16),("MonthlyCashItem",32)})if(Flag(pair.Item1,item))mask|=pair.Item2;
        if(CharStore.VoucherDays(item)>0)mask|=64;
        if(Flag("SharedStone",item))mask|=128;
        return mask;
    }
    private static string Date(string method,DateTimeOffset at)=>(string)typeof(CharStore).GetMethod(method,Static,null,[typeof(DateTimeOffset)],null)!.Invoke(null,[at])!;
    private static object Calendar(DateTimeOffset at)=>new{Day=CharStore.FatigueDay(at),Thursday=CharStore.DungeonCountsWeek(at),Saturday=CharStore.RaidTicketWeek(at),Monday=Date("ShopWeek",at),Month=Date("CashShopMonth",at)};

    // Complete positive literals/ranges from the delegated original predicates.
    // Each closed interval also contributes its two exterior boundary values;
    // the expected mask and usable period come only from the original methods.
    private static long[] Items(){
        (long First,long Last)[] ranges=[
            (490020105,490020105),
            (10306760,10306761),(10309054,10309055),(10308560,10308561),(10309342,10309343),
            (10316036,10316037),(490018323,490018324),(10316916,10316917),(490021188,490021191),
            (490014487,490014490),
            (490706432,490706433),(490709073,490709073),(10306646,10306648),(490703078,490703078),
            (490704554,490704555),(490709061,490709062),(490708240,490708240),(490706836,490706836),
            (490007905,490007906),(490007908,490007911),(490018656,490018660),
            (490705571,490705575),(490708186,490708191),(490709248,490709256),(490709601,490709606),
            (10318088,10318088),(490016958,490016966),(490016969,490016969),(490017043,490017077),
            (490023455,490023459),(490708185,490708185),(490019787,490019789),(490025678,490025679),
            (490017512,490017513),(490017521,490017521),(490023466,490023466),
            (10310974,10310974),(10311013,10311014),(10311017,10311027),(10311029,10311029),
            (10311612,10311612),(10312085,10312101),(10318001,10318003),(10318061,10318061),
            (10318063,10318064),(10313049,10313050),(10313950,10313951),(10314965,10314966),
            (10315110,10315111),(10319264,10319264),(10319319,10319319),(10319668,10319669),
            (490709257,490709257),(490709260,490709260),
            (490710156,490710162),(490710173,490710177),(490710134,490710134),(490710136,490710136),
            (490710138,490710145),(490710148,490710153),
            (10302653,10302653),(10092885,10092896),(2681922,2681925),(10311015,10311016),
            (10311028,10311028),(10312082,10312084),(10318058,10318060),(10318062,10318062),
            (10319265,10319265),(10319320,10319320),(10314843,10314847),(10312212,10312212),
            (10318416,10318416),(10307551,10307551),(490026291,490026291),(490026420,490026420),
            (10149044,10149088),(10160467,10160469),(10162995,10162998),(10317368,10317368),
            (490708182,490708184),(490710163,490710163),(490019639,490019639),(490019649,490019654),
            (490024545,490024545),(490022159,490022159)
        ];
        return ranges.SelectMany(r=>Enumerable.Range(0,checked((int)(r.Last-r.First+3))).Select(n=>r.First-1+n))
            .Concat([long.MinValue,-1,0,1,710,10300000,uint.MaxValue,long.MaxValue]).Distinct().Order().ToArray();
    }
    private static object Visibility(JsonObject state,long item,bool cargo,string name){
        for(int attempt=0;attempt<3;attempt++){
            var start=DateTimeOffset.UtcNow;
            var row=new CharRow(0,"period-source",0,"周期",100,9,state.ToJsonString());
            bool visible=cargo?CharStore.GetPersonalCargo(row).Any(i=>i.Slot==0&&i.ItemId==item):CharStore.GetInventory(row).Any(i=>i.Slot==65&&i.ItemId==item);
            var end=DateTimeOffset.UtcNow;
            if(CharStore.FatigueDay(start)==CharStore.FatigueDay(end))return new{Name=name,State=JsonSerializer.SerializeToElement(state),Item=item,Slot=cargo?0:65,Cargo=cargo,Now=end.ToUnixTimeSeconds(),Visible=visible};
        }
        throw new InvalidOperationException("Source inventory read repeatedly crossed the daily boundary");
    }
    private static readonly string[] BagFields=["spirit_stone_inventory_week","raid_ticket_inventory_week","pc_room_inventory_day","special_item_inventory_week","monday_shop_inventory_week","cash_item_inventory_month"];
    private static readonly string[] BagCalendars=["DungeonCountsWeek","RaidTicketWeek","FatigueDay","DungeonCountsWeek","ShopWeek","CashShopMonth"];
    private static void RemainingCase(List<object> cases,string name,JsonNode? state,int mode,List<(int Slot,long ItemId,long Count)>? requested=null,bool allowed=true){
        for(int attempt=0;attempt<3;attempt++){
            string input=state?.ToJsonString()??"null";var start=DateTimeOffset.UtcNow;
            var row=new CharRow(0,"period-source",0,"写回",100,9,input);var before=CharStore.GetInventory(row);
            List<(int Slot,long ItemId,long Count)> remaining=requested??(mode switch{
                1=>before.Select(i=>(i.Slot,i.ItemId,Math.Max(1L,i.Count-1))).ToList(),
                2=>before.Where(i=>i.Slot==9).ToList(),3=>new List<(int,long,long)>(),
                4=>before.Where(i=>i.Slot!=9).ToList(),_=>before.ToList()});
            string result=(string)typeof(CharStore).GetMethod("WithInventory",Static,null,[typeof(string),typeof(List<(int,long,long)>)],null)!.Invoke(null,[input,remaining])!;
            var end=DateTimeOffset.UtcNow;
            if(CharStore.FatigueDay(start)!=CharStore.FatigueDay(end))continue;
            cases.Add(new{Name=name,State=JsonSerializer.Deserialize<JsonElement>(input),Before=before.Select(i=>new long[]{i.Slot,i.ItemId,i.Count}).ToArray(),Items=remaining.Select(i=>new long[]{i.Slot,i.ItemId,i.Count}).ToArray(),Now=end.ToUnixTimeSeconds(),RemovalAllowed=allowed,Output=JsonSerializer.Deserialize<JsonElement>(result),ReturnedOriginal=result==input});return;
        }
        throw new InvalidOperationException("Source remaining-inventory write repeatedly crossed the daily boundary");
    }
    private static List<object> RevivalWrites(){
        string[] raw=[
            "null","[]","true","{}","{\"inventory\":null}","{\"inventory\":{}}",
            "{\"inventory\":[[1,1,1]]}","{\"inventory\":[[1,1,5]]}","{\"inventory\":[[14,1,3],[15,1,4],[9,710,8]]}",
            "{\"inventory\":[[14,1,3],[14,1,4],[9,710,8]]}","{\"inventory\":[[1,1,4294967297]]}","{\"inventory\":[[1,1,9223372036854775807],[14,1,1]]}",
            "{\"inventory\":[[1,1,0],[14,1,-1]]}","{\"inventory\":[[2,1,9]]}","{\"inventory\":[[1,1,4,99],[9,710,8]]}",
            "{\"inventory\":[[1,1,4],[9.0,710,8]]}","{\"inventory\":[[1,1,4],[2147483648,710,8]]}","{\"inventory\":[[1,1,4],[9,710,9223372036854775808]]}",
            "{\"inventory\":[[1,1,4],[\"9\",710,8],[9,\"710\",8],[9,710,true]]}","{\"inventory\":[[1,1,4],[9,10100115,3],[10,10100115,4]]}",
            "{\"inventory\":[[1,1,4],[9,10100115,9223372036854775807],[10,10100115,2]]}","{\"inventory\":[[1,1,4],[9,710,8],[9,710,9]]}",
            "{\"inventory\":[[1,1,4],[14,2600482,1]],\"expert_job\":{\"id\":1,\"lesson_tool_slot\":14}}",
            "{\"inventory\":[[1,1,4],[14,2600482,1]],\"expert_job\":{\"id\":1,\"lesson_tool_slot\":15}}"
        ];
        var inputs=raw.Select((value,index)=>(Name:$"coin-raw-{index}",State:JsonNode.Parse(value))).ToList();
        var now=DateTimeOffset.UtcNow;
        long[] families=[490020105,10316036,490706432,10318088,490710156,490710134];
        for(int family=0;family<families.Length;family++)for(int stamp=0;stamp<4;stamp++){
            var state=new JsonObject{["inventory"]=new JsonArray(new JsonArray(1,1,5),new JsonArray(65,families[family],3),new JsonArray(9,710,7))};
            foreach(string key in BagFields)state[key]="unrelated";
            if(stamp==0)state.Remove(BagFields[family]);else state[BagFields[family]]=Date(BagCalendars[family],stamp==1?now.AddMonths(-3):stamp==2?now:now.AddMonths(3));
            inputs.Add(($"coin-family-{family}-{stamp}",state));
        }
        for(int mode=0;mode<4;mode++){
            var expiry=new JsonObject{["13"]=mode==0?new JsonArray():mode==1?new JsonArray("bad",0):new JsonArray(8474,0),["14"]=new JsonArray(1,0),["131085"]=new JsonArray(8474,0)};
            var state=new JsonObject{["inventory"]=new JsonArray(new JsonArray(14,1,5),new JsonArray(13,8474,1)),["adventure_item_expiry"]=mode==3?new JsonArray():expiry};
            inputs.Add(($"coin-expiry-{mode}",state));
        }
        var cases=new List<object>();
        foreach(var input in inputs)for(int attempt=0;attempt<3;attempt++){
            string original=input.State?.ToJsonString()??"null";var start=DateTimeOffset.UtcNow;
            var row=new CharRow(0,"period-source",0,"复活币",100,9,original);var inventory=CharStore.GetInventory(row);
            long coins=0;bool overflow=false;try{coins=inventory.Where(i=>i.ItemId==1).Sum(i=>i.Count);}catch(OverflowException){overflow=true;}
            string? result=null;
            if(!overflow&&coins>0){inventory.RemoveAll(i=>i.ItemId==1);if(coins>1)inventory.Add((1,1,coins-1));
                result=(string)typeof(CharStore).GetMethod("WithInventory",Static,null,[typeof(string),typeof(List<(int,long,long)>)],null)!.Invoke(null,[original,inventory])!;}
            var end=DateTimeOffset.UtcNow;if(CharStore.FatigueDay(start)!=CharStore.FatigueDay(end))continue;
            cases.Add(new{Name=input.Name,State=JsonSerializer.Deserialize<JsonElement>(original),Before=CharStore.GetInventory(row).Select(i=>new long[]{i.Slot,i.ItemId,i.Count}).ToArray(),Now=end.ToUnixTimeSeconds(),Coins=coins,Overflow=overflow,Allowed=!overflow&&coins>0,Output=result==null?(JsonElement?)null:JsonSerializer.Deserialize<JsonElement>(result),ReturnedOriginal=result==original});break;
        }
        if(cases.Count!=52)throw new InvalidOperationException("Revival writer cases incomplete");
        return cases;
    }
    private static List<object> RemainingWrites(){
        var cases=new List<object>();var now=DateTimeOffset.UtcNow;
        long[] families=[490020105,10316036,490706432,10318088,490710156,490710134];
        for(int family=0;family<families.Length;family++)for(int stamp=0;stamp<5;stamp++)for(int mode=0;mode<4;mode++){
            var state=new JsonObject{["inventory"]=new JsonArray(new JsonArray(65,families[family],3),new JsonArray(9,710,7)),["personal_cargo_items"]=new JsonArray(new JsonArray(0,710,31)),["unchanged"]=new JsonObject{["nested"]=7}};
            foreach(string key in BagFields)state[key]="unrelated";
            if(stamp==0)state.Remove(BagFields[family]);else state[BagFields[family]]=stamp==4?(family==5?"000000":"00000000"):Date(BagCalendars[family],stamp==1?now.AddMonths(-3):stamp==3?now.AddMonths(3):now);
            RemainingCase(cases,$"remaining-family-{family}-{stamp}-{mode}",state,mode);
        }
        for(int deadline=0;deadline<6;deadline++)for(int mode=0;mode<5;mode++){
            List<long[]> raw=[[9,710,7]];raw.AddRange(families.Select((item,index)=>new long[]{65+index,item,3}));raw.AddRange([new long[]{71,10302653,4},new long[]{72,490024545,5},new long[]{73,10149044,1},new long[]{74,490019649,2}]);
            var state=new JsonObject{["inventory"]=JsonSerializer.SerializeToNode(raw),["spirit_stone_cargo_week"]="unchanged",["adventure_item_expiry"]=new JsonObject{["131072"]=new JsonArray(10302653,1),["not-a-slot"]=new JsonArray(),["2147483648"]=new JsonArray()}};
            for(int family=0;family<families.Length;family++)state[BagFields[family]]=Date(BagCalendars[family],family%3==0?now.AddMonths(-3):family%3==1?now:now.AddMonths(3));
            foreach(var item in raw.Where(i=>i[0]>=71)){
                long until=deadline==0?now.ToUnixTimeSeconds()-1:deadline==1?now.ToUnixTimeSeconds():deadline==2?now.ToUnixTimeSeconds()+86400:deadline==4?0:now.ToUnixTimeSeconds()-1;
                state["adventure_item_expiry"]![item[0].ToString(CultureInfo.InvariantCulture)]=deadline==5?new JsonArray(item[1],"damaged"):new JsonArray(deadline==3?item[1]+1:item[1],until);
            }
            RemainingCase(cases,$"remaining-mixed-expiry-{deadline}-{mode}",state,mode);
        }
        string[] keys=["9"," +9 ","0009","-1","not-a-slot","131072","2147483648"];
        string[] records=["[]","null","\"damaged\"","[null]","[\"bad\",1]","[710.0,1]","[710]","[710,0,3]","{\"Item\":710}","[710,\"damaged\"]","[711,1]"];
        foreach(string key in keys)foreach(string record in records)for(int mode=0;mode<5;mode++){
            var state=new JsonObject{["inventory"]=new JsonArray(new JsonArray(65,10302653,3),new JsonArray(9,710,7)),["raid_ticket_inventory_week"]="unrelated",["adventure_item_expiry"]=new JsonObject{[key]=JsonNode.Parse(record)}};
            RemainingCase(cases,$"remaining-record-{key}-{record}-{mode}",state,mode);
        }
        foreach(string raw in new[]{"null","[]","\"damaged\"","true","{}","{\"inventory\":null}","{\"inventory\":\"bad\"}","{\"inventory\":[null]}","{\"inventory\":[[9,710]]}"})RemainingCase(cases,$"remaining-damaged-root-{raw}",JsonNode.Parse(raw),3);
        foreach(string expiry in new[]{"null","[]","\"damaged\"","true","{}"})for(int mode=0;mode<5;mode++){
            var state=new JsonObject{["inventory"]=new JsonArray(new JsonArray(65,10302653,3),new JsonArray(9,710,7)),["adventure_item_expiry"]=JsonNode.Parse(expiry)};
            RemainingCase(cases,$"remaining-damaged-map-{expiry}-{mode}",state,mode);
        }
        foreach(var profession in new[]{(1,2600482L),(2,2600463L),(4,2600474L)}){
            var state=new JsonObject{["inventory"]=new JsonArray(new JsonArray(65,profession.Item2,1),new JsonArray(66,profession.Item2,2),new JsonArray(9,710,7)),["expert_job"]=new JsonObject{["id"]=profession.Item1,["lesson_tool_slot"]=65}};
            for(int mode=0;mode<5;mode++)RemainingCase(cases,$"remaining-lesson-{profession.Item1}-{mode}",state,mode);
            RemainingCase(cases,$"remaining-lesson-retag-{profession.Item1}",state,0,[(66,profession.Item2,1),(9,710,7)]);
        }
        foreach(bool sameItem in new[]{true,false}){
            var duplicate=new JsonObject{["inventory"]=new JsonArray(new JsonArray(9,710,3),new JsonArray(9,sameItem?710:711,7),new JsonArray(65,490016162,2)),["pc_room_inventory_day"]="unrelated"};
            RemainingCase(cases,$"remaining-untouched-duplicate-{sameItem}",duplicate,0,[(9,710,3),(9,sameItem?710:711,7)]);
            RemainingCase(cases,$"remaining-reduced-duplicate-{sameItem}",duplicate,0,[(9,710,2),(9,sameItem?710:711,4)]);
            RemainingCase(cases,$"remaining-one-duplicate-{sameItem}",duplicate,0,[(9,sameItem?710:711,6)]);
            RemainingCase(cases,$"remaining-reject-duplicate-increase-{sameItem}",duplicate,0,[(9,710,4),(9,sameItem?710:711,7)],false);
            RemainingCase(cases,$"remaining-reject-duplicate-occurrence-{sameItem}",duplicate,0,[(9,710,3),(9,sameItem?710:711,7),(9,710,1)],false);
        }
        var original=new JsonObject{["inventory"]=new JsonArray(new JsonArray(9,710,7),new JsonArray(65,10302653,3)),["adventure_item_expiry"]=new JsonObject{["65"]=new JsonArray(10302653,now.ToUnixTimeSeconds()+86400)}};
        RemainingCase(cases,"remaining-reject-addition",original,0,[(9,710,7),(65,10302653,3),(66,10302653,1)],false);
        RemainingCase(cases,"remaining-reject-move",original,0,[(9,710,7),(66,10302653,3)],false);
        RemainingCase(cases,"remaining-reject-replacement",original,0,[(9,710,7),(65,10302654,3)],false);
        RemainingCase(cases,"remaining-reject-increase",original,0,[(9,710,8),(65,10302653,3)],false);
        RemainingCase(cases,"remaining-reject-zero",original,0,[(9,710,0)],false);
        RemainingCase(cases,"remaining-reject-negative",original,0,[(9,710,-1)],false);
        RemainingCase(cases,"remaining-reject-duplicate",original,0,[(9,710,3),(9,710,4)],false);
        var expired=JsonNode.Parse(original.ToJsonString())!.AsObject();expired["adventure_item_expiry"]!["65"]=new JsonArray(10302653,1);
        RemainingCase(cases,"remaining-reject-expired-replacement",expired,0,[(65,10302653,1)],false);
        expired["inventory"]=new JsonArray(new JsonArray(65,490024545,3));expired["adventure_item_expiry"]!["65"]=new JsonArray(490024545,1);
        RemainingCase(cases,"remaining-reject-expired-shared-stone",expired,0,[(65,490024545,1)],false);
        return cases;
    }
    internal static object Read(){
        var items=Items();var itemRules=items.Select(item=>new{Item=item,Mask=Kind(item),VoucherDays=CharStore.VoucherDays(item)}).ToArray();
        var calendarCases=new List<object>();
        foreach(var date in new[]{(1970,1,1),(1900,2,28),(1900,3,1),(2000,2,29),(2000,3,1),(2026,12,24),(2026,12,26),(2026,12,28),(2027,1,1),(2100,3,1),(2400,3,1)})
            foreach(int second in new[]{-1,0,1}){
                var at=new DateTimeOffset(date.Item1,date.Item2,date.Item3,6,0,0,TimeSpan.FromHours(8)).AddSeconds(second);
                calendarCases.Add(new{Now=at.ToUnixTimeSeconds(),Calendar=Calendar(at)});
            }
        var now=DateTimeOffset.UtcNow;
        var stamps=new List<JsonNode?>{null,JsonValue.Create(""),JsonValue.Create("0"),JsonValue.Create("00000000"),JsonValue.Create("000000"),JsonValue.Create("0000汉abc"),JsonValue.Create("000汉ab"),
            JsonValue.Create("19000229"),JsonValue.Create("20000229"),JsonValue.Create("20000301"),JsonValue.Create("20260229"),JsonValue.Create("20260431"),JsonValue.Create("00010101"),
            JsonValue.Create("99991231"),JsonValue.Create("99999999"),JsonValue.Create(" 20000101"),JsonValue.Create("20000101 "),JsonValue.Create("２００００１０１"),JsonValue.Create(20000101),JsonValue.Create(true),new JsonObject(),new JsonArray(),
            JsonValue.Create(CharStore.FatigueDay(now)),JsonValue.Create(CharStore.FatigueDay(now.AddDays(-40))),JsonValue.Create(CharStore.FatigueDay(now.AddDays(40))),
            JsonValue.Create(CharStore.DungeonCountsWeek(now)),JsonValue.Create(CharStore.DungeonCountsWeek(now.AddDays(-14))),JsonValue.Create(CharStore.RaidTicketWeek(now.AddDays(-14))),
            JsonValue.Create(Date("ShopWeek",now.AddDays(-14))),JsonValue.Create(Date("CashShopMonth",now)),JsonValue.Create(Date("CashShopMonth",now.AddMonths(-2))),JsonValue.Create(Date("CashShopMonth",now.AddMonths(2)))};
        var visibilityCases=new List<object>();
        (long Item,string Bag,string Cargo)[] families=[
            (490020105,"spirit_stone_inventory_week","spirit_stone_cargo_week"),
            (10316036,"raid_ticket_inventory_week","raid_ticket_cargo_week"),
            (490706432,"pc_room_inventory_day","pc_room_cargo_day"),
            (10318088,"special_item_inventory_week","special_item_cargo_week"),
            (490710156,"monday_shop_inventory_week","monday_shop_cargo_week"),
            (490710134,"cash_item_inventory_month","cash_item_cargo_month")
        ];
        foreach(var family in families){
            for(int index=-1;index<stamps.Count;index++)foreach(bool cargo in new[]{false,true}){
                var state=new JsonObject{["inventory"]=new JsonArray(new JsonArray(65,family.Item,1)),["personal_cargo_items"]=new JsonArray(new JsonArray(0,family.Item,1))};
                if(index>=0)state[cargo?family.Cargo:family.Bag]=stamps[index]?.DeepClone();
                visibilityCases.Add(Visibility(state,family.Item,cargo,$"period-{family.Item}-{index}-{cargo}"));
                if(index>=0&&index<8){
                    var opposite=JsonNode.Parse(state.ToJsonString())!.AsObject();opposite.Remove(cargo?family.Cargo:family.Bag);opposite[cargo?family.Bag:family.Cargo]=stamps[index]?.DeepClone();
                    visibilityCases.Add(Visibility(opposite,family.Item,cargo,$"other-container-{family.Item}-{index}-{cargo}"));
                }
            }
        }
        const long expiryNow=1798300000;
        var expiryCases=new List<object>();
        foreach(long item in new[]{10302653L,490024545L,490022159L,10149044L,490019649L,710L})foreach(bool cargo in new[]{false,true})foreach(int slot in new[]{0,65,int.MaxValue}){
            int key=cargo?unchecked(slot+131072):slot;
            JsonNode?[] entries=[null,new JsonArray(item,expiryNow-1),new JsonArray(item,expiryNow),new JsonArray(item,expiryNow+1),new JsonArray(item,0),new JsonArray(item,-1),new JsonArray(item+1,expiryNow-1),
                new JsonArray(item,expiryNow-1,0),new JsonArray(item),new JsonObject(),JsonValue.Create("expired"),new JsonArray(item,"1"),JsonNode.Parse($"[{item},1798299999.0]"),JsonNode.Parse($"[{item}.0,{expiryNow-1}]")];
            for(int variant=-2;variant<entries.Length;variant++){
                var state=new JsonObject();if(variant>=-1)state["adventure_item_expiry"]=variant==-1?JsonValue.Create("damaged"):new JsonObject{[key.ToString(CultureInfo.InvariantCulture)]=entries[variant]?.DeepClone()};
                string json=state.ToJsonString();using var document=JsonDocument.Parse(json);var root=JsonNode.Parse(json)!.AsObject();
                var parameter=cargo?typeof(JsonObject):typeof(JsonElement);
                var method=typeof(CharStore).GetMethod("VoucherExpired",Static,null,[parameter,typeof(int),typeof(long),typeof(long)],null)!;
                object source=cargo?root:document.RootElement;
                bool expired=(bool)method.Invoke(null,[source,key,item,expiryNow])!;
                bool eligible=CharStore.VoucherDays(item)>0||Flag("SharedStone",item);
                expiryCases.Add(new{Name=$"expiry-{item}-{cargo}-{slot}-{variant}",State=JsonSerializer.SerializeToElement(state),Item=item,Slot=slot,Cargo=cargo,Now=expiryNow,Visible=!eligible||!expired});
            }
        }
        var authority=new List<object>();
        foreach(string field in new[]{"equipment_lock","inventory_locks","sort_lock","unsealed","durability","equipment_craft","change_ability","adventure_item_expiry"})
            foreach(string raw in new[]{"null","{}","[]","\"damaged\"","true","0","{\"363\":null}","{\" +363 \":null}","{\"000363\":null}","{\"-363\":null}","{\"9\":null}"}){
                var state=new JsonObject{["inventory"]=new JsonArray(),[field]=JsonNode.Parse(raw)};
                object?[] args=[new CharRow(0,"period-source",0,"审计",100,9,state.ToJsonString()),null,null];
                bool readable=(bool)typeof(CharStore).GetMethod("ReadFixedRows",Static)!.Invoke(null,args)!;
                authority.Add(new{State=state,Readable=readable,Reason=args[2]});
            }
        var remainingWrites=RemainingWrites();var revivalWrites=RevivalWrites();
        Console.WriteLine($"CSHARP_CARGO_PERIOD_SOURCE_PASS rules={itemRules.Length} calendars={calendarCases.Count} visibility={visibilityCases.Count} expiry={expiryCases.Count} authority={authority.Count} remaining-writes={remainingWrites.Count} families=complete json=element,node boundary=CN06");
        return new{Schema=1,SourceCommit="68d38fbd5e2a26e6cbef6a500325a27299ddac1f",ItemRules=itemRules,CalendarCases=calendarCases,VisibilityCases=visibilityCases,ExpiryCases=expiryCases,AuthorityCases=authority,RemainingWrites=remainingWrites,RevivalWrites=revivalWrites};
    }
}
