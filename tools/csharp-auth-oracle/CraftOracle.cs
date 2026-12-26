using System.Reflection;
using System.Text.Json;
using System.Text.Json.Nodes;
using FreshRoot;

internal static class NativeCraftOracle
{
    private const BindingFlags Private=BindingFlags.Instance|BindingFlags.NonPublic;
    private static readonly uint[] ConditionalCards=[0,490714347,490716493,490718031,490718032,490718033,490718034,490718055,490718056,490718057,490718058,490718645,490718646];
    internal static object Metadata()=>new{Schema=1,SourceCommit="68d38fbd5e2a26e6cbef6a500325a27299ddac1f",Default=new CharStore.CraftState(0),Groups=NativeFusionCandidates.Items.ToDictionary(id=>id,AmalgamationCN.Group),Cards=ConditionalCards.ToDictionary(id=>id,ModCatalog.ShowCard)};
    internal static CharRow Row(CharRow prototype,int variant){
        int mode=variant==32?22:variant;
        var row=NativeAppearanceOracle.Row(prototype,mode==22?19:0);var state=JsonNode.Parse(row.StateJson)!.AsObject();state.Remove("equipment_craft");state.Remove("change_ability");row=row with{StateJson=state.ToJsonString()};
        var weapon=CharStore.GetEquipment(row).First(e=>e.EquipSlot==11);long bagItem=101011020;
        state["inventory"]=JsonSerializer.SerializeToNode(new long[][]{[9,bagItem,1],[65,710,5],[177,1065,5]});
        if(variant==0){state["equipment_craft"]=new JsonObject();state["change_ability"]=new JsonObject();return row with{StateJson=state.ToJsonString()};}
        long now=DateTimeOffset.UtcNow.ToUnixTimeSeconds();var craft=new CharStore.CraftState(weapon.ItemId);
        craft=mode switch {
            1=>craft with{Upgrade=15},2=>craft with{Type=1,Value=12345},3=>craft with{Type=128,Value=65000},
            4=>craft with{Quality=uint.MaxValue},5=>craft with{EnchantCard=2749454,EnchantStage=2},6=>craft with{EnchantCard=490714347,EnchantStage=7},7=>craft with{EnchantCard=0,EnchantStage=9},
            8=>craft with{Myth="0102030405"},9=>craft with{Gems="0011223344556677"},10=>craft with{Emblems=[1,20,300,4000]},
            11=>craft with{Forge=8,GrowthUntil=now+3600,NoDisassembly=true,NoEpicExchange=true,Inherited=true,BoundByWear=true},
            12=>craft with{GrowthUntil=now-10},13=>craft with{GrowthUntil=uint.MaxValue},
            14=>craft with{Fusion=new(10316033,null,17,"preserved","0102000000")},
            15=>craft with{PurifiedSoul=true,Fusion=new(100100843,new(100100843,PurifiedSoul:true),17,"preserved","0000000000")},
            16=>craft with{Fusion=new(10319954,null,null,null,"1211000000")},17=>craft with{Fusion=new(400150171,null,null,null,"0300000000")},
            18=>craft with{PurifiedSoul=true,Fusion=new(10316033,null,null,null,"0000000000")},
            19=>craft with{Fusion=new(100100843,new(2,Fusion:new(10316033,null,null,null,"0101000000")),null,null,"0000000000")},
            21=>craft with{Item=2,Quality=314,Upgrade=13,Emblems=[5,6]},
            22=>craft with{Quality=50,Upgrade=12,Type=3,Value=99,EnchantCard=2749454,EnchantStage=2,Emblems=[1,2],Myth="0102030405",PurifiedSoul=true,Fusion=new(10316033,null,null,null,"0102000000")},
            23=>craft with{Gems="invalid",Myth="short",Forge=255,PrivilegeLease=2,Reinforce11=4,Reinforce12=5},
            >=24=>craft with{Type=new[]{-1,0,1,127,128,255,256,int.MaxValue}[variant-24],Value=-1,Upgrade=variant==24?-1:256},_=>craft
        };
        var entries=new Dictionary<int,CharStore.CraftState>{{65547,craft},{9,craft with{Item=variant==21?2:bagItem}}};
        if(variant==23){var armor=CharStore.GetEquipment(row).First(e=>e.EquipSlot==12);entries[65536+armor.EquipSlot]=craft with{Item=armor.ItemId,Quality=75,Upgrade=7};}
        state["equipment_craft"]=JsonSerializer.SerializeToNode(entries);
        if(mode is 20 or 21 or 22)state["change_ability"]=JsonSerializer.SerializeToNode(new Dictionary<int,uint[]>{{65547,[variant==21?2:weapon.ItemId,uint.MaxValue]},{9,[(uint)bagItem,0x03020104]},{777,[0,1]}});
        if(variant==32){state["inventory"]!.AsArray().Add(new JsonArray(66,GuildCN.Potion,2));state["inventory"]!.AsArray().Add(new JsonArray(67,490016162,5));}
        return row with{StateJson=state.ToJsonString()};
    }
    internal static async Task<object> Read(string connection,FileLog log,string output,CharRow prototype){
        var fixture=NativeGameOracle.PreviewStore(connection,log,Path.Combine(output,"craft-preview"));NativeGuildOracle.Seed(fixture.Store,prototype,0);
        var game=new GameServer(fixture.Config,fixture.Store,log,new AuthPending());var cases=new List<object>();
        for(int variant=0;variant<33;variant++){
            var row=Row(prototype,variant);using var stream=new MemoryStream();var s=new GameSession{Authed=true,Account=row.AccountId,Selected=row,Perks=SoloPerks.Legacy,Phase="Town",GamePort=10019,Stream=stream};
            byte[] Invoke(string name,params object[] extra)=>(byte[])typeof(GameServer).GetMethod(name,Private)!.Invoke(game,new object[]{s}.Concat(extra).ToArray())!;
            byte[] Project(ushort op,byte[] body)=>(byte[])typeof(GameServer).GetMethod("ProjectCraftPacket",Private)!.Invoke(game,[s,(byte)0,op,body])!;
            long now=DateTimeOffset.UtcNow.ToUnixTimeSeconds();var scene=Invoke("UserInfo637For",(byte)1,false);var town=Invoke("TownUserInfo549For");var selected=Invoke("SelectedUserInfo549For");
            var main=Packets.ItemMain13Town((uint)CharStore.GetGold(row),CharStore.GetInventory(row),(ushort)CharStore.GetExpansionExtraSlots(row),CharStore.GetUnsealed(row),CharStore.GetDurability(row));
            var worn=Packets.WornSnapshot13(row);var weapon=CharStore.GetEquipment(row).FirstOrDefault(e=>e.EquipSlot==11);var update=Packets.WornUpdate14(12,11,weapon.ItemId,CharStore.GetUnsealed(row),CharStore.GetDurability(row));
            var left=CharStore.GetCraftState(row);var right=CharStore.GetCraftState(row);
            cases.Add(new{Name=$"craft-{variant}",Variant=variant,Now=now,Row=row,AdventureLevel=fixture.Store.AdventureFor(row.AccountId).Level,Scene=scene,Town=town,Selected=selected,Roster=Packets.Roster([row],50),RawMain=main,Main=Project(13,main),RawWorn=worn,Worn=Project(13,worn),RawWeapon=update,Weapon=Project(14,update),State=left,ReparsedDiffers=left.Keys.ToDictionary(k=>k,k=>left[k]!=right[k]),Abilities=CharStore.GetChangeAbility(row)});
        }
        await Task.CompletedTask;
        Console.WriteLine($"CSHARP_CRAFT_DISPLAY_SOURCE_PASS profiles={cases.Count} groups={NativeFusionCandidates.Items.Length} actor=actual projection=actual growth=visible-only metadata=preserved");
        return new{Metadata=Metadata(),Cases=cases};
    }
}
