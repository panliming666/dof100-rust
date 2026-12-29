using System.Globalization;
using System.Reflection;
using System.Security.Cryptography;
using System.Text.Json;
using System.Text.Json.Nodes;
using FreshRoot;

try
{
    const string pin = "c1a8d2be81b08db83ca07f8595bc9188253f1f09";
    if (args.Length != 3) throw new ArgumentException("Private qualified fixture, exact SHA256 and output required");
    byte[] sourceBytes = File.ReadAllBytes(args[0]);
    if (sourceBytes.Length > 67108864 || Convert.ToHexString(SHA256.HashData(sourceBytes)).ToLowerInvariant() != args[1])
        throw new InvalidDataException("Exact input source fixture required");
    using var input = JsonDocument.Parse(sourceBytes);
    if (input.RootElement.GetProperty("SourceCommit").GetString() != pin)
        throw new InvalidDataException("Input source pin");
    var originalCase = input.RootElement.GetProperty("Cases")[0];
    var original = originalCase.GetProperty("SelectedBefore").Deserialize<CharRow>()!;
    int skill = originalCase.GetProperty("Skill").GetInt32();
    if (originalCase.GetProperty("Mode").GetString() != "Town" || skill <= 0 || !CharStore.GetSkills(original).ContainsKey(skill))
        throw new InvalidDataException("Actual C4 selected learned skill context required");
    var probes = new (string Name, string Input)[] {
        ("canonical", "BA=="), ("empty", ""), ("leading-space", " BA=="),
        ("trailing-space", "BA== "), ("internal-space", "B A = ="),
        ("ascii-four", " \tB\rA\n== "), ("only-ascii-four", " \t\r\n"),
        ("vertical-tab", "B\vA=="), ("form-feed", "B\fA=="),
        ("nbsp", "B\u00a0A=="), ("unicode-separator", "B\u2028A=="),
        ("nonzero-low-bits-one", "BB=="), ("nonzero-low-bits-max", "BP=="),
        ("two-byte-canonical", "BAQ="), ("two-byte-low-bits-one", "BAR="),
        ("two-byte-low-bits-max", "BAT="), ("missing-padding", "BA"),
        ("short-padding", "BA="), ("extra-padding", "BA==="),
        ("padding-only", "=="), ("embedded-padding", "B=A="),
        ("url-dash", "B-=="), ("url-underscore", "B_=="), ("punctuation", "B!=="),
        ("trailing-ascii-four", "BA==\t\r\n"), ("trailing-garbage", "BA==Z")
    };
    var getter = typeof(CharStore).GetMethod("SkillCommands", BindingFlags.Static | BindingFlags.NonPublic)!;
    var checks = new List<object>(); int accepted = 0;
    foreach (var probe in probes)
    {
        var state = JsonNode.Parse(original.StateJson)!.AsObject();
        state["skill_commands"] = new JsonObject { [skill.ToString(CultureInfo.InvariantCulture)] = probe.Input };
        var row = original with { StateJson = state.ToJsonString() };
        byte[]? decoded = null; string? error = null;
        try { decoded = ((Dictionary<int, byte[]>)getter.Invoke(null, [row])!)[skill]; }
        catch (TargetInvocationException failure) when (failure.InnerException is JsonException or FormatException)
        { error = failure.InnerException.GetType().Name; }
        if (error == null) accepted++;
        checks.Add(new { probe.Name, probe.Input, Accepted = error == null, Decoded = decoded, Error = error });
    }
    string output = Path.GetFullPath(args[2]); Directory.CreateDirectory(Path.GetDirectoryName(output)!);
    File.WriteAllBytes(output, JsonSerializer.SerializeToUtf8Bytes(new { SourceCommit = pin, InputSha256 = args[1], Scope = "original-SkillCommands-pure-byte-array-reader", Checks = checks }));
    Console.WriteLine($"CSHARP_SKILL_COMMAND_BYTES_SOURCE_PASS cases={checks.Count} accepted={accepted} original-getter=true no-mysql=true");
}
catch
{
    Console.Error.WriteLine("CSHARP_SKILL_COMMAND_BYTES_SOURCE_FAIL unhandled=true");
    Environment.ExitCode = 1;
}
