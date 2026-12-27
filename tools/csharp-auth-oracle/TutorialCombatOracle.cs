using System.Reflection;
using System.Text.Json;
using System.Text.Json.Nodes;
using FreshRoot;

// Only original rule inputs and constructor templates are exported here.
// Actual dispatch/state cases are kept separate from production metadata.
internal static class NativeTutorialCombatOracle
{
    private const BindingFlags Static=BindingFlags.Static|BindingFlags.Public|BindingFlags.NonPublic;
    internal static object ReadGrowth(){
        var method=typeof(CharStore).GetMethod("WithExpAndLevel",Static)!;var cases=new List<object>();
        foreach(int job in Enumerable.Range(0,16))foreach(int branch in Enumerable.Range(0,6)){
            if(!SkillBranches.HasBranch(job,branch))continue;
            foreach(var (oldLevel,level) in new[]{(1,2),(4,5),(9,10),(14,15),(49,50),(74,75),(94,95),(99,100)})foreach(int variation in new[]{0,1,2}){
                byte grow=(byte)(branch+(variation==2&&oldLevel>=49?16:0));
                var state=JsonNode.Parse(CharStore.NewState(job,oldLevel,grow))!.AsObject();
                if(variation==1){
                    var previous=SkillBranches.Initial(grow,oldLevel,job).ToDictionary(r=>r[0],r=>r);
                    var next=SkillBranches.Initial(grow,level,job);var skills=CharStore.GetSkills(new CharRow(1,"growth",0,"growth",oldLevel,job,state.ToJsonString()));
                    foreach(var floor in next)if(floor[1]>(previous.TryGetValue(floor[0],out var prior)?prior[1]:0))skills[floor[0]]=(floor[1],skills.TryGetValue(floor[0],out var known)?known.Slot:floor[2]);
                    state["skills"]=JsonSerializer.SerializeToNode(skills.OrderBy(p=>p.Key).Select(p=>new[]{p.Key,p.Value.Level,p.Value.Slot}).ToArray());state["sp_spent"]=9999;
                    state["completed_quests"]=new JsonArray(6413);
                }
                if(variation==2){
                    state["expert_job"]=new JsonObject{["id"]=1,["level"]=1,["exp"]=500,["machine_level"]=0,["recipes"]=new JsonArray()};
                }
                var row=new CharRow(1,"tutorial_growth",0,"growth",oldLevel,job,state.ToJsonString());ulong total=CharStore.TotalExpForLevel(level);
                string expected=(string)method.Invoke(null,[row.StateJson,total,level])!;
                cases.Add(new{Name=$"tutorial-growth-{job}-{grow}-{oldLevel}-{level}-{variation}",Input=row,TotalExperience=total,Level=level,Final=row with{Level=level,StateJson=expected}});
            }
        }
        Console.WriteLine($"CSHARP_TUTORIAL_GROWTH_SOURCE_PASS cases={cases.Count} source=WithExpAndLevel free-skills=grant refund=overlap expert=refresh");
        return new{Cases=cases};
    }
    internal static object ReadMetadata(){
        var assembly=typeof(GameServer).Assembly;
        var mod=assembly.GetType("FreshRoot.ModCatalog")!.GetProperty("Data",Static)!.GetValue(null)!;
        var coins=JsonSerializer.SerializeToElement(mod.GetType().GetProperty("Coins",BindingFlags.Instance|BindingFlags.Public|BindingFlags.NonPublic)!.GetValue(mod));
        var story=typeof(GameServer).GetMethod("IsStoryDropRoom",Static)!;
        var noExp=assembly.GetType("FreshRoot.StoryEntry")!.GetMethod("NoCombatExp",Static)!;
        var routes=TutorialCatalog.Routes.Select(route=>{
            var row=new CharRow(1,"tutorial_metadata_owner",0,"metadata",1,route.Job,CharStore.NewState(route.Job,growType:(byte)route.Grow));
            var session=new GameSession{Account=row.AccountId,Authed=true,Selected=row,Phase="Dungeon",DungeonId=route.Dungeon,MapId=Packets.DungeonFirstRoom(route.Dungeon),DungeonEnteredAt=DateTimeOffset.UnixEpoch.AddDays(1)};
            var worn=CharStore.GetEquipment(row).Select(e=>new{Part=e.EquipSlot,Item=e.ItemId,Maximum=RepairCatalog.MaxDurability((int)e.ItemId)}).ToArray();
            return new{route.Job,route.Grow,route.Dungeon,route.EventOnly,StoryDrops=(bool)story.Invoke(null,[session])!,NoCombatExp=(bool)noExp.Invoke(null,[route.Dungeon])!,StarterWear=worn};
        }).ToArray();
        var rooms=TutorialCatalog.Rooms.Select(room=>new{
            Map=room.Id,room.X,room.Y,room.Enemies,Boss=TutorialCatalog.IsBoss(room.Id),NativeBoss=Packets.IsBossRoom(room.Id),
            Monsters=Packets.BaseRoomMonsters(room.Id).Select(m=>new{Actor=m.Item1,Code=m.Item2,Level=m.Item3,WireType=m.Item4,Special=m.Item5,Team=m.Item6,Friend=Packets.IsExtendedFriend(room.Id,m.Item1)}).ToArray()
        }).ToArray();
        var templates=new{
            Experience37=Packets.ExpBody(1,0,0),
            Clear170=S100LogBytes.Op38_Clear170(0,0,0,0),
            EmptyGround=Packets.GroundDeath(0,0,Array.Empty<DungeonGroundDrop>())
        };
        var monsterExp=(uint[])typeof(Packets).GetField("MonsterExpTable",Static)!.GetValue(null)!;
        var difficulty=(double[])typeof(Packets).GetField("DifficultyExpRate",Static)!.GetValue(null)!;
        var penalty=Enumerable.Range(-20,41).Select(diff=>new{Difference=diff,Rate=Packets.LevelPenalty(50,50+diff)}).ToArray();
        Console.WriteLine($"CSHARP_TUTORIAL_COMBAT_METADATA_SOURCE_PASS routes={routes.Length} rooms={rooms.Length} monster-exp={monsterExp.Length} rules=original templates=constructors");
        return new{Schema=1,SourceCommit="68d38fbd5e2a26e6cbef6a500325a27299ddac1f",Routes=routes,Rooms=rooms,MonsterExperience=monsterExp,DifficultyRates=difficulty,LevelPenalties=penalty,ModCoins=coins,Templates=templates};
    }
}
