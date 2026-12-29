using System.Collections;
using System.Reflection;
using System.Text.Json;
using System.Text.Json.Nodes;
using FreshRoot;

internal static class NativeC1AdventureAccountSchema
{
    internal static object Read(CharStore store,string owner)
    {
        const BindingFlags flags=BindingFlags.Instance|BindingFlags.NonPublic;
        var file=typeof(CharStore).GetField("_file",flags)!.GetValue(store)!;
        var accounts=(IDictionary)file.GetType().GetProperty("AdventureAccounts")!.GetValue(file)!;
        var type=accounts.GetType().GetGenericArguments()[1];
        var read=typeof(CharStore).GetMethod("AdventureData",flags)!;
        var cases=new List<object>();
        // Read the real typed c1 record without saving the surrounding world.
        foreach(var (name,input) in new (string,JsonObject?)[]{
            ("absent",null),
            ("legacy-missing-gauge",new JsonObject{["LoginDays"]=4}),
            ("existing-gauge",new JsonObject{["UniqueGauge"]=37,["LoginDays"]=4})})
        {
            string key=owner+"_schema";
            bool existed=accounts.Contains(key);var previous=accounts[key];
            try
            {
                accounts.Remove(key);
                if(input!=null)accounts[key]=JsonSerializer.Deserialize(input.ToJsonString(),type)!;
                long before=DateTimeOffset.UtcNow.ToUnixTimeSeconds();
                var normalized=JsonSerializer.SerializeToElement(read.Invoke(store,[key]),type);
                long now=DateTimeOffset.UtcNow.ToUnixTimeSeconds();
                if(normalized.GetProperty("UniqueGauge").GetInt32()!=(name=="existing-gauge"?37:0))
                    throw new InvalidOperationException("Original c1 AdventureAccount schema witness changed");
                cases.Add(new{Name=name,Input=input?.DeepClone(),Before=before,Now=now,Normalized=normalized});
            }
            finally
            {
                if(existed)accounts[key]=previous;else accounts.Remove(key);
            }
        }
        return new{SourceCommit="c1a8d2be81b08db83ca07f8595bc9188253f1f09",Cases=cases};
    }
}
