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
string connection=Required("CN100_MYSQL_CONNECTION"),owner=Required("RUST_PERSONAL_CARGO_CASH_ACCOUNT"),user=Required("RUST_PERSONAL_CARGO_CASH_SQL_USER"),password=Required("RUST_PERSONAL_CARGO_CASH_LOGIN_PASSWORD"),mac=Required("RUST_PERSONAL_CARGO_CASH_MAC");
var options=new MySqlConnectionStringBuilder(connection);
if(options.Server!="127.0.0.1"||options.Port!=33360||options.UserID!=user||!Hex(user,"cn100_audit_",12)||!Hex(owner,"personalcash_",8)||!Hex(options.Password,"",48)||!Hex(password,"",48)||!Hex(mac,"",12)||!options.Database.StartsWith("dnf100_personalcash_source_")||!options.Database["dnf100_personalcash_source_".Length..].All(char.IsAsciiDigit))throw new InvalidOperationException("Explicit isolated personal-cargo-cash schema required");
var config=new AppConfig();CharStore.InitializeMySql(config);var log=new FileLog(Path.Combine(Path.GetDirectoryName(output)!,"source-log"));var store=new CharStore(config,log,Path.Combine(Path.GetDirectoryName(output)!,"source-world"));
if(store.Counts()!=(0,0)||!store.CreateAccount(owner,password))throw new InvalidOperationException("Fresh isolated source account required");
var main=store.CreateCharacter(owner,"库购主角",0,0,0)??throw new InvalidOperationException("Unique main required");var sibling=store.CreateCharacter(owner,"库购同户",0,1,0)??throw new InvalidOperationException("Unique sibling required");
var commit=typeof(CharStore).GetMethod("CommitCharacterState",Private,null,[typeof(CharRow),typeof(string),typeof(int)],null)!;
CharRow Save(CharRow before,JsonObject root)=>(CharRow?)commit.Invoke(store,[before,root.ToJsonString(),60])??throw new InvalidOperationException("Original setup commit rejected");
var initial=JsonNode.Parse(main.StateJson)!.AsObject();initial["cera"]=1000000;initial["tutorial_finished"]=true;initial["inventory"]!.AsArray().Add(new JsonArray(363,3033,23));main=Save(main,initial);
var pending=new AuthPending();var auth=new AuthHttpHost(store,log,pending);var login=(ValueTuple<int,object>)typeof(AuthHttpHost).GetMethod("Login",Private)!.Invoke(auth,[JsonSerializer.SerializeToUtf8Bytes(new{account=owner,password,mac}),null])!;if(login.Item1!=200)throw new InvalidOperationException("Original HTTP login failed");
var game=new GameServer(config,store,log,pending);using var stream=new MemoryStream();var session=new GameSession{Stream=stream,GamePort=10019,Perks=SoloPerks.Legacy,IsLoopback=true};var dispatch=typeof(GameServer).GetMethod("DispatchAsync",Private)!;
await(Task)dispatch.Invoke(game,[stream,session,"personal-cargo-cash-source",(ushort)585,new byte[8].Concat(Encoding.ASCII.GetBytes(mac)).ToArray()])!;
await(Task)dispatch.Invoke(game,[stream,session,"personal-cargo-cash-source",(ushort)8,Array.Empty<byte>()])!;
await(Task)dispatch.Invoke(game,[stream,session,"personal-cargo-cash-source",(ushort)4,new byte[]{0,0}])!;
if(!session.Authed||session.Phase!="Town"||session.Selected?.Id!=main.Id)throw new InvalidOperationException("Original selected owner required");
using var sql=new MySqlConnection(connection);sql.Open();
object Checkpoint(){long revision;JsonElement globals;using(var q=new MySqlCommand("SELECT revision,globals_json FROM cn100_world WHERE singleton=1",sql))using(var r=q.ExecuteReader()){r.Read();revision=r.GetInt64(0);globals=JsonSerializer.Deserialize<JsonElement>(r.GetString(1));}var rows=new List<JsonElement>();using(var q=new MySqlCommand("SELECT snapshot_json FROM cn100_characters ORDER BY ordinal_value",sql))using(var r=q.ExecuteReader())while(r.Read())rows.Add(JsonSerializer.Deserialize<JsonElement>(r.GetString(0)));return new{Revision=revision,Globals=globals,Rows=rows};}
var apply=typeof(GameServer).GetMethod("ApplyTicketRow",BindingFlags.Static|BindingFlags.NonPublic)!;
var baseline=JsonNode.Parse(store.FindCharacter(main.Id)!.StateJson)!.AsObject();
void Seed(JsonNode? stage,int balance=1000000,bool full=false,bool missingSwitch=false){
    var root=(JsonObject)baseline.DeepClone();root["personal_cargo_expansion_stage"]=stage?.DeepClone();root["cera"]=balance;root.Remove("skill_switch_cn");
    root["inventory"]=new JsonArray(new JsonArray(363,3033,23));if(full)for(int slot=65;slot<=96;slot++)root["inventory"]!.AsArray().Add(new JsonArray(slot,8474,1));
    var original=store.FindCharacter(main.Id)!;
    if(full){
        // Establish the bag through the original gameplay receipt writer.
        // Its WithInventory ordering places fixed cells after ordinary slots.
        var items=CharStore.GetInventory(original with{StateJson=root.ToJsonString()});
        var written=(string?)typeof(CharStore).GetMethod("WriteReceivedItems",BindingFlags.Static|BindingFlags.NonPublic)!.Invoke(null,[original,root.ToJsonString(),items])??throw new InvalidOperationException("Original full-bag receipt setup rejected");
        root=JsonNode.Parse(written)!.AsObject();
    }
    var saved=Save(original,root);
    if(missingSwitch){
        // A persisted legacy switch reference uses the original SaveRosterRow,
        // before the consuming CommitCharacterState prunes that missing item.
        var data=JsonNode.Parse(saved.StateJson)!.AsObject();data["skill_switch_cn"]=new JsonObject{["Skill"]=1,["Parts"]=new JsonArray(new JsonObject{["Target"]=12,["List"]=0,["Slot"]=12,["Item"]=1001})};
        var file=typeof(CharStore).GetField("_file",Private)!.GetValue(store)!;var characters=(IEnumerable<CharRow>)file.GetType().GetProperty("Characters")!.GetValue(file)!;int index=characters.Select((row,index)=>(row,index)).Single(pair=>pair.row.Id==main.Id).index;
        typeof(CharStore).GetMethod("SaveRosterRow",Private)!.Invoke(store,[index,saved with{StateJson=data.ToJsonString()}]);
    }
    apply.Invoke(null,[session,store.FindCharacter(main.Id)!]);session.Phase="Town";
}
byte[] Body(uint product,int count){var body=new byte[4+count*15];body[2]=(byte)count;for(int index=0;index<count;index++)BitConverter.GetBytes(product).CopyTo(body,7+index*15);return body;}
var property=typeof(CharRow).GetProperty("FixedMaterialRevision",BindingFlags.Instance|BindingFlags.Public|BindingFlags.NonPublic)!;
var core=typeof(GameServer).GetMethod("DispatchCoreAsync",Private)!;var cases=new List<object>();
async Task Check(string name,uint product,int count,bool expected,int? error=null,string? fault=null){
    Console.WriteLine("PERSONAL_CARGO_CASH_CASE "+name);var before=Checkpoint();var selected=JsonSerializer.SerializeToElement(session.Selected);var currentBefore=JsonSerializer.SerializeToElement(store.FindCharacter(main.Id));var token=property.GetValue(session.Selected);bool rawMatches=store.FindCharacter(main.Id)!.StateJson==session.Selected!.StateJson;var freshToken=property.GetValue(store.FindCharacter(main.Id));
    if(fault!=null){using var trigger=new MySqlCommand("CREATE TRIGGER bag_cash_guard BEFORE UPDATE ON "+fault+" FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='fixture'",sql);trigger.ExecuteNonQuery();}
    long now=DateTimeOffset.UtcNow.ToUnixTimeSeconds();stream.SetLength(0);stream.Position=0;
    try{await(Task)core.Invoke(game,[stream,session,"personal-cargo-cash-source",(ushort)64,Body(product,count),null!,null!])!;}finally{if(fault!=null){using var trigger=new MySqlCommand("DROP TRIGGER bag_cash_guard",sql);trigger.ExecuteNonQuery();}}
    var after=Checkpoint();stream.Position=0;var frames=new List<byte[]>();while(stream.Position<stream.Length)frames.Add(await Wire.ReadServerFrameAsync(stream,CancellationToken.None));
    if(frames.Count!=(expected?3:2)||frames[0][0]!=1||BitConverter.ToUInt16(frames[0],1)!=64||frames[0][16]!=(expected?1:0)||!expected&&frames[0][17]!=error)throw new InvalidOperationException("Original backpack outcome changed");
    var beforeView=JsonSerializer.SerializeToNode(before)!;var afterView=JsonSerializer.SerializeToNode(after)!;if(afterView["Revision"]!.GetValue<long>()!=beforeView["Revision"]!.GetValue<long>()+(expected?1:0)||!expected&&!JsonNode.DeepEquals(beforeView,afterView))throw new InvalidOperationException("Original backpack durable boundary changed");
    cases.Add(new{Name=name,CurrentBefore=currentBefore,Product=product,Count=count,Body=Body(product,count),Now=now,Phase=session.Phase,Selected=selected,SelectedFixedRevision=token,CurrentFixedRevision=freshToken,RawMatchesCurrent=rawMatches,Before=before,After=after,Success=expected,Error=error,FaultTable=fault,Frames=frames});
}
var products=CashShopCatalog.Offers.Where(pair=>CharStore.CashCargo(pair.Key)>=0).OrderBy(pair=>CharStore.CashCargo(pair.Key)).Select(pair=>pair.Key).ToArray();
if(products.Length!=16)throw new InvalidOperationException("Original sixteen personal cargo products required");
for(int stage=0;stage<16;stage++){Seed(JsonValue.Create(stage));await Check("stage-"+stage,products[stage],1,true);await Check("repeat-stage-"+stage,products[stage],1,false,20);}
for(int stage=0;stage<16;stage++){Seed(JsonValue.Create(stage),(int)CashShopCatalog.Offers[products[stage]].Cera-1);await Check("insufficient-"+stage,products[stage],1,false,11);}
Seed(JsonValue.Create(0));await Check("count-two",products[0],2,false,20);
Seed(JsonValue.Create(0),(int)CashShopCatalog.Offers[products[0]].Cera);await Check("count-two-insufficient",products[0],2,false,11);
Seed(JsonValue.Create(1));await Check("wrong-stage",products[0],1,false,20);
Seed(JsonValue.Create(0));session.Phase="Dungeon";await Check("current-dungeon",products[0],1,true);
Seed(JsonValue.Create(-1));await Check("negative-legacy-stage",products[0],1,true);
Seed(JsonValue.Create("0"));await Check("string-legacy-stage",products[0],1,true);
Seed(JsonValue.Create(17));await Check("above-final-stage",products[15],1,false,20);
Seed(JsonValue.Create(0),(int)CashShopCatalog.Offers[products[0]].Cera);await Check("exact-wallet",products[0],1,true);
Seed(JsonValue.Create(1.5));await Check("fraction-legacy-stage",products[0],1,true);
Seed(JsonValue.Create(0));foreach(int delta in new[]{1,-1}){var row=store.FindCharacter(sibling.Id)!;var root=JsonNode.Parse(row.StateJson)!.AsObject();var fixedRow=root["inventory"]!.AsArray().Single(raw=>raw![0]!.GetValue<int>()==363)!;fixedRow[2]=fixedRow[2]!.GetValue<int>()+delta;Save(row,root);}await Check("stale-fixed-version",products[0],1,false,20);
Seed(JsonValue.Create(0));var changed=store.FindCharacter(main.Id)!;var wallet=JsonNode.Parse(changed.StateJson)!.AsObject();wallet["cera"]=1000001;Save(changed,wallet);await Check("stale-raw-wallet",products[0],1,false,20);
Seed(JsonValue.Create(0));await Check("role-save-failure",products[0],1,false,20,"cn100_characters");
Seed(JsonValue.Create(0));await Check("world-save-failure",products[0],1,false,20,"cn100_world");
Seed(JsonValue.Create(0),missingSwitch:true);await Check("prune-missing-switch",products[0],1,true);
Seed(JsonValue.Create(0),full:true);await Check("full-normal-bag",products[0],1,true);
Seed(JsonValue.Create(0));var fresh=store.FindCharacter(main.Id)!;var advanced=(CharRow?)commit.Invoke(store,[fresh,fresh.StateJson,61])??throw new InvalidOperationException("Original level-only setup rejected");if(advanced.Level!=61||advanced.StateJson!=session.Selected!.StateJson||session.Selected.Level!=60)throw new InvalidOperationException("Original raw-equal stale-level witness required");await Check("old-header-level-rollback",products[0],1,true);
if(cases.Count!=64)throw new InvalidOperationException("Complete personal cargo fixture required");
JsonElement account;using(var q=new MySqlCommand("SELECT snapshot_json FROM cn100_accounts WHERE account_id=@owner",sql)){q.Parameters.AddWithValue("@owner",owner);account=JsonSerializer.Deserialize<JsonElement>((string)q.ExecuteScalar()!);}
typeof(GameServer).GetMethod("UnregisterOnline",Private)!.Invoke(game,[session]);
var offers=products.Select(product=>new{Product=product,Stage=CharStore.CashCargo(product),Offer=CashShopCatalog.Offers[product]}).ToArray();
var network=await NativePersonalCargoCashNetwork.Read(config,store,log,connection,owner,password,mac);
var sourceOnlyLimitations=new[]{new{Feature="precanonical-fixed-prefix-logical-selected",Source="ReplaceFixedRows retains already canonical logical row order; prior Source full-bag fixture passed",Native="Not covered by fresh physical-to-runtime projection; no row sorting or raw-CAS relaxation applied"}};
File.WriteAllText(output,JsonSerializer.Serialize(new{SourceCommit="c1a8d2be81b08db83ca07f8595bc9188253f1f09",Entry="GameServer.DispatchCoreAsync:64",Owner=owner,Account=account,Offers=offers,Cases=cases,Network=network,SourceOnlyLimitations=sourceOnlyLimitations}));
Console.WriteLine("CSHARP_PERSONAL_CARGO_CASH_SOURCE_PASS commands=64 offers=16");
} catch(Exception failure) {
    // Oracle failures exit normally, so an unattended Windows error dialog
    // never leaves the owned source process waiting after a failed assertion.
    Console.Error.WriteLine("CSHARP_PERSONAL_CARGO_CASH_ORACLE_FAILURE type="+failure.GetType().Name);
    Console.Error.WriteLine(failure); // The runner retains stderr only in its private fixture log.
    Environment.ExitCode=1;
}
