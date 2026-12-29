using System.Security.Cryptography;
using System.Text.Json;
using FreshRoot;

const string Pin = "68d38fbd5e2a26e6cbef6a500325a27299ddac1f";
if (Environment.GetEnvironmentVariable("SOURCE_COMMIT") != Pin ||
    (args.Length != 0 && (args.Length != 1 || args[0] != "--ordinary-awakening-observed-panel")))
    throw new InvalidDataException("Fixed source commitment required");

static void Require(bool condition, string category)
{
    if (!condition) throw new InvalidDataException("Skill pure check failed: " + category);
}

// Reuse the two already observed original EliteLoadingOracle variant-14
// skill rows, not a complete character or an awakening/learning transaction.
// Both the stored rows and all level/contract cases are detached observations.
if (args.Length == 1)
{
    const int job = 1, first = 67, basic = 174;
    const byte grow = 0x21;
    Require(AwakeningProfiles.Get(job, 1, 2) is { MinLevel: 75 }, "observed source profile");
    Require(FixedSkillLevels.Awakening(job, grow) == first &&
        AwakeningProfiles.SkillFloors(job, grow).Any(r => r.SequenceEqual(new[] { first, 1, 50 })),
        "observed source first-awakening floor");
    using var observedDigest = IncrementalHash.CreateHash(HashAlgorithmName.SHA256);
    int observedCases = 0;
    foreach (int level in new[] { 75, 79, 80, 99, 100 })
    foreach (bool contract in new[] { false, true })
    {
        var row = new CharRow(1, "synthetic", 0, "Local", level, job,
            JsonSerializer.Serialize(new { level, grow_type = grow,
                skills = new[] { new[] { basic, 5, 0 }, new[] { first, 1, 2 } },
                sp_spent = 0, completed_quests = Array.Empty<uint>() }));
        string original = row.StateJson;
        var skills = CharStore.GetSkills(row);
        Require(CharStore.GetGrowType(row) == grow && skills.Count == 2 &&
            skills[basic] == (5, 0) && skills[first] == (1, 2), "existing observation rows");
        Require(SkillBranches.Get(job, first, grow) is { UsesTp: false }, "observed original skill");
        var display = skills.OrderBy(pair => pair.Value.Slot)
            .Select(pair => (pair.Value.Slot, pair.Key,
                FixedSkillLevels.Rank(pair.Key, pair.Value.Level, first, level, contract))).ToArray();
        Require(display[0] == (0, basic, level) &&
            display[1] == (2, first, 1 + (level + (contract ? 5 : 0) - 50) / 5),
            "original effective display ranks");
        long sp = CharStore.AvailableSp(row);
        int tp = CharStore.AvailableTp(row);
        Require(tp == level - 49 && CharStore.GetSpSpent(row) == 0 &&
            CharStore.GetCompletedQuests(row).Count == 0 && CharStore.SkillCommands(row).Count == 0 &&
            row.StateJson == original, "read-only observed state");
        var payload = Packets.BuildSkillInfo(checked((int)sp), display, tp, CharStore.SkillCommands(row));
        Require(row.StateJson == original, "original display did not mutate observation");
        observedDigest.AppendData(payload);
        observedCases++;
    }
    Require(observedCases == 10, "observed matrix count");
    Console.WriteLine($"CSHARP_ORDINARY_AWAKENING_OBSERVED_PANEL_PASS cases={observedCases} old-rows=2 sha256={Convert.ToHexString(observedDigest.GetHashAndReset()).ToLowerInvariant()} read-only=true no-db=true no-grant=true");
    return;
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
