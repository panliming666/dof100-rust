using FreshRoot;
using System.Security.Cryptography;
using System.Text.Json;

const string pin="fd72e69992bcdf9cf46257469944832420df8a28";
if(args.Length!=1||Environment.Version.Major!=10||Environment.GetEnvironmentVariable("SOURCE_COMMIT")!=pin)
    throw new InvalidDataException("Explicit fd72 .NET10 pure tint reader required");
var cases=new List<object>();
void Case(string name,string raw)
{
    object? result=null;string? error=null;
    try{result=CharStore.AvatarTints(new CharRow(1,"pure-tint",0,"Tint",1,0,raw));}
    catch(Exception failure){error=failure.GetType().Name;}
    cases.Add(new{Name=name,Raw=raw,Result=result,Error=error});
}
string[] keys=["0","00","+0"," 0 ","\t0\r\n","0\0","0 \0","0\0\0","\t+000 \0","0\0 ","0\u00a0","\u20030","-0","-1","+1","01",
    "2147483647","2147483648","-2147483648","-2147483649","１２","00000000000000000000000000001","1e0","1.0","","  ","+ 1","--1","0x1"];
for(int index=0;index<keys.Length;index++)Case("key-"+index,JsonSerializer.Serialize(new Dictionary<string,object?>{
    ["avatar_dyes"]=new Dictionary<string,object?>{[keys[index]]=new{Item=1,Period=3,Started=123,Color=24}}}));
Case("ordered-alias","{\"avatar_dyes\":{\"01\":{\"Item\":1},\"1\":{\"Item\":2},\"-0\":null,\"0\":{\"Item\":3}}}");
Case("same-key","{\"avatar_dyes\":{\"1\":{\"Item\":1},\"1\":{\"Item\":2}}}");
Case("null","{\"avatar_dyes\":null}");Case("absent","{}");
Case("array","{\"avatar_dyes\":[]}");
Case("null-value","{\"avatar_dyes\":{\"1\":null}}");
Case("missing-values","{\"avatar_dyes\":{\"1\":{}}}");
Case("bad-color","{\"avatar_dyes\":{\"1\":{\"Color\":65536}}}");
Case("large-valid-color","{\"avatar_dyes\":{\"1\":{\"Color\":65535}}}");
Case("null-color","{\"avatar_dyes\":{\"1\":{\"Color\":null}}}");
if(cases.Count!=39)throw new InvalidDataException("Pure tint source count");
string assembly=typeof(CharStore).Assembly.Location;
File.WriteAllBytes(args[0],JsonSerializer.SerializeToUtf8Bytes(new{SourceCommit=pin,Framework=Environment.Version.ToString(),
    AssemblySha256=Convert.ToHexString(SHA256.HashData(File.ReadAllBytes(assembly))).ToLowerInvariant(),Cases=cases}));
Console.WriteLine("CSHARP_FD72_UNIQUE_TINT_PURE_PASS cases=39 keys=29 no-mysql=true");
