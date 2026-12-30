using System.Text.Json;
using System.Text.RegularExpressions;
using FreshRoot;

// Exact fixed-source callback, not a GmApplication request, account/role
// operation, equip, item generation or database lookup.
const string Pin="fd72e69992bcdf9cf46257469944832420df8a28";
static void Need(bool ok,string stage){if(!ok)throw new InvalidDataException("Original static item options: "+stage);}
Need(args.Length==1 && Environment.Version.Major==10 && Environment.GetEnvironmentVariable("SOURCE_COMMIT")==Pin,"fixed source");
string rust=Environment.GetEnvironmentVariable("RUST_COMMIT")??"";
Need(Regex.IsMatch(rust,"^[a-f0-9]{40}$"),"fixed native reference");
Need(Environment.GetEnvironmentVariable("CN100_MYSQL_CONNECTION")==null,"no database configured");
string output=Path.GetFullPath(args[0]);
Need(Path.GetFileName(output)=="source.json"&&Path.GetFileName(Path.GetDirectoryName(output)!).StartsWith("g041-item-options-")&&!File.Exists(output),"exclusive static source receipt");

// Only known original static metadata IDs, with corresponding existing Rust
// weapon/nonweapon/medal/mailbox catalog evidence. No arbitrary ID guessing.
(int Item,int Slot,string Kind)[] known=[
    (101011020,11,"wear"),(100160672,12,"wear"),(100060745,13,"wear"),
    (100210696,14,"wear"),(100110732,15,"wear"),(100260712,16,"wear"),
    (2681077,17,"title"),(100345233,18,"wear"),(100353394,19,"wear"),
    (100390321,20,"wear"),(100301117,21,"wear"),(100312827,22,"wear"),
    (100322706,23,"wear"),(100380017,32,"medal"),(10193,13,"wear")
];
Need(known.Select(x=>x.Item).Distinct().Count()==known.Length,"exact unique original catalogue items");
var options=new List<JsonElement>();
string[] attrs=["强化","力量","智力","体力","精神"];
foreach(var row in known)
{
    if(row.Kind=="wear")Need(EquipmentMetadata.WornSlot(row.Item)==row.Slot,"actual pinned wear resource membership");
    else if(row.Kind=="title")Need(GiftCatalog.IsTitle(row.Item),"actual pinned title resource membership");
    else Need(MedalDaphne.Data.Value.Flags.ContainsKey(row.Item),"actual pinned medal resource membership");
    // Direct actual read-only static source callback, no owner or target.
    var actual=JsonSerializer.SerializeToElement(CharStore.ItemOptions(row.Item));
    Need(actual.ValueKind==JsonValueKind.Object&&actual.EnumerateObject().Select(p=>p.Name).ToHashSet().SetEquals(["itemId","canEdit","slot","maxLevel","attributes"]),"exact source typed response");
    Need(actual.GetProperty("itemId").GetInt64()==row.Item&&actual.GetProperty("slot").GetInt32()==row.Slot&&actual.GetProperty("canEdit").GetBoolean()==(row.Slot is >=11 and <=23 and not 17),"actual source static slot and option membership");
    Need(actual.GetProperty("maxLevel").GetInt32()==31&&actual.GetProperty("attributes").EnumerateArray().Select(v=>v.GetString()).SequenceEqual(attrs),"actual source static option list");
    options.Add(actual);
}
using var file=new FileStream(output,FileMode.CreateNew,FileAccess.Write,FileShare.None);
JsonSerializer.Serialize(file,new{SourceCommit=Pin,RustCommit=rust,Scope="original-static-item-options-fixed-public-metadata",Options=options,NoDatabase=true,NoActor=true,NoMutation=true});
Console.WriteLine("CSHARP_G041_ITEM_OPTIONS_PASS fixed_valid_items=15 exact_static_options=true no_db=true no_actor=true no_mutation=true");
