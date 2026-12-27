using System.Reflection;
using System.Text.Json;
using System.Text.Json.Nodes;
using FreshRoot;
using MySqlConnector;

// Only original rule inputs and constructor templates are exported here.
// Actual dispatch/state cases are kept separate from production metadata.
internal static class NativeTutorialCombatOracle
{
    private const BindingFlags Static=BindingFlags.Static|BindingFlags.Public|BindingFlags.NonPublic;
    private const BindingFlags Private=BindingFlags.Instance|BindingFlags.NonPublic;
    private static JsonElement World(string connection){using var db=new MySqlConnection(connection);db.Open();using var cmd=new MySqlCommand("SELECT globals_json FROM cn100_world WHERE singleton=1",db);return JsonSerializer.Deserialize<JsonElement>((string)cmd.ExecuteScalar()!);}
    private static CharRow Physical(string connection,int id){using var db=new MySqlConnection(connection);db.Open();using var cmd=new MySqlCommand("SELECT snapshot_json FROM cn100_characters WHERE character_id=@id",db);cmd.Parameters.AddWithValue("@id",id);return JsonSerializer.Deserialize<CharRow>((string)cmd.ExecuteScalar()!)!;}
    private static async Task<byte[][]> Frames(MemoryStream stream){stream.Position=0;var frames=new List<byte[]>();while(stream.Position<stream.Length)frames.Add(await Wire.ReadServerFrameAsync(stream,CancellationToken.None));return frames.ToArray();}
    internal static async Task<object> ReadCompletion(string connection,FileLog log,string output,CharRow prototype){
        var cases=new List<object>();var complete=typeof(GameServer).GetMethod("CompleteNativeTutorialRoomAsync",Private)!;
        for(int routeIndex=0;routeIndex<TutorialCatalog.Routes.Length;routeIndex++)for(int variant=0;variant<7;variant++){
            var route=TutorialCatalog.Routes[routeIndex];var layout=TutorialCatalog.Find(route.Dungeon);var map=variant==6?layout.Rooms.First():layout.Rooms.First(room=>room.X==layout.BossX&&room.Y==layout.BossY);var room=TutorialCatalog.Map(map.Id);
            var fixture=NativeGameOracle.PreviewStore(connection,log,Path.Combine(output,"tutorial-completion-preview"));var sql=Environment.GetEnvironmentVariable("CN100_PREVIEW_CONNECTION")!;
            var state=JsonNode.Parse(CharStore.NewState(route.Job,growType:(byte)route.Grow))!.AsObject();state["tutorial_finished"]=variant==4;
            var seeded=prototype with{Job=route.Job,Level=1,StateJson=state.ToJsonString()};NativeGuildOracle.Seed(fixture.Store,seeded,0);var row=fixture.Store.FindCharacter(seeded.Id)!;
            var game=new GameServer(fixture.Config,fixture.Store,log,new AuthPending());using var stream=new MemoryStream();var session=new GameSession{Authed=true,Account=row.AccountId,Selected=row,Roster=fixture.Store.ListCharacters(row.AccountId),Stream=stream,Phase="Dungeon",DungeonId=route.Dungeon,MapId=map.Id,DungeonEnteredAt=DateTimeOffset.UnixEpoch.AddDays(1),Op31Sent=variant==5,Perks=SoloPerks.Legacy,GamePort=10019};
            var kills=variant switch{1=>room.Monsters.Where(m=>m.Length>3&&(m[3]==3||m[3]==8)).Select(m=>(uint)m[0]),2 or 4 or 5 or 6=>room.Enemies.Select(n=>(uint)n),3=>room.Enemies.SkipLast(1).Select(n=>(uint)n),_=>Enumerable.Empty<uint>()};
            session.RoomKills.UnionWith(kills);var before=NativeRoomLoadingOracle.View(session);var physical=Physical(sql,row.Id);var world=World(sql);
            await (Task)complete.Invoke(game,[stream,session])!;var frames=await Frames(stream);
            cases.Add(new{Name=$"tutorial-completion-{routeIndex}-{variant}",Route=routeIndex,Variant=variant,Input=physical,RuntimeBefore=before,BeforeWorld=world,Final=Physical(sql,row.Id),RuntimeAfter=NativeRoomLoadingOracle.View(session),AfterWorld=World(sql),Frames=frames});
        }
        Console.WriteLine($"CSHARP_TUTORIAL_COMPLETION_SOURCE_PASS cases={cases.Count} routes=18 source=CompleteNativeTutorialRoomAsync enemies=actual bosses=actual flag=real-store");
        return new{Cases=cases};
    }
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
            return new{route.Job,route.Grow,route.Dungeon,route.EventOnly,StoryDrops=(bool)story.Invoke(null,[session])!,NoCombatExp=(bool)noExp.Invoke(null,[route.Dungeon])!,BladeBasis=BladeSongDungeons.Find(route.Dungeon)?.BasisLevel??0,StarterWear=worn};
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
        var bladeBonus=(double[])typeof(BladeSongDungeons).GetField("ExpLevelBonus",Static)!.GetValue(null)!;
        var bladePenalty=(double[])typeof(BladeSongDungeons).GetField("ExpPenaltyTable",Static)!.GetValue(null)!;
        return new{Schema=1,SourceCommit="68d38fbd5e2a26e6cbef6a500325a27299ddac1f",Routes=routes,Rooms=rooms,MonsterExperience=monsterExp,DifficultyRates=difficulty,LevelPenalties=penalty,BladeBonus=bladeBonus,BladePenalty=bladePenalty,ModCoins=coins,Templates=templates};
    }
}
