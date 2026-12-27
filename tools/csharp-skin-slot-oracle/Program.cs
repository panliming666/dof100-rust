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
    throw new InvalidOperationException("Dedicated skin_slot source schema required");
string commit = Environment.GetEnvironmentVariable("SKIN_SOURCE_COMMIT")!;
if(commit != SourceCommit)throw new InvalidDataException("Source commitment");
var rustCommit=Environment.GetEnvironmentVariable("SKIN_RUST_COMMIT")!;
if(!Regex.IsMatch(rustCommit,"^[a-f0-9]{40}$"))throw new InvalidDataException("Rust commitment");
string output=Path.GetFullPath(args[0]);string dir=Path.GetDirectoryName(output)!;
Directory.CreateDirectory(dir);
var cfg=new AppConfig();CharStore.InitializeMySql(cfg);
var log=new FileLog(Path.Combine(dir,"source-log"));
var store=new CharStore(cfg,log,Path.Combine(dir,"source-world"));
if(store.Counts() != (0,0) || !store.CreateAccount("skin_slot_account","skin_slot-test-only"))
    throw new InvalidDataException("Empty source fixture");
var role=store.CreateCharacter("skin_slot_account","幻化角色",0,0,0)!;
if(role==null)throw new InvalidDataException("Source role");
var sibling=store.CreateCharacter("skin_slot_account","旁源角色",0,1,0)!;
if(sibling==null)throw new InvalidDataException("Source sibling");
var commitState=typeof(CharStore).GetMethod("CommitCharacterState",Private,null,[typeof(CharRow),typeof(string)],null)!;
var handler=typeof(GameServer).GetMethod("HandlePetSkinUnlockAsync",Private)!;
var game=new GameServer(cfg,store,log,new AuthPending());
var online=(ConcurrentDictionary<int,GameSession>)typeof(GameServer).GetField("_online",Private)!.GetValue(game)!;
using var db=new MySqlConnection(connection);db.Open();
string Scalar(string sql){using var cmd=new MySqlCommand(sql,db);return Convert.ToString(cmd.ExecuteScalar(),System.Globalization.CultureInfo.InvariantCulture)!;}
object World()=>new{Revision=long.Parse(Scalar("SELECT revision FROM cn100_world WHERE singleton=1")),Globals=JsonSerializer.Deserialize<JsonElement>(Scalar("SELECT globals_json FROM cn100_world WHERE singleton=1"))};
CharRow Physical(int id)=>JsonSerializer.Deserialize<CharRow>(Scalar($"SELECT snapshot_json FROM cn100_characters WHERE character_id={id}"))!;
JsonElement Account()=>JsonSerializer.Deserialize<JsonElement>(Scalar("SELECT snapshot_json FROM cn100_accounts WHERE account_id='skin_slot_account'"));
void Sql(string sql){using var cmd=new MySqlCommand(sql,db);cmd.ExecuteNonQuery();}
byte[] Direct(int slot,ushort target)=>BitConverter.GetBytes((ushort)slot).Concat(BitConverter.GetBytes(target)).ToArray();
byte[] Action(int slot){var body=new byte[19];BitConverter.GetBytes((ushort)slot).CopyTo(body,0);BitConverter.GetBytes(230u).CopyTo(body,7);return body;}
var cases=new List<object>();
var activity=store.ActivitySwitches;
var ranges=new[]{490700411,490703887,490020769,490022060}.Select(item=>new{Item=item,Range=CharStore.CategoryRange(item).Start}).ToArray();
async Task Case(string name,int item,int slot,ushort target=33,int count=1,Action<JsonObject>? change=null,byte[]? body=null,bool action=false,bool owner=true,bool fault=false,bool retry=false,bool event601=false,bool event2557=false,bool master=true,string phase="Town",bool special=false,int failAfter=-1,string rawCase="",bool replaced=false,bool staleFixed=false){
    var old=activity.Read();activity.Update(old.Revision,master,[new(601,"像素勇士大创造",event601),new(2557,"飞空艇传说",event2557)]);
    var actual=store.FindCharacter(role.Id)!;
    var state=JsonNode.Parse(actual.StateJson)!.AsObject();
    state["inventory"]=new JsonArray(new JsonArray(slot,item,count));
    state["gold"]=1000;
    state["ex_equip_slot_stat"]=19;
    state["inventory_expansion_stage"]=0;
    foreach(var key in new[]{"unsealed","equipment_lock","inventory_locks","sort_lock","equipment_craft","durability","skill_switch_cn"})state.Remove(key);
    state["unknown_test"]=new JsonObject{{"retained",123}};
    change?.Invoke(state);
    var seeded=(CharRow?)commitState.Invoke(store,[actual,state.ToJsonString()])??throw new InvalidDataException("Source seed "+name);
    var selected=seeded;
    if(rawCase!=""){
        var file=typeof(CharStore).GetField("_file",Private)!.GetValue(store)!;
        var roles=((IEnumerable<CharRow>)file.GetType().GetProperty("Characters")!.GetValue(file)!).ToList();
        int index=roles.FindIndex(r=>r.Id==seeded.Id);
        string raw=rawCase.Contains("escaped")?seeded.StateJson.Replace("\"gold\"","\"\\u0067old\"",StringComparison.Ordinal):" \n"+seeded.StateJson;
        var changed=rawCase=="header-only"?seeded with{Level=2}:seeded with{StateJson=raw};
        typeof(CharStore).GetMethod("SaveRosterRow",Private)!.Invoke(store,[index,changed]);
        var current=store.FindCharacter(seeded.Id)!;
        if(current.StateJson!=changed.StateJson||current.Level!=changed.Level)throw new InvalidDataException("Source raw-only seed not retained "+rawCase);
        if(rawCase.Contains("success"))selected=current;
    }
    if(staleFixed) {
        var beforeRevision=selected.FixedMaterialRevision;
        foreach(long fixedCount in new[]{4L,3L}) {
            var peer=store.FindCharacter(sibling.Id)!;
            var peerRoot=JsonNode.Parse(peer.StateJson)!.AsObject();
            var bag=(JsonArray)peerRoot["inventory"]!;
            var cube=bag.Select(x=>x!.AsArray()).Single(x=>x[0]!.GetValue<int>()==363);
            cube[2]=fixedCount;
            if(commitState.Invoke(store,[peer,peerRoot.ToJsonString()])==null)throw new InvalidDataException("Source fixed balance credit/debit rejected");
        }
        var current=store.FindCharacter(seeded.Id)!;
        if(current.StateJson!=selected.StateJson||current.FixedMaterialRevision==beforeRevision)throw new InvalidDataException("Source same-count stale authority was not established");
    }
    using var stream=new FaultStream(failAfter);
    var s=new GameSession{Authed=true,Account=seeded.AccountId,Selected=selected,Roster=store.ListCharacters(seeded.AccountId),Phase=phase,Town=38,Area=1,Stream=stream,Perks=SoloPerks.Legacy,GamePort=10019,IsLoopback=true};
    if(special)s.SpecialRunKind=1;
    if(owner)online[seeded.Id]=s;
    if(replaced)online[seeded.Id]=new GameSession{Authed=true,Account=seeded.AccountId,Selected=selected,Phase="Town",Stream=new MemoryStream(),Perks=SoloPerks.Legacy,GamePort=10019};
    var request=body??(action?Action(slot):Direct(slot,target));
    async Task<object> Call(string command,bool fail){
        var before=Physical(role.Id);var beforeSibling=Physical(sibling.Id);var beforeWorld=World();var logical=s.Selected;
        if(fail)Sql("CREATE TRIGGER skin_fault BEFORE UPDATE ON cn100_world FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='skin slot save fault'");
        stream.SetLength(0);stream.Position=0;
        string? transportError=null;
        try{await(Task)handler.Invoke(game,[stream,s,request,action])!;}
        catch(IOException error)when(failAfter>=0){transportError=error.GetType().Name;}
        finally{if(fail)Sql("DROP TRIGGER skin_fault");}
        if(failAfter>=0 && (transportError==null || !s.TransportFailed || stream.CanWrite))throw new InvalidDataException("Source cosmetic transport failure not reached "+name);
        using var copy=new MemoryStream(stream.ToArray(),writable:false);var frames=new List<byte[]>();
        while(copy.Position<copy.Length)frames.Add(await Wire.ReadServerFrameAsync(copy,CancellationToken.None));
        return new{Name=name+"-"+command,CurrentOwner=owner&&!replaced,SelectedFixedRevision=logical!.FixedMaterialRevision,RawCase=rawCase,Replaced=replaced,Fault=fail,SendFailureAfter=failAfter,TransportError=transportError,TransportFailed=s.TransportFailed,WriteAttempts=stream.Attempts,Request=request,Opcode=action?507:857,Phase=phase,OrdinaryChannel=!special,VisibleEvents=activity.VisibleEventIds().Where(i=>i is 601 or 2557).ToArray(),Activity=activity.Read(),Before=before,SelectedBefore=logical,BeforeSibling=beforeSibling,BeforeWorld=beforeWorld,After=Physical(role.Id),AfterSibling=Physical(sibling.Id),AfterWorld=World(),SelectedAfter=s.Selected,Frames=frames,Now=DateTimeOffset.UtcNow.ToUnixTimeSeconds(),Item=item,Slot=slot,Account=Account()};
    }
    cases.Add(await Call("first",fault));
    if(retry)cases.Add(await Call("retry",false));
    online.TryRemove(seeded.Id,out _);
}

await Case("paid-pet",490703887,65,count:2,retry:true);
await Case("aura",490700411,121,target:11,count:2,retry:true);
await Case("pixel-open",490020769,65,event601:true);
await Case("airship-open",490022060,65,event2557:true);
await Case("pixel-closed",490020769,65);
await Case("airship-master-off",490022060,65,event2557:true,master:false);
await Case("event-special-run",490020769,65,event601:true,special:true);
await Case("wrong-bag",490703887,121);
await Case("wrong-target",490703887,65,target:11);
await Case("duplicate",490703887,65,change:s=>s["inventory"]=new JsonArray(new JsonArray(65,490703887,1),new JsonArray(65,490703887,1)));
await Case("locked",490703887,65,change:s=>s["sort_lock"]=new JsonObject{{"65",false}});
await Case("short-direct",490703887,65,body:[65,0,33]);
await Case("bad-target",490703887,65,target:99);
await Case("short-slot",490703887,65,body:[65]);
await Case("action",490703887,65,count:2,action:true,retry:true);
await Case("short-action",490703887,65,action:true,body:Action(65)[..^1]);
var wrongAction=Action(65);wrongAction[3]=1;
await Case("bad-action-metadata",490703887,65,action:true,body:wrongAction);
await Case("unowned",490703887,65,owner:false);
await Case("dungeon",490703887,65,phase:"Dungeon");
await Case("sql-fault",490703887,65,count:2,fault:true,retry:true);
await Case("last-copy-cleared-attributes",490703887,65,change:s=>s["durability"]=new JsonObject{{"65",7},{"66",8}});
await Case("quickbar",490703887,3);
await Case("expanded",490703887,120,change:s=>s["inventory_expansion_stage"]=3);
await Case("locked-expansion",490703887,120);
// Keep the unknown data preservation on the other source SQL cases, while
// exercising native dev C4 on a separate normal source row (M1 admission).
void CleanTcp(JsonObject s){s.Remove("unknown_test");((JsonArray)s["inventory"]!).Add(new JsonArray(121,490700411,1));}
await Case("tcp-clean",490703887,65,count:2,change:CleanTcp);
for(int index=0;index<7;index++)await Case("transport-"+index,490703887,65,count:2,action:index%2==0,failAfter:index);
await Case("raw-space-stale",490703887,65,rawCase:"space-stale");
await Case("raw-escaped-stale",490703887,65,rawCase:"escaped-stale");
await Case("raw-escaped-success",490703887,65,rawCase:"escaped-success");
await Case("header-only-stale",490703887,65,rawCase:"header-only");
await Case("retired-peer",490703887,65,replaced:true);
await Case("ordered-last-attributes",490703887,65,change:s=>s["durability"]=new JsonObject{{"65",3},{"67",7},{"66",4},{"68",8}});
await Case("long-direct",490703887,65,body:[65,0,33,0,0]);
await Case("pixel-tcp",490020769,65,count:2,change:CleanTcp,event601:true);
await Case("airship-tcp",490022060,65,count:2,change:CleanTcp,event2557:true);
await Case("shared-fixed-positive-tcp",490703887,65,count:2,change:s=>{CleanTcp(s);((JsonArray)s["inventory"]!).Add(new JsonArray(363,3033,3));});
await Case("shared-fixed-stale-same-count",490703887,65,change:s=>((JsonArray)s["inventory"]!).Add(new JsonArray(363,3033,3)),staleFixed:true);
File.WriteAllBytes(output,JsonSerializer.SerializeToUtf8Bytes(new{SourceCommit,RustCommit=rustCommit,Cases=cases,Ranges=ranges}));
Console.WriteLine($"CSHARP_SKIN_SLOT_SOURCE_PASS cases={cases.Count}");

sealed class FaultStream(int failAfter):MemoryStream {
    public int Attempts;
    public override ValueTask WriteAsync(ReadOnlyMemory<byte> buffer,CancellationToken token=default){
        int index=Attempts++;
        if(index==failAfter)throw new IOException("Source skin slot transport fault");
        return base.WriteAsync(buffer,token);
    }
}
