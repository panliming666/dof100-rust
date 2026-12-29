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
    throw new InvalidOperationException("Isolated swap schema required");
var config=new AppConfig();CharStore.InitializeMySql(config);
var log=new FileLog(Path.Combine(Path.GetDirectoryName(output)!,"source-log"));
var store=new CharStore(config,log,Path.Combine(Path.GetDirectoryName(output)!,"source-world"));
if(store.Counts()!=(0,0)||!store.CreateAccount(owner,Required("RUST_PERSONAL_CARGO_LOGIN_PASSWORD")))throw new InvalidOperationException("Fresh schema required");
var role=store.CreateCharacter(owner,"仓库交换",0,0,0)!;
var sibling=store.CreateCharacter(owner,"保留角色",0,1,0)!;
using var sql=new MySqlConnection(connection);sql.Open();
JsonNode Read(string text){using var q=new MySqlCommand(text,sql);return JsonNode.Parse((string)q.ExecuteScalar()!)!;}
long Revision(){using var q=new MySqlCommand("SELECT revision FROM cn100_world WHERE singleton=1",sql);return Convert.ToInt64(q.ExecuteScalar());}
void Exec(string text){using var q=new MySqlCommand(text,sql);q.ExecuteNonQuery();}
JsonNode Physical(int id)=>Read("SELECT snapshot_json FROM cn100_characters WHERE character_id="+id);
object Checkpoint()=>new{Revision=Revision(),Globals=Read("SELECT globals_json FROM cn100_world WHERE singleton=1"),Role=Physical(role.Id),Sibling=Physical(sibling.Id)};
var game=new GameServer(config,store,log,new AuthPending());
using var stream=new MemoryStream();
var session=new GameSession{Authed=true,Account=owner,Roster=store.ListCharacters(owner),Phase="Roster",Stream=stream,GamePort=10019,Perks=SoloPerks.Legacy,IsLoopback=true};
var dispatch=typeof(GameServer).GetMethod("DispatchAsync",Private)!;
var commit=typeof(CharStore).GetMethod("CommitCharacterState",Private,null,[typeof(CharRow),typeof(string)],null)!;
var fixedProperty=typeof(CharRow).GetProperty("FixedMaterialRevision",BindingFlags.Instance|BindingFlags.Public|BindingFlags.NonPublic)!;
var current=typeof(GameServer).GetMethod("CurrentPlayer",Private)!;
var unregister=typeof(GameServer).GetMethod("UnregisterOnline",Private)!;
async Task<byte[][]> Call(ushort op,byte[] body){
    stream.SetLength(0);stream.Position=0;
    await(Task)dispatch.Invoke(game,[stream,session,"cargo-swap-source",op,body])!;
    stream.Position=0;var frames=new List<byte[]>();while(stream.Position<stream.Length)frames.Add(await Wire.ReadServerFrameAsync(stream,CancellationToken.None));return frames.ToArray();
}
byte[] Move(ushort a,ushort b,uint left=10401,uint right=6002,uint count=1){
    var body=new byte[28];body[0]=body[11]=2;
    BitConverter.GetBytes(a).CopyTo(body,1);BitConverter.GetBytes(left).CopyTo(body,3);BitConverter.GetBytes(count).CopyTo(body,7);
    BitConverter.GetBytes(b).CopyTo(body,12);BitConverter.GetBytes(right).CopyTo(body,14);return body;
}
JsonObject Seal(int id)=>new(){["count"]=1,["ids"]=new JsonArray(id),["w1"]=new JsonArray(2),["w2"]=new JsonArray(3)};
await Call(4,[0,0]);
if(!(bool)current.Invoke(game,[session])!||session.Phase!="Town")throw new InvalidOperationException("Original C4 owner required");
var prototype=JsonNode.Parse(session.Selected!.StateJson)!.AsObject();
var cases=new List<object>();
for(int variant=0;variant<27;variant++){
    var state=(JsonObject)prototype.DeepClone();
    foreach(string key in new[]{"unsealed","durability","equipment_craft","change_ability","adventure_item_expiry","inventory_locks","equipment_lock","sort_lock","skill_switch_cn"})state.Remove(key);
    state["personal_cargo_expansion_stage"]=0;
    state["personal_cargo_items"]=new JsonArray(new JsonArray(0,10401,1),new JsonArray(3,6002,5),new JsonArray(5,1107,2));
    state["unsealed"]=new JsonObject{["131072"]=Seal(1),["131075"]=Seal(4),["13"]=Seal(7)};
    state["durability"]=new JsonObject{["131072"]=10,["131075"]=7,["65549"]=8};
    state["equipment_craft"]=new JsonObject{["131072"]=new JsonObject{["Item"]=10401,["Upgrade"]=3}};
    state["change_ability"]=new JsonObject{["131072"]=new JsonArray(10401,65537)};
    long now=DateTimeOffset.UtcNow.ToUnixTimeSeconds();
    state["adventure_item_expiry"]=new JsonObject{["131072"]=new JsonArray(10401,now+36000),["131075"]=new JsonArray(6002,now+72000),["65"]=new JsonArray(6002,now+36000)};
    byte[] body=Move(0,3);bool fault=false,reselect=false;string phase="Town";
    string name=variant switch{0=>"swap-instances",1=>"zero-count",2=>"empty-target",3=>"reverse-empty",4=>"reverse-max-sentinel",5=>"wrong-source",6=>"wrong-target",7=>"partial-count",8=>"same-slot",9=>"outside-capacity",10=>"source-locked",11=>"target-false-lock",12=>"all-lock-map",13=>"duplicate-slot",14=>"zero-stack",15=>"invalid-unrelated-slot",16=>"expired-filter",17=>"stale-empty-attributes",18=>"full-cargo",19=>"world-save-failure",20=>"role-save-failure",21=>"not-town",22=>"stale-selected",23=>"reselect",24=>"expanded-last-slot",25=>"positive-fixed-pool",_=>"stale-fixed-version"};
    if(variant==1)body=Move(0,3,count:0);
    if(variant==2)body=Move(0,1,right:0);
    if(variant==3)body=Move(1,3,left:0,count:0);
    if(variant==4)body=Move(1,3,left:uint.MaxValue,count:0);
    if(variant==5)body=Move(0,3,left:6002);
    if(variant==6)body=Move(0,3,right:1107);
    if(variant==7)body=Move(3,5,left:6002,right:1107,count:2);
    if(variant==8)body=Move(0,0,right:10401);
    if(variant==9)body=Move(0,8,right:0);
    if(variant==10)state["inventory_locks"]=new JsonObject{["131072"]=true};
    if(variant==11)state["sort_lock"]=new JsonObject{["131075"]=false};
    if(variant==12)state["equipment_lock"]=true;
    if(variant==13)state["personal_cargo_items"]!.AsArray().Add(new JsonArray(3,6002,2));
    if(variant==14)state["personal_cargo_items"]![2]![2]=0;
    if(variant==15)state["personal_cargo_items"]![2]![0]=8;
    if(variant==16){state["personal_cargo_items"]!.AsArray().Add(new JsonArray(6,10302653,1));state["adventure_item_expiry"]!["131078"]=new JsonArray(10302653,now-36000);}
    if(variant==17){body=Move(0,1,right:0);foreach(string key in new[]{"unsealed","durability","equipment_craft","change_ability"})state[key]!.AsObject()["131073"]=state[key]!["131072"]!.DeepClone();state["adventure_item_expiry"]!["131073"]=new JsonArray(10401,now+90000);}
    if(variant==18){state["personal_cargo_items"]=new JsonArray(Enumerable.Range(0,8).Select(i=>(JsonNode)new JsonArray(i,i==0?10401:6002,i==0?1:5)).ToArray());}
    if(variant is 19 or 20)fault=true;
    if(variant==21)phase="Dungeon";
    if(variant==23)reselect=true;
    if(variant==24){state["personal_cargo_expansion_stage"]=16;state["personal_cargo_items"]!.AsArray().Add(new JsonArray(263,6002,9));body=Move(0,263);}
    if(variant==25)state["inventory"]!.AsArray().Add(new JsonArray(363,3033,23));
    var fresh=store.FindCharacter(role.Id)!;
    var setup=(CharRow?)commit.Invoke(store,[fresh,state.ToJsonString()]);
    bool setupCommitted=setup!=null;
    if(!setupCommitted&&variant!=12)throw new InvalidOperationException("Original setup rejected "+name);
    // ReadFixedRows rejects non-object lock maps. Preserve that real rejection;
    // this one malformed input exists only in the dispatcher Selected view.
    setup??=fresh with{StateJson=state.ToJsonString()};
    session.Selected=setup;session.Roster=store.ListCharacters(owner);session.Phase="Town";
    if(reselect){await Call(7,[]);await Call(4,[0,0]);}
    if(variant==22){var stale=session.Selected;var changed=JsonNode.Parse(stale.StateJson)!.AsObject();changed["gold"]=(changed["gold"]?.GetValue<long>()??0)+1;commit.Invoke(store,[stale,changed.ToJsonString()]);session.Selected=stale;}
    if(variant==26){
        var stale=session.Selected!;var plus=JsonNode.Parse(stale.StateJson)!.AsObject();plus["inventory"]!.AsArray().Add(new JsonArray(363,3033,1));
        var added=(CharRow?)commit.Invoke(store,[stale,plus.ToJsonString()])??throw new InvalidOperationException("Original fixed-version increment setup rejected");
        var minus=JsonNode.Parse(added.StateJson)!.AsObject();var inventory=minus["inventory"]!.AsArray();
        for(int i=inventory.Count-1;i>=0;i--)if(inventory[i]![0]!.GetValue<int>()==363)inventory.RemoveAt(i);
        if(commit.Invoke(store,[added,minus.ToJsonString()])==null)throw new InvalidOperationException("Original fixed-version restore setup rejected");
        session.Selected=stale;
        if(store.FindCharacter(role.Id)!.StateJson!=stale.StateJson||Equals(fixedProperty.GetValue(stale),fixedProperty.GetValue(store.FindCharacter(role.Id))))
            throw new InvalidOperationException("Original same-state stale fixed-version witness required");
    }
    session.Phase=phase;
    var before=Checkpoint();var selected=JsonSerializer.SerializeToElement(session.Selected);
    bool rawMatchesCurrent=store.FindCharacter(role.Id)!.StateJson==session.Selected!.StateJson;
    var selectedFixedRevision=fixedProperty.GetValue(session.Selected);
    var currentFixedRevision=fixedProperty.GetValue(store.FindCharacter(role.Id));
    if(fault)Exec("CREATE TRIGGER cargo_swap_fault BEFORE UPDATE ON "+(variant==19?"cn100_world":"cn100_characters")+" FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='cargo swap rollback fixture'");
    byte[][] frames;
    try{frames=await Call(19,body);}finally{if(fault)Exec("DROP TRIGGER cargo_swap_fault");}
    var after=Checkpoint();var selectedAfter=JsonSerializer.SerializeToElement(session.Selected);
    bool expectedSuccess=variant is 0 or 1 or 2 or 3 or 4 or 16 or 17 or 18 or 23 or 24 or 25;
    if(frames.Length!=(expectedSuccess?2:1)||frames[0][16]!=(expectedSuccess?1:0))
        throw new InvalidOperationException("Original swap outcome changed "+name);
    var beforeView=JsonSerializer.SerializeToNode(before)!;var afterView=JsonSerializer.SerializeToNode(after)!;
    if(afterView["Revision"]!.GetValue<long>()!=beforeView["Revision"]!.GetValue<long>()+(expectedSuccess?1:0)||
       !JsonNode.DeepEquals(beforeView["Sibling"],afterView["Sibling"])||
       !JsonNode.DeepEquals(beforeView["Globals"],afterView["Globals"])||
       !expectedSuccess&&!JsonNode.DeepEquals(beforeView["Role"],afterView["Role"]))
        throw new InvalidOperationException("Original swap persistence changed "+name);
    var repeatedBefore=Checkpoint();var repeatFrames=await Call(19,body);var repeatedAfter=Checkpoint();
    cases.Add(new{Name=name,Variant=variant,Now=now,Body=body,Phase=phase,Fault=fault,FaultTable=variant==20?"cn100_characters":"cn100_world",SetupCommitted=setupCommitted,RawMatchesCurrent=rawMatchesCurrent,SelectedFixedRevision=selectedFixedRevision,CurrentFixedRevision=currentFixedRevision,Before=before,After=after,Selected=selected,SelectedAfter=selectedAfter,Frames=frames,RepeatedBefore=repeatedBefore,RepeatedAfter=repeatedAfter,RepeatFrames=repeatFrames});
    Console.WriteLine("PERSONAL_CARGO_SWAP_CASE "+name);
}
unregister.Invoke(game,[session]);
JsonNode account;
using(var q=new MySqlCommand("SELECT snapshot_json FROM cn100_accounts WHERE account_id=@owner",sql)){q.Parameters.AddWithValue("@owner",owner);account=JsonNode.Parse((string)q.ExecuteScalar()!)!;}
var network=await NativePersonalCargoSwapNetwork.Read(config,store,log,connection,owner,Required("RUST_PERSONAL_CARGO_LOGIN_PASSWORD"));
File.WriteAllText(output,JsonSerializer.Serialize(new{SourceCommit="c1a8d2be81b08db83ca07f8595bc9188253f1f09",Account=account,Cases=cases,Network=network}));
Console.WriteLine("CSHARP_PERSONAL_CARGO_SWAP_SOURCE_PASS cases=27");
