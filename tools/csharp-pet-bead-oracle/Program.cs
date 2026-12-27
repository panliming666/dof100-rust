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
    throw new InvalidOperationException("Dedicated pet_bead source schema required");
string commit = Environment.GetEnvironmentVariable("BEAD_SOURCE_COMMIT")!;
if(commit != SourceCommit)throw new InvalidDataException("Source commitment");
var rustCommit=Environment.GetEnvironmentVariable("BEAD_RUST_COMMIT")!;
if(!Regex.IsMatch(rustCommit,"^[a-f0-9]{40}$"))throw new InvalidDataException("Rust commitment");
string output=Path.GetFullPath(args[0]);string dir=Path.GetDirectoryName(output)!;
Directory.CreateDirectory(dir);
var cfg=new AppConfig();CharStore.InitializeMySql(cfg);
var log=new FileLog(Path.Combine(dir,"source-log"));
var store=new CharStore(cfg,log,Path.Combine(dir,"source-world"));
if(store.Counts() != (0,0) || !store.CreateAccount("pet_bead_account","pet_bead-test-only"))
    throw new InvalidDataException("Empty source fixture");
var role=store.CreateCharacter("pet_bead_account","宠物角色",0,0,0)!;
if(role==null)throw new InvalidDataException("Source role");
var sibling=store.CreateCharacter("pet_bead_account","旁源角色",0,1,0)!;
if(sibling==null)throw new InvalidDataException("Source sibling");
var commitState=typeof(CharStore).GetMethod("CommitCharacterState",Private,null,[typeof(CharRow),typeof(string)],null)!;
var handler=typeof(GameServer).GetMethod("HandlePetBeadAsync",Private)!;
var game=new GameServer(cfg,store,log,new AuthPending());
var online=(ConcurrentDictionary<int,GameSession>)typeof(GameServer).GetField("_online",Private)!.GetValue(game)!;
using var db=new MySqlConnection(connection);db.Open();
string Scalar(string sql){using var cmd=new MySqlCommand(sql,db);return Convert.ToString(cmd.ExecuteScalar(),System.Globalization.CultureInfo.InvariantCulture)!;}
object World()=>new{Revision=long.Parse(Scalar("SELECT revision FROM cn100_world WHERE singleton=1")),Globals=JsonSerializer.Deserialize<JsonElement>(Scalar("SELECT globals_json FROM cn100_world WHERE singleton=1"))};
CharRow Physical(int id)=>JsonSerializer.Deserialize<CharRow>(Scalar($"SELECT snapshot_json FROM cn100_characters WHERE character_id={id}"))!;
JsonElement Account()=>JsonSerializer.Deserialize<JsonElement>(Scalar("SELECT snapshot_json FROM cn100_accounts WHERE account_id='pet_bead_account'"));
void Sql(string sql){using var cmd=new MySqlCommand(sql,db);cmd.ExecuteNonQuery();}
System.Text.Encoding.RegisterProvider(System.Text.CodePagesEncodingProvider.Instance);
var openHandler=typeof(GameServer).GetMethod("HandleUseStackableAsync",Private)!;
byte[] Body(int slot,byte list,int target,uint context=0)=>new byte[]{0}.Concat(BitConverter.GetBytes((ushort)slot)).Concat(new[]{list}).Concat(BitConverter.GetBytes((ushort)target)).Concat(BitConverter.GetBytes(context)).ToArray();
byte[] Open(int slot,uint item=10006118,bool compact=false)=>BitConverter.GetBytes((ushort)slot).Concat(compact?Array.Empty<byte>():new byte[]{0}).Concat(BitConverter.GetBytes(777u)).Concat(BitConverter.GetBytes(item)).Concat(compact?Array.Empty<byte>():new byte[4]).ToArray();
var cases=new List<object>();
var forms=(Dictionary<uint,PetProgress.Form>)typeof(PetProgress).GetField("Forms",BindingFlags.Static|BindingFlags.NonPublic)!.GetValue(null)!;
var eggs=forms.Where(p=>p.Value.Egg).Select(p=>p.Key).Order().ToArray();

var openCases=new List<object>();
var rules=PetBeads.Rules.Value;
var categories=rules.Keys.Concat(rules.Values.SelectMany(r=>r.Materials.Select(m=>m.Item))).Distinct().Order().Select(item=>new{Item=item,Range=CharStore.CategoryRange(item).Start,End=CharStore.CategoryRange(item).End,Direct=DirectBeads.Find(item)!=null}).ToArray();
Console.WriteLine("PET_BEAD_CATEGORIES "+string.Join(",",categories.Where(c=>c.Range!=65||c.End!=120||c.Direct).Select(c=>$"{c.Item}:{c.Range}-{c.End}:direct={c.Direct}")));
async Task Case(string name,byte list=3,int target=26,int slot=65,long item=10006118,int count=2,Action<JsonObject>? edit=null,byte[]? body=null,bool owner=true,bool fault=false,bool retry=false,string phase="Town",bool clean=false,bool opener=false,int failAfter=-1){
    var actual=store.FindCharacter(role.Id)!;
    var state=JsonNode.Parse(actual.StateJson)!.AsObject();
    state["inventory"]=new JsonArray(new JsonArray(slot,item,count));
    state["gold"]=1000;
    state["inventory_expansion_stage"]=0;
    foreach(var key in new[]{"pet_supply_until","unsealed","equipment_lock","inventory_locks","sort_lock","equipment_craft","durability","skill_switch_cn","unknown_test"})state.Remove(key);
    if(!clean)state["unknown_test"]=new JsonObject{{"retained",123}};
    state["pet_inventory"]=JsonSerializer.SerializeToNode(new PetItem[]{
        new(1000,63000,101,"旧名",3,33,77,5,1){ExpHundredths=19},
        new(0,63001,102,"旁宠",3,33,89),
        new(216,25,(uint)count),
    });
    edit?.Invoke(state);
    var seeded=(CharRow?)commitState.Invoke(store,[actual,state.ToJsonString()])??throw new InvalidDataException("Source seed "+name);
    using var stream=new FaultStream(failAfter);
    var s=new GameSession{Authed=true,Account=seeded.AccountId,Selected=seeded,Roster=store.ListCharacters(seeded.AccountId),Phase=phase,Town=38,Area=1,Stream=stream,Perks=SoloPerks.Legacy,GamePort=10019,IsLoopback=true};
    if(owner)online[seeded.Id]=s;
    var request=body??Body(slot,list,target);
    async Task<object> Call(string command,bool fail){
        var before=Physical(role.Id);var beforeSibling=Physical(sibling.Id);var beforeWorld=World();var logical=s.Selected;
        if(fail)Sql("CREATE TRIGGER pet_bead_fault BEFORE UPDATE ON cn100_world FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='pet rename save fault'");
        stream.SetLength(0);stream.Position=0;long now=DateTimeOffset.UtcNow.ToUnixTimeMilliseconds();
        string? transportError=null;
        try{await(Task)(opener?openHandler:handler).Invoke(game,[stream,s,request])!;}
        catch(IOException error)when(failAfter>=0){transportError=error.GetType().Name;}
        finally{if(fail)Sql("DROP TRIGGER pet_bead_fault");}
        long after=DateTimeOffset.UtcNow.ToUnixTimeMilliseconds();
        if(failAfter>=0 && (transportError==null || !s.TransportFailed || stream.CanWrite))throw new InvalidDataException("Source pet bead send fault not exercised "+name);
        using var copy=new MemoryStream(stream.ToArray(),writable:false);var frames=new List<byte[]>();
        while(copy.Position<copy.Length)frames.Add(await Wire.ReadServerFrameAsync(copy,CancellationToken.None));
        return new{Name=name+"-"+command,CurrentOwner=owner,Fault=fail,SendFailureAfter=failAfter,TransportError=transportError,TransportFailed=s.TransportFailed,WriteAttempts=stream.Attempts,Request=request,Phase=phase,Before=before,SelectedBefore=logical,BeforeSibling=beforeSibling,BeforeWorld=beforeWorld,After=Physical(role.Id),AfterSibling=Physical(sibling.Id),AfterWorld=World(),SelectedAfter=s.Selected,Frames=frames,NowMs=now,AfterMs=after,Account=Account()};
    }
    var sink=opener?openCases:cases;
    sink.Add(await Call("first",fault));
    if(retry)sink.Add(await Call("retry",false));
    online.TryRemove(seeded.Id,out _);
}
await Case("worn",retry:true);
await Case("bag",list:7,target:0,retry:true);
await Case("last",count:1,edit:s=>s["durability"]=new JsonObject{{"65",3},{"66",4}});
await Case("quickbar",slot:3);
await Case("expanded",slot:120,edit:s=>s["inventory_expansion_stage"]=3);
await Case("locked-expansion",slot:120);
await Case("bad-bag",slot:121);
await Case("locked",edit:s=>s["sort_lock"]=new JsonObject{{"65",false}});
await Case("wrong-item",item:25);
await Case("missing-pet",edit:s=>((JsonArray)s["pet_inventory"]!).RemoveAt(0));
await Case("equipped-egg",edit:s=>s["pet_inventory"]![0]!["Item"]=63006);
await Case("same-card",edit:s=>s["pet_inventory"]![0]!["EnchantCard"]=10006119);
await Case("wrong-list",list:2);
await Case("wrong-target",target:27);
await Case("skin-target",list:3,target:33);
await Case("context",body:Body(65,3,26,1));
await Case("truncated",body:Body(65,3,26)[..^1]);
await Case("duplicate-row",edit:s=>s["inventory"]=new JsonArray(new JsonArray(65,10006118,1),new JsonArray(65,10006118,1)));
await Case("unauthorized",owner:false);
await Case("dungeon",phase:"Dungeon");
await Case("save-fault",fault:true,retry:true);
void Cost(JsonObject s,int first=80,int second=120,bool lockSecond=false){s["pet_inventory"]![0]!["Item"]=100990481;s["inventory"]=new JsonArray(new JsonArray(65,10315583,2),new JsonArray(66,10315557,first),new JsonArray(67,10315557,second));if(lockSecond)s["sort_lock"]=new JsonObject{{"67",false}};}
await Case("cost-split",item:10315583,edit:s=>Cost(s));
await Case("cost-short",item:10315583,edit:s=>Cost(s,80,119));
await Case("cost-lock",item:10315583,edit:s=>Cost(s,80,120,true));
await Case("target-restricted",item:10315583,edit:s=>{Cost(s);s["pet_inventory"]![0]!["Item"]=63000;});
await Case("journey-bead-not-pet",item:490015891);
await Case("tcp-clean",clean:true);
await Case("open-basic",body:Open(65),opener:true,retry:true);
await Case("open-compact",body:Open(65,compact:true),opener:true);
await Case("open-code-zero",body:Open(65,0),opener:true);
await Case("open-compact-lock",body:Open(65,compact:true),opener:true,edit:s=>s["sort_lock"]=new JsonObject{{"65",false}});
await Case("open-unowned",body:Open(65),opener:true,owner:false);
await Case("open-mismatch",body:Open(65,25),opener:true);
await Case("open-unknown",body:Open(65),opener:true,item:25);
foreach(var entry in rules.Where(x=>x.Value.Materials.Length>0&&x.Key!=10315583)){
    var key=entry.Key;var rule=entry.Value;var material=rule.Materials.Single();
    void Seed(JsonObject s,int quantity,uint? target=null){s["pet_inventory"]![0]!["Item"]=target??(uint)rule.Targets[0];s["inventory"]=new JsonArray(new JsonArray(65,key,2),new JsonArray(66,material.Item,quantity));}
    await Case($"cost-{key}-exact",item:key,edit:s=>Seed(s,material.Count));
    await Case($"cost-{key}-short",item:key,edit:s=>Seed(s,material.Count-1));
    await Case($"cost-{key}-wrong-target",item:key,edit:s=>Seed(s,material.Count,63000));
}
for(int index=0;index<7;index++)await Case("transport-"+index,failAfter:index);
File.WriteAllBytes(output,JsonSerializer.SerializeToUtf8Bytes(new{SourceCommit,RustCommit=rustCommit,Cases=cases,OpenCases=openCases,Eggs=eggs,Rules=rules,Categories=categories}));
Console.WriteLine($"CSHARP_PET_BEAD_SOURCE_PASS cases={cases.Count} eggs={eggs.Length} rules={rules.Count} open={openCases.Count}");

sealed class FaultStream(int failAfter):MemoryStream {
    public int Attempts;
    public override ValueTask WriteAsync(ReadOnlyMemory<byte> buffer,CancellationToken token=default){
        int index=Attempts++;
        if(index==failAfter)throw new IOException("Source pet bead send fault");
        return base.WriteAsync(buffer,token);
    }
}
