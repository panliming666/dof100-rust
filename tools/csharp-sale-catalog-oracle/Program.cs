using FreshRoot;
using System.Reflection;
using System.Security.Cryptography;
using System.Text.RegularExpressions;
using System.Text.Json;
using System.IO.Compression;

const string Pin="68d38fbd5e2a26e6cbef6a500325a27299ddac1f";
const BindingFlags StaticPrivate=BindingFlags.Static|BindingFlags.NonPublic;
if(args.Length!=1 || Environment.GetEnvironmentVariable("SOURCE_COMMIT")!=Pin ||
    !Regex.IsMatch(Environment.GetEnvironmentVariable("RUST_COMMIT")??"","^[a-f0-9]{40}$"))
    throw new InvalidDataException("Pinned source and candidate required");
if(ModCatalog.Data.Gifts.Count!=0 || ModCatalog.Data.Kinds.Count!=0 || ModCatalog.Data.Coins?.Count>0 || ModCatalog.Data.SoulSales?.Count>0)
    throw new InvalidDataException("Export only the original no-MOD ordinary sale baseline");
object Field(Type type,string name)=>type.GetField(name,StaticPrivate)?.GetValue(null)??throw new InvalidDataException($"Source catalog {type.Name}.{name}");
T Lazy<T>(Type type,string name)=>(T)(Field(type,name).GetType().GetProperty("Value")!.GetValue(Field(type,name))!);
var equip=Lazy<Dictionary<long,int[]>>(typeof(EquipmentMetadata),"WearSale");
var gifts=Lazy<Dictionary<long,string>>(typeof(GiftCatalog),"Definitions");
var kinds=Lazy<Dictionary<long,string>>(typeof(GiftCatalog),"Kinds");
var quests=Lazy<Dictionary<long,int>>(typeof(QuestRewards),"ItemCatMap");
var questDrops=Lazy<HashSet<long>>(typeof(QuestCollectionDrops),"DropItems");
var ids=new SortedSet<long>(equip.Keys);
ids.UnionWith(gifts.Keys);ids.UnionWith(kinds.Keys);ids.UnionWith(quests.Keys);ids.UnionWith(questDrops);
var counts=new Dictionary<string,int>{{"WearSale",equip.Count},{"GiftDefinitions",gifts.Count},{"EquipmentKinds",kinds.Count},{"QuestItemCats",quests.Count},{"QuestCollectionDrops",questDrops.Count}};
foreach(string name in new[]{"MailEquipIds","MailMaterialIds","MailExpertJobMaterialIds","MailAvatarEmblemIds","AdditionalGiftEmblems"}){
    var set=(HashSet<long>)Field(typeof(CharStore),name);ids.UnionWith(set);counts[name]=set.Count;
}
var drops=Lazy<DungeonRewards.Gear[]>(typeof(DungeonRewards),"Gears");
ids.UnionWith(drops.Select(g=>g.Id));counts["DungeonGear"]=drops.Length;
var storyLazy=Field(typeof(DungeonRewards),"Story");
var story=storyLazy.GetType().GetProperty("Value")!.GetValue(storyLazy)!;
foreach(string name in new[]{"Gear","Stacks"}){
    var rows=(int[][])story.GetType().GetProperty(name)!.GetValue(story)!;
    ids.UnionWith(rows.Select(r=>(long)r[0]));counts["Story"+name]=rows.Length;
}
var independent=((long Item,int Rate)[])Field(typeof(DungeonRewards),"IndependentMaterials");
ids.UnionWith(independent.Select(r=>r.Item));counts["IndependentMaterials"]=independent.Length;
var storyMats=((int Item,int Min,int Max,int Rate)[])Field(typeof(DungeonRewards),"StoryMaterials");
ids.UnionWith(storyMats.Select(r=>(long)r.Item));counts["StoryMaterials"]=storyMats.Length;
ids.UnionWith(RegularPotions.Items.Keys);counts["RegularPotions"]=RegularPotions.Items.Count;
var specialPotions=(HashSet<long>)Field(typeof(RegularPotions),"SpecialSupplies");
ids.UnionWith(specialPotions);counts["SpecialPotions"]=specialPotions.Count;
ids.UnionWith(CashShopCatalog.Offers.Values.Select(o=>o.Item));counts["CashOffers"]=CashShopCatalog.Offers.Count;
ids.UnionWith(FestivalTradeGoods.Prices.Keys.Select(i=>(long)i));ids.UnionWith(FestivalTradeGoods.Prices.Values.Select(p=>p.Currency));counts["FestivalShop"]=FestivalTradeGoods.Prices.Count;
int extraStart=ids.Count;
foreach(long item in Enumerable.Range(490009000,17501).Select(n=>(long)n).Concat(Enumerable.Range(490700000,11501).Select(n=>(long)n))){
    if(AeternaCN.Supply(item)||FestivalSupplies.EventOf(item)!=0||FestivalSupplies.RequiresAction(item)||PassItems.Material(item)||PassItems.Dedicated(item)||PassItems.Limit(item)>0)ids.Add(item);
}
counts["ExplicitSourceSupplyPredicatesAdded"]=ids.Count-extraStart;
// The original explicit fixed, stackable, adventure products, collection
// protections and Terranium special are all source-known even without catalog membership.
long[] explicitIds=[1,24,25,26,1065,490703887,490700411,490020769,490022060,3033,3034,3035,3036,3037,3038,3039,3040,3041,3042,3047,3166,3167,3175,3161,3162,3163,3164,3262,4726,4727,10000224,10160931,10312870,10159421,10159425,10319585,10319586,10319587,10319588,10158700,10158964,10312876,10100115,10100116,10099773,10099774,10099775,10158124,10304122,10303908,10303909,10303910,10303911,10303912,10303913,10312577,10312578,10303916,10303917,10303918,10303919,490985050,490718429,490712378,490718507,490948162,490948161,490718089,490719662,490719042,490717909,490716381,490985041];
ids.UnionWith(explicitIds);
foreach(var (start,end) in new[]{(490985001,490985020),(490985031,490985036),(490985061,490985072),(490985081,490985084),(490985091,490985094),(490985101,490985104),(490985111,490985114),(490985121,490985124),(490985131,490985134)})ids.UnionWith(Enumerable.Range(start,end-start+1).Select(i=>(long)i));
int Probe(long item,ushort slot){
    var row=new CharRow(1,"source-sale-catalog",0,"source",1,0,$"{{\"inventory\":[[{slot},{item},1]],\"gold\":0}}");
    return CharStore.TryPrepareSale(row,[(0,slot,1)],out var state,out long total,out _)
        ? checked((int)total):0;
}
var eligible=ids.Where(id=>id>0 && id<=uint.MaxValue).ToArray();
string path=Path.GetFullPath(args[0]);Directory.CreateDirectory(Path.GetDirectoryName(path)!);
int positive=0,denied=0,gears=0,legacy=0;
using(var file=File.Create(path))using(var w=new BinaryWriter(file)){
    w.Write(new byte[]{(byte)'N',(byte)'S',(byte)'C',(byte)'1'});w.Write((uint)1);w.Write((uint)eligible.Length);
    foreach(long id in eligible){
        var range=CharStore.CategoryRange(id);
        ushort slot=id==3262?(ushort)121:(ushort)Math.Clamp(range.Start,3,ushort.MaxValue);
        int price=Probe(id,slot);
        if(price<0)throw new InvalidDataException($"Negative source price {id}");
        bool gear=range.Start==9;
        bool legacyOnly=id==3262;
        if(legacyOnly){if(Probe(id,368)!=0||price<=0)throw new InvalidDataException("Legacy gold cube guard");legacy++;}
        if(price>0){positive++;if(gear)gears++;}else denied++;
        w.Write((uint)id);w.Write(price);w.Write((byte)(gear?1:0));w.Write((byte)(legacyOnly?1:0));
    }
}
var sha=Convert.ToHexString(SHA256.HashData(File.ReadAllBytes(path))).ToLowerInvariant();
File.WriteAllText(path+".json",JsonSerializer.Serialize(new{SourceCommit=Pin,Counts=counts,Rows=eligible.Length,Positive=positive,Denied=denied,Gears=gears,Legacy=legacy,Sha256=sha},new JsonSerializerOptions{WriteIndented=true}));
Console.WriteLine($"CSHARP_SALE_CATALOG_PASS rows={eligible.Length} positive={positive} denied={denied} gear={gears} legacy={legacy} sha={sha}");
