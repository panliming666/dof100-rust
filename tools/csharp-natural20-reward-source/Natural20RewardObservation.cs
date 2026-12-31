// Read-only assertion helper for the fixed source ordinary earned growth
// level-tier observation. Does not call any game handler, mint a reward,
// open a connection, construct a role, or alter input observations.
using System;
using System.Linq;
using System.Text.Json.Nodes;

internal static class Natural20RewardObservation
{
    internal sealed record Seen(
        int Level, int InitialLevel, int RoleId, string Owner,
        long WorldRevision, long MailboxRevision, JsonObject Member, JsonObject Mailbox);

    private static void Need(bool ok)
    {
        if (!ok) throw new InvalidOperationException("ordinary growth tier observation mismatch");
    }

    private static long Num(JsonNode? o, string key) =>
        o?[key]?.GetValue<long>() ?? throw new InvalidOperationException("missing observed field");

    private static void Equal(JsonNode? a, JsonNode? b) =>
        Need(JsonNode.DeepEquals(a, b));

    // Call only on independently obtained original observations of the same
    // ordinary current role. Whole accounts/characters/other documents and
    // selected lifecycle must also be checked by the existing actual harness.
    internal static void VerifyAdjacentAcceptedTier(Seen before, Seen after,
        int priorClaimed, int expectedTier, long expectedItem, long began, long ended)
    {
        Need(before.Level == 20 && after.Level == before.Level &&
            before.InitialLevel == 2 && after.InitialLevel == before.InitialLevel &&
            before.RoleId > 0 && before.RoleId == after.RoleId &&
            before.Owner.Length > 0 && before.Owner == after.Owner &&
            priorClaimed is 0 or 10 && expectedTier == priorClaimed + 10 &&
            (expectedTier == 10 && expectedItem == 490025811 ||
             expectedTier == 20 && expectedItem == 490025814) &&
            Num(before.Member, "ClaimedLevelReward") == priorClaimed &&
            Num(after.Member, "ClaimedLevelReward") == expectedTier &&
            began > 0 && ended >= began &&
            after.WorldRevision == checked(before.WorldRevision + 1) &&
            after.MailboxRevision == checked(before.MailboxRevision + 1));

        // Compare the entire member record without a field-level whitelist
        // fallback. Only the source revision and consecutive claimed tier
        // may change in this already-confirmed current ordinary scope.
        var member = (JsonObject)before.Member.DeepClone();
        member["Revision"] = checked(Num(member, "Revision") + 1);
        member["ClaimedLevelReward"] = expectedTier;
        Equal(member, after.Member);

        var expected = (JsonObject)before.Mailbox.DeepClone();
        var mails = expected["Mails"]?.AsArray() ??
            throw new InvalidOperationException("missing observed mailbox");
        var receipts = expected["BladeSongDeliveries"]?.AsObject() ??
            throw new InvalidOperationException("missing observed receipts");
        int oldCount = priorClaimed == 0 ? 1 : 2;
        long next = checked(oldCount + 1);
        Need(mails.Count == oldCount && receipts.Count == oldCount &&
            Num(expected, "NextId") == next &&
            receipts[before.Owner + "/welcome"]?.GetValue<string>() == "");
        VerifyMail(mails[0]!, before.Owner, before.RoleId, 1, 490025807);
        if (priorClaimed == 10)
        {
            Need(receipts[before.Owner + "/level/10"]?.GetValue<string>() == "");
            VerifyMail(mails[1]!, before.Owner, before.RoleId, 2, 490025811);
        }
        var actualMails = after.Mailbox["Mails"]?.AsArray() ??
            throw new InvalidOperationException("missing observed after mailbox");
        Need(actualMails.Count == oldCount + 1);
        var newMail = actualMails[oldCount] ??
            throw new InvalidOperationException("missing observed new mail");
        VerifyMail(newMail, before.Owner, before.RoleId, next, expectedItem);
        long created = Num(newMail, "CreatedAt");
        long expiryBase = checked(Num(newMail, "ExpiresAt") - 30L * 86400L);
        Need(began <= created && created <= ended &&
            created <= expiryBase && expiryBase <= ended);
        string receipt = before.Owner + "/level/" + expectedTier;
        Need(!receipts.ContainsKey(receipt));
        receipts[receipt] = "";
        mails.Add(newMail.DeepClone());
        expected["NextId"] = checked(next + 1);
        Equal(expected, after.Mailbox);
    }

    private static void VerifyMail(JsonNode mail, string owner, int roleId, long id, long item)
    {
        Need(Num(mail, "Id") == id && Num(mail, "ToCharId") == roleId &&
            mail["ToAccount"]?.GetValue<string>() == owner &&
            mail["Sender"]?.GetValue<string>() == "成长加速作战！" &&
            mail["Title"]?.GetValue<string>() == "成长加速作战！" &&
            mail["Body"]?.GetValue<string>() == "[成长加速作战！]活动奖励已送达， 请注意查收。" &&
            Num(mail, "Gold") == 0 && Num(mail, "Cera") == 0 &&
            Num(mail, "CreatedAt") > 0 && Num(mail, "ExpiresAt") > Num(mail, "CreatedAt") &&
            mail["Read"]?.GetValue<bool>() == false && mail["Claimed"]?.GetValue<bool>() == false &&
            mail["GoldClaimed"]?.GetValue<bool>() == false && mail["Saved"]?.GetValue<bool>() == false);
        var items = mail["Items"]?.AsArray() ?? throw new InvalidOperationException("missing observed items");
        Need(items.Count == 1);
        var expected = new JsonObject
        {
            ["RawItem"] = null, ["Transfer"] = null, ["ItemId"] = item,
            ["Count"] = 1, ["Claimed"] = false
        };
        Equal(expected, items[0]);
        Need(mail.AsObject().Select(x => x.Key).OrderBy(x => x).SequenceEqual(
            new[]{"Id","ToCharId","ToAccount","Sender","Title","Body","Gold","Cera","Items",
                "CreatedAt","ExpiresAt","Read","Claimed","GoldClaimed","Saved"}.OrderBy(x => x)));
    }

    internal static void VerifyReadOnlyRetained(Seen before, Seen after)
    {
        Need(before.Level == after.Level && before.InitialLevel == after.InitialLevel &&
            before.RoleId == after.RoleId && before.Owner == after.Owner &&
            before.WorldRevision == after.WorldRevision && before.MailboxRevision == after.MailboxRevision);
        Equal(before.Member, after.Member);
        Equal(before.Mailbox, after.Mailbox);
    }
}
