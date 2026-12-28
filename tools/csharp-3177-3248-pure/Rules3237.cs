using System.Text.Json;
using FreshRoot;

internal static class Rules3237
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
            if(!yes)throw new InvalidDataException("3237-3248 source pure check failed: "+label);
        }
        static CharRow View(int level,uint[] done)=>new(1,"synthetic",0,"Local",level,9,
            JsonSerializer.Serialize(new {level,exp=CharStore.TotalExpForLevel(level),grow_type=0,
                accepted_quests=Array.Empty<uint>(),completed_quests=done}));
        string directory=Path.Combine(Path.GetTempPath(),"cn100-3237-pure-"+Guid.NewGuid().ToString("N"));
        Require(!Directory.Exists(directory)&&!File.Exists(directory),"fresh temporary location");
        var activity=new ActivityControl(directory);
        var original=activity.Read();
        Require(!original.MasterEnabled,"normal default activity");
        uint[] prior=[3145,4873,3157,3054,3146,3147,3148,4875,3149,3150,3151,3152,3153,3154,3155,3156,
            3158,3159,3160,3161,3162,3163,3164,3165,3166,3167,3168,3169,3170,3171,3172,3173,3174,3175,3176,3177,3178,3179,3180,3181,3182,3184,3185,3186,3187,3188,3189,3190,3191,3192,3193,3194,3195,3196,3197,3198,3199,3200,3201,3202,3203,3204,3205,3206,3207,3208,3209,3210,3211,3212,3213,3214,3215,3216,3217,3218,3219,3220,3221,3222,3223,3224,3225,3226,3227,3228,3229,3230,3231,3232,3233,3234,3235,3236];
        var cases=new (uint Id,int Min,uint Exp,uint Gold,int Npc,int NextFloor,(long,long)[] Items)[]{
            (3237,32,332612,1656,-1,0,[]),
            (3238,32,332612,1656,-1,0,[]),
            (3239,32,332612,1656,-1,33,[(100080169,1),(100130162,1)]),
            (3240,33,362072,1728,-1,0,[]),
            (3241,33,362072,1728,-1,0,[]),
            (3242,33,362072,1728,-1,34,[]),
            (3243,34,393116,1800,-1,0,[]),
            (3244,34,393116,1800,-1,0,[]),
            (3245,34,393116,1800,-1,35,[(100180150,1),(100230151,1),(100280136,1)]),
            (3246,35,425784,0,-1,0,[(100310843,1),(100320652,1),(100310584,1)]),
            (3247,35,425784,1872,-1,0,[]),
            (3248,35,252480,1872,-2,0,[])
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
                &&!EpicQuests.IsSimpleTrigger(q.Id)&&!EpicQuests.IsHunt(q.Id)
                &&!SirocoQuestChain.IsRangeQuest(q.Id)&&!NpcQuests.Handles(q.Id)
                &&!QuestCollectionDrops.Handles(q.Id),"ordinary catalog objective");
            var reward=QuestRewards.Resolve(row,q.Id,ushort.MaxValue);
            Require(reward is { }&&reward.Value.Exp==q.Exp&&reward.Value.Gold==q.Gold
                &&reward.Value.Items.SequenceEqual(q.Items),"original fixed arithmetic not a claim");
            var layout=SirocoQuestChain.ForQuest(q.Id)??throw new InvalidDataException("original layout absent");
            var expected=q.Id switch{
                3237=>(150u,2,6,91361u,91366u),
                3238=>(150u,3,6,91371u,91376u),
                3239=>(150u,4,6,91381u,91386u),
                3240=>(151u,7,8,91391u,91398u),
                3241=>(151u,8,7,91401u,91407u),
                3242=>(151u,9,7,91411u,91417u),
                3243=>(35u,1,8,91421u,91428u),
                3244=>(35u,2,8,91431u,91438u),
                3245=>(35u,3,2,91441u,91442u),
                3246=>(34u,2,7,91451u,91457u),
                3247=>(36u,1,10,91461u,91470u),
                _=>(7144u,0,2,91472u,91473u)
            };
            Require(layout.Quest==q.Id&&layout.Dungeon==expected.Item1&&layout.Maze==expected.Item2
                &&layout.Rooms.Length==expected.Item3&&layout.First==expected.Item4
                &&layout.Boss==expected.Item5&&layout.Target==expected.Item5
                &&layout.Rooms.All(r=>!r.Layer),"original static route geometry");
            Require(!EpicQuests.IsMapStep(q.Id)&&!EpicQuests.IsQuestClear(q.Id)
                &&!CharStore.WisdomReady(row,q.Id)
                &&SirocoQuestChain.ForDungeon(layout.Dungeon,Array.Empty<uint>(),row)==null,
                "no active route from a static catalog");
            Require(StoryEntry.At(41,2) is {Id:11,Level:30,Finished:3223}
                &&TownResume.RegionAccessAllowed(row,41,2),"ordinary gate metadata");
            var door=StoryEntry.ForSelection(row,layout.Dungeon)??throw new InvalidDataException("original door absent");
            Require(door.Gate==11&&door.Level==q.Min&&door.StartCost==1
                &&door.Finished.Length==0,"static door, no admission");
            if(q.Id==3248){
                Require(door.FixedDifficulty==0&&door.Active.SequenceEqual(new uint[]{3248})
                    &&!TownResume.RegionAccessAllowed(row,41,4)&&!TownResume.RegionAccessAllowed(row,42,0)
                    &&StoryEntry.At(42,0) is {Id:180,Level:35,Finished:3248}
                    &&StoryEntry.At(42,3) is {Id:5,Level:35,Finished:3248},
                    "distinct original story-only travel prerequisite; no travel or unlock");
            }else Require(door.FixedDifficulty==-1&&door.Active.Length==0
                &&StoryScene.For(q.Id)==null&&!StoryFullClear.Required(q.Id)
                &&SirocoQuestChain.IsEndRoom(layout,layout.Target)
                &&!SirocoQuestChain.IsEndRoom(layout,layout.First),"ordinary base terminal");
            var complete=View(q.Min,prior.Append(q.Id).ToArray());
            Require(QuestCatalog.NextStoryLevel(complete,q.Id)==q.NextFloor,"original next story level");
            if(q.Id==3248)Require(TownResume.RegionAccessAllowed(complete,41,4)
                &&TownResume.RegionAccessAllowed(complete,42,0),"detached later region requirement only");
            Require(row.StateJson==before&&CharStore.GetAcceptedQuests(row).Count==0
                &&CharStore.GetCompletedQuests(row).SequenceEqual(prior)
                &&CharStore.GetAcceptedQuests(complete).Count==0,"read-only no automatic task");
            prior=prior.Append(q.Id).ToArray();
            verified++;
        }
        var final=activity.Read();
        Require(!final.MasterEnabled&&final.Revision==original.Revision&&final.Events.SequenceEqual(original.Events)
            &&!Directory.Exists(directory)&&!File.Exists(directory),"unchanged source directory");
        Console.WriteLine($"CSHARP_3237_3248_PURE_PASS cases={verified} static-routes=11 travel-only=1 fixed-item-rows=8 gate11=true later-gates=true no-state=true no-db=true");
    }
}
