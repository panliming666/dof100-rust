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
    throw new InvalidOperationException("Dedicated amplify source schema required");
string commit = Environment.GetEnvironmentVariable("AMPLIFY_SOURCE_COMMIT")!;
if(commit != SourceCommit)throw new InvalidDataException("Source commitment");
var rustCommit=Environment.GetEnvironmentVariable("AMPLIFY_RUST_COMMIT")!;
if(!Regex.IsMatch(rustCommit,"^[a-f0-9]{40}$"))throw new InvalidDataException("Rust commitment");
string output=Path.GetFullPath(args[0]);string dir=Path.GetDirectoryName(output)!;
Directory.CreateDirectory(dir);
var cfg=new AppConfig();CharStore.InitializeMySql(cfg);
var log=new FileLog(Path.Combine(dir,"source-log"));
var store=new CharStore(cfg,log,Path.Combine(dir,"source-world"));
if(store.Counts() != (0,0) || !store.CreateAccount("amplify_account","amplify-test-only"))
    throw new InvalidDataException("Empty source fixture");
var role=store.CreateCharacter("amplify_account","宠物角色",0,0,0)!;
if(role==null)throw new InvalidDataException("Source role");
var sibling=store.CreateCharacter("amplify_account","旁源角色",0,1,0)!;
if(sibling==null)throw new InvalidDataException("Source sibling");
var commitState=typeof(CharStore).GetMethod("CommitCharacterState",Private,null,[typeof(CharRow),typeof(string)],null)!;
var handler=typeof(GameServer).GetMethod("HandleAmplifyBookAsync",Private)!;
var game=new GameServer(cfg,store,log,new AuthPending());
var online=(ConcurrentDictionary<int,GameSession>)typeof(GameServer).GetField("_online",Private)!.GetValue(game)!;
using var db=new MySqlConnection(connection);db.Open();
string Scalar(string sql){using var cmd=new MySqlCommand(sql,db);return Convert.ToString(cmd.ExecuteScalar(),System.Globalization.CultureInfo.InvariantCulture)!;}
object World()=>new{Revision=long.Parse(Scalar("SELECT revision FROM cn100_world WHERE singleton=1")),Globals=JsonSerializer.Deserialize<JsonElement>(Scalar("SELECT globals_json FROM cn100_world WHERE singleton=1"))};
CharRow Physical(int id)=>JsonSerializer.Deserialize<CharRow>(Scalar($"SELECT snapshot_json FROM cn100_characters WHERE character_id={id}"))!;
JsonElement Account()=>JsonSerializer.Deserialize<JsonElement>(Scalar("SELECT snapshot_json FROM cn100_accounts WHERE account_id='amplify_account'"));
void Sql(string sql){using var cmd=new MySqlCommand(sql,db);cmd.ExecuteNonQuery();}
System.Text.Encoding.RegisterProvider(System.Text.CodePagesEncodingProvider.Instance);
var openHandler=typeof(GameServer).GetMethod("HandleUseStackableAsync",Private)!;
byte[] Body(byte action,int target,uint item,int book,uint code,byte choice)=>new[]{action}.Concat(BitConverter.GetBytes((ushort)target)).Concat(BitConverter.GetBytes(item)).Concat(BitConverter.GetBytes((ushort)book)).Concat(BitConverter.GetBytes(code)).Concat(new[]{choice}).ToArray();
byte[] Open(int slot,uint item,bool compact=false)=>BitConverter.GetBytes((ushort)slot).Concat(compact?Array.Empty<byte>():new byte[]{0}).Concat(BitConverter.GetBytes(777u)).Concat(BitConverter.GetBytes(item)).Concat(compact?Array.Empty<byte>():new byte[4]).ToArray();
var cases=new List<object>();var openCases=new List<object>();
var rules=EquipmentCraftCatalog.Data.Value.Books;
long[] goldIds=[490020776,490022048,490025095,490026186,490710306];
if(goldIds.Any(item=>!CharStore.GoldAmplificationBook(item))||rules.Keys.Any(CharStore.GoldAmplificationBook))throw new InvalidDataException("Gold book source predicate");
var randomObserved=new List<object>();
var categories=rules.Keys.Concat(goldIds).Order().Select(item=>new{Item=item,Range=CharStore.CategoryRange(item).Start,End=CharStore.CategoryRange(item).End,Event=FestivalSupplies.EventOf(item)}).ToArray();
Console.WriteLine("AMPLIFY_CATEGORIES "+string.Join(",",categories.Where(c=>c.Range!=65||c.End!=120||c.Event!=0).Select(c=>$"{c.Item}:{c.Range}-{c.End}:event={c.Event}")));
var activities=store.ActivitySwitches;
var metadata=((Lazy<Dictionary<int,int[]>>)typeof(EquipmentMetadata).GetField("Data",BindingFlags.Static|BindingFlags.NonPublic)!.GetValue(null)!).Value;
var targets=new List<int[]>();
foreach(var entry in metadata.OrderBy(x=>x.Key)){
    int item=entry.Key;var v=entry.Value;int slot=CharStore.WornSlotForEquipment(item);
    if(v[0]<2||v[1]<55||slot is <11 or 17 or >23)continue;
    for(int level=0;level<=100;level++){
        if(WeaponCraftCN.AllowAmp(role with{Level=(byte)level},item)){targets.Add([item,level]);break;}
    }
}
async Task Case(string name,int target=9,uint item=10135,int book=65,long code=1286,int count=2,byte action=0,int kind=0,int upgrade=0,byte choice=2,Action<JsonObject>? edit=null,byte[]? body=null,bool owner=true,bool fault=false,bool retry=false,string phase="Town",bool clean=false,bool opener=false,bool expected=true,int failAfter=-1,bool eventEnabled=false,bool master=true,bool special=false,string rawCase="",bool replaced=false,bool staleFixed=false,byte[]? retryBody=null,bool successRetry=false){
    ushort eventId=FestivalSupplies.EventOf(code);
    var enabled=eventEnabled&&eventId!=0;
    var prior=activities.Read();
    activities.Update(prior.Revision,master,prior.Events.Select(e=>e with{Enabled=enabled&&e.Id==eventId}).ToArray());
    var actual=store.FindCharacter(role.Id)!;
    var state=JsonNode.Parse(actual.StateJson)!.AsObject();
    state["inventory"]=new JsonArray(new JsonArray(target,item,1),new JsonArray(book,code,count));
    state["gold"]=1000;
    state["inventory_expansion_stage"]=0;
    foreach(var key in new[]{"pet_supply_until","unsealed","equipment_lock","inventory_locks","sort_lock","equipment_craft","durability","skill_switch_cn","unknown_test"})state.Remove(key);
    if(!clean)state["unknown_test"]=new JsonObject{{"retained",123}};
    state["equipment_craft"]=new JsonObject{{target.ToString(),new JsonObject{{"Item",item},{"Type",kind},{"Value",33},{"Upgrade",upgrade},{"Forge",1},{"Quality",0}}}};
    if(!clean)state["equipment_craft"]![target.ToString()]!["UnknownField"]=123;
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
    if(special)s.SpecialRunKind=1;

    var request=body??Body(action,target,item,book,(uint)code,choice);
    async Task<object> Call(string command,bool fail){
        var currentRequest=command=="first"?request:retryBody??request;
        var before=Physical(role.Id);var beforeSibling=Physical(sibling.Id);var beforeWorld=World();var logical=s.Selected;
        if(fail)Sql("CREATE TRIGGER amplify_fault BEFORE UPDATE ON cn100_world FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='amplify save fault'");
        stream.SetLength(0);stream.Position=0;long now=DateTimeOffset.UtcNow.ToUnixTimeMilliseconds();long tick=Environment.TickCount64;
        var readyBefore=s.PotionReadyAt.Where(x=>x.Key<0).ToDictionary(x=>-x.Key,x=>x.Value);
        string? transportError=null;
        try{await(Task)(opener?openHandler:handler).Invoke(game,[stream,s,currentRequest])!;}
        catch(IOException error)when(failAfter>=0){transportError=error.GetType().Name;}
        finally{if(fail)Sql("DROP TRIGGER amplify_fault");}
        long after=DateTimeOffset.UtcNow.ToUnixTimeMilliseconds();long afterTick=Environment.TickCount64;
        var readyAfter=s.PotionReadyAt.Where(x=>x.Key<0).ToDictionary(x=>-x.Key,x=>x.Value);
        if(failAfter>=0 && (transportError==null || !s.TransportFailed || stream.CanWrite))throw new InvalidDataException("Source amplify send fault not exercised "+name);
        using var copy=new MemoryStream(stream.ToArray(),writable:false);var frames=new List<byte[]>();
        while(copy.Position<copy.Length)frames.Add(await Wire.ReadServerFrameAsync(copy,CancellationToken.None));
        var afterRow=Physical(role.Id);
        if(afterRow.StateJson!=before.StateJson&&(code==10316417||CharStore.GoldAmplificationBook(code))){
            var actualTarget=BitConverter.ToUInt16(currentRequest,1);
            var result=CharStore.GetCraftState(afterRow).GetValueOrDefault(actualTarget)??throw new InvalidDataException("Missing actual random result");
            randomObserved.Add(new{Name=name+"-"+command,Book=code,Type=result.Type,Upgrade=result.Upgrade});
        }
        return new{Name=name+"-"+command,CurrentOwner=owner&&!replaced,SelectedFixedRevision=logical!.FixedMaterialRevision,RawCase=rawCase,Replaced=replaced,Fault=fail,SendFailureAfter=failAfter,TransportError=transportError,TransportFailed=s.TransportFailed,WriteAttempts=stream.Attempts,ExpectedCommit=expected&&!fail&&!opener&&(!retry||command=="first"||fault||successRetry),Request=currentRequest,Activity=activities.Read(),VisibleEvents=activities.VisibleEventIds().ToArray(),OrdinaryChannel=!special,Tick=tick,AfterTick=afterTick,ReadyBefore=readyBefore,ReadyAfter=readyAfter,Phase=phase,Before=before,SelectedBefore=logical,BeforeSibling=beforeSibling,BeforeWorld=beforeWorld,After=afterRow,AfterSibling=Physical(sibling.Id),AfterWorld=World(),SelectedAfter=s.Selected,Frames=frames,NowMs=now,AfterMs=after,Account=Account()};
    }
    var sink=opener?openCases:cases;
    sink.Add(await Call("first",fault));
    if(retry)sink.Add(await Call("retry",false));

    online.TryRemove(seeded.Id,out _);
}
foreach(var entry in rules.Where(x=>x.Value[1]!=6)){
    long id=entry.Key;int[] rule=entry.Value;byte action=(byte)rule[0];byte choice=(byte)(rule[1]==5?2:rule[1]);
    int kind=action==0?0:(choice==1?2:1);int upgrade=action==0?0:4;
    ushort evt=FestivalSupplies.EventOf(id);
    await Case($"book-{id}",code:id,action:action,choice:choice,kind:kind,upgrade:upgrade,eventEnabled:evt!=0);
    if(evt!=0){
        await Case($"book-{id}-closed",code:id,action:action,choice:choice,kind:kind,upgrade:upgrade,expected:false);
        await Case($"book-{id}-master-off",code:id,action:action,choice:choice,kind:kind,upgrade:upgrade,eventEnabled:true,master:false,expected:false);
        await Case($"book-{id}-special",code:id,action:action,choice:choice,kind:kind,upgrade:upgrade,eventEnabled:true,special:true,expected:false);
    }
}
await Case("fixed-zero-choice",code:1186,choice:0);
await Case("fixed-wrong-choice",code:1186,choice:2,expected:false);
await Case("invalid-choice-zero",choice:0,expected:false);
await Case("invalid-choice-five",choice:5,expected:false);
await Case("new-record",edit:s=>s.Remove("equipment_craft"));
await Case("last-copy",count:1,edit:s=>s["durability"]=new JsonObject{{"65",3},{"66",4}});
await Case("quickbar",book:3);
await Case("expanded",book:120,edit:s=>s["inventory_expansion_stage"]=3);
await Case("expansion-locked",book:120,expected:false);
await Case("wrong-book-tab",book:121,expected:false);
await Case("locked-book",edit:s=>s["sort_lock"]=new JsonObject{{"65",false}},expected:false);
await Case("locked-target",edit:s=>s["sort_lock"]=new JsonObject{{"9",true}},expected:false);
await Case("already-amplified",kind:1,expected:false);
await Case("already-upgraded",upgrade:1,expected:false);
await Case("negative-upgrade",upgrade:-1,expected:false);
await Case("conversion-plain",code:1284,action:1,kind:0,expected:false);
await Case("conversion-same",code:1284,action:1,kind:2,expected:false);
await Case("conversion-over-max",code:1284,action:1,kind:1,upgrade:100,expected:false);
await Case("conversion-max",code:1284,action:1,kind:1,upgrade:99);
await Case("growth",edit:s=>s["equipment_craft"]!["9"]!["GrowthUntil"]=DateTimeOffset.UtcNow.ToUnixTimeSeconds()+60000,expected:false);
await Case("wrong-template",body:Body(0,9,10136,65,1286,2),expected:false);
await Case("wrong-material",body:Body(0,9,10135,65,1186,2),expected:false);
await Case("wrong-action",action:1,expected:false);
await Case("action-outside",body:Body(2,9,10135,65,1286,2),expected:false);
await Case("short",body:Body(0,9,10135,65,1286,2)[..^1],expected:false);
await Case("duplicate",edit:s=>s["inventory"]=new JsonArray(new JsonArray(9,10135,1),new JsonArray(65,1286,1),new JsonArray(65,1286,1)),expected:false);
await Case("stack-target",edit:s=>s["inventory"]=new JsonArray(new JsonArray(9,10135,2),new JsonArray(65,1286,2)),expected:false);
await Case("low-level",item:10000,expected:false);
await Case("low-rarity",item:26339,expected:false);
await Case("weapon-denied",item:27168,expected:false);
await Case("armor-denied",item:100411,expected:false);
await Case("remodel-denied",item:100050952,expected:false);
await Case("title-denied",item:26116,expected:false);
await Case("unowned",owner:false,expected:false);
await Case("dungeon",phase:"Dungeon",expected:false);
await Case("save-fault",fault:true,retry:true);
await Case("repeated",retry:true);
void SecondTarget(JsonObject s){
    ((JsonArray)s["inventory"]!).Add(new JsonArray(10,10136,1));
    s["equipment_craft"]!["10"]=new JsonObject{{"Item",10136},{"Type",0},{"Value",44},{"Upgrade",0},{"Forge",1},{"Quality",0}};
}
await Case("tcp-clean",clean:true,edit:SecondTarget,retry:true,retryBody:Body(0,10,10136,65,1286,2),successRetry:true);
await Case("tcp-event-clean",code:490020766,eventEnabled:true,clean:true,edit:SecondTarget,retry:true,retryBody:Body(0,10,10136,65,490020766,2),successRetry:true);
for(int index=0;index<3;index++)await Case("transport-"+index,failAfter:index);
await Case("open-basic",body:Open(65,1286),opener:true,retry:true);
await Case("open-compact",body:Open(65,1286,true),opener:true);
await Case("open-zero",body:Open(65,0),opener:true);
await Case("open-locked-compact",body:Open(65,1286,true),opener:true,edit:s=>s["sort_lock"]=new JsonObject{{"65",false}});
await Case("open-event-closed",code:490020766,body:Open(65,490020766),opener:true);
await Case("open-event-active",code:490020766,body:Open(65,490020766),opener:true,eventEnabled:true);
await Case("open-mismatch",body:Open(65,1186),opener:true);
for(int i=0;i<48;i++)await Case($"random-type-sample-{i}",code:10316417,choice:(byte)(i%2==0?0:255));
await Case("random-type-replay",code:10316417,retry:true,choice:255);
await Case("random-type-wrong-action",code:10316417,action:1,kind:1,expected:false);
await Case("random-type-save-fault",code:10316417,fault:true,retry:true);
for(int i=0;i<3;i++)await Case("random-type-transport-"+i,code:10316417,failAfter:i);
await Case("tcp-random-type-clean",code:10316417,choice:255,clean:true,edit:SecondTarget,retry:true,retryBody:Body(0,10,10136,65,10316417,255),successRetry:true);
foreach(long id in goldIds){
    for(int i=0;i<32;i++){
        byte action=(byte)(i%2);
        await Case($"gold-{id}-sample-{i}",code:id,action:action,kind:action==0?0:1,upgrade:4,choice:2,eventEnabled:true);
    }
    await Case($"gold-{id}-closed",code:id,eventEnabled:false,expected:false);
    await Case($"gold-{id}-master-off",code:id,eventEnabled:true,master:false,expected:false);
    await Case($"gold-{id}-special",code:id,eventEnabled:true,special:true,expected:false);
    await Case($"gold-{id}-choice-zero",code:id,eventEnabled:true,choice:0,expected:false);
    await Case($"gold-{id}-already-type",code:id,eventEnabled:true,kind:1,expected:false);
    await Case($"gold-{id}-over-max",code:id,eventEnabled:true,action:1,kind:1,upgrade:100,expected:false);
    await Case($"gold-{id}-low-rank",code:id,item:26339,eventEnabled:true,expected:false);
    await Case($"gold-{id}-open-active",code:id,body:Open(65,(uint)id),opener:true,eventEnabled:true);
    await Case($"gold-{id}-open-closed",code:id,body:Open(65,(uint)id),opener:true);
}
await Case("gold-replay",code:490710306,upgrade:4,eventEnabled:true,retry:true);
await Case("gold-save-fault",code:490710306,upgrade:4,eventEnabled:true,fault:true,retry:true);
for(int i=0;i<3;i++)await Case("gold-transport-"+i,code:490710306,eventEnabled:true,upgrade:4,failAfter:i);
await Case("tcp-gold-clean",code:490710306,eventEnabled:true,upgrade:4,clean:true,edit:s=>{SecondTarget(s);s["equipment_craft"]!["10"]!["Upgrade"]=4;},retry:true,retryBody:Body(0,10,10136,65,490710306,2),successRetry:true);
await Case("open-random-type",code:10316417,body:Open(65,10316417),opener:true,retry:true);
await Case("raw-space-stale",rawCase:"space-stale",expected:false);
await Case("raw-escaped-stale",rawCase:"escaped-stale",expected:false);
await Case("raw-escaped-success",rawCase:"escaped-success");
await Case("header-only-stale",rawCase:"header-only");
await Case("retired-peer",replaced:true,expected:false);
await Case("ordered-last-attributes",count:1,edit:s=>s["durability"]=new JsonObject{{"65",3},{"67",7},{"66",4},{"68",8}});
await Case("long-body",body:[..Body(0,9,10135,65,1286,2),0],expected:false);
await Case("shared-fixed-positive-tcp",clean:true,edit:s=>{SecondTarget(s);((JsonArray)s["inventory"]!).Add(new JsonArray(363,3033,3));},retry:true,retryBody:Body(0,10,10136,65,1286,2),successRetry:true);
await Case("shared-fixed-stale-same-count",edit:s=>((JsonArray)s["inventory"]!).Add(new JsonArray(363,3033,3)),staleFixed:true,expected:false);
await Case("random-type-shared-fixed-stale",code:10316417,choice:255,edit:s=>((JsonArray)s["inventory"]!).Add(new JsonArray(363,3033,3)),staleFixed:true,expected:false);
File.WriteAllBytes(output,JsonSerializer.SerializeToUtf8Bytes(new{SourceCommit,RustCommit=rustCommit,Cases=cases,OpenCases=openCases,Rules=rules,Categories=categories,EligibleTargets=targets,GoldIds=goldIds,RandomObserved=randomObserved}));
Console.WriteLine($"CSHARP_AMPLIFY_SOURCE_PASS cases={cases.Count} rules={rules.Count} open={openCases.Count} eligible={targets.Count} random={randomObserved.Count}");
sealed class FaultStream(int failAfter):MemoryStream {
    public int Attempts;
    public override ValueTask WriteAsync(ReadOnlyMemory<byte> buffer,CancellationToken token=default){
        int index=Attempts++;
        if(index==failAfter)throw new IOException("Source amplify send fault");
        return base.WriteAsync(buffer,token);
    }
}
