using System.Security.Cryptography;
using System.Text.Json;
using FreshRoot;

const string Pin = "68d38fbd5e2a26e6cbef6a500325a27299ddac1f";
if (args.Length != 0 || Environment.GetEnvironmentVariable("SOURCE_COMMIT") != Pin)
    throw new InvalidDataException("Fixed source commitment required");

static void Require(bool condition, string category)
{
    if (!condition) throw new InvalidDataException("Skill pure check failed: " + category);
}

// Synthetic read-only projections. A level value is only a calculator input;
// no account, role, level progression, learning, quest or payment is created.
using var digest = IncrementalHash.CreateHash(HashAlgorithmName.SHA256);
int cases = 0;
foreach (int job in new[] { 0, 9 })
foreach (int level in new[] { 1, 49, 50, 51, 99, 100 })
{
    var row = new CharRow(1, "synthetic", 0, "Local", level, job,
        JsonSerializer.Serialize(new { level, grow_type = 0, skills = Array.Empty<int[]>(),
            sp_spent = 0, completed_quests = Array.Empty<uint>() }));
    string original = row.StateJson;
    var skills = CharStore.GetSkills(row);
    var grow = CharStore.GetGrowType(row);
    int awakening = FixedSkillLevels.Awakening(row.Job, grow);
    Require(awakening == 0, "unadvanced projection");
    Require(skills.Count > 0 && skills.Values.Select(s => s.Slot).Distinct().Count() == skills.Count, "ordinary display slots");
    var display = skills.OrderBy(pair => pair.Value.Slot)
        .Select(pair => (pair.Value.Slot, pair.Key,
            FixedSkillLevels.Rank(pair.Key, pair.Value.Level, awakening, level, false))).ToArray();
    long sp = CharStore.AvailableSp(row);
    int tp = CharStore.AvailableTp(row);
    Require(tp == Math.Max(0, level - 49), "natural TP only");
    Require(CharStore.GetCompletedQuests(row).Count == 0 && CharStore.SkillCommands(row).Count == 0, "no earned receipt or custom state");
    Require(row.StateJson == original, "read-only state");
    var payload = Packets.BuildSkillInfo(checked((int)sp), display, tp, CharStore.SkillCommands(row));
    // Only a digest of synthetic output is returned, never serialized content.
    digest.AppendData(payload);
    cases++;
}
Console.WriteLine($"CSHARP_SKILL_PURE_PREFLIGHT_PASS cases={cases} sha256={Convert.ToHexString(digest.GetHashAndReset()).ToLowerInvariant()} read-only=true no-db=true");
