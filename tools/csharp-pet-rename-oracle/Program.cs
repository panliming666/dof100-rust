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
    throw new InvalidOperationException("Dedicated pet_rename source schema required");
string commit = Environment.GetEnvironmentVariable("PET_SOURCE_COMMIT")!;
if(commit != SourceCommit)throw new InvalidDataException("Source commitment");
var rustCommit=Environment.GetEnvironmentVariable("PET_RUST_COMMIT")!;
if(!Regex.IsMatch(rustCommit,"^[a-f0-9]{40}$"))throw new InvalidDataException("Rust commitment");
string output=Path.GetFullPath(args[0]);string dir=Path.GetDirectoryName(output)!;
Directory.CreateDirectory(dir);
var cfg=new AppConfig();CharStore.InitializeMySql(cfg);
var log=new FileLog(Path.Combine(dir,"source-log"));
var store=new CharStore(cfg,log,Path.Combine(dir,"source-world"));
if(store.Counts() != (0,0) || !store.CreateAccount("pet_rename_account","pet_rename-test-only"))
    throw new InvalidDataException("Empty source fixture");
var role=store.CreateCharacter("pet_rename_account","宠物角色",0,0,0)!;
if(role==null)throw new InvalidDataException("Source role");
var sibling=store.CreateCharacter("pet_rename_account","旁源角色",0,1,0)!;
if(sibling==null)throw new InvalidDataException("Source sibling");
var commitState=typeof(CharStore).GetMethod("CommitCharacterState",Private,null,[typeof(CharRow),typeof(string)],null)!;
var handler=typeof(GameServer).GetMethod("RenamePetAsync",Private)!;
var game=new GameServer(cfg,store,log,new AuthPending());
var online=(ConcurrentDictionary<int,GameSession>)typeof(GameServer).GetField("_online",Private)!.GetValue(game)!;
using var db=new MySqlConnection(connection);db.Open();
string Scalar(string sql){using var cmd=new MySqlCommand(sql,db);return Convert.ToString(cmd.ExecuteScalar(),System.Globalization.CultureInfo.InvariantCulture)!;}
object World()=>new{Revision=long.Parse(Scalar("SELECT revision FROM cn100_world WHERE singleton=1")),Globals=JsonSerializer.Deserialize<JsonElement>(Scalar("SELECT globals_json FROM cn100_world WHERE singleton=1"))};
CharRow Physical(int id)=>JsonSerializer.Deserialize<CharRow>(Scalar($"SELECT snapshot_json FROM cn100_characters WHERE character_id={id}"))!;
JsonElement Account()=>JsonSerializer.Deserialize<JsonElement>(Scalar("SELECT snapshot_json FROM cn100_accounts WHERE account_id='pet_rename_account'"));
void Sql(string sql){using var cmd=new MySqlCommand(sql,db);cmd.ExecuteNonQuery();}
System.Text.Encoding.RegisterProvider(System.Text.CodePagesEncodingProvider.Instance);
var encoding=System.Text.Encoding.GetEncoding(54936);
byte[] Body(int slot,byte list,byte[] text)=>BitConverter.GetBytes((ushort)slot).Concat(new[]{list}).Concat(BitConverter.GetBytes(text.Length)).Concat(text).ToArray();
byte[] Name(int slot,byte list,string text)=>Body(slot,list,encoding.GetBytes(text));
var cases=new List<object>();
var openCases=new List<object>();
var openHandler=typeof(GameServer).GetMethod("HandleUseStackableAsync",Private)!;
byte[] Open(int slot,byte list,uint code=25,bool compact=false)=>BitConverter.GetBytes((ushort)slot).Concat(compact?Array.Empty<byte>():new[]{list}).Concat(BitConverter.GetBytes(777u)).Concat(BitConverter.GetBytes(code)).Concat(compact?Array.Empty<byte>():new byte[4]).ToArray();
var forms=(Dictionary<uint,PetProgress.Form>)typeof(PetProgress).GetField("Forms",BindingFlags.Static|BindingFlags.NonPublic)!.GetValue(null)!;
var eggs=forms.Where(p=>p.Value.Egg).Select(p=>p.Key).Order().ToArray();

async Task Case(string name,byte list,int slot,string requested,int count=2,Action<JsonObject>? edit=null,byte[]? body=null,bool owner=true,bool fault=false,bool retry=false,string phase="Town",bool clean=false,bool opener=false,int failAfter=-1,string rawCase="",bool replaced=false,bool staleFixed=false){
    var actual=store.FindCharacter(role.Id)!;
    var state=JsonNode.Parse(actual.StateJson)!.AsObject();
    state["inventory"]=list==0?new JsonArray(new JsonArray(slot,25,count)):new JsonArray(new JsonArray(65,25,count));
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
    if(owner)online[seeded.Id]=s;
    if(replaced)online[seeded.Id]=new GameSession{Authed=true,Account=seeded.AccountId,Selected=selected,Phase="Town",Stream=new MemoryStream(),Perks=SoloPerks.Legacy,GamePort=10019};
    var request=body??Name(slot,list,requested);
    async Task<object> Call(string command,bool fail){
        var before=Physical(role.Id);var beforeSibling=Physical(sibling.Id);var beforeWorld=World();var logical=s.Selected;
        if(fail)Sql("CREATE TRIGGER pet_rename_fault BEFORE UPDATE ON cn100_world FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='pet rename save fault'");
        stream.SetLength(0);stream.Position=0;long now=DateTimeOffset.UtcNow.ToUnixTimeMilliseconds();
        string? transportError=null;
        try{await(Task)(opener?openHandler:handler).Invoke(game,[stream,s,request])!;}
        catch(IOException error)when(failAfter>=0){transportError=error.GetType().Name;}
        finally{if(fail)Sql("DROP TRIGGER pet_rename_fault");}
        long after=DateTimeOffset.UtcNow.ToUnixTimeMilliseconds();
        if(failAfter>=0 && (transportError==null || !s.TransportFailed || stream.CanWrite))throw new InvalidDataException("Source pet rename send fault not exercised "+name);
        using var copy=new MemoryStream(stream.ToArray(),writable:false);var frames=new List<byte[]>();
        while(copy.Position<copy.Length)frames.Add(await Wire.ReadServerFrameAsync(copy,CancellationToken.None));
        return new{Name=name+"-"+command,CurrentOwner=owner&&!replaced,SelectedFixedRevision=logical!.FixedMaterialRevision,RawCase=rawCase,Replaced=replaced,Fault=fail,SendFailureAfter=failAfter,TransportError=transportError,TransportFailed=s.TransportFailed,WriteAttempts=stream.Attempts,Request=request,Phase=phase,Before=before,SelectedBefore=logical,BeforeSibling=beforeSibling,BeforeWorld=beforeWorld,After=Physical(role.Id),AfterSibling=Physical(sibling.Id),AfterWorld=World(),SelectedAfter=s.Selected,Frames=frames,NowMs=now,AfterMs=after,Account=Account()};
    }
    var sink=opener?openCases:cases;
    sink.Add(await Call("first",fault));
    if(retry)sink.Add(await Call("retry",false));
    online.TryRemove(seeded.Id,out _);
}
await Case("bag-name",0,65,"新名宠物",retry:true);
await Case("supply-name",7,216,"宠物宝宝",retry:true);
await Case("sentinel-clears",7,216,"没有名字");
await Case("twenty-byte",7,216,"abcdefghijklmnopqrst");
await Case("four-byte-text",7,216,"𠀀灵宠");
await Case("last-bag-card",0,65,"新名",count:1,edit:s=>s["durability"]=new JsonObject{{"65",3},{"66",4}});
await Case("last-supply-card",7,216,"新名",count:1);
await Case("same-name",7,216,"旧名");
await Case("over-limit",7,216,"abcdefghijklmnopqrstu");
await Case("blank",7,216,"　 ");
await Case("control",7,216,"宠\u0001");
await Case("bad-encoding",7,216,"ignored",body:Body(216,7,[255]));
await Case("short-body",7,216,"ignored",body:[216,0,7,1,0,0]);
await Case("wrong-length",7,216,"ignored",body:Name(216,7,"abc")[..^1]);
await Case("wrong-list",2,216,"新名");
await Case("wrong-food-slot",7,215,"新名");
await Case("wrong-bag-slot",0,121,"新名");
await Case("locked-bag",0,65,"新名",edit:s=>s["sort_lock"]=new JsonObject{{"65",false}});
await Case("no-pet",7,216,"新名",edit:s=>((JsonArray)s["pet_inventory"]!).RemoveAt(0));
await Case("equipped-egg",7,216,"新名",edit:s=>s["pet_inventory"]![0]!["Item"]=63006);
await Case("no-card",7,216,"新名",edit:s=>s["pet_inventory"]![2]!["Item"]=24);
await Case("cooldown",7,216,"新名",edit:s=>s["pet_supply_until"]=new JsonObject{{"25",DateTimeOffset.UtcNow.ToUnixTimeMilliseconds()+60000}});
await Case("shared-cooldown-bag",0,65,"新名",edit:s=>s["pet_supply_until"]=new JsonObject{{"25",DateTimeOffset.UtcNow.ToUnixTimeMilliseconds()+60000}});
await Case("expired-cooldown",0,65,"新名",edit:s=>s["pet_supply_until"]=new JsonObject{{"25",1}});
await Case("malformed-cooldown",7,216,"新名",edit:s=>s["pet_supply_until"]=new JsonObject{{"25","bad"}});
await Case("unauthorized",7,216,"新名",owner:false);
await Case("dungeon",7,216,"新名",phase:"Dungeon");
await Case("save-fault",0,65,"新名",fault:true,retry:true);
await Case("tcp-clean",7,216,"abcdefghijklmnopqrst",clean:true);
await Case("open-bag",0,65,"",body:Open(65,0),opener:true,retry:true);
await Case("open-supply",7,216,"",body:Open(216,7),opener:true,retry:true);
await Case("open-compact",0,65,"",body:Open(65,0,compact:true),opener:true);
await Case("open-code-zero",7,216,"",body:Open(216,7,0),opener:true);
await Case("open-no-pet",7,216,"",body:Open(216,7),opener:true,edit:s=>((JsonArray)s["pet_inventory"]!).RemoveAt(0));
await Case("open-cooldown",7,216,"",body:Open(216,7),opener:true,edit:s=>s["pet_supply_until"]=new JsonObject{{"25",DateTimeOffset.UtcNow.ToUnixTimeMilliseconds()+60000}});
await Case("open-locked",0,65,"",body:Open(65,0),opener:true,edit:s=>s["sort_lock"]=new JsonObject{{"65",false}});
await Case("open-unowned",7,216,"",body:Open(216,7),opener:true,owner:false);
await Case("open-other-phase",7,216,"",body:Open(216,7),opener:true,phase:"Dungeon");
await Case("open-mismatched-code",7,216,"",body:Open(216,7,24),opener:true);
await Case("open-compact-zero",0,65,"",body:Open(65,0,0,compact:true),opener:true);
await Case("open-other-item",7,216,"",body:Open(216,7),opener:true,edit:s=>s["pet_inventory"]![2]!["Item"]=24);
for(int index=0;index<8;index++)await Case("transport-"+index,0,65,"新名宠物",failAfter:index);
await Case("raw-space-stale",7,216,"新名",rawCase:"space-stale");
await Case("raw-escaped-stale",7,216,"新名",rawCase:"escaped-stale");
await Case("raw-escaped-success",7,216,"新名",rawCase:"escaped-success");
await Case("header-only-stale",7,216,"新名",rawCase:"header-only");
await Case("retired-peer",7,216,"新名",replaced:true);
await Case("ordered-remaining-attributes",0,65,"新名",count:1,edit:s=>s["durability"]=new JsonObject{{"65",3},{"67",7},{"66",4},{"68",8}});
await Case("trailing-byte",7,216,"abc",body:[..Name(216,7,"abc"),0]);
await Case("negative-length",7,216,"ignored",body:[216,0,7,255,255,255,255]);
await Case("shared-fixed-positive-bag",0,65,"新名",edit:s=>((JsonArray)s["inventory"]!).Add(new JsonArray(363,3033,3)));
await Case("shared-fixed-positive-tcp",7,216,"abcdefghijklmnopqrst",clean:true,edit:s=>((JsonArray)s["inventory"]!).Add(new JsonArray(363,3033,3)));
await Case("shared-fixed-stale-same-count",7,216,"新名",edit:s=>((JsonArray)s["inventory"]!).Add(new JsonArray(363,3033,3)),staleFixed:true);
File.WriteAllBytes(output,JsonSerializer.SerializeToUtf8Bytes(new{SourceCommit,RustCommit=rustCommit,Cases=cases,OpenCases=openCases,Eggs=eggs}));
Console.WriteLine($"CSHARP_PET_RENAME_SOURCE_PASS cases={cases.Count} eggs={eggs.Length} open={openCases.Count}");

sealed class FaultStream(int failAfter):MemoryStream {
    public int Attempts;
    public override ValueTask WriteAsync(ReadOnlyMemory<byte> buffer,CancellationToken token=default){
        int index=Attempts++;
        if(index==failAfter)throw new IOException("Source pet rename send fault");
        return base.WriteAsync(buffer,token);
    }
}
