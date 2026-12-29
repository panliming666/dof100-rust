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
    // Detached arithmetic observation only. No token, store, basket, gift
    // handler or existing entitlement is opened, modified or granted.
    internal static void ContractExpiryPure(){
        if(Environment.GetEnvironmentVariable("SOURCE_COMMIT")!="68d38fbd5e2a26e6cbef6a500325a27299ddac1f")
            throw new InvalidDataException("Pinned premium arithmetic source required");
        void Need(bool ok){if(!ok)throw new InvalidDataException("Detached contract arithmetic mismatch");}
        const long now=1800000000;
        var rules=PremiumContracts.Rules.OrderBy(x=>x.Key).ToArray();
        byte[] types=[22,27,84,97];
        Need(rules.Length==55&&rules.GroupBy(r=>r.Value.Type).OrderBy(g=>g.Key)
            .Select(g=>(g.Key,g.Count())).SequenceEqual(new (byte,int)[]{(22,17),(27,16),(84,11),(97,11)}));
        ulong digest=0xcbf29ce484222325UL;
        void Feed(byte value){digest=unchecked((digest^value)*0x100000001b3UL);}
        void FeedLong(long value){for(int i=0;i<8;i++)Feed(unchecked((byte)(value>>(8*i))));}
        bool Equal(Dictionary<byte,long> a,Dictionary<byte,long> b)=>a.OrderBy(x=>x.Key).SequenceEqual(b.OrderBy(x=>x.Key));
        Dictionary<byte,long> Base()=>types.ToDictionary(type=>type,type=>now+type);
        int cases=0,repeats=0,overflows=0;
        foreach(var pair in rules){
            long item=pair.Key,seconds=pair.Value.Seconds;byte type=pair.Value.Type;
            Need(seconds>0&&types.Contains(type));
            FeedLong(item);Feed(type);FeedLong(seconds);
            foreach(long? existing in new long?[]{null,now-30,now,now+99}){
                var original=Base();
                if(existing.HasValue)original[type]=existing.Value;else original.Remove(type);
                var saved=new Dictionary<byte,long>(original);
                var expected=new Dictionary<byte,long>(original){[type]=checked(Math.Max(now,existing??0)+seconds)};
                var result=PremiumContracts.Extend(original,[new GiftCatalog.Reward(item,1,"premium")],now);
                Need(Equal(result,expected)&&Equal(original,saved)&&!ReferenceEquals(result,original));
                cases++;
            }
            var initial=Base();var copy=new Dictionary<byte,long>(initial);
            var expectedRepeat=new Dictionary<byte,long>(initial){[type]=checked(initial[type]+3*seconds)};
            var repeated=PremiumContracts.Extend(initial,[new GiftCatalog.Reward(item,2,"premium"),new GiftCatalog.Reward(item,1,"premium")],now);
            Need(Equal(repeated,expectedRepeat)&&Equal(initial,copy));repeats++;
        }
        var representatives=types.Select(type=>rules.First(pair=>pair.Value.Type==type)).ToArray();
        var mixed=Base();var originalMixed=new Dictionary<byte,long>(mixed);
        var expectedMixed=new Dictionary<byte,long>(mixed);
        foreach(var entry in representatives)expectedMixed[entry.Value.Type]=checked(mixed[entry.Value.Type]+entry.Value.Seconds*2);
        Need(Equal(PremiumContracts.Extend(mixed,representatives.Select(entry=>new GiftCatalog.Reward(entry.Key,2,"premium")),now),expectedMixed)&&Equal(mixed,originalMixed));
        Need(Equal(PremiumContracts.Extend(mixed,[new GiftCatalog.Reward(representatives[0].Key,1,"stackable")],now),originalMixed)&&Equal(mixed,originalMixed));
        foreach(var entry in representatives){
            foreach(bool multiply in new[]{false,true}){
                var input=Base();
                if(!multiply)input[entry.Value.Type]=long.MaxValue;
                var copy=new Dictionary<byte,long>(input);
                bool rejected=false;
                try{_ = PremiumContracts.Extend(input,[new GiftCatalog.Reward(entry.Key,multiply?long.MaxValue:1,"premium")],now);}
                catch(OverflowException){rejected=true;}
                Need(rejected&&Equal(input,copy));overflows++;
            }
        }
        Need(cases==220&&repeats==55&&overflows==8&&digest==0xaab417b58174d4f8UL);
        Console.WriteLine($"CSHARP_PREMIUM_CONTRACT_EXPIRY_RULES_PASS templates=55 types=4 cases={cases} repeated={repeats} independent=1 ignored=1 overflow={overflows} digest={digest:x16} writes=0");
    }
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
