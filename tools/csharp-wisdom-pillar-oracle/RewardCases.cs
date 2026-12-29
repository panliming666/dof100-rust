using FreshRoot;
using System.Reflection;
using System.Text.Json;

internal static class RewardCases
{
    internal static void Read(string output)
    {
        const BindingFlags flags=BindingFlags.Static|BindingFlags.NonPublic;
        var type=typeof(CharStore).Assembly.GetType("FreshRoot.GmPanelRates",true)!;
        var rules=type.GetNestedType("Rules",BindingFlags.NonPublic)!;
        var effective=type.GetField("effective",flags)!;
        object? before=effective.GetValue(null);
        var cases=new List<object>();var counts=new List<object>();
        try
        {
            foreach(var rates in new[]{(Epic:100,Mythic:100),(Epic:0,Mythic:0),(Epic:200,Mythic:50),(Epic:1000,Mythic:1000)})
            {
                effective.SetValue(null,JsonSerializer.Deserialize(JsonSerializer.Serialize(new{enabled=true,epic=rates.Epic,mythic=rates.Mythic}),rules));
                foreach(byte difficulty in new byte[]{0,1})
                foreach(bool jewel in new[]{false,true})
                foreach(int factor in new[]{1,2})
                foreach(int profile in Enumerable.Range(0,6))
                {
                    var draws=new List<object>();int index=0;
                    long Draw(long bound){long value=profile switch{0=>0,1=>bound-1,2=>bound/2,3=>index++==0?Math.Min(bound-1,1000):0,4=>Math.Min(bound-1,12345),_=>index++%2==0?0:bound-1};draws.Add(new{Bound=bound,Value=value});return value;}
                    var plan=DungeonRewards.PrepareWisdom(difficulty,Draw,jewel,factor);
                    cases.Add(new{Difficulty=difficulty,JewelBonus=jewel,EpicFactor=factor,EpicPercent=rates.Epic,MythicPercent=rates.Mythic,Draws=draws,NativeType=plan.NativeType,PillarType=plan.PillarType,Rewards=plan.Rewards.Select(r=>new[]{r.Item,r.Count}).ToArray()});
                }
            }
            foreach(int attempts in new[]{1,2,7,64})foreach(double probability in new[]{0.001,0.15,1.0})foreach(double roll in new[]{0.0,0.5,0.9999999999999999})
                counts.Add(new{Attempts=attempts,ProbabilityBits=BitConverter.DoubleToUInt64Bits(probability).ToString("x16"),RollBits=BitConverter.DoubleToUInt64Bits(roll).ToString("x16"),Count=DungeonRewards.WisdomEpicCount(attempts,probability,roll)});
        }
        finally {effective.SetValue(null,before);}
        if(cases.Count!=192||counts.Count!=36)throw new InvalidDataException("Original reward sample count");
        File.WriteAllBytes(output,JsonSerializer.SerializeToUtf8Bytes(new{Schema=1,SourceCommit="fd72e69992bcdf9cf46257469944832420df8a28",Cases=cases,Counts=counts}));
        Console.WriteLine("CSHARP_FD72_WISDOM_REWARDS_PASS cases=192 counts=36 no-mysql=true");
    }
}
