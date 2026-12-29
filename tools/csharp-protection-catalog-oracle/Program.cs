using System.Collections;
using System.Reflection;
using System.Security.Cryptography;
using System.Text.Json;
using FreshRoot;
try {
    const string pin="fd72e69992bcdf9cf46257469944832420df8a28";
    if(args.Length==3&&args[0]=="--compact"){
        using var file=File.OpenRead(args[1]);var saved=JsonSerializer.Deserialize<CompactCatalog>(file)!;
        if(saved.SourceCommit!=pin||saved.Schema!=1)throw new InvalidDataException("Fixed original observation");
        file.Position=0;var hash=Convert.ToHexString(SHA256.HashData(file)).ToLowerInvariant();
        File.WriteAllBytes(args[2],JsonSerializer.SerializeToUtf8Bytes(new{saved.SourceCommit,saved.Schema,SourceSha256=hash,saved.Directories,saved.Entries}));
        Console.WriteLine($"CSHARP_PROTECTION_COMPACT_PASS items={saved.Entries.Length} original-source-preserved=true");return;
    }
    bool batch=args.Length==2&&args[1]=="--batch"; bool gifts=args.Length==2&&args[1]=="--gifts"; bool kinds=args.Length==2&&args[1]=="--kinds"; bool avatars=args.Length==2&&args[1]=="--avatars"; bool categories=args.Length==2&&args[1]=="--categories"; bool collections=args.Length==2&&args[1]=="--collections";
    if((args.Length!=1&&!batch&&!gifts&&!kinds&&!avatars&&!categories&&!collections)||Environment.Version.Major!=10||Environment.GetEnvironmentVariable("SOURCE_COMMIT")!=pin)throw new InvalidDataException("Fixed original catalog metadata");
    long[] GiftKeys(string field){var lazy=typeof(GiftCatalog).GetField(field,BindingFlags.Static|BindingFlags.NonPublic)!.GetValue(null)!;var dictionary=(IDictionary)lazy.GetType().GetProperty("Value")!.GetValue(lazy)!;return dictionary.Keys.Cast<object>().Select(Convert.ToInt64).Order().ToArray();}
    var directories=new SortedDictionary<string,long[]>{["PremiumContracts.Rules"]=PremiumContracts.Rules.Keys.Order().ToArray(),["FatiguePotions.Available"]=FatiguePotions.Available.Keys.Order().ToArray(),["EnchantCards.Items"]=EnchantCards.Items.Keys.Order().ToArray(),["GiftCatalog.Definitions"]=GiftKeys("Definitions"),["GiftCatalog.Kinds"]=GiftKeys("Kinds")};
    if(batch){directories.Remove("GiftCatalog.Definitions");directories.Remove("GiftCatalog.Kinds");}
    if(gifts){foreach(string key in directories.Keys.Where(key=>key!="GiftCatalog.Definitions").ToArray())directories.Remove(key);}
    if(kinds||avatars){
        var lazy=typeof(GiftCatalog).GetField("Kinds",BindingFlags.Static|BindingFlags.NonPublic)!.GetValue(null)!;
        var dictionary=(IDictionary)lazy.GetType().GetProperty("Value")!.GetValue(lazy)!;
        directories.Clear();
        var selected=avatars ? new[]{"[hat avatar]","[hair avatar]","[face avatar]","[coat avatar]","[pants avatar]","[shoes avatar]","[breast avatar]","[waist avatar]","[skin avatar]","[aurora avatar]","[weapon avatar]"} : new[]{"[talisman]","[creature]","[artifact red]","[artifact blue]","[artifact green]","[odd]"};
        foreach(string kind in selected)
            directories.Add("GiftCatalog.Kinds/"+kind,dictionary.Keys.Cast<object>().Where(key=>(string)dictionary[key]! ==kind).Select(Convert.ToInt64).Order().ToArray());
    }
    if(collections){
        long[] Set(Type type,string field){var value=type.GetField(field,BindingFlags.Static|BindingFlags.NonPublic)!.GetValue(null)!;if(value.GetType().GetGenericTypeDefinition()==typeof(Lazy<>))value=value.GetType().GetProperty("Value")!.GetValue(value)!;return((IEnumerable)value).Cast<object>().Select(Convert.ToInt64).Order().ToArray();}
        directories.Clear();
        directories.Add("QuestCollectionDrops.Items",Set(typeof(QuestCollectionDrops),"DropItems").Concat(new long[]{4726,4727}).Distinct().Order().ToArray());
        directories.Add("CharStore.MailAvatarEmblemIds",Set(typeof(CharStore),"MailAvatarEmblemIds"));
        directories.Add("CharStore.AdditionalGiftEmblems",Set(typeof(CharStore),"AdditionalGiftEmblems"));
        directories.Add("MedalDaphne.Emblems",MedalDaphne.Data.Value.Emblems.Keys.Order().ToArray());
    }
    var ids=directories.Values.SelectMany(x=>x).Where(x=>x>0).Distinct().Order().ToArray();
    long now=DateTimeOffset.UtcNow.ToUnixTimeSeconds();var entries=new List<object>();
    foreach(long item in ids){
        var range=CharStore.CategoryRange(item);var checks=new List<object>();
        for(int stage=0;!categories&&stage<=3;stage++){
            var prototype=new CharRow(1,"catalog_pure",0,"View",1,0,$"{{\"inventory_expansion_stage\":{stage}}}");
            var bag=CharStore.BagRange(prototype,item);
            foreach(int slot in new[]{0,1,2,3,8,9,range.Start-1,range.Start,bag.End,bag.End+1,range.End,range.End+1,360,361,363,374,375}.Distinct().Order()){
                // This is a pure existing-row position model, not an item grant.
                var row=prototype with {StateJson=$"{{\"inventory_expansion_stage\":{stage},\"inventory\":[[{slot},{item},1]]}}"};
                // Compact columns preserve every original call, rather than deduplicating inferred results.
                if(avatars)checks.Add(new[]{stage,slot,CharStore.AllowedBagPosition(row,item,slot)?1:0,CharStore.PlanProtection(row,705,(ushort)slot)!=null?1:0,CharStore.PlanProtection(row,267,(ushort)slot)!=null?1:0});
                else if(batch||gifts||kinds||collections)checks.Add(new{Stage=stage,Slot=slot,Allowed=CharStore.AllowedBagPosition(row,item,slot),PositionAccepted=CharStore.PlanProtection(row,705,(ushort)slot)!=null,EquipmentAccepted=CharStore.PlanProtection(row,267,(ushort)slot)!=null});
                else checks.Add(new{Stage=stage,Slot=slot,Allowed=CharStore.AllowedBagPosition(row,item,slot)});
            }
        }
        entries.Add(new{Item=item,Start=range.Start,End=range.End,Directories=directories.Where(d=>Array.BinarySearch(d.Value,item)>=0).Select(d=>d.Key).ToArray(),Checks=checks});
    }
    File.WriteAllBytes(args[0],JsonSerializer.SerializeToUtf8Bytes(new{SourceCommit=pin,Schema=1,NowUnix=now,Directories=directories,Entries=entries}));
    if(categories)Console.WriteLine($"CSHARP_PROTECTION_ALL_CATEGORIES_PASS directories={directories.Count} items={ids.Length} category-only=true no-mysql=true");
    else Console.WriteLine($"{(collections?"CSHARP_PROTECTION_COLLECTION_CATALOG_PASS":avatars?"CSHARP_PROTECTION_AVATAR_CATALOG_PASS":kinds?"CSHARP_PROTECTION_KIND_CATALOG_PASS":gifts?"CSHARP_PROTECTION_GIFT_CATALOG_PASS":batch?"CSHARP_PROTECTION_CATALOG_BATCH_PASS":"CSHARP_PROTECTION_CATALOG_PASS")} directories={directories.Count} items={ids.Length} allowed-source=true no-mysql=true");
    foreach(var entry in directories)Console.WriteLine($"CSHARP_PROTECTION_CATALOG_DIRECTORY name={entry.Key} items={entry.Value.Length}");
}catch(Exception ex){Console.Error.WriteLine("CSHARP_PROTECTION_CATALOG_FAIL type="+ex.GetBaseException().GetType().Name);Environment.ExitCode=1;}
sealed record CompactCatalog(string SourceCommit,int Schema,SortedDictionary<string,long[]> Directories,CompactEntry[] Entries);
sealed record CompactEntry(long Item,int Start,int End,string[] Directories);
