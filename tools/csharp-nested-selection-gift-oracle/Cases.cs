using FreshRoot;
using System.Text.Json;
using System.Text.Json.Nodes;

internal static class NestedCases
{
 public static void Run(string output){
  const string pin="fd72e69992bcdf9cf46257469944832420df8a28";
  if(Environment.Version.Major!=10||Environment.GetEnvironmentVariable("SOURCE_COMMIT")!=pin)throw new InvalidDataException("Original fd72 required");
  Directory.CreateDirectory(Path.GetDirectoryName(Path.GetFullPath(output))!);SoloLogin.ConfigureRemoteClientDirectory(Path.Combine(Path.GetDirectoryName(Path.GetFullPath(output))!,"factory-client"));
  var cases=new List<object>();const long now=1798675200;
  byte[] Body(long item,uint amount=1){var body=new byte[14];BitConverter.GetBytes((ushort)65).CopyTo(body,0);BitConverter.GetBytes(amount).CopyTo(body,2);BitConverter.GetBytes((uint)item).CopyTo(body,8);return body;}
  void Case(string name,long box,long item,uint amount,bool success,int level=85,int job=0,Action<JsonObject>? change=null,byte[]? body=null,ushort opcode=160){
   var state=JsonNode.Parse(CharStore.NewState(job,level))!.AsObject();state["inventory"]=new JsonArray(new JsonArray(65,box,Math.Max(1,amount)),new JsonArray(70,6002,7));state["nested_sentinel"]=new JsonObject{["retained"]=new JsonArray("value",true)};change?.Invoke(state);
   var row=new CharRow(1,"nested_reference",0,"Nested",level,job,state.ToJsonString());body??=Body(item,amount);GiftCatalog.Plan? plan=null;CharRow? written=null;string? error=null;byte[]? opened=null;
   try{plan=GiftCatalog.Build(row,body,opcode,now,0);var preview=CharStore.PreviewGift(row,plan);string? next=CharStore.WriteReceivedItems(row,preview.StateJson,plan.Inventory);if(next!=null)written=row with{StateJson=next};opened=GiftCatalog.Opened(plan);}catch(Exception fault){error=fault.GetBaseException().GetType().Name;}
   if((plan!=null&&written!=null)!=success)throw new InvalidDataException("Original nested outcome changed: "+name);
   cases.Add(new{Name=name,Before=row,Body=body,Opcode=opcode,Now=now,Success=success,Error=error,Plan=plan==null?null:new{plan.Slot,plan.Source,plan.OpenCount,Inventory=plan.Inventory.Select(entry=>new long[]{entry.Slot,entry.ItemId,entry.Count}),plan.Rewards,plan.NewAvatarSlots},After=written,Opened=opened});
  }
  foreach(var choice in new(long Box,long Item)[]{(10304375,100312095),(10304375,100300212),(10304375,100321954),(10304376,100343175),(10304376,100352106)})foreach(int job in new[]{0,3,11})foreach(int level in new[]{85,100})foreach(uint amount in new uint[]{1,2})Case("option-"+cases.Count,choice.Box,choice.Item,amount,true,level,job);
  Case("below-level",10304375,100312095,1,false,84);Case("minimum",10304375,100312095,1,true,85);
  Case("same-item-separate-instance",10304375,100312095,1,true,change:state=>{state["inventory"]!.AsArray().Add(new JsonArray(9,100312095,1));state["equipment_craft"]=JsonSerializer.SerializeToNode(new Dictionary<int,CharStore.CraftState>{{9,new(100312095,Upgrade:3)}});});
  Case("new-copy-clears-slot",10304375,100312095,1,true,change:state=>{state["unsealed"]=new JsonObject{["9"]=true};state["durability"]=new JsonObject{["9"]=7};state["equipment_craft"]=JsonSerializer.SerializeToNode(new Dictionary<int,CharStore.CraftState>{{9,new(6002,Upgrade:3)}});state["change_ability"]=new JsonObject{["9"]=8};});
  Case("locked-source",10304375,100312095,1,false,change:state=>state["sort_lock"]=new JsonObject{["65"]=10304375});
  Case("locked-first-gear-slot",10304375,100312095,1,true,change:state=>state["sort_lock"]=new JsonObject{["9"]=100312095});
  Case("gear-bag-full",10304375,100312095,1,false,change:state=>{for(int slot=9;slot<=40;slot++)state["inventory"]!.AsArray().Add(new JsonArray(slot,100312095,1));});
  Case("batch-one-free-cell-whole-reject",10304375,100312095,2,false,change:state=>{for(int slot=10;slot<=40;slot++)state["inventory"]!.AsArray().Add(new JsonArray(slot,100312095,1));});
  Case("capacity-32",10304375,100312095,32,true);Case("capacity-33",10304375,100312095,33,false);
  Case("wrong-box-product",10304375,100343175,1,false);
  var category=Body(100312095);category[6]=1;Case("category-invalid",10304375,100312095,1,false,body:category);
  var color=Body(100312095);color[7]=1;Case("color-invalid",10304375,100312095,1,false,body:color);
  var attribute=Body(100312095);attribute[12]=1;Case("attribute-invalid",10304375,100312095,1,false,body:attribute);
  var terminal=Body(100312095);terminal[^1]=1;Case("terminal-invalid",10304375,100312095,1,false,body:terminal);
  Case("c510-invalid",10304375,100312095,1,false,body:[65,0,0],opcode:510);
  File.WriteAllBytes(output,JsonSerializer.SerializeToUtf8Bytes(new{Schema=1,SourceCommit=pin,Cases=cases,Host=false,Store=false}));Console.WriteLine($"CSHARP_FD72_NESTED_SELECTION_PLAN_PASS cases={cases.Count} boxes=2 products=5 host=false store=false");
 }
}
