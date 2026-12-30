using FreshRoot;
using System.Reflection;
using System.Security.Cryptography;
using System.Text.Json;
using System.Text.Json.Nodes;
using System.Text.RegularExpressions;

if(args.Length==2&&args[0]=="--authority"){await SelectionHost.Read(args[1],true);return;}
if(args.Length==2&&args[0]=="--host"){SelectionCases.Run(args[1]+".plan.json");if(Environment.ExitCode==0)await SelectionHost.Read(args[1]);return;}
if(args.Length==2&&args[0]=="--cases"){SelectionCases.Run(args[1]);return;}
try{
    if(args.Length!=2||args[0]!="--metadata"||Environment.Version.Major!=10||Environment.GetEnvironmentVariable("SOURCE_COMMIT")!="fd72e69992bcdf9cf46257469944832420df8a28")throw new InvalidDataException("Explicit original selection metadata required");
    if(Environment.GetEnvironmentVariable("SOURCE_REFERENCE_SHA256") is {} expected&&Convert.ToHexString(SHA256.HashData(File.ReadAllBytes(typeof(CharStore).Assembly.Location))).ToLowerInvariant()!=expected)throw new InvalidDataException("Original reference changed");
    string output=Path.GetFullPath(args[1]);string folder=Path.GetDirectoryName(output)!;Directory.CreateDirectory(Path.Combine(folder,"factory-client"));SoloLogin.ConfigureRemoteClientDirectory(Path.Combine(folder,"factory-client"));
    if(ModCatalog.Data.Gifts.Count!=0||ModCatalog.Data.Kinds.Count!=0)throw new InvalidOperationException("Factory source catalog required");
    const BindingFlags Static=BindingFlags.Static|BindingFlags.NonPublic;
    var definitions=(Dictionary<long,string>)typeof(GiftCatalog).GetField("Definitions",Static)!.GetValue(null)!.GetType().GetProperty("Value")!.GetValue(typeof(GiftCatalog).GetField("Definitions",Static)!.GetValue(null))!;
    var section=typeof(GiftCatalog).GetMethod("Section",Static)!;var categories=typeof(GiftCatalog).GetMethod("Categories",Static)!;var numbers=typeof(GiftCatalog).GetMethod("Numbers",Static)!;
    var received=typeof(CharStore).GetMethod("WriteReceivedItems",Static)!;
    string Part(string text,string key)=>(string)section.Invoke(null,[text,key])!;
    int[] Range(long item){var range=((int,int))typeof(CharStore).GetMethod("BagRange",Static)!.Invoke(null,[new CharRow(1,"selection_reference",0,"GiftMeta",1,0,CharStore.NewState(0,1)),item])!;return [range.Item1,range.Item2];}
    var options=new List<object>();var samples=new List<object>();
    foreach(long box in new long[]{10304847,10304848,10155152}){
        string text=definitions[box];string type=Part(text,"stackable type");
        if(!type.StartsWith("`[booster selection]`",StringComparison.Ordinal))throw new InvalidOperationException("Expected ordinary selection definition");
        foreach(Match category in (MatchCollection)categories.Invoke(null,[text])!){
            string body=category.Groups[1].Value;var header=Regex.Match(body,@"^\s*(\d+)\s+(\d+)\s+");if(!header.Success)throw new InvalidDataException("Original category header missing");
            byte group=byte.Parse(header.Groups[1].Value),color=byte.Parse(header.Groups[2].Value);string chosen=body[header.Length..];
            foreach(string tag in new[]{"equipment","stackable","etc"}){
                string data=Part(chosen,tag);if(data.Length==0)continue;long[] cells=(long[])numbers.Invoke(null,[data])!;if(cells.Length%2!=0)throw new InvalidDataException("Original selection tuple changed");
                for(int at=0;at<cells.Length;at+=2){
                    long item=cells[at];var request=new byte[14];BitConverter.GetBytes((ushort)65).CopyTo(request,0);BitConverter.GetBytes(1u).CopyTo(request,2);request[6]=group;request[7]=color;BitConverter.GetBytes(checked((uint)item)).CopyTo(request,8);
                    GiftCatalog.Plan? reference=null;
                    foreach(int job in new[]{0,3,11})foreach(int level in new[]{1,100}){
                        var state=JsonNode.Parse(CharStore.NewState(job,level))!.AsObject();state["tutorial_finished"]=true;state["inventory"]=new JsonArray(new JsonArray(65,box,3),new JsonArray(70,6002,7));
                        var row=new CharRow(1,"selection_reference",0,"GiftMeta",level,job,state.ToJsonString());
                        var plan=GiftCatalog.Build(row,request,160,1798675200,0);var preview=CharStore.PreviewGift(row,plan);
                        string written=(string?)received.Invoke(null,[row,preview.StateJson,plan.Inventory])??throw new InvalidOperationException("Original selection receipt rejected");
                        if(plan.Rewards.Count!=1||plan.Rewards[0].Item!=item||plan.Rewards[0].Count!=cells[at+1]||plan.Rewards[0].Kind!="stackable"||!GiftCatalog.Contains(item))throw new InvalidOperationException("Ordinary parent must yield its actual child STK");
                        if(plan.Rewards[0].Upgrade!=0||plan.Rewards[0].Forge!=0||plan.Rewards[0].Ability!=0)throw new InvalidOperationException("Unexpected extra selection system");
                        reference??=plan;samples.Add(new{Box=box,Item=item,Job=job,Level=level,Request=request,Before=row,Rewards=plan.Rewards,Inventory=plan.Inventory.Select(v=>new long[]{v.Slot,v.ItemId,v.Count}),Written=written});
                    }
                    options.Add(new{Box=box,Category=group,Color=color,Item=item,Count=cells[at+1],Declared=tag,StackCapacity=(long)typeof(CharStore).GetMethod("StackCapacity",Static)!.Invoke(null,[item])!,SeparateCopies=(bool)typeof(CharStore).GetMethod("SeparateCopies",Static)!.Invoke(null,[item])!,Range=Range(item),VoucherDays=(int)typeof(CharStore).GetMethod("VoucherDays",Static)!.Invoke(null,[item])!,Durability=RepairCatalog.MaxDurability((int)item),Minimum=Part(text,"minimum level"),Maximum=Part(text,"maximum level"),SelectionCount=Part(text,"booster selection num"),Rewards=reference!.Rewards});
                }
            }
        }
    }
    File.WriteAllBytes(output,JsonSerializer.SerializeToUtf8Bytes(new{Schema=1,SourceCommit="fd72e69992bcdf9cf46257469944832420df8a28",AssemblySha256=Convert.ToHexString(SHA256.HashData(File.ReadAllBytes(typeof(CharStore).Assembly.Location))).ToLowerInvariant(),Options=options,Samples=samples,Host=false,Store=false}));
    Console.WriteLine($"CSHARP_ORDINARY_SELECTION_METADATA_PASS boxes=3 options={options.Count} samples={samples.Count} host=false store=false");
}catch(Exception error){Console.Error.WriteLine("CSHARP_ORDINARY_SELECTION_METADATA_FAILURE type="+error.GetType().Name);Console.Error.WriteLine(error);Environment.ExitCode=1;}
