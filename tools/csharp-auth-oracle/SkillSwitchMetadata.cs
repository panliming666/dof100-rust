using System.Collections;
using System.Reflection;
using FreshRoot;

// Actual live-reference predicates use these immutable source indexes. Export
// effective tables after the original lazy initialization, including MOD rows.
internal static class NativeSkillSwitchMetadata
{
    private const BindingFlags Static=BindingFlags.Static|BindingFlags.Public|BindingFlags.NonPublic;
    private delegate ReadOnlySpan<int> SpanReader();
    private static T LazyField<T>(Type type,string name){var field=type.GetField(name,Static)!.GetValue(null)!;return (T)field.GetType().GetProperty("Value")!.GetValue(field)!;}
    internal static object Read()
    {
        var supports=Enumerable.Range(0,16).ToDictionary(job=>job,job=>Enumerable.Range(0,16).ToDictionary(branch=>branch,branch=>NativePremiumMetadata.SkillIds(job).Where(id=>id<=ushort.MaxValue&&SkillSwitchCN.Supports(job,branch,(ushort)id)).ToArray()));
        var kinds=LazyField<Dictionary<long,string>>(typeof(GiftCatalog),"Kinds");
        var nativeModels=LazyField<Dictionary<long,int>>(typeof(AvatarOptionRules),"NativeModels");
        var rules=LazyField<Dictionary<long,AvatarOptionRules.Rule>>(typeof(AvatarOptionRules),"Rules");
        var avatars=new Dictionary<long,object>();
        foreach(long item in kinds.Keys.Append(101600022L).Distinct().Order()){
            int slot=CharStore.AvatarWornSlot(item);if(slot<0)continue;
            int mask;int[]? options;
            if(AvatarOptionRules.TryDefinition(item,out var rule)){
                mask=rule.Jobs.Length==0?ushort.MaxValue:Enumerable.Range(0,16).Where(job=>AvatarOptionRules.MatchesJob(job,rule.Jobs)).Aggregate(0,(bits,job)=>bits|(1<<job));
                options=rule.Options.Length==0?null:rule.Options.Concat(!rules.ContainsKey(item)?new[]{0}:Array.Empty<int>()).Distinct().Order().ToArray();
            }else{mask=nativeModels.GetValueOrDefault(item,ushort.MaxValue);options=null;}
            avatars.Add(item,new{Slot=slot,Jobs=mask,Options=options});
        }
        var sale=LazyField<Dictionary<long,int[]>>(typeof(EquipmentMetadata),"WearSale");
        var equipmentData=LazyField<Dictionary<int,int[]>>(typeof(EquipmentMetadata),"Data");
        var starters=Enumerable.Range(0,16).Select(job=>(long)CharStore.StarterWeaponForJob(job)).ToArray();
        var questSkill=typeof(WeaponRules).GetMethod("QuestWeaponSkill",Static)!;
        var equipment=new Dictionary<long,int[]>();
        foreach(long item in sale.Keys.Concat(equipmentData.Keys.Select(id=>(long)id)).Concat(kinds.Keys).Concat(starters).Concat(MedalDaphne.Data.Value.Flags.Keys).Concat(new long[]{14400,10400,16400,12400,18400}).Distinct().Order()){
            int slot=CharStore.WornSlotForEquipment(item);if(slot<0)continue;var range=CharStore.CategoryRange(item);
            equipment.Add(item,[slot,EquipmentMetadata.Level(item),range.Start,range.End,(int)questSkill.Invoke(null,[item])!]);
        }
        var weaponGetter=typeof(WeaponRules).GetProperty("Entries",Static)!.GetGetMethod(true)!;var weaponRaw=weaponGetter.CreateDelegate<SpanReader>()().ToArray();
        var weapon=Enumerable.Range(0,weaponRaw.Length/5).Select(index=>weaponRaw.AsSpan(index*5,5).ToArray()).ToArray();
        var forms=(IDictionary)typeof(PetProgress).GetField("Forms",Static)!.GetValue(null)!;var eggs=new List<uint>();
        foreach(DictionaryEntry form in forms)if((bool)form.Value!.GetType().GetProperty("Egg")!.GetValue(form.Value)!)eggs.Add((uint)form.Key);
        Console.WriteLine($"CSHARP_SKILL_SWITCH_METADATA_SOURCE_PASS supports={supports.Values.Sum(branches=>branches.Values.Sum(ids=>ids.Length))} equipment={equipment.Count} avatars={avatars.Count} weapons={weapon.Length} eggs={eggs.Count} source=actual");
        return new{Schema=1,SourceCommit="68d38fbd5e2a26e6cbef6a500325a27299ddac1f",Supports=supports,Equipment=equipment,Avatars=avatars,WeaponRules=weapon,PetEggs=eggs.Order().ToArray(),StarterWeapons=starters};
    }
}
