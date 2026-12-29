using System.Text.Json;
using FreshRoot;

// Local, read-only source preflight: no store, network, gameplay or assets.
const string Pin = "68d38fbd5e2a26e6cbef6a500325a27299ddac1f";
if (args.Length == 1 && args[0] == "--story-book-catalog-labels")
{
    if (Environment.GetEnvironmentVariable("SOURCE_COMMIT") != Pin)
        throw new InvalidDataException("Fixed source commitment required");
    StoryBookCatalogLabels.Run();
    return;
}
if (args.Length == 1 && args[0] == "--collection-catalog-labels")
{
    if (Environment.GetEnvironmentVariable("SOURCE_COMMIT") != Pin)
        throw new InvalidDataException("Fixed source commitment required");
    CollectionCatalogLabels.Run();
    return;
}
if (args.Length == 1 && args[0] == "--ordinary-collection-observed-progress")
{
    if (Environment.GetEnvironmentVariable("SOURCE_COMMIT") != Pin)
        throw new InvalidDataException("Fixed source commitment required");
    CollectionObservedProgress.Run();
    return;
}
if (args.Length == 1 && args[0] == "--ordinary-collection-observed-trigger")
{
    if (Environment.GetEnvironmentVariable("SOURCE_COMMIT") != Pin)
        throw new InvalidDataException("Fixed source commitment required");
    CollectionObservedProgress.Run(trigger: true);
    return;
}
if (args.Length == 1 && args[0] == "--ordinary-hunt-observed-trigger")
{
    if (Environment.GetEnvironmentVariable("SOURCE_COMMIT") != Pin)
        throw new InvalidDataException("Fixed source commitment required");
    HuntObservedTriggerProgress.Run();
    return;
}
if (args.Length == 1 && args[0] == "--ordinary-known-collection-trigger-batch")
{
    if (Environment.GetEnvironmentVariable("SOURCE_COMMIT") != Pin)
        throw new InvalidDataException("Fixed source commitment required");
    OrdinaryKnownCollectionTriggerBatch.Run();
    return;
}
if (args.Length != 0 || Environment.GetEnvironmentVariable("SOURCE_COMMIT") != Pin)
    throw new InvalidDataException("Fixed source commitment required");
string directory = Path.Combine(Path.GetTempPath(), "cn100-quest-pure-" + Guid.NewGuid().ToString("N"));
if (Directory.Exists(directory) || File.Exists(directory))
    throw new InvalidDataException("Fresh local path required");
var activity = new ActivityControl(directory);
var initialActivity = activity.Read();
var visible = activity.VisibleEventIds();
// The fixed source always lists its permanent raid directory IDs even when
// the activity master switch is off. A display listing is not an entitlement.
if (initialActivity.MasterEnabled || !visible.SequenceEqual(new ushort[] { 414, 462, 482, 2449 }))
    throw new InvalidDataException("Unexpected original default activity directory");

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
// Query an ordinary fresh level-one offer only; never accept, enter or complete.
const uint ordinaryId = 3145;
Require(QuestCatalog.CanAccept(empty, ordinaryId, activity), "ordinary eligibility");
Require(QuestCatalog.Available(empty, activity).Contains(ordinaryId), "ordinary offer");
Require(Remaining(empty, ordinaryId) > 0, "ordinary objective not ready");
ordinary++;
foreach (uint id in Enumerable.Range(3105, 8).Select(i => (uint)i).Concat(new uint[] { 4873, 3182 }))
{
    // The eight ReadyOnAccept definitions still require actual story books.
    // No book or prior quest is granted or synthesized in this fixture.
    Require(!QuestCatalog.CanAccept(empty, id, activity), "missing book or prerequisite");
    Require(!QuestCatalog.Available(empty, activity).Contains(id), "blocked offer");
    Require(Remaining(empty, id) > 0, "blocked objective");
    blocked++;
}
Require(empty.StateJson == before && QuestCatalog.EffectiveCompleted(empty).Count == 0, "read-only empty view");
var finalActivity = activity.Read();
Require(initialActivity.MasterEnabled == finalActivity.MasterEnabled && initialActivity.Revision == finalActivity.Revision && initialActivity.Events.SequenceEqual(finalActivity.Events), "unchanged activity state");
Require(QuestCatalog.EffectiveAccepted(empty, CharStore.GetAcceptedQuests(empty)).Count == 0, "zero accepted");
Require(!Directory.Exists(directory) && !File.Exists(directory), "no filesystem side effect");
Console.WriteLine($"CSHARP_QUEST_PURE_PREFLIGHT_PASS ordinary={ordinary} blocked={blocked} read-only=true no-db=true");
