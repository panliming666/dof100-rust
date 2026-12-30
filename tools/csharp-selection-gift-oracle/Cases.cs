using FreshRoot;
using System.Reflection;
using System.Security.Cryptography;
using System.Text.Json;
using System.Text.Json.Nodes;

internal static class SelectionCases
{
 public static void Run(string output)
 {
  string checkpoint="preflight";
  try{
   const string pin="fd72e69992bcdf9cf46257469944832420df8a28";
   if(Environment.Version.Major!=10||Environment.GetEnvironmentVariable("SOURCE_COMMIT")!=pin)throw new InvalidDataException("Original fd72 required");
   if(Environment.GetEnvironmentVariable("SOURCE_REFERENCE_SHA256") is {} hash&&Convert.ToHexString(SHA256.HashData(File.ReadAllBytes(typeof(CharStore).Assembly.Location))).ToLowerInvariant()!=hash)throw new InvalidDataException("Original assembly changed");
   SoloLogin.ConfigureRemoteClientDirectory(Path.Combine(Path.GetDirectoryName(Path.GetFullPath(output))!,"factory-client"));
   if(ModCatalog.Data.Gifts.Count!=0||ModCatalog.Data.Kinds.Count!=0)throw new InvalidDataException("Factory original definitions required");
   var cases=new List<object>(); const long now=1798675200;
   byte[] Body(long item,uint count=1,byte category=0){var b=new byte[14];BitConverter.GetBytes((ushort)65).CopyTo(b,0);BitConverter.GetBytes(count).CopyTo(b,2);b[6]=category;BitConverter.GetBytes((uint)item).CopyTo(b,8);return b;}
   void Case(string name,long box,long item,bool success,Action<JsonObject>? change=null,byte[]? body=null,ushort opcode=160,int level=100,int job=0){
    checkpoint=name;var state=JsonNode.Parse(CharStore.NewState(job,level))!.AsObject();state["tutorial_finished"]=true;state["inventory"]=new JsonArray(new JsonArray(65,box,3),new JsonArray(70,6002,7));state["selection_sentinel"]=new JsonObject{["unknown"]=new JsonArray("retained",9)};change?.Invoke(state);
    var row=new CharRow(1,"selection_reference",0,"Selection",level,job,state.ToJsonString());body??=Body(item);GiftCatalog.Plan? plan=null;CharRow? written=null;string? error=null;byte[]? opened=null;string? preview=null;
    try{plan=GiftCatalog.Build(row,body,opcode,now,0);preview=CharStore.PreviewGift(row,plan).StateJson;string? next=CharStore.WriteReceivedItems(row,preview,plan.Inventory);if(next!=null)written=row with{StateJson=next};opened=GiftCatalog.Opened(plan);}catch(Exception fault){error=fault.GetBaseException().GetType().Name;}
    if((plan!=null&&written!=null)!=success)throw new InvalidDataException("Original expected planning outcome changed");
    cases.Add(new{Name=name,Row=row,Body=body,Opcode=opcode,Now=now,Success=success,Error=error,Plan=plan==null?null:new{plan.Slot,plan.Source,plan.OpenCount,Inventory=plan.Inventory.Select(i=>new long[]{i.Slot,i.ItemId,i.Count}),plan.Rewards,plan.NewAvatarSlots},Preview=preview,Written=written,Opened=opened});
   }
   foreach(var option in new (long Box,long Item,byte Category)[]{(10304847,10304375,0),(10304847,10304376,0),(10304848,10304375,0),(10304848,10304376,0),(10155152,10155197,0),(10155152,10155198,1)})foreach(uint count in new uint[]{1,2,3})Case("option-"+cases.Count,option.Box,option.Item,true,body:Body(option.Item,count,option.Category));
   JsonArray Full(long box,long count,bool quick=true){var bag=new JsonArray();for(int slot=65;slot<=96;slot++)bag.Add(new JsonArray(slot,slot==65?box:6002,slot==65?count:1));if(quick)for(int slot=3;slot<=8;slot++)bag.Add(new JsonArray(slot,6002,1));return bag;}
   Case("full-source-retained",10304847,10304375,false,s=>s["inventory"]=Full(10304847,2));
   Case("full-source-spent",10304847,10304375,true,s=>s["inventory"]=Full(10304847,1));
   Case("quickbar-fallback",10304847,10304375,true,s=>s["inventory"]=Full(10304847,2,false));
   Case("batch-all-or-nothing",10304847,10304375,false,s=>s["inventory"]=Full(10304847,2),Body(10304375,2));
   Case("locked-source",10304847,10304375,false,s=>s["sort_lock"]=new JsonObject{["65"]=10304847});
   Case("skip-locked-target",10304847,10304375,true,s=>s["sort_lock"]=new JsonObject{["66"]=6002});
   Case("existing-child-stack",10304847,10304375,true,s=>s["inventory"]!.AsArray().Add(new JsonArray(66,10304375,8)));
   Case("maximum-child-stack",10304847,10304375,true,s=>s["inventory"]!.AsArray().Add(new JsonArray(66,10304375,int.MaxValue)));
   Case("last-child-stack-unit",10304847,10304375,true,s=>s["inventory"]!.AsArray().Add(new JsonArray(66,10304375,int.MaxValue-1)));
   Case("quickbar-child-stack",10304847,10304375,true,s=>s["inventory"]!.AsArray().Add(new JsonArray(3,10304375,8)));
   Case("foreign-tab-child",10304847,10304375,true,s=>s["inventory"]!.AsArray().Add(new JsonArray(201,10304375,8)));
   Case("locked-child-stack",10304847,10304375,true,s=>{s["inventory"]!.AsArray().Add(new JsonArray(66,10304375,8));s["sort_lock"]=new JsonObject{["66"]=10304375};});
   Case("new-copy-clears-metadata",10304847,10304375,true,s=>{s["unsealed"]=new JsonObject{["66"]=true};s["durability"]=new JsonObject{["66"]=7};s["equipment_craft"]=new JsonObject{["66"]=JsonSerializer.SerializeToNode(new CharStore.CraftState(6002,Upgrade:3))};s["change_ability"]=new JsonObject{["66"]=8};});
   Case("different-job",10155152,10155198,true,body:Body(10155198,1,1),job:11);
   Case("minimum-level",10304847,10304375,true,level:1);
   Case("below-minimum",10304847,10304375,false,level:0);
   Case("category-invalid",10304847,10304375,false,body:Body(10304375,1,1));
   var color=Body(10304375);color[7]=1;Case("color-invalid",10304847,10304375,false,body:color);
   Case("item-invalid",10304847,6002,false,body:Body(6002));
   Case("batch-zero",10304847,10304375,false,body:Body(10304375,0));
   Case("batch-too-large",10304847,10304375,false,body:Body(10304375,101));
   Case("batch-insufficient",10304847,10304375,false,body:Body(10304375,4));
   Case("truncated",10304847,10304375,false,body:Body(10304375)[..13]);
   var end=Body(10304375);end[^1]=1;Case("terminal-invalid",10304847,10304375,false,body:end);
   var attributes=Body(10304375);attributes[12]=1;Case("attributes-invalid",10304847,10304375,false,body:attributes);
   Case("c510-selection-rejected",10304847,10304375,false,body:[65,0,0],opcode:510);
   Case("source-alias-slot",10304847,10304375,false,s=>s["inventory"]!.AsArray().Add(new JsonArray(65,10304848,1)));
   Directory.CreateDirectory(Path.GetDirectoryName(Path.GetFullPath(output))!);File.WriteAllBytes(output,JsonSerializer.SerializeToUtf8Bytes(new{Schema=1,SourceCommit=pin,Cases=cases,Host=false,Store=false}));
   Console.WriteLine($"CSHARP_ORDINARY_SELECTION_PLAN_PASS cases={cases.Count} host=false store=false");
  }catch(Exception fault){Console.Error.WriteLine($"ORDINARY_SELECTION_PLAN_FAILURE checkpoint={checkpoint} type={fault.GetBaseException().GetType().Name}");Console.Error.WriteLine(fault);Environment.ExitCode=1;}
 }
}
