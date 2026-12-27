using System.Reflection;
using FreshRoot;

// Immutable original C37 fragments only. Dynamic skill, switch, fatigue and
// account effects are exercised separately through the actual dispatcher.
internal static class NativeRoomLoadingMetadata
{
    internal static object Read()
    {
        var templates=new Dictionary<string,byte[]>();
        foreach(string name in new[]{"DungeonOp3","TownOp120Noti","Town172","Town174","Town528"})
            templates.Add(name,((byte[])typeof(S100LogBytes).GetField(name,BindingFlags.Public|BindingFlags.Static)!.GetValue(null)!).ToArray());
        Console.WriteLine($"CSHARP_ROOM_LOADING_METADATA_SOURCE_PASS templates={templates.Count} source=actual");
        return new{Schema=1,SourceCommit="68d38fbd5e2a26e6cbef6a500325a27299ddac1f",Templates=templates};
    }
}
