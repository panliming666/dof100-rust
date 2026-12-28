using System.Text.Json;
using FreshRoot;

internal static class Rules3197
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
            if(!yes)throw new InvalidDataException("3197-3208 source pure check failed: "+label);
        }
        static CharRow View(int level,uint[] done)=>new(1,"synthetic",0,"Local",level,9,
            JsonSerializer.Serialize(new {level,exp=CharStore.TotalExpForLevel(level),grow_type=0,
                accepted_quests=Array.Empty<uint>(),completed_quests=done}));
        string directory=Path.Combine(Path.GetTempPath(),"cn100-3197-pure-"+Guid.NewGuid().ToString("N"));
        Require(!Directory.Exists(directory)&&!File.Exists(directory),"fresh temporary location");
        var activity=new ActivityControl(directory);
        var original=activity.Read();
        Require(!original.MasterEnabled,"normal default activity");
        uint[] prior=[3145,4873,3157,3054,3146,3147,3148,4875,3149,3150,3151,3152,3153,3154,3155,3156,
            3158,3159,3160,3161,3162,3163,3164,3165,3166,3167,3168,3169,3170,3171,3172,3173,3174,3175,3176,3177,3178,3179,3180,3181,3182,3184,3185,3186,3187,3188,3189,3190,3191,3192,3193,3194,3195,3196];
        var cases=new (uint Id,int Min,uint Exp,uint Gold,int Npc,int NextFloor,(long,long)[] Items)[]{
            (3197,24,152324,1152,-1,0,[]),
            (3198,24,152324,1152,-1,25,[(101010375,1)]),
            (3199,25,170632,1210,-1,0,[]),
            (3200,25,170632,1210,-1,26,[]),
            (3201,26,190264,1267,-1,0,[]),
            (3202,26,190264,1267,-1,27,[(100080168,1),(100130161,1)]),
            (3203,27,211260,1325,-2,0,[]),
            (3204,27,211260,1325,-1,28,[]),
            (3205,28,233664,1382,-3,0,[]),
            (3206,28,233664,1382,-1,29,[(100180149,1),(100230150,1),(100280135,1)]),
            (3207,29,150268,1440,19,0,[]),
            (3208,29,150268,1440,11,0,[])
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
                &&!SirocoQuestChain.IsRangeQuest(q.Id)&&!EpicQuests.IsSimpleTrigger(q.Id),"ordinary objective");
            var reward=QuestRewards.Resolve(row,q.Id,ushort.MaxValue);
            Require(reward is { }&&reward.Value.Exp==q.Exp&&reward.Value.Gold==q.Gold
                &&reward.Value.Items.SequenceEqual(q.Items),"original fixed arithmetic, not a claim");
            if(q.Npc>=0){
                Require(NpcQuests.Handles(q.Id)&&NpcQuests.Destination(q.Id)==q.Npc
                    &&!NpcQuests.Eligible(row,q.Id)&&NpcQuests.Items(q.Id).Length==0
                    &&NpcQuests.Remaining(row,q.Id)==1,"ordinary unaccepted NPC meeting");
                // Original GameServer.NpcQuests.cs first contact: 40/1 or4 or6.
                // Replay geometry is not evidence of a completed meeting.
                Require(TownResume.RegionAccessAllowed(row,40,1),"earlier ordinary region");
            }else{
                var layout=SirocoQuestChain.ForQuest(q.Id)??throw new InvalidDataException("original layout absent");
                var expected=q.Id switch{
                    3197=>(21u,1,7,53351u,53357u),
                    3198=>(21u,2,7,53358u,53364u),
                    3199=>(22u,1,7,53365u,53371u),
                    3200=>(22u,2,7,53372u,53378u),
                    3201=>(23u,1,7,53379u,53385u),
                    3202=>(23u,2,7,53386u,53392u),
                    3203=>(24u,1,7,53393u,53399u),
                    3204=>(24u,2,8,53480u,53486u),
                    3205=>(25u,2,7,53487u,53493u),
                    _=>(25u,3,7,53494u,53500u)
                };
                Require(layout.Quest==q.Id&&layout.Dungeon==expected.Item1&&layout.Maze==expected.Item2
                    &&layout.Rooms.Length==expected.Item3&&layout.First==expected.Item4
                    &&layout.Boss==expected.Item5&&!SirocoQuestChain.IsEndRoom(layout,layout.First),
                    "original static route geometry");
                if(q.Id==3204){
                    var layer=layout.Rooms.Single(r=>r.Layer);
                    var main=layout.Rooms.Single(r=>r.Id==layout.First);
                    Require(layer.Id==53501&&main.X==layer.X&&main.Y==layer.Y
                        &&SirocoQuestChain.NextLayer(layout,main)==layer
                        &&SirocoQuestChain.NextLayer(layout,layer)==main
                        &&!SirocoQuestChain.IsEndRoom(layout,layer.Id),"separate optional layer, not a terminal");
                }else Require(layout.Rooms.All(r=>!r.Layer),"ordinary surface layout");
                if(q.Id is 3203 or 3205){
                    Require(layout.Target==0&&EpicQuests.IsHunt(q.Id),"hunt progress, not ordinary task-ready inference");
                    var hunt=EpicQuests.GetHunt(q.Id)??throw new InvalidDataException("original hunt definition absent");
                    if(q.Id==3203){
                        Require(hunt.Targets.Select(t=>(t.Dungeon,t.Monster,t.Count,t.Kind))
                            .SequenceEqual(new[]{(24,271,4,1),(24,272,6,1),(24,280,7,1)})
                            &&EpicQuests.HuntRemaining(row,q.Id)==17,"all actual monster counts missing");
                    }else{
                        Require(hunt.Targets.Select(t=>(t.Dungeon,t.Monster,t.Count,t.Kind))
                            .SequenceEqual(new[]{(25,80458,1,3)})
                            &&EpicQuests.HuntRemaining(row,q.Id)==1
                            &&QuestObjects.Find(25,53493,80458) is {Quest:3205,Count:1,Collection:false},
                            "original passive object requirement remains unmet");
                        // Original AllowsClear further requires a genuine current
                        // run's destroyed-object evidence. No object report generated.
                    }
                }else Require(!EpicQuests.IsHunt(q.Id)&&layout.Target==expected.Item5
                    &&SirocoQuestChain.IsEndRoom(layout,layout.Target),"ordinary base terminal");
                Require(!NpcQuests.Handles(q.Id)&&StoryScene.For(q.Id)==null
                    &&!StoryFullClear.Required(q.Id)&&!EpicQuests.IsMapStep(q.Id)
                    &&!EpicQuests.IsQuestClear(q.Id)&&!CharStore.WisdomReady(row,q.Id)
                    &&SirocoQuestChain.ForDungeon(layout.Dungeon,Array.Empty<uint>(),row)==null,
                    "no active route from a static catalog");
                Require(StoryEntry.At(40,4) is {Id:4,Level:24,Finished:3194}
                    &&TownResume.RegionAccessAllowed(row,40,4),"original separate ordinary gate");
                var door=StoryEntry.ForSelection(row,layout.Dungeon)??throw new InvalidDataException("original door absent");
                Require(door.Gate==4&&door.Level==q.Min&&door.StartCost==1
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
        Console.WriteLine($"CSHARP_3197_3208_PURE_PASS cases={verified} npc=2 static-routes=10 hunt=1 object-hunt=1 layer=1 fixed-item-rows=6 gate4=true no-state=true no-db=true");
    }
}
