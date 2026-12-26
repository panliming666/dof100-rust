using System.Text.Json;
using FreshRoot;

internal static class NativeWornOracle
{
    internal static object[] Read(IEnumerable<CharRow> rows,CharRow player)
    {
        var cases=new List<object>();
        void Add(CharRow row){
            var pets=PetInventory.Read(row);var weapon=CharStore.GetEquipment(row).FirstOrDefault(e=>e.EquipSlot==11);
            cases.Add(new{Row=row,Now=DateTimeOffset.UtcNow.ToUnixTimeSeconds(),Worn=Packets.WornSnapshot13(row),
                Weapon=Packets.WornUpdate14(12,11,weapon.ItemId,CharStore.GetUnsealed(row),CharStore.GetDurability(row)),
                PetBag=PetInventory.Bag(pets),PetDetails=PetInventory.Details(pets)});
        }
        foreach(var row in rows)Add(row);
        for(int index=0;index<6;index++){
            var state=System.Text.Json.Nodes.JsonNode.Parse(player.StateJson)!.AsObject();
            if(index is 1 or 2){
                string key=index==1?"65547":"11";
                state["unsealed"]=JsonSerializer.SerializeToNode(new Dictionary<string,object>{{key,new{count=3,ids=new[]{1,2,3},w1=new[]{10,20,30},w2=new[]{40,50,60}}}});
                state["durability"]=JsonSerializer.SerializeToNode(new Dictionary<string,int>{{"65547",index==1?0:-1}});
            }
            if(index==3)state["equipment"]=new System.Text.Json.Nodes.JsonArray();
            if(index>=4)state["ex_equip_slot_stat"]=32;
            if(index==4)state["pet_inventory"]=JsonSerializer.SerializeToNode(new[]{
                new PetItem(1000,400990651,101,"宠物😀",10,12345,75,2749454,2),
                new PetItem(1001,400990651,102,"外观",5,0,90),new PetItem(0,400990651,103,"背包宠物"),
                new PetItem(160,111,104),new PetItem(216,222,30),new PetItem(1027,333,105)});
            Add(player with{StateJson=state.ToJsonString()});
        }
        Console.WriteLine($"CSHARP_WORN_SOURCE_PASS cases={cases.Count} worn-and-pet-cache=actual");
        return cases.ToArray();
    }
}
