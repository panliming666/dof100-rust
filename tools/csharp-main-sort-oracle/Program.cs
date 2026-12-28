using System.Reflection;
using System.Text;
using System.Text.Json;
using System.Text.Json.Nodes;
using FreshRoot;
using MySqlConnector;

const BindingFlags Private=BindingFlags.Instance|BindingFlags.NonPublic;
if(args.Length!=1)throw new ArgumentException("Explicit output");
Encoding.RegisterProvider(CodePagesEncodingProvider.Instance);
var output=Path.GetFullPath(args[0]);Directory.CreateDirectory(Path.GetDirectoryName(output)!);
var connection=Environment.GetEnvironmentVariable("CN100_MYSQL_CONNECTION")!;
var options=new MySqlConnectionStringBuilder(connection);
if(options.Server!="127.0.0.1"||options.Port!=33360||options.UserID!="cn100_audit"||
    !options.Database.StartsWith("dnf100_sort_source_")||options.Database.Length<="dnf100_sort_source_".Length||
    !options.Database["dnf100_sort_source_".Length..].All(char.IsAsciiDigit))
    throw new InvalidOperationException("Isolated personal sort source schema required");
var config=new AppConfig();CharStore.InitializeMySql(config);
var log=new FileLog(Path.Combine(Path.GetDirectoryName(output)!,"source-log"));
var dir=Path.Combine(Path.GetDirectoryName(output)!,"source-world");
var store=new CharStore(config,log,dir);
const string owner="sort_test";
if(store.Counts()!=(0,0)||!store.CreateAccount(owner,"test-sort-only"))throw new InvalidOperationException("Fresh source schema required");
var role=store.CreateCharacter(owner,"整理测试",0,0,0)!;
var sibling=store.CreateCharacter(owner,"其他整理",0,1,0)!;
using var sql=new MySqlConnection(connection);sql.Open();
JsonNode Read(string command){using var q=new MySqlCommand(command,sql);return JsonNode.Parse((string)q.ExecuteScalar()!)!;}
JsonNode Physical(int id)=>Read("SELECT snapshot_json FROM cn100_characters WHERE character_id="+id);
long Rev(){using var cmd=new MySqlCommand("SELECT revision FROM cn100_world WHERE singleton=1",sql);return Convert.ToInt64(cmd.ExecuteScalar());}
JsonNode World()=>Read("SELECT globals_json FROM cn100_world WHERE singleton=1");
JsonNode initialAccount=Read("SELECT snapshot_json FROM cn100_accounts WHERE account_id='sort_test'");
var baseline=World();long revision=Rev();var baseRole=Physical(role.Id);var baseSibling=Physical(sibling.Id);
void Exec(string command){using var q=new MySqlCommand(command,sql);q.ExecuteNonQuery();}
void Role(int id,JsonNode data){using var q=new MySqlCommand("UPDATE cn100_characters SET snapshot_json=@row WHERE character_id=@id",sql);q.Parameters.AddWithValue("row",data.ToJsonString());q.Parameters.AddWithValue("id",id);q.ExecuteNonQuery();}
void Seed(int variant){
    using(var q=new MySqlCommand("UPDATE cn100_world SET revision=@rev,globals_json=@root WHERE singleton=1",sql)){
        q.Parameters.AddWithValue("rev",revision);q.Parameters.AddWithValue("root",baseline.ToJsonString());q.ExecuteNonQuery();}
    var row=baseRole.DeepClone().AsObject();var state=JsonNode.Parse(row["StateJson"]!.GetValue<string>())!.AsObject();
    var existing=state["inventory"] as JsonArray??new JsonArray();
    var rows=new JsonArray(existing.Where(x=>x![0]!.GetValue<int>()<9).Select(x=>x!.DeepClone()).ToArray());
    void Add(int slot,long item,long count)=>rows.Add(new JsonArray(slot,item,count));
    if(variant==0||variant==1){Add(125,3027,variant==0?2:2147483646);Add(126,3027,3);Add(123,3030,4);Add(127,3142,1);if(variant==0)Add(128,3027,5);}
    else if(variant==2){
        Add(70,10401,1);Add(69,10302653,1);Add(74,8474,1);Add(71,8301,1);
        state["inventory_locks"]=new JsonObject{["74"]=true};
        state["durability"]=new JsonObject{["70"]=10,["9"]=12,["71"]=13,["10"]=14};
        state["unsealed"]=new JsonObject{["70"]=new JsonObject{["count"]=1,["ids"]=new JsonArray(1),["w1"]=new JsonArray(2),["w2"]=new JsonArray(3)}};
        state["adventure_item_expiry"]=new JsonObject{["69"]=new JsonArray(10302653,DateTimeOffset.UtcNow.ToUnixTimeSeconds()+36000),["131080"]=new JsonArray(10302653,DateTimeOffset.UtcNow.ToUnixTimeSeconds()+36000),["131081"]=new JsonArray(10302653,DateTimeOffset.UtcNow.ToUnixTimeSeconds()+36000)};
    }
    else if(variant==3){Add(102,8301,1);Add(75,8474,1);}
    else if(variant==4){Add(360,2500000,1);Add(341,2500001,1);}
    else if(variant==5){Add(179,10310267,1);Add(182,10310268,1);}
    else if(variant==6){Add(252,10154434,1);Add(246,10154436,1);}
    else if(variant==7){Add(125,3027,2);Add(126,3027,3);Add(127,3030,4);state["unknown_slot_metadata"]=new JsonObject{["126"]=true};}
    else if(variant==9){Add(125,3027,2);Add(126,3027,3);Add(127,3030,4);}
    else if(variant==10){Add(68,8474,1);Add(70,8301,1);}
    else if(variant==11){Add(65,8301,1);Add(66,8474,1);}
    else if(variant==12){Add(125,2680313,995);Add(126,2680313,10);Add(127,3019,4);Add(128,3019,5);}
    else if(variant==13){Add(235,3227,5);Add(236,3227,7);Add(237,2610013,2);}
    else if(variant==14){Add(125,10002610,6);Add(126,10002610,4);}
    state["inventory"]=rows;
    row["StateJson"]=state.ToJsonString();Role(role.Id,row);Role(sibling.Id,baseSibling);Exec("DELETE FROM cn100_documents");
}
byte[] Body(byte cat,byte order=0)=>[6,0,0,0,16,0,24,cat,32,order];
var dispatch=typeof(GameServer).GetMethod("DispatchAsync",Private)!;
var current=typeof(GameServer).GetMethod("CurrentPlayer",Private)!;
var unregister=typeof(GameServer).GetMethod("UnregisterOnline",Private)!;
var plain=typeof(CharStore).GetMethod("PlainSortMaterial",BindingFlags.Static|BindingFlags.NonPublic)!;
var capacity=typeof(CharStore).GetMethod("StackCapacity",BindingFlags.Static|BindingFlags.NonPublic)!;
foreach(long item in new long[]{3027,3028,3030,3142,3151,3156})
    if(!(bool)plain.Invoke(null,[item])!||CharStore.CategoryRange(item).Start!=121||Convert.ToInt64(capacity.Invoke(null,[item]))!=int.MaxValue)
        throw new InvalidOperationException("source plain material mismatch "+item);
var attach=(Lazy<Dictionary<long,string>>)typeof(AccountCargoPolicy).GetField("Attach",BindingFlags.Static|BindingFlags.NonPublic)!.GetValue(null)!;
var ids=attach.Value.Keys.Concat(ModCatalog.Data.Binding.Keys).Distinct().Order().ToArray();
var catalog=ids.Where(i=>(bool)plain.Invoke(null,[i])!).Select(i=>i+":"+CharStore.CategoryRange(i).Start+":"+Convert.ToInt64(capacity.Invoke(null,[i]))).ToArray();
if(catalog.Length!=842)throw new InvalidOperationException("Pinned ordinary sorting catalog count changed");
Console.WriteLine("MAIN_SORT_CATALOG_COUNT "+catalog.Length);
foreach(var chunk in catalog.Chunk(100))Console.WriteLine("MAIN_SORT_CATALOG "+string.Join(",",chunk));
var commit=typeof(CharStore).GetMethod("CommitCharacterState",Private,null,[typeof(CharRow),typeof(string)],null)!;
var cases=new List<object>();
for(int variant=0;variant<15;variant++){
    Seed(variant);
    var source=new CharStore(config,log,dir);
    if(variant is >=9 and <=11){
        var roleRow=source.FindCharacter(role.Id)!;
        var root=JsonNode.Parse(roleRow.StateJson)!.AsObject();
        ((JsonArray)root["inventory"]!).Add(new JsonArray(363,3033,3));
        if(commit.Invoke(source,[roleRow,root.ToJsonString()])==null)throw new InvalidOperationException("Actual source shared material credit");
    }
    var initial=new{Revision=Rev(),Globals=World(),Role=Physical(role.Id),Sibling=Physical(sibling.Id)};
    var game=new GameServer(config,source,log,new AuthPending());using var stream=new MemoryStream();
    var session=new GameSession{Authed=true,Account=owner,Roster=source.ListCharacters(owner),Phase="Roster",Stream=stream,GamePort=10019,Perks=SoloPerks.Legacy,IsLoopback=true};
    async Task<byte[][]> Call(ushort op,byte[] body){stream.SetLength(0);stream.Position=0;await(Task)dispatch.Invoke(game,[stream,session,"main-sort-source",op,body])!;
        stream.Position=0;var frames=new List<byte[]>();while(stream.Position<stream.Length)frames.Add(await Wire.ReadServerFrameAsync(stream,CancellationToken.None));return frames.ToArray();}
    async Task Check(string name,byte[] body,bool fault=false,bool reselect=false,bool staleFixed=false){
        if(reselect){await Call(7,[]);await Call(4,[0,0]);if(!(bool)current.Invoke(game,[session])!)throw new InvalidOperationException("Source reselect");}
        if(staleFixed) {
            var selected=session.Selected!;
            foreach(long count in new[]{4L,3L}){
                var peer=source.FindCharacter(sibling.Id)!;
                var root=JsonNode.Parse(peer.StateJson)!.AsObject();
                var cube=((JsonArray)root["inventory"]!).Select(x=>x!.AsArray()).Single(x=>x[0]!.GetValue<int>()==363);
                cube[2]=count;
                if(commit.Invoke(source,[peer,root.ToJsonString()])==null)throw new InvalidOperationException("Source same-count authority sibling commit");
            }
            var currentRole=source.FindCharacter(role.Id)!;
            if(currentRole.StateJson!=selected.StateJson||currentRole.FixedMaterialRevision==selected.FixedMaterialRevision)
                throw new InvalidOperationException("Source hidden revision stale fixture was not established");
        }
        var before=new{Revision=Rev(),Globals=World(),Role=Physical(role.Id),Sibling=Physical(sibling.Id)};
        long now=DateTimeOffset.UtcNow.ToUnixTimeSeconds();
        if(fault)Exec("CREATE TRIGGER main_sort_fault BEFORE UPDATE ON cn100_world FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='sort rollback fixture'");
        byte[][] frames;
        try{frames=await Call(20,body);}finally{if(fault)Exec("DROP TRIGGER main_sort_fault");}
        var after=new{Revision=Rev(),Role=Physical(role.Id),Sibling=Physical(sibling.Id)};
        cases.Add(new{Variant=variant,Name=name,Body=body,Fault=fault,Reselect=reselect,StaleFixed=staleFixed,Now=now,Initial=initial,Before=before,After=after,Frames=frames});
    }
    try{
        await Call(4,[0,0]);if(!(bool)current.Invoke(game,[session])!||session.Phase!="Town")throw new InvalidOperationException("Source C4 failed");
        if(variant==0){await Check("merge-plain",Body(3));await Check("already-sorted",Body(3));await Check("bad-order",Body(3,1));await Check("malformed-tag",[6,0,0,0,16,0,24,3,99,0]);}
        else if(variant==1){await Check("bounded-stack-merge",Body(3));}
        else if(variant==2){await Check("metadata-write-failure",Body(2),fault:true);await Check("metadata-sort",Body(2));await Check("metadata-reselect",Body(2),reselect:true);}
        else if(variant==3){await Check("legacy-recovery",Body(2));}
        else if(variant==4){await Check("extended-emblem",Body(9));}
        else if(variant==5){await Check("quest-bag",Body(4));}
        else if(variant==6){await Check("expert-bag",Body(10));}
        else if(variant==7){await Check("opaque-no-coalescing",Body(3));}
        else if(variant==8){await Check("empty-no-save",Body(2));}
        else if(variant==9){await Check("positive-shared-merge",Body(3));await Check("positive-shared-no-op",Body(3));}
        else if(variant==10){await Check("same-count-stale-save",Body(2),staleFixed:true);await Check("fresh-after-reselect",Body(2),reselect:true);}
        else if(variant==11){await Check("same-count-stale-no-op",Body(2),staleFixed:true);await Check("fresh-no-op",Body(2),reselect:true);}
        else if(variant==12){
            await Check("catalog-finite-and-unlimited-sort",Body(3));
            var sorted=CharStore.GetInventory(source.FindCharacter(role.Id)!);
            if(!sorted.Where(r=>r.ItemId==2680313).OrderBy(r=>r.Slot).Select(r=>r.Count).SequenceEqual(new long[]{1000,5})||sorted.Where(r=>r.ItemId==3019).Sum(r=>r.Count)!=9)
                throw new InvalidOperationException("Source catalog sorting conservation");
            await Check("catalog-sorted-no-op",Body(3));
        }else if(variant==13){
            await Check("catalog-expert-material-sort",Body(10));
            if(!CharStore.GetInventory(source.FindCharacter(role.Id)!).Where(r=>r.ItemId==3227).Select(r=>r.Count).SequenceEqual(new long[]{12}))
                throw new InvalidOperationException("Source expert sorting conservation");
        }else{
            await Check("known-nonplain-finite-sort",Body(3));
            if(!CharStore.GetInventory(source.FindCharacter(role.Id)!).Where(r=>r.ItemId==10002610).OrderBy(r=>r.Slot).Select(r=>r.Count).SequenceEqual(new long[]{6,4}))
                throw new InvalidOperationException("Source nonplain stack merged unexpectedly");
        }
    }finally{session.Stream=null;unregister.Invoke(game,[session]);}
}
File.WriteAllBytes(output,JsonSerializer.SerializeToUtf8Bytes(new{InitialAccount=initialAccount,Cases=cases}));
Console.WriteLine($"CSHARP_MAIN_SORT_SOURCE_PASS cases={cases.Count}");
