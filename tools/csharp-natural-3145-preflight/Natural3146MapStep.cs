using System.Buffers.Binary;
using System.Text.Json.Nodes;
using FreshRoot;

// Next actual normal child-map step, only after the separate genuine same-run
// Toby source-semantic action and next normal room load both passed.
internal static class Natural3146MapStep
{
    internal sealed record Summary(int Rooms, int Enemies, int MapStep, int Clear,
        int Duplicate, bool NoParentComplete, bool NoSettlementPublish,
        int FinalLevel, ulong FinalExp, int FinalFatigue,
        bool[] WearChangedByEnemy, string[][] GlobalKeysChangedByEnemy);
    private static void Need(bool ok)
    {
        if (!ok) throw new InvalidOperationException("fixed source ordinary 3146 progression");
    }
    private static ushort Op(byte[] f) => BinaryPrimitives.ReadUInt16LittleEndian(f.AsSpan(1));
    private static bool Notice(byte[] f, ushort op) => f.Length > 16 && f[0] == 0 && Op(f) == op;
    private static bool Ack(byte[] f, ushort op) => f.Length > 16 && f[0] == 1 && Op(f) == op && f[16] == 1;
    private static bool Same(Physical a, Physical b) =>
        a.Revision == b.Revision && a.Globals == b.Globals &&
        a.Accounts.SequenceEqual(b.Accounts) && a.Characters.SequenceEqual(b.Characters) &&
        a.Documents.SequenceEqual(b.Documents);

    // The actor set comes from the actual current source room response,
    // independently checked against the fixed public source placements.
    // No scene-object or friendly actor is treated as an ordinary kill.
    private static (ushort,uint,byte,byte,byte,byte)[] Actors(byte[][] frames,uint map)
    {
        var candidates=frames.Where(f=>Notice(f,29)).ToArray();
        Need(candidates.Length==1);
        var f=candidates[0];
        Need(f[15]==0 && f.Length>=39);
        var body=f.AsSpan(16);
        Need(body[13]==1 && BinaryPrimitives.ReadUInt32LittleEndian(body[14..18])==map &&
            body.Length==23+22*body[18]);
        var expected=Packets.BaseRoomMonsters(map).Where(a=>a.Item5!=1&&
            !Packets.IsExtendedFriend(map,a.Item1)&&a.Item4 is 0 or 3).ToArray();
        Need(expected.Length==body[18] && expected.Length==Packets.RoomMonsterCount(map));
        for(int i=0;i<expected.Length;i++)
        {
            var row=body.Slice(19+22*i,22);
            Need(BinaryPrimitives.ReadUInt16LittleEndian(row[6..8])==expected[i].Item1 &&
                BinaryPrimitives.ReadUInt32LittleEndian(row[8..12])==expected[i].Item2 &&
                row[12]==expected[i].Item3 && row[13]==expected[i].Item4);
        }
        return expected;
    }

    internal static async Task<Summary> ContinueAsync(
        GameServer game, Func<Physical> capture, Func<Physical,CharRow?> role,
        Func<Physical,GameSession?> current,
        Func<string,ushort,byte[],bool,Task<byte[][]>> step,
        Func<int,int,byte[]> ordinaryRoomMove,
        Func<CharRow,CharRow,bool,int> naturalWear, Func<CharRow,string> assets,
        byte[][] firstActualRoomFrames, Action<string> phase)
    {
        phase("toby-combat-source-prior");
        var prior=capture();
        var owner=role(prior)??throw new InvalidOperationException();
        var live=current(prior)??throw new InvalidOperationException();
        var layout=SirocoQuestChain.ForQuest(3146)??throw new InvalidOperationException();
        var rooms=layout.Rooms.ToArray();
        var visit=live.DungeonEnteredAt;
        Need(prior.Accounts.Length==1&&prior.Characters.Length==1&&owner.Job==9&&
            CharStore.IsTutorialFinished(owner)&&CharStore.GetAcceptedQuests(owner).SequenceEqual(new uint[]{3146,3054})&&
            CharStore.GetCompletedQuests(owner).SequenceEqual(new uint[]{3145,4873,3157})&&
            live.Selected?.Id==owner.Id&&live.Account==owner.AccountId&&
            live.Phase=="Dungeon"&&live.DungeonId==layout.Dungeon&&live.ActiveDungeonRoute?.Quest==3146&&
            rooms.Length==6&&live.MapId==rooms[1].Id&&visit!=default&&
            live.PendingRoom==null&&live.LoadedRooms.Values.Contains(live.MapId)&&
            live.DestroyedQuestObjects.GetValueOrDefault((layout.First,13099u))==1&&
            live.Kills==0&&!live.GroundDrops.Any()&&!live.SettlementStarted&&!live.SettlementPublished&&
            !game.Activities.Read().MasterEnabled);
        int paidFatigue=CharStore.GetFatigue(owner),kills=0,clear=0,stepDone=0,repeats=0;
        int[] sourceCounts=[6,7,6,6,9];
        var wearChanges=new List<bool>();
        var globalKeys=new List<string[]>();
        byte[][] roomFrames=firstActualRoomFrames;
        for(int index=1;index<rooms.Length;index++)
        {
            var room=rooms[index];
            live=current(capture())??throw new InvalidOperationException();
            Need(live.MapId==room.Id&&live.Phase=="Dungeon"&&live.DungeonEnteredAt==visit&&
                live.Selected?.Id==owner.Id&&live.Account==owner.AccountId&&
                live.PendingRoom==null&&live.LoadedRooms.Values.Contains(room.Id)&&
                !live.PlayerDead&&!live.SettlementStarted&&!live.SettlementPublished);
            var enemies=Actors(roomFrames,room.Id);
            Need(enemies.Length==sourceCounts[index-1]);
            for(int n=0;n<enemies.Length;n++)
            {
                var actor=enemies[n];
                bool last=index==rooms.Length-1&&n==enemies.Length-1;
                phase("toby-combat-source-current");
                var before=capture();
                var old=role(before)??throw new InvalidOperationException();
                live=current(before)??throw new InvalidOperationException();
                Need(old.Id==owner.Id&&old.AccountId==owner.AccountId&&
                    live.MapId==room.Id&&live.Phase=="Dungeon"&&live.DungeonEnteredAt==visit&&
                    live.KilledByMap.GetValueOrDefault(room.Id)?.Contains(actor.Item1)!=true&&
                    CharStore.GetAcceptedQuests(old).SequenceEqual(new uint[]{3146,3054})&&
                    CharStore.GetCompletedQuests(old).SequenceEqual(new uint[]{3145,4873,3157}));
                var drops=live.GroundDrops.ToDictionary(p=>p.Key,p=>p.Value);
                uint xp=checked(Packets.MonsterKillExp(actor.Item3,old.Level,1.0,live.DungeonDifficulty)*2);
                byte[] death=new byte[38];
                BinaryPrimitives.WriteUInt32LittleEndian(death,actor.Item1);
                var frames=await step("toby-combat-kill-"+kills,39,death,false);
                var after=capture();
                var next=role(after)??throw new InvalidOperationException();
                live=current(after)??throw new InvalidOperationException();
                wearChanges.Add(naturalWear(old,next,n==0)>0);
                var beforeGlobal=JsonNode.Parse(before.Globals)!.AsObject();
                var afterGlobal=JsonNode.Parse(after.Globals)!.AsObject();
                globalKeys.Add(beforeGlobal.Select(p=>p.Key).Concat(afterGlobal.Select(p=>p.Key))
                    .Distinct(StringComparer.Ordinal).Order(StringComparer.Ordinal)
                    .Where(key=>beforeGlobal.ContainsKey(key)!=afterGlobal.ContainsKey(key)||
                        !JsonNode.DeepEquals(beforeGlobal[key],afterGlobal[key])).ToArray());
                kills++;
                Need(next.Id==owner.Id&&next.AccountId==owner.AccountId&&after.Accounts.SequenceEqual(before.Accounts)&&
                    after.Documents.SequenceEqual(before.Documents)&&after.Revision>before.Revision&&
                    NoticeAny(frames,38)&&NoticeAny(frames,37)&&
                    live.KilledByMap.GetValueOrDefault(room.Id)?.Contains(actor.Item1)==true&&
                    live.Kills==kills&&live.DungeonEnteredAt==visit&&live.MapId==room.Id&&
                    CharStore.GetExp(next)==CharStore.GetExp(old)+xp&&CharStore.GetFatigue(next)==paidFatigue&&
                    CharStore.GetGold(next)==CharStore.GetGold(old)&&CharStore.GetCera(next)==CharStore.GetCera(old)&&
                    assets(next)==assets(old)&&drops.All(p=>live.GroundDrops.TryGetValue(p.Key,out var value)&&value==p.Value)&&
                    live.GroundDrops.Where(p=>!drops.ContainsKey(p.Key)).All(p=>p.Value.Count>0&&p.Value.Item>=0&&p.Value.Map==room.Id));
                int clearAt=Array.FindIndex(frames,f=>Notice(f,31));
                clear+=frames.Count(f=>Notice(f,31));
                if(last)
                {
                    int completedAt=Array.FindIndex(frames,f=>Notice(f,342));
                    int availableAt=Array.FindIndex(frames,f=>Notice(f,21));
                    int activeAt=Array.FindIndex(frames,f=>Notice(f,561));
                    Need(after.Revision>=before.Revision+2&&completedAt>=0&&availableAt>completedAt&&activeAt>availableAt&&clearAt>activeAt&&
                        CharStore.GetAcceptedQuests(next).SequenceEqual(new uint[]{3146})&&
                        CharStore.GetCompletedQuests(next).SequenceEqual(new uint[]{3145,4873,3157,3054})&&
                        EpicQuests.QuestClearReady(next,3146)&&CharStore.QuestRemaining(next,3146)==0&&
                        live.SettlementStarted&&!live.SettlementPublished);
                    stepDone++;
                }
                else
                {
                    Need(clearAt<0&&!NoticeAny(frames,342)&&!EpicQuests.QuestClearReady(next,3146)&&
                        CharStore.GetAcceptedQuests(next).SequenceEqual(new uint[]{3146,3054})&&
                        CharStore.GetCompletedQuests(next).SequenceEqual(new uint[]{3145,4873,3157})&&
                        !live.SettlementStarted&&!live.SettlementPublished);
                }
                if(kills==1||last)
                {
                    var saved=live.GroundDrops.ToDictionary(p=>p.Key,p=>p.Value);
                    var repeated=await step("toby-combat-repeat-"+kills,39,death,true);
                    var repeatedPhysical=capture();
                    live=current(repeatedPhysical)??throw new InvalidOperationException();
                    Need(Same(after,repeatedPhysical)&&!NoticeAny(repeated,31)&&!NoticeAny(repeated,342)&&
                        live.Kills==kills&&live.GroundDrops.Count==saved.Count&&
                        saved.All(p=>live.GroundDrops.TryGetValue(p.Key,out var value)&&value==p.Value));
                    repeats++;
                }
            }
            if(index+1<rooms.Length)
            {
                var target=rooms[index+1];
                var before=capture();
                live=current(before)??throw new InvalidOperationException();
                Need(StoryRouteDoors.CanMove(live,layout,target)&&
                    !CharStore.GetDurability(role(before)??throw new InvalidOperationException()).ContainsValue(0));
                roomFrames=await step("toby-combat-door-"+index,45,ordinaryRoomMove(target.X,target.Y),true);
                var moved=capture();
                live=current(moved)??throw new InvalidOperationException();
                Need(Same(before,moved)&&roomFrames.Any(f=>Ack(f,45))&&NoticeAny(roomFrames,29)&&
                    live.MapId==target.Id&&live.Phase=="DungeonSelect"&&live.DungeonEnteredAt==visit);
                var loaded=await step("toby-combat-load-"+(index+1),37,[],true);
                var after=capture();
                live=current(after)??throw new InvalidOperationException();
                Need(Same(moved,after)&&loaded.Any(f=>Ack(f,37))&&NoticeAny(loaded,30)&&
                    live.MapId==target.Id&&live.Phase=="Dungeon"&&live.DungeonEnteredAt==visit);
            }
        }
        phase("toby-combat-source-child-complete");
        var final=role(capture())??throw new InvalidOperationException();
        live=current(capture())??throw new InvalidOperationException();
        Need(kills==34&&clear==1&&stepDone==1&&repeats==2&&live.SettlementStarted&&!live.SettlementPublished&&
            CharStore.GetAcceptedQuests(final).SequenceEqual(new uint[]{3146})&&
            CharStore.GetCompletedQuests(final).SequenceEqual(new uint[]{3145,4873,3157,3054})&&
            !CharStore.GetCompletedQuests(final).Contains(3146u)&&final.Id==owner.Id&&final.AccountId==owner.AccountId);
        return new Summary(5,kills,stepDone,clear,repeats,true,true,final.Level,CharStore.GetExp(final),paidFatigue,
            wearChanges.ToArray(),globalKeys.ToArray());
    }
    private static bool NoticeAny(byte[][] frames,ushort opcode)=>frames.Any(f=>Notice(f,opcode));
}
