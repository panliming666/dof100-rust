using System.Reflection;
using System.Text.Json;
using System.Text.Json.Nodes;
using FreshRoot;

internal static class NativeChallengeOracle
{
    internal static object[] Refresh(CharStore store,string account)
    {
        const BindingFlags hidden=BindingFlags.Instance|BindingFlags.NonPublic;
        var file=typeof(CharStore).GetField("_file",hidden)!.GetValue(store)!;
        var property=file.GetType().GetProperty("Characters")!;
        var original=(List<CharRow>)property.GetValue(file)!;
        var model=typeof(CharStore).GetNestedType("AdventureAccount",BindingFlags.NonPublic)!;
        var read=typeof(CharStore).GetMethod("AdventureData",hidden)!;
        var refresh=typeof(CharStore).GetMethod("RefreshChallengeRoster",hidden)!;
        var cases=new List<object>();
        try{
            for(int index=0;index<6;index++){
                long before=DateTimeOffset.UtcNow.ToUnixTimeSeconds();
                var input=JsonSerializer.SerializeToNode(read.Invoke(store,[account]),model)!.AsObject();
                var rows=original.ToList();
                if(index==1){input["LoginDays"]=100;input["Capsule"]=116914950UL;}
                if(index==2)input["MasteryByCharacter"]=JsonSerializer.SerializeToNode(rows.Where(r=>r.AccountId==account).ToDictionary(r=>r.Id,r=>ulong.MaxValue));
                if(index==3){
                    int at=rows.FindIndex(r=>r.AccountId==account);
                    var state=JsonNode.Parse(rows[at].StateJson)!.AsObject();
                    state["challenge_handins"]=JsonSerializer.SerializeToNode(new Dictionary<int,bool>{{12122,true}});
                    state["completed_quests"]=JsonSerializer.SerializeToNode(ChallengeCatalog.Rules.First(r=>r.Kind=="get title").Conditions.Select(q=>(uint)q).ToArray());
                    state["expert_job"]=JsonSerializer.SerializeToNode(new{id=1,level=11,giveups=7});
                    rows[at]=rows[at] with{StateJson=state.ToJsonString()};
                }
                if(index==4){
                    input["ChallengeState"]=JsonSerializer.Serialize(new ChallengeLedger{Counts=new(){{1,-7},{9999,123}},Finished=new(){{1,12345}},Claimed=[1],Distinct=new(){{9999,[11,22]}}});
                    input["FeaturedChallenge"]=1001;
                }
                if(index==5){
                    var arad=new AradAccount();
                    arad.Campaign.SettledConquests=AradCampaignData.Raids.Select(r=>r.Id).ToHashSet();
                    foreach(var area in AradCampaignData.Areas.Where(a=>a.Mode is 0 or 1))arad.Campaign.Best[area.Region+(area.Mode==1?10000:0)]=area.Powers.Length;
                    arad.Roster.Mercenaries=Enumerable.Range(1,3).Select(grade=>new AradUnit{Id=grade,Grade=grade,Job=0,Grow=1}).ToList();
                    input["AradState"]=JsonSerializer.Serialize(arad);
                }
                property.SetValue(file,rows);
                var data=JsonSerializer.Deserialize(input.ToJsonString(),model)!;
                var ledger=ChallengeLedger.Read(input["ChallengeState"]!.GetValue<string>());
                var result=refresh.Invoke(store,[account,data,ledger])!;
                var views=ChallengeCatalog.Rules.Select(ledger.View).ToArray();
                int featured=input["FeaturedChallenge"]!.GetValue<int>();
                cases.Add(new{Index=index,Account=account,Rows=rows.Where(r=>r.AccountId==account).ToArray(),Input=input,
                    After=JsonSerializer.SerializeToElement(result,model),Changed=ledger.Dirty,Before=before,Now=DateTimeOffset.UtcNow.ToUnixTimeSeconds(),
                    Owner=Packets.AdventureChallenges(views,featured),Visitor=Packets.AdventureChallenges(views,featured,true),Unclaimed=views.Any(v=>v.Completed&&!v.Claimed)});
                property.SetValue(file,original);
            }
        }finally{property.SetValue(file,original);}
        Console.WriteLine($"CSHARP_CHALLENGE_SOURCE_PASS cases={cases.Count} actual-roster-observations=true claims=none");
        return cases.ToArray();
    }
}
