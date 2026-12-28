using System.Text.Json;
using FreshRoot;

// Fixed original source methods only; detached observation, no store or
// completion mutation, receipt, transport, grant, or production authority.
const string Pin = "68d38fbd5e2a26e6cbef6a500325a27299ddac1f";
if (args.Length != 0 || Environment.GetEnvironmentVariable("SOURCE_COMMIT") != Pin)
    throw new InvalidDataException("Fixed source commitment required");
static void Require(bool condition, string label)
{
    if (!condition) throw new InvalidDataException("3149 original pure check failed: " + label);
}
const uint Quest = 3149;
uint[] completed = [3145, 4873, 3157, 3054, 3146, 3147, 3148, 4875, Quest];
Require(EpicQuests.ParentOf(Quest) == 0, "ordinary parent");
Require(EpicQuests.ClearObjective(Quest) is not { Percent: > 0 }, "ordinary fixed reward");
int cases = 0;
foreach (int level in new[] { 11, 12, 13 })
{
    // This is a detached view at the original hand-in's planning boundary,
    // after its own quest list projection, never applied to a real role.
    var row = new CharRow(1, "synthetic", 0, "Local", level, 9,
        JsonSerializer.Serialize(new { level, exp = CharStore.TotalExpForLevel(level),
            grow_type = 0, accepted_quests = Array.Empty<uint>(), completed_quests = completed }));
    string before = row.StateJson;
    Require(QuestCatalog.CharacterEligible(row, Quest), "ordinary role");
    var reward = QuestRewards.Resolve(row, Quest, ushort.MaxValue);
    Require(reward is { } && reward.Value.Exp == 26720 && reward.Value.Gold == 0
        && reward.Value.Items.Count == 6
        && reward.Value.Items.All(i => i.Count == 1 && QuestRewards.IsEquipment(i.Item)), "ordinary original reward");
    int next = QuestCatalog.NextStoryLevel(row, Quest);
    Require(next == (level < 13 ? 13 : 0), "original catch-up");
    Require(row.StateJson == before && CharStore.GetCompletedQuests(row).SequenceEqual(completed),
        "read-only original observation");
    cases++;
}
Console.WriteLine($"CSHARP_3149_CATCHUP_PURE_PASS cases={cases} floor=13 no-state=true no-db=true");
