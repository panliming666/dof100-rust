using System.Reflection;
using System.Text;
using System.Text.Json;
using System.Text.RegularExpressions;
using FreshRoot;

const string sourceCommit = "c1a8d2be81b08db83ca07f8595bc9188253f1f09";
if (args.Length == 2 && args[0] == "--source")
{
    try { await NativeTitleBeadSourceOracle.Run(args[1]); }
    catch (Exception error)
    {
        Console.Error.WriteLine("FIXTURE_CHECKPOINT title_bead_source_failed index=0");
        Console.Error.WriteLine("Source exception type: " + error.GetType().Name);
        Environment.ExitCode = 1;
    }
    return;
}
if (args.Length != 2 || args[0] != "--metadata") throw new ArgumentException("Expected --metadata and output path");
if (Environment.GetEnvironmentVariable("SOURCE_COMMIT") != sourceCommit) throw new InvalidDataException("Title bead source commitment");
string rustCommit = Environment.GetEnvironmentVariable("RUST_COMMIT") ?? "";
if (!Regex.IsMatch(rustCommit, "^[a-f0-9]{40}$")) throw new InvalidDataException("Rust commitment");
Encoding.RegisterProvider(CodePagesEncodingProvider.Instance);
var raw = (Dictionary<ushort, (int Count, int Weight)[]>)typeof(TitleRolls)
    .GetField("Options", BindingFlags.Static | BindingFlags.NonPublic)!.GetValue(null)!;
var weights = raw.ToDictionary(pair => pair.Key, pair => pair.Value.Select(row => new[] { row.Count, row.Weight }).ToArray());
var beads = Enumerable.Range(0, 32).Select(index =>
{
    long item = 490710808L + index; var bead = DirectBeads.Find(item) ?? throw new InvalidDataException("Original title bead absent");
    var category = CharStore.CategoryRange(item);
    return new { Item = item, Table = TitleRolls.Table(item), bead.Card, bead.Parts, bead.MinRarity, bead.CoolTime,
        Event = FestivalSupplies.EventOf(item), Start = category.Start, End = category.End };
}).ToArray();
var targets = new long[] { 400330435, 400330436, 400330434, 400330437, 0 }.Select(item =>
{
    var category = CharStore.CategoryRange(item);
    return new { Item = item, Allowed = DirectBeads.TargetAllowed(490710808, item),
        Part = EquipmentMetadata.WornSlot(item), Enchantable = WeaponCraftCN.AllowEnchant(item),
        Start = category.Start, End = category.End };
}).ToArray();
var projections = new List<object>();
foreach (byte list in new byte[] { 0, 3 })
foreach (var (table, option, card) in new (ushort Table, ushort Option, uint Card)[] {
    (10001,1,0),(30016,61,0),(ushort.MaxValue,ushort.MaxValue,0),
    (0,1,0),(10001,0,0),(0,0,0),(10001,1,1),(10001,1,490706080)
})
{
    int part = EquipmentMetadata.WornSlot(400330435);
    int slot = list == 0 ? 9 : CharStore.ActorSlotForEquipSlot(part);
    int key = list == 0 ? 9 : 65536 + part;
    var craft = new CharStore.CraftState(400330435, EnchantCard: card, TitleTable: table, TitleOption: option);
    var body = new byte[156]; body[0] = list; BitConverter.GetBytes((ushort)1).CopyTo(body, 1);
    BitConverter.GetBytes((ushort)slot).CopyTo(body, 3); BitConverter.GetBytes(400330435u).CopyTo(body, 5);
    BitConverter.GetBytes(1u).CopyTo(body, 9);
    Packets.ApplyCraftAttributes(body, 3, key, new() { [key] = craft }, new());
    projections.Add(new { List = list, Slot = slot, Key = key, State = craft, Body = body, CardVisible = ModCatalog.ShowCard(card) });
}
var plain = new CharStore.CraftState(400330435, TitleTable: 10001, TitleOption: 1);
var array = plain with { Emblems = new uint[] { 1 } };
var empty = plain with { Emblems = Array.Empty<uint>() };
var fusion = plain with { Fusion = new CharStore.FusionPart(400330435, array, null, null, "") };
var craftChanges = new List<object>();
foreach (var (name, before, after) in new (string Name, CharStore.CraftState Before, CharStore.CraftState After)[] {
    ("same-title",plain,plain), ("new-option",plain,plain with {TitleOption=2}),
    ("new-table",plain,plain with {TitleTable=30016}), ("clear-title",plain,plain with {TitleTable=0,TitleOption=0}),
    ("same-hidden-card",plain with {EnchantCard=1},plain with {EnchantCard=1}),
    ("reparsed-emblems",array,array), ("reparsed-empty-emblems",empty,empty), ("reparsed-fusion",fusion,fusion)
})
{
    string a = JsonSerializer.Serialize(new { equipment_craft = new Dictionary<int, CharStore.CraftState> { [9] = before } });
    string b = JsonSerializer.Serialize(new { equipment_craft = new Dictionary<int, CharStore.CraftState> { [9] = after } });
    var old = CharStore.GetCraftState(new CharRow(1,"",0,"",1,0,a)).GetValueOrDefault(9);
    var next = CharStore.GetCraftState(new CharRow(1,"",0,"",1,0,b)).GetValueOrDefault(9);
    // SendCraftChangesAsync reparses both records before the C# record != check.
    craftChanges.Add(new { Name = name, Before = JsonSerializer.Deserialize<JsonElement>(a), After = JsonSerializer.Deserialize<JsonElement>(b), Changed = old != next });
}
if (beads.Any(row => row.Table == 0 || !weights.ContainsKey(row.Table)) || weights.Count != 32)
    throw new InvalidDataException("Original title bead tables");
string output = Path.GetFullPath(args[1]); Directory.CreateDirectory(Path.GetDirectoryName(output)!);
File.WriteAllBytes(output, JsonSerializer.SerializeToUtf8Bytes(new {
    Schema = 1, SourceCommit = sourceCommit, RustCommit = rustCommit, Beads = beads, Options = weights, Targets = targets,
    InternalTitleSlot = EquipmentMetadata.WornSlot(400330435),
    ActorTitleSlot = CharStore.ActorSlotForEquipSlot(EquipmentMetadata.WornSlot(400330435)),
    Projections = projections, CraftChanges = craftChanges
}));
Console.WriteLine($"CSHARP_TITLE_BEAD_METADATA_PASS beads={beads.Length} tables={weights.Count} projections={projections.Count} changes={craftChanges.Count} source=c1a8d2");
