using System.Text;
using System.Text.Json;
using System.Text.RegularExpressions;
using FreshRoot;

const string sourceCommit = "c1a8d2be81b08db83ca07f8595bc9188253f1f09";
if (args.Length == 2 && args[0] == "--source")
{
    try { await NativeForestTitleSourceOracle.Run(args[1]); }
    catch (Exception error)
    {
        Console.Error.WriteLine("FIXTURE_CHECKPOINT forest_title_source_failed index=0");
        Console.Error.WriteLine("Source exception type: " + error.GetType().Name);
        Environment.ExitCode = 1;
    }
    return;
}
if (args.Length != 2 || args[0] != "--metadata") throw new ArgumentException("Expected metadata output path");
if (Environment.GetEnvironmentVariable("SOURCE_COMMIT") != sourceCommit) throw new InvalidDataException("Forest source commitment");
string rustCommit = Environment.GetEnvironmentVariable("RUST_COMMIT") ?? "";
if (!Regex.IsMatch(rustCommit, "^[a-f0-9]{40}$")) throw new InvalidDataException("Forest Rust commitment");
Encoding.RegisterProvider(CodePagesEncodingProvider.Instance);
long[] items = Enumerable.Range(0, 63).Select(index => 490710745L + index).Concat(new[] { 490710840L, 490710841L }).ToArray();
var beads = items.Select(item =>
{
    var bead = DirectBeads.Find(item) ?? throw new InvalidDataException("Original fixed title bead absent");
    var category = CharStore.CategoryRange(item);
    return new { Item = item, bead.Card, bead.Parts, bead.MinRarity, bead.CoolTime,
        TitleTable = TitleRolls.Table(item), Event = FestivalSupplies.EventOf(item), Start = category.Start, End = category.End,
        CardVisible = ModCatalog.ShowCard(bead.Card), RequiresAction = FestivalSupplies.RequiresAction(item) };
}).ToArray();
var targets = new long[] { 400330435, 400330436, 400330434, 400330437, 0 }.Select(item =>
{
    var category = CharStore.CategoryRange(item);
    return new { Item = item, Part = EquipmentMetadata.WornSlot(item), Enchantable = WeaponCraftCN.AllowEnchant(item),
        Start = category.Start, End = category.End,
        Allowed = items.Select(bead => DirectBeads.TargetAllowed(bead, item)).ToArray() };
}).ToArray();
var projections = new List<object>();
foreach (long item in items)
foreach (byte list in new byte[] { 0, 3 })
{
    uint card = DirectBeads.Find(item)!.Card;
    int part = EquipmentMetadata.WornSlot(400330435);
    int slot = list == 0 ? 9 : CharStore.ActorSlotForEquipSlot(part);
    int key = list == 0 ? slot : 65536 + part;
    var previous = new CharStore.CraftState(400330435, Type:2, Value:99, Upgrade:11,
        EnchantCard:0, EnchantStage:3, TitleTable:10001, TitleOption:17);
    var next = previous with { EnchantCard=card, EnchantStage=0, TitleTable=0, TitleOption=0 };
    byte[] Body(CharStore.CraftState state)
    {
        var body = new byte[156]; body[0]=list; BitConverter.GetBytes((ushort)1).CopyTo(body,1);
        BitConverter.GetBytes((ushort)slot).CopyTo(body,3); BitConverter.GetBytes(400330435u).CopyTo(body,5);
        BitConverter.GetBytes(1u).CopyTo(body,9);
        Packets.ApplyCraftAttributes(body,3,key,new() { [key]=state },new());
        return body;
    }
    projections.Add(new { Item=item, List=list, Slot=slot, Key=key, Before=previous, After=next, BeforeBody=Body(previous), AfterBody=Body(next) });
}
if (beads.Length != 65 || beads.Any(bead => bead.Card==0 || bead.TitleTable!=0 || bead.Parts!=(1<<17) || bead.MinRarity!=0 || bead.CoolTime!=0) ||
    targets.Any(target => target.Allowed.Distinct().Count()!=1) || projections.Count!=130)
    throw new InvalidDataException("Original fixed title bead catalog");
string output = Path.GetFullPath(args[1]); Directory.CreateDirectory(Path.GetDirectoryName(output)!);
File.WriteAllBytes(output,JsonSerializer.SerializeToUtf8Bytes(new { Schema=1, SourceCommit=sourceCommit, RustCommit=rustCommit,
    Items=items, Beads=beads, Targets=targets, Projections=projections,
    InternalTitleSlot=EquipmentMetadata.WornSlot(400330435), ActorTitleSlot=CharStore.ActorSlotForEquipSlot(EquipmentMetadata.WornSlot(400330435)) }));
Console.WriteLine($"CSHARP_FOREST_TITLE_METADATA_PASS beads={beads.Length} projections={projections.Count} source=c1a8d2");
