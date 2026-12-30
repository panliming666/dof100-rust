using FreshRoot;
using System.Security.Cryptography;
using System.Text;
using System.Text.Json;

try
{
 Encoding.RegisterProvider(CodePagesEncodingProvider.Instance);
 const string pin="fd72e69992bcdf9cf46257469944832420df8a28";
 if(Environment.Version.Major!=10||Environment.GetEnvironmentVariable("SOURCE_COMMIT")!=pin)
  throw new InvalidDataException("Explicit original fd72 reference");
 if(args.Length==2&&args[0]=="--store"){NativeAwakeningTicketStore.Read(args[1]);return;}
 if(args.Length==2&&args[0]=="--host"){await NativeAwakeningTicketHost.Read(args[1]);return;}
 if(args.Length==2&&args[0]=="--host-normal"){await NativeAwakeningTicketHost.Read(args[1],false);return;}
 if(args.Length!=2||args[0]!="--metadata")throw new InvalidDataException("Explicit metadata operation required");
 var rules=CompletionTickets.Active.Where(pair=>pair.Value.Stage is 1 or 2).OrderBy(pair=>pair.Key)
  .Select(pair=>new{Item=pair.Key,pair.Value.Level,pair.Value.Stage,pair.Value.SlotBit,pair.Value.Quests,pair.Value.Single,
   First=CharStore.CategoryRange(pair.Key).Start,Last=CharStore.CategoryRange(pair.Key).End,
   Adventure=AdventureRules.Product(pair.Key),Monthly=typeof(CharStore).GetMethod("MonthlyCashItem",System.Reflection.BindingFlags.Static|System.Reflection.BindingFlags.NonPublic|System.Reflection.BindingFlags.Public)!.Invoke(null,[pair.Key])}).ToArray();
 if(rules.Length!=9||rules.Count(rule=>rule.Stage==1)!=4||rules.Count(rule=>rule.Stage==2)!=5||rules.Any(rule=>rule.SlotBit!=0||rule.Quests.Length!=0))
  throw new InvalidDataException("Original finite awakening ticket family");
 var profiles=new List<AwakeningProfiles.Profile>();var initial=new List<object>();var branches=new List<object>();
 for(int job=0;job<16;job++)for(int branch=0;branch<6;branch++)
 {
  bool exists=SkillBranches.HasBranch(job,branch);branches.Add(new{Job=job,Branch=branch,Exists=exists});
  for(int stage=1;stage<=3;stage++)if(AwakeningProfiles.Get(job,branch,stage) is {} profile)profiles.Add(profile);
  if(!exists)continue;
  for(int stage=0;stage<=2;stage++)foreach(int level in new[]{50,75,100})
  {
   byte grow=(byte)(stage*16+branch);
   initial.Add(new{Job=job,Grow=(int)grow,Level=level,Rows=SkillBranches.Initial(grow,level,job)});
  }
 }
 var terminals=profiles.SelectMany(profile=>profile.Routes??[]).Where(route=>route.Length>0).Select(route=>route[^1]).Distinct()
  .Select(quest=>new{Quest=quest,Northmyre=QuestCatalog.NorthmyreChoice(quest)}).ToArray();
 string Blob(string file)
 {
  var assembly=typeof(CharStore).Assembly;
  using var input=assembly.GetManifestResourceStream(assembly.GetManifestResourceNames().Single(name=>name.EndsWith(file,StringComparison.Ordinal)))!;
  using var buffer=new MemoryStream();input.CopyTo(buffer);var bytes=buffer.ToArray();
  return Convert.ToHexString(SHA1.HashData(Encoding.ASCII.GetBytes($"blob {bytes.Length}\0").Concat(bytes).ToArray())).ToLowerInvariant();
 }
 var blobs=new{SkillBlob=Blob("all-job-skills.json"),InitialBlob=Blob("initial-job-skills.json"),ProfileBlob=Blob("awakening-profiles.json"),CapBlob=Blob("awakening-skill-caps.json")};
 Directory.CreateDirectory(Path.GetDirectoryName(Path.GetFullPath(args[1]))!);
 File.WriteAllBytes(args[1],JsonSerializer.SerializeToUtf8Bytes(new{Schema=1,SourceCommit=pin,
  AssemblySha256=Convert.ToHexString(SHA256.HashData(File.ReadAllBytes(typeof(CharStore).Assembly.Location))).ToLowerInvariant(),
  Rules=rules,Profiles=profiles,Initial=initial,Branches=branches,Terminals=terminals,Blobs=blobs,Host=false}));
 Console.WriteLine($"CSHARP_FD72_AWAKENING_TICKET_METADATA_PASS rules={rules.Length} profiles={profiles.Count} initial={initial.Count} branches={branches.Count} host=false no-mysql=true");
}
catch(Exception error)
{
 Console.Error.WriteLine($"AWAKENING_TICKET_SOURCE_FAIL type={error.GetBaseException().GetType().Name}");Environment.ExitCode=1;
}
