using FreshRoot;
using MySqlConnector;
using System.Collections.Concurrent;
using System.Reflection;
using System.Text.Json;
using System.Text.Json.Nodes;
using System.Text.RegularExpressions;

const BindingFlags Private = BindingFlags.Instance | BindingFlags.NonPublic;
const string SourceCommit = "68d38fbd5e2a26e6cbef6a500325a27299ddac1f";
if(args.Length != 1)throw new ArgumentException("Explicit output path required");
string connection = Environment.GetEnvironmentVariable("CN100_MYSQL_CONNECTION")!;
var options = new MySqlConnectionStringBuilder(connection);
if(options.Server != "127.0.0.1" || options.Port != 33360 || options.UserID != "cn100_audit" ||
    !Regex.IsMatch(options.Database,"^dnf100_game_source_[0-9]+$") || string.IsNullOrEmpty(options.Password))
    throw new InvalidOperationException("Dedicated package source schema required");
string commit = Environment.GetEnvironmentVariable("PACKAGE_SOURCE_COMMIT")!;
if(commit != SourceCommit)throw new InvalidDataException("Source commitment");
var rustCommit=Environment.GetEnvironmentVariable("PACKAGE_RUST_COMMIT")!;
if(!Regex.IsMatch(rustCommit,"^[a-f0-9]{40}$"))throw new InvalidDataException("Rust commitment");
string output=Path.GetFullPath(args[0]);string dir=Path.GetDirectoryName(output)!;
Directory.CreateDirectory(dir);
var cfg=new AppConfig();CharStore.InitializeMySql(cfg);
var log=new FileLog(Path.Combine(dir,"source-log"));
var store=new CharStore(cfg,log,Path.Combine(dir,"source-world"));
if(store.Counts() != (0,0) || !store.CreateAccount("package_account","package-test-only"))
    throw new InvalidDataException("Empty source fixture");
var role=store.CreateCharacter("package_account","宠物角色",0,0,0)!;
if(role==null)throw new InvalidDataException("Source role");
var sibling=store.CreateCharacter("package_account","旁源角色",0,1,0)!;
if(sibling==null)throw new InvalidDataException("Source sibling");
var commitState=typeof(CharStore).GetMethod("CommitCharacterState",Private,null,[typeof(CharRow),typeof(string)],null)!;
var handler=typeof(GameServer).GetMethod("OpenGiftAsync",Private)!;
var game=new GameServer(cfg,store,log,new AuthPending());
var online=(ConcurrentDictionary<int,GameSession>)typeof(GameServer).GetField("_online",Private)!.GetValue(game)!;
using var db=new MySqlConnection(connection);db.Open();
string Scalar(string sql){using var cmd=new MySqlCommand(sql,db);return Convert.ToString(cmd.ExecuteScalar(),System.Globalization.CultureInfo.InvariantCulture)!;}
object World()=>new{Revision=long.Parse(Scalar("SELECT revision FROM cn100_world WHERE singleton=1")),Globals=JsonSerializer.Deserialize<JsonElement>(Scalar("SELECT globals_json FROM cn100_world WHERE singleton=1"))};
CharRow Physical(int id)=>JsonSerializer.Deserialize<CharRow>(Scalar($"SELECT snapshot_json FROM cn100_characters WHERE character_id={id}"))!;
JsonElement Account()=>JsonSerializer.Deserialize<JsonElement>(Scalar("SELECT snapshot_json FROM cn100_accounts WHERE account_id='package_account'"));
void Sql(string sql){using var cmd=new MySqlCommand(sql,db);cmd.ExecuteNonQuery();}
System.Text.Encoding.RegisterProvider(System.Text.CodePagesEncodingProvider.Instance);
byte[] Body(int slot,byte mode=0)=>BitConverter.GetBytes((ushort)slot).Concat(new[]{mode}).ToArray();
var cases=new List<object>();
const long sourceItem=490710857;
long[] rewardIds=[490710858,490710859,490710860,490710862,490710864,490710865,490710866,490710867,490710868,490710869,490710870];
var capacity=typeof(CharStore).GetMethod("StackCapacity",BindingFlags.Static|BindingFlags.NonPublic)!;
var shared=typeof(CharStore).GetMethod("SharedStone",BindingFlags.Static|BindingFlags.NonPublic)!;
var categories=rewardIds.Prepend(sourceItem).Select(item=>new{Item=item,Range=CharStore.CategoryRange(item).Start,End=CharStore.CategoryRange(item).End,Capacity=(long)capacity.Invoke(null,[item])!,Separate=CharStore.SeparateCopies(item),Shared=(bool)shared.Invoke(null,[item])!,VoucherDays=CharStore.VoucherDays(item),Durability=RepairCatalog.MaxDurability((int)item)}).ToArray();
Console.WriteLine("PACKAGE_CATEGORIES "+string.Join(",",categories.Select(c=>$"{c.Item}:{c.Range}-{c.End}:cap={c.Capacity}:single={c.Separate}:shared={c.Shared}:voucher={c.VoucherDays}:dur={c.Durability}")));
List<GiftCatalog.Reward>? actualRewards=null;
async Task Case(string name,int slot=65,long item=sourceItem,int count=1,Action<JsonObject>? edit=null,byte[]? body=null,bool owner=true,bool fault=false,bool retry=false,bool retrySuccess=false,string phase="Town",bool clean=false,bool expected=true,int failAfter=-1){
    var actual=store.FindCharacter(role.Id)!;
    var state=JsonNode.Parse(actual.StateJson)!.AsObject();
    state["inventory"]=new JsonArray(new JsonArray(slot,item,count));
    state["gold"]=1000;
    state["inventory_expansion_stage"]=0;
    foreach(var key in new[]{"pet_supply_until","unsealed","equipment_lock","inventory_locks","sort_lock","equipment_craft","durability","skill_switch_cn","unknown_test"})state.Remove(key);
    if(!clean)state["unknown_test"]=new JsonObject{{"retained",123}};
    state.Remove("avatar_inventory");state.Remove("pet_inventory");
    edit?.Invoke(state);
    var seeded=(CharRow?)commitState.Invoke(store,[actual,state.ToJsonString()])??throw new InvalidDataException("Source seed "+name);
    using var stream=new FaultStream(failAfter);
    var s=new GameSession{Authed=true,Account=seeded.AccountId,Selected=seeded,Roster=store.ListCharacters(seeded.AccountId),Phase=phase,Town=38,Area=1,Stream=stream,Perks=SoloPerks.Legacy,GamePort=10019,IsLoopback=true};
    if(owner)online[seeded.Id]=s;
    var request=body??Body(slot);
    if(name=="normal"){
        var plan=GiftCatalog.Build(seeded,request,510,DateTimeOffset.UtcNow.ToUnixTimeSeconds(),0);
        actualRewards=plan.Rewards;
        if(plan.Source!=sourceItem||plan.OpenCount!=1||plan.Rewards.Count!=11||plan.Rewards.Any(r=>r.Kind!="stackable"||r.Count!=1))throw new InvalidDataException("Original package definition is not the supported fixed stackables");
    }
    async Task<object> Call(string command,bool fail){
        var currentRequest=request;
        var before=Physical(role.Id);var beforeSibling=Physical(sibling.Id);var beforeWorld=World();var beforeAccount=Account();var logical=s.Selected;
        if(fail)Sql("CREATE TRIGGER package_fault BEFORE UPDATE ON cn100_world FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='package save fault'");
        stream.SetLength(0);stream.Position=0;long now=DateTimeOffset.UtcNow.ToUnixTimeMilliseconds();
        string? transportError=null;
        try{await(Task)handler.Invoke(game,[stream,s,currentRequest,(ushort)510])!;}
        catch(IOException error)when(failAfter>=0){transportError=error.GetType().Name;}
        finally{if(fail)Sql("DROP TRIGGER package_fault");}
        long after=DateTimeOffset.UtcNow.ToUnixTimeMilliseconds();
        if(failAfter>=0 && (transportError==null || !s.TransportFailed || stream.CanWrite))throw new InvalidDataException("Source package send fault not exercised "+name);
        using var copy=new MemoryStream(stream.ToArray(),writable:false);var frames=new List<byte[]>();
        while(copy.Position<copy.Length)frames.Add(await Wire.ReadServerFrameAsync(copy,CancellationToken.None));
        return new{Name=name+"-"+command,CurrentOwner=owner,Fault=fail,SendFailureAfter=failAfter,TransportError=transportError,TransportFailed=s.TransportFailed,WriteAttempts=stream.Attempts,ExpectedCommit=expected&&!fail&&(!retry||command=="first"||fault||retrySuccess),Request=currentRequest,Phase=phase,Before=before,SelectedBefore=logical,BeforeSibling=beforeSibling,BeforeWorld=beforeWorld,BeforeAccount=beforeAccount,After=Physical(role.Id),AfterSibling=Physical(sibling.Id),AfterWorld=World(),SelectedAfter=s.Selected,Frames=frames,NowMs=now,AfterMs=after,Account=Account()};
    }
    cases.Add(await Call("first",fault));
    if(retry)cases.Add(await Call("retry",false));

    online.TryRemove(seeded.Id,out _);
}
await Case("normal",retry:true);
await Case("two-copies",count:2,retry:true,retrySuccess:true);
await Case("quick",slot:3);
await Case("expanded",slot:120,edit:s=>s["inventory_expansion_stage"]=3);
await Case("locked-expansion",slot:120,expected:false);
await Case("wrong-tab",slot:121,expected:false);
await Case("wrong-low-slot",slot:2,expected:false);
await Case("source-lock",edit:s=>s["sort_lock"]=new JsonObject{{"65",false}},expected:false);
await Case("source-duplicate",edit:s=>s["inventory"]=new JsonArray(new JsonArray(65,sourceItem,1),new JsonArray(65,sourceItem,1)),expected:false);
await Case("wrong-package",item:25,expected:false);
await Case("short",body:[65,0],expected:false);
await Case("long",body:[65,0,0,0],expected:false);
await Case("mode",body:Body(65,1),expected:false);
await Case("unowned",owner:false,expected:false);
await Case("dungeon",phase:"Dungeon");
void Fill(JsonObject s,int last=96,bool quick=true){
    var inv=(JsonArray)s["inventory"]!;
    for(int i=66;i<=last;i++)inv.Add(new JsonArray(i,25,1));
    if(quick)for(int i=3;i<=8;i++)inv.Add(new JsonArray(i,25,1));
}
await Case("full",edit:s=>Fill(s),expected:false);
await Case("quick-fallback",edit:s=>Fill(s,91,false));
await Case("locked-empty",edit:s=>s["sort_lock"]=new JsonObject{{"66",false},{"67",false},{"68",false}});
await Case("merge-cap-minus-one",edit:s=>((JsonArray)s["inventory"]!).Add(new JsonArray(66,490710864,999)));
await Case("merge-cap-full",edit:s=>((JsonArray)s["inventory"]!).Add(new JsonArray(66,490710864,1000)));
await Case("merge-maximum-full",edit:s=>((JsonArray)s["inventory"]!).Add(new JsonArray(66,490710858,int.MaxValue)));
await Case("merge-quick",edit:s=>((JsonArray)s["inventory"]!).Add(new JsonArray(3,490710864,1)));
await Case("merge-locked",edit:s=>{((JsonArray)s["inventory"]!).Add(new JsonArray(66,490710864,1));s["sort_lock"]=new JsonObject{{"66",false}};});
await Case("metadata-cleared-on-reuse",edit:s=>{s["durability"]=new JsonObject{{"65",7},{"66",8}};s["equipment_craft"]=new JsonObject{{"65",new JsonObject{{"Item",sourceItem},{"Type",1}}}};});
await Case("avatar-pet-normalizes",edit:s=>{s["avatar_inventory"]=new JsonArray(new JsonArray(2,401010001,3,123,1,0),new JsonArray(1,401010002,3,456,1,0));s["pet_inventory"]=JsonSerializer.SerializeToNode(new PetItem[]{new(1000,63000,101,"旧名",3,33,77,5,1){ExpHundredths=19}});});
await Case("save-fault",fault:true,retry:true);
await Case("tcp-clean",clean:true);
for(int i=0;i<12;i++)await Case("transport-"+i,failAfter:i);
File.WriteAllBytes(output,JsonSerializer.SerializeToUtf8Bytes(new{SourceCommit,RustCommit=rustCommit,Cases=cases,Categories=categories,Rewards=actualRewards}));
Console.WriteLine($"CSHARP_PACKAGE_SOURCE_PASS cases={cases.Count} rewards={actualRewards!.Count}");
sealed class FaultStream(int failAfter):MemoryStream {
    public int Attempts;
    public override ValueTask WriteAsync(ReadOnlyMemory<byte> buffer,CancellationToken token=default){
        int index=Attempts++;
        if(index==failAfter)throw new IOException("Source package send fault");
        return base.WriteAsync(buffer,token);
    }
}
