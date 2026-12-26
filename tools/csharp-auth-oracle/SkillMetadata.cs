using System.Reflection;
using System.Text.Json;
using FreshRoot;

internal static class NativeSkillMetadata
{
    internal static SortedDictionary<int,SortedDictionary<int,int[]>> Rows()
    {
        var lazy=typeof(SkillBranches).GetField("Data",BindingFlags.Static|BindingFlags.NonPublic)!.GetValue(null)!;
        var data=lazy.GetType().GetProperty("Value")!.GetValue(lazy)!;
        var encoded=JsonSerializer.SerializeToElement(data);
        var rows=new SortedDictionary<int,SortedDictionary<int,int[]>>();
        foreach(var job in encoded.EnumerateObject()){
            var costs=new SortedDictionary<int,int[]>();
            foreach(var skill in job.Value.EnumerateObject()){
                int[] tp=skill.Value.GetProperty("Tp").Deserialize<int[]>()!;
                if(tp.Length>0)costs[int.Parse(skill.Name)]=tp;
            }
            rows[int.Parse(job.Name)]=costs;
        }
        return rows;
    }
    internal static object Read()=>new{Schema=1,Source="panliming666/dof100",Branch="dev",Commit="68d38fbd5e2a26e6cbef6a500325a27299ddac1f",Rows=Rows()};
}
