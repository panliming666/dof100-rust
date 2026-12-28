using System.IO.Compression;
using System.Security.Cryptography;
using System.Text.Json;
using FreshRoot;

// Pure fixed-source observations only. No account, character authority,
// accepted/ready/completed state, store, network, or reward application.
const string Pin = "68d38fbd5e2a26e6cbef6a500325a27299ddac1f";
uint[] quests = [3100, 3101];

static void Need(bool ok)
{
    if (!ok) throw new InvalidDataException("Unexpected original ordinary meeting rule");
}
static string Digest(JsonElement value) =>
    Convert.ToHexString(SHA256.HashData(JsonSerializer.SerializeToUtf8Bytes(value))).ToLowerInvariant();

Need(args.Length == 1 && Environment.GetEnvironmentVariable("SOURCE_COMMIT") == Pin);
var source = typeof(QuestRewards).Assembly;
using var raw = source.GetManifestResourceStream("FreshRoot.quest-rewards.json.gz")
    ?? throw new InvalidDataException("Original reward resource missing");
using var gzip = new GZipStream(raw, CompressionMode.Decompress);
using var rewards = JsonDocument.Parse(gzip);
using var catalogRaw = source.GetManifestResourceStream("FreshRoot.quest-catalog.json")
    ?? throw new InvalidDataException("Original quest resource missing");
using var catalog = JsonDocument.Parse(catalogRaw);
var root = rewards.RootElement;
var entries = quests.Select(quest =>
{
    var definition = catalog.RootElement.EnumerateArray().Single(q => q.GetProperty("Id").GetUInt32() == quest);
    Need(definition.GetProperty("Min").GetInt32() == 30
        && definition.GetProperty("Grade").GetString() == "`[side]`"
        && definition.GetProperty("Previous").GetArrayLength() == 0
        && definition.GetProperty("Excluded").GetArrayLength() == 0
        && definition.GetProperty("Chain").GetInt32() == 0);
    Need(!LevelStory.EventStep(quest) && NpcQuests.Destination(quest) == 2
        && NpcFavorCN.HasOriginalLocation(2)
        && NpcFavorCN.OwnerAt(2,38,1) == 2 && NpcFavorCN.OwnerAt(2,68,0) == 2
        && NpcFavorCN.OwnerAt(2,38,0) == 0);
    var entry = root.GetProperty("Quests").GetProperty(quest.ToString()).Deserialize<QuestRewards.QuestEntry>()
        ?? throw new InvalidDataException("Original reward entry missing");
    Need(entry.Lv == 30 && entry.Exp == 41258 && entry.Diff == 30
        && entry.Epic == 0 && entry.Ign == 0 && entry.Gold == 0
        && entry.Fix.Length == 0 && entry.Sel.Length == 0
        && EpicQuests.ClearObjective(quest) is not { Percent: > 0 });
    var samples = Enumerable.Range(30, 70).Select(level =>
    {
        var sample = new CharRow(0,"",0,"",level,0,"{}");
        var calculated = QuestRewards.Resolve(sample,quest,0)
            ?? throw new InvalidDataException("Original reward calculation failed");
        Need(calculated.Exp == 41258 && calculated.Gold == 1512
            && calculated.Items.Count == 0 && sample.StateJson == "{}");
        return new { Level = level, calculated.Exp, calculated.Gold, Items = 0 };
    }).ToArray();
    return new { Quest = quest, MinLevel = 30, Destination = 2, Entry = entry, Samples = samples };
}).ToArray();
using var target = new FileStream(Path.GetFullPath(args[0]), FileMode.CreateNew, FileAccess.Write, FileShare.None);
JsonSerializer.Serialize(target,new {
    SourceCommit = Pin,
    ExpTableSha256 = Digest(root.GetProperty("ExpTable")),
    GoldTableSha256 = Digest(root.GetProperty("GoldTable")),
    Locations = new[] {new[]{38,1},new[]{68,0}},
    Entries = entries
});
Console.WriteLine("CSHARP_ORDINARY_3100_3101_REWARD_METADATA_PASS quests=2 samples=140 items=0 no-state=true");
