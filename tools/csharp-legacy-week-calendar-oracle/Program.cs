using FreshRoot;
using System.Reflection;

const string Pin = "68d38fbd5e2a26e6cbef6a500325a27299ddac1f";
if (args.Length != 1 || args[0] != "--pure" ||
    Environment.GetEnvironmentVariable("SOURCE_COMMIT") != Pin)
    return 2;

// Only direct source pure calendar helpers, never the refresh or state methods.
static Func<long, long> Calendar(string name)
{
    var method = typeof(GameServer).GetMethod(name, BindingFlags.Static | BindingFlags.NonPublic,
        null, new[] { typeof(long) }, null) ?? throw new InvalidOperationException("source calendar helper");
    return method.CreateDelegate<Func<long, long>>();
}
var dayFor = Calendar("BattlePassDay");
var weekFor = Calendar("BattlePassWeek");
int length = BattlePassCatalog.Value.Weekly.Length;
if (length != 18) throw new InvalidOperationException("source weekly catalog width");

(string Kind, long Rotation, bool Crossed) Observe(long savedDay, long savedWeek, long anchor, long login, long now)
{
    if (now < 0) return ("time", 0, false);
    long today = dayFor(now);
    if (savedDay < 0 || savedWeek < 0 || anchor < 0 || login < 0)
        return ("state", 0, false);
    if (savedDay > today || login > today)
        return ("future", 0, false);
    // Detached arithmetic from the original legacy branch, no row or save.
    long rounds = Math.Max(0, (savedWeek - anchor) / 7);
    return ("ok", rounds % length, weekFor(today) > weekFor(savedDay));
}
static long At(long day) => day * 86400 - 7200;
var cases = new (long Day, long Week, long Anchor, long Login, long Now, string Kind, long Rotation, bool Crossed)[]
{
    (11, 11, 11, 11, At(11), "ok", 0, false),
    (11, 11, 11, 11, At(14)-1, "ok", 0, false),
    (11, 11, 11, 11, At(14), "ok", 0, true),
    (131, 130, 11, 131, At(131), "ok", 17, false),
    (131, 130, 11, 131, At(133), "ok", 17, true),
    (138, 137, 11, 138, At(138), "ok", 0, false),
    (14, 11, 11, 13, At(13), "future", 0, false),
    (11, 11, 11, 14, At(13), "future", 0, false),
    (-1, 11, 11, 11, At(13), "state", 0, false),
    (11, 11, 11, 11, -1, "time", 0, false),
};
foreach (var test in cases)
    if (Observe(test.Day, test.Week, test.Anchor, test.Login, test.Now) !=
        (test.Kind, test.Rotation, test.Crossed))
        throw new InvalidOperationException("legacy calendar observation");
Console.WriteLine("CSHARP_LEGACY_WEEK_CALENDAR_PURE_PASS cases=10 weekly=18 detached=1");
return 0;
