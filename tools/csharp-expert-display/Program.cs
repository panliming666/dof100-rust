using System.Security.Cryptography;
using System.Text.Json;
using System.Text.Json.Nodes;
using FreshRoot;

const string Pin = "68d38fbd5e2a26e6cbef6a500325a27299ddac1f";
static void Check(bool ok)
{
    if (!ok) throw new InvalidDataException("ordinary profession read assertion");
}
try
{
    Check(args.Length == 0 && Environment.GetEnvironmentVariable("SOURCE_COMMIT") == Pin);
    var row = new CharRow(1,"profession-display-fixture",0,"Local",80,0,"{}");
    // Detached ordinary existing display inputs, not a claim of profession
    // qualification or acquisition. The three recipe IDs are the actual
    // fixed original paths' existing definitions. No crafting, writing,
    // currency, character advancement or listener is invoked.
    var paths = ExpertJobs.Paths.ToDictionary(p => p.Id);
    Check(paths.Count == 4 && paths[1].Recipe == 10015129 &&
        paths[2].Recipe == 2600149 && paths[4].Recipe == 2600083);
    var values = new JsonNode?[] {
        null, null,
        JsonSerializer.SerializeToNode(new {id=0,giveups=2}),
        JsonSerializer.SerializeToNode(new {id=1,exp=500,level=6,machine_level=6,durability=100,giveups=1,recipes=new[]{paths[1].Recipe}}),
        JsonSerializer.SerializeToNode(new {id=2,exp=500,level=6,giveups=1,recipes=new[]{paths[2].Recipe}}),
        JsonSerializer.SerializeToNode(new {id=3,exp=700,level=8,machine_level=7,durability=100,giveups=0}),
        JsonSerializer.SerializeToNode(new {id=4,exp=500,level=6,giveups=0,recipes=new[]{paths[4].Recipe}})
    };
    using var digest = IncrementalHash.CreateHash(HashAlgorithmName.SHA256);
    for(int i=0;i<values.Length;i++)
    {
        var doc = new JsonObject();
        if(i != 0) doc["expert_job"] = values[i];
        var existing = row with{StateJson=doc.ToJsonString()};
        var before = existing.StateJson;
        byte[] actual = ExpertJobs.Details(existing);
        Check(actual.Length >=2);
        Check(actual[1] == (i<3?0:i-2));
        Check(existing.StateJson == before);
        digest.AppendData(actual);
    }
    Console.WriteLine($"CSHARP_EXPERT_DISPLAY_PASS cases={values.Length} professions=4 sha256={Convert.ToHexString(digest.GetHashAndReset()).ToLowerInvariant()} no_state=true");
    return 0;
}
catch
{
    Console.Error.WriteLine("CSHARP_EXPERT_DISPLAY_FAIL");
    return 1;
}
