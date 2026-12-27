using System.Reflection;
using System.Text.Json;
using FreshRoot;

// Only original rule inputs and constructor templates are exported here.
// Actual dispatch/state cases are kept separate from production metadata.
internal static class NativeTutorialCombatOracle
{
    private const BindingFlags Static=BindingFlags.Static|BindingFlags.Public|BindingFlags.NonPublic;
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
