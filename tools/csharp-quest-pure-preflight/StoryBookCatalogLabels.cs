// Observe only ordinary fixed story item / quest metadata. Never invoke
// StoryQuest(level), use a book, accept a task, build a role or write state.
using System.Text.Json;
using FreshRoot;

internal static class StoryBookCatalogLabels
{
    internal static void Run()
    {
        static void Need(bool ok)
        {
            if(!ok)throw new InvalidDataException("Original story book catalog labels");
        }
        var asm=typeof(QuestCatalog).Assembly;
        string name=asm.GetManifestResourceNames().Single(n=>n.EndsWith(".quest-catalog.json")||n=="quest-catalog.json");
        using var stream=asm.GetManifestResourceStream(name)!;
        using var doc=JsonDocument.Parse(stream);
        var pairs=doc.RootElement.EnumerateArray()
            .Where(row=>row.TryGetProperty("BookItem",out var item)&&item.GetUInt32()!=0)
            .Select(row=>{
                Need(row.GetProperty("Grade").GetString()=="`[side]`");
                Need(!row.TryGetProperty("Event",out var evt)||evt.GetUInt32()==0);
                Need(!row.TryGetProperty("EventOnly",out var eventOnly)||!eventOnly.GetBoolean());
                return (Quest:row.GetProperty("Id").GetUInt32(), Item:row.GetProperty("BookItem").GetUInt32());
            }).OrderBy(row=>row.Quest).ToArray();
        var quests=pairs.Select(p=>p.Quest).ToHashSet();
        var items=pairs.Select(p=>(long)p.Item).ToHashSet();
        Need(pairs.Length==53&&quests.Count==53&&items.Count==53);
        var itemProbes=new SortedSet<long>{long.MinValue,-1,0,uint.MaxValue,long.MaxValue};
        var questProbes=new SortedSet<uint>{0,uint.MaxValue};
        foreach(var pair in pairs)
        {
            long item=pair.Item;
            itemProbes.UnionWith(new[]{item-1,item,item+1});
            questProbes.UnionWith(new[]{pair.Quest-1,pair.Quest,pair.Quest+1});
        }
        Need(itemProbes.Count==66&&questProbes.Count==63);
        ulong digest=14695981039346656037UL;
        void Add(ulong value,int bytes)
        {
            for(int i=0;i<bytes;i++)digest=unchecked((digest^(byte)(value>>(8*i)))*1099511628211UL);
        }
        foreach(var pair in pairs){Add(pair.Quest,4);Add(pair.Item,4);}
        foreach(long item in itemProbes)
        {
            bool known=QuestCatalog.IsStoryItem(item);
            Need(known==items.Contains(item));
            Add(unchecked((ulong)item),8);Add(known?1u:0u,4);
        }
        foreach(uint quest in questProbes)
        {
            bool known=QuestCatalog.IsStoryQuest(quest);
            Need(known==quests.Contains(quest));
            Add(quest,4);Add(known?1u:0u,4);
        }
        Need(digest==0x31dd2812818b233cUL);
        Console.WriteLine($"CSHARP_STORY_BOOK_CATALOG_LABELS_PASS rows={pairs.Length} item-probes={itemProbes.Count} quest-probes={questProbes.Count} digest={digest:x16} no-state=true no-db=true");
    }
}
