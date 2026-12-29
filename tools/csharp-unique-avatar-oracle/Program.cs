using FreshRoot;
using System.Collections;
using System.Reflection;
using System.Text;
using System.Text.Json;
using System.Text.RegularExpressions;

Encoding.RegisterProvider(CodePagesEncodingProvider.Instance);
if(args.Length==2 && args[0] is "--source" or "--publication-source")
{
    const string source="fd72e69992bcdf9cf46257469944832420df8a28";
    if(Environment.GetEnvironmentVariable("SOURCE_COMMIT")!=source ||
        !Regex.IsMatch(Environment.GetEnvironmentVariable("RUST_COMMIT")??"","^[a-f0-9]{40}$"))
        throw new InvalidDataException("Explicit pinned unique-avatar source evidence");
    try
    {
        if(args[0]=="--publication-source")
        {
            CharStore.InitializeMySql(new AppConfig());
            var publicationOnly=await NativeUniqueAvatarPublicationOracle.Read(Path.GetDirectoryName(Path.GetFullPath(args[1]))!);
            File.WriteAllBytes(args[1],JsonSerializer.SerializeToUtf8Bytes(new{Schema=1,SourceCommit=source,
                RustCommit=Environment.GetEnvironmentVariable("RUST_COMMIT"),Publication=publicationOnly}));
            return;
        }
        var evidence=NativeUniqueAvatarSourceOracle.Read(Path.GetDirectoryName(Path.GetFullPath(args[1]))!);
        var network=await NativeUniqueAvatarNetworkOracle.Read(Path.GetDirectoryName(Path.GetFullPath(args[1]))!);
        var publication=await NativeUniqueAvatarPublicationOracle.Read(Path.GetDirectoryName(Path.GetFullPath(args[1]))!);
        File.WriteAllBytes(args[1],JsonSerializer.SerializeToUtf8Bytes(new{Schema=1,SourceCommit=source,
            RustCommit=Environment.GetEnvironmentVariable("RUST_COMMIT"),Store=evidence,Network=network,Publication=publication}));
    }
    catch(Exception error)
    {
        Console.Error.WriteLine("FIXTURE_CHECKPOINT unique_failed");
        Console.Error.WriteLine("Source stage: "+NativeUniqueAvatarSourceOracle.Stage);
        Console.Error.WriteLine("Source network stage: "+NativeUniqueAvatarNetworkOracle.Stage);
        Console.Error.WriteLine("Source publication stage: "+NativeUniqueAvatarPublicationOracle.Stage);
        Console.Error.WriteLine("Source exception type: "+(error is TargetInvocationException invocation?invocation.InnerException?.GetType().Name:error.GetType().Name));
        // Raw diagnostics stay inside the private runner directory.
        File.WriteAllText(Path.Combine(Path.GetDirectoryName(Path.GetFullPath(args[1]))!,"source-exception.log"),error.ToString());
        Environment.ExitCode=1;
    }
    return;
}
const string pin="c1a8d2be81b08db83ca07f8595bc9188253f1f09";
if(args.Length!=2||args[0]!="--metadata"||Environment.GetEnvironmentVariable("SOURCE_COMMIT")!=pin)
    throw new InvalidDataException("Explicit pinned unique avatar metadata output");
string rust=Environment.GetEnvironmentVariable("RUST_COMMIT")??"";
if(!Regex.IsMatch(rust,"^[a-f0-9]{40}$"))throw new InvalidDataException("Unique avatar Rust commitment");
const BindingFlags statics=BindingFlags.Static|BindingFlags.NonPublic;
var products=new List<object>();
for(int season=1;season<=2;season++)for(int job=0;job<16;job++)for(int part=0;part<8;part++)foreach(bool clone in new[]{false,true})
{
    long item=UniqueAvatarRules.Product(season,job,part,clone);
    var entry=AvatarCraftCatalog.Find(job,item);
    bool defined=AvatarOptionRules.TryDefinition(item,out var definition);
    var row=new CharRow(1,"unique_metadata",0,"Unique",1,job,"{}");
    products.Add(new{Season=season,Job=job,Part=part,Clone=clone,Item=item,Entry=entry,
        Definition=defined?definition:null,Selectable=Enumerable.Range(0,255).Where(option=>
            AvatarOptionRules.CanPurchase(row,item,option)&&
            (defined||AvatarCraftCatalog.For(job,part)?.Abilities.Contains(option)==true)).ToArray()});
}
var seasonTwo=(HashSet<long>)typeof(UniqueAvatarRules).GetField("SeasonTwo",statics)!.GetValue(null)!;
var emblems=(uint[])typeof(UniqueAvatarRules).GetField("Emblems",statics)!.GetValue(null)!;
var lazy=typeof(AvatarCraftCatalog).GetField("Data",statics)!.GetValue(null)!;
var catalog=lazy.GetType().GetProperty("Value")!.GetValue(lazy)!;
var entries=(IDictionary)catalog.GetType().GetProperty("Entries")!.GetValue(catalog)!;
var rare=new List<object>();
foreach(DictionaryEntry pair in entries)
{
    long item=Convert.ToInt64(pair.Key);var entry=(AvatarCraftCatalog.Entry)pair.Value!;
    if(entry.Grade!=3||entry.Part is <0 or >7)continue;
    int jobs=0;for(int job=0;job<16;job++)if(AvatarCraftCatalog.Find(job,item)!=null)jobs|=1<<job;
    if(jobs==0)continue;
    rare.Add(new{Item=item,entry.Grade,entry.Part,Jobs=jobs,entry.CloneItem,
        SeasonOne=UniqueAvatarRules.Allowed(1,item),SeasonTwo=UniqueAvatarRules.Allowed(2,item)});
}
var ranges=typeof(AvatarServices).GetProperty("Ranges",statics)!.GetMethod!.CreateDelegate<RangeReader>()().ToArray();
var materialRanges=new List<int[]>();for(int offset=0;offset<ranges.Length;offset+=6)
    if(ranges[offset+4]==2)materialRanges.Add(ranges.AsSpan(offset,6).ToArray());
var advancedRejected=new List<long>();
foreach(var range in materialRanges)for(long item=range[0];item<=range[1];item++)
    if(GiftCatalog.AvatarSlot(item)!=range[3])advancedRejected.Add(item);
var belts=Enumerable.Range(1,2).SelectMany(season=>Enumerable.Range(0,16).SelectMany(job=>new[]{false,true}.Select(clone=>(long)UniqueAvatarRules.Product(season,job,7,clone))))
    .Distinct().Order().Select(item=>new{Item=item,Jobs=UniqueAvatarRules.BeltJobMask(item)}).ToArray();
var rewards=new List<object>();
for(int mode=0;mode<=1;mode++)for(int index=0;index<1024;index++)
{
    var reward=UniqueAvatarRules.Reward(mode);
    if(mode==0?(reward.Item!=490706389||reward.Count is <5 or >10):(!emblems.Contains(reward.Item)||reward.Count is <3 or >6))
        throw new InvalidDataException("Original random reward outside declared envelope");
    rewards.Add(new{Mode=mode,reward.Item,reward.Count});
}
var materialRange=CharStore.CategoryRange(490706388);
var palace=typeof(CharStore).GetMethod("PalaceSource",statics)!;
var positions=new List<object>();
foreach(int stage in new[]{-1,0,1,2,3,4,int.MaxValue})
{
    var row=new CharRow(1,"unique_metadata",0,"Unique",1,0,JsonSerializer.Serialize(new{inventory_expansion_stage=stage}));
    positions.Add(new{Stage=stage,Extra=CharStore.GetExpansionExtraSlots(row),
        Slots=Enumerable.Range(-1,482).Where(slot=>(bool)palace.Invoke(null,[row,slot,490706388L])!).ToArray()});
}
var stack=typeof(CharStore).GetMethod("StackCapacity",statics)!;
var rewardItems=emblems.Select(item=>(long)item).Prepend(490706389L).Select(item=>
{
    var range=CharStore.CategoryRange(item);var unlocked=new List<object>();
    for(int stage=0;stage<4;stage++)
    {
        var row=new CharRow(1,"unique_metadata",0,"Unique",1,0,JsonSerializer.Serialize(new{inventory_expansion_stage=stage}));
        var bagRange=CharStore.BagRange(row,item);unlocked.Add(new{Stage=stage,bagRange.Start,bagRange.End});
    }
    return new{Item=item,range.Start,range.End,Stack=Convert.ToInt64(stack.Invoke(null,[item])),Single=CharStore.SeparateCopies(item),Unlocked=unlocked};
}).ToArray();
File.WriteAllBytes(args[1],JsonSerializer.SerializeToUtf8Bytes(new{Schema=1,SourceCommit=pin,RustCommit=rust,
    Products=products,RareInputs=rare,AdvancedRanges=materialRanges,AdvancedRejected=advancedRejected,SeasonTwo=seasonTwo.Order().ToArray(),Belts=belts,Emblems=emblems,
    Material=new{Item=490706388,materialRange.Start,materialRange.End,Positions=positions},RewardItems=rewardItems,ObservedRewards=rewards,
    RewardBands=new{Mode0=new[]{new[]{0,5000,5},new[]{5000,7500,6},new[]{7500,9000,7},new[]{9000,9200,8},new[]{9200,9500,9},new[]{9500,10000,10}},
        Mode1=new[]{new[]{0,4000,3},new[]{4000,7000,4},new[]{7000,9000,5},new[]{9000,10000,6}}}}));
Console.WriteLine($"CSHARP_UNIQUE_AVATAR_METADATA_PASS products={products.Count} rare={rare.Count} belts={belts.Length} emblems={emblems.Length} draws={rewards.Count}");

delegate ReadOnlySpan<int> RangeReader();
