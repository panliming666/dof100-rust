using FreshRoot;
using System.Reflection;
using System.Security.Cryptography;
using System.Text.Json;
using System.Text.RegularExpressions;

if(args.Length==2&&args[0]=="--late-bag"){await RandomGiftHost.Read(args[1],true);return;}
if(args.Length==2&&args[0]=="--host"){try{RandomGiftProbe.Run(args[1]+".probe.json");await RandomGiftHost.Read(args[1]);}catch(Exception error){Console.Error.WriteLine("RANDOM_GIFT_HOST_FAILURE type="+error.GetBaseException().GetType().Name);Environment.ExitCode=1;}return;}
if(args.Length==2&&args[0]=="--probe"){try{RandomGiftProbe.Run(args[1]);}catch(Exception error){Console.Error.WriteLine("RANDOM_GIFT_PROBE_FAILURE type="+error.GetBaseException().GetType().Name);Console.Error.WriteLine(error);Environment.ExitCode=1;}return;}
try{
 const string pin="fd72e69992bcdf9cf46257469944832420df8a28";
 if(args.Length!=2||args[0]!="--index"||Environment.Version.Major!=10||Environment.GetEnvironmentVariable("SOURCE_COMMIT")!=pin)throw new InvalidDataException("Original random gift metadata required");
 string hash=Convert.ToHexString(SHA256.HashData(File.ReadAllBytes(typeof(CharStore).Assembly.Location))).ToLowerInvariant();if(Environment.GetEnvironmentVariable("SOURCE_REFERENCE_SHA256") is {} expected&&expected!=hash)throw new InvalidDataException("Original reference assembly changed");
 string output=Path.GetFullPath(args[1]);string directory=Path.GetDirectoryName(output)!;Directory.CreateDirectory(directory);SoloLogin.ConfigureRemoteClientDirectory(Path.Combine(directory,"factory-client"));
 if(ModCatalog.Data.Gifts.Count!=0||ModCatalog.Data.Kinds.Count!=0)throw new InvalidDataException("Factory source required");
 const BindingFlags hidden=BindingFlags.Static|BindingFlags.NonPublic;
 var lazy=typeof(GiftCatalog).GetField("Definitions",hidden)!.GetValue(null)!;var definitions=(Dictionary<long,string>)lazy.GetType().GetProperty("Value")!.GetValue(lazy)!;
 var section=typeof(GiftCatalog).GetMethod("Section",hidden)!;var numbers=typeof(GiftCatalog).GetMethod("Numbers",hidden)!;
 string Part(string text,string key)=>(string)section.Invoke(null,[text,key])!;
 var boxes=new List<object>();
 foreach(var (box,text) in definitions.OrderBy(pair=>pair.Key)){
  string type=Part(text,"stackable type");if(!type.StartsWith("`[booster]`",StringComparison.Ordinal)&&!type.StartsWith("`[booster random]`",StringComparison.Ordinal))continue;
  var region=Regex.Match(text,@"(?ms)^\[booster info\]\s*(.*?)^\[/booster info\]");if(!region.Success)continue;
  string content=region.Groups[1].Value;var blocks=Regex.Matches(content,@"(?ms)^\[([^/\]\r\n]+)\]\s*(.*?)^\[/\1\]");
  if(blocks.Count!=1||Regex.Replace(content,@"(?ms)^\[([^/\]\r\n]+)\]\s*(.*?)^\[/\1\]","").Trim().Length!=0)continue;
  string kind=blocks[0].Groups[1].Value;if(kind is not("etc" or "stackable" or "booster"))continue;
  long[] values=(long[])numbers.Invoke(null,[blocks[0].Groups[2].Value])!;if(values.Length<7||values[0]!=1||(values.Length-1)%3!=0)continue;
  var rewards=new List<object>();bool valid=true;for(int at=1;at<values.Length;at+=3){long item=values[at],weight=values[at+1],count=values[at+2];if(weight<=0||count<1){valid=false;break;}var capacity=(long)typeof(CharStore).GetMethod("StackCapacity",hidden)!.Invoke(null,[item])!;var range=((int,int))typeof(CharStore).GetMethod("BagRange",hidden)!.Invoke(null,[new CharRow(1,"random_reference",0,"Random",100,0,CharStore.NewState(0,100)),item])!;bool single=(bool)typeof(CharStore).GetMethod("SeparateCopies",hidden)!.Invoke(null,[item])!;int days=(int)typeof(CharStore).GetMethod("VoucherDays",hidden)!.Invoke(null,[item])!;if(single||days!=0||range.Item1 is not(65 or 121)||count>capacity){valid=false;break;}rewards.Add(new{Item=item,Weight=weight,Count=count,Stack=capacity,Range=new[]{range.Item1,range.Item2},Durability=RepairCatalog.MaxDurability((int)item),Contains=GiftCatalog.Contains(item)});}
  if(valid)boxes.Add(new{Box=box,Type=type,Name=Part(text,"name"),Minimum=Part(text,"minimum level"),Maximum=Part(text,"maximum level"),Pools=new[]{new{Kind=kind,Draws=values[0],Rewards=rewards}}});
 }
 File.WriteAllBytes(output,JsonSerializer.SerializeToUtf8Bytes(new{Schema=1,SourceCommit=pin,AssemblySha256=hash,Boxes=boxes,Host=false,Store=false}));Console.WriteLine($"CSHARP_FD72_RANDOM_GIFT_INDEX_PASS candidates={boxes.Count} host=false store=false");
}catch(Exception error){Console.Error.WriteLine("RANDOM_GIFT_INDEX_FAILURE type="+error.GetBaseException().GetType().Name);Console.Error.WriteLine(error);Environment.ExitCode=1;}
