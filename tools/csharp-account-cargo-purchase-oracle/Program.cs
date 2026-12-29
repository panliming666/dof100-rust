using System.Reflection;
using System.Text;
using System.Text.Json;
using System.Text.Json.Nodes;
using FreshRoot;
using MySqlConnector;

const BindingFlags Private=BindingFlags.Instance|BindingFlags.NonPublic;
if(args.Length!=1)throw new ArgumentException("Explicit isolated output required");
Encoding.RegisterProvider(CodePagesEncodingProvider.Instance);
string Required(string key)=>Environment.GetEnvironmentVariable(key)??throw new InvalidOperationException("Missing isolated environment");
var output=Path.GetFullPath(args[0]);Directory.CreateDirectory(Path.GetDirectoryName(output)!);
var connection=Required("CN100_MYSQL_CONNECTION");
var options=new MySqlConnectionStringBuilder(connection);
var owner=Required("RUST_PERSONAL_CARGO_TEST_ACCOUNT");
var sqlUser=Required("RUST_PERSONAL_CARGO_SQL_USER");
bool HexSuffix(string value,string prefix,int count)=>value.StartsWith(prefix)&&value.Length==prefix.Length+count&&value[prefix.Length..].All(c=>c is >= '0' and <= '9' or >= 'a' and <= 'f');
if(options.Server!="127.0.0.1"||options.Port!=33360||options.UserID!=sqlUser||
   !options.Database.StartsWith("dnf100_personal_source_")||!options.Database["dnf100_personal_source_".Length..].All(char.IsAsciiDigit)||
   !HexSuffix(sqlUser,"cn100_audit_",12)||!HexSuffix(owner,"personal_",8)||!HexSuffix(options.Password,"",48))
    throw new InvalidOperationException("Isolated account-cargo purchase schema required");
var config=new AppConfig();CharStore.InitializeMySql(config);
var log=new FileLog(Path.Combine(Path.GetDirectoryName(output)!,"source-log"));
var store=new CharStore(config,log,Path.Combine(Path.GetDirectoryName(output)!,"source-world"));
if(store.Counts()!=(0,0)||!store.CreateAccount(owner,Required("RUST_PERSONAL_CARGO_LOGIN_PASSWORD")))throw new InvalidOperationException("Fresh schema required");
var role=store.CreateCharacter(owner,"账号扩容",0,0,0)!;
var sibling=store.CreateCharacter(owner,"保留角色",0,1,0)!;
var foreignOwner=owner+"_other";
if(!store.CreateAccount(foreignOwner,Required("RUST_PERSONAL_CARGO_LOGIN_PASSWORD")))throw new InvalidOperationException("Foreign fixture account required");
var foreign=store.CreateCharacter(foreignOwner,"独立账号",0,0,0)!;
using var sql=new MySqlConnection(connection);sql.Open();
JsonNode Read(string text){using var q=new MySqlCommand(text,sql);return JsonNode.Parse((string)q.ExecuteScalar()!)!;}
long Revision(){using var q=new MySqlCommand("SELECT revision FROM cn100_world WHERE singleton=1",sql);return Convert.ToInt64(q.ExecuteScalar());}
void Exec(string text){using var q=new MySqlCommand(text,sql);q.ExecuteNonQuery();}
JsonNode Physical(int id)=>Read("SELECT snapshot_json FROM cn100_characters WHERE character_id="+id);
object Checkpoint()=>new{Revision=Revision(),Globals=Read("SELECT globals_json FROM cn100_world WHERE singleton=1"),Role=Physical(role.Id),Sibling=Physical(sibling.Id),Foreign=Physical(foreign.Id)};
var game=new GameServer(config,store,log,new AuthPending());
using var stream=new MemoryStream();
var session=new GameSession{Authed=true,Account=owner,Roster=store.ListCharacters(owner),Phase="Roster",Stream=stream,GamePort=10019,Perks=SoloPerks.Legacy,IsLoopback=true};
var dispatch=typeof(GameServer).GetMethod("DispatchAsync",Private)!;
var commit=typeof(CharStore).GetMethod("CommitCharacterState",Private,null,[typeof(CharRow),typeof(string)],null)!;
var current=typeof(GameServer).GetMethod("CurrentPlayer",Private)!;
var unregister=typeof(GameServer).GetMethod("UnregisterOnline",Private)!;
async Task<byte[][]> Call(ushort op,byte[] body){
    stream.SetLength(0);stream.Position=0;
    await(Task)dispatch.Invoke(game,[stream,session,"cargo-swap-source",op,body])!;
    stream.Position=0;var frames=new List<byte[]>();while(stream.Position<stream.Length)frames.Add(await Wire.ReadServerFrameAsync(stream,CancellationToken.None));return frames.ToArray();
}
var buy=typeof(GameServer).GetMethod("BuyAccountCargoAsync",Private)!;
var fixedProperty=typeof(CharRow).GetProperty("FixedMaterialRevision",BindingFlags.Instance|BindingFlags.Public|BindingFlags.NonPublic)!;
var commitLevel=typeof(CharStore).GetMethod("CommitCharacterState",Private,null,[typeof(CharRow),typeof(string),typeof(int)],null)!;
var foreignState=JsonNode.Parse(foreign.StateJson)!.AsObject();foreignState["cera"]=99;
if(commit.Invoke(store,[foreign,foreignState.ToJsonString()])==null)throw new InvalidOperationException("Foreign fixture wallet setup failed");
CharRow SaveState(Action<JsonObject> change,int level=60){
    var fresh=store.FindCharacter(role.Id)!;var state=JsonNode.Parse(fresh.StateJson)!.AsObject();change(state);
    return (CharRow?)commitLevel.Invoke(store,[fresh,state.ToJsonString(),level])??throw new InvalidOperationException("Original role setup rejected");
}
session.Selected=SaveState(state=>{
    state["gold"]=3000000;state["cera"]=500000;state["tutorial_finished"]=true;
    var inventory=state["inventory"]!.AsArray();inventory.Add(new JsonArray(367,3037,8000));
});
session.Roster=store.ListCharacters(owner);
await Call(4,[0,0]);
if(!(bool)current.Invoke(game,[session])!||session.Phase!="Town")throw new InvalidOperationException("Original C4 owner required");
var cases=new List<object>();
byte[] Body(uint product,int count){
    var body=new byte[4+15*count];body[2]=(byte)count;
    for(int index=0;index<count;index++)BitConverter.GetBytes(product).CopyTo(body,7+15*index);
    return body;
}
async Task<byte[][]> Buy(uint product,int count){
    stream.SetLength(0);stream.Position=0;
    if(!await(Task<bool>)buy.Invoke(game,[stream,session,product,count,CashShopCatalog.Offers[product]])!)
        throw new InvalidOperationException("Original account product not handled");
    stream.Position=0;var frames=new List<byte[]>();while(stream.Position<stream.Length)frames.Add(await Wire.ReadServerFrameAsync(stream,CancellationToken.None));return frames.ToArray();
}
async Task Check(string name,uint product,int count=1,string? fault=null,bool success=false){
    long now=DateTimeOffset.UtcNow.ToUnixTimeSeconds();
    var selected=JsonSerializer.SerializeToElement(session.Selected);
    bool rawMatchesCurrent=store.FindCharacter(role.Id)!.StateJson==session.Selected!.StateJson;
    var selectedFixedRevision=fixedProperty.GetValue(session.Selected);
    var currentFixedRevision=fixedProperty.GetValue(store.FindCharacter(role.Id));
    var before=Checkpoint();
    if(fault!=null)Exec("CREATE TRIGGER account_cargo_purchase_fault BEFORE UPDATE ON "+fault+" FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='account cargo purchase rollback fixture'");
    byte[][] frames,repeatFrames;object after,repeatedAfter;JsonElement selectedAfter;
    try{
        frames=await Buy(product,count);after=Checkpoint();selectedAfter=JsonSerializer.SerializeToElement(session.Selected);
        repeatFrames=await Buy(product,count);repeatedAfter=Checkpoint();
    }finally{if(fault!=null)Exec("DROP TRIGGER account_cargo_purchase_fault");}
    if(frames.Length!=(success?3:1)||frames[0][16]!=(success?1:0)||repeatFrames.Length!=1||repeatFrames[0][16]!=0)
        throw new InvalidOperationException("Original purchase response changed "+name);
    if(!success&&!frames[0].AsSpan(16,3).SequenceEqual(new byte[]{0,20,0}))throw new InvalidOperationException("Original service rejection changed "+name);
    var old=JsonSerializer.SerializeToNode(before)!;var next=JsonSerializer.SerializeToNode(after)!;var repeated=JsonSerializer.SerializeToNode(repeatedAfter)!;
    if(next["Revision"]!.GetValue<long>()!=old["Revision"]!.GetValue<long>()+(success?1:0)||!JsonNode.DeepEquals(next,repeated))
        throw new InvalidOperationException("Original purchase persistence changed "+name);
    if(!success&&!JsonNode.DeepEquals(old,next))throw new InvalidOperationException("Rejected purchase wrote state "+name);
    if(success){
        int beforeCera=CharStore.GetCera(JsonSerializer.Deserialize<CharRow>(selected.GetRawText())!);
        int afterCera=CharStore.GetCera(JsonSerializer.Deserialize<CharRow>(selectedAfter.GetRawText())!);
        if(beforeCera-afterCera!=CashShopCatalog.Offers[product].Cera||
           CharStore.GetCera(store.FindCharacter(sibling.Id)!)!=afterCera||
           !frames[0].AsSpan(26,8).SequenceEqual(new byte[8]))
            throw new InvalidOperationException("Original service charge/mirror/index changed "+name);
    }
    cases.Add(new{Name=name,Now=now,Body=Body(product,count),Product=product,Count=count,Phase=session.Phase,Fault=fault!=null,FaultTable=fault,RawMatchesCurrent=rawMatchesCurrent,SelectedFixedRevision=selectedFixedRevision,CurrentFixedRevision=currentFixedRevision,Before=before,After=after,Selected=selected,SelectedAfter=selectedAfter,Frames=frames,RepeatedAfter=repeatedAfter,RepeatFrames=repeatFrames});
    Console.WriteLine("ACCOUNT_CARGO_PURCHASE_CASE "+name);
}
uint first=CharStore.AccountCargoSales[0];
await Check("wrong-capacity",first);
foreach(ushort op in new ushort[]{305,306}){var frames=await Call(op,[]);if(frames.Length<1||frames[0][16]!=1)throw new InvalidOperationException("Original gold capacity setup failed");}
session.Selected=SaveState(state=>state["cera"]=1999);
await Check("insufficient-cera",first);
session.Selected=SaveState(state=>state["cera"]=500000,59);
await Check("below-level",first);
session.Selected=SaveState(_=>{});
await Check("multiple-lines",first,2);
session.Phase="Dungeon";await Check("not-town",first);session.Phase="Town";
var stale=session.Selected;SaveState(state=>state["gold"]=(state["gold"]?.GetValue<long>()??0)+1);session.Selected=stale;
await Check("stale-selected",first);
session.Selected=store.FindCharacter(role.Id);
var oldFixed=session.Selected;
SaveState(state=>state["inventory"]!.AsArray().Add(new JsonArray(363,3033,1)));
SaveState(state=>{var inventory=state["inventory"]!.AsArray();for(int i=inventory.Count-1;i>=0;i--)if(inventory[i]![0]!.GetValue<int>()==363)inventory.RemoveAt(i);});
session.Selected=oldFixed;
if(store.FindCharacter(role.Id)!.StateJson!=oldFixed!.StateJson||Equals(fixedProperty.GetValue(oldFixed),fixedProperty.GetValue(store.FindCharacter(role.Id))))
    throw new InvalidOperationException("Original stale fixed-version witness required");
await Check("stale-fixed-version",first);
session.Selected=store.FindCharacter(role.Id);
await Check("role-save-failure",first,fault:"cn100_characters");
await Check("world-save-failure",first,fault:"cn100_world");
for(int index=0;index<CharStore.AccountCargoSales.Length;index++){
    if(index==1){foreach(ushort op in new ushort[]{306,306}){var frames=await Call(op,[]);if(frames.Length<1||frames[0][16]!=1)throw new InvalidOperationException("Original material capacity setup failed");}}
    if(index==CharStore.AccountCargoSales.Length-1)session.Selected=SaveState(state=>state["cera"]=CashShopCatalog.Offers[CharStore.AccountCargoSales[index]].Cera);
    await Check("stage-"+index.ToString("D2"),CharStore.AccountCargoSales[index],success:true);
}
unregister.Invoke(game,[session]);
JsonNode account;
using(var q=new MySqlCommand("SELECT snapshot_json FROM cn100_accounts WHERE account_id=@owner",sql)){q.Parameters.AddWithValue("@owner",owner);account=JsonNode.Parse((string)q.ExecuteScalar()!)!;}
JsonNode foreignAccount;
using(var q=new MySqlCommand("SELECT snapshot_json FROM cn100_accounts WHERE account_id=@owner",sql)){q.Parameters.AddWithValue("@owner",foreignOwner);foreignAccount=JsonNode.Parse((string)q.ExecuteScalar()!)!;}
var offers=CharStore.AccountCargoSales.Select((product,index)=>new{Product=product,Before=index==0?8:24+index*8,After=index==0?16:32+index*8,Offer=CashShopCatalog.Offers[product]}).ToArray();
var network=await NativeAccountCargoPurchaseNetwork.Read(config,store,log,connection,owner,Required("RUST_PERSONAL_CARGO_LOGIN_PASSWORD"));
var rosterWitnesses=await NativeAccountCargoRosterWitness.Read(config,store,log,connection,owner,Required("RUST_PERSONAL_CARGO_LOGIN_PASSWORD"));
var adventureSchema=NativeC1AdventureAccountSchema.Read(store,owner);
File.WriteAllText(output,JsonSerializer.Serialize(new{SourceCommit="c1a8d2be81b08db83ca07f8595bc9188253f1f09",Entry="GameServer.BuyAccountCargoAsync",Account=account,ForeignAccount=foreignAccount,Offers=offers,Cases=cases,Network=network,RosterWitnesses=rosterWitnesses,AdventureSchema=adventureSchema}));
Console.WriteLine("CSHARP_ACCOUNT_CARGO_ROSTER_SOURCE_PASS cases=2");
Console.WriteLine("CSHARP_C1_ADVENTURE_SCHEMA_SOURCE_PASS cases=3");
Console.WriteLine("CSHARP_ACCOUNT_CARGO_PURCHASE_SOURCE_PASS cases=36 offers=27");
