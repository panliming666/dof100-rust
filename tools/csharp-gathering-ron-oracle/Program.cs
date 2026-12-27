using FreshRoot;
using MySqlConnector;
using System.Reflection;
using System.Text;
using System.Text.Json;
using System.Text.Json.Nodes;
using System.Text.RegularExpressions;
using System.Security.Cryptography;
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
var log=new FileLog(Path.Combine(dir,"source-log"));var store=new CharStore(config,log,Path.Combine(dir,"source-world"));
const string owner="ron_shop_owner";
const int box=490012794,returned=490012797,currency=10309367;
const uint npc=100000077,shop=100000032;
const string counter="gathering_ron_490012794";
if(store.Counts()!=(0,0)||!store.CreateAccount(owner,"economy-test-only"))throw new InvalidOperationException("Fresh source DB");
var role=store.CreateCharacter(owner,"罗恩主角色",0,0,0)!;var sibling=store.CreateCharacter(owner,"罗恩旁角色",0,1,0)!;
var original=JsonNode.Parse(role.StateJson)!.AsObject();var peerOriginal=JsonNode.Parse(sibling.StateJson)!.AsObject();
var commit=typeof(CharStore).GetMethod("CommitCharacterState",Private,null,[typeof(CharRow),typeof(string),typeof(int)],null)!;
var core=typeof(GameServer).GetMethod("DispatchCoreAsync",Private)!;
var register=typeof(GameServer).GetMethod("RegisterOnline",Private)!;
using var sql=new MySqlConnection(connection);sql.Open();
string Scalar(string command){using var q=new MySqlCommand(command,sql);return Convert.ToString(q.ExecuteScalar())!;}
void Sql(string command){using var q=new MySqlCommand(command,sql);q.ExecuteNonQuery();}
string[] Rows(string command){using var q=new MySqlCommand(command,sql);using var r=q.ExecuteReader();var rows=new List<string>();while(r.Read())rows.Add(r.GetString(0));return rows.ToArray();}
object Snapshot()=>new{Accounts=Rows("SELECT snapshot_json FROM cn100_accounts ORDER BY ordinal_value").Select(s=>JsonNode.Parse(s)).ToArray(),Characters=Rows("SELECT snapshot_json FROM cn100_characters ORDER BY ordinal_value").Select(s=>JsonNode.Parse(s)).ToArray(),Revision=long.Parse(Scalar("SELECT revision FROM cn100_world WHERE singleton=1")),Globals=JsonNode.Parse(Scalar("SELECT globals_json FROM cn100_world WHERE singleton=1"))};
string Physical()=>JsonSerializer.Serialize(new{Account=Rows("SELECT snapshot_json FROM cn100_accounts ORDER BY ordinal_value"),Roles=Rows("SELECT snapshot_json FROM cn100_characters ORDER BY ordinal_value"),World=Rows("SELECT CONCAT(revision,':',globals_json) FROM cn100_world"),Documents=Rows("SELECT CONCAT(document_key,':',revision,':',payload) FROM cn100_documents ORDER BY document_key")});
long Revision()=>long.Parse(Scalar("SELECT revision FROM cn100_world WHERE singleton=1"));
string DefinitionHash(int id){
    var field=typeof(GiftCatalog).GetField("Definitions",BindingFlags.Static|BindingFlags.NonPublic)!;
    var lazy=field.GetValue(null)!;var items=(Dictionary<long,string>)lazy.GetType().GetProperty("Value")!.GetValue(lazy)!;
    return Convert.ToHexString(SHA256.HashData(Encoding.UTF8.GetBytes(items[id]))).ToLowerInvariant();
}
var hashes=new[]{DefinitionHash(box),DefinitionHash(returned)};
if(hashes[0]!="aa0b7e29ccd5feeab47c5ffd5cd640052083b6104d58c6da7e52a27a17d2c333"||hashes[1]!="1d01f51dd195939a93a9b53e319e25dbe36ed3a2bba312f88df450b04615df04")throw new InvalidOperationException("Original gift resources");
long Capacity(long item)=>(long)typeof(CharStore).GetMethod("StackCapacity",BindingFlags.Static|BindingFlags.NonPublic)!.Invoke(null,[item])!;
foreach(long item in new[]{box,returned}){
    if(!GiftCatalog.Contains(item)||CharStore.CategoryRange(item).Start!=65||Capacity(item)!=int.MaxValue||CharStore.SeparateCopies(item)||RepairCatalog.MaxDurability((int)item)!=0)throw new InvalidOperationException("Original Ron item layout "+item);
}
if(CharStore.CategoryRange(currency).Start!=121)throw new InvalidOperationException("Original Ron currency layout");
CharRow Seed(CharRow target,int level=94,int? used=null,Action<JsonObject>? edit=null){
    var state=(target.Id==role.Id?original:peerOriginal).DeepClone().AsObject();
    state["tutorial_finished"]=true;state["accepted_quests"]=new JsonArray();state["completed_quests"]=new JsonArray();state["gold"]=500000;state["level"]=level;state["exp"]=CharStore.TotalExpForLevel(level);
    state["inventory"]=new JsonArray(new JsonArray(65,box,5),new JsonArray(66,returned,2),new JsonArray(121,currency,1000),new JsonArray(122,currency,24),new JsonArray(363,3033,20),new JsonArray(367,3037,30));
    state.Remove(counter);if(used.HasValue)state[counter]=used.Value;
    edit?.Invoke(state);
    return (CharRow?)commit.Invoke(store,[store.FindCharacter(target.Id)!,state.ToJsonString(),level])??throw new InvalidOperationException("Source seed");
}
byte[] Buy(uint qty,uint item=box,uint shopId=shop,uint npcId=npc,byte mode=0){
    var body=new byte[17];BitConverter.GetBytes(item).CopyTo(body,0);BitConverter.GetBytes(qty).CopyTo(body,4);BitConverter.GetBytes(shopId).CopyTo(body,8);BitConverter.GetBytes(npcId).CopyTo(body,12);body[16]=mode;return body;
}
GameSession Session(Stream stream,CharRow? selected,bool authed=true,string phase="Town",uint town=62,uint area=0,int x=418,int y=97)=>new(){Authed=authed,Account=authed?owner:null,Selected=selected,Roster=authed?store.ListCharacters(owner):[],Phase=phase,Town=town,Area=area,X=x,Y=y,Stream=stream,Perks=SoloPerks.Legacy,GamePort=10019,IsLoopback=true};
async Task<byte[][]> Prefix(MemoryStream stream){using var capture=new MemoryStream(stream.ToArray(),writable:false);var frames=new List<byte[]>();while(capture.Position<capture.Length)frames.Add(await Wire.ReadServerFrameAsync(capture,CancellationToken.None));return frames.ToArray();}
async Task<byte[][]> Dispatch(GameServer host,GameSession session,MemoryStream stream,ushort op,byte[] body){
    stream.SetLength(0);stream.Position=0;await(Task)core.Invoke(host,[stream,session,"ron-source",op,body,null,null])!;return await Prefix(stream);
}
ushort Op(byte[] frame)=>BitConverter.ToUInt16(frame,1);
bool IsAck(byte[] frame,byte value)=>frame[0]==1&&Op(frame)==21&&frame[16]==value;
var cases=new List<object>();int commits=0,sendFaults=0;
async Task Case(string name,byte[] body,bool ok,int? used=null,int? peerUsed=null,int level=94,uint town=62,uint area=0,int x=418,int y=97,string phase="Town",bool authed=true,bool stale=false,bool staleFixed=false,bool fault=false,int failAfter=-1,bool quest=false,Action<JsonObject>? edit=null){
    Seed(sibling,94,peerUsed);var seed=Seed(role,level,used,edit);
    var game=new GameServer(config,store,log,new AuthPending());using var wire=new FaultStream(-1);
    var actor=Session(wire,authed?seed:null,authed,phase,town,area,x,y);if(authed)register.Invoke(game,[actor]);
    var before=Snapshot();var raw=Physical();var rev=Revision();var docs=Rows("SELECT CONCAT(document_key,':',revision,':',payload) FROM cn100_documents ORDER BY document_key");
    if(stale){
        var state=JsonNode.Parse(seed.StateJson)!.AsObject();state["gold"]=500001;
        if(commit.Invoke(store,[seed,state.ToJsonString(),seed.Level])==null)throw new InvalidOperationException("Source stale row fixture");
        before=Snapshot();raw=Physical();rev=Revision();
    }
    if(staleFixed){
        foreach(long count in new[]{21L,20L}){
            var peer=store.FindCharacter(sibling.Id)!;var state=JsonNode.Parse(peer.StateJson)!.AsObject();
            var slot=state["inventory"]!.AsArray().Select(x=>x!.AsArray()).Single(x=>x[0]!.GetValue<int>()==363);slot[2]=count;
            if(commit.Invoke(store,[peer,state.ToJsonString(),peer.Level])==null)throw new InvalidOperationException("Source fixed-token fixture");
        }
        var current=store.FindCharacter(role.Id)!;
        if(current.StateJson!=seed.StateJson||current.FixedMaterialRevision==seed.FixedMaterialRevision)throw new InvalidOperationException("Original hidden same-value receipt");
        before=Snapshot();raw=Physical();rev=Revision();
    }
    if(failAfter>=0)wire.FailAfter=failAfter;
    if(fault)Sql("CREATE TRIGGER ron_shop_fault BEFORE UPDATE ON cn100_world FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='isolated Ron failure'");
    byte[][] frames;bool failed=false;
    try{try{frames=await Dispatch(game,actor,wire,21,body);}catch(IOException)when(failAfter>=0){failed=true;frames=await Prefix(wire);}}
    finally{if(fault)Sql("DROP TRIGGER ron_shop_fault");}
    if(failed!=(failAfter>=0)||failed&&(frames.Length!=failAfter||!actor.TransportFailed))throw new InvalidOperationException("Original send prefix "+name);
    if(ok){
        if(Revision()!=rev+1||failAfter<0&&(!IsAck(frames[0],1)||frames.Length<3||Op(frames[frames.Length-(quest?2:1)])!=14||quest&&Op(frames[^1])!=561))throw new InvalidOperationException("Original purchase "+name);
        commits++;
    }else if(Physical()!=raw||frames.Length!=1||!IsAck(frames[0],0)||!frames[0].AsSpan(16).SequenceEqual(new byte[]{0,4,0}))throw new InvalidOperationException("Original denied mutation "+name);
    if(!Rows("SELECT CONCAT(document_key,':',revision,':',payload) FROM cn100_documents ORDER BY document_key").SequenceEqual(docs))throw new InvalidOperationException("Original unexpected document "+name);
    if(failed)sendFaults++;
    cases.Add(new{Name=name,Body=body,Before=before,After=Snapshot(),Selected=authed?seed:null,SelectedFixedRevision=seed.FixedMaterialRevision,Authed=authed,Town=town,Area=area,X=x,Y=y,Phase=phase,Committed=ok,SaveFault=fault,FailAfter=failAfter,Frames=frames,Now=DateTimeOffset.UtcNow.ToUnixTimeSeconds()});
}
void Amount(JsonObject s,int slot,long amount)=>((JsonArray)((JsonArray)s["inventory"]!).Single(v=>v![0]!.GetValue<int>()==slot)!)[2]=amount;
void Add(JsonObject s,int slot,long item,long amount){var inv=(JsonArray)s["inventory"]!;int at=0;while(at<inv.Count&&inv[at]![0]!.GetValue<int>()<slot)at++;inv.Insert(at,new JsonArray(slot,item,amount));}
void Remove(JsonObject s,int slot){var inv=(JsonArray)s["inventory"]!;var row=inv.Single(v=>v![0]!.GetValue<int>()==slot);inv.Remove(row);}
void Full(JsonObject s,bool quick=true){Remove(s,65);Remove(s,66);foreach(int slot in Enumerable.Range(65,32))Add(s,slot,3038,1);if(quick)foreach(int slot in Enumerable.Range(3,6))Add(s,slot,3038,1);}
await Case("buy-one",Buy(1),true);
await Case("buy-ascending-two-stacks",Buy(2),true,edit:s=>{Amount(s,121,24);Amount(s,122,24);});
await Case("buy-skip-locked-material",Buy(1),true,edit:s=>s["sort_lock"]=new JsonObject{["121"]=false});
await Case("buy-skip-wrong-tab-material",Buy(1),true,edit:s=>{Add(s,67,currency,24);Amount(s,121,1);});
await Case("buy-insufficient",Buy(1),false,edit:s=>{Amount(s,121,12);Amount(s,122,11);});
await Case("buy-locked-all",Buy(1),false,edit:s=>s["equipment_lock"]=new JsonObject{["121"]=null,["122"]=null});
await Case("buy-exact-limit",Buy(1),true,used:39);
await Case("buy-over-limit",Buy(1),false,used:40);
await Case("buy-role-local-not-account",Buy(1),true,peerUsed:40);
await Case("buy-invalid-counter-string",Buy(1),false,edit:s=>s[counter]="3");
await Case("buy-invalid-counter-negative",Buy(1),false,used:-1);
await Case("buy-invalid-counter-over",Buy(1),false,used:41);
await Case("buy-zero",Buy(0),false);
await Case("buy-quantity-u16-overflow",Buy(65536),false);
await Case("buy-wrong-item",Buy(1,item:3038),false);
await Case("buy-wrong-npc",Buy(1,npcId:0),false);
await Case("buy-wrong-shop",Buy(1,shopId:0),false);
await Case("buy-wrong-level",Buy(1),false,level:93);
await Case("buy-wrong-town",Buy(1),false,town:61);
await Case("buy-wrong-area",Buy(1),false,area:1);
await Case("buy-far-x",Buy(1),false,x:599);
await Case("buy-far-y",Buy(1),false,y:228);
await Case("buy-edge-coordinate",Buy(1),true,x:598,y:227);
await Case("buy-wrong-phase",Buy(1),false,phase:"Dungeon");
await Case("buy-unauth",Buy(1),false,authed:false);
await Case("buy-skip-locked-output",Buy(1),true,edit:s=>s["sort_lock"]=new JsonObject{["65"]=false});
await Case("buy-skip-locked-empty",Buy(1),true,edit:s=>{Remove(s,65);s["equipment_lock"]=new JsonObject{["65"]=null};});
await Case("buy-full-consumables",Buy(1),false,edit:s=>Full(s));
await Case("buy-expanded-consumables",Buy(1),true,edit:s=>{Full(s);s["inventory_expansion_stage"]=1;});
await Case("buy-quick-fallback",Buy(1),true,edit:s=>Full(s,false));
await Case("buy-existing-quick-stack",Buy(1),true,edit:s=>Add(s,3,box,7));
await Case("buy-overflow-output",Buy(1),true,edit:s=>Amount(s,65,int.MaxValue));
await Case("refund-one",Buy(1,returned),true);
await Case("refund-two-across-stacks",Buy(2,returned),true,used:4,edit:s=>{Amount(s,65,1);Add(s,67,box,1);});
await Case("refund-clamps-counter-zero",Buy(3,returned),true,used:1);
await Case("refund-insufficient",Buy(6,returned),false);
await Case("refund-locked",Buy(1,returned),false,edit:s=>s["inventory_locks"]=new JsonObject{["65"]=false});
await Case("refund-wrong-tab-skipped",Buy(1,returned),true,edit:s=>Add(s,123,box,5));
await Case("refund-quick-input",Buy(1,returned),true,edit:s=>Add(s,3,box,1));
await Case("refund-full-reuses-slot",Buy(1,returned),true,edit:s=>{Full(s);var inv=(JsonArray)s["inventory"]!;var row=inv.Single(v=>v![0]!.GetValue<int>()==65)!.AsArray();row[1]=box;row[2]=1;});
await Case("refund-u16-max",Buy(65535,returned),true,edit:s=>Amount(s,65,65535));
await Case("refund-u16-overflow",Buy(65536,returned),false,edit:s=>Amount(s,65,65536));
await Case("stale-raw",Buy(1),false,stale:true);
await Case("stale-hidden-fixed",Buy(1),false,staleFixed:true);
await Case("world-save-fault",Buy(1),false,fault:true);
await Case("ack-send-fault",Buy(1),true,failAfter:0);
await Case("second-delta-send-fault",Buy(1),true,failAfter:2);
await Case("gold-wallet-send-fault",Buy(1),true,failAfter:3);
await Case("npc-quest-tail",Buy(1),true,quest:true,edit:s=>s["accepted_quests"]=new JsonArray(62));
await Case("collection-quest-tail",Buy(1),true,quest:true,edit:s=>s["accepted_quests"]=new JsonArray(5651));
await Case("quest-tail-send-fault",Buy(1),true,quest:true,failAfter:4,edit:s=>s["accepted_quests"]=new JsonArray(62));
await Case("consume-metadata-preserve-order",Buy(1),true,edit:s=>{Amount(s,121,24);s["durability"]=new JsonObject{["65"]=7,["121"]=9,["122"]=8,["123"]=6};s["equipment_craft"]=new JsonObject{["121"]=JsonSerializer.SerializeToNode(new CharStore.CraftState(currency))};s["change_ability"]=new JsonObject{["121"]=new JsonArray(currency,5)};});
await Case("wrong-mode",Buy(1,mode:1),false);
await Case("wrong-length",Buy(1)[..^1],false);
await Case("duplicate-unrelated",Buy(1),false,edit:s=>Add(s,66,returned,2));

// Actual same-socket C4/C36 shop and re-entry, then different same-account role.
void PriorPublic(JsonObject s){
    s["completed_quests"]=new JsonArray(5936);
    s["last_public_town"]=new JsonObject{["Town"]=54,["Area"]=0,["X"]=1050,["Y"]=494,["Dir"]=5};
}
Seed(sibling,94,40,PriorPublic);var priorRole=Seed(role,94,39,PriorPublic);
if(TownResume.RegionAccessAllowed(priorRole,62,0)||TownResume.Read(priorRole) is not {} savedTown||!savedTown.Allowed(priorRole))throw new InvalidOperationException("Original Stadium is transient, prior public town is valid");
var warm=new GameServer(config,store,log,new AuthPending());
for(byte i=0;i<2;i++)using(var w=new MemoryStream()){
    var actor=Session(w,null,true,"CharacterList");var f=await Dispatch(warm,actor,w,4,[i,0]);
    if(actor.Selected?.Id!=(i==0?role.Id:sibling.Id)||!f.Any(v=>v[0]==1&&Op(v)==4&&v[16]==1))throw new InvalidOperationException("Source warm C4");
    await Dispatch(warm,actor,w,7,[]);
}
var initial=Snapshot();long tcpNow=DateTimeOffset.UtcNow.ToUnixTimeSeconds();
var server=new GameServer(config,store,log,new AuthPending());using var stream=new MemoryStream();var actorTcp=Session(stream,null,true,"CharacterList");
var sync=typeof(GameServer).GetMethod("SyncTownPresenceAsync",Private)!;
async Task Sync(ushort op,byte[] body)=>await(Task)sync.Invoke(server,[actorTcp,op,body,false])!;
void Clear(){stream.SetLength(0);stream.Position=0;}
async Task Select(byte index){var f=await Dispatch(server,actorTcp,stream,4,[index,0]);if(actorTcp.Selected?.Id!=(index==0?role.Id:sibling.Id)||!f.Any(v=>v[0]==1&&Op(v)==4&&v[16]==1))throw new InvalidOperationException("Actual Ron C4");await Sync(4,[index,0]);Clear();}
byte[] Area(uint town,byte area,ushort x,ushort y){var b=new byte[20];BitConverter.GetBytes(town).CopyTo(b,0);b[4]=area;BitConverter.GetBytes(x).CopyTo(b,5);BitConverter.GetBytes(y).CopyTo(b,7);b[9]=5;return b;}
await Select(0);
byte[] Walk(ushort x,ushort y){var b=new byte[7];BitConverter.GetBytes(x).CopyTo(b,0);BitConverter.GetBytes(y).CopyTo(b,2);b[4]=5;return b;}
var tcp=new List<object>();int tcpCommits=0,transientNoWrites=0,restores=0,publicWrites=0,publicNoWrite=0;
async Task Step(ushort op,byte[] body,string kind){
    var pending=await Prefix(stream);Clear();var before=Snapshot();var raw=Physical();long rev=Revision();
    await Dispatch(server,actorTcp,stream,op,body);await Sync(op,body);var frames=await Prefix(stream);Clear();
    if(kind=="move"){if(actorTcp.Town!=62||actorTcp.Area!=0||actorTcp.X!=BitConverter.ToUInt16(body,5)||actorTcp.Y!=BitConverter.ToUInt16(body,7)||Physical()!=raw)throw new InvalidOperationException("Actual Stadium C36 transient, no saved town write");transientNoWrites++;}
    else if(kind=="walk"){if(actorTcp.Town!=62||actorTcp.Area!=0||actorTcp.X!=BitConverter.ToUInt16(body,0)||actorTcp.Y!=BitConverter.ToUInt16(body,2)||Physical()!=raw)throw new InvalidOperationException("Actual Stadium C35 transient, no saved town write");transientNoWrites++;}
    else if(kind is "restore" or "relog-restore"){if(actorTcp.Town!=54||actorTcp.Area!=1||actorTcp.X!=1050||actorTcp.Y!=494)throw new InvalidOperationException("Actual original Seria restores prior public town, never Stadium");restores++;if(Revision()==rev+1)publicWrites++;else if(Physical()==raw)publicNoWrite++;else throw new InvalidOperationException("Original public restore receipt boundary");}
    else if(kind=="switch"){if(actorTcp.Selected?.Id!=sibling.Id||!frames.Any(v=>v[0]==1&&Op(v)==4&&v[16]==1))throw new InvalidOperationException("Actual sibling C4");}
    else if(kind=="commit"){if(!IsAck(frames[0],1)||Revision()!=rev+1)throw new InvalidOperationException("Actual Ron success");tcpCommits++;}
    else if(Physical()!=raw||frames.Length!=1||!IsAck(frames[0],0)||!frames[0].AsSpan(16).SequenceEqual(new byte[]{0,4,0}))throw new InvalidOperationException("Actual Ron denied");
    tcp.Add(new{Opcode=op,Body=body,Kind=kind,Pending=pending,Frames=frames,Before=before,After=Snapshot()});
}
await Step(36,Area(38,0,622,196),"restore");
await Step(36,Area(62,0,418,97),"move");
await Step(21,Buy(1),"commit");
await Step(21,Buy(1),"deny");
await Step(21,Buy(1,returned),"commit");
await Step(21,Buy(1),"commit");
await Step(35,Walk(100,97),"walk");
await Step(21,Buy(1,returned),"deny");
await Step(35,Walk(418,97),"walk");
await Step(21,Buy(1),"deny");
await Step(21,Buy(2,returned),"commit");
await Dispatch(server,actorTcp,stream,7,[]);await Sync(7,[]);await Select(0);
await Step(36,Area(38,0,622,196),"relog-restore");
await Step(36,Area(62,0,418,97),"move");
await Step(21,Buy(2),"commit");
await Step(4,[1,0],"switch");
await Step(36,Area(38,0,622,196),"restore");
await Step(36,Area(62,0,418,97),"move");
await Step(21,Buy(1),"deny");
await Step(21,Buy(1,returned),"commit");
await Step(21,Buy(1),"commit");
if(publicWrites!=2||publicNoWrite!=1)throw new InvalidOperationException("Original public restore exactly two writes and one no-write");
File.WriteAllBytes(args[0],JsonSerializer.SerializeToUtf8Bytes(new{SourceCommit=source,RustCommit=rust,Hashes=hashes,Cases=cases,Commits=commits,SendFaults=sendFaults,TcpInitial=initial,TcpNow=tcpNow,Tcp=tcp,TcpCommits=tcpCommits,TransientNoWrites=transientNoWrites,Restores=restores,PublicWrites=publicWrites,PublicNoWrite=publicNoWrite}));
Console.WriteLine($"CSHARP_GATHERING_RON_PASS cases={cases.Count} commits={commits} sendFaults={sendFaults} tcp={tcp.Count} tcpCommits={tcpCommits} transient={transientNoWrites} restores={restores} publicWrites={publicWrites} publicNoWrite={publicNoWrite}");
sealed class FaultStream(int failAfter):MemoryStream{
    public int Attempts;public int FailAfter=failAfter;
    public override ValueTask WriteAsync(ReadOnlyMemory<byte> buffer,CancellationToken token=default){if(Attempts++==FailAfter)throw new IOException("Ron source send fault");return base.WriteAsync(buffer,token);}
}
