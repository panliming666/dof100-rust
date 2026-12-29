using FreshRoot;
using System.Reflection;
using System.Security.Cryptography;
using System.Text.Json;

const string pin="fd72e69992bcdf9cf46257469944832420df8a28";
if(args.Length==2&&args[0]=="--source")
{
    if(Environment.Version.Major!=10||Environment.GetEnvironmentVariable("SOURCE_COMMIT")!=pin)
        throw new InvalidDataException("Explicit fd72 .NET10 jar source required");
    try
    {
        var source=await NativeJarContractSourceOracle.Read(Path.GetDirectoryName(Path.GetFullPath(args[1]))!);
        File.WriteAllBytes(args[1],JsonSerializer.SerializeToUtf8Bytes(new{Schema=1,SourceCommit=pin,RustCommit=Environment.GetEnvironmentVariable("RUST_COMMIT"),Contract=source}));
    }
    catch(Exception failure)
    {
        Console.Error.WriteLine("Source stage: "+NativeJarContractSourceOracle.Stage);
        Console.Error.WriteLine("Source exception type: "+failure.GetBaseException().GetType().Name);
        File.WriteAllText(Path.Combine(Path.GetDirectoryName(Path.GetFullPath(args[1]))!,"source-exception.log"),failure.ToString());
        Environment.ExitCode=1;
    }
    return;
}
if(args.Length!=2||args[0]!="--metadata"||Environment.Version.Major!=10||Environment.GetEnvironmentVariable("SOURCE_COMMIT")!=pin)
    throw new InvalidDataException("Explicit fd72 .NET10 jar metadata required");
const BindingFlags statics=BindingFlags.Static|BindingFlags.NonPublic;
var stack=typeof(CharStore).GetMethod("StackCapacity",statics)!;
long[] contractIds=[31,44,2660409,10000388];
var contracts=contractIds.Select(item=>
{
    if(!CharStore.IsJarContract(item))throw new InvalidDataException("Original four jar contracts");
    var rule=PremiumContracts.Rules[item];var range=CharStore.CategoryRange(item);
    var positions=Enumerable.Range(0,4).Select(stage=>
    {
        var row=new CharRow(1,"pure-jar",0,"Jar",1,0,JsonSerializer.Serialize(new{inventory_expansion_stage=stage}));
        return new{Stage=stage,Slots=Enumerable.Range(-1,482).Where(slot=>CharStore.AllowedBagPosition(row,item,slot)).ToArray()};
    }).ToArray();
    var extension=new List<object>();const long now=1800000000;
    foreach(long previous in new long[]{-1,0,now-1,now,now+100,long.MaxValue})
    {
        long? result=null;string? error=null;
        try{result=PremiumContracts.Extend(new(){{rule.Type,previous}},[new GiftCatalog.Reward(item,1,"premium")],now)[rule.Type];}
        catch(Exception failure){error=failure.GetType().Name;}
        extension.Add(new{Previous=previous,Now=now,Result=result,Error=error});
    }
    return new{Item=item,rule.Type,rule.Seconds,range.Start,range.End,Stack=Convert.ToInt64(stack.Invoke(null,[item])),
        Single=CharStore.SeparateCopies(item),PetKnown=PetProgress.Known(item),Pet=PetProgress.Definition(checked((uint)item)),Positions=positions,Extension=extension};
}).ToArray();
var rewards=FestivalRules.Goods.Concat(FestivalRules.Lucky.SelectMany(grade=>grade.Items)).GroupBy(item=>item.Item).Select(group=>
{
    long item=group.Key;var range=CharStore.CategoryRange(item);
    var placements=Enumerable.Range(0,4).Select(stage=>
    {
        var row=new CharRow(1,"pure-jar",0,"Jar",1,0,JsonSerializer.Serialize(new{inventory=Array.Empty<int[]>(),inventory_expansion_stage=stage}));
        var placed=CharStore.TryPlaceJarReward(new CharStore.AuctionEdit(row,row),item,1);
        return new{Stage=stage,Allowed=placed!=null,Rows=placed==null?null:CharStore.GetInventory(placed.After).Select(x=>new{x.Slot,Item=x.ItemId,x.Count}).ToArray()};
    }).ToArray();
    return new{Item=item,range.Start,range.End,Stack=Convert.ToInt64(stack.Invoke(null,[item])),Single=CharStore.SeparateCopies(item),
        PetKnown=PetProgress.Known(item),JarContract=CharStore.IsJarContract(item),AvatarSlot=CharStore.AvatarWornSlot(item),
        Box=DanjinClassic.Box(item),GiftKnown=GiftCatalog.Contains(item),Placements=placements};
}).ToArray();
string assembly=typeof(CharStore).Assembly.Location;
var byteKeys=new[]{"22","022","+22"," 22 ","22\0","-0","0","255","256","２２"}.Select(key=>
{
    byte? value=null;string? error=null;
    try{value=JsonSerializer.Deserialize<Dictionary<byte,long>>(JsonSerializer.Serialize(new Dictionary<string,long>{{key,1}}))!.Keys.Single();}
    catch(Exception failure){error=failure.GetType().Name;}
    return new{Key=key,Value=value,Error=error};
}).ToArray();
File.WriteAllBytes(args[1],JsonSerializer.SerializeToUtf8Bytes(new{Schema=1,SourceCommit=pin,Framework=Environment.Version.ToString(),
    AssemblySha256=Convert.ToHexString(SHA256.HashData(File.ReadAllBytes(assembly))).ToLowerInvariant(),Contracts=contracts,ByteKeys=byteKeys,
    Classic=new{DanjinClassic.Event,DanjinClassic.Jar,Goods=FestivalRules.Goods,Grades=FestivalRules.Lucky,Rewards=rewards}}));
Console.WriteLine($"CSHARP_FD72_JAR_METADATA_PASS contracts={contracts.Length} goods={FestivalRules.Goods.Length} grades={FestivalRules.Lucky.Length} rewards={rewards.Length} no-mysql=true");
