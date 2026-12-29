using System.Text;
using System.Text.Json;
using System.Text.RegularExpressions;
using FreshRoot;

Encoding.RegisterProvider(CodePagesEncodingProvider.Instance);
if (args.Length != 2 || args[0] is not ("--metadata" or "--source"))
    throw new ArgumentException("Explicit aurora evidence mode and output");
const string sourceCommit = "c1a8d2be81b08db83ca07f8595bc9188253f1f09";
if (Environment.GetEnvironmentVariable("SOURCE_COMMIT") != sourceCommit)
    throw new InvalidDataException("Pinned aurora source commitment");
string rustCommit = Environment.GetEnvironmentVariable("RUST_COMMIT") ?? "";
if (!Regex.IsMatch(rustCommit, "^[a-f0-9]{40}$")) throw new InvalidDataException("Aurora Rust commitment");
var qualification = new List<object>();
for (int job = 0; job < 16; job++)
foreach (long item in new long[] { 401590160, 401590161, 401590162, 401590163 })
foreach (int ability in new int[] { -1, 0, 1, 7, 255, int.MaxValue })
{
    // The row is input only: no store, account or entitlement is manufactured.
    var row = new CharRow(1, "aurora_qualification", 0, "Aurora", 1, job, "{}");
    qualification.Add(new { Item = item, Job = job, Ability = ability,
        Allowed = AvatarOptionRules.CanWear(row, item, ability), Part = CharStore.AvatarWornSlot(item) });
}
try
{
    object? network = args[0] == "--source" ? await NativeAuroraSourceOracle.Read(Path.GetDirectoryName(Path.GetFullPath(args[1]))!) : null;
    File.WriteAllBytes(args[1], JsonSerializer.SerializeToUtf8Bytes(new
    { Schema = 1, SourceCommit = sourceCommit, RustCommit = rustCommit, Qualification = qualification, Network = network }));
    Console.WriteLine($"CSHARP_C1_AURORA_QUALIFICATION_PASS rows={qualification.Count}");
}
catch (Exception error)
{
    Console.Error.WriteLine("FIXTURE_CHECKPOINT aurora_failed");
    Console.Error.WriteLine("Source stage: " + NativeAuroraSourceOracle.Stage);
    Console.Error.WriteLine("Source exception type: " + error.GetType().Name);
    Environment.ExitCode = 1;
}
