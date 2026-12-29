using FreshRoot;
using CraftState=FreshRoot.CharStore.CraftState;
using System.Reflection;
using System.Security.Cryptography;
using System.Text.Json;
using System.Text.Json.Nodes;
using System.Text.RegularExpressions;

if(args.Length==2&&args[0]=="--host"){await NativeDarkRemodelHost.Read(args[1]);return;}
if(args.Length==2&&args[0]=="--edges"){await NativeDarkRemodelHost.Read(args[1],true);return;}
const string pin="fd72e69992bcdf9cf46257469944832420df8a28";
if(args.Length==3 && args[0]=="--nullable" && Environment.Version.Major==10 && Environment.GetEnvironmentVariable("SOURCE_COMMIT")==pin)
{
    NullableCases.Run(args[1],args[2]);
    return;
}
string checkpoint="preflight";
try
{
    if(args.Length!=1 || Environment.Version.Major!=10 || Environment.GetEnvironmentVariable("SOURCE_COMMIT")!=pin)
        throw new InvalidDataException("Explicit original fd72 pure remodel reference");
    const BindingFlags hidden=BindingFlags.Static|BindingFlags.NonPublic;
    var lazy=typeof(GiftCatalog).GetField("Definitions",hidden)!.GetValue(null)!;
    var definitions=(Dictionary<long,string>)lazy.GetType().GetProperty("Value")!.GetValue(lazy)!;
    var apply=typeof(CharStore).GetMethod("ApplyDarkProduct",hidden)!;
    string? Apply(CharRow row,GiftCatalog.Plan plan,string state)=>(string?)apply.Invoke(null,[row,plan,state]);
    object Describe(GiftCatalog.Plan plan)=>new {plan.Slot,plan.Source,plan.OpenCount,
        Inventory=plan.Inventory.Select(i=>new long[]{i.Slot,i.ItemId,i.Count}).ToArray(),
        Rewards=plan.Rewards,plan.NewAvatarSlots};
    var metadata=new List<object>();var cases=new List<object>();var rejected=new List<object>();
    CharRow? firstRow=null;GiftCatalog.Plan? firstPlan=null;string? firstReceived=null;
    const long now=1_800_000_000_000;
    foreach(long box in Enumerable.Range(0,35).Select(i=>490017043L+i))
    {
        checkpoint=$"template-{box-490017043}";
        string text=definitions[box];long item=DarkDimensionCN.RemodelItem(box);int step=DarkDimensionCN.RemodelStep(box);
        var header=Regex.Match(text,@"(?m)^\[booster select category\]\s*(\d+)\s+(\d+)\s+");
        if(!header.Success || item==0 || step is <1 or >7)throw new InvalidDataException("Original category and remodel metadata");
        int Level(string tag,int fallback){var m=Regex.Match(text,@"(?m)^\["+Regex.Escape(tag)+@"\]\s*(\d+)");return m.Success?int.Parse(m.Groups[1].Value):fallback;}
        int minimum=Level("minimum level",1),maximum=Level("maximum level",100),level=Math.Clamp(100,minimum,maximum);
        metadata.Add(new{Box=box,Item=item,Step=step,Minimum=minimum,Maximum=maximum,
            Category=byte.Parse(header.Groups[1].Value),Color=byte.Parse(header.Groups[2].Value),Definition=text});
        foreach(int profile in new[]{0,1})
        {
            var state=new JsonObject{["inventory"]=new JsonArray(new JsonArray(65,box,profile+1)),["sentinel"]=new JsonObject{["retained"]=true}};
            if(profile==1)
            {
                state["inventory"]!.AsArray().Insert(0,new JsonArray(9,item,1));
                state["equipment_craft"]=JsonSerializer.SerializeToNode(new Dictionary<int,CraftState>{{9,new CraftState(item,Upgrade:2)}});
            }
            var row=new CharRow(1,"dark_remodel",0,"Remodel",level,0,state.ToJsonString());
            byte[] body=new byte[14];BitConverter.GetBytes((ushort)65).CopyTo(body,0);BitConverter.GetBytes(1u).CopyTo(body,2);
            body[6]=byte.Parse(header.Groups[1].Value);body[7]=byte.Parse(header.Groups[2].Value);BitConverter.GetBytes(checked((uint)item)).CopyTo(body,8);
            var plan=GiftCatalog.Build(row,body,44,now,0);
            if(plan.Rewards.Count!=1 || plan.Rewards[0] is not {Kind:"equipment",Count:1,Forge:0} reward || reward.Item!=item || reward.Upgrade!=step)
                throw new InvalidDataException("Actual original gift plan");
            string preview=CharStore.PreviewGift(row,plan).StateJson;
            string received=CharStore.WriteReceivedItems(row,preview,plan.Inventory)??throw new InvalidDataException("Original receiving failed");
            string next=Apply(row,plan,received)??throw new InvalidDataException("Original remodel application failed");
            int target=plan.Inventory.Single(i=>i.ItemId==item&&!CharStore.GetInventory(row).Any(old=>old.Slot==i.Slot)).Slot;
            var crafts=CharStore.GetCraftState(row with{StateJson=next});
            if(crafts[target].Item!=item||crafts[target].Upgrade!=step||JsonNode.Parse(next)!["sentinel"]!["retained"]!.GetValue<bool>()!=true)
                throw new InvalidDataException("Original craft and retained state");
            cases.Add(new{Name=$"box-{box}-profile-{profile}",Before=row,Body=body,Plan=Describe(plan),Preview=preview,Received=received,After=next,
                Target=target,Craft=crafts,Opened=GiftCatalog.Opened(plan)});
            if(firstRow==null){firstRow=row;firstPlan=plan;firstReceived=received;}
        }
    }
    checkpoint="application-rejections";
    var original=firstPlan!;var originalReward=original.Rewards.Single();
    var invalidPlans=new (string Name,GiftCatalog.Plan Plan)[]{
        ("open-zero",original with{OpenCount=0}), ("open-two",original with{OpenCount=2}),
        ("wrong-source",original with{Source=490017042}),
        ("no-reward",original with{Rewards=[]}),
        ("two-rewards",original with{Rewards=[originalReward,originalReward]}),
        ("wrong-item",original with{Rewards=[originalReward with{Item=originalReward.Item+1}]}),
        ("wrong-upgrade",original with{Rewards=[originalReward with{Upgrade=originalReward.Upgrade+1}]}),
        ("wrong-forge",original with{Rewards=[originalReward with{Forge=1}]}),
        ("wrong-kind",original with{Rewards=[originalReward with{Kind="stackable"}]}),
        ("wrong-count",original with{Rewards=[originalReward with{Count=2}]}),
        ("missing-target",original with{Inventory=original.Inventory.Where(i=>i.ItemId!=originalReward.Item).ToList()}),
        ("two-targets",original with{Inventory=original.Inventory.Concat(new[]{(10,originalReward.Item,1L)}).ToList()})};
    foreach(var entry in invalidPlans)
    {
        string? next=Apply(firstRow!,entry.Plan,firstReceived!);
        if(next!=null)throw new InvalidDataException("Original guard accepted invalid remodel plan");
        rejected.Add(new{entry.Name,Before=firstRow,Plan=Describe(entry.Plan),Received=firstReceived,After=next});
    }
    checkpoint="write";
    File.WriteAllBytes(args[0],JsonSerializer.SerializeToUtf8Bytes(new{Schema=1,SourceCommit=pin,
        AssemblySha256=Convert.ToHexString(SHA256.HashData(File.ReadAllBytes(typeof(CharStore).Assembly.Location))).ToLowerInvariant(),
        Now=now,Metadata=metadata,Cases=cases,Rejected=rejected,Host=false}));
    Console.WriteLine($"CSHARP_FD72_DARK_REMODEL_PASS templates={metadata.Count} plans={cases.Count} rejected={rejected.Count} host=false no-mysql=true");
}
catch(Exception ex){Console.Error.WriteLine($"DARK_REMODEL_SOURCE_FAIL checkpoint={checkpoint} type={ex.GetBaseException().GetType().Name}");Environment.ExitCode=1;}
