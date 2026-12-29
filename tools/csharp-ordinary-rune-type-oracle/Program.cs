// Pure original static rune/talisman type observation. A range label alone
// does not establish a known item, current ownership, usable slot or skill.
// No real item, equip, move, creation, award, role or persistence.
using FreshRoot;
using System.IO.Compression;
using System.Text.Json;

const string Pin="68d38fbd5e2a26e6cbef6a500325a27299ddac1f";
void Need(bool condition){if(!condition)throw new InvalidDataException("Original ordinary rune type observation");}
if(args.Length==2&&args[0]=="--reroll-shape")
{
    Need(Environment.GetEnvironmentVariable("SOURCE_COMMIT")==Pin);
    RerollShapeObservation.Run(args[1],Pin);
    return;
}
if(args.Length==2&&args[0]=="--upgrade")
{
    Need(Environment.GetEnvironmentVariable("SOURCE_COMMIT")==Pin);
    UpgradeObservation.Run(args[1],Pin);
    return;
}
Need(args.Length==2&&Environment.GetEnvironmentVariable("SOURCE_COMMIT")==Pin);
using var sourceResource=typeof(RuneBook).Assembly.GetManifestResourceStream("FreshRoot.rune-book.json.gz")!;
using var sourceStream=new GZipStream(sourceResource,CompressionMode.Decompress);
using var sourceDoc=JsonDocument.Parse(sourceStream);
var known=sourceDoc.RootElement.GetProperty("Items").EnumerateArray()
    .ToDictionary(row=>row[0].GetUInt32(),row=>row[1].GetInt32());
Need(known.Count==17972&&known.Values.All(family=>family is >=0 and <=2));
byte[] oldBytes=Convert.FromBase64String(File.ReadAllText(args[0]));
using var oldStream=new GZipStream(new MemoryStream(oldBytes),CompressionMode.Decompress);
using var oldDoc=JsonDocument.Parse(oldStream);
var old=oldDoc.RootElement.GetProperty("Entries").EnumerateArray()
    .ToDictionary(row=>row[0].GetUInt32(),row=>row[1].GetInt32());
Need(oldDoc.RootElement.GetProperty("SourceCommit").GetString()==Pin&&
    old.Count==known.Count&&known.All(pair=>old.TryGetValue(pair.Key,out int family)&&family==pair.Value));
using var medal=JsonDocument.Parse(File.ReadAllBytes(args[1]));
var modern=medal.RootElement.GetProperty("ModernTalismans").EnumerateArray().Select(row=>row.GetUInt32()).ToHashSet();
Need(medal.RootElement.GetProperty("SourceCommit").GetString()==Pin&&modern.Count==48);
var ranges=new (uint Start,uint End)[]{
    (10321814,10321833),(10324860,10324899),(10600191,10601510),
    (10601706,10607570),(10607586,10612565),(10612806,10616875),
    (10616896,10617155),(10617436,10617695),
    (100400000,100400000),(100400002,100400611),(100400617,100401470),
    (400400000,400400999)
};
var probes=new SortedSet<uint>(known.Keys);
foreach(var (start,end) in ranges)
{
    for(uint item=start;item<=end;item++)probes.Add(item);
    probes.Add(start-1);probes.Add(end+1);
}
foreach(uint item in new uint[]{0,uint.MaxValue,399999999,400000000,400000001})probes.Add(item);
ulong digest=14695981039346656037UL;
void Add(uint value)
{
    for(int shift=0;shift<32;shift+=8)digest=unchecked((digest^(byte)(value>>shift))*1099511628211UL);
}
int knownRune=0,knownStone=0,knownOther=0,typeOnlyRune=0,typeOnlyStone=0,unknownNeither=0;
var actualModern=new HashSet<uint>();
foreach(uint item in probes)
{
    var source=RuneBook.Find(item);
    bool inCatalog=known.TryGetValue(item,out int family);
    Need((source!=null)==inCatalog&&(!inCatalog||source!.Family==family));
    bool rune=CharStore.IsRune(item),stone=CharStore.IsTalisman(item);
    Need(!(rune&&stone));
    if(inCatalog)
    {
        if(rune)knownRune++;else if(stone)knownStone++;else knownOther++;
    }
    else
    {
        // The original broad legacy type range can include an absent row.
        // That is deliberately counted separately, never converted to an
        // item record or an equip/possession qualification.
        if(rune)typeOnlyRune++;else if(stone)typeOnlyStone++;else unknownNeither++;
    }
    if(stone&&item>=400400000&&item<400401000)actualModern.Add(item);
    Add(item);Add(inCatalog?1u:0u);Add(inCatalog?(uint)family:uint.MaxValue);
    Add(rune?1u:0u);Add(stone?1u:0u);
}
Need(knownRune+knownStone+knownOther==known.Count&&actualModern.SetEquals(modern)&&
    known.Count+typeOnlyRune+typeOnlyStone+unknownNeither==probes.Count&&
    !CharStore.IsRune(0)&&!CharStore.IsTalisman(0));
Console.WriteLine($"CSHARP_ORDINARY_RUNE_TYPE_PURE_PASS known={known.Count} probes={probes.Count} knownRune={knownRune} knownStone={knownStone} knownOther={knownOther} typeOnlyRune={typeOnlyRune} typeOnlyStone={typeOnlyStone} unknownNeither={unknownNeither} modern={actualModern.Count} digest={digest:x16}");
