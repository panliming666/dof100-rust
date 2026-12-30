using FreshRoot;
internal static class GuildClearMetadata
{
    internal static object Read()=>new{
        Schema=1,SourceCommit="fd72e69992bcdf9cf46257469944832420df8a28",Dungeon=100000151u,
        GuildCN.Minimum,GuildCN.Fame,GuildCN.SoloBonus,GuildCN.Solo,GuildCN.Cost,GuildCN.MemberLimit,GuildCN.Goals,
        Levels=Enumerable.Range(1,100).Select(level=>new{Level=level,Basis=Packets.GuildBasis(level),Recommended=AdventureRules.RecommendedDungeon(100000151u,level),Solo=GuildCN.QualifiesForSolo(new GameSession{DungeonId=100000151u},level,AdventureRules.RecommendedDungeon(100000151u,level))}).ToArray()
    };
}
