using System.Buffers.Binary;
using System.Text.Json.Nodes;
using FreshRoot;

// Normal generated same-run continuation after the actual natural 3146 hand-in.
// No controlled role setup, quest grants, new gameplay routes or subsequent fights.
internal static class Natural3147FirstVisit
{
    internal sealed record Summary(bool Qualified, int GateMove, int Selector,
        int Entered, int Loaded, int FatigueBefore, int FatigueAfter, bool NoCombat, bool NoSettlement);
    private static void Need(bool ok) { if(!ok) throw new InvalidOperationException(); }
    private static ushort Op(byte[] f)=>BinaryPrimitives.ReadUInt16LittleEndian(f.AsSpan(1));
    private static bool Ack(byte[][] fs,ushort op)=>fs.Any(f=>f.Length>16&&f[0]==1&&Op(f)==op&&f[16]==1);
    private static bool Notice(byte[][] fs,ushort op)=>fs.Any(f=>f.Length>16&&f[0]==0&&Op(f)==op);
    private static bool Same(Physical a,Physical b)=>a.Revision==b.Revision&&a.Globals==b.Globals&&
        a.Accounts.SequenceEqual(b.Accounts)&&a.Characters.SequenceEqual(b.Characters)&&a.Documents.SequenceEqual(b.Documents);
    private static bool NoPending(JsonNode state,string key)=>state[key]==null||state[key] is JsonObject{Count:0};

    internal static async Task<Summary> ContinueAsync(
        GameServer game,Func<Physical> capture,Func<Physical,CharRow?> role,
        Func<Physical,GameSession?> current,Func<string,ushort,byte[],bool,Task<byte[][]>> step,
        Func<byte,byte[]> area,Action<string> phase)
    {
        phase("natural3147-current-prior");
        var initial=capture();
        var owner=role(initial)??throw new InvalidOperationException();
        var live=current(initial)??throw new InvalidOperationException();
        var original=JsonNode.Parse(owner.StateJson)??throw new InvalidOperationException();
        var receipts=original["dungeon_reward_receipts"] as JsonObject??throw new InvalidOperationException();
        int fatigue=CharStore.GetFatigue(owner);
        Need(initial.Characters.Length==1&&live.Selected?.Id==owner.Id&&live.Account==owner.AccountId&&
            owner.Job==9&&CharStore.IsTutorialFinished(owner)&&
            CharStore.GetAcceptedQuests(owner).SequenceEqual(new uint[]{3147})&&
            CharStore.GetCompletedQuests(owner).SequenceEqual(new uint[]{3145,4873,3157,3054,3146})&&
            !CharStore.WisdomReady(owner,3147)&&receipts.Count(p=>p.Key.StartsWith("card:",StringComparison.Ordinal)&&p.Value?.GetValue<bool>()==true)==2&&
            NoPending(original,CharStore.StoryCards)&&NoPending(original,"pending_story_card_mail")&&
            !game.Activities.Read().MasterEnabled);
        bool supported=live.Phase=="Town"&&live.Town==38&&owner.Level>=5&&owner.Level<70&&fatigue>0&&
            QuestCatalog.CharacterEligible(owner,3147)&&QuestCatalog.RequirementsMet(owner,3147)&&
            QuestCatalog.CanAccept(owner,3147,game.Activities);
        if(!supported) return new Summary(false,0,0,0,0,fatigue,fatigue,true,true);

        void Retained(CharRow row,int expectedFatigue)
        {
            var state=JsonNode.Parse(row.StateJson)??throw new InvalidOperationException();
            Need(row.Id==owner.Id&&row.AccountId==owner.AccountId&&row.Job==owner.Job&&row.Level==owner.Level&&
                CharStore.GetExp(row)==CharStore.GetExp(owner)&&CharStore.GetGold(row)==CharStore.GetGold(owner)&&
                CharStore.GetCera(row)==CharStore.GetCera(owner)&&CharStore.GetFatigue(row)==expectedFatigue&&
                CharStore.GetAcceptedQuests(row).SequenceEqual(new uint[]{3147})&&
                CharStore.GetCompletedQuests(row).SequenceEqual(new uint[]{3145,4873,3157,3054,3146})&&
                !CharStore.WisdomReady(row,3147)&&JsonNode.DeepEquals(state["inventory"],original["inventory"])&&
                JsonNode.DeepEquals(state["equipment"],original["equipment"])&&
                JsonNode.DeepEquals(state["dungeon_reward_receipts"],receipts)&&
                JsonNode.DeepEquals(state["story_clear_entry"],original["story_clear_entry"])&&
                NoPending(state,CharStore.StoryCards)&&NoPending(state,"pending_story_card_mail"));
        }
        int moved=0;
        if(live.Area!=2)
        {
            Need(Notice(await step("toby-next3147-gate",36,area(2),false),23));
            moved=1;
        }
        var gate=capture(); live=current(gate)??throw new InvalidOperationException();
        Need(live.Phase=="Town"&&live.Town==38&&live.Area==2&&live.Selected?.Id==owner.Id&&live.Account==owner.AccountId);
        Retained(role(gate)??throw new InvalidOperationException(),fatigue);
        Need(gate.Globals==initial.Globals&&gate.Accounts.SequenceEqual(initial.Accounts)&&gate.Documents.SequenceEqual(initial.Documents));
        Need(Ack(await step("toby-next3147-selector",15,[],false),15));
        var before=capture();
        Retained(role(before)??throw new InvalidOperationException(),fatigue);
        Need(Same(gate,before));
        // Existing ordinary 3147 test's source-defined selector, no controlled
        // role or state preparation is used in this continuation.
        var selection=new byte[25];
        BitConverter.GetBytes(6u).CopyTo(selection,0);
        var entered=await step("toby-next3147-entry",16,selection,false);
        var paid=capture(); live=current(paid)??throw new InvalidOperationException();
        var layout=SirocoQuestChain.ForQuest(3147)??throw new InvalidOperationException();
        long visit=live.DungeonEnteredAt.UtcTicks;
        Need(Ack(entered,16)&&Notice(entered,29)&&live.Phase=="DungeonSelect"&&
            live.DungeonId==6&&live.ActiveDungeonRoute?.Quest==3147&&layout.Rooms.Length==6&&live.MapId==layout.First&&
            live.Selected?.Id==owner.Id&&live.Account==owner.AccountId&&
            visit>original["story_clear_entry"]!.GetValue<long>()&&paid.Revision==before.Revision+1&&
            paid.Globals==before.Globals&&paid.Accounts.SequenceEqual(before.Accounts)&&paid.Documents.SequenceEqual(before.Documents)&&
            live.Kills==0&&live.GroundDrops.Count==0&&!live.SettlementStarted&&!live.SettlementPublished);
        Retained(role(paid)??throw new InvalidOperationException(),fatigue-1);
        var loaded=await step("toby-next3147-load",37,[],true);
        var final=capture(); live=current(final)??throw new InvalidOperationException();
        Need(Ack(loaded,37)&&Notice(loaded,30)&&live.Phase=="Dungeon"&&live.DungeonId==6&&
            live.MapId==layout.First&&live.DungeonEnteredAt.UtcTicks==visit&&live.Selected?.Id==owner.Id&&
            live.Kills==0&&live.GroundDrops.Count==0&&!live.SettlementStarted&&!live.SettlementPublished&&Same(paid,final));
        Retained(role(final)??throw new InvalidOperationException(),fatigue-1);
        return new Summary(true,moved,1,1,1,fatigue,fatigue-1,true,true);
    }
}
