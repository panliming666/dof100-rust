using System.Text.Json;
using FreshRoot;

internal static class Rules3227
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
            if(!yes)throw new InvalidDataException("3227-3236 source pure check failed: "+label);
        }
        static CharRow View(int level,uint[] done)=>new(1,"synthetic",0,"Local",level,9,
            JsonSerializer.Serialize(new {level,exp=CharStore.TotalExpForLevel(level),grow_type=0,
                accepted_quests=Array.Empty<uint>(),completed_quests=done}));
        string directory=Path.Combine(Path.GetTempPath(),"cn100-3227-pure-"+Guid.NewGuid().ToString("N"));
        Require(!Directory.Exists(directory)&&!File.Exists(directory),"fresh temporary location");
        var activity=new ActivityControl(directory);
        var original=activity.Read();
        Require(!original.MasterEnabled,"normal default activity");
        uint[] prior=[3145,4873,3157,3054,3146,3147,3148,4875,3149,3150,3151,3152,3153,3154,3155,3156,
            3158,3159,3160,3161,3162,3163,3164,3165,3166,3167,3168,3169,3170,3171,3172,3173,3174,3175,3176,3177,3178,3179,3180,3181,3182,3184,3185,3186,3187,3188,3189,3190,3191,3192,3193,3194,3195,3196,3197,3198,3199,3200,3201,3202,3203,3204,3205,3206,3207,3208,3209,3210,3211,3212,3213,3214,3215,3216,3217,3218,3219,3220,3221,3222,3223,3224,3225,3226];
        var cases=new (uint Id,int Min,uint Exp,uint Gold,int Npc,int NextFloor,(long,long)[] Items)[]{
            (3227,30,165032,1512,26,0,[]),
            (3228,30,278316,1512,-1,0,[]),
            (3229,30,278316,1512,-2,0,[]),
            (3230,30,278316,1512,-1,31,[(101010376,1)]),
            (3231,31,180684,1584,155,0,[]),
            (3232,31,304708,1584,-1,0,[]),
            (3233,31,304708,1584,-2,0,[]),
            (3234,31,180684,1584,554,0,[]),
            (3235,31,180684,1584,305,0,[]),
            (3236,31,304708,1584,-1,32,[])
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
                &&!SirocoQuestChain.IsRangeQuest(q.Id),"ordinary objective");
            var reward=QuestRewards.Resolve(row,q.Id,ushort.MaxValue);
            Require(reward is { }&&reward.Value.Exp==q.Exp&&reward.Value.Gold==q.Gold
                &&reward.Value.Items.SequenceEqual(q.Items),"original fixed arithmetic, not a claim");
            if(q.Npc>=0){
                Require(NpcQuests.Handles(q.Id)&&NpcQuests.Destination(q.Id)==q.Npc
                    &&!NpcQuests.Eligible(row,q.Id)&&NpcQuests.Items(q.Id).Length==0
                    &&NpcQuests.Remaining(row,q.Id)==1,"ordinary unaccepted NPC meeting");
                // Original first contact: 3227/3231 Town41/1; 3234/3235 Town41/0.
                Require(TownResume.RegionAccessAllowed(row,41,0)&&TownResume.RegionAccessAllowed(row,41,1),
                    "earlier actual region requirement metadata");
            }else{
                var layout=SirocoQuestChain.ForQuest(q.Id)??throw new InvalidDataException("original route absent");
                var expected=q.Id switch{
                    3228=>(31u,2,7,91301u,91307u),
                    3229=>(31u,3,7,91311u,91317u),
                    3230=>(31u,4,7,91321u,91327u),
                    3232=>(32u,2,7,91331u,91337u),
                    3233=>(32u,3,8,91341u,91348u),
                    _=>(32u,4,7,91351u,91357u)
                };
                Require(layout.Quest==q.Id&&layout.Dungeon==expected.Item1&&layout.Maze==expected.Item2
                    &&layout.Rooms.Length==expected.Item3&&layout.First==expected.Item4
                    &&layout.Boss==expected.Item5&&layout.Rooms.All(r=>!r.Layer)
                    &&!SirocoQuestChain.IsEndRoom(layout,layout.First),"source static route geometry");
                if(q.Id is 3229 or 3233){
                    var def=QuestCollectionDrops.Get(q.Id)??throw new InvalidDataException("source collection absent");
                    int item=q.Id==3229?10164820:10164861;
                    int amount=q.Id==3229?25:30;
                    int firstCode=q.Id==3229?400:420;
                    int dungeon=(int)expected.Item1;
                    Require(layout.Target==0&&def.Requirements.SequenceEqual(new[]{item,amount})
                        &&def.Dungeons.SequenceEqual(new[]{dungeon,-1})&&def.Rules.Length==2
                        &&QuestCollectionDrops.Required(def).Count==1
                        &&QuestCollectionDrops.Required(def).GetValueOrDefault(item)==amount,
                        "actual source collection metadata");
                    for(int index=0;index<def.Rules.Length;index++){
                        int[] rule=def.Rules[index];
                        Require(rule.SequenceEqual(new[]{firstCode+index,1,dungeon,-1,item,1,100,amount})
                            &&QuestCollectionDrops.Matches(def,rule,(uint)dungeon,0,(uint)(firstCode+index),1)
                            &&!QuestCollectionDrops.Matches(def,rule,(uint)dungeon+1,0,(uint)(firstCode+index),1)
                            &&!QuestCollectionDrops.Matches(def,rule,(uint)dungeon,0,(uint)(firstCode+index),3)
                            &&!QuestCollectionDrops.Matches(def,rule,(uint)dungeon,0,(uint)(firstCode+index+2),1),
                            "pure original eligible type/dungeon and negatives");
                    }
                    Require(QuestCollectionDrops.Held(row,item)==0&&QuestCollectionDrops.Remaining(row,q.Id)==1,
                        "no actual collection held; no material created");
                }else Require(!QuestCollectionDrops.Handles(q.Id)&&layout.Target==expected.Item5
                    &&SirocoQuestChain.IsEndRoom(layout,layout.Target),"ordinary target metadata");
                Require(!NpcQuests.Handles(q.Id)&&StoryScene.For(q.Id)==null
                    &&!StoryFullClear.Required(q.Id)&&!EpicQuests.IsMapStep(q.Id)
                    &&!EpicQuests.IsQuestClear(q.Id)&&!CharStore.WisdomReady(row,q.Id)
                    &&SirocoQuestChain.ForDungeon(layout.Dungeon,Array.Empty<uint>(),row)==null,
                    "no active route from a static catalog");
                Require(StoryEntry.At(41,2) is {Id:11,Level:30,Finished:3223}
                    &&TownResume.RegionAccessAllowed(row,41,2),"ordinary separate gate metadata");
                var door=StoryEntry.ForSelection(row,layout.Dungeon)??throw new InvalidDataException("original door absent");
                Require(door.Gate==11&&door.Level==q.Min&&door.StartCost==1
                    &&door.Active.Length==0&&door.Finished.Length==0,"static door, no current admission");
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
        Console.WriteLine($"CSHARP_3227_3236_PURE_PASS cases={verified} npc=4 static-routes=6 collections=2 rules=4 fixed-item-rows=1 gate11=true no-state=true no-db=true");
    }
}
