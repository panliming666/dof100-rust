using System.Globalization;
using System.Text.Json.Nodes;
using FreshRoot;

// Test-only observation of a controlled prior archive followed by actual
// ordinary gameplay. This class never creates or persists any role, quest,
// entry, reward, runtime token, receipt, authorization or packet.
internal sealed class Controlled3148Observation
{
    const uint Parent = 3148;
    static readonly uint[] PriorDone = [3145,4873,3157,3054,3146,3147];
    static readonly uint[] FinishedDone = [3145,4873,3157,3054,3146,3147,3148];
    readonly int role;
    readonly string owner;
    readonly long previousEntry;
    readonly HashSet<string> priorReceipts;
    HashSet<string> observedReceipts;
    long currentEntry;
    bool accepted;
    bool entered;
    bool settled;
    bool claimed;
    bool handedIn;

    static void Require(bool condition)
    {
        if (!condition) throw new InvalidDataException("Controlled 3148 physical observation failed");
    }
    static JsonObject State(CharRow row) =>
        JsonNode.Parse(row.StateJson)?.AsObject() ?? throw new InvalidDataException("Invalid observation");
    static bool Empty(JsonObject state, string key) =>
        state[key] == null || state[key] is JsonObject obj && obj.Count == 0;
    static uint[] Ids(JsonObject state,string key) =>
        state[key] is JsonArray list
        ? list.Select(x => x?.GetValue<uint>() ?? throw new InvalidDataException()).ToArray()
        : throw new InvalidDataException("Missing task list");
    static long Marker(JsonObject state) =>
        state["story_clear_entry"]?.GetValue<long>() ?? 0;
    static bool Ready(JsonObject state) =>
        state["wisdom_map_ready"]?[Parent.ToString(CultureInfo.InvariantCulture)]?.GetValue<bool>() == true;
    static HashSet<string> Receipts(JsonObject state)
    {
        var entries = state["dungeon_reward_receipts"] as JsonObject ?? throw new InvalidDataException();
        var keys = new HashSet<string>(StringComparer.Ordinal);
        foreach (var (key,value) in entries) {
            Require(value is JsonValue v && v.TryGetValue<bool>(out var ok) && ok);
            Require(keys.Add(key));
        }
        return keys;
    }
    static string Card(long entry) => "card:" + entry.ToString(CultureInfo.InvariantCulture);
    static bool PickupFor(string key,long entry)
    {
        var prefix = "pickup:" + entry.ToString(CultureInfo.InvariantCulture) + ":";
        return key.StartsWith(prefix,StringComparison.Ordinal) &&
            uint.TryParse(key.AsSpan(prefix.Length),NumberStyles.None,CultureInfo.InvariantCulture,out var ground) &&
            ground > 0 && key == prefix + ground.ToString(CultureInfo.InvariantCulture);
    }

    // Starting observation is deliberately called CONTROLLED. It proves no
    // preceding natural route and cannot be passed off as an actual fourth visit.
    internal Controlled3148Observation(CharRow initial)
    {
        role = initial.Id;
        owner = initial.AccountId;
        var state = State(initial);
        Require(initial.Job == 9 && initial.Level >= 8);
        Require(state["tutorial_finished"]?.GetValue<bool>() == true);
        Require(Ids(state,"accepted_quests").Length == 0 && Ids(state,"completed_quests").SequenceEqual(PriorDone));
        Require(Empty(state,"wisdom_map_ready") && Empty(state,"npc_quest_ready"));
        Require(Empty(state,"pending_story_cards") && Empty(state,"pending_story_card_mail"));
        previousEntry = Marker(state);
        Require(previousEntry > 0);
        priorReceipts = Receipts(state);
        observedReceipts = new HashSet<string>(priorReceipts,StringComparer.Ordinal);
        Require(priorReceipts.Contains(Card(previousEntry)));
        var otherCards = priorReceipts.Where(k => k.StartsWith("card:",StringComparison.Ordinal) && k != Card(previousEntry)).ToArray();
        Require(otherCards.Length == 2);
        var older=new HashSet<long>();
        foreach(var card in otherCards){
            Require(long.TryParse(card.AsSpan(5),NumberStyles.None,CultureInfo.InvariantCulture,out var previous)
                && previous>0&&previous<previousEntry&&card==Card(previous)&&older.Add(previous));
        }
        Require(older.Count==2&&priorReceipts.All(k=>k==Card(previousEntry)||PickupFor(k,previousEntry)||
            older.Any(entry=>k==Card(entry)||PickupFor(k,entry))));
    }

    JsonObject Same(CharRow actual)
    {
        Require(actual.Id == role && actual.AccountId == owner);
        return State(actual);
    }
    void ParentActive(JsonObject state)
    {
        Require(Ids(state,"accepted_quests").SequenceEqual(new[]{Parent}));
        Require(Ids(state,"completed_quests").SequenceEqual(PriorDone));
    }
    bool PriorPreserved(HashSet<string> keys) => priorReceipts.IsSubsetOf(keys);
    bool CurrentOnly(HashSet<string> keys,bool card) =>
        PriorPreserved(keys) && keys.All(k => priorReceipts.Contains(k) || PickupFor(k,currentEntry) || (card && k == Card(currentEntry)))
        && keys.Contains(Card(currentEntry)) == card;

    internal void AfterActualAccept(CharRow actual)
    {
        Require(!accepted && !entered);
        var state = Same(actual);
        ParentActive(state);
        Require(Marker(state) == previousEntry && !Ready(state));
        Require(Receipts(state).SetEquals(priorReceipts));
        Require(Empty(state,"pending_story_cards") && Empty(state,"pending_story_card_mail"));
        accepted = true;
    }

    // The driver supplies the actual entry tick read from the current normal
    // source runtime only after the original successful entry. Never seed it.
    internal void AfterActualEntry(CharRow actual,long actualEntry)
    {
        Require(accepted && !entered && actualEntry > previousEntry);
        var state = Same(actual);
        ParentActive(state);
        Require(Marker(state) == previousEntry && !Ready(state));
        Require(Receipts(state).SetEquals(priorReceipts));
        Require(Empty(state,"pending_story_cards") && Empty(state,"pending_story_card_mail"));
        currentEntry = actualEntry;
        entered = true;
    }

    // Call after each genuine normal pickup; the observations do not choose
    // or create a ground item or supply a runtime witness.
    internal void AfterActualPickup(CharRow actual)
    {
        Require(entered && !settled);
        var state = Same(actual);
        ParentActive(state);
        var live = Receipts(state);
        Require(CurrentOnly(live,false) && observedReceipts.IsSubsetOf(live) && live.Count == observedReceipts.Count + 1);
        observedReceipts = live;
        Require(!Ready(state) || CharStore.QuestRemaining(actual,Parent)==0);
        Require(Empty(state,"pending_story_cards") && Empty(state,"pending_story_card_mail"));
    }

    internal void AfterRejectedOrDuplicate(CharRow actual)
    {
        var state = Same(actual);
        Require(Receipts(state).SetEquals(observedReceipts));
    }

    internal void AfterActualSettlement(CharRow actual)
    {
        Require(entered && !settled);
        var state = Same(actual);
        ParentActive(state);
        Require(Marker(state) == currentEntry && Ready(state) && CharStore.QuestRemaining(actual,Parent)==0);
        var live = Receipts(state);
        Require(CurrentOnly(live,false) && live.SetEquals(observedReceipts));
        var pending = state["pending_story_cards"] as JsonObject;
        Require(pending?.Count == 1 && pending.ContainsKey(Card(currentEntry)));
        Require(Empty(state,"pending_story_card_mail"));
        settled = true;
    }

    internal void AfterActualCardAndReturn(CharRow actual)
    {
        Require(settled && !claimed);
        var state = Same(actual);
        ParentActive(state);
        Require(Marker(state) == currentEntry && Ready(state));
        var live = Receipts(state);
        Require(CurrentOnly(live,true) && observedReceipts.IsSubsetOf(live) && live.Count == observedReceipts.Count + 1);
        observedReceipts = live;
        Require(Empty(state,"pending_story_cards") && Empty(state,"pending_story_card_mail"));
        claimed = true;
    }

    internal void AfterActualHandIn(CharRow actual)
    {
        Require(claimed && !handedIn);
        var state = Same(actual);
        Require(Ids(state,"accepted_quests").Length == 0 && Ids(state,"completed_quests").SequenceEqual(FinishedDone));
        Require(Marker(state) == currentEntry && Empty(state,"wisdom_map_ready") && Empty(state,"npc_quest_ready"));
        Require(CurrentOnly(Receipts(state),true) && Receipts(state).SetEquals(observedReceipts));
        Require(Empty(state,"pending_story_cards") && Empty(state,"pending_story_card_mail"));
        handedIn = true;
    }

    internal void AfterActualReselect(CharRow actual)
    {
        Require(claimed);
        var state = Same(actual);
        Require(Marker(state) == currentEntry && CurrentOnly(Receipts(state),true) && Receipts(state).SetEquals(observedReceipts));
        Require(Empty(state,"pending_story_cards") && Empty(state,"pending_story_card_mail"));
        if (handedIn) {
            Require(Ids(state,"accepted_quests").Length == 0 && Ids(state,"completed_quests").SequenceEqual(FinishedDone));
            Require(Empty(state,"wisdom_map_ready"));
        } else {
            ParentActive(state);
            Require(Ready(state));
        }
    }
    const uint Next=4875;
    bool nextAccepted,nextReady,nextDone;
    internal void AfterNextAccept(CharRow actual){
        Require(handedIn&&!nextAccepted);
        var state=Same(actual);
        Require(Ids(state,"accepted_quests").SequenceEqual(new[]{Next})&&Ids(state,"completed_quests").SequenceEqual(FinishedDone));
        Require(Empty(state,"wisdom_map_ready")&&Empty(state,"npc_quest_ready")&&Marker(state)==currentEntry);
        Require(CurrentOnly(Receipts(state),true)&&Receipts(state).SetEquals(observedReceipts));
        Require(Empty(state,"pending_story_cards")&&Empty(state,"pending_story_card_mail"));
        Require(CharStore.QuestRemaining(actual,Next)==1);
        nextAccepted=true;
    }
    internal void AfterNextMeeting(CharRow actual){
        Require(nextAccepted&&!nextReady);
        var state=Same(actual);
        Require(Ids(state,"accepted_quests").SequenceEqual(new[]{Next})&&Ids(state,"completed_quests").SequenceEqual(FinishedDone));
        Require(Empty(state,"wisdom_map_ready")&&state["npc_quest_ready"] is JsonObject flags&&flags.Count==1&&flags[Next.ToString(CultureInfo.InvariantCulture)]?.GetValue<bool>()==true);
        Require(Marker(state)==currentEntry&&Receipts(state).SetEquals(observedReceipts)&&CharStore.QuestRemaining(actual,Next)==0);
        Require(Empty(state,"pending_story_cards")&&Empty(state,"pending_story_card_mail"));
        nextReady=true;
    }
    internal void AfterNextHandIn(CharRow actual){
        Require(nextReady&&!nextDone);
        var state=Same(actual);
        Require(Ids(state,"accepted_quests").Length==0&&Ids(state,"completed_quests").SequenceEqual(FinishedDone.Append(Next)));
        Require(Empty(state,"wisdom_map_ready")&&Empty(state,"npc_quest_ready")&&Marker(state)==currentEntry);
        Require(CurrentOnly(Receipts(state),true)&&Receipts(state).SetEquals(observedReceipts)&&
            Empty(state,"pending_story_cards")&&Empty(state,"pending_story_card_mail"));
        nextDone=true;
    }
    internal void AfterNextReselect(CharRow actual){
        Require(nextReady);
        var state=Same(actual);
        Require(Marker(state)==currentEntry&&CurrentOnly(Receipts(state),true)&&Receipts(state).SetEquals(observedReceipts));
        Require(Empty(state,"pending_story_cards")&&Empty(state,"pending_story_card_mail")&&Empty(state,"wisdom_map_ready"));
        if(nextDone){
            Require(Ids(state,"accepted_quests").Length==0&&Ids(state,"completed_quests").SequenceEqual(FinishedDone.Append(Next))&&Empty(state,"npc_quest_ready"));
        }else{
            Require(Ids(state,"accepted_quests").SequenceEqual(new[]{Next})&&Ids(state,"completed_quests").SequenceEqual(FinishedDone)&&
                state["npc_quest_ready"] is JsonObject flags&&flags.Count==1&&flags[Next.ToString(CultureInfo.InvariantCulture)]?.GetValue<bool>()==true&&CharStore.QuestRemaining(actual,Next)==0);
        }
    }

}
