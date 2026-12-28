using FreshRoot;
using MySqlConnector;
using System.Collections.Concurrent;
using System.Reflection;
using System.Text.Json;
using System.Text.Json.Nodes;
using System.Text.RegularExpressions;
const BindingFlags Private=BindingFlags.Instance|BindingFlags.NonPublic;
if(args.Length!=1)throw new ArgumentException("Explicit evidence output");
var source=Environment.GetEnvironmentVariable("SOURCE_COMMIT")!;
var rust=Environment.GetEnvironmentVariable("RUST_COMMIT")!;
if(source!="68d38fbd5e2a26e6cbef6a500325a27299ddac1f"||!Regex.IsMatch(rust,"^[a-f0-9]{40}$"))throw new InvalidOperationException("Pinned source and rust commits");
var connection=Environment.GetEnvironmentVariable("CN100_MYSQL_CONNECTION")!;
var options=new MySqlConnectionStringBuilder(connection);
string Required(string key)=>Environment.GetEnvironmentVariable(key)??throw new InvalidOperationException("Missing isolated environment");
bool RandomSuffix(string value,string prefix,int n)=>value.StartsWith(prefix)&&value.Length==prefix.Length+n&&value[prefix.Length..].All(c=>c is >= '0' and <= '9' or >= 'a' and <= 'f');
var sqlUser=Required("RUST_BAG_DELETE_SQL_USER");
var owner=Required("RUST_BAG_DELETE_TEST_ACCOUNT");
var loginPassword=Required("RUST_BAG_DELETE_LOGIN_PASSWORD");
if(!RandomSuffix(sqlUser,"cn100_audit_",12)||!RandomSuffix(owner,"delete_",8)||!RandomSuffix(loginPassword,"",48)||!RandomSuffix(options.Password,"",48))
    throw new InvalidOperationException("Invalid isolated credentials");
if(options.Server!="127.0.0.1"||options.Port!=33360||options.UserID!=sqlUser||
    !Regex.IsMatch(options.Database,"^dnf100_game_source_[0-9]+$"))throw new InvalidOperationException("Dedicated source DB");
var dir=Path.GetDirectoryName(Path.GetFullPath(args[0]))!;Directory.CreateDirectory(dir);
var config=new AppConfig();CharStore.InitializeMySql(config);
var log=new FileLog(Path.Combine(dir,"source-log"));
var store=new CharStore(config,log,Path.Combine(dir,"source-world"));
if(store.Counts()!=(0,0)||!store.CreateAccount(owner,loginPassword))throw new InvalidOperationException("Fresh source DB");
var role=store.CreateCharacter(owner,"丢弃主角色",0,0,0)!;
var sibling=store.CreateCharacter(owner,"丢弃旁角色",0,1,0)!;
var original=JsonNode.Parse(role.StateJson)!.AsObject();
var commit=typeof(CharStore).GetMethod("CommitCharacterState",Private,null,[typeof(CharRow),typeof(string)],null)!;
var core=typeof(GameServer).GetMethod("DispatchCoreAsync",Private)!;
var register=typeof(GameServer).GetMethod("RegisterOnline",Private)!;
using var sql=new MySqlConnection(connection);sql.Open();
string Scalar(string command){using var q=new MySqlCommand(command,sql);return Convert.ToString(q.ExecuteScalar())!;}
void Sql(string command){using var q=new MySqlCommand(command,sql);q.ExecuteNonQuery();}
string[] Rows(string command){using var q=new MySqlCommand(command,sql);using var r=q.ExecuteReader();var rows=new List<string>();while(r.Read())rows.Add(r.GetString(0));return rows.ToArray();}
object Snapshot()=>new{
    Accounts=Rows("SELECT snapshot_json FROM cn100_accounts ORDER BY ordinal_value").Select(s=>JsonNode.Parse(s)).ToArray(),
    Characters=Rows("SELECT snapshot_json FROM cn100_characters ORDER BY ordinal_value").Select(s=>JsonNode.Parse(s)).ToArray(),
    Revision=long.Parse(Scalar("SELECT revision FROM cn100_world WHERE singleton=1")),
    Globals=JsonNode.Parse(Scalar("SELECT globals_json FROM cn100_world WHERE singleton=1"))
};
string Physical()=>JsonSerializer.Serialize(new{
    Account=Rows("SELECT snapshot_json FROM cn100_accounts ORDER BY ordinal_value"),
    Roles=Rows("SELECT snapshot_json FROM cn100_characters ORDER BY ordinal_value"),
    World=Rows("SELECT CONCAT(revision,':',globals_json) FROM cn100_world"),
    Documents=Rows("SELECT CONCAT(document_key,':',revision,':',payload) FROM cn100_documents ORDER BY document_key")
});
long Revision()=>long.Parse(Scalar("SELECT revision FROM cn100_world WHERE singleton=1"));
CharRow Seed(Action<JsonObject>? edit=null){
    var state=original.DeepClone().AsObject();state["tutorial_finished"]=true;state["accepted_quests"]=new JsonArray(3181);state["completed_quests"]=new JsonArray();state["gold"]=500;
    state["inventory"]=new JsonArray(new JsonArray(3,490703887,2),new JsonArray(9,20195,1),new JsonArray(10,20195,1),new JsonArray(65,490703887,3),new JsonArray(66,490700411,1),new JsonArray(177,1065,15),new JsonArray(363,3033,20),new JsonArray(367,3037,30));
    edit?.Invoke(state);
    return (CharRow?)commit.Invoke(store,[store.FindCharacter(role.Id)!,state.ToJsonString()])??throw new InvalidOperationException("Source seed");
}
void V(List<byte> b,uint v){while(v>=128){b.Add((byte)((v&127)|128));v>>=7;}b.Add((byte)v);}
void F(List<byte> b,uint field,uint value){V(b,field<<3);V(b,value);}
byte[] Body(byte[] proto,byte last=0)=>[..BitConverter.GetBytes(proto.Length),..proto,last];
byte[] Request(uint container,params (uint Reason,uint Slot,uint Item,uint Count)[] rows){
    var proto=new List<byte>();F(proto,2,container);
    foreach(var row in rows){var data=new List<byte>();F(data,1,row.Reason);F(data,2,row.Slot);F(data,3,row.Item);F(data,4,row.Count);V(proto,26);V(proto,(uint)data.Count);proto.AddRange(data);}
    F(proto,4,0);return Body(proto.ToArray());
}
byte[] One(uint slot,uint item,uint count=1,uint reason=0)=>Request(0,(reason,slot,item,count));
GameSession Session(Stream stream,CharRow? selected,bool authed=true,string phase="Town")=>new(){Authed=authed,Account=authed?owner:null,Selected=selected,Roster=authed?store.ListCharacters(owner):[],Phase=phase,Town=38,Area=1,Stream=stream,Perks=SoloPerks.Legacy,GamePort=10019,IsLoopback=true};
async Task<byte[][]> Dispatch(GameServer host,GameSession session,MemoryStream stream,ushort op,byte[] body){
    stream.SetLength(0);stream.Position=0;
    await(Task)core.Invoke(host,[stream,session,"bag-delete-source",op,body,null,null])!;
    using var capture=new MemoryStream(stream.ToArray(),writable:false);
    var frames=new List<byte[]>();while(capture.Position<capture.Length)frames.Add(await Wire.ReadServerFrameAsync(capture,CancellationToken.None));return frames.ToArray();
}
async Task<byte[][]> Prefix(MemoryStream stream){using var capture=new MemoryStream(stream.ToArray(),writable:false);var frames=new List<byte[]>();while(capture.Position<capture.Length)frames.Add(await Wire.ReadServerFrameAsync(capture,CancellationToken.None));return frames.ToArray();}
var cases=new List<object>();int commits=0,faults=0,paidReceipts=0;
async Task Case(string name,byte[] body,bool ok,Action<JsonObject>? edit=null,bool authed=true,int failAfter=-1,bool saveFault=false,bool stale=false,bool skill=false,string phase="Town",bool dead=false){
    Console.WriteLine("BAG_DELETE_CASE "+name);
    var seed=Seed(edit);
    var host=new GameServer(config,store,log,new AuthPending());
    using var stream=new FaultStream(failAfter);
    var actor=Session(stream,authed?seed:null,authed,phase);
    if(phase=="Dungeon"){actor.DungeonId=3;actor.MapId=58548;actor.PlayerDead=dead;}
    if(authed)register.Invoke(host,[actor]);
    if(stale){var state=JsonNode.Parse(seed.StateJson)!.AsObject();state["gold"]=701;if(commit.Invoke(store,[seed,state.ToJsonString()])==null)throw new InvalidOperationException("Fresh source row fixture");}
    var before=Snapshot();string raw=Physical();long rev=Revision();
    if(saveFault)Sql("CREATE TRIGGER bag_delete_fault BEFORE UPDATE ON cn100_world FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='bag delete isolated world save fault'");
    byte[][] frames;bool failed=false;
    try{
        try{frames=await Dispatch(host,actor,stream,18,body);}catch(IOException){failed=true;frames=await Prefix(stream);}
    }finally{if(saveFault)Sql("DROP TRIGGER bag_delete_fault");}
    if((failAfter>=0)!=failed||failed&&(stream.Attempts!=failAfter+1||frames.Length!=failAfter||!actor.TransportFailed))throw new InvalidOperationException("Source send fault "+name);
    if(ok){
        if(Revision()!=rev+1)throw new InvalidOperationException("Source successful C18 did not save "+name);
        if(failAfter<0&&(frames.Length!=2||frames[0][16]!=1||BitConverter.ToUInt16(frames[1],1)!=13))throw new InvalidOperationException("Source successful C18 reply "+name);
        commits++;
    }else{
        if(Physical()!=raw||frames.Length!=1||frames[0][16]!=0)throw new InvalidOperationException("Source rejected C18 altered state "+name);
    }
    if(skill){if(actor.PaidSkillCubes is not {} paid||paid.Count!=5)throw new InvalidOperationException("Expected source paid skill receipt");paidReceipts++;}
    else if(actor.PaidSkillCubes!=null)throw new InvalidOperationException("Unexpected source paid skill receipt "+name);
    if(failed)faults++;
    cases.Add(new{Name=name,Body=body,Before=before,After=Snapshot(),Selected=authed?seed:null,Frames=frames,Committed=ok,Authed=authed,FailAfter=failAfter,SaveFault=saveFault,PaidSkillReceipt=skill?5:0,ActiveSkillContext=phase=="Dungeon"&&!dead,Now=DateTimeOffset.UtcNow.ToUnixTimeSeconds()});
}
await Case("partial-main",One(177,1065,4),true);
await Case("full-quick",One(3,490703887,2),true);
await Case("multi-order",Request(0,(0,177,1065,3),(7,65,490703887,3),(0,66,490700411,1)),true);
await Case("equipment-clear",One(9,20195),true,s=>{
    s["durability"]=new JsonObject{["9"]=12,["10"]=13,["11"]=99};
    s["unsealed"]=new JsonObject{["9"]=new JsonObject{["count"]=1,["ids"]=new JsonArray(1),["w1"]=new JsonArray(2),["w2"]=new JsonArray(3)}};
    s["change_ability"]=new JsonObject{["9"]=new JsonObject(),["10"]=new JsonObject(),["11"]=new JsonObject()};
    s["equipment_craft"]=new JsonObject{["9"]=JsonSerializer.SerializeToNode(new CharStore.CraftState(20195)),["10"]=JsonSerializer.SerializeToNode(new CharStore.CraftState(20195))};
});
void Ordinary(JsonObject state,long item,int max){
    if(!CharStore.IsKnownEquipment(item)||!CharStore.SeparateCopies(item)||CharStore.CategoryRange(item).Start!=9||
        AccountCargoPolicy.Binding(item)!="[free]"||CharStore.VoucherDays(item)!=0||
        EquipmentMetadata.Rarity(item) is <0 or >1||RepairCatalog.MaxDurability((int)item)!=max)
        throw new InvalidOperationException("Original ordinary fixture classification");
    var bag=state["inventory"]!.AsArray();
    bag.Single(r=>r![0]!.GetValue<int>()==9)![1]=item;
    bag.Single(r=>r![0]!.GetValue<int>()==10)![1]=item;
    if(max>0)state["durability"]=new JsonObject{["9"]=max-1,["10"]=max-2};
    state["equipment_craft"]=new JsonObject{["9"]=new JsonObject{["Item"]=item,["Upgrade"]=2},
        ["10"]=new JsonObject{["Item"]=item,["Upgrade"]=1}};
}
await Case("ordinary-armor-single-copy",One(9,14000),true,s=>Ordinary(s,14000,21));
await Case("ordinary-accessory-single-copy",One(9,20000),true,s=>Ordinary(s,20000,0));
await Case("ordinary-weapon-single-copy",One(9,27000),true,s=>Ordinary(s,27000,45));
await Case("ordinary-locked-single-copy",One(9,14000),false,s=>{Ordinary(s,14000,21);s["inventory_locks"]=new JsonObject{["9"]=true};});
await Case("ordinary-save-fault-single-copy",One(9,27000),false,s=>Ordinary(s,27000,45),saveFault:true);
await Case("shared-ordinary",One(367,3037,4),true);
await Case("shared-two",Request(0,(0,363,3033,20),(0,367,3037,9),(0,177,1065,1)),true);
await Case("shared-reason2-town",One(367,3037,5,2),true);
await Case("shared-reason2-large-dungeon",One(367,3037,16,2),true,phase:"Dungeon");
await Case("shared-reason2-dead",One(367,3037,5,2),true,phase:"Dungeon",dead:true);
await Case("paid-skill",One(367,3037,5,2),true,skill:true,phase:"Dungeon");
await Case("paid-skill-mixed",Request(0,(0,65,490703887,1),(2,367,3037,5)),true,skill:true,phase:"Dungeon");
await Case("fresh-physical-not-selected",One(65,490703887,1),true,stale:true);
await Case("wrong-item",One(65,490700411),false);
await Case("too-many",One(65,490703887,4),false);
await Case("missing-slot",One(69,490703887),false);
await Case("wallet",One(1,1),false);
await Case("negative-slot",One(uint.MaxValue,490703887),false);
await Case("huge-count",One(65,490703887,uint.MaxValue),false);
await Case("duplicate",Request(0,(0,65,490703887,1),(0,65,490703887,1)),false);
await Case("mixed-rollback",Request(0,(0,65,490703887,1),(0,66,490703887,1)),false);
await Case("wrong-container",Request(2,(0,65,490703887,1)),false);
await Case("locked-equipment-null",One(9,20195),false,s=>s["equipment_lock"]=new JsonObject{["9"]=null});
await Case("locked-inventory-false",One(65,490703887),false,s=>s["inventory_locks"]=new JsonObject{["65"]=false});
await Case("locked-sort",One(65,490703887),false,s=>s["sort_lock"]=new JsonObject{["65"]=true});
await Case("lock-slot-array",One(65,490703887),false,s=>s["sort_lock"]=new JsonObject{["65"]=new JsonArray()});
await Case("fusion",One(9,20195),false,s=>s["equipment_craft"]=new JsonObject{["9"]=new JsonObject{["Fusion"]=new JsonObject()}});
await Case("legacy-slot-metadata-clear",One(9,20195),true,s=>s["unsealed"]=new JsonObject{["9"]=new JsonArray()});
await Case("zero-count",One(65,490703887,0),false);
await Case("zero-item",One(65,0),false);
await Case("short",[],false);
await Case("bad-length",[1,0,0,0,0],false);
await Case("bad-tail",Body([16,0,32,0],2),false);
await Case("unknown-field-container",Body([16,3,40,0]),false);
await Case("missing-field4",Body([16,2,26,8,8,0,16,65,24,1,32,1]),false);
await Case("unauth",One(65,490703887),false,authed:false);
await Case("world-save-fault",One(65,490703887),false,saveFault:true);
await Case("ack-send-fault",One(65,490703887),true,failAfter:0);
await Case("bag-send-fault",One(65,490703887),true,failAfter:1);
// Each original parser exit is exercised through DispatchCoreAsync.
await Case("tag-varint-overrun",Body([128,128,128,128,128]),false);
await Case("container-varint-overrun",Body([16,128,128,128,128,128]),false);
await Case("rowlen-varint-overrun",Body([16,2,26,128,128,128,128,128]),false);
await Case("row-overrun",Body([16,2,26,99,8,0,32,0]),false);
await Case("row-tag-overrun",Body([16,2,26,5,128,128,128,128,128,32,0]),false);
await Case("row-value-overrun",Body([16,2,26,6,8,128,128,128,128,128,32,0]),false);
await Case("row-wire-type",Body([16,2,26,2,10,0,32,0]),false);
await Case("row-unknown-field",Body([16,2,26,2,40,1,32,0]),false);
await Case("row-missing-reason",Body([16,2,26,6,16,65,24,1,32,1,32,0]),false);
await Case("field4-varint-overrun",Body([16,2,32,128,128,128,128,128]),false);
await Case("field4-nonzero",Body([16,2,32,1]),false);
await Case("rows-empty",Body([16,2,32,0]),false);
await Case("rows-101",Request(0,Enumerable.Range(3,101).Select(i=>(0u,(uint)i,490703887u,1u)).ToArray()),false);
var tail1=One(65,490703887);tail1[^1]=1;await Case("sentinel-one",tail1,true);
var normal=One(65,490703887);
await Case("default-container",Body(normal[6..^1]),true);
await Case("last-container-wins",Body([16,2,..normal[4..^1]]),true);
var duplicateField=new List<byte>();F(duplicateField,1,5);F(duplicateField,1,7);F(duplicateField,2,65);F(duplicateField,3,490703887);F(duplicateField,4,1);
await Case("last-row-field-wins",Body([16,0,26,(byte)duplicateField.Count,..duplicateField,32,0]),true);
var maxRows=Enumerable.Range(65,56).Select(i=>(0u,(uint)i,490703887u,1u)).Concat(Enumerable.Range(177,44).Select(i=>(0u,(uint)i,1065u,1u))).ToArray();
await Case("rows-100-atomic",Request(0,maxRows),true,s=>{
    s["inventory_expansion_stage"]=3;
    s["inventory"]=new JsonArray(maxRows.Select(r=>(JsonNode)new JsonArray(r.Item2,r.Item3,r.Item4)).Concat(new JsonNode[]{new JsonArray(363,3033,20),new JsonArray(367,3037,30)}).ToArray());
});
await Case("prune-switch-part",One(9,20195),true,s=>{
    s[SkillSwitchCN.Key]=JsonSerializer.SerializeToNode(new SkillSwitchCN.Loadout(38,[new SkillSwitchCN.Part(12,0,9,20195,0,0,0),new SkillSwitchCN.Part(13,0,10,20195,0,0,0)]));
});
await Case("expired-weekly-no-delete",One(67,10306760),false,s=>{
    s["inventory"]!.AsArray().Add(new JsonArray(67,10306760,1));
    s["raid_ticket_inventory_week"]="20000101";
});
await Case("fresh-weekly-remove-stamp",One(67,10306760),true,s=>{
    s["inventory"]!.AsArray().Add(new JsonArray(67,10306760,1));
    s["raid_ticket_inventory_week"]=CharStore.RaidTicketWeek(DateTimeOffset.UtcNow);
});
var fixedIds=(long[])typeof(CharStore).GetField("AccountFixedIds",BindingFlags.Static|BindingFlags.NonPublic)!.GetValue(null)!;
void FixedAll(JsonObject state){
    var inv=state["inventory"]!.AsArray();
    for(int i=inv.Count-1;i>=0;i--)if(inv[i]![0]!.GetValue<int>() is >=363 and <=374)inv.RemoveAt(i);
    for(int i=0;i<fixedIds.Length;i++)inv.Add(new JsonArray(363+i,fixedIds[i],2));
}
await Case("all-twelve-fixed-one-revision",Request(0,fixedIds.Select((id,i)=>(0u,(uint)(363+i),(uint)id,1u)).ToArray()),true,FixedAll);
await Case("all-twelve-fixed-zero-pool",Request(0,fixedIds.Select((id,i)=>(0u,(uint)(363+i),(uint)id,2u)).ToArray()),true,FixedAll);
if(cases.Count!=66||commits!=27||faults!=2||paidReceipts!=2)throw new InvalidOperationException($"Unexpected matrix {cases.Count}/{commits}/{faults}/{paidReceipts}");
// Real source C4 / same-selected retirement / C7 and replacement sequence.
var tcpSeed=Seed(s=>Ordinary(s,14000,21));
// The original C4 samples three unrelated Arad campaign fields on a fresh
// day. Materialize the actual source sample on the fixture before both
// hosts enter the TCP comparison; never seed or normalize production RNG.
var warmGame=new GameServer(config,store,log,new AuthPending());
using(var warmWire=new MemoryStream()){
    var warm=Session(warmWire,null,true,"CharacterList");
    var warmFrames=await Dispatch(warmGame,warm,warmWire,4,[0,0]);
    if(warm.Selected?.Id!=role.Id||!warmFrames.Any(f=>f[0]==1&&BitConverter.ToUInt16(f,1)==4&&f[16]==1))throw new InvalidOperationException("Source original warm C4");
    await Dispatch(warmGame,warm,warmWire,7,[]);
    if(warm.Selected!=null)throw new InvalidOperationException("Source original warm C7");
}
var tcpInitial=Snapshot();long tcpNow=DateTimeOffset.UtcNow.ToUnixTimeSeconds();
var game=new GameServer(config,store,log,new AuthPending());var online=(ConcurrentDictionary<int,GameSession>)typeof(GameServer).GetField("_online",Private)!.GetValue(game)!;
using var wire1=new MemoryStream();using var wire2=new MemoryStream();
var old=Session(wire1,null,true,"CharacterList");var active=Session(wire2,null,true,"CharacterList");
async Task Select(GameSession actor,MemoryStream wire){var frames=await Dispatch(game,actor,wire,4,[0,0]);if(actor.Selected?.Id!=role.Id||!frames.Any(f=>f[0]==1&&BitConverter.ToUInt16(f,1)==4&&f[16]==1))throw new InvalidOperationException("Source C4");}
await Select(old,wire1);
var tcp=new List<object>();
async Task Step(string peer,GameSession actor,MemoryStream wire,byte[] request){
    var before=Snapshot();var frames=await Dispatch(game,actor,wire,18,request);tcp.Add(new{Peer=peer,Body=request,Frames=frames,Before=before,After=Snapshot()});
}
await Step("Old",old,wire1,One(65,490703887,1));
if(!online.TryRemove(role.Id,out var removed)||removed!=old||old.Selected?.Id!=role.Id)throw new InvalidOperationException("Source retired fixture");
await Select(active,wire2);
await Step("Retired",old,wire1,One(65,490703887,1));
await Dispatch(game,old,wire1,7,[]);
await Step("AfterC7",old,wire1,One(65,490703887,1));
await Step("Active",active,wire2,One(65,490703887,2));
await Step("Active",active,wire2,One(65,490703887,2));
await Step("Active",active,wire2,One(177,1065,2));
await Step("Active",active,wire2,One(9,14000));
await Step("Active",active,wire2,One(9,14000));
File.WriteAllBytes(args[0],JsonSerializer.SerializeToUtf8Bytes(new{SourceCommit=source,RustCommit=rust,Cases=cases,Commits=commits,Faults=faults,PaidReceipts=paidReceipts,TcpInitial=tcpInitial,TcpNow=tcpNow,Tcp=tcp}));
Console.WriteLine($"CSHARP_BAG_DELETE_PASS cases={cases.Count} commits={commits} faults={faults} paidSkill={paidReceipts} tcp={tcp.Count}");
sealed class FaultStream(int failAfter):MemoryStream{
    public int Attempts;
    public override ValueTask WriteAsync(ReadOnlyMemory<byte> buffer,CancellationToken token=default){if(Attempts++==failAfter)throw new IOException("Bag delete source send fault");return base.WriteAsync(buffer,token);}
}
