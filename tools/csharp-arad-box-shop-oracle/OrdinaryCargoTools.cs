// Actual source normal C44 use of only the two already-held standalone
// personal warehouse tools. Controlled isolated preholding is explicitly
// not natural acquisition. No Pass, box, purchase, fee, or shared storage.
using System.Reflection;
using System.Text;
using System.Text.Json;
using System.Text.Json.Nodes;
using System.Text.RegularExpressions;
using FreshRoot;
using MySqlConnector;

internal static class OrdinaryCargoTools
{
    private const uint Silver=110, Gold=68;
    internal sealed record Fixture(CharRow Role,CharRow Sibling,CharRow Other);
    private static void Need(bool condition){
        if(!condition)throw new InvalidDataException("Original ordinary cargo tool observation");
    }
    private static bool Key(byte[] frame,byte kind,ushort opcode)
        =>frame.Length>=16&&frame[0]==kind&&BitConverter.ToUInt16(frame,1)==opcode;

    internal static Fixture Prepare(CharStore store,CharRow role,string owner,string otherOwner,
        string otherPassword,string connection)
    {
        string phase="metadata";
        try{
            Need(store.Counts()==(1,1)&&role.AccountId==owner&&role.Level==1&&
                otherOwner!=owner&&Regex.IsMatch(otherOwner,"^fixture_[0-9a-f]{12}$")&&
                Regex.IsMatch(otherPassword,"^[0-9a-f]{48}$"));
            const BindingFlags Flags=BindingFlags.Static|BindingFlags.NonPublic;
            T Read<T>(Type type,string name,long item)=>(T)type.GetMethod(name,Flags)!.Invoke(null,[item])!;
            foreach(var (item,target) in new (long,int)[]{(Silver,2),(Gold,4)}){
                Need(PassItems.CargoStage(item)==target&&Read<bool>(typeof(GameServer),"GrowthSupply",item)&&
                    !GiftCatalog.GrowthItem(item)&&!RegularPotions.Items.ContainsKey(item)&&
                    !RegularPotions.RequiresSeparateAction(item)&&CharStore.CategoryRange(item)==(65,120)&&
                    !CharStore.IsKnownEquipment(item)&&!CharStore.SeparateCopies(item)&&
                    Read<long>(typeof(CharStore),"StackCapacity",item)==int.MaxValue&&CharStore.VoucherDays(item)==0&&
                    !Read<bool>(typeof(CharStore),"SharedStone",item)&&item!=CharStore.SpiritStone&&
                    !Read<bool>(typeof(CharStore),"RaidWeeklyItem",item)&&!CharStore.DailyShopItem(item)&&
                    !CharStore.SpecialWeekly(item)&&!CharStore.MondayCashItem(item)&&!CharStore.MonthlyCashItem(item)&&
                    !JourneySupplies.Journey(item)&&!JourneySupplies.Shop(item)&&AccountCargoPolicy.Binding(item)=="[trade]");
            }
            phase="ordinary-existing-fixture";
            var sibling=store.CreateCharacter(owner,"金库同户",role.Job,1,CharStore.GetGrowType(role))
                ??throw new InvalidDataException();
            Need(store.CreateAccount(otherOwner,otherPassword));
            var other=store.CreateCharacter(otherOwner,"金库异户",role.Job,0,CharStore.GetGrowType(role))
                ??throw new InvalidDataException();
            Need(store.Counts()==(2,3)&&CharStore.GetCargoStage(role)==0&&CharStore.GetCargoCapacity(role)==8&&
                CharStore.GetPersonalCargo(role).Count==0);
            var state=JsonNode.Parse(role.StateJson)!.AsObject();
            var bag=state["inventory"]!.AsArray();
            Need(!bag.Any(r=>r![0]!.GetValue<int>() is >=65 and <=68)&&
                !CharStore.GetInventory(role).Any(r=>r.Slot is >=65 and <=68));
            foreach(int slot in new[]{65,66,67,68}){
                Need(CharStore.AllowedBagPosition(role,Silver,slot)&&CharStore.AllowedBagPosition(role,Gold,slot)&&
                    !CharStore.LockedInBag(role,slot));
                foreach(string key in new[]{"inventory_locks","unsealed","durability","equipment_craft","change_ability","adventure_item_expiry"})
                    Need(state[key]==null||state[key] is JsonObject values&&!values.ContainsKey(slot.ToString()));
            }
            bag.Add(new JsonArray(65,Silver,2));bag.Add(new JsonArray(66,Gold,2));bag.Add(new JsonArray(67,Silver,1));
            state["personal_cargo_items"]=new JsonArray(new JsonArray(0,1107,3),new JsonArray(7,8474,2));
            state["inventory_locks"]??=new JsonObject();state["inventory_locks"]!["67"]=true;
            state["inventory_locks"]!["131079"]=true;
            var replacement=role with{StateJson=state.ToJsonString()};
            Need(CharStore.GetInventory(replacement).Single(r=>r.Slot==65)==(65,(long)Silver,2L)&&
                CharStore.GetInventory(replacement).Single(r=>r.Slot==66)==(66,(long)Gold,2L)&&
                CharStore.GetInventory(replacement).Single(r=>r.Slot==67)==(67,(long)Silver,1L)&&
                CharStore.GetPersonalCargo(replacement).SequenceEqual(new (int,long,long)[]{(0,1107,3),(7,8474,2)})&&
                CharStore.LockedInBag(replacement,67)&&
                (bool)typeof(CharStore).GetMethod("LockedForCraft",Flags)!.Invoke(null,[state,131079])!);
            // Before any source host or session starts, bind the controlled
            // historical holdings to exactly the normal-created synthetic row.
            using var sql=new MySqlConnection(connection);sql.Open();
            string previous;
            using(var read=new MySqlCommand("SELECT snapshot_json FROM cn100_characters WHERE character_id=@id AND account_id=@owner",sql)){
                read.Parameters.AddWithValue("id",role.Id);read.Parameters.AddWithValue("owner",owner);
                previous=(string)read.ExecuteScalar()!;
            }
            Need(JsonSerializer.Deserialize<CharRow>(previous)==role);
            using(var write=new MySqlCommand("UPDATE cn100_characters SET snapshot_json=@record WHERE character_id=@id AND account_id=@owner AND snapshot_json=@previous",sql)){
                write.Parameters.AddWithValue("record",JsonSerializer.Serialize(replacement));
                write.Parameters.AddWithValue("id",role.Id);write.Parameters.AddWithValue("owner",owner);
                write.Parameters.AddWithValue("previous",previous);
                Need(write.ExecuteNonQuery()==1);
            }
            return new(replacement,sibling,other);
        }catch{
            Console.WriteLine("CSHARP_ORDINARY_CARGO_TOOLS_FAIL phase="+phase);
            throw;
        }
    }
    private static byte[] Request(ushort slot,uint item){
        var body=new byte[15];BitConverter.GetBytes(slot).CopyTo(body,0);
        BitConverter.GetBytes(item).CopyTo(body,7);return body;
    }
    private static JsonNode Snapshot(object value)=>JsonSerializer.SerializeToNode(value)!;
    private static CharRow[] Characters(JsonNode capture)
        =>capture["Characters"]!.AsArray().Select(x=>JsonSerializer.Deserialize<CharRow>(x!.GetValue<string>())!).ToArray();
    private static CharRow Selected(JsonNode capture,int id)=>Characters(capture).Single(r=>r.Id==id);
    private static object Projection(CharRow row){
        var state=JsonNode.Parse(row.StateJson)!;
        return new{
            Bag=CharStore.GetInventory(row).OrderBy(r=>r.Slot).Select(r=>new[]{(long)r.Slot,r.ItemId,r.Count}).ToArray(),
            Cargo=CharStore.GetPersonalCargo(row).OrderBy(r=>r.Slot).Select(r=>new[]{(long)r.Slot,r.ItemId,r.Count}).ToArray(),
            Stage=CharStore.GetCargoStage(row),Capacity=CharStore.GetCargoCapacity(row),
            Locks=state["inventory_locks"]?.DeepClone(),Gold=state["gold"]?.DeepClone(),Cera=state["cera"]?.DeepClone()
        };
    }
    private static void Physical(JsonNode before,JsonNode after,int owner,bool changed){
        Need(after["Revision"]!.GetValue<long>()==before["Revision"]!.GetValue<long>()+(changed?1:0));
        if(!changed){Need(JsonNode.DeepEquals(before,after));return;}
        foreach(string key in new[]{"Globals","Accounts","Documents"})Need(JsonNode.DeepEquals(before[key],after[key]));
        var old=Selected(before,owner);var next=Selected(after,owner);
        Need((old with{StateJson=next.StateJson})==next&&
            Characters(before).Where(r=>r.Id!=owner).SequenceEqual(Characters(after).Where(r=>r.Id!=owner))&&
            CharStore.GetPersonalCargo(old).SequenceEqual(CharStore.GetPersonalCargo(next)));
        var a=JsonNode.Parse(old.StateJson)!.AsObject();var b=JsonNode.Parse(next.StateJson)!.AsObject();
        foreach(string key in new[]{"inventory","personal_cargo_expansion_stage"}){a.Remove(key);b.Remove(key);}
        Need(JsonNode.DeepEquals(a,b));
    }
    private static string Dstr(BinaryReader read){
        uint length=read.ReadUInt32();Need(length<=1024);
        byte[] bytes=read.ReadBytes(checked((int)length));Need(bytes.Length==length);
        return Encoding.GetEncoding(54936).GetString(bytes);
    }
    private static void Feedback(byte[][] frames,int at,string text){
        Need(frames.Length==at+2);
        for(int i=0;i<2;i++){
            var f=frames[at+i];Need(Key(f,0,488));
            using var read=new BinaryReader(new MemoryStream(f,16,f.Length-16,false));
            Need(read.ReadByte()==i+2&&Dstr(read)==text&&read.BaseStream.Position==read.BaseStream.Length);
        }
    }
    private static void Denied(byte[][] frames,byte[] request,CharRow prior,bool held){
        Need(frames.Length==(held?3:1)&&Key(frames[0],1,44));
        var rejected=new byte[12];rejected[1]=20;request.AsSpan(2,9).CopyTo(rejected.AsSpan(3));
        Need(frames[0].AsSpan(16).SequenceEqual(rejected));
        if(held){
            int stage=PassItems.CargoStage(BitConverter.ToUInt32(request,7));
            string reason=CharStore.GetCargoStage(prior)>=stage
                ? $"金库已有 {CharStore.GetCargoCapacity(prior)} 格，无需扩展。"
                : "金库未扩展，请在城镇检查道具锁和道具所在格后重试。";
            Feedback(frames,1,reason+"扩展工具已保留。");
        }
    }
    private static void Succeeded(byte[][] frames,byte[] request,CharRow prior,CharRow saved,int target){
        Need(frames.Length==5&&Key(frames[0],1,44)&&Key(frames[1],0,14)&&Key(frames[2],0,66));
        ushort slot=BitConverter.ToUInt16(request,0);uint item=BitConverter.ToUInt32(request,7);
        Need(PassItems.CargoStage(item)==target&&CharStore.GetCargoStage(prior)<target&&
            CharStore.GetCargoStage(saved)==target&&CharStore.GetCargoCapacity(saved)==8+16*target);
        var oldBag=CharStore.GetInventory(prior).OrderBy(r=>r.Slot).ToArray();
        var newBag=CharStore.GetInventory(saved).OrderBy(r=>r.Slot).ToArray();
        var before=oldBag.Single(r=>r.Slot==slot&&r.ItemId==item);
        var left=before.Count-1;
        Need(left==1&&newBag.Single(r=>r.Slot==slot)==(slot,(long)item,left)&&
            oldBag.Where(r=>r.Slot!=slot).SequenceEqual(newBag.Where(r=>r.Slot!=slot)));
        var ack=new List<byte>{1};ack.AddRange(BitConverter.GetBytes(slot));ack.Add(0);
        ack.AddRange(request.AsSpan(3,8).ToArray());
        Need(frames[0].AsSpan(16).SequenceEqual(ack.ToArray())&&
            frames[1].AsSpan(16).SequenceEqual(Packets.UpdateItem14(slot,item,left))&&
            frames[2].AsSpan(16).SequenceEqual(Packets.CargoExpanded66(CharStore.GetCargoCapacity(saved))));
        Feedback(frames,3,$"{saved.Name} 的金库已扩展到 {CharStore.GetCargoCapacity(saved)} 格。");
    }

    internal static async Task ObserveAsync(CharStore store,GameServer game,Fixture fixture,string output,
        string sourceCommit,string rustCommit,Func<Task<NativeClient>> open,Func<object> capture,
        Action<string> sql,Func<NativeClient,Task> exit)
    {
        string phase="select";NativeClient? client=null;
        try{
            Encoding.RegisterProvider(CodePagesEncodingProvider.Instance);
            Need(!game.Activities.Read().MasterEnabled);
            client=await open();
            async Task Select(NativeClient c){
                var frames=await c.Exchange(4,[0,0]);
                Need(frames.Any(f=>Key(f,1,4)&&f[16]==1)&&game.IsOnline(fixture.Role.Id)&&
                    !game.IsOnline(fixture.Sibling.Id)&&!game.IsOnline(fixture.Other.Id));
            }
            await Select(client);
            var initial=Selected(Snapshot(capture()),fixture.Role.Id);
            Need(JsonNode.DeepEquals(Snapshot(Projection(initial)),Snapshot(Projection(fixture.Role))));
            var cases=new List<object>();int stage=0,successes=0,faults=0;
            async Task Check(string name,byte[] body,int? target=null,bool held=true,bool fault=false,
                bool reselect=false,bool reconnect=false){
                phase=name;
                if(reselect){
                    var listFrames=await client!.Exchange(7,[]);
                    Need(listFrames.Any(f=>Key(f,1,7)&&f[16]==1));await Select(client!);
                }
                if(reconnect){await exit(client!);client=await open();await Select(client);}
                var before=Snapshot(capture());var prior=Selected(before,fixture.Role.Id);
                Need(CharStore.GetCargoStage(prior)==stage&&CharStore.GetCargoCapacity(prior)==8+16*stage);
                long at=DateTimeOffset.UtcNow.ToUnixTimeMilliseconds();
                if(fault){
                    sql("CREATE TRIGGER ordinary_cargo_tool_fault BEFORE UPDATE ON cn100_world FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='isolated cargo tool rollback'");
                    faults++;
                }
                byte[][] frames;
                try{frames=await client!.Exchange(44,body);}
                finally{if(fault)sql("DROP TRIGGER ordinary_cargo_tool_fault");}
                var after=Snapshot(capture());var saved=Selected(after,fixture.Role.Id);
                Physical(before,after,fixture.Role.Id,target.HasValue);
                if(target.HasValue){Succeeded(frames,body,prior,saved,target.Value);stage=target.Value;successes++;}
                else Denied(frames,body,prior,held);
                Need(store.FindCharacter(saved.Id)==saved&&CharStore.GetCargoStage(saved)==stage);
                cases.Add(new{Name=name,Opcode=44,Body=body,Success=target.HasValue,Fault=fault,
                    Reselect=reselect,Reconnect=reconnect,Now=at,Before=Projection(prior),After=Projection(saved),Frames=frames});
            }
            await Check("empty-slot",Request(68,Silver),held:false);
            await Check("wrong-item",Request(65,Gold),held:false);
            await Check("locked-tool",Request(67,Silver));
            await Check("silver-rollback",Request(65,Silver),fault:true);
            await Check("silver-use",Request(65,Silver),target:2);
            await Check("silver-repeat",Request(65,Silver));
            await Check("gold-rollback",Request(66,Gold),fault:true);
            await Check("gold-use",Request(66,Gold),target:4);
            await Check("lower-silver",Request(65,Silver));
            await Check("gold-repeat",Request(66,Gold));
            await Check("gold-reselect",Request(66,Gold),reselect:true);
            await Check("silver-reconnect",Request(65,Silver),reconnect:true);
            phase="private-fixture";
            var final=Selected(Snapshot(capture()),fixture.Role.Id);
            Need(cases.Count==12&&successes==2&&faults==2&&CharStore.GetCargoStage(final)==4&&
                CharStore.GetCargoCapacity(final)==72&&CharStore.GetInventory(final).Single(r=>r.Slot==65)==(65,(long)Silver,1L)&&
                CharStore.GetInventory(final).Single(r=>r.Slot==66)==(66,(long)Gold,1L)&&
                CharStore.GetInventory(final).Single(r=>r.Slot==67)==(67,(long)Silver,1L));
            File.WriteAllBytes(output,JsonSerializer.SerializeToUtf8Bytes(new{
                SourceCommit=sourceCommit,RustCommit=rustCommit,OrdinaryCargoTools=true,
                ControlledExistingHoldings=true,Role=fixture.Role,Sibling=fixture.Sibling,Other=fixture.Other,
                Initial=Projection(initial),Cases=cases,Final=Projection(final),Complete=true
            }));
            Console.WriteLine("CSHARP_ORDINARY_CARGO_TOOLS_PASS templates=2 cases=12 success=2 rejected=10 rollback=2 final-capacity=72 controlled-held=1");
        }catch{
            Console.WriteLine("CSHARP_ORDINARY_CARGO_TOOLS_FAIL phase="+phase);
            throw;
        }finally{client?.Dispose();}
    }
}
