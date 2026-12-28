using FreshRoot;
using System.Reflection;

// Read the real pinned source's decimal coefficient table and sale fallback.
// This compares the deterministic base-count formula only. Recover itself is
// not called: its random EXP and any material grants are outside this proof.
if(Environment.GetEnvironmentVariable("SOURCE_COMMIT")!="68d38fbd5e2a26e6cbef6a500325a27299ddac1f")
    throw new InvalidOperationException("source-pin");
const BindingFlags Private=BindingFlags.Static|BindingFlags.NonPublic;
var type=typeof(EquipmentMetadata).Assembly.GetType("FreshRoot.ExpertJobs")!;
var rates=(decimal[,])type.GetField("MachineRates",Private)!.GetValue(null)!;
var price=(Func<int,int,int>)type.GetMethod("RecoveryValue",Private)!.CreateDelegate(typeof(Func<int,int,int>));
if(rates.GetLength(0)!=7||rates.GetLength(1)!=8)throw new InvalidOperationException("source-shape");
ulong digest=14695981039346656037UL;
int cases=0;
void Record(int rank,int rarity,int sale,int original)
{
    int chosen=price(sale,original);
    uint count=(uint)Math.Max(1m,decimal.Floor(chosen*rates[Math.Min(rank,7)-1,rarity]/150m));
    digest=unchecked((digest^count)*1099511628211UL);
    cases++;
}
for(int rank=1;rank<=11;rank++)
    for(int rarity=0;rarity<=7;rarity++)
    {
        for(int sale=0;sale<15000;sale++)Record(rank,rarity,sale,10000);
        foreach(var pair in new (int Sale,int Original)[]{(0,int.MaxValue),(-1,int.MaxValue),(int.MaxValue,0),(-1,-1),(-1,15000),(-1,14999),(-1,15001)})
            Record(rank,rarity,pair.Sale,pair.Original);
    }
if(cases!=1320616||digest!=0x53658f72b3880155UL)throw new InvalidOperationException("source-digest");
Console.WriteLine($"CSHARP_EXPERT_RECOVERY_ESTIMATE_PASS cases={cases} ranks=11 rarity=8 digest={digest:x16}");
