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
const string owner="event_skill_owner";
if(store.Counts()!=(0,0)||!store.CreateAccount(owner,"economy-test-only"))throw new InvalidOperationException("Fresh source DB");
var role=store.CreateCharacter(owner,"技能主角色",0,0,0)!;
var sibling=store.CreateCharacter(owner,"技能旁角色",6,1,0)!;
var core=typeof(GameServer).GetMethod("DispatchCoreAsync",Private)!;
var register=typeof(GameServer).GetMethod("RegisterOnline",Private)!;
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
void V(List<byte> b,uint v){while(v>=128){b.Add((byte)((v&127)|128));v>>=7;}b.Add((byte)v);}
void F(List<byte> b,uint field,uint value){V(b,field<<3);V(b,value);}
byte[] Body(byte[] proto,byte last=0)=>[..BitConverter.GetBytes(proto.Length),..proto,last];
byte[] Request(uint container,params (uint Reason,uint Slot,uint Item,uint Count)[] rows){
    var proto=new List<byte>();F(proto,2,container);
    foreach(var row in rows){var data=new List<byte>();F(data,1,row.Reason);F(data,2,row.Slot);F(data,3,row.Item);F(data,4,row.Count);V(proto,26);V(proto,(uint)data.Count);proto.AddRange(data);}
    F(proto,4,0);return Body(proto.ToArray());
}
byte[] One(uint slot,uint item,uint count=1,uint reason=0)=>Request(0,(reason,slot,item,count));
GameSession Session(Stream stream,CharRow? selected,string phase="Dungeon")=>new(){Authed=true,Account=owner,Selected=selected,Roster=store.ListCharacters(owner),AcceptedQuests=selected==null?[]:CharStore.GetAcceptedQuests(selected).ToList(),Phase=phase,Town=38,Area=1,Stream=stream,Perks=SoloPerks.Legacy,GamePort=10019,IsLoopback=true,DungeonId=phase=="Dungeon"?3u:0,MapId=phase=="Dungeon"?58548u:0};
async Task<byte[][]> Dispatch(GameServer host,GameSession session,MemoryStream stream,ushort op,byte[] body){
    stream.SetLength(0);stream.Position=0;
    await(Task)core.Invoke(host,[stream,session,"event-skill-source",op,body,null,null])!;
    using var capture=new MemoryStream(stream.ToArray(),writable:false);
    var frames=new List<byte[]>();while(capture.Position<capture.Length)frames.Add(await Wire.ReadServerFrameAsync(capture,CancellationToken.None));return frames.ToArray();
}
async Task<byte[][]> Prefix(MemoryStream stream){using var capture=new MemoryStream(stream.ToArray(),writable:false);var frames=new List<byte[]>();while(capture.Position<capture.Length)frames.Add(await Wire.ReadServerFrameAsync(capture,CancellationToken.None));return frames.ToArray();}
var commit=typeof(CharStore).GetMethod("CommitCharacterState",Private,null,[typeof(CharRow),typeof(string),typeof(int)],null)!;
var originals=new Dictionary<int,JsonObject>{{role.Id,JsonNode.Parse(role.StateJson)!.AsObject()},{sibling.Id,JsonNode.Parse(sibling.StateJson)!.AsObject()}};
var skills=(int[][])typeof(EventSkillUseCN).GetField("CubeSkills",BindingFlags.Static|BindingFlags.NonPublic)!.GetValue(null)!;
var costs=(byte[][])typeof(EventSkillUseCN).GetField("CubeCosts",BindingFlags.Static|BindingFlags.NonPublic)!.GetValue(null)!;
var sourceCosts=new List<object>();
for(int j=0;j<skills.Length;j++){
    if(skills[j].Length!=costs[j].Length)throw new InvalidOperationException("Source cube catalog shape");
    for(int i=0;i<skills[j].Length;i++){
        int skill=skills[j][i],cost=costs[j][i];
        if(!EventSkillUseCN.ConsumesCube(j,skill))throw new InvalidOperationException("Source source cube membership");
        var allowed=Enumerable.Range(0,17).Where(n=>EventSkillUseCN.PaidCost(j,skill,n)).ToArray();
        if(!allowed.Contains(cost))throw new InvalidOperationException("Source actual paid cost");
        sourceCosts.Add(new{Job=j,Skill=skill,Cost=cost,Allowed=allowed});
    }
}
if(sourceCosts.Count!=777)throw new InvalidOperationException("Original source cost count");
CharRow Seed(CharRow actor,int level,byte grow,int learned,int rank=1,int pool=30,int initial=0,bool accepted=true,bool completed=false){
    var state=originals[actor.Id].DeepClone().AsObject();
    state["tutorial_finished"]=true;state["level"]=level;state["exp"]=CharStore.TotalExpForLevel(level);state["grow_type"]=grow;
    state["skills"]=new JsonArray(new JsonArray(learned,rank,1));state["gold"]=500;
    state["accepted_quests"]=accepted?new JsonArray(6532,6597):new JsonArray();
    state["completed_quests"]=completed?new JsonArray(6532):new JsonArray();
    state["title_actions"]=new JsonObject{["6532"]=initial,["6597"]=0};
    state["inventory"]=new JsonArray(new JsonArray(65,490703887,3),new JsonArray(177,1065,15),new JsonArray(367,3037,pool));
    return (CharRow?)commit.Invoke(store,[store.FindCharacter(actor.Id)!,state.ToJsonString(),level])??throw new InvalidOperationException("Source skill seed");
}
byte[] Skill(int skill,byte variant=0){var body=new byte[11];BitConverter.GetBytes((ushort)skill).CopyTo(body,1);body[10]=variant;return body;}
int Title(int actor,int title)=>JsonNode.Parse(store.FindCharacter(actor)!.StateJson)!["title_actions"]![title.ToString()]!.GetValue<int>();
object? Receipt(GameSession actor)=>actor.PaidSkillCubes is {} r?new{r.Character,r.Dungeon,r.Room,r.At,r.Count}:null;
object? Previous(GameSession actor)=>actor.PreviousEventSkill is {} p?new{p.Character,p.Dungeon,p.Tick,p.Body}:null;
void Closed(GameServer host){
    if((bool)typeof(GameServer).GetMethod("BattlePassOpen",Private)!.Invoke(host,[])!||(bool)typeof(GameServer).GetMethod("BladeSongOpen",Private)!.Invoke(host,[])!)throw new InvalidOperationException("Default source activities must remain closed");
}
var cases=new List<object>();int stepsTotal=0,titleWrites=0,paidWrites=0,sendFaults=0;
async Task Run(string name,CharRow member,int learned,int rank,int level,byte grow,int pool,int initial,bool accepted,bool completed,int expectedPaid,int expectedAwake,Func<Func<ushort,byte[],int,bool,Task>,GameSession,Task> commands){
    var seed=Seed(member,level,grow,learned,rank,pool,initial,accepted,completed);
    var host=new GameServer(config,store,log,new AuthPending());Closed(host);using var wire=new MemoryStream();
    var actor=Session(wire,seed);register.Invoke(host,[actor]);var initialState=Snapshot();var steps=new List<object>();
    async Task Step(ushort op,byte[] body,int sendFault=-1,bool saveFault=false){
        var before=Snapshot();string rawBefore=Physical();long revision=Revision();long tick=Environment.TickCount64;
        object? receiptBefore=Receipt(actor);object? prevBefore=Previous(actor);
        byte[][] frames;bool failed=false;
        using var broken=new FaultStream(sendFault);
        if(saveFault)Sql("CREATE TRIGGER event_skill_fault BEFORE UPDATE ON cn100_world FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='isolated event skill save fault'");
        try{
            try{frames=await Dispatch(host,actor,sendFault>=0?broken:wire,op,body);}catch(IOException){failed=true;frames=await Prefix(broken);}
        }finally{if(saveFault)Sql("DROP TRIGGER event_skill_fault");}
        bool saved=Revision()==revision+1;
        if(Revision()!=revision+(saved?1:0)||!saved&&Physical()!=rawBefore)throw new InvalidOperationException("Unrelated commit/raw mutation "+name);
        if(failed!=(sendFault>=0)||failed&&(!actor.TransportFailed||broken.Attempts!=sendFault+1||frames.Length!=sendFault))throw new InvalidOperationException("Source send fault "+name);
        if(saved){if(op==18)paidWrites++;else titleWrites++;}if(failed)sendFaults++;
        if(op==38&&actor.PaidSkillCubes!=null)throw new InvalidOperationException("Source receipt not consumed "+name);
        steps.Add(new{Opcode=op,Body=body,Context=new{actor.Phase,actor.DungeonId,actor.MapId,actor.PlayerDead,actor.SettlementStarted,Tick=tick,Now=DateTimeOffset.UtcNow.ToUnixTimeSeconds(),Accepted=actor.AcceptedQuests.ToArray()},Before=before,After=Snapshot(),ReceiptBefore=receiptBefore,ReceiptAfter=Receipt(actor),PreviousBefore=prevBefore,PreviousAfter=Previous(actor),Frames=frames,SaveFault=saveFault,SendFault=sendFault,Saved=saved});
        stepsTotal++;
    }
    await commands(Step,actor);
    if(Title(member.Id,6532)!=expectedPaid||Title(member.Id,6597)!=expectedAwake)throw new InvalidOperationException($"Actual source title totals {name}: paid={Title(member.Id,6532)} awake={Title(member.Id,6597)}");
    cases.Add(new{Name=name,Initial=initialState,Actor=member.Id,Steps=steps});
}
Task Pay(Func<ushort,byte[],int,bool,Task> s,int count=5)=>s(18,One(367,3037,(uint)count,2),-1,false);
Task Cast(Func<ushort,byte[],int,bool,Task> s,int skill=85,byte variant=0)=>s(38,Skill(skill,variant),-1,false);
Task Standard(string name,int expect,Func<Func<ushort,byte[],int,bool,Task>,GameSession,Task> f,int learned=85,int rank=1,int level=70,int pool=30,int initial=0,bool accepted=true,bool completed=false)=>Run(name,role,learned,rank,level,0,pool,initial,accepted,completed,expect,0,f);
await Standard("exact-paid",5,async(s,a)=>{await Pay(s);await Cast(s);await Cast(s);});
await Standard("wrong-cost",0,async(s,a)=>{await Pay(s,4);await Cast(s);});
await Standard("wrong-skill",0,async(s,a)=>{await Pay(s);await Cast(s,9);await Cast(s);});
await Standard("unlearned",0,async(s,a)=>{await Pay(s);await Cast(s);},rank:0);
await Standard("malformed-consumes",0,async(s,a)=>{await Pay(s);await s(38,[1],-1,false);await Cast(s);});
await Standard("bad-c18-clears",0,async(s,a)=>{await Pay(s);await s(18,[],-1,false);await Cast(s);});
await Standard("unknown-skill-consumes",0,async(s,a)=>{await Pay(s);await Cast(s,65535);await Cast(s);});
await Standard("dedup-identical",5,async(s,a)=>{await Pay(s);await Cast(s);await Pay(s);await Cast(s);});
await Standard("dedup-different-body",10,async(s,a)=>{await Pay(s);await Cast(s);await Pay(s);await Cast(s,85,1);});
await Standard("different-map",0,async(s,a)=>{await Pay(s);a.MapId++;await Cast(s);});
await Standard("different-dungeon",0,async(s,a)=>{await Pay(s);a.DungeonId++;await Cast(s);});
await Standard("expired",0,async(s,a)=>{await Pay(s);await Task.Delay(5100);await Cast(s);});
await Standard("dead",0,async(s,a)=>{await Pay(s);a.PlayerDead=true;await Cast(s);});
await Standard("settled",0,async(s,a)=>{await Pay(s);a.SettlementStarted=true;await Cast(s);});
await Standard("wrong-phase",0,async(s,a)=>{await Pay(s);a.Phase="Town";await Cast(s);});
await Standard("no-receipt",0,async(s,a)=>{await Cast(s);});
await Standard("cap",10000,async(s,a)=>{await Pay(s);await Cast(s);},initial:9999);
await Standard("completed",0,async(s,a)=>{await Pay(s);await Cast(s);},completed:true);
await Standard("min-level",0,async(s,a)=>{await Pay(s);await Cast(s);},level:9);
await Standard("no-accepted-title",5,async(s,a)=>{await Pay(s);await Cast(s);},accepted:false);
await Standard("failed-payment",0,async(s,a)=>{await Pay(s);await Cast(s);},pool:3);
await Standard("save-fault",0,async(s,a)=>{await Pay(s);await s(38,Skill(85),-1,true);await Cast(s);});
await Standard("send-fault",5,async(s,a)=>{await Pay(s);await s(38,Skill(85),0,false);});
await Run("alternate-job6",sibling,278,1,70,0,30,0,true,false,2,0,async(s,a)=>{await Pay(s,2);await Cast(s,278);});
await Run("paid-second-awakening",role,245,1,90,0x21,30,0,true,false,10,1,async(s,a)=>{await Pay(s,10);await Cast(s,245);});
await Run("first-awakening-title",role,86,1,70,0x11,30,0,true,false,0,1,async(s,a)=>{await Cast(s,86);});
await Standard("stale-hidden-positive-pool",0,async(s,a)=>{
    await Pay(s);
    foreach(long delta in new long[]{-1,1}){
        var other=store.FindCharacter(sibling.Id)!;var state=JsonNode.Parse(other.StateJson)!.AsObject();
        var fixedRow=state["inventory"]!.AsArray().Single(x=>x![1]!.GetValue<int>()==3037)!;
        fixedRow[2]=fixedRow[2]!.GetValue<long>()+delta;
        if(commit.Invoke(store,[other,state.ToJsonString(),other.Level])==null)throw new InvalidOperationException("Source hidden pool drift");
    }
    await Cast(s);
});
// Real original C4/C7 warms the source's independent sampled Arad daily fields.
var tcpSeed=Seed(role,70,0,85);
var warmGame=new GameServer(config,store,log,new AuthPending());using(var warmWire=new MemoryStream()){
    var warm=Session(warmWire,null,"CharacterList");await Dispatch(warmGame,warm,warmWire,4,[0,0]);
    if(warm.Selected?.Id!=role.Id)throw new InvalidOperationException("Source warm C4");
    await Dispatch(warmGame,warm,warmWire,7,[]);
}
var tcpInitial=Snapshot();long tcpNow=DateTimeOffset.UtcNow.ToUnixTimeSeconds();
var game=new GameServer(config,store,log,new AuthPending());Closed(game);
var online=(ConcurrentDictionary<int,GameSession>)typeof(GameServer).GetField("_online",Private)!.GetValue(game)!;
using var oldWire=new MemoryStream();using var newWire=new MemoryStream();var old=Session(oldWire,null,"CharacterList");var active=Session(newWire,null,"CharacterList");
async Task Select(GameSession actor,MemoryStream stream){var response=await Dispatch(game,actor,stream,4,[0,0]);if(actor.Selected?.Id!=role.Id||!response.Any(f=>f[0]==1&&BitConverter.ToUInt16(f,1)==4&&f[16]==1))throw new InvalidOperationException("Actual source C4");}
await Select(old,oldWire);
foreach(var (op,body) in new (ushort,byte[])[]{(1715,[]),(36,[38,0,0,0,1,194,1,234,0,5]),(35,[194,1,74,1,2,0,0]),(36,[38,0,0,0,2,44,1,250,0,5]),(16,[3,0,0,0,0]),(37,[])})await Dispatch(game,old,oldWire,op,body);
if(old.Phase!="Dungeon"||old.DungeonId!=3)throw new InvalidOperationException("Actual source dungeon");
var tcp=new List<object>();
async Task Tcp(string peer,GameSession actor,MemoryStream stream,ushort op,byte[] body){
    var before=Snapshot();var frames=await Dispatch(game,actor,stream,op,body);
    tcp.Add(new{Peer=peer,Opcode=op,Body=body,Before=before,After=Snapshot(),Frames=frames,ReceiptAfter=Receipt(actor)});
}
await Tcp("Old",old,oldWire,18,One(367,3037,5,2));
await Tcp("Old",old,oldWire,38,Skill(85));
await Tcp("Old",old,oldWire,38,Skill(85));
await Tcp("Old",old,oldWire,18,One(367,3037,5,2));
await Tcp("Old",old,oldWire,38,Skill(85,1));
await Tcp("Old",old,oldWire,18,One(367,3037,5,2));
if(!online.TryRemove(role.Id,out var removed)||removed!=old||old.Selected?.Id!=role.Id)throw new InvalidOperationException("Source actual retired");
await Select(active,newWire);
await Tcp("Retired",old,oldWire,38,Skill(85,2));
await Dispatch(game,old,oldWire,7,[]);
await Tcp("AfterC7",old,oldWire,38,Skill(85,2));
await Tcp("New",active,newWire,38,Skill(85,2));
if(Title(role.Id,6532)!=10)throw new InvalidOperationException("Source TCP title total");
File.WriteAllBytes(args[0],JsonSerializer.SerializeToUtf8Bytes(new{SourceCommit=source,RustCommit=rust,Costs=sourceCosts,Cases=cases,Steps=stepsTotal,TitleWrites=titleWrites,PaidWrites=paidWrites,SendFaults=sendFaults,TcpInitial=tcpInitial,TcpNow=tcpNow,Tcp=tcp}));
Console.WriteLine($"CSHARP_EVENT_SKILL_PASS costs={sourceCosts.Count} cases={cases.Count} steps={stepsTotal} paidWrites={paidWrites} titleWrites={titleWrites} sendFaults={sendFaults} tcp={tcp.Count}");
sealed class FaultStream(int failAfter):MemoryStream{
    public int Attempts;
    public override ValueTask WriteAsync(ReadOnlyMemory<byte> buffer,CancellationToken token=default){if(Attempts++==failAfter)throw new IOException("Event skill source send fault");return base.WriteAsync(buffer,token);}
}
