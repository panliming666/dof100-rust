using System.Text.Json;
using FreshRoot;

// Local, read-only source preflight: no store, network, gameplay or assets.
const string Pin = "68d38fbd5e2a26e6cbef6a500325a27299ddac1f";
if (args.Length != 0 || Environment.GetEnvironmentVariable("SOURCE_COMMIT") != Pin)
    throw new InvalidDataException("Fixed source commitment required");
string directory = Path.Combine(Path.GetTempPath(), "cn100-quest-pure-" + Guid.NewGuid().ToString("N"));
if (Directory.Exists(directory) || File.Exists(directory))
    throw new InvalidDataException("Fresh local path required");
var activity = new ActivityControl(directory);
if (activity.Read().MasterEnabled || activity.VisibleEventIds().Any())
    throw new InvalidDataException("Activity must remain closed");

static void Require(bool condition, string category)
{
    if (!condition) throw new InvalidDataException("Quest pure check failed: " + category);
}
static CharRow Row(uint[] accepted) => new(1, "synthetic", 0, "Local", 1, 0,
    JsonSerializer.Serialize(new { level = 1, grow_type = 0, accepted_quests = accepted, completed_quests = Array.Empty<uint>() }));
static uint Remaining(CharRow row, uint id)
{
    Require(CharStore.TryQuestRemainingWire(row, id, out uint remaining), "supported objective");
    return remaining;
}

var empty = Row([]);
string before = empty.StateJson;
int ordinary = 0, blocked = 0;
foreach (uint id in Enumerable.Range(3105, 8).Select(i => (uint)i))
{
    // Source itself decides whether this fresh synthetic character can accept.
    // We construct only a temporary in-memory accepted view; no saved state.
    Require(QuestCatalog.ReadyOnAccept(id), "ordinary acceptance rule");
    Require(QuestCatalog.CanAccept(empty, id, activity), "ordinary eligibility");
    Require(QuestCatalog.Available(empty, activity).Contains(id), "ordinary offer");
    Require(Remaining(empty, id) == 1, "unaccepted objective");
    var accepted = Row([id]);
    string raw = accepted.StateJson;
    Require(QuestCatalog.EffectiveAccepted(accepted, CharStore.GetAcceptedQuests(accepted)).SequenceEqual(new[] { id }), "ordinary view");
    Require(Remaining(accepted, id) == 0, "accepted objective");
    Require(QuestCatalog.EffectiveCompleted(accepted).Count == 0 && accepted.StateJson == raw, "read-only accepted view");
    ordinary++;
}
foreach (uint id in new uint[] { 4873, 3182 })
{
    Require(!QuestCatalog.CanAccept(empty, id, activity), "missing prerequisite");
    Require(!QuestCatalog.Available(empty, activity).Contains(id), "blocked offer");
    Require(Remaining(empty, id) > 0, "blocked objective");
    blocked++;
}
Require(empty.StateJson == before && QuestCatalog.EffectiveCompleted(empty).Count == 0, "read-only empty view");
Require(!Directory.Exists(directory) && !File.Exists(directory), "no filesystem side effect");
Console.WriteLine($"CSHARP_QUEST_PURE_PREFLIGHT_PASS ordinary={ordinary} blocked={blocked} read-only=true no-db=true");
