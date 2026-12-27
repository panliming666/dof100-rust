using System.Reflection;
using System.Text.Json;
using FreshRoot;

internal static class NativeJourneyMetadata
{
    private const BindingFlags Static=BindingFlags.Static|BindingFlags.NonPublic;
    internal static object Read(){
        var wear=(Lazy<Dictionary<long,int[]>>)typeof(EquipmentMetadata).GetField("WearSale",Static)!.GetValue(null)!;
        var rows=new Dictionary<long,int[]>();foreach(long item in wear.Value.Keys.OrderBy(item=>item))if(EquipmentMetadata.WornSlot(item)>=0)rows[item]=[EquipmentMetadata.WornSlot(item),EquipmentMetadata.Rarity(item)];
        object Empty(string name)=>Activator.CreateInstance(typeof(GameServer).GetNestedType(name,BindingFlags.NonPublic)!,true)!;
        return new{Schema=1,Source="panliming666/dof100",Branch="dev",Commit="68d38fbd5e2a26e6cbef6a500325a27299ddac1f",Equipment=rows,Book=JsonSerializer.SerializeToElement(Empty("JourneyBook")),Festival=JsonSerializer.SerializeToElement(Empty("Festival")),Auction=JsonSerializer.SerializeToElement(Empty("AuctionState")),Tables=new{DanjinJourneyTable.PeriodTasks,DanjinJourneyTable.Gifts,DanjinJourneyTable.Tasks,DanjinJourneyTable.Growth,DanjinJourneyTable.AirRoute,DanjinJourneyTable.PowerStepForSendAll}};
    }
}
