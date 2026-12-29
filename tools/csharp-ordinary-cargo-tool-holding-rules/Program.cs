// Fixed-source pure classification/placement and original drag predicates
// for the two ordinary existing standalone cargo tools. Detached records only;
// no use, purchase, grant, activity, shared cargo, session, or persistence.
using System.Reflection;
using System.Text.Json.Nodes;
using FreshRoot;

const string Pin="68d38fbd5e2a26e6cbef6a500325a27299ddac1f";
const BindingFlags Private=BindingFlags.Static|BindingFlags.NonPublic;
string phase="source-pin";
void Need(bool ok){if(!ok)throw new InvalidDataException();}
T Read<T>(Type type,string name,long item)=>(T)type.GetMethod(name,Private)!.Invoke(null,[item])!;
// Separate detached compaction observation: one previously validated
// ordinary material and the two existing ordinary standalone tools.
// Legacy slot evidence is tested only to observe fallback, never written.
if(args.Length==1&&args[0]=="--material-coalesce-boundary-only"){
  try{
    Need(Environment.GetEnvironmentVariable("SOURCE_COMMIT")==Pin);
    const long material=3027,gold=68,silver=110;
    phase="known-material-metadata";
    Need(CharStore.CategoryRange(material)==(121,176)&&!CharStore.SeparateCopies(material)&&
        Read<long>(typeof(CharStore),"StackCapacity",material)==int.MaxValue&&
        Read<bool>(typeof(CharStore),"PlainSortMaterial",material)&&
        AccountCargoPolicy.Binding(material)=="[free]"&&CharStore.VoucherDays(material)==0);
    foreach(long item in new long[]{gold,silver}){
        Need(CharStore.CategoryRange(item)==(65,120)&&!CharStore.SeparateCopies(item)&&
            Read<long>(typeof(CharStore),"StackCapacity",item)==int.MaxValue&&
            !Read<bool>(typeof(CharStore),"PlainSortMaterial",item)&&
            AccountCargoPolicy.Binding(item)=="[trade]"&&CharStore.VoucherDays(item)==0);
    }
    var compact=typeof(CharStore).GetMethod("CoalescePlainSortRows",Private)!;
    var safe=typeof(CharStore).GetMethod("SafeCompactedSortMapping",Private)!;
    var attributes=typeof(CharStore).GetMethod("MoveSortedAttributes",Private)!;
    var locked=typeof(CharStore).GetMethod("LockedForCraft",Private)!;
    bool Locked(JsonObject state,int slot)=>(bool)locked.Invoke(null,[state,131072+slot])!;
    int compactCases=0,fallbackCases=0,sourceRows=0;
    foreach(string kind in new[]{"merge","cap","fallback"}){
        phase="known-material-"+kind;
        long first=kind=="cap"?int.MaxValue-1L:2L;
        var raw=JsonNode.Parse(CharStore.NewState(0))!.AsObject();
        raw["inventory"]=new JsonArray(new JsonArray(65,1107,1));
        raw["personal_cargo_items"]=new JsonArray(new JsonArray(7,gold,1),new JsonArray(6,gold,2),
            new JsonArray(5,silver,4),new JsonArray(4,material,1),new JsonArray(3,material,4),
            new JsonArray(2,material,3),new JsonArray(1,material,first));
        raw["inventory_locks"]=new JsonObject{["131075"]=true};
        if(kind=="fallback")
            raw["durability"]=new JsonObject{["131076"]=0};
        var row=new CharRow(1,"",0,"",1,0,raw.ToJsonString());
        string prior=row.StateJson;
        raw=JsonNode.Parse(row.StateJson)!.AsObject();
        int capacity=CharStore.GetCargoCapacity(row);
        Need(capacity==8&&Enumerable.Range(0,capacity).Where(slot=>Locked(raw,slot)).SequenceEqual(new[]{3}));
        var ordered=CharStore.GetPersonalCargo(row).OrderBy(r=>r.ItemId).ThenBy(r=>r.Slot).ToList();
        Need(ordered.SequenceEqual(new[]{(6,gold,2L),(7,gold,1L),(5,silver,4L),(1,material,first),(2,material,3L),(3,material,4L),(4,material,1L)}));
        Dictionary<int,int> Map(List<(int Slot,long ItemId,long Count)> rows){
            var available=new Queue<int>(Enumerable.Range(0,capacity).Where(slot=>!Locked(raw,slot)));
            return rows.ToDictionary(r=>131072+r.Slot,r=>Locked(raw,r.Slot)?131072+r.Slot:131072+available.Dequeue());
        }
        var oldMap=Map(ordered);
        Need(oldMap.Count==7&&oldMap[131078]==131072&&oldMap[131079]==131073&&oldMap[131077]==131074&&
            oldMap[131073]==131076&&oldMap[131074]==131077&&oldMap[131075]==131075&&oldMap[131076]==131078);
        object?[] argsForCompact=[row,raw,ordered,true,0,capacity-1,false];
        var coalesced=(List<(int Slot,long ItemId,long Count)>)compact.Invoke(null,argsForCompact)!;
        Need(argsForCompact[6] is true&&!ReferenceEquals(ordered,coalesced));
        var expected=kind=="cap"?new[]{(6,gold,2L),(7,gold,1L),(5,silver,4L),(1,material,(long)int.MaxValue),(2,material,2L),(3,material,4L),(4,material,1L)}:
            new[]{(6,gold,2L),(7,gold,1L),(5,silver,4L),(1,material,5L),(3,material,4L),(4,material,1L)};
        Need(coalesced.SequenceEqual(expected)&&
            coalesced.GroupBy(r=>r.ItemId).Select(g=>(g.Key,Count:g.Sum(r=>r.Count))).OrderBy(x=>x.Key)
                    .SequenceEqual(ordered.GroupBy(r=>r.ItemId).Select(g=>(g.Key,Count:g.Sum(r=>r.Count))).OrderBy(x=>x.Key)));
        var newMap=Map(coalesced);
        Need(newMap[131075]==131075&&newMap[131076]==(kind=="cap"?131078:131077));
        bool accepted=(bool)safe.Invoke(null,[raw,ordered,coalesced,oldMap,newMap,131072])!;
        Need(accepted==(kind!="fallback"));
        if(!accepted){
            // Original source selects its unmerged original rows/map here.
            // Do not apply any mapping or interpret the opaque legacy key.
            Need(kind=="fallback"&&oldMap[131076]!=newMap[131076]&&
                raw["durability"]!["131076"]!.GetValue<int>()==0&&raw.ToJsonString()==prior);
            fallbackCases++;
        }else{
            var candidate=JsonNode.Parse(prior)!.AsObject();
            candidate["personal_cargo_items"]=new JsonArray(coalesced.Select(r=>(JsonNode)new JsonArray(newMap[131072+r.Slot]-131072,r.ItemId,r.Count)).ToArray());
            Need((bool)attributes.Invoke(null,[row,candidate,newMap])!);
            var after=row with{StateJson=candidate.ToJsonString()};
            var actual=CharStore.GetPersonalCargo(after).OrderBy(r=>r.Slot).ToArray();
            Need(actual.SequenceEqual(kind=="cap"?new[]{(0,gold,2L),(1,gold,1L),(2,silver,4L),(3,material,4L),(4,material,(long)int.MaxValue),(5,material,2L),(6,material,1L)}:
                new[]{(0,gold,2L),(1,gold,1L),(2,silver,4L),(3,material,4L),(4,material,5L),(5,material,1L)}));
            Need(CharStore.GetInventory(after).SequenceEqual(CharStore.GetInventory(row))&&
                CharStore.GetCargoCapacity(after)==capacity&&Locked(candidate,3));
            var beforeRest=JsonNode.Parse(prior)!.AsObject();var afterRest=JsonNode.Parse(after.StateJson)!.AsObject();
            beforeRest.Remove("personal_cargo_items");afterRest.Remove("personal_cargo_items");
            Need(JsonNode.DeepEquals(beforeRest,afterRest));
            // Re-read the saved order as the source does. The first
            // stable pass can put two unmerged material stacks adjacent
            // on the same side of the original locked slot.
            var secondRaw=JsonNode.Parse(after.StateJson)!.AsObject();
            var secondOrdered=CharStore.GetPersonalCargo(after).OrderBy(r=>r.ItemId).ThenBy(r=>r.Slot).ToList();
            var secondOldMap=Map(secondOrdered);
            object?[] secondArgs=[after,secondRaw,secondOrdered,true,0,capacity-1,false];
            var secondCompact=(List<(int Slot,long ItemId,long Count)>)compact.Invoke(null,secondArgs)!;
            Need(secondArgs[6] is true);
            var secondMap=Map(secondCompact);
            Need((bool)safe.Invoke(null,[secondRaw,secondOrdered,secondCompact,secondOldMap,secondMap,131072])!);
            secondRaw["personal_cargo_items"]=new JsonArray(secondCompact.Select(r=>(JsonNode)new JsonArray(secondMap[131072+r.Slot]-131072,r.ItemId,r.Count)).ToArray());
            Need((bool)attributes.Invoke(null,[after,secondRaw,secondMap])!);
            var second=after with{StateJson=secondRaw.ToJsonString()};
            Need(CharStore.GetPersonalCargo(second).OrderBy(r=>r.Slot).SequenceEqual(kind=="cap"?
                new[]{(0,gold,2L),(1,gold,1L),(2,silver,4L),(3,material,4L),(4,material,(long)int.MaxValue),(5,material,3L)}:
                new[]{(0,gold,2L),(1,gold,1L),(2,silver,4L),(3,material,4L),(4,material,6L)}));
            var thirdRaw=JsonNode.Parse(second.StateJson)!.AsObject();
            var thirdOrdered=CharStore.GetPersonalCargo(second).OrderBy(r=>r.ItemId).ThenBy(r=>r.Slot).ToList();
            object?[] thirdArgs=[second,thirdRaw,thirdOrdered,true,0,capacity-1,false];
            var third=(List<(int Slot,long ItemId,long Count)>)compact.Invoke(null,thirdArgs)!;
            Need(thirdArgs[6] is false&&third.SequenceEqual(thirdOrdered)&&Map(third).All(x=>x.Key==x.Value));
            var secondRest=JsonNode.Parse(second.StateJson)!.AsObject();secondRest.Remove("personal_cargo_items");
            Need(JsonNode.DeepEquals(beforeRest,secondRest));
            compactCases++;
        }
        Need(row.StateJson==prior&&raw.ToJsonString()==prior);
        sourceRows+=ordered.Count;
    }
    Need(compactCases==2&&fallbackCases==1&&sourceRows==21);
    Console.WriteLine("CSHARP_ORDINARY_CARGO_MATERIAL_COALESCE_BOUNDARY_PASS templates=3 groups=3 source-rows=21 compaction=2 fallback=1 locked=3 second-compaction=2 repeat=2 cap=2147483647 writes=0");
    return 0;
  }catch{
    Console.WriteLine("CSHARP_ORDINARY_CARGO_MATERIAL_COALESCE_BOUNDARY_FAIL phase="+phase);
    return 1;
  }
}

// Additional exact, previously observed ordinary material families;
// detached source sort components only, with no persistent state.
if(args.Length==1&&args[0]=="--known-material-tool-matrix-only"){
  try{
    Need(Environment.GetEnvironmentVariable("SOURCE_COMMIT")==Pin);
    const long gold=68,silver=110;
    phase="known-material-matrix-metadata";
    long Cap(long item)=>item==2680313?1000L:int.MaxValue;
    long[] materials=[3027,3028,3030,3142,3151,3156,2680313,3227];
    foreach(long item in materials){
      Need(CharStore.CategoryRange(item)==(item==3227?(233,288):(121,176))&&
          !CharStore.SeparateCopies(item)&&CharStore.VoucherDays(item)==0&&
          Read<long>(typeof(CharStore),"StackCapacity",item)==Cap(item)&&
          Read<bool>(typeof(CharStore),"PlainSortMaterial",item)&&
          AccountCargoPolicy.Binding(item)=="[free]");
    }
    foreach(long item in new[]{gold,silver}){
      Need(CharStore.CategoryRange(item)==(65,120)&&!CharStore.SeparateCopies(item)&&
          CharStore.VoucherDays(item)==0&&Read<long>(typeof(CharStore),"StackCapacity",item)==int.MaxValue&&
          !Read<bool>(typeof(CharStore),"PlainSortMaterial",item)&&AccountCargoPolicy.Binding(item)=="[trade]");
    }
    var compact=typeof(CharStore).GetMethod("CoalescePlainSortRows",Private)!;
    var safe=typeof(CharStore).GetMethod("SafeCompactedSortMapping",Private)!;
    var attributes=typeof(CharStore).GetMethod("MoveSortedAttributes",Private)!;
    var locked=typeof(CharStore).GetMethod("LockedForCraft",Private)!;
    bool Locked(JsonObject state,int slot)=>(bool)locked.Invoke(null,[state,131072+slot])!;
    int groups=0,fallback=0,repeat=0,sourceRows=0;
    var seen=new HashSet<long>();
    foreach(string kind in new[]{"a","b","fallback"}){
      phase="known-material-matrix-"+kind;
      bool a=kind!="b";
      int lockSlot=a?6:3;
      (int Slot,long ItemId,long Count)[] initial=a?
        [(7,gold,1),(6,silver,4),(5,3028,2),(0,3028,3),(4,3030,4),(3,3142,1),(1,3151,int.MaxValue-1L),(2,3151,3)]:
        [(7,gold,1),(6,silver,4),(5,3156,1),(4,2680313,10),(0,2680313,995),(2,3227,4),(1,3227,6),(3,3027,6)];
      var root=JsonNode.Parse(CharStore.NewState(0))!.AsObject();
      root["inventory"]=new JsonArray(new JsonArray(65,1107,1));
      root["personal_cargo_items"]=new JsonArray(initial.Select(r=>(JsonNode)new JsonArray(r.Slot,r.ItemId,r.Count)).ToArray());
      root["inventory_locks"]=new JsonObject{[(131072+lockSlot).ToString()]=true};
      if(kind=="fallback")root["durability"]=new JsonObject{["131076"]=0};
      var row=new CharRow(1,"",0,"",1,0,root.ToJsonString());
      string original=row.StateJson;
      root=JsonNode.Parse(original)!.AsObject();
      int capacity=CharStore.GetCargoCapacity(row);
      Need(capacity==8&&Enumerable.Range(0,capacity).Where(slot=>Locked(root,slot)).SequenceEqual(new[]{lockSlot})&&
          CharStore.GetPersonalCargo(row).OrderBy(r=>r.Slot).SequenceEqual(initial.OrderBy(r=>r.Slot)));
      var ordered=CharStore.GetPersonalCargo(row).OrderBy(r=>r.ItemId).ThenBy(r=>r.Slot).ToList();
      Dictionary<int,int> Map(List<(int Slot,long ItemId,long Count)> rows){
        var available=new Queue<int>(Enumerable.Range(0,capacity).Where(slot=>!Locked(root,slot)));
        return rows.ToDictionary(r=>131072+r.Slot,r=>Locked(root,r.Slot)?131072+r.Slot:131072+available.Dequeue());
      }
      var oldMap=Map(ordered);
      object?[] argsForCompact=[row,root,ordered,true,0,capacity-1,false];
      var coalesced=(List<(int Slot,long ItemId,long Count)>)compact.Invoke(null,argsForCompact)!;
      Need(argsForCompact[6] is true);
      (int Slot,long ItemId,long Count)[] compactExpected=a?
        [(7,gold,1),(6,silver,4),(0,3028,5),(4,3030,4),(3,3142,1),(1,3151,int.MaxValue),(2,3151,2)]:
        [(7,gold,1),(6,silver,4),(3,3027,6),(5,3156,1),(1,3227,10),(0,2680313,1000),(4,2680313,5)];
      Need(coalesced.SequenceEqual(compactExpected)&&
          coalesced.GroupBy(r=>r.ItemId).Select(g=>(g.Key,Count:g.Sum(r=>r.Count))).OrderBy(x=>x.Key)
          .SequenceEqual(ordered.GroupBy(r=>r.ItemId).Select(g=>(g.Key,Count:g.Sum(r=>r.Count))).OrderBy(x=>x.Key)));
      var newMap=Map(coalesced);
      Need(newMap[131072+lockSlot]==131072+lockSlot);
      bool accepted=(bool)safe.Invoke(null,[root,ordered,coalesced,oldMap,newMap,131072])!;
      Need(accepted==(kind!="fallback"));
      if(!accepted){
        Need(kind=="fallback"&&oldMap[131076]==131075&&newMap[131076]==131074&&
            root["durability"]!["131076"]!.GetValue<int>()==0&&root.ToJsonString()==original);
        fallback++;
      }else{
        (int Slot,long ItemId,long Count)[] expected=a?
          [(0,gold,1),(6,silver,4),(1,3028,5),(2,3030,4),(3,3142,1),(4,3151,int.MaxValue),(5,3151,2)]:
          [(0,gold,1),(1,silver,4),(3,3027,6),(2,3156,1),(4,3227,10),(5,2680313,1000),(6,2680313,5)];
        var candidate=JsonNode.Parse(original)!.AsObject();
        var mapped=coalesced.Select(r=>(newMap[131072+r.Slot]-131072,r.ItemId,r.Count)).ToArray();
        Need(mapped.SequenceEqual(expected));
        candidate["personal_cargo_items"]=new JsonArray(mapped.Select(r=>(JsonNode)new JsonArray(r.Item1,r.ItemId,r.Count)).ToArray());
        Need((bool)attributes.Invoke(null,[row,candidate,newMap])!);
        var after=row with{StateJson=candidate.ToJsonString()};
        Need(CharStore.GetPersonalCargo(after).OrderBy(r=>r.Slot).SequenceEqual(expected.OrderBy(r=>r.Slot))&&
            CharStore.GetInventory(after).SequenceEqual(CharStore.GetInventory(row))&&
            CharStore.GetCargoCapacity(after)==capacity&&Locked(candidate,lockSlot));
        var beforeRest=JsonNode.Parse(original)!.AsObject();var afterRest=JsonNode.Parse(after.StateJson)!.AsObject();
        beforeRest.Remove("personal_cargo_items");afterRest.Remove("personal_cargo_items");
        Need(JsonNode.DeepEquals(beforeRest,afterRest));
        var nextRoot=JsonNode.Parse(after.StateJson)!.AsObject();
        var nextOrdered=CharStore.GetPersonalCargo(after).OrderBy(r=>r.ItemId).ThenBy(r=>r.Slot).ToList();
        object?[] nextArgs=[after,nextRoot,nextOrdered,true,0,capacity-1,false];
        var next=(List<(int Slot,long ItemId,long Count)>)compact.Invoke(null,nextArgs)!;
        Need(nextArgs[6] is false&&next.SequenceEqual(nextOrdered)&&Map(next).All(x=>x.Key==x.Value));
        foreach(var r in initial)seen.Add(r.ItemId);
        groups++;repeat++;sourceRows+=initial.Length;
      }
      Need(row.StateJson==original&&root.ToJsonString()==original);
    }
    Need(groups==2&&fallback==1&&repeat==2&&sourceRows==16&&
         seen.SetEquals(materials.Concat(new[]{gold,silver})));
    Console.WriteLine("CSHARP_ORDINARY_CARGO_KNOWN_MATERIAL_TOOL_MATRIX_PASS materials=8 tools=2 groups=2 rows=16 compaction=2 finite-cap=1000 int-cap=2147483647 locked=2 repeat=2 fallback=1 writes=0");
    return 0;
  }catch{
    Console.WriteLine("CSHARP_ORDINARY_CARGO_KNOWN_MATERIAL_TOOL_MATRIX_FAIL phase="+phase);
    return 1;
  }
}

// Additional exact, previously observed ordinary material and individual title families;
// detached source sort components only, with no persistent state.
if(args.Length==1&&args[0]=="--known-material-title-matrix-only"){
  try{
    Need(Environment.GetEnvironmentVariable("SOURCE_COMMIT")==Pin);
    const long title=400330062;
    phase="known-material-title-matrix-metadata";
    long Cap(long item)=>item==2680313?1000L:int.MaxValue;
    long[] materials=[3027,3028,3030,3142,3151,3156,2680313,3227];
    foreach(long item in materials){
      Need(CharStore.CategoryRange(item)==(item==3227?(233,288):(121,176))&&
          !CharStore.SeparateCopies(item)&&CharStore.VoucherDays(item)==0&&
          Read<long>(typeof(CharStore),"StackCapacity",item)==Cap(item)&&
          Read<bool>(typeof(CharStore),"PlainSortMaterial",item)&&
          AccountCargoPolicy.Binding(item)=="[free]");
    }
    Need(CharStore.CategoryRange(title)==(9,64)&&CharStore.SeparateCopies(title)&&
        CharStore.VoucherDays(title)==0&&EquipmentMetadata.WornSlot(title)==17&&
        EquipmentMetadata.Rarity(title)==2&&EquipmentMetadata.Level(title)==1&&
        RepairCatalog.MaxDurability((int)title)==0&&
        !Read<bool>(typeof(CharStore),"PlainSortMaterial",title)&&AccountCargoPolicy.Binding(title)=="[trade]");
    var compact=typeof(CharStore).GetMethod("CoalescePlainSortRows",Private)!;
    var safe=typeof(CharStore).GetMethod("SafeCompactedSortMapping",Private)!;
    var attributes=typeof(CharStore).GetMethod("MoveSortedAttributes",Private)!;
    var locked=typeof(CharStore).GetMethod("LockedForCraft",Private)!;
    bool Locked(JsonObject state,int slot)=>(bool)locked.Invoke(null,[state,131072+slot])!;
    int groups=0,fallback=0,repeat=0,sourceRows=0;
    var seen=new HashSet<long>();
    foreach(string kind in new[]{"a","b","fallback"}){
      phase="known-material-title-matrix-"+kind;
      bool a=kind!="b";
      int lockSlot=a?6:3;
      (int Slot,long ItemId,long Count)[] initial=a?
        [(7,title,1),(6,title,1),(5,3028,2),(0,3028,3),(4,3030,4),(3,3142,1),(1,3151,int.MaxValue-1L),(2,3151,3)]:
        [(7,title,1),(6,title,1),(5,3156,1),(4,2680313,10),(0,2680313,995),(2,3227,4),(1,3227,6),(3,3027,6)];
      var root=JsonNode.Parse(CharStore.NewState(0))!.AsObject();
      root["inventory"]=new JsonArray(new JsonArray(65,1107,1));
      root["personal_cargo_items"]=new JsonArray(initial.Select(r=>(JsonNode)new JsonArray(r.Slot,r.ItemId,r.Count)).ToArray());
      root["inventory_locks"]=new JsonObject{[(131072+lockSlot).ToString()]=true};
      if(kind=="fallback")root["durability"]=new JsonObject{["131076"]=0};
      var row=new CharRow(1,"",0,"",1,0,root.ToJsonString());
      string original=row.StateJson;
      root=JsonNode.Parse(original)!.AsObject();
      int capacity=CharStore.GetCargoCapacity(row);
      Need(capacity==8&&Enumerable.Range(0,capacity).Where(slot=>Locked(root,slot)).SequenceEqual(new[]{lockSlot})&&
          CharStore.GetPersonalCargo(row).OrderBy(r=>r.Slot).SequenceEqual(initial.OrderBy(r=>r.Slot)));
      var ordered=CharStore.GetPersonalCargo(row).OrderBy(r=>r.ItemId).ThenBy(r=>r.Slot).ToList();
      Dictionary<int,int> Map(List<(int Slot,long ItemId,long Count)> rows){
        var available=new Queue<int>(Enumerable.Range(0,capacity).Where(slot=>!Locked(root,slot)));
        return rows.ToDictionary(r=>131072+r.Slot,r=>Locked(root,r.Slot)?131072+r.Slot:131072+available.Dequeue());
      }
      var oldMap=Map(ordered);
      object?[] argsForCompact=[row,root,ordered,true,0,capacity-1,false];
      var coalesced=(List<(int Slot,long ItemId,long Count)>)compact.Invoke(null,argsForCompact)!;
      Need(argsForCompact[6] is true);
      (int Slot,long ItemId,long Count)[] compactExpected=a?
        [(0,3028,5),(4,3030,4),(3,3142,1),(1,3151,int.MaxValue),(2,3151,2),(6,title,1),(7,title,1)]:
        [(3,3027,6),(5,3156,1),(1,3227,10),(0,2680313,1000),(4,2680313,5),(6,title,1),(7,title,1)];
      Need(coalesced.SequenceEqual(compactExpected)&&
          coalesced.GroupBy(r=>r.ItemId).Select(g=>(g.Key,Count:g.Sum(r=>r.Count))).OrderBy(x=>x.Key)
          .SequenceEqual(ordered.GroupBy(r=>r.ItemId).Select(g=>(g.Key,Count:g.Sum(r=>r.Count))).OrderBy(x=>x.Key)));
      var newMap=Map(coalesced);
      Need(newMap[131072+lockSlot]==131072+lockSlot);
      bool accepted=(bool)safe.Invoke(null,[root,ordered,coalesced,oldMap,newMap,131072])!;
      Need(accepted==(kind!="fallback"));
      if(!accepted){
        Need(kind=="fallback"&&oldMap[131076]==131074&&newMap[131076]==131073&&
            root["durability"]!["131076"]!.GetValue<int>()==0&&root.ToJsonString()==original);
        fallback++;
      }else{
        (int Slot,long ItemId,long Count)[] expected=a?
          [(0,3028,5),(1,3030,4),(2,3142,1),(3,3151,int.MaxValue),(4,3151,2),(6,title,1),(5,title,1)]:
          [(3,3027,6),(0,3156,1),(1,3227,10),(2,2680313,1000),(4,2680313,5),(5,title,1),(6,title,1)];
        var candidate=JsonNode.Parse(original)!.AsObject();
        var mapped=coalesced.Select(r=>(newMap[131072+r.Slot]-131072,r.ItemId,r.Count)).ToArray();
        Need(mapped.SequenceEqual(expected)&&mapped.Count(r=>r.ItemId==title&&r.Count==1)==2);
        candidate["personal_cargo_items"]=new JsonArray(mapped.Select(r=>(JsonNode)new JsonArray(r.Item1,r.ItemId,r.Count)).ToArray());
        Need((bool)attributes.Invoke(null,[row,candidate,newMap])!);
        var after=row with{StateJson=candidate.ToJsonString()};
        Need(CharStore.GetPersonalCargo(after).OrderBy(r=>r.Slot).SequenceEqual(expected.OrderBy(r=>r.Slot))&&
            CharStore.GetInventory(after).SequenceEqual(CharStore.GetInventory(row))&&
            CharStore.GetCargoCapacity(after)==capacity&&Locked(candidate,lockSlot));
        var beforeRest=JsonNode.Parse(original)!.AsObject();var afterRest=JsonNode.Parse(after.StateJson)!.AsObject();
        beforeRest.Remove("personal_cargo_items");afterRest.Remove("personal_cargo_items");
        Need(JsonNode.DeepEquals(beforeRest,afterRest));
        var nextRoot=JsonNode.Parse(after.StateJson)!.AsObject();
        var nextOrdered=CharStore.GetPersonalCargo(after).OrderBy(r=>r.ItemId).ThenBy(r=>r.Slot).ToList();
        object?[] nextArgs=[after,nextRoot,nextOrdered,true,0,capacity-1,false];
        var next=(List<(int Slot,long ItemId,long Count)>)compact.Invoke(null,nextArgs)!;
        Need(nextArgs[6] is false&&next.SequenceEqual(nextOrdered)&&Map(next).All(x=>x.Key==x.Value));
        foreach(var r in initial)seen.Add(r.ItemId);
        groups++;repeat++;sourceRows+=initial.Length;
      }
      Need(row.StateJson==original&&root.ToJsonString()==original);
    }
    Need(groups==2&&fallback==1&&repeat==2&&sourceRows==16&&
         seen.SetEquals(materials.Append(title)));
    Console.WriteLine("CSHARP_ORDINARY_CARGO_KNOWN_MATERIAL_TITLE_MATRIX_PASS materials=8 titles=4 groups=2 rows=16 compaction=2 finite-cap=1000 int-cap=2147483647 locked=2 repeat=2 fallback=1 writes=0");
    return 0;
  }catch{
    Console.WriteLine("CSHARP_ORDINARY_CARGO_KNOWN_MATERIAL_TITLE_MATRIX_FAIL phase="+phase);
    return 1;
  }
}

// Entire already observed ordinary personal-cargo set, using two detached
// stage-zero layouts. This observes the original sort components only.
if(args.Length==1&&args[0]=="--all-known-mixed-sort-only"){
  try{
    Need(Environment.GetEnvironmentVariable("SOURCE_COMMIT")==Pin);
    const long title=400330062,gold=68,silver=110;
    long[] recoveries=[8,8474,1107,1113,2660671,1110,1111,1116,1117];
    long[] templates=[title,gold,silver,..recoveries];
    phase="all-known-mixed-metadata";
    Need(templates.Distinct().Count()==12&&CharStore.CategoryRange(title)==(9,64)&&
         CharStore.SeparateCopies(title)&&RepairCatalog.MaxDurability((int)title)==0&&
         AccountCargoPolicy.Binding(title)=="[trade]");
    foreach(long item in templates.Where(i=>i!=title)){
        Need(CharStore.CategoryRange(item)==(65,120)&&!CharStore.SeparateCopies(item)&&
             !CharStore.IsKnownEquipment(item)&&Read<long>(typeof(CharStore),"StackCapacity",item)==int.MaxValue);
    }
    foreach(long item in templates){
        Need(CharStore.VoucherDays(item)==0&&!CharStore.IsPlainMoveMaterial(item)&&
             !Read<bool>(typeof(CharStore),"PlainSortMaterial",item)&&
             !Read<bool>(typeof(CharStore),"SharedStone",item)&&item!=CharStore.SpiritStone&&
             !Read<bool>(typeof(CharStore),"RaidWeeklyItem",item)&&!CharStore.DailyShopItem(item)&&
             !CharStore.SpecialWeekly(item)&&!CharStore.MondayCashItem(item)&&!CharStore.MonthlyCashItem(item));
    }
    Need(AccountCargoPolicy.Binding(gold)=="[trade]"&&AccountCargoPolicy.Binding(silver)=="[trade]");
    foreach(long item in recoveries){
        bool alchemy=item is 1110 or 1111 or 1116 or 1117;
        var rule=alchemy?ExpertSupplies.Rule(item):RegularPotions.Items.GetValueOrDefault(item);
        Need(rule!=null&&!rule.Keep&&rule.Title==0&&rule.Second==0&&!RegularPotions.RequiresSeparateAction(item));
        if(alchemy)Need(AccountCargoPolicy.Binding(item)=="[free]");
        if(item is 8 or 2660671)Need(AccountCargoPolicy.Binding(item)=="[account]");
    }
    var compact=typeof(CharStore).GetMethod("CoalescePlainSortRows",Private)!;
    var attributes=typeof(CharStore).GetMethod("MoveSortedAttributes",Private)!;
    var locked=typeof(CharStore).GetMethod("LockedForCraft",Private)!;
    bool Locked(JsonObject state,int slot)=>(bool)locked.Invoke(null,[state,131072+slot])!;
    int groups=0,rows=0,maps=0,repeats=0;
    var seen=new HashSet<long>();
    void Check((int Slot,long Item,long Count)[] input,int[] anchors,
        (int Slot,long Item,long Count)[] expected,int[] destinationByOld){
        phase="all-known-mixed-layout";
        var raw=JsonNode.Parse(CharStore.NewState(0))!.AsObject();
        raw["inventory"]=new JsonArray(new JsonArray(65,1107,1));
        raw["personal_cargo_items"]=new JsonArray(input.Select(r=>(JsonNode)new JsonArray(r.Slot,r.Item,r.Count)).ToArray());
        raw["inventory_locks"]=new JsonObject();
        foreach(int slot in anchors)raw["inventory_locks"]![(131072+slot).ToString()]=true;
        var row=new CharRow(1,"",0,"",1,0,raw.ToJsonString());
        string original=row.StateJson;
        int capacity=CharStore.GetCargoCapacity(row);
        Need(capacity==8&&anchors.Length==2&&input.Length==8&&expected.Length==8&&destinationByOld.Length==8&&
            input.All(r=>templates.Contains(r.Item)&&r.Count>0&&r.Count<=int.MaxValue&&
                (r.Item!=title||r.Count==1)));
        Need(Enumerable.Range(0,capacity).Where(slot=>Locked(raw,slot)).SequenceEqual(anchors));
        var ordered=CharStore.GetPersonalCargo(row).OrderBy(r=>r.ItemId).ThenBy(r=>r.Slot).ToList();
        Need(ordered.SequenceEqual(input.OrderBy(r=>r.Item).ThenBy(r=>r.Slot)));
        foreach(var r in ordered)seen.Add(r.ItemId);
        object?[] compactArgs=[row,raw,ordered,true,0,capacity-1,false];
        var unmerged=(List<(int Slot,long ItemId,long Count)>)compact.Invoke(null,compactArgs)!;
        Need(compactArgs[6] is false&&ReferenceEquals(unmerged,ordered)&&unmerged.SequenceEqual(ordered));
        var available=new Queue<int>(Enumerable.Range(0,capacity).Where(slot=>!Locked(raw,slot)));
        var map=ordered.ToDictionary(r=>131072+r.Slot,r=>Locked(raw,r.Slot)?131072+r.Slot:131072+available.Dequeue());
        Need(map.Count==8&&map.All(kv=>kv.Value==131072+destinationByOld[kv.Key-131072])&&
            anchors.All(slot=>map[131072+slot]==131072+slot));
        phase="all-known-mixed-attributes";
        var candidate=JsonNode.Parse(original)!.AsObject();
        candidate["personal_cargo_items"]=new JsonArray(unmerged.Select(r=>(JsonNode)new JsonArray(map[131072+r.Slot]-131072,r.ItemId,r.Count)).ToArray());
        Need((bool)attributes.Invoke(null,[row,candidate,map])!);
        var next=row with{StateJson=candidate.ToJsonString()};
        var actual=CharStore.GetPersonalCargo(next).OrderBy(r=>r.Slot).ToArray();
        Need(actual.SequenceEqual(expected)&&
             actual.GroupBy(r=>r.ItemId).Select(g=>(g.Key,Count:g.Sum(r=>r.Count))).OrderBy(r=>r.Key)
                 .SequenceEqual(input.GroupBy(r=>r.Item).Select(g=>(g.Key,Count:g.Sum(r=>r.Count))).OrderBy(r=>r.Key))&&
             Enumerable.Range(0,capacity).Where(slot=>Locked(candidate,slot)).SequenceEqual(anchors)&&
             CharStore.GetInventory(next).SequenceEqual(CharStore.GetInventory(row))&&CharStore.GetCargoCapacity(next)==capacity);
        var beforeRest=JsonNode.Parse(original)!.AsObject();
        var afterRest=JsonNode.Parse(next.StateJson)!.AsObject();
        beforeRest.Remove("personal_cargo_items");afterRest.Remove("personal_cargo_items");
        Need(JsonNode.DeepEquals(beforeRest,afterRest)&&row.StateJson==original&&raw.ToJsonString()==original);
        var body=Packets.PersonalCargo13(next);
        Need(body.Length==5+8*153+1&&BitConverter.ToUInt16(body,1)==8&&BitConverter.ToUInt16(body,3)==8);
        foreach(var (slot,item,count) in actual){
            int at=5+slot*153;
            Need(BitConverter.ToUInt16(body,at)==slot&&BitConverter.ToUInt32(body,at+2)==item&&
                 BitConverter.ToUInt32(body,at+6)==count&&BitConverter.ToUInt16(body,at+11)==0);
        }
        phase="all-known-mixed-repeat";
        var sorted=CharStore.GetPersonalCargo(next).OrderBy(r=>r.ItemId).ThenBy(r=>r.Slot).ToList();
        object?[] repeatArgs=[next,candidate,sorted,true,0,capacity-1,false];
        var repeat=(List<(int Slot,long ItemId,long Count)>)compact.Invoke(null,repeatArgs)!;
        var remaining=new Queue<int>(Enumerable.Range(0,capacity).Where(slot=>!Locked(candidate,slot)));
        var repeated=repeat.ToDictionary(r=>r.Slot,r=>Locked(candidate,r.Slot)?r.Slot:remaining.Dequeue());
        Need(repeatArgs[6] is false&&ReferenceEquals(repeat,sorted)&&repeated.Count==8&&repeated.All(kv=>kv.Key==kv.Value));
        groups++;rows+=actual.Length;maps+=map.Count;repeats++;
    }
    Check([(7,gold,3),(6,silver,4),(5,8,2),(4,1113,1),(3,2660671,5),(2,8474,3),(1,8474,2),(0,title,1)],
          [0,4],[(0,title,1),(1,8,2),(2,gold,3),(3,silver,4),(4,1113,1),(5,8474,2),(6,8474,3),(7,2660671,5)],
          [0,5,6,7,4,1,3,2]);
    Check([(7,gold,3),(6,silver,4),(5,1110,2),(4,1111,1),(3,1116,5),(2,1117,3),(1,1107,2),(0,title,1)],
          [0,6],[(0,title,1),(1,gold,3),(2,1107,2),(3,1110,2),(4,1111,1),(5,1116,5),(6,silver,4),(7,1117,3)],
          [0,2,7,5,4,3,6,1]);
    Need(seen.SetEquals(templates)&&groups==2&&rows==16&&maps==16&&repeats==2);
    Console.WriteLine("CSHARP_ORDINARY_CARGO_ALL_KNOWN_MIXED_SORT_RULES_PASS templates=12 groups=2 rows=16 locked=4 compaction=0 stable-map=16 repeat-identity=2 commits=0");
    return 0;
  }catch{
    Console.WriteLine("CSHARP_ORDINARY_CARGO_ALL_KNOWN_MIXED_SORT_RULES_FAIL phase="+phase);
    return 1;
  }
}

// Separate pure mixed existing-row observation, restricted to the same
// already proven ordinary title, ordinary recovery and standalone tools.
// No live SortPersonalCargo call, item creation, eligibility or persistence.
if(args.Length==1&&args[0]=="--mixed-sort-only"){
  try{
    Need(Environment.GetEnvironmentVariable("SOURCE_COMMIT")==Pin);
    const long title=400330062,recovery=1107,gold=68,silver=110;
    phase="ordinary-mixed-sort-metadata";
    Need(CharStore.CategoryRange(title)==(9,64)&&CharStore.SeparateCopies(title)&&
         RepairCatalog.MaxDurability((int)title)==0);
    foreach(long item in new long[]{gold,silver,recovery}){
        Need(CharStore.CategoryRange(item)==(65,120)&&!CharStore.SeparateCopies(item)&&
             !CharStore.IsKnownEquipment(item)&&Read<long>(typeof(CharStore),"StackCapacity",item)==int.MaxValue);
    }
    foreach(long item in new long[]{gold,silver,recovery,title}){
        Need(CharStore.VoucherDays(item)==0&&!CharStore.IsPlainMoveMaterial(item)&&
             !Read<bool>(typeof(CharStore),"SharedStone",item)&&item!=CharStore.SpiritStone&&
             !Read<bool>(typeof(CharStore),"RaidWeeklyItem",item)&&!CharStore.DailyShopItem(item)&&
             !CharStore.SpecialWeekly(item)&&!CharStore.MondayCashItem(item)&&!CharStore.MonthlyCashItem(item));
    }
    var compact=typeof(CharStore).GetMethod("CoalescePlainSortRows",Private)!;
    var attributes=typeof(CharStore).GetMethod("MoveSortedAttributes",Private)!;
    var locked=typeof(CharStore).GetMethod("LockedForCraft",Private)!;
    bool Locked(JsonObject root,int slot)=>(bool)locked.Invoke(null,[root,131072+slot])!;
    var raw=JsonNode.Parse(CharStore.NewState(0))!.AsObject();
    raw["inventory"]=new JsonArray(new JsonArray(65,recovery,1));
    raw["personal_cargo_items"]=new JsonArray(new JsonArray(7,gold,3),new JsonArray(6,gold,2),
        new JsonArray(5,silver,4),new JsonArray(4,silver,1),new JsonArray(3,recovery,2),
        new JsonArray(2,recovery,3),new JsonArray(1,title,1),new JsonArray(0,title,1));
    raw["inventory_locks"]=new JsonObject{["131072"]=true,["131076"]=true};
    var row=new CharRow(1,"",0,"",1,0,raw.ToJsonString());
    string original=row.StateJson;
    phase="original-mixed-stable-order";
    int capacity=CharStore.GetCargoCapacity(row);
    Need(capacity==8&&Enumerable.Range(0,capacity).Where(slot=>Locked(raw,slot)).SequenceEqual(new[]{0,4}));
    var ordered=CharStore.GetPersonalCargo(row).OrderBy(r=>r.ItemId).ThenBy(r=>r.Slot).ToList();
    Need(ordered.SequenceEqual(new[]{(6,gold,2L),(7,gold,3L),(4,silver,1L),(5,silver,4L),
        (2,recovery,3L),(3,recovery,2L),(0,title,1L),(1,title,1L)}));
    object?[] argsForCompact=[row,raw,ordered,true,0,capacity-1,false];
    var unmerged=(List<(int Slot,long ItemId,long Count)>)compact.Invoke(null,argsForCompact)!;
    Need(argsForCompact[6] is false&&ReferenceEquals(unmerged,ordered)&&unmerged.SequenceEqual(ordered));
    var available=new Queue<int>(Enumerable.Range(0,capacity).Where(slot=>!Locked(raw,slot)));
    var map=ordered.ToDictionary(r=>131072+r.Slot,r=>Locked(raw,r.Slot)?131072+r.Slot:131072+available.Dequeue());
    Need(map.Count==8&&map[131078]==131073&&map[131079]==131074&&map[131076]==131076&&
         map[131077]==131075&&map[131074]==131077&&map[131075]==131078&&map[131072]==131072&&map[131073]==131079);
    phase="original-mixed-attribute-component";
    var candidate=JsonNode.Parse(original)!.AsObject();
    candidate["personal_cargo_items"]=new JsonArray(unmerged.Select(r=>(JsonNode)new JsonArray(map[131072+r.Slot]-131072,r.ItemId,r.Count)).ToArray());
    Need((bool)attributes.Invoke(null,[row,candidate,map])!);
    var next=row with{StateJson=candidate.ToJsonString()};
    var actual=CharStore.GetPersonalCargo(next).OrderBy(r=>r.Slot).ToArray();
    Need(actual.SequenceEqual(new[]{(0,title,1L),(1,gold,2L),(2,gold,3L),(3,silver,4L),(4,silver,1L),
        (5,recovery,3L),(6,recovery,2L),(7,title,1L)})&&
         Enumerable.Range(0,capacity).Where(slot=>Locked(candidate,slot)).SequenceEqual(new[]{0,4})&&
         CharStore.GetInventory(next).SequenceEqual(CharStore.GetInventory(row))&&CharStore.GetCargoCapacity(next)==capacity);
    var beforeRest=JsonNode.Parse(original)!.AsObject();
    var afterRest=JsonNode.Parse(next.StateJson)!.AsObject();
    beforeRest.Remove("personal_cargo_items");afterRest.Remove("personal_cargo_items");
    Need(JsonNode.DeepEquals(beforeRest,afterRest)&&row.StateJson==original&&raw.ToJsonString()==original);
    var body=Packets.PersonalCargo13(next);
    Need(body.Length==5+8*153+1&&BitConverter.ToUInt16(body,1)==8&&BitConverter.ToUInt16(body,3)==8);
    foreach(var (slot,item,count) in actual){
        int at=5+slot*153;
        Need(BitConverter.ToUInt16(body,at)==slot&&BitConverter.ToUInt32(body,at+2)==item&&
             BitConverter.ToUInt32(body,at+6)==count&&BitConverter.ToUInt16(body,at+11)==0);
    }
    phase="original-mixed-repeat-identity";
    var sorted=CharStore.GetPersonalCargo(next).OrderBy(r=>r.ItemId).ThenBy(r=>r.Slot).ToList();
    object?[] repeatArgs=[next,candidate,sorted,true,0,capacity-1,false];
    var repeat=(List<(int Slot,long ItemId,long Count)>)compact.Invoke(null,repeatArgs)!;
    var remaining=new Queue<int>(Enumerable.Range(0,capacity).Where(slot=>!Locked(candidate,slot)));
    var repeated=repeat.ToDictionary(r=>r.Slot,r=>Locked(candidate,r.Slot)?r.Slot:remaining.Dequeue());
    Need(repeatArgs[6] is false&&ReferenceEquals(repeat,sorted)&&repeated.All(kv=>kv.Key==kv.Value));
    Console.WriteLine("CSHARP_ORDINARY_CARGO_MIXED_SORT_RULES_PASS templates=4 rows=8 title-instances=2 locked=2 compaction=0 stable-map=8 repeat-identity=1 commits=0");
    return 0;
  }catch{
    Console.WriteLine("CSHARP_ORDINARY_CARGO_MIXED_SORT_RULES_FAIL phase="+phase);
    return 1;
  }
}

// Independent original personal sorting observation. No store instance,
// original SortPersonalCargo commit, capacity mutation, tool use, or grant.
if(args.Length==1&&args[0]=="--sort-only"){
  try{
    Need(Environment.GetEnvironmentVariable("SOURCE_COMMIT")==Pin);
    phase="original-tool-sort-metadata";
    foreach(long item in new long[]{68,110}){
        Need(CharStore.CategoryRange(item)==(65,120)&&!CharStore.SeparateCopies(item)&&
            !CharStore.IsKnownEquipment(item)&&!CharStore.IsPlainMoveMaterial(item)&&
            Read<long>(typeof(CharStore),"StackCapacity",item)==int.MaxValue&&CharStore.VoucherDays(item)==0&&
            !Read<bool>(typeof(CharStore),"SharedStone",item)&&item!=CharStore.SpiritStone&&
            !Read<bool>(typeof(CharStore),"RaidWeeklyItem",item)&&!CharStore.DailyShopItem(item)&&
            !CharStore.SpecialWeekly(item)&&!CharStore.MondayCashItem(item)&&!CharStore.MonthlyCashItem(item));
    }
    var compact=typeof(CharStore).GetMethod("CoalescePlainSortRows",Private)!;
    var attributes=typeof(CharStore).GetMethod("MoveSortedAttributes",Private)!;
    var locked=typeof(CharStore).GetMethod("LockedForCraft",Private)!;
    bool Locked(JsonObject root,int slot)=>(bool)locked.Invoke(null,[root,131072+slot])!;
    var raw=JsonNode.Parse(CharStore.NewState(0))!.AsObject();
    raw["inventory"]=new JsonArray(new JsonArray(65,1107,1));
    raw["personal_cargo_items"]=new JsonArray(new JsonArray(6,110,3),new JsonArray(5,68,4),
        new JsonArray(3,110,2),new JsonArray(2,68,1),new JsonArray(7,110,1));
    raw["inventory_locks"]=new JsonObject{["131075"]=true};
    var row=new CharRow(1,"",0,"",1,0,raw.ToJsonString());
    string original=row.StateJson;
    phase="original-tool-stable-order";
    int capacity=CharStore.GetCargoCapacity(row);
    Need(capacity==8&&Locked(raw,3)&&!Locked(raw,2)&&!Locked(raw,5)&&!Locked(raw,6)&&!Locked(raw,7));
    var ordered=CharStore.GetPersonalCargo(row).OrderBy(r=>r.ItemId).ThenBy(r=>r.Slot).ToList();
    Need(ordered.SequenceEqual(new[]{(2,68L,1L),(5,68L,4L),(3,110L,2L),(6,110L,3L),(7,110L,1L)}));
    object?[] argsForCompact=[row,raw,ordered,true,0,capacity-1,false];
    var unmerged=(List<(int Slot,long ItemId,long Count)>)compact.Invoke(null,argsForCompact)!;
    Need(argsForCompact[6] is false&&ReferenceEquals(unmerged,ordered)&&unmerged.SequenceEqual(ordered));
    var available=new Queue<int>(Enumerable.Range(0,capacity).Where(slot=>!Locked(raw,slot)));
    var map=ordered.ToDictionary(r=>131072+r.Slot,r=>Locked(raw,r.Slot)?131072+r.Slot:131072+available.Dequeue());
    Need(map.Count==5&&map[131074]==131072&&map[131077]==131073&&map[131075]==131075&&map[131078]==131074&&map[131079]==131076);
    phase="original-tool-attribute-component";
    var candidate=JsonNode.Parse(original)!.AsObject();
    candidate["personal_cargo_items"]=new JsonArray(unmerged.Select(r=>(JsonNode)new JsonArray(map[131072+r.Slot]-131072,r.ItemId,r.Count)).ToArray());
    Need((bool)attributes.Invoke(null,[row,candidate,map])!);
    var next=row with{StateJson=candidate.ToJsonString()};
    var actual=CharStore.GetPersonalCargo(next).OrderBy(r=>r.Slot).ToArray();
    Need(actual.SequenceEqual(new[]{(0,68L,1L),(1,68L,4L),(2,110L,3L),(3,110L,2L),(4,110L,1L)})&&
        Locked(candidate,3)&&!Locked(candidate,0)&&!Locked(candidate,1)&&!Locked(candidate,2)&&!Locked(candidate,4)&&
        CharStore.GetInventory(next).SequenceEqual(CharStore.GetInventory(row))&&
        CharStore.GetCargoCapacity(next)==capacity);
    var beforeRest=JsonNode.Parse(original)!.AsObject();
    var afterRest=JsonNode.Parse(next.StateJson)!.AsObject();
    beforeRest.Remove("personal_cargo_items");afterRest.Remove("personal_cargo_items");
    Need(JsonNode.DeepEquals(beforeRest,afterRest)&&row.StateJson==original&&raw.ToJsonString()==original);
    var body=Packets.PersonalCargo13(next);
    Need(body.Length==5+5*153+1&&BitConverter.ToUInt16(body,1)==8&&BitConverter.ToUInt16(body,3)==5);
    foreach(var (slot,item,count) in actual){
        int at=5+slot*153;
        Need(BitConverter.ToUInt16(body,at)==slot&&BitConverter.ToUInt32(body,at+2)==item&&
            BitConverter.ToUInt32(body,at+6)==count&&BitConverter.ToUInt16(body,at+11)==0);
    }
    phase="original-tool-repeat-identity";
    var sorted=CharStore.GetPersonalCargo(next).OrderBy(r=>r.ItemId).ThenBy(r=>r.Slot).ToList();
    object?[] repeatArgs=[next,candidate,sorted,true,0,capacity-1,false];
    var repeat=(List<(int Slot,long ItemId,long Count)>)compact.Invoke(null,repeatArgs)!;
    var remaining=new Queue<int>(Enumerable.Range(0,capacity).Where(slot=>!Locked(candidate,slot)));
    var repeated=repeat.ToDictionary(r=>r.Slot,r=>Locked(candidate,r.Slot)?r.Slot:remaining.Dequeue());
    Need(repeatArgs[6] is false&&ReferenceEquals(repeat,sorted)&&repeated.All(kv=>kv.Key==kv.Value));
    Console.WriteLine("CSHARP_ORDINARY_CARGO_TOOL_SORT_RULES_PASS templates=2 stacks=5 locked=1 compaction=0 stable-map=5 repeat-identity=1 commits=0");
    return 0;
  }catch{
    Console.WriteLine("CSHARP_ORDINARY_CARGO_TOOL_SORT_RULES_FAIL phase="+phase);
    return 1;
  }
}

try{
    Need(args.Length==0&&Environment.GetEnvironmentVariable("SOURCE_COMMIT")==Pin);
    foreach(var (item,target) in new (long Item,int Target)[]{(110,2),(68,4)}){
        phase="standalone-metadata";
        Need(PassItems.CargoStage(item)==target&&Read<bool>(typeof(GameServer),"GrowthSupply",item)&&
            !GiftCatalog.GrowthItem(item)&&!RegularPotions.Items.ContainsKey(item)&&
            !RegularPotions.RequiresSeparateAction(item)&&CharStore.CategoryRange(item)==(65,120)&&
            !CharStore.IsKnownEquipment(item)&&!CharStore.SeparateCopies(item)&&
            Read<long>(typeof(CharStore),"StackCapacity",item)==int.MaxValue&&
            CharStore.VoucherDays(item)==0&&!Read<bool>(typeof(CharStore),"SharedStone",item)&&
            item!=CharStore.SpiritStone&&!Read<bool>(typeof(CharStore),"RaidWeeklyItem",item)&&
            !CharStore.DailyShopItem(item)&&!CharStore.SpecialWeekly(item)&&
            !CharStore.MondayCashItem(item)&&!CharStore.MonthlyCashItem(item)&&
            !JourneySupplies.Journey(item)&&!JourneySupplies.Shop(item)&&
            AccountCargoPolicy.Binding(item)=="[trade]"&&!AccountCargoPolicy.Allows(item,false));
        phase="ordinary-existing-location";
        var state=JsonNode.Parse(CharStore.NewState(0))!.AsObject();
        state["inventory"]=new JsonArray(new JsonArray(65,item,2),new JsonArray(66,item,3));
        state["personal_cargo_items"]=new JsonArray(new JsonArray(0,item,1),new JsonArray(1,item,int.MaxValue));
        var row=new CharRow(1,"",0,"",1,0,state.ToJsonString());
        string original=row.StateJson;
        var bag=CharStore.GetInventory(row);
        var cargo=CharStore.GetPersonalCargo(row);
        Need(bag.SequenceEqual(new[]{(65,item,2L),(66,item,3L)})&&
            cargo.SequenceEqual(new[]{(0,item,1L),(1,item,(long)int.MaxValue)})&&
            CharStore.GetCargoCapacity(row)==8&&CharStore.BagRange(row,item)==(65,96));
        foreach(int slot in new[]{3,8,65,96})Need(CharStore.AllowedBagPosition(row,item,slot));
        foreach(int slot in new[]{1,9,64,97,177})Need(!CharStore.AllowedBagPosition(row,item,slot));
        phase="original-no-material-drag";
        Need(!CharStore.IsPlainMoveMaterial(item)&&
            !CharStore.TryPlainBagDragMerge(row,bag,bag[0],bag[1],out uint moved)&&moved==0&&
            bag.SequenceEqual(new[]{(65,item,2L),(66,item,3L)}));
        phase="original-manual-withdraw-no-redirect";
        Func<int,bool> allowed=slot=>CharStore.AllowedBagPosition(row,item,slot)&&!CharStore.LockedInBag(row,slot);
        Func<int,bool> canStackAt=_=>true; // original non-dated goods branch
        var prefer=typeof(CharStore).GetMethod("PreferPlainWithdrawStack",Private)!;
        Need((int)prefer.Invoke(null,[row,state,cargo[0],bag,1u,67,allowed,canStackAt])! ==67&&
            (int)prefer.Invoke(null,[row,state,cargo[0],bag,1u,3,allowed,canStackAt])! ==3&&
            bag.SequenceEqual(new[]{(65,item,2L),(66,item,3L)})&&
            cargo.SequenceEqual(new[]{(0,item,1L),(1,item,(long)int.MaxValue)}));
        phase="original-lock";
        var locked=typeof(CharStore).GetMethod("LockedForCraft",Private)!;
        Need(!CharStore.LockedInBag(row,65)&&!(bool)locked.Invoke(null,[state,131072])!);
        var copy=JsonNode.Parse(original)!.AsObject();
        copy["inventory_locks"]=new JsonObject{["65"]=true,["131072"]=true};
        Need(CharStore.LockedInBag(row with{StateJson=copy.ToJsonString()},65)&&
            (bool)locked.Invoke(null,[copy,131072])!&&row.StateJson==original&&state.ToJsonString()==original);
    }
    Console.WriteLine("CSHARP_ORDINARY_CARGO_TOOL_HOLDING_RULES_PASS templates=2 category=65 cap=2147483647 permanent=2 stackable=2 bag-cargo-read=8 lock=4 no-drag-merge=2 no-manual-redirect=4 commits=0");
    return 0;
}catch{
    Console.WriteLine("CSHARP_ORDINARY_CARGO_TOOL_HOLDING_RULES_FAIL phase="+phase);
    return 1;
}
