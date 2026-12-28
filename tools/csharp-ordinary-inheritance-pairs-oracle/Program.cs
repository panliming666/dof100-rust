// Original static ordinary inheritance family observation.
// No equipment instance, role, transfer, purchase, fee, or eligibility grant.
using FreshRoot;
using System.Buffers.Binary;
using System.IO.Compression;
using System.Reflection;

const string Pin="68d38fbd5e2a26e6cbef6a500325a27299ddac1f";
void Need(bool condition){if(!condition)throw new InvalidDataException("Original inheritance pair observation");}
Need(args.Length==1&&Environment.GetEnvironmentVariable("SOURCE_COMMIT")==Pin);
var field=typeof(EquipmentInheritance).GetField("Groups",BindingFlags.Static|BindingFlags.NonPublic)!;
var groups=(Dictionary<long,int>)field.GetValue(null)!;
Need(groups.Count==2290);
var known=groups.OrderBy(pair=>pair.Key).ToArray();
byte[] packed=Convert.FromBase64String(File.ReadAllText(args[0]));
using var zipped=new GZipStream(new MemoryStream(packed),CompressionMode.Decompress);
using var output=new MemoryStream();
zipped.CopyTo(output);
byte[] raw=output.ToArray();
Need(raw.Length==13740);
var normal=new Dictionary<long,bool>();
int allowed=0,negative=0,positive=0;
for(int i=0;i<known.Length;i++)
{
    var (item,family)=known[i];
    bool ordinary=RemodelCN.Group(item)==0&&!PcRoomRental.IsRental(item)&&!PrivilegeRentals.Contains(item);
    Need(item>0&&item<=uint.MaxValue&&family!=0&&Math.Abs(family)<=48&&
        BinaryPrimitives.ReadUInt32LittleEndian(raw.AsSpan(i*6,4))==item&&
        unchecked((sbyte)raw[i*6+4])==family&&raw[i*6+5]==(ordinary?1:0));
    normal.Add(item,ordinary);
    if(ordinary)allowed++;
    if(family<0)negative++;else positive++;
}
Need(allowed==1562&&negative+positive==known.Length);
ulong digest=14695981039346656037UL;
void Add(uint value)
{
    for(int shift=0;shift<32;shift+=8)digest=unchecked((digest^(byte)(value>>shift))*1099511628211UL);
}
int cases=0,same=0,ordinarySame=0,negativeDonors=0,sameTemplate=0;
foreach(var (material,materialFamily) in known)
    foreach(var (receiver,receiverFamily) in known)
    {
        // SamePart is a static family classification, not authority to
        // inherit. The two static exclusions are likewise not held-instance
        // validation, legal state, payment or evidence of an actual action.
        bool actual=EquipmentInheritance.SamePart(material,receiver);
        Need(actual==(receiverFamily>0&&Math.Abs(materialFamily)==receiverFamily));
        bool ordinary=actual&&normal[material]&&normal[receiver];
        if(actual){same++;if(materialFamily<0)negativeDonors++;}
        if(ordinary)ordinarySame++;
        if(actual&&material==receiver)sameTemplate++;
        Add(checked((uint)material));Add(checked((uint)receiver));
        Add(actual?1u:0u);Add(ordinary?1u:0u);
        cases++;
    }
Need(cases==5244100&&sameTemplate==positive&&
    !EquipmentInheritance.SamePart(0,known[0].Key)&&!EquipmentInheritance.SamePart(known[0].Key,0));
Console.WriteLine($"CSHARP_ORDINARY_INHERITANCE_PAIRS_PURE_PASS templates={known.Length} eligible={allowed} positive={positive} negative={negative} pairs={cases} same={same} ordinarySame={ordinarySame} negativeDonors={negativeDonors} sameTemplate={sameTemplate} unknown=2 digest={digest:x16}");
