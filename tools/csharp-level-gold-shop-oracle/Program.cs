using FreshRoot;
using MySqlConnector;
using System.Reflection;
using System.Text;
using System.Text.Json;
using System.Text.Json.Nodes;
using System.Text.RegularExpressions;
using System.Security.Cryptography;
const BindingFlags Private=BindingFlags.Instance|BindingFlags.NonPublic;
bool observe600x=args.Length==2&&args[0]=="--ordinary-shop-600x-use";
bool emit600xFixture=args.Length==2&&args[0]=="--ordinary-shop-600x-native-fixture";
bool only600x=observe600x||emit600xFixture;
if(args.Length!=1&&!only600x)throw new ArgumentException("Explicit evidence output or private observation directory");
var source=Environment.GetEnvironmentVariable("SOURCE_COMMIT")!;
var rust=Environment.GetEnvironmentVariable("RUST_COMMIT")!;
if(source!="68d38fbd5e2a26e6cbef6a500325a27299ddac1f"||!Regex.IsMatch(rust,"^[a-f0-9]{40}$"))throw new InvalidOperationException("Pinned source and rust commits");
var connection=Environment.GetEnvironmentVariable("CN100_MYSQL_CONNECTION")!;
var options=new MySqlConnectionStringBuilder(connection);
if(options.Server!="127.0.0.1"||options.Port!=33360||options.UserID!="cn100_audit"||
    !Regex.IsMatch(options.Database,"^dnf100_game_source_[0-9]+$"))throw new InvalidOperationException("Dedicated source DB");
var dir=only600x?Path.GetFullPath(args[1]):Path.GetDirectoryName(Path.GetFullPath(args[0]))!;
if(only600x){
    // Caller creates an empty private directory under its own temporary root.
    // Observation exports only aggregate counts. The explicitly separate
    // native-fixture mode writes the twelve exact paid purchase snapshots
    // only into its disposable private directory, never as public output.
    var temp=Path.GetFullPath(Environment.GetEnvironmentVariable("RUNNER_TEMP")??Path.GetTempPath());
    var relative=Path.GetRelativePath(temp,dir);
    string prefix=emit600xFixture?"level-gold-600x-native-":"level-gold-600x-";
    if(!Regex.IsMatch(relative,"^"+prefix+"[A-Za-z0-9]+$")||
        !Directory.Exists(dir)||Directory.EnumerateFileSystemEntries(dir).Any())
        throw new InvalidOperationException("Dedicated private observation directory");
}else Directory.CreateDirectory(dir);
var config=new AppConfig();CharStore.InitializeMySql(config);
var log=new FileLog(Path.Combine(dir,"source-log"));var store=new CharStore(config,log,Path.Combine(dir,"source-world"));
const string owner="level_gold_shop_owner";
if(store.Counts()!=(0,0)||!store.CreateAccount(owner,"economy-test-only"))throw new InvalidOperationException("Fresh source DB");
var role=store.CreateCharacter(owner,"沿途主角色",0,0,0)!;var sibling=store.CreateCharacter(owner,"沿途旁角色",1,1,0)!;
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

var listings=new (uint Npc,uint Shop,uint Item,int Price,uint Town,uint Area)[]{
    (1,2,3175,10,38,0),(1,2,3161,500,38,0),(4,3,3162,5000,39,3),(4,3,3163,50000,39,3),
    (11,4,3164,100000,40,1),(29,49,3175,10,40,0),(29,49,3161,500,40,0),
    (29,49,3162,5000,40,0),(29,49,3163,50000,40,0),(29,49,3164,100000,40,0),
        (5,5,6003,10,39,4),
        (5,5,6002,100,39,4),
        (5,5,6001,360,39,4),
        (5,5,6004,60,39,4),
        (5,5,6009,200,39,4),
        (5,5,6005,300,39,4),
        (5,5,6012,510,39,4),
        (5,5,6006,80,39,4),
        (5,5,6007,240,39,4),
        (5,5,6008,570,39,4),
        (5,5,6010,340,39,4),
        (5,5,6013,720,39,4),
        (154,72,1170,3000,17,1),
        (154,72,1182,3000,17,1),
        (154,72,1158,3000,17,1),
        (154,72,1164,3000,17,1),
        (154,72,1194,3000,17,1),
        (154,72,1179,3000,17,1),
        (154,72,1155,3000,17,1),
        (154,72,1161,3000,17,1),
        (154,72,1152,3000,17,1),
        (154,72,1167,3000,17,1),
        (154,72,1173,3000,17,1),
        (154,72,1176,3000,17,1),
        (154,72,6003,10,17,1),
        (154,72,6002,100,17,1),
        (154,72,6001,360,17,1),
        (154,72,6004,60,17,1),
        (154,72,6009,200,17,1),
        (154,72,6005,300,17,1),
        (154,72,6012,510,17,1),
        (154,72,6006,80,17,1),
        (154,72,6007,240,17,1),
        (154,72,6008,570,17,1),
        (154,72,6010,340,17,1),
        (154,72,6013,720,17,1),
    (124,55,10000224,1000000,11,1),
    (72,50,10160931,100000,38,5),
    (72,50,10161084,1000000,38,5),
    (610,265,10305900,20000,54,0)
};
var cap=typeof(CharStore).GetMethod("StackCapacity",BindingFlags.Static|BindingFlags.NonPublic)!;
// The optional observation checks only existing ordinary NPC5 shop SKUs.
uint[] plainCandidates=[6001,6002,6003,6004,6005,6006,6007,6008,6009,6010,6012,6013];
var observedListings=listings.Where(x=>x.Npc==5&&x.Shop==5&&x.Town==39&&x.Area==4&&plainCandidates.Contains(x.Item)).ToArray();
if(only600x&&(observedListings.Length!=12||!observedListings.Select(x=>x.Item).Order().SequenceEqual(plainCandidates)))
    throw new InvalidOperationException("Exact original 600x shop candidates");
string boosterHash="";
if(!only600x){
    var defs=typeof(GiftCatalog).GetField("Definitions",BindingFlags.Static|BindingFlags.NonPublic)!.GetValue(null)!;
    var giftDefs=(Dictionary<long,string>)defs.GetType().GetProperty("Value")!.GetValue(defs)!;
    boosterHash=Convert.ToHexString(SHA256.HashData(Encoding.UTF8.GetBytes(giftDefs[10161084]))).ToLowerInvariant();
    if(boosterHash!="d35a6b3e2b09488a69c467a552dfa32853abcf5ea646044eb4b31d6e7b8ee141")throw new InvalidOperationException("Original Simona booster definition");
}
var catalog=new List<object>();
foreach(var entry in only600x?observedListings:listings){
    var offer=LevelShops.Find(role,entry.Town,entry.Area,entry.Npc,entry.Shop,entry.Item);
    var maximum=(long)cap.Invoke(null,[(long)entry.Item])!;
    int start=entry.Item is 10000224 or 10160931?121:65;
    if(offer==null||offer.Price!=entry.Price||offer.Gear||offer.Material!=0||offer.Cera!=0||offer.Jobs!=65535||offer.Limit!=(entry.Item is 1170 or 1182 or 1158 or 1164 or 1194 or 1179 or 1155 or 1161 or 1152 or 1167 or 1173 or 1176 or 10305900 ? 1000:65535)||maximum!=(entry.Item==10305900?1000:int.MaxValue)||CharStore.CategoryRange(entry.Item)!=(start,start+55)||CharStore.SeparateCopies(entry.Item)||Enumerable.Range(0,16).Any(job=>LevelShops.Find(role with {Job=job},entry.Town,entry.Area,entry.Npc,entry.Shop,entry.Item)==null)||LevelShops.Find(role with {Job=16},entry.Town,entry.Area,entry.Npc,entry.Shop,entry.Item)!=null)throw new InvalidOperationException("Original gold catalog "+entry);
    catalog.Add(new{entry.Npc,entry.Shop,entry.Item,entry.Price,entry.Town,entry.Area,Capacity=maximum,offer.Jobs,offer.Limit,Start=start,End=start+55});
}
CharRow Seed(CharRow target,int level=100,uint quest=3156,Action<JsonObject>? edit=null){
    var state=(target.Id==role.Id?original:peerOriginal).DeepClone().AsObject();
    state["tutorial_finished"]=true;state["accepted_quests"]=new JsonArray();state["completed_quests"]=quest==0?new JsonArray():new JsonArray(3156,3159,3194);state["gold"]=500000;state["level"]=level;state["exp"]=CharStore.TotalExpForLevel(level);
    state["inventory"]=new JsonArray(new JsonArray(363,3033,20),new JsonArray(367,3037,30));
    edit?.Invoke(state);
    return (CharRow?)commit.Invoke(store,[store.FindCharacter(target.Id)!,state.ToJsonString(),level])??throw new InvalidOperationException("Source seed");
}
byte[] Buy(uint item,uint qty=1,uint shopId=2,uint npcId=1,byte mode=0){
    var body=new byte[17];BitConverter.GetBytes(item).CopyTo(body,0);BitConverter.GetBytes(qty).CopyTo(body,4);BitConverter.GetBytes(shopId).CopyTo(body,8);BitConverter.GetBytes(npcId).CopyTo(body,12);body[16]=mode;return body;
}
GameSession Session(Stream stream,CharRow? selected,bool authed=true,string phase="Town",uint town=38,uint area=0,int x=5,int y=5)=>new(){Authed=authed,Account=authed?owner:null,Selected=selected,Roster=authed?store.ListCharacters(owner):[],Phase=phase,Town=town,Area=area,X=x,Y=y,Stream=stream,Perks=SoloPerks.Legacy,GamePort=10019,IsLoopback=true};
async Task<byte[][]> Prefix(MemoryStream stream){using var capture=new MemoryStream(stream.ToArray(),writable:false);var frames=new List<byte[]>();while(capture.Position<capture.Length)frames.Add(await Wire.ReadServerFrameAsync(capture,CancellationToken.None));return frames.ToArray();}
async Task<byte[][]> Dispatch(GameServer host,GameSession session,MemoryStream stream,ushort op,byte[] body){
    stream.SetLength(0);stream.Position=0;await(Task)core.Invoke(host,[stream,session,"level-gold-shop-source",op,body,null,null])!;return await Prefix(stream);
}
ushort Op(byte[] frame)=>BitConverter.ToUInt16(frame,1);
bool IsAck(byte[] frame,byte value)=>frame[0]==1&&Op(frame)==21&&frame[16]==value;
long Held(CharRow row,long item)=>CharStore.GetInventory(row).Where(e=>e.ItemId==item).Sum(e=>e.Count);
var cases=new List<object>();int commits=0,sendFaults=0;
async Task Case(string name,byte[] body,bool ok,int level=100,uint questId=3156,uint town=38,uint area=0,int x=5,int y=5,string phase="Town",bool authed=true,bool stale=false,bool staleFixed=false,bool fault=false,int failAfter=-1,bool quest=false,Action<JsonObject>? edit=null){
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
    if(fault)Sql("CREATE TRIGGER level_gold_fault BEFORE UPDATE ON cn100_world FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='isolated level gold failure'");
    byte[][] frames;bool failed=false;
    try{try{frames=await Dispatch(game,actor,wire,21,body);}catch(IOException)when(failAfter>=0){failed=true;frames=await Prefix(wire);}}finally{if(fault)Sql("DROP TRIGGER level_gold_fault");}
    if(failed!=(failAfter>=0)||failed&&(frames.Length!=failAfter||!actor.TransportFailed))throw new InvalidOperationException("Original send prefix "+name);
    if(ok){
        uint item=BitConverter.ToUInt32(body),qty=BitConverter.ToUInt32(body,4),shopId=BitConverter.ToUInt32(body,8),npcId=BitConverter.ToUInt32(body,12);
        var sku=listings.Single(v=>v.Npc==npcId&&v.Shop==shopId&&v.Item==item);
        var saved=store.FindCharacter(role.Id)!;
        if(Revision()!=rev+1||Held(saved,item)-Held(seed,item)!=qty||CharStore.GetGold(seed)-CharStore.GetGold(saved)!=(long)sku.Price*qty||CharStore.GetCera(saved)!=CharStore.GetCera(seed)||failAfter<0&&(!IsAck(frames[0],1)||frames.Length<3||Op(frames[frames.Length-(quest?2:1)])!=14||quest&&Op(frames[^1])!=561))throw new InvalidOperationException("Original gold purchase "+name);
        commits++;
    }else if(Physical()!=raw||frames.Length!=1||!IsAck(frames[0],0)||!frames[0].AsSpan(16).SequenceEqual(new byte[]{0,4,0}))throw new InvalidOperationException("Original denied mutation "+name);
    if(!Rows("SELECT CONCAT(document_key,':',revision,':',payload) FROM cn100_documents ORDER BY document_key").SequenceEqual(docs))throw new InvalidOperationException("Unexpected source document "+name);
    if(failed)sendFaults++;
    cases.Add(new{Name=name,Body=body,Before=before,After=Snapshot(),Selected=authed?seed:null,SelectedFixedRevision=seed.FixedMaterialRevision,Owner=authed,Town=town,Area=area,X=x,Y=y,Phase=phase,Committed=ok,SaveFault=fault,FailAfter=failAfter,Frames=frames,Now=DateTimeOffset.UtcNow.ToUnixTimeSeconds()});
}
void Add(JsonObject s,int slot,long item,long amount){var inv=(JsonArray)s["inventory"]!;int at=0;while(at<inv.Count&&inv[at]![0]!.GetValue<int>()<slot)at++;inv.Insert(at,new JsonArray(slot,item,amount));}
void Full(JsonObject s,bool quick=true){foreach(int slot in Enumerable.Range(65,32))Add(s,slot,3038,1);if(quick)foreach(int slot in Enumerable.Range(3,6))Add(s,slot,3038,1);}
// Narrow source fixture mode for the Rust service regression. The same
// existing Case function generates only the twelve exact original SKU
// purchase snapshots; no C44 call, no unrelated source cases, no target
// stack seeded. Actual original use behavior was separately observed.
if(emit600xFixture){
    foreach(var sku in observedListings)
        await Case("sku-"+sku.Npc+"-"+sku.Item,Buy(sku.Item,1,sku.Shop,sku.Npc),true,town:sku.Town,area:sku.Area);
    if(cases.Count!=12||commits!=12||sendFaults!=0)
        throw new InvalidOperationException("Incomplete private 600x purchase fixture");
    File.WriteAllBytes(Path.Combine(dir,"source.json"),JsonSerializer.SerializeToUtf8Bytes(
        new{SourceCommit=source,RustCommit=rust,Catalog=catalog,Cases=cases}));
    Console.WriteLine("CSHARP_LEVEL_GOLD_600X_FIXTURE_PASS sku=12 paid=12");
    return;
}
// Actual source observation only: each tested stack is the exact one
// purchased through the original current-owner shop from the same source
// baseline as the existing SKU test. No source stock is granted or seeded,
// and no generic Rust C44 route is changed. Unexpected/special outcomes are
// separately counted and are not evidence of ordinary no-effect use.
if(observe600x){
    int bought=0,ordinary=0,refused=0,other=0;
    string[] OwnerPeers()=>Rows("SELECT snapshot_json FROM cn100_characters WHERE character_id<>"+role.Id+" ORDER BY ordinal_value");
    string[] Accounts()=>Rows("SELECT snapshot_json FROM cn100_accounts ORDER BY ordinal_value");
    string[] Documents()=>Rows("SELECT CONCAT(document_key,':',revision,':',payload) FROM cn100_documents ORDER BY document_key");
    foreach(var sku in observedListings){
        if(RegularPotions.Items.ContainsKey(sku.Item)||RegularPotions.RequiresSeparateAction(sku.Item)||
            ExpertSupplies.Rule(sku.Item)!=null||CharStore.CategoryRange(sku.Item)!=(65,120))
            throw new InvalidOperationException("Original 600x metadata not ordinary");
        Seed(sibling);
        var seed=Seed(role);
        if(Held(seed,sku.Item)!=0)throw new InvalidOperationException("600x baseline must not contain test item");
        using var wire=new FaultStream(-1);
        var game=new GameServer(config,store,log,new AuthPending());
        var actor=Session(wire,seed,true,"Town",sku.Town,sku.Area);
        register.Invoke(game,[actor]);
        if(!(bool)currentPlayer.Invoke(game,[actor])!)
            throw new InvalidOperationException("600x owner not current");
        long startRevision=Revision();
        var docs=Documents();
        var buyFrames=await Dispatch(game,actor,wire,21,Buy(sku.Item,1,sku.Shop,sku.Npc));
        var paid=store.FindCharacter(role.Id)!;
        if(buyFrames.Length<3||!IsAck(buyFrames[0],1)||Op(buyFrames[^1])!=14||
           Revision()!=startRevision+1||Held(paid,sku.Item)!=1||
           CharStore.GetGold(seed)-CharStore.GetGold(paid)!=sku.Price||
           CharStore.GetCera(seed)!=CharStore.GetCera(paid)||!Documents().SequenceEqual(docs)||
           !(bool)currentPlayer.Invoke(game,[actor])!||actor.Selected?.Id!=paid.Id)
            throw new InvalidOperationException("600x original paid purchase not established");
        bought++;

        var held=CharStore.GetInventory(paid).Single(x=>x.ItemId==sku.Item);
        if(held.Count!=1||!CharStore.AllowedBagPosition(paid,held.ItemId,held.Slot)||
           CharStore.LockedInBag(paid,held.Slot))
            throw new InvalidOperationException("600x original paid holding not legal");
        ushort slot=checked((ushort)held.Slot);
        const uint instance=1;
        byte[] useBody=[..BitConverter.GetBytes(slot),0,..BitConverter.GetBytes(instance),..BitConverter.GetBytes(sku.Item),0,0,0,0];
        byte[] ackBody=[1,..BitConverter.GetBytes(slot),0,..BitConverter.GetBytes(instance),..BitConverter.GetBytes(sku.Item)];
        var timerBefore=actor.PotionReadyAt.OrderBy(x=>x.Key).ToArray();
        var before=Physical();var rev=Revision();
        var peers=OwnerPeers();var accounts=Accounts();
        string globals=Scalar("SELECT globals_json FROM cn100_world WHERE singleton=1");

        var frames=await Dispatch(game,actor,wire,44,useBody);
        var saved=store.FindCharacter(role.Id)!;
        bool sameAncillary=actor.PotionReadyAt.OrderBy(x=>x.Key).SequenceEqual(timerBefore)&&
            Documents().SequenceEqual(docs)&&OwnerPeers().SequenceEqual(peers)&&
            Accounts().SequenceEqual(accounts)&&Scalar("SELECT globals_json FROM cn100_world WHERE singleton=1")==globals&&
            (bool)currentPlayer.Invoke(game,[actor])!&&actor.Selected?.Id==saved.Id&&
            CharStore.GetGold(saved)==CharStore.GetGold(paid)&&CharStore.GetCera(saved)==CharStore.GetCera(paid);
        bool plainAck=frames.Length==2&&frames[0][0]==1&&Op(frames[0])==44&&
            frames[0].AsSpan(16).SequenceEqual(ackBody)&&frames[1][0]==0&&Op(frames[1])==14&&
            frames[1].AsSpan(16).SequenceEqual(Packets.UpdateItem14(slot,uint.MaxValue,0,CharStore.GetUnsealed(saved),CharStore.GetDurability(saved)));
        // Compare the complete StateJson except the exact paid inventory
        // row. This detects any title, cooldown, HP/MP or other durable effect.
        var expected=JsonNode.Parse(paid.StateJson)!.AsObject();
        var bag=expected["inventory"]!.AsArray();
        var purchasedRow=bag.Single(x=>x!.AsArray()[0]!.GetValue<int>()==slot&&
            x.AsArray()[1]!.GetValue<long>()==sku.Item&&x.AsArray()[2]!.GetValue<long>()==1);
        bag.Remove(purchasedRow);
        bool exactOrdinary=plainAck&&sameAncillary&&Revision()==rev+1&&Held(saved,sku.Item)==0&&
            JsonNode.DeepEquals(JsonNode.Parse(saved.StateJson),expected)&&
            (saved with {StateJson=paid.StateJson})==paid;
        bool exactRefused=frames.Length>=1&&frames[0][0]==1&&Op(frames[0])==44&&frames[0][16]==0&&
            sameAncillary&&Physical()==before;
        if(exactOrdinary)ordinary++;
        else if(exactRefused)refused++;
        else other++;
    }
    if(bought!=12||ordinary+refused+other!=12)throw new InvalidOperationException("600x observation incomplete");
    // Deliberately export only aggregate counts, not stock/rows/frames or
    // credentials. A nonordinary result never authorizes an implementation.
    Console.WriteLine($"CSHARP_LEVEL_GOLD_600X_USE_OBSERVED sku=12 paid={bought} ordinary={ordinary} refused={refused} other={other}");
    return;
}
foreach(var sku in listings)await Case("sku-"+sku.Npc+"-"+sku.Item,Buy(sku.Item,1,sku.Shop,sku.Npc),true,town:sku.Town,area:sku.Area,edit:sku.Price>500000?(s=>s["gold"]=sku.Price):null);
await Case("alternate-west-coast",Buy(3164,1,4,11),true,town:40,area:4);
await Case("alternate-roger-deferred-parent",Buy(3164,1,49,29),true,town:40,area:3);
// Preserve the actual successful original case, but do not count the native unsupported parent area as parity.
var deferredOriginal=cases[^1];cases.RemoveAt(cases.Count-1);commits--;
await Case("apothecary-deferred-parent",Buy(6003,1,5,5),true,town:45,area:2);
var deferredApothecary=cases[^1];cases.RemoveAt(cases.Count-1);commits--;
await Case("simona-material-deferred-parent",Buy(10160931,1,50,72),true,town:44,area:0);
var deferredTowerMaterial=cases[^1];cases.RemoveAt(cases.Count-1);commits--;
await Case("simona-booster-deferred-parent",Buy(10161084,1,50,72),true,town:44,area:0,edit:s=>s["gold"]=1000000);
var deferredTowerBooster=cases[^1];cases.RemoveAt(cases.Count-1);commits--;
await Case("material-merge",Buy(10000224,1,55,124),true,town:11,area:1,edit:s=>{s["gold"]=1000000;Add(s,121,10000224,5);});
await Case("material-wrong-tab-skipped",Buy(10000224,1,55,124),true,town:11,area:1,edit:s=>{s["gold"]=1000000;Add(s,65,10000224,1);});
await Case("material-full-no-quick",Buy(10000224,1,55,124),false,town:11,area:1,edit:s=>{s["gold"]=1000000;foreach(int i in Enumerable.Range(121,32))Add(s,i,3038,1);});
await Case("material-expanded",Buy(10000224,1,55,124),true,town:11,area:1,edit:s=>{s["gold"]=1000000;foreach(int i in Enumerable.Range(121,32))Add(s,i,3038,1);s["inventory_expansion_stage"]=1;});
await Case("material-lock-uses-next",Buy(10000224,1,55,124),true,town:11,area:1,edit:s=>{s["gold"]=1000000;Add(s,121,10000224,1);s["sort_lock"]=new JsonObject{["121"]=false};});
await Case("booster-quick",Buy(10161084,1,50,72),true,town:38,area:5,edit:s=>{s["gold"]=1000000;Full(s,false);});
await Case("booster-insufficient-gold",Buy(10161084,1,50,72),false,town:38,area:5,edit:s=>s["gold"]=999999);
await Case("fish-other-area",Buy(10305900,1,265,610),true,town:54,area:1);
await Case("fish-quantity-exact",Buy(10305900,1000,265,610),true,town:54,area:0,edit:s=>s["gold"]=20000000);
await Case("fish-quantity-over",Buy(10305900,1001,265,610),false,town:54,area:0,edit:s=>s["gold"]=20020000);
await Case("fish-physical-cap-merge",Buy(10305900,1,265,610),true,town:54,area:0,edit:s=>Add(s,65,10305900,999));
await Case("fish-physical-full-allocates-fresh",Buy(10305900,1,265,610),true,town:54,area:0,edit:s=>Add(s,65,10305900,1000));
await Case("fish-locked-merge",Buy(10305900,1,265,610),true,town:54,area:0,edit:s=>{Add(s,65,10305900,999);s["sort_lock"]=new JsonObject{["65"]=false};});
await Case("alternate-154",Buy(1152,1,72,154),true,town:70,area:1);
await Case("level-one-154-no-quest",Buy(1152,1,72,154),true,level:1,questId:0,town:17,area:1);
await Case("154-exact-1000",Buy(1152,1000,72,154),true,town:17,area:1,edit:s=>s["gold"]=3000000);
await Case("154-over-1000",Buy(1152,1001,72,154),false,town:17,area:1,edit:s=>s["gold"]=3003000);
await Case("154-merge-1000",Buy(1152,1,72,154),true,town:17,area:1,edit:s=>Add(s,65,1152,999));
await Case("154-do-not-reselect-over-offer-limit",Buy(1152,1,72,154),false,town:17,area:1,edit:s=>{Add(s,65,1152,1000);Add(s,66,1152,1);});
await Case("154-physical-overflow-select-next",Buy(1152,1,72,154),true,town:17,area:1,edit:s=>{Add(s,65,1152,int.MaxValue);Add(s,66,1152,1);});
await Case("154-insufficient-gold",Buy(1152,1,72,154),false,town:17,area:1,edit:s=>s["gold"]=2999);
await Case("154-locked-merge-new-slot",Buy(1152,1,72,154),true,town:17,area:1,edit:s=>{Add(s,65,1152,1);s["sort_lock"]=new JsonObject{["65"]=false};});
await Case("level-one-no-quest",Buy(3175),true,level:1,questId:0);
await Case("wrong-town",Buy(3175),false,town:39,area:3);
await Case("wrong-area",Buy(3175),false,area:1);
await Case("wrong-phase",Buy(3175),false,phase:"Dungeon");
await Case("unauthenticated",Buy(3175),false,authed:false);
await Case("quantity-zero",Buy(3175,0),false);
await Case("over-limit-quantity",Buy(3175,65536),false,edit:s=>s["gold"]=700000);
await Case("max-quantity",Buy(3175,65535),true,edit:s=>s["gold"]=700000);
await Case("exact-gold",Buy(3161,2),true,edit:s=>s["gold"]=1000);
await Case("insufficient-gold",Buy(3161,2),false,edit:s=>s["gold"]=999);
await Case("merge",Buy(3175,2),true,edit:s=>Add(s,65,3175,5));
await Case("merge-exact-offer-limit",Buy(3175,2),true,edit:s=>Add(s,65,3175,65533));
await Case("merge-offer-limit-do-not-reselect",Buy(3175),false,edit:s=>{Add(s,65,3175,65535);Add(s,66,3175,1);});
await Case("physical-overflow-select-next",Buy(3175),true,edit:s=>{Add(s,65,3175,int.MaxValue);Add(s,66,3175,1);});
await Case("quick-merge",Buy(3175),true,edit:s=>Add(s,3,3175,1));
await Case("locked-merge-uses-fresh-slot",Buy(3175),true,edit:s=>{Add(s,65,3175,1);s["sort_lock"]=new JsonObject{["65"]=false};});
await Case("wrong-tab-stack-skipped",Buy(3175),true,edit:s=>Add(s,121,3175,1));
await Case("full",Buy(3175),false,edit:s=>Full(s));
await Case("quick-fallback",Buy(3175),true,edit:s=>Full(s,false));
await Case("expanded-slot",Buy(3175),true,edit:s=>{Full(s);s["inventory_expansion_stage"]=1;});
await Case("stale-selected",Buy(3175),false,stale:true);
await Case("stale-hidden-token",Buy(3175),false,staleFixed:true);
await Case("sql-fault",Buy(3175),false,fault:true);
await Case("ack-send-fault",Buy(3175),true,failAfter:0);
await Case("item-send-fault",Buy(3175),true,failAfter:1);
await Case("wallet-send-fault",Buy(3175),true,failAfter:2);
await Case("npc-quest-tail",Buy(3175),true,quest:true,edit:s=>s["accepted_quests"]=new JsonArray(62));
await Case("quest-tail-send-fault",Buy(3175),true,quest:true,failAfter:3,edit:s=>s["accepted_quests"]=new JsonArray(62));
await Case("wrong-length",Buy(3175)[..^1],false);
await Case("wrong-mode",Buy(3175,mode:1),false);
void FundTravel(JsonObject s){s["gold"]=5000000;s["completed_quests"]=new JsonArray(3156,3159,3194,6359,3616,3280,5936);}
Seed(sibling,edit:FundTravel);Seed(role,edit:FundTravel);
var warm=new GameServer(config,store,log,new AuthPending());
for(byte i=0;i<2;i++)using(var w=new MemoryStream()){
    var a=Session(w,null,true,"CharacterList");var f=await Dispatch(warm,a,w,4,[i,0]);if(a.Selected?.Id!=(i==0?role.Id:sibling.Id)||!f.Any(v=>v[0]==1&&Op(v)==4&&v[16]==1))throw new InvalidOperationException("Original warm C4");await Dispatch(warm,a,w,7,[]);
}
var initial=Snapshot();long tcpNow=DateTimeOffset.UtcNow.ToUnixTimeSeconds();
var server=new GameServer(config,store,log,new AuthPending());using var stream=new MemoryStream();var actorTcp=Session(stream,null,true,"CharacterList");
var sync=typeof(GameServer).GetMethod("SyncTownPresenceAsync",Private)!;
async Task Sync(ushort op,byte[] body)=>await(Task)sync.Invoke(server,[actorTcp,op,body,false])!;
void Clear(){stream.SetLength(0);stream.Position=0;}
async Task Select(byte index){var f=await Dispatch(server,actorTcp,stream,4,[index,0]);if(actorTcp.Selected?.Id!=(index==0?role.Id:sibling.Id)||!f.Any(v=>v[0]==1&&Op(v)==4&&v[16]==1))throw new InvalidOperationException("Actual level gold C4");await Sync(4,[index,0]);Clear();}
byte[] Area(uint town,byte area,ushort x,ushort y){var b=new byte[20];BitConverter.GetBytes(town).CopyTo(b,0);b[4]=area;BitConverter.GetBytes(x).CopyTo(b,5);BitConverter.GetBytes(y).CopyTo(b,7);b[9]=5;return b;}
await Select(0);
var tcp=new List<object>();int tcpCommits=0;
async Task Step(ushort op,byte[] body,string kind){
    var pending=await Prefix(stream);Clear();var before=Snapshot();var raw=Physical();long rev=Revision();
    await Dispatch(server,actorTcp,stream,op,body);await Sync(op,body);var frames=await Prefix(stream);Clear();
    if(kind is "move" or "relog-move" or "relog-sibling"){if(actorTcp.Town!=BitConverter.ToUInt32(body,0)||actorTcp.Area!=body[4]||actorTcp.X!=BitConverter.ToUInt16(body,5)||actorTcp.Y!=BitConverter.ToUInt16(body,7)||Physical()!=raw)throw new InvalidOperationException("Actual level gold C36 at NPC no public save");}
    else if(kind=="switch"){if(actorTcp.Selected?.Id!=sibling.Id||!frames.Any(v=>v[0]==1&&Op(v)==4&&v[16]==1))throw new InvalidOperationException("Actual level gold sibling C4");}
    else if(kind=="commit"){if(Revision()!=rev+1||!IsAck(frames[0],1))throw new InvalidOperationException("Actual level gold purchase");tcpCommits++;}
    else if(Physical()!=raw||frames.Length!=1||!IsAck(frames[0],0)||!frames[0].AsSpan(16).SequenceEqual(new byte[]{0,4,0}))throw new InvalidOperationException("Actual level gold denied");
    tcp.Add(new{Opcode=op,Body=body,Kind=kind,Pending=pending,Frames=frames,Before=before,After=Snapshot()});
}
await Step(36,Area(38,0,5,5),"move");
await Step(21,Buy(3175,2),"commit");
await Step(21,Buy(3162,1,3,4),"deny");
await Step(36,Area(39,3,5,5),"move");
await Step(21,Buy(3162,1,3,4),"commit");
await Step(21,Buy(3163,1,3,4),"commit");
await Step(36,Area(40,1,5,5),"move");
await Step(21,Buy(3164,1,4,11),"commit");
await Step(36,Area(40,0,5,5),"move");
await Step(21,Buy(3175,1,49,29),"commit");
await Dispatch(server,actorTcp,stream,7,[]);await Sync(7,[]);await Select(0);
await Step(36,Area(40,0,5,5),"relog-move");
await Step(21,Buy(3161,1,49,29),"commit");
await Step(4,[1,0],"switch");
await Step(36,Area(38,0,5,5),"move");
await Step(21,Buy(3175),"commit");
await Step(36,Area(39,4,5,5),"move");
await Step(21,Buy(6003,1,5,5),"commit");
await Step(21,Buy(6013,1,5,5),"commit");
await Step(36,Area(17,1,5,5),"move");
await Step(21,Buy(1152,1,72,154),"commit");
await Step(21,Buy(6001,1,72,154),"commit");
await Step(21,Buy(1152,1001,72,154),"deny");
await Step(36,Area(70,1,5,5),"move");
await Dispatch(server,actorTcp,stream,7,[]);await Sync(7,[]);await Select(1);
await Step(36,Area(70,1,5,5),"relog-sibling");
await Step(21,Buy(1194,1,72,154),"commit");
await Step(36,Area(11,1,5,5),"move");
await Step(21,Buy(10000224,1,55,124),"commit");
await Step(36,Area(38,5,5,5),"move");
await Step(21,Buy(10160931,1,50,72),"commit");
await Step(21,Buy(10161084,1,50,72),"commit");
await Step(36,Area(54,0,5,5),"move");
await Step(21,Buy(10305900,1,265,610),"commit");
await Step(36,Area(54,1,5,5),"move");
await Step(21,Buy(10305900,1,265,610),"commit");
// A fresh actual C4 owns the same role; old and new commands are distinguished.
await Dispatch(server,actorTcp,stream,7,[]);await Sync(7,[]);
Seed(sibling);Seed(role,edit:s=>s["gold"]=500);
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
var retiredArea=Area(38,0,5,5);
async Task<byte[][]> RetireMove(GameSession a,MemoryStream w){
    var raw=Physical();var f=await Dispatch(retireHost,a,w,36,retiredArea);
    await(Task)sync.Invoke(retireHost,[a,(ushort)36,retiredArea,false])!;
    f=await Prefix(w);w.SetLength(0);w.Position=0;
    if(a.Town!=38||a.Area!=0||Physical()!=raw)throw new InvalidOperationException("Original owner area no write");
    return f;
}
var oldMove=await RetireMove(oldActor,oldWire);
if(!((int[])unregister.Invoke(retireHost,[oldActor])!).Contains(role.Id)||oldActor.Selected?.Id!=role.Id)throw new InvalidOperationException("Retired original Selected remains");
await RetireSelect(freshActor,freshWire);
var freshMove=await RetireMove(freshActor,freshWire);
if((bool)currentPlayer.Invoke(retireHost,[oldActor])!||!(bool)currentPlayer.Invoke(retireHost,[freshActor])!)throw new InvalidOperationException("Actual outer ownership");
var retiredPending=new[]{await Prefix(oldWire),await Prefix(freshWire)};
var retiredBefore=Snapshot();var retiredRaw=Physical();var retiredRev=Revision();var retiredBody=Buy(3175);
var retiredFrames=await Dispatch(retireHost,oldActor,oldWire,21,retiredBody);
if(retiredFrames.Length!=1||!IsAck(retiredFrames[0],0)||!retiredFrames[0].AsSpan(16).SequenceEqual(new byte[]{0,20,0})||Physical()!=retiredRaw)throw new InvalidOperationException("Original retired selected C21 zero write");
var newFrames=await Dispatch(retireHost,freshActor,freshWire,21,retiredBody);
if(!IsAck(newFrames[0],1)||Revision()!=retiredRev+1||CharStore.GetGold(store.FindCharacter(role.Id)!)!=490)throw new InvalidOperationException("Original current selected C21 success after replacement");
File.WriteAllBytes(args[0],JsonSerializer.SerializeToUtf8Bytes(new{SourceCommit=source,RustCommit=rust,Catalog=catalog,BoosterHash=boosterHash,DeferredOriginal=deferredOriginal,DeferredApothecary=deferredApothecary,DeferredTowerMaterial=deferredTowerMaterial,DeferredTowerBooster=deferredTowerBooster,Cases=cases,Commits=commits,SendFaults=sendFaults,TcpInitial=initial,TcpNow=tcpNow,Tcp=tcp,TcpCommits=tcpCommits,RetiredInitial=retiredInitial,RetiredNow=retiredNow,RetiredBefore=retiredBefore,RetiredAfter=Snapshot(),RetiredPending=retiredPending,RetiredArea=retiredArea,OldMove=oldMove,FreshMove=freshMove,RetiredBody=retiredBody,RetiredFrames=retiredFrames,NewFrames=newFrames}));
Console.WriteLine($"CSHARP_LEVEL_GOLD_PASS catalog={catalog.Count} cases={cases.Count} commits={commits} sendFaults={sendFaults} tcp={tcp.Count} tcpCommits={tcpCommits} retiredTcp=2 deferredArea=4");
sealed class FaultStream(int failAfter):MemoryStream{
    public int Attempts;public int FailAfter=failAfter;
    public override ValueTask WriteAsync(ReadOnlyMemory<byte> buffer,CancellationToken token=default){if(Attempts++==FailAfter)throw new IOException("Mia source send fault");return base.WriteAsync(buffer,token);}
}
