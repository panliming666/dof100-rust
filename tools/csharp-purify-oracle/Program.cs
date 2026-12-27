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
    throw new InvalidOperationException("Dedicated purify source schema required");
string commit = Environment.GetEnvironmentVariable("PURIFY_SOURCE_COMMIT")!;
if(commit != SourceCommit)throw new InvalidDataException("Source commitment");
var rustCommit=Environment.GetEnvironmentVariable("PURIFY_RUST_COMMIT")!;
if(!Regex.IsMatch(rustCommit,"^[a-f0-9]{40}$"))throw new InvalidDataException("Rust commitment");
string output=Path.GetFullPath(args[0]);string dir=Path.GetDirectoryName(output)!;
Directory.CreateDirectory(dir);
var cfg=new AppConfig();CharStore.InitializeMySql(cfg);
var log=new FileLog(Path.Combine(dir,"source-log"));
var store=new CharStore(cfg,log,Path.Combine(dir,"source-world"));
if(store.Counts() != (0,0) || !store.CreateAccount("purify_account","purify-test-only"))
    throw new InvalidDataException("Empty source fixture");
var role=store.CreateCharacter("purify_account","宠物角色",0,0,0)!;
if(role==null)throw new InvalidDataException("Source role");
var sibling=store.CreateCharacter("purify_account","旁源角色",0,1,0)!;
if(sibling==null)throw new InvalidDataException("Source sibling");
var commitState=typeof(CharStore).GetMethod("CommitCharacterState",Private,null,[typeof(CharRow),typeof(string)],null)!;
var handler=typeof(GameServer).GetMethod("HandlePurifyAsync",Private)!;
var game=new GameServer(cfg,store,log,new AuthPending());
var online=(ConcurrentDictionary<int,GameSession>)typeof(GameServer).GetField("_online",Private)!.GetValue(game)!;
using var db=new MySqlConnection(connection);db.Open();
string Scalar(string sql){using var cmd=new MySqlCommand(sql,db);return Convert.ToString(cmd.ExecuteScalar(),System.Globalization.CultureInfo.InvariantCulture)!;}
object World()=>new{Revision=long.Parse(Scalar("SELECT revision FROM cn100_world WHERE singleton=1")),Globals=JsonSerializer.Deserialize<JsonElement>(Scalar("SELECT globals_json FROM cn100_world WHERE singleton=1"))};
CharRow Physical(int id)=>JsonSerializer.Deserialize<CharRow>(Scalar($"SELECT snapshot_json FROM cn100_characters WHERE character_id={id}"))!;
JsonElement Account()=>JsonSerializer.Deserialize<JsonElement>(Scalar("SELECT snapshot_json FROM cn100_accounts WHERE account_id='purify_account'"));
void Sql(string sql){using var cmd=new MySqlCommand(sql,db);cmd.ExecuteNonQuery();}
System.Text.Encoding.RegisterProvider(System.Text.CodePagesEncodingProvider.Instance);
var openHandler=typeof(GameServer).GetMethod("HandleUseStackableAsync",Private)!;
byte[] Body(int target,uint item,int material,uint code)=>BitConverter.GetBytes((ushort)target).Concat(BitConverter.GetBytes(item)).Concat(BitConverter.GetBytes((ushort)material)).Concat(BitConverter.GetBytes(code)).ToArray();
byte[] Open(int slot,uint item,bool compact=false)=>BitConverter.GetBytes((ushort)slot).Concat(compact?Array.Empty<byte>():new byte[]{0}).Concat(BitConverter.GetBytes(777u)).Concat(BitConverter.GetBytes(item)).Concat(compact?Array.Empty<byte>():new byte[4]).ToArray();
var cases=new List<object>();var openCases=new List<object>();
var rules=EquipmentCraftCatalog.Data.Value.Purify.ToDictionary(k=>k.Key,v=>v.Value);
rules.Add(490710301,1);rules.Add(490025101,1);
var categories=rules.Keys.Order().Select(item=>new{Item=item,Range=CharStore.CategoryRange(item).Start,End=CharStore.CategoryRange(item).End,Event=FestivalSupplies.EventOf(item)}).ToArray();
Console.WriteLine("PURIFY_CATEGORIES "+string.Join(",",categories.Where(c=>c.Range!=65||c.End!=120||c.Event!=0).Select(c=>$"{c.Item}:{c.Range}-{c.End}:event={c.Event}")));
var activities=store.ActivitySwitches;
activities.Update(activities.Read().Revision,false,[]);
async Task Case(string name,int target=9,uint item=10000,int material=65,long code=1183,int count=2,int kind=129,Action<JsonObject>? edit=null,byte[]? body=null,bool owner=true,bool fault=false,bool retry=false,string phase="Town",bool clean=false,bool opener=false,bool expected=true,int failAfter=-1){
    var actual=store.FindCharacter(role.Id)!;
    var state=JsonNode.Parse(actual.StateJson)!.AsObject();
    state["inventory"]=new JsonArray(new JsonArray(target,item,1),new JsonArray(material,code,count));
    state["gold"]=1000;
    state["inventory_expansion_stage"]=0;
    foreach(var key in new[]{"pet_supply_until","unsealed","equipment_lock","inventory_locks","sort_lock","equipment_craft","durability","skill_switch_cn","unknown_test"})state.Remove(key);
    if(!clean)state["unknown_test"]=new JsonObject{{"retained",123}};
    state["equipment_craft"]=new JsonObject{{target.ToString(),new JsonObject{{"Item",item},{"Type",kind},{"Value",33},{"Upgrade",4},{"Forge",1},{"Quality",0}}}};
    if(!clean)state["equipment_craft"]![target.ToString()]!["UnknownField"]=123;
    edit?.Invoke(state);
    var seeded=(CharRow?)commitState.Invoke(store,[actual,state.ToJsonString()])??throw new InvalidDataException("Source seed "+name);
    using var stream=new FaultStream(failAfter);
    var s=new GameSession{Authed=true,Account=seeded.AccountId,Selected=seeded,Roster=store.ListCharacters(seeded.AccountId),Phase=phase,Town=38,Area=1,Stream=stream,Perks=SoloPerks.Legacy,GamePort=10019,IsLoopback=true};
    if(owner)online[seeded.Id]=s;
    var request=body??Body(target,item,material,(uint)code);
    async Task<object> Call(string command,bool fail){
        var before=Physical(role.Id);var beforeSibling=Physical(sibling.Id);var beforeWorld=World();var logical=s.Selected;
        if(fail)Sql("CREATE TRIGGER purify_fault BEFORE UPDATE ON cn100_world FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='purify save fault'");
        stream.SetLength(0);stream.Position=0;long now=DateTimeOffset.UtcNow.ToUnixTimeMilliseconds();
        string? transportError=null;
        try{await(Task)(opener?openHandler:handler).Invoke(game,[stream,s,request])!;}
        catch(IOException error)when(failAfter>=0){transportError=error.GetType().Name;}
        finally{if(fail)Sql("DROP TRIGGER purify_fault");}
        long after=DateTimeOffset.UtcNow.ToUnixTimeMilliseconds();
        if(failAfter>=0 && (transportError==null || !s.TransportFailed || stream.CanWrite))throw new InvalidDataException("Source purify send fault not exercised "+name);
        using var copy=new MemoryStream(stream.ToArray(),writable:false);var frames=new List<byte[]>();
        while(copy.Position<copy.Length)frames.Add(await Wire.ReadServerFrameAsync(copy,CancellationToken.None));
        return new{Name=name+"-"+command,CurrentOwner=owner,Fault=fail,SendFailureAfter=failAfter,TransportError=transportError,TransportFailed=s.TransportFailed,WriteAttempts=stream.Attempts,ExpectedCommit=expected&&!fail&&!opener&&(!retry||command=="first"||fault),Request=request,Phase=phase,Before=before,SelectedBefore=logical,BeforeSibling=beforeSibling,BeforeWorld=beforeWorld,After=Physical(role.Id),AfterSibling=Physical(sibling.Id),AfterWorld=World(),SelectedAfter=s.Selected,Frames=frames,NowMs=now,AfterMs=after,Account=Account()};
    }
    var sink=opener?openCases:cases;
    sink.Add(await Call("first",fault));
    if(retry)sink.Add(await Call("retry",false));
    online.TryRemove(seeded.Id,out _);
}
foreach(var material in categories)await Case($"material-{material.Item}",code:material.Item,expected:material.Event==0);
for(int kind=129;kind<=132;kind++)await Case($"type-{kind}",kind:kind);
await Case("last-copy",count:1,edit:s=>s["durability"]=new JsonObject{{"65",3},{"66",4}});
await Case("quickbar",material:3);
await Case("expanded",material:120,edit:s=>s["inventory_expansion_stage"]=3);
await Case("expansion-locked",material:120,expected:false);
await Case("bad-source-tab",material:121,expected:false);
await Case("locked-source",edit:s=>s["sort_lock"]=new JsonObject{{"65",false}},expected:false);
await Case("locked-target",edit:s=>s["sort_lock"]=new JsonObject{{"9",true}},expected:false);
await Case("wrong-type",kind:1,expected:false);
await Case("growth",edit:s=>s["equipment_craft"]!["9"]!["GrowthUntil"]=DateTimeOffset.UtcNow.ToUnixTimeSeconds()+60000,expected:false);
await Case("wrong-template",body:Body(9,10001,65,1183),expected:false);
await Case("wrong-material",body:Body(9,10000,65,1184),expected:false);
await Case("short",body:Body(9,10000,65,1183)[..^1],expected:false);
await Case("duplicate",edit:s=>s["inventory"]=new JsonArray(new JsonArray(9,10000,1),new JsonArray(65,1183,1),new JsonArray(65,1183,1)),expected:false);
await Case("stack-target",edit:s=>s["inventory"]=new JsonArray(new JsonArray(9,10000,2),new JsonArray(65,1183,2)),expected:false);
await Case("unowned",owner:false,expected:false);
await Case("dungeon",phase:"Dungeon",expected:false);
await Case("save-fault",fault:true,retry:true);
await Case("repeated",retry:true);
await Case("tcp-clean",clean:true);
await Case("open-basic",body:Open(65,1183),opener:true,retry:true);
await Case("open-compact",body:Open(65,1183,true),opener:true);
await Case("open-zero",body:Open(65,0),opener:true);
await Case("open-locked-compact",body:Open(65,1183,true),opener:true,edit:s=>s["sort_lock"]=new JsonObject{{"65",false}});
await Case("open-event-closed",code:490710300,body:Open(65,490710300),opener:true);
await Case("open-mismatch",body:Open(65,1184),opener:true);
for(int index=0;index<3;index++)await Case("transport-"+index,failAfter:index);
File.WriteAllBytes(output,JsonSerializer.SerializeToUtf8Bytes(new{SourceCommit,RustCommit=rustCommit,Cases=cases,OpenCases=openCases,Rules=rules,Categories=categories}));
Console.WriteLine($"CSHARP_PURIFY_SOURCE_PASS cases={cases.Count} rules={rules.Count} open={openCases.Count}");

sealed class FaultStream(int failAfter):MemoryStream {
    public int Attempts;
    public override ValueTask WriteAsync(ReadOnlyMemory<byte> buffer,CancellationToken token=default){
        int index=Attempts++;
        if(index==failAfter)throw new IOException("Source purify send fault");
        return base.WriteAsync(buffer,token);
    }
}
