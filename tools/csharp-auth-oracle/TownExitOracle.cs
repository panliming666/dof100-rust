using System.Reflection;
using FreshRoot;

internal static class NativeTownExitOracle
{
    private const BindingFlags Private=BindingFlags.Instance|BindingFlags.NonPublic;
    internal static object Metadata(){
        Console.WriteLine("CSHARP_TOWN_EXIT_METADATA_SOURCE_PASS literals=exit345 reward-counts=original-oculus-rules");
        return new{Schema=1,SourceCommit="68d38fbd5e2a26e6cbef6a500325a27299ddac1f",Templates=new Dictionary<string,byte[]>{{"ExitOp345",S100LogBytes.ExitOp345}},OculusModes=new ushort[]{0,2,6,3}.Select(mode=>new{OculusRules.For(mode).Mode,OculusRules.For(mode).Dungeon,OculusRules.For(mode).Reward}).ToArray(),ExileCards=new uint[]{ExileRun.MapExtinction,ExileRun.GuideExtinction,ExileRun.SoloExtinction},CrowDaily=new uint[]{BlackCrowRun.DailyRuined,BlackCrowRun.DailyLosChest,BlackCrowRun.DailyFear,BlackCrowRun.DailyDespair},CrowWeekly=new uint[]{BlackCrowRun.Weekly,BlackCrowRun.Guide,BlackCrowRun.Squad,BlackCrowRun.Solo},PrivilegeBuff=FestivalRules.PrivilegeBuff};
    }
}
