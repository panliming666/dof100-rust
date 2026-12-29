using System.Text;
using System.Text.Json;
using FreshRoot;

const string Pin = "68d38fbd5e2a26e6cbef6a500325a27299ddac1f";
if (args.Length != 1 || args[0] is not ("--pure" or "--horn-text") ||
    Environment.GetEnvironmentVariable("SOURCE_COMMIT") != Pin)
{
    Console.Error.WriteLine("Use --pure or --horn-text with the verified pinned C# checkout (see README).");
    return 2;
}

Encoding.RegisterProvider(CodePagesEncodingProvider.Instance);

static void Require(bool ok, string description)
{
    if (!ok) throw new InvalidDataException(description);
}

// Detached text-only reference from the fixed source NativeSocialText.Write
// and the original horn text checks. No request or message is sent.
static string? NormalizeHornText(string value)
{
    using var stream = new MemoryStream();
    using var writer = new BinaryWriter(stream);
    if (!NativeSocialText.Write(writer, value, 511) || value.Length >= 255)
        return null;
    string normalized = value.Replace('%', ' ');
    return string.IsNullOrWhiteSpace(normalized) ? null : normalized;
}

if (args[0] == "--horn-text")
{
    static string Rep(string value, int count) => string.Concat(Enumerable.Repeat(value, count));
    string longBmp = Rep("\u1e00", 127);
    string astral = Rep("\U00010000", 127);
    var cases = new (string Input, string? Expected)[]
    {
        ("a%b", "a b"), ("", null), ("% \u3000", null), ("\u00a0", null),
        ("a\n", null), ("a\u007f", null),
        (Rep("a", 254), Rep("a", 254)), (Rep("a", 255), null),
        (Rep("中", 254), Rep("中", 254)), (Rep("中", 255), null),
        (astral, astral), (astral + "a", null),
        (longBmp + "abc", longBmp + "abc"), (longBmp + "abcd", null),
    };
    Require(Encoding.GetEncoding(54936).GetByteCount("\u1e00") == 4, "four-byte fixture");
    Require(Encoding.GetEncoding(54936).GetByteCount("中") == 2, "two-byte fixture");
    foreach (var test in cases)
        Require(NormalizeHornText(test.Input) == test.Expected, "horn text boundary");
    Require(NormalizeHornText("%") is null, "percent-only blank");
    Console.WriteLine("CSHARP_HORN_TEXT_PURE_PASS cases=15 detached=1");
    return 0;
}

// A synthetic public message only. The source text codec constructs the
// fixture, and source methods parse/serialize it. No session is created.
static byte[] PublicInput(byte mode, string text)
{
    using var stream = new MemoryStream();
    using var writer = new BinaryWriter(stream);
    writer.Write(mode);
    writer.Write(new byte[6]);
    Require(NativeSocialText.Write(writer, text, 255), "synthetic text encoding");
    return stream.ToArray();
}

const string syntheticName = "本地合成";
const ushort syntheticActor = 11;
var chats = new List<object>();
foreach (var (mode, text) in new (byte, string)[] { (0, "Hello"), (3, "普通公开消息") })
{
    var parsed = NativeChat.Read(PublicInput(mode, text));
    Require(parsed is not null && parsed.Mode == mode && parsed.Text == text &&
        string.IsNullOrEmpty(parsed.Target), "source public parse");
    var bytes = NativeChat.Ordinary(parsed!.Mode, syntheticActor, 0, syntheticName, parsed.Text);
    Require(bytes is { Length: > 0 }, "source ordinary serialization");
    chats.Add(new
    {
        mode = parsed.Mode,
        text = parsed.Text,
        length = bytes!.Length,
        sourceHex = Convert.ToHexString(bytes)
    });
}
bool blankRejected = NativeChat.Read(PublicInput(0, "  ")) is null;
bool truncatedRejected = NativeChat.Read(Array.Empty<byte>()) is null;
Require(blankRejected && truncatedRejected, "source public parser rejects empty input");

// PartyHub is an in-memory helper, not an authentication, invitation, or
// capacity-enforcement service. Only already authorized synthetic members
// are passed to it; the sample never exceeds the declared capacity.
var hub = new PartyHub();
var leader = hub.Join(0, "synthetic-a", 11);
uint party = leader.PartyId;
int defaultCapacity = hub.Capacity(party);
Require(defaultCapacity == 4, "source ordinary default capacity");
hub.SetCapacity(party, 3);
int configuredCapacity = hub.Capacity(party);
Require(configuredCapacity == 3, "source capacity metadata");
var second = hub.Join(party, "synthetic-b", 22);
var third = hub.Join(party, "synthetic-c", 33);
var duplicate = hub.Join(party, "synthetic-b", 22);
static uint[] Ids(List<(string, uint)> members) => members.Select(m => m.Item2).ToArray();
Require(Ids(leader.Members).SequenceEqual(new uint[] { 11 }) &&
    Ids(second.Members).SequenceEqual(new uint[] { 11, 22 }) &&
    Ids(third.Members).SequenceEqual(new uint[] { 11, 22, 33 }) &&
    Ids(duplicate.Members).SequenceEqual(Ids(third.Members)), "source member order and dedupe");
var before = Ids(hub.Members(party));

// Coordinates are synthetic display values, never acquired from any
// actual player. The byte response comes directly from Packets.
static object Realtime(uint id, uint[] members)
{
    var rows = members.Select((member, i) => (CharId: member, X: i * 20, Y: -i * 10)).ToArray();
    byte[] bytes = Packets.PartyRealtime(id, rows);
    return new { members, length = bytes.Length, sourceHex = Convert.ToHexString(bytes) };
}
var initialView = Realtime(party, before);
var after = Ids(hub.Leave(party, "synthetic-a"));
Require(after.SequenceEqual(new uint[] { 22, 33 }), "source remaining member order");
var remainingView = Realtime(party, after);
_ = hub.Leave(party, "synthetic-b");
_ = hub.Leave(party, "synthetic-c");
bool empty = hub.Members(party).Count == 0;
Require(empty, "source empty party removal");

Console.WriteLine(JsonSerializer.Serialize(new
{
    sourceCommit = Pin,
    scope = "pure synthetic display only; no DB, socket, session, or actual player data",
    chat = new { responses = chats, blankRejected, truncatedRejected },
    party = new { defaultCapacity, configuredCapacity, initialView, remainingView, empty },
    claims = "source parser, serialization, collection order and capacity metadata only"
}, new JsonSerializerOptions { WriteIndented = true }));
return 0;
