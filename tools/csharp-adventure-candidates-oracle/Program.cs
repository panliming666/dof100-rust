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
const string owner="adventure_candidates_owner", otherOwner="adventure_candidates_other_fixture";
if(store.Counts()!=(0,0)||!store.CreateAccount(owner,"economy-test-only")||!store.CreateAccount(otherOwner,"economy-test-only"))throw new InvalidOperationException("Fresh synthetic source DB");
var commit=typeof(CharStore).GetMethod("CommitCharacterState",Private,null,[typeof(CharRow),typeof(string),typeof(int)],null)!;
var core=typeof(GameServer).GetMethod("DispatchCoreAsync",Private)!;
var fullDispatch=typeof(GameServer).GetMethod("DispatchAsync",Private)!;
var register=typeof(GameServer).GetMethod("RegisterOnline",Private)!;
var sync=typeof(GameServer).GetMethod("SyncTownPresenceAsync",Private)!;
using var sql=new MySqlConnection(connection);sql.Open();
string Scalar(string command){using var q=new MySqlCommand(command,sql);return Convert.ToString(q.ExecuteScalar())!;}
void Sql(string command){using var q=new MySqlCommand(command,sql);q.ExecuteNonQuery();}
string[] Rows(string command){using var q=new MySqlCommand(command,sql);using var r=q.ExecuteReader();var rows=new List<string>();while(r.Read())rows.Add(r.GetString(0));return rows.ToArray();}
object Snapshot()=>new{Accounts=Rows("SELECT snapshot_json FROM cn100_accounts ORDER BY ordinal_value").Select(x=>JsonNode.Parse(x)).ToArray(),Characters=Rows("SELECT snapshot_json FROM cn100_characters ORDER BY ordinal_value").Select(x=>JsonNode.Parse(x)).ToArray(),Revision=long.Parse(Scalar("SELECT revision FROM cn100_world WHERE singleton=1")),Globals=JsonNode.Parse(Scalar("SELECT globals_json FROM cn100_world WHERE singleton=1"))};
string Physical()=>JsonSerializer.Serialize(new{
    Account=Rows("SELECT snapshot_json FROM cn100_accounts ORDER BY ordinal_value"),
    Roles=Rows("SELECT snapshot_json FROM cn100_characters ORDER BY ordinal_value"),
    World=Rows("SELECT CONCAT(revision,':',globals_json) FROM cn100_world"),
    Documents=Rows("SELECT CONCAT(document_key,':',revision,':',payload) FROM cn100_documents ORDER BY document_key")
});
CharRow Seed(string account,string name,int job,int slot,int level,byte grow,string weapon="normal"){
    var role=store.CreateCharacter(account,name,job,slot,grow)??throw new InvalidOperationException("Original synthetic create "+name);
    var state=JsonNode.Parse(role.StateJson)!.AsObject();
    state["tutorial_finished"]=true;state["accepted_quests"]=new JsonArray();state["completed_quests"]=new JsonArray();
    state["level"]=level;state["exp"]=CharStore.TotalExpForLevel(level);state["grow_type"]=grow;state["gold"]=300;
    long item=CharStore.GetEquipment(role).FirstOrDefault(v=>v.EquipSlot==11).ItemId;
    if(weapon=="none")state["equipment"]=new JsonArray();
    if(weapon is "expired" or "live"){
        if(item<=0)throw new InvalidOperationException("Source worn weapon fixture");
        state["equipment_craft"]=new JsonObject{["65547"]=JsonSerializer.SerializeToNode(new CharStore.CraftState(item,GrowthUntil:DateTimeOffset.UtcNow.ToUnixTimeSeconds()+(weapon=="expired"?-86400:86400)))};
    }
    return (CharRow?)commit.Invoke(store,[role,state.ToJsonString(),level])??throw new InvalidOperationException("Original fixture seed");
}
var current=Seed(owner,"查询主角",0,0,10,0);
for(int job=0;job<16;job++)Seed(owner,"职业"+job,job,job+1,90,0x21);
var expired=Seed(owner,"过期武器",0,17,100,0x31,"expired");
var empty=Seed(owner,"空装备",0,18,95,0x31,"none");
var live=Seed(owner,"有效武器",0,19,100,0x21,"live");
Seed(owner,"低等级",0,20,89,0x31);
Seed(owner,"低阶段",0,21,100,0x11);
Seed(owner,"无效分支",1,22,100,0x35);
var fifth=Seed(owner,"合格第五",0,23,100,0x35);
var forced=Seed(owner,"外传觉醒",9,24,95,0x30);
var tied=Seed(owner,"同级顺序",0,25,100,0x31);
var unrelated=Seed(otherOwner,"隔离旁角色",0,0,100,0x31);
if(CharStore.GetEquipment(expired).Any(v=>v.EquipSlot==11)||CharStore.GetEquipment(empty).Any(v=>v.EquipSlot==11)||!CharStore.GetEquipment(live).Any(v=>v.EquipSlot==11))throw new InvalidOperationException("Original current weapon eligibility");
var members=store.GetAdventureProfile(owner).Members;
if(members.Length!=22||members.Any(r=>r.AccountId!=owner||r.Id==unrelated.Id)||!members.Any(r=>r.Id==forced.Id)||!members.Any(r=>r.Id==fifth.Id))throw new InvalidOperationException("Original distinct member scope");
var order=members.Where(r=>r.Job==0&&AdventureRules.Branch(r)==1).Select(r=>r.Id).ToArray();
if(!order.SequenceEqual(new[]{expired.Id,tied.Id,empty.Id,live.Id,store.ListCharacters(owner).Single(r=>r.Slot==1).Id}))throw new InvalidOperationException("Original sort source");
GameSession Session(Stream stream,string phase,bool authed,CharRow? selected)=>new(){Authed=authed,Account=authed?owner:null,Selected=selected,Roster=authed?store.ListCharacters(owner):[],Phase=phase,Town=38,Area=1,Stream=stream,Perks=SoloPerks.Legacy,GamePort=10019,IsLoopback=true};
void Clear(MemoryStream stream){stream.SetLength(0);stream.Position=0;}
async Task<byte[][]> Dispatch(GameServer host,GameSession session,MemoryStream stream,ushort op,byte[] body){
    Clear(stream);await(Task)core.Invoke(host,[stream,session,"adventure-candidates-source",op,body,null,null])!;
    stream.Position=0;var result=new List<byte[]>();
    while(stream.Position<stream.Length)result.Add(await Wire.ReadServerFrameAsync(stream,CancellationToken.None));
    Clear(stream);return result.ToArray();
}
// The original career preview is an earlier production wrapper, not DispatchCore.
async Task<byte[][]> PreviewDispatch(GameServer host,GameSession actor,MemoryStream stream,ushort op,byte[] body){
    Clear(stream);await(Task)fullDispatch.Invoke(host,[stream,actor,"adventure-candidates-preview",op,body])!;
    stream.Position=0;var result=new List<byte[]>();
    while(stream.Position<stream.Length)result.Add(await Wire.ReadServerFrameAsync(stream,CancellationToken.None));
    Clear(stream);return result.ToArray();
}
async Task Select(GameServer host,GameSession session,MemoryStream stream){
    var frames=await Dispatch(host,session,stream,4,[0,0]);
    if(session.Selected?.Id!=current.Id||!frames.Any(f=>f[0]==1&&BitConverter.ToUInt16(f,1)==4&&f[16]==1))throw new InvalidOperationException("Actual original C4");
    await(Task)sync.Invoke(host,[session,(ushort)4,new byte[]{0,0},false])!;Clear(stream);
}
var warm=new GameServer(config,store,log,new AuthPending());
using(var w=new MemoryStream()){
    var a=Session(w,"CharacterList",true,null);
    await Select(warm,a,w);await Dispatch(warm,a,w,7,[]);
}
if(Rows("SELECT document_key FROM cn100_documents ORDER BY document_key").Length!=0)throw new InvalidOperationException("Unexpected source fixture document");
var initial=Snapshot();long now=DateTimeOffset.UtcNow.ToUnixTimeSeconds();
List<byte[]> requests=[[],[0],[0,0,0],[16,0],[255,255],[0,0x21]];
for(byte job=0;job<16;job++)foreach(byte b in new byte[]{1,0x21,0x31,0x41,0x71,0xa1,0x25,0x2f,0x20,0x22})requests.Add([job,b]);
List<byte[]> subset=[[0,0x21],[0,0x31],[9,0x2f],[10,0x32],[1,0x25],[],[16,0],[0,0,0]];
if(requests.Count!=166||subset.Count!=8)throw new InvalidOperationException("Request coverage");
var cases=new List<object>();int positive=0,emptyCount=0,nonempty=0;
async Task Cases(GameServer host,GameSession a,MemoryStream w,string phase,bool admitted,bool retired=false,bool all=false,bool preview=false){
    foreach(var body in all?requests:subset){
        var before=Physical();var frames=preview?await PreviewDispatch(host,a,w,1468,body):await Dispatch(host,a,w,1468,body);
        bool valid=admitted&&body.Length==2&&body[0]<16;
        byte[] expected;
        if(retired||preview)expected=[0,20,0];
        else if(!valid)expected=[0,1,0];
        else{
            int job=body[0],stage=(body[1]>>4)&7,branch=job is 9 or 10?1:body[1]&15;
            var eligible=store.GetAdventureProfile(owner).Members.Where(c=>c.Job==job&&AdventureRules.Branch(c)==branch&&AdventureRules.Stage(c)>=stage).ToArray();
            expected=Packets.AdventureCandidates(99,eligible);
            positive++;
            if(eligible.Length==0)emptyCount++;
            else {
                nonempty++;
                if(expected.Length!=4+52*eligible.Length||expected[2]!=99||expected[3]!=eligible.Length)throw new InvalidOperationException("Original candidate layout");
                for(int i=0;i<eligible.Length;i++){
                    var at=4+52*i;var member=eligible[i];
                    if(BitConverter.ToInt32(expected,at+12)!=member.Id||BitConverter.ToInt32(expected,at+8)!=member.Level||BitConverter.ToUInt32(expected,at+4)!=CharStore.GetEquipment(member).FirstOrDefault(k=>k.EquipSlot==11).ItemId||BitConverter.ToUInt16(expected,at+50)!=AdventureRules.Stage(member)||member.Id==unrelated.Id)throw new InvalidOperationException("Original own candidate bytes");
                }
            }
        }
        if(frames.Length!=1||frames[0][0]!=1||BitConverter.ToUInt16(frames[0],1)!=1468||!frames[0].AsSpan(16).SequenceEqual(expected)||Physical()!=before)throw new InvalidOperationException("Original C1468 "+phase);
        cases.Add(new{Phase=phase,Body=body,Frames=frames});
    }
}
var game=new GameServer(config,store,log,new AuthPending());
using var wire=new MemoryStream();var active=Session(wire,"CharacterList",true,null);
await Cases(game,Session(wire,"CharacterList",false,null),wire,"PreAuth",false);
await Cases(game,active,wire,"Roster",false);
await Select(game,active,wire);
await Cases(game,active,wire,"TownAll",true,all:true);
Sql("CREATE TRIGGER candidates_no_world_write BEFORE UPDATE ON cn100_world FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='read-only C1468'");
Sql("CREATE TRIGGER candidates_no_role_write BEFORE UPDATE ON cn100_characters FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='read-only C1468 roles'");
try{await Cases(game,active,wire,"TownWriteBlocked",true);}finally{Sql("DROP TRIGGER candidates_no_world_write");Sql("DROP TRIGGER candidates_no_role_write");}
await Dispatch(game,active,wire,7,[]);
await Cases(game,active,wire,"AfterC7",false);
await Select(game,active,wire);await Cases(game,active,wire,"TownRelog",true);
var online=(ConcurrentDictionary<int,GameSession>)typeof(GameServer).GetField("_online",Private)!.GetValue(game)!;
if(!online.TryRemove(current.Id,out var retired)||retired!=active||active.Selected?.Id!=current.Id)throw new InvalidOperationException("Actual source retired Selected");
using var freshWire=new MemoryStream();var fresh=Session(freshWire,"CharacterList",true,null);
await Select(game,fresh,freshWire);
await Cases(game,active,wire,"Retired",false,retired:true);
await Cases(game,fresh,freshWire,"Replacement",true);
// A lawful original preview uses its default rejection instead of the C1468 query.
var pv=await PreviewDispatch(game,fresh,freshWire,16,[..BitConverter.GetBytes(7142u),0]);
if(fresh.Phase!="DungeonSelect"||!pv.Any(f=>f[0]==1&&BitConverter.ToUInt16(f,1)==16&&f[16]==1))throw new InvalidOperationException("Actual original preview C16");
await Cases(game,fresh,freshWire,"PreviewSelect",false,preview:true);
var pvLoad=await PreviewDispatch(game,fresh,freshWire,37,[]);
if(fresh.Phase!="Dungeon"||!pvLoad.Any(f=>f[0]==1&&BitConverter.ToUInt16(f,1)==37&&f[16]==1))throw new InvalidOperationException("Actual original preview C37");
await Cases(game,fresh,freshWire,"PreviewDungeon",false,preview:true);
var pvExit=await PreviewDispatch(game,fresh,freshWire,42,[]);
if(fresh.Phase!="Town"||!pvExit.Any(f=>f[0]==1&&BitConverter.ToUInt16(f,1)==42&&f[16]==1))throw new InvalidOperationException("Actual original preview C42");
fresh.Area=2;fresh.X=300;fresh.Y=250;fresh.Dir=5;
var entry=await Dispatch(game,fresh,freshWire,16,[3,0,0,0,0]);
if(!entry.Any(f=>f[0]==1&&BitConverter.ToUInt16(f,1)==16&&f[16]==1))throw new InvalidOperationException("Source real C16");
var load=await Dispatch(game,fresh,freshWire,37,[]);
var loadAck=load.Single(f=>f[0]==1&&BitConverter.ToUInt16(f,1)==37&&f.AsSpan(16).SequenceEqual(new byte[]{1}));
if(fresh.Phase!="Dungeon")throw new InvalidOperationException("Source real C37");
await Cases(game,fresh,freshWire,"Dungeon",true);
int faults=0;
foreach(byte[] body in new byte[][]{[0,0x21],[0,0x71],[16,0]}){
    var row=store.FindCharacter(current.Id)!;
    using var broken=new FaultStream();var host=new GameServer(config,store,log,new AuthPending());
    var actor=Session(broken,"Town",true,row);register.Invoke(host,[actor]);
    string before=Physical();bool failed=false;
    try{await Dispatch(host,actor,broken,1468,body);}catch(IOException){failed=true;}
    if(!failed||broken.Attempts!=1||broken.ToArray().Length!=0||!actor.TransportFailed||Physical()!=before)throw new InvalidOperationException("Original candidate send fault");
    faults++;
}
File.WriteAllBytes(args[0],JsonSerializer.SerializeToUtf8Bytes(new{SourceCommit=source,RustCommit=rust,Initial=initial,Now=now,Cases=cases,Positive=positive,Empty=emptyCount,Nonempty=nonempty,Faults=faults,DungeonLoadAck=loadAck,Owner=owner,Other=unrelated.Id,Members=members.Select(r=>new{r.Id,r.Job,r.Slot,r.Level,Branch=AdventureRules.Branch(r),Stage=AdventureRules.Stage(r),Weapon=CharStore.GetEquipment(r).FirstOrDefault(e=>e.EquipSlot==11).ItemId}).ToArray()}));
Console.WriteLine($"CSHARP_ADVENTURE_CANDIDATES_PASS cases={cases.Count} positive={positive} empty={emptyCount} nonempty={nonempty} members={members.Length} sendFaults={faults} dungeon=1 retired=1 writeBlocked=1 previewRejects=16");
sealed class FaultStream:MemoryStream{
    public int Attempts;
    public override ValueTask WriteAsync(ReadOnlyMemory<byte> buffer,CancellationToken token=default){Attempts++;throw new IOException("Adventure candidates source send fault");}
}
