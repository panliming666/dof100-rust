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

// Read the fixed ordinary tool's exact decimal coefficient only; no Recover
// invocation, random EXP, or extraction is part of this detached proof.
var extraction=(Dictionary<(int,int),(uint,decimal)>)type.GetField("Extraction",Private)!.GetValue(null)!;
int extractorCases=0;
uint ExtractorCount(int rarity,int sale,int original)
{
    if(!extraction.TryGetValue((2600463,rarity),out var entry))throw new InvalidOperationException("extractor-rate");
    int chosen=price(sale,original);
    return (uint)Math.Max(1m,decimal.Floor(chosen*entry.Item2/150m));
}
void ExtractorCase(int rarity,int sale,int original,uint expected)
{
    if(ExtractorCount(rarity,sale,original)!=expected)throw new InvalidOperationException("extractor-count");
    extractorCases++;
}
foreach(var (rarity,scale) in new (int Rarity,int Scale)[]{(0,110),(1,220),(2,330),(3,440),(5,400),(6,440)})
{
    if(!extraction.TryGetValue((2600463,rarity),out var entry)||entry.Item2!=scale/10000m)
        throw new InvalidOperationException("extractor-scale");
    ExtractorCase(rarity,1_500_000,0,(uint)scale);
    int threshold=(3_000_000+scale-1)/scale;
    ExtractorCase(rarity,0,int.MaxValue,1);
    ExtractorCase(rarity,threshold-1,int.MaxValue,1);
    ExtractorCase(rarity,threshold,int.MaxValue,2);
    ExtractorCase(rarity,-1,1_500_000,(uint)scale);
    ExtractorCase(rarity,-1,-1,1);
    ExtractorCase(rarity,-1,0,1);
    ExtractorCase(rarity,int.MaxValue,0,(uint)((long)int.MaxValue*scale/1_500_000));
}
ExtractorCase(3,int.MaxValue,0,629_928);
foreach(int rarity in new[]{-1,4,7,8})
    if(extraction.ContainsKey((2600463,rarity)))throw new InvalidOperationException("extractor-unsupported");
if(extractorCases!=49)throw new InvalidOperationException("extractor-cases");
Console.WriteLine("CSHARP_EXPERT_ALCHEMY_EXTRACTOR_ESTIMATE_PASS tool=2600463 rates=6 cases=49 unsupported=4 detached=1");
