using System.Collections;
using System.Reflection;
using System.Text.Json;
using FreshRoot;

internal static class NativeEliteOracle
{
    internal static object[] Read(CharRow owner,IEnumerable<CharRow> rows)
    {
        const BindingFlags hidden=BindingFlags.Static|BindingFlags.NonPublic;
        var model=typeof(CharStore).GetNestedType("AdventureAccount",BindingFlags.NonPublic)!;
        var factory=typeof(CharStore).GetMethod("EliteStateFor",hidden)!;
        var visible=typeof(CharStore).GetMethod("VisibleEliteParties",hidden)!;
        var roster=rows.Where(r=>r.AccountId==owner.AccountId).DistinctBy(r=>r.Job).Take(4).Select(r=>{
            var json=System.Text.Json.Nodes.JsonNode.Parse(r.StateJson)!.AsObject();json["grow_type"]=0x21;json["level"]=100;
            return r with{Level=100,StateJson=json.ToJsonString()};
        }).ToArray();
        if(roster.Length!=4)throw new InvalidOperationException("Elite fixture roster");
        var cases=new List<object>();
        for(int index=0;index<6;index++){
            int today=CharStore.AdventureServiceDay();long now=DateTimeOffset.UtcNow.ToUnixTimeSeconds();
            var first=new EliteMember(roster[0].Id,[5,174]);var second=new EliteMember(roster[1].Id,[1,2,3]);var third=new EliteMember(roster[2].Id,[1]);
            var groups=index==0?new Dictionary<int,EliteParty>():new(){{1,new(1,[first,null,second])},{2,new(2,[first,third,null])}};
            var deployed=index is 2 or 3?new Dictionary<int,int>{{first.Character,2}}:new();
            string saved=index==5?"null":JsonSerializer.Serialize(new{Groups=groups,Day=index==3?today-1:today,Deployed=deployed});
            var data=JsonSerializer.Deserialize(JsonSerializer.Serialize(new{EliteState=saved}),model)!;
            var state=factory.Invoke(null,[data])!;
            var current=roster.Select((r,i)=>index==4&&i==0?r with{Level=99}:r).ToArray();
            var candidates=current.Where(EliteParty.Eligible).ToDictionary(r=>r.Id);
            var result=(EliteParty[])visible.Invoke(null,[state,candidates])!;
            cases.Add(new{Index=index,Account=owner.AccountId,Rows=current,EliteState=saved,Now=now,Body=EliteParty.Notification(result)});
        }
        Console.WriteLine($"CSHARP_ELITE_SOURCE_PASS cases={cases.Count} holes-and-deployed=actual");
        return cases.ToArray();
    }
    internal static object[] Weekly(CharStore store,CharRow owner)
    {
        const BindingFlags hidden=BindingFlags.Instance|BindingFlags.NonPublic;
        var file=typeof(CharStore).GetField("_file",hidden)!.GetValue(store)!;
        var accounts=(IDictionary)file.GetType().GetProperty("AdventureAccounts")!.GetValue(file)!;
        var model=typeof(CharStore).GetNestedType("AdventureAccount",BindingFlags.NonPublic)!;
        var original=accounts[owner.AccountId];var cases=new List<object>();
        try{
            foreach(byte[]? choice in new byte[]?[]{null,[0,1,4,6,255],[27,27,19,22,24],[2,26,19,22,24],[255,255,255,255,255],[27,26,19,22]}){
                var input=JsonSerializer.SerializeToNode(original,model)!.AsObject();input["WeeklyDungeons"]=JsonSerializer.SerializeToNode(choice);
                accounts[owner.AccountId]=JsonSerializer.Deserialize(input.ToJsonString(),model)!;
                cases.Add(new{Account=input,Body=store.WeeklyDungeons(owner)});
            }
        }finally{accounts[owner.AccountId]=original;}
        return cases.ToArray();
    }
}
