// Dedicated original source DREAM C1113 observation. The only initial
// preholding is isolated and source-valid; the original receipt writer,
// not a fixture-assigned deadline, creates the three timed existing copies.
using System.Reflection;
using System.Text.Json;
using System.Text.Json.Nodes;
using System.Text.RegularExpressions;
using FreshRoot;
using MySqlConnector;
using Outfit=(int Slot,long ItemId,int Period,long PurchasedAt,long Count,int Ability);

internal static class OrdinaryAvatarDreamEight
{
    private const uint Tool=490710163, Product=401550101;
    private const ushort Ability=2;
    private const long Day=86400;
    internal sealed record Fixture(CharRow Role,CharRow Sibling,CharRow Other,long ReceiptBefore,long ReceiptAfter);
    private static void Need(bool condition)
    {
        if(!condition)throw new InvalidDataException("Original ordinary DREAM observation");
    }
    private static bool Key(byte[] f,byte kind,ushort opcode)
        =>f.Length>=16&&f[0]==kind&&BitConverter.ToUInt16(f,1)==opcode;
    private static JsonNode Snapshot(object value)=>JsonSerializer.SerializeToNode(value)!;
    private static CharRow[] Characters(JsonNode capture)
        =>capture["Characters"]!.AsArray().Select(x=>JsonSerializer.Deserialize<CharRow>(x!.GetValue<string>())!).ToArray();
    private static CharRow Selected(JsonNode capture,int id)=>Characters(capture).Single(r=>r.Id==id);
    private static long[][] Bag(CharRow row)=>CharStore.GetInventory(row).OrderBy(r=>r.Slot)
        .Select(r=>new[]{(long)r.Slot,r.ItemId,r.Count}).ToArray();
    private static long[][] Avatars(CharRow row)=>CharStore.GetAvatarInventory(row).OrderBy(r=>r.Slot)
        .Select(r=>new[]{(long)r.Slot,r.ItemId,r.Period,r.PurchasedAt,r.Count,r.Ability}).ToArray();
    private static object Projection(CharRow row){
        var state=JsonNode.Parse(row.StateJson)!;
        return new{Bag=Bag(row),Avatars=Avatars(row),
            Deadlines=state["adventure_item_expiry"]?.DeepClone(),
            BagLocks=state["inventory_locks"]?.DeepClone(),AvatarLocks=state["avatar_locks"]?.DeepClone(),
            Dyes=state["avatar_dyes"]?.DeepClone(),Last=CharStore.LastAvatarSlot(row)};
    }
    internal static Fixture Prepare(CharStore store,CharRow role,string owner,string otherOwner,
        string otherPassword,string connection)
    {
        string phase="metadata";
        try{
            Need(store.Counts()==(1,1)&&role.AccountId==owner&&role.Level==1&&role.Job==0&&
                otherOwner!=owner&&Regex.IsMatch(otherOwner,"^fixture_[0-9a-f]{12}$")&&
                Regex.IsMatch(otherPassword,"^[0-9a-f]{48}$"));
            const BindingFlags Flags=BindingFlags.Static|BindingFlags.NonPublic;
            Need(AvatarCraftCatalog.Tool(Tool) is {Kind:"dream",Need:8}&&
                CharStore.CategoryRange(Tool)==(65,120)&&CharStore.SeparateCopies(Tool)&&
                (long)typeof(CharStore).GetMethod("StackCapacity",Flags)!.Invoke(null,[(long)Tool])! ==1&&
                CharStore.VoucherDays(Tool)==30&&AccountCargoPolicy.Binding(Tool)=="[account]"&&
                FestivalSupplies.EventOf(Tool)==0&&!ModCatalog.Data.Gifts.ContainsKey(Tool)&&
                !ModCatalog.Data.Binding.ContainsKey(Tool)&&!CharStore.IsKnownEquipment(Tool));
            var recipe=AvatarCraftCatalog.For(role.Job,0)??throw new InvalidDataException();
            Need(recipe.Fixed==Product&&recipe.Abilities.Contains(Ability)&&
                AvatarCraftCatalog.Find(role.Job,Product) is {Part:0,Grade:3}&&
                AvatarOptionRules.CanWear(role,Product,Ability));
            for(long item=39020;item<=39027;item++)
                Need((ForestAvatarCards.Source(Tool,role.Job,item)??AvatarServices.Material(role.Job,item))
                    is {Part:0,Grade:2,Combinable:true}&&
                    !MayRewardsCN.PandaOutfit(item)&&!ModCatalog.Data.Avatars.ContainsKey(item)&&
                    AvatarOptionRules.CanWear(role,item,0));
            Need((ForestAvatarCards.Source(Tool,role.Job,39000)??AvatarServices.Material(role.Job,39000))
                is {Part:0,Grade:1,Combinable:true});
            phase="original-receipt-writer";
            var sibling=store.CreateCharacter(owner,"梦想同户",role.Job,1,CharStore.GetGrowType(role))
                ??throw new InvalidDataException();
            Need(store.CreateAccount(otherOwner,otherPassword));
            var other=store.CreateCharacter(otherOwner,"梦想异户",role.Job,0,CharStore.GetGrowType(role))
                ??throw new InvalidDataException();
            Need(store.Counts()==(2,3)&&CharStore.LastAvatarSlot(role)>=20&&
                CharStore.GetAvatarInventory(role).Count==0&&CharStore.AvatarTints(role).Count==0);
            var bag=CharStore.GetInventory(role);
            Need(!bag.Any(r=>r.Slot is 65 or 66 or 67));
            foreach(int slot in new[]{65,66,67})
            {
                Need(CharStore.AllowedBagPosition(role,Tool,slot)&&!CharStore.LockedInBag(role,slot));
                bag.Add((slot,Tool,1));
            }
            string oldState=role.StateJson;
            long writerBefore=DateTimeOffset.UtcNow.ToUnixTimeSeconds();
            string written=CharStore.WriteReceivedItems(role,oldState,bag)??throw new InvalidDataException();
            long writerAfter=DateTimeOffset.UtcNow.ToUnixTimeSeconds();
            Need(role.StateJson==oldState&&writerAfter>=writerBefore&&writerAfter-writerBefore<=10);
            var state=JsonNode.Parse(written)!.AsObject();
            Need(state["adventure_item_expiry"] is JsonObject deadlines&&deadlines.Count==3);
            foreach(int slot in new[]{65,66,67}){
                var entry=state["adventure_item_expiry"]![slot.ToString()]!.AsArray();
                long end=entry[1]!.GetValue<long>();
                Need(entry.Count==2&&entry[0]!.GetValue<long>()==Tool&&
                    end>=writerBefore+30*Day&&end<=writerAfter+30*Day);
            }
            // Original source writer generated the live single-copy
            // deadlines in this detached test row. No direct deadline
            // assignment and no purchase, receipt grant or real role change.
            phase="controlled-existing-holdings";
            JsonArray Piece(int slot,long item)=>new(slot,item,3,0L,1L,0);
            var avatars=new JsonArray();
            for(int slot=1;slot<=16;slot++)avatars.Add(Piece(slot,39020+(slot-1)%8));
            avatars.Add(Piece(17,39000)); // original ordinary, not eligible highgrade.
            avatars.Add(Piece(18,39020));
            avatars.Add(Piece(19,39021));
            avatars.Add(Piece(20,39022)); // original unrelated surviving copy.
            state["avatar_inventory"]=avatars;
            state["inventory_locks"]??=new JsonObject();
            Need(state["inventory_locks"] is JsonObject locks&&
                !locks.ContainsKey("65")&&!locks.ContainsKey("66")&&!locks.ContainsKey("67"));
            state["inventory_locks"]!["67"]=true;
            Need(state["avatar_locks"]==null||state["avatar_locks"] is JsonObject avatarLocks&&avatarLocks.Count==0);
            state["avatar_locks"]=new JsonObject{["19"]=true};
            Need(state["skill_switch_cn"]==null);
            var replacement=role with{StateJson=state.ToJsonString()};
            Need(CharStore.GetAvatarInventory(replacement).Count==20&&
                CharStore.GetInventory(replacement).Count(r=>r.ItemId==Tool&&r.Count==1)==3&&
                CharStore.LockedInBag(replacement,67)&&CharStore.LastAvatarSlot(replacement)==CharStore.LastAvatarSlot(role));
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
            return new(replacement,sibling,other,writerBefore,writerAfter);
        }catch{
            Console.WriteLine("CSHARP_ORDINARY_DREAM_EIGHT_FAIL phase="+phase);
            throw;
        }
    }
    private static byte[] Request(ushort tool,ushort[] slots,uint[] items,uint output=Product,ushort ability=Ability)
    {
        Need(slots.Length==items.Length&&slots.Length is 4 or 8);
        var body=new byte[144];
        BitConverter.GetBytes(tool).CopyTo(body,13);
        BitConverter.GetBytes(output).CopyTo(body,16);
        BitConverter.GetBytes(ability).CopyTo(body,20);
        BitConverter.GetBytes((ushort)slots.Length).CopyTo(body,22);
        for(int i=0;i<slots.Length;i++){
            BitConverter.GetBytes(slots[i]).CopyTo(body,24+i*6);
            BitConverter.GetBytes(items[i]).CopyTo(body,26+i*6);
        }
        return body;
    }
    private static void Physical(JsonNode before,JsonNode after,int id,bool changed)
    {
        Need(after["Revision"]!.GetValue<long>()==before["Revision"]!.GetValue<long>()+(changed?1:0));
        if(!changed){Need(JsonNode.DeepEquals(before,after));return;}
        foreach(string key in new[]{"Globals","Accounts","Documents"})Need(JsonNode.DeepEquals(before[key],after[key]));
        var old=Selected(before,id);var next=Selected(after,id);
        Need((old with{StateJson=next.StateJson})==next&&
            Characters(before).Where(r=>r.Id!=id).SequenceEqual(Characters(after).Where(r=>r.Id!=id))&&
            CharStore.LastAvatarSlot(old)==CharStore.LastAvatarSlot(next));
        var a=JsonNode.Parse(old.StateJson)!.AsObject();var b=JsonNode.Parse(next.StateJson)!.AsObject();
        foreach(string key in new[]{"inventory","avatar_inventory","adventure_item_expiry"}){a.Remove(key);b.Remove(key);}
        Need(JsonNode.DeepEquals(a,b));
    }
    private static void Denied(byte[][] frames)
        =>Need(frames.Length==1&&Key(frames[0],1,1113)&&frames[0].AsSpan(16).SequenceEqual(new byte[]{0,17,0}));
    private static object Success(byte[][] frames,CharRow prior,CharRow next,ushort tool,ushort[] slots,long before,long after)
    {
        Need(frames.Length==10&&Key(frames[0],1,1113)&&frames.Skip(1).All(f=>Key(f,0,14)));
        var old=CharStore.GetAvatarInventory(prior).OrderBy(r=>r.Slot).ToArray();
        var saved=CharStore.GetAvatarInventory(next).OrderBy(r=>r.Slot).ToArray();
        var product=saved.Single(r=>r.Slot==slots[0]);
        Need(slots.Length==8&&slots.Distinct().Count()==8&&saved.Length==old.Length-7&&
            saved.Where(r=>!slots.Contains((ushort)r.Slot)).SequenceEqual(old.Where(r=>!slots.Contains((ushort)r.Slot)))&&
            slots.Skip(1).All(s=>!saved.Any(r=>r.Slot==s))&&product.ItemId==Product&&
            product.Count==1&&product.Period==3&&product.Ability==Ability&&
            product.PurchasedAt>=before&&product.PurchasedAt<=after);
        var oldBag=CharStore.GetInventory(prior).OrderBy(r=>r.Slot).ToArray();
        var nextBag=CharStore.GetInventory(next).OrderBy(r=>r.Slot).ToArray();
        Need(oldBag.Single(r=>r.Slot==tool)==(tool,(long)Tool,1L)&&
            oldBag.Where(r=>r.Slot!=tool).SequenceEqual(nextBag)&&!nextBag.Any(r=>r.Slot==tool));
        var oldState=JsonNode.Parse(prior.StateJson)!;
        var newState=JsonNode.Parse(next.StateJson)!;
        var deadlines=oldState["adventure_item_expiry"]!.DeepClone().AsObject();
        Need(deadlines.Remove(tool.ToString())&&JsonNode.DeepEquals(deadlines,newState["adventure_item_expiry"]));
        var ack=new byte[55];ack[0]=1;
        BitConverter.GetBytes(slots[0]).CopyTo(ack,5);
        BitConverter.GetBytes(Product).CopyTo(ack,7);
        BitConverter.GetBytes(Ability).CopyTo(ack,11);
        Array.Fill(ack,byte.MaxValue,15,40);
        for(int i=0;i<slots.Length;i++)BitConverter.GetBytes(slots[i]).CopyTo(ack,15+2*i);
        Need(frames[0].AsSpan(16).SequenceEqual(ack)&&
            frames[1].AsSpan(16).SequenceEqual(Packets.UpdateItem14(tool,uint.MaxValue,0)));
        for(int i=0;i<slots.Length;i++){
            Outfit item=i==0?product:default;
            Need(frames[i+2].AsSpan(16).SequenceEqual(Packets.UpdateAvatar14(slots[i],item.ItemId,3,item.PurchasedAt,item.Ability,after)));
        }
        return new{Item=product.ItemId,product.Period,Started=product.PurchasedAt,product.Ability,ToolSlot=tool};
    }
    internal static async Task ObserveAsync(CharStore store,GameServer game,Fixture fixture,string output,
        string sourceCommit,string rustCommit,Func<Task<NativeClient>> open,Func<object> capture,
        Action<string> sql,Func<NativeClient,Task> exit)
    {
        string phase="select";
        NativeClient? client=null;
        try{
            Need(!game.Activities.Read().MasterEnabled&&!game.Activities.Enabled(2520));
            client=await open();
            async Task Select(NativeClient c){
                var setup=await c.Exchange(4,[0,0]);
                Need(setup.Any(f=>Key(f,1,4)&&f[16]==1)&&game.IsOnline(fixture.Role.Id)&&
                    !game.IsOnline(fixture.Sibling.Id)&&!game.IsOnline(fixture.Other.Id));
            }
            await Select(client);
            var initial=Selected(Snapshot(capture()),fixture.Role.Id);
            Need(JsonNode.DeepEquals(Snapshot(Projection(initial)),Snapshot(Projection(fixture.Role))));
            var windows=new List<object>();
            foreach(var (name,slot,success) in new (string,ushort,bool)[]{
                ("open-live-dream",65,true),("open-locked-dream",67,false)
            }){
                phase=name;
                var before=Snapshot(capture());var prior=Selected(before,fixture.Role.Id);
                var body=new byte[15];BitConverter.GetBytes(slot).CopyTo(body,0);BitConverter.GetBytes(Tool).CopyTo(body,7);
                long now=DateTimeOffset.UtcNow.ToUnixTimeSeconds();
                var frames=await client!.Exchange(44,body);
                var after=Snapshot(capture());var actual=Selected(after,fixture.Role.Id);
                Physical(before,after,fixture.Role.Id,false);
                Need(CharStore.GetInventory(prior).Single(r=>r.Slot==slot)==(slot,(long)Tool,1L));
                if(success){
                    Need(!CharStore.LockedInBag(prior,slot)&&frames.Length==2&&Key(frames[0],1,44)&&Key(frames[1],0,14));
                    var ack=new List<byte>{1};ack.AddRange(BitConverter.GetBytes(slot));ack.Add(0);
                    ack.AddRange(BitConverter.GetBytes(0u));ack.AddRange(BitConverter.GetBytes(Tool));
                    Need(frames[0].AsSpan(16).SequenceEqual(ack.ToArray())&&
                        frames[1].AsSpan(16).SequenceEqual(Packets.UpdateItem14(slot,Tool,1)));
                }else{
                    Need(CharStore.LockedInBag(prior,slot)&&frames.Length==1&&Key(frames[0],1,44));
                    var reject=new byte[12];reject[1]=20;
                    body.AsSpan(2,9).CopyTo(reject.AsSpan(3));
                    Need(frames[0].AsSpan(16).SequenceEqual(reject));
                }
                windows.Add(new{Name=name,Opcode=44,Body=body,Success=success,Now=now,
                    Before=Projection(prior),After=Projection(actual),Frames=frames});
            }
            var cases=new List<object>();int successes=0;
            ushort[] A=Enumerable.Range(1,8).Select(i=>(ushort)i).ToArray();
            ushort[] B=Enumerable.Range(9,8).Select(i=>(ushort)i).ToArray();
            uint[] Items=Enumerable.Range(39020,8).Select(i=>(uint)i).ToArray();
            async Task Check(string name,byte[] body,bool success,bool fault=false,bool reselect=false,bool reconnect=false){
                phase=name;
                if(reselect){
                    var list=await client!.Exchange(7,[]);
                    Need(list.Any(f=>Key(f,1,7)&&f[16]==1));await Select(client);
                }
                if(reconnect){await exit(client!);client=await open();await Select(client);}
                var before=Snapshot(capture());var prior=Selected(before,fixture.Role.Id);
                long at=DateTimeOffset.UtcNow.ToUnixTimeSeconds();
                if(fault)sql("CREATE TRIGGER dream_eight_fault BEFORE UPDATE ON cn100_world FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='isolated dream rollback'");
                byte[][] frames;
                try{frames=await client!.Exchange(1113,body);}
                finally{if(fault)sql("DROP TRIGGER dream_eight_fault");}
                long end=DateTimeOffset.UtcNow.ToUnixTimeSeconds();
                var after=Snapshot(capture());var saved=Selected(after,fixture.Role.Id);
                Physical(before,after,fixture.Role.Id,success);
                object? outcome=null;
                if(success){
                    ushort tool=BitConverter.ToUInt16(body,13);
                    var slots=Enumerable.Range(0,8).Select(i=>BitConverter.ToUInt16(body,24+i*6)).ToArray();
                    outcome=Success(frames,prior,saved,tool,slots,at,end);successes++;
                }else Denied(frames);
                Need(store.FindCharacter(saved.Id)==saved);
                cases.Add(new{Name=name,Opcode=1113,Body=body,Success=success,Fault=fault,Reselect=reselect,Reconnect=reconnect,
                    BeforeTime=at,AfterTime=end,Before=Projection(prior),After=Projection(saved),Frames=frames,Outcome=outcome});
            }
            await Check("wrong-count",Request(65,A.Take(4).ToArray(),Items.Take(4).ToArray()),false);
            await Check("duplicate-slot",Request(65,[1,2,3,4,5,6,7,7],Items),false);
            await Check("wrong-item",Request(65,A,[39021,39021,39022,39023,39024,39025,39026,39027]),false);
            await Check("wrong-product",Request(65,A,Items,39086),false);
            await Check("wrong-ability",Request(65,A,Items,Product,65000),false);
            await Check("locked-tool",Request(67,A,Items),false);
            await Check("locked-avatar",Request(65,[1,2,3,4,5,6,7,19],[39020,39021,39022,39023,39024,39025,39026,39021]),false);
            await Check("basic-grade",Request(65,[1,2,3,4,5,6,7,17],[39020,39021,39022,39023,39024,39025,39026,39000]),false);
            await Check("eight-ordinary",Request(65,A,Items),true);
            await Check("duplicate-first",Request(65,A,Items),false);
            await Check("rollback-ordinary",Request(66,B,Items),false,fault:true);
            await Check("retry-ordinary",Request(66,B,Items),true,reselect:true);
            await Check("duplicate-retry",Request(66,B,Items),false,reconnect:true);
            phase="private-fixture";
            var final=Selected(Snapshot(capture()),fixture.Role.Id);
            Need(cases.Count==13&&successes==2&&windows.Count==2&&
                CharStore.GetInventory(final).Where(r=>r.ItemId==Tool).SequenceEqual(new[]{(67,(long)Tool,1L)}));
            File.WriteAllBytes(output,JsonSerializer.SerializeToUtf8Bytes(new{
                SourceCommit=sourceCommit,RustCommit=rustCommit,OrdinaryDreamEight=true,
                ControlledExistingHoldings=true,OriginalReceiptDeadlines=true,
                ReceiptBefore=fixture.ReceiptBefore,ReceiptAfter=fixture.ReceiptAfter,
                Role=fixture.Role,Sibling=fixture.Sibling,Other=fixture.Other,
                Initial=Projection(initial),Windows=windows,Cases=cases,Final=Projection(final),Complete=true
            }));
            Console.WriteLine("CSHARP_ORDINARY_DREAM_EIGHT_PASS cases=13 success=2 rejected=11 windows=2 original-receipt=1 controlled-held=1");
        }catch{
            Console.WriteLine("CSHARP_ORDINARY_DREAM_EIGHT_FAIL phase="+phase);
            throw;
        }finally{client?.Dispose();}
    }
}
