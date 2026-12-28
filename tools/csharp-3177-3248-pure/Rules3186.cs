using System.Text.Json;
using FreshRoot;

internal static class Rules3186
{
    internal static void Run(string[] args)
    {

        // Original detached quest catalog rules, never a live accepted task,
        // current run, actual material, mutation, entry or claim.
        const string Pin="68d38fbd5e2a26e6cbef6a500325a27299ddac1f";
        if(args.Length!=0||Environment.GetEnvironmentVariable("SOURCE_COMMIT")!=Pin)
            throw new InvalidDataException("Fixed source commitment required");
        static void Require(bool yes,string label)
        {
            if(!yes)throw new InvalidDataException("3186-3196 source pure check failed: "+label);
        }
        static CharRow View(int level,uint[] done)=>new(1,"synthetic",0,"Local",level,9,
            JsonSerializer.Serialize(new {level,exp=CharStore.TotalExpForLevel(level),grow_type=0,
                accepted_quests=Array.Empty<uint>(),completed_quests=done}));
        string directory=Path.Combine(Path.GetTempPath(),"cn100-3186-pure-"+Guid.NewGuid().ToString("N"));
        Require(!Directory.Exists(directory)&&!File.Exists(directory),"fresh temporary location");
        var activity=new ActivityControl(directory);
        var original=activity.Read();
        Require(!original.MasterEnabled,"normal default activity");
        uint[] prior=[3145,4873,3157,3054,3146,3147,3148,4875,3149,3150,3151,3152,3153,3154,3155,3156,
            3158,3159,3160,3161,3162,3163,3164,3165,3166,3167,3168,3169,3170,3171,3172,3173,3174,3175,3176,3177,3178,3179,3180,3181,3182,3184,3185];
        var cases=new (uint Id,int Min,uint Exp,uint Gold,int Npc,int NextFloor,(long,long)[] Items)[]{
            (3186,21,61260,979,553,0,[]),
            (3187,21,61260,979,-2,23,[]),
            (3188,22,119532,1037,-1,0,[]),
            (3189,22,119532,1037,-1,23,[(100180148,1),(100230149,1),(100280134,1)]),
            (3190,23,135304,1094,-1,0,[]),
            (3191,23,78956,1094,-1,0,[(100310841,1),(100320650,1),(100310582,1)]),
            (3192,23,78956,1094,148,0,[]),
            (3193,23,78956,1094,12,24,[]),
            (3194,24,88892,1152,19,0,[]),
            (3195,24,88892,1152,358,0,[]),
            (3196,24,88892,1152,11,0,[])
        };
        int verified=0;
        foreach(var q in cases){
            var row=View(q.Min,prior);
            string before=row.StateJson;
            Require(QuestCatalog.CharacterEligible(row,q.Id)&&QuestCatalog.RequirementsMet(row,q.Id)
                &&QuestCatalog.CanAccept(row,q.Id,activity)&&QuestCatalog.Available(row,activity).Contains(q.Id),"normal offer");
            Require(!QuestCatalog.CanAccept(View(q.Min-1,prior),q.Id,activity)
                &&!QuestCatalog.CanAccept(View(q.Min,prior[..^1]),q.Id,activity),"original prerequisite and level");
            Require(EpicQuests.ParentOf(q.Id)==0&&EpicQuests.ClearObjective(q.Id) is not {Percent:>0}
                &&!LevelStory.EventStep(q.Id)&&LevelStory.SceneFlag(q.Id)==0
                &&!SirocoQuestChain.IsRangeQuest(q.Id),"ordinary objective");
            var reward=QuestRewards.Resolve(row,q.Id,ushort.MaxValue);
            Require(reward is { }&&reward.Value.Exp==q.Exp&&reward.Value.Gold==q.Gold
                &&reward.Value.Items.SequenceEqual(q.Items),"source arithmetic, not a claim");
            if(q.Npc>=0){
                Require(NpcQuests.Handles(q.Id)&&NpcQuests.Destination(q.Id)==q.Npc
                    &&!NpcQuests.Eligible(row,q.Id),"ordinary unaccepted NPC meeting");
                if(q.Id==3193){
                    Require(NpcQuests.Items(q.Id).SequenceEqual(new[]{10165054,1})
                        &&QuestCollectionDrops.Held(row,10165054)==0
                        &&NpcQuests.Remaining(row,q.Id)==513,"actual prior token and meeting both absent");
                }else Require(NpcQuests.Items(q.Id).Length==0&&NpcQuests.Remaining(row,q.Id)==1,
                    "ordinary meeting without cost");
                // Original NPC first-contact locations: 3186 39/0, 3192 39/1,
                // 3193 40/2, 3194/3196 40/1 or4 or6, 3195 40/0.
                Require(TownResume.RegionAccessAllowed(row,39,0)&&TownResume.RegionAccessAllowed(row,39,1)
                    &&TownResume.RegionAccessAllowed(row,40,0)&&TownResume.RegionAccessAllowed(row,40,1)
                    &&TownResume.RegionAccessAllowed(row,40,2),"earlier ordinary regions");
                if(q.Id==3194)
                    Require(StoryEntry.At(40,4) is {Id:4,Level:24,Finished:3194},"separate later normal gate has its own prerequisite");
            }else if(q.Id==3187){
                Require(EpicQuests.IsSimpleTrigger(q.Id)&&!NpcQuests.Handles(q.Id)
                    &&StoryScene.For(q.Id)==null&&!CharStore.WisdomReady(row,q.Id)
                    &&TownResume.RegionAccessAllowed(row,39,1),"ordinary town report, distinct from replay");
                // Original GameServer.cs first-contact town 39/1; replay7161
                // is not an alternate proof of the task.
            }else{
                var layout=SirocoQuestChain.ForQuest(q.Id)??throw new InvalidDataException("original layout absent");
                var expected=q.Id switch{
                    3188=>(15u,4,10,57953u,57962u),
                    3189=>(17u,1,8,57963u,57970u),
                    3190=>(15u,5,9,57971u,57979u),
                    _=>(15u,6,2,57980u,57981u)
                };
                Require(layout.Quest==q.Id&&layout.Dungeon==expected.Item1&&layout.Maze==expected.Item2
                    &&layout.Rooms.Length==expected.Item3&&layout.First==expected.Item4
                    &&layout.Target==expected.Item5&&layout.Boss==expected.Item5&&layout.Rooms.All(r=>!r.Layer)
                    &&SirocoQuestChain.IsEndRoom(layout,layout.Target)
                    &&!SirocoQuestChain.IsEndRoom(layout,layout.First),"ordinary source route metadata");
                Require(!NpcQuests.Handles(q.Id)&&StoryScene.For(q.Id)==null&&!EpicQuests.IsSimpleTrigger(q.Id)
                    &&!StoryFullClear.Required(q.Id)&&!EpicQuests.IsMapStep(q.Id)
                    &&!EpicQuests.IsQuestClear(q.Id)&&!CharStore.WisdomReady(row,q.Id)
                    &&SirocoQuestChain.ForDungeon(layout.Dungeon,Array.Empty<uint>(),row)==null,
                    "no active route from a static catalog");
                Require(StoryEntry.At(40,7) is {Id:185,Level:17,Finished:3161}
                    &&TownResume.RegionAccessAllowed(row,40,7),"ordinary gate metadata, not special gate17");
                var door=StoryEntry.ForSelection(row,layout.Dungeon)??throw new InvalidDataException("original door absent");
                Require(door.Gate==185&&door.Level==(layout.Dungeon==17?22:23)
                    &&door.Finished.SequenceEqual(new uint[]{3167})&&door.StartCost==1,
                    "ordinary selection metadata; no active task discount");
                // The original 3188 exception needs a genuine accepted current
                // task at Lv22; the detached unaccepted row must retain Lv23.
            }
            var complete=View(q.Min,prior.Append(q.Id).ToArray());
            Require(QuestCatalog.NextStoryLevel(complete,q.Id)==q.NextFloor,"original next story level");
            Require(row.StateJson==before&&CharStore.GetAcceptedQuests(row).Count==0
                &&CharStore.GetCompletedQuests(row).SequenceEqual(prior)
                &&CharStore.GetAcceptedQuests(complete).Count==0,"read-only no automatic task");
            prior=prior.Append(q.Id).ToArray();
            verified++;
        }
        var final=activity.Read();
        Require(!final.MasterEnabled&&final.Revision==original.Revision&&final.Events.SequenceEqual(original.Events)
            &&!Directory.Exists(directory)&&!File.Exists(directory),"unchanged source directory");
        Console.WriteLine($"CSHARP_3186_3196_PURE_PASS cases={verified} npc=5 seek-meet=1 simple=1 static-routes=4 fixed-item-rows=6 gate185=true floor23=true floor24=true no-state=true no-db=true");
    }
}
