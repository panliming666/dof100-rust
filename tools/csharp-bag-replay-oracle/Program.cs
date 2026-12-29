using System.Reflection;
using System.Security.Cryptography;
using System.Text;
using System.Text.Json;
using FreshRoot;

Encoding.RegisterProvider(CodePagesEncodingProvider.Instance);
const string pin="fd72e69992bcdf9cf46257469944832420df8a28";
if(args.Length!=1 || Environment.Version.Major!=10 || Environment.GetEnvironmentVariable("SOURCE_COMMIT")!=pin)
    throw new InvalidDataException("Explicit fd72 pure replay on .NET10 required");
string output=Path.GetFullPath(args[0]);Directory.CreateDirectory(Path.GetDirectoryName(output)!);
var game=new GameServer(new AppConfig(),null!,new FileLog(Path.Combine(Path.GetDirectoryName(output)!,"replay-log")));
var method=typeof(GameServer).GetMethod("ReplayBagProtectionAsync",BindingFlags.Instance|BindingFlags.NonPublic)!;
string[] keys=["9","09","+9"," 9 ","\t9\r\n","9\0","9 \0","9\0\0","\t+009 \0","9\0 ","9\0x","9\0  ","9\u00a0","９","-9","-0","","361","65536","360","3","2","\u20039","\0 9"];
var cases=new List<object>();
async Task Case(string name,string raw,bool? parsed=null,ushort? number=null)
{
    using var stream=new MemoryStream();var s=new GameSession{Selected=new CharRow(1,"pure-replay",0,"PureReplay",1,0,raw),Stream=stream};
    string? error=null;
    try{await(Task)method.Invoke(game,[stream,s])!;}catch(Exception failure){error=failure.GetBaseException().GetType().Name;}
    using var input=new MemoryStream(stream.ToArray());var frames=new List<byte[]>();
    while(input.Position<input.Length)frames.Add(await Wire.ReadServerFrameAsync(input,CancellationToken.None));
    cases.Add(new{Name=name,Raw=raw,Parsed=parsed,Number=number,Frames=frames,Error=error});
}
for(int index=0;index<keys.Length;index++)
{
    bool accepted=ushort.TryParse(keys[index],out ushort value);
    await Case("key-"+index,JsonSerializer.Serialize(new Dictionary<string,object?>{["equipment_lock"]=new Dictionary<string,object?>{[keys[index]]=null}}),accepted,value);
}
await Case("ordered-alias-values","{\"sort_lock\":{\"7\":null,\"6\":false},\"equipment_lock\":{\"10\":false,\"09\":null,\"9\":{},\"+10\":[]}}");
await Case("later-duplicate","{\"equipment_lock\":{\"9\":0},\"sort_lock\":{\"10\":0,\"10\":1}}");
await Case("first-duplicate","{\"equipment_lock\":{\"9\":0,\"9\":1},\"sort_lock\":{\"10\":0}}");
await Case("root-duplicate","{\"equipment_lock\":{\"9\":0},\"sort_lock\":{},\"sort_lock\":{}}");
await Case("absent-literal-malformed","[invalid]");
await Case("escaped-no-literal","{\"equipment\\u005flock\":{\"9\":0}}");
if(cases.Count!=30)throw new InvalidDataException("Pure case accounting");
string assembly=typeof(GameServer).Assembly.Location;
File.WriteAllBytes(output,JsonSerializer.SerializeToUtf8Bytes(new{SourceCommit=pin,Framework=Environment.Version.ToString(),AssemblySha256=Convert.ToHexString(SHA256.HashData(File.ReadAllBytes(assembly))).ToLowerInvariant(),Cases=cases}));
Console.WriteLine("CSHARP_FD72_BAG_REPLAY_PURE_PASS cases=30 number-keys=24 no-mysql=true");
