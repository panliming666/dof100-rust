// Controlled initial-history fixture only. All current 3149 owner, entry,
// actors, ground, target-ready state, receipts and rewards are produced by
// the original ordinary source host through its existing isolated driver.
using System.Buffers.Binary;
using System.Reflection;
using System.Text.Json;
using System.Text.Json.Nodes;
using FreshRoot;

internal static class Controlled3149Story
{
    const uint QuestId = 3149;
    const uint Dungeon = 7;
    const int InitialLevel = 11;
    static void Require(bool yes)
    {
        if (!yes) throw new InvalidDataException("Controlled 3149 observation failed");
    }

    static ushort Opcode(byte[] frame) => BinaryPrimitives.ReadUInt16LittleEndian(frame.AsSpan(1));
    static bool Notice(byte[][] frames, ushort op) => frames.Any(f => f[0] == 0 && Opcode(f) == op);
    static bool Reply(byte[][] frames, ushort op, bool ok = true) =>
        frames.Any(f => f[0] == 1 && Opcode(f) == op && f.Length > 16 && f[16] == (ok ? 1 : 0));

    static Dictionary<long,long> Bag(CharRow row) =>
        CharStore.GetInventory(row).GroupBy(x => x.ItemId)
            .ToDictionary(g => g.Key, g => g.Sum(x => (long)x.Count));

    static void Add(Dictionary<long,long> expected, long item, long count) =>
        expected[item] = checked(expected.GetValueOrDefault(item) + count);

    static bool SameBag(Dictionary<long,long> expected, CharRow actual)
    {
        var bag = Bag(actual);
        return expected.Count == bag.Count && expected.All(p => bag.GetValueOrDefault(p.Key) == p.Value);
    }

    static bool Ready(CharRow row) =>
        CharStore.GetAcceptedQuests(row).SequenceEqual(new[] { QuestId })
        && !CharStore.GetCompletedQuests(row).Contains(QuestId)
        && CharStore.WisdomReady(row, QuestId) && CharStore.QuestRemaining(row, QuestId) == 0;

    // Invoked only in the explicit isolated mode of Program.cs after the
    // real fresh-role creation, before selection. These are controlled prior
    // history fields, not a claim of naturally playing the earlier chapters.
    static void SeedPriorArchive(
        CharStore store, CharRow born, Func<Physical> capture, Func<Physical,CharRow?> role,
        Func<Physical,GameSession?> current, Action<string> phase)
    {
        phase("controlled-prior-initial");
        var physical = capture();
        Require(physical.Accounts.Length == 1 && physical.Characters.Length == 1
            && current(physical) == null && role(physical) == born
            && born.Level == 1 && born.Job == 9 && !CharStore.IsTutorialFinished(born));
        phase("controlled-prior-runtime-row");
        // The physical readback deliberately drops the source's transient
        // FixedMaterialRevision. Obtain its actual runtime row instead of
        // constructing or modifying that revision.
        var currentBorn = store.FindCharacter(born.Id);
        Require(currentBorn != null && currentBorn.Id == born.Id
            && currentBorn.AccountId == born.AccountId
            && JsonSerializer.Serialize(currentBorn) == JsonSerializer.Serialize(born));
        phase("controlled-prior-level");
        var level = typeof(CharStore).GetMethod("WithExpAndLevel", BindingFlags.Static | BindingFlags.NonPublic,
            null, [typeof(string), typeof(ulong), typeof(int)], null)!;
        var leveled = (string)level.Invoke(null,
            [currentBorn!.StateJson, CharStore.TotalExpForLevel(InitialLevel), InitialLevel])!;
        var state = JsonNode.Parse(leveled)!.AsObject();
        state["tutorial_finished"] = true;
        state["accepted_quests"] = new JsonArray();
        state["completed_quests"] = new JsonArray(3145, 4873, 3157, 3054, 3146, 3147, 3148, 4875);
        state["wisdom_map_ready"] = new JsonObject();
        state["npc_quest_ready"] = new JsonObject();
        state["story_clear_entry"] = 40;
        state["dungeon_reward_receipts"] = new JsonObject {
            ["card:10"] = true, ["card:20"] = true, ["pickup:20:7"] = true,
            ["card:30"] = true, ["pickup:30:8"] = true,
            ["card:40"] = true, ["pickup:40:9"] = true,
        };
        // The existing source physical transactional method, on the newly
        // created test role in the verified empty isolated database only.
        var commit = typeof(CharStore).GetMethod("CommitCharacterState",
            BindingFlags.Instance | BindingFlags.NonPublic, null,
            [typeof(CharRow), typeof(string), typeof(int)], null)!;
        phase("controlled-prior-save");
        var seeded = (CharRow?)commit.Invoke(store, [currentBorn, state.ToJsonString(), InitialLevel]);
        phase("controlled-prior-readback-result");
        Require(seeded != null);
        var saved = seeded!;
        var stored = capture();
        phase("controlled-prior-readback-row-projection");
        Require(JsonSerializer.Serialize(role(stored)) == JsonSerializer.Serialize(saved));
        phase("controlled-prior-readback-revision");
        Require(stored.Revision == physical.Revision + 1);
        phase("controlled-prior-readback-account");
        Require(stored.Accounts.SequenceEqual(physical.Accounts));
        phase("controlled-prior-readback-globals");
        // Source CommitMySqlWorld reserializes its typed FileDb. Compare all
        // complete persisted JSON values, not incidental object member order
        // or string formatting. A genuine change still fails; only a finite
        // known source field category is exposed for diagnosis.
        var priorGlobals = JsonNode.Parse(physical.Globals)!.AsObject();
        var expectedGlobals = priorGlobals.DeepClone().AsObject();
        var savedGlobals = JsonNode.Parse(stored.Globals)!.AsObject();
        // Source CharStore.PrepareAccountCera(baseline) establishes a missing
        // account wallet from *existing* character mirrors. Creating the
        // first zero-Cera character earlier didn't produce a delta, so the
        // next original CommitMySqlWorld's PrepareMissingAccountCera copies
        // that newly canonical zero balance. Exactly one real isolated
        // account/role is already proven above; there is no currency grant.
        phase("controlled-prior-globals-cera-normalization");
        Require(CharStore.GetCera(born) == 0 && CharStore.GetCera(saved) == 0
            && expectedGlobals["AccountCera"] is JsonObject);
        var expectedCera = expectedGlobals["AccountCera"]!.AsObject();
        Require(expectedCera.All(pair => pair.Key == born.AccountId
            && pair.Value?.GetValue<int>() == 0));
        if (!expectedCera.ContainsKey(born.AccountId))
            expectedCera[born.AccountId] = CharStore.GetCera(born);
        phase("controlled-prior-readback-globals");
        if (!JsonNode.DeepEquals(expectedGlobals, savedGlobals))
        {
            foreach (string field in new [] {
                "AccountCera", "AccountFixedMaterials", "AccountFixedMaterialBlocks",
                "AdventureAccounts", "AdventureGroups", "AccountTutorialFlags",
                "PremiumExpirations", "SocialAccounts", "NextCharId"
            })
            {
                if (expectedGlobals.ContainsKey(field) != savedGlobals.ContainsKey(field)
                    || !JsonNode.DeepEquals(expectedGlobals[field], savedGlobals[field]))
                {
                    phase(field switch {
                        "AccountCera" => "controlled-prior-globals-cera",
                        "AccountFixedMaterials" => "controlled-prior-globals-fixed",
                        "AccountFixedMaterialBlocks" => "controlled-prior-globals-fixed-blocks",
                        "AdventureAccounts" => "controlled-prior-globals-adventure",
                        "AdventureGroups" => "controlled-prior-globals-adventure-name",
                        "AccountTutorialFlags" => "controlled-prior-globals-tutorial",
                        "PremiumExpirations" => "controlled-prior-globals-premium",
                        "SocialAccounts" => "controlled-prior-globals-social",
                        "NextCharId" => "controlled-prior-globals-next-role",
                        _ => "controlled-prior-globals-other"
                    });
                    Require(false);
                }
            }
            phase("controlled-prior-globals-other");
            Require(false);
        }
        phase("controlled-prior-readback-documents");
        Require(stored.Documents.SequenceEqual(physical.Documents));
        phase("controlled-prior-readback-level-exp");
        Require(saved.Level == InitialLevel && CharStore.GetExp(saved) == CharStore.TotalExpForLevel(InitialLevel));
        phase("controlled-prior-readback-fatigue");
        Require(CharStore.GetFatigue(saved) == CharStore.GetFatigue(born));
        phase("controlled-prior-readback-gold");
        Require(CharStore.GetGold(saved) == CharStore.GetGold(born));
        phase("controlled-prior-readback-cera");
        Require(CharStore.GetCera(saved) == CharStore.GetCera(born));
        phase("controlled-prior-readback-inventory");
        Require(SameBag(Bag(born), saved));
        phase("controlled-prior-observe");
        _ = new Controlled3149Observation(saved);
    }

    internal static async Task<object> RunAsync(
        CharStore store, GameServer game, CharRow born, Func<Physical> capture, Func<Physical,CharRow?> role,
        Func<Physical,GameSession?> current, Func<string,ushort,byte[],bool,Task<byte[][]>> step,
        Func<ushort,uint,byte[]> quest, Func<byte,byte[]> area, Func<int,int,byte[]> move,
        Action<string> phase, string sourceCommit, string rustCommit, bool observeNext3150 = false,
        bool captureNext3150Directory = false, bool observeNext3150Cleanup = false,
        bool observeNext3150FirstReturn = false, bool observeNext3150Adjacent = false, bool observeNext3150OneEvent = false, bool observeNext3150Effects = false, bool observeNext3150WholeCell = false, bool observeNext3150MiddleCells = false, bool observeNext3150Terminal = false, bool observeNext3150Settlement = false, bool observeNext3150ReadyRecovery = false, bool observeNext3150PendingRecovery = false, bool observeNext3151Accept = false, bool observeNext3151Entry = false, bool observeNext3151Adjacent = false)
    {
        phase("controlled-prior-archive");
        SeedPriorArchive(store, born, capture, role, current, phase);
        CharRow Row() => role(capture()) ?? throw new InvalidDataException();
        GameSession Live() => current(capture()) ?? throw new InvalidDataException();

        phase("controlled-select");
        Require(Reply(await step("controlled-select", 4, [0,0], false), 4));
        var initial = Row();
        var observed = new Controlled3149Observation(initial);
        Require(Live().Phase == "Town" && QuestCatalog.CharacterEligible(initial, QuestId)
            && QuestCatalog.RequirementsMet(initial, QuestId)
            && QuestCatalog.Available(initial, game.Activities).Contains(QuestId));
        var beforeAccept = capture();
        phase("controlled-accept");
        Require(Reply(await step("controlled-accept",31,quest(31,QuestId),false),31));
        Require(capture().Revision == beforeAccept.Revision + 1);
        observed.AfterActualAccept(Row());
        phase("controlled-repeat-accept");
        Require(Reply(await step("controlled-repeat-accept",31,quest(31,QuestId),true),31));
        observed.AfterRejectedOrDuplicate(Row());
        phase("controlled-early-handover-reject");
        Require(Reply(await step("controlled-early-handover-reject",34,quest(34,QuestId),true),34,false));
        observed.AfterRejectedOrDuplicate(Row());

        phase("controlled-accepted-reselect-list");
        Require((await step("controlled-accepted-reselect-list",7,[],false)).Any(f=>f[0]==1&&Opcode(f)==7));
        Require(current(capture()) == null);
        phase("controlled-accepted-reselect-role");
        Require(Reply(await step("controlled-accepted-reselect-role",4,[0,0],false),4));
        observed.AfterRejectedOrDuplicate(Row());
        Require(CharStore.GetAcceptedQuests(Row()).SequenceEqual(new[]{QuestId}) && !Ready(Row()));
        phase("controlled-wrong-gate");
        Require(Notice(await step("controlled-wrong-gate",36,area(0),false),23));
        var selection = new byte[25];
        BitConverter.GetBytes(Dungeon).CopyTo(selection,0);
        phase("controlled-wrong-gate-reject");
        Require(Reply(await step("controlled-wrong-gate-reject",16,selection,true),16,false));
        phase("controlled-original-gate");
        Require(Notice(await step("controlled-original-gate",36,area(2),false),23));
        phase("controlled-selector");
        Require(Reply(await step("controlled-selector",15,[],false),15));
        var priorEntry = Row();
        var beforeEntry = capture();
        phase("controlled-entry");
        var actualEntry = await step("controlled-entry",16,selection,false);
        var live = Live();
        var layout = SirocoQuestChain.ForQuest(QuestId)!;
        Require(Reply(actualEntry,16) && Notice(actualEntry,29) && live.Phase=="DungeonSelect"
            && live.DungeonId==Dungeon && live.ActiveDungeonRoute?.Quest==QuestId
            && layout.Target==layout.Boss && layout.Rooms.Length==6 && live.MapId==layout.First
            && capture().Revision==beforeEntry.Revision+1
            && CharStore.GetFatigue(Row())==CharStore.GetFatigue(priorEntry)-1
            && CharStore.GetExp(Row())==CharStore.GetExp(priorEntry) && SameBag(Bag(priorEntry),Row()));
        long ticks = live.DungeonEnteredAt.UtcTicks;
        observed.AfterActualEntry(Row(),ticks);
        int paidFatigue=CharStore.GetFatigue(Row()), kills=0, pickups=0, duplicatePickups=0, drops=0;
        int readyCount=0, clearCount=0;
        bool goldPicked=false, itemPicked=false;
        var rooms=layout.Rooms.ToArray();
        // The original source graph branches. Plan only over its fixed
        // reciprocal surface links, withholding the actual end room until
        // every other original room is visited. Actual movement is checked
        // again against the real current source session.
        var doors=(System.Collections.IDictionary)typeof(StoryRouteDoors).GetField("Doors",BindingFlags.Static|BindingFlags.NonPublic)!.GetValue(null)!;
        var grid=(string[])doors[(QuestId,Dungeon)]!;
        int Mask(SirocoQuestChain.Room r)=>grid[r.Y][r.X]-'A';
        bool Linked(SirocoQuestChain.Room here,SirocoQuestChain.Room next){
            int outgoing=(next.X-here.X,next.Y-here.Y) switch {(1,0)=>1,(0,-1)=>2,(-1,0)=>4,(0,1)=>8,_=>0};
            int incoming=(outgoing>>2)|((outgoing&3)<<2);
            return outgoing!=0&&(Mask(here)&outgoing)!=0&&(Mask(next)&incoming)!=0;
        }
        Require(grid.SequenceEqual(new[]{"JFFM","CAAC"})&&rooms.Length==6&&rooms.All(r=>!r.Layer));
        var graphVisited=new HashSet<uint>();
        var walk=new List<SirocoQuestChain.Room>();
        void Traverse(SirocoQuestChain.Room here){
            Require(graphVisited.Add(here.Id));
            walk.Add(here);
            foreach(var next in rooms.Where(r=>r.Id!=layout.Target&&Linked(here,r))){
                if(graphVisited.Contains(next.Id))continue;
                Traverse(next);
                walk.Add(here);
            }
        }
        Traverse(rooms.Single(r=>r.Id==layout.First));
        Require(graphVisited.Count==5&&!graphVisited.Contains(layout.Target));
        // Find the actual target via only source-normal reciprocal edges.
        var targetRoom=rooms.Single(r=>r.Id==layout.Target);
        var frontier=new Queue<SirocoQuestChain.Room[]>();frontier.Enqueue([walk[^1]]);
        var pathSeen=new HashSet<uint>{walk[^1].Id};SirocoQuestChain.Room[]? finalPath=null;
        while(frontier.Count>0){
            var path=frontier.Dequeue();
            if(path[^1].Id==targetRoom.Id){finalPath=path;break;}
            foreach(var next in rooms.Where(r=>Linked(path[^1],r)&&pathSeen.Add(r.Id)))
                frontier.Enqueue(path.Append(next).ToArray());
        }
        Require(finalPath!=null);
        walk.AddRange(finalPath!.Skip(1));
        var visited=new HashSet<uint>();
        int revisits=0;
        for(int index=0;index<walk.Count;index++){
            var room=walk[index];
            bool firstVisit=visited.Add(room.Id);
            if(!firstVisit)revisits++;
            Require(live.Phase=="DungeonSelect"&&live.MapId==room.Id&&live.DungeonEnteredAt.UtcTicks==ticks);
            phase("controlled-load-"+index);
            var loaded=await step("controlled-load-"+index,37,[],false);
            Require(Reply(loaded,37)&&Notice(loaded,30)&&live.Phase=="Dungeon");
            var originalActors=Packets.BaseRoomMonsters(room.Id).ToArray();
            var enemies=originalActors.Where(a=>a.Item5!=1&&!Packets.IsExtendedFriend(room.Id,a.Item1)).ToArray();
            if(room.Id==layout.Target)
                Require(originalActors.Length==2&&enemies.Length==1
                    &&originalActors.Count(a=>Packets.IsExtendedFriend(room.Id,a.Item1))==1);
            else Require(originalActors.Length==enemies.Length);
            Require(enemies.Length==Packets.RoomMonsterCount(room.Id)&&
                (room.Id==layout.First ? enemies.Length==3 : enemies.Length>0));
            if(!firstVisit){
                Require(!Notice(loaded,31)&&!Ready(Row())&&CharStore.GetFatigue(Row())==paidFatigue);
                if(!firstVisit)Require(enemies.All(a=>live.KilledByMap.GetValueOrDefault(room.Id)?.Contains(a.Item1)==true));
            }
            for(int n=0;firstVisit&&n<enemies.Length;n++){
                var actor=enemies[n];
                bool last=room.Id==layout.Target && n==enemies.Length-1;
                Require(live.MapId==room.Id&&live.Phase=="Dungeon"
                    && live.KilledByMap.GetValueOrDefault(room.Id)?.Contains(actor.Item1)!=true);
                var before=Row();
                var priorDrops=live.GroundDrops.Keys.ToHashSet();
                uint xp=checked(Packets.MonsterKillExp(actor.Item3,before.Level,1.0,live.DungeonDifficulty)*2);
                // The established ordinary driver reports the real current
                // source-visible enemy; no actor or ground is fabricated.
                byte[] death=new byte[38];BitConverter.GetBytes((uint)actor.Item1).CopyTo(death,0);
                phase("controlled-fight-"+kills);
                var hit=await step("controlled-fight-"+kills,39,death,false);
                kills++;
                var after=Row();
                Require(Notice(hit,38)&&Notice(hit,37)&&live.KilledByMap.GetValueOrDefault(room.Id)?.Contains(actor.Item1)==true
                    && CharStore.GetExp(after)==CharStore.GetExp(before)+xp
                    && CharStore.GetFatigue(after)==paidFatigue&&CharStore.GetGold(after)==CharStore.GetGold(before)
                    && CharStore.GetCera(after)==CharStore.GetCera(before)&&SameBag(Bag(before),after));
                var spawned=live.GroundDrops.Where(p=>!priorDrops.Contains(p.Key)).ToArray();
                drops+=spawned.Length;
                Require(spawned.All(p=>p.Value.Map==room.Id&&p.Value.Count>0&&p.Value.Item>=0));
                int clearAt=Array.FindIndex(hit,f=>f[0]==0&&Opcode(f)==31);
                int readyAt=Array.FindIndex(hit,f=>f[0]==0&&Opcode(f)==561);
                clearCount+=hit.Count(f=>f[0]==0&&Opcode(f)==31);
                if(last){
                    Require(Ready(after)&&readyAt>=0&&clearAt>readyAt&&live.SettlementStarted&&!live.SettlementPublished);
                    readyCount++;
                }else Require(clearAt<0&&!CharStore.WisdomReady(after,QuestId));
                if(kills==1||last){
                    phase("controlled-repeat-kill-"+kills);
                    var repeat=await step("controlled-repeat-kill-"+kills,39,death,true);
                    Require(!Notice(repeat,31)&&live.Kills==kills);
                    observed.AfterRejectedOrDuplicate(Row());
                }
                foreach(var drop in spawned){
                    bool gold=drop.Value.Item==0;
                    if(gold?goldPicked:itemPicked)continue;
                    Require(live.MapId==drop.Value.Map
                        && live.GroundDrops.TryGetValue(drop.Key,out var originalGround)&&!originalGround.Picked);
                    var prior=Row();var beforePickup=capture();
                    phase("controlled-pick-"+pickups);
                    var result=await step("controlled-pick-"+pickups,43,BitConverter.GetBytes(drop.Key),false);
                    var picked=Row();var expectedBag=Bag(prior);
                    if(!gold)Add(expectedBag,drop.Value.Item,drop.Value.Count);
                    Require(capture().Revision==beforePickup.Revision+1&&Reply(result,43)
                        && live.GroundDrops.TryGetValue(drop.Key,out var pickedGround)&&pickedGround.Picked
                        && SameBag(expectedBag,picked)
                        && CharStore.GetGold(picked)==CharStore.GetGold(prior)+(gold?drop.Value.Count:0)
                        && CharStore.GetExp(picked)==CharStore.GetExp(prior)&&CharStore.GetFatigue(picked)==paidFatigue);
                    observed.AfterActualPickup(picked);
                    pickups++;
                    if(gold)goldPicked=true;else itemPicked=true;
                    phase("controlled-repeat-pick-"+pickups);
                    await step("controlled-repeat-pick-"+pickups,43,BitConverter.GetBytes(drop.Key),true);
                    observed.AfterRejectedOrDuplicate(Row());duplicatePickups++;
                }
            }
            if(index+1<walk.Count){
                var next=walk[index+1];
                Require(!next.Layer&&Linked(room,next)&&StoryRouteDoors.CanMove(live,layout,next));
                phase("controlled-next-room-"+index);
                var moved=await step("controlled-next-room-"+index,45,move(next.X,next.Y),false);
                Require(Reply(moved,45)&&Notice(moved,29)&&live.MapId==next.Id&&live.Phase=="DungeonSelect"
                    && CharStore.GetFatigue(Row())==paidFatigue);
            }
        }
        phase("controlled-actual-clear");
        var cleared=Row();
        Require(visited.Count==6&&revisits>0&&kills==31&&clearCount==1&&readyCount==1&&live.Kills==kills&&Ready(cleared)
            && pickups>=1&&duplicatePickups==pickups
            && live.SettlementStarted&&!live.SettlementPublished);
        Require(live.Perks==SoloPerks.Legacy&&live.ElfRing==null&&live.AssaultPotionClears==0
            && live.JoannPotion==0&&live.JoannPotionClears==0&&!SummerFruit.HasClearElixir(cleared,DateTimeOffset.UtcNow));
        uint basis=checked(Packets.ClearExpFor(Dungeon,1.0,live.DungeonDifficulty)*3u);
        Require(basis==15036);
        uint clearExp=AdventureRules.ClearReward(basis,live.Adventure.Level);
        clearExp=(uint)Math.Min(uint.MaxValue,(ulong)clearExp*120/100);
        var beforeSettlement=capture();
        phase("controlled-settlement");
        var settlement=await step("controlled-settlement",46,new byte[16],false);
        var settled=Row();var settledState=JsonNode.Parse(settled.StateJson)!.AsObject();
        var card=settledState["pending_story_cards"]![$"card:{ticks}"]!.AsObject();
        uint cardItem=card["item"]!.GetValue<uint>();int cardGold=card["gold"]!.GetValue<int>();
        Require(capture().Revision==beforeSettlement.Revision+1&&live.SettlementPublished
            && Notice(settlement,34)&&Notice(settlement,35)&&Ready(settled)
            && CharStore.GetExp(settled)==CharStore.GetExp(cleared)+clearExp
            && CharStore.GetGold(settled)==CharStore.GetGold(cleared)&&SameBag(Bag(cleared),settled)
            && DungeonRewards.OrdinaryCardItem(cardItem)&&cardGold is >=170 and <=23000);
        observed.AfterActualSettlement(settled);
        phase("controlled-repeat-settlement");
        var repeatedSettlement=await step("controlled-repeat-settlement",46,new byte[16],true);
        Require(!Notice(repeatedSettlement,34)&&!Notice(repeatedSettlement,35));
        observed.AfterRejectedOrDuplicate(Row());
        var originalTown=(live.PreDungeonTown,live.PreDungeonArea,live.PreDungeonX,live.PreDungeonY,live.PreDungeonDir);
        phase("controlled-return");
        var beforeReturn=capture();var returned=await step("controlled-return",42,[],false);var returnedRow=Row();
        var returnedBag=Bag(settled);Add(returnedBag,cardItem,1);
        var home=Live();
        Require(Reply(returned,42)&&home.Phase=="Town"&&Ready(returnedRow)
            && (home.Town,home.Area,home.X,home.Y,home.Dir)==originalTown
            && capture().Revision==beforeReturn.Revision+1
            && CharStore.GetGold(returnedRow)==CharStore.GetGold(settled)+cardGold
            && CharStore.GetExp(returnedRow)==CharStore.GetExp(settled)&&SameBag(returnedBag,returnedRow));
        observed.AfterActualCardAndReturn(returnedRow);
        phase("controlled-ready-reselect-list");
        Require((await step("controlled-ready-reselect-list",7,[],false)).Any(f=>f[0]==1&&Opcode(f)==7));
        Require(current(capture())==null);
        phase("controlled-ready-reselect-role");
        Require(Reply(await step("controlled-ready-reselect-role",4,[0,0],false),4));
        observed.AfterActualReselect(Row());

        var beforeHandIn=Row();var handInPhysical=capture();
        var reward=QuestRewards.Resolve(beforeHandIn,QuestId,0)??throw new InvalidDataException();
        Require(reward.Gold==0&&reward.Items.Count==6&&reward.Items.All(i=>i.Count==1&&QuestRewards.IsEquipment(i.Item)));
        uint ordinaryExp=store.GrowthContractExp(beforeHandIn,reward.Exp,quest:true);
        ulong baseTotal=checked(CharStore.GetExp(beforeHandIn)+ordinaryExp);
        phase("controlled-hand-in");
        var handIn=await step("controlled-hand-in",34,quest(34,QuestId),false);
        var finished=Row();
        int floor=QuestCatalog.NextStoryLevel(finished with { Level=CharStore.LevelForTotalExp(baseTotal) },QuestId);
        ulong expectedExp=floor>0?Math.Max(baseTotal,CharStore.TotalExpForLevel(floor)):baseTotal;
        var handInBag=Bag(beforeHandIn);
        foreach(var item in reward.Items)Add(handInBag,item.Item,item.Count);
        Require(Reply(handIn,34)&&capture().Revision==handInPhysical.Revision+1
            && CharStore.GetExp(finished)==expectedExp&&CharStore.GetGold(finished)==checked(CharStore.GetGold(beforeHandIn)+reward.Gold)
            && SameBag(handInBag,finished)&&CharStore.GetFatigue(finished)==paidFatigue);
        observed.AfterActualHandIn(finished);
        phase("controlled-repeat-hand-in");
        Require(Reply(await step("controlled-repeat-hand-in",34,quest(34,QuestId),true),34,false));
        observed.AfterRejectedOrDuplicate(Row());
        phase("controlled-final-reselect-list");
        Require((await step("controlled-final-reselect-list",7,[],false)).Any(f=>f[0]==1&&Opcode(f)==7));
        Require(current(capture())==null);
        phase("controlled-final-reselect-role");
        Require(Reply(await step("controlled-final-reselect-role",4,[0,0],false),4));
        var final=Row();observed.AfterActualReselect(final);
        const uint Next=3150;
        Require(SameBag(Bag(finished),final)&&CharStore.GetGold(final)==CharStore.GetGold(finished)
            && CharStore.GetExp(final)==CharStore.GetExp(finished)&&CharStore.GetFatigue(final)==paidFatigue
            && final.Level>=13&&QuestCatalog.RequirementsMet(final,Next)
            && QuestCatalog.CanAccept(final,Next,game.Activities)
            && QuestCatalog.Available(final,game.Activities).Contains(Next)
            && CharStore.GetAcceptedQuests(final).Count==0);
        var originalSummary = new {
            SourceCommit=sourceCommit,RustCommit=rustCommit,ControlledPriorInitial=true,
            InitialLevel=initial.Level,InitialExperience=CharStore.GetExp(initial),InitialFatigue=CharStore.GetFatigue(initial),
            PriorReceiptCount=7,Rooms=visited.Count,Revisits=revisits,Kills=kills,PickupTransactions=pickups,
            DuplicatePickupZero=duplicatePickups,GoldPickup=goldPicked,ItemPickup=itemPicked,Drops=drops,
            Clear=clearCount,Ready=readyCount,Settled=1,Card=1,ReadyReselect=1,
            HandIn=1,DuplicateHandInZero=1,FinalReselect=1,NextAvailable=1,FinalAcceptedCount=0,
            FinalLevel=final.Level,FinalExperience=CharStore.GetExp(final),FinalFatigue=CharStore.GetFatigue(final),
            ClearBasis=basis,ClearExperience=clearExp,
            QuestHandInExperience=CharStore.GetExp(finished)-CharStore.GetExp(beforeHandIn),
            QuestRewardStacks=reward.Items.Count,QuestRewardCount=reward.Items.Sum(x=>x.Count),
            ArchivePreserved=true
        };
        if (!observeNext3150) return originalSummary;

        // Continue only after this same isolated owner has just completed
        // and reselected the genuine 3149 visit above. Never construct a
        // 3150 quest, current admission, card or pickup receipt in a fixture.
        return new {
            Prior3149=originalSummary,
            Next3150=await ObserveNext3150Async(store, game, final, capture, role, current, step,
                quest, area, move, phase, captureNext3150Directory, observeNext3150Cleanup, observeNext3150FirstReturn, observeNext3150Adjacent, observeNext3150OneEvent, observeNext3150Effects, observeNext3150WholeCell, observeNext3150MiddleCells, observeNext3150Terminal, observeNext3150Settlement, observeNext3150ReadyRecovery, observeNext3150PendingRecovery, observeNext3151Accept, observeNext3151Entry, observeNext3151Adjacent)
        };
    }

    static async Task<object> ObserveNext3150Async(
        CharStore store, GameServer game, CharRow final, Func<Physical> capture, Func<Physical,CharRow?> role,
        Func<Physical,GameSession?> current, Func<string,ushort,byte[],bool,Task<byte[][]>> step,
        Func<ushort,uint,byte[]> quest, Func<byte,byte[]> area, Func<int,int,byte[]> move, Action<string> phase,
        bool captureDirectory, bool observeCleanup, bool observeFirstReturn, bool observeAdjacent, bool observeOneEvent, bool observeEffects, bool observeWholeCell, bool observeMiddleCells, bool observeTerminal, bool observeSettlement, bool observeReadyRecovery, bool observePendingRecovery, bool observe3151Accept, bool observe3151Entry, bool observe3151Adjacent)
    {
        const uint Next=3150, NextDungeon=8;
        CharRow Row()=>role(capture())??throw new InvalidDataException();
        GameSession Live()=>current(capture())??throw new InvalidDataException();
        JsonObject State(CharRow row)=>JsonNode.Parse(row.StateJson)!.AsObject();
        var baseline=State(final);
        CharRow? observedEventRow=null;
        long previous=baseline["story_clear_entry"]!.GetValue<long>();
        var receipts=baseline["dungeon_reward_receipts"]!.AsObject().DeepClone().AsObject();
        Require(previous>0&&receipts[$"card:{previous}"]?.GetValue<bool>()==true
            && CharStore.GetCompletedQuests(final).Contains(QuestId)
            && CharStore.GetAcceptedQuests(final).Count==0
            && !CharStore.GetCompletedQuests(final).Contains(Next)
            && final.Level>=13&&QuestCatalog.CharacterEligible(final,Next)
            && QuestCatalog.RequirementsMet(final,Next)
            && QuestCatalog.CanAccept(final,Next,game.Activities));
        bool Empty(JsonObject state,string key)=>state[key] is null
            || state[key] is JsonObject {Count:0};
        void SameClosedHistory(CharRow row)
        {
            var state=State(row);
            Require(row.Id==final.Id&&row.AccountId==final.AccountId
                && CharStore.GetCompletedQuests(row).SequenceEqual(CharStore.GetCompletedQuests(final))
                && CharStore.GetAcceptedQuests(row).SequenceEqual(new[]{Next})
                && !CharStore.WisdomReady(row,Next)
                && state["story_clear_entry"]?.GetValue<long>()==previous
                && JsonNode.DeepEquals(state["dungeon_reward_receipts"],receipts)
                && Empty(state,"pending_story_cards")&&Empty(state,"pending_story_card_mail")
                && CharStore.GetExp(row)==CharStore.GetExp(observedEventRow??final)
                && CharStore.GetGold(row)==CharStore.GetGold(final)
                && CharStore.GetCera(row)==CharStore.GetCera(final)
                && SameBag(Bag(final),row));
        }
        Require(Live().Phase=="Town"&&Live().Account==final.AccountId&&Live().Selected?.Id==final.Id);
        var beforeAccept=capture();
        phase("controlled-3150-accept");
        Require(Reply(await step("controlled-3150-accept",31,quest(31,Next),false),31));
        var accepted=Row();
        SameClosedHistory(accepted);
        Require(capture().Revision==beforeAccept.Revision+1
            && CharStore.GetFatigue(accepted)==CharStore.GetFatigue(final));
        // The ordinary accept adds exactly the task, not a new reward,
        // stage clear, receipt or auxiliary progression.
        var expected=baseline.DeepClone().AsObject();
        expected["accepted_quests"]=new JsonArray(Next);
        Require(JsonNode.DeepEquals(State(accepted),expected));
        phase("controlled-3150-repeat-accept");
        Require(Reply(await step("controlled-3150-repeat-accept",31,quest(31,Next),true),31));
        SameClosedHistory(Row());

        phase("controlled-3150-reselect-list");
        Require((await step("controlled-3150-reselect-list",7,[],false)).Any(f=>f[0]==1&&Opcode(f)==7));
        Require(current(capture())==null);
        phase("controlled-3150-reselect-role");
        Require(Reply(await step("controlled-3150-reselect-role",4,[0,0],false),4));
        SameClosedHistory(Row());
        Require(CharStore.GetFatigue(Row())==CharStore.GetFatigue(final));

        // Verify the source town/gate conditions using the same existing
        // ordinary selection driver; a wrong gate may not start an entry.
        var selection=new byte[25];
        BitConverter.GetBytes(NextDungeon).CopyTo(selection,0);
        phase("controlled-3150-wrong-gate");
        Require(Notice(await step("controlled-3150-wrong-gate",36,area(0),false),23));
        phase("controlled-3150-wrong-gate-reject");
        Require(Reply(await step("controlled-3150-wrong-gate-reject",16,selection,true),16,false));
        SameClosedHistory(Row());
        phase("controlled-3150-original-gate");
        Require(Notice(await step("controlled-3150-original-gate",36,area(2),false),23));
        var gate=StoryEntry.At(Live().Town,Live().Area);
        var door=StoryEntry.ForSelection(Row(),NextDungeon);
        var layout=SirocoQuestChain.ForDungeon(NextDungeon,CharStore.GetAcceptedQuests(Row()),Row());
        Require(Live().Phase=="Town"&&Live().Town==38&&Live().Area==2&&Live().SpecialRunKind==0
            && Live().PartyId==0&&gate is {Id:2,Level:1}&&door is {Gate:2,Level:13,StartCost:1,FixedDifficulty:0}
            && StoryEntry.Check(Live(),door!,1,0)==null
            && layout is {Quest:Next,Dungeon:NextDungeon,Maze:1,First:76171,Boss:76176,Target:76176,Secondary:false}
            && layout.Rooms.Length==6);
        phase("controlled-3150-selector");
        Require(Reply(await step("controlled-3150-selector",15,[],false),15));
        SameClosedHistory(Row());
        var priorEntry=Row();var beforeEntry=capture();
        phase("controlled-3150-entry");
        var entry=await step("controlled-3150-entry",16,selection,false);
        var live=Live();var entered=Row();
        SameClosedHistory(entered);
        Require(Reply(entry,16)&&Notice(entry,29)&&live.Phase=="DungeonSelect"
            && live.DungeonId==NextDungeon&&live.ActiveDungeonRoute?.Quest==Next
            && live.MapId==layout!.First&&live.DungeonEnteredAt.UtcTicks>previous
            && !live.SettlementStarted&&!live.SettlementPublished
            && capture().Revision==beforeEntry.Revision+1
            && CharStore.GetFatigue(entered)==CharStore.GetFatigue(priorEntry)-1);
        // Aggregate evidence only. No raw packet/state or sampled reward
        // is exported, and no kill, clear, card or hand-in is attempted.
        var original=new {Quest=Next,Dungeon=NextDungeon,Rooms=layout!.Rooms.Length,
            Prior3149HandIn=1,Accepted=1,DuplicateAcceptZero=1,Reselect=1,
            WrongGateZero=1,FreshEntry=1,EntryDebit=1,ArchivePreserved=true};
        if(!captureDirectory)return original;
        phase("controlled-3150-static-directory");
        var directory=Capture3150Directory(layout!,entry,live.DungeonDifficulty);
        if(!observeCleanup)return new {Quest=Next,Dungeon=NextDungeon,Rooms=layout!.Rooms.Length,
            Prior3149HandIn=1,Accepted=1,DuplicateAcceptZero=1,Reselect=1,
            WrongGateZero=1,FreshEntry=1,EntryDebit=1,ArchivePreserved=true,Directory=directory};

        object? firstReturn=null;
        object? adjacent=null;
        object? oneEvent=null;
        object? effects=null;
        object? wholeCell=null;
        object? middleCells=null;
        object? terminalObservation=null;
        if(observeFirstReturn)
        {
            // Actual source first-room loading is not the target ready/clear.
            // Its two static friend actors are not enemies and no kill,
            // movement, settlement or hand-in is attempted.
            Require(!CharStore.PcRestProtected(entered,DateTimeOffset.UtcNow)
                && CharStore.RestSeconds(entered)==0&&entered.Level<70);
            var origin=(live.PreDungeonTown,live.PreDungeonArea,live.PreDungeonX,live.PreDungeonY,live.PreDungeonDir);
            phase("controlled-3150-first-load");
            var loadedFrames=await step("controlled-3150-first-load",37,[],true);
            var loaded=Row();SameClosedHistory(loaded);
            var active=Live();
            Require(Reply(loadedFrames,37)&&!Notice(loadedFrames,31)&&!Notice(loadedFrames,34)&&!Notice(loadedFrames,35)
                && active.Phase=="Dungeon"&&active.MapId==76171&&active.DungeonId==8
                && active.ActiveDungeonRoute?.Quest==3150&&active.PendingRoom==null
                && active.LoadedRooms.TryGetValue((0,0),out uint firstMap)&&firstMap==76171
                && !active.SettlementStarted&&!active.SettlementPublished&&!active.Op31Sent
                && CharStore.GetFatigue(loaded)==CharStore.GetFatigue(entered));
            if(observeAdjacent)
            {
                // Source-only one adjacent cell after the authentic current
                // first room. Never create combat, clear or reward state.
                var next=layout.Rooms.Single(r=>r.Id==76172);
                var nonadjacent=layout.Rooms.Single(r=>r.Id==76173);
                var ticks=active.DungeonEnteredAt.UtcTicks;
                Require((next.X,next.Y)==(0,1)&&(nonadjacent.X,nonadjacent.Y)==(1,1)
                    && StoryRouteDoors.CanMove(active,layout,next)
                    && !StoryRouteDoors.CanMove(active,layout,nonadjacent));
                phase("controlled-3150-nonadjacent");
                var rejected=await step("controlled-3150-nonadjacent",45,move(nonadjacent.X,nonadjacent.Y),true);
                Require(Reply(rejected,45,false)&&!Notice(rejected,29)
                    && Live().Phase=="Dungeon"&&Live().MapId==76171
                    && Live().DungeonEnteredAt.UtcTicks==ticks);
                SameClosedHistory(Row());
                phase("controlled-3150-adjacent");
                var moved=await step("controlled-3150-adjacent",45,move(next.X,next.Y),true);
                var pending=Live();
                Require(Reply(moved,45)&&Notice(moved,29)&&pending.MapId==76172
                    && pending.Phase=="DungeonSelect"&&pending.ActiveDungeonRoute?.Quest==Next
                    && pending.DungeonEnteredAt.UtcTicks==ticks
                    && !pending.SettlementStarted&&!pending.SettlementPublished&&!pending.Op31Sent
                    && pending.LoadedRooms.TryGetValue((0,0),out uint cachedFirst)&&cachedFirst==76171
                    && CharStore.GetFatigue(Row())==CharStore.GetFatigue(entered));
                SameClosedHistory(Row());
                var nextFrame=moved.Single(f=>f[0]==0&&Opcode(f)==29);
                Require(nextFrame.Length>16&&nextFrame[15] is 0 or 1);
                var nextBody=nextFrame[15]==1?Wire.ZlibDecompress(nextFrame[16..]):nextFrame[16..];
                Require(nextBody.SequenceEqual(Packets.StartMap(next.Id,523124044u))
                    && Packets.RoomMonsterCount(next.Id)==5);
                phase("controlled-3150-second-load");
                var secondLoaded=await step("controlled-3150-second-load",37,[],true);
                var currentSecond=Live();
                Require(Reply(secondLoaded,37)&&!Notice(secondLoaded,31)
                    && !Notice(secondLoaded,34)&&!Notice(secondLoaded,35)
                    && currentSecond.Phase=="Dungeon"&&currentSecond.MapId==76172
                    && currentSecond.PendingRoom==null&&currentSecond.DungeonEnteredAt.UtcTicks==ticks
                    && currentSecond.LoadedRooms.TryGetValue((0,0),out uint retained)&&retained==76171
                    && currentSecond.LoadedRooms.TryGetValue((0,1),out uint actualSecond)&&actualSecond==76172
                    && !currentSecond.SettlementStarted&&!currentSecond.SettlementPublished&&!currentSecond.Op31Sent);
                var secondRow=Row();SameClosedHistory(secondRow);
                Require(JsonNode.DeepEquals(State(secondRow),State(loaded)));
                adjacent=new {NonadjacentZero=1,NextCell=76172,NextEnemies=5,MoveZero=1,SecondLoadZero=1,
                    Body29Length=nextBody.Length,
                    Body29Sha256=Convert.ToHexString(System.Security.Cryptography.SHA256.HashData(nextBody)).ToLowerInvariant(),
                    RejectOps=PacketKeys(rejected),MoveOps=PacketKeys(moved),SecondLoadOps=PacketKeys(secondLoaded)};
                if(observeOneEvent)
                {
                    // Use only the existing ordinary source fixture's
                    // actor-event driver on one actual visible current
                    // enemy from the verified second room. No other room,
                    // clear, pickup, settlement or reward claim.
                    var originalEnemies=Packets.BaseRoomMonsters(next.Id)
                        .Where(a=>a.Item5!=1&&!Packets.IsExtendedFriend(next.Id,a.Item1)).ToArray();
                    Require(originalEnemies.Length==5&&currentSecond.Kills==0
                        && currentSecond.RoomKills.Count==0&&currentSecond.GroundDrops.Count==0
                        && (currentSecond.KilledByMap.GetValueOrDefault(next.Id)?.Count is null or 0));
                    var actor=originalEnemies[0];
                    Require(currentSecond.Account==final.AccountId&&currentSecond.Selected?.Id==final.Id
                        && !currentSecond.PlayerDead&&actor.Item1==404);
                    var beforeEvent=capture();
                    var previousAdventure=currentSecond.Adventure;
                    EventProvider? provider=null;
                    if(observeEffects)
                    {
                        phase("controlled-3150-provider");
                        provider=ObserveEventProvider(game,currentSecond,secondRow,actor.Item1,actor.Item2,actor.Item3,actor.Item4);
                    }
                    ulong? expectedXp=null;
                    if(observeEffects)
                    {
                        Require(currentSecond.ElfRing==null&&!StoryEntry.NoCombatExp(NextDungeon)
                            && secondRow.Level<17);
                        var basis=checked(Packets.MonsterKillExp(actor.Item3,secondRow.Level,1.0,currentSecond.DungeonDifficulty)*2);
                        expectedXp=store.GrowthContractExp(secondRow,basis,quest:false);
                    }
                    byte[] report=new byte[38];BitConverter.GetBytes((uint)actor.Item1).CopyTo(report,0);
                    phase("controlled-3150-one-event");
                    var hit=await step("controlled-3150-one-event",39,report,false);
                    var afterEvent=Row();var liveEvent=Live();
                    Require(Notice(hit,38)&&Notice(hit,37)&&!Notice(hit,31)&&!Notice(hit,34)&&!Notice(hit,35)
                        && liveEvent.Account==final.AccountId&&liveEvent.Selected?.Id==final.Id
                        && liveEvent.Phase=="Dungeon"&&liveEvent.MapId==next.Id&&liveEvent.DungeonEnteredAt.UtcTicks==ticks
                        && liveEvent.Kills==1&&liveEvent.RoomKills.Count==1&&liveEvent.RoomKills.Contains(actor.Item1)
                        && liveEvent.KilledByMap.GetValueOrDefault(next.Id)?.SetEquals(new[]{(uint)actor.Item1})==true
                        && !liveEvent.SettlementStarted&&!liveEvent.SettlementPublished&&!liveEvent.Op31Sent
                        && CharStore.GetExp(afterEvent)>=CharStore.GetExp(secondRow)
                        && CharStore.GetFatigue(afterEvent)==CharStore.GetFatigue(entered)
                        && afterEvent.Level<70
                        && liveEvent.GroundDrops.Values.All(drop=>drop.Map==next.Id&&drop.Count>0&&!drop.Picked));
                    observedEventRow=afterEvent;
                    SameClosedHistory(afterEvent);
                    var groundKeys=liveEvent.GroundDrops.Keys.ToHashSet();
                    var actualGround=liveEvent.GroundDrops.Values.OrderBy(drop=>drop.Scene).ToArray();
                    var eventPhysical=capture();
                    var eventRevisionDelta=eventPhysical.Revision-beforeEvent.Revision;
                    Require(eventRevisionDelta>=0);
                    phase("controlled-3150-one-event-duplicate");
                    var duplicate=await step("controlled-3150-one-event-duplicate",39,report,true);
                    Require(!Notice(duplicate,31)&&!Notice(duplicate,34)&&!Notice(duplicate,35)
                        && Live().Kills==1&&Live().RoomKills.Count==1
                        && Live().GroundDrops.Keys.ToHashSet().SetEquals(groundKeys));
                    SameClosedHistory(Row());
                    Require(JsonNode.DeepEquals(State(Row()),State(afterEvent)));
                    if(observeEffects)
                    {
                        phase("controlled-3150-event-effects");
                        Require(provider!=null&&expectedXp.HasValue
                            && Live().GroundDrops.Values.OrderBy(drop=>drop.Scene).SequenceEqual(actualGround));
                        byte[] Body38(byte[][] frames)
                        {
                            var original=frames.Single(f=>f[0]==0&&Opcode(f)==38);
                            Require(original.Length>=16&&original[15] is 0 or 1);
                            return original[15]==1?Wire.ZlibDecompress(original[16..]):original[16..];
                        }
                        // Compare actual source output with its own pure
                        // serializer over the *actual* generated ground.
                        // Never call EnemyGround or any loot RNG again.
                        Require(Body38(hit).SequenceEqual(Packets.GroundDeath(actor.Item1,0,actualGround))
                            && Body38(duplicate).SequenceEqual(Packets.GroundDeath(actor.Item1,0,Array.Empty<DungeonGroundDrop>())));
                        // Exact same original progress-only proof as the
                        // native first-event fixture, before widening rooms.
                        var nextAdventure=store.AdventureFor(afterEvent.AccountId);
                        Require(secondRow.Level==afterEvent.Level&&Live().AdventureOwner==afterEvent.Id
                            && Live().Adventure==nextAdventure&&nextAdventure!=previousAdventure
                            && nextAdventure.Points==previousAdventure.Points&&nextAdventure.Level==previousAdventure.Level
                            && nextAdventure.Glory==previousAdventure.Glory&&nextAdventure.Coins==previousAdventure.Coins
                            && nextAdventure.Materials==previousAdventure.Materials);
                        var progressFrame=hit.Single(f=>f[0]==0&&Opcode(f)==1337);
                        Require(progressFrame.Length>16&&progressFrame[15] is 0 or 1
                            && !Notice(duplicate,1337));
                        var progressBody=progressFrame[15]==1?Wire.ZlibDecompress(progressFrame[16..]):progressFrame[16..];
                        Require(progressBody.SequenceEqual(Packets.AdventureUpdate((ushort)afterEvent.Id,nextAdventure)));
                        var progressHash=Convert.ToHexString(System.Security.Cryptography.SHA256.HashData(progressBody)).ToLowerInvariant();
                        effects=ObserveEventEffects(provider!,beforeEvent,eventPhysical,secondRow,afterEvent,
                            expectedXp!.Value,liveEvent,progressHash);
                    }
                    // Only aggregate effects; no raw actor payload, drops,
                    // current character, archive, or private packet body.
                    oneEvent=new {ActualEvent=1,DuplicateZero=1,CurrentMap=next.Id,
                        RevisionDelta=eventRevisionDelta,ExpDelta=CharStore.GetExp(afterEvent)-CharStore.GetExp(secondRow),
                        GroundCount=groundKeys.Count,NoClear=true,NoPickup=true,NoSettlement=true,
                        EventOps=PacketKeys(hit),DuplicateOps=PacketKeys(duplicate)};
                    loaded=afterEvent;
                    if(observeWholeCell)
                    {
                        // The original story is not a full-clear-gated route.
                        // This fixture intentionally exercises all real
                        // source-listed second-room events before the legal
                        // next edge, not a new required admission condition.
                        var third=layout.Rooms.Single(r=>r.Id==76173);
                        Require(!StoryFullClear.Required(Next)&&StoryFullClear.CanMove(Live(),third.Id)
                            && StoryRouteDoors.CanMove(Live(),layout,third));
                        var roomEvents=new List<object>();
                        var known=new HashSet<uint>{actor.Item1};
                        foreach(var remaining in originalEnemies.Skip(1))
                        {
                            var beforeRole=Row();var beforeLive=Live();
                            var previousProgress=beforeLive.Adventure;
                            Require(beforeLive.Phase=="Dungeon"&&beforeLive.MapId==next.Id
                                && beforeLive.Account==final.AccountId&&beforeLive.Selected?.Id==final.Id
                                && beforeLive.DungeonEnteredAt.UtcTicks==ticks&&!beforeLive.PlayerDead
                                && beforeLive.Kills==known.Count&&beforeLive.RoomKills.SetEquals(known)
                                && beforeLive.KilledByMap.GetValueOrDefault(next.Id)?.SetEquals(known)==true
                                && !known.Contains(remaining.Item1)&&beforeLive.ElfRing==null
                                && beforeRole.Level<70&&!beforeLive.SettlementStarted&&!beforeLive.SettlementPublished);
                            phase("controlled-3150-whole-cell-provider");
                            var currentProvider=ObserveEventProvider(game,beforeLive,beforeRole,remaining.Item1,
                                remaining.Item2,remaining.Item3,remaining.Item4,wholeCell:true);
                            var basis=checked(Packets.MonsterKillExp(remaining.Item3,beforeRole.Level,1.0,beforeLive.DungeonDifficulty)*2);
                            uint xp=store.GrowthContractExp(beforeRole,basis,quest:false);
                            var beforePhysical=capture();
                            var priorGround=beforeLive.GroundDrops.ToDictionary(p=>p.Key,p=>p.Value);
                            // Same existing isolated ordinary source driver,
                            // only an actual current source enemy not yet
                            // confirmed, no seed, fake target or settlement.
                            byte[] nextReport=new byte[38];BitConverter.GetBytes((uint)remaining.Item1).CopyTo(nextReport,0);
                            phase("controlled-3150-whole-cell-event");
                            var eventFrames=await step("controlled-3150-whole-cell-event-"+known.Count,39,nextReport,false);
                            var afterRole=Row();var afterLive=Live();var afterPhysical=capture();
                            Require(known.Add(remaining.Item1)&&afterLive.Kills==known.Count
                                && afterLive.RoomKills.SetEquals(known)
                                && afterLive.KilledByMap.GetValueOrDefault(next.Id)?.SetEquals(known)==true
                                && afterLive.Phase=="Dungeon"&&afterLive.MapId==next.Id
                                && afterLive.DungeonEnteredAt.UtcTicks==ticks&&!afterLive.PlayerDead
                                && !afterLive.SettlementStarted&&!afterLive.SettlementPublished&&!afterLive.Op31Sent
                                && Notice(eventFrames,38)&&Notice(eventFrames,37)&&!Notice(eventFrames,31)
                                && !Notice(eventFrames,14)&&!Notice(eventFrames,34)&&!Notice(eventFrames,35)
                                && priorGround.All(p=>afterLive.GroundDrops.TryGetValue(p.Key,out var currentDrop)&&currentDrop==p.Value)
                                && CharStore.GetFatigue(afterRole)==CharStore.GetFatigue(entered)&&afterRole.Level<70);
                            var newGround=afterLive.GroundDrops.Where(p=>!priorGround.ContainsKey(p.Key))
                                .Select(p=>p.Value).OrderBy(drop=>drop.Scene).ToArray();
                            var groundFrame=eventFrames.Single(f=>f[0]==0&&Opcode(f)==38);
                            var groundBody=groundFrame[15]==1?Wire.ZlibDecompress(groundFrame[16..]):groundFrame[16..];
                            Require(groundBody.SequenceEqual(Packets.GroundDeath(remaining.Item1,0,newGround)));
                            observedEventRow=afterRole;SameClosedHistory(afterRole);
                            phase("controlled-3150-whole-cell-effects");
                            // Observe source actual account view, including a
                            // possible profile/challenge suffix when leveling.
                            // Do not presume every later event is progress-only.
                            var currentProgress=store.AdventureFor(afterRole.AccountId);
                            Require(afterLive.AdventureOwner==afterRole.Id&&afterLive.Adventure==currentProgress
                                && currentProgress.Materials==previousProgress.Materials);
                            string? currentProgressHash=null;
                            if(currentProgress!=previousProgress)
                            {
                                var frame=eventFrames.Single(f=>f[0]==0&&Opcode(f)==1337);
                                Require(frame.Length>16&&frame[15] is 0 or 1);
                                var body=frame[15]==1?Wire.ZlibDecompress(frame[16..]):frame[16..];
                                Require(body.SequenceEqual(Packets.AdventureUpdate((ushort)afterRole.Id,currentProgress)));
                                currentProgressHash=Convert.ToHexString(System.Security.Cryptography.SHA256.HashData(body)).ToLowerInvariant();
                            }
                            else Require(!Notice(eventFrames,1337));
                            bool progressOnly=currentProgress.Points==previousProgress.Points&&currentProgress.Level==previousProgress.Level
                                && currentProgress.Glory==previousProgress.Glory&&currentProgress.Coins==previousProgress.Coins
                                && !new ushort[]{1331,1878,1763,1765,2,13}.Any(op=>Notice(eventFrames,op));
                            var exact=ObserveEventEffects(currentProvider,beforePhysical,afterPhysical,beforeRole,afterRole,
                                xp,afterLive,currentProgressHash,adventureProgressOnly:progressOnly,wearAllowed:false,duplicateWireProven:false);
                            roomEvents.Add(new {Ordinal=known.Count,GroundCount=newGround.Length,
                                RevisionDelta=afterPhysical.Revision-beforePhysical.Revision,
                                ExpDelta=CharStore.GetExp(afterRole)-CharStore.GetExp(beforeRole),
                                Effects=exact,EventOps=PacketKeys(eventFrames)});
                            loaded=afterRole;
                        }
                        var completedCell=Live();
                        Require(known.SetEquals(originalEnemies.Select(a=>(uint)a.Item1))
                            && known.Count==5&&GameServer.StoryRoomCleared(completedCell,next.Id)
                            && !completedCell.SettlementStarted&&!completedCell.SettlementPublished&&!completedCell.Op31Sent
                            && !StoryFullClear.Required(Next)&&StoryFullClear.CanMove(completedCell,third.Id)
                            && StoryRouteDoors.CanMove(completedCell,layout,third));
                        phase("controlled-3150-third-cell");
                        var thirdMove=await step("controlled-3150-third-cell",45,move(third.X,third.Y),true);
                        var thirdLive=Live();
                        Require(Reply(thirdMove,45)&&Notice(thirdMove,29)&&thirdLive.Phase=="DungeonSelect"
                            && thirdLive.MapId==third.Id&&thirdLive.DungeonEnteredAt.UtcTicks==ticks
                            && thirdLive.LoadedRooms.TryGetValue((0,0),out uint firstCached)&&firstCached==76171
                            && thirdLive.LoadedRooms.TryGetValue((0,1),out uint secondCached)&&secondCached==76172
                            && thirdLive.KilledByMap.GetValueOrDefault(next.Id)?.SetEquals(known)==true);
                        var thirdFrame=thirdMove.Single(f=>f[0]==0&&Opcode(f)==29);
                        Require(thirdFrame.Length>16&&thirdFrame[15] is 0 or 1);
                        var thirdBody=thirdFrame[15]==1?Wire.ZlibDecompress(thirdFrame[16..]):thirdFrame[16..];
                        Require(thirdBody.SequenceEqual(Packets.StartMap(third.Id,523124044u))
                            && Packets.RoomMonsterCount(third.Id)==6);
                        phase("controlled-3150-third-load");
                        var thirdLoad=await step("controlled-3150-third-load",37,[],true);
                        Require(Reply(thirdLoad,37)&&!Notice(thirdLoad,31)&&!Notice(thirdLoad,34)&&!Notice(thirdLoad,35)
                            && Live().Phase=="Dungeon"&&Live().MapId==third.Id&&Live().PendingRoom==null
                            && Live().LoadedRooms.TryGetValue((1,1),out uint thirdCached)&&thirdCached==76173
                            && Live().DungeonEnteredAt.UtcTicks==ticks&&Live().Kills==5
                            && Live().KilledByMap.GetValueOrDefault(next.Id)?.SetEquals(known)==true
                            && !Live().SettlementStarted&&!Live().SettlementPublished&&!Live().Op31Sent);
                        SameClosedHistory(Row());
                        Require(JsonNode.DeepEquals(State(Row()),State(loaded)));
                        wholeCell=new {SecondActualEvents=5,RemainingEvents=roomEvents,SecondCellCleared=true,
                            SourceFullClearRequired=false,NextMap=third.Id,NextEnemies=6,MoveZero=1,LoadZero=1,
                            Body29Length=thirdBody.Length,
                            Body29Sha256=Convert.ToHexString(System.Security.Cryptography.SHA256.HashData(thirdBody)).ToLowerInvariant(),
                            MoveOps=PacketKeys(thirdMove),LoadOps=PacketKeys(thirdLoad)};
                        if(observeMiddleCells)
                        {
                            // Actual loaded third cell, fixed original route.
                            // Only the 14 original lvl15 grade0 placements in
                            // cells 3/4; fifth cell is presentation/retreat only.
                            var middleMiddle=new List<object>();
                            var middleAllKilled=new Dictionary<uint,HashSet<uint>>{{next.Id,new HashSet<uint>(known)}};
                            int middleTotalKilled=known.Count;
                            foreach(var (middleMapId,middleNextMapId,middleEnemyCount) in new[]{(76173u,76174u,6),(76174u,76175u,8)})
                            {
                                var middleDestination=layout.Rooms.Single(r=>r.Id==middleNextMapId);
                                var middleStart=Live();
                                Require(middleStart.Phase=="Dungeon"&&middleStart.MapId==middleMapId&&middleStart.RoomKills.Count==0
                                    && middleStart.Kills==middleTotalKilled&&middleStart.KilledByMap.Count==middleAllKilled.Count
                                    && middleAllKilled.All(p=>middleStart.KilledByMap.GetValueOrDefault(p.Key)?.SetEquals(p.Value)==true)
                                    && !StoryFullClear.Required(Next)&&StoryFullClear.CanMove(middleStart,middleDestination.Id)
                                    && StoryRouteDoors.CanMove(middleStart,layout,middleDestination));
                                var middleRealEnemies=Packets.BaseRoomMonsters(middleMapId).Where(m=>!Packets.IsExtendedFriend(middleMapId,m.Item1)).ToArray();
                                Require(middleRealEnemies.Length==middleEnemyCount&&Packets.RoomMonsterCount(middleMapId)==middleEnemyCount);
                                var middleCurrentKilled=new HashSet<uint>();
                                var middleEvents=new List<object>();
                                foreach(var middleTarget in middleRealEnemies)
                                {
                                    var middleOldRole=Row();var middleOldLive=Live();var middleOldProgress=middleOldLive.Adventure;
                                    Require(middleOldLive.Phase=="Dungeon"&&middleOldLive.MapId==middleMapId
                                        && middleOldLive.Account==final.AccountId&&middleOldLive.Selected?.Id==final.Id
                                        && middleOldLive.DungeonEnteredAt.UtcTicks==ticks&&!middleOldLive.PlayerDead
                                        && middleOldLive.Kills==middleTotalKilled&&middleOldLive.RoomKills.SetEquals(middleCurrentKilled)
                                        && !middleCurrentKilled.Contains(middleTarget.Item1)&&middleOldLive.ElfRing==null&&middleOldRole.Level<70
                                        && !middleOldLive.SettlementStarted&&!middleOldLive.SettlementPublished&&!middleOldLive.Op31Sent
                                        && middleAllKilled.All(p=>middleOldLive.KilledByMap.GetValueOrDefault(p.Key)?.SetEquals(p.Value)==true));
                                    phase("controlled-3150-middle-provider");
                                    var middleProviderFacts=ObserveEventProvider(game,middleOldLive,middleOldRole,middleTarget.Item1,middleTarget.Item2,
                                        middleTarget.Item3,middleTarget.Item4,wholeCell:true,middleCells:true);
                                    var middleXpBasis=checked(Packets.MonsterKillExp(middleTarget.Item3,middleOldRole.Level,1.0,middleOldLive.DungeonDifficulty)*2);
                                    uint middleXp=store.GrowthContractExp(middleOldRole,middleXpBasis,quest:false);
                                    var middlePrior=capture();var middleRetained=middleOldLive.GroundDrops.ToDictionary(p=>p.Key,p=>p.Value);
                                    bool middleFirstInCell=middleCurrentKilled.Count==0;
                                    byte[] middleEventReport=new byte[38];BitConverter.GetBytes((uint)middleTarget.Item1).CopyTo(middleEventReport,0);
                                    phase("controlled-3150-middle-event");
                                    var middleFrames=await step("controlled-3150-middle-event-"+middleTotalKilled,39,middleEventReport,false);
                                    var middleNewRole=Row();var middleNewLive=Live();var middlePhysical=capture();
                                    middleTotalKilled++;
                                    Require(middleCurrentKilled.Add(middleTarget.Item1)&&middleNewLive.Kills==middleTotalKilled
                                        && middleNewLive.RoomKills.SetEquals(middleCurrentKilled)
                                        && middleNewLive.KilledByMap.GetValueOrDefault(middleMapId)?.SetEquals(middleCurrentKilled)==true
                                        && middleAllKilled.All(p=>middleNewLive.KilledByMap.GetValueOrDefault(p.Key)?.SetEquals(p.Value)==true)
                                        && middleNewLive.KilledByMap.Count==middleAllKilled.Count+1
                                        && middleNewLive.Phase=="Dungeon"&&middleNewLive.MapId==middleMapId&&middleNewLive.DungeonEnteredAt.UtcTicks==ticks
                                        && !middleNewLive.PlayerDead&&!middleNewLive.SettlementStarted&&!middleNewLive.SettlementPublished&&!middleNewLive.Op31Sent
                                        && Notice(middleFrames,38)&&Notice(middleFrames,37)&&!Notice(middleFrames,31)&&!Notice(middleFrames,34)&&!Notice(middleFrames,35)
                                        && (middleFirstInCell||!Notice(middleFrames,14))
                                        && middleRetained.All(p=>middleNewLive.GroundDrops.TryGetValue(p.Key,out var d)&&d==p.Value)
                                        && CharStore.GetFatigue(middleNewRole)==CharStore.GetFatigue(entered)&&middleNewRole.Level<70);
                                    var middleFreshGround=middleNewLive.GroundDrops.Where(p=>!middleRetained.ContainsKey(p.Key)).Select(p=>p.Value).OrderBy(d=>d.Scene).ToArray();
                                    Require(middleFreshGround.All(d=>d.Map==middleMapId));
                                    var middleGroundFrame=middleFrames.Single(f=>f[0]==0&&Opcode(f)==38);
                                    Require(middleGroundFrame.Length>=16&&middleGroundFrame[15] is 0 or 1);
                                    byte[] middleGroundBody=middleGroundFrame[15]==1?Wire.ZlibDecompress(middleGroundFrame[16..]):middleGroundFrame[16..];
                                    Require(middleGroundBody.SequenceEqual(Packets.GroundDeath(middleTarget.Item1,0,middleFreshGround)));
                                    observedEventRow=middleNewRole;SameClosedHistory(middleNewRole);
                                    phase("controlled-3150-middle-effects");
                                    var middleNewProgress=store.AdventureFor(middleNewRole.AccountId);
                                    Require(middleNewLive.AdventureOwner==middleNewRole.Id&&middleNewLive.Adventure==middleNewProgress);
                                    string? middleProgressHash=null;
                                    if(middleNewProgress!=middleOldProgress)
                                    {
                                        var middleProgressFrame=middleFrames.Single(f=>f[0]==0&&Opcode(f)==1337);
                                        Require(middleProgressFrame.Length>16&&middleProgressFrame[15] is 0 or 1);
                                        var middleProgressBody=middleProgressFrame[15]==1?Wire.ZlibDecompress(middleProgressFrame[16..]):middleProgressFrame[16..];
                                        Require(middleProgressBody.SequenceEqual(Packets.AdventureUpdate((ushort)middleNewRole.Id,middleNewProgress)));
                                        middleProgressHash=Convert.ToHexString(System.Security.Cryptography.SHA256.HashData(middleProgressBody)).ToLowerInvariant();
                                    }
                                    else Require(!Notice(middleFrames,1337));
                                    bool middleProgressOnly=middleNewProgress.Points==middleOldProgress.Points&&middleNewProgress.Level==middleOldProgress.Level
                                        && middleNewProgress.Glory==middleOldProgress.Glory&&middleNewProgress.Coins==middleOldProgress.Coins
                                        && middleNewProgress.Materials==middleOldProgress.Materials
                                        && !new ushort[]{1331,1878,1763,1765,2,13}.Any(op=>Notice(middleFrames,op));
                                    var middleExact=ObserveEventEffects(middleProviderFacts,middlePrior,middlePhysical,middleOldRole,middleNewRole,middleXp,middleNewLive,middleProgressHash,
                                        adventureProgressOnly:middleProgressOnly,wearAllowed:middleFirstInCell,duplicateWireProven:false,middleCells:true);
                                    middleEvents.Add(new {Ordinal=middleCurrentKilled.Count,GroundCount=middleFreshGround.Length,
                                        RevisionDelta=middlePhysical.Revision-middlePrior.Revision,ExpDelta=CharStore.GetExp(middleNewRole)-CharStore.GetExp(middleOldRole),
                                        Effects=middleExact,EventOps=PacketKeys(middleFrames)});
                                    loaded=middleNewRole;
                                }
                                middleAllKilled.Add(middleMapId,middleCurrentKilled);
                                Require(middleCurrentKilled.SetEquals(middleRealEnemies.Select(a=>(uint)a.Item1))
                                    && GameServer.StoryRoomCleared(Live(),middleMapId)
                                    && !StoryFullClear.Required(Next)&&StoryFullClear.CanMove(Live(),middleDestination.Id)
                                    && StoryRouteDoors.CanMove(Live(),layout,middleDestination));
                                phase("controlled-3150-middle-move");
                                var middleMoveFrames=await step("controlled-3150-middle-move-"+middleMapId,45,move(middleDestination.X,middleDestination.Y),true);
                                var middlePending=Live();Require(Reply(middleMoveFrames,45)&&Notice(middleMoveFrames,29)
                                    && middlePending.Phase=="DungeonSelect"&&middlePending.MapId==middleNextMapId&&middlePending.DungeonEnteredAt.UtcTicks==ticks
                                    && middlePending.Kills==middleTotalKilled&&!middlePending.Op31Sent
                                    && middleAllKilled.All(p=>middlePending.KilledByMap.GetValueOrDefault(p.Key)?.SetEquals(p.Value)==true));
                                var middleMapFrame=middleMoveFrames.Single(f=>f[0]==0&&Opcode(f)==29);
                                Require(middleMapFrame.Length>16&&middleMapFrame[15] is 0 or 1);
                                var middleMapBody=middleMapFrame[15]==1?Wire.ZlibDecompress(middleMapFrame[16..]):middleMapFrame[16..];
                                Require(middleMapBody.SequenceEqual(Packets.StartMap(middleNextMapId,523124044u))
                                    && Packets.RoomMonsterCount(middleNextMapId)==(middleNextMapId==76174?8:6));
                                phase("controlled-3150-middle-load");
                                var middleLoadFrames=await step("controlled-3150-middle-load-"+middleNextMapId,37,[],true);
                                Require(Reply(middleLoadFrames,37)&&!Notice(middleLoadFrames,31)&&!Notice(middleLoadFrames,34)&&!Notice(middleLoadFrames,35)
                                    && Live().Phase=="Dungeon"&&Live().MapId==middleNextMapId&&Live().PendingRoom==null
                                    && Live().LoadedRooms.TryGetValue((middleDestination.X,middleDestination.Y),out uint middleCached)&&middleCached==middleNextMapId
                                    && Live().DungeonEnteredAt.UtcTicks==ticks&&Live().Kills==middleTotalKilled
                                    && middleAllKilled.All(p=>Live().KilledByMap.GetValueOrDefault(p.Key)?.SetEquals(p.Value)==true)
                                    && !Live().SettlementStarted&&!Live().SettlementPublished&&!Live().Op31Sent);
                                SameClosedHistory(Row());Require(JsonNode.DeepEquals(State(Row()),State(loaded)));
                                middleMiddle.Add(new {Map=middleMapId,ActualEvents=middleEnemyCount,Events=middleEvents,SourceFullClearRequired=false,
                                    NextMap=middleNextMapId,MoveZero=1,LoadZero=1,Body29Length=middleMapBody.Length,
                                    Body29Sha256=Convert.ToHexString(System.Security.Cryptography.SHA256.HashData(middleMapBody)).ToLowerInvariant(),
                                    MoveOps=PacketKeys(middleMoveFrames),LoadOps=PacketKeys(middleLoadFrames)});
                            }
                            Require(middleTotalKilled==19&&Live().MapId==76175&&Live().RoomKills.Count==0);
                            middleCells=new {ActualEvents=14,PriorActualEvents=5,NextMap=76175,Cells=middleMiddle,NoSettlement=true,NoPickup=true};
                            if(observeTerminal)
                            {
                                // Actual original fifth cell and true boss
                                // target, after 19 real prior events. Observe
                                // terminal readiness only. No C46/card/pickup,
                                // no return or hand-in, and no repeat RNG.
                                var terminalCells=new List<object>();
                                var terminalAllKilled=middleAllKilled.ToDictionary(p=>p.Key,p=>new HashSet<uint>(p.Value));
                                int terminalTotalKilled=middleTotalKilled;
                                foreach(var (terminalMap,terminalCount) in new[]{(76175u,6),(76176u,1)})
                                {
                                    var terminalBeforeRoom=Live();
                                    bool terminalBoss=terminalMap==76176;
                                    Require(terminalBeforeRoom.MapId==terminalMap&&terminalBeforeRoom.Phase=="Dungeon"
                                        && terminalBeforeRoom.RoomKills.Count==0&&terminalBeforeRoom.Kills==terminalTotalKilled
                                        && terminalAllKilled.All(p=>terminalBeforeRoom.KilledByMap.GetValueOrDefault(p.Key)?.SetEquals(p.Value)==true)
                                        && terminalBeforeRoom.KilledByMap.Count==terminalAllKilled.Count
                                        && !terminalBeforeRoom.SettlementStarted&&!terminalBeforeRoom.SettlementPublished
                                        && !CharStore.WisdomReady(Row(),Next)&&!StoryFullClear.Required(Next));
                                    var terminalEnemies=Packets.BaseRoomMonsters(terminalMap).Where(m=>!Packets.IsExtendedFriend(terminalMap,m.Item1)).ToArray();
                                    Require(terminalEnemies.Length==terminalCount&&Packets.RoomMonsterCount(terminalMap)==terminalCount);
                                    var terminalCurrentKilled=new HashSet<uint>();var terminalEvents=new List<object>();
                                    foreach(var terminalActor in terminalEnemies)
                                    {
                                        var terminalOldRole=Row();var terminalOldLive=Live();var terminalOldProgress=terminalOldLive.Adventure;
                                        Require(terminalOldLive.Account==final.AccountId&&terminalOldLive.Selected?.Id==final.Id
                                            && terminalOldLive.MapId==terminalMap&&terminalOldLive.Phase=="Dungeon"
                                            && terminalOldLive.DungeonEnteredAt.UtcTicks==ticks&&!terminalOldLive.PlayerDead
                                            && terminalOldLive.Kills==terminalTotalKilled&&terminalOldLive.RoomKills.SetEquals(terminalCurrentKilled)
                                            && !terminalCurrentKilled.Contains(terminalActor.Item1)&&terminalOldLive.ElfRing==null
                                            && !terminalOldLive.SettlementStarted&&!terminalOldLive.SettlementPublished
                                            && !CharStore.WisdomReady(terminalOldRole,Next)&&terminalOldRole.Level<70);
                                        phase("controlled-3150-terminal-provider");
                                        var terminalProvider=ObserveEventProvider(game,terminalOldLive,terminalOldRole,
                                            terminalActor.Item1,terminalActor.Item2,terminalActor.Item3,terminalActor.Item4,wholeCell:true,finalCells:true,providerPhase:phase);
                                        uint terminalBasis=checked(Packets.MonsterKillExp(terminalActor.Item3,terminalOldRole.Level,1.0,terminalOldLive.DungeonDifficulty)*2);
                                        uint terminalXp=store.GrowthContractExp(terminalOldRole,terminalBasis,quest:false);
                                        var terminalPriorPhysical=capture();
                                        var terminalRetained=terminalOldLive.GroundDrops.ToDictionary(p=>p.Key,p=>p.Value);
                                        bool terminalFirst=terminalCurrentKilled.Count==0;
                                        byte[] terminalReport=new byte[38];BitConverter.GetBytes((uint)terminalActor.Item1).CopyTo(terminalReport,0);
                                        phase(terminalBoss?"controlled-3150-real-terminal-event":"controlled-3150-fifth-event");
                                        var terminalFrames=await step("controlled-3150-terminal-event-"+terminalTotalKilled,39,terminalReport,false);
                                        var terminalNewRole=Row();var terminalNewLive=Live();var terminalPhysical=capture();
                                        terminalTotalKilled++;
                                        Require(terminalCurrentKilled.Add(terminalActor.Item1)&&terminalNewLive.Kills==terminalTotalKilled
                                            && terminalNewLive.RoomKills.SetEquals(terminalCurrentKilled)
                                            && terminalNewLive.KilledByMap.GetValueOrDefault(terminalMap)?.SetEquals(terminalCurrentKilled)==true
                                            && terminalAllKilled.All(p=>terminalNewLive.KilledByMap.GetValueOrDefault(p.Key)?.SetEquals(p.Value)==true)
                                            && terminalNewLive.KilledByMap.Count==terminalAllKilled.Count+1
                                            && terminalNewLive.MapId==terminalMap&&terminalNewLive.Phase=="Dungeon"
                                            && terminalNewLive.DungeonEnteredAt.UtcTicks==ticks&&!terminalNewLive.PlayerDead
                                            && !terminalNewLive.SettlementPublished&&Notice(terminalFrames,38)&&Notice(terminalFrames,37)
                                            && !Notice(terminalFrames,34)&&!Notice(terminalFrames,35)
                                            && (terminalFirst||!Notice(terminalFrames,14))
                                            && terminalRetained.All(p=>terminalNewLive.GroundDrops.TryGetValue(p.Key,out var d)&&d==p.Value)
                                            && CharStore.GetFatigue(terminalNewRole)==CharStore.GetFatigue(entered)
                                            && terminalNewRole.Level<70&&SameBag(Bag(final),terminalNewRole)
                                            && CharStore.GetGold(terminalNewRole)==CharStore.GetGold(final)&&CharStore.GetCera(terminalNewRole)==CharStore.GetCera(final));
                                        var terminalFreshGround=terminalNewLive.GroundDrops.Where(p=>!terminalRetained.ContainsKey(p.Key)).Select(p=>p.Value).OrderBy(d=>d.Scene).ToArray();
                                        Require(terminalFreshGround.All(d=>d.Map==terminalMap));
                                        var terminalGroundFrame=terminalFrames.Single(f=>f[0]==0&&Opcode(f)==38);
                                        Require(terminalGroundFrame.Length>=16&&terminalGroundFrame[15] is 0 or 1);
                                        var terminalGroundBody=terminalGroundFrame[15]==1?Wire.ZlibDecompress(terminalGroundFrame[16..]):terminalGroundFrame[16..];
                                        Require(terminalGroundBody.SequenceEqual(Packets.GroundDeath(terminalActor.Item1,0,terminalFreshGround)));
                                        observedEventRow=terminalNewRole;
                                        string? terminalReadyHash=null;
                                        if(!terminalBoss)
                                        {
                                            SameClosedHistory(terminalNewRole);
                                            Require(!terminalNewLive.SettlementStarted&&!Notice(terminalFrames,31)&&!Notice(terminalFrames,561));
                                        }
                                        else
                                        {
                                            // Original RecordStoryRoom commits
                                            // only wisdom_map_ready[3150], then
                                            // sends N561 before true boss N31.
                                            // This is not C46 settlement or a
                                            // quest hand-in/receipt.
                                            var terminalState=State(terminalNewRole);
                                            int terminalReadyAt=Array.FindIndex(terminalFrames,f=>f[0]==0&&Opcode(f)==561);
                                            int terminalClearAt=Array.FindIndex(terminalFrames,f=>f[0]==0&&Opcode(f)==31);
                                            Require(layout.Target==terminalMap&&GameServer.StoryRoomCleared(terminalNewLive,terminalMap)
                                                && terminalActor.Item1==429&&terminalActor.Item2==62523
                                                && CharStore.WisdomReady(terminalNewRole,Next)&&CharStore.QuestRemaining(terminalNewRole,Next)==0
                                                && CharStore.GetCompletedQuests(terminalNewRole).SequenceEqual(CharStore.GetCompletedQuests(final))
                                                && CharStore.GetAcceptedQuests(terminalNewRole).SequenceEqual(new[]{Next})
                                                && terminalState["story_clear_entry"]?.GetValue<long>()==previous
                                                && JsonNode.DeepEquals(terminalState["dungeon_reward_receipts"],receipts)
                                                && Empty(terminalState,"pending_story_cards")&&Empty(terminalState,"pending_story_card_mail")
                                                && terminalReadyAt>=0&&terminalClearAt>terminalReadyAt
                                                && terminalFrames.Count(f=>f[0]==0&&Opcode(f)==561)==1
                                                && terminalFrames.Count(f=>f[0]==0&&Opcode(f)==31)==1
                                                && terminalNewLive.SettlementStarted&&!terminalNewLive.SettlementPublished);
                                            var terminalReadyFrame=terminalFrames[terminalReadyAt];var terminalClearFrame=terminalFrames[terminalClearAt];
                                            Require(terminalReadyFrame.Length>16&&terminalReadyFrame[15] is 0 or 1
                                                && terminalClearFrame.Length==17&&terminalClearFrame[15]==0&&terminalClearFrame[16]==0);
                                            var terminalReadyBody=terminalReadyFrame[15]==1?Wire.ZlibDecompress(terminalReadyFrame[16..]):terminalReadyFrame[16..];
                                            Require(terminalReadyBody.SequenceEqual(Packets.ActiveQuestList(
                                                QuestCatalog.EffectiveAccepted(terminalNewRole,terminalNewLive.AcceptedQuests),terminalNewRole)));
                                            terminalReadyHash=Convert.ToHexString(System.Security.Cryptography.SHA256.HashData(terminalReadyBody)).ToLowerInvariant();
                                        }
                                        phase("controlled-3150-terminal-effects");
                                        var terminalProgress=store.AdventureFor(terminalNewRole.AccountId);
                                        Require(terminalNewLive.AdventureOwner==terminalNewRole.Id&&terminalNewLive.Adventure==terminalProgress);
                                        string? terminalProgressHash=null;
                                        if(terminalProgress!=terminalOldProgress)
                                        {
                                            var terminalProgressFrame=terminalFrames.Single(f=>f[0]==0&&Opcode(f)==1337);
                                            Require(terminalProgressFrame.Length>16&&terminalProgressFrame[15] is 0 or 1);
                                            var terminalProgressBody=terminalProgressFrame[15]==1?Wire.ZlibDecompress(terminalProgressFrame[16..]):terminalProgressFrame[16..];
                                            Require(terminalProgressBody.SequenceEqual(Packets.AdventureUpdate((ushort)terminalNewRole.Id,terminalProgress)));
                                            terminalProgressHash=Convert.ToHexString(System.Security.Cryptography.SHA256.HashData(terminalProgressBody)).ToLowerInvariant();
                                        }
                                        else Require(!Notice(terminalFrames,1337));
                                        bool terminalProgressOnly=terminalProgress.Points==terminalOldProgress.Points&&terminalProgress.Level==terminalOldProgress.Level
                                            && terminalProgress.Glory==terminalOldProgress.Glory&&terminalProgress.Coins==terminalOldProgress.Coins
                                            && terminalProgress.Materials==terminalOldProgress.Materials
                                            && !new ushort[]{1331,1878,1763,1765,2,13}.Any(op=>Notice(terminalFrames,op));
                                        var terminalExact=ObserveEventEffects(terminalProvider,terminalPriorPhysical,terminalPhysical,terminalOldRole,terminalNewRole,
                                            terminalXp,terminalNewLive,terminalProgressHash,adventureProgressOnly:terminalProgressOnly,wearAllowed:terminalFirst,
                                            duplicateWireProven:false,terminalReady:terminalBoss,freshGround:terminalFreshGround.Select(d=>d.Key).ToHashSet());
                                        terminalEvents.Add(new {Ordinal=terminalCurrentKilled.Count,GroundCount=terminalFreshGround.Length,
                                            RevisionDelta=terminalPhysical.Revision-terminalPriorPhysical.Revision,
                                            ExpDelta=CharStore.GetExp(terminalNewRole)-CharStore.GetExp(terminalOldRole),Effects=terminalExact,ReadyWireSha256=terminalReadyHash,EventOps=PacketKeys(terminalFrames)});
                                        loaded=terminalNewRole;
                                    }
                                    terminalAllKilled.Add(terminalMap,terminalCurrentKilled);
                                    Require(terminalCurrentKilled.SetEquals(terminalEnemies.Select(a=>(uint)a.Item1))
                                        && GameServer.StoryRoomCleared(Live(),terminalMap));
                                    if(terminalBoss)
                                    {
                                        terminalCells.Add(new {Map=terminalMap,ActualEvents=terminalCount,Events=terminalEvents,Ready=1,Clear=1});
                                        continue;
                                    }
                                    var terminalDestination=layout.Rooms.Single(r=>r.Id==76176);
                                    Require(!StoryFullClear.Required(Next)&&StoryFullClear.CanMove(Live(),terminalDestination.Id)
                                        && StoryRouteDoors.CanMove(Live(),layout,terminalDestination));
                                    phase("controlled-3150-final-move");
                                    var terminalMoveFrames=await step("controlled-3150-final-move",45,move(terminalDestination.X,terminalDestination.Y),true);
                                    var terminalPending=Live();
                                    Require(Reply(terminalMoveFrames,45)&&Notice(terminalMoveFrames,29)&&terminalPending.Phase=="DungeonSelect"
                                        && terminalPending.MapId==76176&&terminalPending.DungeonEnteredAt.UtcTicks==ticks
                                        && terminalPending.Kills==terminalTotalKilled&&!terminalPending.SettlementStarted
                                        && terminalAllKilled.All(p=>terminalPending.KilledByMap.GetValueOrDefault(p.Key)?.SetEquals(p.Value)==true));
                                    var terminalMapFrame=terminalMoveFrames.Single(f=>f[0]==0&&Opcode(f)==29);
                                    Require(terminalMapFrame.Length>16&&terminalMapFrame[15] is 0 or 1);
                                    var terminalMapBody=terminalMapFrame[15]==1?Wire.ZlibDecompress(terminalMapFrame[16..]):terminalMapFrame[16..];
                                    Require(terminalMapBody.SequenceEqual(Packets.StartMap(76176,523124044u))&&Packets.RoomMonsterCount(76176)==1);
                                    phase("controlled-3150-final-load");
                                    var terminalLoadFrames=await step("controlled-3150-final-load",37,[],true);
                                    Require(Reply(terminalLoadFrames,37)&&!Notice(terminalLoadFrames,31)&&!Notice(terminalLoadFrames,34)&&!Notice(terminalLoadFrames,35)
                                        && Live().Phase=="Dungeon"&&Live().MapId==76176&&Live().PendingRoom==null
                                        && Live().LoadedRooms.TryGetValue((terminalDestination.X,terminalDestination.Y),out uint terminalCached)&&terminalCached==76176
                                        && Live().DungeonEnteredAt.UtcTicks==ticks&&Live().Kills==terminalTotalKilled
                                        && terminalAllKilled.All(p=>Live().KilledByMap.GetValueOrDefault(p.Key)?.SetEquals(p.Value)==true)
                                        && !Live().SettlementStarted&&!Live().SettlementPublished);
                                    SameClosedHistory(Row());Require(JsonNode.DeepEquals(State(Row()),State(loaded)));
                                    terminalCells.Add(new {Map=terminalMap,ActualEvents=terminalCount,Events=terminalEvents,
                                        NextMap=76176,MoveZero=1,LoadZero=1,Body29Length=terminalMapBody.Length,
                                        Body29Sha256=Convert.ToHexString(System.Security.Cryptography.SHA256.HashData(terminalMapBody)).ToLowerInvariant(),
                                        MoveOps=PacketKeys(terminalMoveFrames),LoadOps=PacketKeys(terminalLoadFrames)});
                                }
                                Require(terminalTotalKilled==26&&Live().MapId==76176&&CharStore.WisdomReady(Row(),Next)
                                    && Live().SettlementStarted&&!Live().SettlementPublished);
                                terminalObservation=new {PriorActualEvents=19,ActualEvents=7,CurrentMap=76176,Cells=terminalCells,Ready=1,Clear=1,
                                    SettlementStarted=true,SettlementPublished=false,NoPickup=true,NoCard=true,NoHandIn=true};
                                if(observeReadyRecovery)
                                {
                                    var recovery=await Observe3150ReadyRecoveryAsync(store,game,Row,Live,capture,current,step,quest,phase);
                                    return new {Quest=Next,Dungeon=NextDungeon,Rooms=layout.Rooms.Length,
                                        Prior3149HandIn=1,Accepted=1,DuplicateAcceptZero=1,Reselect=1,WrongGateZero=1,FreshEntry=1,
                                        EntryDebit=1,ArchivePreserved=true,Directory=directory,FirstLoadOps=PacketKeys(loadedFrames),Adjacent=adjacent,OneEvent=oneEvent,Effects=effects,
                                        WholeCell=wholeCell,MiddleCells=middleCells,Terminal=terminalObservation,ReadyRecovery=recovery};
                                }
                                if(observeSettlement||observePendingRecovery)
                                {
                                    // Only after the actual original terminal
                                    // above, continue the separate original
                                    // ordinary legitimate settlement/hand-in.
                                    var settlement=await Observe3150SettlementAsync(store,game,Row,Live,capture,current,step,quest,phase,observePendingRecovery,observe3151Accept,observe3151Entry,area,observe3151Adjacent,move);
                                    return new {Quest=Next,Dungeon=NextDungeon,Rooms=layout.Rooms.Length,
                                        Prior3149HandIn=1,Accepted=1,DuplicateAcceptZero=1,Reselect=1,WrongGateZero=1,FreshEntry=1,
                                        EntryDebit=1,ArchivePreserved=true,Directory=directory,FirstLoadOps=PacketKeys(loadedFrames),Adjacent=adjacent,OneEvent=oneEvent,Effects=effects,
                                        WholeCell=wholeCell,MiddleCells=middleCells,Terminal=terminalObservation,Settlement=settlement};
                                }
                                // Isolated source-only terminal mode stops
                                // here without executing C46/C42/C34.
                                return new {Quest=Next,Dungeon=NextDungeon,Rooms=layout.Rooms.Length,
                                    Prior3149HandIn=1,Accepted=1,DuplicateAcceptZero=1,Reselect=1,WrongGateZero=1,FreshEntry=1,
                                    EntryDebit=1,ArchivePreserved=true,Directory=directory,FirstLoadOps=PacketKeys(loadedFrames),Adjacent=adjacent,OneEvent=oneEvent,Effects=effects,
                                    WholeCell=wholeCell,MiddleCells=middleCells,Terminal=terminalObservation};
                            }
                        }
                    }
                }
            }
            var beforeReturn=capture();
            phase("controlled-3150-incomplete-return");
            var returnedFrames=await step("controlled-3150-incomplete-return",42,[],false);
            var returned=Row();SameClosedHistory(returned);
            var home=Live();
            Require(Reply(returnedFrames,42)&&Notice(returnedFrames,23)
                && !Notice(returnedFrames,31)&&!Notice(returnedFrames,34)&&!Notice(returnedFrames,35)
                && home.Phase=="Town"&&(home.Town,home.Area,home.X,home.Y,home.Dir)==origin
                && CharStore.GetFatigue(returned)==CharStore.GetFatigue(entered)
                && CharStore.RestSeconds(returned)==600
                && capture().Revision==beforeReturn.Revision+1);
            var expectedReturn=State(loaded);
            expectedReturn["town_rest_seconds"]=600;
            Require(JsonNode.DeepEquals(State(returned),expectedReturn));
            // Same-run exact response order for the ordinary fixture;
            // identifiers only, no raw packet bodies or private state.
            int[][] PacketKeys(byte[][] frames)=>frames.Select(f=>new[]{(int)f[0],(int)Opcode(f)}).ToArray();
            firstReturn=new {FirstLoadZero=1,IncompleteReturn=1,RestSeconds=600,NoReward=true,
                ReturnRevisionDelta=1,PaidFatiguePreserved=true,
                LoadOps=PacketKeys(loadedFrames),ReturnOps=PacketKeys(returnedFrames)};
        }
        // Existing original C7 leaves the current selection without reward;
        // C4 restores this same physical row with its original paid fatigue.
        phase("controlled-3150-roster-return");
        Require((await step("controlled-3150-roster-return",7,[],false)).Any(f=>f[0]==1&&Opcode(f)==7));
        Require(current(capture())==null);
        var afterList=Row();SameClosedHistory(afterList);
        Require(CharStore.GetFatigue(afterList)==CharStore.GetFatigue(entered));
        phase("controlled-3150-cleanup-reselect");
        Require(Reply(await step("controlled-3150-cleanup-reselect",4,[0,0],false),4));
        var restored=Row();SameClosedHistory(restored);
        Require(CharStore.GetFatigue(restored)==CharStore.GetFatigue(entered)
            && Live().Phase=="Town"&&Live().DungeonId==0&&Live().MapId==0
            && Live().Selected?.Id==final.Id&&Live().Account==final.AccountId);
        if(!observeFirstReturn)return new {Quest=Next,Dungeon=NextDungeon,Rooms=layout!.Rooms.Length,
            Prior3149HandIn=1,Accepted=1,DuplicateAcceptZero=1,Reselect=1,
            WrongGateZero=1,FreshEntry=1,EntryDebit=1,ArchivePreserved=true,Directory=directory,
            Cleanup=new {RosterReturn=1,Reselect=1,PaidFatiguePreserved=true,NoReward=true}};
        Require(CharStore.RestSeconds(restored)==600);
        if(observeMiddleCells)return new {Quest=Next,Dungeon=NextDungeon,Rooms=layout!.Rooms.Length,
            Prior3149HandIn=1,Accepted=1,DuplicateAcceptZero=1,Reselect=1,
            WrongGateZero=1,FreshEntry=1,EntryDebit=1,ArchivePreserved=true,Directory=directory,
            FirstReturn=firstReturn,Adjacent=adjacent,OneEvent=oneEvent,Effects=effects,WholeCell=wholeCell,MiddleCells=middleCells,
            Cleanup=new {RosterReturn=1,Reselect=1,PaidFatiguePreserved=true,NoReward=true}};
        if(observeWholeCell)return new {Quest=Next,Dungeon=NextDungeon,Rooms=layout!.Rooms.Length,
            Prior3149HandIn=1,Accepted=1,DuplicateAcceptZero=1,Reselect=1,
            WrongGateZero=1,FreshEntry=1,EntryDebit=1,ArchivePreserved=true,Directory=directory,
            FirstReturn=firstReturn,Adjacent=adjacent,OneEvent=oneEvent,Effects=effects,WholeCell=wholeCell,
            Cleanup=new {RosterReturn=1,Reselect=1,PaidFatiguePreserved=true,NoReward=true}};
        if(observeEffects)return new {Quest=Next,Dungeon=NextDungeon,Rooms=layout!.Rooms.Length,
            Prior3149HandIn=1,Accepted=1,DuplicateAcceptZero=1,Reselect=1,
            WrongGateZero=1,FreshEntry=1,EntryDebit=1,ArchivePreserved=true,Directory=directory,
            FirstReturn=firstReturn,Adjacent=adjacent,OneEvent=oneEvent,Effects=effects,
            Cleanup=new {RosterReturn=1,Reselect=1,PaidFatiguePreserved=true,NoReward=true}};
        if(observeOneEvent)return new {Quest=Next,Dungeon=NextDungeon,Rooms=layout!.Rooms.Length,
            Prior3149HandIn=1,Accepted=1,DuplicateAcceptZero=1,Reselect=1,
            WrongGateZero=1,FreshEntry=1,EntryDebit=1,ArchivePreserved=true,Directory=directory,
            FirstReturn=firstReturn,Adjacent=adjacent,OneEvent=oneEvent,
            Cleanup=new {RosterReturn=1,Reselect=1,PaidFatiguePreserved=true,NoReward=true}};
        if(observeAdjacent)return new {Quest=Next,Dungeon=NextDungeon,Rooms=layout!.Rooms.Length,
            Prior3149HandIn=1,Accepted=1,DuplicateAcceptZero=1,Reselect=1,
            WrongGateZero=1,FreshEntry=1,EntryDebit=1,ArchivePreserved=true,Directory=directory,
            FirstReturn=firstReturn,Adjacent=adjacent,
            Cleanup=new {RosterReturn=1,Reselect=1,PaidFatiguePreserved=true,NoReward=true}};
        return new {Quest=Next,Dungeon=NextDungeon,Rooms=layout!.Rooms.Length,
            Prior3149HandIn=1,Accepted=1,DuplicateAcceptZero=1,Reselect=1,
            WrongGateZero=1,FreshEntry=1,EntryDebit=1,ArchivePreserved=true,Directory=directory,
            FirstReturn=firstReturn,
            Cleanup=new {RosterReturn=1,Reselect=1,PaidFatiguePreserved=true,NoReward=true}};
    }

    // Read-only same-run source serializer assertion after genuine C34.
    static string? Observe3150HandInProgress(CharStore store,GameSession live,CharRow row,
        AdventureProgress prior,byte[][] frames)
    {
        var next=store.AdventureFor(row.AccountId);
        Require(live.Account==row.AccountId&&live.Selected?.Id==row.Id&&live.AdventureOwner==row.Id&&live.Adventure==next);
        Require(next.Points==prior.Points&&next.Level==prior.Level&&next.Glory==prior.Glory
            && next.Coins==prior.Coins&&next.Materials==prior.Materials);
        if(next==prior){Require(!Notice(frames,1337));return null;}
        var frame=frames.Single(f=>f[0]==0&&Opcode(f)==1337);
        Require(frame.Length>16&&frame[15]==0);
        var body=frame[16..];
        Require(body.SequenceEqual(Packets.AdventureUpdate((ushort)row.Id,next)));
        return Convert.ToHexString(System.Security.Cryptography.SHA256.HashData(body)).ToLowerInvariant();
    }

    // Separate original-only settlement chain from the actual terminal.
    // Plan only deterministic original projections; the single real C46
    // handler chooses the source card round. Never call Card/EnsureCardRound
    // or generate an independent random reward for comparison.
    static async Task<object> Observe3150SettlementAsync(CharStore store,GameServer game,Func<CharRow> row,
        Func<GameSession> live,Func<Physical> capture,Func<Physical,GameSession?> current,
        Func<string,ushort,byte[],bool,Task<byte[][]>> step,Func<ushort,uint,byte[]> quest,Action<string> phase,bool recoverOnSelect=false,bool observe3151Accept=false,bool observe3151Entry=false,Func<byte,byte[]>? area=null,bool observe3151Adjacent=false,Func<int,int,byte[]>? move=null)
    {
        const uint id=3150;
        const BindingFlags SP=BindingFlags.Static|BindingFlags.NonPublic;
        const BindingFlags IP=BindingFlags.Instance|BindingFlags.NonPublic;
        var cleared=row();var session=live();
        bool Ready3150(CharRow r)=>CharStore.GetAcceptedQuests(r).SequenceEqual(new[]{id})
            && !CharStore.GetCompletedQuests(r).Contains(id)&&CharStore.WisdomReady(r,id)&&CharStore.QuestRemaining(r,id)==0;
        JsonObject State(CharRow r)=>JsonNode.Parse(r.StateJson)!.AsObject();
        bool Empty(JsonObject o,string key)=>o[key] is null||o[key] is JsonObject {Count:0};
        int[][] Keys(byte[][] frames)=>frames.Select(f=>new[]{(int)f[0],(int)Opcode(f)}).ToArray();
        byte[] Body(byte[][] frames,ushort op)
        {
            var frame=frames.Single(f=>f[0]==0&&Opcode(f)==op);
            Require(frame.Length>=16&&frame[15] is 0 or 1);
            return frame[15]==1?Wire.ZlibDecompress(frame[16..]):frame[16..];
        }
        void SameOther(Physical old,Physical after,CharRow prior,CharRow actual)
        {
            Require(old.Accounts.SequenceEqual(after.Accounts)&&old.Documents.SequenceEqual(after.Documents)
                && old.Characters.Length==1&&after.Characters.Length==1
                && JsonSerializer.Deserialize<CharRow>(old.Characters[0])==prior
                && JsonSerializer.Deserialize<CharRow>(after.Characters[0])==actual
                && (prior with {Level=actual.Level,StateJson=actual.StateJson})==actual);
        }
        object AdventureData(CharRow r)=>typeof(CharStore).GetMethod("AdventureData",IP)!.Invoke(store,[r.AccountId])!;
        JsonObject ExpectedGlobals(Physical before,CharRow r,object next)
        {
            var root=JsonNode.Parse(before.Globals)!.AsObject();
            if(root["AdventureAccounts"] is not JsonObject)root["AdventureAccounts"]=new JsonObject();
            var accounts=root["AdventureAccounts"]!.AsObject();
            var old=accounts[r.AccountId];
            var typed=old==null?null:JsonSerializer.Deserialize(old.ToJsonString(),next.GetType());
            var planned=typeof(CharStore).GetMethod("WithAccountChallenges",SP)!.Invoke(null,[typed,next])!;
            accounts[r.AccountId]=JsonSerializer.SerializeToNode(planned,planned.GetType());
            return root;
        }
        (int Level,ulong Exp) Gain(string state,ulong amount)
        {
            var value=(ValueTuple<int,ulong>)typeof(CharStore).GetMethod("AddExpToState",SP)!.Invoke(null,[state,amount])!;
            return value;
        }
        string WithExp(string state,ulong exp,int level)=>(string)typeof(CharStore).GetMethod("WithExpAndLevel",SP)!.Invoke(null,[state,exp,level])!;
        phase("controlled-3150-settlement-prerequisite");
        Require(session.Account==cleared.AccountId&&session.Selected?.Id==cleared.Id&&session.Phase=="Dungeon"
            && session.DungeonId==8&&session.SirocoChainQuest==id&&session.MapId==76176&&session.Kills==26
            && session.SettlementStarted&&!session.SettlementPublished&&Ready3150(cleared)
            && GameServer.StoryRoomCleared(session,76176)&&!StoryFullClear.Required(id)&&StoryScene.EndConfirmed(session)
            && session.PartyId==0&&session.EntryPetSerial==0&&session.PetFatiguePaid==0
            && session.Perks==SoloPerks.Legacy&&session.ElfRing==null&&session.AssaultPotionClears==0
            && session.JoannPotion==0&&session.JoannPotionClears==0&&!SummerFruit.HasClearElixir(cleared,DateTimeOffset.UtcNow)
            && !game.Activities.Read().MasterEnabled&&session.DarkRun==null&&cleared.Level<70);
        var clearedState=State(cleared);long ticks=session.DungeonEnteredAt.UtcTicks;
        long older=clearedState["story_clear_entry"]!.GetValue<long>();
        var oldReceipts=clearedState["dungeon_reward_receipts"]!.DeepClone().AsObject();
        string key=$"card:{ticks}";
        Require(ticks>older&&oldReceipts[key]==null&&Empty(clearedState,"pending_story_cards")
            && Empty(clearedState,"pending_story_card_mail")&&!session.FreeCardClaimed);
        var origin=(session.PreDungeonTown,session.PreDungeonArea,session.PreDungeonX,session.PreDungeonY,session.PreDungeonDir);
        var clearBefore=capture();var preRound=session.CardRound;
        uint basis=(uint)typeof(GameServer).GetMethod("OrdinaryClearBasis",SP)!.Invoke(null,[session])!;
        var clear=(ValueTuple<uint,bool,bool>)typeof(GameServer).GetMethod("ClearExperience",IP)!.Invoke(game,[session,basis])!;
        uint expectedClear=(uint)Math.Min(uint.MaxValue,(ulong)AdventureRules.ClearReward(basis,session.Adventure.Level)*120/100);
        Require(basis==checked(Packets.ClearExpFor(8,1.0,session.DungeonDifficulty)*3u)
            && !(bool)typeof(GameServer).GetMethod("OpalExp",IP)!.Invoke(game,[session])!
            && clear.Item1==expectedClear&&!clear.Item2&&!clear.Item3);
        var pureState=(string)typeof(CharStore).GetMethod("PlanQuestAndTitleClear",SP)!.Invoke(null,
            [cleared,8u,(int)session.DungeonDifficulty,default(EpicQuests.RaidResult),null,session.EntryPetSerial])!;
        pureState=PetProgress.Grow(cleared,pureState,session.EntryPetSerial,session.PetFatiguePaid);
        int clearLevel=cleared.Level;
        if(expectedClear>0){var gain=Gain(pureState,expectedClear);clearLevel=gain.Level;pureState=WithExp(pureState,gain.Exp,gain.Level);}
        var expectedClearState=JsonNode.Parse(pureState)!.AsObject();
        var expectedAdventure=typeof(CharStore).GetMethod("PlanAdventureDungeon",SP)!.Invoke(null,[session,cleared,AdventureData(cleared)])!;
        var expectedClearGlobals=ExpectedGlobals(clearBefore,cleared,expectedAdventure);
        phase("controlled-3150-actual-settlement");
        var settleFrames=await step("controlled-3150-actual-settlement",46,new byte[16],false);
        var settled=row();var clearAfter=capture();var settledState=State(settled);var afterSession=live();
        Require(afterSession.Selected?.Id==cleared.Id&&afterSession.Account==cleared.AccountId
            && afterSession.DungeonEnteredAt.UtcTicks==ticks&&afterSession.MapId==76176&&afterSession.SettlementPublished
            && Ready3150(settled)&&clearAfter.Revision==clearBefore.Revision+1
            && settleFrames.Count(f=>f[0]==0&&Opcode(f)==34)==1&&settleFrames.Count(f=>f[0]==0&&Opcode(f)==35)==1
            && Array.FindIndex(settleFrames,f=>f[0]==0&&Opcode(f)==34)<Array.FindIndex(settleFrames,f=>f[0]==0&&Opcode(f)==35)
            && CharStore.GetExp(settled)==CharStore.GetExp(cleared)+expectedClear
            && settled.Level==clearLevel&&CharStore.GetGold(settled)==CharStore.GetGold(cleared)&&SameBag(Bag(cleared),settled));
        var round=afterSession.CardRound??throw new InvalidDataException();
        Require((preRound==null||ReferenceEquals(preRound,round))&&round.Members.Length==1&&ReferenceEquals(round.Members[0],afterSession)
            && round.Rewards.TryGetValue(0,out uint cardItem)&&cardItem==afterSession.CardEquipment&&DungeonRewards.OrdinaryCardItem(cardItem)
            && round.Gold.TryGetValue(0,out uint cardGold)&&cardGold>=(uint)(Math.Max(1,cleared.Level)*170)
            && cardGold<=(uint)(Math.Max(1,cleared.Level)*230)&&EquipmentMetadata.Rarity(cardItem)!=7
            && round.FreeOwners.Count==0&&round.PaidOwners.Count==0);
        // Definite assignment is through the original frozen dictionary, not
        // a generated reward. The actual source round was created by C46.
        cardItem=round.Rewards[0];cardGold=round.Gold[0];
        // Original fd72 current draw provider: read the actual static source
        // CardGear (never call Card again) and the exact original exclusions.
        static bool ExcludedCurrentCard(long item)=>item is 100270550
            or 10194 or 27250 or 2312900 or 100341597 or 104010553 or 108020301 or 108020302 or 114000155
            or (>=100330668 and <=100330677) or (>=100330827 and <=100330836)
            or (>=100330848 and <=100330854) or 100331081 or 100331082
            or (>=100331091 and <=100331100);
        var cardGear=(Lazy<DungeonRewards.Gear[]>)typeof(DungeonRewards).GetField("CardGear",SP)!.GetValue(null)!;
        var eligibleCards=cardGear.Value.Where(item=>item.Level<=cleared.Level&&!ExcludedCurrentCard(item.Id)).ToArray();
        Require(eligibleCards.Length>0);
        int cardTop=eligibleCards.Max(item=>item.Level);
        var currentPool=eligibleCards.Where(item=>item.Level>=cardTop-5).Select(item=>checked((uint)item.Id)).ToArray();
        Require(currentPool.Contains(cardItem)&&currentPool.Contains(round.PaidRewards[0]));
        string currentPoolHash=Convert.ToHexString(System.Security.Cryptography.SHA256.HashData(JsonSerializer.SerializeToUtf8Bytes(currentPool))).ToLowerInvariant();
        var pending=settledState["pending_story_cards"]!.AsObject();
        Require(pending.Count==1&&JsonNode.DeepEquals(pending[key],new JsonObject{["item"]=cardItem,["gold"]=checked((int)cardGold)})
            && settledState["story_clear_entry"]?.GetValue<long>()==ticks
            && JsonNode.DeepEquals(settledState["dungeon_reward_receipts"],oldReceipts)&&Empty(settledState,"pending_story_card_mail"));
        expectedClearState["pending_story_cards"]=new JsonObject{[key]=new JsonObject{["item"]=cardItem,["gold"]=checked((int)cardGold)}};
        expectedClearState["story_clear_entry"]=ticks;
        phase("controlled-3150-settlement-effects");
        SameOther(clearBefore,clearAfter,cleared,settled);
        Require(JsonNode.DeepEquals(expectedClearState,settledState)
            && JsonNode.DeepEquals(expectedClearGlobals,JsonNode.Parse(clearAfter.Globals))
            && CharStore.GetFatigue(settled)==CharStore.GetFatigue(cleared));
        uint paidCost=(bool)typeof(GameServer).GetMethod("NoPaidCard",SP)!.Invoke(null,[afterSession])! ? 0u : SettlementCardRound.PaidCost;
        Require((paidCost==0?round.PaidRewards[0]==0:DungeonRewards.OrdinaryCardItem(round.PaidRewards[0]))
            && Body(settleFrames,35).SequenceEqual(Packets.ClearReward(expectedClear,cardItem,0,round.Rewards,null,
                round.Gold,round.PaidRewards,paidCost,null))
            && Body(settleFrames,561).SequenceEqual(Packets.ActiveQuestList(QuestCatalog.EffectiveAccepted(settled,afterSession.AcceptedQuests),settled)));
        phase("controlled-3150-settlement-repeat");
        var repeated=await step("controlled-3150-settlement-repeat",46,new byte[16],true);
        Require(!Notice(repeated,34)&&!Notice(repeated,35)&&row()==settled&&ReferenceEquals(live().CardRound,round));

        // Actual ordinary free card on C42: predict deterministic bag and
        // receipt using the already frozen original result. No card reroll.
        var cardBefore=capture();var cardInventory=CharStore.GetInventory(settled);
        Require(CharStore.PlaceInBag(settled,cardInventory,cardItem,1,out _,gear:DungeonRewards.IsEquipment(cardItem)));
        var cardState=CharStore.WriteReceivedItems(settled,settled.StateJson,cardInventory)??throw new InvalidDataException();
        var expectedCardState=JsonNode.Parse(cardState)!.AsObject();
        expectedCardState["talisman_inventory"]=JsonSerializer.SerializeToNode(CharStore.GetTalismanItems(settled));
        expectedCardState.Remove("pending_story_cards");
        expectedCardState["gold"]=checked(CharStore.GetGold(settled)+(int)cardGold);
        var nextReceipts=oldReceipts.DeepClone().AsObject();nextReceipts[key]=true;
        expectedCardState["dungeon_reward_receipts"]=nextReceipts;
        var cardAdventure=AdventureData(settled);
        var ledger=ChallengeLedger.Read((string?)cardAdventure.GetType().GetProperty("ChallengeState")!.GetValue(cardAdventure));
        foreach(var rule in ChallengeCatalog.Rules)if(rule.Kind=="gain gold")ledger.Add(rule,checked((int)cardGold));
        var cardNextAdventure=typeof(CharStore).GetMethod("WithLedger",SP)!.Invoke(null,[cardAdventure,ledger])!;
        var expectedCardGlobals=ExpectedGlobals(cardBefore,settled,cardNextAdventure);
        byte[][] returnFrames;
        if(recoverOnSelect)
        {
            phase("controlled-3150-pending-recovery-list");
            Require((await step("controlled-3150-pending-recovery-list",7,[],false)).Any(f=>f[0]==1&&Opcode(f)==7)&&current(capture())==null);
            var listed=row();var afterList=capture();
            SameOther(cardBefore,afterList,settled,listed);
            Require(listed==settled&&afterList.Revision==cardBefore.Revision&&JsonNode.DeepEquals(JsonNode.Parse(afterList.Globals),JsonNode.Parse(cardBefore.Globals)));
            phase("controlled-3150-pending-recovery-role");
            returnFrames=await step("controlled-3150-pending-recovery-role",4,[0,0],false);
        }
        else
        {
            phase("controlled-3150-actual-card-return");
            returnFrames=await step("controlled-3150-actual-card-return",42,[],false);
        }
        var returned=row();var cardAfter=capture();var home=live();
        var returnedBag=Bag(settled);Add(returnedBag,cardItem,1);
        Require((recoverOnSelect?Reply(returnFrames,4):Reply(returnFrames,42)&&Notice(returnFrames,23)
            && (home.Town,home.Area,home.X,home.Y,home.Dir)==origin)&&home.Phase=="Town"&&home.Account==cleared.AccountId
            && Ready3150(returned)&&cardAfter.Revision==cardBefore.Revision+1
            && CharStore.GetGold(returned)==checked(CharStore.GetGold(settled)+(int)cardGold)
            && CharStore.GetExp(returned)==CharStore.GetExp(settled)&&SameBag(returnedBag,returned)
            && CharStore.GetFatigue(returned)==CharStore.GetFatigue(settled)
            && !Notice(returnFrames,34)&&!Notice(returnFrames,35)&&!Notice(returnFrames,31));
        phase("controlled-3150-card-effects");
        SameOther(cardBefore,cardAfter,settled,returned);
        Require(JsonNode.DeepEquals(expectedCardState,State(returned))
            && JsonNode.DeepEquals(expectedCardGlobals,JsonNode.Parse(cardAfter.Globals))
            && JsonNode.DeepEquals(State(returned)["dungeon_reward_receipts"],nextReceipts)
            && Empty(State(returned),"pending_story_cards")&&Empty(State(returned),"pending_story_card_mail"));

        phase("controlled-3150-ready-reselect");
        Require((await step("controlled-3150-ready-reselect-list",7,[],false)).Any(f=>f[0]==1&&Opcode(f)==7)&&current(capture())==null);
        Require(Reply(await step("controlled-3150-ready-reselect-role",4,[0,0],false),4));
        var handBefore=row();var handBeforePhysical=capture();
        Require(live().Account==cleared.AccountId&&live().Selected?.Id==cleared.Id&&live().Phase=="Town"
            && Ready3150(handBefore)&&JsonNode.DeepEquals(State(handBefore),State(returned))
            && (handBefore with {StateJson=returned.StateJson})==returned);
        if(observe3151Accept)
        {
            // The same real current role has cleared and returned from
            // 3150 but has not yet handed it in. The original prerequisite
            // must reject the next ordinary task without changing any row.
            const uint next=3151;
            Require(!recoverOnSelect&&!CharStore.GetCompletedQuests(handBefore).Contains(id)
                && !QuestCatalog.RequirementsMet(handBefore,next)
                && !QuestCatalog.CanAccept(handBefore,next,game.Activities)
                && !CharStore.GetAcceptedQuests(handBefore).Contains(next)
                && !CharStore.GetCompletedQuests(handBefore).Contains(next)
                && !CharStore.WisdomReady(handBefore,next));
            phase("controlled-3151-prerequisite-denied");
            var denied=await step("controlled-3151-prerequisite-denied",31,quest(31,next),true);
            var deniedReply=denied.Single(f=>f[0]==1&&Opcode(f)==31);
            Require(deniedReply.Length==19&&deniedReply[15]==0
                && deniedReply[16..].SequenceEqual(new byte[]{0,20,0})
                && row()==handBefore&&!Notice(denied,561)&&!Notice(denied,21));
        }
        // The original 3150 has three fixed ordinary equipment awards, not
        // a choice reward, account material, or another map completion.
        var reward=QuestRewards.Resolve(handBefore,id,0)??throw new InvalidDataException();
        Require(reward.Items.Count==3&&reward.Items.All(x=>x.Count==1&&QuestRewards.IsEquipment(x.Item)&&EquipmentMetadata.Rarity(x.Item)!=7)
            && reward.Items.Select(x=>x.Item).Order().SequenceEqual(new long[]{20008,22006,24007})
            && EpicQuests.ParentOf(id)==0&&LevelStory.SceneFlag(id)==0&&QuestCatalog.EquipSlotBit(id)==0&&QuestCatalog.Awakening(id)==0
            && !TitleBook.Handles(id)&&!EpicQuests.IsDaily(id)&&ExpertJobs.Route(id)==null&&!PetProgress.Steps.ContainsKey(id)
            && (PetProgress.Cost(id)?.Length??0)==0&&(ExpertJobs.Cost(id)?.Length??0)==0&&QuestCollectionDrops.Get(id)==null&&!NpcQuests.Handles(id));
        // Deterministic immutable-row inventory projection only. All known
        // reward items have non-myth rarity, so no roll is called here.
        string handExpected=handBefore.StateJson;var handInv=CharStore.GetInventory(handBefore);
        object?[] handArgs=[handBefore,handInv,reward.Items,handExpected,0];
        Require((bool)typeof(CharStore).GetMethod("TryAddQuestItems",SP)!.Invoke(null,handArgs)!);
        handExpected=(string)handArgs[3]!;
        var completed=CharStore.GetCompletedQuests(handBefore).ToList();completed.Add(id);
        var accepted=CharStore.GetAcceptedQuests(handBefore).ToList();accepted.RemoveAll(q=>q==id||EpicQuests.RequiredSubs(id).Contains(q));
        EpicQuests.AddNextSteps(accepted,completed);
        handExpected=(string)typeof(CharStore).GetMethod("WithInventory",SP)!.Invoke(null,[handExpected,handInv])!;
        if(reward.Gold!=0)handExpected=(string)typeof(CharStore).GetMethod("WithGold",SP)!.Invoke(null,
            [handExpected,checked(CharStore.GetGold(handBefore)+(int)reward.Gold)])!;
        handExpected=(string)typeof(CharStore).GetMethod("WithAcceptedQuests",SP)!.Invoke(null,[handExpected,accepted])!;
        handExpected=(string)typeof(CharStore).GetMethod("WithCompletedQuests",SP)!.Invoke(null,[handExpected,completed])!;
        var handRoot=JsonNode.Parse(handExpected)!.AsObject();
        foreach(string progress in new[]{"npc_quest_ready","epic_hunt_counts","quest_hunt_ready","wisdom_map_ready","quest_clear_counts","quest_last_clear_day"})
            (handRoot[progress] as JsonObject)?.Remove(id.ToString());
        uint questXp=store.GrowthContractExp(handBefore,reward.Exp,quest:true);
        handExpected=handRoot.ToJsonString();int handLevel=handBefore.Level;ulong handTotal=CharStore.GetExp(handBefore);
        if(questXp>0){var gain=Gain(handExpected,questXp);handLevel=gain.Level;handTotal=gain.Exp;handExpected=WithExp(handExpected,handTotal,handLevel);}
        if(questXp!=0||reward.Gold!=0||reward.Items.Count!=0)
        {
            int nextLevel=QuestCatalog.NextStoryLevel(handBefore with {StateJson=handExpected,Level=handLevel},id);
            if(nextLevel>handLevel&&CharStore.TotalExpForLevel(nextLevel)>handTotal)
            {
                handLevel=nextLevel;handTotal=CharStore.TotalExpForLevel(nextLevel);
                handExpected=WithExp(handExpected,handTotal,handLevel);
            }
        }
        var handProgressBefore=store.AdventureFor(handBefore.AccountId);
        Require(live().AdventureOwner==handBefore.Id&&live().Adventure==handProgressBefore);
        phase("controlled-3150-actual-hand-in");
        var handFrames=await step("controlled-3150-actual-hand-in",34,quest(34,id),false);
        var finished=row();var handAfter=capture();var handBag=Bag(handBefore);
        foreach(var item in reward.Items)Add(handBag,item.Item,item.Count);
        Require(Reply(handFrames,34)&&handAfter.Revision==handBeforePhysical.Revision+1
            && CharStore.GetCompletedQuests(finished).SequenceEqual(completed)
            && CharStore.GetAcceptedQuests(finished).SequenceEqual(accepted)
            && !CharStore.WisdomReady(finished,id)&&handLevel==finished.Level&&CharStore.GetExp(finished)==handTotal
            && CharStore.GetGold(finished)==checked(CharStore.GetGold(handBefore)+(int)reward.Gold)
            && SameBag(handBag,finished)&&CharStore.GetFatigue(finished)==CharStore.GetFatigue(handBefore)
            && JsonNode.DeepEquals(State(finished),JsonNode.Parse(handExpected))
            && JsonNode.DeepEquals(State(finished)["dungeon_reward_receipts"],nextReceipts));
        SameOther(handBeforePhysical,handAfter,handBefore,finished);
        Require(JsonNode.DeepEquals(JsonNode.Parse(handAfter.Globals),JsonNode.Parse(handBeforePhysical.Globals)));
        var handProgressHash=Observe3150HandInProgress(store,live(),finished,handProgressBefore,handFrames);
        phase("controlled-3150-repeat-hand-in");
        var repeatHandFrames=await step("controlled-3150-repeat-hand-in",34,quest(34,id),true);
        Require(Reply(repeatHandFrames,34,false)&&!Notice(repeatHandFrames,1337));
        phase("controlled-3150-next-owner-reselect");
        Require((await step("controlled-3150-next-owner-list",7,[],false)).Any(f=>f[0]==1&&Opcode(f)==7)&&current(capture())==null);
        Require(Reply(await step("controlled-3150-next-owner-role",4,[0,0],false),4));
        var final=row();
        Require(JsonNode.DeepEquals(State(final),State(finished))&&(final with {StateJson=finished.StateJson})==finished
            && CharStore.GetAcceptedQuests(final).Count==0&&QuestCatalog.RequirementsMet(final,3151)
            && QuestCatalog.CharacterEligible(final,3151)&&QuestCatalog.CanAccept(final,3151,game.Activities)
            && QuestCatalog.Available(final,game.Activities).Contains(3151u)&&!CharStore.GetCompletedQuests(final).Contains(3151u));
        object? nextAcceptance=null;
        object? nextEntry=null;
        if(observe3151Accept)
        {
            // Only the actual newly completed, selected original role above.
            // Observe ordinary acceptance/reselection; do not enter a dungeon.
            const uint next=3151;
            var priorPhysical=capture();
            var priorSession=live();
            Require(!recoverOnSelect&&priorSession.Account==final.AccountId&&priorSession.Selected?.Id==final.Id
                && priorSession.Phase=="Town"&&CharStore.GetCompletedQuests(final).Contains(id)
                && CharStore.GetAcceptedQuests(final).Count==0&&!CharStore.WisdomReady(final,next));
            var acceptedState=State(final);acceptedState["accepted_quests"]=new JsonArray(next);
            phase("controlled-3151-actual-accept");
            var acceptFrames=await step("controlled-3151-actual-accept",31,quest(31,next),false);
            var acceptedNext=row();var acceptPhysical=capture();
            Require(Reply(acceptFrames,31)&&acceptPhysical.Revision==priorPhysical.Revision+1
                && JsonNode.DeepEquals(State(acceptedNext),acceptedState)
                && acceptedNext.Level==final.Level&&!CharStore.WisdomReady(acceptedNext,next)
                && CharStore.GetAcceptedQuests(acceptedNext).SequenceEqual(new[]{next})
                && !CharStore.GetCompletedQuests(acceptedNext).Contains(next));
            SameOther(priorPhysical,acceptPhysical,final,acceptedNext);
            Require(JsonNode.DeepEquals(JsonNode.Parse(acceptPhysical.Globals),JsonNode.Parse(priorPhysical.Globals)));
            phase("controlled-3151-repeat-accept");
            var repeatFrames=await step("controlled-3151-repeat-accept",31,quest(31,next),true);
            Require(Reply(repeatFrames,31)&&row()==acceptedNext);
            phase("controlled-3151-reselect-list");
            Require((await step("controlled-3151-reselect-list",7,[],false)).Any(f=>f[0]==1&&Opcode(f)==7)
                && current(capture())==null);
            phase("controlled-3151-reselect-role");
            var selectFrames=await step("controlled-3151-reselect-role",4,[0,0],false);
            var reselected=row();var finalPhysical=capture();var finalLive=live();
            Require(Reply(selectFrames,4)&&finalLive.Phase=="Town"&&finalLive.Account==final.AccountId
                && finalLive.Selected?.Id==final.Id&&reselected==acceptedNext
                && finalPhysical.Revision==acceptPhysical.Revision
                && finalPhysical.Characters.SequenceEqual(acceptPhysical.Characters)
                && finalPhysical.Accounts.SequenceEqual(acceptPhysical.Accounts)
                && finalPhysical.Documents.SequenceEqual(acceptPhysical.Documents)
                && JsonNode.DeepEquals(JsonNode.Parse(finalPhysical.Globals),JsonNode.Parse(acceptPhysical.Globals)));
            nextAcceptance=new {Quest=next,PredecessorDenied=1,ActualAccept=1,RepeatZero=1,Reselect=1,NoEntry=!observe3151Entry,
                ExactPhysical=true,AcceptOps=Keys(acceptFrames),RepeatOps=Keys(repeatFrames),ReselectOps=Keys(selectFrames)};
            if(observe3151Entry)
            {
                Require(area!=null);
                nextEntry=await Observe3151FirstRoomAsync(row,live,capture,step,area!,phase,reselected,observe3151Adjacent,move);
            }
        }
        return new {ActualTerminal=1,Settled=1,Card=1,Returned=1,ReadyReselect=1,HandIn=1,RepeatZero=2,NextAvailable=3151,NextAcceptance=nextAcceptance,NextEntry=nextEntry,RecoveredOnSelect=recoverOnSelect,PreClearLevel=cleared.Level,CardPoolSha256=currentPoolHash,
            NoGroundPickup=true,NoPaidCardClaim=true,ExactSettlementProjection=true,ExactCardProjection=true,ExactHandInProjection=true,
            ClearBasis=basis,ClearExperience=expectedClear,QuestExperience=handTotal-CharStore.GetExp(handBefore),RewardCount=reward.Items.Count,
            FreeCardWireExact=true,PlayResultBodyLength=Body(settleFrames,34).Length,
            SettlementOps=Keys(settleFrames),ReturnOps=Keys(returnFrames),HandInProgressSha256=handProgressHash,HandInOps=Keys(handFrames)};
    }

    // Disconnect/deselection recovery is an independently generated current
    // original run, not the settled fixture. A true boss readiness may be
    // durable although no current clear or card receipt exists. Observe the
    // actual original C7/C4/C34 result without creating any settlement.
    static async Task<object> Observe3150ReadyRecoveryAsync(CharStore store,GameServer game,Func<CharRow> row,
        Func<GameSession> live,Func<Physical> capture,Func<Physical,GameSession?> current,
        Func<string,ushort,byte[],bool,Task<byte[][]>> step,Func<ushort,uint,byte[]> quest,Action<string> phase)
    {
        const uint id=3150;
        const BindingFlags SP=BindingFlags.Static|BindingFlags.NonPublic;
        JsonObject State(CharRow r)=>JsonNode.Parse(r.StateJson)!.AsObject();
        bool Ready3150(CharRow r)=>CharStore.GetAcceptedQuests(r).SequenceEqual(new[]{id})
            && !CharStore.GetCompletedQuests(r).Contains(id)&&CharStore.WisdomReady(r,id)&&CharStore.QuestRemaining(r,id)==0;
        bool Empty(JsonObject o,string key)=>o[key] is null||o[key] is JsonObject {Count:0};
        (int Level,ulong Exp) Gain(string state,ulong amount)=>
            (ValueTuple<int,ulong>)typeof(CharStore).GetMethod("AddExpToState",SP)!.Invoke(null,[state,amount])!;
        string WithExp(string state,ulong exp,int level)=>(string)typeof(CharStore).GetMethod("WithExpAndLevel",SP)!.Invoke(null,[state,exp,level])!;
        void SameOther(Physical old,Physical after,CharRow prior,CharRow actual)
        {
            Require(old.Accounts.SequenceEqual(after.Accounts)&&old.Documents.SequenceEqual(after.Documents)
                && old.Characters.Length==1&&after.Characters.Length==1
                && JsonSerializer.Deserialize<CharRow>(old.Characters[0])==prior
                && JsonSerializer.Deserialize<CharRow>(after.Characters[0])==actual
                && (prior with {Level=actual.Level,StateJson=actual.StateJson})==actual);
        }
        var cleared=row();var active=live();var clearedState=State(cleared);var terminalPhysical=capture();
        long ticks=active.DungeonEnteredAt.UtcTicks;
        long previous=clearedState["story_clear_entry"]!.GetValue<long>();
        var nextReceipts=clearedState["dungeon_reward_receipts"]!.DeepClone().AsObject();
        Require(active.Account==cleared.AccountId&&active.Selected?.Id==cleared.Id&&active.Phase=="Dungeon"
            && active.DungeonId==8&&active.SirocoChainQuest==id&&active.MapId==76176&&active.Kills==26
            && active.SettlementStarted&&!active.SettlementPublished&&Ready3150(cleared)
            && GameServer.StoryRoomCleared(active,76176)&&StoryScene.EndConfirmed(active)
            && ticks>previous&&nextReceipts[$"card:{ticks}"]==null&&Empty(clearedState,"pending_story_cards")
            && Empty(clearedState,"pending_story_card_mail")&&active.CardRound==null&&!active.FreeCardClaimed);
        void Unchanged(Physical old,CharRow prior)
        {
            var after=capture();var actual=row();
            SameOther(old,after,prior,actual);
            Require(actual==prior&&after.Revision==old.Revision
                && JsonNode.DeepEquals(JsonNode.Parse(after.Globals),JsonNode.Parse(old.Globals)));
        }
        phase("controlled-3150-ready-recovery-list");
        var list=await step("controlled-3150-ready-recovery-list",7,[],false);
        Require(list.Any(f=>f[0]==1&&Opcode(f)==7)&&current(capture())==null
            && !Notice(list,34)&&!Notice(list,35));
        Unchanged(terminalPhysical,cleared);
        phase("controlled-3150-ready-recovery-role");
        var selected=await step("controlled-3150-ready-recovery-role",4,[0,0],false);
        Require(!Notice(selected,34)&&!Notice(selected,35));
        Unchanged(terminalPhysical,cleared);
        if(!Reply(selected,4))
        {
            Require(Reply(selected,4,false)&&current(capture())==null);
            Console.WriteLine("CSHARP_CONTROLLED_3150_READY_RECOVERY_OUTCOME reselect=0 handin=0 no-current-card=1");
            return new {Reselect=0,HandIn=0,NoCurrentCard=1};
        }
        var handBefore=row();var handBeforePhysical=capture();
        Require(live().Account==cleared.AccountId&&live().Selected?.Id==cleared.Id&&live().Phase=="Town"&&Ready3150(handBefore));
        // The original 3150 has three fixed ordinary equipment awards, not
        // a choice reward, account material, or another map completion.
        var reward=QuestRewards.Resolve(handBefore,id,0)??throw new InvalidDataException();
        Require(reward.Items.Count==3&&reward.Items.All(x=>x.Count==1&&QuestRewards.IsEquipment(x.Item)&&EquipmentMetadata.Rarity(x.Item)!=7)
            && reward.Items.Select(x=>x.Item).Order().SequenceEqual(new long[]{20008,22006,24007})
            && EpicQuests.ParentOf(id)==0&&LevelStory.SceneFlag(id)==0&&QuestCatalog.EquipSlotBit(id)==0&&QuestCatalog.Awakening(id)==0
            && !TitleBook.Handles(id)&&!EpicQuests.IsDaily(id)&&ExpertJobs.Route(id)==null&&!PetProgress.Steps.ContainsKey(id)
            && (PetProgress.Cost(id)?.Length??0)==0&&(ExpertJobs.Cost(id)?.Length??0)==0&&QuestCollectionDrops.Get(id)==null&&!NpcQuests.Handles(id));
        // Deterministic immutable-row inventory projection only. All known
        // reward items have non-myth rarity, so no roll is called here.
        string handExpected=handBefore.StateJson;var handInv=CharStore.GetInventory(handBefore);
        object?[] handArgs=[handBefore,handInv,reward.Items,handExpected,0];
        Require((bool)typeof(CharStore).GetMethod("TryAddQuestItems",SP)!.Invoke(null,handArgs)!);
        handExpected=(string)handArgs[3]!;
        var completed=CharStore.GetCompletedQuests(handBefore).ToList();completed.Add(id);
        var accepted=CharStore.GetAcceptedQuests(handBefore).ToList();accepted.RemoveAll(q=>q==id||EpicQuests.RequiredSubs(id).Contains(q));
        EpicQuests.AddNextSteps(accepted,completed);
        handExpected=(string)typeof(CharStore).GetMethod("WithInventory",SP)!.Invoke(null,[handExpected,handInv])!;
        if(reward.Gold!=0)handExpected=(string)typeof(CharStore).GetMethod("WithGold",SP)!.Invoke(null,
            [handExpected,checked(CharStore.GetGold(handBefore)+(int)reward.Gold)])!;
        handExpected=(string)typeof(CharStore).GetMethod("WithAcceptedQuests",SP)!.Invoke(null,[handExpected,accepted])!;
        handExpected=(string)typeof(CharStore).GetMethod("WithCompletedQuests",SP)!.Invoke(null,[handExpected,completed])!;
        var handRoot=JsonNode.Parse(handExpected)!.AsObject();
        foreach(string progress in new[]{"npc_quest_ready","epic_hunt_counts","quest_hunt_ready","wisdom_map_ready","quest_clear_counts","quest_last_clear_day"})
            (handRoot[progress] as JsonObject)?.Remove(id.ToString());
        uint questXp=store.GrowthContractExp(handBefore,reward.Exp,quest:true);
        handExpected=handRoot.ToJsonString();int handLevel=handBefore.Level;ulong handTotal=CharStore.GetExp(handBefore);
        if(questXp>0){var gain=Gain(handExpected,questXp);handLevel=gain.Level;handTotal=gain.Exp;handExpected=WithExp(handExpected,handTotal,handLevel);}
        if(questXp!=0||reward.Gold!=0||reward.Items.Count!=0)
        {
            int nextLevel=QuestCatalog.NextStoryLevel(handBefore with {StateJson=handExpected,Level=handLevel},id);
            if(nextLevel>handLevel&&CharStore.TotalExpForLevel(nextLevel)>handTotal)
            {
                handLevel=nextLevel;handTotal=CharStore.TotalExpForLevel(nextLevel);
                handExpected=WithExp(handExpected,handTotal,handLevel);
            }
        }
        var handProgressBefore=store.AdventureFor(handBefore.AccountId);
        Require(live().AdventureOwner==handBefore.Id&&live().Adventure==handProgressBefore);
        phase("controlled-3150-ready-recovery-hand-in");
        var handFrames=await step("controlled-3150-ready-recovery-hand-in",34,quest(34,id),false);
        if(!Reply(handFrames,34))
        {
            Require(Reply(handFrames,34,false));Unchanged(handBeforePhysical,handBefore);
            Console.WriteLine("CSHARP_CONTROLLED_3150_READY_RECOVERY_OUTCOME reselect=1 handin=0 no-current-card=1");
            return new {Reselect=1,HandIn=0,NoCurrentCard=1};
        }
        var finished=row();var handAfter=capture();var handBag=Bag(handBefore);
        foreach(var item in reward.Items)Add(handBag,item.Item,item.Count);
        Require(Reply(handFrames,34)&&handAfter.Revision==handBeforePhysical.Revision+1
            && CharStore.GetCompletedQuests(finished).SequenceEqual(completed)
            && CharStore.GetAcceptedQuests(finished).SequenceEqual(accepted)
            && !CharStore.WisdomReady(finished,id)&&handLevel==finished.Level&&CharStore.GetExp(finished)==handTotal
            && CharStore.GetGold(finished)==checked(CharStore.GetGold(handBefore)+(int)reward.Gold)
            && SameBag(handBag,finished)&&CharStore.GetFatigue(finished)==CharStore.GetFatigue(handBefore)
            && JsonNode.DeepEquals(State(finished),JsonNode.Parse(handExpected))
            && JsonNode.DeepEquals(State(finished)["dungeon_reward_receipts"],nextReceipts));
        SameOther(handBeforePhysical,handAfter,handBefore,finished);
        Require(JsonNode.DeepEquals(JsonNode.Parse(handAfter.Globals),JsonNode.Parse(handBeforePhysical.Globals)));
        var handProgressHash=Observe3150HandInProgress(store,live(),finished,handProgressBefore,handFrames);
        phase("controlled-3150-ready-recovery-repeat-hand-in");
        var repeatHandFrames=await step("controlled-3150-repeat-hand-in",34,quest(34,id),true);
        Require(Reply(repeatHandFrames,34,false)&&!Notice(repeatHandFrames,1337));
        phase("controlled-3150-ready-recovery-next-reselect");
        Require((await step("controlled-3150-ready-recovery-next-list",7,[],false)).Any(f=>f[0]==1&&Opcode(f)==7)&&current(capture())==null);
        Require(Reply(await step("controlled-3150-ready-recovery-next-role",4,[0,0],false),4));
        var final=row();
        Require(JsonNode.DeepEquals(State(final),State(finished))&&(final with {StateJson=finished.StateJson})==finished
            && CharStore.GetAcceptedQuests(final).Count==0&&QuestCatalog.RequirementsMet(final,3151)
            && QuestCatalog.CharacterEligible(final,3151)&&QuestCatalog.CanAccept(final,3151,game.Activities)
            && QuestCatalog.Available(final,game.Activities).Contains(3151u)&&!CharStore.GetCompletedQuests(final).Contains(3151u));
        Require(State(final)["story_clear_entry"]?.GetValue<long>()==previous
            && JsonNode.DeepEquals(State(final)["dungeon_reward_receipts"],nextReceipts)
            && Empty(State(final),"pending_story_cards")&&Empty(State(final),"pending_story_card_mail")
            && !Notice(handFrames,34)&&!Notice(handFrames,35));
        Console.WriteLine("CSHARP_CONTROLLED_3150_READY_RECOVERY_OUTCOME reselect=1 handin=1 no-current-card=1");
        return new {Reselect=1,HandIn=1,NoCurrentCard=1,NextAvailable=3151,RepeatZero=1,
            QuestExperience=handTotal-CharStore.GetExp(handBefore),RewardCount=reward.Items.Count,
            HandInProgressSha256=handProgressHash,HandInOps=handFrames.Select(f=>new[]{(int)f[0],(int)Opcode(f)}).ToArray()};
    }

    // Read-only provider metadata: exact current source rule subset,
    // no random draws, new drops, gameplay effects, or base route fallback.
    sealed record EventProvider(HashSet<long> Items,int GoldBase,int GoldRange,object Facts);
    static EventProvider ObserveEventProvider(GameServer game,GameSession live,CharRow row,
        ushort actor,uint code,byte level,byte wireType,bool wholeCell=false,bool middleCells=false,bool finalCells=false,Action<string>? providerPhase=null)
    {
        const BindingFlags StaticPrivate=BindingFlags.Static|BindingFlags.NonPublic;
        const BindingFlags InstancePrivate=BindingFlags.Instance|BindingFlags.NonPublic;
        bool terminalBoss=finalCells&&live.MapId==76176;
        // Original Packets.LoadExtendedQuestRooms replaces the base epic
        // map 76175. Only actual actor426/code12 has level14; all other
        // proven final and middle original placements remain level15.
        bool overlay14=finalCells&&live.MapId==76175&&actor==426&&code==12;
        void ProviderPhase(string step)=>providerPhase?.Invoke("controlled-3150-terminal-provider-"+(terminalBoss?"boss":code==12?"book":"pure")+"-"+step);
        ProviderPhase("identity");
        Require(live.DungeonId==8&&(finalCells?live.MapId is 76175 or 76176:middleCells?live.MapId is 76173 or 76174:live.MapId==76172)
            && live.SirocoChainQuest==3150&&live.Phase=="Dungeon"&&live.PartyId==0&&live.DungeonDifficulty==0
            && (wholeCell?row.Level<70:row.Level<17)
            && (wholeCell?(finalCells?(terminalBoss?actor==429&&code==62523:code is 4 or 7 or 12)
                :middleCells?(code is 7 or 11 or 13 or 5002 or 5003):(code is 4 or 7))
                && Packets.BaseRoomMonsters(live.MapId).Any(m=>m.Item1==actor&&m.Item2==code&&m.Item3==level&&m.Item4==wireType&&m.Item5!=1)
                :actor==404&&code==4)
            && level==(overlay14?14:15)&&wireType==(terminalBoss?3:0)&&!Packets.IsExtendedFriend(live.MapId,actor)
            && Packets.IsRoomBossActor(live.MapId,actor)==terminalBoss&&GmPanelRates.World==100&&GmPanelRates.Equipment==100);
        // The original C39 also calls BrokenJarDrop03, RollDust and
        // EnemyGround's optional MOD coins. Prove these providers disabled
        // before the event, not merely absent from one random outcome.
        ProviderPhase("modifiers");
        Require(!game.Activities.Read().MasterEnabled
            && (ModCatalog.Data.Coins is not {} coins || coins.Values.All(coin=>coin.DropPerTenThousand<=0)));
        ProviderPhase("grade-jewel");
        Require((bool)typeof(GameServer).GetMethod("IsStoryDropRoom",StaticPrivate)!.Invoke(null,[live])!
            && (int)typeof(GameServer).GetMethod("StoryDropGrade",StaticPrivate)!.Invoke(null,[live.MapId,actor,code,wireType])! == (terminalBoss?3:0)
            && !(bool)typeof(GameServer).GetMethod("EligibleJewelPouch",InstancePrivate)!.Invoke(game,[live])!);
        ProviderPhase("extra-zero");
        var type=typeof(DungeonRewards);
        var independent=(System.Collections.IDictionary)type.GetField("IndependentByMonster",StaticPrivate)!.GetValue(null)!;
        var books=(System.Collections.IDictionary)type.GetField("StoryBookSources",StaticPrivate)!.GetValue(null)!;
        var fragment=type.GetMethod("StoryFragmentAt",StaticPrivate)!.Invoke(null,[code,live.MapId])!;
        Require((long)fragment.GetType().GetProperty("Id")!.GetValue(fragment)! == 0
            && !(bool)type.GetMethod("StoryInvitationSource",StaticPrivate)!.Invoke(null,[live.DungeonId,3150u,live.MapId,code])!);
        // Exact source dictionary membership/weights; observe current actual
        // generated loot once, never invoke a second RNG draw to force a drop.
        var extraItems=new HashSet<long>();
        int bookSourceCount=0,independentSourceCount=0;
        ProviderPhase("book-source");
        bool bookExpected=finalCells&&(code is 12 or 62523);
        if(bookExpected)
        {
            var sources=(Array)books[(false,code)]!;
            Require(sources.Length==1);
            var sourceBook=sources.GetValue(0)!;
            Require((int)sourceBook.GetType().GetProperty("Rate")!.GetValue(sourceBook)! == 2300
                && (int)sourceBook.GetType().GetProperty("Pool")!.GetValue(sourceBook)! == 0
                && !(bool)type.GetMethod("BookScenery",StaticPrivate)!.Invoke(null,[live.MapId,code])!
                && !(bool)type.GetMethod("NonCombatSlot",StaticPrivate)!.Invoke(null,[live.MapId,code])!);
            ProviderPhase("book-pool");
            var pools=(Array)type.GetField("StoryBookPools",StaticPrivate)!.GetValue(null)!;
            var pool=pools.GetValue(0)!;
            Require((int)pool.GetType().GetField("Item1")!.GetValue(pool)! == 100000);
            var choices=(Array)pool.GetType().GetField("Item2")!.GetValue(pool)!;
            Require(choices.Length==8);
            ProviderPhase("book-choices");
            foreach(var choice in choices)
            {
                long item=(long)choice!.GetType().GetProperty("Item")!.GetValue(choice)!;
                int bookWeight=(int)choice.GetType().GetProperty("Weight")!.GetValue(choice)!;
                Require(item is >=10149045 and <=10149052&&bookWeight==12500&&extraItems.Add(item));
            }
            Require(extraItems.Count==8);bookSourceCount=1;
        }
        else Require(!books.Contains((false,code)));
        ProviderPhase("independent");
        if(terminalBoss)
        {
            var rows=(Array)independent[code]!;
            Require(rows.Length==1);
            var independentRow=rows.GetValue(0)!;
            Require((long)independentRow.GetType().GetProperty("Id")!.GetValue(independentRow)! == 3604
                && Enumerable.Range(0,5).All(i=>(int)independentRow.GetType().GetProperty("R"+i)!.GetValue(independentRow)! == 150)
                && !(bool)type.GetMethod("NonCombatSlot",StaticPrivate)!.Invoke(null,[live.MapId,code])!
                && extraItems.Add(3604));
            independentSourceCount=1;
            ProviderPhase("growth-seeds");
            Require((int)typeof(GameServer).GetMethod("OriginalGrowthDrop",StaticPrivate)!.Invoke(null,[live])! == 0
                && (int)typeof(GameServer).GetMethod("MetroQuestSeeds",StaticPrivate)!.Invoke(null,[live])! == 0);
        }
        else Require(!independent.Contains(code));
        // AppendIndependentMaterials has its own disjoint original code
        // list; the exact ordinary placements here never qualify.
        ProviderPhase("quest-zero");
        Require((finalCells?(code is 4 or 7 or 12 or 62523):middleCells?(code is 7 or 11 or 13 or 5002 or 5003):(code is 4 or 7))
            && QuestCollectionDrops.Get(3150)==null&&EpicQuests.GetHunt(3150)==null);

        ProviderPhase("pure-table");
        using var raw=type.Assembly.GetManifestResourceStream("FreshRoot.story-drops.json.gz")!;
        using var gzip=new System.IO.Compression.GZipStream(raw,System.IO.Compression.CompressionMode.Decompress);
        using var doc=JsonDocument.Parse(gzip);
        var source=doc.RootElement;
        int[][] Matrix(string key)=>source.GetProperty(key).Deserialize<int[][]>()!;
        var range=Matrix("Ranges")[level-1];
        var gold=Matrix("Gold")[level-1];
        var min=Math.Max(1,level-range[1]);var end=level+range[2];
        var gear=Matrix("Gear").Where(r=>r[1]>=min&&r[1]<end).ToArray();
        var stacks=Matrix("Stacks").Where(r=>r[1]>=min&&r[1]<end).ToArray();
        var materialRows=((int Item,int Min,int Max,int Rate)[])type.GetField("StoryMaterials",StaticPrivate)!.GetValue(null)!;
        var materials=materialRows.Where(r=>r.Min<=level&&r.Max>=level)
            .Select(r=>new {r.Item,r.Min,r.Max,r.Rate}).ToArray();
        var rules=new {Rates=Matrix("Rates").Single(r=>r[0]<=level&&r[1]>=level),
            Rarity=source.GetProperty("Rarity").Deserialize<int[]>(),Type=source.GetProperty("Type").Deserialize<double[]>(),
            Difficulty=source.GetProperty("Difficulty").Deserialize<double[]>(),Party=source.GetProperty("Party").Deserialize<double[]>(),
            Gold=gold,Range=range,Gear=gear,Stacks=stacks};
        var weight=type.GetMethod("CommonStackWeight",StaticPrivate)!;
        var weights=stacks.Select(r=>new {Item=r[0],Weight=(int)weight.Invoke(null,[r[0]])!}).ToArray();
        var ids=gear.Select(r=>(long)r[0]).Concat(stacks.Select(r=>(long)r[0]))
            .Concat(materials.Select(r=>(long)r.Item)).ToHashSet();
        var frozen=JsonNode.Parse(File.ReadAllText("apps/native-host/resources/native-entry/ordinary8-source-catalog.json"))!.AsObject();
        // Pure table equality only; the base catalog's maps, actor registry,
        // story eligibility and independent tables must never grant entry.
        string Fingerprint<T>(T value)=>Convert.ToHexString(System.Security.Cryptography.SHA256.HashData(JsonSerializer.SerializeToUtf8Bytes(value))).ToLowerInvariant();
        if(overlay14)
        {
            // Independent fixed fd72 original level14 snapshot, exported
            // directly from story-drops.json.gz, CommonStackWeight,
            // WorldMaterials.Pvf.cs and equipment-repair.json. Do not borrow
            // the level15 base descriptor for this overridden actor.
            Require(gear.Length==357&&stacks.Length==6&&materials.Length==6&&ids.Count==369
                && Fingerprint(rules)=="df12b7165dc1c0789672906b8062331a30b6e20d936d2ddd510525a80d99760b"
                && Fingerprint(weights)=="191a54aab895d4ef532360049a190e9e30221a397b796342e214dd39e28dc777"
                && Fingerprint(materials)=="92bde10968311ea62b5cf9bb50435ee207ce43e6cd3f1bf399a9c80182498568");
            ProviderPhase("item-metadata");
            var actualMetadata=ids.Order().Select(id=>new {Item=id,Durability=RepairCatalog.MaxDurability(checked((int)id))}).ToArray();
            Require(Fingerprint(actualMetadata)=="b1236693cf4797c1bf16e162d0497d8fb2bffa656bc75e9005502f3bef0e1536");
        }
        else
        {
            Require(JsonNode.DeepEquals(frozen["Rules"],JsonSerializer.SerializeToNode(rules))
                && JsonNode.DeepEquals(frozen["StackWeights"],JsonSerializer.SerializeToNode(weights))
                && JsonNode.DeepEquals(frozen["WorldMaterials"],JsonSerializer.SerializeToNode(materials)));
            ProviderPhase("item-metadata");
            var frozenItems=frozen["Items"]!.AsArray().ToDictionary(n=>n!["Item"]!.GetValue<long>());
            Require(ids.All(id=>frozenItems.TryGetValue(id,out var node)
                && node!["Durability"]!.GetValue<int>()==RepairCatalog.MaxDurability(checked((int)id))));
        }
        var rulesHash=Fingerprint(rules);
        int pureItemCount=ids.Count;
        ids.UnionWith(extraItems);
        return new(ids,gold[1],gold[2],new {Map=live.MapId,Level=level,Grade=terminalBoss?3:0,Solo=true,
            PureRuleTableEqual=true,StaticMaterialTableEqual=true,StaticItemMetadataEqual=true,RulesSha256=rulesHash,
            GearRows=gear.Length,StackRows=stacks.Length,MaterialRows=materials.Length,ItemCount=ids.Count,
            ExtraProviderZero=extraItems.Count==0,BookSources=bookSourceCount,IndependentSources=independentSourceCount,PureItemCount=pureItemCount,ExtraItemCount=extraItems.Count,
            ModifiersDisabled=true,QuestCollectionZero=true,EpicHuntZero=true,AdventureMonsterZero=true});
    }

    static object ObserveEventEffects(EventProvider provider,Physical before,Physical after,
        CharRow oldRow,CharRow newRow,ulong expectedXp,GameSession live,string? adventureWireSha256,
        bool adventureProgressOnly=true,bool wearAllowed=true,bool duplicateWireProven=true,bool middleCells=false,bool terminalReady=false,IReadOnlySet<uint>? freshGround=null)
    {
        const BindingFlags StaticPrivate=BindingFlags.Static|BindingFlags.NonPublic;
        JsonObject State(CharRow row)=>JsonNode.Parse(row.StateJson)!.AsObject();
        string[] Changed(JsonObject a,JsonObject b)=>a.Select(p=>p.Key).Concat(b.Select(p=>p.Key)).Distinct()
            .Where(k=>a.ContainsKey(k)!=b.ContainsKey(k)||!JsonNode.DeepEquals(a[k],b[k])).Order().ToArray();
        var expected=(ValueTuple<int,ulong>)typeof(CharStore).GetMethod("AddExpToState",StaticPrivate)!.Invoke(null,[oldRow.StateJson,expectedXp])!;
        var expectedJson=(string)typeof(CharStore).GetMethod("WithExpAndLevel",StaticPrivate)!.Invoke(null,[oldRow.StateJson,expected.Item2,expected.Item1])!;
        var projected=JsonNode.Parse(expectedJson)!.AsObject();
        var oldState=State(oldRow);var newState=State(newRow);
        Require(before.Accounts.SequenceEqual(after.Accounts)&&before.Globals==after.Globals
            && before.Documents.SequenceEqual(after.Documents)&&before.Characters.Length==1&&after.Characters.Length==1
            && JsonSerializer.Deserialize<CharRow>(before.Characters[0])==oldRow
            && JsonSerializer.Deserialize<CharRow>(after.Characters[0])==newRow
            && (oldRow with {Level=expected.Item1,StateJson=newRow.StateJson})==newRow
            && CharStore.GetExp(newRow)==expected.Item2);
        string[] growth=Changed(oldState,projected);
        Require(growth.All(k=>k is "exp" or "level" or "skills" or "sp_spent" or "expert_job"));
        if(terminalReady)
        {
            Require(!CharStore.WisdomReady(oldRow,3150)&&CharStore.WisdomReady(newRow,3150));
            if(projected["wisdom_map_ready"] is not JsonObject)projected["wisdom_map_ready"]=new JsonObject();
            projected["wisdom_map_ready"]!["3150"]=true;
        }
        string[] rest=Changed(projected,newState);
        Require(rest.All(k=>k=="durability"));
        int wearCount=0,armorCount=0;
        if(rest.Length!=0)
        {
            var prior=projected["durability"] as JsonObject??new JsonObject();
            var actual=newState["durability"]!.AsObject();
            var wanted=prior.DeepClone().AsObject();
            var oldValues=CharStore.GetDurability(oldRow);
            foreach(var key in Changed(prior,actual))
            {
                Require(int.TryParse(key,out int number)&&number.ToString()==key
                    && (number-65536 is 11 or CharStore.OffHandSlot or >=12 and <=16));
                int part=number-65536;
                var item=CharStore.GetEquipment(oldRow).Single(e=>e.EquipSlot==part);
                int max=RepairCatalog.MaxDurability(checked((int)item.ItemId));
                int current=oldValues.TryGetValue(number,out int saved)?Math.Min(max,saved):max;
                // Exclude break/auto-repair branch from this source-only slice.
                Require(max>0&&current>1&&actual[key]!.GetValue<int>()==current-1);
                wanted[key]=current-1;wearCount++;
                if(part is >=12 and <=16)armorCount++;
            }
            Require(wearCount is >=1 and <=3&&armorCount<=1&&JsonNode.DeepEquals(wanted,actual));
            projected["durability"]=actual.DeepClone();
        }
        Require(JsonNode.DeepEquals(projected,newState)&&(wearAllowed||wearCount==0));
        long revisionDelta=after.Revision-before.Revision;
        Require(revisionDelta==(growth.Length>0?1:0)+(wearCount>0?1:0)+(terminalReady?1:0));
        foreach(var (drop,index) in live.GroundDrops.Values.Select((drop,index)=>(drop,index)))
        {
            // For terminal cells, every retained earlier ground row was
            // checked in its own event and proven unchanged; only fresh
            // current-map drops use this actor's exact provider set.
            if(freshGround!=null&&!freshGround.Contains(drop.Key))continue;
            Require((freshGround!=null?drop.Map==live.MapId:middleCells?drop.Map is 76172 or 76173 or 76174:drop.Map==76172)&&drop.Scene==2000+index&&drop.Key==200000u+drop.Scene
                && !drop.Picked&&drop.Slot==-1&&drop.Raw==null&&drop.CoinSource==null);
            if(drop.Item==0)
            {
                int low=Math.Max(1,provider.GoldBase*(100-provider.GoldRange)/100);
                int high=Math.Max(1,provider.GoldBase*(100+provider.GoldRange)/100);
                Require(drop.Count>=low&&drop.Count<=high);
            }
            else Require(provider.Items.Contains(drop.Item)&&drop.Count==1);
        }
        return new {Provider=provider.Facts,AccountsUnchanged=true,OtherRowsUnchanged=true,GlobalsUnchanged=true,
            DocumentsUnchanged=true,ExactCharacterProjection=true,ExperienceBasis=expectedXp,
            LevelChanged=oldRow.Level!=newRow.Level,SkillChanged=growth.Contains("skills"),
            SpChanged=growth.Contains("sp_spent"),ExpertChanged=growth.Contains("expert_job"),
            GrowthFields=growth.Length,DurabilityChanges=wearCount,RevisionDelta=revisionDelta,
            GroundChecked=freshGround?.Count??live.GroundDrops.Count,GroundWireExact=true,DuplicateGroundWireExact=duplicateWireProven,TerminalReady=terminalReady,
            AdventureProgressOnly=adventureProgressOnly,AdventureWireSha256=adventureWireSha256,
            NoPickup=true,NoSettlement=true};
    }

    // Observe original serializer output only. No route, room, actor or
    // entry is constructed here. The real C16 completed before this call.

    // Only reached after the original, actual 3150 hand-in, 3151 C31 and
    // fresh C4 above. This source-only observer does not plan later rooms.
    static async Task<object> Observe3151FirstRoomAsync(Func<CharRow> row,Func<GameSession> live,Func<Physical> capture,
        Func<string,ushort,byte[],bool,Task<byte[][]>> step,Func<byte,byte[]> area,Action<string> phase,CharRow accepted,
        bool observeAdjacent=false,Func<int,int,byte[]>? move=null)
    {
        const uint quest=3151,dungeon=1000,first=76181;
        JsonObject State(CharRow r)=>JsonNode.Parse(r.StateJson)!.AsObject();
        int[][] Keys(byte[][] frames)=>frames.Select(f=>new[]{(int)f[0],(int)Opcode(f)}).ToArray();
        string Hash(byte[] bytes)=>Convert.ToHexString(System.Security.Cryptography.SHA256.HashData(bytes)).ToLowerInvariant();
        byte[] Body(byte[][] frames,ushort op)
        {
            var frame=frames.Single(f=>f[0]==0&&Opcode(f)==op);
            Require(frame.Length>16&&frame[15] is 0 or 1);
            return frame[15]==1?Wire.ZlibDecompress(frame[16..]):frame[16..];
        }
        void SameOther(Physical old,Physical after,CharRow prior,CharRow actual)
        {
            Require(old.Accounts.SequenceEqual(after.Accounts)&&old.Documents.SequenceEqual(after.Documents)
                && old.Characters.Length==1&&after.Characters.Length==1
                && JsonSerializer.Deserialize<CharRow>(old.Characters[0])==prior
                && JsonSerializer.Deserialize<CharRow>(after.Characters[0])==actual
                && (prior with {StateJson=actual.StateJson})==actual
                && JsonNode.DeepEquals(JsonNode.Parse(after.Globals),JsonNode.Parse(old.Globals)));
        }
        void SameHistory(CharRow r)
        {
            var state=State(r);var old=State(accepted);
            Require(r.Id==accepted.Id&&r.AccountId==accepted.AccountId&&r.Level==accepted.Level
                && CharStore.GetAcceptedQuests(r).SequenceEqual(new[]{quest})
                && CharStore.GetCompletedQuests(r).SequenceEqual(CharStore.GetCompletedQuests(accepted))
                && !CharStore.WisdomReady(r,quest)
                && JsonNode.DeepEquals(state["story_clear_entry"],old["story_clear_entry"])
                && JsonNode.DeepEquals(state["dungeon_reward_receipts"],old["dungeon_reward_receipts"])
                && JsonNode.DeepEquals(state["pending_story_cards"],old["pending_story_cards"])
                && JsonNode.DeepEquals(state["pending_story_card_mail"],old["pending_story_card_mail"])
                && CharStore.GetExp(r)==CharStore.GetExp(accepted)&&CharStore.GetGold(r)==CharStore.GetGold(accepted)
                && CharStore.GetCera(r)==CharStore.GetCera(accepted)&&SameBag(Bag(accepted),r));
        }
        Require(row()==accepted&&live().Phase=="Town"&&live().Account==accepted.AccountId
            && live().Selected?.Id==accepted.Id&&CharStore.GetCompletedQuests(accepted).Contains(3150u)
            && CharStore.GetFatigue(accepted)>0);
        SameHistory(accepted);
        var selection=new byte[25];
        BitConverter.GetBytes(dungeon).CopyTo(selection,0);
        phase("controlled-3151-wrong-gate");
        Require(Notice(await step("controlled-3151-wrong-gate",36,area(0),false),23));
        Require(live().Town==38&&live().Area==0);
        var rejected=await step("controlled-3151-wrong-gate-reject",16,selection,true);
        Require(Reply(rejected,16,false)&&!Notice(rejected,28)&&!Notice(rejected,29)&&live().Phase=="Town");
        SameHistory(row());
        phase("controlled-3151-original-gate");
        Require(Notice(await step("controlled-3151-original-gate",36,area(2),false),23));
        var session=live();var door=StoryEntry.ForSelection(row(),dungeon);
        var layout=SirocoQuestChain.ForDungeon(dungeon,CharStore.GetAcceptedQuests(row()),row());
        Require(session.Phase=="Town"&&session.Town==38&&session.Area==2&&session.SpecialRunKind==0&&session.PartyId==0
            && StoryEntry.At(session.Town,session.Area) is {Id:2,Level:1}
            && door is {Gate:2,Level:14,StartCost:1,FixedDifficulty:0}&&StoryEntry.Check(session,door!,1,0)==null
            && layout is {Quest:quest,Dungeon:dungeon,Maze:1,First:first,Boss:76186,Target:76187,Secondary:false});
        Require(layout!.Rooms.Select(r=>(r.Id,r.X,r.Y,r.Layer)).SequenceEqual(new (uint,byte,byte,bool)[]{
            (76181,0,1,false),(76182,0,0,false),(76183,1,0,false),(76184,1,1,false),(76185,2,1,false),
            (76187,3,1,true),(76186,3,1,false)}));
        phase("controlled-3151-selector");
        Require(Reply(await step("controlled-3151-selector",15,[],false),15));
        SameHistory(row());
        var before=row();var beforePhysical=capture();
        var paid=((int Remaining,int Used,string State))typeof(CharStore).GetMethod("ChargeFatigueInState",BindingFlags.Static|BindingFlags.NonPublic)!
            .Invoke(null,[before.StateJson,1,DateTimeOffset.UtcNow])!;
        phase("controlled-3151-entry");
        var entry=await step("controlled-3151-entry",16,selection,false);
        var entered=row();var entryPhysical=capture();var active=live();
        SameHistory(entered);
        Require(Reply(entry,16)&&active.Phase=="DungeonSelect"&&active.Account==accepted.AccountId
            && active.Selected?.Id==accepted.Id&&active.DungeonId==dungeon&&active.MapId==first
            && active.ActiveDungeonRoute?.Quest==quest&&active.DungeonDifficulty==0
            && active.DungeonEnteredAt.UtcTicks>State(accepted)["story_clear_entry"]!.GetValue<long>()
            && !active.SettlementStarted&&!active.SettlementPublished&&active.Kills==0
            && paid.Remaining==CharStore.GetFatigue(entered)&&CharStore.GetFatigue(entered)==CharStore.GetFatigue(before)-1
            && entryPhysical.Revision==beforePhysical.Revision+1
            && JsonNode.DeepEquals(State(entered),JsonNode.Parse(paid.State)));
        SameOther(beforePhysical,entryPhysical,before,entered);
        phase("controlled-3151-first-room-header");
        var map=Body(entry,29);var info=Body(entry,28);
        var expectedInfo=Packets.DungeonInfo(dungeon,active.DungeonDifficulty);
        SirocoQuestChain.ApplyDungeonInfo(expectedInfo,layout);
        Require(info.SequenceEqual(expectedInfo)&&info[7]==1&&info[8]==3&&info[9]==1
            && map.SequenceEqual(Packets.StartMap(first,523124044u))&&map.Length==221
            && map[0]==0&&map[1]==1&&map[13]==1&&BinaryPrimitives.ReadUInt32LittleEndian(map.AsSpan(14))==first);
        var actors=Packets.BaseRoomMonsters(first);
        Require(actors.Length==9&&Packets.RoomMonsterCount(first)==8
            && actors.Take(8).Select(a=>a.Item1).SequenceEqual(Enumerable.Range(402,8).Select(i=>(ushort)i))
            && actors.Take(8).All(a=>a.Item2==210&&a.Item3==16&&a.Item4==0&&a.Item5==0&&a.Item6==255
                && !Packets.IsExtendedFriend(first,a.Item1)&&Packets.NativeMonsterTeam(first,a.Item1)==100)
            && actors[8].Item1==410&&actors[8].Item2==107000907&&actors[8].Item3==16
            && Packets.IsExtendedFriend(first,410)&&Packets.NativeMonsterTeam(first,410)==0);
        Require(!CharStore.PcRestProtected(entered,DateTimeOffset.UtcNow)&&CharStore.RestSeconds(entered)==0&&entered.Level<70);
        var ticks=active.DungeonEnteredAt.UtcTicks;
        var origin=(active.PreDungeonTown,active.PreDungeonArea,active.PreDungeonX,active.PreDungeonY,active.PreDungeonDir);
        phase("controlled-3151-first-load");
        var loaded=await step("controlled-3151-first-load",37,[],true);
        var inRoom=live();
        Require(Reply(loaded,37)&&row()==entered&&inRoom.Phase=="Dungeon"&&inRoom.MapId==first
            && inRoom.DungeonEnteredAt.UtcTicks==ticks&&inRoom.ActiveDungeonRoute?.Quest==quest
            && inRoom.PendingRoom==null&&inRoom.LoadedRooms.TryGetValue((0,1),out uint loadedMap)&&loadedMap==first
            && inRoom.Kills==0&&!inRoom.SettlementStarted&&!inRoom.SettlementPublished&&!inRoom.Op31Sent
            && !Notice(loaded,31)&&!Notice(loaded,34)&&!Notice(loaded,35));
        object? adjacent=null;
        if(observeAdjacent)
        {
            // Original 3151 layered quest route: first (0,1) has only
            // the reciprocal north door to 76182. This source-only probe
            // never reports a defeat, invents a full-clear prerequisite,
            // moves into a layer, or creates a reward.
            Require(move!=null&&inRoom.Kills==0&&inRoom.RoomKills.Count==0
                && inRoom.KilledByMap.Values.All(v=>v.Count==0)&&inRoom.GroundDrops.Count==0);
            var north=layout.Rooms.Single(r=>r.Id==76182);
            var wrong=layout.Rooms.Single(r=>r.Id==76184);
            Require((north.X,north.Y)==(0,0)&&!north.Layer&&(wrong.X,wrong.Y)==(1,1)&&!wrong.Layer
                && StoryRouteDoors.CanMove(inRoom,layout,north)&&!StoryRouteDoors.CanMove(inRoom,layout,wrong));
            phase("controlled-3151-adjacent-wrong-door");
            var denied=await step("controlled-3151-adjacent-wrong-door",45,move!(wrong.X,wrong.Y),true);
            var deniedAck=denied.Single(f=>f[0]==1&&Opcode(f)==45);
            Require(Reply(denied,45,false)&&deniedAck.Length==19&&deniedAck[15]==0
                && deniedAck[16..].SequenceEqual(new byte[]{0,20,0})
                && !Notice(denied,29)&&live().Phase=="Dungeon"&&live().MapId==first
                && live().DungeonEnteredAt.UtcTicks==ticks&&row()==entered);
            phase("controlled-3151-adjacent-valid");
            var moved=await step("controlled-3151-adjacent-valid",45,move!(north.X,north.Y),true);
            var pending=live();var second=Body(moved,29);
            Require(Reply(moved,45)&&pending.Phase=="DungeonSelect"&&pending.MapId==76182
                && pending.ActiveDungeonRoute?.Quest==quest&&pending.DungeonEnteredAt.UtcTicks==ticks
                && pending.PendingRoom is { } pendingRoom&&(pendingRoom.X,pendingRoom.Y,pendingRoom.Map)==(0,0,76182u)
                && pending.LoadedRooms.Count==1&&pending.LoadedRooms.TryGetValue((0,1),out uint retained)&&retained==first
                && pending.Kills==0&&pending.RoomKills.Count==0&&pending.KilledByMap.Values.All(v=>v.Count==0)
                && pending.GroundDrops.Count==0&&!pending.SettlementStarted&&!pending.SettlementPublished&&!pending.Op31Sent
                && row()==entered&&second.SequenceEqual(Packets.StartMap(76182,523124044u))
                && second.Length==23+22*7&&second[0]==0&&second[1]==0&&second[2]==0&&second[13]==1);
            var secondActors=Packets.BaseRoomMonsters(76182);
            Require(secondActors.Length==7&&Packets.RoomMonsterCount(76182)==7
                && secondActors.Select(a=>a.Item1).SequenceEqual(Enumerable.Range(411,7).Select(i=>(ushort)i))
                && secondActors.Take(3).All(a=>a.Item2==5002)&&secondActors.Skip(3).All(a=>a.Item2==210)
                && secondActors.All(a=>a.Item3==16&&a.Item4==0&&a.Item5==0&&a.Item6==255
                    && !Packets.IsExtendedFriend(76182,a.Item1)&&Packets.NativeMonsterTeam(76182,a.Item1)==0));
            phase("controlled-3151-adjacent-second-load");
            var secondLoaded=await step("controlled-3151-adjacent-second-load",37,[],true);
            var currentSecond=live();
            Require(Reply(secondLoaded,37)&&row()==entered&&currentSecond.Phase=="Dungeon"
                && currentSecond.MapId==76182&&currentSecond.ActiveDungeonRoute?.Quest==quest
                && currentSecond.DungeonEnteredAt.UtcTicks==ticks&&currentSecond.PendingRoom==null
                && currentSecond.LoadedRooms.Count==2
                && currentSecond.LoadedRooms.TryGetValue((0,1),out uint previousMap)&&previousMap==first
                && currentSecond.LoadedRooms.TryGetValue((0,0),out uint secondMap)&&secondMap==76182
                && currentSecond.Kills==0&&currentSecond.RoomKills.Count==0
                && currentSecond.KilledByMap.Values.All(v=>v.Count==0)&&currentSecond.GroundDrops.Count==0
                && !currentSecond.SettlementStarted&&!currentSecond.SettlementPublished&&!currentSecond.Op31Sent
                && !Notice(secondLoaded,31)&&!Notice(secondLoaded,34)&&!Notice(secondLoaded,35));
            adjacent=new {WrongDoorZero=1,MoveZero=1,SecondLoadZero=1,NextCell=76182,Actors=7,Enemies=7,
                NoCombat=true,NoLayer=true,Body29Length=second.Length,Body29Sha256=Hash(second),
                RejectOps=Keys(denied),MoveOps=Keys(moved),SecondLoadOps=Keys(secondLoaded)};
        }
        var returnBefore=capture();
        phase("controlled-3151-incomplete-return");
        var returned=await step("controlled-3151-incomplete-return",42,[],false);
        var home=live();var restored=row();var returnAfter=capture();
        SameHistory(restored);
        var expectedReturn=State(entered);expectedReturn["town_rest_seconds"]=600;
        Require(Reply(returned,42)&&Notice(returned,23)&&!Notice(returned,31)&&!Notice(returned,34)&&!Notice(returned,35)
            && home.Phase=="Town"&&(home.Town,home.Area,home.X,home.Y,home.Dir)==origin
            && home.Account==accepted.AccountId&&home.Selected?.Id==accepted.Id
            && CharStore.RestSeconds(restored)==600&&CharStore.GetFatigue(restored)==CharStore.GetFatigue(entered)
            && returnAfter.Revision==returnBefore.Revision+1&&JsonNode.DeepEquals(State(restored),expectedReturn));
        SameOther(returnBefore,returnAfter,entered,restored);
        var summary=new {Quest=quest,Dungeon=dungeon,LayeredTarget=76187,Rooms=layout.Rooms.Length,First=first,
            WrongGateZero=1,EntryDebit=1,FirstLoadZero=1,IncompleteReturn=1,RestSeconds=600,NoReward=true,
            ExactPhysical=true,FirstRoomActors=actors.Length,FirstRoomEnemies=8,Body29Length=map.Length,Body29Sha256=Hash(map),
            Body28Length=info.Length,Body28Sha256=Hash(info),RejectOps=Keys(rejected),EntryOps=Keys(entry),LoadOps=Keys(loaded),ReturnOps=Keys(returned)};
        if (!observeAdjacent) return summary;
        var withAdjacent=(JsonObject)JsonSerializer.SerializeToNode(summary)!;
        withAdjacent["Adjacent"]=JsonSerializer.SerializeToNode(adjacent);
        return withAdjacent;
    }

    static object Capture3150Directory(SirocoQuestChain.Layout layout, byte[][] entry, byte difficulty)
    {
        string Hash(byte[] bytes)=>Convert.ToHexString(System.Security.Cryptography.SHA256.HashData(bytes)).ToLowerInvariant();
        byte[] NoticeBody(ushort op)
        {
            var frame=entry.Single(f=>f[0]==0&&Opcode(f)==op);
            Require(frame.Length>16&&frame[15] is 0 or 1);
            return frame[15]==1?Wire.ZlibDecompress(frame[16..]):frame[16..];
        }
        var source=JsonNode.Parse(File.ReadAllText("apps/native-host/tests/support/story3150-static-room-directory.json"))!.AsObject();
        Require(source["Schema"]!.GetValue<int>()==1
            && source["SourceCommit"]!.GetValue<string>()=="fd72e69992bcdf9cf46257469944832420df8a28"
            && JsonNode.DeepEquals(source["Layout"],JsonSerializer.SerializeToNode(layout)));
        var grid=(System.Collections.IDictionary)typeof(StoryRouteDoors).GetField("Doors",BindingFlags.Static|BindingFlags.NonPublic)!.GetValue(null)!;
        Require(JsonNode.DeepEquals(source["Grid"],JsonSerializer.SerializeToNode((string[])grid[(layout.Quest,layout.Dungeon)]!)));
        var maps=source["Maps"]!.AsArray();
        Require(maps.Count==layout.Rooms.Length&&maps.Count==6);
        var captured=new List<object>();
        var actualFirst=NoticeBody(29);
        var actualInfo=NoticeBody(28);
        var staticInfo=Packets.DungeonInfo(layout.Dungeon,difficulty);
        SirocoQuestChain.ApplyDungeonInfo(staticInfo,layout);
        Require(actualInfo.SequenceEqual(staticInfo)&&staticInfo[7]==1&&staticInfo[8]==3&&staticInfo[9]==2);
        for(int i=0;i<layout.Rooms.Length;i++)
        {
            var room=layout.Rooms[i];
            var data=maps[i]!["Room"]!.AsObject();
            Require(data["Id"]!.GetValue<uint>()==room.Id&&data["X"]!.GetValue<byte>()==room.X
                && data["Y"]!.GetValue<byte>()==room.Y&&!room.Layer);
            var rows=Packets.BaseRoomMonsters(room.Id);
            long[][] raw=rows.Select(x=>new long[]{x.Item1,x.Item2,x.Item3,x.Item4,x.Item5,x.Item6}).ToArray();
            Require(JsonNode.DeepEquals(data["Monsters"],JsonSerializer.SerializeToNode(raw)));
            var enemies=data["Enemies"]!.AsArray().Select(x=>x!.GetValue<int>()).ToHashSet();
            Require(Packets.RoomMonsterCount(room.Id)==enemies.Count
                && rows.Where(x=>!Packets.IsExtendedFriend(room.Id,x.Item1)).Select(x=>(int)x.Item1).ToHashSet().SetEquals(enemies));
            var serialized=Packets.StartMap(room.Id,523124044u);
            Require(serialized.Length==23+22*rows.Length&&serialized[0]==room.X&&serialized[1]==room.Y
                && serialized[13]==1&&BinaryPrimitives.ReadUInt32LittleEndian(serialized.AsSpan(14))==room.Id);
            if(i==0)
                Require(room.Id==76171&&rows.Length==2&&enemies.Count==0&&actualFirst.SequenceEqual(serialized));
            // Only aggregate lengths/counts and hashes leave this method.
            // No raw packet, body, sampled state, ownership or reward data.
            captured.Add(new {Map=room.Id,Rows=rows.Length,Enemies=enemies.Count,
                Body29Length=serialized.Length,Body29Sha256=Hash(serialized)});
        }
        return new {SourceCommit=source["SourceCommit"]!.GetValue<string>(),Quest=layout.Quest,
            Dungeon=layout.Dungeon,First=layout.First,ActualEntryMatch=true,Body28Length=staticInfo.Length,
            Body28Sha256=Hash(staticInfo),Maps=captured};
    }
}
