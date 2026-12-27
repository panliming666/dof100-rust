using System.Reflection;
using System.Text;
using System.Text.Json;
using System.Text.Json.Nodes;
using FreshRoot;
using MySqlConnector;
const BindingFlags Private=BindingFlags.Instance|BindingFlags.NonPublic;
if(args.Length!=1)throw new ArgumentException("Explicit output path");
Encoding.RegisterProvider(CodePagesEncodingProvider.Instance);
var path=Path.GetFullPath(args[0]);Directory.CreateDirectory(Path.GetDirectoryName(path)!);
var connection=Environment.GetEnvironmentVariable("CN100_MYSQL_CONNECTION")!;
var cfgCheck=new MySqlConnectionStringBuilder(connection);
if(cfgCheck.Server!="127.0.0.1"||cfgCheck.Port!=33360||cfgCheck.UserID!="cn100_audit"||
    !cfgCheck.Database.StartsWith("dnf100_cargo_source_")||
    cfgCheck.Database.Length<="dnf100_cargo_source_".Length||
    !cfgCheck.Database["dnf100_cargo_source_".Length..].All(char.IsAsciiDigit))
    throw new InvalidOperationException("Dedicated account cargo source schema required");
var cfg=new AppConfig();CharStore.InitializeMySql(cfg);
var log=new FileLog(Path.Combine(Path.GetDirectoryName(path)!,"source-log"));
var dir=Path.Combine(Path.GetDirectoryName(path)!,"source-world");
var seed=new CharStore(cfg,log,dir);
const string owner="cargo_legacy_test";
if(seed.Counts()!=(0,0)||!seed.CreateAccount(owner,"cargo-legacy-password"))throw new InvalidOperationException("Fresh isolated schema required");
var role=seed.CreateCharacter(owner,"旧档金币仓库",0,0,0)!;
var sibling=seed.CreateCharacter(owner,"旧档另一角色",0,1,0)!;
using var sql=new MySqlConnection(connection);sql.Open();
JsonNode Read(string command){using var q=new MySqlCommand(command,sql);return JsonNode.Parse((string)q.ExecuteScalar()!)!;}
JsonNode Physical(int id)=>Read("SELECT snapshot_json FROM cn100_characters WHERE character_id="+id);
long Revision(){using var cmd=new MySqlCommand("SELECT revision FROM cn100_world WHERE singleton=1",sql);return Convert.ToInt64(cmd.ExecuteScalar());}
JsonNode World()=>Read("SELECT globals_json FROM cn100_world WHERE singleton=1");
JsonObject State(JsonNode row)=>JsonNode.Parse(row["StateJson"]!.GetValue<string>())!.AsObject();
void WriteRole(int id,JsonNode row){using var q=new MySqlCommand("UPDATE cn100_characters SET snapshot_json=@row WHERE character_id=@id",sql);q.Parameters.AddWithValue("row",row.ToJsonString());q.Parameters.AddWithValue("id",id);q.ExecuteNonQuery();}
void OldRole(int id,bool alias){
    var row=Physical(id);var state=State(row);row["Level"]=60;state["level"]=60;state["gold"]=100000;state["tutorial_finished"]=true;
    var inv=state["inventory"]!.AsArray();
    for(int i=inv.Count-1;i>=0;i--)if(inv[i]![0]!.GetValue<int>() is 121 or 367)inv.RemoveAt(i);
    inv.Add(new JsonArray(367,3037,alias?10:2));
    if(alias)inv.Add(new JsonArray(121,3262,7));
    row["StateJson"]=state.ToJsonString();WriteRole(id,row);
}
OldRole(role.Id,true);OldRole(sibling.Id,false);
var globals=World().AsObject();globals["AccountFixedMaterials"]?.AsObject().Remove(owner);
globals["AccountFixedMaterialBlocks"]?.AsObject().Remove(owner);
using(var q=new MySqlCommand("UPDATE cn100_world SET globals_json=@root WHERE singleton=1",sql)){q.Parameters.AddWithValue("root",globals.ToJsonString());q.ExecuteNonQuery();}
var source=new CharStore(cfg,log,dir);
var initial=new{Revision=Revision(),Globals=World(),Role=Physical(role.Id),Sibling=Physical(sibling.Id),Account=Read("SELECT snapshot_json FROM cn100_accounts WHERE account_id='cargo_legacy_test'")};
if(initial.Globals["AccountFixedMaterials"]?[owner]!=null||
    initial.Globals["AccountFixedMaterialBlocks"]?[owner] is not JsonValue block||
    !block.TryGetValue<string>(out var reason)||string.IsNullOrWhiteSpace(reason)||
    !CharStore.LegacyGoldCube(3262,121)||!CharStore.AllowedBagPosition(source.FindCharacter(role.Id)!,3262,121))
    throw new InvalidOperationException("Source legacy alias account did not reach its original blocked-migration state");
var game=new GameServer(cfg,source,log,new AuthPending());using var stream=new MemoryStream();
var session=new GameSession{Authed=true,Account=owner,Roster=source.ListCharacters(owner),Phase="Roster",Stream=stream,GamePort=10019,Perks=SoloPerks.Legacy,IsLoopback=true};
var dispatch=typeof(GameServer).GetMethod("DispatchAsync",Private)!;var current=typeof(GameServer).GetMethod("CurrentPlayer",Private)!;var unregister=typeof(GameServer).GetMethod("UnregisterOnline",Private)!;
async Task<byte[][]> Call(ushort op,byte[] body){
    stream.SetLength(0);stream.Position=0;await(Task)dispatch.Invoke(game,[stream,session,"legacy-cargo-probe",op,body])!;
    stream.Position=0;var result=new List<byte[]>();while(stream.Position<stream.Length)result.Add(await Wire.ReadServerFrameAsync(stream,CancellationToken.None));return result.ToArray();
}
byte[][] c4=[];string? selectionException=null;
try{c4=await Call(4,[0,0]);}catch(Exception e){selectionException=e.GetType().Name+":"+e.Message;}
bool reached=(bool)current.Invoke(game,[session])!&&session.Phase=="Town";
var before=new{Revision=Revision(),Globals=World(),Role=Physical(role.Id),Sibling=Physical(sibling.Id)};
byte[][] c305=[];string? commandException=null;
try{if(selectionException==null)c305=await Call(305,[]);}catch(Exception e){commandException=e.GetType().Name+":"+e.Message;}
var after=new{Revision=Revision(),Globals=World(),Role=Physical(role.Id),Sibling=Physical(sibling.Id)};
bool success=c305.Length>0&&c305[0][0]==1&&BitConverter.ToUInt16(c305[0],1)==305&&c305[0][16]==1;
long Amount(JsonNode row,int slot,long item)=>State(row)["inventory"]!.AsArray().Where(i=>i![0]!.GetValue<int>()==slot&&i[1]!.GetValue<long>()==item).Sum(i=>i![2]!.GetValue<long>());
if(success&&(!reached||after.Revision!=before.Revision+1||State(after.Role)["gold"]!.GetValue<long>()!=0||
    after.Globals["AccountCargoCapacity"]![owner]!.GetValue<int>()!=1||Amount(after.Role,367,3037)!=10||
    Amount(after.Role,121,3262)!=7||!JsonNode.DeepEquals(before.Sibling,after.Sibling)||
    !JsonNode.DeepEquals(before.Globals["AccountFixedMaterialBlocks"],after.Globals["AccountFixedMaterialBlocks"])))
    throw new InvalidOperationException("Source legacy C305 success violated original charge/raw custody");
session.Stream=null;unregister.Invoke(game,[session]);
File.WriteAllBytes(path,JsonSerializer.SerializeToUtf8Bytes(new{Initial=initial,Before=before,After=after,SourceC4=c4,SourceC305=c305,ReachedTown=reached,C305Success=success,SelectionException=selectionException,CommandException=commandException,BlockReason=reason,Now=DateTimeOffset.UtcNow.ToUnixTimeSeconds()}));
Console.WriteLine($"CSHARP_CARGO_LEGACY_PROBE_OBSERVED reachedTown={reached} c305Success={success} selectionException={selectionException??"none"} commandException={commandException??"none"}");
