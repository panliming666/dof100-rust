using System.Security.Cryptography;
using System.Text;
using System.Text.Json;
using FreshRoot;

const string Pin = "68d38fbd5e2a26e6cbef6a500325a27299ddac1f";
if (args.Length != 1 || args[0] != "--pure" ||
    Environment.GetEnvironmentVariable("SOURCE_COMMIT") != Pin)
{
    Console.Error.WriteLine("Use --pure with the verified pinned C# checkout (see README).");
    return 2;
}
Encoding.RegisterProvider(CodePagesEncodingProvider.Instance);

static void Require(bool ok, string description)
{
    if (!ok) throw new InvalidDataException(description);
}

// Immutable fixture of already existing, synthetic display rows only.
// This does not create a guild, admit a member, set a password, activate
// facilities, or establish any server-side permission.
var leader = new CharRow(11, "synthetic-a", 0, "合成会长", 1, 0, "{}");
var member = new CharRow(22, "synthetic-b", 0, "合成成员", 1, 0, "{}");
var own = new GuildMember(Guild: 77);
var other = new GuildMember(Guild: 77);
var group = new GuildGroup(77, "本地合成公会", leader.Id, 0)
{
    Extension = new GuildExtension
    {
        // An existing public group, without any private access data.
        Circles = new Dictionary<uint, GuildCircle>
        {
            [9] = new(9, "合成小组", "只读预检", "", leader.Id, new[] { leader.Id, member.Id })
        }
    }
};
var view = new GuildView(member.Id, group, other, leader,
    new[] { (leader, own), (member, other) }, 0);

var facilities = GuildExtensionRules.Npcs.Select(npc => GuildExtensionRules.Facility(group, npc)).ToArray();
Require(facilities.All(f => f.Level == 1 && f.Upgrade == 0 && f.Contract == 0),
    "source ordinary initial display facilities");
Require(group.Extension.Facilities.Count == 0, "source facility projection is read only");
bool normalText = GuildExtensionRules.Text("合成小组", 30);
bool emptyText = GuildExtensionRules.Text(" ", 30);
Require(normalText && !emptyText, "source display label validation");
int currentCircle = GuildExtensionRules.Group(group, member.Id);
Require(currentCircle == 9, "source existing circle display");
string defaultGradeName = GuildExtensionRules.GradeName(group, 4);
Require(!string.IsNullOrWhiteSpace(defaultGradeName), "source default grade label");

// The binary payload is obtained solely from the original methods. Long
// fixed-layout views retain the actual full base64 bytes, not a mock or
// hand-assembled expected packet; the hex preview is a slice of those bytes.
static object Observe(byte[] payload)
{
    Require(payload.Length > 0, "source emitted display payload");
    return new
    {
        length = payload.Length,
        sha256 = Convert.ToHexString(SHA256.HashData(payload)),
        hexPreview = Convert.ToHexString(payload.AsSpan(0, Math.Min(payload.Length, 64))),
        sourceBase64 = Convert.ToBase64String(payload)
    };
}
var actor = Observe(GuildExtensionPackets.Actor(view));
var facilityView = Observe(GuildExtensionPackets.Facilities(group));
var circles = Observe(GuildExtensionPackets.Circles(view, 0));
var members = Observe(GuildExtensionPackets.CircleMembers(view, 0));
var detail = GuildExtensionPackets.CircleInfo(view, 9, 0);
var missing = GuildExtensionPackets.CircleInfo(view, 10, 0);
Require(!detail.SequenceEqual(missing), "source distinguishes existing/missing circle");
Require(group.Extension.Circles.Count == 1 &&
    group.Extension.Circles[9].Members.SequenceEqual(new[] { leader.Id, member.Id }) &&
    group.Extension.Facilities.Count == 0, "source retained the synthetic existing input");

Console.WriteLine(JsonSerializer.Serialize(new
{
    sourceCommit = Pin,
    scope = "pure synthetic existing public guild display only; no DB, socket, session, or rights",
    rules = new { facilityCount = facilities.Length, normalText, emptyText, currentCircle, defaultGradeName },
    responses = new { actor, facilityView, circles, members, detail = Observe(detail), missing = Observe(missing) },
    claims = "ordinary display projection only; no authorization, mutation, reward, facility purchase, or membership proof"
}, new JsonSerializerOptions { WriteIndented = true }));
return 0;
