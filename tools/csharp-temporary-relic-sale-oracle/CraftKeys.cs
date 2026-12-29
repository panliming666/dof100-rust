using FreshRoot;
using System.Text.Json;

internal static class NativeRelicCraftKeys
{
    internal static void Read(string output)
    {
        const string pin="fd72e69992bcdf9cf46257469944832420df8a28";
        if(Environment.GetEnvironmentVariable("SOURCE_COMMIT")!=pin)throw new InvalidDataException("Pinned craft key source required");
        var cases=new List<object>();
        void Case(string name,string state){
            JsonElement? parsed=null;string? error=null;
            var row=new CharRow(1,"relic_key_component",0,"Keys",60,0,state);
            try{parsed=JsonSerializer.SerializeToElement(CharStore.GetCraftState(row));}catch(Exception failure){error=failure.GetType().Name;}
            cases.Add(new{Name=name,State=state,Parsed=parsed,Error=error});
        }
        foreach(string key in new[]{"9","+9","09","0009","-0","0","-1","2147483647","-2147483648"," 9","9 ","\t9","9\n","9\0","+ 9","９","2147483648","-2147483649",""})
            Case("key-"+cases.Count,JsonSerializer.Serialize(new Dictionary<string,object>{{"equipment_craft",new Dictionary<string,object?>{{key,new{Item=100050949L,GrowthUntil=2000000000L}}}}}));
        Case("missing","{}");Case("null-map","{\"equipment_craft\":null}");
        Case("null-record","{\"equipment_craft\":{\"9\":null}}");
        Case("alias-last-wins","{\"equipment_craft\":{\"9\":{\"Item\":100050949,\"GrowthUntil\":2000000000},\"+9\":{\"Item\":100060813,\"GrowthUntil\":2000000001}}}");
        Case("alias-reverse-last-wins","{\"equipment_craft\":{\"09\":{\"Item\":100060813},\"9\":{\"Item\":100050949}}}");
        Case("alias-null-last","{\"equipment_craft\":{\"9\":{\"Item\":100050949},\"+9\":null}}");
        Case("alias-null-first","{\"equipment_craft\":{\"9\":null,\"+9\":{\"Item\":100050949}}}");
        Case("escaped-key","{\"equipment_craft\":{\"\\u0039\":{\"Item\":100050949}}}");
        File.WriteAllBytes(output,JsonSerializer.SerializeToUtf8Bytes(new{Schema=1,SourceCommit=pin,Cases=cases}));
        Console.WriteLine($"CSHARP_TEMPORARY_RELIC_CRAFT_KEYS_PASS cases={cases.Count} mysql=false tcp=false");
    }
}
