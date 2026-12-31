using System.Buffers.Binary;
using FreshRoot;

// Test-only continuation after the original genuine ordinary map6 settlement.
// The actual frozen source card is earned by the real earlier clear.
// No state assignment, stream interception, failure injection or reward seed.
internal static class NaturalMap6CardPublication
{
    internal sealed record Summary(int Layout, int Claim, int Replay, bool ViewerRetained);

    private static void Require(bool condition)
    {
        if (!condition) throw new InvalidOperationException();
    }

    private static ushort Opcode(byte[] frame) =>
        BinaryPrimitives.ReadUInt16LittleEndian(frame.AsSpan(1));

    private static byte[] SingleReply(byte[][] frames, ushort opcode)
    {
        var matches = frames.Where(f => f.Length > 16 && f[0] == 1 && Opcode(f) == opcode).ToArray();
        Require(matches.Length == 1);
        return matches[0].AsSpan(16).ToArray();
    }

    private static byte[] Owners(int? card)
    {
        var body = new List<byte> { 1 };
        for (int i = 0; i < 8; ++i)
            body.AddRange(new byte[] { i == card ? (byte)0 : (byte)255, 255, 0, 0 });
        return body.ToArray();
    }

    private static bool SamePhysical(Physical left, Physical right) =>
        left.Revision == right.Revision && left.Globals == right.Globals &&
        left.Accounts.SequenceEqual(right.Accounts) &&
        left.Characters.SequenceEqual(right.Characters) &&
        left.Documents.SequenceEqual(right.Documents);

    // The normal card's positive wallet gold changes the owner's existing
    // Adventure gain-gold challenge ledger in the same physical commit.
    // Replay only the source's pure ledger arithmetic on an independent
    // copy of the previously observed state. If a threshold is crossed,
    // its original real UTC completion second must be in the observed
    // action's interval; never invent a completion time or rewrite it.
    private static void VerifyGoldGlobals(Physical before, Physical after,
        string owner, int gold, long earliest, long latest)
    {
        Require(gold > 0 && earliest <= latest);
        var expected = System.Text.Json.Nodes.JsonNode.Parse(before.Globals)!.AsObject();
        var observed = System.Text.Json.Nodes.JsonNode.Parse(after.Globals)!.AsObject();
        var team = expected["AdventureAccounts"]?[owner]?.AsObject() ??
            throw new InvalidOperationException();
        var actualTeam = observed["AdventureAccounts"]?[owner]?.AsObject() ??
            throw new InvalidOperationException();
        var ledger = ChallengeLedger.Read(team["ChallengeState"]!.GetValue<string>());
        var actualLedger = ChallengeLedger.Read(actualTeam["ChallengeState"]!.GetValue<string>());
        var rules = ChallengeCatalog.Rules.Where(rule => rule.Kind == "gain gold").ToArray();
        Require(rules.Select(rule => rule.Id).SequenceEqual(new[] { 58, 59, 60 }) &&
            rules.Select(rule => rule.Goal).SequenceEqual(new[] { 1000000, 3000000, 5000000 }) &&
            rules.All(rule => rule.Requires.Length == 0));
        foreach (var rule in rules)
        {
            bool alreadyFinished = ledger.Finished.ContainsKey(rule.Id);
            Require(ledger.Counts.GetValueOrDefault(rule.Id) >= 0 &&
                ledger.Counts.GetValueOrDefault(rule.Id) <= rule.Goal);
            ledger.Add(rule, gold);
            if (!alreadyFinished && ledger.Finished.ContainsKey(rule.Id))
            {
                Require(actualLedger.Finished.TryGetValue(rule.Id, out int actualSecond) &&
                    actualSecond >= earliest && actualSecond <= latest);
                ledger.Finished[rule.Id] = actualSecond;
            }
        }
        if (ledger.Dirty)
            team["ChallengeState"] = System.Text.Json.JsonSerializer.Serialize(ledger);
        Require(System.Text.Json.Nodes.JsonNode.DeepEquals(expected, observed));
    }

    internal static async Task<Summary> ContinueAsync(
        Func<Physical> capture, Func<Physical, CharRow?> role,
        Func<Physical, GameSession?> current,
        Func<string, ushort, byte[], bool, Task<byte[][]>> step,
        long enteredTicks, uint frozenItem, int frozenGold)
    {
        var before = capture();
        var row = role(before) ?? throw new InvalidOperationException();
        var live = current(before) ?? throw new InvalidOperationException();
        var round = live.CardRound ?? throw new InvalidOperationException();
        Require(before.Characters.Length == 1 && live.Phase == "Dungeon" &&
            live.Selected?.Id == row.Id && live.Account == row.AccountId &&
            live.SettlementStarted && live.SettlementPublished &&
            live.DungeonEnteredAt.UtcTicks == enteredTicks &&
            live.DungeonId == 6 && live.SirocoChainQuest == 0 &&
            live.SpecialRunKind == 0 && live.PartyId == 0 &&
            !live.FreeCardClaimed && live.FreeCardIndex < 0 &&
            !live.CardScrollReady && !live.CardLayoutReady && live.AutoCardDue == default &&
            round.Deadline == default && round.Members.Length == 1 &&
            ReferenceEquals(round.Members[0], live) &&
            round.FreeOwners.Count == 0 && round.PaidOwners.Count == 0 &&
            round.Rewards.Count == 1 && round.Rewards.GetValueOrDefault(0) == frozenItem &&
            round.Gold.Count == 1 && round.Gold.GetValueOrDefault(0) == frozenGold &&
            DungeonRewards.OrdinaryCardItem(frozenItem) && frozenGold is >= 170 and <= 23000);
        // The original normal card UI first requests C69. It only opens the
        // live scroll; C70 is guarded by this real preceding action.
        var scroll = await step("f042-ordinary-map6-scroll", 69, [], true);
        var afterScroll = capture();
        Require(SingleReply(scroll, 69).SequenceEqual(new byte[] { 1 }) &&
            SamePhysical(before, afterScroll) && ReferenceEquals(current(afterScroll), live) &&
            ReferenceEquals(live.CardRound, round) && live.CardScrollReady &&
            !live.CardLayoutReady && !live.FreeCardClaimed && live.FreeCardIndex < 0 &&
            round.FreeOwners.Count == 0 && round.PaidOwners.Count == 0 &&
            !round.PublishedFree.ContainsKey(live) && !round.PublishedPaid.ContainsKey(live) &&
            live.AutoCardDue == default && round.Deadline == default);
        var started = Environment.TickCount64;
        var layout = await step("f042-ordinary-map6-layout", 70, [], true);
        var afterLayout = capture();
        Require(SingleReply(layout, 70).SequenceEqual(new byte[] {
            1, (byte)CharStore.GetFatigue(row), (byte)(CharStore.GetFatigue(row) >> 8),
            255,255,255,255,255,255,255,255,255,255,255,255,255,255
        }) && layout.Count(f => f.Length == 17 && f[0] == 0 && Opcode(f) == 261 &&
            f[16] == 9) == 1 && layout.Count(f => f[0] == 0 && Opcode(f) == 261) == 1 &&
            SamePhysical(before, afterLayout) &&
            ReferenceEquals(current(afterLayout), live) && ReferenceEquals(live.CardRound, round) &&
            live.CardScrollReady && live.CardLayoutReady && !live.FreeCardClaimed && live.FreeCardIndex < 0 &&
            !round.PublishedFree.ContainsKey(live) && !round.PublishedPaid.ContainsKey(live) &&
            round.FreeOwners.Count == 0 && round.PaidOwners.Count == 0 &&
            live.AutoCardDue == round.Deadline && DateTimeOffset.UtcNow < live.AutoCardDue &&
            Environment.TickCount64 - started < 7500);
        // Source's normal free selection uses one available tile. It does not
        // select which item or gold amount is granted.
        long claimEarliest = DateTimeOffset.UtcNow.ToUnixTimeSeconds();
        var claim = await step("f042-ordinary-map6-free-card", 71, [0], false);
        long claimLatest = DateTimeOffset.UtcNow.ToUnixTimeSeconds();
        var claimed = capture();
        var saved = role(claimed) ?? throw new InvalidOperationException();
        Require(SingleReply(claim, 71).SequenceEqual(Owners(0)) &&
            live.FreeCardClaimed && live.FreeCardIndex == 0 && live.AutoCardDue == default &&
            ReferenceEquals(current(claimed), live) && ReferenceEquals(live.CardRound, round) &&
            round.FreeOwners.Count == 1 && round.FreeOwners.GetValueOrDefault(0, -1) == 0 &&
            round.PaidOwners.Count == 0 &&
            round.PublishedFree.Count == 1 && round.PublishedFree.TryGetValue(live, out var published) &&
            published.SetEquals(new[] { 0 }) &&
            round.PublishedPaid.Count == 1 && round.PublishedPaid.TryGetValue(live, out var paid) &&
            paid.Count == 0 &&
            round.Rewards.GetValueOrDefault(0) == frozenItem && round.Gold.GetValueOrDefault(0) == frozenGold &&
            claimed.Revision == before.Revision + 1 &&
            claimed.Accounts.SequenceEqual(before.Accounts) && claimed.Documents.SequenceEqual(before.Documents) &&
            saved.Id == row.Id && saved.AccountId == row.AccountId &&
            CharStore.GetExp(saved) == CharStore.GetExp(row) &&
            CharStore.GetFatigue(saved) == CharStore.GetFatigue(row) &&
            CharStore.GetGold(saved) == CharStore.GetGold(row) + frozenGold &&
            CharStore.GetCera(saved) == CharStore.GetCera(row) &&
            CharStore.GetEquipment(saved).OrderBy(x => x.EquipSlot).SequenceEqual(
                CharStore.GetEquipment(row).OrderBy(x => x.EquipSlot)));
        VerifyGoldGlobals(before, claimed, row.AccountId, frozenGold, claimEarliest, claimLatest);
        long Held(CharRow r, uint id) => CharStore.GetInventory(r).Where(x => x.ItemId == id).Sum(x => (long)x.Count);
        Require(Held(saved, frozenItem) == Held(row, frozenItem) + 1 &&
            CharStore.GetInventory(saved).Where(x => x.ItemId != frozenItem).OrderBy(x => x.Slot).SequenceEqual(
                CharStore.GetInventory(row).Where(x => x.ItemId != frozenItem).OrderBy(x => x.Slot)));
        var beforeState = System.Text.Json.Nodes.JsonNode.Parse(row.StateJson)!.AsObject();
        var afterState = System.Text.Json.Nodes.JsonNode.Parse(saved.StateJson)!.AsObject();
        string receipt = $"card:{enteredTicks}";
        // Normal base-map cards use the existing ordinary reward receipt,
        // not a newly created story card archive. Old legitimate receipts
        // and any prior story archive must remain intact.
        var priorReceipts = beforeState["dungeon_reward_receipts"]?.AsObject() ??
            throw new InvalidOperationException();
        Require(!priorReceipts.ContainsKey(receipt));
        var expectedReceipts = (System.Text.Json.Nodes.JsonObject)priorReceipts.DeepClone();
        expectedReceipts[receipt] = true;
        Require(System.Text.Json.Nodes.JsonNode.DeepEquals(expectedReceipts,
                    afterState["dungeon_reward_receipts"]) &&
                System.Text.Json.Nodes.JsonNode.DeepEquals(beforeState[CharStore.StoryCards],
                    afterState[CharStore.StoryCards]));
        // Independent expected source image from a copy and the actual
        // frozen card. No save/commit or unrelated reward action is invoked.
        Require(EquipmentMetadata.Rarity(frozenItem) != 7 &&
            beforeState[CharStore.StoryCards]?[receipt] == null);
        var expectedBag = CharStore.GetInventory(row);
        Require(CharStore.PlaceInBag(row, expectedBag, frozenItem, 1, out _,
            gear:DungeonRewards.IsEquipment(frozenItem)));
        string inventoryImage = CharStore.WriteReceivedItems(row, row.StateJson, expectedBag) ??
            throw new InvalidOperationException();
        var expectedState = System.Text.Json.Nodes.JsonNode.Parse(inventoryImage)!.AsObject();
        expectedState["talisman_inventory"] = System.Text.Json.JsonSerializer.SerializeToNode(CharStore.GetTalismanItems(row));
        expectedState["gold"] = checked(CharStore.GetGold(row) + frozenGold);
        expectedState["dungeon_reward_receipts"] = expectedReceipts.DeepClone();
        Require(System.Text.Json.Nodes.JsonNode.DeepEquals(expectedState, afterState) &&
            System.Text.Json.Nodes.JsonNode.DeepEquals(
                System.Text.Json.JsonSerializer.SerializeToNode(row with { StateJson = saved.StateJson }),
                System.Text.Json.JsonSerializer.SerializeToNode(saved)));
        var repeat = await step("f042-ordinary-map6-free-card-repeat", 71, [0], true);
        var final = capture();
        Require(SingleReply(repeat, 71).SequenceEqual(Owners(null)) &&
            SamePhysical(claimed, final) &&
            ReferenceEquals(current(final), live) && ReferenceEquals(live.CardRound, round) &&
            round.PublishedFree[live].SetEquals(new[] { 0 }) && round.PublishedPaid[live].Count == 0 &&
            round.FreeOwners.Count == 1 && round.PaidOwners.Count == 0);
        // The actual C637 barrier is after the handler; this observes the
        // successful post-write image only, not the in-flight empty set.
        return new Summary(1, 1, 1, true);
    }
}
