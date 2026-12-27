using System.Collections;
using System.Reflection;
using System.Text.Json;
using FreshRoot;

internal static class NativeTownMovementOracle
{
    private const BindingFlags Private=BindingFlags.Instance|BindingFlags.NonPublic;
    internal static object Metadata(){
        var movement=new List<object>();
        foreach(string name in new[]{"Regions","PrivilegeOnly"})foreach(DictionaryEntry entry in (IDictionary)typeof(TownResume).GetField(name,BindingFlags.Static|BindingFlags.NonPublic)!.GetValue(null)!){var key=((uint Town,uint Area))entry.Key;if(key.Town==38)movement.Add(new{Town=key.Town,Area=key.Area,Public=name=="Regions",Rule=JsonSerializer.SerializeToElement(entry.Value)});}
        var layouts=SirocoQuestChain.Layouts.Value.Where(layout=>layout.Dungeon==3).ToArray();var maps=Packets.DungeonRooms(3).Concat(layouts.SelectMany(layout=>layout.Rooms.Select(room=>room.Id))).Distinct().Select(map=>new{Map=map,Body29=Packets.StartMap(map,523124044)}).ToArray();
        var objectives=JsonSerializer.SerializeToElement(typeof(EpicQuests).GetProperty("Objectives",BindingFlags.Static|BindingFlags.NonPublic)!.GetValue(null)!);var clears=objectives.GetProperty("DungeonClears").Deserialize<EpicQuests.ClearDef[]>()!;var autos=objectives.GetProperty("AutoAccept").EnumerateArray();
        var candidates=clears.Where(clear=>Enumerable.Range(0,5).Any(difficulty=>clear.AppliesTo(3,difficulty))&&QuestCatalog.IsAutoMission(clear.Quest)).Select(clear=>clear.Quest).Concat(autos.Where(auto=>auto.GetProperty("Dungeons").EnumerateArray().Any(id=>id.GetUInt32()==3)).Select(auto=>auto.GetProperty("Quest").GetUInt32())).Distinct().ToArray();
        Console.WriteLine($"CSHARP_TOWN_MOVEMENT_METADATA_SOURCE_PASS town38-regions={movement.Count} dungeon3-story-layouts={layouts.Length} dungeon3-maps={maps.Length} auto-entry={candidates.Length}");
        return new{Schema=1,SourceCommit="68d38fbd5e2a26e6cbef6a500325a27299ddac1f",MovementRegions=movement,Ordinary3=new{Dungeon=3,MapSeed=523124044,Gate=StoryEntry.At(38,2),Door=StoryEntry.ForSelection(null,3),EntryRule=EpicQuests.DungeonEntry(3),OnEntryCandidates=candidates,FirstMap=Packets.DungeonFirstRoom(3),Rooms=Packets.DungeonRooms(3),Layouts=layouts,Maps=maps,Body28=Packets.DungeonInfo(3,0)},Templates=new Dictionary<string,byte[]>{{"DungeonOp5",S100LogBytes.DungeonOp5}}};
    }
}
