using System.Reflection;
using System.Security.Cryptography;
using System.Text.Json;
using FreshRoot;

internal static class NativeTutorialMetadata
{
    internal static object Read(){
        using var input=typeof(TutorialCatalog).Assembly.GetManifestResourceStream("FreshRoot.tutorial-data.json")!;using var raw=new MemoryStream();input.CopyTo(raw);var bytes=raw.ToArray();
        var templates=new Dictionary<string,byte[]>();
        foreach(string name in new[]{"DungeonOp5","DungeonOp2_637","DungeonOp2_549","ItemHead13","Town1437","Town537_0","Town537_1","Town537_2","Town537_3","Town1947","Town1617","Town86","Town251","TownOp120Noti"})templates[name]=(byte[])typeof(S100LogBytes).GetField(name,BindingFlags.Public|BindingFlags.Static)!.GetValue(null)!;
        var objectives=JsonSerializer.SerializeToElement(typeof(EpicQuests).GetProperty("Objectives",BindingFlags.NonPublic|BindingFlags.Static)!.GetValue(null)!);
        var clears=objectives.GetProperty("DungeonClears").Deserialize<EpicQuests.ClearDef[]>()!;
        var autos=objectives.GetProperty("AutoAccept").EnumerateArray().ToArray();
        var dungeons=TutorialCatalog.Routes.Select(r=>r.Dungeon).Distinct().Select(id=>{var body=Packets.DungeonInfo(id,0);TutorialCatalog.ApplyInfo(body,id);var quests=clears.Where(c=>c.AppliesTo(id,0)&&QuestCatalog.IsAutoMission(c.Quest)).Select(c=>c.Quest).Concat(autos.Where(a=>a.GetProperty("Dungeons").EnumerateArray().Any(v=>v.GetUInt32()==id)).Select(a=>a.GetProperty("Quest").GetUInt32())).ToArray();return new{Dungeon=id,FirstMap=Packets.DungeonFirstRoom(id),Rooms=Packets.DungeonRooms(id),Body28=body,OnEntryQuests=quests};}).ToArray();
        var maps=TutorialCatalog.Rooms.Select(r=>new{Map=r.Id,Body29=Packets.StartMap(r.Id,523124044u)}).ToArray();
        Console.WriteLine($"CSHARP_TUTORIAL_METADATA_SOURCE_PASS routes={TutorialCatalog.Routes.Length} layouts={TutorialCatalog.Layouts.Length} rooms={TutorialCatalog.Rooms.Length} templates={templates.Count} factory=dungeon-info,start-map seed=523124044");
        return new{Schema=1,SourceCommit="68d38fbd5e2a26e6cbef6a500325a27299ddac1f",RawCatalog=JsonSerializer.Deserialize<JsonElement>(bytes),RawCatalogSha256=Convert.ToHexString(SHA256.HashData(bytes)).ToLowerInvariant(),Routes=TutorialCatalog.Routes,Layouts=TutorialCatalog.Layouts,Rooms=TutorialCatalog.Rooms,MapSeed=523124044u,Templates=templates,Dungeons=dungeons,Maps=maps};
    }
}
