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
    throw new InvalidOperationException("Dedicated unseal source schema required");
string commit = Environment.GetEnvironmentVariable("ECONOMY_SOURCE_COMMIT")!;
if(commit != SourceCommit)throw new InvalidDataException("Source commitment");
var rustCommit=Environment.GetEnvironmentVariable("ECONOMY_RUST_COMMIT")!;
if(!Regex.IsMatch(rustCommit,"^[a-f0-9]{40}$"))throw new InvalidDataException("Rust commitment");
string output=Path.GetFullPath(args[0]);string dir=Path.GetDirectoryName(output)!;
Directory.CreateDirectory(dir);
var cfg=new AppConfig();CharStore.InitializeMySql(cfg);
var log=new FileLog(Path.Combine(dir,"source-log"));
var store=new CharStore(cfg,log,Path.Combine(dir,"source-world"));
if(store.Counts() != (0,0) || !store.CreateAccount("unseal_account","unseal-test-only"))
    throw new InvalidDataException("Empty source fixture");
var role=store.CreateCharacter("unseal_account","封印角色",0,0,0)!;
if(role==null)throw new InvalidDataException("Source role");
var sibling=store.CreateCharacter("unseal_account","旁源角色",0,1,0)!;
if(sibling==null)throw new InvalidDataException("Source sibling");
var commitState=typeof(CharStore).GetMethod("CommitCharacterState",Private,null,[typeof(CharRow),typeof(string)],null)!;
var handler=typeof(GameServer).GetMethod("HandleUnsealAsync",Private)!;
var game=new GameServer(cfg,store,log,new AuthPending());
var online=(ConcurrentDictionary<int,GameSession>)typeof(GameServer).GetField("_online",Private)!.GetValue(game)!;
using var db=new MySqlConnection(connection);db.Open();
string Scalar(string sql){using var cmd=new MySqlCommand(sql,db);return Convert.ToString(cmd.ExecuteScalar(),System.Globalization.CultureInfo.InvariantCulture)!;}
object World()=>new{Revision=long.Parse(Scalar("SELECT revision FROM cn100_world WHERE singleton=1")),Globals=JsonSerializer.Deserialize<JsonElement>(Scalar("SELECT globals_json FROM cn100_world WHERE singleton=1"))};
CharRow Physical(int id)=>JsonSerializer.Deserialize<CharRow>(Scalar($"SELECT snapshot_json FROM cn100_characters WHERE character_id={id}"))!;
JsonElement Account()=>JsonSerializer.Deserialize<JsonElement>(Scalar("SELECT snapshot_json FROM cn100_accounts WHERE account_id='unseal_account'"));
void Sql(string sql){using var cmd=new MySqlCommand(sql,db);cmd.ExecuteNonQuery();}
byte[] Body(int slot,ushort tool=ushort.MaxValue)=>BitConverter.GetBytes((ushort)slot).Concat(BitConverter.GetBytes(tool)).ToArray();
var cases=new List<object>();

async Task Case(string name,int slot,int item,int gold,Action<JsonObject>? change=null,byte[]? body=null,bool owner=true,bool fault=false,bool stale=false,bool retry=false,int failAfter=-1,string phase="Town",string rawCase="",bool replaced=false,bool staleFixed=false){
    var actual=store.FindCharacter(role.Id)!;
    var state=JsonNode.Parse(actual.StateJson)!.AsObject();
    state["inventory"]=new JsonArray(new JsonArray(slot,item,1));
    state["gold"]=gold;
    state["inventory_expansion_stage"]=0;
    foreach(var key in new[]{"unsealed","equipment_lock","inventory_locks","sort_lock","equipment_craft","durability","skill_switch_cn"})state.Remove(key);
    state["unknown_test"]=new JsonObject{{"retained",123}};
    change?.Invoke(state);
    // Source SaveFile rejects a malformed fixed-material metadata container
    // before the command runs. Preserve the physical valid source row, and
    // put the damaged legacy shape only in Selected for this guard witness.
    // This exercises LockedForCraft itself, not an impossible seeded write.
    string selectedState=state.ToJsonString();
    if(name=="malformed-lock")state.Remove("inventory_locks");
    var seeded=(CharRow?)commitState.Invoke(store,[actual,state.ToJsonString()])??throw new InvalidDataException("Source seed "+name);
    var selected=name=="malformed-lock"?seeded with{StateJson=selectedState}:seeded;
    if(rawCase!=""){
        var file=typeof(CharStore).GetField("_file",Private)!.GetValue(store)!;
        var roles=((IEnumerable<CharRow>)file.GetType().GetProperty("Characters")!.GetValue(file)!).ToList();
        int index=roles.FindIndex(r=>r.Id==seeded.Id);
        string raw=rawCase.Contains("escaped")?seeded.StateJson.Replace("\"gold\"","\"\\u0067old\"",StringComparison.Ordinal):" \n"+seeded.StateJson;
        var changed=rawCase=="header-only"?seeded with{Level=2}:seeded with{StateJson=raw};
        typeof(CharStore).GetMethod("SaveRosterRow",Private)!.Invoke(store,[index,changed]);
        var current=store.FindCharacter(seeded.Id)!;
        if(current.StateJson!=changed.StateJson||current.Level!=changed.Level)throw new InvalidDataException("Source raw-only seed not retained "+rawCase);
        if(rawCase.Contains("success")||rawCase.Contains("invalid"))selected=current;
    }
    if(stale){
        var other=JsonNode.Parse(seeded.StateJson)!.AsObject();other["unknown_test"]!["retained"]=456;
        if(commitState.Invoke(store,[seeded,other.ToJsonString()])==null)throw new InvalidDataException("Source stale seed");
    }
    if(staleFixed) {
        var beforeRevision=selected.FixedMaterialRevision;
        foreach(long count in new[]{4L,3L}) {
            var peer=store.FindCharacter(sibling.Id)!;
            var peerRoot=JsonNode.Parse(peer.StateJson)!.AsObject();
            var bag=(JsonArray)peerRoot["inventory"]!;
            var cube=bag.Select(x=>x!.AsArray()).Single(x=>x[0]!.GetValue<int>()==363);
            cube[2]=count;
            if(commitState.Invoke(store,[peer,peerRoot.ToJsonString()])==null)throw new InvalidDataException("Source fixed balance credit/debit rejected");
        }
        var current=store.FindCharacter(seeded.Id)!;
        if(current.StateJson!=selected.StateJson||current.FixedMaterialRevision==beforeRevision)throw new InvalidDataException("Source same-count stale authority was not established");
    }
    using var stream=new FaultStream(failAfter);
    var s=new GameSession{Authed=true,Account=seeded.AccountId,Selected=selected,Roster=store.ListCharacters(seeded.AccountId),Phase=phase,Stream=stream,Perks=SoloPerks.Legacy,GamePort=10019};
    if(owner)online[seeded.Id]=s;
    if(replaced)online[seeded.Id]=new GameSession{Authed=true,Account=seeded.AccountId,Selected=selected,Phase="Town",Stream=new MemoryStream(),Perks=SoloPerks.Legacy,GamePort=10019};
    var request=body??Body(slot);
    async Task<object> Call(string command,bool fail){
        var before=Physical(role.Id);var beforeSibling=Physical(sibling.Id);var beforeWorld=World();var logical=s.Selected;
        if(fail)Sql("CREATE TRIGGER unseal_fault BEFORE UPDATE ON cn100_characters FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='unseal save fault'");
        stream.SetLength(0);stream.Position=0;
        string? transportError=null;
        try{await(Task)handler.Invoke(game,[stream,s,request])!;}
        catch(IOException error)when(failAfter>=0){transportError=error.GetType().Name;}
        finally{if(fail)Sql("DROP TRIGGER unseal_fault");}
        if(failAfter>=0 && (transportError==null || !s.TransportFailed || stream.CanWrite))throw new InvalidDataException("Original transport fault not observed "+name);
        using var copy=new MemoryStream(stream.ToArray(),writable:false);var frames=new List<byte[]>();
        while(copy.Position<copy.Length)frames.Add(await Wire.ReadServerFrameAsync(copy,CancellationToken.None));
        return new{Name=name+"-"+command,CurrentOwner=owner&&!replaced,SelectedFixedRevision=logical!.FixedMaterialRevision,Phase=phase,RawCase=rawCase,Replaced=replaced,Fault=fail,SendFailureAfter=failAfter,TransportError=transportError,TransportFailed=s.TransportFailed,WriteAttempts=stream.Attempts,Request=request,Before=before,SelectedBefore=logical,BeforeSibling=beforeSibling,BeforeWorld=beforeWorld,After=Physical(role.Id),AfterSibling=Physical(sibling.Id),AfterWorld=World(),SelectedAfter=s.Selected,Frames=frames,Now=DateTimeOffset.UtcNow.ToUnixTimeSeconds(),Item=item,Slot=slot,Account=Account()};
    }
    cases.Add(await Call("first",fault));
    if(retry)cases.Add(await Call("retry",false));
    online.TryRemove(seeded.Id,out _);
}

await Case("rare-low",9,20195,150,retry:true);
await Case("rare-armor",9,2260102,1000,s=>s["durability"]=new JsonObject{{"9",5}});
await Case("unique",40,102030243,1000);
await Case("group1000",9,2201102,500);
await Case("group1001",9,2200102,500);
await Case("expired-growth",9,102030243,500,s=>s["equipment_craft"]=new JsonObject{{"9",new JsonObject{{"Item",102030243},{"GrowthUntil",1}}}});
await Case("expanded",64,440345,1000,s=>s["inventory_expansion_stage"]=3);
await Case("one-below-fee",9,20195,149);
await Case("locked",9,20195,500,s=>s["equipment_lock"]=new JsonObject{{"9",false}});
await Case("sort-locked",9,20195,500,s=>s["sort_lock"]=new JsonObject{{"9",null}});
await Case("malformed-lock",9,20195,500,s=>s["inventory_locks"]=true);
await Case("old-malformed-seal",9,20195,500,s=>s["unsealed"]=new JsonObject{{"9",false}});
await Case("old-valid-seal",9,20195,500,s=>s["unsealed"]=new JsonObject{{"9",new JsonObject{{"count",1},{"ids",new JsonArray(96)},{"w1",new JsonArray(5)},{"w2",new JsonArray(5)}}}});
await Case("duplicate",9,20195,500,s=>s["inventory"]=new JsonArray(new JsonArray(9,20195,1),new JsonArray(9,20195,1)));
await Case("stack",9,20195,500,s=>s["inventory"]=new JsonArray(new JsonArray(9,20195,2)));
await Case("unknown",9,999999,500);
await Case("quick-slot",3,20195,500);
await Case("locked-expansion",41,20195,500);
await Case("short-body",9,20195,500,body:[9,0,255]);
await Case("tool-body",9,20195,500,body:Body(9,65));
await Case("unowned",9,20195,500,owner:false);
await Case("save-fail-then-retry",9,20195,500,fault:true,retry:true);
await Case("stale-selected",9,20195,500,stale:true);
// Native dev C4 still rejects unknown state keys (M1). Keep all 25 raw
// preservation cases unchanged; independently seed an ordinary admissible
// role for the real native-host C393 TCP entry, with no synthetic extension.
await Case("tcp-clean",9,20195,300,s=>{s.Remove("unknown_test");((JsonArray)s["inventory"]!).Add(new JsonArray(10,20195,1));});
await Case("actual-dungeon-phase",9,20195,500,phase:"Dungeon");
await Case("long-body",9,20195,500,body:[9,0,255,255,0]);
await Case("retired-peer",9,20195,500,replaced:true);
await Case("raw-space-stale",9,20195,500,rawCase:"space-stale");
await Case("raw-escaped-stale",9,20195,500,rawCase:"escaped-stale");
await Case("raw-escaped-success",9,20195,500,rawCase:"escaped-success");
await Case("raw-space-invalid",9,20195,500,rawCase:"space-invalid",body:[9,0,255]);
await Case("header-only-stale",9,20195,500,rawCase:"header-only");
await Case("neighbor-seals",9,20195,500,s=>s["unsealed"]=new JsonObject{{"20",new JsonObject{{"count",1},{"ids",new JsonArray(96)},{"w1",new JsonArray(5)},{"w2",new JsonArray(5)}}},{"30",new JsonObject{{"count",1},{"ids",new JsonArray(96)},{"w1",new JsonArray(5)},{"w2",new JsonArray(5)}}}});
await Case("transport-first",9,20195,500,failAfter:0);
await Case("transport-second",9,20195,500,failAfter:1);
await Case("shared-fixed-positive",9,20195,300,s=>{s.Remove("unknown_test");var bag=(JsonArray)s["inventory"]!;bag.Add(new JsonArray(10,20195,1));bag.Add(new JsonArray(363,3033,3));});
await Case("shared-fixed-stale-same-count",9,20195,500,s=>((JsonArray)s["inventory"]!).Add(new JsonArray(363,3033,3)),staleFixed:true);
var rolls=new List<object>();
foreach(int item in new[]{20195,2201102,2200102,2260102,440345,102030243}){
    for(int variant=0;variant<3;variant++){
        var random=new TraceRandom(variant);
        var (count,ids,w1,w2)=SealCatalog.Roll(item,random);
        rolls.Add(new{Item=item,Variant=variant,Draws=random.Draws,Seal=new{count,ids=ids.Select(v=>(int)v).ToArray(),w1=w1.Select(v=>(int)v).ToArray(),w2=w2.Select(v=>(int)v).ToArray()}});
    }
}
File.WriteAllBytes(output,JsonSerializer.SerializeToUtf8Bytes(new{SourceCommit,RustCommit=rustCommit,Cases=cases,Rolls=rolls}));
Console.WriteLine($"CSHARP_UNSEAL_SOURCE_PASS cases={cases.Count} rolls={rolls.Count}");
sealed class TraceRandom(int variant):Random {
    public readonly List<object> Draws=new();
    public override int Next(int maxValue){
        int value=variant switch{0=>0,1=>maxValue-1,_=>maxValue/2};
        Draws.Add(new{Max=maxValue,Value=value});return value;
    }
}

sealed class FaultStream(int failAfter):MemoryStream {
    public int Attempts;
    public override ValueTask WriteAsync(ReadOnlyMemory<byte> buffer,CancellationToken token=default){
        int index=Attempts++;
        if(index==failAfter)throw new IOException("Source unseal transport fault");
        return base.WriteAsync(buffer,token);
    }
}
