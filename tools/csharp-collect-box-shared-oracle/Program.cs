using FreshRoot;
using MySqlConnector;
using System.Reflection;
using System.Text.Json;
using System.Text.Json.Nodes;
using System.Text.RegularExpressions;

string phase="preflight";
try {
const BindingFlags Private=BindingFlags.Instance|BindingFlags.NonPublic;
const int item=490708048;
const byte group=10;
if(args.Length!=1)throw new InvalidOperationException("isolated evidence path required");
var source=Environment.GetEnvironmentVariable("SOURCE_COMMIT")!;
var rust=Environment.GetEnvironmentVariable("RUST_COMMIT")!;
if(source!="68d38fbd5e2a26e6cbef6a500325a27299ddac1f"||!Regex.IsMatch(rust,"^[a-f0-9]{40}$")||
   CollectBoxCN.Group(item)!=group||!CollectBoxCN.Shared(group))
    throw new InvalidOperationException("fixed ordinary shared item metadata");
var connection=Environment.GetEnvironmentVariable("CN100_MYSQL_CONNECTION")!;
var options=new MySqlConnectionStringBuilder(connection);
var dbuser=Environment.GetEnvironmentVariable("CN100_DB_USER")!;
var owner=Environment.GetEnvironmentVariable("COLLECT_SHARED_OWNER")!;
var outsider=Environment.GetEnvironmentVariable("COLLECT_SHARED_OTHER")!;
var secret=Environment.GetEnvironmentVariable("COLLECT_SHARED_OWNER_SECRET")!;
var otherSecret=Environment.GetEnvironmentVariable("COLLECT_SHARED_OTHER_SECRET")!;
if(!Regex.IsMatch(owner,"^cbx_[a-f0-9]{12}$")||!Regex.IsMatch(outsider,"^cbx_[a-f0-9]{12}$")||owner==outsider||
   !Regex.IsMatch(secret,"^[a-f0-9]{48}$")||!Regex.IsMatch(otherSecret,"^[a-f0-9]{48}$")||secret==otherSecret||
   !Regex.IsMatch(dbuser,"^audit_[a-f0-9]{12}$")||options.UserID!=dbuser||options.Server!="127.0.0.1"||options.Port!=33360||
   !Regex.IsMatch(options.Database,"^dnf100_game_source_[0-9]+$"))
    throw new InvalidOperationException("dedicated identities and database required");
var dir=Path.GetDirectoryName(Path.GetFullPath(args[0]))!;Directory.CreateDirectory(dir);
phase="source-create";
var config=new AppConfig();CharStore.InitializeMySql(config);
var log=new FileLog(Path.Combine(dir,"source-log"));
var store=new CharStore(config,log,Path.Combine(dir,"source-world"));
if(store.Counts()!=(0,0)||!store.CreateAccount(owner,secret)||!store.CreateAccount(outsider,otherSecret))
    throw new InvalidOperationException("fresh isolated accounts");
var a=store.CreateCharacter(owner,"共享甲",0,0,0)!;
var b=store.CreateCharacter(owner,"共享乙",0,1,0)!;
var c=store.CreateCharacter(outsider,"其他角色",0,0,0)!;
var commit=typeof(CharStore).GetMethod("CommitCharacterState",Private,null,[typeof(CharRow),typeof(string)],null)!;
var dispatch=typeof(GameServer).GetMethod("DispatchCoreAsync",Private)!;
using var sql=new MySqlConnection(connection);sql.Open();
string Scalar(string cmd){using var q=new MySqlCommand(cmd,sql);return Convert.ToString(q.ExecuteScalar())!;}
void Sql(string cmd){using var q=new MySqlCommand(cmd,sql);q.ExecuteNonQuery();}
string[] Rows(string cmd){using var q=new MySqlCommand(cmd,sql);using var r=q.ExecuteReader();var rows=new List<string>();while(r.Read())rows.Add(r.GetString(0));return rows.ToArray();}
object[] Docs(){using var q=new MySqlCommand("SELECT document_key,revision,payload FROM cn100_documents ORDER BY document_key",sql);using var r=q.ExecuteReader();var rows=new List<object>();while(r.Read())rows.Add(new{Key=r.GetString(0),Revision=r.GetInt64(1),Payload=JsonNode.Parse(r.GetString(2))});return rows.ToArray();}
JsonObject Globals()=>JsonNode.Parse(Scalar("SELECT globals_json FROM cn100_world WHERE singleton=1"))!.AsObject();
long Revision()=>long.Parse(Scalar("SELECT revision FROM cn100_world WHERE singleton=1"));
string RawRole(int id)=>Scalar($"SELECT snapshot_json FROM cn100_characters WHERE character_id={id}");
CharRow Physical(int id)=>JsonSerializer.Deserialize<CharRow>(RawRole(id))!;
object Snapshot()=>new{
    Accounts=Rows("SELECT snapshot_json FROM cn100_accounts ORDER BY ordinal_value").Select(v=>JsonNode.Parse(v)).ToArray(),
    Characters=Rows("SELECT snapshot_json FROM cn100_characters ORDER BY ordinal_value").Select(v=>JsonNode.Parse(v)).ToArray(),
    Revision=Revision(),Globals=Globals(),Documents=Docs()
};
string PhysicalWorld()=>JsonSerializer.Serialize(new{Accounts=Rows("SELECT snapshot_json FROM cn100_accounts ORDER BY ordinal_value"),Rows=Rows("SELECT snapshot_json FROM cn100_characters ORDER BY ordinal_value"),World=Rows("SELECT CONCAT(revision,':',globals_json) FROM cn100_world"),Documents=Rows("SELECT CONCAT(document_key,':',revision,':',payload) FROM cn100_documents ORDER BY document_key")});
int Held(int id)=>checked((int)CharStore.GetInventory(Physical(id)).Where(v=>v.ItemId==item).Sum(v=>v.Count));
int Shared(string account)=>Globals()["SharedCollectBoxes"]?[account] is JsonArray rows?rows.Count(v=>v!.GetValue<int>()==item):0;
void Conserved(int ah,int bh,int shared){
    if(Held(a.Id)!=ah||Held(b.Id)!=bh||Held(c.Id)!=0||Shared(owner)!=shared||Shared(outsider)!=0||ah+bh+shared!=1)
        throw new InvalidOperationException("original single existing shared instance not conserved");
}
phase="source-preheld";
var state=JsonNode.Parse(a.StateJson)!.AsObject();
if(!CharStore.AllowedBagPosition(a,item,67)||CharStore.LockedInBag(a,67)||CharStore.GetInventory(a).Any(v=>v.Slot==67))
    throw new InvalidOperationException("original existing fixture slot unavailable");
// Same exact preheld ordinary item as #17. No claim of natural acquisition;
// do not change level, quests, currency, actor phase or any other item.
var bag=state["inventory"] as JsonArray??new JsonArray();
if(state["inventory"]==null)state["inventory"]=bag;
bag.Add(new JsonArray(67,item,1));
if(commit.Invoke(store,[store.FindCharacter(a.Id)!,state.ToJsonString()])==null)
    throw new InvalidOperationException("original isolated preheld item");
Conserved(1,0,0);
GameSession Session(Stream stream,string account)=>new(){Authed=true,Account=account,Selected=null,
    Roster=store.ListCharacters(account),Phase="CharacterList",Town=38,Area=1,Stream=stream,
    Perks=SoloPerks.Legacy,GamePort=10019,IsLoopback=true};
async Task<byte[][]> Send(GameServer host,GameSession session,MemoryStream stream,ushort op,byte[] body){
    stream.SetLength(0);stream.Position=0;
    await(Task)dispatch.Invoke(host,[stream,session,"collect-box-source",op,body,null,null])!;
    using var capture=new MemoryStream(stream.ToArray(),writable:false);
    var frames=new List<byte[]>();while(capture.Position<capture.Length)frames.Add(await Wire.ReadServerFrameAsync(capture,CancellationToken.None));return frames.ToArray();
}
byte[] Insert(byte g,ushort slot,int value){var body=new byte[8];body[0]=g;BitConverter.GetBytes(slot).CopyTo(body,2);BitConverter.GetBytes(value).CopyTo(body,4);return body;}
byte[] Remove(byte g,int value)=>new byte[]{g}.Concat(BitConverter.GetBytes(value)).ToArray();
var warmGame=new GameServer(config,store,log,new AuthPending());
using(var warmWire=new MemoryStream()){
    foreach(var entry in new[]{(owner,(byte)0,a.Id),(owner,(byte)1,b.Id),(outsider,(byte)0,c.Id)}){
        var warm=Session(warmWire,entry.Item1);
        var frames=await Send(warmGame,warm,warmWire,4,[entry.Item2,0]);
        if(warm.Selected?.Id!=entry.Item3||!frames.Any(f=>f[0]==1&&BitConverter.ToUInt16(f,1)==4&&f[16]==1))
            throw new InvalidOperationException("actual warm select");
        await Send(warmGame,warm,warmWire,7,[]);
    }
}
var initial=Snapshot();long now=DateTimeOffset.UtcNow.ToUnixTimeSeconds();
var game=new GameServer(config,store,log,new AuthPending());
using var wire=new MemoryStream();using var otherWire=new MemoryStream();
var nativeOwner=Session(wire,owner);var nativeOther=Session(otherWire,outsider);
var steps=new List<object>();int commits=0,views=0,actions=0,rollbacks=0;
async Task Select(string name,bool other,byte index,int id,int shared,bool selected){
    phase=name;
    var session=other?nativeOther:nativeOwner;var stream=other?otherWire:wire;
    var before=Snapshot();
    var frames=await Send(game,session,stream,4,[index,0]);
    var selectedRole=session.Selected;
    if(selectedRole==null||selectedRole.Id!=id||selectedRole.AccountId!=(other?outsider:owner)||!frames.Any(f=>f[0]==1&&BitConverter.ToUInt16(f,1)==4&&f[16]==1))
        throw new InvalidOperationException("actual current role select");
    var ready=await Send(game,session,stream,63,[]);
    var boxes=ready.Where(f=>f[0]==0&&BitConverter.ToUInt16(f,1)==1018).ToArray();
    var own=boxes.Single(f=>f[16]==group);
    if(boxes.Length!=12||own[17]!=(selected?1:0)||own[23]!=shared||
       (shared==1&&BitConverter.ToInt32(own,24)!=item))
        throw new InvalidOperationException("source shared own view");
    steps.Add(new{Name=name,Kind="select",Other=other,Index=index,Role=id,Shared=shared,Selected=selected,Frames=boxes,Before=before,After=Snapshot()});
    views++;
}
async Task Leave(string name,bool other){
    phase=name;
    var session=other?nativeOther:nativeOwner;var stream=other?otherWire:wire;var before=Snapshot();
    await Send(game,session,stream,7,[]);
    if(session.Selected!=null)throw new InvalidOperationException("source leave");
    steps.Add(new{Name=name,Kind="leave",Other=other,Before=before,After=Snapshot()});
}
async Task Action(string name,bool other,ushort op,byte[] body,int frameCount,bool saved=false,bool sqlFault=false){
    phase=name;
    var session=other?nativeOther:nativeOwner;var stream=other?otherWire:wire;var id=session.Selected!.Id;
    var before=Snapshot();var raw=PhysicalWorld();long revision=Revision();
    var others=new[]{a.Id,b.Id,c.Id}.Where(x=>x!=id).Select(x=>RawRole(x)).ToArray();
    var accounts=Rows("SELECT snapshot_json FROM cn100_accounts ORDER BY ordinal_value");
    var documents=Rows("SELECT CONCAT(document_key,':',revision,':',payload) FROM cn100_documents ORDER BY document_key");
    var originalGlobals=Globals();originalGlobals.Remove("SharedCollectBoxes");
    if(sqlFault)Sql("CREATE TRIGGER box_fault BEFORE UPDATE ON cn100_world FOR EACH ROW BEGIN INSERT INTO collect_shared_attempts VALUES(1); SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='isolated shared box write failure'; END");
    byte[][] frames;
    try{frames=await Send(game,session,stream,op,body);}finally{if(sqlFault)Sql("DROP TRIGGER box_fault");}
    if(frames.Length!=frameCount)throw new InvalidOperationException("source actual response count");
    if(saved){if(Revision()!=revision+1)throw new InvalidOperationException("source exact commit");commits++;}
    else if(PhysicalWorld()!=raw)throw new InvalidOperationException("source rejected operation changed physical state");
    var afterGlobals=Globals();afterGlobals.Remove("SharedCollectBoxes");
    if(originalGlobals.ToJsonString()!=afterGlobals.ToJsonString()||!accounts.SequenceEqual(Rows("SELECT snapshot_json FROM cn100_accounts ORDER BY ordinal_value"))||!documents.SequenceEqual(Rows("SELECT CONCAT(document_key,':',revision,':',payload) FROM cn100_documents ORDER BY document_key"))||
       !others.SequenceEqual(new[]{a.Id,b.Id,c.Id}.Where(x=>x!=id).Select(x=>RawRole(x))))
        throw new InvalidOperationException("source other roles/accounts/documents/globals changed");
    if(sqlFault){if(Scalar("SELECT COUNT(*) FROM collect_shared_attempts")!="1")throw new InvalidOperationException("actual source rollback missing");rollbacks++;}
    steps.Add(new{Name=name,Kind="action",Other=other,Opcode=op,Body=body,Frames=frames,Before=before,After=Snapshot(),Saved=saved,SqlFault=sqlFault});
    actions++;
}
Sql("CREATE TABLE collect_shared_attempts(marker INT NOT NULL) ENGINE=MyISAM");
try{
    await Select("select-a",false,0,a.Id,0,false);
    await Action("a-select-shared",false,1015,[group],2,true);
    await Action("a-insert",false,1016,Insert(group,67,item),3,true);Conserved(0,0,1);
    await Action("a-repeat-insert",false,1016,Insert(group,67,item),4);
    await Leave("a-leave",false);
    await Select("select-other",true,0,c.Id,0,false);
    await Action("other-select-shared",true,1015,[group],2,true);
    await Action("other-remove-denied",true,1017,Remove(group,item),4);Conserved(0,0,1);
    await Leave("other-leave",true);
    await Select("select-b",false,1,b.Id,1,false);
    await Action("b-wrong-theme-remove",false,1017,Remove(group,item),4);
    await Action("b-select-shared",false,1015,[group],2,true);
    await Action("b-remove-write-failure",false,1017,Remove(group,item),4,sqlFault:true);Conserved(0,0,1);
    await Action("b-remove",false,1017,Remove(group,item),3,true);Conserved(0,1,0);
    await Action("b-repeat-remove",false,1017,Remove(group,item),4);
    await Leave("b-leave",false);
    await Select("reselect-a",false,0,a.Id,0,true);Conserved(0,1,0);
    await Leave("a-second-leave",false);
    await Select("reselect-b",false,1,b.Id,0,true);Conserved(0,1,0);
    if(actions!=10||commits!=5||views!=5||rollbacks!=1||steps.Count!=19)
        throw new InvalidOperationException("complete bounded shared fixture");
    File.WriteAllBytes(args[0],JsonSerializer.SerializeToUtf8Bytes(new{SourceCommit=source,RustCommit=rust,Initial=initial,Steps=steps,
        Final=Snapshot(),Now=now,Commits=commits,Views=views,Actions=actions,Rollbacks=rollbacks}));
    Console.WriteLine("CSHARP_COLLECT_SHARED_PASS actions=10 commits=5 views=5 rollback=1 original=1");
}finally{Sql("DROP TRIGGER IF EXISTS box_fault");Sql("DROP TABLE IF EXISTS collect_shared_attempts");}
}catch(Exception error){
    var category=error switch{MySqlException=>"mysql",TargetInvocationException=>"reflection",InvalidOperationException=>"invalid-operation",ArgumentException=>"argument",IOException=>"io",JsonException=>"json",_=>"other"};
    var frame=new System.Diagnostics.StackTrace(error,true).GetFrames()?.FirstOrDefault(f=>Path.GetFileName(f.GetFileName())=="Program.cs"&&f.GetFileLineNumber()>0);
    Console.WriteLine($"CSHARP_COLLECT_SHARED_DIAGNOSTIC phase={phase} category={category} line={frame?.GetFileLineNumber()??0}");Environment.ExitCode=1;
}
