using FreshRoot;
using System.Collections;
using System.Reflection;
using System.Text.Json;

internal static class PickupMetadata
{
    const BindingFlags Static=BindingFlags.Static|BindingFlags.NonPublic;
    static object Lazy(string name){var value=typeof(DungeonRewards).GetField(name,Static)!.GetValue(null)!;return value.GetType().GetProperty("Value")!.GetValue(value)!;}
    internal static void Read(string output)
    {
        var pools=JsonSerializer.SerializeToElement(Lazy("WisdomPools"));
        var rules=((JsonDocument)Lazy("WisdomRules")).RootElement;
        var ids=pools.EnumerateObject().SelectMany(p=>p.Value.EnumerateArray()).Select(v=>v.GetProperty("Id").GetInt64())
            .Concat(rules.GetProperty("materials").EnumerateArray().Select(v=>v.GetProperty("itemId").GetInt64())).Distinct().Order().ToArray();
        var capacity=typeof(CharStore).GetMethod("StackCapacity",Static)!;
        var voucher=typeof(CharStore).GetMethod("VoucherDays",Static)!;
        var shared=typeof(CharStore).GetMethod("SharedStone",Static)!;
        var items=ids.Select(item=>{var range=CharStore.CategoryRange(item);return new{Item=item,Equipment=DungeonRewards.IsEquipment(item),Start=range.Start,End=range.End,Rarity=EquipmentMetadata.Rarity(item),WornSlot=EquipmentMetadata.WornSlot(item),Durability=RepairCatalog.MaxDurability(checked((int)item)),StackCapacity=(long)capacity.Invoke(null,[item])!,SeparateCopies=CharStore.SeparateCopies(item),VoucherDays=(int)voucher.Invoke(null,[item])!,SharedStone=(bool)shared.Invoke(null,[item])!};}).ToArray();
        var myth=items.Where(r=>r.Rarity==7).Select(r=>new{r.Item,Pools=EquipmentAdjustments.Data.Value.Myth.TryGetValue(r.Item,out var pool)?pool.Select(v=>v.Select(b=>(int)b).ToArray()).ToArray():null}).ToArray();
        if(myth.Length!=35||myth.Any(r=>r.Pools==null||r.Pools.Length is <1 or >5||r.Pools.Any(p=>p.Length==0)))throw new InvalidDataException("Original Wisdom mythology option pools");
        File.WriteAllBytes(output,JsonSerializer.SerializeToUtf8Bytes(new{Schema=1,SourceCommit="fd72e69992bcdf9cf46257469944832420df8a28",Dungeon=100000151u,Items=items,Myth= myth}));
        Console.WriteLine($"CSHARP_FD72_WISDOM_PICKUP_METADATA_PASS items={items.Length} myth=35 no-mysql=true");
    }
}
