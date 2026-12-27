using System.Reflection;
using System.Text.Json;
using System.Text.Json.Nodes;
using FreshRoot;

internal static class NativeTownRestOracle
{
    private const BindingFlags Private=BindingFlags.Instance|BindingFlags.NonPublic;
    private const BindingFlags Static=BindingFlags.Static|BindingFlags.Public|BindingFlags.NonPublic;
    private static readonly Type Timer=typeof(GameServer).GetNestedType("TownRest",BindingFlags.NonPublic)!;
    private static object NewTimer(int character,long left,long tick,bool running,int display){var timer=Activator.CreateInstance(Timer,true)!;foreach(var field in new (string,object)[]{("Character",character),("LeftMs",left),("Tick",tick),("Running",running),("Display",display)})Timer.GetField(field.Item1,Private)!.SetValue(timer,field.Item2);return timer;}
    private static object View(object timer)=>new{Character=(int)Timer.GetField("Character",Private)!.GetValue(timer)!,LeftMs=(long)Timer.GetField("LeftMs",Private)!.GetValue(timer)!,Tick=(long)Timer.GetField("Tick",Private)!.GetValue(timer)!,Running=(bool)Timer.GetField("Running",Private)!.GetValue(timer)!,Display=(int)Timer.GetField("Display",Private)!.GetValue(timer)!};
    internal static object Metadata()=>new{Schema=1,SourceCommit="68d38fbd5e2a26e6cbef6a500325a27299ddac1f",Prices=(int[])typeof(CharStore).GetField("StaminaRecoveryGold",Static)!.GetValue(null)!,Stamina=Enumerable.Range(-5,616).Select(seconds=>new{Seconds=seconds,Value=(byte)typeof(GameServer).GetMethod("TownStamina",Static)!.Invoke(null,[seconds])!}).ToArray()};
    internal static object ReadClock(CharRow prototype){
        var current=Timer.GetMethod("Current",Private)!;var reset=Timer.GetMethod("Reset",Private)!;var cases=new List<object>();var resets=new List<object>();
        foreach(long left in new long[]{0,1,999,1000,1001,12000,600000})foreach(long elapsed in new long[]{-1001,-1,0,1,999,1000,1001,12000,599999,600000,600001})foreach(bool running in new[]{false,true}){
            long tick=Environment.TickCount64-elapsed;var timer=NewTimer(prototype.Id,left,tick,running,-1);long begin=Environment.TickCount64;int seconds=(int)current.Invoke(timer,null)!;long end=Environment.TickCount64;
            cases.Add(new{Input=View(timer),TickBefore=begin,TickAfter=end,Seconds=seconds});
        }
        foreach(int seconds in new[]{-1,0,1,12,599,600,601})foreach(bool running in new[]{false,true}){var timer=NewTimer(prototype.Id,7,-1,true,5);long begin=Environment.TickCount64;reset.Invoke(timer,[seconds,running]);long end=Environment.TickCount64;resets.Add(new{Seconds=seconds,Running=running,TickBefore=begin,TickAfter=end,Final=View(timer)});}
        var readings=new List<object>();
        foreach(string raw in new[]{"{}","{\"town_rest_seconds\":null}","{\"town_rest_seconds\":\"600\"}","{\"town_rest_seconds\":-1}","{\"town_rest_seconds\":0}","{\"town_rest_seconds\":1}","{\"town_rest_seconds\":12}","{\"town_rest_seconds\":599}","{\"town_rest_seconds\":600}","{\"town_rest_seconds\":601}","{\"town_rest_seconds\":2147483648}","{\"town_rest_seconds\":6.0}","{\"nested\":{\"town_rest_seconds\":600}}","{\"proof\":\"town_rest_seconds\"}","{\"town_rest_seconds\":600,\"town_rest_seconds\":1}"}){var row=prototype with{StateJson=raw};readings.Add(new{Row=row,Seconds=CharStore.RestSeconds(row)});}
        Console.WriteLine($"CSHARP_TOWN_REST_CLOCK_SOURCE_PASS current={cases.Count} reset={resets.Count} readings={readings.Count} tick=actual-window stamina=source prices=source");
        return new{Metadata=Metadata(),Cases=cases,Resets=resets,Readings=readings};
    }
}
