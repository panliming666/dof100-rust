using System.Collections;
using System.Reflection;
using FreshRoot;

// C4 account synchronization depends on the merged, dynamically augmented
// original quest catalogue, rather than only the base JSON resource.
internal static class NativeSelectionMetadata
{
    internal static object Read()
    {
        const BindingFlags flags=BindingFlags.Static|BindingFlags.NonPublic|BindingFlags.Public;
        var lazy=typeof(QuestCatalog).GetField("Quests",flags)!.GetValue(null)!;
        var rows=((IEnumerable)lazy.GetType().GetProperty("Value")!.GetValue(lazy)!).Cast<object>().ToArray();
        var ids=rows.Select(row=>(uint)row.GetType().GetProperty("Id")!.GetValue(row)!).ToArray();
        var shared=Enumerable.Range(0,65536).Select(id=>(uint)id).Concat(ids).Distinct().Where(QuestCatalog.Shared).Order().ToArray();
        var books=ids.Where(QuestCatalog.IsStoryQuest).Distinct().Order().ToArray();
        var tree=new uint[]{9758,9759}.Select(id=>new{Quest=id,Bit=WorldTreeStory.Flag(id)}).ToArray();
        var neo=NeoDimensionCN.Quests.Select(id=>new{Quest=id,Bit=NeoDimensionCN.QuestBit(id)}).ToArray();
        var sanctuary=Sanctuary.Quests.Select(id=>new{Quest=id,Bit=Sanctuary.Flag(id)}).ToArray();
        Console.WriteLine($"CSHARP_SELECTION_METADATA_SOURCE_PASS quests={ids.Length} shared={shared.Length} books={books.Length} receipts={tree.Length+neo.Length+sanctuary.Length}");
        return new{Schema=1,Source="panliming666/dof100",Branch="dev",Commit="68d38fbd5e2a26e6cbef6a500325a27299ddac1f",SharedQuests=shared,StoryQuests=books,TreeReceipts=tree,NeoReceipts=neo,SanctuaryReceipts=sanctuary};
    }
}
