// Fixed source-only ordinary grade-1 avatar decomposition metadata.
// No database, authenticated role, item grant, active activity or title
// reward. Detached source readers/planners prove the bounded original rules.
using FreshRoot;
using System.IO.Compression;
using System.Reflection;
using System.Security.Cryptography;
using System.Text.Json;
using System.Text.Json.Nodes;

const string Pin="68d38fbd5e2a26e6cbef6a500325a27299ddac1f";
const BindingFlags Static=BindingFlags.Static|BindingFlags.NonPublic;
const int Outer=490701272,Inner=490701269;
string phase="pin";
void Need(bool value){if(!value)throw new InvalidOperationException("Original ordinary grade-one disjoint observation");}
try{
    Need(args.Length is 1 or 2&&Environment.GetEnvironmentVariable("SOURCE_COMMIT")==Pin);
    string resources=args[0];
    phase="fixed-grade-one-materials";
    // Compare the original disjoint-only reader against the already pinned
    // C99 grade-one input ranges. A difference is real metadata, not grounds
    // to silently reuse the synthesis eligibility predicate.
    string encoded=string.Concat(Enumerable.Range(1,5).Select(i=>File.ReadAllText(Path.Combine(resources,$"avatar-c99-static-{i}.b64"))));
    using var zipped=new GZipStream(new MemoryStream(Convert.FromBase64String(encoded)),CompressionMode.Decompress);
    using var bytes=new MemoryStream();zipped.CopyTo(bytes);
    byte[] raw=bytes.ToArray();
    Need(raw.Length==500139&&Convert.ToHexString(SHA256.HashData(raw)).ToLowerInvariant()=="fda2389f7d0704a538208db7c6756fd625e4ed6cfda7c12ba1f042a2d4b79d32");
    using var data=JsonDocument.Parse(raw);
    var known=new Dictionary<long,(int Part,int Jobs)>();
    foreach(var r in data.RootElement.GetProperty("MaterialRanges").EnumerateArray()){
        int mask=r[3].GetInt32();if(mask==0)continue;
        for(long item=r[0].GetInt64();item<=r[1].GetInt64();item++)
            Need(known.TryAdd(item,(r[2].GetInt32(),mask)));
    }
    Need(known.Count==5654);
    var field=typeof(GiftCatalog).GetField("Kinds",Static)!.GetValue(null)!;
    var kinds=(Dictionary<long,string>)field.GetType().GetProperty("Value")!.GetValue(field)!;
    var owners=Enumerable.Range(0,16).Select(job=>new CharRow(1,"synthetic-disjoint-metadata",0,"DisjointMetadata",1,job,"{}")).ToArray();
    var original=new Dictionary<long,(int Part,int Jobs)>();
    foreach(long item in kinds.Keys){
        int part=GiftCatalog.AvatarSlot(item);
        if(part is <0 or >7||item<=0||item>=uint.MaxValue||MayRewardsCN.PandaOutfit(item)||
            ModCatalog.Data.Avatars.ContainsKey(item))continue;
        int mask=0;
        for(int job=0;job<owners.Length;job++)
            if(AvatarServices.DisjointGrade(owners[job],item,0)==1)mask|=1<<job;
        if(mask!=0)Need(original.TryAdd(item,(part,mask)));
    }
    Need(original.TryGetValue(39000,out var sample)&&sample.Part==0&&(sample.Jobs&1)!=0&&
        AvatarServices.DisjointGrade(owners[0],39000,0)==1&&AvatarOptionRules.CanWear(owners[0],39000,0));
    int outside=original.Keys.Count(id=>!known.ContainsKey(id));
    int absent=known.Keys.Count(id=>!original.ContainsKey(id));
    int different=original.Count(pair=>known.TryGetValue(pair.Key,out var old)&&old!=pair.Value);
    Need(original.Count==5654&&outside==0&&absent==0&&different==0);

    phase="fixed-grade-one-pool";
    // Inspect the actual source's loaded immutable recipe object, not an
    // approximate rarity formula or the old Rust socket-insertion whitelist.
    var lazy=typeof(EmblemRecipesCN).GetField("Source",Static)!.GetValue(null)!;
    var rules=JsonSerializer.SerializeToElement(lazy.GetType().GetProperty("Value")!.GetValue(lazy)!);
    var group=rules.GetProperty("Weighted").GetProperty(Outer.ToString());
    var picks=group.GetProperty("Picks").EnumerateArray().ToArray();
    Need(group.GetProperty("Draws").GetInt32()==4&&picks.Length==1&&
        picks[0].GetProperty("Booster").GetInt32()==Inner&&picks[0].GetProperty("Weight").GetInt32()==100);
    var pool=rules.GetProperty("Pools").GetProperty(Inner.ToString()).EnumerateArray().Select(v=>v.GetUInt32()).ToArray();
    var extra=rules.GetProperty("Extra");
    Need(pool.Length==40&&pool.Distinct().Count()==40&&!extra.TryGetProperty(Outer.ToString(),out _)&&!extra.TryGetProperty(Inner.ToString(),out _));
    using var native=JsonDocument.Parse(File.ReadAllBytes(Path.Combine(resources,"emblem-ordinary.json")));
    var oldInsertion=native.RootElement.GetProperty("Emblems");
    var stack=typeof(CharStore).GetMethod("StackCapacity",Static,null,[typeof(long)],null)!;
    int insertionMissing=0,categoryOrdinary=0,names=0;
    var metadata=new List<object>();
    foreach(uint item in pool){
        Need(item!=EmblemRecipesCN.Fragments&&rules.GetProperty("Grades").GetProperty(item.ToString()).GetInt32()==2&&
            MedalDaphne.Data.Value.Emblems.TryGetValue(item,out var colors)&&colors.Length>0&&
            FestivalSupplies.EventOf(item)==0&&!ModCatalog.Data.Gifts.ContainsKey(item)&&
            !ModCatalog.Data.Binding.ContainsKey(item)&&CharStore.VoucherDays(item)==0&&
            !CharStore.SeparateCopies(item)&&!CharStore.IsKnownEquipment(item)&&
            AccountCargoPolicy.Binding(item)=="[trade delete]");
        var category=CharStore.CategoryRange(item);
        long capacity=(long)stack.Invoke(null,[(long)item])!;
        Need(capacity>=4);
        if(category==(289,344))categoryOrdinary++;
        if(!oldInsertion.TryGetProperty(item.ToString(),out _))insertionMissing++;
        string name=EmblemRecipesCN.Name(item);
        Need(!string.IsNullOrWhiteSpace(name));
        if(name!=$"徽章 {item}")names++;
        metadata.Add(new{Item=item,Grade=2,DrawWeight=100,CategoryStart=category.Start,
            CategoryEnd=category.End,Capacity=capacity,Colors=MedalDaphne.Data.Value.Emblems[item],Name=name});
    }
    // Source source-proof output is only a hash and counts; no RNG result
    // IDs are emitted, and no production item or state is created.
    byte[] catalogue=JsonSerializer.SerializeToUtf8Bytes(metadata);
    string digest=Convert.ToHexString(SHA256.HashData(catalogue)).ToLowerInvariant();
    Need(digest=="2a2e414932d6f88507c980874c7b7b694ae48f38704f866afbaafa8295305aa1");
    phase="one-detached-source-roll";
    var gains=new Dictionary<uint,int>();
    Need(EmblemRecipesCN.Disjoint(0,1,0,gains)&&gains.Count is >=1 and <=4&&
        gains.Values.Sum()==4&&gains.All(p=>pool.Contains(p.Key)&&p.Value>0));

    phase="actual-placement";
    var role=owners[0];
    long resultItem=pool[0],otherItem=pool[1];
    var bag=new List<(int Slot,long ItemId,long Count)>();
    Need(CharStore.PlaceInBag(role,bag,resultItem,4,out var placed,emblem:true)&&placed==(289,4L,true)&&
        bag.SequenceEqual(new[]{(289,resultItem,4L)}));
    bag=[(289,resultItem,2)];
    Need(CharStore.PlaceInBag(role,bag,resultItem,4,out placed,emblem:true)&&placed==(289,6L,false)&&
        bag.SequenceEqual(new[]{(289,resultItem,6L)}));
    var locked=role with{StateJson="{\"inventory_locks\":{\"289\":true}}"};
    bag=[(289,resultItem,2)];
    Need(CharStore.PlaceInBag(locked,bag,resultItem,4,out placed,emblem:true)&&placed==(290,4L,true)&&
        bag.SequenceEqual(new[]{(289,resultItem,2L),(290,resultItem,4L)}));
    bag=Enumerable.Range(289,56).Select(slot=>(slot,otherItem,1L)).ToList();
    var unchanged=bag.ToArray();
    Need(!CharStore.PlaceInBag(role,bag,resultItem,4,out _,emblem:true)&&bag.SequenceEqual(unchanged));

    phase="original-detached-gain-records";
    // Exercise the actual original domain result record and original detached
    // placement with every partition of four equal source draws. These are
    // unit observations, not selected or forced random outcomes or receipts.
    // The private host publisher is not callable here and is not claimed.
    int gainPartitions=0;
    int gainRows=0;
    foreach(int[] partition in new int[][]{[4],[3,1],[2,2],[2,1,1],[1,1,1,1]})
    {
        Need(partition.Sum()==4);
        var localBag=new List<(int Slot,long ItemId,long Count)>();
        var rows=new List<CharStore.EmblemGain>();
        for(int i=0;i<partition.Length;i++)
        {
            uint item=pool[i];
            int quantity=partition[i];
            Need(item!=EmblemRecipesCN.Fragments);
            Need(CharStore.PlaceInBag(role,localBag,item,quantity,out var place,emblem:true));
            Need(place==(289+i,(long)quantity,true));
            rows.Add(new CharStore.EmblemGain(place.Slot,item,quantity));
        }
        Need(rows.Count==partition.Length&&rows.Sum(row=>row.Count)==4&&
            rows.Select(row=>row.Item).SequenceEqual(pool.Take(partition.Length))&&
            rows.Select(row=>row.Count).SequenceEqual(partition)&&
            rows.Select(row=>row.Slot).SequenceEqual(Enumerable.Range(289,partition.Length))&&
            rows.All(row=>!string.IsNullOrWhiteSpace(EmblemRecipesCN.Name(row.Item)))&&
            localBag.SequenceEqual(rows.Select(row=>(row.Slot,(long)row.Item,(long)row.Count))));
        gainPartitions++;
        gainRows+=rows.Count;
    }

    phase="original-detached-receipt-writer";
    // Prove actual original WriteReceivedItems only on detached source
    // observations. No live role/store, random draw, receipt grant, or
    // selected-avatar removal occurs in this test.
    int receiptRows=0;
    int receiptRejected=0;
    foreach(uint item in pool)
    {
        Need(RepairCatalog.MaxDurability((int)item)==0&&
            CharStore.VoucherDays(item)==0&&!CharStore.SeparateCopies(item));
        for(int scenario=0;scenario<3;scenario++)
        {
            var before=new JsonObject{
                ["inventory"]=new JsonArray(new JsonArray(65,8474,2)),
                ["avatar_inventory"]=new JsonArray(new JsonArray(0,39000,3,0L,1L,0)),
                ["title_actions"]=new JsonObject{["6532"]=1},
                ["unit_marker"]=true
            };
            if(scenario!=0)before["inventory"]!.AsArray().Add(new JsonArray(289,item,2));
            if(scenario==2)before["inventory_locks"]=new JsonObject{["289"]=true};
            string prior=before.ToJsonString();
            var detached=role with{StateJson=prior};
            var observed=CharStore.GetInventory(detached);
            Need(observed.Count==(scenario==0?1:2)&&observed[0]==(65,8474L,2L));
            var old=observed.ToArray();
            var receiptBag=observed.ToList();
            Need(CharStore.PlaceInBag(detached,receiptBag,item,4,out var result,emblem:true));
            Need(result==(scenario switch {
                0=>(289,4L,true),
                1=>(289,6L,false),
                _=>(290,4L,true)
            }));
            var expected=before.DeepClone().AsObject();
            expected["inventory"]=new JsonArray(receiptBag.OrderBy(row=>row.Slot)
                .Select(row=>(JsonNode?)new JsonArray(row.Slot,row.ItemId,row.Count)).ToArray());
            string? output=CharStore.WriteReceivedItems(detached,prior,receiptBag);
            Need(output!=null&&JsonNode.DeepEquals(expected,JsonNode.Parse(output))&&
                detached.StateJson==prior&&CharStore.GetInventory(detached).SequenceEqual(old));
            Need(CharStore.GetInventory(detached with{StateJson=output!}).OrderBy(row=>row.Slot)
                .SequenceEqual(receiptBag.OrderBy(row=>row.Slot)));
            // The private publisher is not invoked here. Observe only its
            // actual original old/new inventory and craft-state readers.
            var received=detached with{StateJson=output!};
            var oldCraft=CharStore.GetCraftState(detached);
            var newCraft=CharStore.GetCraftState(received);
            var receivedRows=CharStore.GetInventory(received);
            Need(oldCraft.Count==0&&newCraft.Count==0);
            var changed=old.Select(entry=>entry.Slot).Union(receivedRows.Select(entry=>entry.Slot))
                .OrderBy(slot=>slot).Where(slot=>
                    old.SingleOrDefault(entry=>entry.Slot==slot)!=receivedRows.SingleOrDefault(entry=>entry.Slot==slot)||
                    oldCraft.GetValueOrDefault(slot)!=newCraft.GetValueOrDefault(slot)).ToArray();
            Need(changed.SequenceEqual(new[]{result.Slot}));
            receiptRows++;
            if(scenario==0)
            {
                var duplicate=receiptBag.Append(receiptBag.Last()).ToList();
                Need(CharStore.WriteReceivedItems(detached,prior,duplicate)==null&&detached.StateJson==prior);
                receiptRejected++;
            }
        }
    }

    phase="title-pass-boundary";
    for(byte level=1;level<10;level++){
        var low=role with{Level=level};
        var state=JsonNode.Parse("{\"unit_marker\":true}")!.AsObject();
        string before=state.ToJsonString();
        Need(!TitleBook.Advance(low,state,6584)&&state.ToJsonString()==before);
        var existing=JsonNode.Parse("{\"title_actions\":{\"6584\":3}}")!.AsObject();
        before=existing.ToJsonString();
        Need(!TitleBook.Advance(low,existing,6584)&&existing.ToJsonString()==before);
    }
    int titleExistingShapes=0;
    foreach(byte level in Enumerable.Range(1,9).Select(value=>(byte)value))
    {
        var low=role with{Level=level};
        foreach(int progress in new[]{0,1,9,10})
        {
            var existing=new JsonObject{
                ["title_actions"]=new JsonObject{["6584"]=progress,["6532"]=1},
                ["unit_marker"]=true
            };
            string prior=existing.ToJsonString();
            Need(!TitleBook.Advance(low,existing,6584)&&existing.ToJsonString()==prior);
            titleExistingShapes++;
        }
    }
    // The original boundary is real and must not be silently omitted by a
    // future wider handler. No actual title state or reward is created here.
    var levelTen=role with{Level=10};
    var title=new JsonObject();
    Need(TitleBook.Advance(levelTen,title,6584)&&title["title_actions"]!["6584"]!.GetValue<int>()==1);
    var cap=JsonNode.Parse("{\"title_actions\":{\"6584\":10}}")!.AsObject();
    Need(!TitleBook.Advance(levelTen,cap,6584));
    var closedDir=Path.Combine(Path.GetTempPath(),"cn100-disjoint-read-"+Guid.NewGuid().ToString("N"));
    Need(!Directory.Exists(closedDir));
    var activity=new ActivityControl(closedDir);
    Need(!activity.Read().MasterEnabled&&!activity.Enabled(2520)&&!Directory.Exists(closedDir));

    // Optional static source catalogue. The actual detached RNG observation is
    // never written: this file contains only immutable original pool metadata.
    if(args.Length==2){
        phase="static-catalogue";
        using var output=File.Open(args[1],FileMode.CreateNew,FileAccess.Write);
        output.Write(catalogue);
    }
    Console.WriteLine($"CSHARP_AVATAR_DISJOINT_GRADE_ONE_PURE_PASS heldTemplates={original.Count} c99Outside={outside} c99Absent={absent} c99Diff={different} draws=4 pool=40 grade2=40 fragments=0 oldInsertionMissing={insertionMissing} nativeCategory289={categoryOrdinary} names={names} placements=4 titleNoop=9 titleBoundary=1 passClosed=1 detachedRoll=1 gainPartitions={gainPartitions} gainRows={gainRows} titleExistingShapes={titleExistingShapes} receiptRows={receiptRows} receiptRejected={receiptRejected} changedSlotReads={receiptRows} digest={digest}");
}catch{
    Console.WriteLine("CSHARP_AVATAR_DISJOINT_GRADE_ONE_FAIL phase="+phase);
    throw;
}
