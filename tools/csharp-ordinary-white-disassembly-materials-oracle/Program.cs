// Original ordinary grade-zero disassembly material *classification* only.
// This deliberately never invokes the base random-yield or transaction
// methods, creates an item, consumes a role's gear, or grants authority.
using FreshRoot;
using System.IO.Compression;
using System.Text.Json;

const string Pin="68d38fbd5e2a26e6cbef6a500325a27299ddac1f";
void Need(bool condition){if(!condition)throw new InvalidDataException("Original white disassembly material observation");}
Need(args.Length==0&&Environment.GetEnvironmentVariable("SOURCE_COMMIT")==Pin);
using var metaResource=typeof(EquipmentMetadata).Assembly.GetManifestResourceStream("FreshRoot.equipment-meta.json.gz")!;
using var metaStream=new GZipStream(metaResource,CompressionMode.Decompress);
var metadata=JsonSerializer.Deserialize<Dictionary<long,int[]>>(metaStream)!;
var noDraw=new NoDrawRandom();
for(int level=1;level<=100;level++)
    foreach(bool own in new[]{false,true})
        Need(DisassemblyMaterials.Extra(0,level,own,noDraw)==0);
ulong digest=14695981039346656037UL;
void Add(uint value)
{
    for(int shift=0;shift<32;shift+=8)digest=unchecked((digest^(byte)(value>>shift))*1099511628211UL);
}
int white=0,ordinary=0,notGear=0,restricted=0,soul=0,noSoul=0;
foreach(long candidate in metadata.Keys.Order())
{
    if(candidate<=0||candidate>=uint.MaxValue||EquipmentMetadata.Rarity(candidate)!=0)continue;
    white++;
    int level=EquipmentMetadata.Level(candidate),part=EquipmentMetadata.WornSlot(candidate);
    if(level is <1 or >100||part<0||!CharStore.IsKnownEquipment(candidate))
    {
        notGear++;continue;
    }
    if(PcRoomRental.IsRental(candidate)||PrivilegeRentals.Contains(candidate)||
        GiftCatalog.IsNativeCharm(candidate)||RemodelCN.Group(candidate)!=0||
        ModCatalog.Data.Kinds.ContainsKey(candidate)||ModCatalog.Data.Gifts.ContainsKey(candidate))
    {
        restricted++;continue;
    }
    uint item=checked((uint)candidate);
    uint npcExtra=DisassemblyMaterials.Extra(0,level,false,noDraw);
    uint ownedMachineExtra=DisassemblyMaterials.Extra(0,level,true,noDraw);
    uint actualSoul=DisassemblyMaterials.SoulOf(item,0);
    Need(npcExtra==0&&ownedMachineExtra==0&&actualSoul is 0 or 10100115);
    if(actualSoul==0)noSoul++;else soul++;
    Add(item);Add((uint)level);Add((uint)part);Add(actualSoul);Add(npcExtra);Add(ownedMachineExtra);
    ordinary++;
}
Need(ordinary>0&&white==ordinary+notGear+restricted&&ordinary==soul+noSoul);
Console.WriteLine($"CSHARP_ORDINARY_WHITE_DISASSEMBLY_MATERIALS_PURE_PASS white={white} ordinary={ordinary} notGear={notGear} restricted={restricted} soul={soul} noSoul={noSoul} extraLevelChecks=200 randomCalls=0 digest={digest:x16}");

// Grade zero Extra must be a fixed read. The original implementation
// returns before any random selection; prove that, not a seeded draw.
sealed class NoDrawRandom : Random
{
    public override int Next()=>throw new InvalidDataException("Unexpected extra-material draw");
    public override int Next(int maxValue)=>throw new InvalidDataException("Unexpected extra-material draw");
    public override int Next(int minValue,int maxValue)=>throw new InvalidDataException("Unexpected extra-material draw");
    public override double NextDouble()=>throw new InvalidDataException("Unexpected extra-material draw");
}
