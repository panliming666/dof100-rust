// Fixed source-only first ordinary forge quote observation.
// No role creation, weapon, forge operation, energy debit, or state write.
using FreshRoot;
using System.Buffers.Binary;
using System.IO.Compression;
using System.Text.Json;

const string Pin="68d38fbd5e2a26e6cbef6a500325a27299ddac1f";
void Need(bool condition){if(!condition)throw new InvalidDataException("Original first ordinary forge quote");}
Need(args.Length==1&&Environment.GetEnvironmentVariable("SOURCE_COMMIT")==Pin&&
    WeaponCraftCN.Success[0]==10000);
Dictionary<long,int[]> Catalog(string name)
{
    using var resource=typeof(EquipmentMetadata).Assembly.GetManifestResourceStream("FreshRoot."+name)!;
    using var bytes=new GZipStream(resource,CompressionMode.Decompress);
    return JsonSerializer.Deserialize<Dictionary<long,int[]>>(bytes)!;
}
var weapons=Catalog("weapon-craft-cn.json.gz");
var wear=Catalog("wear-sale.json.gz");
var metadata=Catalog("equipment-meta.json.gz");
byte[] packed=Convert.FromBase64String(File.ReadAllText(args[0]));
using var unpacked=new GZipStream(new MemoryStream(packed),CompressionMode.Decompress);
using var buffer=new MemoryStream();
unpacked.CopyTo(buffer);
byte[] raw=buffer.ToArray();
Need(raw.Length==168020);
var old=new Dictionary<long,(byte Minimum,byte Cost)>();
long prior=0;
for(int at=0;at<raw.Length;at+=10)
{
    long first=BinaryPrimitives.ReadUInt32LittleEndian(raw.AsSpan(at,4));
    long last=BinaryPrimitives.ReadUInt32LittleEndian(raw.AsSpan(at+4,4));
    byte minimum=raw[at+8],cost=raw[at+9];
    Need(first>prior&&last>=first&&minimum is >=1 and <=100&&cost is >=1 and <=100);
    for(long item=first;item<=last;item++)Need(old.TryAdd(item,(minimum,cost)));
    prior=last;
}
Need(old.Count==22610);
var detached=new CharRow(1,"synthetic-forge-quote",0,"ForgeQuote",1,0,"{}");
var max=detached with{Level=100};
int known=0;
foreach(long item in weapons.Keys)
{
    if(!wear.ContainsKey(item)||!metadata.ContainsKey(item))continue;
    int quote=WeaponCraftCN.Cost(max,item,0,false);
    if(quote<=0){Need(!old.ContainsKey(item));continue;}
    Need(old.TryGetValue(item,out var row)&&row.Cost==quote);
    known++;
}
Need(known==old.Count);
ulong digest=14695981039346656037UL;
void Add(uint value)
{
    for(int shift=0;shift<32;shift+=8)digest=unchecked((digest^(byte)(value>>shift))*1099511628211UL);
}
int cases=0,quotes=0,rejected=0;
var levels=Enumerable.Range(1,100).Select(level=>detached with{Level=(byte)level}).ToArray();
foreach(var (item,rule) in old.OrderBy(pair=>pair.Key))
{
    for(int level=1;level<=100;level++)
    {
        int actual=WeaponCraftCN.Cost(levels[level-1],item,0,false);
        Need(actual==(level>=rule.Minimum?rule.Cost:0));
        Add(checked((uint)item));Add((uint)level);Add(checked((uint)actual));
        if(actual==0)rejected++;else quotes++;
        cases++;
    }
}
Need(cases==2261000&&cases==quotes+rejected&&
    WeaponCraftCN.Cost(detached,0,0,false)==0&&detached.StateJson=="{}");
Console.WriteLine($"CSHARP_ORDINARY_FORGE_ZERO_QUOTE_PURE_PASS templates={known} levels=100 cases={cases} quoted={quotes} rejected={rejected} unknown=1 digest={digest:x16}");
