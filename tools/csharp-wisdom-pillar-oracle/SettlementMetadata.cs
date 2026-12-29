using FreshRoot;
using System.Collections;
using System.Reflection;

internal static class SettlementMetadata
{
    internal static object Read()
    {
        const BindingFlags flags=BindingFlags.Static|BindingFlags.NonPublic|BindingFlags.Public;
        object Lazy(Type type,string field){var lazy=type.GetField(field,flags)!.GetValue(null)!;return lazy.GetType().GetProperty("Value")!.GetValue(lazy)!;}
        var clears=((IDictionary)Lazy(typeof(EpicQuests),"Clears")).Values.Cast<EpicQuests.ClearDef>().Concat(((IDictionary)Lazy(typeof(EpicQuests),"PetClears")).Values.Cast<EpicQuests.ClearDef>()).Where(q=>q.AppliesTo(100000151,0)||q.AppliesTo(100000151,1)).ToArray();
        var zero=new Dictionary<int,uint>{{0,0}};
        var piece=(uint[])Lazy(typeof(DungeonRewards),"CatalogPieces");
        var session=new GameSession{DungeonId=100000151};
        bool noPaid=(bool)typeof(GameServer).GetMethod("NoPaidCard",flags)!.Invoke(null,[session])!;
        var result=new{Schema=1,SourceCommit="fd72e69992bcdf9cf46257469944832420df8a28",Dungeon=100000151u,Pieces=piece,PieceCounts=new[]{DungeonRewards.WisdomPieceCount(0),DungeonRewards.WisdomPieceCount(1)},NoResultCard=StoryEntry.NoResultCard(100000151),NoPaidCard=noPaid,ClearExp=new[]{Packets.ClearExpFor(100000151,1.0,0),Packets.ClearExpFor(100000151,1.0,1)},ClearReward=Packets.ClearReward(0,0,0,zero,null,zero,zero,0,null),Clears=clears.Select(q=>new{Definition=q,Parent=EpicQuests.ParentOf(q.Quest),AllSteps=EpicQuests.NeedsAllSteps(EpicQuests.ParentOf(q.Quest)),Required=EpicQuests.RequiredSubs(EpicQuests.ParentOf(q.Quest))}).ToArray()};
        if(!result.NoResultCard||!noPaid||result.ClearExp.Any(x=>x!=0)||piece.Length==0||piece.Any(x=>x==0))throw new InvalidDataException("Unexpected fixed Wisdom result rules");
        return result;
    }
}
