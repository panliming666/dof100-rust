using System.Text.Json;
using FreshRoot;

internal static class Rules3219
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
            if(!yes)throw new InvalidDataException("3219-3226 source pure check failed: "+label);
        }
        static CharRow View(int level,uint[] done)=>new(1,"synthetic",0,"Local",level,9,
            JsonSerializer.Serialize(new {level,exp=CharStore.TotalExpForLevel(level),grow_type=0,
                accepted_quests=Array.Empty<uint>(),completed_quests=done}));
        string directory=Path.Combine(Path.GetTempPath(),"cn100-3219-pure-"+Guid.NewGuid().ToString("N"));
        Require(!Directory.Exists(directory)&&!File.Exists(directory),"fresh temporary location");
        var activity=new ActivityControl(directory);
        var original=activity.Read();
        Require(!original.MasterEnabled,"normal default activity");
        uint[] prior=[3145,4873,3157,3054,3146,3147,3148,4875,3149,3150,3151,3152,3153,3154,3155,3156,
            3158,3159,3160,3161,3162,3163,3164,3165,3166,3167,3168,3169,3170,3171,3172,3173,3174,3175,3176,3177,3178,3179,3180,3181,3182,3184,3185,3186,3187,3188,3189,3190,3191,3192,3193,3194,3195,3196,3197,3198,3199,3200,3201,3202,3203,3204,3205,3206,3207,3208,3209,3210,3211,3212,3213,3214,3215,3216,3217,3218];
        var cases=new (uint Id,int Min,uint Exp,uint Gold,int Npc,int NextFloor,(long,long)[] Items)[]{
            (3219,30,165032,1512,28,0,[]),
            (3220,30,165032,1512,28,0,[]),
            (3221,30,165032,1512,308,0,[]),
            (3222,30,165032,1512,564,0,[]),
            (3223,30,165032,1512,-1,0,[]),
            (3224,30,165032,1512,-2,0,[]),
            (3225,30,165032,1512,149,0,[]),
            (3226,30,165032,0,554,0,[(10164786,1)])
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
                &&!EpicQuests.IsSimpleTrigger(q.Id)&&!EpicQuests.IsHunt(q.Id),"ordinary objective");
            var reward=QuestRewards.Resolve(row,q.Id,ushort.MaxValue);
            Require(reward is { }&&reward.Value.Exp==q.Exp&&reward.Value.Gold==q.Gold
                &&reward.Value.Items.SequenceEqual(q.Items),"original fixed arithmetic, not a claim");
            if(q.Npc>=0){
                Require(NpcQuests.Handles(q.Id)&&NpcQuests.Destination(q.Id)==q.Npc
                    &&!NpcQuests.Eligible(row,q.Id)&&NpcQuests.Items(q.Id).Length==0
                    &&NpcQuests.Remaining(row,q.Id)==1,"ordinary unaccepted NPC meeting");
                // Original first-contact locations: 3219/3220 Town40/2;
                // 3221/3222 Town39/4 or45/2; 3225 Town39/1; 3226 Town41/0.
                // The alternate town is not authorized or traversed.
                Require(TownResume.RegionAccessAllowed(row,40,2)
                    &&TownResume.RegionAccessAllowed(row,39,4)
                    &&TownResume.RegionAccessAllowed(row,39,1),"earlier ordinary regions");
                if(q.Id==3226)
                    Require(TownResume.RegionAccessAllowed(row,41,0),"earlier actual prerequisite metadata");
            }else if(q.Id==3223){
                Require(!NpcQuests.Handles(q.Id)&&SirocoQuestChain.IsRangeQuest(q.Id)
                    &&EpicQuests.Range(q.Id)?.SequenceEqual(new[]{39,2,388,165,300,300})==true
                    &&TownResume.RegionAccessAllowed(row,39,2)&&!CharStore.WisdomReady(row,q.Id)
                    &&!TownResume.RegionAccessAllowed(row,41,0)
                    &&!TownResume.RegionAccessAllowed(row,41,2)
                    &&StoryEntry.At(41,2) is {Id:11,Level:30,Finished:3223},
                    "original floor range and independent later requirement");
            }else{
                Require(!NpcQuests.Handles(q.Id)&&SirocoQuestChain.IsRangeQuest(q.Id)
                    &&EpicQuests.IsNpcRange(q.Id)&&EpicQuests.Range(q.Id)==null
                    &&TownResume.RegionAccessAllowed(row,39,0)&&!CharStore.WisdomReady(row,q.Id),
                    "original NPC proximity, not floor rectangle");
                // Original LevelStory.Pvf destination Town39/0,838,156 +/-100
                // with source NPC padding40; real C33 or movement retry is separate.
            }
            var complete=View(q.Min,prior.Append(q.Id).ToArray());
            Require(QuestCatalog.NextStoryLevel(complete,q.Id)==q.NextFloor,"original next story level");
            if(q.Id==3223)Require(TownResume.RegionAccessAllowed(complete,41,0)
                &&TownResume.RegionAccessAllowed(complete,41,2),"detached region requirement metadata only");
            Require(row.StateJson==before&&CharStore.GetAcceptedQuests(row).Count==0
                &&CharStore.GetCompletedQuests(row).SequenceEqual(prior)
                &&CharStore.GetAcceptedQuests(complete).Count==0,"read-only no automatic task");
            prior=prior.Append(q.Id).ToArray();
            verified++;
        }
        var final=activity.Read();
        Require(!final.MasterEnabled&&final.Revision==original.Revision&&final.Events.SequenceEqual(original.Events)
            &&!Directory.Exists(directory)&&!File.Exists(directory),"unchanged source directory");
        Console.WriteLine($"CSHARP_3219_3226_PURE_PASS cases={verified} npc=6 floor-range=1 proximity=1 fixed-item-rows=1 gate11=true no-state=true no-db=true");
    }
}
