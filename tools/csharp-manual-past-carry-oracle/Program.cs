using FreshRoot;
using System.Reflection;
using System.Text.Json;
using System.Text.Json.Nodes;
using System.Text.RegularExpressions;

// Read-only evidence on the original #512 synthetic owner actual C1449
// observations. No database connection, store mutation, fixture seed, remote
// actor, or alternate reward path is available here.
const BindingFlags StaticPrivate=BindingFlags.Static|BindingFlags.NonPublic;
string phase="arguments";
try
{
    if(args.Length!=2 || Path.GetFullPath(args[0])==Path.GetFullPath(args[1]))
        throw new InvalidDataException("Private input and output required");
    phase="pins";
    using var source=JsonDocument.Parse(File.ReadAllBytes(args[0]));
    var root=source.RootElement;
    var owner=Environment.GetEnvironmentVariable("CN100_TEST_GAME_OWNER")!;
    var rust=Environment.GetEnvironmentVariable("RUST_COMMIT")!;
    const string pin="fd72e69992bcdf9cf46257469944832420df8a28";
    if(root.GetProperty("SourceCommit").GetString()!=pin ||
       Environment.GetEnvironmentVariable("SOURCE_COMMIT")!=pin ||
       root.GetProperty("RustCommit").GetString()!=rust ||
       !Regex.IsMatch(rust,"^[a-f0-9]{40}$") ||
       root.GetProperty("Owner").GetString()!=owner ||
       !Regex.IsMatch(owner,"^fixture_[0-9a-f]{12}$") ||
       !root.GetProperty("Complete").GetBoolean() ||
       !root.GetProperty("ControlledLevelOnly").GetBoolean() ||
       !root.GetProperty("ManualPastQuest").GetBoolean() ||
       root.GetProperty("ActualFactionBranch").GetUInt32()!=3870 ||
       root.GetProperty("ActiveBoardQuest").GetBoolean())
        throw new InvalidDataException("Original pinned actual source");
    phase="metadata";
    // Original runtime fixed transfer table, never a client-supplied item list.
    var table=((uint Quest,long Item,int Amount)[])typeof(LevelStory)
        .GetField("Transfers",StaticPrivate)!.GetValue(null)!;
    var groups=table.GroupBy(t=>t.Item).ToArray();
    if(table.Length!=61 || groups.Length!=25 || CharStore.AirshipItem!=10312154 ||
       groups.Any(g=>g.Key==CharStore.AirshipItem))
        throw new InvalidDataException("Fixed original transfers");
    T Read<T>(string name,long item)=>(T)typeof(CharStore)
        .GetMethod(name,StaticPrivate,null,[typeof(long)],null)!.Invoke(null,[item])!;
    var metadata=new List<object>();
    foreach(long item in groups.Select(g=>g.Key).Append(CharStore.AirshipItem))
    {
        var range=CharStore.CategoryRange(item);
        bool mod=ModCatalog.Data.StackLimits.ContainsKey(item);
        long cap=Read<long>("StackCapacity",item);
        bool separate=CharStore.SeparateCopies(item);
        bool rune=CharStore.IsRune(item), talisman=CharStore.IsTalisman(item);
        bool gear=QuestRewards.IsEquipment(item)||EquipmentMetadata.WornSlot(item)>=0;
        int durability=RepairCatalog.MaxDurability(checked((int)item));
        int rarity=EquipmentMetadata.Rarity(item);
        int voucher=CharStore.VoucherDays(item);
        bool shared=Read<bool>("SharedStone",item);
        bool weekly=Read<bool>("RaidWeeklyItem",item)||CharStore.SpecialWeekly(item)||CharStore.MondayCashItem(item);
        bool daily=CharStore.DailyShopItem(item),monthly=CharStore.MonthlyCashItem(item);
        if(range!=(item==CharStore.AirshipItem?(65,120):(177,232)) ||
           mod || cap!=int.MaxValue || separate || rune || talisman || gear || durability!=0 || rarity==7 ||
           voucher!=0 || shared || weekly || daily || monthly ||
           CharStore.FixedCubeSlot(item)>=0 || item==CharStore.SpiritStone)
            throw new InvalidDataException("Unsupported source transfer metadata");
        metadata.Add(new{Item=item,Start=range.Start,End=range.End,Capacity=cap,SeparateCopies=separate,
            Rune=rune,Talisman=talisman,Gear=gear,Durability=durability,Rarity=rarity,VoucherDays=voucher,
            SharedStone=shared,Weekly=weekly,Daily=daily,Monthly=monthly,CustomStackLimit=mod});
    }

    phase="source-case";
    var observations=new List<object>();
    CharRow Row(JsonElement snapshot)
    {
        var chars=snapshot.GetProperty("Characters").EnumerateArray().ToArray();
        if(chars.Length!=1)throw new InvalidDataException("One original owner");
        var row=JsonSerializer.Deserialize<CharRow>(chars[0].GetString()!)!;
        if(row.AccountId!=owner || row.Level!=96 || row.Job!=0 || CharStore.GetGrowType(row)!=0)
            throw new InvalidDataException("Original controlled level owner");
        return row;
    }
    foreach(string label in new[]{"partial-skip","past-skip"})
    {
        phase="case-shape";
        var observed=root.GetProperty("Cases").EnumerateArray().Single(c=>c.GetProperty("Label").GetString()==label);
        if(observed.GetProperty("Opcode").GetUInt16()!=1449 ||
           !observed.GetProperty("Saved").GetBoolean() ||
           observed.GetProperty("Body").GetString()!="" ||
           observed.GetProperty("After").GetProperty("Revision").GetInt64()!=observed.GetProperty("Before").GetProperty("Revision").GetInt64()+1)
            throw new InvalidDataException("Actual original atomic C1449 save");
        var before=Row(observed.GetProperty("Before"));
        var after=Row(observed.GetProperty("After"));
        if(before.Id!=after.Id)throw new InvalidDataException("Same actor");
        phase="carry-algebra";
        var previous=CharStore.GetCompletedQuests(before).ToHashSet();
        var added=PastQuests.Plan(before).Where(id=>!previous.Contains(id)).ToHashSet();
        if(added.Count==0)throw new InvalidDataException("Original planned actual save");
        var done=previous.Concat(added).ToHashSet();
        foreach(uint id in added){uint flag=LevelStory.SceneFlag(id);if(flag!=0)done.Add(flag);}
        var bag=CharStore.GetInventory(before);
        if(bag.Select(i=>i.Slot).Distinct().Count()!=bag.Count)
            throw new InvalidDataException("Canonical source case");
        var expectedCarry=new List<(long Item,long Count)>();
        foreach(var token in groups)
        {
            int earned=token.Where(t=>added.Contains(t.Quest)).Sum(t=>t.Amount);
            if(earned<=0)continue;
            int due=token.Where(t=>done.Contains(t.Quest)).Sum(t=>t.Amount);
            long held=bag.Where(i=>i.ItemId==token.Key).Sum(i=>i.Count);
            long count=Math.Min(earned,due-held);
            if(count>0)expectedCarry.Add((token.Key,count));
        }
        if(added.Contains(12121)&&!bag.Any(i=>i.ItemId==CharStore.AirshipItem))expectedCarry.Add((CharStore.AirshipItem,1));
        var actualCarry=LevelStory.CarryForward(before,done,added);
        if(!actualCarry.SequenceEqual(expectedCarry) ||
           (label=="partial-skip"?(added.Contains(12121)||actualCarry.Any(i=>i.Item==CharStore.AirshipItem)):
           (!added.Contains(12121)||!added.Contains(12122)||!actualCarry.Any(i=>i.Item==CharStore.AirshipItem&&i.Count==1))))
            throw new InvalidDataException("Original signed carry, no alternate grant");
        phase="source-placement";
        // Run the actual source pure placement and receipt writer on a
        // copied source bag. No output is installed into any real store.
        var placement=new List<object>();
        foreach(var carry in actualCarry)
        {
            var tab=CharStore.BagRange(before,carry.Item);
            if(!CharStore.PlaceInBag(before,bag,carry.Item,carry.Count,out var receipt) ||
               CharStore.LockedInBag(before,receipt.Slot) ||
               !CharStore.AllowedBagPosition(before,carry.Item,receipt.Slot))
                throw new InvalidDataException("Original receipt placement");
            placement.Add(new{carry.Item,carry.Count,receipt.Slot,receipt.IsNew,ResultCount=receipt.Count,tab.Start,tab.End});
        }
        string state=before.StateJson;
        if(actualCarry.Count>0)state=CharStore.WriteReceivedItems(before,state,bag)
            ??throw new InvalidDataException("Source receipt writer");
        var written=before with{StateJson=state};
        if(!CharStore.GetInventory(written).OrderBy(i=>i.Slot).SequenceEqual(CharStore.GetInventory(after).OrderBy(i=>i.Slot)))
            throw new InvalidDataException("Exact physical source inventory");
        phase="source-projection";
        var active=PastQuests.RetainedActive(before,done).ToList();
        active.RemoveAll(id=>EpicQuests.IsSubOfCompletedParent(id,done));
        EpicQuests.AddNextSteps(active,done);
        var expected=JsonNode.Parse(state)!.AsObject();
        foreach(string key in new[]{"npc_quest_ready","epic_hunt_counts","quest_hunt_ready","wisdom_map_ready","quest_clear_counts"})
            if(expected[key] is JsonObject values)
                foreach(uint id in added)values.Remove(id.ToString());
        if(added.Contains(CharStore.BoardAirshipQuest))expected.Remove("quest_airship_used");
        expected["accepted_quests"]=JsonSerializer.SerializeToNode(active);
        expected["completed_quests"]=JsonSerializer.SerializeToNode(done.Order().ToArray());
        if(!JsonNode.DeepEquals(expected,JsonNode.Parse(after.StateJson)))
            throw new InvalidDataException("Exact physical source role projection");
        // Also prove repeat planner results no old skips, without running a
        // positive synthetic operation. Original actual faction selects
        // new work only after the intervening real source quest completion.
        var repeat=PastQuests.Plan(after);
        if(repeat.Any(id=>done.Contains(id)))
            throw new InvalidDataException("Already completed task replanned");
        observations.Add(new{Label=label,Added=added.Order().ToArray(),Carry=actualCarry.Select(c=>new{c.Item,c.Count}).ToArray(),Placement=placement,RepeatIds=repeat,ExactRole=true,ExactBag=true});
    }
    phase="evidence";
    File.WriteAllBytes(args[1],JsonSerializer.SerializeToUtf8Bytes(new{SourceCommit=pin,RustCommit=rust,Owner=owner,TransferRows=table.Select(t=>new{t.Quest,t.Item,t.Amount}),Metadata=metadata,Observations=observations,Complete=true}));
    Console.WriteLine("CSHARP_MANUAL_PAST_CARRY_PASS items=26 transfers=61 groups=25 exact-role=2 exact-bag=2 custom-cap=0 timed=0 separate=0");
}
catch(Exception ex)
{
    string kind=ex.GetType().Name.ToLowerInvariant();
    if(kind is not ("invaliddataexception" or "argumentexception" or "targetinvocationexception" or "nullreferenceexception" or "invalidoperationexception" or "ioexception" or "jsonexception" or "typeinitializationexception"))kind="other";
    Console.WriteLine($"CSHARP_MANUAL_PAST_CARRY_FAIL phase={phase} kind={kind}");
    Environment.ExitCode=1;
}
