using System.Reflection;
using System.Text.Json;
using System.Text.Json.Nodes;
using FreshRoot;

// Explicit test-only controlled level/location prerequisite. All 10100
// task state, original meeting, reward and reconnect must occur through
// the existing ordinary source session. No real players, new authority,
// fabricated current quest progress or credential/connection output.
internal static class Controlled10100Story
{
    const uint Quest=10100;
    static void Need(bool ok) {
        if(!ok)throw new InvalidDataException("Controlled ordinary meeting invariant");
    }
    static ushort Opcode(byte[] frame)=>System.Buffers.Binary.BinaryPrimitives.ReadUInt16LittleEndian(frame.AsSpan(1));
    static bool Reply(byte[][] frames,ushort code,bool ok=true)=>frames.Any(f=>f[0]==1&&Opcode(f)==code&&f.Length>16&&f[16]==(ok?1:0));
    static bool Notice(byte[][] frames,ushort code)=>frames.Any(f=>f[0]==0&&Opcode(f)==code);
    static byte[] Task(ushort code){
        var body=new byte[code==31?4:6];
        body[0]=(byte)code;
        BitConverter.GetBytes((ushort)Quest).CopyTo(body,2);
        return body;
    }
    // Exact existing normal inn-exit form from the prior NPC test fixture.
    internal static byte[] ExitHome()=>Convert.FromBase64String("JgAAAABuAsQABQAAAAAAAAAAAAA=");
    static byte[] Area(byte area,ushort x,ushort y){
        var body=new byte[20];
        BitConverter.GetBytes(39u).CopyTo(body,0);body[4]=area;
        BitConverter.GetBytes(x).CopyTo(body,5);BitConverter.GetBytes(y).CopyTo(body,7);body[9]=5;
        return body;
    }
    static void SameOwner(CharRow initial,CharRow actual)=>Need(initial.Id==actual.Id&&initial.AccountId==actual.AccountId);
    static void SameAssets(CharRow a,CharRow b)=>Need(CharStore.GetInventory(a).SequenceEqual(CharStore.GetInventory(b))
        && CharStore.GetEquipment(a).SequenceEqual(CharStore.GetEquipment(b))&&CharStore.GetCera(a)==CharStore.GetCera(b));
    static void SeedControlledPrior(CharStore store,CharRow born,Func<Physical> capture,Action<string> phase){
        phase("controlled-10100-prior-initial");
        Need(born.Level==1&&CharStore.GetAcceptedQuests(born).Count==0&&CharStore.GetCompletedQuests(born).Count==0);
        Need(!AwakeningDialogue.Ready(born,Quest));
        // Use the actual original current row, including its nonserialized
        // fixed-material view version. A raw JSON capture is not write authority.
        phase("controlled-10100-prior-runtime-row");
        var currentSource=store.FindCharacter(born.Id)??throw new InvalidDataException();
        Need(JsonSerializer.Serialize(currentSource)==JsonSerializer.Serialize(born));
        // Source original level reducer, test-local only before any C4.
        phase("controlled-10100-prior-level");
        var level=typeof(CharStore).GetMethod("WithExpAndLevel",BindingFlags.Static|BindingFlags.NonPublic,
            null,[typeof(string),typeof(ulong),typeof(int)],null)??throw new InvalidDataException();
        var state=JsonNode.Parse((string)level.Invoke(null,[currentSource.StateJson,CharStore.TotalExpForLevel(17),17])!)!.AsObject();
        state["tutorial_finished"]=true;
        // The fixed ordinary public Town39 authorization requires 3156.
        // This is a declared synthetic prior geography prerequisite, not
        // true historical game progression or a state for task 10100.
        state["completed_quests"]=new JsonArray(3156);
        state["accepted_quests"]=new JsonArray();
        state["npc_quest_ready"]=new JsonObject();
        state["last_public_town"]=JsonSerializer.SerializeToNode(new TownResume(39,0,582,177,5));
        var before=capture();
        phase("controlled-10100-prior-save");
        var commit=typeof(CharStore).GetMethod("CommitCharacterState",BindingFlags.Instance|BindingFlags.NonPublic,
            null,[typeof(CharRow),typeof(string),typeof(int)],null)??throw new InvalidDataException();
        var actual=(CharRow?)commit.Invoke(store,[currentSource,state.ToJsonString(),17]);
        phase("controlled-10100-prior-save-return");
        Need(actual!=null);
        var stored=capture();
        phase("controlled-10100-prior-readback-row");
        Need(before.Characters.Length==1&&stored.Characters.Length==1);
        var physical=JsonSerializer.Deserialize<CharRow>(stored.Characters.Single())??throw new InvalidDataException();
        Need(stored.Revision==before.Revision+1&&JsonSerializer.Serialize(physical)==JsonSerializer.Serialize(actual));
        phase("controlled-10100-prior-readback-account-docs");
        Need(stored.Accounts.SequenceEqual(before.Accounts)&&stored.Documents.SequenceEqual(before.Documents));
        phase("controlled-10100-prior-readback-globals");
        var expectedGlobals=JsonNode.Parse(before.Globals)!.AsObject();
        var actualGlobals=JsonNode.Parse(stored.Globals)!.AsObject();
        // The original baseline normalizer establishes the actual missing
        // zero account mirror after a fresh role's first subsequent save.
        // No new currency or foreign balance is accepted.
        phase("controlled-10100-prior-cera-normalization");
        Need(CharStore.GetCera(born)==0&&CharStore.GetCera(actual!)==0
            && expectedGlobals["AccountCera"] is JsonObject);
        var expectedCera=expectedGlobals["AccountCera"]!.AsObject();
        Need(expectedCera.Count==0||(expectedCera.Count==1&&expectedCera[born.AccountId]?.GetValue<int>()==0));
        if(!expectedCera.ContainsKey(born.AccountId))expectedCera[born.AccountId]=CharStore.GetCera(born);
        phase("controlled-10100-prior-readback-globals");
        Need(JsonNode.DeepEquals(expectedGlobals,actualGlobals));
        phase("controlled-10100-prior-readback-task");
        Need(CharStore.GetCompletedQuests(actual!).SequenceEqual(new[]{3156u})&&CharStore.GetAcceptedQuests(actual!).Count==0);
        phase("controlled-10100-prior-readback-economy");
        SameAssets(born,actual!);Need(CharStore.GetGold(born)==CharStore.GetGold(actual!));
    }
    internal static async Task<object> RunAsync(CharStore store, GameServer game, CharRow born,
        Func<Physical> capture,Func<Physical,CharRow?> role,Func<Physical,GameSession?> current,
        Func<string,ushort,byte[],bool,Task<byte[][]>> step,Func<Task<CharRow>> reconnect,
        Action<string> phase,string sourceCommit,string rustCommit){
        CharRow Row()=>role(capture())??throw new InvalidDataException();
        GameSession Live()=>current(capture())??throw new InvalidDataException();
        SeedControlledPrior(store,born,capture,phase);
        phase("controlled-10100-actual-select");
        Need(Reply(await step("controlled-10100-select",4,[0,0],false),4));
        Need(Notice(await step("controlled-10100-exit",36,ExitHome(),false),23));
        phase("controlled-10100-actual-origin");
        Need(Live().Phase=="Town"&&Live().Town==39&&Live().Area==0);
        var initial=Row();SameOwner(born,initial);
        Need(initial.Level==17&&CharStore.GetAcceptedQuests(initial).Count==0&&!AwakeningDialogue.Ready(initial,Quest));
        Need(CharStore.GetCompletedQuests(initial).SequenceEqual(new[]{3156u}));
        Need(QuestCatalog.CanAccept(initial,Quest,game.Activities)&&PastQuests.CanAcceptKnownQuest(initial,Quest));
        Need(Reply(await step("controlled-10100-unaccepted-meet",33,Task(33),true),33,false));
        Need(Reply(await step("controlled-10100-unaccepted-handin",34,Task(34),true),34,false));
        var beforeAccept=capture();
        Need(Reply(await step("controlled-10100-accept",31,Task(31),false),31));
        var accepted=Row();SameOwner(initial,accepted);
        Need(capture().Revision==beforeAccept.Revision+1&&CharStore.GetAcceptedQuests(accepted).SequenceEqual(new[]{Quest}));
        Need(!AwakeningDialogue.Ready(accepted,Quest));SameAssets(initial,accepted);
        Need(Reply(await step("controlled-10100-repeat-accept",31,Task(31),true),31));
        Need(Reply(await step("controlled-10100-early-handin",34,Task(34),true),34,false));
        Need(Notice(await step("controlled-10100-wrong-area",36,Area(1,451,271),false),23));
        Need(Live().Town==39&&Live().Area==1);
        Need(Reply(await step("controlled-10100-wrong-area-meet",33,Task(33),true),33,false));
        Need(Notice(await step("controlled-10100-origin-area",36,Area(0,582,177),false),23));
        Need(Live().Town==39&&Live().Area==0);
        var invalid=Task(33);invalid[^1]=1;
        Need(Reply(await step("controlled-10100-bad-meet",33,invalid,true),33,false));
        var beforeMeet=capture();var meet=Row();
        Need(Reply(await step("controlled-10100-meet",33,Task(33),false),33));
        var ready=Row();SameOwner(initial,ready);
        Need(capture().Revision==beforeMeet.Revision+1&&AwakeningDialogue.Ready(ready,Quest)&&CharStore.QuestRemaining(ready,Quest)==0);
        SameAssets(meet,ready);Need(CharStore.GetExp(meet)==CharStore.GetExp(ready)&&CharStore.GetGold(meet)==CharStore.GetGold(ready));
        Need(Reply(await step("controlled-10100-repeat-meet",33,Task(33),true),33));
        var reward=QuestRewards.Resolve(ready,Quest,0)??throw new InvalidDataException();
        Need(reward.Items.Count==0);
        var beforeHandIn=capture();
        Need(Reply(await step("controlled-10100-handin",34,Task(34),false),34));
        var final=Row();SameOwner(initial,final);
        Need(capture().Revision==beforeHandIn.Revision+1&&!AwakeningDialogue.Ready(final,Quest));
        Need(CharStore.GetAcceptedQuests(final).Count==0&&CharStore.GetCompletedQuests(final).SequenceEqual(new[]{3156u,Quest}));
        Need(CharStore.GetExp(final)==CharStore.GetExp(ready)+reward.Exp&&CharStore.GetGold(final)==(long)CharStore.GetGold(ready)+reward.Gold);
        SameAssets(ready,final);
        Need(Reply(await step("controlled-10100-repeat-handin",34,Task(34),true),34,false));
        var back=await reconnect();phase("controlled-10100-relogin-readback");SameOwner(initial,back);
        Need(back.Level==final.Level&&CharStore.GetExp(back)==CharStore.GetExp(final)&&CharStore.GetGold(back)==CharStore.GetGold(final));
        Need(CharStore.GetCompletedQuests(back).SequenceEqual(new[]{3156u,Quest})&&CharStore.GetAcceptedQuests(back).Count==0&&!AwakeningDialogue.Ready(back,Quest));
        SameAssets(final,back);
        return new {SourceCommit=sourceCommit,RustCommit=rustCommit,ControlledPriorInitial=true,
            InitialLevel=initial.Level,InitialExperience=CharStore.GetExp(initial),PriorGeography=3156,
            Accepted=1,Ready=1,HandIn=1,DuplicateZero=1,Relogin=1,RewardExperience=reward.Exp,RewardGold=reward.Gold,
            RewardItems=0,FinalLevel=back.Level,FinalExperience=CharStore.GetExp(back),Town=39,Area=0};
    }
}
