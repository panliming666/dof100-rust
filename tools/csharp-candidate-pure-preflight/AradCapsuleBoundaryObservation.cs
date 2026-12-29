// Detached observation of source threshold data and level arithmetic.
// No UseCapsules call, no account, unit, roster, reward or state.
using System.Reflection;
using FreshRoot;

internal static class AradCapsuleBoundaryObservation
{
    internal static void Run()
    {
        static void Need(bool ok)
        {
            if(!ok)throw new InvalidDataException("Original Arad capsule boundary observation");
        }
        var field=typeof(AradRoster).GetField("Thresholds",BindingFlags.Static|BindingFlags.NonPublic)
            ??throw new InvalidDataException("Missing fixed source thresholds");
        var tables=(int[][]?)field.GetValue(null)??throw new InvalidDataException("Invalid fixed source thresholds");
        int[] caps=[5186544,9076452,12966360,15559632,12966360];
        Need(AradRoster.CapsuleExp==50000&&AradRoster.CapsuleLimit==10000&&tables.Length==5);
        Need(tables.Select((table,index)=>table.Length==49&&table[^1]==caps[index]).All(v=>v));
        ulong digest=14695981039346656037UL;
        void Add(int value)
        {
            uint bits=unchecked((uint)value);
            for(int shift=0;shift<32;shift+=8)digest=unchecked((digest^(byte)(bits>>shift))*1099511628211UL);
        }

        int cases=0;
        for(int grade=0;grade<=6;grade++)
        {
            int[] table=grade is >=1 and <=5?tables[grade-1]:[];
            var samples=new SortedSet<int>{int.MinValue,-1,0,1,int.MaxValue};
            foreach(var threshold in table)
                foreach(var offset in new[]{-1,0,1})samples.Add(threshold+offset);
            if(table.Length!=0)
                foreach(var offset in new[]{-1,0,1})samples.Add(table[^1]-50000+offset);
            foreach(int exp in samples)
            {
                int level=AradRoster.Level(grade,exp);
                Need(level==1+table.Count(threshold=>threshold<=Math.Max(0,exp)));
                int distance=-1,steps=-1;
                if(table.Length!=0&&exp>=0&&exp<=table[^1])
                {
                    distance=table[^1]-exp;
                    // Pure derivation of the original nonredundancy inequality.
                    steps=distance==0?0:Math.Min(AradRoster.CapsuleLimit,1+(distance-1)/AradRoster.CapsuleExp);
                }
                foreach(int v in new[]{grade,exp,level,distance,steps})Add(v);
                cases++;
            }
        }
        Need(cases==785&&digest==0x68a07375ea4c3c4fUL);
        Console.WriteLine($"CSHARP_ARAD_CAPSULE_BOUNDARY_PASS cases={cases} digest={digest:x16} no-state=true no-db=true");
    }
}
