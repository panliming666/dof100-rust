using System.Reflection;
using System.Text.Json;
using FreshRoot;

internal static class NativeOrdinaryThreeCardClaimOracle
{
    private const BindingFlags StaticPrivate=BindingFlags.Static|BindingFlags.NonPublic;
    internal static object Metadata(){
        var gear=((Lazy<DungeonRewards.Gear[]>)typeof(DungeonRewards).GetField("CardGear",StaticPrivate)!.GetValue(null)!).Value;
        var shared=typeof(CharStore).GetMethod("SharedStone",StaticPrivate)!;
        var items=gear.Select(g=>new{Item=g.Id,g.Level,CardRarity=g.Rarity,Rarity=EquipmentMetadata.Rarity(g.Id),WornSlot=EquipmentMetadata.WornSlot(g.Id),Durability=RepairCatalog.MaxDurability(checked((int)g.Id)),VoucherDays=CharStore.VoucherDays(g.Id),SharedStone=(bool)shared.Invoke(null,[g.Id])!,Rune=CharStore.IsRune(g.Id),Talisman=CharStore.IsTalisman(g.Id),Jade=JadeInventory.IsJade(g.Id),Compass=JadeInventory.IsCompass(g.Id)}).ToArray();
        object Empty(string name)=>JsonSerializer.SerializeToElement(Activator.CreateInstance(typeof(GameServer).GetNestedType(name,BindingFlags.NonPublic)!,true)!);
        return new{Schema=1,SourceCommit="68d38fbd5e2a26e6cbef6a500325a27299ddac1f",Dungeon=3,Items=items,DefaultMail=Empty("AuctionMail"),DefaultAttachment=Empty("AuctionMailItem"),PaidCost=SettlementCardRound.PaidCost};
    }
}
