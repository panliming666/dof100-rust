using System.Reflection;
using System.Text;
using System.Text.Json;
using System.Text.Json.Nodes;
using System.Text.RegularExpressions;
using FreshRoot;
using MySqlConnector;
string checkpoint="initialize";
try{
Encoding.RegisterProvider(CodePagesEncodingProvider.Instance);
const string pin="fd72e69992bcdf9cf46257469944832420df8a28";
const BindingFlags hidden=BindingFlags.Instance|BindingFlags.NonPublic;
if(args.Length!=1||Environment.Version.Major!=10||Environment.GetEnvironmentVariable("SOURCE_COMMIT")!=pin)throw new InvalidDataException("Fixed original source");
string connection=Environment.GetEnvironmentVariable("CN100_MYSQL_CONNECTION")??"",secret=Environment.GetEnvironmentVariable("CN100_SYNTHETIC_LOGIN_SECRET")??"",mac=Environment.GetEnvironmentVariable("CN100_BAG_PROTECTION_MAC")??"";
var options=new MySqlConnectionStringBuilder(connection);
if(options.Server!="127.0.0.1"||options.Port!=33360||!Regex.IsMatch(options.UserID,"^cn100_audit_[a-f0-9]{12}$")||!Regex.IsMatch(options.Database,"^dnf100_protection_kinds_source_[0-9]+$")||!Regex.IsMatch(secret,"^[a-f0-9]{32}$")||!Regex.IsMatch(mac,"^[a-f0-9]{12}$"))throw new InvalidDataException("Isolated original store");
string directory=Path.GetDirectoryName(Path.GetFullPath(args[0]))!;Directory.CreateDirectory(directory);
var config=new AppConfig();CharStore.InitializeMySql(config);var log=new FileLog(Path.Combine(directory,"authority-source-log"));var store=new CharStore(config,log,Path.Combine(directory,"authority-world"));
if(store.Counts()!=(0,0)||!store.CreateAccount("protection_kinds",secret))throw new InvalidDataException("Original account creation");
checkpoint="create-main";var main=store.CreateCharacter("protection_kinds","KindGuard",0,0,0)??throw new InvalidDataException("Original main creation");
checkpoint="create-peer";var peer=store.CreateCharacter("protection_kinds","KindPeer",0,1,0)??throw new InvalidDataException("Original peer creation");
var commit=typeof(CharStore).GetMethod("CommitCharacterState",hidden,null,[typeof(CharRow),typeof(string)],null)!;
var fixedProperty=typeof(CharRow).GetProperty("FixedMaterialRevision",BindingFlags.Instance|BindingFlags.NonPublic)!;
CharRow Save(CharRow row,Action<JsonObject> edit){var state=JsonNode.Parse(row.StateJson)!.AsObject();edit(state);return(CharRow?)commit.Invoke(store,[row,state.ToJsonString()])??throw new InvalidDataException("Original archive transaction");}
// Original directory and archive: protection never grants a creature, artifact or talisman.
var kindsLazy=typeof(GiftCatalog).GetField("Kinds",BindingFlags.Static|BindingFlags.NonPublic)!.GetValue(null)!;var kinds=(Dictionary<long,string>)kindsLazy.GetType().GetProperty("Value")!.GetValue(kindsLazy)!;foreach(long item in new long[]{100400002,400410000,2747155,100400003,400410001})if(!kinds.ContainsKey(item))throw new InvalidDataException("Original special-kind directory identity");
// No session flag, privilege, level or held equipment is manufactured.
checkpoint="existing-directory-archive";Save(main,state=>state["inventory"]=new JsonArray(new JsonArray(65,100400002,1),new JsonArray(66,400410000,1),new JsonArray(67,2747155,1),new JsonArray(97,100400003,1),new JsonArray(233,400410001,1)));
using var sql=new MySqlConnection(connection);sql.Open();
string Physical(){string[] Read(string query){using var q=new MySqlCommand(query,sql);using var r=q.ExecuteReader();var list=new List<string>();while(r.Read())list.Add(r.GetString(0));return list.ToArray();}return JsonSerializer.Serialize(new{Accounts=Read("SELECT snapshot_json FROM cn100_accounts ORDER BY ordinal_value,account_id"),Characters=Read("SELECT snapshot_json FROM cn100_characters ORDER BY ordinal_value,character_id"),World=Read("SELECT CONCAT(revision,':',globals_json) FROM cn100_world"),Documents=Read("SELECT CONCAT(document_key,':',revision,':',payload) FROM cn100_documents ORDER BY document_key")});}
long Revision(){using var q=new MySqlCommand("SELECT revision FROM cn100_world",sql);return Convert.ToInt64(q.ExecuteScalar());}
async Task<byte[][]> Frames(MemoryStream stream){using var input=new MemoryStream(stream.ToArray());var result=new List<byte[]>();while(input.Position<input.Length)result.Add(await Wire.ReadServerFrameAsync(input,CancellationToken.None));return result.ToArray();}
string initial=Physical();long initialMillis=DateTimeOffset.UtcNow.ToUnixTimeMilliseconds();
var pending=new AuthPending();var auth=new AuthHttpHost(store,log,pending);
var login=(ValueTuple<int,object>)typeof(AuthHttpHost).GetMethod("Login",hidden)!.Invoke(auth,[JsonSerializer.SerializeToUtf8Bytes(new{account=main.AccountId,password=secret,mac}),null])!;if(login.Item1!=200)throw new InvalidDataException("Original HTTP proof");
var game=new GameServer(config,store,log,pending);using var stream=new MemoryStream();var s=new GameSession{Stream=stream,IsLoopback=true,GamePort=10019,Perks=SoloPerks.Legacy};
var dispatch=typeof(GameServer).GetMethod("DispatchTestSerializedAsync",hidden)!;
async Task<byte[][]> Call(ushort op,byte[] body){stream.SetLength(0);stream.Position=0;var call=new object?[dispatch.GetParameters().Length];call[0]=stream;call[1]=s;call[2]="protection-authority";call[3]=op;call[4]=body;await(Task)dispatch.Invoke(game,call)!;return await Frames(stream);}
object[] Cache()=>s.Roster.Select(row=>new{Row=row,FixedRevision=fixedProperty.GetValue(row)}).Cast<object>().ToArray();
await Call(585,new byte[8].Concat(Encoding.ASCII.GetBytes(mac)).ToArray());await Call(8,[]);await Call(637,[]);string afterRoster=Physical();await Call(4,[0,0]);await Call(637,[]);
if(s.Selected?.Id!=main.Id||s.Phase!="Town")throw new InvalidDataException("Real selected owner");
string afterEntry=Physical();var world=JsonSerializer.Deserialize<JsonElement>(afterEntry).GetProperty("World")[0].GetString()!;var campaign=JsonNode.Parse(JsonNode.Parse(world[(world.IndexOf(':')+1)..])!["AdventureAccounts"]![main.AccountId]!["AradState"]!.GetValue<string>())!["Campaign"]!;
var entropy=new{LimitRegion=campaign["LimitRegion"]!.GetValue<int>(),DailyAttributes=campaign["DailyAttributes"]!.DeepClone(),Formation=campaign["Formation"]!.DeepClone()};
var setup=new List<object>();foreach(var held in new (int Slot,long Item)[]{(65,100400002),(66,400410000),(67,2747155),(97,100400003),(233,400410001)})if(!CharStore.GetInventory(s.Selected!).Any(row=>row.Slot==held.Slot&&row.ItemId==held.Item&&row.Count==1))throw new InvalidDataException("Original held directory item survives actual C4");
var cases=new List<object>();
async Task Check(string name,ushort op,ushort slot,bool saved,bool success,string? external=null,bool offline=false,bool reselect=false){
    checkpoint=name;var externalSteps=new List<object>();string beforeExternal=Physical();
    if(reselect){await Call(7,[]);await Call(637,[]);await Call(4,[0,0]);await Call(637,[]);}
    if(external=="peer-gold"){Save(store.FindCharacter(peer.Id)!,state=>state["gold"]=state["gold"]!.GetValue<long>()+1);externalSteps.Add(new{Kind="gold",Character=peer.Id,Delta=1,After=Physical()});}
    if(external=="main-gold"){Save(store.FindCharacter(main.Id)!,state=>state["gold"]=state["gold"]!.GetValue<long>()+1);externalSteps.Add(new{Kind="gold",Character=main.Id,Delta=1,After=Physical()});}
    if(external=="fixed")foreach(int delta in new[]{1,-1}){Save(store.FindCharacter(peer.Id)!,state=>{var row=state["inventory"]!.AsArray().Single(row=>row![0]!.GetValue<int>()==363)!;row[2]=row[2]!.GetValue<long>()+delta;});externalSteps.Add(new{Kind="fixed",Character=peer.Id,Delta=delta,After=Physical()});}
    var selected=s.Selected!;var cache=Cache();var token=fixedProperty.GetValue(selected);var current=store.FindCharacter(main.Id)!;bool rawMatches=current.StateJson==selected.StateJson;
    if(external=="fixed"&&(!rawMatches||Equals(token,fixedProperty.GetValue(current))))throw new InvalidDataException("Real hidden revision mismatch");
    string before=Physical();long revision=Revision();byte[] body=[0,(byte)slot,(byte)(slot>>8)];long now=DateTimeOffset.UtcNow.ToUnixTimeMilliseconds();byte[][] frames;
    if(offline)new MySqlCommand("RENAME TABLE cn100_world TO cn100_authority_offline_world",sql).ExecuteNonQuery();
    try{frames=await Call(op,body);}finally{if(offline)new MySqlCommand("RENAME TABLE cn100_authority_offline_world TO cn100_world",sql).ExecuteNonQuery();}
    string after=Physical();long deltaRevision=Revision()-revision;
    if(deltaRevision!=(saved?1:0)||frames.Length!=(success&&(op is 267 or 268)?2:1)||frames[0][16]!=(success?1:0))throw new InvalidDataException("Protection source authority boundary");
    cases.Add(new{Name=name,Opcode=op,Body=body,BeforeExternal=beforeExternal,ExternalSteps=externalSteps,Reselect=reselect,Before=before,After=after,SelectedBefore=selected,Selected=s.Selected,CacheBefore=cache,CacheAfter=Cache(),FixedRevision=token,CurrentFixedRevision=fixedProperty.GetValue(current),RawMatchesCurrent=rawMatches,Offline=offline,Saved=saved,Success=success,Frames=frames,NowMillis=now});
    Console.WriteLine($"PROTECTION_KIND_SOURCE_CASE index={cases.Count-1} saved={saved} success={success} offline={offline}");
}
foreach(ushort slot in new ushort[]{65,66,67})await Check("directory-position-set-"+slot,705,slot,true,true);
foreach(ushort slot in new ushort[]{65,66,67})await Check("directory-position-repeat-"+slot,705,slot,false,true);
foreach(ushort slot in new ushort[]{65,66,67})await Check("directory-equipment-denied-"+slot,267,slot,false,false);
foreach(ushort slot in new ushort[]{65,66,67})await Check("directory-position-clear-"+slot,706,slot,true,true);
foreach(ushort slot in new ushort[]{65,66,67})await Check("directory-clear-repeat-"+slot,706,slot,false,true);
await Check("directory-closed-capacity",705,97,false,false);
await Check("directory-wrong-tab",705,233,false,false);
File.WriteAllBytes(args[0],JsonSerializer.SerializeToUtf8Bytes(new{SourceCommit=pin,Initial=initial,InitialMillis=initialMillis,AfterRoster=afterRoster,AfterEntry=afterEntry,EntryEntropy=entropy,Setup=setup,Cases=cases,AfterClose=Physical()}));
File.WriteAllBytes(Path.Combine(directory,"login-proof.json"),JsonSerializer.SerializeToUtf8Bytes(new{Account=main.AccountId,LoginPassword=secret,Mac=mac}));
Console.WriteLine("CSHARP_PROTECTION_KIND_CASES_PASS cases=17 saves=6 denied=5 noop=6 directories=6");
}catch(Exception failure){Console.Error.WriteLine($"CSHARP_PROTECTION_KIND_CASES_FAIL checkpoint={checkpoint} type={failure.GetBaseException().GetType().Name}");Environment.ExitCode=1;}
