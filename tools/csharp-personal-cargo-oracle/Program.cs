using System.Reflection;
using System.Text;
using System.Text.Json;
using System.Text.Json.Nodes;
using FreshRoot;
using MySqlConnector;

const BindingFlags Private=BindingFlags.Instance|BindingFlags.NonPublic;
if(args.Length!=1)throw new ArgumentException("Explicit output");
Encoding.RegisterProvider(CodePagesEncodingProvider.Instance);
var output=Path.GetFullPath(args[0]);Directory.CreateDirectory(Path.GetDirectoryName(output)!);
var connection=Environment.GetEnvironmentVariable("CN100_MYSQL_CONNECTION")!;
var options=new MySqlConnectionStringBuilder(connection);
if(options.Server!="127.0.0.1"||options.Port!=33360||options.UserID!="cn100_audit"||
    !options.Database.StartsWith("dnf100_personal_source_")||options.Database.Length<="dnf100_personal_source_".Length||
    !options.Database["dnf100_personal_source_".Length..].All(char.IsAsciiDigit))
    throw new InvalidOperationException("Isolated personal-cargo source schema required");
var config=new AppConfig();CharStore.InitializeMySql(config);
var log=new FileLog(Path.Combine(Path.GetDirectoryName(output)!,"source-log"));
var store=new CharStore(config,log,Path.Combine(Path.GetDirectoryName(output)!,"source-world"));
const string owner="personal_test";
if(store.Counts()!=(0,0)||!store.CreateAccount(owner,"test-cargo-only"))throw new InvalidOperationException("Fresh source schema required");
var role=store.CreateCharacter(owner,"个人仓库",0,0,0)!;
var sibling=store.CreateCharacter(owner,"其他角色",0,1,0)!;
var seed=JsonNode.Parse(role.StateJson)!.AsObject();
var bag=seed["inventory"]!.AsArray();
for(int i=bag.Count-1;i>=0;i--){
    int slot=bag[i]![0]!.GetValue<int>();
    if(slot is 12 or 13 or 14 or 15 or 16 or 65 or 121 or 122 or 123 or 124)bag.RemoveAt(i);
}
bag.Add(new JsonArray(65,6002,6));bag.Add(new JsonArray(121,3027,10));bag.Add(new JsonArray(122,3030,8));
seed["personal_cargo_items"]=new JsonArray(new JsonArray(0,3027,5),new JsonArray(2,3142,7));
bag.Add(new JsonArray(12,10401,1));bag.Add(new JsonArray(13,10401,1));
bag.Add(new JsonArray(14,10401,1));bag.Add(new JsonArray(15,10401,1));
var equipment=seed["equipment"]!.AsArray();
for(int i=equipment.Count-1;i>=0;i--)if(equipment[i]![0]!.GetValue<int>()==16)equipment.RemoveAt(i);
equipment.Add(new JsonArray(16,10401));
JsonObject Seal(int id)=>new(){["count"]=1,["ids"]=new JsonArray(id),["w1"]=new JsonArray(2),["w2"]=new JsonArray(3)};
seed["unsealed"]=new JsonObject{["12"]=Seal(1),["16"]=Seal(2),["131076"]=Seal(3)};
seed["durability"]=new JsonObject{["12"]=10,["16"]=8,["131076"]=9};
seed["equipment_craft"]=new JsonObject{["12"]=new JsonObject{["Item"]=10401,["Upgrade"]=3},
    ["14"]=new JsonObject{["Item"]=10401,["GrowthUntil"]=DateTimeOffset.UtcNow.ToUnixTimeSeconds()+36000},
    ["131076"]=new JsonObject{["Item"]=10401,["Upgrade"]=1}};
seed["change_ability"]=new JsonObject{["12"]=new JsonArray(10401,65537),["131076"]=new JsonArray(10401,65538)};
seed["inventory_locks"]=new JsonObject{["15"]=true,["131077"]=true};
role=(CharRow?)typeof(CharStore).GetMethod("CommitCharacterState",Private,null,[typeof(CharRow),typeof(string)],null)!.Invoke(store,[role,seed.ToJsonString()])??throw new InvalidOperationException("Source seed failed");
using var sql=new MySqlConnection(connection);sql.Open();
JsonNode Read(string command){using var q=new MySqlCommand(command,sql);return JsonNode.Parse((string)q.ExecuteScalar()!)!;}
JsonNode Physical(int id)=>Read("SELECT snapshot_json FROM cn100_characters WHERE character_id="+id);
long Rev(){using var cmd=new MySqlCommand("SELECT revision FROM cn100_world WHERE singleton=1",sql);return Convert.ToInt64(cmd.ExecuteScalar());}
JsonNode World()=>Read("SELECT globals_json FROM cn100_world WHERE singleton=1");
JsonNode initialAccount=Read("SELECT snapshot_json FROM cn100_accounts WHERE account_id='personal_test'");
var initial=new{Revision=Rev(),Globals=World(),Role=Physical(role.Id),Sibling=Physical(sibling.Id)};
void Exec(string command){using var q=new MySqlCommand(command,sql);q.ExecuteNonQuery();}
var game=new GameServer(config,store,log,new AuthPending());
using var stream=new MemoryStream();
var session=new GameSession{Authed=true,Account=owner,Roster=store.ListCharacters(owner),Phase="Roster",Stream=stream,GamePort=10019,Perks=SoloPerks.Legacy,IsLoopback=true};
var dispatch=typeof(GameServer).GetMethod("DispatchAsync",Private)!;
var current=typeof(GameServer).GetMethod("CurrentPlayer",Private)!;
var unregister=typeof(GameServer).GetMethod("UnregisterOnline",Private)!;
var cases=new List<object>();
async Task<byte[][]> Call(ushort op,byte[] body){
    stream.SetLength(0);stream.Position=0;await(Task)dispatch.Invoke(game,[stream,session,"personal-cargo-source",op,body])!;
    stream.Position=0;var frames=new List<byte[]>();while(stream.Position<stream.Length)frames.Add(await Wire.ReadServerFrameAsync(stream,CancellationToken.None));return frames.ToArray();
}
byte[] Move(byte from,ushort source,uint item,uint count,byte to,ushort target){
    var b=new List<byte>{from};b.AddRange(BitConverter.GetBytes(source));b.AddRange(BitConverter.GetBytes(item));b.AddRange(BitConverter.GetBytes(count));
    b.Add(to);b.AddRange(BitConverter.GetBytes(target));b.AddRange(new byte[14]);return b.ToArray();
}
await Call(4,[0,0]);if(!(bool)current.Invoke(game,[session])!||session.Phase!="Town")throw new InvalidOperationException("Source C4 failed");
async Task Check(string name,byte[] body,bool fault=false,bool reselect=false){
    if(reselect){await Call(7,[]);await Call(4,[0,0]);if(!(bool)current.Invoke(game,[session])!)throw new InvalidOperationException("Source reselect failed");}
    long now=DateTimeOffset.UtcNow.ToUnixTimeSeconds();
    var before=new{Revision=Rev(),Role=Physical(role.Id),Sibling=Physical(sibling.Id)};
    if(fault)Exec("CREATE TRIGGER personal_cargo_fault BEFORE UPDATE ON cn100_world FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='personal rollback fixture'");
    byte[][] frames;
    try{frames=await Call(19,body);}finally{if(fault)Exec("DROP TRIGGER personal_cargo_fault");}
    var after=new{Revision=Rev(),Role=Physical(role.Id),Sibling=Physical(sibling.Id)};
    cases.Add(new{Name=name,Body=body,Fault=fault,Reselect=reselect,Now=now,Before=before,After=after,Frames=frames});
}
await Check("deposit-stack",Move(0,121,3027,3,2,0));
await Check("deposit-auto-stack",Move(0,121,3027,2,2,ushort.MaxValue));
await Check("deposit-stale-count-resync",Move(0,121,3027,99,2,0));
await Check("deposit-wrong-template",Move(0,121,3030,2,2,0));
await Check("deposit-full-remove",Move(0,122,3030,8,2,1));
await Check("withdraw-plain-redirect",Move(2,0,3027,4,0,123));
await Check("withdraw-auto-place",Move(2,1,3030,8,0,ushort.MaxValue));
await Check("withdraw-partial-place",Move(2,2,3142,2,0,124));
await Check("deposit-consumable",Move(0,65,6002,3,2,ushort.MaxValue));
await Check("withdraw-auto-existing",Move(2,1,6002,2,0,ushort.MaxValue));
await Check("deposit-incompatible-target",Move(0,65,6002,2,2,0));
await Check("deposit-zero-count",Move(0,65,6002,0,2,3));
await Check("deposit-out-of-capacity",Move(0,65,6002,1,2,8));
await Check("deposit-failed-save",Move(0,65,6002,2,2,1),fault:true);
await Check("deposit-after-failed-save",Move(0,65,6002,2,2,1));
await Check("withdraw-reselect",Move(2,1,6002,1,0,65),reselect:true);
await Check("silent-short-body",[0,2]);
await Check("gear-locked-bag",Move(0,15,10401,1,2,4));
await Check("gear-locked-cargo",Move(0,12,10401,1,2,5));
await Check("gear-temporary-rejected",Move(0,14,10401,1,2,4));
await Check("gear-deposit-stale-count",Move(0,12,10401,2,2,4));
await Check("gear-deposit-rollback",Move(0,12,10401,1,2,4),fault:true);
await Check("gear-deposit-with-attributes",Move(0,12,10401,1,2,4));
await Check("gear-no-stack",Move(0,13,10401,1,2,4));
await Check("gear-deposit-auto",Move(0,13,10401,1,2,ushort.MaxValue));
await Check("gear-withdraw-wrong-tab",Move(2,4,10401,1,0,65));
await Check("gear-withdraw-legacy-worn",Move(2,4,10401,1,0,16),reselect:true);
await Check("gear-withdraw-auto",Move(2,3,10401,1,0,ushort.MaxValue));
session.Stream=null;unregister.Invoke(game,[session]);
File.WriteAllBytes(output,JsonSerializer.SerializeToUtf8Bytes(new{InitialAccount=initialAccount,Initial=initial,Cases=cases}));
Console.WriteLine($"CSHARP_PERSONAL_CARGO_SOURCE_PASS cases={cases.Count}");
