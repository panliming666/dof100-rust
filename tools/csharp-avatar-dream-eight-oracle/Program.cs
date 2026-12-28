// Read-only fixed source metadata and detached original voucher-removal
// writer checks. No database, actor/session fabrication, item acquisition,
// real character write or DREAM craft invocation in this source-only oracle.
using FreshRoot;
using System.IO.Compression;
using System.Reflection;
using System.Security.Cryptography;
using System.Text.Json;
using System.Text.Json.Nodes;

const string Pin="68d38fbd5e2a26e6cbef6a500325a27299ddac1f";
const long Dream=490710163,Perfect=490706390;
const BindingFlags Static=BindingFlags.Static|BindingFlags.NonPublic;
string phase="pin";
void Need(bool condition){if(!condition)throw new InvalidOperationException("Original DREAM voucher observation");}
try{
    Need(args.Length==1&&Environment.GetEnvironmentVariable("SOURCE_COMMIT")==Pin);
    phase="tool";
    var tool=AvatarCraftCatalog.Tool(Dream)??throw new InvalidOperationException();
    var category=CharStore.CategoryRange(Dream);
    var stack=typeof(CharStore).GetMethod("StackCapacity",Static,null,[typeof(long)],null)!;
    long capacity=(long)stack.Invoke(null,[Dream])!;
    string? binding=AccountCargoPolicy.Binding(Dream);
    int days=CharStore.VoucherDays(Dream);
    int festival=FestivalSupplies.EventOf(Dream);
    bool mod=ModCatalog.Data.Gifts.ContainsKey(Dream)||ModCatalog.Data.Binding.ContainsKey(Dream);
    bool separate=CharStore.SeparateCopies(Dream);
    Console.WriteLine($"CSHARP_DREAM_EIGHT_METADATA need={tool.Need} kind={tool.Kind} start={category.Start} end={category.End} capacity={capacity} days={days} separate={(separate?1:0)} event={festival} mod={(mod?1:0)}");
    Need(tool.Kind=="dream"&&tool.Need==8&&category==(65,120)&&days==30&&
        capacity==1&&separate&&festival==0&&!mod&&binding=="[account]"&&
        !CharStore.TimedTicketBox(Dream)&&!CharStore.IsKnownEquipment(Dream)&&
        AvatarCraftCatalog.Tool(Perfect) is {Need:4,Kind:"perfect"}&&CharStore.VoucherDays(Perfect)==0);

    phase="compiled-old-four-catalog";
    byte[] zipped=Convert.FromBase64String(File.ReadAllText(args[0]));
    using var zip=new GZipStream(new MemoryStream(zipped),CompressionMode.Decompress);
    using var bytes=new MemoryStream();zip.CopyTo(bytes);
    byte[] data=bytes.ToArray();
    Need(data.Length==394278&&Convert.ToHexString(SHA256.HashData(data)).ToLowerInvariant()=="56f914c8d6885b542332e7d34ef1692a0af9152e322227ec70fab66ce50145ad");
    using var catalog=JsonDocument.Parse(data);
    var fixedData=catalog.RootElement;
    Need(fixedData.GetProperty("Schema").GetInt32()==1&&fixedData.GetProperty("SourceCommit").GetString()==Pin);
    var ranges=new Dictionary<long,(int Jobs,int Part)>();
    foreach(var r in fixedData.GetProperty("MaterialRanges").EnumerateArray())
        for(long item=r[0].GetInt64();item<=r[1].GetInt64();item++)
            Need(ranges.TryAdd(item,(r[2].GetInt32(),r[3].GetInt32())));
    Need(ranges.Count==71726);
    phase="actual-materials";
    var field=typeof(GiftCatalog).GetField("Kinds",Static)!.GetValue(null)!;
    var kinds=(Dictionary<long,string>)field.GetType().GetProperty("Value")!.GetValue(field)!;
    int verified=0;
    foreach(long item in kinds.Keys){
        int part=GiftCatalog.AvatarSlot(item);
        if(part<0||part>=8||item<=0||item>=uint.MaxValue||
            MayRewardsCN.PandaOutfit(item)||ModCatalog.Data.Avatars.ContainsKey(item))continue;
        int mask=0;
        for(int job=0;job<16;job++){
            AvatarCraftCatalog.Entry? Source(long toolId)=>ForestAvatarCards.Source(toolId,job,item)??AvatarServices.Material(job,item);
            var four=Source(Perfect);var eight=Source(Dream);
            Need(four==eight);
            if(eight is not {Combinable:true,Grade:2})continue;
            Need(eight.Part==part);mask|=1<<job;
        }
        if(mask==0){Need(!ranges.ContainsKey(item));continue;}
        Need(ranges.TryGetValue(item,out var known)&&known==(mask,part));
        verified++;
    }
    Need(verified==71726);
    phase="actual-fixed-products";
    var pairs=new HashSet<(int,int)>();
    foreach(var entry in fixedData.GetProperty("Recipes").EnumerateArray()){
        int job=entry.GetProperty("Job").GetInt32();
        int part=entry.GetProperty("Part").GetInt32();
        var source=AvatarCraftCatalog.For(job,part)??throw new InvalidOperationException();
        long output=entry.GetProperty("Output").GetInt64();
        int[] options=entry.GetProperty("Abilities").EnumerateArray().Select(v=>v.GetInt32()).ToArray();
        var row=new CharRow(1,"synthetic-dream-metadata",0,"DreamMetadata",1,job,"{}");
        Need(pairs.Add((job,part))&&source.Fixed==output&&source.Abilities.SequenceEqual(options)&&
            !ModCatalog.Data.Avatars.ContainsKey(output)&&!MayRewardsCN.PandaOutfit(output)&&
            AvatarCraftCatalog.Find(job,output) is {Grade:3} product&&product.Part==part&&
            options.Length>0&&options.All(a=>AvatarOptionRules.CanWear(row,output,a)));
    }
    Need(pairs.Count==128);
    phase="original-voucher-read";
    long now=DateTimeOffset.UtcNow.ToUnixTimeSeconds();
    var expired=typeof(CharStore).GetMethod("VoucherExpired",Static,null,[typeof(JsonElement),typeof(int),typeof(long),typeof(long)],null)!;
    bool Expired(string value){
        using var doc=JsonDocument.Parse(value);
        return (bool)expired.Invoke(null,[doc.RootElement,65,Dream,now])!;
    }
    string Record(long id,long deadline)=>JsonSerializer.Serialize(new{adventure_item_expiry=new Dictionary<string,long[]>{{"65",[id,deadline]}}});
    // These are detached reader observations, not proof of lawful missing
    // deadlines. A future ordinary craft must require an actual matching live
    // expiry row; the original generic reader alone does not establish it.
    Need(!Expired(Record(Dream,now+1))&&Expired(Record(Dream,now))&&Expired(Record(Dream,now-1))&&
        !Expired(Record(Dream,0))&&!Expired(Record(Perfect,now-1))&&!Expired("{}"));

    phase="detached-existing-eight";
    var state=new JsonObject {
        ["inventory"]=new JsonArray(new JsonArray(65,Dream,1),new JsonArray(66,Dream,1)),
        ["adventure_item_expiry"]=new JsonObject {
            ["65"]=new JsonArray(Dream,now+3600),["66"]=new JsonArray(Dream,now+7200)},
        ["avatar_inventory"]=new JsonArray(Enumerable.Range(0,8).Select(i=>(JsonNode?)new JsonArray(i+1,39020L+i,3,0L,1L,0)).ToArray())
    };
    var row0=new CharRow(1,"synthetic-dream-metadata",0,"DreamMetadata",1,0,state.ToJsonString());
    var held=CharStore.GetAvatarInventory(row0);
    Need(held.Count==8&&held.Select(a=>a.Slot).Distinct().Count()==8&&
        held.All(a=>a.Count==1&&a.Period==3&&a.Ability==0&&
            (ForestAvatarCards.Source(Dream,row0.Job,a.ItemId)??AvatarServices.Material(row0.Job,a.ItemId))
                is {Grade:2,Combinable:true,Part:0}&&
            AvatarOptionRules.CanWear(row0,a.ItemId,a.Ability)));
    var lifetime=typeof(CharStore).GetMethod("AvatarCraftRemaining",Static)!;
    Need(held.All(a=>(long)lifetime.Invoke(null,[a,now])! ==0));
    Need(CharStore.GetInventory(row0).SequenceEqual(new[]{(65,Dream,1L),(66,Dream,1L)}));
    for(int stage=0;stage<=3;stage++){
        var stageState=state.DeepClone().AsObject();
        stageState["inventory_expansion_stage"]=stage;
        var role=row0 with{StateJson=stageState.ToJsonString()};
        Need(CharStore.AllowedBagPosition(role,Dream,3)&&CharStore.AllowedBagPosition(role,Dream,8)&&
            CharStore.AllowedBagPosition(role,Dream,65)&&CharStore.AllowedBagPosition(role,Dream,96+stage*8)&&
            !CharStore.AllowedBagPosition(role,Dream,2)&&!CharStore.AllowedBagPosition(role,Dream,9)&&
            !CharStore.AllowedBagPosition(role,Dream,97+stage*8));
    }

    phase="detached-original-removal-writer";
    var remove=typeof(CharStore).GetMethod("PrepareBagRemoval",Static)!;
    JsonObject? Remove(CharRow row,out List<(int Slot,long ItemId,long Count)> after){
        object?[] call=[row,new (uint Reason,int Slot,long TemplateId,long Count)[]{(0u,65,Dream,1L)},null];
        var root=(JsonObject?)remove.Invoke(null,call);
        after=(List<(int,long,long)>)call[2]!;
        return root;
    }
    string before=row0.StateJson;
    var paid=Remove(row0,out var remaining);
    Need(paid!=null&&remaining.SequenceEqual(new[]{(66,Dream,1L)}));
    string next=CharStore.WriteReceivedItems(row0,paid!.ToJsonString(),remaining)??throw new InvalidOperationException();
    var nextState=JsonNode.Parse(next)!.AsObject();
    Need(row0.StateJson==before&&JsonNode.DeepEquals(nextState["avatar_inventory"],state["avatar_inventory"])&&
        nextState["adventure_item_expiry"] is JsonObject deadlines&&deadlines.Count==1&&
        JsonNode.DeepEquals(deadlines["66"],state["adventure_item_expiry"]!["66"])&&
        deadlines["65"]==null&&CharStore.GetInventory(row0 with{StateJson=next}).SequenceEqual(remaining));
    var stale=state.DeepClone().AsObject();
    stale["adventure_item_expiry"]!["65"]=new JsonArray(Dream,now-3600);
    var expiredRole=row0 with{StateJson=stale.ToJsonString()};
    Need(!CharStore.GetInventory(expiredRole).Any(r=>r.Slot==65)&&Remove(expiredRole,out _)==null);
    var locked=state.DeepClone().AsObject();locked["inventory_locks"]=new JsonObject{["65"]=true};
    Need(Remove(row0 with{StateJson=locked.ToJsonString()},out _)==null);
    Console.WriteLine("CSHARP_DREAM_EIGHT_PURE_PASS need=8 days=30 single=1 account=1 ordinary=1 materials=71726 fixed=128 held=8 detached-debit=1 reject=2 retained-deadline=1");
}catch{
    Console.WriteLine("CSHARP_DREAM_EIGHT_FAIL phase="+phase);
    throw;
}
