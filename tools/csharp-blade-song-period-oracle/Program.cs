using FreshRoot;
using System.Globalization;

const string Pin = "68d38fbd5e2a26e6cbef6a500325a27299ddac1f";
if (args.Length != 1 || args[0] != "--pure" ||
    Environment.GetEnvironmentVariable("SOURCE_COMMIT") != Pin)
    return 2;

static string Key(long day) => DateTimeOffset.UnixEpoch.AddDays(day)
    .ToString("yyyyMMdd", CultureInfo.InvariantCulture);
static string Relation(string? saved, string current)
{
    if (string.IsNullOrEmpty(saved)) return "Absent";
    int order = string.CompareOrdinal(current, saved);
    return order > 0 ? "Older" : order == 0 ? "Same" : "Future";
}
static (string Day, string Week)? Observe(long? day, long? week, long now)
{
    if (now < 0 || day < 0 || week < 0) return null;
    var instant = DateTimeOffset.FromUnixTimeSeconds(now);
    return (Relation(day is long d ? Key(d) : null, CharStore.DungeonCountsDay(instant)),
        Relation(week is long w ? Key(w) : null, CharStore.DungeonCountsWeek(instant)));
}
static long At(long day) => day * 86400 - 7200;
var cases = new (long? Day, long? Week, long Now, string D, string W)[]
{
    (null, null, At(14), "Absent", "Absent"),
    (13, 7, At(14)-1, "Same", "Same"),
    (13, 7, At(14), "Older", "Older"),
    (14, 14, At(14), "Same", "Same"),
    (15, 21, At(14), "Future", "Future"),
    (13, 14, At(14), "Older", "Same"),
    (15, 7, At(14), "Future", "Older"),
    (14, null, At(14), "Same", "Absent"),
};
foreach (var c in cases)
    if (Observe(c.Day, c.Week, c.Now) != (c.D, c.W))
        throw new InvalidOperationException("blade song metadata relation");
if (Observe(null, null, -1) != null || Observe(-1, null, At(14)) != null)
    throw new InvalidOperationException("unsupported historical metadata");
Console.WriteLine("CSHARP_BLADE_SONG_PERIOD_PURE_PASS cases=10 detached=1");
return 0;
