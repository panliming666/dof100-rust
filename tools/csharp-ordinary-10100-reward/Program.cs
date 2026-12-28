using System.IO.Compression;
using System.Security.Cryptography;
using System.Text.Json;
using FreshRoot;

// Read-only source metadata for one ordinary side task. No store, account,
// network, accepted/ready/completed state or reward application is created.
const string Pin = "68d38fbd5e2a26e6cbef6a500325a27299ddac1f";
const uint Quest = 10100;

static void Need(bool ok)
{
    if (!ok) throw new InvalidDataException("Unexpected original ordinary reward rule");
}

Need(args.Length == 1 && Environment.GetEnvironmentVariable("SOURCE_COMMIT") == Pin);
using var raw = typeof(QuestRewards).Assembly.GetManifestResourceStream("FreshRoot.quest-rewards.json.gz")
    ?? throw new InvalidDataException("Original reward resource missing");
using var gzip = new GZipStream(raw, CompressionMode.Decompress);
using var data = JsonDocument.Parse(gzip);
var root = data.RootElement;
var entry = root.GetProperty("Quests").GetProperty(Quest.ToString()).Deserialize<QuestRewards.QuestEntry>()
    ?? throw new InvalidDataException("Original reward entry missing");
// Confirm this is the original ordinary level-scaled, zero-item reward.
Need(entry.Lv == 17 && entry.Exp > 0 && entry.Ign == 1 && entry.Epic == 0 && entry.Gold == 0);
Need(entry.Fix != null && entry.Fix.All(c => c.Length >= 4 && (c[0] <= 0 || c[1] <= 0)));
Need(entry.Sel != null && entry.Sel.Length == 0);
Need(EpicQuests.ClearObjective(Quest) is not { Percent: > 0 });

static string Digest(JsonElement value) =>
    Convert.ToHexString(SHA256.HashData(JsonSerializer.SerializeToUtf8Bytes(value))).ToLowerInvariant();

// Resolve is a pure original reward calculation for a detached numeric
// level sample only. The empty row contains no identity or task progress.
// No completion, eligibility decision, mutation or gameplay is executed.
var samples = Enumerable.Range(17, 83).Select(level =>
{
    var sample = new CharRow(0, "", 0, "", level, 0, "{}");
    var resolved = QuestRewards.Resolve(sample, Quest, 0)
        ?? throw new InvalidDataException("Original reward calculation failed");
    Need(resolved.Items.Count == 0 && sample.StateJson == "{}");
    return new { Level = level, resolved.Exp, resolved.Gold, Items = 0 };
}).ToArray();
using var target = new FileStream(Path.GetFullPath(args[0]), FileMode.CreateNew, FileAccess.Write, FileShare.None);
JsonSerializer.Serialize(target, new
{
    SourceCommit = Pin,
    Quest,
    Entry = entry,
    ExpTableSha256 = Digest(root.GetProperty("ExpTable")),
    GoldTableSha256 = Digest(root.GetProperty("GoldTable")),
    Samples = samples
});
Console.WriteLine("CSHARP_ORDINARY_10100_REWARD_METADATA_PASS samples=83 items=0 no-state=true");
