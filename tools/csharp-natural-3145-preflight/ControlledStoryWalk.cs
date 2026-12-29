// Isolated controlled prior history for the two original ordinary walk steps.
// The normal source client/session/role driver is supplied by Program; this
// helper does not authenticate a new kind of session or expose a request.
// The current new task, actual movement and readiness are never seeded.
using System.Reflection;
using System.Text.Json;
using System.Text.Json.Nodes;
using FreshRoot;

internal static class ControlledStoryWalk
{
    private const BindingFlags Private = BindingFlags.Instance | BindingFlags.Static | BindingFlags.NonPublic;
    private static void Need(bool value) {
        if (!value) throw new InvalidDataException();
    }

    internal static bool Mode(string? mode) =>
        mode is "--controlled-walk-3160" or "--controlled-walk-3162";
    internal static uint Quest(string mode) => mode switch {
        "--controlled-walk-3160" => 3160,
        "--controlled-walk-3162" => 3162,
        _ => throw new InvalidDataException(),
    };

    private static ushort Opcode(byte[] frame) =>
        System.Buffers.Binary.BinaryPrimitives.ReadUInt16LittleEndian(frame.AsSpan(1));
    private static bool Reply(byte[][] frames,ushort code,bool accepted=true) =>
        frames.Any(f=>f[0]==1&&Opcode(f)==code&&f.Length>16&&f[16]==(accepted?1:0));
    private static int Notices(byte[][] frames,ushort code) =>
        frames.Count(f=>f[0]==0&&Opcode(f)==code);
    private static byte[] TaskBody(ushort code,uint quest) {
        // Existing correctly scoped ordinary quest form, as used by
        // Controlled10100Story. No arbitrary quest is accepted by this helper.
        Need((quest is 3160 or 3162) && (code is 31 or 32 or 33));
        var body=new byte[code==33?6:4];
        body[0]=(byte)code;
        BitConverter.GetBytes((ushort)quest).CopyTo(body,2);
        return body;
    }
    private static byte[] Walk(ushort x,ushort y) {
        // Existing normal town movement form from the source town-resume
        // fixture. It does not set the selected owner or mutate stored data.
        var body=new byte[7];
        BitConverter.GetBytes(x).CopyTo(body,0);
        BitConverter.GetBytes(y).CopyTo(body,2);
        body[4]=5;
        return body;
    }

    private static byte[] ExitHome()=>Convert.FromBase64String("JgAAAABuAsQABQAAAAAAAAAAAAA=");

    private static byte[] SameArea(byte area,ushort x,ushort y) {
        // Same existing normal public area transition form as the
        // Controlled10100Story fixture, with the actual original town.
        var body=new byte[20];
        BitConverter.GetBytes(40u).CopyTo(body,0);body[4]=area;
        BitConverter.GetBytes(x).CopyTo(body,5);BitConverter.GetBytes(y).CopyTo(body,7);body[9]=5;
        return body;
    }

    private static void SameOwner(CharRow a,CharRow b) =>
        Need(a.Id==b.Id&&a.AccountId==b.AccountId&&a.Job==b.Job&&a.Level==b.Level);

    private static void SameOther(Physical a,Physical b) =>
        Need(JsonNode.DeepEquals(JsonNode.Parse(a.Globals),JsonNode.Parse(b.Globals))&&a.Accounts.SequenceEqual(b.Accounts)&&a.Documents.SequenceEqual(b.Documents)
            &&a.Characters.Length==1&&b.Characters.Length==1);

    private static void NoPhysicalChange(Physical a,Physical b,long delta=0) {
        SameOther(a,b);
        Need(b.Revision==a.Revision+delta&&a.Characters.SequenceEqual(b.Characters));
    }

    private static void SeedControlledPrior(CharStore store,CharRow born,Func<Physical> capture,
        uint quest,byte area,ushort x,ushort y,uint[] prior) {
        Need(born.Level==1&&CharStore.GetAcceptedQuests(born).Count==0&&CharStore.GetCompletedQuests(born).Count==0);
        Need(!prior.Contains(quest)&&!CharStore.WisdomReady(born,quest));
        // The physical snapshot intentionally loses the source's transient
        // fixed-material revision. Use the real source row only after the
        // current owner and serialized physical contents agree exactly.
        var source = store.FindCharacter(born.Id) ?? throw new InvalidDataException();
        Need(source.Id==born.Id&&source.AccountId==born.AccountId&&
            JsonElement.DeepEquals(JsonSerializer.SerializeToElement(source),JsonSerializer.SerializeToElement(born)));
        // Same isolated prior fixture preparation as Controlled10100Story:
        // actual original level reducer and store, before normal C4. This
        // is not a claim about naturally earned historical progression.
        var level=typeof(CharStore).GetMethod("WithExpAndLevel",Private,null,
            [typeof(string),typeof(ulong),typeof(int)],null)??throw new InvalidDataException();
        var state=JsonNode.Parse((string)level.Invoke(null,[source.StateJson,CharStore.TotalExpForLevel(17),17])!)!.AsObject();
        state["tutorial_finished"]=true;
        state["completed_quests"]=new JsonArray(prior.Select(id=>(JsonNode?)JsonValue.Create(id)).ToArray());
        state["accepted_quests"]=new JsonArray();
        state["wisdom_map_ready"]=new JsonObject();
        state["last_public_town"]=JsonSerializer.SerializeToNode(new TownResume(40,area,x,y,5));
        var before=capture();
        var commit=typeof(CharStore).GetMethod("CommitCharacterState",Private,null,
            [typeof(CharRow),typeof(string),typeof(int)],null)??throw new InvalidDataException();
        var saved=(CharRow?)commit.Invoke(store,[source,state.ToJsonString(),17])??throw new InvalidDataException();
        var stored=capture();
        Need(stored.Revision==before.Revision+1&&before.Characters.Length==1&&stored.Characters.Length==1);
        var physical=JsonSerializer.Deserialize<CharRow>(stored.Characters.Single())??throw new InvalidDataException();
        Need(JsonElement.DeepEquals(JsonSerializer.SerializeToElement(saved),JsonSerializer.SerializeToElement(physical)));
        Need(before.Accounts.SequenceEqual(stored.Accounts)&&before.Documents.SequenceEqual(stored.Documents));
        // The original baseline normalizer may establish only the actual
        // missing zero Cera mirror during this controlled first save.
        var expectedGlobals=JsonNode.Parse(before.Globals)!.AsObject();
        var actualGlobals=JsonNode.Parse(stored.Globals)!.AsObject();
        Need(CharStore.GetCera(born)==0&&CharStore.GetCera(saved)==0&&expectedGlobals["AccountCera"] is JsonObject);
        var expectedCera=expectedGlobals["AccountCera"]!.AsObject();
        Need(expectedCera.Count==0||(expectedCera.Count==1&&expectedCera[born.AccountId]?.GetValue<int>()==0));
        if(!expectedCera.ContainsKey(born.AccountId))expectedCera[born.AccountId]=CharStore.GetCera(born);
        Need(JsonNode.DeepEquals(expectedGlobals,actualGlobals));
        Need(saved.Level==17&&CharStore.GetCompletedQuests(saved).SequenceEqual(prior)&&
            CharStore.GetAcceptedQuests(saved).Count==0&&!CharStore.WisdomReady(saved,quest));
    }

    internal static async Task<(object Summary,long DuplicateWorldDelta)> RunAsync(CharStore store,GameServer game,CharRow born,
        Func<Physical> capture,Func<Physical,CharRow?> role,Func<Physical,GameSession?> current,
        Func<string,ushort,byte[],bool,Task<byte[][]>> step,string sourceCommit,string rustCommit,uint quest) {
        Need(quest is 3160 or 3162);
        byte area=quest==3160?(byte)3:(byte)1;
        ushort outsideX=quest==3160?(ushort)145:(ushort)165;
        ushort outsideY=quest==3160?(ushort)125:(ushort)178;
        ushort insideX=quest==3160?(ushort)1084:(ushort)1330;
        ushort insideY=quest==3160?(ushort)230:(ushort)163;
        uint[] prior=quest==3160?[3156u,3159u]:[3156u,3159u,3160u,3161u];
        CharRow Row()=>role(capture())??throw new InvalidDataException();
        GameSession Live()=>current(capture())??throw new InvalidDataException();
        void Position(ushort x,ushort y) {
            var live=Live();
            Need(live.Phase=="Town"&&live.Town==40&&live.Area==area&&live.X==x&&live.Y==y);
        }
        async Task Move(string label,ushort x,ushort y) {
            await step(label,35,Walk(x,y),true);
            Position(x,y);
        }

        SeedControlledPrior(store,born,capture,quest,area,outsideX,outsideY,prior);
        Need(Reply(await step("walk-select",4,[0,0],false),4));
        Need(Notices(await step("walk-real-inn-exit",36,ExitHome(),false),23)>0);
        Position(outsideX,outsideY);
        var initial=Row();
        Need(initial.Id==born.Id && initial.AccountId==born.AccountId && initial.Job==born.Job);
        Need(initial.Level==17&&CharStore.GetCompletedQuests(initial).SequenceEqual(prior)&&
            CharStore.GetAcceptedQuests(initial).Count==0&&!CharStore.WisdomReady(initial,quest));
        Need(QuestCatalog.CanAccept(initial,quest,game.Activities)&&PastQuests.CanAcceptKnownQuest(initial,quest));

        Need(Reply(await step("walk-unaccepted",33,TaskBody(33,quest),true),33,false)&&
            Live().PendingStoryWalk==null);
        var beforeAccept=capture();
        Need(Reply(await step("walk-accept",31,TaskBody(31,quest),false),31));
        var accepted=Row();
        SameOwner(initial,accepted);
        SameOther(beforeAccept,capture());
        Need(capture().Revision==beforeAccept.Revision+1&&
            CharStore.GetAcceptedQuests(accepted).SequenceEqual(new[]{quest})&&!CharStore.WisdomReady(accepted,quest));

        // No encounter, no late-ready event.
        await Move("walk-without-encounter",insideX,insideY);
        Need(!CharStore.WisdomReady(Row(),quest)&&Live().PendingStoryWalk==null);
        await Move("walk-outside",outsideX,outsideY);
        // Every original ordinary area request clears the previously
        // pending encounter, even the same area. Its legitimate area
        // publication/store prefix is allowed; no new ready may appear.
        Need(Reply(await step("walk-arm-same-area",33,TaskBody(33,quest),true),33,false)&&Live().PendingStoryWalk!=null);
        Need(Notices(await step("walk-same-area-reset",36,SameArea(area,outsideX,outsideY),false),23)>0);
        Position(outsideX,outsideY);
        Need(Live().PendingStoryWalk==null&&!CharStore.WisdomReady(Row(),quest)&&
            CharStore.GetAcceptedQuests(Row()).SequenceEqual(new[]{quest}));
        await Move("walk-cleared-by-area",insideX,insideY);
        Need(!CharStore.WisdomReady(Row(),quest));

        // Giving up an actual ordinary active task clears the old pending
        // encounter. Reaccept the original way, then movement alone cannot
        // reuse the old encounter to mark the new acceptance ready.
        await Move("walk-before-abandon",outsideX,outsideY);
        Need(Reply(await step("walk-arm-abandon",33,TaskBody(33,quest),true),33,false)&&Live().PendingStoryWalk!=null);
        var abandonBefore=capture();var abandonRow=Row();
        Need(Reply(await step("walk-actual-abandon",32,TaskBody(32,quest),false),32));
        var abandoned=Row();
        SameOther(abandonBefore,capture());
        SameOwner(abandonRow,abandoned);
        var abandonExpected=JsonNode.Parse(abandonRow.StateJson)!.AsObject();
        abandonExpected["accepted_quests"]=new JsonArray();
        foreach(string field in new[]{"npc_quest_ready","epic_hunt_counts","wisdom_map_ready","quest_hunt_ready","quest_clear_counts","story_map_ready"})
            (abandonExpected[field] as JsonObject)?.Remove(quest.ToString());
        Need(capture().Revision==abandonBefore.Revision+1&&Live().PendingStoryWalk==null&&
            CharStore.GetAcceptedQuests(abandoned).Count==0&&!CharStore.WisdomReady(abandoned,quest)&&
            JsonNode.DeepEquals(abandonExpected,JsonNode.Parse(abandoned.StateJson)));
        var reacceptBefore=capture();
        Need(Reply(await step("walk-actual-reaccept",31,TaskBody(31,quest),false),31));
        SameOther(reacceptBefore,capture());
        Need(capture().Revision==reacceptBefore.Revision+1&&CharStore.GetAcceptedQuests(Row()).SequenceEqual(new[]{quest})&&
            !CharStore.WisdomReady(Row(),quest)&&Live().PendingStoryWalk==null);
        await Move("walk-cleared-by-abandon",insideX,insideY);
        Need(!CharStore.WisdomReady(Row(),quest));
        await Move("walk-before-expiration",outsideX,outsideY);
        Need(Reply(await step("walk-arm-expiration",33,TaskBody(33,quest),true),33,false)&&
            Live().PendingStoryWalk!=null);
        await Task.Delay(2100);
        await Move("walk-expired",insideX,insideY);
        Need(!CharStore.WisdomReady(Row(),quest)&&Live().PendingStoryWalk==null);

        await Move("walk-before-retry",outsideX,outsideY);
        Need(Reply(await step("walk-arm-actual",33,TaskBody(33,quest),true),33,false)&&Live().PendingStoryWalk!=null);
        var beforeReady=capture();
        var before=Row();
        var frames=await step("walk-genuine-retry",35,Walk(insideX,insideY),false);
        Position(insideX,insideY);
        Need(Notices(frames,561)==1&&Notices(frames,488)==1&&
            Live().PendingStoryWalk==null);
        var afterReady=capture();
        var ready=Row();
        SameOwner(before,ready);
        SameOther(beforeReady,afterReady);
        var expected=JsonNode.Parse(before.StateJson)!.AsObject();
        if(expected["wisdom_map_ready"] is not JsonObject)expected["wisdom_map_ready"]=new JsonObject();
        expected["wisdom_map_ready"]![quest.ToString()]=true;
        Need(afterReady.Revision==beforeReady.Revision+1&&CharStore.WisdomReady(ready,quest)&&
            JsonNode.DeepEquals(expected,JsonNode.Parse(ready.StateJson))&&
            CharStore.GetAcceptedQuests(ready).SequenceEqual(new[]{quest}));

        // Obtain the actual original already-ready direct behavior. A
        // successful attempted original MySQL save may advance the world
        // revision even when every physical role/asset byte is identical.
        var beforeDuplicate=capture();
        Need(Reply(await step("walk-direct-duplicate",33,TaskBody(33,quest),false),33));
        var afterDuplicate=capture();
        long duplicateDelta=afterDuplicate.Revision-beforeDuplicate.Revision;
        Need(duplicateDelta is 0 or 1);
        NoPhysicalChange(beforeDuplicate,afterDuplicate,duplicateDelta);

        await Move("walk-ready-outside",outsideX,outsideY);
        Need(Reply(await step("walk-ready-cannot-arm",33,TaskBody(33,quest),true),33,false)&&
            Live().PendingStoryWalk==null);
        await Move("walk-ready-no-retry",insideX,insideY);
        Need(CharStore.WisdomReady(Row(),quest));
        return (new {SourceCommit=sourceCommit,RustCommit=rustCommit,ControlledPriorInitial=true,
            Quest=quest,Area=area,Accepted=1,AreaReset=1,AbandonReset=1,Expired=1,Ready=1,
            DirectDuplicateWorldDelta=duplicateDelta,RetryDuplicateZero=1},duplicateDelta);
    }
}
