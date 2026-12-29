// Fixed source personal-cargo attribute sub-plan for an ordinary already
// held durable charm. The original source's private instance PlanPersonalCargo
// is deliberately not called: it belongs to a real store. Only its static
// pure WithInventory and MoveSortedAttributes operations are exercised with
// detached, source-valid existing rows and an empty legal destination.
using System.Reflection;
using System.Text.Json.Nodes;
using FreshRoot;

const string Pin="68d38fbd5e2a26e6cbef6a500325a27299ddac1f";
const BindingFlags Private=BindingFlags.Static|BindingFlags.NonPublic;
string phase="source-pin";
void Need(bool ok){if(!ok)throw new InvalidDataException();}
var write=typeof(CharStore).GetMethod("WithInventory",Private)!;
var attributes=typeof(CharStore).GetMethod("MoveSortedAttributes",Private)!;
var locked=typeof(CharStore).GetMethod("LockedForCraft",Private)!;
bool Locked(JsonObject state,int key)=>(bool)locked.Invoke(null,[state,key])!;
void OtherFields(CharRow before,CharRow after){
    Need((before with{StateJson=after.StateJson})==after);
    var left=JsonNode.Parse(before.StateJson)!.AsObject();
    var right=JsonNode.Parse(after.StateJson)!.AsObject();
    foreach(string name in new[]{"inventory","personal_cargo_items","durability"}){
        left.Remove(name);right.Remove(name);
    }
    Need(JsonNode.DeepEquals(left,right));
}
void CargoDisplay(CharRow row,int slot,long item,int durability){
    var rows=CharStore.GetPersonalCargo(row).OrderBy(r=>r.Slot).ToArray();
    var bytes=Packets.PersonalCargo13(row);
    Need(bytes.Length==5+rows.Length*153+1&&bytes[0]==2&&BitConverter.ToUInt16(bytes,1)==CharStore.GetCargoCapacity(row)&&
        BitConverter.ToUInt16(bytes,3)==rows.Length&&bytes[^1]==0);
    int index=Array.FindIndex(rows,r=>r.Slot==slot);
    Need(index>=0&&rows[index]==(slot,item,1L));
    int start=5+index*153;
    Need(BitConverter.ToUInt16(bytes,start)==slot&&BitConverter.ToUInt32(bytes,start+2)==item&&
        BitConverter.ToUInt32(bytes,start+6)==1&&BitConverter.ToUInt16(bytes,start+11)==durability);
}
// The fixture selects exact normal positions from known source-held rows.
// This is not a replacement for the live owner/count/lock/store authorization.
CharRow Candidate(CharRow before,bool deposit,int bagSlot,int cargoSlot,long item){
    var raw=JsonNode.Parse(before.StateJson)!.AsObject();
    var bag=CharStore.GetInventory(before);
    var cargo=CharStore.GetPersonalCargo(before);
    Need(CharStore.CategoryRange(item)==(9,64)&&CharStore.SeparateCopies(item)&&
        CharStore.AllowedBagPosition(before,item,bagSlot)&&cargoSlot>=0&&cargoSlot<CharStore.GetCargoCapacity(before)&&
        !CharStore.LockedInBag(before,bagSlot)&&!Locked(raw,131072+cargoSlot));
    var source=deposit?bag:cargo;
    var target=deposit?cargo:bag;
    int from=deposit?bagSlot:cargoSlot;
    int to=deposit?cargoSlot:bagSlot;
    Need(source.Count(r=>r.Slot==from)==1&&!target.Any(r=>r.Slot==to)&&
        source.Single(r=>r.Slot==from)==(from,item,1L));
    var held=source.Single(r=>r.Slot==from);
    source.Remove(held);target.Add((to,held.ItemId,held.Count));
    // These detached lists mirror only this particular known one-unit case.
    // The real source planner serializes the bag and cargo before calling
    // the exact same static position-attribute function.
    var candidate=JsonNode.Parse((string)write.Invoke(null,[before.StateJson,bag])!)!.AsObject();
    candidate["personal_cargo_items"]=new JsonArray(cargo.OrderBy(r=>r.Slot)
        .Select(r=>(JsonNode)new JsonArray(r.Slot,r.ItemId,r.Count)).ToArray());
    int fromKey=deposit?bagSlot:131072+cargoSlot;
    int toKey=deposit?131072+cargoSlot:bagSlot;
    Need((bool)attributes.Invoke(null,[before,candidate,new Dictionary<int,int>{[fromKey]=toKey}])!);
    var after=before with{StateJson=candidate.ToJsonString()};
    Need(CharStore.GetInventory(after).OrderBy(r=>r.Slot).SequenceEqual(bag.OrderBy(r=>r.Slot))&&
        CharStore.GetPersonalCargo(after).OrderBy(r=>r.Slot).SequenceEqual(cargo.OrderBy(r=>r.Slot)));
    OtherFields(before,after);
    return after;
}
// Independent detached original personal sorting observation for the same
// thirteen already observed individual durable charms. No live store call,
// wear, repair, item acquisition, expansion, or additional template family.
if(args.Length==1&&args[0]=="--sort-only"){
  try{
    Need(Environment.GetEnvironmentVariable("SOURCE_COMMIT")==Pin);
    long[] items=[400360007,400360011,400360012,400360018,400360019,400360020,400360021,400360022,400360023,400360024,400360025,400360026,400360027];
    var compact=typeof(CharStore).GetMethod("CoalescePlainSortRows",Private)!;
    var plain=typeof(CharStore).GetMethod("PlainSortMaterial",Private)!;
    phase="original-charm-sort-metadata";
    Need(items.Distinct().Count()==13);
    foreach(long item in items){
        Need(GiftCatalog.IsNativeCharm(item)&&RepairCatalog.MaxDurability((int)item)==100&&
            CharStore.CategoryRange(item)==(9,64)&&CharStore.SeparateCopies(item)&&
            CharStore.VoucherDays(item)==0&&AccountCargoPolicy.Binding(item)=="[trade]"&&
            !AccountCargoPolicy.Allows(item,false)&&!(bool)plain.Invoke(null,[item])!);
    }
    int cases=0,totalRows=0,lockedRows=0,implicitRows=0,repeatMaps=0;
    void Check((int Slot,long Item,long Count)[] input,Dictionary<int,int> originalDurability,
        Dictionary<int,int> expectedMap,(int Slot,long Item,long Count)[] expected,
        Dictionary<int,int> expectedDurability){
        phase="original-charm-sort-layout";
        var raw=JsonNode.Parse(CharStore.NewState(0))!.AsObject();
        raw["inventory"]=new JsonArray(new JsonArray(65,1107,2));
        raw["personal_cargo_items"]=new JsonArray(input.Select(r=>(JsonNode)new JsonArray(r.Slot,r.Item,r.Count)).ToArray());
        raw["inventory_locks"]=new JsonObject{["131075"]=true};
        raw["durability"]=new JsonObject();
        foreach(var pair in originalDurability)raw["durability"]![pair.Key.ToString()]=pair.Value;
        var original=new CharRow(1,"",0,"",1,0,raw.ToJsonString());
        string originalText=original.StateJson;
        int capacity=CharStore.GetCargoCapacity(original);
        Need(capacity==8&&input.Length==4&&expected.Length==4&&
            input.All(r=>items.Contains(r.Item)&&r.Count==1&&r.Slot>=0&&r.Slot<capacity)&&
            Enumerable.Range(0,capacity).Where(slot=>Locked(raw,131072+slot)).SequenceEqual(new[]{3}));
        var ordered=CharStore.GetPersonalCargo(original).OrderBy(r=>r.ItemId).ThenBy(r=>r.Slot).ToList();
        Need(ordered.SequenceEqual(input.OrderBy(r=>r.Item).ThenBy(r=>r.Slot)));
        object?[] compactArgs=[original,raw,ordered,true,0,capacity-1,false];
        var unmerged=(List<(int Slot,long ItemId,long Count)>)compact.Invoke(null,compactArgs)!;
        Need(compactArgs[6] is false&&ReferenceEquals(unmerged,ordered)&&unmerged.SequenceEqual(ordered));
        var available=new Queue<int>(Enumerable.Range(0,capacity).Where(slot=>!Locked(raw,131072+slot)));
        var mapping=ordered.ToDictionary(r=>131072+r.Slot,r=>Locked(raw,131072+r.Slot)?131072+r.Slot:131072+available.Dequeue());
        Need(mapping.Count==4&&mapping.All(pair=>expectedMap.GetValueOrDefault(pair.Key-131072,-1)==pair.Value-131072)&&
            mapping[131075]==131075);
        phase="original-charm-sort-attributes";
        var candidate=JsonNode.Parse(originalText)!.AsObject();
        candidate["personal_cargo_items"]=new JsonArray(unmerged.Select(r=>(JsonNode)new JsonArray(mapping[131072+r.Slot]-131072,r.ItemId,r.Count)).ToArray());
        Need((bool)attributes.Invoke(null,[original,candidate,mapping])!);
        var after=original with{StateJson=candidate.ToJsonString()};
        var actual=CharStore.GetPersonalCargo(after).OrderBy(r=>r.Slot).ToArray();
        Need(actual.SequenceEqual(expected)&&CharStore.GetInventory(after).SequenceEqual(CharStore.GetInventory(original))&&
            CharStore.GetCargoCapacity(after)==capacity&&
            Enumerable.Range(0,capacity).Where(slot=>Locked(candidate,131072+slot)).SequenceEqual(new[]{3}));
        var durability=CharStore.GetDurability(after);
        Need(durability.OrderBy(x=>x.Key).SequenceEqual(expectedDurability.OrderBy(x=>x.Key))&&durability[131075]==65);
        var expectedRaw=new JsonObject();
        foreach(var pair in expectedDurability)expectedRaw[pair.Key.ToString()]=pair.Value;
        Need(JsonNode.DeepEquals(candidate["durability"],expectedRaw));
        foreach(var r in actual){
            int key=131072+r.Slot;
            int value=expectedDurability.GetValueOrDefault(key,100);
            Need(CharStore.GetDurabilityFor(after,(int)r.ItemId,key)==value);
            if(value==100){
                Need(!durability.ContainsKey(key)&&!((JsonObject)candidate["durability"]!).ContainsKey(key.ToString()));
                implicitRows++;
            }
            CargoDisplay(after,r.Slot,r.ItemId,value);
        }
        OtherFields(original,after);
        Need(original.StateJson==originalText&&raw.ToJsonString()==originalText);
        phase="original-charm-sort-repeat";
        var sorted=CharStore.GetPersonalCargo(after).OrderBy(r=>r.ItemId).ThenBy(r=>r.Slot).ToList();
        object?[] repeatArgs=[after,candidate,sorted,true,0,capacity-1,false];
        var repeat=(List<(int Slot,long ItemId,long Count)>)compact.Invoke(null,repeatArgs)!;
        var remaining=new Queue<int>(Enumerable.Range(0,capacity).Where(slot=>!Locked(candidate,131072+slot)));
        var repeated=repeat.ToDictionary(r=>r.Slot,r=>Locked(candidate,131072+r.Slot)?r.Slot:remaining.Dequeue());
        Need(repeatArgs[6] is false&&ReferenceEquals(repeat,sorted)&&repeated.Count==4&&repeated.All(kv=>kv.Key==kv.Value));
        cases++;totalRows+=actual.Length;lockedRows++;repeatMaps++;
    }
    foreach(long item in items)
        Check([(7,item,1),(6,item,1),(5,item,1),(3,item,1)],
            new(){[131079]=0,[131078]=37,[131075]=65},
            new(){[5]=0,[6]=1,[7]=2,[3]=3},
            [(0,item,1),(1,item,1),(2,item,1),(3,item,1)],
            new(){[131073]=37,[131074]=0,[131075]=65});
    // Distinct exact source-known templates crossing occupied positions.
    // Both copies of the low template remain independent, including the lock.
    Check([(0,items[^1],1),(1,items[0],1),(2,items[6],1),(3,items[0],1)],
        new(){[131072]=0,[131073]=37,[131075]=65},
        new(){[0]=2,[1]=0,[2]=1,[3]=3},
        [(0,items[0],1),(1,items[6],1),(2,items[^1],1),(3,items[0],1)],
        new(){[131072]=37,[131074]=0,[131075]=65});
    Need(cases==14&&totalRows==56&&lockedRows==14&&implicitRows==14&&repeatMaps==14);
    Console.WriteLine("CSHARP_ORDINARY_DURABLE_CHARM_SORT_RULES_PASS templates=13 groups=14 individual-rows=56 locked=14 implicit-preserved=14 compaction=0 stable-map=56 repeat-identity=14 commits=0");
    return 0;
  }catch{
    Console.WriteLine("CSHARP_ORDINARY_DURABLE_CHARM_SORT_RULES_FAIL phase="+phase);
    return 1;
  }
}

// Fixed original material/charm mixture. All recorded durability belongs to
// exact known existing charm instances. Distinguish original safe compaction
// from legitimate metadata-preserving fallback; no store or live action.
if(args.Length==1&&args[0]=="--known-material-charm-sort-only"){
  try{
    Need(Environment.GetEnvironmentVariable("SOURCE_COMMIT")==Pin);
    long[] charms=[400360007,400360011,400360012,400360018,400360019,400360020,400360021,400360022,400360023,400360024,400360025,400360026,400360027];
    long[] materials=[3027,3028,3030,3142,3151,3156,2680313,3227];
    long Cap(long item)=>item==2680313?1000L:int.MaxValue;
    var compact=typeof(CharStore).GetMethod("CoalescePlainSortRows",Private)!;
    var safe=typeof(CharStore).GetMethod("SafeCompactedSortMapping",Private)!;
    T Read<T>(string name,long item)=>(T)typeof(CharStore).GetMethod(name,Private)!.Invoke(null,[item])!;
    phase="material-charm-metadata";
    foreach(long item in charms){
      Need(GiftCatalog.IsNativeCharm(item)&&RepairCatalog.MaxDurability((int)item)==100&&
          CharStore.CategoryRange(item)==(9,64)&&CharStore.SeparateCopies(item)&&CharStore.VoucherDays(item)==0&&
          AccountCargoPolicy.Binding(item)=="[trade]"&&!AccountCargoPolicy.Allows(item,false)&&
          !Read<bool>("PlainSortMaterial",item));
    }
    foreach(long item in materials){
      Need(CharStore.CategoryRange(item)==(item==3227?(233,288):(121,176))&&
          !CharStore.SeparateCopies(item)&&CharStore.VoucherDays(item)==0&&
          Read<long>("StackCapacity",item)==Cap(item)&&Read<bool>("PlainSortMaterial",item)&&
          AccountCargoPolicy.Binding(item)=="[free]");
    }
    int groups=0,initialRows=0,finalRows=0,acceptedCount=0,fallbackCount=0,repeats=0,explicitRows=0,implicitRows=0;
    var seen=new HashSet<long>();
    void Check(string label,(int Slot,long ItemId,long Count)[] initial,int lockSlot,Dictionary<int,int> initialWear,
        (int Slot,long ItemId,long Count)[] expectedAttempt,bool accept,
        (int Slot,long ItemId,long Count)[] expectedRaw,Dictionary<int,int> expectedWear){
      phase="material-charm-"+label;
      var raw=JsonNode.Parse(CharStore.NewState(0))!.AsObject();
      raw["inventory"]=new JsonArray(new JsonArray(65,1107,1));
      raw["personal_cargo_items"]=new JsonArray(initial.Select(r=>(JsonNode)new JsonArray(r.Slot,r.ItemId,r.Count)).ToArray());
      raw["inventory_locks"]=new JsonObject{[(131072+lockSlot).ToString()]=true};
      if(initialWear.Count>0){
        raw["durability"]=new JsonObject();
        foreach(var pair in initialWear)raw["durability"]![(131072+pair.Key).ToString()]=pair.Value;
      }
      var original=new CharRow(1,"",0,"",1,0,raw.ToJsonString());
      string prior=original.StateJson;
      raw=JsonNode.Parse(prior)!.AsObject();
      int capacity=CharStore.GetCargoCapacity(original);
      Need(capacity==8&&initial.Length==8&&
          Enumerable.Range(0,capacity).Where(slot=>Locked(raw,131072+slot)).SequenceEqual(new[]{lockSlot})&&
          CharStore.GetPersonalCargo(original).OrderBy(r=>r.Slot).SequenceEqual(initial.OrderBy(r=>r.Slot)));
      foreach(var pair in initialWear)
        Need(initial.Any(r=>r.Slot==pair.Key&&charms.Contains(r.ItemId)&&r.Count==1)&&pair.Value is 0 or 37 or 65);
      foreach(var r in initial)seen.Add(r.ItemId);
      var ordered=CharStore.GetPersonalCargo(original).OrderBy(r=>r.ItemId).ThenBy(r=>r.Slot).ToList();
      Dictionary<int,int> Map(JsonObject state,List<(int Slot,long ItemId,long Count)> rows){
        var available=new Queue<int>(Enumerable.Range(0,capacity).Where(slot=>!Locked(state,131072+slot)));
        return rows.ToDictionary(r=>131072+r.Slot,r=>Locked(state,131072+r.Slot)?131072+r.Slot:131072+available.Dequeue());
      }
      var originalMap=Map(raw,ordered);
      object?[] argsForCompact=[original,raw,ordered,true,0,capacity-1,false];
      var attempt=(List<(int Slot,long ItemId,long Count)>)compact.Invoke(null,argsForCompact)!;
      Need(argsForCompact[6] is true&&attempt.SequenceEqual(expectedAttempt));
      var compactMap=Map(raw,attempt);
      bool valid=(bool)safe.Invoke(null,[raw,ordered,attempt,originalMap,compactMap,131072])!;
      Need(valid==accept);
      if(!valid){
        // Original real 0/37 durability on these retained charms makes the
        // compacted destination differ from stable original mapping.
        Need(label=="fallback"&&initialWear[0]==0&&initialWear[2]==37&&
            compactMap[131072]!=originalMap[131072]&&compactMap[131074]!=originalMap[131074]);
        fallbackCount++;
      }else acceptedCount++;
      var chosen=valid?attempt:ordered;
      var map=valid?compactMap:originalMap;
      Need(map[131072+lockSlot]==131072+lockSlot&&
          chosen.Where(r=>charms.Contains(r.ItemId)).SequenceEqual(ordered.Where(r=>charms.Contains(r.ItemId))));
      var mapped=chosen.Select(r=>(map[131072+r.Slot]-131072,r.ItemId,r.Count)).ToArray();
      Need(mapped.SequenceEqual(expectedRaw)&&
          initial.GroupBy(r=>r.ItemId).Select(g=>(g.Key,Count:g.Sum(r=>r.Count))).OrderBy(x=>x.Key)
            .SequenceEqual(mapped.GroupBy(r=>r.ItemId).Select(g=>(g.Key,Count:g.Sum(r=>r.Count))).OrderBy(x=>x.Key)));
      var candidate=JsonNode.Parse(prior)!.AsObject();
      candidate["personal_cargo_items"]=new JsonArray(mapped.Select(r=>(JsonNode)new JsonArray(r.Item1,r.ItemId,r.Count)).ToArray());
      Need((bool)attributes.Invoke(null,[original,candidate,map])!);
      var after=original with{StateJson=candidate.ToJsonString()};
      var actual=CharStore.GetPersonalCargo(after).OrderBy(r=>r.Slot).ToArray();
      Need(actual.SequenceEqual(expectedRaw.OrderBy(r=>r.Slot))&&
          CharStore.GetInventory(after).SequenceEqual(CharStore.GetInventory(original))&&
          CharStore.GetCargoCapacity(after)==capacity&&Locked(candidate,131072+lockSlot));
      var wear=CharStore.GetDurability(after);
      Need(wear.OrderBy(x=>x.Key).SequenceEqual(expectedWear.Select(x=>new KeyValuePair<int,int>(131072+x.Key,x.Value)).OrderBy(x=>x.Key)));
      if(expectedWear.Count>0){
        var wearRaw=new JsonObject();
        foreach(var pair in expectedWear)wearRaw[(131072+pair.Key).ToString()]=pair.Value;
        Need(JsonNode.DeepEquals(candidate["durability"],wearRaw));
      }else Need(JsonNode.DeepEquals(raw["durability"],candidate["durability"]));
      var body=Packets.PersonalCargo13(after);
      Need(body.Length==5+actual.Length*153+1&&body[0]==2&&BitConverter.ToUInt16(body,1)==8&&
          BitConverter.ToUInt16(body,3)==actual.Length&&body[^1]==0);
      for(int i=0;i<actual.Length;i++){
        var r=actual[i];bool charm=charms.Contains(r.ItemId);
        int amount=charm?expectedWear.GetValueOrDefault(r.Slot,100):0;
        Need(CharStore.GetDurabilityFor(after,(int)r.ItemId,131072+r.Slot)==amount);
        if(charm){
          Need(r.Count==1);
          if(expectedWear.ContainsKey(r.Slot))explicitRows++;else implicitRows++;
        }else Need(!expectedWear.ContainsKey(r.Slot));
        int at=5+i*153;
        Need(BitConverter.ToUInt16(body,at)==r.Slot&&BitConverter.ToUInt32(body,at+2)==r.ItemId&&
            BitConverter.ToUInt32(body,at+6)==r.Count&&BitConverter.ToUInt16(body,at+11)==amount);
      }
      OtherFields(original,after);
      Need(original.StateJson==prior&&raw.ToJsonString()==prior);
      phase="material-charm-repeat-"+label;
      var repeatRoot=JsonNode.Parse(after.StateJson)!.AsObject();
      var repeatOrdered=CharStore.GetPersonalCargo(after).OrderBy(r=>r.ItemId).ThenBy(r=>r.Slot).ToList();
      var repeatOriginalMap=Map(repeatRoot,repeatOrdered);
      object?[] repeatArgs=[after,repeatRoot,repeatOrdered,true,0,capacity-1,false];
      var repeatAttempt=(List<(int Slot,long ItemId,long Count)>)compact.Invoke(null,repeatArgs)!;
      bool repeatMerged=repeatArgs[6] is true;
      Need(repeatMerged==(label=="fallback"));
      if(repeatMerged){
        Need(label=="fallback");
        var repeatCompactMap=Map(repeatRoot,repeatAttempt);
        Need(!(bool)safe.Invoke(null,[repeatRoot,repeatOrdered,repeatAttempt,repeatOriginalMap,repeatCompactMap,131072])!);
        repeatMerged=false;
      }
      Need(!repeatMerged&&repeatOriginalMap.All(x=>x.Key==x.Value));
      groups++;initialRows+=initial.Length;finalRows+=actual.Length;repeats++;
    }
    Check("implicit",[(0,charms[2],1),(1,charms[0],1),(2,charms[1],1),(3,3027,2),(4,3027,3),(5,3028,4),(6,3030,1),(7,charms[3],1)],7,[],
      [(3,3027,5),(5,3028,4),(6,3030,1),(1,charms[0],1),(2,charms[1],1),(0,charms[2],1),(7,charms[3],1)],true,
      [(0,3027,5),(1,3028,4),(2,3030,1),(3,charms[0],1),(4,charms[1],1),(5,charms[2],1),(7,charms[3],1)],[]);
    Check("fallback",[(0,charms[6],1),(1,charms[4],1),(2,charms[5],1),(3,charms[7],1),(4,3142,1),(5,3151,2),(6,3151,3),(7,3156,4)],3,new(){[0]=0,[2]=37,[3]=65},
      [(4,3142,1),(5,3151,5),(7,3156,4),(1,charms[4],1),(2,charms[5],1),(0,charms[6],1),(3,charms[7],1)],false,
      [(0,3142,1),(1,3151,2),(2,3151,3),(4,3156,4),(5,charms[4],1),(6,charms[5],1),(7,charms[6],1),(3,charms[7],1)],new(){[7]=0,[6]=37,[3]=65});
    Check("finite",[(0,3227,4),(1,2680313,995),(2,2680313,10),(3,charms[10],1),(4,charms[8],1),(5,charms[9],1),(6,charms[11],1),(7,charms[12],1)],6,new(){[3]=0,[5]=37,[6]=65},
      [(0,3227,4),(1,2680313,1000),(2,2680313,5),(4,charms[8],1),(5,charms[9],1),(3,charms[10],1),(6,charms[11],1),(7,charms[12],1)],true,
      [(0,3227,4),(1,2680313,1000),(2,2680313,5),(3,charms[8],1),(4,charms[9],1),(5,charms[10],1),(6,charms[11],1),(7,charms[12],1)],new(){[5]=0,[4]=37,[6]=65});
    Check("int-cap",[(0,3027,1),(1,3030,2),(2,3151,int.MaxValue-1L),(3,3151,3),(4,charms[12],1),(5,charms[0],1),(6,charms[12],1),(7,charms[1],1)],7,new(){[5]=0,[6]=37,[7]=65},
      [(0,3027,1),(1,3030,2),(2,3151,int.MaxValue),(3,3151,2),(5,charms[0],1),(7,charms[1],1),(4,charms[12],1),(6,charms[12],1)],true,
      [(0,3027,1),(1,3030,2),(2,3151,int.MaxValue),(3,3151,2),(4,charms[0],1),(7,charms[1],1),(5,charms[12],1),(6,charms[12],1)],new(){[4]=0,[6]=37,[7]=65});
    Need(seen.SetEquals(charms.Concat(materials))&&groups==4&&initialRows==32&&finalRows==31&&
        acceptedCount==3&&fallbackCount==1&&repeats==4&&explicitRows==9&&implicitRows==8);
    Console.WriteLine("CSHARP_ORDINARY_DURABLE_CHARM_MATERIAL_SORT_MATRIX_PASS charms=13 materials=8 groups=4 rows=32 final=31 compaction=3 fallback=1 locked=4 explicit=9 implicit=8 repeat=4 finite-cap=1000 int-cap=2147483647 commits=0");
    return 0;
  }catch{
    Console.WriteLine("CSHARP_ORDINARY_DURABLE_CHARM_MATERIAL_SORT_MATRIX_FAIL phase="+phase);
    return 1;
  }
}

// Detached mixed observation of the already individually observed charm and
// ordinary clean personal-cargo rows. Only the original static sorting
// components are used; the real store/owner checks and writer are not called.
if(args.Length==1&&args[0]=="--mixed-known-sort-only"){
  try{
    Need(Environment.GetEnvironmentVariable("SOURCE_COMMIT")==Pin);
    long[] charms=[400360007,400360011,400360012,400360018,400360019,400360020,400360021,400360022,400360023,400360024,400360025,400360026,400360027];
    const long title=400330062,gold=68,silver=110;
    long[] recovery=[8,8474,1107,1113,2660671,1110,1111,1116,1117];
    long[] ordinary=[title,gold,silver,..recovery];
    long[] templates=[..charms,..ordinary];
    var plain=typeof(CharStore).GetMethod("PlainSortMaterial",Private)!;
    var compact=typeof(CharStore).GetMethod("CoalescePlainSortRows",Private)!;
    T Read<T>(string name,long item)=>(T)typeof(CharStore).GetMethod(name,Private)!.Invoke(null,[item])!;
    phase="known-mixed-charm-metadata";
    Need(templates.Distinct().Count()==25);
    foreach(long item in charms){
        Need(GiftCatalog.IsNativeCharm(item)&&RepairCatalog.MaxDurability((int)item)==100&&
            CharStore.CategoryRange(item)==(9,64)&&CharStore.SeparateCopies(item)&&
            CharStore.VoucherDays(item)==0&&AccountCargoPolicy.Binding(item)=="[trade]"&&
            !AccountCargoPolicy.Allows(item,false)&&!(bool)plain.Invoke(null,[item])!);
    }
    phase="known-mixed-ordinary-metadata";
    Need(CharStore.CategoryRange(title)==(9,64)&&CharStore.SeparateCopies(title)&&
        RepairCatalog.MaxDurability((int)title)==0&&AccountCargoPolicy.Binding(title)=="[trade]");
    foreach(long item in ordinary.Where(i=>i!=title)){
        Need(CharStore.CategoryRange(item)==(65,120)&&!CharStore.SeparateCopies(item)&&
            !CharStore.IsKnownEquipment(item)&&Read<long>("StackCapacity",item)==int.MaxValue);
    }
    foreach(long item in ordinary){
        Need(CharStore.VoucherDays(item)==0&&!CharStore.IsPlainMoveMaterial(item)&&
            !(bool)plain.Invoke(null,[item])!&&!Read<bool>("SharedStone",item)&&item!=CharStore.SpiritStone&&
            !Read<bool>("RaidWeeklyItem",item)&&!CharStore.DailyShopItem(item)&&!CharStore.SpecialWeekly(item)&&
            !CharStore.MondayCashItem(item)&&!CharStore.MonthlyCashItem(item));
    }
    Need(AccountCargoPolicy.Binding(gold)=="[trade]"&&AccountCargoPolicy.Binding(silver)=="[trade]");
    foreach(long item in recovery){
        bool alchemy=item is 1110 or 1111 or 1116 or 1117;
        var rule=alchemy?ExpertSupplies.Rule(item):RegularPotions.Items.GetValueOrDefault(item);
        Need(rule!=null&&!rule.Keep&&rule.Title==0&&rule.Second==0&&!RegularPotions.RequiresSeparateAction(item));
        if(alchemy)Need(AccountCargoPolicy.Binding(item)=="[free]");
        if(item is 8 or 2660671)Need(AccountCargoPolicy.Binding(item)=="[account]");
    }
    int groups=0,totalRows=0,charmRows=0,ordinaryRows=0,lockRows=0,implicitRows=0,maps=0,repeats=0;
    var seen=new HashSet<long>();
    void Check((int Slot,long Item,long Count)[] input,int[] expectedMap,
        (int Slot,long Item,long Count)[] expectedRaw,int zeroDestination){
        phase="known-mixed-charm-layout";
        var raw=JsonNode.Parse(CharStore.NewState(0))!.AsObject();
        raw["inventory"]=new JsonArray(new JsonArray(65,1107,2));
        raw["personal_cargo_items"]=new JsonArray(input.Select(r=>(JsonNode)new JsonArray(r.Slot,r.Item,r.Count)).ToArray());
        raw["inventory_locks"]=new JsonObject{["131075"]=true,["131076"]=true};
        raw["durability"]=new JsonObject{["131072"]=0,["131073"]=37,["131075"]=65};
        var original=new CharRow(1,"",0,"",1,0,raw.ToJsonString());
        string originalText=original.StateJson;
        int capacity=CharStore.GetCargoCapacity(original);
        Need(capacity==8&&input.Length==8&&expectedMap.Length==8&&expectedRaw.Length==8&&
            input.Count(r=>charms.Contains(r.Item)&&r.Slot<4&&r.Count==1)==4&&
            input.Count(r=>ordinary.Contains(r.Item)&&r.Slot>=4&&r.Count>0&&r.Count<=int.MaxValue&&
                (r.Item!=title||r.Count==1))==4&&
            Enumerable.Range(0,capacity).Where(slot=>Locked(raw,131072+slot)).SequenceEqual(new[]{3,4}));
        var ordered=CharStore.GetPersonalCargo(original).OrderBy(r=>r.ItemId).ThenBy(r=>r.Slot).ToList();
        Need(ordered.SequenceEqual(input.OrderBy(r=>r.Item).ThenBy(r=>r.Slot)));
        foreach(var r in ordered)seen.Add(r.ItemId);
        object?[] compactArgs=[original,raw,ordered,true,0,capacity-1,false];
        var unmerged=(List<(int Slot,long ItemId,long Count)>)compact.Invoke(null,compactArgs)!;
        Need(compactArgs[6] is false&&ReferenceEquals(unmerged,ordered)&&unmerged.SequenceEqual(ordered));
        var available=new Queue<int>(Enumerable.Range(0,capacity).Where(slot=>!Locked(raw,131072+slot)));
        var mapping=ordered.ToDictionary(r=>131072+r.Slot,r=>Locked(raw,131072+r.Slot)?131072+r.Slot:131072+available.Dequeue());
        Need(mapping.Count==8&&mapping.All(pair=>expectedMap[pair.Key-131072]==pair.Value-131072)&&
            mapping[131075]==131075&&mapping[131076]==131076);
        phase="known-mixed-charm-attributes";
        var candidate=JsonNode.Parse(originalText)!.AsObject();
        candidate["personal_cargo_items"]=new JsonArray(unmerged.Select(r=>(JsonNode)new JsonArray(mapping[131072+r.Slot]-131072,r.ItemId,r.Count)).ToArray());
        Need((bool)attributes.Invoke(null,[original,candidate,mapping])!);
        var after=original with{StateJson=candidate.ToJsonString()};
        var actual=CharStore.GetPersonalCargo(after).OrderBy(r=>r.Slot).ToArray();
        Need(actual.SequenceEqual(expectedRaw.OrderBy(r=>r.Slot))&&
            JsonNode.DeepEquals(candidate["personal_cargo_items"],
                new JsonArray(expectedRaw.Select(r=>(JsonNode)new JsonArray(r.Slot,r.Item,r.Count)).ToArray()))&&
            input.GroupBy(r=>r.Item).Select(g=>(g.Key,Count:g.Sum(r=>r.Count))).OrderBy(r=>r.Key)
                .SequenceEqual(actual.GroupBy(r=>r.ItemId).Select(g=>(g.Key,Count:g.Sum(r=>r.Count))).OrderBy(r=>r.Key))&&
            CharStore.GetInventory(after).SequenceEqual(CharStore.GetInventory(original))&&
            CharStore.GetCargoCapacity(after)==capacity&&
            Enumerable.Range(0,capacity).Where(slot=>Locked(candidate,131072+slot)).SequenceEqual(new[]{3,4}));
        var durability=CharStore.GetDurability(after);
        var expectedDurability=new Dictionary<int,int>{[131075]=65,[131077]=37,[131072+zeroDestination]=0};
        Need(durability.OrderBy(x=>x.Key).SequenceEqual(expectedDurability.OrderBy(x=>x.Key)));
        var expectedDurRaw=new JsonObject();
        foreach(var pair in expectedDurability)expectedDurRaw[pair.Key.ToString()]=pair.Value;
        Need(JsonNode.DeepEquals(candidate["durability"],expectedDurRaw));
        var body=Packets.PersonalCargo13(after);
        Need(body.Length==5+8*153+1&&body[0]==2&&BitConverter.ToUInt16(body,1)==8&&BitConverter.ToUInt16(body,3)==8&&body[^1]==0);
        foreach(var r in actual){
            int key=131072+r.Slot;
            bool charm=charms.Contains(r.ItemId);
            int value=charm?expectedDurability.GetValueOrDefault(key,100):0;
            Need(CharStore.GetDurabilityFor(after,(int)r.ItemId,key)==value);
            if(!charm||value==100)
                Need(!durability.ContainsKey(key)&&!((JsonObject)candidate["durability"]!).ContainsKey(key.ToString()));
            if(charm&&value==100)implicitRows++;
            int at=5+r.Slot*153;
            Need(BitConverter.ToUInt16(body,at)==r.Slot&&BitConverter.ToUInt32(body,at+2)==r.ItemId&&
                BitConverter.ToUInt32(body,at+6)==r.Count&&BitConverter.ToUInt16(body,at+11)==value);
        }
        OtherFields(original,after);
        Need(original.StateJson==originalText&&raw.ToJsonString()==originalText);
        phase="known-mixed-charm-repeat";
        var sorted=CharStore.GetPersonalCargo(after).OrderBy(r=>r.ItemId).ThenBy(r=>r.Slot).ToList();
        object?[] repeatArgs=[after,candidate,sorted,true,0,capacity-1,false];
        var repeat=(List<(int Slot,long ItemId,long Count)>)compact.Invoke(null,repeatArgs)!;
        var remaining=new Queue<int>(Enumerable.Range(0,capacity).Where(slot=>!Locked(candidate,131072+slot)));
        var repeated=repeat.ToDictionary(r=>r.Slot,r=>Locked(candidate,131072+r.Slot)?r.Slot:remaining.Dequeue());
        Need(repeatArgs[6] is false&&ReferenceEquals(repeat,sorted)&&repeated.Count==8&&repeated.All(kv=>kv.Key==kv.Value));
        groups++;totalRows+=actual.Length;charmRows+=actual.Count(r=>charms.Contains(r.ItemId));
        ordinaryRows+=actual.Count(r=>ordinary.Contains(r.ItemId));lockRows+=2;maps+=mapping.Count;repeats++;
    }
    Check([(0,charms[2],1),(1,charms[0],1),(2,charms[1],1),(3,charms[3],1),(4,title,1),(5,1107,3),(6,silver,2),(7,gold,4)],
        [7,5,6,3,4,2,1,0],[(0,gold,4),(1,silver,2),(2,1107,3),(4,title,1),(5,charms[0],1),(6,charms[1],1),(7,charms[2],1),(3,charms[3],1)],7);
    Check([(0,charms[6],1),(1,charms[4],1),(2,charms[5],1),(3,charms[7],1),(4,2660671,1),(5,1113,3),(6,8474,2),(7,8,4)],
        [7,5,6,3,4,1,2,0],[(0,8,4),(1,1113,3),(2,8474,2),(4,2660671,1),(5,charms[4],1),(6,charms[5],1),(7,charms[6],1),(3,charms[7],1)],7);
    Check([(0,charms[10],1),(1,charms[8],1),(2,charms[9],1),(3,charms[11],1),(4,1117,1),(5,1116,3),(6,1111,2),(7,1110,4)],
        [7,5,6,3,4,2,1,0],[(0,1110,4),(1,1111,2),(2,1116,3),(4,1117,1),(5,charms[8],1),(6,charms[9],1),(7,charms[10],1),(3,charms[11],1)],7);
    Check([(0,charms[12],1),(1,charms[0],1),(2,charms[12],1),(3,charms[1],1),(4,title,1),(5,1107,3),(6,1107,2),(7,gold,4)],
        [6,5,7,3,4,1,2,0],[(0,gold,4),(1,1107,3),(2,1107,2),(4,title,1),(5,charms[0],1),(3,charms[1],1),(6,charms[12],1),(7,charms[12],1)],6);
    Need(seen.SetEquals(templates)&&groups==4&&totalRows==32&&charmRows==16&&ordinaryRows==16&&
        lockRows==8&&implicitRows==4&&maps==32&&repeats==4);
    Console.WriteLine("CSHARP_ORDINARY_DURABLE_CHARM_MIXED_SORT_RULES_PASS templates=25 groups=4 rows=32 charm-rows=16 ordinary-rows=16 locked=8 implicit-preserved=4 compaction=0 stable-map=32 repeat-identity=4 commits=0");
    return 0;
  }catch{
    Console.WriteLine("CSHARP_ORDINARY_DURABLE_CHARM_MIXED_SORT_RULES_FAIL phase="+phase);
    return 1;
  }
}

try{
    Need(args.Length==0&&Environment.GetEnvironmentVariable("SOURCE_COMMIT")==Pin);
    long[] items=[400360007,400360011,400360012,400360018,400360019,400360020,400360021,400360022,400360023,400360024,400360025,400360026,400360027];
    foreach(long item in items){
        phase="original-existing-single-instance-rule";
        Need(GiftCatalog.IsNativeCharm(item)&&RepairCatalog.MaxDurability((int)item)==100&&
            CharStore.CategoryRange(item)==(9,64)&&CharStore.SeparateCopies(item)&&
            CharStore.VoucherDays(item)==0&&AccountCargoPolicy.Binding(item)=="[trade]"&&
            !AccountCargoPolicy.Allows(item,false));
        var raw=JsonNode.Parse(CharStore.NewState(0))!.AsObject();
        raw["inventory"]=new JsonArray(new JsonArray(9,item,1),new JsonArray(10,item,1),
            new JsonArray(11,item,1),new JsonArray(65,1107,2));
        raw["personal_cargo_items"]=new JsonArray(new JsonArray(7,item,1));
        // Existing individual copies at zero, partial, and implicit maximum.
        raw["durability"]=new JsonObject{["9"]=0,["10"]=37,["131079"]=65};
        var original=new CharRow(1,"",0,"",1,0,raw.ToJsonString());
        string originalText=original.StateJson;
        var current=original;
        phase="original-deposit-attribute-subplan";
        foreach(var (bagSlot,cargoSlot,expected) in new[]{(9,0,0),(10,1,37),(11,2,100)}){
            string prior=current.StateJson;
            var saved=Candidate(current,true,bagSlot,cargoSlot,item);
            var durability=CharStore.GetDurability(saved);
            Need(current.StateJson==prior&&!durability.ContainsKey(bagSlot)&&
                CharStore.GetDurabilityFor(saved,(int)item,131072+cargoSlot)==expected&&
                (expected==100?!durability.ContainsKey(131072+cargoSlot):
                    durability.GetValueOrDefault(131072+cargoSlot,-1)==expected)&&
                durability[131079]==65&&CharStore.GetPersonalCargo(saved).Single(r=>r.Slot==7)==(7,item,1L));
            CargoDisplay(saved,cargoSlot,item,expected);
            CargoDisplay(saved,7,item,65);
            current=saved;
        }
        phase="original-withdraw-attribute-subplan";
        foreach(var (bagSlot,cargoSlot,expected) in new[]{(9,0,0),(10,1,37),(11,2,100)}){
            string prior=current.StateJson;
            var saved=Candidate(current,false,bagSlot,cargoSlot,item);
            var durability=CharStore.GetDurability(saved);
            Need(current.StateJson==prior&&!durability.ContainsKey(131072+cargoSlot)&&
                CharStore.GetDurabilityFor(saved,(int)item,bagSlot)==expected&&
                (expected==100?!durability.ContainsKey(bagSlot):durability.GetValueOrDefault(bagSlot,-1)==expected)&&
                durability[131079]==65&&CharStore.GetPersonalCargo(saved).Single(r=>r.Slot==7)==(7,item,1L));
            var bytes=Packets.UpdateItem14(bagSlot,item,1,CharStore.GetUnsealed(saved),durability);
            Need(bytes.Length==156&&BitConverter.ToUInt16(bytes,14)==expected);
            CargoDisplay(saved,7,item,65);
            current=saved;
        }
        Need(JsonNode.DeepEquals(JsonNode.Parse(current.StateJson),JsonNode.Parse(originalText)));
        phase="original-lock-preconditions-and-invalid-attribute-map";
        var lockState=JsonNode.Parse(originalText)!.AsObject();
        lockState["inventory_locks"]=new JsonObject{["9"]=true,["131072"]=true};
        Need(CharStore.LockedInBag(original with{StateJson=lockState.ToJsonString()},9)&&Locked(lockState,131072));
        var malformed=JsonNode.Parse(originalText)!.AsObject();
        malformed["durability"]=new JsonArray(1);
        Need(!(bool)attributes.Invoke(null,[original,malformed,new Dictionary<int,int>{[9]=131072}])!&&
            original.StateJson==originalText&&raw.ToJsonString()==originalText);
    }
    Console.WriteLine("CSHARP_ORDINARY_DURABLE_CHARM_CARGO_RULES_PASS templates=13 deposit-attribute-plans=39 withdraw-attribute-plans=39 lock-preconditions=26 invalid-map-reject=13 commits=0");
    return 0;
}catch{
    Console.WriteLine("CSHARP_ORDINARY_DURABLE_CHARM_CARGO_RULES_FAIL phase="+phase);
    return 1;
}
