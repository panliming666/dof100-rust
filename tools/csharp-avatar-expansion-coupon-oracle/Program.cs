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
string connection=Required("CN100_MYSQL_CONNECTION"),owner=Required("RUST_AVATAR_COUPON_ACCOUNT"),user=Required("RUST_AVATAR_COUPON_SQL_USER"),password=Required("RUST_AVATAR_COUPON_LOGIN_PASSWORD"),mac=Required("RUST_AVATAR_COUPON_MAC");
var options=new MySqlConnectionStringBuilder(connection);
if(options.Server!="127.0.0.1"||options.Port!=33360||options.UserID!=user||!Hex(user,"cn100_audit_",12)||!Hex(owner,"avatarcoupon_",8)||!Hex(options.Password,"",48)||!Hex(password,"",48)||!Hex(mac,"",12)||!options.Database.StartsWith("dnf100_avatarcoupon_source_")||!options.Database["dnf100_avatarcoupon_source_".Length..].All(char.IsAsciiDigit))throw new InvalidOperationException("Explicit isolated avatar-coupon schema required");
var config=new AppConfig();CharStore.InitializeMySql(config);var log=new FileLog(Path.Combine(Path.GetDirectoryName(output)!,"source-log"));var store=new CharStore(config,log,Path.Combine(Path.GetDirectoryName(output)!,"source-world"));
if(store.Counts()!=(0,0)||!store.CreateAccount(owner,password))throw new InvalidOperationException("Fresh isolated source account required");
var main=store.CreateCharacter(owner,"券用主角",0,0,0)??throw new InvalidOperationException("Unique main required");var sibling=store.CreateCharacter(owner,"券用同户",0,1,0)??throw new InvalidOperationException("Unique sibling required");
var commit=typeof(CharStore).GetMethod("CommitCharacterState",Private,null,[typeof(CharRow),typeof(string),typeof(int)],null)!;
CharRow Save(CharRow before,JsonObject root)=>(CharRow?)commit.Invoke(store,[before,root.ToJsonString(),60])??throw new InvalidOperationException("Original setup commit rejected");
var initial=JsonNode.Parse(main.StateJson)!.AsObject();initial["cera"]=1000000;initial["tutorial_finished"]=true;initial["inventory"]!.AsArray().Add(new JsonArray(363,3033,23));main=Save(main,initial);
var pending=new AuthPending();var auth=new AuthHttpHost(store,log,pending);var login=(ValueTuple<int,object>)typeof(AuthHttpHost).GetMethod("Login",Private)!.Invoke(auth,[JsonSerializer.SerializeToUtf8Bytes(new{account=owner,password,mac}),null])!;if(login.Item1!=200)throw new InvalidOperationException("Original HTTP login failed");
var game=new GameServer(config,store,log,pending);using var stream=new MemoryStream();var session=new GameSession{Stream=stream,GamePort=10019,Perks=SoloPerks.Legacy,IsLoopback=true};var dispatch=typeof(GameServer).GetMethod("DispatchAsync",Private)!;
await(Task)dispatch.Invoke(game,[stream,session,"avatar-coupon-source",(ushort)585,new byte[8].Concat(Encoding.ASCII.GetBytes(mac)).ToArray()])!;
await(Task)dispatch.Invoke(game,[stream,session,"avatar-coupon-source",(ushort)8,Array.Empty<byte>()])!;
await(Task)dispatch.Invoke(game,[stream,session,"avatar-coupon-source",(ushort)4,new byte[]{0,0}])!;
if(!session.Authed||session.Phase!="Town"||session.Selected?.Id!=main.Id)throw new InvalidOperationException("Original selected owner required");
using var sql=new MySqlConnection(connection);sql.Open();
object Checkpoint(){long revision;JsonElement globals;using(var q=new MySqlCommand("SELECT revision,globals_json FROM cn100_world WHERE singleton=1",sql))using(var r=q.ExecuteReader()){r.Read();revision=r.GetInt64(0);globals=JsonSerializer.Deserialize<JsonElement>(r.GetString(1));}var rows=new List<JsonElement>();using(var q=new MySqlCommand("SELECT snapshot_json FROM cn100_characters ORDER BY ordinal_value",sql))using(var r=q.ExecuteReader())while(r.Read())rows.Add(JsonSerializer.Deserialize<JsonElement>(r.GetString(0)));return new{Revision=revision,Globals=globals,Rows=rows};}
var apply=typeof(GameServer).GetMethod("ApplyTicketRow",BindingFlags.Static|BindingFlags.NonPublic)!;
var baseline=JsonNode.Parse(store.FindCharacter(main.Id)!.StateJson)!.AsObject();
void Seed(int stage,long coupon,int quantity=1,int slot=65,Action<JsonObject>? edit=null,bool missingSwitch=false){
    var root=(JsonObject)baseline.DeepClone();root["avatar_expansion_stage"]=stage;root["inventory_expansion_stage"]=0;root.Remove("skill_switch_cn");root["avatar_inventory"]=new JsonArray();root["future_asset_state"]=new JsonObject{["keep"]=new JsonArray(7,"x",true)};
    root["inventory"]=new JsonArray(new JsonArray(slot,coupon,quantity));edit?.Invoke(root);
    // Keep the source gameplay logical ordering: ordinary rows precede projected fixed rows.
    // Even malformed duplicate ordinary rows retain their original mutual order and are rejected by C44.
    if(!root["inventory"]!.AsArray().Any(raw=>raw is JsonArray row&&row.Count>=3&&row[0]!.GetValue<int>()==363&&row[1]!.GetValue<long>()==3033))root["inventory"]!.AsArray().Add(new JsonArray(363,3033,23));
    var saved=Save(store.FindCharacter(main.Id)!,root);
    if(missingSwitch){var data=JsonNode.Parse(saved.StateJson)!.AsObject();data["skill_switch_cn"]=new JsonObject{["Skill"]=1,["Parts"]=new JsonArray(new JsonObject{["Target"]=12,["List"]=0,["Slot"]=12,["Item"]=1001})};var file=typeof(CharStore).GetField("_file",Private)!.GetValue(store)!;var characters=(IEnumerable<CharRow>)file.GetType().GetProperty("Characters")!.GetValue(file)!;int index=characters.Select((row,index)=>(row,index)).Single(pair=>pair.row.Id==main.Id).index;typeof(CharStore).GetMethod("SaveRosterRow",Private)!.Invoke(store,[index,saved with{StateJson=data.ToJsonString()}]);}
    apply.Invoke(null,[session,store.FindCharacter(main.Id)!]);session.Phase="Town";
}
byte[] Body(long item,int slot=65,byte list=0,bool compact=false){var body=new byte[compact?10:15];BitConverter.GetBytes((ushort)slot).CopyTo(body,0);if(!compact)body[2]=list;BitConverter.GetBytes(41u).CopyTo(body,compact?2:3);BitConverter.GetBytes((uint)item).CopyTo(body,compact?6:7);return body;}
var property=typeof(CharRow).GetProperty("FixedMaterialRevision",BindingFlags.Instance|BindingFlags.Public|BindingFlags.NonPublic)!;
var core=typeof(GameServer).GetMethod("DispatchCoreAsync",Private)!;var cases=new List<object>();
async Task Check(string name,long item,bool expected,byte[]? request=null,string? fault=null){
    Console.WriteLine("AVATAR_COUPON_CASE "+name);var before=Checkpoint();var selected=JsonSerializer.SerializeToElement(session.Selected);var token=property.GetValue(session.Selected);bool rawMatches=store.FindCharacter(main.Id)!.StateJson==session.Selected!.StateJson;var freshToken=property.GetValue(store.FindCharacter(main.Id));
    if(fault!=null){using var trigger=new MySqlCommand("CREATE TRIGGER avatar_coupon_guard BEFORE UPDATE ON "+fault+" FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='fixture'",sql);trigger.ExecuteNonQuery();}
    long now=DateTimeOffset.UtcNow.ToUnixTimeSeconds();stream.SetLength(0);stream.Position=0;var body=request??Body(item);
    try{await(Task)core.Invoke(game,[stream,session,"avatar-coupon-source",(ushort)44,body,null!,null!])!;}finally{if(fault!=null){using var trigger=new MySqlCommand("DROP TRIGGER avatar_coupon_guard",sql);trigger.ExecuteNonQuery();}}
    var after=Checkpoint();stream.Position=0;var frames=new List<byte[]>();while(stream.Position<stream.Length)frames.Add(await Wire.ReadServerFrameAsync(stream,CancellationToken.None));
    if(frames.Count!=(expected?3:1)||frames[0][0]!=1||BitConverter.ToUInt16(frames[0],1)!=44||frames[0][16]!=(expected?1:0)||!expected&&frames[0][17]!=20)throw new InvalidOperationException("Original coupon use outcome changed");
    var beforeView=JsonSerializer.SerializeToNode(before)!;var afterView=JsonSerializer.SerializeToNode(after)!;if(afterView["Revision"]!.GetValue<long>()!=beforeView["Revision"]!.GetValue<long>()+(expected?1:0)||!expected&&!JsonNode.DeepEquals(beforeView,afterView))throw new InvalidOperationException("Original coupon durable boundary changed");
    cases.Add(new{Name=name,Item=item,Body=body,Now=now,Phase=session.Phase,Selected=selected,SelectedFixedRevision=token,CurrentFixedRevision=freshToken,RawMatchesCurrent=rawMatches,Before=before,After=after,Success=expected,Error=expected?(int?)null:20,FaultTable=fault,Frames=frames});
}
var products=CashShopCatalog.Offers.Where(pair=>CharStore.AvatarExpansionTarget(pair.Value.Item)>0).OrderBy(pair=>CharStore.AvatarExpansionTarget(pair.Value.Item)).Select(pair=>pair.Key).ToArray();var coupons=products.Select(p=>CashShopCatalog.Offers[p].Item).ToArray();
if(coupons.Length!=45)throw new InvalidOperationException("Original 45 staged coupons required");
for(int index=0;index<coupons.Length;index++){Seed(index,coupons[index]);await Check("stage-"+(index+1),coupons[index],true);await Check("repeat-stage-"+(index+1),coupons[index],false);}
Seed(0,coupons[0],2);await Check("quantity-two-consumes-one",coupons[0],true);await Check("quantity-two-repeat-wrong-stage",coupons[0],false);
Seed(0,coupons[0],slot:3);await Check("quickbar-position",coupons[0],true,Body(coupons[0],3));
Seed(0,coupons[0],edit:root=>root["inventory_locks"]=new JsonObject{["65"]=false});await Check("present-false-lock-blocks",coupons[0],false);
Seed(0,coupons[0],slot:9);await Check("wrong-category-position",coupons[0],false,Body(coupons[0],9));
Seed(0,coupons[0],slot:97);await Check("locked-extra-position",coupons[0],false,Body(coupons[0],97));
Seed(0,coupons[0],slot:97,edit:root=>root["inventory_expansion_stage"]=1);await Check("unlocked-extra-position",coupons[0],true,Body(coupons[0],97));
Seed(0,coupons[0]);await Check("wrong-list",coupons[0],false,Body(coupons[0],list:3));
Seed(0,coupons[0]);await Check("full-zero-code-resolves-item",coupons[0],true,Body(0));
Seed(0,coupons[0]);await Check("compact-use",coupons[0],true,Body(coupons[0],compact:true));
Seed(0,coupons[0]);await Check("compact-zero-code-rejected",coupons[0],false,Body(0,compact:true));
Seed(0,coupons[0]);await Check("wrong-item-code",coupons[0],false,Body(coupons[1]));
Seed(0,coupons[0]);await Check("truncated-full-request",coupons[0],false,Body(coupons[0])[..11]);
Seed(0,coupons[0]);await Check("extra-full-byte-tolerated",coupons[0],true,Body(coupons[0]).Concat(new byte[]{77}).ToArray());
Seed(0,coupons[0]);session.Phase="Dungeon";await Check("town-only",coupons[0],false);
Seed(0,coupons[0],edit:root=>root["inventory"]!.AsArray().Add(new JsonArray(65,coupons[0],1)));await Check("duplicate-clicked-position",coupons[0],false);
Seed(0,coupons[0],edit:root=>{root["inventory"]!.AsArray().Add(new JsonArray(66,8474,1));root["inventory"]!.AsArray().Add(new JsonArray(66,6002,2));});await Check("duplicate-other-position",coupons[0],false);
Seed(0,coupons[0]);var changed=store.FindCharacter(main.Id)!;var wallet=JsonNode.Parse(changed.StateJson)!.AsObject();wallet["gold"]=CharStore.GetGold(changed)+1;Save(changed,wallet);await Check("stale-raw-wallet",coupons[0],false);
Seed(0,coupons[0]);foreach(int delta in new[]{1,-1}){var row=store.FindCharacter(sibling.Id)!;var root=JsonNode.Parse(row.StateJson)!.AsObject();var fixedRow=root["inventory"]!.AsArray().Single(raw=>raw![0]!.GetValue<int>()==363)!;fixedRow[2]=fixedRow[2]!.GetValue<int>()+delta;Save(row,root);}await Check("stale-fixed-version",coupons[0],false);
Seed(0,coupons[0]);await Check("world-save-failure",coupons[0],false,fault:"cn100_world");Seed(0,coupons[0]);await Check("role-save-failure",coupons[0],false,fault:"cn100_characters");
void Ghost(JsonObject root){root["durability"]=new JsonObject{["65"]=17,["65548"]=23};root["unsealed"]=new JsonObject{["65"]=new JsonObject{["count"]=1,["ids"]=new JsonArray(1),["w1"]=new JsonArray(1),["w2"]=new JsonArray(1)}};root["equipment_craft"]=new JsonObject{["65"]=new JsonObject{["Item"]=coupons[0],["Quality"]=7}};root["change_ability"]=new JsonObject{["65"]=new JsonObject{["Item"]=coupons[0],["Packed"]=0}};}
Seed(0,coupons[0],edit:Ghost);await Check("last-copy-clears-slot-metadata",coupons[0],true);
Seed(0,coupons[0],2,edit:Ghost);await Check("remaining-copy-retains-metadata",coupons[0],true);
Seed(0,coupons[0],edit:root=>{root["spirit_stone_inventory_week"]="20000101";root["adventure_item_expiry"]=new JsonObject{["66"]=new JsonArray(10311015,1)};root["inventory"]!.AsArray().Add(new JsonArray(66,10311015,1));});await Check("expired-other-voucher-cleanup",coupons[0],true);
Seed(0,coupons[1],edit:root=>root["avatar_inventory"]=new JsonArray(new JsonArray(120,102550536,3,0,1,0)));await Check("legacy-avatar-floor",coupons[1],true);
Seed(15,coupons[15],edit:root=>root["equipment_craft"]=new JsonObject{["65"]=new JsonObject{["Item"]=coupons[15],["GrowthUntil"]=1}});await Check("expired-growth-copy-hidden",coupons[15],false);
Seed(0,coupons[0],edit:root=>root["adventure_item_expiry"]=new JsonObject{["65"]=new JsonArray(coupons[0],1)});await Check("untimed-coupon-ignores-foreign-expiry",coupons[0],true);
Seed(0,coupons[0],edit:root=>{var items=new JsonArray(new JsonArray(65,coupons[0],1));for(int slot=66;slot<=96;slot++)items.Add(new JsonArray(slot,8474,1));items.Add(new JsonArray(363,3033,23));root["inventory"]=items;});await Check("full-normal-bag",coupons[0],true);
Seed(0,coupons[0],missingSwitch:true);await Check("prune-missing-switch",coupons[0],true);
Seed(45,coupons[44]);await Check("fully-expanded",coupons[44],false);
if(cases.Count!=120)throw new InvalidOperationException("Complete coupon fixture required");
JsonElement account;using(var q=new MySqlCommand("SELECT snapshot_json FROM cn100_accounts WHERE account_id=@owner",sql)){q.Parameters.AddWithValue("@owner",owner);account=JsonSerializer.Deserialize<JsonElement>((string)q.ExecuteScalar()!);}
typeof(GameServer).GetMethod("UnregisterOnline",Private)!.Invoke(game,[session]);
var offers=products.Select(product=>new{Product=product,Stage=CharStore.AvatarExpansionTarget(CashShopCatalog.Offers[product].Item),Offer=CashShopCatalog.Offers[product]}).ToArray();
var network=await NativeAvatarCouponNetwork.Read(config,store,log,connection,owner,password,mac);
File.WriteAllText(output,JsonSerializer.Serialize(new{SourceCommit="c1a8d2be81b08db83ca07f8595bc9188253f1f09",Entry="GameServer.DispatchCoreAsync:44",Owner=owner,Account=account,Offers=offers,Cases=cases,Network=network}));
Console.WriteLine("CSHARP_AVATAR_COUPON_SOURCE_PASS commands=120 coupons=45");
} catch(Exception failure) {
    // Oracle failures exit normally, so an unattended Windows error dialog
    // never leaves the owned source process waiting after a failed assertion.
    Console.Error.WriteLine("CSHARP_AVATAR_COUPON_ORACLE_FAILURE type="+failure.GetType().Name);
    Console.Error.WriteLine(failure); // The runner retains stderr only in its private fixture log.
    Environment.ExitCode=1;
}
