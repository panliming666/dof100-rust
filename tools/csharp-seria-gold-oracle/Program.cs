using FreshRoot;
using MySqlConnector;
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
var log=new FileLog(Path.Combine(dir,"source-log"));var store=new CharStore(config,log,Path.Combine(dir,"source-world"));
const string owner="seria_gold_owner";
const uint npc=2,shop=15,title=400330062;
if(store.Counts()!=(0,0)||!store.CreateAccount(owner,"economy-test-only"))throw new InvalidOperationException("Fresh source DB");
var role=store.CreateCharacter(owner,"赛丽亚主角色",0,0,0)!;var sibling=store.CreateCharacter(owner,"赛丽亚旁角色",0,1,0)!;
var original=JsonNode.Parse(role.StateJson)!.AsObject();var peerOriginal=JsonNode.Parse(sibling.StateJson)!.AsObject();
var commit=typeof(CharStore).GetMethod("CommitCharacterState",Private,null,[typeof(CharRow),typeof(string),typeof(int)],null)!;
var core=typeof(GameServer).GetMethod("DispatchCoreAsync",Private)!;
var register=typeof(GameServer).GetMethod("RegisterOnline",Private)!;
var unregister=typeof(GameServer).GetMethod("UnregisterOnline",Private)!;
var currentPlayer=typeof(GameServer).GetMethod("CurrentPlayer",Private)!;
using var sql=new MySqlConnection(connection);sql.Open();
string Scalar(string command){using var q=new MySqlCommand(command,sql);return Convert.ToString(q.ExecuteScalar())!;}
void Sql(string command){using var q=new MySqlCommand(command,sql);q.ExecuteNonQuery();}
string[] Rows(string command){using var q=new MySqlCommand(command,sql);using var r=q.ExecuteReader();var rows=new List<string>();while(r.Read())rows.Add(r.GetString(0));return rows.ToArray();}
object Snapshot()=>new{Accounts=Rows("SELECT snapshot_json FROM cn100_accounts ORDER BY ordinal_value").Select(s=>JsonNode.Parse(s)).ToArray(),Characters=Rows("SELECT snapshot_json FROM cn100_characters ORDER BY ordinal_value").Select(s=>JsonNode.Parse(s)).ToArray(),Revision=long.Parse(Scalar("SELECT revision FROM cn100_world WHERE singleton=1")),Globals=JsonNode.Parse(Scalar("SELECT globals_json FROM cn100_world WHERE singleton=1"))};
string Physical()=>JsonSerializer.Serialize(new{Account=Rows("SELECT snapshot_json FROM cn100_accounts ORDER BY ordinal_value"),Roles=Rows("SELECT snapshot_json FROM cn100_characters ORDER BY ordinal_value"),World=Rows("SELECT CONCAT(revision,':',globals_json) FROM cn100_world"),Documents=Rows("SELECT CONCAT(document_key,':',revision,':',payload) FROM cn100_documents ORDER BY document_key")});
long Revision()=>long.Parse(Scalar("SELECT revision FROM cn100_world WHERE singleton=1"));

var offers=new (uint Item,int Price,int Start,long Capacity)[]{
    (1106,100,65,int.MaxValue),(1112,100,65,int.MaxValue),
    (1107,200,65,int.MaxValue),(1113,200,65,int.MaxValue),
    (1108,400,65,int.MaxValue),(1114,400,65,int.MaxValue),
    (2680313,100,121,1000),(2680314,100,121,1000),(2680328,100,121,1000),(2680329,100,121,1000),
    (title,1,9,1)
};
var goldPrice=typeof(CharStore).GetMethod("SeriaGoldPrice",BindingFlags.Static|BindingFlags.NonPublic)!;
var capacity=typeof(CharStore).GetMethod("StackCapacity",BindingFlags.Static|BindingFlags.NonPublic)!;
var catalog=new List<object>();
foreach(var sku in offers){
    int price=(int)goldPrice.Invoke(null,[sku.Item])!;long cap=(long)capacity.Invoke(null,[(long)sku.Item])!;
    int start=CharStore.CategoryRange(sku.Item).Start;bool separate=CharStore.SeparateCopies(sku.Item);
    if(price!=sku.Price||start!=sku.Start||sku.Item!=title&&cap!=sku.Capacity||separate!=(sku.Item==title)||!CharStore.SeriaShopOffered(sku.Item)||CharStore.SeriaDanjinPrice(sku.Item)!=0||EquipmentMetadata.Rarity(sku.Item)==7||RepairCatalog.MaxDurability((int)sku.Item)!=0)throw new InvalidOperationException("Original Seria Gold offer "+sku.Item);
    catalog.Add(new{sku.Item,Price=price,Start=start,Capacity=cap,Separate=separate,Maximum=RepairCatalog.MaxDurability((int)sku.Item)});
}
CharRow Seed(CharRow target,int level=90,int gold=50_000_000,Action<JsonObject>? edit=null){
    var state=(target.Id==role.Id?original:peerOriginal).DeepClone().AsObject();
    state["tutorial_finished"]=true;state["accepted_quests"]=new JsonArray();state["completed_quests"]=new JsonArray();state["gold"]=gold;state["level"]=level;state["exp"]=CharStore.TotalExpForLevel(level);
    state["inventory"]=new JsonArray(new JsonArray(65,1106,9),new JsonArray(66,1112,2),new JsonArray(121,2680313,999),new JsonArray(122,2680314,1),new JsonArray(363,3033,20),new JsonArray(367,3037,30));
    edit?.Invoke(state);
    return (CharRow?)commit.Invoke(store,[store.FindCharacter(target.Id)!,state.ToJsonString(),level])??throw new InvalidOperationException("Source seed");
}
byte[] Buy(uint item,uint qty=1,uint shopId=shop,uint npcId=npc,byte mode=0){
    var body=new byte[17];BitConverter.GetBytes(item).CopyTo(body,0);BitConverter.GetBytes(qty).CopyTo(body,4);BitConverter.GetBytes(shopId).CopyTo(body,8);BitConverter.GetBytes(npcId).CopyTo(body,12);body[16]=mode;return body;
}
GameSession Session(Stream stream,CharRow? selected,bool authed=true,string phase="Town",uint town=38,uint area=1,int x=450,int y=234)=>new(){Authed=authed,Account=authed?owner:null,Selected=selected,Roster=authed?store.ListCharacters(owner):[],Phase=phase,Town=town,Area=area,X=x,Y=y,Stream=stream,Perks=SoloPerks.Legacy,GamePort=10019,IsLoopback=true};
async Task<byte[][]> Prefix(MemoryStream stream){using var capture=new MemoryStream(stream.ToArray(),writable:false);var frames=new List<byte[]>();while(capture.Position<capture.Length)frames.Add(await Wire.ReadServerFrameAsync(capture,CancellationToken.None));return frames.ToArray();}
async Task<byte[][]> Dispatch(GameServer host,GameSession session,MemoryStream stream,ushort op,byte[] body){
    stream.SetLength(0);stream.Position=0;await(Task)core.Invoke(host,[stream,session,"seria-gold-source",op,body,null,null])!;return await Prefix(stream);
}
ushort Op(byte[] frame)=>BitConverter.ToUInt16(frame,1);
bool IsAck(byte[] frame,byte value)=>frame[0]==1&&Op(frame)==21&&frame[16]==value;
long Held(CharRow row,uint item)=>CharStore.GetInventory(row).Where(e=>e.ItemId==item).Sum(e=>e.Count);
var cases=new List<object>();int commits=0,sendFaults=0;
async Task Case(string name,byte[] body,bool ok,int gold=50_000_000,int level=90,uint town=38,uint area=1,string phase="Town",bool authed=true,bool current=true,bool plain=false,bool room=false,bool stale=false,bool staleFixed=false,bool fault=false,int failAfter=-1,bool quest=false,Action<JsonObject>? edit=null){
    Seed(sibling);var seed=Seed(role,level,gold,edit);
    var game=new GameServer(config,store,log,new AuthPending());using var wire=new FaultStream(-1);
    var actor=Session(wire,authed?seed:null,authed,phase,town,area);using var replacementWire=new MemoryStream();
    if(authed){
        register.Invoke(game,[actor]);
        if(!current){
            if(!((int[])unregister.Invoke(game,[actor])!).Contains(seed.Id)||actor.Selected?.Id!=seed.Id)throw new InvalidOperationException("Actual source retained old Selected");
            var replacement=Session(replacementWire,seed,true,phase,town,area);register.Invoke(game,[replacement]);
            if((bool)currentPlayer.Invoke(game,[actor])!||!(bool)currentPlayer.Invoke(game,[replacement])!)throw new InvalidOperationException("Original replacement registry");
        }
    }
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
    if(fault)Sql("CREATE TRIGGER seria_gold_fault BEFORE UPDATE ON cn100_world FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='isolated Seria failure'");
    byte[][] frames;bool failed=false;
    try{try{frames=await Dispatch(game,actor,wire,21,body);}catch(IOException)when(failAfter>=0){failed=true;frames=await Prefix(wire);}}
    finally{if(fault)Sql("DROP TRIGGER seria_gold_fault");}
    if(failed!=(failAfter>=0)||failed&&(frames.Length!=failAfter||!actor.TransportFailed))throw new InvalidOperationException("Original send prefix "+name);
    if(ok){
        var item=BitConverter.ToUInt32(body);var qty=BitConverter.ToUInt32(body,4);var sku=offers.Single(s=>s.Item==item);var saved=store.FindCharacter(role.Id)!;
        if(Revision()!=rev+1||CharStore.GetGold(seed)-CharStore.GetGold(saved)!=(long)sku.Price*qty||Held(saved,item)-Held(seed,item)!=qty||CharStore.GetCera(saved)!=CharStore.GetCera(seed)||failAfter<0&&(!IsAck(frames[0],1)||frames.Length<3||Op(frames[frames.Length-(quest?2:1)])!=14||quest&&Op(frames[^1])!=561))throw new InvalidOperationException("Original gold purchase "+name);commits++;
    }else{
        if(Physical()!=raw||frames.Length!=(plain?1:3)||!IsAck(frames[0],0)||!frames[0].AsSpan(16).SequenceEqual(new byte[]{0,authed&&!current?(byte)20:(byte)4,0})||!plain&&frames.Skip(1).Any(f=>Op(f)!=488))throw new InvalidOperationException("Original denied gold mutation "+name);
        // Source class1 ACK is bare for no current Town session; exact source
        // feedback bytes are exported for the two legal failure categories.
        if(room&&plain)throw new InvalidOperationException("Invalid source room case");
    }
    if(!Rows("SELECT CONCAT(document_key,':',revision,':',payload) FROM cn100_documents ORDER BY document_key").SequenceEqual(docs))throw new InvalidOperationException("Unexpected source document "+name);
    if(failed)sendFaults++;
    cases.Add(new{Name=name,Body=body,Before=before,After=Snapshot(),Selected=authed?seed:null,SelectedFixedRevision=seed.FixedMaterialRevision,Owner=authed&&current,Outer=authed&&!current,Town=town,Area=area,Phase=phase,Committed=ok,SaveFault=fault,FailAfter=failAfter,Frames=frames,Now=DateTimeOffset.UtcNow.ToUnixTimeSeconds()});
}
void Amount(JsonObject s,int slot,long amount)=>((JsonArray)((JsonArray)s["inventory"]!).Single(v=>v![0]!.GetValue<int>()==slot)!)[2]=amount;
void Add(JsonObject s,int slot,long item,long amount){var inv=(JsonArray)s["inventory"]!;int at=0;while(at<inv.Count&&inv[at]![0]!.GetValue<int>()<slot)at++;inv.Insert(at,new JsonArray(slot,item,amount));}
void Remove(JsonObject s,int slot){var inv=(JsonArray)s["inventory"]!;var row=inv.Single(v=>v![0]!.GetValue<int>()==slot);inv.Remove(row);}
void FullConsume(JsonObject s,bool quick=true){Remove(s,65);Remove(s,66);foreach(int slot in Enumerable.Range(65,32))Add(s,slot,3038,1);if(quick)foreach(int slot in Enumerable.Range(3,6))Add(s,slot,3038,1);}
void FullMaterial(JsonObject s){Remove(s,121);Remove(s,122);foreach(int slot in Enumerable.Range(121,32))Add(s,slot,3038,1);}
void FullEquipment(JsonObject s){foreach(int slot in Enumerable.Range(9,32))Add(s,slot,101030782,1);}
foreach(var sku in offers)await Case("sku-"+sku.Item,Buy(sku.Item),true);
await Case("potion-u16-max",Buy(1106,65535),true);
await Case("potion-u16-overflow",Buy(1106,65536),false);
await Case("gift-stack-max",Buy(2680328,1000),true);
await Case("gift-stack-over",Buy(2680328,1001),false);
await Case("gift-existing-stack-overflow",Buy(2680313,2),true);
await Case("title-quantity-two-denied",Buy(title,2),false);
await Case("title-separate-copy",Buy(title),true,edit:s=>Add(s,9,title,1));
await Case("title-full-equipment",Buy(title),false,edit:s=>FullEquipment(s));
await Case("title-expanded-equipment",Buy(title),true,edit:s=>{FullEquipment(s);s["inventory_expansion_stage"]=1;});
await Case("title-locked-empty-skipped",Buy(title),true,edit:s=>s["equipment_lock"]=new JsonObject{["9"]=null});
await Case("wallet-exact",Buy(1107,2),true,gold:400);
await Case("wallet-insufficient",Buy(1107,2),false,gold:399);
await Case("wallet-zero",Buy(title),false,gold:0);
await Case("zero-qty",Buy(1106,0),false);
await Case("lowest-level",Buy(1106),true,level:1);
await Case("wrong-room-town",Buy(1106),false,town:40,room:true);
await Case("wrong-room-area",Buy(1106),false,area:0,room:true);
await Case("wrong-phase",Buy(1106),false,phase:"Dungeon",plain:true);
await Case("unauthenticated",Buy(1106),false,authed:false,plain:true);
await Case("retired-owner",Buy(1106),false,current:false,plain:true);
await Case("wrong-npc-zero",Buy(1106,npcId:0),false,plain:true);
await Case("wrong-shop-zero",Buy(1106,shopId:0),false,plain:true);
await Case("locked-output-stack-skipped",Buy(1106),true,edit:s=>s["sort_lock"]=new JsonObject{["65"]=false});
await Case("locked-empty-output-skipped",Buy(1106),true,edit:s=>{Remove(s,65);s["equipment_lock"]=new JsonObject{["65"]=null};});
await Case("full-consumables",Buy(1106),false,edit:s=>FullConsume(s));
await Case("expanded-consumables",Buy(1106),true,edit:s=>{FullConsume(s);s["inventory_expansion_stage"]=1;});
await Case("quick-slot-fallback",Buy(1106),true,edit:s=>FullConsume(s,false));
await Case("quick-existing-stack",Buy(1106),true,edit:s=>Add(s,3,1106,2));
await Case("potion-overflow-existing-stack",Buy(1106),true,edit:s=>Amount(s,65,int.MaxValue));
await Case("full-material",Buy(2680328),false,edit:s=>FullMaterial(s));
await Case("expanded-material",Buy(2680328),true,edit:s=>{FullMaterial(s);s["inventory_expansion_stage"]=1;});
await Case("wrong-tab-gift-existing-skipped",Buy(2680328),true,edit:s=>Add(s,67,2680328,5));
await Case("stale-selected-raw",Buy(1106),false,stale:true);
await Case("stale-hidden-pool-token",Buy(1106),false,staleFixed:true);
await Case("world-save-fault",Buy(1106),false,fault:true);
await Case("ack-send-fault",Buy(1106),true,failAfter:0);
await Case("item-delta-send-fault",Buy(1106),true,failAfter:1);
await Case("gold-wallet-send-fault",Buy(1106),true,failAfter:2);
await Case("npc-quest-tail",Buy(1106),true,quest:true,edit:s=>s["accepted_quests"]=new JsonArray(62));
await Case("collection-quest-tail",Buy(1106),true,quest:true,edit:s=>s["accepted_quests"]=new JsonArray(5651));
await Case("quest-tail-send-fault",Buy(1106),true,quest:true,failAfter:3,edit:s=>s["accepted_quests"]=new JsonArray(62));
await Case("new-title-clears-stale-position-metadata",Buy(title),true,edit:s=>{s["durability"]=new JsonObject{["9"]=5,["10"]=7,["12"]=8};s["equipment_craft"]=new JsonObject{["9"]=JsonSerializer.SerializeToNode(new CharStore.CraftState(101030782))};s["change_ability"]=new JsonObject{["9"]=new JsonArray(101030782,5)};});
await Case("duplicate-unrelated",Buy(1106),false,edit:s=>Add(s,66,1112,2));
await Case("wrong-mode",Buy(1106,mode:1),false,plain:true);
await Case("wrong-length",Buy(1106)[..^1],false,plain:true);

// Actual ordinary Seria room, purchases, source pending frames, re-login
// preserves wallet and current role, then a different role on the same account.
Seed(sibling,gold:100);Seed(role,gold:1000,edit:s=>s["accepted_quests"]=new JsonArray(62));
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
async Task Select(byte index){var f=await Dispatch(server,actorTcp,stream,4,[index,0]);if(actorTcp.Selected?.Id!=(index==0?role.Id:sibling.Id)||!f.Any(v=>v[0]==1&&Op(v)==4&&v[16]==1))throw new InvalidOperationException("Actual Seria C4");await Sync(4,[index,0]);Clear();}
byte[] Area(uint town,byte area,ushort x,ushort y){var b=new byte[20];BitConverter.GetBytes(town).CopyTo(b,0);b[4]=area;BitConverter.GetBytes(x).CopyTo(b,5);BitConverter.GetBytes(y).CopyTo(b,7);b[9]=5;return b;}
await Select(0);
var tcp=new List<object>();int tcpCommits=0,tcpQuest=0;
async Task Step(ushort op,byte[] body,string kind,bool quest=false){
    var pending=await Prefix(stream);Clear();var before=Snapshot();var raw=Physical();long rev=Revision();
    await Dispatch(server,actorTcp,stream,op,body);await Sync(op,body);var frames=await Prefix(stream);Clear();
    if(kind=="move"){if(actorTcp.Town!=BitConverter.ToUInt32(body)||actorTcp.Area!=body[4]||Physical()!=raw)throw new InvalidOperationException("Actual Seria C36 transient non-public room");}
    else if(kind=="switch"){if(actorTcp.Selected?.Id!=sibling.Id||!frames.Any(v=>v[0]==1&&Op(v)==4&&v[16]==1))throw new InvalidOperationException("Actual sibling C4");}
    else if(kind=="commit"){if(!IsAck(frames[0],1)||Revision()!=rev+1||quest&&Op(frames[^1])!=561)throw new InvalidOperationException("Actual Seria success/tail");tcpCommits++;if(quest)tcpQuest++;}
    else if(Physical()!=raw||frames.Length!=(kind=="plain"?1:3)||!IsAck(frames[0],0)||!frames[0].AsSpan(16).SequenceEqual(new byte[]{0,4,0}))throw new InvalidOperationException("Actual Seria denied");
    tcp.Add(new{Opcode=op,Body=body,Kind=kind,Quest=quest,Pending=pending,Frames=frames,Before=before,After=Snapshot()});
}
await Step(21,Buy(1106,2),"commit",true);
await Step(21,Buy(2680313,2),"commit",true);
await Step(21,Buy(title),"commit",true);
await Step(21,Buy(1108,2),"deny");
await Step(36,Area(38,0,200,200),"move");
await Step(21,Buy(1106),"deny");
await Step(36,Area(38,1,450,234),"move");
await Step(21,Buy(1113),"commit",true);
await Dispatch(server,actorTcp,stream,7,[]);await Sync(7,[]);await Select(0);
await Step(21,Buy(1114),"relog-deny");
await Step(21,Buy(1106),"commit",true);
await Step(4,[1,0],"switch");
await Step(21,Buy(2680328),"commit");
await Step(21,Buy(title),"deny");
await Step(21,Buy(1106,npcId:0),"plain");
await Step(21,Buy(1106,mode:1),"plain");
await Step(21,Buy(1106)[..^1],"plain");
// Real original outer retirement: old Selected is not set to null.
// A fresh actual C4 owns the same role; old and new commands are distinguished.
await Dispatch(server,actorTcp,stream,7,[]);await Sync(7,[]);
Seed(sibling,gold:100);Seed(role,gold:500);
var ownerWarm=new GameServer(config,store,log,new AuthPending());
using(var w=new MemoryStream()){
    var a=Session(w,null,true,"CharacterList");var f=await Dispatch(ownerWarm,a,w,4,[0,0]);
    if(a.Selected?.Id!=role.Id||!f.Any(v=>v[0]==1&&Op(v)==4&&v[16]==1))throw new InvalidOperationException("Retired source warm C4");
    await Dispatch(ownerWarm,a,w,7,[]);
}
var retiredInitial=Snapshot();long retiredNow=DateTimeOffset.UtcNow.ToUnixTimeSeconds();
var retireHost=new GameServer(config,store,log,new AuthPending());using var oldWire=new MemoryStream();using var freshWire=new MemoryStream();
var oldActor=Session(oldWire,null,true,"CharacterList");var freshActor=Session(freshWire,null,true,"CharacterList");
async Task RetireSelect(GameSession a,MemoryStream w){var f=await Dispatch(retireHost,a,w,4,[0,0]);if(a.Selected?.Id!=role.Id||!f.Any(v=>v[0]==1&&Op(v)==4&&v[16]==1))throw new InvalidOperationException("Actual original replacement C4");await(Task)sync.Invoke(retireHost,[a,(ushort)4,new byte[]{0,0},false])!;w.SetLength(0);w.Position=0;}
await RetireSelect(oldActor,oldWire);
if(!((int[])unregister.Invoke(retireHost,[oldActor])!).Contains(role.Id)||oldActor.Selected?.Id!=role.Id)throw new InvalidOperationException("Retired original Selected remains");
await RetireSelect(freshActor,freshWire);
if((bool)currentPlayer.Invoke(retireHost,[oldActor])!||!(bool)currentPlayer.Invoke(retireHost,[freshActor])!)throw new InvalidOperationException("Actual outer ownership");
var retiredPending=new[]{await Prefix(oldWire),await Prefix(freshWire)};
var retiredBefore=Snapshot();var retiredRaw=Physical();var retiredRev=Revision();var retiredBody=Buy(1106);
var retiredFrames=await Dispatch(retireHost,oldActor,oldWire,21,retiredBody);
if(retiredFrames.Length!=1||!IsAck(retiredFrames[0],0)||!retiredFrames[0].AsSpan(16).SequenceEqual(new byte[]{0,20,0})||Physical()!=retiredRaw)throw new InvalidOperationException("Original retired selected C21 zero write");
var newFrames=await Dispatch(retireHost,freshActor,freshWire,21,retiredBody);
if(!IsAck(newFrames[0],1)||Revision()!=retiredRev+1||CharStore.GetGold(store.FindCharacter(role.Id)!)!=400)throw new InvalidOperationException("Original current selected C21 success after replacement");
File.WriteAllBytes(args[0],JsonSerializer.SerializeToUtf8Bytes(new{SourceCommit=source,RustCommit=rust,Catalog=catalog,Cases=cases,Commits=commits,SendFaults=sendFaults,TcpInitial=initial,TcpNow=tcpNow,Tcp=tcp,TcpCommits=tcpCommits,TcpQuest=tcpQuest,RetiredInitial=retiredInitial,RetiredNow=retiredNow,RetiredBefore=retiredBefore,RetiredAfter=Snapshot(),RetiredPending=retiredPending,RetiredBody=retiredBody,RetiredFrames=retiredFrames,NewFrames=newFrames}));
Console.WriteLine($"CSHARP_SERIA_GOLD_PASS catalog={catalog.Count} cases={cases.Count} commits={commits} sendFaults={sendFaults} tcp={tcp.Count} tcpCommits={tcpCommits} tcpQuest={tcpQuest} outer=1 retiredTcp=2");
sealed class FaultStream(int failAfter):MemoryStream{
    public int Attempts;public int FailAfter=failAfter;
    public override ValueTask WriteAsync(ReadOnlyMemory<byte> buffer,CancellationToken token=default){if(Attempts++==FailAfter)throw new IOException("Seria source send fault");return base.WriteAsync(buffer,token);}
}
