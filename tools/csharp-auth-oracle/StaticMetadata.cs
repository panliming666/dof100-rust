using System.Reflection;
using FreshRoot;

// Only immutable numeric compatibility catalogs. No account, connection,
// snapshot or captured response is part of this runtime data export.
internal static class NativeStaticMetadata
{
    private const BindingFlags Static=BindingFlags.Static|BindingFlags.Public|BindingFlags.NonPublic;
    private delegate ReadOnlySpan<int> SpanReader();
    private static object Field(Type type,string name)=>type.GetField(name,Static)?.GetValue(null)
        ??throw new InvalidOperationException($"Pinned source catalog missing: {type.Name}.{name}");
    internal static object Read()
    {
        var roster=new Dictionary<string,object>();
        foreach(string name in new[]{"LevelPower","AvatarPower","JadePower","MercenaryPower","DrawCosts","Thresholds","Rewards","Normal","Special","StageExperience"})
            roster[name]=Field(typeof(AradRoster),name);
        var getter=typeof(AradRoster).GetProperty("GearPower",Static)?.GetGetMethod(true)
            ??throw new InvalidOperationException("Original gear-power catalog getter");
        roster["GearPower"]=getter.CreateDelegate<SpanReader>()().ToArray();
        var skins=new List<object>();
        foreach(int type in new[]{0,1,2,3,4})
            foreach(int job in type is 1 or 4?Enumerable.Range(0,16):new[]{0})
                foreach(bool trained in type==4?new[]{false,true}:new[]{false})
                    skins.Add(new{Type=type,Job=job,Trained=trained,Ids=SkinUnlocks.ListForJob(job,type,trained)});
        return new{Schema=1,Source="panliming666/dof100",Branch="dev",Commit="68d38fbd5e2a26e6cbef6a500325a27299ddac1f",
            AradRoster=roster,Campaign=new{Areas=Field(typeof(AradCampaignData),"Areas"),Raids=Field(typeof(AradCampaignData),"Raids"),Enemies=Field(typeof(AradCampaignData),"Enemies"),
                Cooldown=Field(typeof(AradCampaignData),"Cooldown"),LimitedItems=Field(typeof(AradCampaignData),"LimitedItems"),Formations=Field(typeof(AradCampaignData),"Formations")},Skins=skins};
    }
}
