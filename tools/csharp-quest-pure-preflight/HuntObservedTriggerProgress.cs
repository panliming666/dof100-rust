using System.Security.Cryptography;
using System.Text.Json;
using System.Text.Json.Nodes;
using FreshRoot;

// Original ordinary 3203 progress display. Only prior saved count
// observations in a detached input, no combat, object, clear, or award.
internal static class HuntObservedTriggerProgress
{
    internal static void Run()
    {
        static void Need(bool ok, string phase)
        {
            if (!ok) throw new InvalidDataException("Original ordinary hunt observation: " + phase);
        }
        const uint quest = 3203, previous = 3202;
        const int level = 27;
        var definition = EpicQuests.GetHunt(quest) ?? throw new InvalidDataException("Original hunt definition absent");
        Need(EpicQuests.IsHunt(quest) &&
            EpicQuests.ParentOf(quest) == 0 && !EpicQuests.NeedsAllSteps(quest) &&
            !LevelStory.EventStep(quest), "ordinary direct hunt definition");
        Need(definition.Targets.Select(t => t.Count).SequenceEqual(new[] {4, 6, 7}) &&
            definition.Targets.All(t => t.Kind == 1), "ordinary three progress lanes");
        using var digest = IncrementalHash.CreateHash(HashAlgorithmName.SHA256);
        int cases = 0, rejects = 0;
        CharRow? last = null;
        foreach (bool partial in new[] {false,true})
        {
            var state = new JsonObject {
                ["level"]=level, ["grow_type"]=0,
                ["accepted_quests"]=new JsonArray(quest),
                ["completed_quests"]=new JsonArray(previous)
            };
            // Existing QuestProgressOracle variant-1 observation, never
            // an actual kill, award, completion, or a ready flag.
            if (partial)
                state["epic_hunt_counts"]=new JsonObject {
                    [quest.ToString()]=new JsonArray(3,5,6)
                };
            var row = new CharRow(1,"synthetic",0,"Local",level,9,state.ToJsonString());
            last = row;
            string original = row.StateJson;
            Need(QuestCatalog.CharacterEligible(row,quest) &&
                QuestCatalog.RequirementsMet(row,quest), "original ordinary observed context");
            Need(QuestCatalog.EffectiveAccepted(row,CharStore.GetAcceptedQuests(row))
                .SequenceEqual(new[]{quest}) && CharStore.GetCompletedQuests(row)
                .SequenceEqual(new[]{previous}), "original observed active history");
            uint expected = partial ? (1u | (1u<<9) | (1u<<18)) : (4u | (6u<<9) | (7u<<18));
            Need(EpicQuests.HuntRemaining(row,quest)==(partial?3u:17u) &&
                CharStore.TryQuestRemainingWire(row,quest,out uint wireRemaining) &&
                wireRemaining==expected && wireRemaining!=0, "original nonready display");
            var response = Packets.QuestTriggerProgress(row, checked((ushort)quest));
            Need(response != null, "original C33 read response");
            digest.AppendData(response!);
            Need(row.StateJson==original, "read-only observed state");
            cases++;
        }
        var observed = last ?? throw new InvalidDataException("Previous ordinary observation absent");
        var missingState = JsonNode.Parse(observed.StateJson)!.AsObject();
        missingState["accepted_quests"]=new JsonArray();
        var absent = observed with {StateJson=missingState.ToJsonString()};
        string missingOriginal = absent.StateJson;
        Need(CharStore.GetAcceptedQuests(absent).Count==0 &&
            QuestCatalog.EffectiveAccepted(absent,CharStore.GetAcceptedQuests(absent)).Count==0,
            "original no-accepted rejection");
        digest.AppendData(Packets.Fail(7));
        Need(absent.StateJson==missingOriginal, "read-only rejection");
        rejects++;
        Need(cases==2 && rejects==1, "observed matrix count");
        Console.WriteLine($"CSHARP_ORDINARY_HUNT_TRIGGER_PROGRESS_PASS cases={cases} rejects={rejects} lanes=3 sha256={Convert.ToHexString(digest.GetHashAndReset()).ToLowerInvariant()} read-only=true no-db=true no-kill=true");
    }
}
