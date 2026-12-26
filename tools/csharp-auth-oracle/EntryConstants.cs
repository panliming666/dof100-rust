using System.Reflection;
using FreshRoot;

internal static class NativeEntryConstants
{
    internal static object Read()
    {
        var result=new Dictionary<string,byte[]>();
        foreach(string name in new[]{"ItemHead13","Town1437","Town537_0","Town537_1","Town537_2","Town537_3","Town1617","Town86","Town251","TownParty105","TownOp120Noti","Town172","Town174","Town528","SelectOp1_28"})
            result[name]=(byte[])typeof(S100LogBytes).GetField(name,BindingFlags.Static|BindingFlags.Public)!.GetValue(null)!;
        return result;
    }
}
