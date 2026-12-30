using FreshRoot;
using System.Security.Cryptography;
using System.Reflection;
using System.Text;
using System.Text.Json;

try
{
 Encoding.RegisterProvider(CodePagesEncodingProvider.Instance);
 const string pin="fd72e69992bcdf9cf46257469944832420df8a28";
 if(Environment.Version.Major!=10||Environment.GetEnvironmentVariable("SOURCE_COMMIT")!=pin)throw new InvalidDataException("Explicit original fd72 reference");
 if(args.Length==2&&args[0]=="--store"){NativeGrowthEquipStore.Read(args[1]);return;}
 if(args.Length==2&&args[0]=="--closed-pass-entry"){await NativeGrowthEquipHost.Read(args[1],closedPass:true);return;}
 if(args.Length==2&&args[0]=="--host"){await NativeGrowthEquipHost.Read(args[1]);return;}
 if(args.Length==2&&args[0]=="--pass"){NativeGrowthEquipPass.Read(args[1]);return;}
 if(args.Length==2&&args[0]=="--pass-store"){NativeGrowthEquipStore.Read(args[1],true);return;}
 if(args.Length==2&&args[0]=="--pass-host"){await NativeGrowthEquipHost.Read(args[1],true);return;}
 if(args.Length==2&&args[0]=="--edges"){await NativeGrowthEquipHost.Read(args[1],false,true);return;}
 if(args.Length==2&&args[0]=="--metadata")
 {
  var rules=CompletionTickets.Active.Where(pair=>pair.Value.Stage==0&&pair.Value.SlotBit!=0).OrderBy(pair=>pair.Key).Select(pair=>new {
   Item=pair.Key,pair.Value.Level,pair.Value.Stage,pair.Value.SlotBit,pair.Value.Quests,pair.Value.Single,
   First=CharStore.CategoryRange(pair.Key).Start,Last=CharStore.CategoryRange(pair.Key).End,
   Adventure=AdventureRules.Product(pair.Key),
   Monthly=(bool)typeof(CharStore).GetMethod("MonthlyCashItem",BindingFlags.Static|BindingFlags.NonPublic|BindingFlags.Public)!.Invoke(null,[pair.Key])!
  }).ToArray();
  if(rules.Length!=17||rules.Count(rule=>rule.Adventure!=null)!=3||rules.Any(rule=>rule.Quests.Length!=2||rule.SlotBit is not (1 or 2 or 16)))throw new InvalidDataException("Original finite equipment slot ticket family");
  Directory.CreateDirectory(Path.GetDirectoryName(Path.GetFullPath(args[1]))!);
  File.WriteAllBytes(args[1],JsonSerializer.SerializeToUtf8Bytes(new{Schema=1,SourceCommit=pin,
   AssemblySha256=Convert.ToHexString(SHA256.HashData(File.ReadAllBytes(typeof(CharStore).Assembly.Location))).ToLowerInvariant(),Rules=rules}));
  Console.WriteLine("CSHARP_FD72_GROWTH_EQUIP_TICKET_METADATA_PASS rules=17 adventure=3 host=false no-mysql=true");
  return;
 }
 throw new InvalidDataException("Explicit metadata operation required");
}
catch(Exception error)
{
 Console.Error.WriteLine($"GROWTH_EQUIP_TICKET_SOURCE_FAIL type={error.GetBaseException().GetType().Name}");Environment.ExitCode=1;
}
