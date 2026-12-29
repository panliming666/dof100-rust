using FreshRoot;
using System.Reflection;
using System.Text.Json;
using System.Text.Json.Nodes;

internal static class PickupReceiptCases
{
    internal static void Read(string output)
    {
        const BindingFlags flags=BindingFlags.Static|BindingFlags.NonPublic;
        var lazy=typeof(DungeonRewards).GetField("WisdomPools",flags)!.GetValue(null)!;
        var pools=JsonSerializer.SerializeToElement(lazy.GetType().GetProperty("Value")!.GetValue(lazy));
        var r=typeof(DungeonRewards).GetField("WisdomRules",flags)!.GetValue(null)!;
        var rules=((JsonDocument)r.GetType().GetProperty("Value")!.GetValue(r)!).RootElement;
        var ids=pools.EnumerateObject().SelectMany(p=>p.Value.EnumerateArray()).Select(v=>v.GetProperty("Id").GetInt64())
            .Concat(rules.GetProperty("materials").EnumerateArray().Select(v=>v.GetProperty("itemId").GetInt64())).Distinct().Order().ToArray();
        var cases=new List<object>();
        foreach(long item in ids)
        foreach(string kind in EquipmentMetadata.Rarity(item)==7?new[]{"new","retained","duplicate","bad-count"}:new[]{"new","retained","duplicate"})
        {
            int slot=CharStore.CategoryRange(item).Start;
            var root=new JsonObject{
                ["note"]="中文+retained",["inventory"]=kind=="retained"?new JsonArray(new JsonArray(slot,item,1)):new JsonArray(),
                ["equipment_craft"]=new JsonObject{[slot.ToString()]=new JsonObject{["Item"]=item,["Myth"]="old-opaque",["extension"]="+保留"}},
                ["durability"]=new JsonObject{[slot.ToString()]=17},
                ["unsealed"]=new JsonObject{[slot.ToString()]="old-opaque"},
                ["change_ability"]=new JsonObject{[slot.ToString()]=new JsonObject{["Item"]=item,["Packed"]=123}},
                ["sort_lock"]=new JsonObject{["+009"]=false},["future_ledger"]=new JsonObject{["Version"]=17,["Alias"]="+原样"}
            };
            string input=root.ToJsonString();
            var row=new CharRow(1,"wisdom_receipt_fixture",0,"WisdomReceipt",96,0,input);
            var bag=new List<(int Slot,long ItemId,long Count)>{(slot,item,kind=="bad-count"?2:1)};
            if(kind=="duplicate")bag.Add((slot,item,1));
            long now=DateTimeOffset.UtcNow.ToUnixTimeSeconds();
            string? after=CharStore.WriteReceivedItems(row,input,bag);
            string? myth=kind=="new"&&EquipmentMetadata.Rarity(item)==7&&after!=null?JsonNode.Parse(after)!["equipment_craft"]![slot.ToString()]!["Myth"]!.GetValue<string>():null;
            if((after==null)!=(kind is "duplicate" or "bad-count")||kind=="new"&&EquipmentMetadata.Rarity(item)==7&&(myth==null||myth.Length!=10))throw new InvalidDataException("Original Wisdom receipt writer branch");
            byte[]? body14=null;
            if(kind=="new"&&after!=null){
                var returned=row with{StateJson=after};
                body14=Packets.UpdateItem14(slot,item,1,CharStore.GetUnsealed(returned),CharStore.GetDurability(returned));
                Packets.ApplyCraftAttributes(body14,3,slot,CharStore.GetCraftState(returned),CharStore.GetChangeAbility(returned));
            }
            cases.Add(new{Item=item,Kind=kind,Now=now,Row=row,Items=bag.Select(i=>new long[]{i.Slot,i.ItemId,i.Count}).ToArray(),After=after,ObservedMyth=myth,Body14=body14});
        }
        if(cases.Count!=773)throw new InvalidDataException("Original Wisdom receipt case matrix");
        File.WriteAllBytes(output,JsonSerializer.SerializeToUtf8Bytes(new{Schema=1,SourceCommit="fd72e69992bcdf9cf46257469944832420df8a28",Cases=cases}));
        Console.WriteLine("CSHARP_FD72_WISDOM_RECEIPT_PASS items=246 myth=35 cases=773 no-mysql=true");
    }
}
