using System.Reflection;
using FreshRoot;

internal static class NativeRoomTransitionOracle
{
    private const BindingFlags Private=BindingFlags.Instance|BindingFlags.NonPublic;
    internal static object Metadata(){
        var templates=new Dictionary<string,byte[]>();
        foreach(string name in new[]{"DungeonRoom2_Op29","DungeonRoom3_Op29","DungeonRoom4_Op29"})templates[name]=(byte[])typeof(S100LogBytes).GetField(name,BindingFlags.Public|BindingFlags.Static)!.GetValue(null)!;
        Console.WriteLine($"CSHARP_ROOM_TRANSITION_METADATA_SOURCE_PASS templates={templates.Count} source=original-7115 map-seed=523124044");
        return new{Schema=1,SourceCommit="68d38fbd5e2a26e6cbef6a500325a27299ddac1f",MapSeed=523124044u,Templates=templates};
    }
}
