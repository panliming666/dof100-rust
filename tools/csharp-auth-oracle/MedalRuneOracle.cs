using System.Reflection;
using System.Text.Json;
using System.Text.Json.Nodes;
using FreshRoot;

internal static class NativeMedalRuneOracle
{
    private const BindingFlags Private=BindingFlags.Instance|BindingFlags.NonPublic;
    internal const int Count=16;
    internal static object Metadata()=>new{Schema=1,SourceCommit="68d38fbd5e2a26e6cbef6a500325a27299ddac1f",Flags=MedalDaphne.Data.Value.Flags.Keys.Order().ToArray(),Gems=MedalDaphne.Data.Value.Gems.Keys.Order().ToArray(),HiddenFlags=Enumerable.Range(260923001,317).Where(id=>ModCatalog.HiddenFlag(id)).ToArray(),ModernTalismans=Enumerable.Range(400400000,1000).Where(id=>CharStore.IsTalisman(id)).ToArray()};
    internal static CharRow Row(CharRow prototype,int variant){
        var row=NativeAppearanceOracle.Row(prototype,variant==7?19:0);var state=JsonNode.Parse(row.StateJson)!.AsObject();
        foreach(string key in new[]{"medal_inventory","talisman_inventory","worn_talisman"})state.Remove(key);
        long flag=MedalDaphne.Data.Value.Flags.Keys.Where(id=>!ModCatalog.HiddenFlag(id)).Order().First();long gem=MedalDaphne.Data.Value.Gems.Keys.Order().First();
        long hidden=Enumerable.Range(260923001,317).First(id=>ModCatalog.HiddenFlag(id));
        var medals=new List<CharStore.MedalItem>();var stones=new List<CharStore.TalismanItem>();var worn=new List<CharStore.TalismanItem>();
        if(variant==1)medals.AddRange([new(55,flag,1,"0011223344556677",999),new(0,flag,1,"damaged",-3),new(111,gem,123),new(54,hidden,1),new(57,1,uint.MaxValue)]);
        if(variant is 2 or 3 or 7){long id=variant==3?hidden:flag;state["equipment"]!.AsArray().Add(new JsonArray(32,id));state["equipment_craft"]=JsonSerializer.SerializeToNode(new Dictionary<int,CharStore.CraftState>{{65568,new(id,Upgrade:12,Gems:"0011223344556677")}});}
        if(variant is 4 or 7)stones.AddRange([new(79,100400000,[1,2,3,4,5,6]),new(0,100400002,[]),new(80,100300000,[9]),new(319,100300001,[]),new(12,400400000,[5,4,3,2,1])]);
        if(variant is 5 or 7)worn.AddRange([new(36,100400000,[1,2,3,4,5]),new(34,100400002,[5,4]),new(35,100400617,[])]);
        if(variant is 6 or 7)stones.AddRange([new(328,100300009,[]),new(320,100300000,[]),new(324,100300004,[])]);
        if(variant>=8){state["inventory"]=JsonSerializer.SerializeToNode(new long[][]{[9,flag,variant==8?2:1],[65,gem,7],[177,1065,5]});
            if(variant==9)state["equipment_craft"]=JsonSerializer.SerializeToNode(new Dictionary<int,CharStore.CraftState>{{9,new(flag,Upgrade:20,Gems:"0011223344556677")}});
            if(variant==10){state["equipment_lock"]=new JsonObject{["9"]=true};state["durability"]=new JsonObject{["65"]=0};}
            if(variant==11)state["equipment_craft"]=JsonSerializer.SerializeToNode(new Dictionary<int,CharStore.CraftState>{{9,new(flag,Quality:1)},{65,new(gem)}});
            if(variant==12)medals.AddRange(Enumerable.Range(0,112).Select(slot=>new CharStore.MedalItem(slot,slot<56?flag:gem,1)));
            if(variant==13)medals.AddRange([new(0,flag,1),new(0,flag,1)]);
            if(variant==14){state["inventory"]!.AsArray()[0]=new JsonArray(9,flag,57);state["change_ability"]=new JsonObject{["65"]=new JsonArray(gem,1)};}
            if(variant==15){medals.Add(new(56,gem,3));state["unsealed"]=new JsonObject{["9"]=new JsonObject{["count"]=0}};}
        }
        if(medals.Count>0)state["medal_inventory"]=JsonSerializer.SerializeToNode(medals);
        if(stones.Count>0)state["talisman_inventory"]=JsonSerializer.SerializeToNode(stones);
        if(worn.Count>0)state["worn_talisman"]=JsonSerializer.SerializeToNode(worn);
        return row with{StateJson=state.ToJsonString()};
    }
    internal static async Task<object> Read(string connection,FileLog log,string output,CharRow prototype){
        var fixture=NativeGameOracle.PreviewStore(connection,log,Path.Combine(output,"medal-rune-preview"));NativeGuildOracle.Seed(fixture.Store,prototype,0);
        var game=new GameServer(fixture.Config,fixture.Store,log,new AuthPending());var cases=new List<object>();
        var commit=typeof(CharStore).GetMethod("CommitCharacterState",Private,null,[typeof(CharRow),typeof(string)],null)!;
        for(int variant=0;variant<Count;variant++){
            var input=Row(prototype,variant);var current=fixture.Store.ListCharacters(input.AccountId).Single();current=(CharRow)commit.Invoke(fixture.Store,[current,input.StateJson])!;
            var row=fixture.Store.MigrateMedals(current);using var stream=new MemoryStream();var s=new GameSession{Authed=true,Account=row.AccountId,Selected=row,Perks=SoloPerks.Legacy,Phase="Town",GamePort=10019,Stream=stream};
            byte[] Invoke(string name,params object[] extra)=>(byte[])typeof(GameServer).GetMethod(name,Private)!.Invoke(game,new object[]{s}.Concat(extra).ToArray())!;
            byte[] Static(string name,CharRow r)=>(byte[])typeof(GameServer).GetMethod(name,BindingFlags.Static|BindingFlags.NonPublic)!.Invoke(null,[r])!;
            byte[] Project(ushort op,byte[] body)=>(byte[])typeof(GameServer).GetMethod("ProjectCraftPacket",Private)!.Invoke(game,[s,(byte)0,op,body])!;
            var medal=CharStore.GetMedals(row).FirstOrDefault(i=>!ModCatalog.HiddenFlag(i.Item));var delta=Packets.UpdateItem14(medal?.Slot??0,medal?.Item??uint.MaxValue,medal?.Count??0);
            long now=DateTimeOffset.UtcNow.ToUnixTimeSeconds();
            cases.Add(new{Name=$"medal-rune-{variant}",Variant=variant,Now=now,Input=input,Row=row,AdventureLevel=fixture.Store.AdventureFor(row.AccountId).Level,Scene=Invoke("UserInfo637For",(byte)1,false),Town=Invoke("TownUserInfo549For"),Selected=Invoke("SelectedUserInfo549For"),Roster=Packets.Roster([row],50),Medals=Static("MedalInventory",row),Talismans=Static("TalismanInventory",row),Worn=Project(13,Packets.WornSnapshot13(row)),RawMedalUpdate=delta,MedalUpdate=Project(14,delta),WornUpdates=CharStore.GetWornTalismans(row).Select(t=>(byte[])typeof(GameServer).GetMethod("TalismanWorn14",BindingFlags.Static|BindingFlags.NonPublic)!.Invoke(null,[t])!).ToArray()});
        }
        await Task.CompletedTask;Console.WriteLine($"CSHARP_MEDAL_RUNE_SOURCE_PASS profiles={cases.Count} migration=actual bags=38,46 actor=worn,runes hidden=actual");return new{Metadata=Metadata(),Cases=cases};
    }
}
