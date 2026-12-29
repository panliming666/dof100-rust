// Original static quest item label and ordinary requirement dictionaries.
// No role, inventory, drop, eligibility, receipt or state.
using System.Text.Json;
using FreshRoot;

internal static class CollectionCatalogLabels
{
    internal static void Run()
    {
        static void Need(bool ok)
        {
            if(!ok)throw new InvalidDataException("Original collection catalog labels");
        }
        var asm=typeof(QuestCollectionDrops).Assembly;
        static JsonDocument Read(System.Reflection.Assembly asm,string suffix)
        {
            string name=asm.GetManifestResourceNames().Single(n=>n.EndsWith("."+suffix)||n==suffix);
            using var stream=asm.GetManifestResourceStream(name)!;
            return JsonDocument.Parse(stream);
        }
        using var doc=Read(asm,"quest-collection-drops.json");
        Need(doc.RootElement.GetArrayLength()==396);
        var labels=doc.RootElement.EnumerateArray()
            .SelectMany(row=>row.GetProperty("Rules").EnumerateArray())
            .Select(rule=>rule[4].GetInt64()).ToHashSet();
        Need(labels.Count==75&&labels.Add(4726)&&labels.Add(4727));
        var probes=new SortedSet<long>{long.MinValue,-1,0,uint.MaxValue,long.MaxValue};
        foreach(long item in labels)probes.UnionWith(new[]{item-1,item,item+1});
        Need(probes.Count==146);
        ulong digest=14695981039346656037UL;
        void Add(ulong value,int bytes)
        {
            for(int i=0;i<bytes;i++)digest=unchecked((digest^(byte)(value>>(8*i)))*1099511628211UL);
        }
        foreach(long item in probes)
        {
            bool known=QuestCollectionDrops.IsQuestItem(item);
            Need(known==labels.Contains(item));
            Add(unchecked((ulong)item),8);Add(known?1u:0u,4);
        }
        Need(digest==0x0b6f74973f9dbf93UL);
        ulong itemDigest=digest;
        digest=14695981039346656037UL;
        using var quests=Read(asm,"quest-catalog.json");
        uint[] ordinary=[3229,3233];
        foreach(uint quest in ordinary)
        {
            var row=quests.RootElement.EnumerateArray().Single(x=>x.GetProperty("Id").GetUInt32()==quest);
            Need(row.GetProperty("Grade").GetString()=="`[epic]`");
            Need(!row.TryGetProperty("Event",out var evt)||evt.GetUInt32()==0);
            Need(!row.TryGetProperty("EventOnly",out var eventOnly)||!eventOnly.GetBoolean());
            var definition=QuestCollectionDrops.Get(quest)??throw new InvalidDataException("Original definition absent");
            var expected=definition.Requirements.Chunk(2).GroupBy(v=>v[0])
                .ToDictionary(g=>(long)g.Key,g=>g.Sum(v=>(long)v[1]));
            var actual=QuestCollectionDrops.Required(definition);
            Need(actual.OrderBy(v=>v.Key).SequenceEqual(expected.OrderBy(v=>v.Key)));
            Add(quest,4);Add((uint)actual.Count,4);
            foreach(var pair in actual.OrderBy(v=>v.Key))
            {
                Add(unchecked((ulong)pair.Key),8);Add(unchecked((ulong)pair.Value),8);
            }
        }
        Need(digest==0x421adf05a6c23c2bUL);
        Console.WriteLine($"CSHARP_COLLECTION_CATALOG_LABELS_PASS labels={labels.Count} item-probes={probes.Count} item-digest={itemDigest:x16} ordinary-required={ordinary.Length} required-digest={digest:x16} no-state=true no-db=true");
    }
}
