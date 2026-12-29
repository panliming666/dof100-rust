using FreshRoot;
using System.Text.Json;

const string Pin = "68d38fbd5e2a26e6cbef6a500325a27299ddac1f";
if (args.Length != 1 || args[0] != "--pure" ||
    Environment.GetEnvironmentVariable("SOURCE_COMMIT") != Pin)
    return 2;

// Deserialize the original record and inspect its DateTimeOffset only. This
// never constructs ActivityControl or reads/saves any activity configuration.
static DateTimeOffset? ReadDate(string value)
{
    string raw = JsonSerializer.Serialize(new { Id = 1, Name = "detached", Enabled = false, StartUtc = value });
    try { return JsonSerializer.Deserialize<ActivityControl.Entry>(raw)?.StartUtc; }
    catch (JsonException) { return null; }
}
var names = new (string Name, string Input, bool Expected)[]
{
    ("fraction7", "2026-01-01T12:34:56.1234567+08:00", true),
    ("fraction8", "2026-01-01T12:34:56.12345678+08:00", true),
    ("fraction16", "2026-01-01T12:34:56.1234567890123456+08:00", true),
    ("fraction17", "2026-01-01T12:34:56.12345678901234567+08:00", false),
    ("fractionZ", "2026-01-01T04:34:56.123456789Z", true),
    ("min-underflow", "0001-01-01T00:00:00+14:00", false),
    ("min-valid", "0001-01-01T14:00:00+14:00", true),
    ("max-overflow", "9999-12-31T23:59:59-14:00", false),
    ("max-valid", "9999-12-31T09:59:59.9999999-14:00", true),
    ("min-z", "0001-01-01T00:00:00Z", true),
    ("max-z", "9999-12-31T23:59:59.9999999Z", true),
};
var values = new Dictionary<string, DateTimeOffset?>();
int matching = 0;
foreach (var test in names)
{
    var value = ReadDate(test.Input);
    values.Add(test.Name, value);
    bool match = value.HasValue == test.Expected;
    if (match) matching++;
    Console.WriteLine($"EXPLICIT_OFFSET_DATE_CASE {test.Name} accepted={(value.HasValue?1:0)} expected={(test.Expected?1:0)}");
}
bool fractions = values["fraction7"] is DateTimeOffset baseline &&
    values["fraction8"]?.UtcTicks == baseline.UtcTicks &&
    values["fraction16"]?.UtcTicks == baseline.UtcTicks &&
    values["fractionZ"]?.UtcTicks == baseline.UtcTicks;
bool boundaries = values["min-valid"]?.UtcTicks == DateTimeOffset.MinValue.UtcTicks &&
    values["min-z"]?.UtcTicks == DateTimeOffset.MinValue.UtcTicks &&
    values["max-valid"]?.UtcTicks == DateTimeOffset.MaxValue.UtcTicks &&
    values["max-z"]?.UtcTicks == DateTimeOffset.MaxValue.UtcTicks;
if (matching != names.Length || !fractions || !boundaries)
{
    Console.WriteLine($"CSHARP_EXPLICIT_OFFSET_DATE_PURE_FAIL matching={matching} fractions={(fractions?1:0)} boundaries={(boundaries?1:0)}");
    return 1;
}
Console.WriteLine("CSHARP_EXPLICIT_OFFSET_DATE_PURE_PASS cases=11 fractions=1 boundaries=1 detached=1");
return 0;
