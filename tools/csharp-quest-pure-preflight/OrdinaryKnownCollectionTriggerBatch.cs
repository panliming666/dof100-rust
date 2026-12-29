using System.Reflection;
using System.Security.Cryptography;
using System.Text.Json;
using System.Text.Json.Nodes;
using FreshRoot;

// Reuse fixed prior ordinary source observations from QuestSharedCubeOracle
// and the collection-view multi case. No store, new role, acquisition,
// spending, response-driven completion or host.
internal static class OrdinaryKnownCollectionTriggerBatch
{
    private const BindingFlags StaticPrivate = BindingFlags.Static | BindingFlags.NonPublic;

    private static void Need(bool ok, string phase)
    {
        if (!ok) throw new InvalidDataException("Original known collection trigger batch: " + phase);
    }

    private static long[] ObservedFixedRows(CharRow row)
    {
        // Original pure canonical-row observer, not account setup or a save.
        object?[] args = [row, null, null];
        var read = typeof(CharStore).GetMethod("ReadFixedRows",StaticPrivate)!;
        Need((bool)read.Invoke(null,args)!, "original canonical fixed rows");
        return (long[])args[1]!;
    }

    private static CharRow ProjectObservedFixedRows(CharRow row, long[] expected, long[][] ordinary)
    {
        // Historical QuestSharedCubeOracle: two original empty-inventory
        // characters, one observed SetCube change including 7 and 3 of the
        // other fixed materials, then preserved fixed rows in SeedRole.
        // Version 1, revision 1 follows the original zero-pool initial state
        // and exactly one nonzero fixed delta. Never execute those mutations.
        string original = row.StateJson;
        long[] counts = ObservedFixedRows(row);
        Need(counts.SequenceEqual(expected), "exact prior observed counts");
        var poolType = typeof(CharStore).GetNestedType("FixedMaterialPool",BindingFlags.NonPublic)!;
        object pool = Activator.CreateInstance(poolType,
            BindingFlags.Instance | BindingFlags.Public | BindingFlags.NonPublic,
            null,[1,1L,counts.ToArray()],null)!;
        Need((bool)typeof(CharStore).GetMethod("ValidPool",StaticPrivate)!.Invoke(null,[pool])!,
            "source-valid detached canonical pool observation");
        object? viewRevision=typeof(CharStore).GetMethod("ViewRevision",StaticPrivate)!.Invoke(null,[pool]);
        if (viewRevision is not long revision || revision != 1)
            throw new InvalidDataException("Original observed view revision");
        // Actual source pure projections return detached copies only.
        var replace=typeof(CharStore).GetMethod("ReplaceFixedRows",StaticPrivate)!;
        var zero=new long[12];
        var physical=(CharRow)replace.Invoke(null,[row,counts,zero,null])!;
        Need(ObservedFixedRows(physical).SequenceEqual(zero) &&
            physical.AccountId==row.AccountId && physical.Id==row.Id &&
            row.StateJson==original, "physical detached projection");
        var expectedPhysical=JsonNode.Parse(original)!.AsObject();
        expectedPhysical["inventory"]=JsonSerializer.SerializeToNode(ordinary);
        Need(JsonNode.DeepEquals(JsonNode.Parse(physical.StateJson),expectedPhysical) &&
            physical.FixedMaterialRevision==null, "physical other observations unchanged");
        string physicalBefore=physical.StateJson;
        var logical=(CharRow)replace.Invoke(null,[physical,zero,counts,revision])!;
        Need(row.StateJson==original && physical.StateJson==physicalBefore &&
            logical.AccountId==row.AccountId && logical.Id==row.Id &&
            logical.FixedMaterialRevision==revision &&
            ObservedFixedRows(logical).SequenceEqual(counts), "same-owner pure read projection");
        Need(CharStore.GetInventory(logical).OrderBy(i=>i.Slot)
            .SequenceEqual(CharStore.GetInventory(row).OrderBy(i=>i.Slot)),
            "source observed stock after projection");
        return logical;
    }

    internal static void Run()
    {
        var asm=typeof(QuestCatalog).Assembly;
        using var metadataStream=asm.GetManifestResourceStream(asm.GetManifestResourceNames()
            .Single(name=>name.EndsWith(".quest-catalog.json")))!;
        using var metadata=JsonDocument.Parse(metadataStream);
        using var digest=IncrementalHash.CreateHash(HashAlgorithmName.SHA256);
        int cases=0,rejects=0,shared=0,multi=0,locked=0;
        foreach (var (id,previous,level,requirements) in new (uint,uint,int,long[])[] {
            (3182,3181,21,[3037,30,10165043,1]),
            (3209,3208,29,[3037,100]),
            (3291,3290,41,[10165048,1,10165049,1,10165050,1,10165051,1,10165052,1,10165053,1])
        })
        {
            var entry=metadata.RootElement.EnumerateArray().Single(q=>q.GetProperty("Id").GetUInt32()==id);
            Need(entry.GetProperty("Min").GetInt32()==level &&
                entry.GetProperty("Previous").EnumerateArray().Select(v=>v.GetUInt32()).SequenceEqual(new[]{previous}) &&
                entry.GetProperty("Grade").GetString()=="`[epic]`" &&
                entry.GetProperty("Job").GetString()=="`[all]`" &&
                entry.GetProperty("Grow").GetInt32()==-1 && entry.GetProperty("Chain").GetInt32()==0 &&
                (!entry.TryGetProperty("Event",out var evt)||evt.GetUInt32()==0) &&
                (!entry.TryGetProperty("EventOnly",out var only)||!only.GetBoolean()),
                "original ordinary direct definition");
            var definition=QuestCollectionDrops.Get(id)??throw new InvalidDataException("Original collection absent");
            Need(QuestCollectionDrops.Handles(id) && !NpcQuests.Handles(id) &&
                !EpicQuests.IsHunt(id) && EpicQuests.ParentOf(id)==0 && !EpicQuests.NeedsAllSteps(id) &&
                !LevelStory.EventStep(id) && !WorldTreeStory.Handles(id) &&
                !QuestCatalog.IsStoryQuest(id) && definition.Requirements.Select(v=>(long)v).SequenceEqual(requirements),
                "only direct ordinary collection display");
            (long cube,bool token,bool tokenLocked,uint remaining)[] inputs=id switch{
                3182=>[(30,true,false,0),(29,true,false,1),(30,false,false,2),
                       (30,true,true,2),(0,false,false,3)],
                3209=>[(100,false,false,0),(99,false,false,1),(200,false,false,0)],
                3291=>[(0,false,false,0)],
                _=>throw new InvalidDataException("Unexpected observation")
            };
            CharRow? last=null;
            foreach(var (cube,token,tokenLocked,remaining) in inputs){
                bool sharedCase=id!=3291;
                long[][] ordinary=id==3291?Enumerable.Range(0,6).Select(i=>new long[]{177+i,10165048+i,1}).ToArray()
                    : token?[[177,10165043,1]]:Array.Empty<long[]>();
                var inventory=ordinary.ToList();
                var expectedFixed=new long[12];
                if(sharedCase){
                    // Exact already observed old rows from the prior fixed
                    // source fixture; no arbitrary amount or receipt.
                    expectedFixed[0]=7;expectedFixed[4]=cube;expectedFixed[6]=3;
                    inventory.Add([363,3033,7]);
                    if(cube>0)inventory.Add([367,3037,cube]);
                    inventory.Add([369,10100115,3]);
                }
                var row=new CharRow(1,"synthetic",0,"Local",level,9,
                    JsonSerializer.Serialize(new{level,grow_type=0,
                        accepted_quests=new[]{id},completed_quests=new[]{previous},
                        inventory=inventory.OrderBy(i=>i[0]).ToArray(),
                        inventory_locks=tokenLocked?new Dictionary<string,bool>{{"177",true}}:new()}));
                string original=row.StateJson;
                Need(QuestCatalog.CharacterEligible(row,id) && QuestCatalog.RequirementsMet(row,id) &&
                    QuestCatalog.EffectiveAccepted(row,CharStore.GetAcceptedQuests(row)).SequenceEqual(new[]{id}),
                    "source ordinary observed active context");
                var logical=sharedCase?ProjectObservedFixedRows(row,expectedFixed,ordinary):row;
                string logicalOriginal=logical.StateJson;
                Need(ordinary.All(i=>CharStore.AllowedBagPosition(logical,i[1],(int)i[0])) &&
                    CharStore.LockedInBag(logical,177)==tokenLocked, "original observed ordinary lock/slot");
                if(sharedCase){
                    Need(QuestCollectionDrops.Held(logical,3037)==cube,"original observed share read");
                    if(id==3182)Need(QuestCollectionDrops.Held(logical,10165043)==(token&&!tokenLocked?1:0),
                        "original token read");
                    shared++;
                }else{
                    Need(requirements.Where((_,i)=>i%2==0).All(item=>QuestCollectionDrops.Held(logical,item)==1),
                        "original independent six materials");
                    multi++;
                }
                if(tokenLocked)locked++;
                Need(QuestCollectionDrops.Remaining(logical,id)==remaining &&
                    CharStore.TryQuestRemainingWire(logical,id,out uint wireRemaining) && wireRemaining==remaining,
                    "actual source ordinary remaining");
                var response=Packets.QuestTriggerProgress(logical,checked((ushort)id));
                Need(response!=null,"original source read response");
                digest.AppendData(response!);
                Need(row.StateJson==original && logical.StateJson==logicalOriginal,"read-only source observation");
                last=logical;cases++;
            }
            var observed=last??throw new InvalidDataException("Previous source observation absent");
            var absentState=JsonNode.Parse(observed.StateJson)!.AsObject();
            absentState["accepted_quests"]=new JsonArray();
            var absent=observed with{StateJson=absentState.ToJsonString()};
            string originalAbsent=absent.StateJson;
            Need(CharStore.GetAcceptedQuests(absent).Count==0 &&
                QuestCatalog.EffectiveAccepted(absent,CharStore.GetAcceptedQuests(absent)).Count==0,
                "original no-accepted rejection");
            digest.AppendData(Packets.Fail(7));
            Need(absent.StateJson==originalAbsent,"read-only rejection");
            rejects++;
        }
        Need(cases==9 && rejects==3 && shared==8 && multi==1 && locked==1,"fixed matrix count");
        Console.WriteLine($"CSHARP_ORDINARY_KNOWN_COLLECTION_TRIGGER_BATCH_PASS cases={cases} rejects={rejects} quests=3 shared={shared} multi={multi} locked={locked} sha256={Convert.ToHexString(digest.GetHashAndReset()).ToLowerInvariant()} read-only=true no-db=true no-grant=true");
    }
}
