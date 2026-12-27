using System.Reflection;
using System.Text.Json;
using FreshRoot;

internal static class NativeOrdinaryThreeSettlementOracle
{
    private const BindingFlags StaticPrivate=BindingFlags.Static|BindingFlags.NonPublic;
    internal static object Metadata()=>Metadata(new CharRow(1,"ordinary_settlement_metadata",0,"settlement",1,0,CharStore.NewState(0,1,0)));
    internal static object Metadata(CharRow prototype){
        var source=typeof(DungeonRewards);
        var original=((Lazy<DungeonRewards.Gear[]>)source.GetField("CardGear",StaticPrivate)!.GetValue(null)!).Value;
        // Use the compiler-emitted original static local predicate rather than
        // duplicating the source's exclusion list in the metadata generator.
        var excluded=source.GetMethods(StaticPrivate).Single(m=>m.Name.Contains("g__Excluded",StringComparison.Ordinal)&&m.ReturnType==typeof(bool)&&m.GetParameters() is [{ParameterType:var p}]&&p==typeof(long));
        bool Excluded(long item)=>(bool)excluded.Invoke(null,[item])!;
        var usable=original.Where(g=>!Excluded(g.Id)).ToArray();
        var pools=Enumerable.Range(1,100).Select(level=>{var all=usable.Where(g=>g.Level<=level).ToArray();int top=all.Max(g=>g.Level);return new{Level=level,Top=top,Items=all.Where(g=>g.Level>=top-5).Select(g=>g.Id).ToArray()};}).ToArray();
        var basis=typeof(GameServer).GetMethod("OrdinaryClearBasis",StaticPrivate)!;
        var clear=Enumerable.Range(0,5).Select(difficulty=>{var s=new GameSession{DungeonId=3,DungeonDifficulty=(byte) difficulty};uint value=(uint)basis.Invoke(null,[s])!;return new{Difficulty=difficulty,Base=Packets.ClearExpFor(3,1,difficulty),Basis=value,Adventure=Enumerable.Range(0,101).Select(level=>new{Level=level,Experience=AdventureRules.ClearReward(value,level)}).ToArray()};}).ToArray();
        var rewards=new List<object>();foreach(int level in new[]{1,5,10,17,69,99,100}){var selected=prototype with{Level=level,StateJson=CharStore.NewState(prototype.Job,level,0)};var s=new GameSession{Selected=selected,DungeonId=3,MapId=58553,Phase="Dungeon",SettlementStarted=true,CardEquipment=checked((uint)pools.Single(p=>p.Level==level).Items[0])};for(int sample=0;sample<4;sample++){var round=new SettlementCardRound([s]);rewards.Add(new{Level=level,Sample=sample,Free=round.Rewards[0],Paid=round.PaidRewards[0],Gold=round.Gold[0]});}}
        var row=new GameSession{DungeonId=3,MapId=58553};
        uint free=checked((uint)pools[0].Items[0]);uint paid=checked((uint)pools[9].Items[0]);
        var play=Packets.PlayResult(7,123456,99,[7]);var reward=Packets.ClearReward(1234,free,0,new Dictionary<int,uint>{{0,free}},null,new Dictionary<int,uint>{{0,222}},new Dictionary<int,uint>{{0,paid}},4000);
        return new{Schema=1,SourceCommit="68d38fbd5e2a26e6cbef6a500325a27299ddac1f",Dungeon=3,BossMap=58553,IsOrdinaryStory=(bool)typeof(GameServer).GetMethod("IsOrdinaryStory",StaticPrivate)!.Invoke(null,[row])!,NoOrdinaryCard=(bool)typeof(GameServer).GetMethod("NoOrdinaryCard",StaticPrivate)!.Invoke(null,[row])!,NoPaidCard=(bool)typeof(GameServer).GetMethod("NoPaidCard",StaticPrivate)!.Invoke(null,[row])!,CardGear=original,Excluded=original.Where(g=>Excluded(g.Id)).Select(g=>g.Id).ToArray(),CardPools=pools,Clear=clear,RoundSamples=rewards,Packets=new{PlayResult=play,ClearReward=reward,Free=free,Paid=paid,Experience=1234,Gold=222,Cost=4000},LegacyPerks=SoloPerks.Legacy};
    }
}
