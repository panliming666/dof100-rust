using System.Security.Cryptography;
using System.Text.Json;
using System.Text.Json.Nodes;
using FreshRoot;

const string Pin = "68d38fbd5e2a26e6cbef6a500325a27299ddac1f";
static void Check(bool ok)
{
    if (!ok) throw new InvalidDataException("ordinary skill command display assertion");
}
try
{
    Check(args.Length == 0 && Environment.GetEnvironmentVariable("SOURCE_COMMIT") == Pin);
    // Detached original starter display only: no account, database,
    // learning, command save, progression, listener or gameplay.
    var row = new CharRow(1, "display-fixture", 0, "Local", 1, 0,
        JsonSerializer.Serialize(new { level = 1, grow_type = 0, skills = Array.Empty<int[]>(),
            sp_spent = 0, completed_quests = Array.Empty<uint>() }));
    byte[] Read(CharRow existing)
    {
        var known = CharStore.GetSkills(existing);
        Check(known.ContainsKey(5) && !known.ContainsKey(0));
        Check(CharStore.GetCompletedQuests(existing).Count == 0);
        var display = known.OrderBy(pair => pair.Value.Slot)
            .Select(pair => (pair.Value.Slot, pair.Key,
                FixedSkillLevels.Rank(pair.Key, pair.Value.Level, 0, existing.Level, false))).ToArray();
        string before = existing.StateJson;
        var packet = Packets.BuildSkillInfo(checked((int)CharStore.AvailableSp(existing)),
            display, CharStore.AvailableTp(existing), CharStore.SkillCommands(existing));
        Check(existing.StateJson == before);
        return packet;
    }
    CharRow With(string value)
    {
        var state = JsonNode.Parse(row.StateJson)!.AsObject();
        state["skill_commands"] = JsonNode.Parse(value);
        return row with { StateJson = state.ToJsonString() };
    }
    var baseline = Read(row);
    var positive = Read(With("{\"5\":\"BA==\"}"));
    Check(!positive.SequenceEqual(baseline));
    var cases = new[] {
        baseline,
        Read(With("null")),
        positive,
        Read(With("{\"-7\":\"BA==\",\"0\":\"BA==\",\"5\":\"BA==\",\"2147483647\":\"BA==\"}")),
        Read(With("{\"-7\":\"BA==\",\"0\":\"BA==\"}")),
        Read(With("{\"2147483647\":\"BA==\"}"))
    };
    Check(cases[1].SequenceEqual(baseline) && cases[3].SequenceEqual(positive) &&
        cases[4].SequenceEqual(baseline) && cases[5].SequenceEqual(baseline));
    foreach (string malformed in new[]{
        "{\"2147483648\":\"BA==\"}", "{\"-2147483649\":\"BA==\"}",
        "{\"-7\":\"!\",\"5\":\"BA==\"}", "{\"5\":\"!\"}"})
    {
        bool rejected = false;
        try { _ = CharStore.SkillCommands(With(malformed)); }
        catch(JsonException) { rejected = true; }
        Check(rejected);
    }
    using var digest = IncrementalHash.CreateHash(HashAlgorithmName.SHA256);
    foreach(byte[] packet in cases) digest.AppendData(packet);
    Console.WriteLine($"CSHARP_SKILL_COMMAND_DISPLAY_PASS cases=6 invalid=4 sha256={Convert.ToHexString(digest.GetHashAndReset()).ToLowerInvariant()} no_state=true");
    return 0;
}
catch
{
    Console.Error.WriteLine("CSHARP_SKILL_COMMAND_DISPLAY_FAIL");
    return 1;
}
