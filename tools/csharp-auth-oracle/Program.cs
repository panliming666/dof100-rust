using System.Net.Sockets;
using System.Text;
using System.Text.Json;
using System.Text.RegularExpressions;
using FreshRoot;
using MySqlConnector;

if(args.Length!=1)throw new ArgumentException("Explicit output JSON path is required.");
string connection=Environment.GetEnvironmentVariable("CN100_MYSQL_CONNECTION")??throw new InvalidOperationException("Isolated source database required.");
var options=new MySqlConnectionStringBuilder(connection);
if(options.Server!="127.0.0.1"||options.Port!=33360||options.UserID!="cn100_audit"||
    !Regex.IsMatch(options.Database,"^dnf100_auth_source_[0-9]+$")||string.IsNullOrEmpty(options.Password))
    throw new InvalidOperationException("Expected dedicated local source fixture.");
string output=Path.GetFullPath(args[0]);Directory.CreateDirectory(Path.GetDirectoryName(output)!);
var cfg=new AppConfig();CharStore.InitializeMySql(cfg);
var log=new FileLog(Path.Combine(Path.GetDirectoryName(output)!,"source-log"));
var store=new CharStore(cfg,log,Path.Combine(Path.GetDirectoryName(output)!,"source-world"));
if(store.Counts()!=(0,0))throw new InvalidOperationException("Source schema must be empty.");
const string password="源密码𠀀";
if(!store.CreateAccount("existing",password))throw new InvalidOperationException("Source seed account");
string InitialAccountJson;
using(var db=new MySqlConnection(connection)){
    db.Open();using var cmd=new MySqlCommand("SELECT snapshot_json FROM cn100_accounts WHERE account_id='existing'",db);
    InitialAccountJson=(string)cmd.ExecuteScalar()!;
}
var clock=new FixtureClock();var pending=new AuthPending(clock);
var server=new AuthHttpHost(store,log,pending);using var cancel=new CancellationTokenSource();
var loop=server.RunAsync(cancel.Token);
var operations=new List<object>();
async Task Request(string method,string path,byte[] body){
    using var client=new TcpClient();await client.ConnectAsync("127.0.0.1",AuthHttpHost.Port);
    client.ReceiveTimeout=5000;using var stream=client.GetStream();
    byte[] head=Encoding.ASCII.GetBytes($"{method} {path} HTTP/1.1\r\nHost: localhost\r\nContent-Length: {body.Length}\r\nConnection: close\r\n\r\n");
    await stream.WriteAsync(head);await stream.WriteAsync(body);using var response=new MemoryStream();
    await stream.CopyToAsync(response);
    if(response.Length==0)throw new InvalidOperationException("Missing actual source HTTP reply.");
    operations.Add(new{Kind="http",Method=method,Path=path,Body=body,Response=response.ToArray(),Clock=clock.Milliseconds});
}
byte[] Body(string account,string pass,string mac="")=>JsonSerializer.SerializeToUtf8Bytes(new{account,password=pass,mac});
void Take(string report,string? requested=null){bool ok=pending.Take(null,report,requested,out string account,out _);operations.Add(new{Kind="take",Report=report,Requested=requested,Account=ok?account:null,Clock=clock.Milliseconds});}
void Advance(long millis){clock.Milliseconds+=millis;operations.Add(new{Kind="clock",Clock=clock.Milliseconds});}
try{
    await Request("GET","/auth/login",[]);
    await Request("POST","/auth/register",[]);
    await Request("POST","/auth/register","[]"u8.ToArray());
    await Request("POST","/auth/register",Body("ab cd","x"));
    await Request("POST","/auth/register",Body("existing","x"));
    await Request("POST","/auth/register",Body("  new_account  ","new-password"));
    await Request("POST","/auth/register",Body("q\"'<>&+`\\","test-only"));
    await Request("POST","/auth/register",Body("p32",string.Concat(Enumerable.Repeat("😀",32))));
    await Request("POST","/auth/register",Body("p33",string.Concat(Enumerable.Repeat("😀",33))));
    await Request("POST","/auth/login",Body("existing",password));
    await Request("POST","/auth/login",Body("missing","x","aa:bb:cc:dd:ee:01"));
    await Request("POST","/auth/login",Body("existing","wrong","aa:bb:cc:dd:ee:01"));
    Take("aabbccddee01");
    await Request("POST","/auth/login",Body("existing",password," AA-BB-CC-DD-EE-01 "));
    Take("aabbccddee01","different_account");
    Take("aa.bb.cc.dd.ee.01");Take("aabbccddee01");
    await Request("POST","/auth/login",Body("existing",password,"aabbccddee02"));
    await Request("POST","/auth/login",Body("new_account","new-password","aabbccddee02"));
    Take("aabbccddee02");Take("aabbccddee02","existing");
    await Request("POST","/auth/login",Body("existing",password,"aabbccddee03"));
    Advance(300000);Take("aabbccddee03");
}finally{server.Stop();cancel.Cancel();await loop;}
object[] accounts;long revision;string globals;
using(var db=new MySqlConnection(connection)){
    db.Open();using var cmd=new MySqlCommand("SELECT snapshot_json FROM cn100_accounts ORDER BY ordinal_value,account_id",db);
    using(var reader=cmd.ExecuteReader()){var rows=new List<object>();while(reader.Read())rows.Add(JsonSerializer.Deserialize<JsonElement>(reader.GetString(0)));accounts=rows.ToArray();}
    using var world=new MySqlCommand("SELECT revision,globals_json FROM cn100_world WHERE singleton=1",db);
    using var w=world.ExecuteReader();if(!w.Read())throw new InvalidOperationException("Missing source world");revision=w.GetInt64(0);globals=w.GetString(1);
}
// Run the actual persistent original creation implementation for every career;
// no synthetic C# reimplementation is used as the expected value.
var roleSteps=new List<object>();
void Create(string account,string name,int job,byte raw){
    byte normalized=CharStore.NormalizeCareer(job,raw);
    var roster=store.ListCharacters(account);int slot=Enumerable.Range(0,cfg.RosterSlots).FirstOrDefault(i=>roster.All(r=>r.Slot!=i),-1);
    var row=slot<0||!SkillBranches.HasBranch(job,normalized)?null:store.CreateCharacter(account,name,job,slot,normalized);
    roster=store.ListCharacters(account);
    byte[] ack;
    if(row==null)ack=Packets.Fail(20);
    else{var b=new List<byte>{1};Wire.PutU16(b,(ushort)roster.FindIndex(r=>r.Id==row.Id));byte[] encoded=CharacterRenameRequest.Codec.GetBytes(row.Name);Wire.PutU32(b,(uint)encoded.Length);b.AddRange(encoded);ack=b.ToArray();}
    long now=row==null?DateTimeOffset.UtcNow.ToUnixTimeSeconds():JsonDocument.Parse(row.StateJson).RootElement.GetProperty("created").GetInt64();
    using var db=new MySqlConnection(connection);db.Open();using var cmd=new MySqlCommand("SELECT revision,globals_json FROM cn100_world WHERE singleton=1",db);
    using var w=cmd.ExecuteReader();if(!w.Read())throw new InvalidOperationException("Source role world");
    roleSteps.Add(new{Account=account,Name=name,Job=job,RawBranch=raw,Slots=cfg.RosterSlots,Now=now,Row=row,Ack=ack,Roster=Packets.Roster(roster,cfg.RosterSlots),Revision=w.GetInt64(0),Globals=JsonSerializer.Deserialize<JsonElement>(w.GetString(1))});
}
for(int job=0;job<16;job++)for(byte raw=0;raw<6;raw++)
    if(SkillBranches.HasBranch(job,CharStore.NormalizeCareer(job,raw)))
        Create(new[]{"existing","new_account","p32"}[job%3],$"r{job}_{raw}",job,raw);
Create("existing","角色A",0,0);Create("new_account","角色a",1,0);
Create("existing","𠀀A",9,1);Create("existing","İName",1,0);
Create("existing","ſRole",1,0);Create("p32","srole",1,0);
Create("p32","R0_0",2,0);
cfg.MaxCharacters=1;Create("existing","full",0,0);cfg.MaxCharacters=50;
// Changed metadata is generated by the original renderer too.
var projections=new List<object>();
var actorRows=new List<CharRow>();
var representative=store.ListCharacters("existing")[0];
foreach(var (level,grow,favorite,rename) in new[]{(100,0x31,3,2682290),(85,0x20,0,2660698),(2,1,2,0)}){
    var state=System.Text.Json.Nodes.JsonNode.Parse(representative.StateJson)!.AsObject();
    state["level"]=level;state["grow_type"]=grow;
    state["character_rename"]=JsonSerializer.SerializeToNode(new RenameEntitlement((uint)rename,1,0,new()));
    var row=representative with{Level=level,StateJson=state.ToJsonString(),FavoriteSlot=(byte)favorite};
    projections.Add(new{Row=row,Roster=Packets.Roster(new[]{row},50)});
    actorRows.Add(row);
}
actorRows.AddRange(new[]{"existing","new_account","p32"}.SelectMany(store.ListCharacters));
var actors=new List<object>();var actorGame=new GameServer(cfg,store,log);
foreach(var row in actorRows){
    var session=new GameSession{Authed=true,Account=row.AccountId,Selected=row,Perks=SoloPerks.Legacy,Phase="Selected",GamePort=10019};
    byte[] Invoke(string name,params object[] extra)=>(byte[])typeof(GameServer).GetMethod(name,System.Reflection.BindingFlags.Instance|System.Reflection.BindingFlags.NonPublic)!.Invoke(actorGame,new object[]{session}.Concat(extra).ToArray())!;
    actors.Add(new{Row=row,AdventureLevel=store.AdventureFor(row.AccountId).Level,Scene=Invoke("UserInfo637For",(byte)1,false),Selected=Invoke("SelectedUserInfo549For"),Town=Invoke("TownUserInfo549For")});
}
var gameResult=await NativeGameOracle.Run(connection,Path.GetDirectoryName(output)!);
File.WriteAllBytes(output,JsonSerializer.SerializeToUtf8Bytes(new{InitialAccount=JsonSerializer.Deserialize<JsonElement>(InitialAccountJson),Password=password,InitialClock=1798300000000L,Operations=operations,Accounts=accounts,WorldRevision=revision,Globals=JsonSerializer.Deserialize<JsonElement>(globals),RoleSteps=roleSteps,Projections=projections,Actors=actors,Game=gameResult}));
Console.WriteLine($"CSHARP_AUTH_SOURCE_PASS operations={operations.Count} accounts={accounts.Length} world={revision}");
Console.WriteLine($"CSHARP_ROLE_SOURCE_PASS steps={roleSteps.Count} projections={projections.Count}");
Console.WriteLine($"CSHARP_ACTOR_SOURCE_PASS rows={actors.Count}");

sealed class FixtureClock:TimeProvider{
    public long Milliseconds=1798300000000L;
    public override DateTimeOffset GetUtcNow()=>DateTimeOffset.FromUnixTimeMilliseconds(Milliseconds);
}
