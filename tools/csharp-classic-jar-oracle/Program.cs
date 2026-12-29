using FreshRoot;
using System.Reflection;
using System.Security.Cryptography;
using System.Text.Json;
using System.Text.Json.Nodes;

const string pin="fd72e69992bcdf9cf46257469944832420df8a28";
if(args.Length==2&&args[0]=="--batch-read"&&Environment.Version.Major==10&&Environment.GetEnvironmentVariable("SOURCE_COMMIT")==pin)
{
    var batch=typeof(GameServer).GetNestedType("ClassicBatch",BindingFlags.NonPublic)!;
    string[] inputs=["null","{}","[]","0","{\"Character\":-1,\"Revision\":-2,\"Draws\":null,\"MailIds\":null,\"BagRewards\":-3}","{\"Character\":2147483648}","{\"Character\":null}","{\"Revision\":9223372036854775808}","{\"Revision\":null}","{\"MailIds\":[18446744073709551615]}","{\"MailIds\":[-1]}","{\"MailIds\":[null]}","{\"Draws\":[null]}","{\"Draws\":[{}]}","{\"Draws\":[{\"Grade\":null,\"Goods\":null,\"Item\":null}]}","{\"Draws\":[{\"Grade\":1}]}","{\"Draws\":[{\"Goods\":{\"Count\":2147483648}}]}","{\"Draws\":[{\"Goods\":{\"Item\":-9223372036854775808,\"Count\":-1,\"Weight\":-2,\"Flag\":-3}}]}","{\"Draws\":[{\"Goods\":{\"Item\":null}}]}","{\"Draws\":{}}","{\"MailIds\":{}}","{\"BagRewards\":2147483648}","{\"BagRewards\":null}","{\"ignored\":{\"x\":true}}"];
    var readCases=inputs.Select(raw=>{bool accepted=true;string? error=null;JsonElement? value=null;try{value=JsonSerializer.SerializeToElement(JsonSerializer.Deserialize(raw,batch),batch);}catch(Exception e){accepted=false;error=e.GetBaseException().GetType().Name;}return new{Raw=raw,Accepted=accepted,Error=error,Value=value};}).ToArray();
    File.WriteAllBytes(args[1],JsonSerializer.SerializeToUtf8Bytes(new{Schema=1,SourceCommit=pin,Cases=readCases}));
    Console.WriteLine($"CSHARP_FD72_CLASSIC_BATCH_READ_PASS cases={readCases.Length} no-mysql=true");return;
}
if(args.Length==2&&args[0]=="--names"&&Environment.Version.Major==10&&Environment.GetEnvironmentVariable("SOURCE_COMMIT")==pin)
{
    var name=typeof(GameServer).GetMethod("FestivalName",BindingFlags.Static|BindingFlags.NonPublic)!;
    var ids=FestivalRules.Goods.Concat(FestivalRules.Lucky.SelectMany(g=>g.Items)).Select(g=>g.Item).Distinct().ToArray();
    var names=ids.Select(item=>new{Item=item,Name=(string)name.Invoke(null,[item])!}).ToArray();
    int days=(int)typeof(GameServer).GetField("AuctionMailExpireDays",BindingFlags.Static|BindingFlags.NonPublic)!.GetRawConstantValue()!;
    File.WriteAllBytes(args[1],JsonSerializer.SerializeToUtf8Bytes(new{Schema=1,SourceCommit=pin,
        AssemblySha256=Convert.ToHexString(SHA256.HashData(File.ReadAllBytes(typeof(CharStore).Assembly.Location))).ToLowerInvariant(),MailExpireDays=days,Names=names}));
    Console.WriteLine($"CSHARP_FD72_CLASSIC_JAR_NAMES_PASS rewards={names.Length} mail-days={days} no-mysql=true");return;
}
if(args.Length==2&&args[0] is "--source" or "--publication" or "--legacy"&&Environment.Version.Major==10&&Environment.GetEnvironmentVariable("SOURCE_COMMIT")==pin)
{
    try{
        var source=await NativeClassicJarSourceOracle.Read(Path.GetDirectoryName(Path.GetFullPath(args[1]))!,args[0]=="--publication",args[0]=="--legacy");
        File.WriteAllBytes(args[1],JsonSerializer.SerializeToUtf8Bytes(new{Schema=1,SourceCommit=pin,RustCommit=Environment.GetEnvironmentVariable("RUST_COMMIT"),Classic=source}));
    }catch(Exception failure){
        Console.Error.WriteLine("Source stage: "+NativeClassicJarSourceOracle.Stage);
        Console.Error.WriteLine("Source exception type: "+failure.GetBaseException().GetType().Name);
        File.WriteAllText(Path.Combine(Path.GetDirectoryName(Path.GetFullPath(args[1]))!,"source-exception.log"),failure.ToString());Environment.ExitCode=1;
    }
    return;
}
if(args.Length!=2||args[0]!="--placement"||Environment.Version.Major!=10||Environment.GetEnvironmentVariable("SOURCE_COMMIT")!=pin)
    throw new InvalidDataException("Explicit original fd72 .NET10 placement input");
var stack=typeof(CharStore).GetMethod("StackCapacity",BindingFlags.Static|BindingFlags.NonPublic)!;
var items=FestivalRules.Goods.Concat(FestivalRules.Lucky.SelectMany(g=>g.Items)).Select(g=>g.Item).Distinct().ToArray();
if(items.Length!=53)throw new InvalidDataException("Original classic reward catalog");
var cases=new List<object>();
foreach(long item in items)
foreach(int stage in Enumerable.Range(0,4))
foreach(int variant in Enumerable.Range(0,12))
{
    long cap=Convert.ToInt64(stack.Invoke(null,[item]));var range=CharStore.CategoryRange(item);
    int start=range.Start,end=Math.Min(range.End,start+31+stage*8);int count=variant==11?checked((int)Math.Min(int.MaxValue,cap+1)):1;
    var bag=new JsonArray();var root=new JsonObject{["inventory_expansion_stage"]=stage,["other"]=new JsonObject{["preserved"]=true}};
    if(variant is 1 or 2 or 3 or 9)bag.Add(new JsonArray(start,item,variant==2?cap:cap-1));
    if(variant is 3)root["sort_lock"]=new JsonObject{[start.ToString()]=false};
    if(variant is 4)root["equipment_lock"]=new JsonObject{[start.ToString()]=null};
    if(variant is 5 or 6)for(int slot=start;slot<=end;slot++)bag.Add(new JsonArray(slot,8474,1));
    if(variant==6)for(int slot=3;slot<=8;slot++)bag.Add(new JsonArray(slot,8474,1));
    if(variant is 7 or 8){bag.Add(new JsonArray(250,8474,1));bag.Add(new JsonArray(250,8474,2));}
    if(variant==7)bag.Add(new JsonArray(start,item,1));
    if(variant is 9 or 10)root["durability"]=new JsonArray();
    root["inventory"]=bag;
    var before=new CharRow(1,"classic_owner",0,"Classic",1,0,root.ToJsonString());
    CharStore.AuctionEdit? after=null;string? error=null;
    try{after=CharStore.TryPlaceJarReward(new CharStore.AuctionEdit(before,before),item,count);}catch(Exception failure){error=failure.GetType().Name;}
    cases.Add(new{Item=item,Stage=stage,Variant=variant,Count=count,Before=before,After=after?.After,Error=error});
}
string assembly=typeof(CharStore).Assembly.Location;
var roll=typeof(GameServer).GetMethod("RollClassicJars",BindingFlags.Static|BindingFlags.NonPublic)!;
var samples=new List<object>();var distributions=new List<object>();
for(int sample=0;sample<32;sample++)
{
    int count=sample%2==0?1:10;
    var draws=JsonSerializer.SerializeToElement(roll.Invoke(null,[count]));
    if(draws.GetArrayLength()!=count)throw new InvalidDataException("Original classic roll count");
    samples.Add(new{Count=count,Draws=draws});
    for(int variant=0;variant<6;variant++)
    {
        var bag=new JsonArray();var root=new JsonObject{["other"]=new JsonObject{["preserved"]=true}};
        if(variant is 1 or 2)for(int slot=65;slot<=96;slot++)bag.Add(new JsonArray(slot,8474,1));
        if(variant==2){for(int slot=3;slot<=8;slot++)bag.Add(new JsonArray(slot,8474,1));for(int slot=121;slot<=152;slot++)bag.Add(new JsonArray(slot,8474,1));}
        if(variant==3){bag.Add(new JsonArray(250,8474,1));bag.Add(new JsonArray(250,8474,2));}
        if(variant==4){var locked=new JsonObject();foreach(int slot in Enumerable.Range(3,6).Concat(Enumerable.Range(65,32)).Concat(Enumerable.Range(121,32)))locked[slot.ToString()]=false;root["sort_lock"]=locked;}
        if(variant==5)root["unsealed"]=new JsonArray();
        root["inventory"]=bag;var before=new CharRow(1,"classic_owner",0,"Classic",1,0,root.ToJsonString());var after=before;
        var letters=new List<object>();int bagRewards=0;string? error=null;
        try
        {
            foreach(var draw in draws.EnumerateArray())foreach(string name in new[]{"Goods","Item"})
            {
                var gift=draw.GetProperty(name);long item=gift.GetProperty("Item").GetInt64();int quantity=gift.GetProperty("Count").GetInt32();
                if(CharStore.TryPlaceJarReward(new CharStore.AuctionEdit(after,after),item,quantity) is {} placed){after=placed.After;bagRewards++;}
                else letters.Add(new{Item=item,Count=quantity});
            }
        }catch(Exception failure){error=failure.GetType().Name;}
        distributions.Add(new{Sample=sample,Variant=variant,Draws=draws,Before=before,After=after,Letters=letters,BagRewards=bagRewards,Error=error});
    }
}
File.WriteAllBytes(args[1],JsonSerializer.SerializeToUtf8Bytes(new{Schema=1,SourceCommit=pin,
    AssemblySha256=Convert.ToHexString(SHA256.HashData(File.ReadAllBytes(assembly))).ToLowerInvariant(),Cases=cases,Samples=samples,Distributions=distributions}));
Console.WriteLine($"CSHARP_FD72_CLASSIC_JAR_PLACEMENT_PASS cases={cases.Count} rewards={items.Length} no-mysql=true");
Console.WriteLine($"CSHARP_FD72_CLASSIC_JAR_DISTRIBUTION_PASS cases={distributions.Count} samples={samples.Count} no-mysql=true");
