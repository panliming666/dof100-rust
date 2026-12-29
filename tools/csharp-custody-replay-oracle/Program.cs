using System.Reflection;
using System.Security.Cryptography;
using System.Text;
using System.Text.Json;
using System.Text.Json.Nodes;
using System.Text.RegularExpressions;
using FreshRoot;
using MySqlConnector;

string checkpoint="preflight";
try
{
Encoding.RegisterProvider(CodePagesEncodingProvider.Instance);
const string pin="fd72e69992bcdf9cf46257469944832420df8a28";
const BindingFlags hidden=BindingFlags.Instance|BindingFlags.NonPublic;
if(args.Length!=3||Environment.Version.Major!=10||Environment.GetEnvironmentVariable("SOURCE_COMMIT")!=pin)throw new InvalidDataException("Explicit fd72 supplemental source");
var original=JsonNode.Parse(File.ReadAllText(args[0]))!.AsObject();
var replay=JsonNode.Parse(File.ReadAllText(args[1]))!.AsObject();
if(original["SourceCommit"]!.GetValue<string>()!=pin||original["Cases"]!.AsArray().Count!=43||original["Network"]!["Cases"]!.AsArray().Count!=12||
   replay["SourceCommit"]!.GetValue<string>()!=pin||replay["Suite"]!.GetValue<string>()!="myth-light-fd72")throw new InvalidDataException("Original qualified synthetic fixture");
string owner=original["Network"]!["Owner"]!.GetValue<string>(),password=replay["LoginPassword"]!.GetValue<string>(),mac=replay["Mac"]!.GetValue<string>();
if(owner!=replay["Account"]!.GetValue<string>()+"_tcp"||!Regex.IsMatch(password,"^[a-f0-9]{48}$")||!Regex.IsMatch(mac,"^[a-f0-9]{12}$"))throw new InvalidDataException("Original login proof");
string connection=Environment.GetEnvironmentVariable("CN100_MYSQL_CONNECTION")??"";var options=new MySqlConnectionStringBuilder(connection);
if(options.Server!="127.0.0.1"||options.Port!=33360||!Regex.IsMatch(options.UserID,"^cn100_audit_[a-f0-9]{12}$")||!Regex.IsMatch(options.Database,"^dnf100_custody_replay_source_[0-9]+$"))throw new InvalidDataException("Isolated supplemental schema");
string output=Path.GetFullPath(args[2]),directory=Path.GetDirectoryName(output)!;Directory.CreateDirectory(directory);
var cfg=new AppConfig();CharStore.InitializeMySql(cfg);var log=new FileLog(Path.Combine(directory,"custody-log"));
string world=Path.Combine(directory,"custody-world");var store=new CharStore(cfg,log,world);
using var sql=new MySqlConnection(connection);sql.Open();
var commit=typeof(CharStore).GetMethod("CommitCharacterState",hidden,null,[typeof(CharRow),typeof(string)],null)!;
var apply=typeof(GameServer).GetMethod("ApplyTicketRow",BindingFlags.Static|BindingFlags.NonPublic)!;
var dispatch=typeof(GameServer).GetMethod("DispatchTestSerializedAsync",hidden)!;
JsonObject baseline=original["Network"]!["Initial"]!.DeepClone().AsObject();
void Restore()
{
    foreach(string table in new[]{"cn100_documents","cn100_characters","cn100_accounts"})new MySqlCommand("DELETE FROM "+table,sql).ExecuteNonQuery();
    int ordinal=0;foreach(var row in baseline["Accounts"]!.AsArray()){using var q=new MySqlCommand("INSERT INTO cn100_accounts(account_id,ordinal_value,snapshot_json) VALUES(@id,@o,@j)",sql);q.Parameters.AddWithValue("id",row!["Id"]!.GetValue<string>());q.Parameters.AddWithValue("o",ordinal++);q.Parameters.AddWithValue("j",row.ToJsonString());q.ExecuteNonQuery();}
    ordinal=0;foreach(var raw in baseline["Rows"]!.AsArray()){var row=raw!.Deserialize<CharRow>()!;using var q=new MySqlCommand("INSERT INTO cn100_characters(character_id,account_id,slot_value,character_name,ordinal_value,snapshot_json) VALUES(@id,@a,@s,@n,@o,@j)",sql);q.Parameters.AddWithValue("id",row.Id);q.Parameters.AddWithValue("a",row.AccountId);q.Parameters.AddWithValue("s",row.Slot);q.Parameters.AddWithValue("n",row.Name);q.Parameters.AddWithValue("o",ordinal++);q.Parameters.AddWithValue("j",raw.ToJsonString());q.ExecuteNonQuery();}
    foreach(var row in baseline["Documents"]!.AsArray()){using var q=new MySqlCommand("INSERT INTO cn100_documents(document_key,revision,payload) VALUES(@k,@r,@p)",sql);q.Parameters.AddWithValue("k",row!["Key"]!.GetValue<string>());q.Parameters.AddWithValue("r",row["Revision"]!.GetValue<long>());q.Parameters.AddWithValue("p",row["Payload"]!.ToJsonString());q.ExecuteNonQuery();}
    using var update=new MySqlCommand("UPDATE cn100_world SET revision=@r,globals_json=@g WHERE singleton=1",sql);update.Parameters.AddWithValue("r",baseline["Revision"]!.GetValue<long>());update.Parameters.AddWithValue("g",baseline["Globals"]!.ToJsonString());update.ExecuteNonQuery();
}
JsonObject Snapshot()
{
    JsonArray Rows(string command){using var q=new MySqlCommand(command,sql);using var r=q.ExecuteReader();var rows=new JsonArray();while(r.Read())rows.Add(JsonNode.Parse(r.GetString(0)));return rows;}
    var result=new JsonObject{["Accounts"]=Rows("SELECT snapshot_json FROM cn100_accounts ORDER BY ordinal_value"),["Rows"]=Rows("SELECT snapshot_json FROM cn100_characters ORDER BY ordinal_value")};
    using(var q=new MySqlCommand("SELECT revision,globals_json FROM cn100_world WHERE singleton=1",sql))using(var r=q.ExecuteReader()){r.Read();result["Revision"]=r.GetInt64(0);result["Globals"]=JsonNode.Parse(r.GetString(1));}
    var docs=new JsonArray();using(var q=new MySqlCommand("SELECT document_key,revision,payload FROM cn100_documents ORDER BY document_key",sql))using(var r=q.ExecuteReader())while(r.Read())docs.Add(new JsonObject{["Key"]=r.GetString(0),["Revision"]=r.GetInt64(1),["Payload"]=JsonNode.Parse(r.GetString(2))});result["Documents"]=docs;return result;
}
CharRow Save(CharRow row,Action<JsonObject> edit){var state=JsonNode.Parse(row.StateJson)!.AsObject();edit(state);return (CharRow?)commit.Invoke(store,[row,state.ToJsonString()])??throw new InvalidDataException("Original archive commit");}
byte[] Body(long item,int from,int target,int custody,uint count,bool withdraw=false){var body=new byte[28];body[0]=(byte)(withdraw?custody:0);BitConverter.GetBytes((ushort)from).CopyTo(body,1);BitConverter.GetBytes((uint)item).CopyTo(body,3);BitConverter.GetBytes(count).CopyTo(body,7);body[11]=(byte)(withdraw?0:custody);BitConverter.GetBytes((ushort)target).CopyTo(body,12);return body;}
async Task<byte[][]> Frames(FaultStream stream){using var input=new MemoryStream(stream.ToArray());var frames=new List<byte[]>();while(input.Position<input.Length)frames.Add(await Wire.ReadServerFrameAsync(input,CancellationToken.None));return frames.ToArray();}
var cases=new List<object>();
var specs=new List<(string Name,long Item,int Custody,bool Oversized,bool Getter,int Stop)>();
foreach(int custody in new[]{0,2,12})foreach(bool oversized in new[]{false,true})specs.Add(($"myth-{custody}-"+(oversized?"oversized":"move"),490023249,custody,oversized,false,-1));
foreach(long item in new[]{490710858L,490711115L,490711030L})foreach(bool oversized in new[]{false,true})specs.Add(($"box-{item}-"+(oversized?"oversized":"move"),item,12,oversized,false,-1));
specs.Add(("main-stale-codes",490023249,0,false,false,-1));
specs.Add(("personal-withdraw-getter",490023249,2,false,true,-1));specs.Add(("account-withdraw-getter",490023249,12,false,true,-1));
specs.Add(("main-send-fault",490023249,0,false,false,2));specs.Add(("box-send-fault",490710858,12,false,false,2));
foreach(var spec in specs)
{
    checkpoint=spec.Name;Restore();store=new CharStore(cfg,log,world);
    var main=store.ListCharacters(owner).Single(row=>row.Slot==0);
    int source=CharStore.CategoryRange(spec.Item).Start;
    Save(main,state=>{state["inventory"]=new JsonArray(new JsonArray(source,spec.Item,3),new JsonArray(363,3033,23));state["equipment_lock"]=new JsonObject{["09"]=null,["10"]=false};state["sort_lock"]=new JsonObject{["+67"]=null,["066"]=false};});
    if(spec.Getter){var ready=store.FindCharacter(main.Id)!;if(spec.Custody==2){if(store.MovePersonalCargo(ready,true,source,1,1,spec.Item).Row==null)throw new InvalidDataException("Original withdrawal preparation");}else if(store.MoveAccountCargo(ready,true,source,0,1,spec.Item).Row==null)throw new InvalidDataException("Original account withdrawal preparation");}
    var initial=Snapshot();var pending=new AuthPending();var auth=new AuthHttpHost(store,log,pending);
    var login=(ValueTuple<int,object>)typeof(AuthHttpHost).GetMethod("Login",hidden)!.Invoke(auth,[JsonSerializer.SerializeToUtf8Bytes(new{account=owner,password,mac}),null])!;if(login.Item1!=200)throw new InvalidDataException("Original HTTP qualification");
    var game=new GameServer(cfg,store,log,pending);using var stream=new FaultStream();var s=new GameSession{Stream=stream,GamePort=10019,Perks=SoloPerks.Legacy,IsLoopback=true};
    async Task Call(ushort op,byte[] body){var arguments=new object?[dispatch.GetParameters().Length];arguments[0]=stream;arguments[1]=s;arguments[2]="custody-replay";arguments[3]=op;arguments[4]=body;await(Task)dispatch.Invoke(game,arguments)!;}
    foreach(var step in new(ushort Op,byte[] Body)[]{(585,new byte[8].Concat(Encoding.ASCII.GetBytes(mac)).ToArray()),(8,[]),(637,[]),(4,[0,0]),(637,[])})await Call(step.Op,step.Body);
    if(s.Selected?.Id!=main.Id||s.Phase!="Town")throw new InvalidDataException("Original real C4 qualification");
    var afterEntry=Snapshot();var campaign=JsonNode.Parse(afterEntry["Globals"]!["AdventureAccounts"]![owner]!["AradState"]!.GetValue<string>())!["Campaign"]!;
    var entropy=new{LimitRegion=campaign["LimitRegion"]!.GetValue<int>(),DailyAttributes=campaign["DailyAttributes"]!.DeepClone(),Formation=campaign["Formation"]!.DeepClone()};
    if(spec.Getter){var saved=Save(s.Selected!,state=>{state["inventory"]!.AsArray().Add(new JsonArray(70,8474,1));state["equipment_craft"]=new JsonObject{["70"]=new JsonObject{["Item"]=8474,["Type"]="old-invalid-type"}};});apply.Invoke(null,[s,saved]);}
    var before=Snapshot();var selected=s.Selected;var fixedProperty=typeof(CharRow).GetProperty("FixedMaterialRevision",BindingFlags.Instance|BindingFlags.NonPublic)!;var token=fixedProperty.GetValue(selected);
    byte[] request=spec.Getter?Body(spec.Item,spec.Custody==2?1:0,source+1,spec.Custody,1,true):Body(spec.Item,source,spec.Custody==0?source+1:spec.Custody==2?1:0,spec.Custody,spec.Oversized?4u:1u);
    if(spec.Name=="main-stale-codes")request=Body(0,source,source+1,0,0);
    stream.Reset(spec.Stop);long now=DateTimeOffset.UtcNow.ToUnixTimeMilliseconds();string? error=null;
    try{await Call(19,request);}catch(Exception failure){error=failure.GetBaseException().GetType().Name;}
    var frames=await Frames(stream);var after=Snapshot();long delta=after["Revision"]!.GetValue<long>()-before["Revision"]!.GetValue<long>();
    Console.WriteLine($"CUSTODY_SOURCE_CHECKPOINT case={spec.Name} delta={delta} frames={frames.Length} error={error??"none"}");
    if(spec.Getter){if(delta!=1||error!="InvalidOperationException"||frames.Length!=1||frames[0][16]!=1)throw new InvalidDataException("Original committed getter boundary");}
    else if(spec.Stop>=0){if(delta!=1||error!="IOException"||frames.Length!=spec.Stop)throw new InvalidDataException("Original send boundary");}
    else{
        bool rejected=spec.Oversized||spec.Name=="main-stale-codes";
        if(error!=null||delta!=(rejected?0:1)||frames[0][16]!=(rejected?0:1))throw new InvalidDataException("Original lock replay outcome");
        bool restored=frames.Any(f=>f[0]==0&&BitConverter.ToUInt16(f,1)==251)&&frames.Any(f=>f[0]==1&&BitConverter.ToUInt16(f,1)==705);
        if(spec.Custody==0&&rejected){if(restored)throw new InvalidDataException("Original main rejection does not restore locks");}
        else if(!restored)throw new InvalidDataException("Original lock restoration required");
    }
    cases.Add(new{Name=spec.Name,Item=spec.Item,Custody=spec.Custody,Oversized=spec.Oversized,Getter=spec.Getter,Stop=spec.Stop,NowMillis=now,Initial=initial,AfterEntry=afterEntry,EntryEntropy=entropy,Before=before,After=after,SelectedBefore=selected,SelectedAfter=s.Selected,FixedRevision=token,Body=request,Frames=frames,Error=error,Saved=delta==1});
    typeof(GameServer).GetMethod("UnregisterOnline",hidden)!.Invoke(game,[s]);
}
if(cases.Count!=17)throw new InvalidDataException("Complete supplemental cases");
File.WriteAllBytes(output,JsonSerializer.SerializeToUtf8Bytes(new{SourceCommit=pin,BaseSha256=Convert.ToHexString(SHA256.HashData(File.ReadAllBytes(args[0]))).ToLowerInvariant(),Owner=owner,Cases=cases}));
Console.WriteLine("CSHARP_FD72_CUSTODY_REPLAY_PASS cases=17 normal=13 getter=2 io=2");
}
catch(Exception failure){Console.Error.WriteLine($"CSHARP_FD72_CUSTODY_REPLAY_FAIL checkpoint={checkpoint} type={failure.GetBaseException().GetType().Name}");if(args.Length==3)File.WriteAllText(Path.Combine(Path.GetDirectoryName(Path.GetFullPath(args[2]))!,"source-error.log"),failure.ToString());Environment.ExitCode=1;}
sealed class FaultStream:MemoryStream
{
    int stop=-1,position;
    public void Reset(int at){stop=at;position=0;SetLength(0);Position=0;}
    public override ValueTask WriteAsync(ReadOnlyMemory<byte> bytes,CancellationToken token=default){if(position++==stop)throw new IOException("Isolated custody send failure");return base.WriteAsync(bytes,token);}
}
