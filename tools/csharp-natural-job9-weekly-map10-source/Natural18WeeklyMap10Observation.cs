// Read-only assertions for an original normal weekly-only map10 observation.
// The enclosing existing source fixture must establish the actual legal
// current ordinary owner, enabled original event, hostile defeat and saved
// settlement. This helper never invokes a game action or produces a receipt.
using System;
using System.Linq;
using System.Text.Json.Nodes;

internal static class Natural18WeeklyMap10Observation
{
    internal sealed record Seen(
        int Character, string Owner, int Day, long Entry,
        long MailboxRevision, JsonObject World, JsonObject Mailbox);

    private static void Need(bool ok)
    {
        if (!ok) throw new InvalidOperationException("ordinary weekly map10 observation mismatch");
    }
    private static long Num(JsonNode? n) =>
        n?.GetValue<long>() ?? throw new InvalidOperationException("missing observed numeric field");
    private static bool Equal(JsonNode? a, JsonNode? b) => JsonNode.DeepEquals(a,b);
    private static JsonObject OwnFestival(Seen s) =>
        s.Mailbox["Festivals"]?[s.Owner]?.AsObject() ??
        throw new InvalidOperationException("missing observed own festival");
    private static JsonNode? Recommended(Seen s) =>
        s.World["AdventureAccounts"]?[s.Owner]?["RecommendedWins"];

    // A true real weekly login/ready baseline is supplied by the source
    // fixture; if absent, fail rather than synthesize it. The role's ordinary
    // gameplay/EXP/gold/bag/card/return invariants remain separately asserted
    // by the unchanged original #846 checks.
    internal static void VerifyFirstClear(Seen before, Seen after)
    {
        Need(before.Character > 0 && before.Character == after.Character &&
            before.Owner.Length > 0 && before.Owner == after.Owner &&
            before.Day >= 3 && before.Day == after.Day &&
            before.Entry > 0 && before.Entry == after.Entry &&
            after.MailboxRevision == checked(before.MailboxRevision + 1));
        var prior = Recommended(before);
        Need(prior == null || prior is JsonArray { Count:0 });
        var expectedReceipt = new JsonObject
        {
            ["Character"]=after.Character, ["Entry"]=after.Entry,
            ["Dungeon"]=10, ["Day"]=after.Day, ["Jar"]=false, ["Panda"]=false,
            ["Flower"]=false, ["Stamp"]=false, ["Sky"]=false, ["StampStart"]=null,
            ["Sequence"]=1, ["Tree"]=false, ["Journey"]=false, ["Weekly"]=true
        };
        Need(Equal(Recommended(after), new JsonArray(expectedReceipt)));

        // Compare the whole actual original mailbox before/after. No
        // normalization of absent/old/future owner rows or unrelated fields.
        var old = OwnFestival(before);
        Need(Num(old["RecommendedThrough03"])==0);
        var expected = (JsonObject)before.Mailbox.DeepClone();
        var festival=expected["Festivals"]![before.Owner]!.AsObject();
        var weekly=festival["Weekly"]?.AsObject() ??
            throw new InvalidOperationException("missing observed weekly book");
        var counts=weekly["Counts"]?.AsArray() ??
            throw new InvalidOperationException("missing observed weekly counts");
        var last=weekly["LastClear"]?.AsObject() ??
            throw new InvalidOperationException("missing observed last clear");
        Need(Num(weekly["Week"])==(before.Day-3)/7 &&
            counts.Count==8 && counts.All(n=>Num(n)>=0) &&
            Num(counts[3])==0 && last.Count==0 &&
            weekly["Claimed"] is JsonObject {Count:0});
        counts[3]=1;
        last[before.Character.ToString(System.Globalization.CultureInfo.InvariantCulture)]=before.Entry;
        festival["RecommendedThrough03"]=1;
        Need(Equal(expected,after.Mailbox));
    }

    // Once the actual source document is committed, reselect/read/ordinary
    // return cannot repeat the fact or create extra mail. A subsequent normal
    // write may acknowledge/prune the separate pending Adventure receipt;
    // equality here intentionally covers only the durable mailbox.
    internal static void VerifyMailboxRetained(Seen after, Seen reread)
    {
        Need(after.Character==reread.Character && after.Owner==reread.Owner &&
            after.Day==reread.Day && after.MailboxRevision==reread.MailboxRevision &&
            Equal(after.Mailbox,reread.Mailbox));
    }

    // Use only payloads already observed through the existing source
    // read-model action at the same current owner's same week. No publication
    // or request is synthesized. For the actual first count, goal22 is still
    // unmet and points/other task rows/claim slots must be unchanged.
    internal static void VerifyFirstPanelChange(byte[] before,byte[] after)
    {
        Need(before.Length==225 && after.Length==225);
        int taskId=45, taskCount=49;
        Need(System.Buffers.Binary.BinaryPrimitives.ReadInt32LittleEndian(before.AsSpan(taskId,4))==4 &&
            System.Buffers.Binary.BinaryPrimitives.ReadInt32LittleEndian(before.AsSpan(taskCount,4))==0);
        var expected=(byte[])before.Clone();
        System.Buffers.Binary.BinaryPrimitives.WriteInt32LittleEndian(expected.AsSpan(taskCount,4),1);
        Need(expected.SequenceEqual(after));
    }
}
