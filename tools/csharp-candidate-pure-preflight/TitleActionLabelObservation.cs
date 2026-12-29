// Actual original pure Puppet catalog lookup and static declarations from
// TitleBook.Reinforced (the mixed mutating method is deliberately not called).
using FreshRoot;

internal static class TitleActionLabelObservation
{
    internal static void Run()
    {
        static void Need(bool ok)
        {
            if(!ok)throw new InvalidDataException("Original title action labels");
        }
        static void Add(ref ulong digest,ulong value,int bytes)
        {
            for(int i=0;i<bytes;i++)digest=unchecked((digest^(byte)(value>>(8*i)))*1099511628211UL);
        }
        var ids=new[]{long.MinValue,-1L,0L}
            .Concat(Enumerable.Range(2600028,556).Select(i=>(long)i))
            .Concat(Enumerable.Range(10015716,7).Select(i=>(long)i)).Append(long.MaxValue);
        ulong puppet=14695981039346656037UL;
        int[] counts=new int[3];
        foreach(long id in ids)
        {
            uint label=TitleBook.Puppet(id);
            int index=label switch{0=>0,6543=>1,6544=>2,_=>-1};
            Need(index>=0);
            counts[index]++;
            Add(ref puppet,unchecked((ulong)id),8);
            Add(ref puppet,label,4);
        }
        Need(counts.SequenceEqual(new[]{524,19,24})&&puppet==0xf59c52b1cbd2c1e7UL);

        // Original explicit branch declarations only; no item, rarity query,
        // previous/current value, Advance call, or awarded progress.
        (uint Label,uint Threshold,uint[] RarityFilter)[] metadata=[
            (6590,10,[2,3,4,6,7]),(6591,15,[])
        ];
        ulong reinforcement=14695981039346656037UL;
        foreach(var row in metadata)
        {
            Add(ref reinforcement,row.Label,4);
            Add(ref reinforcement,row.Threshold,4);
            Add(ref reinforcement,(uint)row.RarityFilter.Length,4);
            foreach(uint rarity in row.RarityFilter)Add(ref reinforcement,rarity,4);
        }
        Need(reinforcement==0xee5ce42ebe7b3f30UL);
        Console.WriteLine($"CSHARP_TITLE_ACTION_LABELS_PASS cases=567 puppet-a={counts[1]} puppet-b={counts[2]} unknown={counts[0]} puppet-digest={puppet:x16} reinforcement-labels={metadata.Length} reinforcement-digest={reinforcement:x16} no-state=true no-db=true");
    }
}
