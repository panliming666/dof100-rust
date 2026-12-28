// Fixed source pure display comparison. Existing controlled ordinary held
// rows only; no store, repair, consumption, equipment move or grant.
using System.Text.Json.Nodes;
using FreshRoot;

const string Pin="68d38fbd5e2a26e6cbef6a500325a27299ddac1f";
string phase="source-pin";
void Need(bool ok){if(!ok)throw new InvalidDataException();}
try{
    Need(args.Length==0&&Environment.GetEnvironmentVariable("SOURCE_COMMIT")==Pin);
    const long gear=10401,title=400330062,stock=1107;
    int maximum=RepairCatalog.MaxDurability((int)gear);
    phase="ordinary-metadata";
    Need(maximum>1&&maximum<=ushort.MaxValue&&CharStore.CategoryRange(gear)==(9,64)&&
        CharStore.CategoryRange(title)==(9,64)&&CharStore.CategoryRange(stock)==(65,120)&&
        CharStore.SeparateCopies(gear)&&CharStore.SeparateCopies(title)&&
        RepairCatalog.MaxDurability((int)title)==0&&RepairCatalog.MaxDurability((int)stock)==0&&
        CharStore.VoucherDays(gear)==0&&CharStore.VoucherDays(title)==0&&CharStore.VoucherDays(stock)==0);
    ulong digest=14695981039346656037UL;
    foreach(int? recorded in new int?[]{null,0,maximum/2}){
        phase="ordinary-quickbar-getter";
        var state=new JsonObject{
            ["inventory_expansion_stage"]=0,
            ["inventory"]=new JsonArray(new JsonArray(8,stock,3),new JsonArray(3,gear,1),
                new JsonArray(65,stock,2),new JsonArray(4,title,1))
        };
        if(recorded.HasValue)state["durability"]=new JsonObject{["3"]=recorded.Value};
        string original=state.ToJsonString();
        var row=new CharRow(1,"",0,"",1,0,original);
        Need(CharStore.AllowedBagPosition(row,gear,3)&&CharStore.AllowedBagPosition(row,title,4)&&
             CharStore.AllowedBagPosition(row,stock,8));
        // Original GameServer.SendQuickbarReconcileAsync uses GetInventory,
        // then its ordinary slot ordering, then UpdateItem14 without maps.
        var quick=CharStore.GetInventory(row).Where(x=>x.Slot>=3&&x.Slot<=8).OrderBy(x=>x.Slot).ToArray();
        Need(quick.SequenceEqual(new[]{(3,gear,1L),(4,title,1L),(8,stock,3L)}));
        var actual=CharStore.GetDurability(row);
        Need(recorded.HasValue?actual.TryGetValue(3,out int saved)&&saved==recorded.Value:!actual.ContainsKey(3));
        phase="original-quickbar-wire";
        foreach(var (slot,item,count) in quick){
            byte[] body=Packets.UpdateItem14(slot,item,count);
            Need(body.Length==156&&body[0]==0&&body[1]==1&&body[2]==0&&
                 BitConverter.ToUInt16(body,3)==slot&&BitConverter.ToUInt32(body,5)==item&&
                 BitConverter.ToUInt32(body,9)==count&&BitConverter.ToUInt16(body,14)==(slot==3?maximum:0));
            foreach(byte b in body)digest=unchecked((digest^b)*1099511628211UL);
        }
        Need(row.StateJson==original&&state.ToJsonString()==original);
    }
    Console.WriteLine($"CSHARP_ORDINARY_QUICKBAR_DISPLAY_PASS templates=3 cases=3 rows=9 repair-max={maximum} aggregate={digest:x16} writes=0");
    return 0;
}catch{
    Console.WriteLine("CSHARP_ORDINARY_QUICKBAR_DISPLAY_FAIL phase="+phase);
    return 1;
}
