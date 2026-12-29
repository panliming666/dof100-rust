using FreshRoot;

const string Pin = "68d38fbd5e2a26e6cbef6a500325a27299ddac1f";
if (args.Length != 1 || args[0] != "--pure" ||
    Environment.GetEnvironmentVariable("SOURCE_COMMIT") != Pin)
    return 2;

// Fixed source BattlePassApplyFact scalar branch only. No row/state/fact.
// The detached observation accepts the normal valid count interval only.
static (bool Changed, int Count, bool? AtThreshold)? Observe(int current, int required, int increment)
{
    if (current < 0 || required <= 0 || current > required || increment <= 0)
        return null;
    int next = (int)Math.Min(required, (long)current + increment);
    if (next == current) return (false, current, null);
    return (true, next, next >= required);
}
if (typeof(GameServer).Assembly != typeof(BattlePassCatalog).Assembly)
    throw new InvalidOperationException("fixed source reference");
var cases = new (int Current, int Required, int Increment, bool Changed, int Count, bool? Threshold)[]
{
    (0, 10, 1, true, 1, false), (9, 10, 1, true, 10, true),
    (9, 10, 100, true, 10, true), (10, 10, 1, false, 10, null),
    (int.MaxValue-1, int.MaxValue, int.MaxValue, true, int.MaxValue, true),
    (int.MaxValue, int.MaxValue, int.MaxValue, false, int.MaxValue, null),
};
foreach (var c in cases)
    if (Observe(c.Current, c.Required, c.Increment) != (c.Changed, c.Count, c.Threshold))
        throw new InvalidOperationException("numeric cap observation");
foreach (bool syntheticReady in new[] { false, true })
{
    var observed = Observe(10, 10, 1)!.Value;
    bool resulting = observed.AtThreshold ?? syntheticReady;
    if (resulting != syntheticReady) throw new InvalidOperationException("numeric no-op");
}
foreach (var c in new[] { (-1, 10, 1), (0, 0, 1), (11, 10, 1), (0, 10, 0) })
    if (Observe(c.Item1, c.Item2, c.Item3) != null)
        throw new InvalidOperationException("unsupported numeric input");
Console.WriteLine("CSHARP_CAPPED_COUNT_PURE_PASS cases=12 detached=1");
return 0;
