using FreshRoot;
using System.Reflection;
using System.Text.Json;

try
{
    if(args.Length!=2||args[0] is not ("--metadata" or "--store" or "--publication" or "--craft-keys" or "--network"))throw new ArgumentException("Explicit metadata/store/publication/craft-key output required");
    const string pin="fd72e69992bcdf9cf46257469944832420df8a28";
    if(Environment.GetEnvironmentVariable("SOURCE_COMMIT")!=pin)throw new InvalidDataException("Pinned temporary relic source required");
    string output=Path.GetFullPath(args[1]);Directory.CreateDirectory(Path.GetDirectoryName(output)!);
    if(args[0]=="--craft-keys"){NativeRelicCraftKeys.Read(output);return;}
    if(args[0]=="--network"){await NativeTemporaryRelicSaleNetwork.Read(output);return;}
    if(args[0]=="--store"){await NativeTemporaryRelicSaleStore.Read(output);return;}
    if(args[0]=="--publication"){await NativeTemporaryRelicSaleStore.Read(output,true);return;}
    string client=Path.Combine(Path.GetDirectoryName(output)!,"isolated-factory-client");Directory.CreateDirectory(client);SoloLogin.ConfigureRemoteClientDirectory(client);
    if(ModCatalog.Data.Kinds.Count!=0||ModCatalog.Data.Binding.Count!=0)throw new InvalidDataException("Original factory profile required");
    var lazy=typeof(EquipmentMetadata).GetField("WearSale",BindingFlags.Static|BindingFlags.NonPublic)!.GetValue(null)!;
    var entries=(Dictionary<long,int[]>)lazy.GetType().GetProperty("Value")!.GetValue(lazy)!;
    var items=entries.Keys.Where(GrowingRelic.Equipment).Order().Select(item=>new{
        Item=item,Price=EquipmentMetadata.SellPrice(item),Category=CharStore.CategoryRange(item).Start,Equipment=GrowingRelic.Equipment(item)
    }).ToArray();
    if(items.Length==0||items.Any(item=>!item.Equipment)||!items.Any(item=>item.Category==9&&item.Price<=0))throw new InvalidDataException("Original growing relic classification required");
    var excluded=entries.Keys.Where(item=>!GrowingRelic.Equipment(item)&&EquipmentMetadata.SellPrice(item)==0&&CharStore.CategoryRange(item).Start==9).Order().Take(8).Select(item=>new{
        Item=item,Price=EquipmentMetadata.SellPrice(item),Category=CharStore.CategoryRange(item).Start,Equipment=GrowingRelic.Equipment(item)
    }).ToArray();
    if(excluded.Length!=8)throw new InvalidDataException("Original non-relic zero-price controls required");
    File.WriteAllBytes(output,JsonSerializer.SerializeToUtf8Bytes(new{Schema=1,SourceCommit=pin,Profile="isolated-original-factory-no-mod-overrides",Items=items,Excluded=excluded}));
    Console.WriteLine($"CSHARP_TEMPORARY_RELIC_SALE_FD72_METADATA_PASS relics={items.Length} excluded=8 mysql=false tcp=false");
}
catch(Exception error)
{
    Console.Error.WriteLine("CSHARP_TEMPORARY_RELIC_SALE_FD72_FAILURE type="+error.GetType().Name);
    Console.Error.WriteLine(error);Environment.ExitCode=1;
}
