using System.Security.Cryptography;
using System.Text;
using System.Text.Json;
using FreshRoot;

const string Pin = "68d38fbd5e2a26e6cbef6a500325a27299ddac1f";
if (args.Length == 1 && args[0] == "--title-action-labels")
{
    if (Environment.GetEnvironmentVariable("SOURCE_COMMIT") != Pin)
        throw new InvalidDataException("Fixed source commitment required");
    TitleActionLabelObservation.Run();
    return;
}
if (args.Length == 1 && args[0] == "--arad-milestone-interval")
{
    if (Environment.GetEnvironmentVariable("SOURCE_COMMIT") != Pin)
        throw new InvalidDataException("Fixed source commitment required");
    AradMilestoneObservation.Run();
    return;
}
if (args.Length == 1 && args[0] == "--arad-capsule-boundary")
{
    if (Environment.GetEnvironmentVariable("SOURCE_COMMIT") != Pin)
        throw new InvalidDataException("Fixed source commitment required");
    AradCapsuleBoundaryObservation.Run();
    return;
}
if (args.Length != 0 || Environment.GetEnvironmentVariable("SOURCE_COMMIT") != Pin)
    throw new InvalidDataException("Fixed source commitment required");
Encoding.RegisterProvider(CodePagesEncodingProvider.Instance);

static void Require(bool condition, string category)
{
    if (!condition) throw new InvalidDataException("Candidate pure check failed: " + category);
}
static CharRow Row(int id, int slot, int job, int level, int grow) =>
    new(id, "synthetic", slot, "Local" + id, level, job,
        JsonSerializer.Serialize(new { level, grow_type = grow, equipment = Array.Empty<int[]>(),
            completed_quests = Array.Empty<uint>() }));

// Pure calculation inputs only: none denotes a real or earned role,
// awakening, item, entitlement, account, or persisted state.
CharRow[] rows = [
    Row(1, 2, 0, 90, 0x21), Row(2, 1, 0, 100, 0x31),
    Row(3, 3, 0, 100, 0x31), Row(4, 4, 0, 89, 0x31),
    Row(5, 5, 0, 100, 0x11), Row(6, 6, 0, 95, 0x35),
    Row(7, 7, 1, 100, 0x35), Row(8, 8, 9, 95, 0x30),
    Row(9, 9, 10, 90, 0x20), Row(10, 10, 2, 90, 0x22)
];
var originals = rows.Select(row => row.StateJson).ToArray();
// Direct source pure membership and sorting. Owner scope and real current
// access remain the existing store/handler responsibilities, not this test.
var members = AdventureRules.Members(rows);
Require(members.All(row => row.AccountId == "synthetic") && members.Length == 7, "ordinary member set");
(byte job, byte selected, int expected)[] requests = [
    (0, 0x21, 3), (0, 0x31, 2), (0, 0x41, 0), (0, 0x25, 1),
    (1, 0x25, 0), (9, 0x2f, 1), (10, 0x32, 0), (10, 0x20, 1),
    (2, 0x22, 1), (0, 0x20, 0)
];
using var digest = IncrementalHash.CreateHash(HashAlgorithmName.SHA256);
int total = 0, cases = 0;
foreach (var request in requests)
{
    int stage = (request.selected >> 4) & 7;
    int branch = request.job is 9 or 10 ? 1 : request.selected & 15;
    // The already filtered membership is selected by the exact ordinary
    // source handler's query fields; no eligibility or rank is granted.
    var eligible = members.Where(c => c.Job == request.job &&
        AdventureRules.Branch(c) == branch && AdventureRules.Stage(c) >= stage).ToArray();
    Require(eligible.Length == request.expected, "selection count");
    digest.AppendData(Packets.AdventureCandidates(99, eligible));
    total += eligible.Length;
    cases++;
}
Require(rows.Select(row => row.StateJson).SequenceEqual(originals), "read-only inputs");
Console.WriteLine($"CSHARP_CANDIDATE_PURE_PREFLIGHT_PASS cases={cases} matches={total} sha256={Convert.ToHexString(digest.GetHashAndReset()).ToLowerInvariant()} read-only=true no-db=true");
