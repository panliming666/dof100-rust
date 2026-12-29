using System.Reflection;
using System.Text;
using System.Text.Json;
using System.Text.Json.Nodes;
using FreshRoot;
using MySqlConnector;

const BindingFlags Private=BindingFlags.Instance|BindingFlags.NonPublic;
try {
Encoding.RegisterProvider(CodePagesEncodingProvider.Instance);
string Required(string name)=>Environment.GetEnvironmentVariable(name)??throw new InvalidOperationException("Explicit isolated fixture environment required");
bool Hex(string value,string prefix,int count)=>value.StartsWith(prefix)&&value.Length==prefix.Length+count&&value[prefix.Length..].All(c=>c is >= '0' and <= '9' or >= 'a' and <= 'f');
if(args.Length!=1)throw new ArgumentException("Explicit private output required");
string output=Path.GetFullPath(args[0]);Directory.CreateDirectory(Path.GetDirectoryName(output)!);
string connection=Required("CN100_MYSQL_CONNECTION"),owner=Required("RUST_COIN_CASH_ACCOUNT"),user=Required("RUST_COIN_CASH_SQL_USER"),password=Required("RUST_COIN_CASH_LOGIN_PASSWORD"),mac=Required("RUST_COIN_CASH_MAC");
var options=new MySqlConnectionStringBuilder(connection);
if(options.Server!="127.0.0.1"||options.Port!=33360||options.UserID!=user||!Hex(user,"cn100_audit_",12)||!Hex(owner,"coincash_",8)||!Hex(options.Password,"",48)||!Hex(password,"",48)||!Hex(mac,"",12)||!options.Database.StartsWith("dnf100_coincash_source_")||!options.Database["dnf100_coincash_source_".Length..].All(char.IsAsciiDigit))throw new InvalidOperationException("Explicit isolated coin-cash schema required");
var config=new AppConfig();CharStore.InitializeMySql(config);var log=new FileLog(Path.Combine(Path.GetDirectoryName(output)!,"source-log"));var store=new CharStore(config,log,Path.Combine(Path.GetDirectoryName(output)!,"source-world"));
if(store.Counts()!=(0,0)||!store.CreateAccount(owner,password))throw new InvalidOperationException("Fresh isolated source account required");
var main=store.CreateCharacter(owner,"复活币主角",0,0,0)??throw new InvalidOperationException("Unique main required");var sibling=store.CreateCharacter(owner,"复活币同户",0,1,0)??throw new InvalidOperationException("Unique sibling required");
var commit=typeof(CharStore).GetMethod("CommitCharacterState",Private,null,[typeof(CharRow),typeof(string),typeof(int)],null)!;
CharRow Save(CharRow before,JsonObject root)=>(CharRow?)commit.Invoke(store,[before,root.ToJsonString(),60])??throw new InvalidOperationException("Original setup commit rejected");
var initial=JsonNode.Parse(main.StateJson)!.AsObject();initial["cera"]=1000000;initial["tutorial_finished"]=true;initial["inventory"]!.AsArray().Add(new JsonArray(363,3033,23));main=Save(main,initial);
var pending=new AuthPending();var auth=new AuthHttpHost(store,log,pending);var login=(ValueTuple<int,object>)typeof(AuthHttpHost).GetMethod("Login",Private)!.Invoke(auth,[JsonSerializer.SerializeToUtf8Bytes(new{account=owner,password,mac}),null])!;if(login.Item1!=200)throw new InvalidOperationException("Original HTTP login failed");
var game=new GameServer(config,store,log,pending);using var stream=new MemoryStream();var session=new GameSession{Stream=stream,GamePort=10019,Perks=SoloPerks.Legacy,IsLoopback=true};var dispatch=typeof(GameServer).GetMethod("DispatchAsync",Private)!;
await(Task)dispatch.Invoke(game,[stream,session,"coin-cash-source",(ushort)585,new byte[8].Concat(Encoding.ASCII.GetBytes(mac)).ToArray()])!;
await(Task)dispatch.Invoke(game,[stream,session,"coin-cash-source",(ushort)8,Array.Empty<byte>()])!;
await(Task)dispatch.Invoke(game,[stream,session,"coin-cash-source",(ushort)4,new byte[]{0,0}])!;
if(!session.Authed||session.Phase!="Town"||session.Selected?.Id!=main.Id)throw new InvalidOperationException("Original selected owner required");
using var sql=new MySqlConnection(connection);sql.Open();
object Checkpoint(){long revision;JsonElement globals;using(var q=new MySqlCommand("SELECT revision,globals_json FROM cn100_world WHERE singleton=1",sql))using(var r=q.ExecuteReader()){r.Read();revision=r.GetInt64(0);globals=JsonSerializer.Deserialize<JsonElement>(r.GetString(1));}var rows=new List<JsonElement>();using(var q=new MySqlCommand("SELECT snapshot_json FROM cn100_characters ORDER BY ordinal_value",sql))using(var r=q.ExecuteReader())while(r.Read())rows.Add(JsonSerializer.Deserialize<JsonElement>(r.GetString(0)));return new{Revision=revision,Globals=globals,Rows=rows};}
var apply=typeof(GameServer).GetMethod("ApplyTicketRow",BindingFlags.Static|BindingFlags.NonPublic)!;
var baseline=JsonNode.Parse(store.FindCharacter(main.Id)!.StateJson)!.AsObject();
void Seed(JsonArray? inventory=null,int balance=1000000,Action<JsonObject>? edit=null){
    var root=(JsonObject)baseline.DeepClone();root["cera"]=balance;root.Remove("skill_switch_cn");
    root["future_asset_state"]=new JsonObject{["Version"]=17,["Text"]="保留原字段",["Nested"]=new JsonArray(1,null,"unchanged")};
    root["inventory"]=inventory?.DeepClone()??new JsonArray();root["inventory"]!.AsArray().Add(new JsonArray(363,3033,23));edit?.Invoke(root);
    Save(store.FindCharacter(main.Id)!,root);
    apply.Invoke(null,[session,store.FindCharacter(main.Id)!]);session.Phase="Town";
}
byte[] Body(uint product,int count){var body=new byte[4+count*15];body[2]=(byte)count;for(int index=0;index<count;index++)BitConverter.GetBytes(product).CopyTo(body,7+index*15);return body;}
var property=typeof(CharRow).GetProperty("FixedMaterialRevision",BindingFlags.Instance|BindingFlags.Public|BindingFlags.NonPublic)!;
var core=typeof(GameServer).GetMethod("DispatchCoreAsync",Private)!;var cases=new List<object>();
async Task Check(string name,uint product,int count,bool expected,int? error=null,string? fault=null){
    Console.WriteLine("COIN_CASH_CASE "+name);var before=Checkpoint();var selected=JsonSerializer.SerializeToElement(session.Selected);var token=property.GetValue(session.Selected);bool rawMatches=store.FindCharacter(main.Id)!.StateJson==session.Selected!.StateJson;var freshToken=property.GetValue(store.FindCharacter(main.Id));
    long[][] NonCoin(CharRow row)=>CharStore.GetInventory(row).Where(item=>item.ItemId!=1).OrderBy(item=>item.Slot).Select(item=>new long[]{item.Slot,item.ItemId,item.Count}).ToArray();var nonCoinBefore=NonCoin(session.Selected);
    if(fault!=null){using var trigger=new MySqlCommand("CREATE TRIGGER coin_cash_guard BEFORE UPDATE ON "+fault+" FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='fixture'",sql);trigger.ExecuteNonQuery();}
    long now=DateTimeOffset.UtcNow.ToUnixTimeSeconds();stream.SetLength(0);stream.Position=0;
    try{await(Task)core.Invoke(game,[stream,session,"coin-cash-source",(ushort)64,Body(product,count),null!,null!])!;}finally{if(fault!=null){using var trigger=new MySqlCommand("DROP TRIGGER coin_cash_guard",sql);trigger.ExecuteNonQuery();}}
    var after=Checkpoint();stream.Position=0;var frames=new List<byte[]>();while(stream.Position<stream.Length)frames.Add(await Wire.ReadServerFrameAsync(stream,CancellationToken.None));
    if(frames.Count!=(expected?count+2:2)||frames[0][0]!=1||BitConverter.ToUInt16(frames[0],1)!=64||frames[0][16]!=(expected?1:0)||!expected&&frames[0][17]!=error)throw new InvalidOperationException("Original coin purchase outcome changed");
    var beforeView=JsonSerializer.SerializeToNode(before)!;var afterView=JsonSerializer.SerializeToNode(after)!;if(afterView["Revision"]!.GetValue<long>()!=beforeView["Revision"]!.GetValue<long>()+(expected?1:0)||!expected&&!JsonNode.DeepEquals(beforeView,afterView))throw new InvalidOperationException("Original coin purchase durable boundary changed");
    var nonCoinAfter=NonCoin(session.Selected!);if(!nonCoinBefore.Zip(nonCoinAfter,(first,second)=>first.SequenceEqual(second)).All(equal=>equal)||nonCoinBefore.Length!=nonCoinAfter.Length)throw new InvalidOperationException("Original coin purchase changed non-coin getter rows");
    if(!JsonNode.DeepEquals(JsonNode.Parse(selected.GetProperty("StateJson").GetString()!)!["future_asset_state"],JsonNode.Parse(session.Selected!.StateJson)!["future_asset_state"]))throw new InvalidOperationException("Original unknown asset state changed");
    cases.Add(new{Name=name,Product=product,Count=count,Body=Body(product,count),Now=now,Phase=session.Phase,Selected=selected,SelectedFixedRevision=token,CurrentFixedRevision=freshToken,RawMatchesCurrent=rawMatches,Before=before,After=after,NonCoinBefore=nonCoinBefore,NonCoinAfter=nonCoinAfter,Success=expected,Error=error,FaultTable=fault,Frames=frames});
}
uint[] products=[100000,100001,100002,100003,100004];
foreach(uint product in products)foreach(int count in new[]{1,3,32}){Seed();await Check("product-"+product+"-count-"+count,product,count,true);await Check("repeat-"+product+"-count-"+count,product,count,true);}
foreach(uint product in products){Seed(balance:(int)CashShopCatalog.Offers[product].Cera-1);await Check("insufficient-"+product,product,1,false,11);}
Seed(new JsonArray(new JsonArray(3,1,2),new JsonArray(3,1,3),new JsonArray(65,1,4)));await Check("aggregate-legacy-coins",100004,1,true);
var full=new JsonArray();for(int slot=3;slot<=8;slot++)full.Add(new JsonArray(slot,8474,1));for(int slot=65;slot<=96;slot++)full.Add(new JsonArray(slot,8474,1));Seed(full);await Check("full-normal-bag",100004,1,true);
Seed(new JsonArray(new JsonArray(1,1,7)),edit:root=>root["inventory_locks"]=new JsonObject{["1"]=true});await Check("canonical-coin-lock-is-not-placement",100004,1,true);
Seed(new JsonArray(new JsonArray(70,8474,2,new JsonObject{["legacy"]=true}),new JsonArray(65,8474,3),new JsonArray(65,6002,4)));await Check("preserve-noncoin-duplicate-slots",100004,1,false,20);
Seed(new JsonArray(new JsonArray(1,1,int.MaxValue-1)));await Check("exact-int32-limit",100004,1,true);
Seed(new JsonArray(new JsonArray(1,1,int.MaxValue)));await Check("coin-int32-overflow",100004,1,false,20);
Seed();session.Phase="Dungeon";await Check("current-dungeon-purchase",100004,1,true);
Seed();await Check("world-save-failure",100004,1,false,20,"cn100_world");Seed();await Check("role-save-failure",100004,1,false,20,"cn100_characters");
Seed();var changed=store.FindCharacter(main.Id)!;var wallet=JsonNode.Parse(changed.StateJson)!.AsObject();wallet["cera"]=1000001;Save(changed,wallet);await Check("stale-raw-wallet",100004,1,false,20);
Seed();foreach(int delta in new[]{1,-1}){var row=store.FindCharacter(sibling.Id)!;var root=JsonNode.Parse(row.StateJson)!.AsObject();var fixedRow=root["inventory"]!.AsArray().Single(raw=>raw![0]!.GetValue<int>()==363)!;fixedRow[2]=fixedRow[2]!.GetValue<int>()+delta;Save(row,root);}await Check("stale-fixed-version",100004,1,false,20);
Seed(new JsonArray(new JsonArray(65,8474,2)),edit:root=>{foreach(string key in new[]{"spirit_stone_inventory_week","raid_ticket_inventory_week","pc_room_inventory_day","special_item_inventory_week","monday_shop_inventory_week","cash_item_inventory_month"})root[key]="20000101";root["adventure_item_expiry"]=new JsonObject{["65"]=new JsonArray(8474,DateTimeOffset.UtcNow.ToUnixTimeSeconds()+100000)};});await Check("period-cleanup-preserves-unknown-state",100004,1,true);
Seed(edit:root=>{root["unsealed"]=new JsonObject{["1"]=new JsonObject{["count"]=1,["ids"]=new JsonArray(1),["w1"]=new JsonArray(1),["w2"]=new JsonArray(1)}};root["durability"]=new JsonObject{["1"]=17};});await Check("clear-empty-canonical-metadata",100004,1,true);
if(cases.Count!=48)throw new InvalidOperationException("Complete coin fixture required");
JsonElement account;using(var q=new MySqlCommand("SELECT snapshot_json FROM cn100_accounts WHERE account_id=@owner",sql)){q.Parameters.AddWithValue("@owner",owner);account=JsonSerializer.Deserialize<JsonElement>((string)q.ExecuteScalar()!);}
typeof(GameServer).GetMethod("UnregisterOnline",Private)!.Invoke(game,[session]);
var offers=products.Select(product=>new{Product=product,Offer=CashShopCatalog.Offers[product]}).ToArray();
var network=await NativeCoinCashNetwork.Read(config,store,log,connection,owner,password,mac);
var coinRule=new{CharStore.BagRange(main,1).Start,CharStore.BagRange(main,1).End,Separate=CharStore.SeparateCopies(1),StackCapacity=(long)typeof(CharStore).GetMethod("StackCapacity",BindingFlags.Static|BindingFlags.NonPublic)!.Invoke(null,[1L])!,Durability=RepairCatalog.MaxDurability(1)};
File.WriteAllText(output,JsonSerializer.Serialize(new{SourceCommit="c1a8d2be81b08db83ca07f8595bc9188253f1f09",Entry="GameServer.DispatchCoreAsync:64",Owner=owner,Account=account,Offers=offers,CoinRule=coinRule,Cases=cases,Network=network}));
Console.WriteLine("CSHARP_COIN_CASH_SOURCE_PASS commands=48 offers=5");
} catch(Exception failure) {
    // Oracle failures exit normally, so an unattended Windows error dialog
    // never leaves the owned source process waiting after a failed assertion.
    Console.Error.WriteLine("CSHARP_COIN_CASH_ORACLE_FAILURE type="+failure.GetType().Name);
    Console.Error.WriteLine(failure); // The runner retains stderr only in its private fixture log.
    Environment.ExitCode=1;
}
