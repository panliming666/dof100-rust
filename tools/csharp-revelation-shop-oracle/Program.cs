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
const string owner="revelation_shop_owner";
const string ledger="chantri_mia_purchases";
const uint npc=100000606,shop=100000350,jar=10318088;
const int shard=10318087,ore=10312876;
if(store.Counts()!=(0,0)||!store.CreateAccount(owner,"economy-test-only"))throw new InvalidOperationException("Fresh source DB");
var role=store.CreateCharacter(owner,"米娅主角色",0,0,0)!;var sibling=store.CreateCharacter(owner,"米娅旁角色",0,1,0)!;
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

var expected=new (uint Item,long Currency,int Count,int Limit,int Stones,uint Restores)[]{
    (jar,shard,615,1,100,0),(10318089,shard,19,30,0,0),(10318090,shard,10,60,0,0),(10318091,shard,20,40,0,0),(10318092,shard,14,0,0,0),
    (10318080,shard,482,0,0,0),(10318082,shard,482,0,0,0),(10318084,shard,482,0,0,0),(10318086,shard,482,0,0,0),
    (10318128,10318089,1,0,0,10318089),(10318129,10318090,1,0,0,10318090),(10318130,10318091,1,0,0,10318091),(10318131,10318092,1,0,0,0)
};
var expectedHashes=new[]{
"9774a4ed83c6dba0880aa01e68649bb7eb767506f9180d153f61be0638b02ea3","c30046fc0c6033837dc2ce2f4b044adec60dee3d1748172b8e4570e101b37eab",
"554a183f08ab6301d4fbdbadc00174c92d2dded0556c30a516404d455d5fbccb","6d040d424301c4a3a69a961f4f5b124f432de9e1043c7fc07823cc9f8e5399fb",
"a4c146b7cc65d9679fe896ef70339e47d5bf87aaa44ecb9016bfb320f1c107d1","eab6c58f3c7b9e98e3e0e1b2431547abe6bdf4ced723c2c2740503798009f263",
"7b52413b9f39e5f396b00d5d87a0ab9499f183846f9be1dd1fcfd37fcef4b8a7","a45a858322bb3433feb8012030d3f883683fbc80c624c05ca5bd2c435b08bbff"};
var defs=typeof(GiftCatalog).GetField("Definitions",BindingFlags.Static|BindingFlags.NonPublic)!.GetValue(null)!;
var giftDefs=(Dictionary<long,string>)defs.GetType().GetProperty("Value")!.GetValue(defs)!;
var hashes=new[]{10318089,10318090,10318091,10318092,10318128,10318129,10318130,10318131}.Select(id=>Convert.ToHexString(SHA256.HashData(Encoding.UTF8.GetBytes(giftDefs[id]))).ToLowerInvariant()).ToArray();
if(!hashes.SequenceEqual(expectedHashes)||RevelationShop.Offers.Count!=13||CharStore.CategoryRange(shard).Start!=121||CharStore.CategoryRange(ore).Start!=121)throw new InvalidOperationException("Original Mia resources and materials");
long Capacity(long item)=>(long)typeof(CharStore).GetMethod("StackCapacity",BindingFlags.Static|BindingFlags.NonPublic)!.Invoke(null,[item])!;
var catalog=new List<object>();
foreach(var sku in expected){
    if(!RevelationShop.Offers.TryGetValue(sku.Item,out var p)||p.Currency!=sku.Currency||p.Count!=sku.Count||p.Limit!=sku.Limit||p.Stones!=sku.Stones||p.Restores!=sku.Restores)throw new InvalidOperationException("Original Mia offer "+sku.Item);
    long cap=Capacity(sku.Item);int start=CharStore.CategoryRange(sku.Item).Start;
    if(start!=65||CharStore.SeparateCopies(sku.Item)||RepairCatalog.MaxDurability((int)sku.Item)!=0||cap!=(sku.Item is 10318080 or 10318082 or 10318084 or 10318086?1000:int.MaxValue))throw new InvalidOperationException("Original Mia offer inventory layout "+sku.Item);
    catalog.Add(new{sku.Item,p.Currency,p.Count,p.Limit,p.Stones,p.Restores,Capacity=cap,Start=start});
}
int Week(DateTimeOffset time)=>((int)typeof(CharStore).GetMethod("RevelationDay",BindingFlags.Static|BindingFlags.NonPublic)!.Invoke(null,[time])!+4)/7;
var thursdayBefore=new DateTimeOffset(2026,12,24,5,59,59,TimeSpan.FromHours(8));var thursdayAfter=thursdayBefore.AddSeconds(1);
int beforeWeek=Week(thursdayBefore),afterWeek=Week(thursdayAfter),week=Week(DateTimeOffset.UtcNow);
if(afterWeek!=beforeWeek+1)throw new InvalidOperationException("Original Thursday CN06 boundary");
CharRow Seed(CharRow target,int level=100,uint quest=12353,Action<JsonObject>? edit=null){
    var state=(target.Id==role.Id?original:peerOriginal).DeepClone().AsObject();
    state["tutorial_finished"]=true;state["accepted_quests"]=new JsonArray();state["completed_quests"]=quest==0?new JsonArray():new JsonArray(quest);state["gold"]=500000;state["level"]=level;state["exp"]=CharStore.TotalExpForLevel(level);
    state["inventory"]=new JsonArray(new JsonArray(65,10318089,5),new JsonArray(66,10318090,5),new JsonArray(67,10318091,5),new JsonArray(68,10318092,5),new JsonArray(121,shard,5000),new JsonArray(122,shard,100),new JsonArray(123,ore,500),new JsonArray(363,3033,20),new JsonArray(367,3037,30));
    state.Remove(ledger);edit?.Invoke(state);
    return (CharRow?)commit.Invoke(store,[store.FindCharacter(target.Id)!,state.ToJsonString(),level])??throw new InvalidOperationException("Source seed");
}
byte[] Buy(uint item,uint qty=1,uint shopId=shop,uint npcId=npc,byte mode=0){
    var body=new byte[17];BitConverter.GetBytes(item).CopyTo(body,0);BitConverter.GetBytes(qty).CopyTo(body,4);BitConverter.GetBytes(shopId).CopyTo(body,8);BitConverter.GetBytes(npcId).CopyTo(body,12);body[16]=mode;return body;
}
GameSession Session(Stream stream,CharRow? selected,bool authed=true,string phase="Town",uint town=92,uint area=0,int x=566,int y=150)=>new(){Authed=authed,Account=authed?owner:null,Selected=selected,Roster=authed?store.ListCharacters(owner):[],Phase=phase,Town=town,Area=area,X=x,Y=y,Stream=stream,Perks=SoloPerks.Legacy,GamePort=10019,IsLoopback=true};
async Task<byte[][]> Prefix(MemoryStream stream){using var capture=new MemoryStream(stream.ToArray(),writable:false);var frames=new List<byte[]>();while(capture.Position<capture.Length)frames.Add(await Wire.ReadServerFrameAsync(capture,CancellationToken.None));return frames.ToArray();}
async Task<byte[][]> Dispatch(GameServer host,GameSession session,MemoryStream stream,ushort op,byte[] body){
    stream.SetLength(0);stream.Position=0;await(Task)core.Invoke(host,[stream,session,"mia-shop-source",op,body,null,null])!;return await Prefix(stream);
}
ushort Op(byte[] frame)=>BitConverter.ToUInt16(frame,1);
bool IsAck(byte[] frame,byte value)=>frame[0]==1&&Op(frame)==21&&frame[16]==value;
long Held(CharRow row,long item)=>CharStore.GetInventory(row).Where(e=>e.ItemId==item).Sum(e=>e.Count);
var cases=new List<object>();int commits=0,sendFaults=0;
async Task Case(string name,byte[] body,bool ok,int level=100,uint questId=12353,uint town=92,uint area=0,int x=566,int y=150,string phase="Town",bool authed=true,bool stale=false,bool staleFixed=false,bool fault=false,int failAfter=-1,bool quest=false,Action<JsonObject>? edit=null){
    Seed(sibling);var seed=Seed(role,level,questId,edit);
    var game=new GameServer(config,store,log,new AuthPending());using var wire=new FaultStream(-1);var actor=Session(wire,authed?seed:null,authed,phase,town,area,x,y);if(authed)register.Invoke(game,[actor]);
    var before=Snapshot();var raw=Physical();var rev=Revision();var docs=Rows("SELECT CONCAT(document_key,':',revision,':',payload) FROM cn100_documents ORDER BY document_key");
    if(stale){var state=JsonNode.Parse(seed.StateJson)!.AsObject();state["gold"]=500001;if(commit.Invoke(store,[seed,state.ToJsonString(),seed.Level])==null)throw new InvalidOperationException("Source stale row");before=Snapshot();raw=Physical();rev=Revision();}
    if(staleFixed){
        foreach(long count in new[]{21L,20L}){var peer=store.FindCharacter(sibling.Id)!;var state=JsonNode.Parse(peer.StateJson)!.AsObject();var slot=state["inventory"]!.AsArray().Select(x=>x!.AsArray()).Single(x=>x[0]!.GetValue<int>()==363);slot[2]=count;if(commit.Invoke(store,[peer,state.ToJsonString(),peer.Level])==null)throw new InvalidOperationException("Source fixed-token");}
        var row=store.FindCharacter(role.Id)!;if(row.StateJson!=seed.StateJson||row.FixedMaterialRevision==seed.FixedMaterialRevision)throw new InvalidOperationException("Original same-value old fixed token");
        before=Snapshot();raw=Physical();rev=Revision();
    }
    if(failAfter>=0)wire.FailAfter=failAfter;
    if(fault)Sql("CREATE TRIGGER mia_shop_fault BEFORE UPDATE ON cn100_world FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='isolated Mia failure'");
    byte[][] frames;bool failed=false;
    try{try{frames=await Dispatch(game,actor,wire,21,body);}catch(IOException)when(failAfter>=0){failed=true;frames=await Prefix(wire);}}finally{if(fault)Sql("DROP TRIGGER mia_shop_fault");}
    if(failed!=(failAfter>=0)||failed&&(frames.Length!=failAfter||!actor.TransportFailed))throw new InvalidOperationException("Original send prefix "+name);
    if(ok){
        if(name=="jar-expired-original-stock"){
            var old=JsonNode.Parse(seed.StateJson)!;
            var savedRaw=JsonNode.Parse(store.FindCharacter(role.Id)!.StateJson)!;
            long JarRaw(JsonNode s)=>s["inventory"]!.AsArray().Where(v=>v![1]!.GetValue<long>()==jar).Sum(v=>v![2]!.GetValue<long>());
            if(JarRaw(old)!=1||Held(seed,jar)!=0||JarRaw(savedRaw)!=1||Held(store.FindCharacter(role.Id)!,jar)!=1||old["special_item_inventory_week"]!.GetValue<string>()!=CharStore.DungeonCountsWeek(DateTimeOffset.UtcNow.AddDays(-7))||savedRaw["special_item_inventory_week"]!.GetValue<string>()!=CharStore.DungeonCountsWeek(DateTimeOffset.UtcNow))throw new InvalidOperationException("Original expired jar raw/effective replacement");
        }
        uint item=BitConverter.ToUInt32(body),qty=BitConverter.ToUInt32(body,4);var sku=RevelationShop.Offers[item];var saved=store.FindCharacter(role.Id)!;
        if(Revision()!=rev+1||Held(seed,sku.Currency)-Held(saved,sku.Currency)!=(long)qty*sku.Count||Held(seed,ore)-Held(saved,ore)!=(long)qty*sku.Stones||Held(saved,item)-Held(seed,item)!=qty||CharStore.GetGold(saved)!=CharStore.GetGold(seed)||CharStore.GetCera(saved)!=CharStore.GetCera(seed)||failAfter<0&&(!IsAck(frames[0],1)||frames.Length<3||Op(frames[frames.Length-(quest?2:1)])!=14||quest&&Op(frames[^1])!=561))throw new InvalidOperationException("Original Mia purchase "+name);
        commits++;
    }else if(Physical()!=raw||frames.Length!=1||!IsAck(frames[0],0)||!frames[0].AsSpan(16).SequenceEqual(new byte[]{0,4,0}))throw new InvalidOperationException("Original denied mutation "+name);
    if(!Rows("SELECT CONCAT(document_key,':',revision,':',payload) FROM cn100_documents ORDER BY document_key").SequenceEqual(docs))throw new InvalidOperationException("Unexpected source document "+name);
    if(failed)sendFaults++;
    cases.Add(new{Name=name,Body=body,Before=before,After=Snapshot(),Selected=authed?seed:null,SelectedFixedRevision=seed.FixedMaterialRevision,Owner=authed,Town=town,Area=area,X=x,Y=y,Phase=phase,Committed=ok,SaveFault=fault,FailAfter=failAfter,Frames=frames,Now=DateTimeOffset.UtcNow.ToUnixTimeSeconds()});
}
void Amount(JsonObject s,int slot,long amount)=>((JsonArray)((JsonArray)s["inventory"]!).Single(v=>v![0]!.GetValue<int>()==slot)!)[2]=amount;
void Add(JsonObject s,int slot,long item,long amount){var inv=(JsonArray)s["inventory"]!;int at=0;while(at<inv.Count&&inv[at]![0]!.GetValue<int>()<slot)at++;inv.Insert(at,new JsonArray(slot,item,amount));}
void Remove(JsonObject s,int slot){var inv=(JsonArray)s["inventory"]!;var row=inv.Single(v=>v![0]!.GetValue<int>()==slot);inv.Remove(row);}
void Mark(JsonObject s,uint item,int value)=>s[ledger]=new JsonObject{[item.ToString()]=value};
void Full(JsonObject s,bool quick=true){foreach(int slot in Enumerable.Range(65,4))Remove(s,slot);foreach(int slot in Enumerable.Range(65,32))Add(s,slot,3038,1);if(quick)foreach(int slot in Enumerable.Range(3,6))Add(s,slot,3038,1);}
foreach(var sku in expected)await Case("sku-"+sku.Item,Buy(sku.Item),true);
await Case("jar-prior-week",Buy(jar),true,edit:s=>Mark(s,jar,week-1));
await Case("jar-expired-original-stock",Buy(jar),true,questId:12363,edit:s=>{
    Mark(s,jar,week-1);Add(s,69,jar,1);Amount(s,121,4385);Amount(s,123,400);
    s["special_item_inventory_week"]=CharStore.DungeonCountsWeek(DateTimeOffset.UtcNow.AddDays(-7));
});
await Case("jar-current-week",Buy(jar),false,edit:s=>Mark(s,jar,week));
await Case("jar-future-week",Buy(jar),false,edit:s=>Mark(s,jar,week+1));
await Case("jar-over-one",Buy(jar,2),false);
await Case("jar-insufficient-shard",Buy(jar),false,edit:s=>{Amount(s,121,514);Amount(s,122,100);});
await Case("jar-insufficient-ore",Buy(jar),false,edit:s=>Amount(s,123,99));
await Case("jar-locked-ore",Buy(jar),false,edit:s=>s["sort_lock"]=new JsonObject{["123"]=false});
await Case("jar-ascending-two-shard-stacks",Buy(jar),true,edit:s=>{Amount(s,121,515);Amount(s,122,100);});
await Case("limit-box89-exact",Buy(10318089),true,edit:s=>Mark(s,10318089,29));
await Case("limit-box89-exhausted",Buy(10318089),false,edit:s=>Mark(s,10318089,30));
await Case("limit-box90-exact",Buy(10318090),true,edit:s=>Mark(s,10318090,59));
await Case("limit-box91-exact",Buy(10318091),true,edit:s=>Mark(s,10318091,39));
await Case("limit-request-too-large",Buy(10318091,41),false);
await Case("ledger-invalid-string",Buy(10318089),false,edit:s=>s[ledger]="opaque");
await Case("counter-invalid-string",Buy(10318089),false,edit:s=>s[ledger]=new JsonObject{["10318089"]="1"});
await Case("counter-invalid-negative",Buy(10318089),false,edit:s=>Mark(s,10318089,-1));
await Case("counter-invalid-over-i32",Buy(10318089),false,edit:s=>s[ledger]=new JsonObject{["10318089"]=2147483648L});
await Case("unlimited-ignores-opaque-ledger",Buy(10318092),true,edit:s=>s[ledger]="opaque");
await Case("refund-decrements",Buy(10318128),true,edit:s=>Mark(s,10318089,2));
await Case("refund-clamp-zero",Buy(10318129,2),true,edit:s=>Mark(s,10318090,1));
await Case("refund-legacy-overcount",Buy(10318130),true,edit:s=>Mark(s,10318091,100));
await Case("refund-unlimited-ignores-ledger",Buy(10318131),true,edit:s=>s[ledger]="opaque");
await Case("zero",Buy(10318092,0),false);
await Case("cost-multiplication-overflow",Buy(10318092,uint.MaxValue),false);
await Case("bead-max-stack",Buy(10318080,1000),true,edit:s=>Amount(s,121,482000));
await Case("bead-over-stack",Buy(10318080,1001),false,edit:s=>Amount(s,121,482482));
await Case("wrong-item",Buy(3038),false);
await Case("wrong-npc-zero",Buy(10318092,npcId:0),false);
await Case("wrong-shop-zero",Buy(10318092,shopId:0),false);
await Case("wrong-town",Buy(10318092),false,town:91);
await Case("wrong-area",Buy(10318092),false,area:1);
await Case("wrong-level",Buy(10318092),false,level:99);
await Case("wrong-missing-quest",Buy(10318092),false,questId:0);
await Case("alternative-quest",Buy(10318092),true,questId:12363);
await Case("wrong-distance-x",Buy(10318092),false,x:747);
await Case("wrong-distance-y",Buy(10318092),false,y:281);
await Case("original-extra-y-reach",Buy(10318092),true,y:251);
await Case("exact-distance-edge",Buy(10318092),true,x:746,y:280);
await Case("wrong-phase",Buy(10318092),false,phase:"Dungeon");
await Case("unauthenticated",Buy(10318092),false,authed:false);
await Case("locked-input-skips-eligible",Buy(10318092),true,edit:s=>s["sort_lock"]=new JsonObject{["121"]=false});
await Case("wrong-tab-input-skipped",Buy(10318092),true,edit:s=>{Add(s,69,shard,14);Amount(s,121,1);});
await Case("full-consumables",Buy(10318092),false,edit:s=>Full(s));
await Case("expanded-consumables",Buy(10318092),true,edit:s=>{Full(s);s["inventory_expansion_stage"]=1;});
await Case("quick-position-fallback",Buy(10318092),true,edit:s=>Full(s,false));
await Case("existing-quick-stack",Buy(10318092),true,edit:s=>Add(s,3,10318092,1));
await Case("existing-overflow",Buy(10318092),true,edit:s=>Amount(s,68,int.MaxValue));
await Case("refund-quick-input-eligible",Buy(10318128),true,edit:s=>Add(s,3,10318089,1));
await Case("refund-full-reuses-paid-slot",Buy(10318128),true,edit:s=>{Full(s);var v=((JsonArray)s["inventory"]!).Single(i=>i![0]!.GetValue<int>()==65)!.AsArray();v[1]=10318089;v[2]=1;});
await Case("stale-selected-raw",Buy(10318092),false,stale:true);
await Case("stale-hidden-token",Buy(10318092),false,staleFixed:true);
await Case("world-save-fault",Buy(10318092),false,fault:true);
await Case("ack-send-fault",Buy(10318092),true,failAfter:0);
await Case("item-delta-send-fault",Buy(10318092),true,failAfter:1);
await Case("gold-wallet-send-fault",Buy(10318092),true,failAfter:3);
await Case("npc-quest-tail",Buy(10318092),true,quest:true,edit:s=>s["accepted_quests"]=new JsonArray(62));
await Case("collection-quest-tail",Buy(10318092),true,quest:true,edit:s=>s["accepted_quests"]=new JsonArray(5651));
await Case("quest-tail-send-fault",Buy(10318092),true,quest:true,failAfter:4,edit:s=>s["accepted_quests"]=new JsonArray(62));
await Case("consumed-metadata-preserve-order",Buy(10318092),true,edit:s=>{Amount(s,121,14);s["durability"]=new JsonObject{["68"]=1,["121"]=5,["122"]=7,["123"]=8};s["equipment_craft"]=new JsonObject{["121"]=JsonSerializer.SerializeToNode(new CharStore.CraftState(shard))};s["change_ability"]=new JsonObject{["121"]=new JsonArray(shard,5)};});
await Case("wrong-mode",Buy(10318092,mode:1),false);
await Case("wrong-length",Buy(10318092)[..^1],false);
await Case("duplicate-unrelated",Buy(10318092),false,edit:s=>Add(s,66,10318090,1));

// Original store entry accepts a controlled DateTimeOffset. Verify next-week
// purchase from the actual source method with current-week persisted ledger.
Seed(sibling);var futureSeed=Seed(role,edit:s=>Mark(s,jar,week));
var futureBefore=Snapshot();var wallBefore=DateTimeOffset.UtcNow;var futureTime=wallBefore.AddDays(7);
if(store.BuyRevelationItem(futureSeed,jar,1,futureTime) is not {} futureResult||JsonNode.Parse(futureResult.Row.StateJson)![ledger]![jar.ToString()]!.GetValue<int>()!=week+1||Held(futureSeed,shard)-Held(futureResult.Row,shard)!=615||Held(futureSeed,ore)-Held(futureResult.Row,ore)!=100)throw new InvalidOperationException("Original next-week jar transaction");
// The original store parameter controls the Mia ledger only; WithInventory
// uses the actual UTC clock via SetSpiritWeek. Record both exact source weeks.
var sourceInventoryWeek=CharStore.DungeonCountsWeek(DateTimeOffset.UtcNow);
var futureInventoryWeek=CharStore.DungeonCountsWeek(futureTime);
if(sourceInventoryWeek!=CharStore.DungeonCountsWeek(wallBefore)||JsonNode.Parse(futureResult.Row.StateJson)!["special_item_inventory_week"]!.GetValue<string>()!=sourceInventoryWeek||futureInventoryWeek==sourceInventoryWeek)throw new InvalidOperationException("Original current and controlled-future weekly inventory stamps");
var futureAfter=Snapshot();

// Real permanent vendor, role-local limits and weekly jar re-login.
Seed(sibling,quest:12363);Seed(role,edit:s=>{s[ledger]=new JsonObject{[jar.ToString()]=week-1,["10318089"]=29};});
var warm=new GameServer(config,store,log,new AuthPending());
for(byte i=0;i<2;i++)using(var w=new MemoryStream()){
    var a=Session(w,null,true,"CharacterList");var f=await Dispatch(warm,a,w,4,[i,0]);if(a.Selected?.Id!=(i==0?role.Id:sibling.Id)||!f.Any(v=>v[0]==1&&Op(v)==4&&v[16]==1))throw new InvalidOperationException("Original warm C4");await Dispatch(warm,a,w,7,[]);
}
var initial=Snapshot();long tcpNow=DateTimeOffset.UtcNow.ToUnixTimeSeconds();
var server=new GameServer(config,store,log,new AuthPending());using var stream=new MemoryStream();var actorTcp=Session(stream,null,true,"CharacterList");
var sync=typeof(GameServer).GetMethod("SyncTownPresenceAsync",Private)!;
async Task Sync(ushort op,byte[] body)=>await(Task)sync.Invoke(server,[actorTcp,op,body,false])!;
void Clear(){stream.SetLength(0);stream.Position=0;}
async Task Select(byte index){var f=await Dispatch(server,actorTcp,stream,4,[index,0]);if(actorTcp.Selected?.Id!=(index==0?role.Id:sibling.Id)||!f.Any(v=>v[0]==1&&Op(v)==4&&v[16]==1))throw new InvalidOperationException("Actual Mia C4");await Sync(4,[index,0]);Clear();}
byte[] Area(uint town,byte area,ushort x,ushort y){var b=new byte[20];BitConverter.GetBytes(town).CopyTo(b,0);b[4]=area;BitConverter.GetBytes(x).CopyTo(b,5);BitConverter.GetBytes(y).CopyTo(b,7);b[9]=5;return b;}
byte[] Walk(ushort x,ushort y){var b=new byte[7];BitConverter.GetBytes(x).CopyTo(b,0);BitConverter.GetBytes(y).CopyTo(b,2);b[4]=5;return b;}
await Select(0);
var tcp=new List<object>();int tcpCommits=0;
async Task Step(ushort op,byte[] body,string kind){
    var pending=await Prefix(stream);Clear();var before=Snapshot();var raw=Physical();long rev=Revision();
    await Dispatch(server,actorTcp,stream,op,body);await Sync(op,body);var frames=await Prefix(stream);Clear();
    if(kind=="move"){if(actorTcp.Town!=92||actorTcp.Area!=0||actorTcp.X!=BitConverter.ToUInt16(body,5)||actorTcp.Y!=BitConverter.ToUInt16(body,7)||Physical()!=raw)throw new InvalidOperationException("Actual Mia C36 at NPC no public save");}
    else if(kind=="walk"){if(actorTcp.Town!=92||actorTcp.Area!=0||actorTcp.X!=BitConverter.ToUInt16(body,0)||actorTcp.Y!=BitConverter.ToUInt16(body,2)||Physical()!=raw)throw new InvalidOperationException("Actual Mia C35");}
    else if(kind=="switch"){if(actorTcp.Selected?.Id!=sibling.Id||!frames.Any(v=>v[0]==1&&Op(v)==4&&v[16]==1))throw new InvalidOperationException("Actual Mia sibling C4");}
    else if(kind=="commit"){if(Revision()!=rev+1||!IsAck(frames[0],1))throw new InvalidOperationException("Actual Mia purchase");tcpCommits++;}
    else if(Physical()!=raw||frames.Length!=1||!IsAck(frames[0],0)||!frames[0].AsSpan(16).SequenceEqual(new byte[]{0,4,0}))throw new InvalidOperationException("Actual Mia denied");
    tcp.Add(new{Opcode=op,Body=body,Kind=kind,Pending=pending,Frames=frames,Before=before,After=Snapshot()});
}
await Step(36,Area(92,0,566,150),"move");
await Step(21,Buy(jar),"commit");
await Step(21,Buy(jar),"deny");
await Step(21,Buy(10318089),"commit");
await Step(21,Buy(10318089),"deny");
await Step(21,Buy(10318128),"commit");
await Step(21,Buy(10318089),"commit");
await Step(21,Buy(10318080),"commit");
await Step(35,Walk(100,150),"walk");
await Step(21,Buy(10318092),"deny");
await Step(35,Walk(566,150),"walk");
await Step(21,Buy(10318092),"commit");
await Dispatch(server,actorTcp,stream,7,[]);await Sync(7,[]);await Select(0);
await Step(21,Buy(jar),"relog-deny");
await Step(36,Area(92,0,566,150),"move");
await Step(21,Buy(jar),"deny");
await Step(21,Buy(10318089),"deny");
await Step(21,Buy(10318131),"commit");
await Step(4,[1,0],"switch");
await Step(36,Area(92,0,566,150),"move");
await Step(21,Buy(jar),"commit");
await Step(21,Buy(jar),"deny");
File.WriteAllBytes(args[0],JsonSerializer.SerializeToUtf8Bytes(new{SourceCommit=source,RustCommit=rust,Hashes=hashes,Catalog=catalog,Week=week,BoundaryBefore=thursdayBefore.ToUnixTimeSeconds(),BoundaryAfter=thursdayAfter.ToUnixTimeSeconds(),BeforeWeek=beforeWeek,AfterWeek=afterWeek,Cases=cases,Commits=commits,SendFaults=sendFaults,FutureBefore=futureBefore,FutureAfter=futureAfter,FutureSelected=futureSeed,FutureSelectedFixedRevision=futureSeed.FixedMaterialRevision,FutureNow=futureTime.ToUnixTimeSeconds(),SourceInventoryWeek=sourceInventoryWeek,FutureInventoryWeek=futureInventoryWeek,TcpInitial=initial,TcpNow=tcpNow,Tcp=tcp,TcpCommits=tcpCommits}));
Console.WriteLine($"CSHARP_MIA_SHOP_PASS catalog={catalog.Count} cases={cases.Count} commits={commits} sendFaults={sendFaults} tcp={tcp.Count} tcpCommits={tcpCommits} sourceFuture=1 weekBoundary=1");
sealed class FaultStream(int failAfter):MemoryStream{
    public int Attempts;public int FailAfter=failAfter;
    public override ValueTask WriteAsync(ReadOnlyMemory<byte> buffer,CancellationToken token=default){if(Attempts++==FailAfter)throw new IOException("Mia source send fault");return base.WriteAsync(buffer,token);}
}
