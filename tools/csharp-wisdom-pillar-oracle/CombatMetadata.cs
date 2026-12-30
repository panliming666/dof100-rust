using FreshRoot;
using System.Collections;
using System.Reflection;
using System.Text.Json;

internal static class CombatMetadata
{
    internal static object Read()
    {
        const BindingFlags flags=BindingFlags.Static|BindingFlags.NonPublic|BindingFlags.Public;
        object Lazy(Type type,string field){var lazy=type.GetField(field,flags)!.GetValue(null)!;return lazy.GetType().GetProperty("Value")!.GetValue(lazy)!;}
        uint[] maps=[100000222,100000491,100000492,100000493];
        var collection=((IDictionary)Lazy(typeof(QuestCollectionDrops),"Catalog")).Values.Cast<QuestCollectionDrops.Definition>().ToArray();
        var hunts=((IDictionary)Lazy(typeof(EpicQuests),"HuntMap")).Values.Cast<EpicQuests.HuntDef>().ToArray();
        var collections=new List<object>();var hunting=new List<object>();var actors=new List<object>();
        foreach(uint map in maps)
        foreach(var m in Packets.BaseRoomMonsters(map))
        {
            if(m.Item1==Packets.WisdomRewardActor(map))continue;
            bool boss=Packets.RoomBossPlacement(map,m.Item1,m.Item2,m.Item4);
            int kind=m.Item4==5?2:1;
            actors.Add(new{Map=map,Actor=m.Item1,Code=m.Item2,Level=m.Item3,Kind=m.Item4,Special=m.Item5,Friend=Packets.IsExtendedFriend(map,m.Item1),Boss=boss});
            foreach(int difficulty in new[]{0,1})
            {
                foreach(var q in collection)
                foreach(var r in q.Rules)
                    if(QuestCollectionDrops.Matches(q,r,100000151,difficulty,m.Item2,kind))collections.Add(new{Map=map,Actor=m.Item1,Difficulty=difficulty,Quest=q.Id,Rule=r});
                foreach(var q in hunts)
                foreach(var target in q.Targets)
                    if(EpicQuests.MatchesTarget(target,100000151,difficulty,m.Item2,kind,boss))hunting.Add(new{Map=map,Actor=m.Item1,Difficulty=difficulty,q.Quest,Target=target});
            }
        }
        var story=typeof(GameServer).GetMethod("IsStoryDropRoom",flags)!;
        bool storyDrops=(bool)story.Invoke(null,[new GameSession{DungeonId=100000151}])!;
        var modType=typeof(Packets).Assembly.GetType("FreshRoot.ModCatalog",true)!;
        var mod=modType.GetProperty("Data",flags)!.GetValue(null)!;
        var coins=mod.GetType().GetProperty("Coins",BindingFlags.Instance|BindingFlags.Public|BindingFlags.NonPublic)!.GetValue(mod);
        if(collections.Count!=0||hunting.Count!=0||storyDrops||coins!=null||actors.Any(a=>JsonSerializer.SerializeToElement(a).GetProperty("Code").GetUInt32()==109010633))throw new InvalidDataException("Unexpected fixed Wisdom pre-EXP effects");
        return new{Schema=1,SourceCommit="fd72e69992bcdf9cf46257469944832420df8a28",Dungeon=100000151u,Actors=actors,CollectionMatches=collections,HuntMatches=hunting,StoryDropRoom=storyDrops,ModCoins=coins};
    }
}
