using FreshRoot;
using System.Reflection;
using System.Security.Cryptography;
using System.Text.Json;
using System.Text.Json.Nodes;
using System.Text.RegularExpressions;

if(args.Length==2&&args[0]=="--chain"){await NestedSelectionHost.Read(args[1],true);return;}
if(args.Length==2&&args[0]=="--host"){try{NestedCases.Run(args[1]+".plan.json");await NestedSelectionHost.Read(args[1]);}catch(Exception error){Console.Error.WriteLine("NESTED_SELECTION_HOST_FAILURE type="+error.GetBaseException().GetType().Name);Environment.ExitCode=1;}return;}
if(args.Length==2&&args[0]=="--cases"){try{NestedCases.Run(args[1]);}catch(Exception error){Console.Error.WriteLine("NESTED_SELECTION_PLAN_FAILURE type="+error.GetBaseException().GetType().Name);Console.Error.WriteLine(error);Environment.ExitCode=1;}return;}
try{
 const string pin="fd72e69992bcdf9cf46257469944832420df8a28";
 if(args.Length!=2||args[0]!="--metadata"||Environment.Version.Major!=10||Environment.GetEnvironmentVariable("SOURCE_COMMIT")!=pin)throw new InvalidDataException("Original nested selection metadata required");
 string assembly=Convert.ToHexString(SHA256.HashData(File.ReadAllBytes(typeof(CharStore).Assembly.Location))).ToLowerInvariant();if(Environment.GetEnvironmentVariable("SOURCE_REFERENCE_SHA256") is {} expected&&expected!=assembly)throw new InvalidDataException("Original reference changed");
 string output=Path.GetFullPath(args[1]);Directory.CreateDirectory(Path.GetDirectoryName(output)!);SoloLogin.ConfigureRemoteClientDirectory(Path.Combine(Path.GetDirectoryName(output)!,"factory-client"));
 if(ModCatalog.Data.Gifts.Count!=0||ModCatalog.Data.Kinds.Count!=0)throw new InvalidDataException("Original factory resources required");
 const BindingFlags hidden=BindingFlags.Static|BindingFlags.NonPublic;
 var lazy=typeof(GiftCatalog).GetField("Definitions",hidden)!.GetValue(null)!;var definitions=(Dictionary<long,string>)lazy.GetType().GetProperty("Value")!.GetValue(lazy)!;
 var section=typeof(GiftCatalog).GetMethod("Section",hidden)!;var categories=typeof(GiftCatalog).GetMethod("Categories",hidden)!;var numbers=typeof(GiftCatalog).GetMethod("Numbers",hidden)!;
 string Part(string text,string key)=>(string)section.Invoke(null,[text,key])!;
 var boxes=new List<object>();
 foreach(long box in new long[]{10304375,10304376,10155197,10155198}){
  string text=definitions[box];var options=new List<object>();
  foreach(Match category in (MatchCollection)categories.Invoke(null,[text])!){
   string body=category.Groups[1].Value;var header=Regex.Match(body,@"^\s*(\d+)\s+(\d+)\s+");if(!header.Success)throw new InvalidDataException("Original category missing");byte group=byte.Parse(header.Groups[1].Value),color=byte.Parse(header.Groups[2].Value);string chosen=body[header.Length..];
   foreach(string tag in new[]{"equipment","stackable","etc","avatar"}){string data=Part(chosen,tag);if(data.Length==0)continue;long[] cells=(long[])numbers.Invoke(null,[data])!;int width=tag=="avatar"?3:2;if(cells.Length%width!=0)throw new InvalidDataException("Original product tuple changed");
    for(int at=0;at<cells.Length;at+=width){long item=cells[at];var request=new byte[14];BitConverter.GetBytes((ushort)65).CopyTo(request,0);BitConverter.GetBytes(1u).CopyTo(request,2);request[6]=group;request[7]=color;BitConverter.GetBytes((uint)item).CopyTo(request,8);var successes=new List<object>();var failures=new List<object>();
     foreach(int job in new[]{0,3,11}){int level=int.TryParse(Part(text,"minimum level"),out int min)?Math.Max(1,min):100;var state=JsonNode.Parse(CharStore.NewState(job,level))!.AsObject();state["inventory"]=new JsonArray(new JsonArray(65,box,1));var row=new CharRow(1,"nested_reference",0,"Nested",level,job,state.ToJsonString());
      try{var plan=GiftCatalog.Build(row,request,160,1798675200,0);var preview=CharStore.PreviewGift(row,plan);string? received=CharStore.WriteReceivedItems(row,preview.StateJson,plan.Inventory);successes.Add(new{Job=job,Level=level,Rewards=plan.Rewards,Inventory=plan.Inventory.Select(entry=>new long[]{entry.Slot,entry.ItemId,entry.Count}),Received=received!=null,State=received});}catch(Exception fault){failures.Add(new{Job=job,Type=fault.GetBaseException().GetType().Name,Reason=fault.GetBaseException().Message});}
     }
     options.Add(new{Category=group,Color=color,Item=item,Count=cells[at+1],Declared=tag,Rarity=EquipmentMetadata.Rarity(item),Durability=RepairCatalog.MaxDurability((int)item),VoucherDays=(int)typeof(CharStore).GetMethod("VoucherDays",hidden)!.Invoke(null,[item])!,Successes=successes,Failures=failures});
    }
   }
  }
  boxes.Add(new{Box=box,AutoOpenSeal=(bool)typeof(GiftCatalog).GetMethod("AutoOpenSeal",hidden)!.Invoke(null,[box])!,Type=Part(text,"stackable type"),Minimum=Part(text,"minimum level"),Maximum=Part(text,"maximum level"),SelectionCount=Part(text,"booster selection num"),Options=options});
 }
 File.WriteAllBytes(output,JsonSerializer.SerializeToUtf8Bytes(new{Schema=1,SourceCommit=pin,AssemblySha256=assembly,Boxes=boxes,Host=false,Store=false}));Console.WriteLine("CSHARP_FD72_NESTED_SELECTION_METADATA_PASS boxes=4 host=false store=false");
}catch(Exception fault){Console.Error.WriteLine("NESTED_SELECTION_METADATA_FAILURE type="+fault.GetBaseException().GetType().Name);Console.Error.WriteLine(fault);Environment.ExitCode=1;}
