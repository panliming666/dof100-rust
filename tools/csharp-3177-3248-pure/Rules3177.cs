using System.Text.Json;
using FreshRoot;

internal static class Rules3177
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
            if(!yes)throw new InvalidDataException("3177-3185 source pure check failed: "+label);
        }
        static CharRow View(int level,uint[] done)=>new(1,"synthetic",0,"Local",level,9,
            JsonSerializer.Serialize(new {level,exp=CharStore.TotalExpForLevel(level),grow_type=0,
                accepted_quests=Array.Empty<uint>(),completed_quests=done}));
        string directory=Path.Combine(Path.GetTempPath(),"cn100-3177-pure-"+Guid.NewGuid().ToString("N"));
        Require(!Directory.Exists(directory)&&!File.Exists(directory),"fresh temporary location");
        var activity=new ActivityControl(directory);
        var original=activity.Read();
        Require(!original.MasterEnabled,"normal default activity");
        uint[] prior=[3145,4873,3157,3054,3146,3147,3148,4875,3149,3150,3151,3152,3153,3154,3155,3156,
            3158,3159,3160,3161,3162,3163,3164,3165,3166,3167,3168,3169,3170,3171,3172,3173,3174,3175,3176];
        var cases=new (uint Id,int Min,uint Exp,uint Gold,int Npc,int NextFloor,(long,long)[] Items)[]{
            (3177,21,104972,979,-1,0,[]),
            (3178,21,104972,0,-1,0,[(10165043,1),(100080167,1),(100130160,1)]),
            (3179,21,104972,979,-1,0,[]),
            (3180,21,61260,979,358,0,[]),
            (3181,21,61260,0,5,0,[(3037,30)]),
            (3182,21,61260,0,-2,0,[(10165054,1)]),
            (3184,21,61260,979,17,0,[]),
            (3185,21,61260,979,-3,0,[])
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
                &&!EpicQuests.IsSimpleTrigger(q.Id),"ordinary objective");
            var reward=QuestRewards.Resolve(row,q.Id,ushort.MaxValue);
            Require(reward is { }&&reward.Value.Exp==q.Exp&&reward.Value.Gold==q.Gold
                &&reward.Value.Items.SequenceEqual(q.Items),"source fixed reward calculation, not a claim");
            if(q.Npc>=0){
                Require(NpcQuests.Handles(q.Id)&&NpcQuests.Destination(q.Id)==q.Npc
                    &&!NpcQuests.Eligible(row,q.Id)&&NpcQuests.Items(q.Id).Length==0
                    &&NpcQuests.Remaining(row,q.Id)==1,"ordinary unaccepted NPC meeting");
                // Original GameServer.NpcQuests.cs first contact:
                // 3180 40/0; 3181 39/4 or45/2; 3184 39/0.
                Require(TownResume.RegionAccessAllowed(row,40,0)
                    &&TownResume.RegionAccessAllowed(row,39,0)
                    &&TownResume.RegionAccessAllowed(row,39,4),"earlier ordinary region requirements");
            }else if(q.Id==3182){
                // Real previous hand-ins supply these two materials. No synthetic
                // inventory, readiness flag or monster-drop rule here.
                var def=QuestCollectionDrops.Get(q.Id)??throw new InvalidDataException("original seeking definition absent");
                Require(!NpcQuests.Handles(q.Id)&&!SirocoQuestChain.IsRangeQuest(q.Id)
                    &&def.Requirements.SequenceEqual(new[]{3037,30,10165043,1})
                    &&def.Dungeons.Length==0&&def.Rules.Length==0
                    &&QuestCollectionDrops.Held(row,3037)==0&&QuestCollectionDrops.Held(row,10165043)==0
                    &&QuestCollectionDrops.Remaining(row,q.Id)==3,"both original material requirements unmet");
            }else if(q.Id==3185){
                Require(!NpcQuests.Handles(q.Id)&&SirocoQuestChain.IsRangeQuest(q.Id)
                    &&EpicQuests.Range(q.Id)?.SequenceEqual(new[]{40,3,55,125,100,160})==true
                    &&TownResume.RegionAccessAllowed(row,40,3)&&!CharStore.WisdomReady(row,q.Id),"original floor range");
            }else{
                var layout=SirocoQuestChain.ForQuest(q.Id)??throw new InvalidDataException("original layout absent");
                var expected=q.Id switch{
                    3177=>(1,8,57927u,57934u),
                    3178=>(2,9,57935u,57943u),
                    _=>(3,9,57944u,57951u)
                };
                Require(layout.Quest==q.Id&&layout.Dungeon==14&&layout.Maze==expected.Item1
                    &&layout.Rooms.Length==expected.Item2&&layout.First==expected.Item3
                    &&layout.Target==expected.Item4&&layout.Boss==expected.Item4&&layout.Rooms.All(r=>!r.Layer)
                    &&SirocoQuestChain.IsEndRoom(layout,layout.Target)
                    &&!SirocoQuestChain.IsEndRoom(layout,layout.First),"ordinary source route metadata");
                Require(!NpcQuests.Handles(q.Id)&&StoryScene.For(q.Id)==null
                    &&!StoryFullClear.Required(q.Id)&&!EpicQuests.IsMapStep(q.Id)
                    &&!EpicQuests.IsQuestClear(q.Id)&&!CharStore.WisdomReady(row,q.Id)
                    &&SirocoQuestChain.ForDungeon(layout.Dungeon,Array.Empty<uint>(),row)==null,
                    "no active route from a static catalog");
            }
            Require(!QuestCatalog.CanAccept(row,3183,activity),"original absent quest is not a continuation");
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
        Console.WriteLine($"CSHARP_3177_3185_PURE_PASS cases={verified} npc=3 seek=1 range=1 static-routes=3 fixed-item-rows=5 gold-negative=3 missing-3183=true no-state=true no-db=true");
    }
}
