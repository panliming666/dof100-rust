// Original static milestone level column and detached interval reference.
// No ClaimLevelRewards call, prices, wallet, unit or state mutation.
using System.Reflection;
using FreshRoot;

internal static class AradMilestoneObservation
{
    internal static void Run()
    {
        static void Need(bool ok)
        {
            if(!ok)throw new InvalidDataException("Original Arad milestone interval observation");
        }
        static int[][] ReadTable(string name)
        {
            var field=typeof(AradRoster).GetField(name,BindingFlags.Static|BindingFlags.NonPublic)
                ??throw new InvalidDataException("Missing fixed source table");
            return (int[][]?)field.GetValue(null)??throw new InvalidDataException("Invalid fixed source table");
        }
        int[] labels=ReadTable("Rewards").Select(row=>row[0]).ToArray();
        Need(labels.SequenceEqual(new[]{10,20,30,40,50}));
        var thresholds=ReadTable("Thresholds");
        Need(thresholds.Length==5&&thresholds.All(row=>row.Length==49));
        for(int grade=1;grade<=5;grade++)
            for(int level=1;level<=50;level++)
                Need(AradRoster.Level(grade,level==1?0:thresholds[grade-1][level-2])==level);
        ulong digest=14695981039346656037UL;
        void Add(int value)
        {
            uint bits=unchecked((uint)value);
            for(int shift=0;shift<32;shift+=8)digest=unchecked((digest^(byte)(bits>>shift))*1099511628211UL);
        }
        var levels=new[]{int.MinValue}.Concat(Enumerable.Range(0,52)).Append(int.MaxValue);
        var markers=new[]{int.MinValue,-1}.Concat(Enumerable.Range(0,52)).Append(int.MaxValue);
        int cases=0;
        for(int grade=0;grade<=6;grade++)
            foreach(int level in levels)
                foreach(int marker in markers)
                {
                    // Only the source's ordered crossed labels, never a payable award.
                    int[]? interval=null;
                    if(grade is >=1 and <=5 && level is >=1 and <=50)
                        interval=labels.Where(label=>label>marker&&label<=level).ToArray();
                    foreach(int v in new[]{grade,level,marker,interval?.Length??-1})Add(v);
                    if(interval!=null)foreach(int label in interval)Add(label);
                    cases++;
                }
        Need(cases==20790&&digest==0x2983d054f1991e79UL);
        Console.WriteLine($"CSHARP_ARAD_MILESTONE_INTERVAL_PASS cases={cases} digest={digest:x16} no-state=true no-db=true");
    }
}
