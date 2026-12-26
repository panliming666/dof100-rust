using System.Text.Json;
using FreshRoot;

internal static class NativeSkinOracle
{
    internal static object[] Read(CharRow player,IEnumerable<CharRow> rows)
    {
        var cases=new List<object>();
        void Add(CharRow row,InstantEmotes? old){
            var previous=old is {Valid:true}?old:null;
            var packets=new List<object>();
            for(int kind=0;kind<=4;kind++){
                packets.Add(new{Opcode=1545,Body=SkinStorage.Warehouse(row,kind,previous)});
                packets.Add(new{Opcode=1546,Body=SkinStorage.Selection(row,kind,previous)});
            }
            cases.Add(new{Index=cases.Count,Row=row,Emotes=old,Packets=packets});
        }
        for(int index=0;index<6;index++){
            var state=System.Text.Json.Nodes.JsonNode.Parse(player.StateJson)!.AsObject();
            InstantEmotes? old=null;
            if(index==1)state["skin_choices_cn"]=JsonSerializer.SerializeToNode(new Dictionary<int,int[]>{{0,[20000,50000]},{1,[30000,0,30001,0,0,0,0,0,0,0]},{2,[1]},{3,[10029,0,10030,0]},{4,[0]}});
            if(index==2)state["skin_choices_cn"]=JsonSerializer.SerializeToNode(new Dictionary<int,int[]>{{0,[50000,20000]},{1,[int.MaxValue,0,0,0,0,0,0,0,0,0]},{2,[-1]},{3,[10029,-1,int.MaxValue,10030]},{4,[int.MaxValue]}});
            if(index==3)old=new([410000054,410000055,int.MaxValue],new(){{player.Id,[410000054,0,410000055,int.MaxValue]}});
            if(index==4)old=new([410000054,410000054],new(){{player.Id,[410000054,0,0,0]}});
            if(index==5)state["skin_choices_cn"]=JsonSerializer.SerializeToNode(new Dictionary<int,object>{{0,new[]{1}},{3,new object[]{10029,"bad",10030,0}}});
            var row=player with{StateJson=state.ToJsonString()};
            Add(row,old);
        }
        foreach(var row in rows.DistinctBy(r=>r.Job)){
            Add(row,null);
            int skill=row.Job switch{0 or 9=>33,11=>95,_=>0};
            if(skill!=0){
                var state=System.Text.Json.Nodes.JsonNode.Parse(row.StateJson)!.AsObject();
                var learned=state["skills"]!.Deserialize<List<int[]>>()!;learned.Add([skill,1,254]);
                state["skills"]=JsonSerializer.SerializeToNode(learned);Add(row with{StateJson=state.ToJsonString()},null);
            }
        }
        Console.WriteLine($"CSHARP_SKIN_SOURCE_PASS cases={cases.Count} catalog-and-choices=actual");
        return cases.ToArray();
    }
}
