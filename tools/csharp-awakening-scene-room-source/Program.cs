using System.Buffers.Binary;
using System.Text.Json;
using FreshRoot;

// Static fixed original source method only: no login, role, account, DB,
// runtime scene, accepted action, reward, network or fabricated live state.
if (args.Length != 1) throw new ArgumentException("local output path required");
const uint seed = 523124044;
var specs = new (uint Map, uint Seed, byte Transition, uint[] Excluded, int Count)[]
{
    (AwakeningTrial.Entry, seed, 0, [], 0),
    (AwakeningTrial.Battle, seed, 0, [], 4),
    (AwakeningTrial.Battle, seed, 2, [403,404], 2),
    (AwakeningTrial.Battle, seed, 2, [403,404,405], 1),
    (AwakeningTrial.Layer, seed, 1, [], 1),
    (AwakeningTrial.Layer, seed, 1, [402], 0),
    (EnlightenmentScene.Map, seed, 0, [], 2),
    (EnlightenmentScene.Map, seed, 0, [402], 1),
    (AwakeningTrial.Battle, 17, 0, [999999], 4),
};
if (AwakeningTrial.Dungeon != 100000194 || EnlightenmentScene.Dungeon != 100000175)
    throw new InvalidDataException("fixed source exclusive scene identity");
var cases = specs.Select(spec =>
{
    // Actual public deterministic source serialization. For transition
    // variants use the exact source SendTrialRoomAsync byte assignment.
    var body = Packets.StartMap(spec.Map, spec.Seed, new HashSet<uint>(spec.Excluded));
    if (body.Length != 23 + 22 * spec.Count || body[13] != 1 ||
        body[18] != spec.Count ||
        BinaryPrimitives.ReadUInt32LittleEndian(body.AsSpan(3, 4)) != spec.Seed ||
        BinaryPrimitives.ReadUInt32LittleEndian(body.AsSpan(14, 4)) != spec.Map)
        throw new InvalidDataException("fixed source static room shape");
    body[2] = spec.Transition;
    return new { spec.Map, spec.Seed, spec.Transition, spec.Excluded, Body = body };
}).ToArray();
var output = JsonSerializer.SerializeToUtf8Bytes(new
{
    SourceCommit = "fd72e69992bcdf9cf46257469944832420df8a28",
    Cases = cases
});
using (var file = new FileStream(Path.GetFullPath(args[0]), FileMode.CreateNew, FileAccess.Write, FileShare.None))
{
    file.Write(output);
    file.Flush(true);
}
Console.WriteLine("CSHARP_EXCLUSIVE_SCENE_CONTENT_PASS rooms=4 comparisons=9 static_only=true no_entry=true");
