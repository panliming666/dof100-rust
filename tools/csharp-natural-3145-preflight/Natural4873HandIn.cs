using System.Buffers.Binary;
using System.Text.Json.Nodes;
using FreshRoot;

// Called only after the actual original 3145 hand-in and 4873 meeting
// continuation has completed, including a normal 4873-ready re-selection.
internal static class Natural4873HandIn
{
    private const uint Story = 3145;
    private const uint Meeting = 4873;
    private const uint Next = 3146;

    internal sealed record Summary(int HandIn, int Duplicate, int Reselect, int Archive,
        bool NextAvailable);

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

    private static Dictionary<long, long> Bag(CharRow row) =>
        CharStore.GetInventory(row).GroupBy(item => item.ItemId)
            .ToDictionary(group => group.Key, group => group.Sum(item => (long)item.Count));

    private static bool EqualBag(Dictionary<long, long> expected, CharRow actual)
    {
        var bag = Bag(actual);
        return expected.Count == bag.Count &&
            expected.All(entry => bag.TryGetValue(entry.Key, out long count) && count == entry.Value);
    }

    private static bool SameEquipment(CharRow before, CharRow after) =>
        CharStore.GetEquipment(before).OrderBy(item => item.EquipSlot)
            .SequenceEqual(CharStore.GetEquipment(after).OrderBy(item => item.EquipSlot));

    internal static async Task<Summary> ContinueAsync(
        CharStore store, GameServer game, Func<Physical> capture,
        Func<Physical, CharRow?> role, Func<Physical, GameSession?> current,
        Func<string, ushort, byte[], bool, Task<byte[][]>> step,
        Func<ushort, uint, byte[]> questRequest, Action<string> phase)
    {
        phase("meeting-handin-actual-predecessor");
        var beforePhysical = capture();
        var before = role(beforePhysical) ?? throw new InvalidOperationException();
        var beforeJson = JsonNode.Parse(before.StateJson)!.AsObject();
        long entryTicks = beforeJson["story_clear_entry"]!.GetValue<long>();
        var originalReceipts = beforeJson["dungeon_reward_receipts"]!.DeepClone();
        int serviceDay = CharStore.AdventureServiceDay();

        void GuardCurrent(Physical physical, CharRow row)
        {
            var live = current(physical) ?? throw new InvalidOperationException();
            Require(physical.Characters.Length == 1 && row.Id == before.Id &&
                row.AccountId == before.AccountId && row.Job == 9 &&
                live.Selected?.Id == row.Id && live.Account == row.AccountId &&
                live.Phase == "Town" && live.AdventureOwner == row.Id &&
                live.AdventureDay == serviceDay && CharStore.AdventureServiceDay() == serviceDay &&
                !game.Activities.Read().MasterEnabled && live.AradRefreshAt == 0 &&
                store.AdventureFor(row.AccountId).Level == 1 &&
                store.AdventureChallenges(row.AccountId, refreshRoster: false)
                    .All(challenge => !challenge.Completed || challenge.Claimed));
        }

        void GuardArchive(CharRow row, bool meetingComplete)
        {
            var state = JsonNode.Parse(row.StateJson)!.AsObject();
            Require(entryTicks > 0 && state["story_clear_entry"]?.GetValue<long>() == entryTicks &&
                state["dungeon_reward_receipts"]?[$"card:{entryTicks}"]?.GetValue<bool>() == true &&
                JsonNode.DeepEquals(state["dungeon_reward_receipts"], originalReceipts) &&
                (state["pending_story_cards"] == null || state["pending_story_cards"] is JsonObject { Count: 0 }) &&
                (state["pending_story_card_mail"] == null || state["pending_story_card_mail"] is JsonObject { Count: 0 }) &&
                state["wisdom_map_ready"] is JsonObject { Count: 0 } &&
                CharStore.IsTutorialFinished(row));
            if (meetingComplete)
                Require(state["npc_quest_ready"] is JsonObject { Count: 0 });
            else
                Require(state["npc_quest_ready"] is JsonObject { Count: 1 } &&
                    state["npc_quest_ready"]?[Meeting.ToString()]?.GetValue<bool>() == true);
        }

        GuardCurrent(beforePhysical, before);
        GuardArchive(before, meetingComplete: false);
        Require(RawIds(before, "accepted_quests").SequenceEqual(new[] { Meeting }) &&
            RawIds(before, "completed_quests").SequenceEqual(new[] { Story }) &&
            QuestCatalog.CharacterEligible(before, Meeting) &&
            QuestCatalog.RequirementsMet(before, Meeting) &&
            CharStore.QuestRemaining(before, Meeting) == 0 &&
            !QuestCatalog.CanAccept(before, Next, game.Activities));

        phase("meeting-handin-original-rule");
        var reward = QuestRewards.Resolve(before, Meeting, 0) ?? throw new InvalidOperationException();
        uint expectedExperience = store.GrowthContractExp(before, reward.Exp, quest: true);
        // Ordinary source dialogue task has no item reward, not an entry
        // into the subsequent dungeon or an item/character entitlement.
        Require(expectedExperience > 0 && reward.Items.Count == 0);
        var originalBag = Bag(before);

        var result = await step("meeting-handin-4873", 34, questRequest(34, Meeting), false);
        phase("meeting-handin-physical-result");
        var afterPhysical = capture();
        var after = role(afterPhysical) ?? throw new InvalidOperationException();
        GuardCurrent(afterPhysical, after);
        GuardArchive(after, meetingComplete: true);
        Require(afterPhysical.Revision == beforePhysical.Revision + 1 &&
            afterPhysical.Globals == beforePhysical.Globals &&
            afterPhysical.Accounts.SequenceEqual(beforePhysical.Accounts) &&
            afterPhysical.Documents.SequenceEqual(beforePhysical.Documents) &&
            CharStore.GetExp(after) == checked(CharStore.GetExp(before) + expectedExperience) &&
            (long)CharStore.GetGold(after) == (long)CharStore.GetGold(before) + reward.Gold &&
            CharStore.GetCera(after) == CharStore.GetCera(before) &&
            CharStore.GetFatigue(after) == CharStore.GetFatigue(before) &&
            CharStore.GetGrowType(after) == CharStore.GetGrowType(before) &&
            EqualBag(originalBag, after) && SameEquipment(before, after) &&
            CharStore.GetInventory(before).OrderBy(item => item.Slot)
                .SequenceEqual(CharStore.GetInventory(after).OrderBy(item => item.Slot)) &&
            RawIds(after, "accepted_quests").Length == 0 &&
            RawIds(after, "completed_quests").Order().SequenceEqual(new[] { Story, Meeting }) &&
            QuestCatalog.RequirementsMet(after, Next) &&
            QuestCatalog.CanAccept(after, Next, game.Activities) &&
            QuestCatalog.Available(after, game.Activities).Contains(Next));

        phase("meeting-handin-original-notices");
        int ack = Array.FindIndex(result, frame => Reply(frame, 34, true));
        int exp = Array.FindIndex(result, frame => Notice(frame, 37));
        int active = Array.FindIndex(result, frame => Notice(frame, 561));
        int completed = Array.FindIndex(result, frame => Notice(frame, 342));
        int available = Array.FindIndex(result, frame => Notice(frame, 21));
        Require(ack >= 0 && exp >= 0 && exp < ack && active > ack &&
            completed > active && available > completed &&
            result.Count(frame => Reply(frame, 34, true)) == 1 &&
            result[ack].Length >= 24 &&
            BinaryPrimitives.ReadUInt16LittleEndian(result[ack].AsSpan(17)) == Meeting &&
            BinaryPrimitives.ReadUInt32LittleEndian(result[ack].AsSpan(20)) == expectedExperience);

        var duplicate = await step("meeting-handin-repeat", 34, questRequest(34, Meeting), true);
        var duplicatePhysical = capture();
        var duplicateRole = role(duplicatePhysical) ?? throw new InvalidOperationException();
        Require(duplicate.Any(frame => Reply(frame, 34, false)) &&
            !duplicate.Any(frame => Reply(frame, 34, true) || Notice(frame, 37)) &&
            duplicatePhysical.Revision == afterPhysical.Revision &&
            duplicatePhysical.Globals == afterPhysical.Globals &&
            duplicatePhysical.Accounts.SequenceEqual(afterPhysical.Accounts) &&
            duplicatePhysical.Characters.SequenceEqual(afterPhysical.Characters) &&
            duplicatePhysical.Documents.SequenceEqual(afterPhysical.Documents) &&
            duplicateRole == after);
        Require((await step("meeting-handin-reselect-list", 7, [], false))
            .Any(frame => frame[0] == 1 && Opcode(frame) == 7) && current(capture()) == null);
        Require((await step("meeting-handin-reselect-role", 4, [0, 0], false))
            .Any(frame => Reply(frame, 4, true)));

        phase("meeting-handin-reselected-next-offer");
        var selectedPhysical = capture();
        var selected = role(selectedPhysical) ?? throw new InvalidOperationException();
        GuardCurrent(selectedPhysical, selected);
        GuardArchive(selected, meetingComplete: true);
        Require(RawIds(selected, "accepted_quests").Length == 0 &&
            RawIds(selected, "completed_quests").Order().SequenceEqual(new[] { Story, Meeting }) &&
            CharStore.GetExp(selected) == CharStore.GetExp(after) &&
            CharStore.GetGold(selected) == CharStore.GetGold(after) &&
            CharStore.GetFatigue(selected) == CharStore.GetFatigue(after) &&
            CharStore.GetCera(selected) == CharStore.GetCera(after) &&
            selected.Level == after.Level && CharStore.GetGrowType(selected) == CharStore.GetGrowType(after) &&
            EqualBag(originalBag, selected) && SameEquipment(after, selected) &&
            QuestCatalog.CanAccept(selected, Next, game.Activities) &&
            QuestCatalog.Available(selected, game.Activities).Contains(Next));

        // Stop at the genuinely available, not accepted, 3146 task.
        // No new entry, battle, completion, or reward is requested.
        return new(1, 1, 1, 1, true);
    }
}
