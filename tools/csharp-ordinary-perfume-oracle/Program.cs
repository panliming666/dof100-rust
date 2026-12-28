using FreshRoot;
using MySqlConnector;
using System.Reflection;
using System.Text.Json;
using System.Text.Json.Nodes;
using System.Text.RegularExpressions;
using System.Text;

const BindingFlags Private=BindingFlags.Instance|BindingFlags.NonPublic;
if(args.Length!=1)throw new ArgumentException("Explicit evidence output");
var source=Environment.GetEnvironmentVariable("SOURCE_COMMIT")!;
var rust=Environment.GetEnvironmentVariable("RUST_COMMIT")!;
if(source!="68d38fbd5e2a26e6cbef6a500325a27299ddac1f"||!Regex.IsMatch(rust,"^[a-f0-9]{40}$"))throw new InvalidOperationException("Pinned source and rust commits");
string Required(string key)=>Environment.GetEnvironmentVariable(key)??throw new InvalidOperationException("Missing isolated environment");
bool Hex(string value,int length)=>value.Length==length&&value.All(c=>c is >= '0' and <= '9' or >= 'a' and <= 'f');
var connection=Required("CN100_MYSQL_CONNECTION");
var options=new MySqlConnectionStringBuilder(connection);
var dbUser=Required("RUST_ORDINARY_PERFUME_SQL_USER");
var owner=Required("RUST_ORDINARY_PERFUME_ACCOUNT");
var password=Required("RUST_ORDINARY_PERFUME_PASSWORD");
var mac=Required("RUST_ORDINARY_PERFUME_OWNER_MAC");
if(options.Server!="127.0.0.1"||options.Port!=33360||options.UserID!=dbUser||
    !Regex.IsMatch(dbUser,"^cn100_audit_[0-9a-f]{12}$")||!Hex(options.Password,48)||
    !Regex.IsMatch(options.Database,"^dnf100_perfume_source_[0-9]+$")||
    !Regex.IsMatch(owner,"^perfume_[0-9a-f]{8}$")||!Hex(password,48)||!Hex(mac,12))
    throw new InvalidOperationException("Dedicated source DB");
Encoding.RegisterProvider(CodePagesEncodingProvider.Instance);
const uint perfume=10162711;
if(GameServer.AlicePerfume!=perfume||CharStore.CategoryRange(perfume).Start!=65||
    CharStore.VoucherDays(perfume)!=0||CharStore.SeparateCopies(perfume))
    throw new InvalidOperationException("Original existing normal perfume rule");
var dir=Path.GetDirectoryName(Path.GetFullPath(args[0]))!;Directory.CreateDirectory(dir);
var config=new AppConfig();CharStore.InitializeMySql(config);
var log=new FileLog(Path.Combine(dir,"source-log"));
var store=new CharStore(config,log,Path.Combine(dir,"source-world"));
if(store.Counts()!=(0,0)||!store.CreateAccount(owner,password))throw new InvalidOperationException("Fresh synthetic source DB");
var role=store.CreateCharacter(owner,"状态主角",0,0,0)??throw new InvalidOperationException("Original role");
var state=JsonNode.Parse(role.StateJson)!.AsObject();
state["tutorial_finished"]=true;state["accepted_quests"]=new JsonArray();state["completed_quests"]=new JsonArray();
state["level"]=10;state["exp"]=CharStore.TotalExpForLevel(10);
state["town_rest_seconds"]=0;
// Existing #119 isolated ordinary Lv10 baseline, not natural leveling or
// quest/asset acquisition. Only add lawful controlled preheld perfume stacks.
var bag=state["inventory"]!.AsArray();
var original=CharStore.GetInventory(role);
foreach(var (slot,count) in new (int,int)[]{(65,2),(66,1),(67,1)}){
    if(original.Any(v=>v.Slot==slot)||!CharStore.AllowedBagPosition(role,perfume,slot)||CharStore.LockedInBag(role,slot))
        throw new InvalidOperationException("Original existing held slot");
    bag.Add(new JsonArray(slot,perfume,count));
}
if(state["inventory_locks"]!=null&&state["inventory_locks"] is not JsonObject{Count:0})throw new InvalidOperationException("Unexpected source fixture locks");
state["inventory_locks"]=new JsonObject{["67"]=true};
var commit=typeof(CharStore).GetMethod("CommitCharacterState",Private,null,[typeof(CharRow),typeof(string),typeof(int)],null)!;
role=(CharRow?)commit.Invoke(store,[role,state.ToJsonString(),10])??throw new InvalidOperationException("Ordinary fixture");
var dispatch=typeof(GameServer).GetMethod("DispatchAsync",Private)!;
var unregister=typeof(GameServer).GetMethod("UnregisterOnline",Private)!;
var appearance=typeof(GameServer).GetMethod("CompleteInitialTownAppearanceAsync",Private)!;
using var sql=new MySqlConnection(connection);sql.Open();
string[] Rows(string command){using var q=new MySqlCommand(command,sql);using var r=q.ExecuteReader();var rows=new List<string>();while(r.Read())rows.Add(r.GetString(0));return rows.ToArray();}
object Snapshot()=>new{Accounts=Rows("SELECT snapshot_json FROM cn100_accounts ORDER BY ordinal_value").Select(x=>JsonNode.Parse(x)).ToArray(),Characters=Rows("SELECT snapshot_json FROM cn100_characters ORDER BY ordinal_value").Select(x=>JsonNode.Parse(x)).ToArray(),Revision=long.Parse(Rows("SELECT CAST(revision AS CHAR) FROM cn100_world WHERE singleton=1").Single()),Globals=JsonNode.Parse(Rows("SELECT globals_json FROM cn100_world WHERE singleton=1").Single())};
string Physical()=>JsonSerializer.Serialize(new{Accounts=Rows("SELECT snapshot_json FROM cn100_accounts ORDER BY ordinal_value"),Characters=Rows("SELECT snapshot_json FROM cn100_characters ORDER BY ordinal_value"),World=Rows("SELECT CONCAT(revision,':',globals_json) FROM cn100_world"),Documents=Rows("SELECT CONCAT(document_key,':',revision,':',payload) FROM cn100_documents ORDER BY document_key")});
GameSession Session(Stream stream)=>new(){Authed=true,Account=owner,Roster=store.ListCharacters(owner),Phase="Roster",Stream=stream,GamePort=10019,Perks=SoloPerks.Legacy,IsLoopback=true};
async Task<byte[][]> Call(GameServer host,GameSession session,MemoryStream stream,ushort op,byte[] body){
    stream.SetLength(0);stream.Position=0;
    await(Task)dispatch.Invoke(host,[stream,session,"ordinary-perfume-source",op,body])!;
    stream.Position=0;var result=new List<byte[]>();
    while(stream.Position<stream.Length)result.Add(await Wire.ReadServerFrameAsync(stream,CancellationToken.None));
    stream.SetLength(0);stream.Position=0;return result.ToArray();
}
async Task Select(GameServer host,GameSession session,MemoryStream stream){
    var frames=await Call(host,session,stream,4,[0,0]);
    if(session.Selected?.Id!=role.Id||!frames.Any(f=>f[0]==1&&BitConverter.ToUInt16(f,1)==4&&f[16]==1))throw new InvalidOperationException("Original C4");
    await(Task)appearance.Invoke(host,[stream,session,(ushort)4,new byte[]{0,0}])!;
    stream.SetLength(0);stream.Position=0;
}
var warm=new GameServer(config,store,log,new AuthPending());
using(var w=new MemoryStream()){var s=Session(w);await Select(warm,s,w);await Call(warm,s,w,7,[]);s.Stream=null;unregister.Invoke(warm,[s]);}
var initial=Snapshot();
if(Rows("SELECT document_key FROM cn100_documents ORDER BY document_key").Length!=0)throw new InvalidOperationException("Unexpected source fixture document");
long now=DateTimeOffset.UtcNow.ToUnixTimeMilliseconds();
var host=new GameServer(config,store,log,new AuthPending());using var memory=new MemoryStream();var actor=Session(memory);
var cases=new List<object>();
const int timer=-(int)perfume;
int successes=0;
byte[] Use(ushort slot,bool compact){
    var body=new List<byte>();Wire.PutU16(body,slot);
    if(!compact)body.Add(0);
    Wire.PutU32(body,1);Wire.PutU32(body,perfume);
    if(!compact)body.AddRange(new byte[4]);
    return body.ToArray();
}
CharRow Current()=>store.FindCharacter(role.Id)??throw new InvalidOperationException("Original physical role");
void Held(){
    // Observe the actual initialized physical pool; never seed or repair it.
    var globals=JsonNode.Parse(Rows("SELECT globals_json FROM cn100_world WHERE singleton=1").Single())!.AsObject();
    var pool=globals["AccountFixedMaterials"]?[owner] as JsonObject;
    var blocked=globals["AccountFixedMaterialBlocks"];
    if(pool==null||pool["Version"]?.GetValue<int>()!=1||pool["Revision"]?.GetValue<long>()!=0||
        pool["Counts"] is not JsonArray{Count:12} counts||counts.Any(v=>v?.GetValue<long>()!=0)||
        blocked!=null&&(blocked is not JsonObject blocks||blocks.ContainsKey(owner)))
        throw new InvalidOperationException("Source actual initialized zero pool required");
    var r=Current();
    var held=CharStore.GetInventory(r).Where(v=>v.ItemId==perfume).OrderBy(v=>v.Slot).ToArray();
    if(r.AccountId!=owner||r.Level!=10||held.Length!=3||held[0].Slot!=65||held[0].Count!=2||
        held[1].Slot!=66||held[1].Count!=1||held[2].Slot!=67||held[2].Count!=1)
        throw new InvalidOperationException("Original held count conserved");
}
async Task UseCase(string name,ushort slot,bool success,bool compact=false,bool wait=false){
    Console.WriteLine("PERFUME_CASE "+name);
    if(wait)await Task.Delay(1700);
    Held();string before=Physical();var prior=actor.PotionReadyAt.GetValueOrDefault(timer);
    var phase=actor.Phase;var dungeon=actor.DungeonId;var map=actor.MapId;
    var keys=actor.PotionReadyAt.Where(k=>k.Key!=timer).OrderBy(k=>k.Key).ToArray();
    var body=Use(slot,compact);long lower=Environment.TickCount64;
    var frames=await Call(host,actor,memory,44,body);
    long upper=Environment.TickCount64;long after=actor.PotionReadyAt.GetValueOrDefault(timer);
    if(frames.Length!=(success?2:1)||frames[0][0]!=1||BitConverter.ToUInt16(frames[0],1)!=44)
        throw new InvalidOperationException("Original C44 frame count");
    if(success){
        var ack=new List<byte>{1};Wire.PutU16(ack,slot);ack.Add(0);Wire.PutU32(ack,1);Wire.PutU32(ack,perfume);
        long count=CharStore.GetInventory(Current()).Single(v=>v.Slot==slot).Count;
        if(!frames[0].AsSpan(16).SequenceEqual(ack.ToArray())||frames[1][0]!=0||BitConverter.ToUInt16(frames[1],1)!=14||
            !frames[1].AsSpan(16).SequenceEqual(Packets.UpdateItem14(slot,perfume,count))||after<lower+1500||after>upper+1500)
            throw new InvalidOperationException("Original exact perfume timer and held notification");
        successes++;
    }else{
        // Transport.WriteNativeAsync expands C44 errors using the original
        // normalized item-use request (including compact-main list zero).
        var rejection=new byte[12];Packets.Fail(20).CopyTo(rejection,0);
        body.AsSpan(compact?2:3,8).CopyTo(rejection.AsSpan(4));
        if(!frames[0].AsSpan(16).SequenceEqual(rejection)||after!=prior)
            throw new InvalidOperationException("Original denied no timer change");
    }
    if(before!=Physical()||phase!=actor.Phase||dungeon!=actor.DungeonId||map!=actor.MapId||
        !keys.SequenceEqual(actor.PotionReadyAt.Where(k=>k.Key!=timer).OrderBy(k=>k.Key)))
        throw new InvalidOperationException("Original perfume has no physical or other runtime effects");
    Held();cases.Add(new{Name=name,Phase=phase,Body=body,Frames=frames,Success=success,Wait=wait});
}
async Task Enter(){
    int fatigue=CharStore.GetFatigue(Current());
    await Call(host,actor,memory,16,[3,0,0,0,0]);
    if(actor.Phase!="DungeonSelect"||actor.DungeonId!=3||actor.ActiveDungeonRoute!=null||
       CharStore.GetFatigue(Current())!=fatigue-1)
        throw new InvalidOperationException("Original actual ordinary paid C16");
}
async Task Start(){
    await Call(host,actor,memory,37,[]);
    if(actor.Phase!="Dungeon"||actor.DungeonId!=3||actor.PlayerDead||actor.SettlementStarted)
        throw new InvalidOperationException("Original actual ordinary C37");
}
async Task Leave(){
    await Call(host,actor,memory,42,[]);
    if(actor.Phase!="Town")throw new InvalidOperationException("Original actual C42");
    Held();
}
try{
    await Select(host,actor,memory);await Call(host,actor,memory,1715,[]);
    if(actor.Phase!="Town")throw new InvalidOperationException("Original selected Town");
    await UseCase("town-denied",65,false);
    foreach(var (op,body) in new (ushort,byte[])[]{(36,[38,0,0,0,1,194,1,234,0,5]),(35,[194,1,74,1,2,0,0]),(36,[38,0,0,0,2,44,1,250,0,5])})await Call(host,actor,memory,op,body);
    await Enter();await UseCase("select-denied",65,false);await Start();
    await UseCase("active-first",65,true);
    await UseCase("same-item-other-slot-cooldown",66,false,true);
    await UseCase("active-after-cooldown",66,true,true,true);
    await UseCase("same-item-first-slot-cooldown",65,false);
    await UseCase("locked-after-cooldown",67,false,false,true);
    await UseCase("empty-slot-denied",70,false);
    await UseCase("active-after-denied",65,true);
    await Leave();await UseCase("returned-town-denied",65,false);
    await Enter();await Start();await UseCase("new-entry-active",65,true);
    await Leave();await Call(host,actor,memory,7,[]);
    if(actor.Selected!=null)throw new InvalidOperationException("Original actual C7");
    await Select(host,actor,memory);await Call(host,actor,memory,1715,[]);
    await UseCase("reselected-town-denied",65,false);
}finally{actor.Stream=null;unregister.Invoke(host,[actor]);}
if(cases.Count!=12||successes!=4)throw new InvalidOperationException("Original perfume case inventory");
Console.WriteLine("CSHARP_ORDINARY_PERFUME_PASS cases=12 uses=4 consumed=0 entries=2");
File.WriteAllText(args[0],JsonSerializer.Serialize(new{SourceCommit=source,RustCommit=rust,Owner=owner,RoleId=role.Id,Initial=initial,Now=now,Cases=cases}));
