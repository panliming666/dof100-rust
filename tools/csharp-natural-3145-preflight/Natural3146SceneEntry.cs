using System.Buffers.Binary;
using FreshRoot;

// Deferred source-only verification fragment. Called only after the fixed
// natural 4873 continuation has genuinely completed and reselected its owner.
// It deliberately does not generate a quest-object event or prove 3157/3054.
internal static class Natural3146SceneEntry
{
    private const uint Parent = 3146;
    private const uint FirstStep = 3157;
    private const uint NextStep = 3054;
    private const uint Dungeon = 3;

    internal sealed record Summary(int Accepted, int Entered, int Loaded,
        int DoorRejected, bool FirstStepPending, bool ParentPending);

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

    internal static async Task<Summary> ContinueAsync(
        CharStore store, GameServer game, Func<Physical> capture,
        Func<Physical, CharRow?> role, Func<Physical, GameSession?> current,
        Func<string, ushort, byte[], bool, Task<byte[][]>> step,
        Func<ushort, uint, byte[]> questRequest, Func<byte, byte[]> townAreaRequest,
        byte[] ordinaryDungeonSelection, Func<int, int, byte[]> ordinaryRoomMove,
        Action<string> phase)
    {
        phase("next-scene-actual-predecessor");
        var initial = capture();
        var owner = role(initial) ?? throw new InvalidOperationException();
        var session = current(initial) ?? throw new InvalidOperationException();
        Require(owner.Job == 9 && CharStore.IsTutorialFinished(owner) &&
            session.Selected?.Id == owner.Id && session.Account == owner.AccountId &&
            session.Phase == "Town" && initial.Characters.Length == 1 &&
            !game.Activities.Read().MasterEnabled &&
            CharStore.GetAcceptedQuests(owner).Count == 0 &&
            CharStore.GetCompletedQuests(owner).Order().SequenceEqual(new uint[] { 3145, 4873 }) &&
            QuestCatalog.CharacterEligible(owner, Parent) &&
            QuestCatalog.RequirementsMet(owner, Parent) &&
            QuestCatalog.CanAccept(owner, Parent, game.Activities) &&
            EpicQuests.NeedsAllSteps(Parent) &&
            EpicQuests.RequiredSubs(Parent).SequenceEqual(new[] { FirstStep, NextStep }));

        void Pending(CharRow row, GameSession live)
        {
            var accepted = CharStore.GetAcceptedQuests(row);
            var completed = CharStore.GetCompletedQuests(row);
            var effective = QuestCatalog.EffectiveAccepted(row, accepted);
            Require(row.Id == owner.Id && row.AccountId == owner.AccountId &&
                live.Selected?.Id == row.Id && live.Account == row.AccountId &&
                effective.Contains(Parent) && effective.Contains(FirstStep) &&
                !effective.Contains(NextStep) && live.AcceptedQuests.Contains(FirstStep) &&
                !completed.Contains(FirstStep) && !completed.Contains(NextStep) &&
                !completed.Contains(Parent) && EpicQuests.NextStep(Parent, completed) == FirstStep &&
                !EpicQuests.QuestClearReady(row, Parent));
        }

        phase("next-scene-original-accept");
        Require((await step("next-scene-accept", 31, questRequest(31, Parent), false))
            .Any(frame => Reply(frame, 31, true)));
        var accepted = role(capture()) ?? throw new InvalidOperationException();
        Pending(accepted, current(capture()) ?? throw new InvalidOperationException());

        phase("next-scene-original-gate");
        Require((await step("next-scene-gate", 36, townAreaRequest(2), false))
            .Any(frame => Notice(frame, 23)));
        var town = current(capture()) ?? throw new InvalidOperationException();
        Require(town.Phase == "Town" && town.Town == 38 && town.Area == 2 &&
            town.Selected?.Id == owner.Id);
        var selector = await step("next-scene-select-open", 15, [], false);
        Require(selector.Any(frame => Reply(frame, 15, true)) &&
            selector.Any(frame => Notice(frame, 27)));
        var preEntryPhysical = capture();
        var preEntry = role(preEntryPhysical) ?? throw new InvalidOperationException();
        int remaining = CharStore.GetFatigue(preEntry);
        Require(remaining > 0);
        var entry = await step("next-scene-entry", 16, ordinaryDungeonSelection, false);
        var live = current(capture()) ?? throw new InvalidOperationException();
        var afterEntryPhysical = capture();
        var afterEntry = role(afterEntryPhysical) ?? throw new InvalidOperationException();
        var layout = SirocoQuestChain.ForQuest(Parent) ?? throw new InvalidOperationException();
        var rooms = layout.Rooms.ToArray();
        Require(entry.Any(frame => Reply(frame, 16, true)) && entry.Any(frame => Notice(frame, 29)) &&
            layout.Dungeon == Dungeon && rooms.Length == 6 &&
            layout.First == rooms[0].Id && live.ActiveDungeonRoute?.Quest == Parent &&
            live.DungeonId == Dungeon && live.MapId == layout.First && live.Phase == "DungeonSelect" &&
            live.DungeonEnteredAt != default && CharStore.GetFatigue(afterEntry) == remaining - 1 &&
            CharStore.GetExp(afterEntry) == CharStore.GetExp(preEntry) &&
            CharStore.GetGold(afterEntry) == CharStore.GetGold(preEntry) &&
            CharStore.GetCera(afterEntry) == CharStore.GetCera(preEntry) &&
            afterEntryPhysical.Revision == preEntryPhysical.Revision + 1 &&
            afterEntryPhysical.Globals == preEntryPhysical.Globals &&
            afterEntryPhysical.Accounts.SequenceEqual(preEntryPhysical.Accounts) &&
            afterEntryPhysical.Documents.SequenceEqual(preEntryPhysical.Documents) &&
            CharStore.GetEquipment(afterEntry).OrderBy(item => item.EquipSlot)
                .SequenceEqual(CharStore.GetEquipment(preEntry).OrderBy(item => item.EquipSlot)) &&
            CharStore.GetInventory(afterEntry).OrderBy(item => item.Slot)
                .SequenceEqual(CharStore.GetInventory(preEntry).OrderBy(item => item.Slot)));
        Pending(afterEntry, live);

        phase("next-scene-original-load");
        var visit = live.DungeonEnteredAt;
        // The original load may legitimately resume a pending event or
        // repair a broken item. Verify neither condition on this real
        // ordinary first room, and no actual map-step is due here.
        Require(live.PendingStoryObject == null &&
            EpicQuests.MapStep(live.MapId, Parent, CharStore.GetAcceptedQuests(afterEntry),
                CharStore.GetCompletedQuests(afterEntry)) == 0 &&
            !CharStore.GetDurability(afterEntry).ContainsValue(0));
        var load = await step("next-scene-load", 37, [], true);
        var loadedPhysical = capture();
        var loaded = role(loadedPhysical) ?? throw new InvalidOperationException();
        live = current(capture()) ?? throw new InvalidOperationException();
        Require(load.Any(frame => Reply(frame, 37, true)) && load.Any(frame => Notice(frame, 30)) &&
            live.DungeonEnteredAt == visit && live.MapId == layout.First && live.Phase == "Dungeon" &&
            live.ActiveDungeonRoute?.Quest == Parent && live.Kills == 0 &&
            !live.SettlementStarted && !live.SettlementPublished &&
            Packets.RoomMonsterCount(layout.First) == 0 &&
            live.DestroyedQuestObjects.Count == 0 &&
            !live.GroundDrops.Any() &&
            loadedPhysical.Revision == afterEntryPhysical.Revision &&
            loadedPhysical.Globals == afterEntryPhysical.Globals &&
            loadedPhysical.Accounts.SequenceEqual(afterEntryPhysical.Accounts) &&
            loadedPhysical.Characters.SequenceEqual(afterEntryPhysical.Characters) &&
            loadedPhysical.Documents.SequenceEqual(afterEntryPhysical.Documents) &&
            loaded == afterEntry &&
            CharStore.GetExp(loaded) == CharStore.GetExp(afterEntry) &&
            CharStore.GetFatigue(loaded) == remaining - 1 &&
            CharStore.GetGold(loaded) == CharStore.GetGold(afterEntry) &&
            CharStore.GetCera(loaded) == CharStore.GetCera(afterEntry) &&
            CharStore.GetEquipment(loaded).OrderBy(item => item.EquipSlot)
                .SequenceEqual(CharStore.GetEquipment(afterEntry).OrderBy(item => item.EquipSlot)) &&
            CharStore.GetInventory(loaded).OrderBy(item => item.Slot)
                .SequenceEqual(CharStore.GetInventory(afterEntry).OrderBy(item => item.Slot)));
        Pending(loaded, live);

        // Observe the original pending-scene doorway failure. No passive
        // object report, actor death, completion flag or reward is submitted.
        phase("next-scene-pending-door");
        var neighbor = rooms[1];
        Require(Math.Abs((int)neighbor.X - (int)rooms[0].X) +
            Math.Abs((int)neighbor.Y - (int)rooms[0].Y) == 1 &&
            StoryRouteDoors.CanMove(live, layout, neighbor));
        var denied = await step("next-scene-door-rejected", 45,
            ordinaryRoomMove(neighbor.X, neighbor.Y), true);
        live = current(capture()) ?? throw new InvalidOperationException();
        var final = role(capture()) ?? throw new InvalidOperationException();
        Require(denied.Any(frame => Reply(frame, 45, false)) &&
            !denied.Any(frame => Reply(frame, 45, true) || Notice(frame, 29) ||
                Notice(frame, 31) || Notice(frame, 38)) &&
            live.MapId == layout.First && live.DungeonEnteredAt == visit &&
            live.Phase == "Dungeon" && live.Kills == 0 &&
            live.DestroyedQuestObjects.Count == 0 && !live.GroundDrops.Any() &&
            !live.SettlementStarted && !live.SettlementPublished &&
            final == loaded);
        Pending(final, live);
        return new Summary(1, 1, 1, 1, true, true);
    }
}
