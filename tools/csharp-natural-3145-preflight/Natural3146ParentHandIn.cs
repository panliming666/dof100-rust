using System.Buffers.Binary;
using System.Text.Json.Nodes;
using FreshRoot;

// Ordinary source parent hand-in after the genuine same-visit 3054 clear.
// No independent quest/settlement state assignment. Original random free
// card and ordinary quest rewards are source-produced, never manufactured.
internal static class Natural3146ParentHandIn
{
    internal sealed record RewardAmount(long Item, long Count);
    internal sealed record Summary(int Settled, int CardReturned, int ParentHandIn,
        int DuplicatesZero, int Reselect, int NextAccepted, bool ReachedNextLevel,
        bool NoNextEntry, uint ClearExp, uint QuestExp, long QuestGold,
        RewardAmount[] QuestItems);
    private static void Need(bool ok)
    {
        if(!ok)throw new InvalidOperationException("fixed source ordinary 3146 parent");
    }
    private static ushort Op(byte[] f)=>BinaryPrimitives.ReadUInt16LittleEndian(f.AsSpan(1));
    private static bool Notice(byte[] f,ushort op)=>f.Length>16&&f[0]==0&&Op(f)==op;
    private static bool Ack(byte[] f,ushort op,bool ok=true)=>f.Length>16&&f[0]==1&&Op(f)==op&&f[16]==(ok?1:0);
    private static bool Ack(byte[][] frames,ushort op,bool ok=true)=>frames.Any(f=>Ack(f,op,ok));
    private static bool Same(Physical a,Physical b)=>a.Revision==b.Revision&&a.Globals==b.Globals&&
        a.Accounts.SequenceEqual(b.Accounts)&&a.Characters.SequenceEqual(b.Characters)&&a.Documents.SequenceEqual(b.Documents);
    private static Dictionary<long,long> Bag(CharRow row)=>CharStore.GetInventory(row)
        .GroupBy(x=>x.ItemId).ToDictionary(g=>(long)g.Key,g=>g.Sum(x=>(long)x.Count));
    private static bool BagEq(Dictionary<long,long> expected,CharRow actual)
    {
        var a=Bag(actual);
        return expected.Count==a.Count&&expected.All(p=>a.TryGetValue(p.Key,out var n)&&n==p.Value);
    }
    private static bool NoPending(JsonObject s,string key)=>s[key]==null||s[key] is JsonObject{Count:0};
    private static bool ChildReady(CharRow row)=>CharStore.GetAcceptedQuests(row).SequenceEqual(new uint[]{3146})&&
        CharStore.GetCompletedQuests(row).SequenceEqual(new uint[]{3145,4873,3157,3054})&&
        EpicQuests.QuestClearReady(row,3146)&&CharStore.QuestRemaining(row,3146)==0;
    private static bool ParentDone(CharRow row)=>CharStore.GetAcceptedQuests(row).Count==0&&
        CharStore.GetCompletedQuests(row).SequenceEqual(new uint[]{3145,4873,3157,3054,3146});

    internal static async Task<Summary> ContinueAsync(
        CharStore store,GameServer game,Func<Physical> capture,Func<Physical,CharRow?> role,
        Func<Physical,GameSession?> current,
        Func<string,ushort,byte[],bool,Task<byte[][]>> step,
        Func<ushort,uint,byte[]> questRequest,Action<string> phase)
    {
        phase("toby-parent-source-prior");
        var start=capture();
        var owner=role(start)??throw new InvalidOperationException();
        var live=current(start)??throw new InvalidOperationException();
        var layout=SirocoQuestChain.ForQuest(3146)??throw new InvalidOperationException();
        var entry=live.DungeonEnteredAt;
        var oldState=JsonNode.Parse(owner.StateJson)!.AsObject();
        long oldEntry=oldState["story_clear_entry"]!.GetValue<long>();
        var oldReceipts=oldState["dungeon_reward_receipts"]!.DeepClone().AsObject();
        string oldKey=$"card:{oldEntry}", newKey=$"card:{entry.UtcTicks}";
        Need(start.Accounts.Length==1&&start.Characters.Length==1&&owner.Job==9&&ChildReady(owner)&&
            live.Selected?.Id==owner.Id&&live.Account==owner.AccountId&&live.Phase=="Dungeon"&&
            live.DungeonId==layout.Dungeon&&live.ActiveDungeonRoute?.Quest==3146&&live.MapId==layout.Boss&&
            live.Kills==34&&live.SettlementStarted&&!live.SettlementPublished&&entry!=default&&
            oldEntry>0&&entry.UtcTicks>oldEntry&&oldReceipts[oldKey]?.GetValue<bool>()==true&&oldReceipts[newKey]==null&&
            NoPending(oldState,CharStore.StoryCards)&&NoPending(oldState,"pending_story_card_mail")&&
            live.Perks==SoloPerks.Legacy&&live.ElfRing==null&&live.AssaultPotionClears==0&&live.JoannPotion==0&&
            live.JoannPotionClears==0&&!SummerFruit.HasClearElixir(owner,DateTimeOffset.UtcNow)&&
            !StoryEntry.NoCombatExp(live.DungeonId)&&owner.Level<100&&!game.Activities.Read().MasterEnabled);
        uint basis=checked(Packets.ClearExpFor(live.DungeonId,1.0,live.DungeonDifficulty)*3u);
        uint clearExp=AdventureRules.ClearReward(basis,live.Adventure.Level);
        int premiumRate=(live.Perks.HasRewardGrade?20:0)+(live.Perks.BlackDiamond?5:0);
        if(clearExp>0&&premiumRate!=0)clearExp=(uint)Math.Min(uint.MaxValue,(ulong)clearExp*(uint)(100+premiumRate)/100);
        Need(clearExp>0);

        phase("toby-parent-source-settlement");
        var settlement=await step("toby-parent-settle",46,new byte[16],false);
        var settledPhysical=capture();
        var settled=role(settledPhysical)??throw new InvalidOperationException();
        live=current(settledPhysical)??throw new InvalidOperationException();
        var settledState=JsonNode.Parse(settled.StateJson)!.AsObject();
        var pending=settledState[CharStore.StoryCards]!.AsObject();
        var card=pending[newKey]!.AsObject();
        uint item=card["item"]!.GetValue<uint>();
        int gold=card["gold"]!.GetValue<int>();
        Need(live.SettlementPublished&&live.DungeonEnteredAt==entry&&
            NoticeAny(settlement,34)&&NoticeAny(settlement,35)&&!Ack(settlement,46)&&
            ChildReady(settled)&&settledState["story_clear_entry"]!.GetValue<long>()==entry.UtcTicks&&
            pending.Count==1&&DungeonRewards.OrdinaryCardItem(item)&&gold is >=170 and <=23000&&
            JsonNode.DeepEquals(settledState["dungeon_reward_receipts"],oldReceipts)&&
            CharStore.GetExp(settled)==CharStore.GetExp(owner)+clearExp&&
            CharStore.GetFatigue(settled)==CharStore.GetFatigue(owner)&&CharStore.GetCera(settled)==CharStore.GetCera(owner)&&
            CharStore.GetGold(settled)==CharStore.GetGold(owner)&&BagEq(Bag(owner),settled)&&
            settledPhysical.Revision>start.Revision&&settledPhysical.Accounts.SequenceEqual(start.Accounts));
        var repeated=await step("toby-parent-settle-repeat",46,new byte[16],true);
        Need(Same(settledPhysical,capture())&&!NoticeAny(repeated,34)&&!NoticeAny(repeated,35));

        phase("toby-parent-source-return-card");
        var returned=await step("toby-parent-return-card",42,[],false);
        var homePhysical=capture();
        var home=role(homePhysical)??throw new InvalidOperationException();
        live=current(homePhysical)??throw new InvalidOperationException();
        var homeState=JsonNode.Parse(home.StateJson)!.AsObject();
        var cardBag=Bag(settled);
        cardBag[item]=cardBag.GetValueOrDefault(item,0)+1;
        var retained=oldReceipts.DeepClone().AsObject();
        retained[newKey]=true;
        Need(Ack(returned,42)&&live.Phase=="Town"&&live.Town==38&&live.Area==2&&
            live.Selected?.Id==owner.Id&&live.Account==owner.AccountId&&ChildReady(home)&&
            homeState["story_clear_entry"]!.GetValue<long>()==entry.UtcTicks&&
            JsonNode.DeepEquals(homeState["dungeon_reward_receipts"],retained)&&
            NoPending(homeState,CharStore.StoryCards)&&NoPending(homeState,"pending_story_card_mail")&&
            CharStore.GetExp(home)==CharStore.GetExp(settled)&&CharStore.GetFatigue(home)==CharStore.GetFatigue(settled)&&
            CharStore.GetGold(home)==CharStore.GetGold(settled)+gold&&CharStore.GetCera(home)==CharStore.GetCera(settled)&&BagEq(cardBag,home));
        phase("toby-parent-source-handin");
        Need(QuestCatalog.CharacterEligible(home,3146)&&QuestCatalog.RequirementsMet(home,3146)&&
            QuestCatalog.CanAccept(home,3147,game.Activities)==false);
        var reward=QuestRewards.Resolve(home,3146,ushort.MaxValue)??throw new InvalidOperationException();
        uint questExp=store.GrowthContractExp(home,reward.Exp,quest:true);
        Need(questExp>0);
        var rewardRows=reward.Items.GroupBy(p=>p.Item).OrderBy(g=>g.Key)
            .Select(g=>new RewardAmount(g.Key,g.Sum(p=>p.Count))).ToArray();
        var rewardBag=Bag(home);
        foreach(var gain in rewardRows){Need(gain.Item>0&&gain.Count>0);rewardBag[gain.Item]=rewardBag.GetValueOrDefault(gain.Item,0)+gain.Count;}
        var handin=await step("toby-parent-handin-3146",34,questRequest(34,3146),false);
        var handedPhysical=capture();
        var handed=role(handedPhysical)??throw new InvalidOperationException();
        live=current(handedPhysical)??throw new InvalidOperationException();
        var handedState=JsonNode.Parse(handed.StateJson)!.AsObject();
        int ack=Array.FindIndex(handin,f=>Ack(f,34));
        int exp=Array.FindIndex(handin,f=>Notice(f,37));
        int active=Array.FindIndex(handin,f=>Notice(f,561));
        int done=Array.FindIndex(handin,f=>Notice(f,342));
        int available=Array.FindIndex(handin,f=>Notice(f,21));
        Need(ack>=0&&exp>=0&&exp<ack&&active>ack&&done>active&&available>done&&
            BinaryPrimitives.ReadUInt16LittleEndian(handin[ack].AsSpan(17))==3146&&
            BinaryPrimitives.ReadUInt32LittleEndian(handin[ack].AsSpan(20))==questExp&&
            ParentDone(handed)&&handed.Id==owner.Id&&handed.AccountId==owner.AccountId&&live.Phase=="Town"&&
            JsonNode.DeepEquals(handedState["dungeon_reward_receipts"],retained)&&
            handedState["story_clear_entry"]!.GetValue<long>()==entry.UtcTicks&&
            NoPending(handedState,CharStore.StoryCards)&&NoPending(handedState,"pending_story_card_mail")&&
            CharStore.GetExp(handed)==CharStore.GetExp(home)+questExp&&
            (long)CharStore.GetGold(handed)==(long)CharStore.GetGold(home)+reward.Gold&&
            CharStore.GetFatigue(handed)==CharStore.GetFatigue(home)&&CharStore.GetCera(handed)==CharStore.GetCera(home)&&
            BagEq(rewardBag,handed)&&handedPhysical.Revision==homePhysical.Revision+1&&
            handedPhysical.Globals==homePhysical.Globals&&handedPhysical.Accounts.SequenceEqual(homePhysical.Accounts)&&
            handedPhysical.Documents.SequenceEqual(homePhysical.Documents));
        var duplicate=await step("toby-parent-handin-repeat",34,questRequest(34,3146),true);
        Need(Same(handedPhysical,capture())&&duplicate.Any(f=>Ack(f,34,false))&&
            !duplicate.Any(f=>Ack(f,34)||Notice(f,37)||Notice(f,14)));

        // A real normal source threshold, not a guessed level from a curve.
        bool next=handed.Level>=5&&QuestCatalog.CharacterEligible(handed,3147)&&
            QuestCatalog.RequirementsMet(handed,3147)&&QuestCatalog.CanAccept(handed,3147,game.Activities)&&
            QuestCatalog.Available(handed,game.Activities).Contains(3147u);
        if(!next)return new Summary(1,1,1,2,0,0,false,true,clearExp,questExp,reward.Gold,rewardRows);
        phase("toby-parent-source-reselect");
        var list=await step("toby-parent-reselect-list",7,[],false);
        Need(list.Any(f=>f[0]==1&&Op(f)==7)&&current(capture())==null);
        var selected=await step("toby-parent-reselect-role",4,[0,0],false);
        var selectedPhysical=capture();
        var selectedRole=role(selectedPhysical)??throw new InvalidOperationException();
        live=current(selectedPhysical)??throw new InvalidOperationException();
        Need(Ack(selected,4)&&live.Selected?.Id==owner.Id&&live.Account==owner.AccountId&&live.Phase=="Town"&&
            ParentDone(selectedRole)&&BagEq(rewardBag,selectedRole)&&CharStore.GetExp(selectedRole)==CharStore.GetExp(handed)&&
            CharStore.GetGold(selectedRole)==CharStore.GetGold(handed)&&CharStore.GetCera(selectedRole)==CharStore.GetCera(handed)&&
            CharStore.GetFatigue(selectedRole)==CharStore.GetFatigue(handed)&&QuestCatalog.CanAccept(selectedRole,3147,game.Activities)&&
            JsonNode.DeepEquals(JsonNode.Parse(selectedRole.StateJson)?["dungeon_reward_receipts"],retained));
        phase("toby-parent-source-next-accept");
        var accepted=await step("toby-parent-accept-3147",31,questRequest(31,3147),false);
        var finalPhysical=capture();
        var final=role(finalPhysical)??throw new InvalidOperationException();
        live=current(finalPhysical)??throw new InvalidOperationException();
        Need(Ack(accepted,31)&&CharStore.GetAcceptedQuests(final).SequenceEqual(new uint[]{3147})&&
            CharStore.GetCompletedQuests(final).SequenceEqual(new uint[]{3145,4873,3157,3054,3146})&&
            live.Selected?.Id==owner.Id&&live.Account==owner.AccountId&&live.Phase=="Town"&&
            CharStore.GetExp(final)==CharStore.GetExp(selectedRole)&&CharStore.GetGold(final)==CharStore.GetGold(selectedRole)&&
            CharStore.GetCera(final)==CharStore.GetCera(selectedRole)&&CharStore.GetFatigue(final)==CharStore.GetFatigue(selectedRole)&&BagEq(rewardBag,final)&&
            finalPhysical.Revision==selectedPhysical.Revision+1&&finalPhysical.Globals==selectedPhysical.Globals&&
            finalPhysical.Accounts.SequenceEqual(selectedPhysical.Accounts)&&finalPhysical.Documents.SequenceEqual(selectedPhysical.Documents)&&
            JsonNode.DeepEquals(JsonNode.Parse(final.StateJson)?["dungeon_reward_receipts"],retained));
        var sameAccept=await step("toby-parent-accept-repeat",31,questRequest(31,3147),true);
        Need(Ack(sameAccept,31)&&Same(finalPhysical,capture()));
        return new Summary(1,1,1,3,1,1,true,true,clearExp,questExp,reward.Gold,rewardRows);
    }
    private static bool NoticeAny(byte[][] frames,ushort opcode)=>frames.Any(f=>Notice(f,opcode));
}
