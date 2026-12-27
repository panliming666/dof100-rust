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
if(options.Server!="127.0.0.1"||options.Port!=33360||options.UserID!="cn100_audit"||
    !Regex.IsMatch(options.Database,"^dnf100_game_source_[0-9]+$"))throw new InvalidOperationException("Dedicated source DB");
var dir=Path.GetDirectoryName(Path.GetFullPath(args[0]))!;Directory.CreateDirectory(dir);
var config=new AppConfig();CharStore.InitializeMySql(config);
var log=new FileLog(Path.Combine(dir,"source-log"));
var store=new CharStore(config,log,Path.Combine(dir,"source-world"));
const string owner="terranium_buy_owner";
if(store.Counts()!=(0,0)||!store.CreateAccount(owner,"economy-test-only"))throw new InvalidOperationException("Fresh source DB");
var role=store.CreateCharacter(owner,"购石主角色",0,0,0)!;
var sibling=store.CreateCharacter(owner,"购石旁角色",0,1,0)!;
var original=JsonNode.Parse(role.StateJson)!.AsObject();
var commit=typeof(CharStore).GetMethod("CommitCharacterState",Private,null,[typeof(CharRow),typeof(string),typeof(int)],null)!;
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


var siblingOriginal=JsonNode.Parse(sibling.StateJson)!.AsObject();
var today=CharStore.FatigueDay(DateTimeOffset.UtcNow);var yesterday=CharStore.FatigueDay(DateTimeOffset.UtcNow.AddDays(-1));
CharRow Seed(CharRow target,int level=90,uint quest=5936,int sold=0,int bought=0,string? date=null,Action<JsonObject>? edit=null){
    var state=(target.Id==role.Id?original:siblingOriginal).DeepClone().AsObject();
    state["tutorial_finished"]=true;state["accepted_quests"]=new JsonArray();state["completed_quests"]=quest==0?new JsonArray():new JsonArray(quest);state["gold"]=50_000_000;state["level"]=level;state["exp"]=CharStore.TotalExpForLevel(level);
    state["inventory"]=new JsonArray(new JsonArray(65,3038,5),new JsonArray(121,10158700,80),new JsonArray(122,10158700,5),new JsonArray(363,3033,20),new JsonArray(367,3037,30));
    if(date!=null){state["earring_trade_day"]=date;state["earring_trade_count"]=bought;state["terranium_sale_count"]=sold;}
    edit?.Invoke(state);
    return (CharRow?)commit.Invoke(store,[store.FindCharacter(target.Id)!,state.ToJsonString(),level])??throw new InvalidOperationException("Source seed");
}

byte[] Purchase(uint count,byte mode=1,uint item=10158700,uint npc=609,uint shop=uint.MaxValue){
    var body=new byte[17];BitConverter.GetBytes(item).CopyTo(body,0);BitConverter.GetBytes(count).CopyTo(body,4);BitConverter.GetBytes(shop).CopyTo(body,8);BitConverter.GetBytes(npc).CopyTo(body,12);body[16]=mode;return body;
}
byte[] Npc(uint npc)=>BitConverter.GetBytes(npc);
GameSession Session(Stream stream,CharRow? selected,bool authed=true,string phase="Town",uint town=54,uint area=0,int x=863,int y=82)=>new(){Authed=authed,Account=authed?owner:null,Selected=selected,Roster=authed?store.ListCharacters(owner):[],Phase=phase,Town=town,Area=area,X=x,Y=y,Stream=stream,Perks=SoloPerks.Legacy,GamePort=10019,IsLoopback=true};
async Task<byte[][]> Dispatch(GameServer host,GameSession session,MemoryStream stream,ushort op,byte[] body){
    stream.SetLength(0);stream.Position=0;
    await(Task)core.Invoke(host,[stream,session,"terranium-buy-source",op,body,null,null])!;
    using var capture=new MemoryStream(stream.ToArray(),writable:false);
    var frames=new List<byte[]>();while(capture.Position<capture.Length)frames.Add(await Wire.ReadServerFrameAsync(capture,CancellationToken.None));return frames.ToArray();
}
async Task<byte[][]> Prefix(MemoryStream stream){using var capture=new MemoryStream(stream.ToArray(),writable:false);var frames=new List<byte[]>();while(capture.Position<capture.Length)frames.Add(await Wire.ReadServerFrameAsync(capture,CancellationToken.None));return frames.ToArray();}



var cap=(long)typeof(CharStore).GetMethod("StackCapacity",BindingFlags.Static|BindingFlags.NonPublic)!.Invoke(null,[10158700L])!;
if(cap!=int.MaxValue||CharStore.CategoryRange(10158700).Start!=121||CharStore.SeparateCopies(10158700)||RepairCatalog.MaxDurability(10158700)!=0)throw new InvalidOperationException("Original Stone container and capacity");
var oreCap=(long)typeof(CharStore).GetMethod("StackCapacity",BindingFlags.Static|BindingFlags.NonPublic)!.Invoke(null,[10312876L])!;
if(oreCap!=int.MaxValue||CharStore.CategoryRange(10312876).Start!=121||CharStore.SeparateCopies(10312876)||RepairCatalog.MaxDurability(10312876)!=0)throw new InvalidOperationException("Original ore container and capacity");
var refinedCap=(long)typeof(CharStore).GetMethod("StackCapacity",BindingFlags.Static|BindingFlags.NonPublic)!.Invoke(null,[10158964L])!;
if(refinedCap!=int.MaxValue||CharStore.CategoryRange(10158964).Start!=121||CharStore.SeparateCopies(10158964)||RepairCatalog.MaxDurability(10158964)!=0)throw new InvalidOperationException("Original refined stone container and capacity");
var cases=new List<object>();int commits=0,sendFaults=0;
async Task Case(string name,byte[] buy,bool ok,int ownerBought=0,int siblingBought=0,int ownerSold=0,int siblingSold=0,string? date=null,bool open=true,ushort queryOp=707,uint queryNpc=609,bool authed=true,bool stale=false,bool staleFixed=false,bool staleWindow=false,bool fault=false,int failAfter=-1,Action<JsonObject>? edit=null,int denyFrames=3,int successFrames=2){
    Seed(sibling,90,5936,siblingSold,siblingBought,date);
    var seed=Seed(role,90,5936,ownerSold,ownerBought,date,edit);
    var game=new GameServer(config,store,log,new AuthPending());using var stream=new FaultStream(-1);
    var actor=Session(stream,authed?seed:null,authed);
    if(authed)register.Invoke(game,[actor]);
    var before=Snapshot();string raw=Physical();long rev=Revision();
    byte[][] queryFrames=open?await Dispatch(game,actor,stream,queryOp,Npc(queryNpc)):[];
    if(Physical()!=raw)throw new InvalidOperationException("Source query changed physical state "+name);
    if(stale){
        var state=JsonNode.Parse(seed.StateJson)!.AsObject();state["gold"]=50_000_001;
        if(commit.Invoke(store,[seed,state.ToJsonString(),seed.Level])==null)throw new InvalidOperationException("Actual source fresh physical row fixture");
        before=Snapshot();raw=Physical();rev=Revision();
    }
    if(staleFixed){
        foreach(long count in new[]{21L,20L}){
            var peer=store.FindCharacter(sibling.Id)!;var state=JsonNode.Parse(peer.StateJson)!.AsObject();
            var slot=state["inventory"]!.AsArray().Select(x=>x!.AsArray()).Single(x=>x[0]!.GetValue<int>()==363);
            slot[2]=count;
            if(commit.Invoke(store,[peer,state.ToJsonString(),peer.Level])==null)throw new InvalidOperationException("Source hidden pool token fixture");
        }
        var current=store.FindCharacter(role.Id)!;
        if(current.StateJson!=seed.StateJson||current.FixedMaterialRevision==seed.FixedMaterialRevision)throw new InvalidOperationException("Actual source stale same-value authority");
        before=Snapshot();raw=Physical();rev=Revision();
    }
    if(staleWindow){
        var table=typeof(GameServer).GetField("_terraniumWindows",Private)!.GetValue(game)!;var ty=table.GetType();
        ty.GetMethod("Remove",[typeof(GameSession)])!.Invoke(table,[actor]);var winType=ty.GetGenericArguments()[1];
        var window=Activator.CreateInstance(winType,BindingFlags.Instance|BindingFlags.Public|BindingFlags.NonPublic,null,[seed.Id,seed.AccountId,queryNpc,yesterday],null)!;
        ty.GetMethod("Add",[typeof(GameSession),winType])!.Invoke(table,[actor,window]);
    }
    if(failAfter>=0)stream.FailAfter=stream.Attempts+failAfter;
    if(fault)Sql("CREATE TRIGGER terranium_buy_fault BEFORE UPDATE ON cn100_world FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='isolated terranium buy failure'");
    byte[][] frames;bool failed=false;
    try{try{frames=await Dispatch(game,actor,stream,21,buy);}catch(IOException)when(failAfter>=0){failed=true;frames=await Prefix(stream);}}
    finally{if(fault)Sql("DROP TRIGGER terranium_buy_fault");}
    if((failAfter>=0)!=failed||failed&&(frames.Length!=failAfter||!actor.TransportFailed))throw new InvalidOperationException("Source transport prefix "+name);
    if(ok){if(Revision()!=rev+1||failAfter<0&&(frames.Length!=successFrames||frames[0][16]!=1||frames.Skip(1).Any(f=>BitConverter.ToUInt16(f,1)!=14)))throw new InvalidOperationException("Source purchase failed "+name);commits++;}
    else if(Physical()!=raw||frames.Length!=denyFrames||frames[0][16]!=0)throw new InvalidOperationException("Original denied purchase changed state/frames "+name);
    if(failed)sendFaults++;
    cases.Add(new{Name=name,Body=buy,Before=before,After=Snapshot(),Selected=authed?seed:null,SelectedFixedRevision=seed.FixedMaterialRevision,Frames=frames,QueryFrames=queryFrames,QueryOp=queryOp,Npc=queryNpc,Open=open,Authed=authed,Committed=ok,SaveFault=fault,FailAfter=failAfter,StaleWindow=staleWindow,StaleFixed=staleFixed,Now=DateTimeOffset.UtcNow.ToUnixTimeSeconds()});
}
await Case("one-gold-price",Purchase(1),true);
await Case("three-truncated-price",Purchase(3),true,queryOp:885);
await Case("exact-wallet-zero",Purchase(2),true,edit:s=>s["gold"]=16664);
await Case("insufficient-gold",Purchase(2),false,edit:s=>s["gold"]=16663);
await Case("maximum-day-buy",Purchase(2800),true);
await Case("over-maximum",Purchase(2801),false);
await Case("account-shared-cap",Purchase(1),true,ownerBought:2000,siblingBought:799,ownerSold:20,siblingSold:10,date:today);
await Case("account-over-cap",Purchase(2),false,ownerBought:2000,siblingBought:799,date:today);
await Case("account-legacy-sold-over-cap-rejects-buy",Purchase(1),false,ownerSold:80,siblingSold:1,date:today);
await Case("new-day-resets-bought",Purchase(2800),true,ownerBought:2800,siblingBought:2800,ownerSold:80,siblingSold:80,date:yesterday);
await Case("same-day-preserves-sold",Purchase(5),true,ownerBought:6,siblingBought:7,ownerSold:40,siblingSold:30,date:today);
await Case("zero-qty",Purchase(0),false);
await Case("unsigned-max",Purchase(uint.MaxValue),false);
await Case("wrong-shop",Purchase(1,shop:0),false);
await Case("wrong-npc",Purchase(1,npc:476),false);
await Case("no-window",Purchase(1),false,open:false);
await Case("previous-day-window",Purchase(1),false,staleWindow:true);
await Case("wrong-body-length",Purchase(1)[..^1],false);
await Case("wrong-raw-mode",Purchase(1,mode:0),false);
await Case("unsupported-mode2-no-ore",Purchase(1,mode:2),false);
await Case("wrong-refined-mode",Purchase(1,mode:1,item:10158964),false);
await Case("locked-existing-stone",Purchase(1),false,edit:s=>s["sort_lock"]=new JsonObject{["122"]=false});
await Case("bad-stone-position",Purchase(1),false,edit:s=>((JsonArray)s["inventory"]!).Add(new JsonArray(67,10158700,10)));
void Full(JsonObject s,bool existing=false){s["inventory"]=new JsonArray(Enumerable.Range(121,32).Select(i=>(JsonNode)new JsonArray(i,existing&&i==130?10158700:3038,1)).Concat(new JsonNode[]{new JsonArray(363,3033,20),new JsonArray(367,3037,30)}).ToArray());}
await Case("full-material-bag",Purchase(1),false,edit:s=>Full(s));
await Case("full-bag-existing-stack",Purchase(1),true,edit:s=>Full(s,true));
await Case("expanded-material-bag",Purchase(1),true,edit:s=>{Full(s);s["inventory_expansion_stage"]=1;});
await Case("locked-empty-position-skipped",Purchase(2),true,edit:s=>{s["inventory"]=new JsonArray(new JsonArray(65,3038,1),new JsonArray(363,3033,20),new JsonArray(367,3037,30));s["equipment_lock"]=new JsonObject{["121"]=null};});
await Case("first-stack-overflow-skip-next",Purchase(2),true,edit:s=>((JsonArray)((JsonArray)s["inventory"]!)[1]!)[2]=int.MaxValue);
await Case("overflowed-stacks-new-slot",Purchase(2),true,edit:s=>{((JsonArray)((JsonArray)s["inventory"]!)[1]!)[2]=int.MaxValue;((JsonArray)((JsonArray)s["inventory"]!)[2]!)[2]=int.MaxValue;});
await Case("new-position-metadata-cleanup",Purchase(1),true,edit:s=>{
    s["inventory"]=new JsonArray(new JsonArray(65,3038,1),new JsonArray(363,3033,20),new JsonArray(367,3037,30));
    s["durability"]=new JsonObject{["121"]=5,["123"]=7,["124"]=8};
    s["equipment_craft"]=new JsonObject{["121"]=JsonSerializer.SerializeToNode(new CharStore.CraftState(10158700))};
    s["change_ability"]=new JsonObject{["121"]=new JsonArray(10158700,5)};
});
await Case("bare-ack-versus-craft-notify",Purchase(1),true,edit:s=>{
    s["equipment_craft"]=new JsonObject{["121"]=JsonSerializer.SerializeToNode(new CharStore.CraftState(10158700,Upgrade:5))};
});
await Case("duplicate-unrelated-bag-position",Purchase(1),false,edit:s=>((JsonArray)s["inventory"]!).Add(new JsonArray(65,3038,1)));
await Case("old-selected-raw",Purchase(1),false,stale:true);
await Case("old-selected-same-value-fixed-token",Purchase(1),false,staleFixed:true);
await Case("world-save-fault",Purchase(1),false,fault:true);
await Case("ack-send-fault",Purchase(1),true,failAfter:0);
await Case("delta-send-fault",Purchase(1),true,failAfter:1);
await Case("unauth",Purchase(1),false,authed:false,denyFrames:1);

// F236 uses the original source ore material; reverse consumption and
// simultaneous output/inputs are asserted against original physical state.
void Ore(JsonObject s,int qty=10,int slot=123){
    var inv=(JsonArray)s["inventory"]!;int at=0;
    while(at<inv.Count&&inv[at]![0]!.GetValue<int>()<slot)at++;
    inv.Insert(at,new JsonArray(slot,10312876,qty));
}
byte[] Exchange(uint qty)=>Purchase(qty,mode:2);
await Case("ore-partial",Exchange(3),true,edit:s=>Ore(s),successFrames:3);
await Case("ore-exact-slot",Exchange(3),true,edit:s=>Ore(s,3),successFrames:3);
await Case("ore-reverse-stacks",Exchange(4),true,edit:s=>{Ore(s,2,123);Ore(s,3,124);},successFrames:4);
await Case("ore-full-reuses-consumed-slot",Exchange(2),true,edit:s=>{Full(s);((JsonArray)s["inventory"]!)[0]=new JsonArray(121,10312876,2);});
await Case("ore-absent",Exchange(1),false);
await Case("ore-insufficient",Exchange(3),false,edit:s=>Ore(s,2));
await Case("ore-locked-any-stack",Exchange(1),false,edit:s=>{Ore(s,5,123);Ore(s,5,124);s["inventory_locks"]=new JsonObject{["124"]=false};});
await Case("ore-wrong-material-position",Exchange(1),false,edit:s=>Ore(s,5,66));
await Case("ore-locked-output",Exchange(1),false,edit:s=>{Ore(s);s["sort_lock"]=new JsonObject{["122"]=false};});
await Case("ore-full-bag-partial-no-space",Exchange(3),false,edit:s=>{Full(s);((JsonArray)s["inventory"]!)[0]=new JsonArray(121,10312876,5);});
await Case("ore-zero",Exchange(0),false,edit:s=>Ore(s));
await Case("ore-above-cap",Exchange(2801),false,edit:s=>Ore(s,2801));
await Case("ore-daily-max",Exchange(2800),true,edit:s=>Ore(s,2800),successFrames:3);
await Case("ore-shared-cap",Exchange(2),true,ownerBought:2000,siblingBought:798,date:today,edit:s=>Ore(s,3),successFrames:3);
await Case("ore-shared-cap-denied",Exchange(3),false,ownerBought:2000,siblingBought:798,date:today,edit:s=>Ore(s,3));
await Case("ore-legacy-sale-cap-denied",Exchange(1),false,ownerSold:80,siblingSold:1,date:today,edit:s=>Ore(s));
await Case("ore-stale-raw",Exchange(1),false,stale:true,edit:s=>Ore(s));
await Case("ore-stale-hidden-token",Exchange(1),false,staleFixed:true,edit:s=>Ore(s));
await Case("ore-world-fault",Exchange(1),false,fault:true,edit:s=>Ore(s));
await Case("ore-ack-send-fault",Exchange(1),true,failAfter:0,edit:s=>Ore(s),successFrames:3);
await Case("ore-second-delta-send-fault",Exchange(1),true,failAfter:2,edit:s=>Ore(s),successFrames:3);
await Case("ore-consumed-slot-clears-metadata",Exchange(2),true,edit:s=>{
    Ore(s,2);
    s["durability"]=new JsonObject{["121"]=11,["123"]=5,["124"]=7,["125"]=8};
    s["equipment_craft"]=new JsonObject{["123"]=JsonSerializer.SerializeToNode(new CharStore.CraftState(10312876))};
    s["change_ability"]=new JsonObject{["123"]=new JsonArray(10312876,5)};
},successFrames:3);

// F238 source mode0 consumes ten raw stones per output; it never reserves,
// resets, or increments the raw buy counters, even with exhausted old quotas.
byte[] Refine(uint qty)=>Purchase(qty,mode:0,item:10158964);
void Refined(JsonObject s,int qty=7,int slot=123){
    var inv=(JsonArray)s["inventory"]!;int at=0;
    while(at<inv.Count&&inv[at]![0]!.GetValue<int>()<slot)at++;
    inv.Insert(at,new JsonArray(slot,10158964,qty));
}
await Case("refine-one",Refine(1),true,successFrames:3);
await Case("refine-existing-stack",Refine(2),true,edit:s=>Refined(s),successFrames:4);
await Case("refine-single-full",Refine(1),true,edit:s=>s["inventory"]=new JsonArray(new JsonArray(121,10158700,10),new JsonArray(363,3033,20),new JsonArray(367,3037,30)));
await Case("refine-insufficient",Refine(9),false);
await Case("refine-zero",Refine(0),false);
await Case("refine-multiplication-overflow",Refine((uint)(int.MaxValue/10)+1),false);
await Case("refine-max-valid",Refine((uint)(int.MaxValue/10)),true,edit:s=>s["inventory"]=new JsonArray(new JsonArray(121,10158700,int.MaxValue),new JsonArray(363,3033,20),new JsonArray(367,3037,30)),successFrames:3);
await Case("refine-unsigned-max",Refine(uint.MaxValue),false);
await Case("refine-wrong-mode2",Purchase(1,mode:2,item:10158964),false);
await Case("refine-locked-input",Refine(1),false,edit:s=>s["sort_lock"]=new JsonObject{["122"]=false});
await Case("refine-locked-output",Refine(1),false,edit:s=>{Refined(s);s["equipment_lock"]=new JsonObject{["123"]=null};});
await Case("refine-wrong-input-position",Refine(1),false,edit:s=>((JsonArray)s["inventory"]!).Insert(1,new JsonArray(66,10158700,10)));
await Case("refine-wrong-output-position",Refine(1),false,edit:s=>Refined(s,5,66));
await Case("refine-full-reuses-consumed-slot",Refine(1),true,edit:s=>{Full(s);((JsonArray)s["inventory"]!)[0]=new JsonArray(121,10158700,10);});
await Case("refine-full-partial-no-space",Refine(1),false,edit:s=>{Full(s);((JsonArray)s["inventory"]!)[0]=new JsonArray(121,10158700,11);});
await Case("refine-exhausted-raw-quota",Refine(1),true,ownerBought:2000,siblingBought:800,ownerSold:40,siblingSold:40,date:today,successFrames:3);
await Case("refine-legacy-overquota",Refine(1),true,ownerBought:2800,siblingBought:2800,ownerSold:80,siblingSold:80,date:today,successFrames:3);
await Case("refine-prior-day-unchanged",Refine(1),true,ownerBought:2800,siblingBought:2800,ownerSold:80,siblingSold:80,date:yesterday,successFrames:3);
await Case("refine-stale-raw",Refine(1),false,stale:true);
await Case("refine-stale-fixed-token",Refine(1),false,staleFixed:true);
await Case("refine-world-save-fault",Refine(1),false,fault:true);
await Case("refine-ack-send-fault",Refine(1),true,failAfter:0,successFrames:3);
await Case("refine-second-delta-fault",Refine(1),true,failAfter:2,successFrames:3);
await Case("refine-consumed-metadata-cleanup",Refine(1),true,edit:s=>{
    s["durability"]=new JsonObject{["121"]=11,["122"]=5,["124"]=7,["125"]=8};
    s["equipment_craft"]=new JsonObject{["122"]=JsonSerializer.SerializeToNode(new CharStore.CraftState(10158700))};
    s["change_ability"]=new JsonObject{["122"]=new JsonArray(10158700,5)};
},successFrames:3);
await Case("refine-overflow-existing-stack",Refine(1),true,edit:s=>Refined(s,int.MaxValue),successFrames:3);

// Real C4/C36/C707/C885 + two same-account roles. Source network scene
// synchronization is a separate receipt, exactly as verified for F239.
Seed(sibling,90,5936,0,0,today,s=>Ore(s,1000));Seed(role,90,5936,0,0,today,s=>Ore(s,1000));
var warmGame=new GameServer(config,store,log,new AuthPending());
for(byte i=0;i<2;i++)using(var w=new MemoryStream()){
    var warm=Session(w,null,true,"CharacterList");var f=await Dispatch(warmGame,warm,w,4,[i,0]);
    if(warm.Selected?.Id!=(i==0?role.Id:sibling.Id)||!f.Any(v=>v[0]==1&&BitConverter.ToUInt16(v,1)==4&&v[16]==1))throw new InvalidOperationException("Original warm C4");
    await Dispatch(warmGame,warm,w,7,[]);
}
var initial=Snapshot();long tcpNow=DateTimeOffset.UtcNow.ToUnixTimeSeconds();
var server=new GameServer(config,store,log,new AuthPending());using var wire1=new MemoryStream();using var wire2=new MemoryStream();var first=Session(wire1,null,true,"CharacterList");var second=Session(wire2,null,true,"CharacterList");
byte[] Area(uint town,byte area,ushort x,ushort y){var b=new byte[20];BitConverter.GetBytes(town).CopyTo(b,0);b[4]=area;BitConverter.GetBytes(x).CopyTo(b,5);BitConverter.GetBytes(y).CopyTo(b,7);b[9]=5;return b;}
async Task Select(GameSession actor,MemoryStream wire,byte index){var f=await Dispatch(server,actor,wire,4,[index,0]);if(actor.Selected?.Id!=(index==0?role.Id:sibling.Id)||!f.Any(v=>v[0]==1&&BitConverter.ToUInt16(v,1)==4&&v[16]==1))throw new InvalidOperationException("Actual original C4");}
var syncTown=typeof(GameServer).GetMethod("SyncTownPresenceAsync",Private)!;
async Task Sync(GameSession actor,ushort op,byte[] body)=>await(Task)syncTown.Invoke(server,[actor,op,body,false])!;
void Clear(MemoryStream wire){wire.SetLength(0);wire.Position=0;}
await Select(first,wire1,0);await Sync(first,4,[0,0]);Clear(wire1);
await Select(second,wire2,1);await Sync(second,4,[1,0]);Clear(wire2);
var tcp=new List<object>();
async Task Step(string peer,GameSession actor,MemoryStream wire,ushort op,byte[] body,bool compare=true){
    var pending=await Prefix(wire);Clear(wire);
    var before=Snapshot();await Dispatch(server,actor,wire,op,body);await Sync(actor,op,body);
    var frames=await Prefix(wire);Clear(wire);
    if(op==36){if(actor.Town!=BitConverter.ToUInt32(body)||actor.Area!=body[4])throw new InvalidOperationException("Actual original C36");frames=[];}
    tcp.Add(new{Peer=peer,Opcode=op,Body=body,Pending=pending,Frames=frames,Before=before,After=Snapshot(),Compare=compare});
}
await Step("First",first,wire1,21,Purchase(1));
await Step("First",first,wire1,36,Area(54,0,863,82),false);
await Step("Second",second,wire2,36,Area(54,1,863,82),false);
await Step("First",first,wire1,707,Npc(609));
await Step("First",first,wire1,21,Purchase(2000));
await Step("Second",second,wire2,885,Npc(609));
await Step("Second",second,wire2,21,Exchange(600));
if(store.TerraniumUsage(store.FindCharacter(role.Id)!).Bought!=2600)throw new InvalidOperationException("Actual mixed gold and ore buy share the account limit");
await Dispatch(server,second,wire2,7,[]);await Sync(second,7,[]);await Select(second,wire2,1);await Sync(second,4,[1,0]);Clear(wire2);
await Step("RelogSecond",second,wire2,21,Exchange(1));
await Step("Second",second,wire2,36,Area(54,1,863,82),false);
await Step("Second",second,wire2,885,Npc(609));
await Step("First",first,wire1,707,Npc(609));
await Step("First",first,wire1,21,Refine(2));
if(store.TerraniumUsage(store.FindCharacter(role.Id)!).Bought!=2600)throw new InvalidOperationException("Actual mode0 does not count towards raw purchase quota");
await Dispatch(server,first,wire1,7,[]);await Sync(first,7,[]);await Select(first,wire1,0);await Sync(first,4,[0,0]);Clear(wire1);
await Step("Relog",first,wire1,21,Refine(1));
await Step("First",first,wire1,36,Area(54,0,863,82),false);
await Step("First",first,wire1,707,Npc(609));
var racePending=new[]{await Prefix(wire1),await Prefix(wire2)};Clear(wire1);Clear(wire2);
var beforeConcurrent=Snapshot();
var race=await Task.WhenAll(Task.Run(()=>Dispatch(server,first,wire1,21,Purchase(200))),Task.Run(()=>Dispatch(server,second,wire2,21,Purchase(200))));
int wins=race.Count(f=>f.Length==2&&f[0][16]==1);
if(wins!=1||race.Count(f=>f.Length==3&&f[0][16]==0)!=1||store.TerraniumUsage(store.FindCharacter(role.Id)!).Bought!=2800)throw new InvalidOperationException("Actual original concurrent shared buy cap");
var afterConcurrent=Snapshot();Clear(wire1);Clear(wire2);
await Step("First",first,wire1,707,Npc(609),false);
await Step("First",first,wire1,21,Purchase(1),false);
await Dispatch(server,first,wire1,7,[]);await Sync(first,7,[]);await Select(first,wire1,0);await Sync(first,4,[0,0]);Clear(wire1);
await Step("Relog",first,wire1,21,Purchase(1),false);
await Step("First",first,wire1,36,Area(54,0,863,82),false);
await Step("First",first,wire1,707,Npc(609),false);
await Step("First",first,wire1,21,Exchange(1),false);
// F009 is a separate real connection. Original window authority disappears
// on every C4/C36/C37 and every C707/C885, even an invalid command.
await Dispatch(server,first,wire1,7,[]);await Sync(first,7,[]);
await Dispatch(server,second,wire2,7,[]);await Sync(second,7,[]);
Seed(sibling,90,5936,0,0,today,s=>Ore(s,10));Seed(role,90,5936,0,0,today,s=>Ore(s,10));
var windowWarm=new GameServer(config,store,log,new AuthPending());
for(byte i=0;i<2;i++)using(var w=new MemoryStream()){
    var actor=Session(w,null,true,"CharacterList");
    var f=await Dispatch(windowWarm,actor,w,4,[i,0]);
    if(actor.Selected?.Id!=(i==0?role.Id:sibling.Id)||!f.Any(x=>x[0]==1&&BitConverter.ToUInt16(x,1)==4&&x[16]==1))throw new InvalidOperationException("Original F009 warm role");
    await Dispatch(windowWarm,actor,w,7,[]);
}
var windowInitial=Snapshot();long windowNow=DateTimeOffset.UtcNow.ToUnixTimeSeconds();
var windowHost=new GameServer(config,store,log,new AuthPending());using var windowWire=new MemoryStream();
var windowActor=Session(windowWire,null,true,"CharacterList");
var windowSelect=await Dispatch(windowHost,windowActor,windowWire,4,[0,0]);
if(windowActor.Selected?.Id!=role.Id||!windowSelect.Any(x=>x[0]==1&&BitConverter.ToUInt16(x,1)==4&&x[16]==1))throw new InvalidOperationException("Original F009 selected first role");
async Task WindowSync(ushort op,byte[] body)=>await(Task)syncTown.Invoke(windowHost,[windowActor,op,body,false])!;
await WindowSync(4,[0,0]);Clear(windowWire);
byte[] WindowSale(ushort slot){var b=new List<byte>();Wire.PutU32(b,609);Wire.PutU32(b,uint.MaxValue);b.Add(1);b.Add(0);Wire.PutU16(b,slot);Wire.PutU32(b,1);Wire.PutU32(b,(uint)(slot+1)*2);return b.ToArray();}
var windowSteps=new List<object>();int windowCommits=0,ordinaryRejects=0;
async Task WindowStep(ushort op,byte[] body,string kind){
    var pending=await Prefix(windowWire);Clear(windowWire);
    var before=Snapshot();var raw=Physical();var rev=Revision();
    await Dispatch(windowHost,windowActor,windowWire,op,body);await WindowSync(op,body);
    var frames=await Prefix(windowWire);Clear(windowWire);
    bool Ack(byte value,byte code=0)=>frames.Length>0&&frames[0][0]==1&&BitConverter.ToUInt16(frames[0],1)==op&&frames[0][16]==value&&(value==1||frames[0].AsSpan(16).SequenceEqual(new byte[]{0,code,0}));
    if(kind=="move"){
        if(windowActor.Town!=BitConverter.ToUInt32(body)||windowActor.Area!=body[4]||windowActor.X!=BitConverter.ToUInt16(body,5)||windowActor.Y!=BitConverter.ToUInt16(body,7))throw new InvalidOperationException("Original F009 area movement");
    }else if(kind=="switch"){
        if(windowActor.Selected?.Id!=sibling.Id||!frames.Any(x=>x[0]==1&&BitConverter.ToUInt16(x,1)==4&&x[16]==1))throw new InvalidOperationException("Actual direct same-socket C4 to sibling");
    }else if(kind=="commit"){
        if(!Ack(1)||Revision()!=rev+1)throw new InvalidOperationException("Original F009 successful mutation");windowCommits++;
    }else{
        if(Physical()!=raw)throw new InvalidOperationException("Original F009 window/check changed physical state");
        if(kind=="silent"&&frames.Length!=0||kind=="open"&&(!Ack(1)||frames.Length!=1)||kind=="deny4"&&(!Ack(0,4)||frames.Length!=3)||kind=="deny20"&&(!Ack(0,20)||frames.Length!=1)||kind=="sale-deny20"&&(!Ack(0,20)||frames.Length!=3)||(kind is "ordinary-reject" or "ordinary-gap")&&(!Ack(0,4)||frames.Length!=1))throw new InvalidOperationException("Original F009 window response "+kind+" C"+op);
    }
    if(kind=="ordinary-reject")ordinaryRejects++;
    windowSteps.Add(new{Opcode=op,Body=body,Kind=kind,Pending=pending,Frames=frames,Before=before,After=Snapshot()});
}
await WindowStep(36,Area(54,0,863,82),"move");
await WindowStep(707,Npc(609),"open");
await WindowStep(21,Purchase(1),"commit");
await WindowStep(37,[],"deny20");
await WindowStep(21,Purchase(1),"deny4");
await WindowStep(707,Npc(609),"open");
await WindowStep(707,[1,2,3],"silent");
await WindowStep(21,Purchase(1),"deny4");
await WindowStep(885,Npc(609),"open");
await WindowStep(885,Npc(999),"silent");
await WindowStep(21,Purchase(1),"deny4");
await WindowStep(707,Npc(609),"open");
await WindowStep(4,[255,255],"deny20");
await WindowStep(21,Purchase(1),"deny4");
await WindowStep(707,Npc(609),"open");
await WindowStep(36,Area(54,0,200,82),"move");
await WindowStep(21,Purchase(1),"deny4");
await WindowStep(36,Area(54,0,863,82),"move");
await WindowStep(21,Purchase(1),"deny4");
await WindowStep(707,Npc(609),"open");
// The pinned ordinary source rejects every non-17-byte and nonzero-mode
// request with its bare Fail4. None can acquire/consume the Terranium window.
await WindowStep(21,[],"ordinary-reject");
await WindowStep(21,[1,2,3],"ordinary-reject");
await WindowStep(21,Purchase(1,item:uint.MaxValue,mode:0)[..^1],"ordinary-reject");
await WindowStep(21,[..Purchase(1,item:uint.MaxValue,mode:0),0],"ordinary-reject");
await WindowStep(21,Purchase(1,item:uint.MaxValue),"ordinary-reject");
await WindowStep(21,Purchase(1,item:uint.MaxValue,mode:2),"ordinary-reject");
await WindowStep(21,Purchase(1,item:uint.MaxValue,mode:255),"ordinary-reject");
// The legally shaped unknown ordinary mode0 remains its own deferred route;
// original rejection is captured, not falsely called native parity.
await WindowStep(21,Purchase(1,item:uint.MaxValue,mode:0),"ordinary-gap");
// A recognized raw item with malformed length/mode must keep its original
// Terranium feedback, not the new ordinary bare rejection.
await WindowStep(21,Purchase(1)[..^1],"deny4");
await WindowStep(21,Purchase(1,mode:0),"deny4");
await WindowStep(21,Purchase(1),"commit");
await WindowStep(707,Npc(609),"open");
await WindowStep(4,[1,0],"switch");
await WindowStep(36,Area(54,0,863,82),"move");
await WindowStep(21,Exchange(1),"deny4");
await WindowStep(707,Npc(609),"open");
await WindowStep(21,Exchange(1),"commit");
await WindowStep(885,Npc(609),"open");
await WindowStep(22,WindowSale(121),"commit");
await WindowStep(707,Npc(609),"open");
await WindowStep(36,Area(54,0,863,82),"move");
await WindowStep(22,WindowSale(121),"sale-deny20");
if(windowSteps.Count!=42||windowCommits!=4||ordinaryRejects!=7)throw new InvalidOperationException("F009 matrix count");
File.WriteAllBytes(args[0],JsonSerializer.SerializeToUtf8Bytes(new{SourceCommit=source,RustCommit=rust,Cases=cases,Commits=commits,SendFaults=sendFaults,TcpInitial=initial,TcpNow=tcpNow,Tcp=tcp,BeforeConcurrent=beforeConcurrent,AfterConcurrent=afterConcurrent,RacePending=racePending,Race=race,Today=today,Capacity=cap,OreCapacity=oreCap,RefinedCapacity=refinedCap,WindowInitial=windowInitial,WindowNow=windowNow,WindowSteps=windowSteps,WindowCommits=windowCommits,OrdinaryRejects=ordinaryRejects}));
Console.WriteLine($"CSHARP_TERRANIUM_GOLD_BUY_PASS cases={cases.Count} commits={commits} sendFaults={sendFaults} tcp={tcp.Count} raceWins={wins} ore=22 mixed=1 refined=25 window=42 windowCommits=4 ordinaryRejects=7 ordinaryGap=1");
sealed class FaultStream(int failAfter):MemoryStream{
    public int Attempts;public int FailAfter=failAfter;
    public override ValueTask WriteAsync(ReadOnlyMemory<byte> buffer,CancellationToken token=default){if(Attempts++==FailAfter)throw new IOException("Terranium purchase source send fault");return base.WriteAsync(buffer,token);}
}
