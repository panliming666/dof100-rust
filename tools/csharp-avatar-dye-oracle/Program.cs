using FreshRoot;
using MySqlConnector;
using System.Collections.Concurrent;
using System.Reflection;
using System.Text.Json;
using System.Text.Json.Nodes;
using System.Text.RegularExpressions;
const BindingFlags Private=BindingFlags.Instance|BindingFlags.NonPublic;
if(args.Length!=1)throw new ArgumentException("Explicit evidence output");
var source=Environment.GetEnvironmentVariable("SOURCE_COMMIT")!;
var rust=Environment.GetEnvironmentVariable("RUST_COMMIT")!;
if(source!="68d38fbd5e2a26e6cbef6a500325a27299ddac1f"||!Regex.IsMatch(rust,"^[a-f0-9]{40}$"))throw new InvalidOperationException("Pinned source and rust commits");
var connection=Environment.GetEnvironmentVariable("CN100_MYSQL_CONNECTION")!;
var options=new MySqlConnectionStringBuilder(connection);
if(options.Server!="127.0.0.1"||options.Port!=33360||options.UserID!="cn100_audit"||
    !Regex.IsMatch(options.Database,"^dnf100_game_source_[0-9]+$"))throw new InvalidOperationException("Dedicated source DB");
var dir=Path.GetDirectoryName(Path.GetFullPath(args[0]))!;Directory.CreateDirectory(dir);
var config=new AppConfig();CharStore.InitializeMySql(config);
var log=new FileLog(Path.Combine(dir,"source-log"));
var store=new CharStore(config,log,Path.Combine(dir,"source-world"));
const string owner="dye_owner";
if(store.Counts()!=(0,0)||!store.CreateAccount(owner,"economy-test-only"))throw new InvalidOperationException("Fresh source DB");
var role=store.CreateCharacter(owner,"染色主角色",0,0,0)!;
var sibling=store.CreateCharacter(owner,"染色旁角色",0,1,0)!;
var original=JsonNode.Parse(role.StateJson)!.AsObject();
var commit=typeof(CharStore).GetMethod("CommitCharacterState",Private,null,[typeof(CharRow),typeof(string)],null)!;
var core=typeof(GameServer).GetMethod("DispatchCoreAsync",Private)!;

using var sql=new MySqlConnection(connection);sql.Open();
string Scalar(string command){using var q=new MySqlCommand(command,sql);return Convert.ToString(q.ExecuteScalar())!;}
void Sql(string command){using var q=new MySqlCommand(command,sql);q.ExecuteNonQuery();}
string[] Rows(string command){using var q=new MySqlCommand(command,sql);using var r=q.ExecuteReader();var rows=new List<string>();while(r.Read())rows.Add(r.GetString(0));return rows.ToArray();}
object Snapshot()=>new{
    Accounts=Rows("SELECT snapshot_json FROM cn100_accounts ORDER BY ordinal_value").Select(s=>JsonNode.Parse(s)).ToArray(),
    Characters=Rows("SELECT snapshot_json FROM cn100_characters ORDER BY ordinal_value").Select(s=>JsonNode.Parse(s)).ToArray(),
    Revision=long.Parse(Scalar("SELECT revision FROM cn100_world WHERE singleton=1")),
    Globals=JsonNode.Parse(Scalar("SELECT globals_json FROM cn100_world WHERE singleton=1"))
};
string Physical()=>JsonSerializer.Serialize(new{
    Account=Rows("SELECT snapshot_json FROM cn100_accounts ORDER BY ordinal_value"),
    Roles=Rows("SELECT snapshot_json FROM cn100_characters ORDER BY ordinal_value"),
    World=Rows("SELECT CONCAT(revision,':',globals_json) FROM cn100_world"),
    Documents=Rows("SELECT CONCAT(document_key,':',revision,':',payload) FROM cn100_documents ORDER BY document_key")
});
long Revision()=>long.Parse(Scalar("SELECT revision FROM cn100_world WHERE singleton=1"));
GameSession Session(Stream stream,CharRow? selected,bool authed=true,string phase="Town")=>new(){Authed=authed,Account=authed?owner:null,Selected=selected,Roster=authed?store.ListCharacters(owner):[],Phase=phase,Town=38,Area=1,Stream=stream,Perks=SoloPerks.Legacy,GamePort=10019,IsLoopback=true};
async Task<byte[][]> Dispatch(GameServer host,GameSession session,MemoryStream stream,ushort op,byte[] body){
    stream.SetLength(0);stream.Position=0;
    await(Task)core.Invoke(host,[stream,session,"avatar-dye-source",op,body,null,null])!;
    using var capture=new MemoryStream(stream.ToArray(),writable:false);
    var frames=new List<byte[]>();while(capture.Position<capture.Length)frames.Add(await Wire.ReadServerFrameAsync(capture,CancellationToken.None));return frames.ToArray();
}
byte[] Dye(ushort source,ushort target)=>[..BitConverter.GetBytes(source),..BitConverter.GetBytes(target)];
byte[] Open(ushort source,uint item)=>[..BitConverter.GetBytes(source),..BitConverter.GetBytes(123u),..BitConverter.GetBytes(item)];
var state=original.DeepClone().AsObject();state["tutorial_finished"]=true;state["accepted_quests"]=new JsonArray(3181);state["completed_quests"]=new JsonArray();
state["inventory"]=new JsonArray(new JsonArray(65,490704669,2),new JsonArray(66,490704716,2),new JsonArray(67,490704668,1),new JsonArray(68,490704670,1),new JsonArray(69,490704671,1),new JsonArray(70,490704672,1),new JsonArray(121,490704669,1));
state["avatar_inventory"]=new JsonArray(new JsonArray(0,39000,3,0,1,1),new JsonArray(1,401500091,3,0,1,1),new JsonArray(2,39000,1,1,1,1),new JsonArray(3,39000,3,0,1,1),new JsonArray(4,39000,3,0,1,1),new JsonArray(5,39020,3,0,1,1),new JsonArray(6,401500284,3,0,1,1),new JsonArray(7,39032,3,0,1,1));
state["inventory_locks"]=new JsonObject{["69"]=true};
state["avatar_locks"]=new JsonObject{["3"]=true};
state["avatar_dyes"]=new JsonObject{["4"]=new JsonObject{["Item"]=39000,["Period"]=3,["Started"]=1,["Color"]=24}};
if(CharStore.CategoryRange(490704669).Start!=65)throw new InvalidOperationException("Source dye range");
if(commit.Invoke(store,[store.FindCharacter(role.Id)!,state.ToJsonString()])==null)throw new InvalidOperationException("Source seed");
var warmGame=new GameServer(config,store,log,new AuthPending());
using(var warmWire=new MemoryStream()){
    var warm=Session(warmWire,null,true,"CharacterList");
    var frames=await Dispatch(warmGame,warm,warmWire,4,[0,0]);
    if(!frames.Any(f=>f[0]==1&&BitConverter.ToUInt16(f,1)==4&&f[16]==1))throw new InvalidOperationException("Source warm C4");
    await Dispatch(warmGame,warm,warmWire,7,[]);
}
var initial=Snapshot();long now=DateTimeOffset.UtcNow.ToUnixTimeSeconds();
var game=new GameServer(config,store,log,new AuthPending());using var wire=new MemoryStream();var actor=Session(wire,null,true,"CharacterList");
await Dispatch(game,actor,wire,4,[0,0]);
var steps=new List<object>();int commits=0;
async Task Step(string name,ushort op,byte[] body,int count,bool saved=false,bool sqlFault=false){
    long rev=Revision();string raw=Physical();var before=Snapshot();
    if(sqlFault)Sql("CREATE TRIGGER dye_fault BEFORE UPDATE ON cn100_world FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='isolated dye failure'");
    byte[][] frames;
    try{frames=await Dispatch(game,actor,wire,op,body);}finally{if(sqlFault)Sql("DROP TRIGGER dye_fault");}
    if(frames.Length!=count)throw new InvalidOperationException($"Source frame count {name}: {frames.Length} expected {count}");
    if(saved){if(Revision()!=rev+1)throw new InvalidOperationException("Source commit "+name);commits++;}
    else if(Physical()!=raw)throw new InvalidOperationException("Rejected/readonly source mutated "+name);
    steps.Add(new{Name=name,Opcode=op,Body=body,Frames=frames,Before=before,After=Snapshot(),Saved=saved,SqlFault=sqlFault});
}
await Step("open-dye",44,Open(65,490704669),2);
await Step("open-locked",44,Open(69,490704671),1);
await Step("open-wrong-category",44,Open(121,490704669),1);
await Step("bad-length",490,[],3);
await Step("missing-target",490,Dye(65,99),3);
await Step("wrong-grade-ordinary",490,Dye(65,1),3);
await Step("wrong-grade-rare",490,Dye(66,0),3);
await Step("expired-target",490,Dye(65,2),3);
await Step("locked-target",490,Dye(65,3),3);
await Step("stale-instance",490,Dye(65,4),3);
await Step("nondyeable-target",490,Dye(65,5),3);
await Step("panda-outfit",490,Dye(65,6),3);
await Step("locked-material",490,Dye(69,0),3);
await Step("wrong-category",490,Dye(121,0),3);
await Step("ordinary-color",490,Dye(65,0),2,true);
await Step("same-color",490,Dye(65,0),3);
await Step("rare-color",490,Dye(66,1),2,true);
await Step("erase-color",490,Dye(67,0),2,true);
await Step("sql-save-failure",490,Dye(68,0),3,sqlFault:true);
await Step("recolor-after-fault",490,Dye(68,0),2,true);
await Step("second-avatar-last-stack",490,Dye(65,7),2,true);
await Step("empty-material",490,Dye(65,0),3);
var beforeRelog=Snapshot();
await Dispatch(game,actor,wire,7,[]);
var relog=await Dispatch(game,actor,wire,4,[0,0]);
if(!relog.Any(f=>f[0]==1&&BitConverter.ToUInt16(f,1)==4&&f[16]==1))throw new InvalidOperationException("Source relog C4");
var avatarRows=relog.Where(f=>f.Length>21&&f[0]==0&&BitConverter.ToUInt16(f,1)==13&&f[16]==1).ToArray();
if(avatarRows.Length!=1)throw new InvalidOperationException("Source relog avatar bag "+avatarRows.Length);
var final=Snapshot();
var ass=typeof(GiftCatalog).Assembly;
using var kindsRaw=ass.GetManifestResourceStream(ass.GetManifestResourceNames().Single(n=>n.EndsWith("equipment-kinds.json.gz")))!;
using var kindsGzip=new System.IO.Compression.GZipStream(kindsRaw,System.IO.Compression.CompressionMode.Decompress);
var kinds=JsonSerializer.Deserialize<Dictionary<long,string>>(kindsGzip)!;
using var catalogData=new MemoryStream();using var writer=new BinaryWriter(catalogData);
int avatarCount=0;
foreach(var id in kinds.Keys.OrderBy(v=>v)){
    if(GiftCatalog.AvatarSlot(id) is <0 or >7 || MayRewardsCN.PandaOutfit(id))continue;
    ushort ordinary=0,rare=0;
    for(int job=0;job<16;job++){
        if(AvatarDyes.Color(490704669,id,0,job)>0)ordinary|=(ushort)(1<<job);
        if(AvatarDyes.Color(490704716,id,0,job)>0)rare|=(ushort)(1<<job);
    }
    writer.Write((uint)id);writer.Write(ordinary);writer.Write(rare);avatarCount++;
}
var catalogHash=Convert.ToHexString(System.Security.Cryptography.SHA256.HashData(catalogData.ToArray()));
var colors=(byte[])typeof(AvatarDyes).GetField("Colors",BindingFlags.Static|BindingFlags.NonPublic)!.GetValue(null)!;
File.WriteAllBytes(args[0],JsonSerializer.SerializeToUtf8Bytes(new{SourceCommit=source,RustCommit=rust,Initial=initial,Now=now,Steps=steps,Commits=commits,BeforeRelog=beforeRelog,Final=final,AvatarRows=avatarRows,CatalogHash=catalogHash,AvatarCount=avatarCount,Colors=colors}));
Console.WriteLine($"CSHARP_AVATAR_DYE_PASS steps={steps.Count} commits={commits} avatarCount={avatarCount}");
