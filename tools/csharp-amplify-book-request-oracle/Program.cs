using System.Text;
using System.Text.Json;
using System.Text.RegularExpressions;
using FreshRoot;

const string sourceCommit = "c1a8d2be81b08db83ca07f8595bc9188253f1f09";
if (args.Length == 2 && args[0] == "--source") { await NativeAmplifyBookRequestOracle.Run(args[1]); return; }
if (args.Length != 2 || args[0] != "--metadata") throw new ArgumentException("Expected --metadata and explicit output path");
if (Environment.GetEnvironmentVariable("SOURCE_COMMIT") != sourceCommit) throw new InvalidDataException("Amplification request source commitment");
string rustCommit = Environment.GetEnvironmentVariable("RUST_COMMIT") ?? "";
if (!Regex.IsMatch(rustCommit, "^[a-f0-9]{40}$")) throw new InvalidDataException("Rust commitment");
Encoding.RegisterProvider(CodePagesEncodingProvider.Instance);
var codec = Encoding.GetEncoding(936, EncoderFallback.ExceptionFallback, DecoderFallback.ExceptionFallback);
bool Decodes(byte[] bytes)
{
    try { _ = codec.GetCharCount(bytes); return true; }
    catch (DecoderFallbackException) { return false; }
}
void Bit(byte[] bits, int index, bool value)
{
    if (value) bits[index / 8] |= (byte)(1 << (index % 8));
}
byte[] Long(byte action, byte[] text, int tail = 0)
{
    var body = new byte[18 + text.Length + tail]; body[0] = action;
    BitConverter.GetBytes(text.Length).CopyTo(body, 14); text.CopyTo(body, 18); return body;
}
var singles = new byte[32]; var pairs = new byte[8192];
var shapeSingles = new byte[32]; var shapePairs = new byte[8192];
for (int first = 0; first < 256; first++)
{
    byte[] one = [(byte)first];
    Bit(singles, first, Decodes(one));
    Bit(shapeSingles, first, GameServer.ValidBookRequest(Long(0, one)));
    for (int second = 0; second < 256; second++)
    {
        byte[] two = [(byte)first, (byte)second]; int index = first * 256 + second;
        Bit(pairs, index, Decodes(two));
        Bit(shapePairs, index, GameServer.ValidBookRequest(Long(0, two)));
    }
}
var cases = new List<object>();
void Case(string name, byte[] body) => cases.Add(new { Name = name, Body = body, Valid = GameServer.ValidBookRequest(body) });
for (byte action = 0; action < 4; action++)
{
    for (int length = 0; length <= 34; length++)
    {
        var body = new byte[length]; if (length != 0) body[0] = action;
        Case($"zero-body-{action}-{length}", body);
    }
    foreach (int length in new[] { 0, 1, 2, 13, 14, 15, 16, 17, 511, 512, 513 })
        foreach (int tail in Enumerable.Range(0, 17))
            Case($"ascii-length-{action}-{length}-{tail}", Long(action, Enumerable.Repeat((byte)'A', length).ToArray(), tail));
    foreach (int declared in new[] { int.MinValue, -1, 0, 1, 512, 513, int.MaxValue })
    {
        var body = Long(action, []); BitConverter.GetBytes(declared).CopyTo(body, 14);
        Case($"declared-{action}-{declared}", body);
    }
    foreach (var text in new byte[][] { [0], [1], [9], [10], [13], [31], [127], [128], [255], [129],
        [129, 0], [129, 64], [129, 127], [129, 254], [129, 255], [129, 48, 129, 48],
        codec.GetBytes("角色名"), codec.GetBytes("全角Ａ"), [65, 129], [65, 129, 64], [129, 64, 65] })
        Case($"text-{action}-{Convert.ToHexString(text)}", Long(action, text));
    var shortTail = new byte[16]; shortTail[0] = action; shortTail[15] = 1;
    Case($"nonzero-short-tail-{action}", shortTail);
    foreach (int tail in new[] { 1, 13, 14, 15, 16 })
    {
        var body = Long(action, [], tail); body[^1] = 1;
        Case($"nonzero-long-tail-{action}-{tail}", body);
    }
}
string output = Path.GetFullPath(args[1]); Directory.CreateDirectory(Path.GetDirectoryName(output)!);
File.WriteAllBytes(output, JsonSerializer.SerializeToUtf8Bytes(new {
    Schema = 1, SourceCommit = sourceCommit, RustCommit = rustCommit, CodePage = codec.CodePage,
    Runtime = Environment.Version.ToString(), Index = "first*256+second; least-significant bit first",
    Singles = singles, Pairs = pairs, ShapeSingles = shapeSingles, ShapePairs = shapePairs, Cases = cases
}));
Console.WriteLine($"CSHARP_AMPLIFY_BOOK_REQUEST_METADATA_PASS singles=256 pairs=65536 shapes={cases.Count} source=c1a8d2 codepage=936");
