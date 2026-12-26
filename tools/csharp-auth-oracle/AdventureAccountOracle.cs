using System.Collections;
using System.Reflection;
using System.Text.Json;
using System.Text.Json.Nodes;
using FreshRoot;

internal static class NativeAdventureAccountOracle
{
    internal static object[] Read(CharStore store,CharRow player)
    {
        const BindingFlags hidden=BindingFlags.Instance|BindingFlags.NonPublic;
        var model=typeof(CharStore).GetNestedType("AdventureAccount",BindingFlags.NonPublic)!;
        var read=typeof(CharStore).GetMethod("AdventureData",hidden)!;
        var cases=new List<object>();
        for(int index=0;index<8;index++)
        {
            var file=typeof(CharStore).GetField("_file",hidden)!.GetValue(store)!;
            var accounts=(IDictionary)file.GetType().GetProperty("AdventureAccounts")!.GetValue(file)!;
            long before=DateTimeOffset.UtcNow.ToUnixTimeSeconds();
            int today=CharStore.AdventureServiceDay();
            var date=DateTimeOffset.FromUnixTimeSeconds(before).ToOffset(TimeSpan.FromHours(8)).AddHours(-6).Date;
            int week=(date-new DateTime(2018,2,22)).Days/7;
            JsonObject? input=null;
            if(index>0){
                input=JsonSerializer.SerializeToNode(JsonSerializer.Deserialize("{}",model),model)!.AsObject();
                input["Month"]=date.Year*100+date.Month;input["CapsuleWeek"]=week;
                input["LoginDay"]=today-1;input["LoginDays"]=41;
            }
            if(index==2){input!["Capsule"]=11_691_495UL*10;input["Coins"]=500;}
            if(index==3){input!["Month"]=0;input["Coins"]=500;input["Glory"]=20;
                input["Materials"]!["Gem"]=321;input["Materials"]!["OtherGem"]=123;
                input["Materials"]!["SpecialTicket"]=10;input["Materials"]!["Festival"]!["Leaves"]=17;}
            if(index==4){input!["CapsuleWeek"]=-1;input["Capsule"]=11_691_495UL*10;}
            if(index==5)input!["LoginDays"]=99;
            if(index==6)input!["ChallengeState"]=JsonSerializer.Serialize(new ChallengeLedger{Counts=new(){{61,45}},Finished=new(){{57,100}},Claimed=[57],GatheringWeek=123,GatheringTeams=new(){{1,[2,3]}}});
            if(index==7)input!["LoginDay"]=today;
            if(input==null)accounts.Remove(player.AccountId);
            else accounts[player.AccountId]=JsonSerializer.Deserialize(input.ToJsonString(),model)!;
            var normalized=JsonSerializer.SerializeToElement(read.Invoke(store,[player.AccountId]),model);
            store.NoteAdventureLogin(player);
            var result=JsonSerializer.SerializeToElement(read.Invoke(store,[player.AccountId]),model);
            cases.Add(new{Index=index,Input=input,Normalized=normalized,After=result,Before=before,Now=DateTimeOffset.UtcNow.ToUnixTimeSeconds()});
        }
        Console.WriteLine($"CSHARP_ADVENTURE_ACCOUNT_SOURCE_PASS cases={cases.Count} actual-login-save=true");
        return cases.ToArray();
    }
}
