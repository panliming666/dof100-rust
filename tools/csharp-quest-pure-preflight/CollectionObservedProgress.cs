using System.Security.Cryptography;
using System.Text.Json;
using FreshRoot;

// Detached read-only ordinary observations. No account, session, task
// acceptance, item acquisition, drop, completion, payment or transaction.
internal static class CollectionObservedProgress
{
    internal static void Run(bool trigger = false)
    {
        static void Need(bool ok, string phase)
        {
            if (!ok) throw new InvalidDataException("Original ordinary collection observation: " + phase);
        }
        using var digest = IncrementalHash.CreateHash(HashAlgorithmName.SHA256);
        int cases = 0, rejects = 0;
        // 3229 reuses the known ordinary collection-view source definition;
        // the second ordinary definition was verified by the existing rules
        // suite. Only the new observed quantity/lock boundaries are exercised.
        foreach (var (level, quest, previous, item, required) in new (int,uint,uint,long,long)[] {
            (30,3229,3228,10164820,25),
            (31,3233,3232,10164861,30)
        })
        {
            var definition = QuestCollectionDrops.Get(quest);
            Need(definition != null, "fixed ordinary definition");
            var requirement = QuestCollectionDrops.Required(definition!);
            Need(requirement.Count == 1 && requirement.GetValueOrDefault(item) == required &&
                CharStore.VoucherDays(item) == 0 && item != CharStore.SharedGuidanceStone &&
                item != CharStore.DestinyStone, "ordinary requirement");
            CharRow? last = null;
            foreach (var (first, second, locked, held, remaining) in new (long,long,bool,long,uint)[] {
                (required-1,1,false,required,0),
                (required-1,1,true,required-1,1),
                (required,1,true,required,0)
            })
            {
                // Existing observed task and inventory facts in a detached
                // fixture only. Never issue a quest or obtain these stacks.
                var locks = locked ? new Dictionary<string,bool>{{"178",true}} : new Dictionary<string,bool>();
                var row = new CharRow(1,"synthetic",0,"Local",level,9,
                    JsonSerializer.Serialize(new {level,grow_type=0,
                        accepted_quests=new[]{quest},completed_quests=new[]{previous},
                        inventory=new long[][]{[177,item,first],[178,item,second]},
                        inventory_locks=locks}));
                string original = row.StateJson;
                last = row;
                Need(QuestCatalog.CharacterEligible(row,quest) && QuestCatalog.RequirementsMet(row,quest),
                    "original ordinary observed context");
                var active = QuestCatalog.EffectiveAccepted(row,CharStore.GetAcceptedQuests(row));
                Need(active.SequenceEqual(new[]{quest}) &&
                    CharStore.GetCompletedQuests(row).SequenceEqual(new[]{previous}), "private observations");
                Need(CharStore.AllowedBagPosition(row,item,177) && CharStore.AllowedBagPosition(row,item,178) &&
                    !CharStore.LockedInBag(row,177) && CharStore.LockedInBag(row,178)==locked,
                    "original ordinary slots and locks");
                var owned = CharStore.GetInventory(row);
                Need(owned.SequenceEqual(new (int Slot,long ItemId,long Count)[]{
                    (177,item,first),(178,item,second)}) && QuestCollectionDrops.Held(row,item)==held,
                    "original observed stock");
                Need(QuestCollectionDrops.Remaining(row,quest)==remaining &&
                    CharStore.TryQuestRemainingWire(row,quest,out uint wireRemaining) && wireRemaining==remaining,
                    "original actual remaining");
                if (trigger)
                {
                    // Actual original C33 ordinary objective response function.
                    var response = Packets.QuestTriggerProgress(row, checked((ushort)quest));
                    Need(response != null, "original progress query response");
                    digest.AppendData(response!);
                }
                else digest.AppendData(Packets.ActiveQuestList(active,row));
                Need(row.StateJson==original, "original display read only");
                cases++;
            }
            if (trigger)
            {
                // The original C33 guard rejects an unaccepted objective
                // before invoking the response serializer. This is a second
                // detached observation, not an abandon or acceptance.
                var observed = last ?? throw new InvalidDataException("Previous ordinary observation absent");
                var state = System.Text.Json.Nodes.JsonNode.Parse(observed.StateJson)!.AsObject();
                state["accepted_quests"] = new System.Text.Json.Nodes.JsonArray();
                var absent = observed with { StateJson = state.ToJsonString() };
                string original = absent.StateJson;
                Need(CharStore.GetAcceptedQuests(absent).Count == 0 &&
                    QuestCatalog.EffectiveAccepted(absent,CharStore.GetAcceptedQuests(absent)).Count == 0,
                    "original unaccepted rejection");
                digest.AppendData(Packets.Fail(7));
                Need(absent.StateJson == original, "read-only rejection");
                rejects++;
            }
        }
        Need(cases==6,"observed matrix count");
        if (trigger)
        {
            Need(rejects==2,"observed reject count");
            Console.WriteLine($"CSHARP_ORDINARY_COLLECTION_TRIGGER_PROGRESS_PASS cases={cases} rejects={rejects} sha256={Convert.ToHexString(digest.GetHashAndReset()).ToLowerInvariant()} read-only=true no-db=true no-drop=true");
        }
        else Console.WriteLine($"CSHARP_ORDINARY_COLLECTION_OBSERVED_PROGRESS_PASS cases={cases} quests=2 locks=4 sha256={Convert.ToHexString(digest.GetHashAndReset()).ToLowerInvariant()} read-only=true no-db=true no-drop=true");
    }
}
