using System.Buffers.Binary;
using System.Text.Json;
using System.Text.Json.Nodes;
using FreshRoot;

// This continuation has no independent login, entry, state seeding or command
// sender. The already-verified natural story harness is its only caller.
// Invoke only from an explicit future source-only mode after its real
// six-room clear, settlement, return and reselect assertions all pass.
internal static class Natural3145HandIn
{
    private const uint Story = 3145;
    private const uint Next = 4873;

    internal sealed record Summary(int HandIn, int DuplicateHandIn, int Reselect,
        int NextAccepted, int EarlyHandInRejected, int WrongAreaRejected,
        int Meeting, int RepeatMeeting, int NextReselect, bool NextReadyOnly);

    private static void Require(bool condition)
    {
        if (!condition) throw new InvalidOperationException();
    }

    private static ushort Opcode(byte[] frame) =>
        BinaryPrimitives.ReadUInt16LittleEndian(frame.AsSpan(1));

    private static bool Reply(byte[] frame, ushort opcode, bool success) =>
        frame.Length > 16 && frame[0] == 1 && Opcode(frame) == opcode &&
        frame[16] == (success ? 1 : 0);

    private static bool Notice(byte[] frame, ushort opcode) =>
        frame.Length > 16 && frame[0] == 0 && Opcode(frame) == opcode;

    private static uint[] RawIds(CharRow row, string key) =>
        JsonNode.Parse(row.StateJson)![key]!.AsArray()
            .Select(value => value!.GetValue<uint>()).ToArray();

    private static bool RawFlag(CharRow row, string section, uint quest) =>
        JsonNode.Parse(row.StateJson)?[section]?[quest.ToString()]?.GetValue<bool>() == true;

    private static Dictionary<long, long> Bag(CharRow row) =>
        CharStore.GetInventory(row).GroupBy(item => item.ItemId)
            .ToDictionary(group => group.Key, group => group.Sum(item => (long)item.Count));

    private static bool EqualBag(Dictionary<long, long> expected, CharRow actual)
    {
        var bag = Bag(actual);
        return expected.Count == bag.Count &&
            expected.All(entry => bag.TryGetValue(entry.Key, out long count) && count == entry.Value);
    }

    private static bool SameOrdinaryAssets(CharRow before, CharRow after) =>
        CharStore.GetExp(before) == CharStore.GetExp(after) &&
        CharStore.GetFatigue(before) == CharStore.GetFatigue(after) &&
        CharStore.GetGold(before) == CharStore.GetGold(after) &&
        CharStore.GetCera(before) == CharStore.GetCera(after) &&
        before.Level == after.Level && before.Job == after.Job &&
        CharStore.GetGrowType(before) == CharStore.GetGrowType(after) &&
        EqualBag(Bag(before), after) &&
        CharStore.GetInventory(before).OrderBy(item => item.Slot)
            .SequenceEqual(CharStore.GetInventory(after).OrderBy(item => item.Slot)) &&
        CharStore.GetEquipment(before).OrderBy(item => item.EquipSlot).Select(item => (item.EquipSlot, item.ItemId))
            .SequenceEqual(CharStore.GetEquipment(after).OrderBy(item => item.EquipSlot)
                .Select(item => (item.EquipSlot, item.ItemId)));

    private static bool SameNonCharacter(Physical before, Physical after) =>
        before.Globals == after.Globals && before.Accounts.SequenceEqual(after.Accounts) &&
        before.Documents.SequenceEqual(after.Documents);

    internal static async Task<Summary> ContinueAsync(
        CharStore store, GameServer game, Func<Physical> capture,
        Func<Physical, CharRow?> role, Func<Physical, GameSession?> current,
        Func<string, ushort, byte[], bool, Task<byte[][]>> step,
        Func<ushort, uint, byte[]> questRequest, Func<byte, byte[]> townAreaRequest,
        Action<string> phase, bool handInOnly = false)
    {
        phase("handin-actual-predecessor");
        var beforePhysical = capture();
        var before = role(beforePhysical) ?? throw new InvalidOperationException();
        var owner = current(beforePhysical) ?? throw new InvalidOperationException();
        // All eligibility is read out of the actual, reselected source role.
        // No fabricated readiness, item, completed predecessor or level.
        Require(beforePhysical.Characters.Length == 1 &&
            owner.Selected?.Id == before.Id && owner.Account == before.AccountId &&
            owner.Phase == "Town" && before.Job == 9 && before.Level < 100 &&
            CharStore.IsTutorialFinished(before) &&
            RawIds(before, "accepted_quests").SequenceEqual(new[] { Story }) &&
            RawIds(before, "completed_quests").Length == 0 &&
            RawFlag(before, "wisdom_map_ready", Story) &&
            CharStore.WisdomReady(before, Story) && CharStore.QuestRemaining(before, Story) == 0 &&
            QuestCatalog.CharacterEligible(before, Story) &&
            QuestCatalog.RequirementsMet(before, Story) &&
            !QuestCatalog.CanAccept(before, Next, game.Activities));

        // The normal post-command source hook may sync an actual pending
        // Adventure challenge or cross a service-day boundary. Only the
        // already initialized, ordinary same-day source role is in scope.
        // Every check below is a real read; it never refreshes a ledger,
        // changes a clock, clears a pending receipt or changes eligibility.
        int serviceDay = CharStore.AdventureServiceDay();
        void GuardOrdinaryContext(Physical physical, CharRow row)
        {
            var live = current(physical) ?? throw new InvalidOperationException();
            Require(!game.Activities.Read().MasterEnabled &&
                CharStore.AdventureServiceDay() == serviceDay &&
                live.Selected?.Id == row.Id && live.Account == row.AccountId &&
                live.AdventureOwner == row.Id && live.AdventureDay == serviceDay &&
                live.AradRefreshAt == 0 && store.AdventureFor(row.AccountId).Level == 1 &&
                store.AdventureChallenges(row.AccountId, refreshRoster: false)
                    .All(challenge => !challenge.Completed || challenge.Claimed));
        }
        phase("handin-current-default-context");
        GuardOrdinaryContext(beforePhysical, before);

        // The earlier actual return consumed the original card. Prove that
        // the same physical historical marker/receipt survives normal C34 and
        // re-selection; no recovery, cleanup or new receipt is requested.
        phase("handin-archive-before");
        var archive = JsonNode.Parse(before.StateJson)!.AsObject();
        long entryTicks = archive["story_clear_entry"]!.GetValue<long>();
        string receiptKey = $"card:{entryTicks}";
        var originalReceipts = archive["dungeon_reward_receipts"]!.DeepClone();
        static bool NoPending(JsonObject state, string key) =>
            state[key] == null || state[key] is JsonObject { Count: 0 };
        void GuardArchive(CharRow row, bool completed)
        {
            var state = JsonNode.Parse(row.StateJson)!.AsObject();
            Require(entryTicks > 0 &&
                state["story_clear_entry"]?.GetValue<long>() == entryTicks &&
                state["dungeon_reward_receipts"]?[receiptKey]?.GetValue<bool>() == true &&
                JsonNode.DeepEquals(state["dungeon_reward_receipts"], originalReceipts) &&
                NoPending(state, "pending_story_cards") &&
                NoPending(state, "pending_story_card_mail"));
            if (completed)
                Require(state["wisdom_map_ready"] is JsonObject { Count: 0 });
        }
        GuardArchive(before, completed: false);

        phase("handin-original-rule");
        // Observe the actual original reward computation with the real current
        // role, not a fixture grant. Membership/contract comes from the actual
        // existing source account. The next task's minimum is Lv1, so this
        // ordinary first hand-in does not need an inferred story-level floor.
        var reward = QuestRewards.Resolve(before, Story, 0) ?? throw new InvalidOperationException();
        uint expectedExperience = store.GrowthContractExp(before, reward.Exp, quest: true);
        var expectedBag = Bag(before);
        foreach (var (item, count) in reward.Items)
        {
            Require(count > 0);
            expectedBag[item] = checked(expectedBag.GetValueOrDefault(item) + count);
        }
        Require(expectedExperience > 0 && reward.Items.Count > 0);

        var handin = await step("handin-3145", 34, questRequest(34, Story), false);
        phase("handin-current-default-context-after");
        var afterPhysical = capture();
        var after = role(afterPhysical) ?? throw new InvalidOperationException();
        GuardOrdinaryContext(afterPhysical, after);
        phase("handin-archive-after");
        GuardArchive(after, completed: true);
        phase("handin-original-assets");
        Require(after.Id == before.Id && after.Job == before.Job &&
            CharStore.GetGrowType(after) == CharStore.GetGrowType(before) &&
            CharStore.GetExp(after) == checked(CharStore.GetExp(before) + expectedExperience) &&
            (long)CharStore.GetGold(after) == (long)CharStore.GetGold(before) + reward.Gold &&
            CharStore.GetCera(after) == CharStore.GetCera(before) &&
            CharStore.GetFatigue(after) == CharStore.GetFatigue(before) &&
            EqualBag(expectedBag, after) &&
            CharStore.GetEquipment(before).OrderBy(item => item.EquipSlot).Select(item => (item.EquipSlot, item.ItemId))
                .SequenceEqual(CharStore.GetEquipment(after).OrderBy(item => item.EquipSlot)
                    .Select(item => (item.EquipSlot, item.ItemId))));
        Require(afterPhysical.Characters.Length == 1 &&
            afterPhysical.Revision == beforePhysical.Revision + 1 &&
            SameNonCharacter(beforePhysical, afterPhysical));
        var addedBag = CharStore.GetInventory(after);
        Require(CharStore.GetInventory(before).All(old => addedBag.Any(item =>
            item.Slot == old.Slot && item.ItemId == old.ItemId && item.Count >= old.Count)));
        Require(RawIds(after, "accepted_quests").Length == 0 &&
            RawIds(after, "completed_quests").SequenceEqual(new[] { Story }) &&
            !RawFlag(after, "wisdom_map_ready", Story) &&
            QuestCatalog.CanAccept(after, Next, game.Activities) &&
            QuestCatalog.Available(after, game.Activities).Contains(Next));

        phase("handin-original-notices");
        int ack = Array.FindIndex(handin, frame => Reply(frame, 34, true));
        int exp = Array.FindIndex(handin, frame => Notice(frame, 37));
        int active = Array.FindIndex(handin, frame => Notice(frame, 561));
        int completed = Array.FindIndex(handin, frame => Notice(frame, 342));
        int available = Array.FindIndex(handin, frame => Notice(frame, 21));
        Require(ack >= 0 && exp >= 0 && exp < ack && active > ack &&
            completed > active && available > completed &&
            handin.Count(frame => Reply(frame, 34, true)) == 1 &&
            handin[ack].Length >= 24 &&
            BinaryPrimitives.ReadUInt16LittleEndian(handin[ack].AsSpan(17)) == Story &&
            BinaryPrimitives.ReadUInt32LittleEndian(handin[ack].AsSpan(20)) == expectedExperience);

        var duplicate = await step("handin-3145-repeat", 34, questRequest(34, Story), true);
        Require(duplicate.Any(frame => Reply(frame, 34, false)) &&
            !duplicate.Any(frame => Reply(frame, 34, true) || Notice(frame, 37)));
        Require((await step("handin-reselect-list", 7, [], false))
            .Any(frame => frame[0] == 1 && Opcode(frame) == 7) && current(capture()) == null);
        Require((await step("handin-reselect-role", 4, [0, 0], false))
            .Any(frame => Reply(frame, 4, true)));
        phase("handin-reselected-physical-completion");
        var reselectedPhysical = capture();
        var reselected = role(reselectedPhysical) ?? throw new InvalidOperationException();
        GuardOrdinaryContext(reselectedPhysical, reselected);
        GuardArchive(reselected, completed: true);
        Require(current(reselectedPhysical)?.Selected?.Id == after.Id &&
            RawIds(reselected, "completed_quests").SequenceEqual(new[] { Story }) &&
            RawIds(reselected, "accepted_quests").Length == 0 &&
            !RawFlag(reselected, "wisdom_map_ready", Story) &&
            SameOrdinaryAssets(after, reselected) &&
            QuestCatalog.CanAccept(reselected, Next, game.Activities));

        if (handInOnly) return new(1, 1, 1, 0, 0, 0, 0, 0, 0, false);

        Require((await step("next-real-npc-area", 36, townAreaRequest(0), false))
            .Any(frame => Notice(frame, 23)));
        var town = current(capture()) ?? throw new InvalidOperationException();
        Require(town.Phase == "Town" && town.Town == 38 && town.Area == 0);

        var preAccept = role(capture()) ?? throw new InvalidOperationException();
        Require((await step("next-accept-4873", 31, questRequest(31, Next), false))
            .Any(frame => Reply(frame, 31, true)));
        phase("next-real-accepted-predecessor");
        var accepted = role(capture()) ?? throw new InvalidOperationException();
        Require(RawIds(accepted, "accepted_quests").SequenceEqual(new[] { Next }) &&
            RawIds(accepted, "completed_quests").SequenceEqual(new[] { Story }) &&
            QuestCatalog.RequirementsMet(accepted, Next) &&
            CharStore.QuestRemaining(accepted, Next) == 1 &&
            !RawFlag(accepted, "npc_quest_ready", Next) && SameOrdinaryAssets(preAccept, accepted));

        var early = await step("next-early-handin-rejected", 34, questRequest(34, Next), true);
        Require(early.Any(frame => Reply(frame, 34, false)) &&
            !early.Any(frame => Reply(frame, 34, true) || Notice(frame, 37)));

        Require((await step("next-wrong-npc-area", 36, townAreaRequest(2), false))
            .Any(frame => Notice(frame, 23)));
        var wrongTown = current(capture()) ?? throw new InvalidOperationException();
        Require(wrongTown.Phase == "Town" && wrongTown.Town == 38 && wrongTown.Area == 2);
        var wrongMeeting = await step("next-wrong-npc-meeting-rejected", 33,
            questRequest(33, Next), true);
        Require(wrongMeeting.Any(frame => Reply(frame, 33, false)) &&
            !wrongMeeting.Any(frame => Reply(frame, 33, true)));

        Require((await step("next-return-real-npc-area", 36, townAreaRequest(0), false))
            .Any(frame => Notice(frame, 23)));
        var meetingBeforePhysical = capture();
        var meetingBefore = role(meetingBeforePhysical) ?? throw new InvalidOperationException();
        GuardOrdinaryContext(meetingBeforePhysical, meetingBefore);
        var actualTown = current(meetingBeforePhysical) ?? throw new InvalidOperationException();
        Require(actualTown.Phase == "Town" && actualTown.Town == 38 && actualTown.Area == 0 &&
            CharStore.QuestRemaining(meetingBefore, Next) == 1);
        var meeting = await step("next-real-npc-meeting", 33, questRequest(33, Next), false);
        phase("next-original-ready-only");
        var meetingAfterPhysical = capture();
        var meetingAfter = role(meetingAfterPhysical) ?? throw new InvalidOperationException();
        GuardOrdinaryContext(meetingAfterPhysical, meetingAfter);
        Require(meeting.Any(frame => Reply(frame, 33, true)) &&
            meeting.Any(frame => Notice(frame, 561)) &&
            RawIds(meetingAfter, "accepted_quests").SequenceEqual(new[] { Next }) &&
            RawIds(meetingAfter, "completed_quests").SequenceEqual(new[] { Story }) &&
            RawFlag(meetingAfter, "npc_quest_ready", Next) &&
            CharStore.QuestRemaining(meetingAfter, Next) == 0 &&
            SameOrdinaryAssets(meetingBefore, meetingAfter) &&
            meetingAfterPhysical.Revision == meetingBeforePhysical.Revision + 1 &&
            SameNonCharacter(meetingBeforePhysical, meetingAfterPhysical));

        // Compare the observed physical state after removing its newly
        // observed fact from a detached JSON view; never assign it to a role.
        var originalNpcState = JsonNode.Parse(meetingBefore.StateJson)!.AsObject();
        var observedNpcState = JsonNode.Parse(meetingAfter.StateJson)!.AsObject();
        var flags = observedNpcState["npc_quest_ready"]!.AsObject();
        Require(flags.Remove(Next.ToString()));
        if (flags.Count == 0 && originalNpcState["npc_quest_ready"] == null)
        {
            if (originalNpcState.ContainsKey("npc_quest_ready"))
                observedNpcState["npc_quest_ready"] = null;
            else
                observedNpcState.Remove("npc_quest_ready");
        }
        Require(JsonNode.DeepEquals(originalNpcState, observedNpcState));

        var repeatMeeting = await step("next-real-npc-meeting-repeat", 33,
            questRequest(33, Next), true);
        Require(repeatMeeting.Any(frame => Reply(frame, 33, true)) &&
            repeatMeeting.Any(frame => Notice(frame, 561)));

        // Observe the original roster path again with the next task genuinely
        // ready. It must not complete the next task or recover another card.
        Require((await step("next-ready-reselect-list", 7, [], false))
            .Any(frame => frame[0] == 1 && Opcode(frame) == 7) && current(capture()) == null);
        Require((await step("next-ready-reselect-role", 4, [0, 0], false))
            .Any(frame => Reply(frame, 4, true)));
        phase("next-ready-reselected-archive");
        var nextSelectedPhysical = capture();
        var nextSelected = role(nextSelectedPhysical) ?? throw new InvalidOperationException();
        GuardOrdinaryContext(nextSelectedPhysical, nextSelected);
        GuardArchive(nextSelected, completed: true);
        var nextReadyMap = JsonNode.Parse(nextSelected.StateJson)?["npc_quest_ready"] as JsonObject;
        Require(current(nextSelectedPhysical)?.Selected?.Id == meetingAfter.Id &&
            RawIds(nextSelected, "accepted_quests").SequenceEqual(new[] { Next }) &&
            RawIds(nextSelected, "completed_quests").SequenceEqual(new[] { Story }) &&
            nextReadyMap is { Count: 1 } && RawFlag(nextSelected, "npc_quest_ready", Next) &&
            CharStore.QuestRemaining(nextSelected, Next) == 0 &&
            SameOrdinaryAssets(meetingAfter, nextSelected));

        // Stop at actual 4873 readiness. No next completion or reward.
        return new(1, 1, 1, 1, 1, 1, 1, 1, 1, true);
    }
}
