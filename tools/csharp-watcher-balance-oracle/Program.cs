using System.Text.Json;
using FreshRoot;

// Invoke the frozen source's actual pure getter. No source modification,
// database, traffic, credential, gameplay acquisition or balance write.
const string Pin = "68d38fbd5e2a26e6cbef6a500325a27299ddac1f";
var cases = new (string Name, string State, int Expected)[] {
    ("absent", "{}", 0),
    ("null", "{\"watcher_gauge\":null}", 0),
    ("zero", "{\"watcher_gauge\":0}", 0),
    ("one", "{\"watcher_gauge\":1}", 1),
    ("max", "{\"watcher_gauge\":300000}", 300000),
    ("other", "{\"watcher_gauge\":123456}", 123456),
    ("negative", "{\"watcher_gauge\":-1}", -1),
    ("above", "{\"watcher_gauge\":300001}", -1),
    ("overflow", "{\"watcher_gauge\":2147483648}", -1),
    ("fraction", "{\"watcher_gauge\":1.5}", -1),
    ("string", "{\"watcher_gauge\":\"1\"}", -1),
    ("boolean", "{\"watcher_gauge\":true}", -1),
    ("array", "{\"watcher_gauge\":[]}", -1),
    ("object", "{\"watcher_gauge\":{}}", -1),
};
try {
    if (args.Length != 0 && (args.Length != 2 || args[0] != "--fixture"))
        throw new InvalidDataException();
    var observed = new Dictionary<string, int>();
    foreach (var c in cases) {
        var row = new CharRow(7, "synthetic_getter_only", 0, "Watcher", 100, 0, c.State);
        var value = CharStore.WatcherGauge(row);
        if (value != c.Expected || row.StateJson != c.State) throw new InvalidDataException();
        observed.Add(c.Name, value);
    }
    if (args.Length == 2) {
        // Only absolute synthetic getter values and source pin; no raw rows.
        using var output = new FileStream(args[1], FileMode.CreateNew, FileAccess.Write, FileShare.None);
        JsonSerializer.Serialize(output, new { Format = 1, Source = Pin, Values = observed });
        output.Flush(true);
    }
    Console.WriteLine("CSHARP_WATCHER_BALANCE_PURE_PASS cases=14 valid=6 invalid=8 read_only=true");
    return 0;
} catch {
    Console.Error.WriteLine("WATCHER_BALANCE_SOURCE_FAILURE");
    return 1;
}
