// Fixed-source pure rules for the original individually held durable charm
// records. Only detached read/position plans; never grant, equip, repair,
// activate, exchange, use, or commit an item or a character.
using System.Reflection;
using System.Text.Json.Nodes;
using FreshRoot;

const string Pin="68d38fbd5e2a26e6cbef6a500325a27299ddac1f";
const BindingFlags Private=BindingFlags.Static|BindingFlags.NonPublic;
string phase="source-pin";
void Need(bool ok){if(!ok)throw new InvalidDataException();}
T Read<T>(string name,long item)=>(T)typeof(CharStore).GetMethod(name,Private)!.Invoke(null,[item])!;
void Unrelated(CharRow before,CharRow after){
    Need((before with{StateJson=after.StateJson})==after);
    var a=JsonNode.Parse(before.StateJson)!.AsObject();
    var b=JsonNode.Parse(after.StateJson)!.AsObject();
    foreach(string key in new[]{"inventory","durability"}){a.Remove(key);b.Remove(key);}
    Need(JsonNode.DeepEquals(a,b));
}
void BagDurability(CharRow row,int slot,long item,int expected){
    Need(CharStore.GetInventory(row).Single(x=>x.Slot==slot)==(slot,item,1L)&&
        CharStore.GetDurabilityFor(row,(int)item,slot)==expected);
    var bytes=Packets.UpdateItem14(slot,item,1,CharStore.GetUnsealed(row),CharStore.GetDurability(row));
    Need(bytes.Length==156&&BitConverter.ToUInt16(bytes,3)==slot&&
        BitConverter.ToUInt32(bytes,5)==item&&BitConverter.ToUInt32(bytes,9)==1&&
        BitConverter.ToUInt16(bytes,14)==expected);
}
try{
    Need(args.Length==0&&Environment.GetEnvironmentVariable("SOURCE_COMMIT")==Pin);
    long[] items=[400360007,400360011,400360012,400360018,400360019,400360020,400360021,400360022,400360023,400360024,400360025,400360026,400360027];
    foreach(long item in items){
        phase="ordinary-durable-instance-metadata";
        Need(GiftCatalog.IsNativeCharm(item)&&EquipmentMetadata.WornSlot(item)==-1&&
            CharStore.WornSlotForEquipment(item)==-1&&EquipmentMetadata.Level(item)==1&&
            EquipmentMetadata.Rarity(item)==2&&RepairCatalog.MaxDurability((int)item)==100&&
            RepairCatalog.IsRepairable((int)item)&&CharStore.CategoryRange(item)==(9,64)&&
            CharStore.SeparateCopies(item)&&CharStore.VoucherDays(item)==0&&
            !Read<bool>("SharedStone",item)&&item!=CharStore.SpiritStone&&
            !Read<bool>("RaidWeeklyItem",item)&&!CharStore.DailyShopItem(item)&&
            !CharStore.SpecialWeekly(item)&&!CharStore.MondayCashItem(item)&&
            !CharStore.MonthlyCashItem(item)&&!Read<bool>("PlainSortMaterial",item)&&
            AccountCargoPolicy.Binding(item)=="[trade]"&&!AccountCargoPolicy.Allows(item,false));
        phase="existing-ordinary-direct-read";
        var raw=JsonNode.Parse(CharStore.NewState(0))!.AsObject();
        raw["inventory"]=new JsonArray(new JsonArray(9,item,1),new JsonArray(10,item,1),
            new JsonArray(11,item,1),new JsonArray(65,1107,2));
        raw["personal_cargo_items"]=new JsonArray(new JsonArray(0,item,1),
            new JsonArray(1,item,1),new JsonArray(2,item,1));
        // Separate preheld detached rows with original legal current values.
        // Absence of a durability record means the original maximum, never
        // an invented explicit attribute or a repair action.
        raw["durability"]=new JsonObject{["9"]=0,["10"]=37,["131072"]=0,["131073"]=37};
        var row=new CharRow(1,"",0,"",1,0,raw.ToJsonString());
        string original=row.StateJson;
        Need(CharStore.BagRange(row,item)==(9,40)&&CharStore.GetCargoCapacity(row)==8&&
            CharStore.GetPersonalCargo(row).SequenceEqual(new[]{(0,item,1L),(1,item,1L),(2,item,1L)}));
        foreach(int slot in new[]{3,8,9,40})Need(CharStore.AllowedBagPosition(row,item,slot));
        foreach(int slot in new[]{1,41,64,65,177})Need(!CharStore.AllowedBagPosition(row,item,slot));
        BagDurability(row,9,item,0);
        BagDurability(row,10,item,37);
        BagDurability(row,11,item,100);
        phase="existing-personal-cargo-display";
        var cargo=Packets.PersonalCargo13(row);
        Need(cargo.Length==5+3*153+1&&cargo[0]==2&&BitConverter.ToUInt16(cargo,1)==8&&
            BitConverter.ToUInt16(cargo,3)==3&&cargo[^1]==0);
        foreach(var (slot,expected) in new[]{(0,0),(1,37),(2,100)}){
            int start=5+slot*153;
            Need(BitConverter.ToUInt16(cargo,start)==slot&&BitConverter.ToUInt32(cargo,start+2)==item&&
                BitConverter.ToUInt32(cargo,start+6)==1&&BitConverter.ToUInt16(cargo,start+11)==expected&&
                CharStore.GetDurabilityFor(row,(int)item,131072+slot)==expected);
        }
        phase="same-template-original-instance-exchange";
        var bag=CharStore.GetInventory(row);
        // The original caller's two legal independent items exchange even if
        // template ID and count look identical. The pure save plan is the
        // same actual function called by CommitBagMove.
        string swapped=CharStore.PlanBagMove(row,bag,9,10,true,false)??throw new InvalidDataException();
        var after=row with{StateJson=swapped};
        Need(CharStore.GetInventory(after).SequenceEqual(bag)&&
            CharStore.GetDurability(after).Count==4&&
            CharStore.GetDurability(after)[9]==37&&CharStore.GetDurability(after)[10]==0);
        BagDurability(after,9,item,37);BagDurability(after,10,item,0);BagDurability(after,11,item,100);
        Need(Packets.PersonalCargo13(after).SequenceEqual(cargo));
        Unrelated(row,after);
        phase="original-explicit-empty-slot";
        var moved=CharStore.GetInventory(after);
        moved.Remove(moved.Single(r=>r.Slot==9));moved.Add((3,item,1));
        var moveState=CharStore.PlanBagMove(after,moved,9,3,true,false)??throw new InvalidDataException();
        var movedRow=after with{StateJson=moveState};
        BagDurability(movedRow,3,item,37);
        Need(!CharStore.GetDurability(movedRow).ContainsKey(9)&&CharStore.GetDurability(movedRow)[10]==0&&
            !CharStore.GetInventory(movedRow).Any(r=>r.Slot==9)&&
            Packets.PersonalCargo13(movedRow).SequenceEqual(cargo));
        Unrelated(after,movedRow);
        phase="original-default-durability-remains-implicit";
        var defaults=CharStore.GetInventory(movedRow);
        defaults.Remove(defaults.Single(r=>r.Slot==11));defaults.Add((12,item,1));
        var defaultState=CharStore.PlanBagMove(movedRow,defaults,11,12,true,false)??throw new InvalidDataException();
        var defaultRow=movedRow with{StateJson=defaultState};
        BagDurability(defaultRow,12,item,100);
        Need(!CharStore.GetDurability(defaultRow).ContainsKey(11)&&!CharStore.GetDurability(defaultRow).ContainsKey(12)&&
            Packets.PersonalCargo13(defaultRow).SequenceEqual(cargo));
        Unrelated(movedRow,defaultRow);
        phase="original-lock-and-conservation";
        foreach(int slot in new[]{9,10}){
            var locked=JsonNode.Parse(original)!.AsObject();
            locked["inventory_locks"]=new JsonObject{[slot.ToString()]=true};
            var lockedRow=row with{StateJson=locked.ToJsonString()};
            Need(CharStore.LockedInBag(lockedRow,slot)&&
                CharStore.PlanBagMove(lockedRow,CharStore.GetInventory(lockedRow),9,10,true,false)==null);
        }
        var invalid=CharStore.GetInventory(row);
        invalid.Remove(invalid.Single(r=>r.Slot==9));invalid.Add((9,item,2));
        Need(CharStore.PlanBagMove(row,invalid,9,10,true,false)==null&&
            row.StateJson==original&&raw.ToJsonString()==original);
    }
    Console.WriteLine("CSHARP_ORDINARY_DURABLE_CHARM_RULES_PASS templates=13 maximum=100 individual=13 bag-move-plans=39 reject=39 cargo-read=39 commits=0");
    return 0;
}catch{
    Console.WriteLine("CSHARP_ORDINARY_DURABLE_CHARM_RULES_FAIL phase="+phase);
    return 1;
}
