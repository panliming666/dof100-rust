// Pure fixed source quote observations. No role, transaction, item grant,
// repair operation, fee debit, or activity state.
using FreshRoot;
using System.Buffers.Binary;
using System.Reflection;

const string Pin="68d38fbd5e2a26e6cbef6a500325a27299ddac1f";
void Need(bool condition){if(!condition)throw new InvalidDataException("Original ordinary repair quote");}
Need(args.Length==1&&Environment.GetEnvironmentVariable("SOURCE_COMMIT")==Pin);
var field=typeof(RepairCatalog).GetField("Rules",BindingFlags.Static|BindingFlags.NonPublic)!;
var rules=(Dictionary<int,(int Price,int Grade,int Maximum)>)field.GetValue(null)!;
Need(rules.Count==59415&&RepairCatalog.UpgradeMultipliers.Length==108&&
    RepairCatalog.UpgradeMultipliers.All(rate=>rate==1.0f));
byte[] durability=File.ReadAllBytes(Path.Combine(args[0],"DurabilityCatalog.bin"));
byte[] costs=Convert.FromBase64String(File.ReadAllText(Path.Combine(args[0],"RepairCostCatalog.b64")).Trim());
Need(durability.Length==12+rules.Count*6&&costs.Length==rules.Count*5&&
    durability.AsSpan(0,8).SequenceEqual(new byte[]{78,68,82,49,1,0,0,0})&&
    BinaryPrimitives.ReadUInt32LittleEndian(durability.AsSpan(8,4))==rules.Count);
ulong digest=14695981039346656037UL;
void Add32(int value)
{
    for(int shift=0;shift<32;shift+=8) digest=unchecked((digest^(byte)(value>>shift))*1099511628211UL);
}
void Add64(long value)
{
    for(int shift=0;shift<64;shift+=8) digest=unchecked((digest^(byte)(value>>shift))*1099511628211UL);
}
int cases=0;
int baseline=0;
int boundaries=0;
void Observe(int item,int current,byte upgrade,bool quick,long expected=-1)
{
    long value=RepairCatalog.Cost(item,current,upgrade,quick);
    Need(value>=0&&(expected<0||value==expected));
    Add32(item);Add32(current);Add32(upgrade);Add32(quick?1:0);Add64(value);
    cases++;
}
bool[] modes=[false,true];
byte[] upgrades=[107,108,255];
int index=0;
foreach(var (item, rule) in rules.OrderBy(entry=>entry.Key))
{
    int at=12+index*6;
    int costAt=index*5;
    Need(item>0&&rule.Maximum is >=1 and <=100&&rule.Price>=0&&rule.Grade>=0&&
        (long)rule.Price*(rule.Grade+5)<=int.MaxValue&&
        RepairCatalog.Rule(item)==rule&&RepairCatalog.IsRepairable(item)&&
        RepairCatalog.MaxDurability(item)==rule.Maximum&&
        BinaryPrimitives.ReadUInt32LittleEndian(durability.AsSpan(at,4))==item&&
        BinaryPrimitives.ReadUInt16LittleEndian(durability.AsSpan(at+4,2))==rule.Maximum&&
        BinaryPrimitives.ReadUInt32LittleEndian(costs.AsSpan(costAt,4))==rule.Price&&
        costs[costAt+4]==rule.Grade);
    for(int current=0;current<=rule.Maximum;current++)
        foreach(bool quick in modes)
        {
            Observe(item,current,0,quick,current==rule.Maximum?0:-1);
            baseline++;
        }
    foreach(int current in new[]{0,rule.Maximum/2,rule.Maximum})
        foreach(byte upgrade in upgrades)
            foreach(bool quick in modes)
            {
                Observe(item,current,upgrade,quick,RepairCatalog.Cost(item,current,0,quick));
                boundaries++;
            }
    index++;
}
Need(index==rules.Count&&baseline==4481264&&boundaries==1069470&&
    cases==baseline+boundaries&&RepairCatalog.Rule(0)==null&&
    !RepairCatalog.IsRepairable(0)&&RepairCatalog.MaxDurability(0)==0&&
    RepairCatalog.Cost(0,0,0,false)==0&&RepairCatalog.Cost(0,0,255,true)==0);
Console.WriteLine($"CSHARP_ORDINARY_REPAIR_QUOTE_PURE_PASS rules={index} baseline={baseline} boundaries={boundaries} cases={cases} multipliers=108 unknown=1 digest={digest:x16}");
