using System.Globalization;
using System.Security.Cryptography;
using System.Text;
using System.Text.Json;

// Only hashes the full changed state subtrees of a real before/after pair
// already validated by the original normal source fixture. No account,
// session, source row or raw state is written or reported.
internal static class Natural20PastDelta
{
    private static void Frame(BinaryWriter output,string text)
    {
        byte[] bytes=Encoding.UTF8.GetBytes(text);
        output.Write((uint)bytes.Length);
        output.Write(bytes);
    }

    private static void Value(BinaryWriter output,JsonElement value)
    {
        switch(value.ValueKind)
        {
            case JsonValueKind.Null: output.Write((byte)0); break;
            case JsonValueKind.False: output.Write((byte)1); break;
            case JsonValueKind.True: output.Write((byte)2); break;
            case JsonValueKind.Number:
                output.Write((byte)3);
                string number=value.TryGetInt64(out long signed)
                    ? signed.ToString(CultureInfo.InvariantCulture)
                    : value.TryGetUInt64(out ulong unsigned)
                    ? unsigned.ToString(CultureInfo.InvariantCulture)
                    : throw new InvalidDataException("source changed integer required");
                Frame(output,number);
                break;
            case JsonValueKind.String:
                output.Write((byte)4);
                Frame(output,value.GetString()!);
                break;
            case JsonValueKind.Array:
                output.Write((byte)5);
                output.Write((uint)value.GetArrayLength());
                foreach(var item in value.EnumerateArray()) Value(output,item);
                break;
            case JsonValueKind.Object:
                output.Write((byte)6);
                var keys=Fields(value);
                output.Write((uint)keys.Count);
                foreach(var entry in keys){
                    Frame(output,entry.Key);
                    Value(output,entry.Value);
                }
                break;
            default: throw new InvalidDataException("unknown source delta value");
        }
    }

    private static SortedDictionary<string,JsonElement> Fields(JsonElement root)
    {
        var fields=new SortedDictionary<string,JsonElement>(StringComparer.Ordinal);
        foreach(var field in root.EnumerateObject())fields.Add(field.Name,field.Value);
        return fields;
    }

    private static void Optional(BinaryWriter output,Dictionary<string,JsonElement> fields,string key)
    {
        if(fields.TryGetValue(key,out var value)){
            output.Write((byte)1);
            Value(output,value);
        }else output.Write((byte)0);
    }

    internal static string Observe(string beforeRaw,string afterRaw)
    {
        using var b=JsonDocument.Parse(beforeRaw);
        using var a=JsonDocument.Parse(afterRaw);
        var before=Fields(b.RootElement).ToDictionary(x=>x.Key,x=>x.Value,StringComparer.Ordinal);
        var after=Fields(a.RootElement).ToDictionary(x=>x.Key,x=>x.Value,StringComparer.Ordinal);
        var changed=before.Keys.Concat(after.Keys).Distinct(StringComparer.Ordinal)
            .Where(k=>!before.TryGetValue(k,out var previous)||!after.TryGetValue(k,out var next)
                || !JsonElement.DeepEquals(previous,next))
            .OrderBy(k=>k,StringComparer.Ordinal).ToArray();
        if(changed.Length==0)throw new InvalidDataException("source delta empty");
        using var bytes=new MemoryStream();
        using(var output=new BinaryWriter(bytes,Encoding.UTF8,true)){
            output.Write(Encoding.UTF8.GetBytes("CN100_PAST_DELTA_V1\0"));
            output.Write((uint)changed.Length);
            foreach(string key in changed){
                Frame(output,key);
                Optional(output,before,key);
                Optional(output,after,key);
            }
            output.Flush();
        }
        return Convert.ToHexString(SHA256.HashData(bytes.ToArray())).ToLowerInvariant();
    }
}
