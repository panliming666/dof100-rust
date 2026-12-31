using System.Buffers.Binary;
using System.Text.Json.Nodes;
using FreshRoot;

// Fixed source-semantic action fixture, not a real-client capture.
// Only callable after Natural3146SceneEntry's real same-run normal role,
// genuine source C31/C16/C37 and pending-door refusal. No state assignment.
internal static class NaturalTobyAfterPending
{
    internal sealed record Summary(int ObjectStep, int Duplicate, int NextDoor,
        int NextLoaded, bool SameOwner, bool QuestOnly, bool NoParentComplete,
        bool SourceSemanticAction, int[] ObjectNotices);
    private static void Need(bool ok)
    {
        if (!ok) throw new InvalidOperationException("fixed source Toby guard");
    }
    private static ushort Op(byte[] f) => BinaryPrimitives.ReadUInt16LittleEndian(f.AsSpan(1));
    private static bool Notice(byte[] f, ushort op) => f.Length > 16 && f[0] == 0 && Op(f) == op;
    private static bool Ack(byte[] f, ushort op) => f.Length > 16 && f[0] == 1 && Op(f) == op && f[16] == 1;
    private static bool Same(Physical a, Physical b) =>
        a.Revision == b.Revision && a.Globals == b.Globals &&
        a.Accounts.SequenceEqual(b.Accounts) && a.Characters.SequenceEqual(b.Characters) &&
        a.Documents.SequenceEqual(b.Documents);
    private static int[] TaskNotices(byte[][] frames) => frames
        .Where(f => f.Length > 16 && f[0] == 0 && Op(f) is 342 or 21 or 561)
        .Select(f => (int)Op(f)).ToArray();

    internal static async Task<Summary> ContinueAsync(
        GameServer game, Func<Physical> capture, Func<Physical, CharRow?> role,
        Func<Physical, GameSession?> current,
        Func<string, ushort, byte[], bool, Task<byte[][]>> step,
        Func<int, int, byte[]> ordinaryRoomMove, Action<string> phase)
    {
        phase("toby-source-live-prior");
        var before = capture();
        var row = role(before) ?? throw new InvalidOperationException();
        var live = current(before) ?? throw new InvalidOperationException();
        var layout = SirocoQuestChain.ForQuest(3146) ?? throw new InvalidOperationException();
        var rooms = layout.Rooms.ToArray();
        var visit = live.DungeonEnteredAt;
        const uint code = 13099;
        var point = QuestObjects.Find(live.DungeonId, live.MapId, code);
        Need(before.Accounts.Length == 1 && before.Characters.Length == 1 &&
            row.Job == 9 && CharStore.IsTutorialFinished(row) &&
            live.Selected?.Id == row.Id && live.Account == row.AccountId &&
            live.Phase == "Dungeon" && !live.PlayerDead && !live.SettlementStarted &&
            !live.SettlementPublished && !live.Op31Sent &&
            live.ActiveDungeonRoute?.Quest == 3146 && live.SirocoChainQuest == 3146 &&
            live.DungeonId == layout.Dungeon && live.MapId == layout.First &&
            live.PendingRoom == null && live.LoadedRooms.Values.Contains(live.MapId) &&
            visit != default && live.PendingStoryObject == null &&
            live.Kills == 0 && live.RoomKills.Count == 0 &&
            live.DestroyedQuestObjects.Count == 0 && !live.GroundDrops.Any() &&
            point is { Quest: 3157, Count: 1, Collection: false } &&
            CharStore.GetAcceptedQuests(row).SequenceEqual(new uint[]{3146,3157}) &&
            CharStore.GetCompletedQuests(row).SequenceEqual(new uint[]{3145,4873}) &&
            live.AcceptedQuests.Contains(3157u) &&
            EpicQuests.NextStep(3146, CharStore.GetCompletedQuests(row)) == 3157u &&
            QuestCatalog.CharacterEligible(row,3157) &&
            EpicQuests.NeedsAllSteps(3146) &&
            !game.Activities.Read().MasterEnabled);
        var reward = QuestRewards.Resolve(row,3157,ushort.MaxValue);
        Need(reward.HasValue);
        var (xp,coins,items) = reward!.Value;
        Need(xp == 0 && coins == 0 && items.Count == 0);

        // The established original object oracle's canonical decoded
        // source-semantic fixture shape. No actual client-capture claim.
        // The source derives the live room/owner itself; no role substitution.
        var body = new byte[70];
        BinaryPrimitives.WriteUInt32LittleEndian(body,code);
        BinaryPrimitives.WriteUInt16LittleEndian(body.AsSpan(4),ushort.MaxValue);
        body[37] = 1;
        Need(QuestObjects.IsObjectReport(body));
        phase("toby-source-normal-action");
        var frames = await step("toby-first-object",39,body,false);
        var after = capture();
        var next = role(after) ?? throw new InvalidOperationException();
        live = current(after) ?? throw new InvalidOperationException();
        var expected = JsonNode.Parse(row.StateJson)!.AsObject();
        expected["accepted_quests"] = new JsonArray(3146,3054);
        expected["completed_quests"] = new JsonArray(3145,4873,3157);
        foreach (string key in new[]{"npc_quest_ready","epic_hunt_counts","quest_hunt_ready","wisdom_map_ready","quest_clear_counts","quest_last_clear_day"})
            if (expected[key] is JsonObject progress) progress.Remove("3157");
        var notices = TaskNotices(frames);
        Need(after.Revision == before.Revision + 1 && after.Globals == before.Globals &&
            after.Accounts.SequenceEqual(before.Accounts) && after.Documents.SequenceEqual(before.Documents) &&
            after.Characters.Length == 1 &&
            next == (row with { StateJson = next.StateJson }) &&
            JsonNode.DeepEquals(expected,JsonNode.Parse(next.StateJson)) &&
            CharStore.GetExp(next) == CharStore.GetExp(row) &&
            CharStore.GetGold(next) == CharStore.GetGold(row) &&
            CharStore.GetFatigue(next) == CharStore.GetFatigue(row) &&
            CharStore.GetCompletedQuests(next).SequenceEqual(new uint[]{3145,4873,3157}) &&
            CharStore.GetAcceptedQuests(next).SequenceEqual(new uint[]{3146,3054}) &&
            live.Selected?.Id == row.Id && live.Account == row.AccountId &&
            live.DungeonEnteredAt == visit && live.MapId == layout.First && live.Phase == "Dungeon" &&
            live.DestroyedQuestObjects.Count == 1 &&
            live.DestroyedQuestObjects.GetValueOrDefault((live.MapId,code)) == 1 &&
            live.AcceptedQuests.Contains(3054u) && !live.AcceptedQuests.Contains(3157u) &&
            live.Kills == 0 && live.RoomKills.Count == 0 && !live.GroundDrops.Any() &&
            !live.SettlementStarted && !live.SettlementPublished && !live.Op31Sent &&
            notices.SequenceEqual(new[]{342,21,561}) &&
            !frames.Any(f => Notice(f,38) || Notice(f,31) || Notice(f,14) || Notice(f,53)));

        phase("toby-source-duplicate");
        var repeated = await step("toby-repeat-object",39,body,true);
        var repeatedPhysical = capture();
        live = current(repeatedPhysical) ?? throw new InvalidOperationException();
        Need(Same(after,repeatedPhysical) && TaskNotices(repeated).Length == 0 &&
            !repeated.Any(f => Notice(f,38) || Notice(f,31) || Notice(f,14) || Notice(f,53)) &&
            live.DungeonEnteredAt == visit &&
            live.DestroyedQuestObjects.GetValueOrDefault((live.MapId,code)) == 1);

        phase("toby-source-normal-next-door");
        var neighbor = rooms[1];
        Need(StoryRouteDoors.CanMove(live,layout,neighbor));
        var moved = await step("toby-next-door",45,ordinaryRoomMove(neighbor.X,neighbor.Y),true);
        var movedPhysical = capture();
        live = current(movedPhysical) ?? throw new InvalidOperationException();
        Need(Same(after,movedPhysical) && moved.Any(f=>Ack(f,45)) &&
            moved.Any(f=>Notice(f,29)) && live.DungeonEnteredAt == visit &&
            live.MapId == neighbor.Id && live.Phase == "DungeonSelect" &&
            live.ActiveDungeonRoute?.Quest == 3146);
        phase("toby-source-next-load");
        var loaded = await step("toby-next-load",37,[],true);
        var finalPhysical = capture();
        var final = role(finalPhysical) ?? throw new InvalidOperationException();
        live = current(finalPhysical) ?? throw new InvalidOperationException();
        Need(Same(after,finalPhysical) && final == next && loaded.Any(f=>Ack(f,37)) &&
            loaded.Any(f=>Notice(f,30)) && live.DungeonEnteredAt == visit &&
            live.MapId == neighbor.Id && live.Phase == "Dungeon" &&
            live.PendingRoom == null && live.LoadedRooms.Values.Contains(live.MapId) &&
            live.Kills == 0 && !live.GroundDrops.Any() && !live.SettlementStarted &&
            !live.SettlementPublished && CharStore.GetAcceptedQuests(final).SequenceEqual(new uint[]{3146,3054}) &&
            CharStore.GetCompletedQuests(final).SequenceEqual(new uint[]{3145,4873,3157}));
        // Current visit only; no parent completion, final map step, card,
        // settlement, reconnect or unrelated progression is asserted.
        return new Summary(1,1,1,1,true,true,true,true,notices);
    }
}
