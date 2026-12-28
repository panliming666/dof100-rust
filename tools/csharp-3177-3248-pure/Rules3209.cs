using System.Text.Json;
using FreshRoot;

internal static class Rules3209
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
            if(!yes)throw new InvalidDataException("3209-3218 source pure check failed: "+label);
        }
        static CharRow View(int level,uint[] done)=>new(1,"synthetic",0,"Local",level,9,
            JsonSerializer.Serialize(new {level,exp=CharStore.TotalExpForLevel(level),grow_type=0,
                accepted_quests=Array.Empty<uint>(),completed_quests=done}));
        string directory=Path.Combine(Path.GetTempPath(),"cn100-3209-pure-"+Guid.NewGuid().ToString("N"));
        Require(!Directory.Exists(directory)&&!File.Exists(directory),"fresh temporary location");
        var activity=new ActivityControl(directory);
        var original=activity.Read();
        Require(!original.MasterEnabled,"normal default activity");
        uint[] prior=[3145,4873,3157,3054,3146,3147,3148,4875,3149,3150,3151,3152,3153,3154,3155,3156,
            3158,3159,3160,3161,3162,3163,3164,3165,3166,3167,3168,3169,3170,3171,3172,3173,3174,3175,3176,3177,3178,3179,3180,3181,3182,3184,3185,3186,3187,3188,3189,3190,3191,3192,3193,3194,3195,3196,3197,3198,3199,3200,3201,3202,3203,3204,3205,3206,3207,3208];
        var cases=new (uint Id,int Min,uint Exp,uint Gold,int Npc,int NextFloor,(long,long)[] Items)[]{
            (3209,29,150268,0,-4,0,[(22053,1)]),
            (3210,29,257496,1440,-3,0,[]),
            (3211,29,257496,1440,-1,30,[(100310842,1),(100320651,1),(100310583,1)]),
            (3212,30,282800,0,-1,0,[(10162711,1)]),
            (3213,30,282800,1512,-1,0,[]),
            (3214,30,282800,1512,-1,0,[]),
            (3215,30,282800,1512,-1,0,[]),
            (3216,30,165032,1512,19,0,[]),
            (3217,30,165032,1512,148,0,[]),
            (3218,30,165032,1512,-5,0,[])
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
                &&reward.Value.Items.SequenceEqual(q.Items),"original fixed arithmetic, not a claim");
            if(q.Npc>=0){
                Require(NpcQuests.Handles(q.Id)&&NpcQuests.Destination(q.Id)==q.Npc
                    &&!NpcQuests.Eligible(row,q.Id)&&NpcQuests.Items(q.Id).Length==0
                    &&NpcQuests.Remaining(row,q.Id)==1,"ordinary unaccepted NPC meeting");
                // Original first-contact location: 3216 Town40/1,4,6; 3217 Town39/1.
                Require(TownResume.RegionAccessAllowed(row,40,1)&&TownResume.RegionAccessAllowed(row,39,1),
                    "earlier ordinary regions");
            }else if(q.Id==3209){
                var def=QuestCollectionDrops.Get(q.Id)??throw new InvalidDataException("source seeking absent");
                Require(def.Requirements.SequenceEqual(new[]{3037,100})&&def.Dungeons.Length==0
                    &&def.Rules.Length==0&&QuestCollectionDrops.Held(row,3037)==0
                    &&QuestCollectionDrops.Remaining(row,q.Id)==1&&!NpcQuests.Handles(q.Id)
                    &&!SirocoQuestChain.IsRangeQuest(q.Id),"material absent, no monster-drop rule");
            }else if(q.Id==3218){
                Require(!NpcQuests.Handles(q.Id)&&SirocoQuestChain.IsRangeQuest(q.Id)
                    &&EpicQuests.Range(q.Id)?.SequenceEqual(new[]{39,0,932,159,800,300})==true
                    &&TownResume.RegionAccessAllowed(row,39,0)&&!CharStore.WisdomReady(row,q.Id),
                    "ordinary floor rectangle, not observed arrival");
            }else{
                var layout=SirocoQuestChain.ForQuest(q.Id)??throw new InvalidDataException("original layout absent");
                var expected=q.Id switch{
                    3210=>(27u,1,7,53502u,53508u),
                    3211=>(27u,2,7,53509u,53515u),
                    3212=>(26u,1,7,53516u,53522u),
                    3213=>(26u,2,7,53523u,53529u),
                    3214=>(26u,3,8,53530u,53536u),
                    _=>(26u,4,7,53537u,53543u)
                };
                Require(layout.Quest==q.Id&&layout.Dungeon==expected.Item1&&layout.Maze==expected.Item2
                    &&layout.Rooms.Length==expected.Item3&&layout.First==expected.Item4
                    &&layout.Boss==expected.Item5&&!SirocoQuestChain.IsEndRoom(layout,layout.First),
                    "original static route geometry");
                if(q.Id==3214){
                    var layer=layout.Rooms.Single(r=>r.Layer);
                    var main=layout.Rooms.Single(r=>r.Id==layout.First);
                    Require(layer.Id==53544&&main.X==layer.X&&main.Y==layer.Y
                        &&SirocoQuestChain.NextLayer(layout,main)==layer
                        &&SirocoQuestChain.NextLayer(layout,layer)==main
                        &&!SirocoQuestChain.IsEndRoom(layout,layer.Id),"separate optional layer");
                }else Require(layout.Rooms.All(r=>!r.Layer),"ordinary surface layout");
                if(q.Id==3210){
                    var hunt=EpicQuests.GetHunt(q.Id)??throw new InvalidDataException("original hunt absent");
                    Require(layout.Target==0&&EpicQuests.IsHunt(q.Id)
                        &&hunt.Targets.Select(t=>(t.Dungeon,t.Monster,t.Count,t.Kind))
                            .SequenceEqual(new[]{(27,80456,1,3)})
                        &&EpicQuests.HuntRemaining(row,q.Id)==1
                        &&QuestObjects.Find(27,53508,80456) is {Quest:3210,Count:1,Collection:false},
                        "genuine passive object requirement still unmet");
                    // Original AllowsClear asks for the current run's actual
                    // destroyed object; this pure test never generates a report.
                }else Require(!EpicQuests.IsHunt(q.Id)&&layout.Target==expected.Item5
                    &&SirocoQuestChain.IsEndRoom(layout,layout.Target),"ordinary base terminal");
                if(q.Id==3214){
                    Require(StoryScene.For(q.Id) is {Quest:3214,Dungeon:26,Map:53536,Object:80459,
                        Cinematic:0,Fight:0,ExitLayer:0,Terminal:0,Trigger:0},
                        "original 3214 scene requires its own final object");
                    // Original StoryScene.EndConfirmed requires the genuine current
                    // route and the destroyed object in that same run. A static
                    // target or optional layer cannot prove the scene ended.
                }else Require(StoryScene.For(q.Id)==null,"no separate scene for this quest");
                Require(!NpcQuests.Handles(q.Id)
                    &&!StoryFullClear.Required(q.Id)&&!EpicQuests.IsMapStep(q.Id)
                    &&!EpicQuests.IsQuestClear(q.Id)&&!CharStore.WisdomReady(row,q.Id)
                    &&SirocoQuestChain.ForDungeon(layout.Dungeon,Array.Empty<uint>(),row)==null,
                    "no active route from a static catalog");
                Require(StoryEntry.At(40,4) is {Id:4,Level:24,Finished:3194}
                    &&TownResume.RegionAccessAllowed(row,40,4),"original separate ordinary gate");
                var door=StoryEntry.ForSelection(row,layout.Dungeon)??throw new InvalidDataException("original door absent");
                // D26 map minimum is 29, but 3212–3215 quests need 30.
                Require(door.Gate==4&&door.Level==29&&door.StartCost==1
                    &&door.Active.Length==0&&door.Finished.Length==0,"ordinary static door, no current admission");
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
        Console.WriteLine($"CSHARP_3209_3218_PURE_PASS cases={verified} npc=2 seek=1 range=1 static-routes=6 object-hunt=1 scene-object=1 layer=1 fixed-item-rows=5 gate4=true floor30=true no-state=true no-db=true");
    }
}
