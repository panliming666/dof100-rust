using System.Reflection;
using System.Text.Json;
using FreshRoot;

internal static class NativeStoryHuntMetadata
{
    private const BindingFlags Static=BindingFlags.Static|BindingFlags.Public|BindingFlags.NonPublic;
    private static object Lazy(Type type,string name){var value=type.GetField(name,Static)!.GetValue(null)!;return value.GetType().GetProperty("Value")!.GetValue(value)!;}
    private static bool Flag(string method,long item)=>(bool)typeof(CharStore).GetMethod(method,Static,null,[typeof(long)],null)!.Invoke(null,[item])!;
    private static int Mask(long item){int mask=item==CharStore.SpiritStone?1:0;foreach(var rule in new[]{("RaidWeeklyItem",2),("DailyShopItem",4),("SpecialWeekly",8),("MondayCashItem",16),("MonthlyCashItem",32),("SharedStone",128)})if(Flag(rule.Item1,item))mask|=rule.Item2;if(CharStore.VoucherDays(item)>0)mask|=64;return mask;}
    internal static object Read()
    {
        uint[] ids=[3472,3687,3767];var payload=JsonSerializer.SerializeToElement(Lazy(typeof(QuestRewards),"Data"));
        var original=ids.ToDictionary(id=>id,id=>payload.GetProperty("Quests").GetProperty(id.ToString()));
        var steps=ids.Select(id=>new{Quest=id,Parent=EpicQuests.ParentOf(id),EventStep=LevelStory.EventStep(id),Hunt=EpicQuests.GetHunt(id),RequiredSubs=EpicQuests.RequiredSubs(EpicQuests.ParentOf(id)),SceneFlag=LevelStory.SceneFlag(id),EquipSlotBit=QuestCatalog.EquipSlotBit(id),Awakening=QuestCatalog.Awakening(id),MapStep=EpicQuests.IsMapStep(id),Shared=QuestCatalog.Shared(id),Costs=PetProgress.Cost(id)??ExpertJobs.Cost(id)??(NpcQuests.Handles(id)?NpcQuests.Items(id):QuestCollectionDrops.Get(id)?.Requirements??Array.Empty<int>())}).ToArray();
        var items=original.Values.SelectMany(entry=>entry.GetProperty("Fix").EnumerateArray().Select(value=>value[0].GetInt64())).Distinct().Select(item=>{var range=CharStore.CategoryRange(item);return new{Item=item,Start=range.Start,End=range.End,Capacity=(long)typeof(CharStore).GetMethod("StackCapacity",Static)!.Invoke(null,[item])!,Separate=CharStore.SeparateCopies(item),Equipment=QuestRewards.IsEquipment(item)||EquipmentMetadata.WornSlot(item)>=0,Maximum=RepairCatalog.MaxDurability((int)item),Rarity=EquipmentMetadata.Rarity(item),PeriodMask=Mask(item)};}).ToArray();
        var checks=new List<object>();
        foreach(uint id in ids)for(int level=1;level<=100;level++)foreach(int job in level==100?Enumerable.Range(0,16):new[]{0})foreach(int branch in level==100?Enumerable.Range(0,16):new[]{0}){
            var row=new CharRow(1,"story-hunt-metadata",0,"猎杀源",level,job,$"{{\"job\":{job},\"level\":{level},\"grow_type\":{branch}}}");var result=QuestRewards.Resolve(row,id,ushort.MaxValue)??throw new InvalidOperationException("Original automatic story reward requires a selection");checks.Add(new{Quest=id,Level=level,Job=job,Branch=branch,Experience=result.Exp,Gold=result.Gold,Items=result.Items.Select(item=>new[]{item.Item,item.Count}).ToArray()});
        }
        var production=new{Schema=1,Source="panliming666/dof100",Branch="dev",Commit="68d38fbd5e2a26e6cbef6a500325a27299ddac1f",Steps=steps,Rewards=original,GoldTable=payload.GetProperty("GoldTable"),Items=items};
        Console.WriteLine($"CSHARP_STORY_HUNT_METADATA_SOURCE_PASS steps={steps.Length} items={items.Length} reward-checks={checks.Count} rewards=actual no-xp=original");
        return new{Production=production,RewardChecks=checks};
    }
}
