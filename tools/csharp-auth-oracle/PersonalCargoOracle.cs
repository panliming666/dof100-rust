using System.Reflection;
using System.Text.Json;
using System.Text.Json.Nodes;
using FreshRoot;

internal static class NativePersonalCargoOracle
{
    internal const int Count=16;
    private const BindingFlags Static=BindingFlags.Static|BindingFlags.Public|BindingFlags.NonPublic;
    private static string Stamp(string method,DateTimeOffset at)=>(string)typeof(CharStore).GetMethod(method,Static,null,[typeof(DateTimeOffset)],null)!.Invoke(null,[at])!;
    private static void Dates(JsonObject state,DateTimeOffset at){
        foreach(var (key,method) in new[]{("spirit_stone_cargo_week","DungeonCountsWeek"),("raid_ticket_cargo_week","RaidTicketWeek"),("pc_room_cargo_day","FatigueDay"),("special_item_cargo_week","DungeonCountsWeek"),("monday_shop_cargo_week","ShopWeek"),("cash_item_cargo_month","CashShopMonth")})state[key]=Stamp(method,at);
    }
    internal static CharRow Row(CharRow prototype,int variant){
        var row=NativeAppearanceOracle.Row(prototype,0);var state=JsonNode.Parse(row.StateJson)!.AsObject();
        foreach(string key in new[]{"personal_cargo_items","spirit_stone_cargo_week","raid_ticket_cargo_week","pc_room_cargo_day","special_item_cargo_week","monday_shop_cargo_week","cash_item_cargo_month","adventure_item_expiry"})state.Remove(key);
        state["personal_cargo_expansion_stage"]=0;
        long now=DateTimeOffset.UtcNow.ToUnixTimeSeconds();
        if(variant==0)return row with{StateJson=state.ToJsonString()};
        state["personal_cargo_items"]=JsonSerializer.SerializeToNode(new long[][]{[7,710,17],[0,101011020,1],[3,1065,5]});
        if(variant==1)state["personal_cargo_expansion_stage"]=1;
        if(variant==2){state["personal_cargo_expansion_stage"]=16;state["personal_cargo_items"]=JsonSerializer.SerializeToNode(Enumerable.Range(0,264).Reverse().Select(slot=>new long[]{slot,710,slot+1}).ToArray());}
        if(variant==3)state["personal_cargo_expansion_stage"]=-100;
        if(variant==4){state["personal_cargo_expansion_stage"]="legacy";state["personal_cargo_items"]="legacy";}
        if(variant==5){state["personal_cargo_expansion_stage"]=999;state["personal_cargo_items"]=JsonSerializer.SerializeToNode(new long[][]{[65536,710,0],[-2,-2,-5],[4096,4294967296L+101011020,long.MaxValue],[7,710,1],[7,710,2]});}
        if(variant is 6 or 7){state["unsealed"]=new JsonObject{["0"]=new JsonObject{["count"]=1,["ids"]=new JsonArray(99),["w1"]=new JsonArray(98),["w2"]=new JsonArray(97)},["131072"]=new JsonObject{["count"]=3,["ids"]=new JsonArray(-1,256,3),["w1"]=new JsonArray(255,1000,-256),["w2"]=new JsonArray(10,20,30)}};state["durability"]=new JsonObject{["0"]=0,["131072"]=variant==6?1:-1};}
        if(variant is 8 or 9){var craft=new CharStore.CraftState(variant==9?2:101011020,Type:3,Value:99,Upgrade:12,Quality:12345,Myth:"0102030405",Gems:"0011223344556677",Emblems:[1,20,300,4000],EnchantCard:2749454,EnchantStage:2,Forge:8,GrowthUntil:now-10,PurifiedSoul:true,Fusion:new(10316033,null,17,"preserved","0102000000"));state["equipment_craft"]=JsonSerializer.SerializeToNode(new Dictionary<int,CharStore.CraftState>{{131072,craft}});state["change_ability"]=JsonSerializer.SerializeToNode(new Dictionary<int,uint[]>{{131072,[101011020,0x03020104]}});}
        if(variant==10){
            state["personal_cargo_items"]=JsonSerializer.SerializeToNode(new long[][]{[0,101011020,1],[1,101011020,1],[2,101011020,1]});
            JsonObject Seal(int id)=>new(){["count"]=1,["ids"]=new JsonArray(id),["w1"]=new JsonArray(id+1),["w2"]=new JsonArray(id+2)};
            state["unsealed"]=new JsonObject{["131072"]=Seal(1),[" 131072 "]=Seal(4),["bad"]=Seal(7),["131073"]=new JsonObject{["count"]=2147483648L},["131074"]=Seal(10)};
            state["durability"]=new JsonObject{["131072"]=3,[" +131072 "]=5,["131073"]=2147483648L,["131074"]=0};
        }
        if(variant==11){state["personal_cargo_items"]=JsonSerializer.SerializeToNode(new long[][]{[0,101011020,1],[1,101011020,1],[2,101011020,1]});state["unsealed"]=new JsonObject{["131072"]=new JsonObject{["count"]=1,["ids"]=new JsonArray("text"),["w1"]=new JsonArray(1),["w2"]=new JsonArray(2)},["131073"]=new JsonObject{["count"]=1,["ids"]=new JsonArray(3,4),["w1"]=new JsonArray(5),["w2"]=new JsonArray(6)},["131074"]=new JsonObject{["count"]=1,["ids"]=new JsonArray(7),["w1"]=new JsonArray(8),["w2"]=new JsonArray(9)}};state["durability"]=new JsonObject{["131072"]=-5,["131073"]=int.MaxValue,["131074"]=0};}
        if(variant>=12){
            state["personal_cargo_expansion_stage"]=16;state["personal_cargo_items"]=JsonSerializer.SerializeToNode(new long[][]{[0,490020105,5],[1,10316036,2],[2,490706432,3],[3,10318088,4],[4,490710156,5],[5,490710134,6],[6,10302653,1],[7,490024545,7],[8,710,8]});
            var at=DateTimeOffset.UtcNow;if(variant==13)Dates(state,at);if(variant==14)Dates(state,at.AddDays(-70));if(variant==15)Dates(state,at.AddDays(70));
            state["adventure_item_expiry"]=new JsonObject{["131078"]=new JsonArray(variant==15?2:10302653,now-10),["131079"]=new JsonArray(490024545,variant==15?now+3600:now-10)};
        }
        return row with{StateJson=state.ToJsonString()};
    }
    internal static object Read(CharRow prototype){
        var cases=new List<object>();
        for(int variant=0;variant<Count;variant++){
            var row=Row(prototype,variant);long now=DateTimeOffset.UtcNow.ToUnixTimeSeconds();
            cases.Add(new{Name=$"personal-cargo-{variant}",Variant=variant,Now=now,Row=row,Capacity=CharStore.GetCargoCapacity(row),Rows=CharStore.GetPersonalCargo(row).Select(i=>new long[]{i.Slot,i.ItemId,i.Count}).ToArray(),Body=Packets.PersonalCargo13(row)});
        }
        var capacities=new List<object>();
        var values=new List<JsonNode?>{null,JsonValue.Create(false),JsonValue.Create("16"),new JsonArray(),new JsonObject(),JsonNode.Parse("1.0"),JsonValue.Create(int.MinValue),JsonValue.Create(-1)};
        values.AddRange(Enumerable.Range(0,18).Select(n=>JsonValue.Create(n)));values.Add(JsonValue.Create(int.MaxValue));values.Add(JsonValue.Create(2147483648L));
        foreach(var value in values){var state=new JsonObject{["personal_cargo_expansion_stage"]=value?.DeepClone()};var row=prototype with{StateJson=state.ToJsonString()};capacities.Add(new{State=state,Capacity=CharStore.GetCargoCapacity(row)});}
        var cores=new List<object>();
        foreach(var (slot,item,count) in new (int,long,long)[]{(-1,-1,-1),(0,101011020,1),(65535,101011020,1),(65536,101011020,1),(int.MaxValue,710,long.MaxValue),(int.MinValue,710,0),(3,4294967296L+101011020,4294967296L),(4,uint.MaxValue,uint.MaxValue)}){
            var state=new JsonObject{["personal_cargo_items"]=JsonSerializer.SerializeToNode(new long[][]{[slot,item,count]})};var row=prototype with{StateJson=state.ToJsonString()};var body=Packets.PersonalCargo13(row);cores.Add(new{State=state,Slot=slot,Item=item,Count=count,Core=body.AsSpan(5,153).ToArray()});
        }
        var errors=new List<object>();
        foreach(string invalid in new[]{"[[0,710]]","[[0,710,\"bad\"]]","[[\"bad\",710,1]]"}){var state=new JsonObject{["personal_cargo_items"]=JsonNode.Parse(invalid)};var row=prototype with{StateJson=state.ToJsonString()};try{_ = CharStore.GetPersonalCargo(row);throw new InvalidOperationException("Expected original cargo parse failure");}catch(Exception e)when(e.Message!="Expected original cargo parse failure"){errors.Add(new{State=state,Error=e.GetType().Name});}}
        Console.WriteLine($"CSHARP_PERSONAL_CARGO_SOURCE_PASS profiles={cases.Count} capacities={capacities.Count} cores={cores.Count} errors={errors.Count} rows=original attributes=canonical periods=original growth=preserved");
        return new{Cases=cases,CapacityCases=capacities,CoreCases=cores,ErrorCases=errors};
    }
}
