// Original ordinary C99 source oracle on a dedicated local synthetic owner.
// Controlled pre-existing source-valid pieces and one ordinary tool stack;
// no acquisition, Pass/box activation, purchase, third-party use or forced draw.
using System.Reflection;
using System.Text;
using System.Text.Json;
using System.Text.Json.Nodes;
using System.Text.RegularExpressions;
using FreshRoot;
using MySqlConnector;
using Outfit=(int Slot,long ItemId,int Period,long PurchasedAt,long Count,int Ability);

internal static class OrdinaryAvatarC99
{
    private const uint Tool=21, First=39000, Second=39020, Explicit=39086;
    internal sealed record Fixture(CharRow Role,CharRow Sibling,CharRow Other);
    private static void Need(bool condition)
    {
        if(!condition)throw new InvalidDataException("Original ordinary C99 observation");
    }
    private static bool Key(byte[] f,byte kind,ushort opcode)
        =>f.Length>=16&&f[0]==kind&&BitConverter.ToUInt16(f,1)==opcode;
    private static AvatarCraftCatalog.Formula Formula(CharRow row)
        =>AvatarCraftCatalog.For(row.Job,0)??throw new InvalidDataException();

    internal static Fixture Prepare(CharStore store,CharRow role,string owner,
        string otherOwner,string otherPassword,string connection)
    {
        string phase="metadata";
        try{
            Need(store.Counts()==(1,1)&&role.AccountId==owner&&role.Level==1&&role.Job==0&&
                otherOwner!=owner&&Regex.IsMatch(otherOwner,"^fixture_[0-9a-f]{12}$")&&
                Regex.IsMatch(otherPassword,"^[0-9a-f]{48}$"));
            const BindingFlags Flags=BindingFlags.Static|BindingFlags.NonPublic;
            Need(AvatarCraftCatalog.Tool(Tool) is {Need:2,Kind:"normal"}&&
                CharStore.CategoryRange(Tool)==(65,120)&&!CharStore.SeparateCopies(Tool)&&
                !CharStore.IsKnownEquipment(Tool)&&CharStore.VoucherDays(Tool)==0&&
                (long)typeof(CharStore).GetMethod("StackCapacity",Flags)!.Invoke(null,[(long)Tool])!>=3&&
                CharStore.AllowedBagPosition(role,Tool,65)&&CharStore.AllowedBagPosition(role,Tool,67));
            Need(AvatarServices.Material(role.Job,First) is {Grade:1,Part:0,Combinable:true}&&
                AvatarServices.Material(role.Job,Second) is {Grade:2,Part:0,Combinable:true}&&
                AvatarOptionRules.CanWear(role,First,0)&&AvatarOptionRules.CanWear(role,Second,0)&&
                !MayRewardsCN.PandaOutfit(First)&&!MayRewardsCN.PandaOutfit(Second));
            var recipe=Formula(role);
            Need(recipe.Standard.Contains(0)&&recipe.Advanced.Any(x=>x.Item==Explicit&&x.Weight>0)&&
                AvatarCraftCatalog.Find(role.Job,Explicit) is {Grade:2,Part:0}&&
                AvatarOptionRules.CanWear(role,Explicit,0)&&
                AvatarCraftCatalog.RareChance(recipe,Tool,1)==1275&&
                recipe.Advanced.Length>0&&recipe.Rare.Length>0&&
                recipe.Advanced.All(p=>p.Weight>0&&AvatarCraftCatalog.Find(role.Job,p.Item) is {Grade:2,Part:0}&&
                    AvatarOptionRules.CanWear(role,p.Item,0))&&
                recipe.Rare.All(p=>p.Weight>0&&AvatarCraftCatalog.Find(role.Job,p.Item) is {Grade:3,Part:0}&&
                    AvatarOptionRules.CanWear(role,p.Item,0)));
            phase="ordinary-existing-fixture";
            var sibling=store.CreateCharacter(owner,"装扮同户",role.Job,1,CharStore.GetGrowType(role))
                ??throw new InvalidDataException();
            Need(store.CreateAccount(otherOwner,otherPassword));
            var other=store.CreateCharacter(otherOwner,"装扮异户",role.Job,0,CharStore.GetGrowType(role))
                ??throw new InvalidDataException();
            Need(store.Counts()==(2,3)&&CharStore.LastAvatarSlot(role)>=13&&
                CharStore.GetAvatarInventory(role).Count==0&&CharStore.AvatarTints(role).Count==0);
            var state=JsonNode.Parse(role.StateJson)!.AsObject();
            var bag=state["inventory"]!.AsArray();
            Need(!bag.Any(r=>r![0]!.GetValue<int>() is 65 or 67)&&
                !CharStore.GetInventory(role).Any(r=>r.Slot is 65 or 67)&&
                !CharStore.LockedInBag(role,65)&&!CharStore.LockedInBag(role,67));
            foreach(string key in new[]{"inventory_locks","unsealed","durability","equipment_craft","change_ability","adventure_item_expiry"})
                Need(state[key]==null||state[key] is JsonObject map&&!map.ContainsKey("65")&&!map.ContainsKey("67"));
            Need(state["avatar_locks"]==null||state["avatar_locks"] is JsonObject locks&&locks.Count==0);
            Need(state["skill_switch_cn"]==null);
            bag.Add(new JsonArray(65,Tool,3));bag.Add(new JsonArray(67,Tool,1));
            long now=DateTimeOffset.UtcNow.ToUnixTimeSeconds();
            JsonArray Piece(int slot,uint item,int period=3,long started=0)
                =>new(slot,item,period,started,1,0);
            state["avatar_inventory"]=new JsonArray(
                Piece(1,First),Piece(2,Second),
                Piece(3,First,1,now-5*86400),Piece(4,Second,2,now-29*86400),
                Piece(5,Second),Piece(6,First),Piece(7,Second),
                Piece(8,First),Piece(9,Second,1,now-4*86400),
                Piece(10,First),Piece(11,Second),
                Piece(12,First,1,now-8*86400),Piece(13,Second,1,now-4*86400));
            state["inventory_locks"]??=new JsonObject();
            state["inventory_locks"]!["67"]=true;
            state["avatar_locks"]=new JsonObject{["6"]=true};
            var replacement=role with{StateJson=state.ToJsonString()};
            Need(CharStore.GetAvatarInventory(replacement).Count==13&&
                CharStore.GetInventory(replacement).Single(r=>r.Slot==65)==(65,(long)Tool,3L)&&
                CharStore.GetInventory(replacement).Single(r=>r.Slot==67)==(67,(long)Tool,1L)&&
                CharStore.LockedInBag(replacement,67)&&CharStore.LastAvatarSlot(replacement)==CharStore.LastAvatarSlot(role));
            // One previously created isolated synthetic record, before any
            // host/session exists. Original physical identity is immutable.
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
            Console.WriteLine("CSHARP_ORDINARY_AVATAR_C99_FAIL phase="+phase);
            throw;
        }
    }
    private static byte[] Request(ushort tool,ushort first,ushort second,uint chosen=Explicit,bool random=false,
        ushort ability=0,uint firstId=First,uint secondId=Second)
    {
        var body=new byte[22];
        BitConverter.GetBytes(tool).CopyTo(body,0);
        BitConverter.GetBytes(first).CopyTo(body,2);BitConverter.GetBytes(firstId).CopyTo(body,4);
        BitConverter.GetBytes(second).CopyTo(body,8);BitConverter.GetBytes(secondId).CopyTo(body,10);
        BitConverter.GetBytes(chosen).CopyTo(body,14);BitConverter.GetBytes(ability).CopyTo(body,18);
        body[20]=(byte)(random?1:0);
        return body;
    }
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
        return new{Bag=Bag(row),Avatars=Avatars(row),BagLocks=state["inventory_locks"]?.DeepClone(),
            AvatarLocks=state["avatar_locks"]?.DeepClone(),Dyes=state["avatar_dyes"]?.DeepClone(),
            Last=CharStore.LastAvatarSlot(row)};
    }
    private static void Physical(JsonNode before,JsonNode after,int owner,bool changed){
        Need(after["Revision"]!.GetValue<long>()==before["Revision"]!.GetValue<long>()+(changed?1:0));
        if(!changed){Need(JsonNode.DeepEquals(before,after));return;}
        foreach(string key in new[]{"Globals","Accounts","Documents"})Need(JsonNode.DeepEquals(before[key],after[key]));
        var old=Selected(before,owner);var next=Selected(after,owner);
        Need((old with{StateJson=next.StateJson})==next&&
            Characters(before).Where(r=>r.Id!=owner).SequenceEqual(Characters(after).Where(r=>r.Id!=owner))&&
            CharStore.LastAvatarSlot(old)==CharStore.LastAvatarSlot(next));
        var a=JsonNode.Parse(old.StateJson)!.AsObject();var b=JsonNode.Parse(next.StateJson)!.AsObject();
        foreach(string key in new[]{"inventory","avatar_inventory"}){a.Remove(key);b.Remove(key);}
        Need(JsonNode.DeepEquals(a,b));
    }
    private static string Dstr(BinaryReader read){
        uint length=read.ReadUInt32();
        Need(length<=1024);
        byte[] bytes=read.ReadBytes(checked((int)length));
        Need(bytes.Length==length);
        return Encoding.GetEncoding(54936).GetString(bytes);
    }
    private static void Denied(byte[][] frames,string text){
        Need(frames.Length==3&&Key(frames[0],1,99)&&frames[0].AsSpan(16).SequenceEqual(new byte[]{0,17,0})&&
            Key(frames[1],0,488)&&Key(frames[2],0,488));
        for(int i=1;i<=2;i++){
            using var read=new BinaryReader(new MemoryStream(frames[i],16,frames[i].Length-16,false));
            Need(read.ReadByte()==i+1&&Dstr(read)=="装扮合成未消耗。"+text&&read.BaseStream.Position==read.BaseStream.Length);
        }
    }
    private static long Lifetime(Outfit row,long now)
        =>row.Period==3?0:row.PurchasedAt+(row.Period==1?7L:30L)*86400-now;

    // The source RNG is not seeded, overridden or repeated for a particular
    // product. Validate each actual saved product and optional actual bonus
    // against the fixed source pool and its corresponding actual wire rows.
    private static object Success(byte[][] frames,CharRow prior,CharRow saved,int first,int second,
        bool random,long before,long after)
    {
        Need(frames.Length==4&&Key(frames[0],1,99)&&frames.Skip(1).All(f=>Key(f,0,14)));
        var old=CharStore.GetAvatarInventory(prior).OrderBy(r=>r.Slot).ToArray();
        var rows=CharStore.GetAvatarInventory(saved).OrderBy(r=>r.Slot).ToArray();
        var a=old.Single(r=>r.Slot==first);var b=old.Single(r=>r.Slot==second);
        var product=rows.Single(r=>r.Slot==first);
        var bonus=rows.SingleOrDefault(r=>r.Slot==second);
        var recipe=Formula(prior);
        Need(rows.Where(r=>r.Slot!=first&&r.Slot!=second).SequenceEqual(old.Where(r=>r.Slot!=first&&r.Slot!=second))&&
            rows.Length==old.Length-(bonus.ItemId==0?1:0)&&
            recipe.Advanced.Any(p=>p.Item==product.ItemId&&p.Weight>0)&&
            (random||product.ItemId==Explicit)&&product.Count==1&&product.Ability==0&&
            AvatarCraftCatalog.Find(prior.Job,product.ItemId) is {Grade:2,Part:0}&&
            AvatarOptionRules.CanWear(prior,product.ItemId,0));
        if(bonus.ItemId!=0)
            Need(recipe.Rare.Any(p=>p.Item==bonus.ItemId&&p.Weight>0)&&bonus.Count==1&&bonus.Ability==0&&
                AvatarCraftCatalog.Find(prior.Job,bonus.ItemId) is {Grade:3,Part:0}&&
                AvatarOptionRules.CanWear(prior,bonus.ItemId,0)&&
                bonus.Period==product.Period&&bonus.PurchasedAt==product.PurchasedAt);
        Need(after>=before&&after-before<=60);
        long craftAt=-1;
        for(long at=before;at<=after;at++){
            long left=Lifetime(a,at)+Lifetime(b,at);
            if(a.Period==3&&b.Period==3&&product.Period==3&&product.PurchasedAt==at||
                a.Period!=3&&b.Period!=3&&Lifetime(a,at)>0&&Lifetime(b,at)>0&&
                product.Period==2&&product.PurchasedAt==at+left-30L*86400){craftAt=at;break;}
        }
        Need(craftAt>=before);
        var oldBag=CharStore.GetInventory(prior).OrderBy(r=>r.Slot).ToArray();
        var nextBag=CharStore.GetInventory(saved).OrderBy(r=>r.Slot).ToArray();
        var oldTool=oldBag.Single(r=>r.Slot==65&&r.ItemId==Tool);
        long remaining=oldTool.Count-1;
        Need(oldBag.Where(r=>r.Slot!=65).SequenceEqual(nextBag.Where(r=>r.Slot!=65))&&
            (remaining==0?!nextBag.Any(r=>r.Slot==65):
                nextBag.Single(r=>r.Slot==65)==(65,(long)Tool,remaining)));
        Need(frames[1].AsSpan(16).SequenceEqual(Packets.UpdateItem14(65,remaining>0?Tool:uint.MaxValue,remaining)));
        byte[] Ack(long now){
            var data=new List<byte>{1,3,0};
            data.AddRange(BitConverter.GetBytes((ushort)65));data.AddRange(BitConverter.GetBytes(1u));
            foreach(int slot in new[]{first,second}){
                data.Add(1);data.AddRange(BitConverter.GetBytes((ushort)slot));data.AddRange(BitConverter.GetBytes(1u));
            }
            foreach(var row in new[]{product,bonus}){
                data.AddRange(BitConverter.GetBytes((ushort)row.Slot));data.AddRange(BitConverter.GetBytes((uint)row.ItemId));
                data.AddRange(BitConverter.GetBytes(row.ItemId==0?0u:Packets.AvatarExpiry(row.Period,row.PurchasedAt,now).AvatarValue));
                data.AddRange(BitConverter.GetBytes((ushort)row.Ability));
                if(row.ItemId!=0){data.AddRange(new byte[8]);}
            }
            return data.ToArray();
        }
        long publishAt=-1;
        for(long at=craftAt;at<=after;at++){
            if(frames[0].AsSpan(16).SequenceEqual(Ack(at))&&
                frames[2].AsSpan(16).SequenceEqual(Packets.UpdateAvatar14(first,product.ItemId,product.Period,product.PurchasedAt,product.Ability,at))&&
                frames[3].AsSpan(16).SequenceEqual(Packets.UpdateAvatar14(second,bonus.ItemId,bonus.ItemId==0?3:bonus.Period,bonus.PurchasedAt,bonus.Ability,at))){
                publishAt=at;break;
            }
        }
        Need(publishAt>=craftAt);
        return new{Base=product.ItemId,Bonus=bonus.ItemId,product.Period,Started=product.PurchasedAt,
            product.Ability,RemainingTool=remaining,CraftAt=craftAt,PublishAt=publishAt};
    }
    internal static async Task ObserveAsync(CharStore store,GameServer game,Fixture fixture,string output,
        string sourceCommit,string rustCommit,Func<Task<NativeClient>> open,Func<object> capture,
        Action<string> sql,Func<NativeClient,Task> exit)
    {
        string phase="select";
        NativeClient? client=null;
        try{
            Encoding.RegisterProvider(CodePagesEncodingProvider.Instance);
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
            // Original C44 window/tool read only, separate from the 14 C99
            // mutation cases and never a consumption or new eligibility.
            var windows=new List<object>();
            foreach(var (name,slot,success) in new (string,ushort,bool)[]{
                ("open-ordinary-tool",65,true),("open-locked-tool",67,false)
            }){
                phase=name;
                var before=Snapshot(capture());var prior=Selected(before,fixture.Role.Id);
                var body=new byte[15];
                BitConverter.GetBytes(slot).CopyTo(body,0);
                BitConverter.GetBytes(Tool).CopyTo(body,7);
                long at=DateTimeOffset.UtcNow.ToUnixTimeSeconds();
                var frames=await client!.Exchange(44,body);
                var after=Snapshot(capture());var actual=Selected(after,fixture.Role.Id);
                Physical(before,after,fixture.Role.Id,false);
                Need(store.FindCharacter(actual.Id)==actual&&
                    JsonNode.DeepEquals(Snapshot(Projection(prior)),Snapshot(Projection(actual))));
                if(success){
                    var held=CharStore.GetInventory(prior).Single(r=>r.Slot==slot&&r.ItemId==Tool);
                    Need(held.Count==3&&!CharStore.LockedInBag(prior,slot)&&frames.Length==2&&
                        Key(frames[0],1,44)&&Key(frames[1],0,14));
                    var ack=new List<byte>{1};
                    ack.AddRange(BitConverter.GetBytes(slot));ack.Add(0);
                    ack.AddRange(BitConverter.GetBytes(0u));ack.AddRange(BitConverter.GetBytes(Tool));
                    Need(frames[0].AsSpan(16).SequenceEqual(ack.ToArray())&&
                        frames[1].AsSpan(16).SequenceEqual(Packets.UpdateItem14(slot,Tool,held.Count)));
                }else{
                    Need(CharStore.LockedInBag(prior,slot)&&frames.Length==1&&Key(frames[0],1,44));
                    // Real source transport normalizes the three-byte fail
                    // through UseItemRejection, copying request[2..11].
                    var rejection=new byte[12];rejection[1]=20;
                    body.AsSpan(2,9).CopyTo(rejection.AsSpan(3));
                    Need(frames[0].AsSpan(16).SequenceEqual(rejection));
                }
                windows.Add(new{Name=name,Opcode=44,Body=body,Success=success,Now=at,
                    Before=Projection(prior),After=Projection(actual),Frames=frames});
            }
            var cases=new List<object>();int successes=0;
            async Task Check(string name,byte[] body,bool success,string? error=null,bool fault=false,
                bool reselect=false,bool reconnect=false){
                phase=name;
                if(reselect){
                    var list=await client!.Exchange(7,[]);
                    Need(list.Any(f=>Key(f,1,7)&&f[16]==1));
                    await Select(client!);
                }
                if(reconnect){await exit(client!);client=await open();await Select(client);}
                var old=Snapshot(capture());var prior=Selected(old,fixture.Role.Id);
                long before=DateTimeOffset.UtcNow.ToUnixTimeSeconds();
                if(fault)sql("CREATE TRIGGER avatar_c99_fault BEFORE UPDATE ON cn100_world FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='isolated avatar rollback'");
                byte[][] frames;
                try{frames=await client!.Exchange(99,body);}
                finally{if(fault)sql("DROP TRIGGER avatar_c99_fault");}
                long after=DateTimeOffset.UtcNow.ToUnixTimeSeconds();
                var next=Snapshot(capture());var saved=Selected(next,fixture.Role.Id);
                Physical(old,next,fixture.Role.Id,success);
                object? outcome=null;
                if(success){
                    outcome=Success(frames,prior,saved,BitConverter.ToUInt16(body,2),BitConverter.ToUInt16(body,8),body[20]==1,before,after);
                    successes++;
                }else{Denied(frames,error??throw new InvalidDataException());}
                Need(store.FindCharacter(saved.Id)==saved);
                cases.Add(new{Name=name,Opcode=99,Body=body,Success=success,Fault=fault,
                    Reselect=reselect,Reconnect=reconnect,BeforeTime=before,AfterTime=after,
                    Before=Projection(prior),After=Projection(saved),Frames=frames,Outcome=outcome});
            }
            const string Changed="物品、数量或位置有变动，请刷新后重新选择。";
            await Check("duplicate-slot",Request(65,1,1),false,Changed);
            await Check("wrong-item",Request(65,1,2,firstId:Second),false,Changed);
            await Check("invalid-choice",Request(65,1,2,chosen:39028),false,"请选择本职业、同部位的高级款式或随机款式。");
            await Check("invalid-option",Request(65,1,2,ability:65000),false,"该款式不能选择这个属性。");
            await Check("locked-tool",Request(67,1,2),false,"合成器或升级券已锁定、已过期或无法使用。");
            await Check("locked-avatar",Request(65,6,7),false,"选中的装扮已锁定。");
            await Check("mixed-period",Request(65,8,9),false,"有期限和永久装扮不能混合合成。");
            await Check("expired-avatar",Request(65,12,13),false,"装扮已过期。");
            await Check("explicit-ordinary",Request(65,1,2),true);
            await Check("duplicate-explicit",Request(65,1,2),false,Changed);
            await Check("random-timed",Request(65,3,4,chosen:1,random:true),true);
            await Check("rollback-ordinary",Request(65,10,11),false,"角色物品状态已改变，请刷新后再操作。",fault:true);
            await Check("retry-ordinary",Request(65,10,11),true,reselect:true);
            await Check("duplicate-retry",Request(65,10,11),false,"请重新选择合成器和两件同部位的装扮。",reconnect:true);
            phase="private-fixture";
            var final=Selected(Snapshot(capture()),fixture.Role.Id);
            Need(windows.Count==2&&cases.Count==14&&successes==3&&
                !CharStore.GetInventory(final).Any(r=>r.Slot==65)&&
                CharStore.GetInventory(final).Single(r=>r.Slot==67)==(67,(long)Tool,1L));
            File.WriteAllBytes(output,JsonSerializer.SerializeToUtf8Bytes(new{
                SourceCommit=sourceCommit,RustCommit=rustCommit,OrdinaryAvatarC99=true,
                ControlledExistingHoldings=true,Role=fixture.Role,Sibling=fixture.Sibling,Other=fixture.Other,
                Initial=Projection(initial),Windows=windows,Cases=cases,Final=Projection(final),Complete=true
            }));
            Console.WriteLine("CSHARP_ORDINARY_AVATAR_C99_PASS cases=14 success=3 rejected=11 actual-draw=1 controlled-held=1 windows=2");
        }catch{
            Console.WriteLine("CSHARP_ORDINARY_AVATAR_C99_FAIL phase="+phase);
            throw;
        }finally{client?.Dispose();}
    }
}
