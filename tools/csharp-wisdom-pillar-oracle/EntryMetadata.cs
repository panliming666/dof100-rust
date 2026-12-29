using FreshRoot;
using System.Collections;
using System.Reflection;
using System.Text.Json;

internal static class EntryMetadata
{
    internal static void Read(string output)
    {
        const BindingFlags flags=BindingFlags.Static|BindingFlags.NonPublic;
        var lazy=typeof(Packets).GetField("ExtendedQuestRooms",flags)!.GetValue(null)!;
        var rooms=(IDictionary)lazy.GetType().GetProperty("Value")!.GetValue(lazy)!;
        var qlazy=typeof(QuestCatalog).GetField("ById",flags)!.GetValue(null)!;
        var quests=(IDictionary)qlazy.GetType().GetProperty("Value")!.GetValue(qlazy)!;
        var row=new CharRow(1,"wisdom_fixture",0,"Wisdom",96,0,"{}");
        var items=new long[]{10314853,490708185,490024545,490022159,10312874,490022559,490025793,490024541};
        var ranges=items.Select(item=>{var r=CharStore.BagRange(row,item);return new{Item=item,Start=r.Start,End=r.End};}).ToArray();
        var maps=new uint[]{100000221,100000222,100000491,100000492,100000493};
        var data=new{Schema=1,SourceCommit="fd72e69992bcdf9cf46257469944832420df8a28",Dungeon=100000151u,Seed=523124044u,Gate=StoryEntry.At(78,0),Door=StoryEntry.ForSelection(row,100000151),EntryRule=EpicQuests.DungeonEntry(100000151),AutoQuest=quests[9000u],AutoQuestParent=EpicQuests.ParentOf(9000),Ranges=ranges,Permission=S100LogBytes.DungeonOp5,Info=new[]{new{Difficulty=0,Body=Packets.DungeonInfo(100000151,0)},new{Difficulty=1,Body=Packets.DungeonInfo(100000151,1)}},Maps=maps.Select(map=>new{Map=map,Room=rooms[map],Bodies=new byte[]{0,3,6}.Select(kind=>new{Kind=kind,Body=Packets.StartMap(map,523124044,null,kind)}).ToArray()}).ToArray()};
        File.WriteAllBytes(output,JsonSerializer.SerializeToUtf8Bytes(data));
        Console.WriteLine("CSHARP_FD72_WISDOM_ENTRY_METADATA_PASS maps=5 ranges=8 types=3 no-mysql=true");
    }
}
