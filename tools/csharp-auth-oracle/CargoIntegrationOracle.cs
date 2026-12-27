using System.Reflection;
using System.Text.Json;
using System.Text.Json.Nodes;
using FreshRoot;

// Real town-entry fixtures for the shared period resolver, including old saves.
internal static class NativeCargoIntegrationOracle
{
    internal const int BagCount=8;
    internal static CharRow WithRepair(CharRow row){
        var repair=JsonNode.Parse(NativeAppearanceOracle.Row(row,6).StateJson)!.AsObject();var state=JsonNode.Parse(row.StateJson)!.AsObject();
        foreach(string key in new[]{"equipment","avatar_inventory","worn_avatars"}){if(repair[key]==null)state.Remove(key);else state[key]=repair[key]!.DeepClone();}
        return row with{StateJson=state.ToJsonString()};
    }
    private static string Stamp(string method,DateTimeOffset at)=>(string)typeof(CharStore).GetMethod(method,BindingFlags.Static|BindingFlags.Public|BindingFlags.NonPublic,null,[typeof(DateTimeOffset)],null)!.Invoke(null,[at])!;
    internal static CharRow BagRow(CharRow prototype,int variant){
        var row=NativeAppearanceOracle.Row(prototype,0);var state=JsonNode.Parse(row.StateJson)!.AsObject();var now=DateTimeOffset.UtcNow;long unix=now.ToUnixTimeSeconds();
        long[] items=[490020105,10316036,490706432,10318088,490710156,490710134,10302653,490024545,10149044,490019639,710];
        state["inventory"]=JsonSerializer.SerializeToNode(items.Select((item,index)=>new long[]{65+index,item,index+1}).Append([177,1065,5]).ToArray());
        string[] fields=["spirit_stone_inventory_week","raid_ticket_inventory_week","pc_room_inventory_day","special_item_inventory_week","monday_shop_inventory_week","cash_item_inventory_month"];
        string[] methods=["DungeonCountsWeek","RaidTicketWeek","FatigueDay","DungeonCountsWeek","ShopWeek","CashShopMonth"];
        if(variant==0)state["adventure_item_expiry"]=new JsonArray("legacy damaged receipt");
        if(variant!=0){
            var at=variant is 1 or 7?now.AddMonths(-3):variant==3?now.AddMonths(3):now;
            for(int i=0;i<fields.Length;i++)state[fields[i]]=variant==4?(i==5?"000000":"00000000"):variant==5?(i==5?"200101":"20010101"):Stamp(methods[i],at);
        }
        if(variant is 6 or 7){
            state["adventure_item_expiry"]=new JsonObject{
                ["71"]=new JsonArray(10302653,variant==7?unix+86400:unix-1),
                ["72"]=new JsonArray(490024545,unix),
                ["73"]=new JsonArray(1,unix-100),
                ["74"]=new JsonArray(490019639,0),
                ["75"]=new JsonArray(710,unix-100)
            };
        }
        return row with{StateJson=state.ToJsonString()};
    }
}
