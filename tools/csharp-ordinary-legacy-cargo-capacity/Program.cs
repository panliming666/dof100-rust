// Detached prior normal held inventory read proof. No store or mutation.
using System.Reflection;
using System.Text.Json.Nodes;
using FreshRoot;
const string Pin="68d38fbd5e2a26e6cbef6a500325a27299ddac1f";
const BindingFlags Private=BindingFlags.Static|BindingFlags.NonPublic;
string phase="source-pin";
void Need(bool ok){if(!ok)throw new InvalidDataException();}
T Read<T>(string name,long item)=>(T)typeof(CharStore).GetMethod(name,Private)!.Invoke(null,[item])!;
try{
    Need(args.Length==0&&Environment.GetEnvironmentVariable("SOURCE_COMMIT")==Pin);
    ulong digest=14695981039346656037UL;
    foreach(long item in new long[]{8474,1107,1113,8}){
        phase="ordinary-existing-item";
        Need(CharStore.CategoryRange(item)==(65,120)&&
             !CharStore.SeparateCopies(item)&&!CharStore.IsKnownEquipment(item)&&
             Read<long>("StackCapacity",item)==int.MaxValue&&CharStore.VoucherDays(item)==0&&
             !Read<bool>("SharedStone",item)&&!Read<bool>("RaidWeeklyItem",item)&&
             !CharStore.DailyShopItem(item)&&!CharStore.SpecialWeekly(item)&&
             !CharStore.MondayCashItem(item)&&!CharStore.MonthlyCashItem(item)&&
             item!=CharStore.SpiritStone);
        phase="old-row-display";
        var state=new JsonObject{
            ["inventory_expansion_stage"]=0,
            ["personal_cargo_expansion_stage"]=0,
            ["inventory"]=new JsonArray(new JsonArray(65,item,1)),
            ["personal_cargo_items"]=new JsonArray(new JsonArray(8,item,2),new JsonArray(7,item,3))
        };
        string original=state.ToJsonString();
        var row=new CharRow(1,"",0,"",1,0,original);
        int capacity=CharStore.GetCargoCapacity(row);
        var cargo=CharStore.GetPersonalCargo(row);
        Need(capacity==8&&cargo.SequenceEqual(new[]{(8,item,2L),(7,item,3L)})&&
             CharStore.GetInventory(row).SequenceEqual(new[]{(65,item,1L)})&&
             cargo.Count(x=>x.Slot>=0&&x.Slot<capacity)==1&&cargo.Count(x=>x.Slot>=capacity)==1);
        byte[] body=Packets.PersonalCargo13(row);
        Need(body.Length>6&&body[0]==2&&body[1]==8&&body[2]==0&&body[3]==2&&body[4]==0&&
             body[^1]==0&&body.SequenceEqual(Packets.PersonalCargo13(row))&&
             row.StateJson==original&&state.ToJsonString()==original);
        foreach(byte b in body)digest=unchecked((digest^b)*1099511628211UL);
    }
    Console.WriteLine($"CSHARP_ORDINARY_LEGACY_CARGO_CAPACITY_PASS templates=4 visible=8 capacity-excess=4 repeat-identity=4 aggregate={digest:x16} commits=0");
    return 0;
}catch{
    Console.WriteLine("CSHARP_ORDINARY_LEGACY_CARGO_CAPACITY_FAIL phase="+phase);
    return 1;
}
