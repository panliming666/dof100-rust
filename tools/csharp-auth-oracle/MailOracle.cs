using System.Text.Json;
using System.Text.Json.Nodes;
using FreshRoot;

internal static class NativeMailOracle
{
    internal static object[] Items(CharRow prototype)
    {
        var cases=new List<object>();
        void Add(int job,int branch,JsonNode? skills,string name){
            var state=JsonNode.Parse(prototype.StateJson)!.AsObject();
            state["job"]=job;state["grow_type"]=branch;state["level"]=100;
            if(skills!=null)state["skills"]=skills;
            var row=prototype with{Job=job,Level=100,StateJson=state.ToJsonString()};
            cases.Add(new{Name=name,Row=row,Items=CharStore.Level100HighestMailItems(row).Select(x=>new long[]{x.ItemId,x.Count}).ToArray()});
        }
        for(int job=0;job<16;job++)for(int branch=0;branch<16;branch++)Add(job,branch,null,$"{job}/{branch}");
        foreach(var (name,skills) in new[]{("magic","[[158,1,0],[218,1,0],[157,1,0]]"),("physical","[[157,1,0],[216,1,0],[158,1,0]]"),("tie","[[157,1,0],[158,1,0]]"),("duplicate","[[158,1,0],[158,0,0],[157,1,0]]")})
            Add(4,3,JsonNode.Parse(skills),name);
        Console.WriteLine($"CSHARP_LEVEL100_MAIL_ITEMS_SOURCE_PASS cases={cases.Count} jobs=16 branches=16 exorcist=actual");
        return cases.ToArray();
    }
}
