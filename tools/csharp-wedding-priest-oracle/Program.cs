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
const string owner="wedding_shop_owner";
const uint npc=20013,shop=1208,box=10002616,doll=10002610,material=10002617;
if(store.Counts()!=(0,0)||!store.CreateAccount(owner,"economy-test-only"))throw new InvalidOperationException("Fresh source DB");
var role=store.CreateCharacter(owner,"大司祭主角色",0,0,0)!;var sibling=store.CreateCharacter(owner,"大司祭旁角色",0,1,0)!;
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

var defs=typeof(GiftCatalog).GetField("Definitions",BindingFlags.Static|BindingFlags.NonPublic)!.GetValue(null)!;
var giftDefs=(Dictionary<long,string>)defs.GetType().GetProperty("Value")!.GetValue(defs)!;
var hash=Convert.ToHexString(SHA256.HashData(Encoding.UTF8.GetBytes(giftDefs[box]))).ToLowerInvariant();
long Capacity(long item)=>(long)typeof(CharStore).GetMethod("StackCapacity",BindingFlags.Static|BindingFlags.NonPublic)!.Invoke(null,[item])!;
if(hash!="f7aa74fbfd82d8ca4686682f6848e60bc86d2c030797136a515827160d269d7e"||CharStore.CategoryRange(box).Start!=65||CharStore.CategoryRange(doll).Start!=121||CharStore.CategoryRange(material).Start!=121||Capacity(box)!=int.MaxValue||Capacity(doll)!=1000||Capacity(material)!=1000||CharStore.SeparateCopies(box)||CharStore.SeparateCopies(doll)||RepairCatalog.MaxDurability((int)box)!=0||RepairCatalog.MaxDurability((int)doll)!=0)throw new InvalidOperationException("Original wedding shop item definitions");
if(!QuestCollectionDrops.Handles(20738u)||!QuestCollectionDrops.Get(20738u)!.Requirements.SequenceEqual(new[]{(int)doll,1}))throw new InvalidOperationException("Original wedding collection quest receipt condition");
CharRow Seed(CharRow target,int level=30,int gold=500000,Action<JsonObject>? edit=null){
    var state=(target.Id==role.Id?original:peerOriginal).DeepClone().AsObject();
    state["tutorial_finished"]=true;state["accepted_quests"]=new JsonArray();state["completed_quests"]=new JsonArray(3156);state["gold"]=gold;state["level"]=level;state["exp"]=CharStore.TotalExpForLevel(level);
    state["inventory"]=new JsonArray(new JsonArray(65,box,5),new JsonArray(121,doll,2),new JsonArray(122,material,30),new JsonArray(123,material,5),new JsonArray(363,3033,20),new JsonArray(367,3037,30));
    edit?.Invoke(state);
    return (CharRow?)commit.Invoke(store,[store.FindCharacter(target.Id)!,state.ToJsonString(),level])??throw new InvalidOperationException("Source seed");
}
byte[] Buy(uint item,uint qty=1,uint shopId=shop,uint npcId=npc,byte mode=0){
    var body=new byte[17];BitConverter.GetBytes(item).CopyTo(body,0);BitConverter.GetBytes(qty).CopyTo(body,4);BitConverter.GetBytes(shopId).CopyTo(body,8);BitConverter.GetBytes(npcId).CopyTo(body,12);body[16]=mode;return body;
}
GameSession Session(Stream stream,CharRow? selected,bool authed=true,string phase="Town",uint town=39,uint area=0,int x=2306,int y=156)=>new(){Authed=authed,Account=authed?owner:null,Selected=selected,Roster=authed?store.ListCharacters(owner):[],Phase=phase,Town=town,Area=area,X=x,Y=y,Stream=stream,Perks=SoloPerks.Legacy,GamePort=10019,IsLoopback=true};
async Task<byte[][]> Prefix(MemoryStream stream){using var capture=new MemoryStream(stream.ToArray(),writable:false);var frames=new List<byte[]>();while(capture.Position<capture.Length)frames.Add(await Wire.ReadServerFrameAsync(capture,CancellationToken.None));return frames.ToArray();}
async Task<byte[][]> Dispatch(GameServer host,GameSession session,MemoryStream stream,ushort op,byte[] body){
    stream.SetLength(0);stream.Position=0;await(Task)core.Invoke(host,[stream,session,"wedding-shop-source",op,body,null,null])!;return await Prefix(stream);
}
ushort Op(byte[] frame)=>BitConverter.ToUInt16(frame,1);
bool IsAck(byte[] frame,byte value)=>frame[0]==1&&Op(frame)==21&&frame[16]==value;
long Held(CharRow row,uint item)=>CharStore.GetInventory(row).Where(e=>e.ItemId==item).Sum(e=>e.Count);
void SuccessFrames(byte[][] frames,int quest){
    if(frames.Length<5||!IsAck(frames[0],1))throw new InvalidOperationException("Original wedding bare ACK");
    int feedback=Array.FindIndex(frames,f=>Op(f)==488);
    if(feedback<2||feedback+1>=frames.Length||Op(frames[feedback+1])!=488||frames.Skip(1).Take(feedback-1).Any(f=>Op(f)!=14))throw new InvalidOperationException("Original wedding sorted deltas then two receipt frames");
    int at=feedback+2;
    if(quest==2&&Op(frames[at++])!=561)throw new InvalidOperationException("Original wedding-specific N561 prefix");
    if(Op(frames[at++])!=14)throw new InvalidOperationException("Original wedding Gold wallet");
    if(quest>=1&&Op(frames[at++])!=561)throw new InvalidOperationException("Original generic quest suffix");
    if(at!=frames.Length)throw new InvalidOperationException("Unexpected wedding suffix");
}
var cases=new List<object>();int commits=0,sendFaults=0;
async Task Case(string name,byte[] body,bool ok,int gold=500000,int level=30,uint town=39,uint area=0,int x=2306,int y=156,string phase="Town",bool authed=true,bool plain=false,bool stale=false,bool staleFixed=false,bool fault=false,int failAfter=-1,int quest=0,Action<JsonObject>? edit=null){
    Seed(sibling);var seed=Seed(role,level,gold,edit);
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
        var row=store.FindCharacter(role.Id)!;
        if(row.StateJson!=seed.StateJson||row.FixedMaterialRevision==seed.FixedMaterialRevision)throw new InvalidOperationException("Original hidden same-value receipt");
        before=Snapshot();raw=Physical();rev=Revision();
    }
    if(failAfter>=0)wire.FailAfter=failAfter;
    if(fault)Sql("CREATE TRIGGER wedding_shop_fault BEFORE UPDATE ON cn100_world FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='isolated wedding failure'");
    byte[][] frames;bool failed=false;
    try{try{frames=await Dispatch(game,actor,wire,21,body);}catch(IOException)when(failAfter>=0){failed=true;frames=await Prefix(wire);}}
    finally{if(fault)Sql("DROP TRIGGER wedding_shop_fault");}
    if(failed!=(failAfter>=0)||failed&&(frames.Length!=failAfter||!actor.TransportFailed))throw new InvalidOperationException("Original send prefix "+name);
    if(ok){
        var item=BitConverter.ToUInt32(body);var qty=BitConverter.ToUInt32(body,4);var saved=store.FindCharacter(role.Id)!;
        if(Revision()!=rev+1||CharStore.GetGold(seed)-CharStore.GetGold(saved)!=(item==box?(long)qty*10000:0)||Held(seed,material)-Held(saved,material)!=(item==doll?(long)qty*5:0)||Held(saved,item)-Held(seed,item)!=qty||CharStore.GetCera(saved)!=CharStore.GetCera(seed))throw new InvalidOperationException("Original wedding assets "+name);
        if(failAfter<0)SuccessFrames(frames,quest);commits++;
    }else if(Physical()!=raw||frames.Length!=(plain?1:3)||!IsAck(frames[0],0)||!frames[0].AsSpan(16).SequenceEqual(new byte[]{0,4,0})||!plain&&frames.Skip(1).Any(f=>Op(f)!=488))throw new InvalidOperationException("Original denied wedding mutation "+name);
    if(!Rows("SELECT CONCAT(document_key,':',revision,':',payload) FROM cn100_documents ORDER BY document_key").SequenceEqual(docs))throw new InvalidOperationException("Unexpected source document "+name);
    if(failed)sendFaults++;
    cases.Add(new{Name=name,Body=body,Before=before,After=Snapshot(),Selected=authed?seed:null,SelectedFixedRevision=seed.FixedMaterialRevision,Owner=authed,Town=town,Area=area,X=x,Y=y,Phase=phase,Committed=ok,SaveFault=fault,FailAfter=failAfter,Frames=frames,Now=DateTimeOffset.UtcNow.ToUnixTimeSeconds()});
}
void Amount(JsonObject s,int slot,long amount)=>((JsonArray)((JsonArray)s["inventory"]!).Single(v=>v![0]!.GetValue<int>()==slot)!)[2]=amount;
void Add(JsonObject s,int slot,long item,long amount){var inv=(JsonArray)s["inventory"]!;int at=0;while(at<inv.Count&&inv[at]![0]!.GetValue<int>()<slot)at++;inv.Insert(at,new JsonArray(slot,item,amount));}
void Remove(JsonObject s,int slot){var inv=(JsonArray)s["inventory"]!;var row=inv.Single(v=>v![0]!.GetValue<int>()==slot);inv.Remove(row);}
void FullConsume(JsonObject s,bool quick=true){Remove(s,65);foreach(int slot in Enumerable.Range(65,32))Add(s,slot,3038,1);if(quick)foreach(int slot in Enumerable.Range(3,6))Add(s,slot,3038,1);}
void FullMaterial(JsonObject s){Remove(s,121);Remove(s,122);Remove(s,123);foreach(int slot in Enumerable.Range(121,32))Add(s,slot,3038,1);}
void WeddingQuest(JsonObject s){s["accepted_quests"]=new JsonArray(20738);s["completed_quests"]=new JsonArray(3156,20737);}
await Case("box-one",Buy(box),true);
await Case("box-exact-gold",Buy(box),true,gold:10000);
await Case("box-insufficient-gold",Buy(box),false,gold:9999);
await Case("box-u16-max",Buy(box,65535),true,gold:int.MaxValue);
await Case("box-u16-overflow",Buy(box,65536),false,gold:int.MaxValue);
await Case("box-zero",Buy(box,0),false);
await Case("box-lock-output-stack-skip",Buy(box),true,edit:s=>s["sort_lock"]=new JsonObject{["65"]=false});
await Case("box-lock-empty-skip",Buy(box),true,edit:s=>{Remove(s,65);s["equipment_lock"]=new JsonObject{["65"]=null};});
await Case("box-full-consumables",Buy(box),false,edit:s=>FullConsume(s));
await Case("box-expanded-consumables",Buy(box),true,edit:s=>{FullConsume(s);s["inventory_expansion_stage"]=1;});
await Case("box-quick-fallback",Buy(box),true,edit:s=>FullConsume(s,false));
await Case("box-quick-existing",Buy(box),true,edit:s=>Add(s,3,box,2));
await Case("box-stack-overflow",Buy(box),true,edit:s=>Amount(s,65,int.MaxValue));
await Case("box-ignores-unneeded-material-locks",Buy(box),true,edit:s=>s["sort_lock"]=new JsonObject{["122"]=false,["123"]=false});
await Case("doll-one",Buy(doll),true);
await Case("doll-reverse-split",Buy(doll,2),true);
await Case("doll-skips-locked-last",Buy(doll),true,edit:s=>s["sort_lock"]=new JsonObject{["123"]=false});
await Case("doll-all-locked",Buy(doll),false,edit:s=>s["inventory_locks"]=new JsonObject{["122"]=false,["123"]=false});
await Case("doll-insufficient",Buy(doll,8),false);
await Case("doll-old-wrong-tab-copy",Buy(doll),true,edit:s=>{Remove(s,122);Remove(s,123);Add(s,67,material,5);});
await Case("doll-quantity-max",Buy(doll,1000),true,edit:s=>{Amount(s,122,1000);Amount(s,123,1000);foreach(int slot in Enumerable.Range(124,3))Add(s,slot,material,1000);});
await Case("doll-quantity-over-cap",Buy(doll,1001),false,edit:s=>{Amount(s,122,1000);Amount(s,123,1000);foreach(int slot in Enumerable.Range(124,4))Add(s,slot,material,1000);});
await Case("doll-full-material-reuse-consumed",Buy(doll),true,edit:s=>{FullMaterial(s);var v=((JsonArray)s["inventory"]!).Single(i=>i![0]!.GetValue<int>()==121)!.AsArray();v[1]=material;v[2]=5;});
await Case("doll-full-partial-no-space",Buy(doll),false,edit:s=>{FullMaterial(s);var v=((JsonArray)s["inventory"]!).Single(i=>i![0]!.GetValue<int>()==121)!.AsArray();v[1]=material;v[2]=6;});
await Case("doll-skips-locked-output",Buy(doll),true,edit:s=>s["sort_lock"]=new JsonObject{["121"]=false});
await Case("doll-material-unchanged-gold-zero",Buy(doll),true,gold:0);
await Case("doll-clear-consumed-metadata",Buy(doll),true,edit:s=>{s["durability"]=new JsonObject{["121"]=7,["123"]=9,["124"]=8,["125"]=6};s["equipment_craft"]=new JsonObject{["123"]=JsonSerializer.SerializeToNode(new CharStore.CraftState(material))};s["change_ability"]=new JsonObject{["123"]=new JsonArray(material,5)};});
await Case("lowest-level-no-quest-gate",Buy(box),true,level:1);
await Case("wrong-room-town",Buy(box),false,town:38);
await Case("wrong-room-area",Buy(doll),false,area:1);
await Case("wrong-distance-x",Buy(box),false,x:2457);
await Case("wrong-distance-y",Buy(doll),false,y:257);
await Case("exact-distance-edge",Buy(doll),true,x:2456,y:256);
await Case("wrong-phase",Buy(box),false,phase:"Dungeon",plain:true);
await Case("unauthenticated",Buy(box),false,authed:false,plain:true);
await Case("wrong-npc-zero",Buy(box,npcId:0),false,plain:true);
await Case("wrong-shop-zero",Buy(doll,shopId:0),false,plain:true);
await Case("wrong-mode",Buy(box,mode:1),false,plain:true);
await Case("wrong-length",Buy(doll)[..^1],false,plain:true);
await Case("stale-selected-raw",Buy(box),false,stale:true);
await Case("stale-hidden-token",Buy(doll),false,staleFixed:true);
await Case("world-save-fault",Buy(box),false,fault:true);
await Case("ack-send-fault",Buy(box),true,failAfter:0);
await Case("item-delta-send-fault",Buy(box),true,failAfter:1);
await Case("receipt-detail-fault",Buy(box),true,failAfter:2);
await Case("receipt-summary-fault",Buy(box),true,failAfter:3);
await Case("gold-wallet-fault",Buy(box),true,failAfter:4);
await Case("wedding-double-N561",Buy(doll),true,quest:2,edit:WeddingQuest);
await Case("ordinary-N561-only",Buy(box),true,quest:1,edit:s=>s["accepted_quests"]=new JsonArray(62));
await Case("first-wedding-N561-fault",Buy(box),true,quest:2,failAfter:4,edit:WeddingQuest);
await Case("second-wedding-N561-fault",Buy(box),true,quest:2,failAfter:6,edit:WeddingQuest);
await Case("duplicate-unrelated-denied",Buy(box),false,edit:s=>Add(s,121,doll,2));

// Actual C4/C36 and C35, then C7/reselect and direct sibling C4.
Seed(sibling,gold:10000);Seed(role,gold:25000,edit:WeddingQuest);
var warm=new GameServer(config,store,log,new AuthPending());
for(byte i=0;i<2;i++)using(var w=new MemoryStream()){
    var animal=Session(w,null,true,"CharacterList");var f=await Dispatch(warm,animal,w,4,[i,0]);
    if(animal.Selected?.Id!=(i==0?role.Id:sibling.Id)||!f.Any(v=>v[0]==1&&Op(v)==4&&v[16]==1))throw new InvalidOperationException("Source warm C4");
    await Dispatch(warm,animal,w,7,[]);
}
var initial=Snapshot();long tcpNow=DateTimeOffset.UtcNow.ToUnixTimeSeconds();
var server=new GameServer(config,store,log,new AuthPending());using var stream=new MemoryStream();var actorTcp=Session(stream,null,true,"CharacterList");
var sync=typeof(GameServer).GetMethod("SyncTownPresenceAsync",Private)!;
async Task Sync(ushort op,byte[] body)=>await(Task)sync.Invoke(server,[actorTcp,op,body,false])!;
void Clear(){stream.SetLength(0);stream.Position=0;}
async Task Select(byte index){var f=await Dispatch(server,actorTcp,stream,4,[index,0]);if(actorTcp.Selected?.Id!=(index==0?role.Id:sibling.Id)||!f.Any(v=>v[0]==1&&Op(v)==4&&v[16]==1))throw new InvalidOperationException("Actual priest C4");await Sync(4,[index,0]);Clear();}
byte[] Area(uint town,byte area,ushort x,ushort y){var b=new byte[20];BitConverter.GetBytes(town).CopyTo(b,0);b[4]=area;BitConverter.GetBytes(x).CopyTo(b,5);BitConverter.GetBytes(y).CopyTo(b,7);b[9]=5;return b;}
byte[] Walk(ushort x,ushort y){var b=new byte[7];BitConverter.GetBytes(x).CopyTo(b,0);BitConverter.GetBytes(y).CopyTo(b,2);b[4]=5;return b;}
await Select(0);
var tcp=new List<object>();int tcpCommits=0,tcpQuest=0;
async Task Step(ushort op,byte[] body,string kind,int quest=0){
    var pending=await Prefix(stream);Clear();var before=Snapshot();var raw=Physical();long rev=Revision();
    await Dispatch(server,actorTcp,stream,op,body);await Sync(op,body);var frames=await Prefix(stream);Clear();
    if(kind=="move"){if(actorTcp.Town!=39||actorTcp.Area!=0||actorTcp.X!=BitConverter.ToUInt16(body,5)||actorTcp.Y!=BitConverter.ToUInt16(body,7)||Physical()!=raw)throw new InvalidOperationException("Actual priest C36 no public save at NPC");}
    else if(kind=="walk"){if(actorTcp.Town!=39||actorTcp.Area!=0||actorTcp.X!=BitConverter.ToUInt16(body,0)||actorTcp.Y!=BitConverter.ToUInt16(body,2)||Physical()!=raw)throw new InvalidOperationException("Actual priest walk");}
    else if(kind=="switch"){if(actorTcp.Selected?.Id!=sibling.Id||!frames.Any(v=>v[0]==1&&Op(v)==4&&v[16]==1))throw new InvalidOperationException("Actual sibling C4");}
    else if(kind=="commit"){if(Revision()!=rev+1)throw new InvalidOperationException("Actual priest transaction");SuccessFrames(frames,quest);tcpCommits++;tcpQuest+=quest;}
    else if(Physical()!=raw||frames.Length!=(kind=="plain"?1:3)||!IsAck(frames[0],0)||!frames[0].AsSpan(16).SequenceEqual(new byte[]{0,4,0}))throw new InvalidOperationException("Actual priest denied");
    tcp.Add(new{Opcode=op,Body=body,Kind=kind,Quest=quest,Pending=pending,Frames=frames,Before=before,After=Snapshot()});
}
await Step(36,Area(39,0,2306,156),"move");
await Step(21,Buy(box),"commit",2);
await Step(21,Buy(doll),"commit",2);
await Step(21,Buy(box,2),"deny");
await Step(35,Walk(2000,156),"walk");
await Step(21,Buy(doll),"deny");
await Step(35,Walk(2306,156),"walk");
await Step(21,Buy(doll,2),"commit",2);
await Dispatch(server,actorTcp,stream,7,[]);await Sync(7,[]);await Select(0);
await Step(21,Buy(box),"relog-deny");
await Step(36,Area(39,0,2306,156),"move");
await Step(21,Buy(box),"commit",2);
await Step(4,[1,0],"switch");
await Step(36,Area(39,0,2306,156),"move");
await Step(21,Buy(box),"commit");
await Step(21,Buy(doll),"commit");
await Step(21,Buy(box,npcId:0),"plain");
await Step(21,Buy(box,mode:1),"plain");
File.WriteAllBytes(args[0],JsonSerializer.SerializeToUtf8Bytes(new{SourceCommit=source,RustCommit=rust,Hash=hash,Cases=cases,Commits=commits,SendFaults=sendFaults,TcpInitial=initial,TcpNow=tcpNow,Tcp=tcp,TcpCommits=tcpCommits,TcpQuest=tcpQuest}));
Console.WriteLine($"CSHARP_WEDDING_SHOP_PASS cases={cases.Count} commits={commits} sendFaults={sendFaults} tcp={tcp.Count} tcpCommits={tcpCommits} tcpQuest={tcpQuest}");
sealed class FaultStream(int failAfter):MemoryStream{
    public int Attempts;public int FailAfter=failAfter;
    public override ValueTask WriteAsync(ReadOnlyMemory<byte> buffer,CancellationToken token=default){if(Attempts++==FailAfter)throw new IOException("Wedding source send fault");return base.WriteAsync(buffer,token);}
}
