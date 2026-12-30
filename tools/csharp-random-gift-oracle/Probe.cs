using FreshRoot;
using System.Reflection;
using System.Text.Json;
using System.Text.Json.Nodes;

internal static class RandomGiftProbe
{
 public static void Run(string output){
  const string pin="fd72e69992bcdf9cf46257469944832420df8a28";
  if(Environment.Version.Major!=10||Environment.GetEnvironmentVariable("SOURCE_COMMIT")!=pin)throw new InvalidDataException("Original fd72 required");
  if(Environment.GetEnvironmentVariable("SOURCE_REFERENCE_SHA256") is {} expected&&Convert.ToHexString(System.Security.Cryptography.SHA256.HashData(File.ReadAllBytes(typeof(CharStore).Assembly.Location))).ToLowerInvariant()!=expected)throw new InvalidDataException("Original reference changed");
  Directory.CreateDirectory(Path.GetDirectoryName(Path.GetFullPath(output))!);SoloLogin.ConfigureRemoteClientDirectory(Path.Combine(Path.GetDirectoryName(Path.GetFullPath(output))!,"factory-client"));
  if(ModCatalog.Data.Gifts.Count!=0||ModCatalog.Data.Kinds.Count!=0)throw new InvalidDataException("Factory original required");
  var cases=new List<object>();var observed=new HashSet<long>();const long now=1798675200;
  foreach(uint amount in new uint[]{1,2,3,100})foreach(int shape in new[]{6,8}){
   var state=JsonNode.Parse(CharStore.NewState(0,1))!.AsObject();state["inventory"]=new JsonArray(new JsonArray(65,8111,amount),new JsonArray(70,6002,7));state["tutorial_finished"]=true;
   var row=new CharRow(1,"random_reference",0,"Random",1,0,state.ToJsonString());var body=new byte[shape];BitConverter.GetBytes((ushort)65).CopyTo(body,0);BitConverter.GetBytes(amount).CopyTo(body,2);
   var plan=GiftCatalog.Build(row,body,160,now,0);var preview=CharStore.PreviewGift(row,plan);string next=CharStore.WriteReceivedItems(row,preview.StateJson,plan.Inventory)??throw new InvalidDataException("Original receiving failed");
   if(plan.Source!=8111||plan.OpenCount!=amount||plan.Rewards.Count!=amount||plan.Rewards.Any(reward=>reward.Item is not(8107 or 8108)||reward.Count!=1||reward.Kind!="etc"||reward.Ability!=0||reward.Upgrade!=0||reward.Forge!=0))throw new InvalidDataException("Original finite random family changed");
   foreach(var reward in plan.Rewards)observed.Add(reward.Item);
   cases.Add(new{Before=row,Body=body,Opcode=160,Now=now,Plan=new{plan.Slot,plan.Source,plan.OpenCount,Inventory=plan.Inventory.Select(item=>new long[]{item.Slot,item.ItemId,item.Count}),plan.Rewards,plan.NewAvatarSlots},Preview=preview,After=row with{StateJson=next},Opened=GiftCatalog.Opened(plan)});
  }
  if(!observed.SetEquals(new long[]{8107,8108}))throw new InvalidDataException("Original sample did not cover both outcomes");
  File.WriteAllBytes(output,JsonSerializer.SerializeToUtf8Bytes(new{Schema=1,SourceCommit=pin,Cases=cases,Host=false,Store=false}));Console.WriteLine("CSHARP_FD72_RANDOM_GIFT_PROBE_PASS source=8111 cases=8 outcomes=2 batch100=true host=false store=false");
 }
}
