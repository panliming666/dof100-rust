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
const string owner="terranium_sale_owner";
if(store.Counts()!=(0,0)||!store.CreateAccount(owner,"economy-test-only"))throw new InvalidOperationException("Fresh source DB");
var role=store.CreateCharacter(owner,"时空石主角色",0,0,0)!;
var sibling=store.CreateCharacter(owner,"时空石旁角色",0,1,0)!;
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
    state["tutorial_finished"]=true;state["accepted_quests"]=new JsonArray();state["completed_quests"]=quest==0?new JsonArray():new JsonArray(quest);state["gold"]=500;state["level"]=level;state["exp"]=CharStore.TotalExpForLevel(level);
    state["inventory"]=new JsonArray(new JsonArray(65,3038,5),new JsonArray(121,10158700,80),new JsonArray(122,10158700,5),new JsonArray(363,3033,20),new JsonArray(367,3037,30));
    if(date!=null){state["earring_trade_day"]=date;state["earring_trade_count"]=bought;state["terranium_sale_count"]=sold;}
    edit?.Invoke(state);
    return (CharRow?)commit.Invoke(store,[store.FindCharacter(target.Id)!,state.ToJsonString(),level])??throw new InvalidOperationException("Source seed");
}
byte[] Request(uint npc,uint shop,params (byte List,ushort Slot,uint Count,int Offset)[] lines){
    var b=new List<byte>();Wire.PutU32(b,npc);Wire.PutU32(b,shop);b.Add((byte)lines.Length);
    foreach(var l in lines){b.Add(l.List);Wire.PutU16(b,l.Slot);Wire.PutU32(b,l.Count);Wire.PutU32(b,unchecked((uint)(l.List+l.Slot+l.Count)*2+(uint)l.Offset));}
    return b.ToArray();
}
byte[] Sale(ushort slot,uint count=1,uint npc=609,uint shop=uint.MaxValue)=>Request(npc,shop,(0,slot,count,0));
byte[] Npc(uint npc)=>BitConverter.GetBytes(npc);
GameSession Session(Stream stream,CharRow? selected,bool authed=true,string phase="Town",uint town=54,uint area=0,int x=863,int y=82)=>new(){Authed=authed,Account=authed?owner:null,Selected=selected,Roster=authed?store.ListCharacters(owner):[],Phase=phase,Town=town,Area=area,X=x,Y=y,Stream=stream,Perks=SoloPerks.Legacy,GamePort=10019,IsLoopback=true};
async Task<byte[][]> Dispatch(GameServer host,GameSession session,MemoryStream stream,ushort op,byte[] body){
    stream.SetLength(0);stream.Position=0;
    await(Task)core.Invoke(host,[stream,session,"terranium-sale-source",op,body,null,null])!;
    using var capture=new MemoryStream(stream.ToArray(),writable:false);
    var frames=new List<byte[]>();while(capture.Position<capture.Length)frames.Add(await Wire.ReadServerFrameAsync(capture,CancellationToken.None));return frames.ToArray();
}
async Task<byte[][]> Prefix(MemoryStream stream){using var capture=new MemoryStream(stream.ToArray(),writable:false);var frames=new List<byte[]>();while(capture.Position<capture.Length)frames.Add(await Wire.ReadServerFrameAsync(capture,CancellationToken.None));return frames.ToArray();}


var cases=new List<object>();int commits=0,sendFaults=0;
async Task Case(string name,byte[] sale,bool ok,uint npc=609,int level=90,uint quest=5936,uint town=54,uint area=0,int x=863,int y=82,int ownerSold=0,int siblingSold=0,int ownerBought=0,int siblingBought=0,string? date=null,ushort queryOp=707,byte[]? queryBody=null,bool open=true,bool authed=true,string phase="Town",Action<JsonObject>? edit=null,bool saveFault=false,int failAfter=-1,bool staleWindow=false,int denyFrames=3,bool staleFresh=false,bool invalidateWindow=false){
    var other=Seed(sibling,90,5936,siblingSold,siblingBought,date);
    var seed=Seed(role,level,quest,ownerSold,ownerBought,date,edit);
    var host=new GameServer(config,store,log,new AuthPending());using var stream=new FaultStream(-1);
    var actor=Session(stream,authed?seed:null,authed,phase,town,area,x,y);
    if(authed)register.Invoke(host,[actor]);
    var before=Snapshot();string raw=Physical();long rev=Revision();
    byte[] request=queryBody??Npc(npc);byte[][] queryFrames=open?await Dispatch(host,actor,stream,queryOp,request):[];
    if(Physical()!=raw)throw new InvalidOperationException("Source read query changed physical state "+name);
    byte[][] clearFrames=invalidateWindow?await Dispatch(host,actor,stream,885,Npc(123)):[];
    if(Physical()!=raw)throw new InvalidOperationException("Source invalidating query changed physical state "+name);
    if(staleFresh){
        var changed=JsonNode.Parse(seed.StateJson)!.AsObject();changed["accepted_quests"]=new JsonArray(3181);changed["gold"]=701;
        if(commit.Invoke(store,[seed,changed.ToJsonString(),level])==null)throw new InvalidOperationException("Source fresh physical change");
        before=Snapshot();raw=Physical();rev=Revision();
    }
    if(staleWindow){
        // Original production window is first obtained by C707. An injected
        // prior-day window models the elapsed boundary without waiting a day.
        var table=typeof(GameServer).GetField("_terraniumWindows",Private)!.GetValue(host)!;
        var ty=table.GetType();ty.GetMethod("Remove",[typeof(GameSession)])!.Invoke(table,[actor]);
        var windowType=ty.GetGenericArguments()[1];
        var window=Activator.CreateInstance(windowType,BindingFlags.Instance|BindingFlags.Public|BindingFlags.NonPublic,null,[seed.Id,seed.AccountId,npc,yesterday],null)!;
        ty.GetMethod("Add",[typeof(GameSession),windowType])!.Invoke(table,[actor,window]);
    }
    if(failAfter>=0)stream.FailAfter=stream.Attempts+failAfter;
    if(saveFault)Sql("CREATE TRIGGER terranium_fault BEFORE UPDATE ON cn100_world FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='isolated terranium save failure'");
    byte[][] frames;bool failed=false;
    try{try{frames=await Dispatch(host,actor,stream,22,sale);}catch(IOException)when(failAfter>=0){failed=true;frames=await Prefix(stream);}}
    finally{if(saveFault)Sql("DROP TRIGGER terranium_fault");}
    if((failAfter>=0)!=failed||failed&&(frames.Length!=failAfter||!actor.TransportFailed))throw new InvalidOperationException("Source transport prefix "+name);
    if(ok){if(Revision()!=rev+1||failAfter<0&&(frames.Length!=2||frames[0][16]!=1))throw new InvalidOperationException("Source sale failed "+name);commits++;}
    else if(Physical()!=raw||frames.Length!=denyFrames||frames[0][16]!=0)throw new InvalidOperationException("Source denied sale changed state/frames "+name);
    if(staleFresh&&(!actor.AcceptedQuests.SequenceEqual(new uint[]{3181})||actor.Selected==seed))throw new InvalidOperationException("Source fresh sale cache did not adopt accepted role");
    if(failed)sendFaults++;
    cases.Add(new{Name=name,Body=sale,Before=before,After=Snapshot(),Selected=authed?seed:null,Frames=frames,QueryFrames=queryFrames,QueryOp=queryOp,QueryBody=request,ClearFrames=clearFrames,InvalidateWindow=invalidateWindow,Open=open,Authed=authed,Phase=phase,Town=town,Area=area,X=x,Y=y,Committed=ok,SaveFault=saveFault,FailAfter=failAfter,StaleWindow=staleWindow,StaleFresh=staleFresh,Now=DateTimeOffset.UtcNow.ToUnixTimeSeconds()});
}
await Case("original-609-707",Sale(121,5),true,ownerBought:20,siblingBought:30,date:today);
await Case("original-476-885",Sale(121,5,476),true,npc:476,level:87,quest:4840,town:31,area:3,x:873,y:200,queryOp:885);
await Case("original-100000270-707",Sale(121,5,100000270),true,npc:100000270,level:93,quest:6201,town:60,area:1,x:1030,y:190);
await Case("original-100000270-alt-quest",Sale(121,5,100000270),true,npc:100000270,level:93,quest:6212,town:60,area:1,x:1030,y:190,queryOp:885);
await Case("inclusive-coordinate-edge",Sale(121),true,x:1043,y:212);
await Case("outside-coordinate",Sale(121),false,x:1044);
await Case("outside-y",Sale(121),false,y:213);
await Case("wrong-level",Sale(121),false,level:89);
await Case("missing-quest",Sale(121),false,quest:0);
await Case("wrong-town",Sale(121),false,town:31);
await Case("wrong-area",Sale(121),false,area:2);
await Case("dungeon-phase",Sale(121),false,phase:"Dungeon");
await Case("unknown-npc-query",Sale(121),false,queryBody:Npc(123));
await Case("query-bad-length",Sale(121),false,queryBody:[609%256,2,0]);
await Case("no-window",Sale(121),false,open:false);
await Case("window-wrong-shop",Sale(121,1,609,0),false);
await Case("window-wrong-npc",Sale(121,1,476),false);
await Case("window-yesterday",Sale(121),false,staleWindow:true);
await Case("valid-query-then-unknown-invalidates",Sale(121),false,invalidateWindow:true);
await Case("fresh-owned-row-special-cache",Sale(121),true,staleFresh:true);
await Case("account-combined-cap",Sale(121,5),true,ownerSold:30,siblingSold:45,ownerBought:5,siblingBought:7,date:today);
await Case("account-cap-over",Sale(121,6),false,ownerSold:30,siblingSold:45,date:today);
await Case("account-legacy-bought-over-cap-rejects-sale",Sale(121,1),false,ownerBought:2800,siblingBought:1,date:today);
await Case("cross-day-budget-reset",Sale(121,80),true,ownerSold:79,siblingSold:80,ownerBought:2000,siblingBought:800,date:yesterday);
await Case("negative-prior-clamped",Sale(121,5),true,ownerSold:-10,siblingSold:-1,ownerBought:-2,siblingBought:-1,date:today);
await Case("max-prior-clamped",Sale(121),false,siblingSold:100,date:today);
await Case("wrong-item-mixed",Request(609,uint.MaxValue,(0,121,1,0),(0,65,1,0)),false);
await Case("quantity-too-large",Sale(121,81),false);
await Case("multiple-stone-slots",Request(609,uint.MaxValue,(0,121,2,0),(0,122,5,1)),true);
await Case("multiple-slots-over-quota",Request(609,uint.MaxValue,(0,121,78,0),(0,122,3,0)),false);
await Case("quantity-insufficient",Sale(122,6),false);
await Case("lock-false-member",Sale(121),false,edit:s=>s["inventory_locks"]=new JsonObject{["121"]=false});
await Case("wrong-material-slot",Sale(65),false,edit:s=>s["inventory"]=new JsonArray(new JsonArray(65,10158700,10),new JsonArray(363,3033,20),new JsonArray(367,3037,30)));
await Case("last-copy-attributes",Sale(122,5),true,edit:s=>{s["durability"]=new JsonObject{["122"]=5,["123"]=7,["121"]=4};s["equipment_craft"]=new JsonObject{["122"]=JsonSerializer.SerializeToNode(new CharStore.CraftState(10158700))};});
await Case("expanded-material-slot",Sale(176,5),true,edit:s=>{s["inventory_expansion_stage"]=3;((JsonArray)s["inventory"]!).Add(new JsonArray(176,10158700,5));});
await Case("locked-expansion",Sale(176),false,edit:s=>((JsonArray)s["inventory"]!).Add(new JsonArray(176,10158700,1)));
await Case("gold-overflow",Sale(121),false,edit:s=>s["gold"]=int.MaxValue-6665);
await Case("wrong-list",Request(609,uint.MaxValue,(2,121,1,0)),false,denyFrames:1);
await Case("duplicate-slot",Request(609,uint.MaxValue,(0,121,1,0),(0,121,1,0)),false,denyFrames:1);
await Case("world-save-failure",Sale(121),false,saveFault:true);
await Case("first-send-failure",Sale(121),true,failAfter:0);
await Case("second-send-failure",Sale(121),true,failAfter:1);
await Case("unauth",Sale(121),false,authed:false,denyFrames:1);

// True original C4/C36/C707 and second role's real C4. Warm both source
// daily sampled fields before capturing the replay's exact physical baseline.
Seed(sibling,90,5936,0,0,today);Seed(role,90,5936,0,0,today);
var warmGame=new GameServer(config,store,log,new AuthPending());
for(byte i=0;i<2;i++)using(var w=new MemoryStream()){
    var warm=Session(w,null,true,"CharacterList");var f=await Dispatch(warmGame,warm,w,4,[i,0]);
    if(warm.Selected?.Id!=(i==0?role.Id:sibling.Id)||!f.Any(v=>v[0]==1&&BitConverter.ToUInt16(v,1)==4&&v[16]==1))throw new InvalidOperationException("Original warm C4 "+i);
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
    // The original network loop completes scene synchronization separately.
    // Preserve any earlier cross-session frames as their own receipt, not
    // as if they were caused by the next sale.
    var pending=await Prefix(wire);Clear(wire);
    var before=Snapshot();await Dispatch(server,actor,wire,op,body);await Sync(actor,op,body);
    var frames=await Prefix(wire);Clear(wire);
    if(op==36){if(actor.Town!=BitConverter.ToUInt32(body)||actor.Area!=body[4])throw new InvalidOperationException("Original C36 location");frames=[];}
    tcp.Add(new{Peer=peer,Opcode=op,Body=body,Pending=pending,Frames=frames,Before=before,After=Snapshot(),Compare=compare});
}
await Step("First",first,wire1,22,Sale(121));
await Step("First",first,wire1,36,Area(54,0,863,82),false);
await Step("Second",second,wire2,36,Area(54,1,863,82),false);
await Step("First",first,wire1,707,Npc(609));
await Step("First",first,wire1,22,Sale(121,20));
await Step("Second",second,wire2,885,Npc(609));
await Step("Second",second,wire2,22,Sale(121,10));
await Step("First",first,wire1,707,Npc(609));
await Step("First",first,wire1,36,Area(54,0,863,82),false);
await Step("First",first,wire1,22,Sale(121,1));
await Step("First",first,wire1,707,Npc(609));
// Actual two current-owner handlers overlap; source lock makes one 40-piece
// sale win and the other exceed 80. Winner ordering is not fixed.
var beforeConcurrent=Snapshot();
var race=await Task.WhenAll(Task.Run(()=>Dispatch(server,first,wire1,22,Sale(121,40))),Task.Run(()=>Dispatch(server,second,wire2,22,Sale(121,40))));
int wins=race.Count(f=>f.Length==2&&f[0][16]==1);if(wins!=1||race.Count(f=>f.Length==3&&f[0][16]==0)!=1||store.TerraniumUsage(store.FindCharacter(role.Id)!).Sold!=70)throw new InvalidOperationException("Original concurrent daily cap");
var afterConcurrent=Snapshot();Clear(wire1);Clear(wire2);
await Step("First",first,wire1,707,Npc(609),false);
await Step("First",first,wire1,22,Sale(121,11),false);
await Dispatch(server,first,wire1,7,[]);await Sync(first,7,[]);await Select(first,wire1,0);await Sync(first,4,[0,0]);Clear(wire1);
await Step("Relog",first,wire1,22,Sale(121,1),false);
File.WriteAllBytes(args[0],JsonSerializer.SerializeToUtf8Bytes(new{SourceCommit=source,RustCommit=rust,Cases=cases,Commits=commits,SendFaults=sendFaults,TcpInitial=initial,TcpNow=tcpNow,Tcp=tcp,BeforeConcurrent=beforeConcurrent,AfterConcurrent=afterConcurrent,Race=race,Today=today}));
Console.WriteLine($"CSHARP_TERRANIUM_SALE_PASS cases={cases.Count} commits={commits} sendFaults={sendFaults} tcp={tcp.Count} raceWins={wins}");
sealed class FaultStream(int failAfter):MemoryStream{
    public int Attempts;public int FailAfter=failAfter;
    public override ValueTask WriteAsync(ReadOnlyMemory<byte> buffer,CancellationToken token=default){if(Attempts++==FailAfter)throw new IOException("Terranium source send fault");return base.WriteAsync(buffer,token);}
}
