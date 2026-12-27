using System.Reflection;
using System.Security.Cryptography;
using System.Text;
using System.Text.Json;
using FreshRoot;

// Bootstrap only: original classes resolve every contract-reconciliation input.
// Static source blobs are identical to the existing raw Rust domain tables.
internal static class NativePremiumMetadata
{
    private const BindingFlags Static=BindingFlags.Static|BindingFlags.Public|BindingFlags.NonPublic;
    private static readonly Lazy<JsonElement> All=new(()=>JsonSerializer.Deserialize<JsonElement>(Resource("all-job-skills.json")));
    private static readonly Lazy<object> Result=new(Build);
    private static byte[] Resource(string file){var asm=typeof(CharStore).Assembly;using var stream=asm.GetManifestResourceStream(asm.GetManifestResourceNames().Single(n=>n.EndsWith(file,StringComparison.Ordinal)))!;using var buffer=new MemoryStream();stream.CopyTo(buffer);return buffer.ToArray();}
    private static string Blob(string file){var bytes=Resource(file);return Convert.ToHexString(SHA1.HashData(Encoding.ASCII.GetBytes($"blob {bytes.Length}\0").Concat(bytes).ToArray())).ToLowerInvariant();}
    internal static int[] SkillIds(int job)=>All.Value.GetProperty(job.ToString()).EnumerateObject().Select(p=>int.Parse(p.Name)).Order().ToArray();
    private static string Digest(Action<BinaryWriter> write){using var buffer=new MemoryStream();using(var writer=new BinaryWriter(buffer,Encoding.UTF8,true))write(writer);return Convert.ToHexString(SHA256.HashData(buffer.ToArray())).ToLowerInvariant();}
    private static void Vector(BinaryWriter writer,int[] values){writer.Write(values.Length);foreach(int value in values)writer.Write(value);}
    internal static object Read()=>Result.Value;
    private static object Build(){
        var ids=Enumerable.Range(0,16).ToDictionary(job=>job,SkillIds);
        var branches=Enumerable.Range(0,16).Select(job=>Enumerable.Range(0,16).Select(branch=>SkillBranches.HasBranch(job,branch)).ToArray()).ToArray();
        var profileJson=JsonSerializer.Deserialize<JsonElement>(Resource("awakening-profiles.json"));
        var profileOrder=profileJson.EnumerateArray().Select(p=>new[]{p.GetProperty("Job").GetInt32(),p.GetProperty("Branch").GetInt32(),p.GetProperty("Stage").GetInt32()}).ToArray();
        var requiredStages=new Dictionary<int,Dictionary<int,Dictionary<int,int>>>();
        foreach(var (job,skills) in ids){var byBranch=new Dictionary<int,Dictionary<int,int>>();for(int branch=0;branch<6;branch++){var found=new Dictionary<int,int>();foreach(int skill in skills){int stage=AwakeningProfiles.RequiredStage(job,branch,skill);if(stage>0)found.Add(skill,stage);}byBranch.Add(branch,found);}requiredStages.Add(job,byBranch);}
        var reduction=typeof(AwakeningSp).GetMethod("Reduction",Static)!;
        var reductions=new Dictionary<int,Dictionary<int,int[]>>();
        foreach(var (job,skills) in ids){var found=new Dictionary<int,int[]>();foreach(int skill in skills){int first=(int)reduction.Invoke(null,[job,skill,1])!;int tail=(int)reduction.Invoke(null,[job,skill,2])!;for(int rank=3;rank<=255;rank++)if((int)reduction.Invoke(null,[job,skill,rank])! !=tail)throw new InvalidDataException("Discount no longer has one first-rank and one subsequent value");if(first!=0||tail!=0)found.Add(skill,[first,tail]);}reductions.Add(job,found);}
        var firstAwakening=Enumerable.Range(0,16).Select(job=>Enumerable.Range(0,16).Select(branch=>FixedSkillLevels.Awakening(job,(byte)(16|branch))).ToArray()).ToArray();
        var expert=new{Exp=(int[])typeof(ExpertJobs).GetField("Exp",Static)!.GetValue(null)!,Limits=(int[])typeof(ExpertJobs).GetField("Limits",Static)!.GetValue(null)!,AutoEnchant=ExpertJobs.AutoEnchant.Select(p=>new[]{p.Rank,p.Recipe}).ToArray(),Recipes=ExpertJobs.Paths.ToDictionary(p=>(int)p.Id,p=>p.Recipe)};
        var production=new{Schema=1,SourceCommit="68d38fbd5e2a26e6cbef6a500325a27299ddac1f",SkillBlob=Blob("all-job-skills.json"),InitialBlob=Blob("initial-job-skills.json"),ProfileBlob=Blob("awakening-profiles.json"),CapBlob=Blob("awakening-skill-caps.json"),SkillIds=ids,HasBranches=branches,ProfileOrder=profileOrder,BaseInitial=SkillCatalog.InitialSkills,RequiredStages=requiredStages,Reductions=reductions,FirstAwakening=firstAwakening,BasicAttack=FixedSkillLevels.BasicAttack,DiscountQuests=new uint[]{6413,CharStore.EnlightenmentQuest},Expert=expert};
        var definitions=new List<object>();
        foreach(var (job,skills) in ids)for(int grow=0;grow<=255;grow++){
            byte career=(byte)grow;
            string hash=Digest(writer=>{writer.Write(job);writer.Write(career);foreach(int skill in skills){writer.Write(skill);var def=SkillBranches.Get(job,skill,career);writer.Write(def!=null);if(def==null)continue;Vector(writer,def.Costs);writer.Write(def.RequiredLevel);writer.Write(def.Interval);writer.Write(def.GrowMax0);Vector(writer,def.Prereq);writer.Write(def.UsesTp);writer.Write(def.Active);}});
            definitions.Add(new{Job=job,Grow=grow,Sha256=hash});
        }
        var initial=new List<object>();
        foreach(var (job,_) in ids)for(int branch=0;branch<6;branch++)if(SkillBranches.HasBranch(job,branch))for(int stage=0;stage<=4;stage++){
            byte grow=(byte)(stage*16+branch);
            string hash=Digest(writer=>{writer.Write(job);writer.Write(grow);for(int level=1;level<=100;level++){writer.Write(level);var rows=SkillBranches.Initial(grow,level,job);writer.Write(rows.Length);foreach(var row in rows)foreach(int value in row)writer.Write(value);}});
            initial.Add(new{Job=job,Grow=(int)grow,Sha256=hash});
        }
        Console.WriteLine($"CSHARP_PREMIUM_METADATA_SOURCE_PASS jobs={ids.Count} skill-rows={ids.Values.Sum(v=>v.Length)} profiles={profileOrder.Length} definitions={definitions.Count} initial={initial.Count} source=actual contracts=complete");
        return new{Production=production,DefinitionChecks=definitions,InitialChecks=initial};
    }
}
