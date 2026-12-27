using System.Reflection;
using System.Text.Json;
using System.Text.Json.Nodes;
using FreshRoot;

internal static class NativeAccountCargoOracle
{
    private const BindingFlags Private=BindingFlags.Instance|BindingFlags.NonPublic;
    internal const int Count=16;
    private const string OtherAccount="account_cargo_other_owner";
    private static readonly string[] Stamps=["spirit_stone_cargo_week","raid_ticket_cargo_week","pc_room_cargo_day","special_item_cargo_week","monday_shop_cargo_week","cash_item_cargo_month"];
    private static readonly string[] Attributes=["unsealed","durability","equipment_craft","change_ability","adventure_item_expiry"];
    private static object File(CharStore store)=>typeof(CharStore).GetField("_file",Private)!.GetValue(store)!;
    private static object Property(CharStore store,string name)=>File(store).GetType().GetProperty(name)!.GetValue(File(store))!;
    internal static CharRow Row(CharRow prototype,int variant)
    {
        var row=NativeAppearanceOracle.Row(prototype,variant==6?19:0);
        var state=JsonNode.Parse(row.StateJson)!.AsObject();
        foreach(string key in Stamps)state.Remove(key);
        foreach(string key in new[]{"spirit_stone_inventory_week","raid_ticket_inventory_week","pc_room_inventory_day","special_item_inventory_week","monday_shop_inventory_week","cash_item_inventory_month","personal_cargo_items","medal_inventory","talisman_inventory","worn_talisman","adventure_item_expiry"})state.Remove(key);
        state["inventory"]=JsonSerializer.SerializeToNode(new long[][]{[9,101011020,1],[65,710,4],[177,1065,5]});
        state["personal_cargo_expansion_stage"]=variant==6?16:1;
        state["personal_cargo_items"]=JsonSerializer.SerializeToNode(new long[][]{[2,710,9],[0,101011020,1]});
        state["spirit_stone_cargo_week"]="19990101";
        foreach(string name in Attributes)state[name]??=new JsonObject();
        state["durability"]!["131072"]=1;
        state["equipment_craft"]!["131072"]=JsonSerializer.SerializeToNode(new CharStore.CraftState(101011020,Upgrade:1));
        state["change_ability"]!["131072"]=new JsonArray(101011020,9);
        state["unsealed"]!["131072"]=JsonSerializer.SerializeToNode(new{count=1,ids=new[]{9},w1=new[]{8},w2=new[]{7}});
        state["durability"]!["131071"]=7;state["durability"]!["196608"]=8;
        state["adventure_item_expiry"]!["9"]=new JsonArray(10302653,1);
        return row with{StateJson=state.ToJsonString()};
    }
    private static JsonObject Cargo(int variant)
    {
        var root=new JsonObject{["Capacity"]=999,["LegacyNote"]="preserve account archive"};
        if(variant==1)return new JsonObject();
        if(variant==2){root["Gold"]=null;root["Items"]=null;return root;}
        root["Gold"]=variant==4?-7L:variant==5?long.MaxValue:987654L;
        root["Items"]=JsonSerializer.SerializeToNode(new long[][]{[7,710,123],[0,101011020,1],[3,1065,5]});
        if(variant==5)root["Items"]=JsonSerializer.SerializeToNode(new long[][]{[239,710,7],[0,101011020,1],[8,1065,5]});
        var attrs=new JsonObject();
        attrs["unsealed"]=JsonSerializer.SerializeToNode(new Dictionary<string,object>{{"131072",new{count=3,ids=new[]{1,2,3},w1=new[]{10,20,30},w2=new[]{40,50,60}}}});
        attrs["durability"]=new JsonObject{["131072"]=0,["131071"]=99,["196608"]=99};
        attrs["equipment_craft"]=JsonSerializer.SerializeToNode(new Dictionary<int,CharStore.CraftState>{{131072,new(101011020,Upgrade:12,Quality:77,Myth:"0102030405",Gems:"0011223344556677",Emblems:[1,2],EnchantCard:2749454,EnchantStage:2,Forge:8)}});
        attrs["change_ability"]=new JsonObject{["131072"]=new JsonArray(101011020,0x03020104)};
        attrs["adventure_item_expiry"]=new JsonObject{["131072"]=new JsonArray(101011020,1),["9"]=new JsonArray(10302653,2)};
        root["Attributes"]=attrs;
        if(variant==7){attrs["durability"]![" +131073 "]=23;attrs["durability"]!["not-a-slot"]=44;attrs["durability"]!["196607"]=25;attrs["durability"]!["2147483648"]=3;}
        if(variant==8)root["Attributes"]=new JsonObject{["durability"]=new JsonObject{["131073"]=23,["131071"]=99,["196608"]=99},["change_ability"]=new JsonObject{["131075"]=new JsonArray(2,1)}};
        if(variant==9)root.Remove("Attributes");
        if(variant==10){root["Attributes"]=new JsonArray();foreach(string stamp in Stamps)root[stamp]=stamp==Stamps[0]?JsonValue.Create(true):stamp==Stamps[1]?JsonValue.Create(123):stamp==Stamps[2]?new JsonArray():new JsonObject();}
        if(variant is >=11 and <=14)
        {
            root["Items"]=JsonSerializer.SerializeToNode(new long[][]{[0,490020105,3],[1,10316036,2],[2,490706836,1],[3,10318088,1],[4,490710156,1],[5,490710134,1],[6,10302653,1],[7,490024545,7],[8,710,8]});
            var now=DateTimeOffset.UtcNow;
            string Period(string name)=>(string)typeof(CharStore).GetMethod(name,BindingFlags.Static|BindingFlags.NonPublic|BindingFlags.Public,null,[typeof(DateTimeOffset)],null)!.Invoke(null,[now])!;
            var current=new[]{Period("DungeonCountsWeek"),Period("RaidTicketWeek"),Period("FatigueDay"),Period("DungeonCountsWeek"),Period("ShopWeek"),Period("CashShopMonth")};
            var old=new[]{"20000106","20000101","20000101","20000106","20000103","200001"};
            var future=new[]{"20990101","20990103","20990101","20990101","20990105","209901"};
            for(int i=0;i<Stamps.Length;i++)root[Stamps[i]]=variant==11?current[i]:variant==12?old[i]:variant==13?future[i]:i==5?"000000":"00000000";
            long end=variant==12?now.ToUnixTimeSeconds()-30:now.ToUnixTimeSeconds()+3600;
            attrs["adventure_item_expiry"]=new JsonObject{["131078"]=new JsonArray(variant==14?2:10302653,end),["131079"]=new JsonArray(490024545,end)};
        }
        if(variant==15){attrs["equipment_craft"]!["131072"]=JsonSerializer.SerializeToNode(new CharStore.CraftState(101011020,Upgrade:9,Quality:99,GrowthUntil:DateTimeOffset.UtcNow.ToUnixTimeSeconds()-10,Fusion:new(10316033,null,null,null,"0102000000")));}
        return root;
    }
    private static int Capacity(int variant)=>variant switch{0 or 1=>0,2=>1,3=>8,4=>-1,5=>240,6=>32,7=>65536,_=>24};
    internal static CharRow Seed(CharStore store,CharRow prototype,int variant)
    {
        if(variant is <0 or >=Count)throw new ArgumentOutOfRangeException(nameof(variant));
        var row=Row(prototype,variant);var old=File(store);var next=old.GetType().GetMethod("StageRoster")!.Invoke(old,null)!;
        var items=new Dictionary<string,string>((Dictionary<string,string>)Property(store,"AccountCargoItems"));
        var capacities=new Dictionary<string,int>((Dictionary<string,int>)Property(store,"AccountCargoCapacity"));
        if(variant==0){items.Remove(row.AccountId);capacities.Remove(row.AccountId);}else{items[row.AccountId]=Cargo(variant).ToJsonString();capacities[row.AccountId]=Capacity(variant);}
        items[OtherAccount]=new JsonObject{["Gold"]=7,["Items"]=new JsonArray(new JsonArray(0,9999,456)),["Attributes"]=new JsonObject{["durability"]=new JsonObject{["131072"]=98}}}.ToJsonString();capacities[OtherAccount]=99;
        next.GetType().GetProperty("AccountCargoItems")!.SetValue(next,items);next.GetType().GetProperty("AccountCargoCapacity")!.SetValue(next,capacities);
        var characters=((List<CharRow>)Property(store,"Characters")).Select(r=>r.Id==row.Id&&r.AccountId==row.AccountId?row:r).ToList();
        next.GetType().GetProperty("Characters")!.SetValue(next,characters);
        typeof(CharStore).GetMethod("SaveFile",Private)!.Invoke(store,[next]);return row;
    }
    private static JsonElement Globals(CharStore store)=>JsonSerializer.SerializeToElement(new{AccountCargoItems=Property(store,"AccountCargoItems"),AccountCargoCapacity=Property(store,"AccountCargoCapacity")});
    internal static async Task<object> Read(string connection,FileLog log,string output,CharRow prototype)
    {
        var fixture=NativeGameOracle.PreviewStore(connection,log,Path.Combine(output,"account-cargo-preview"));NativeGuildOracle.Seed(fixture.Store,prototype,0);
        var cases=new List<object>();
        for(int variant=0;variant<Count;variant++)
        {
            var owner=Seed(fixture.Store,prototype,variant);var before=Globals(fixture.Store);var snapshot=fixture.Store.AccountCargoSnapshot(owner.AccountId);
            var virtualRow=CharStore.AccountCargoVirtual(owner,snapshot);var second=owner with{Id=99,Slot=1,Name="同账号另一角色",StateJson="{\"personal_cargo_expansion_stage\":16,\"personal_cargo_items\":[[0,1,77]],\"durability\":{\"131072\":9,\"65547\":8},\"inventory\":[[65,710,99]]}"};
            long now=DateTimeOffset.UtcNow.ToUnixTimeSeconds();
            cases.Add(new{Name=$"account-cargo-{variant}",Variant=variant,Now=now,Owner=owner,Globals=before,Snapshot=snapshot,Virtual=virtualRow,Rows=CharStore.GetPersonalCargo(virtualRow).Select(i=>new long[]{i.Slot,i.ItemId,i.Count}).ToArray(),Body=Packets.AccountCargoItems13(owner,snapshot),SecondOwner=second,SecondVirtual=CharStore.AccountCargoVirtual(second,snapshot),SecondBody=Packets.AccountCargoItems13(second,snapshot),OtherSnapshot=fixture.Store.AccountCargoSnapshot(OtherAccount),AfterGlobals=Globals(fixture.Store)});
        }
        var capacityCases=new List<object>();var clean=Row(prototype,0);
        foreach(int capacity in new[]{int.MinValue,-1,0,1,8,16,24,32,240,65535,65536,int.MaxValue})foreach(long gold in new[]{long.MinValue,-1L,0L,4294967295L,4294967296L,long.MaxValue})
        {
            var snapshot=new JsonObject{["Capacity"]=capacity,["Gold"]=gold,["Items"]=new JsonArray()};capacityCases.Add(new{Owner=clean,Snapshot=snapshot,Now=DateTimeOffset.UtcNow.ToUnixTimeSeconds(),Body=Packets.AccountCargoItems13(clean,snapshot)});
        }
        var failures=new List<object>();var saved=(Dictionary<string,string>)Property(fixture.Store,"AccountCargoItems");
        foreach(string raw in new[]{"[]","null","{","42","\"text\""})
        {
            var replacement=new Dictionary<string,string>(saved){[prototype.AccountId]=raw};File(fixture.Store).GetType().GetProperty("AccountCargoItems")!.SetValue(File(fixture.Store),replacement);
            bool rejected=false;try{fixture.Store.AccountCargoSnapshot(prototype.AccountId);}catch(Exception){rejected=true;}
            failures.Add(new{Globals=Globals(fixture.Store),Account=prototype.AccountId,Rejected=rejected});
        }
        File(fixture.Store).GetType().GetProperty("AccountCargoItems")!.SetValue(File(fixture.Store),saved);
        await Task.CompletedTask;Console.WriteLine($"CSHARP_ACCOUNT_CARGO_SOURCE_PASS profiles={cases.Count} capacity-gold={capacityCases.Count} malformed={failures.Count} snapshot=actual virtual=actual packet=actual isolation=owners,roles");
        return new{Cases=cases,CapacityCases=capacityCases,Failures=failures,Attributes=Attributes,Stamps=Stamps};
    }
}
