using System.Reflection;
using FreshRoot;

internal static class NativeOrdinaryThreeRoomOracle
{
    internal static object Metadata(){
        var layouts=SirocoQuestChain.Layouts.Value.Where(l=>l.Dungeon==3).ToArray();
        var doors=(Dictionary<(uint Quest,uint Dungeon),string[]>)typeof(StoryRouteDoors).GetField("Doors",BindingFlags.Static|BindingFlags.NonPublic)!.GetValue(null)!;
        var layered=(Dictionary<(uint Quest,uint Dungeon),string[]>)typeof(StoryRouteDoors).GetField("LayeredDoors",BindingFlags.Static|BindingFlags.NonPublic)!.GetValue(null)!;
        var ordinary=Packets.DungeonRooms(3).Select((map,index)=>{if(!Packets.TryOrdinaryRoomCoordinates(3,index,map,out var x,out var y))throw new InvalidDataException("Original ordinary3 cell missing");return new{Id=map,X=x,Y=y,Layer=false};}).ToArray();
        var maps=ordinary.Select(c=>c.Id).Concat(layouts.SelectMany(l=>l.Rooms.Select(r=>r.Id))).Distinct().Select(map=>new{Map=map,Body29=Packets.StartMap(map,523124044),RoomMonsterCount=Packets.RoomMonsterCount(map),BossRoom=Packets.IsBossRoom(map),Actors=Packets.BaseRoomMonsters(map).Select(m=>new{Id=m.Item1,Code=m.Item2,Level=m.Item3,Kind=m.Item4,Special=m.Item5,Friend=Packets.IsExtendedFriend(map,m.Item1),Boss=Packets.RoomBossPlacement(map,m.Item1,m.Item2,m.Item4)}).ToArray()}).ToArray();
        Console.WriteLine($"CSHARP_ORDINARY3_ROOM_METADATA_SOURCE_PASS ordinary={ordinary.Length} mazes={layouts.Length} maps={maps.Length}");
        return new{Schema=1,SourceCommit="68d38fbd5e2a26e6cbef6a500325a27299ddac1f",Dungeon=3,Ordinary=ordinary,Layouts=layouts.Select(l=>new{Layout=l,Doors=doors.GetValueOrDefault((l.Quest,l.Dungeon)),LayeredDoors=layered.GetValueOrDefault((l.Quest,l.Dungeon)),Scene=StoryScene.For(l.Quest),FullClearRequired=StoryFullClear.Required(l.Quest)}).ToArray(),Maps=maps};
    }
}
