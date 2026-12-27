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
    !options.Database.StartsWith("dnf100_cargo_source_")||options.Database.Length<="dnf100_cargo_source_".Length||
    !options.Database["dnf100_cargo_source_".Length..].All(char.IsAsciiDigit))
    throw new InvalidOperationException("Isolated account-cargo source schema required");
var config=new AppConfig();CharStore.InitializeMySql(config);
var log=new FileLog(Path.Combine(Path.GetDirectoryName(output)!,"source-log"));
var dir=Path.Combine(Path.GetDirectoryName(output)!,"source-world");
var store=new CharStore(config,log,dir);
const string owner="cargo_test";
if(store.Counts()!=(0,0)||!store.CreateAccount(owner,"test-cargo-only"))throw new InvalidOperationException("Fresh source schema required");
var role=store.CreateCharacter(owner,"仓库角色",0,0,0)!;
var sibling=store.CreateCharacter(owner,"共享角色",0,1,0)!;
using var sql=new MySqlConnection(connection);sql.Open();
JsonNode Read(string command){using var q=new MySqlCommand(command,sql);return JsonNode.Parse((string)q.ExecuteScalar()!)!;}
JsonNode Physical(int id)=>Read("SELECT snapshot_json FROM cn100_characters WHERE character_id="+id);
long Rev(){using var cmd=new MySqlCommand("SELECT revision FROM cn100_world WHERE singleton=1",sql);return Convert.ToInt64(cmd.ExecuteScalar());}
JsonNode World()=>Read("SELECT globals_json FROM cn100_world WHERE singleton=1");
JsonNode initialAccount=Read("SELECT snapshot_json FROM cn100_accounts WHERE account_id='cargo_test'");
JsonNode baseline=World();long revision=Rev();
JsonNode baseRole=Physical(role.Id),baseSibling=Physical(sibling.Id);
void Exec(string command){using var q=new MySqlCommand(command,sql);q.ExecuteNonQuery();}
void Role(int id,JsonNode data){using var q=new MySqlCommand("UPDATE cn100_characters SET snapshot_json=@row WHERE character_id=@id",sql);q.Parameters.AddWithValue("row",data.ToJsonString());q.Parameters.AddWithValue("id",id);q.ExecuteNonQuery();}
void Seed(int level,int gold,int capacity,int cubes)
{
    var root=baseline.DeepClone().AsObject();
    root["AccountCargoCapacity"]??=new JsonObject();root["AccountCargoCapacity"]![owner]=capacity;
    root["AccountFixedMaterials"]![owner]!["Counts"]![4]=cubes;
    using(var q=new MySqlCommand("UPDATE cn100_world SET revision=@rev,globals_json=@root WHERE singleton=1",sql)){
        q.Parameters.AddWithValue("rev",revision);q.Parameters.AddWithValue("root",root.ToJsonString());q.ExecuteNonQuery();}
    var row=baseRole.DeepClone().AsObject();var state=JsonNode.Parse(row["StateJson"]!.GetValue<string>())!.AsObject();
    row["Level"]=level;state["level"]=level;state["gold"]=gold;state["tutorial_finished"]=true;
    row["StateJson"]=state.ToJsonString();Role(role.Id,row);
    Role(sibling.Id,baseSibling);
    Exec("DELETE FROM cn100_documents");
}
var dispatch=typeof(GameServer).GetMethod("DispatchAsync",Private)!;
var current=typeof(GameServer).GetMethod("CurrentPlayer",Private)!;
var unregister=typeof(GameServer).GetMethod("UnregisterOnline",Private)!;
var cases=new List<object>();
var specs=new (string Name,ushort Opcode,int Level,int Gold,int Capacity,int Cubes,bool Fault,byte[] Body)[]
{
    ("create-badbody",305,60,200000,0,0,false,[1]),
    ("create-level-reject",305,59,200000,0,0,false,[]),
    ("create-gold-reject",305,60,99999,0,0,false,[]),
    ("create-ok",305,60,200000,0,0,false,[]),
    ("create-existing",305,60,200000,1,0,false,[]),
    ("create-save-failure",305,60,200000,0,0,true,[]),
    ("upgrade-unopened",306,60,3000000,0,0,false,[]),
    ("upgrade-gold-reject",306,60,1999999,1,0,false,[]),
    ("upgrade-gold",306,60,3000000,1,0,false,[]),
    ("upgrade-8-invalid",306,60,3000000,8,8000,false,[]),
    ("upgrade-material-16",306,60,0,16,5000,false,[]),
    ("upgrade-material-24",306,60,0,24,4000,false,[]),
    ("upgrade-material-reject",306,60,0,24,3999,false,[]),
    ("upgrade-material-save-failure",306,60,0,16,4000,true,[]),
    ("upgrade-32-invalid",306,60,3000000,32,8000,false,[]),
};
foreach(var spec in specs){
    Seed(spec.Level,spec.Gold,spec.Capacity,spec.Cubes);
    var source=new CharStore(config,log,dir);
    var initial=new {Revision=Rev(),Globals=World(),Role=Physical(role.Id),Sibling=Physical(sibling.Id)};
    var game=new GameServer(config,source,log,new AuthPending());using var stream=new MemoryStream();
    var session=new GameSession{Authed=true,Account=owner,Roster=source.ListCharacters(owner),Phase="Roster",Stream=stream,GamePort=10019,Perks=SoloPerks.Legacy,IsLoopback=true};
    async Task<byte[][]> Call(ushort op,byte[] body){
        stream.SetLength(0);stream.Position=0;await(Task)dispatch.Invoke(game,[stream,session,"account-cargo-source",op,body])!;
        stream.Position=0;var frames=new List<byte[]>();while(stream.Position<stream.Length)frames.Add(await Wire.ReadServerFrameAsync(stream,CancellationToken.None));return frames.ToArray();
    }
    try{
        await Call(4,[0,0]);
        if(!(bool)current.Invoke(game,[session])!||session.Phase!="Town")throw new InvalidOperationException("C4 source did not enter town");
        long now=DateTimeOffset.UtcNow.ToUnixTimeSeconds();
        var before=new {Revision=Rev(),Globals=World(),Role=Physical(role.Id),Sibling=Physical(sibling.Id)};
        if(spec.Fault)Exec("CREATE TRIGGER account_cargo_fault BEFORE UPDATE ON cn100_world FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='cargo rollback fixture'");
        byte[][] frames;
        try{frames=await Call(spec.Opcode,spec.Body);}finally{if(spec.Fault)Exec("DROP TRIGGER account_cargo_fault");}
        var after=new {Revision=Rev(),Globals=World(),Role=Physical(role.Id),Sibling=Physical(sibling.Id)};
        cases.Add(new{spec.Name,spec.Opcode,spec.Fault,spec.Body,Now=now,Initial=initial,Before=before,After=after,Frames=frames});
    }finally{session.Stream=null;unregister.Invoke(game,[session]);}
}
File.WriteAllBytes(output,JsonSerializer.SerializeToUtf8Bytes(new {InitialAccount=initialAccount,Cases=cases}));
Console.WriteLine($"CSHARP_ACCOUNT_CARGO_SOURCE_PASS cases={cases.Count}");
