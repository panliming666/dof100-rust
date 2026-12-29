using FreshRoot;
using System.Reflection;
using System.Text.Json;

internal static class NativeGoldenCapsuleMetadata
{
    internal static void Read(string output)
    {
        string client=Path.Combine(Path.GetDirectoryName(output)!,"isolated-factory-client");Directory.CreateDirectory(client);SoloLogin.ConfigureRemoteClientDirectory(client);
        if(ModCatalog.Data.Kinds.Count!=0||ModCatalog.Data.Binding.Count!=0)throw new InvalidDataException("Original empty factory mod profile required");
        const BindingFlags flags=BindingFlags.Static|BindingFlags.NonPublic|BindingFlags.Public;
        var capacity=typeof(CharStore).GetMethod("StackCapacity",flags)!;var vouchers=typeof(CharStore).GetMethod("VoucherDays",flags)!;var shared=typeof(CharStore).GetMethod("SharedStone",flags)!;
        var models=ChallengeCatalog.Rules.Where(rule=>rule.Item>0).Select(rule=>(long)rule.Item).Distinct().Order().Select(item=>{
            var range=CharStore.CategoryRange(item);var bags=Enumerable.Range(0,4).Select(stage=>{
                var row=new CharRow(1,"capsule_metadata",0,"Capsule",95,0,"{\"inventory\":[],\"inventory_expansion_stage\":"+stage+"}");
                var bag=CharStore.BagRange(row,item);return new{Start=bag.Start,End=bag.End};}).ToArray();
            return new{Item=item,CategoryStart=range.Start,CategoryEnd=range.End,Bags=bags,
                StackCapacity=Convert.ToInt64(capacity.Invoke(null,[item])),SeparateCopies=CharStore.SeparateCopies(item),Rarity=EquipmentMetadata.Rarity(item),
                Durability=RepairCatalog.MaxDurability((int)item),VoucherDays=Convert.ToInt32(vouchers.Invoke(null,[item])),SharedStone=(bool)shared.Invoke(null,[item])!};
        }).ToArray();
        var rules=ChallengeCatalog.Rules.Select(rule=>new{rule.Id,rule.Item,rule.Quantity,rule.Emotion}).ToArray();
        File.WriteAllBytes(output,JsonSerializer.SerializeToUtf8Bytes(new{Schema=1,SourceCommit="fd72e69992bcdf9cf46257469944832420df8a28",Rules=rules,Items=models}));
        Console.WriteLine($"CSHARP_GOLDEN_CAPSULE_METADATA_PASS rules={rules.Length} items={models.Length} mysql=false");
    }
}
