using System.Reflection;
using System.Text.Json;
using FreshRoot;

internal static class NativeAccountCargoBoxMetadata
{
    internal const string Source = "fd72e69992bcdf9cf46257469944832420df8a28";
    internal static readonly long[] Boxes = [490710858,490711115,490711030];
    internal static object Read()
    {
        // This oracle's explicit input is the original factory profile in an
        // empty, isolated client folder. It never reads a live client PVF.
        string folder=Path.Combine(AppContext.BaseDirectory,"isolated-factory-client");
        Directory.CreateDirectory(folder);SoloLogin.ConfigureRemoteClientDirectory(folder);
        if(ModCatalog.Data.Binding.Count!=0)throw new InvalidOperationException("Isolated original factory binding profile required");
        const BindingFlags Static=BindingFlags.Static|BindingFlags.Public|BindingFlags.NonPublic;
        bool Flag(string name,long item)=>(bool)typeof(CharStore).GetMethod(name,Static,null,[typeof(long)],null)!.Invoke(null,[item])!;
        long Capacity(long item)=>Convert.ToInt64(typeof(CharStore).GetMethod("StackCapacity",Static)!.Invoke(null,[item]));
        var items=Boxes.Order().Select(item=>new{
            Item=item,Binding=AccountCargoPolicy.Binding(item),
            Start=CharStore.CategoryRange(item).Start,End=CharStore.CategoryRange(item).End,
            Capacity=Capacity(item),Separate=CharStore.SeparateCopies(item),
            VoucherDays=CharStore.VoucherDays(item),Durability=RepairCatalog.MaxDurability((int)item),
            SharedStone=Flag("SharedStone",item),Raid=Flag("RaidWeeklyItem",item),
            Daily=Flag("DailyShopItem",item),Special=Flag("SpecialWeekly",item),
            Monday=Flag("MondayCashItem",item),Monthly=Flag("MonthlyCashItem",item),
            Adventure=AdventureRules.Product(item)!=null,Gift=GiftCatalog.Contains(item),
            SealedAllowed=AccountCargoPolicy.Allows(item,false),UnsealedAllowed=AccountCargoPolicy.Allows(item,true)
        }).ToArray();
        if(items.Any(item=>!item.SealedAllowed||!item.UnsealedAllowed))throw new InvalidOperationException("Original audited missing-binding box permission required");
        var cases=new List<object>();
        string?[] bindings=[null,""," \t\r\n","[free]","[account]","[sealing]","[sealing trade]","[trade]","[account restricted]"];
        foreach(long item in Boxes)
        {
            bool existed=ModCatalog.Data.Binding.TryGetValue(item,out string? original);
            try
            {
                foreach(string? binding in bindings)
                {
                    if(binding==null)ModCatalog.Data.Binding.Remove(item);else ModCatalog.Data.Binding[item]=binding;
                    foreach(bool unsealed in new[]{false,true})cases.Add(new{
                        Item=item,Binding=AccountCargoPolicy.Binding(item),Unsealed=unsealed,
                        Allowed=AccountCargoPolicy.Allows(item,unsealed)
                    });
                }
            }
            finally {if(existed)ModCatalog.Data.Binding[item]=original!;else ModCatalog.Data.Binding.Remove(item);}
        }
        if(cases.Count!=54||ModCatalog.Data.Binding.Count!=0)throw new InvalidOperationException("Exact policy cases and original profile restoration required");
        var excluded=new[]{GiftCatalog.PureBloodAura,499999999L}.Select(item=>new{
            Item=item,Binding=AccountCargoPolicy.Binding(item),SealedAllowed=AccountCargoPolicy.Allows(item,false),UnsealedAllowed=AccountCargoPolicy.Allows(item,true)
        }).ToArray();
        return new{Schema=1,SourceCommit=Source,Profile="isolated-original-factory-no-mod-overrides",FactoryBindings=0,Items=items,PolicyCases=cases,Excluded=excluded};
    }
}
