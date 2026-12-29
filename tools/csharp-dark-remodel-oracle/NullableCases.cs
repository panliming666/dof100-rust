using FreshRoot;
using System.Reflection;
using System.Security.Cryptography;
using System.Text.Json;
using System.Text.Json.Nodes;

internal static class NullableCases
{
    internal static void Run(string input,string output)
    {
        var source=JsonNode.Parse(File.ReadAllBytes(input))!;
        const string pin="fd72e69992bcdf9cf46257469944832420df8a28";
        string assembly=Convert.ToHexString(SHA256.HashData(File.ReadAllBytes(typeof(CharStore).Assembly.Location))).ToLowerInvariant();
        if(source["SourceCommit"]!.GetValue<string>()!=pin || source["AssemblySha256"]!.GetValue<string>()!=assembly)
            throw new InvalidDataException("Original source and reference input must match");
        var first=source["Cases"]![0]!;
        var original=first["Before"]!.Deserialize<CharRow>()!;
        byte[] body=Convert.FromBase64String(first["Body"]!.GetValue<string>());
        long item=first["Plan"]!["Rewards"]![0]!["Item"]!.GetValue<long>();
        var apply=typeof(CharStore).GetMethod("ApplyDarkProduct",BindingFlags.Static|BindingFlags.NonPublic)!;
        var cases=new List<object>();
        foreach(string name in new[]{"null-myth","null-gems","null-both","null-record"})
        {
            var root=JsonNode.Parse(original.StateJson)!.AsObject();
            root["inventory"]!.AsArray().Add(new JsonArray(20,item,1));
            var craft=new JsonObject{["Item"]=item};
            if(name is "null-myth" or "null-both")craft["Myth"]=null;
            if(name is "null-gems" or "null-both")craft["Gems"]=null;
            root["equipment_craft"]=new JsonObject{["20"]=name=="null-record"?null:craft};
            var row=original with{StateJson=root.ToJsonString()};
            var plan=GiftCatalog.Build(row,body,44,source["Now"]!.GetValue<long>(),0);
            string preview=CharStore.PreviewGift(row,plan).StateJson;
            string received=CharStore.WriteReceivedItems(row,preview,plan.Inventory)??throw new InvalidDataException("Original receiving");
            string next=(string?)apply.Invoke(null,[row,plan,received])??throw new InvalidDataException("Original remodel");
            var old=JsonNode.Parse(next)!["equipment_craft"]!["20"];
            if(name=="null-record" ? old!=null : old==null || old["Item"]!.GetValue<long>()!=item)
                throw new InvalidDataException("Original existing craft retention");
            cases.Add(new{Name=name,Before=row,Body=body,Received=received,After=next,Old=old,
                Inventory=plan.Inventory.Select(i=>new long[]{i.Slot,i.ItemId,i.Count}).ToArray(),Rewards=plan.Rewards});
        }
        File.WriteAllBytes(output,JsonSerializer.SerializeToUtf8Bytes(new{Schema=1,SourceCommit=pin,AssemblySha256=assembly,Cases=cases,Host=false}));
        Console.WriteLine($"CSHARP_FD72_DARK_REMODEL_NULLABLE_PASS cases={cases.Count} host=false no-mysql=true");
    }
}
