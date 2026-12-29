using System.Buffers.Binary;
using System.Collections.Concurrent;
using System.Reflection;
using System.Text.Json;
using System.Text.Json.Nodes;
using FreshRoot;

// Only the existing authenticated natural fixture calls this after its real
// ordinary hand-in. No history, inventory, authority or runtime is seeded.
internal static class PrivateQuestIsolation
{
    private const uint Story = 3145;
    private static void Require(bool condition)
    {
        if (!condition) throw new InvalidOperationException();
    }

    private static bool Is(byte[] frame, byte kind, ushort op) =>
        frame.Length >= 16 && frame[0] == kind &&
        BinaryPrimitives.ReadUInt16LittleEndian(frame.AsSpan(1)) == op;

    private static bool Success(byte[][] frames, ushort op) =>
        frames.Count(frame => Is(frame, 1, op) && frame.Length > 16 && frame[16] == 1) == 1;

    private static CharRow[] Rows(Physical p) =>
        p.Characters.Select(raw => JsonSerializer.Deserialize<CharRow>(raw) ??
            throw new InvalidOperationException()).ToArray();

    private static CharRow Row(Physical p, int id) => Rows(p).Single(row => row.Id == id);

    private static bool EqualRow(CharRow a, CharRow b) =>
        JsonNode.DeepEquals(JsonSerializer.SerializeToNode(a), JsonSerializer.SerializeToNode(b));

    private static bool EqualPhysical(Physical a, Physical b) =>
        a.Revision == b.Revision && a.Globals == b.Globals &&
        a.Accounts.SequenceEqual(b.Accounts) && a.Characters.SequenceEqual(b.Characters) &&
        a.Documents.SequenceEqual(b.Documents);

    private static bool NonCharacterEqual(Physical a, Physical b) =>
        a.Globals == b.Globals && a.Accounts.SequenceEqual(b.Accounts) &&
        a.Documents.SequenceEqual(b.Documents);

    private static void GuardHistory(CharRow row, bool done)
    {
        Require(CharStore.GetCompletedQuests(row).SequenceEqual(done ? new[] { Story } : Array.Empty<uint>()) &&
            CharStore.GetAcceptedQuests(row).Count == 0 &&
            QuestCatalog.EffectiveCompleted(row).SequenceEqual(done ? new[] { Story } : Array.Empty<uint>()) &&
            !CharStore.WisdomReady(row, Story) &&
            !QuestCatalog.Shared(Story) &&
            CharStore.UnlockedStoryBooks(row).Count == 0);
    }

    private static void GuardNoShared(CharStore store, Physical state, string account, int a, int b)
    {
        var rows = Rows(state);
        Require(rows.Length == 2 && rows.All(row => row.AccountId == account) &&
            rows.Select(row => row.Id).Order().SequenceEqual(new[] { a, b }.Order()));
        GuardHistory(Row(state, a), true);
        GuardHistory(Row(state, b), false);
        // Read the original receipt getter; it is not a setter or a synthetic
        // receipt. These lawful roles have no account-wide history at all.
        var receipts = typeof(CharStore).GetMethod("EventQuestReceipts",
            BindingFlags.Instance | BindingFlags.NonPublic) ??
            throw new InvalidOperationException();
        Require(receipts.Invoke(store, new object[] { account }) is uint[] { Length: 0 });
    }

    private static GameSession Selected(Physical state, ConcurrentDictionary<int, GameSession> online,
        string account, int id)
    {
        var row = Row(state, id);
        Require(row.AccountId == account && online.Count == 1 &&
            online.TryGetValue(id, out _));
        var current = online[id];
        Require(current.Authed && current.Account == account && current.Selected?.Id == id &&
            current.Phase == "Town");
        return current;
    }

    // The original C7 can save a real allowed public-town location. Compare
    // that exact original single-field transition separately from C4; any
    // other source write is an unexpected phase, never waived as "sync".
    private static async Task LeaveAsync(GameServer game, NativeClient client, Func<Physical> capture,
        ConcurrentDictionary<int, GameSession> online, string account, int id)
    {
        var before = capture();
        var session = Selected(before, online, account, id);
        var current = Row(before, id);
        var position = new TownResume(session.Town, session.Area, session.X, session.Y, session.Dir);
        var can = typeof(GameServer).GetMethod("CanUseTownResume",
            BindingFlags.Instance | BindingFlags.NonPublic) ??
            throw new InvalidOperationException();
        bool saveLocation = can.Invoke(game, new object[] { session, session.Town }) is true &&
            position.Allowed(current) && TownResume.Read(current) != position;
        Require(Success(await client.Exchange(7, Array.Empty<byte>()), 7));
        var after = capture();
        Require(online.IsEmpty);
        if (!saveLocation)
        {
            Require(EqualPhysical(before, after));
            return;
        }
        var expected = JsonNode.Parse(current.StateJson)!.AsObject();
        expected[TownResume.Key] = JsonSerializer.SerializeToNode(position);
        var wanted = current with { StateJson = expected.ToJsonString() };
        Require(after.Revision == checked(before.Revision + 1) &&
            NonCharacterEqual(before, after) &&
            Rows(before).All(row => EqualRow(row.Id == id ? wanted : row, Row(after, row.Id))) &&
            before.Characters.Length == after.Characters.Length);
    }

    // This is a detached, read-only source oracle for the *one* independent
    // account display save during the first A selection after real B creation.
    // No other account field, role, receipt, or document may change.
    private static void FirstRosterDisplayWrite(Physical before, Physical after, string account,
        int selectedId, DateTimeOffset started)
    {
        Require(after.Revision == checked(before.Revision + 1) &&
            before.Accounts.SequenceEqual(after.Accounts) &&
            before.Characters.SequenceEqual(after.Characters) &&
            before.Documents.SequenceEqual(after.Documents));
        var rows = Rows(before).OrderBy(row => row.Slot).ThenBy(row => row.Id).ToArray();
        Require(rows.Length == 2 && rows.All(row => row.AccountId == account) &&
            rows.Any(row => row.Id == selectedId));
        var second = rows.Single(row => row.Id != selectedId);
        Require(second.Level == 1 && second.Job == 9 && CharStore.GetGrowType(second) == 0 &&
            CharStore.GetExp(second) == 0);
        var now = DateTimeOffset.UtcNow;
        var serviceDate = started.ToOffset(TimeSpan.FromHours(8)).AddHours(-6).Date;
        Require(now.ToOffset(TimeSpan.FromHours(8)).AddHours(-6).Date == serviceDate);
        int day = DateOnly.FromDateTime(serviceDate).DayNumber;
        int week = (serviceDate - new DateTime(2018, 2, 22)).Days / 7;
        int month = serviceDate.Year * 100 + serviceDate.Month;

        var expected = JsonNode.Parse(before.Globals)!.AsObject();
        var owner = expected["AdventureAccounts"]?[account] as JsonObject ??
            throw new InvalidOperationException();
        Require(owner["LoginDay"]?.GetValue<int>() >= day &&
            owner["CapsuleWeek"]?.GetValue<int>() == week &&
            owner["Month"]?.GetValue<int>() == month);
        string original = owner["AradState"]?.GetValue<string>() ??
            throw new InvalidOperationException();
        var detached = JsonSerializer.Deserialize<AradAccount>(original) ??
            throw new InvalidOperationException();
        var old = JsonNode.Parse(original)!.AsObject();
        Require(JsonNode.DeepEquals(old, JsonSerializer.SerializeToNode(detached)) &&
            detached.Roster.Heroes.Count == 1 && detached.Roster.Heroes[0].Id == selectedId &&
            detached.Current == null && detached.Campaign.Runs.Count == 0 &&
            detached.Campaign.RestUntil.Count == 0 && detached.Gabriel.Day >= day);
        var previousHero = JsonSerializer.SerializeToNode(detached.Roster.Heroes.Single());

        // These routines operate on a newly deserialized, detached copy only.
        // Guard against rollover or time-driven campaign changes rather than
        // accepting them as part of this one permitted roster display update.
        AradGabriel.RollOver(detached.Gabriel, day);
        AradCampaign.Advance(detached.Campaign, started, true);
        AradCampaign.Advance(detached.Campaign, now, true);
        Require(JsonNode.DeepEquals(old, JsonSerializer.SerializeToNode(detached)));
        AradRoster.Sync(detached.Roster, rows);
        Require(detached.Roster.Heroes.Select(hero => hero.Id).SequenceEqual(rows.Select(row => row.Id)) &&
            JsonNode.DeepEquals(previousHero,
                JsonSerializer.SerializeToNode(detached.Roster.Heroes.Single(hero => hero.Id == selectedId))));
        var added = detached.Roster.Heroes.Single(hero => hero.Id == second.Id);
        Require(added.Job == second.Job && added.Grow == AdventureRules.Branch(second) &&
            added.Grade == 5 && added.Exp == 0 && added.RewardLevel == 0);

        // All non-hero Arad state, including seats, rewards, and game progress
        // stays byte-for-byte in the source serialization semantics.
        var expectedArad = old.DeepClone().AsObject();
        expectedArad["Roster"]!.AsObject()["Heroes"] = JsonSerializer.SerializeToNode(detached.Roster.Heroes);
        Require(JsonNode.DeepEquals(expectedArad, JsonSerializer.SerializeToNode(detached)));
        owner["AradState"] = JsonSerializer.Serialize(detached);
        // Source SaveAdventureData changes only the expected account record.
        // Comparing the complete resulting JSON keeps every other global and
        // all account quest facts intact; do not drop or ignore any field.
        Require(JsonNode.DeepEquals(expected, JsonNode.Parse(after.Globals)));
    }

    private static async Task SelectAsync(CharStore store, GameServer game, NativeClient client,
        Func<Physical> capture, ConcurrentDictionary<int, GameSession> online, string account,
        int id, bool done, bool firstRosterDisplay, string label, Action<string> phase)
    {
        var before = capture();
        var roster = store.ListCharacters(account);
        int index = roster.FindIndex(row => row.Id == id);
        Require(index >= 0 && index < ushort.MaxValue && online.IsEmpty);
        var started = DateTimeOffset.UtcNow;
        Require(Success(await client.Exchange(4, BitConverter.GetBytes((ushort)index)), 4));
        phase(label + "-selected");
        var afterSelection = capture();
        var selected = Selected(afterSelection, online, account, id);
        GuardHistory(Row(afterSelection, id), done);
        // Any ordinary independent C4 save is left as a precise observed
        // failure for this zero-write subset, not silently attributed to sync.
        phase(label + "-selection-physical");
        if (firstRosterDisplay) FirstRosterDisplayWrite(before, afterSelection, account, id, started);
        else Require(EqualPhysical(before, afterSelection));
        Require(selected.EntryQuestSyncPending);
        // The original readiness command publishes the final task snapshot.
        // Use the existing authenticated client exchange; only compare the
        // observed original results, never generate a quest or its history.
        phase(label + "-ready");
        byte[][] ready = await client.Exchange(63, Array.Empty<byte>());
        var after = capture();
        selected = Selected(after, online, account, id);
        Require(!selected.EntryQuestSyncPending && Success(ready, 63));
        var row = selected.Selected!;
        GuardHistory(row, done);
        phase(label + "-snapshot");
        var active = ready.Single(frame => Is(frame, 0, 561));
        var completed = ready.Single(frame => Is(frame, 0, 342));
        var available = ready.Single(frame => Is(frame, 0, 21));
        Require(active.AsSpan(16).SequenceEqual(Packets.ActiveQuestList(
            QuestCatalog.EffectiveAccepted(row, selected.AcceptedQuests), row)) &&
            Wire.ZlibDecompress(completed.AsSpan(16).ToArray()).SequenceEqual(
                Wire.ZlibDecompress(QuestCatalog.Completed(row))) &&
            available.AsSpan(16).SequenceEqual(Packets.QuestList(row.Level,
                QuestCatalog.Available(row, game.Activities))));
        // The initial legal creation is measured separately. For these
        // subsequent warm observations reject any unexplained C4/ready write.
        phase(label + "-ready-physical");
        Require(EqualPhysical(afterSelection, after));
    }

    internal static async Task<object> ObserveAsync(CharStore store, GameServer game, string account,
        CharRow roleA, Func<Physical> capture, ConcurrentDictionary<int, GameSession> online,
        NativeClient client, byte[] secondCreate, Action<string> phase)
    {
        phase("private-quest-isolation-natural-checkpoint");
        var original = capture();
        Require(Rows(original).Length == 1 && roleA.AccountId == account &&
            EqualRow(roleA, Row(original, roleA.Id)));
        GuardHistory(roleA, true);
        Require(Selected(original, online, account, roleA.Id).Selected?.Id == roleA.Id);

        phase("private-quest-isolation-return-roster");
        await LeaveAsync(game, client, capture, online, account, roleA.Id);
        var beforeCreate = capture();
        phase("private-quest-isolation-create-second");
        Require(Success(await client.Exchange(5, secondCreate), 5));
        var created = capture();
        Require(Rows(created).Length == 2 && Rows(created).All(row => row.AccountId == account) &&
            EqualRow(Row(beforeCreate, roleA.Id), Row(created, roleA.Id)) && online.IsEmpty);
        var b = Rows(created).Single(row => row.Id != roleA.Id);
        Require(b.Job == roleA.Job && b.Level == 1 && CharStore.GetExp(b) == 0 &&
            !CharStore.IsTutorialFinished(b) && CharStore.GetGrowType(b) == 0);
        GuardNoShared(store, created, account, roleA.Id, b.Id);

        // The new role's persisted original default state is the initial
        // baseline. No fabricated prior state or extra reward is added.
        int[] sequence = { roleA.Id, b.Id, roleA.Id, b.Id };
        for (int i = 0; i < sequence.Length; i++)
        {
            if (i != 0)
            {
                phase("private-quest-isolation-switch-" + (i + 1) + "-leave");
                await LeaveAsync(game, client, capture, online, account, sequence[i - 1]);
            }
            phase("private-quest-isolation-switch-" + (i + 1) + "-select");
            GuardNoShared(store, capture(), account, roleA.Id, b.Id);
            await SelectAsync(store, game, client, capture, online, account, sequence[i], sequence[i] == roleA.Id, i == 0,
                "private-quest-isolation-switch-" + (i + 1), phase);
            GuardNoShared(store, capture(), account, roleA.Id, b.Id);
        }
        return new { Roles = 2, NaturalHandIn = 1, Switches = 4, PrivateHistory = true,
            SyncNoWrite = true, NextAccepted = 0 };
    }
}
