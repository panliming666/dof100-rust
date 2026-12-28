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
var user=Environment.GetEnvironmentVariable("RUST_AUTH_TEST_USER")??throw new InvalidOperationException("Dedicated fixture user required");
var gamePassword=Environment.GetEnvironmentVariable("GAME_FIXTURE_PASSWORD")??throw new InvalidOperationException("Dedicated synthetic game password required");
if(options.Server!="127.0.0.1"||options.Port!=33360||options.UserID!=user||!Regex.IsMatch(user,"^audit_[a-f0-9]{16}$")||!Regex.IsMatch(gamePassword,"^[a-f0-9]{48}$")||string.IsNullOrEmpty(options.Password)||
    !Regex.IsMatch(options.Database,"^dnf100_game_source_[0-9]+$"))throw new InvalidOperationException("Dedicated source DB");
var dir=Path.GetDirectoryName(Path.GetFullPath(args[0]))!;Directory.CreateDirectory(dir);
var config=new AppConfig();
CharStore.InitializeMySql(config);
var log=new FileLog(Path.Combine(dir,"source-log"));
var store=new CharStore(config,log,Path.Combine(dir,"source-world"));
const string owner="guild_rank_actor";
if(store.Counts()!=(0,0)||!store.CreateAccount(owner,gamePassword)||!store.CreateAccount("guild_rank_foreign",gamePassword))throw new InvalidOperationException("Fresh source DB");
var role=store.CreateCharacter(owner,"榜单成员",0,0,0)!;
var outsider=store.CreateCharacter(owner,"无会角色",0,1,0)!;
var foreign=store.CreateCharacter("guild_rank_foreign","跨账号会长",0,0,0)!;
CharRow TutorialDone(CharRow row){
    var state=JsonNode.Parse(row.StateJson)!.AsObject();
    state["tutorial_finished"]=true;state["accepted_quests"]=new JsonArray();state["completed_quests"]=new JsonArray();
    return row with{StateJson=state.ToJsonString()};
}
role=TutorialDone(role);outsider=TutorialDone(outsider);foreign=TutorialDone(foreign);
var allRows=new List<CharRow>{role,outsider,foreign};
long now=DateTimeOffset.UtcNow.ToUnixTimeSeconds();var period=GuildCN.Period(DateTimeOffset.FromUnixTimeSeconds(now));
var core=typeof(GameServer).GetMethod("DispatchCoreAsync",Private)!;
var register=typeof(GameServer).GetMethod("RegisterOnline",Private)!;
using var sql=new MySqlConnection(connection);sql.Open();
string Scalar(string command){using var q=new MySqlCommand(command,sql);return Convert.ToString(q.ExecuteScalar())!;}
string[] Rows(string command){using var q=new MySqlCommand(command,sql);using var r=q.ExecuteReader();var rows=new List<string>();while(r.Read())rows.Add(r.GetString(0));return rows.ToArray();}
object Snapshot()=>new{
    Accounts=Rows("SELECT snapshot_json FROM cn100_accounts ORDER BY ordinal_value").Select(x=>JsonNode.Parse(x)).ToArray(),
    Characters=Rows("SELECT snapshot_json FROM cn100_characters ORDER BY ordinal_value").Select(x=>JsonNode.Parse(x)).ToArray(),
    Revision=long.Parse(Scalar("SELECT revision FROM cn100_world WHERE singleton=1")),
    Globals=JsonNode.Parse(Scalar("SELECT globals_json FROM cn100_world WHERE singleton=1"))
};
string Physical()=>JsonSerializer.Serialize(new{
    Accounts=Rows("SELECT snapshot_json FROM cn100_accounts ORDER BY ordinal_value"),
    Roles=Rows("SELECT snapshot_json FROM cn100_characters ORDER BY ordinal_value"),
    World=Rows("SELECT CONCAT(revision,':',globals_json) FROM cn100_world"),
    Documents=Rows("SELECT CONCAT(document_key,':',revision,':',payload) FROM cn100_documents ORDER BY document_key")
});
void Save(GuildBook book){
    var file=typeof(CharStore).GetField("_file",Private)!.GetValue(store)!;
    var next=file.GetType().GetMethod("StageRoster")!.Invoke(file,null)!;
    next.GetType().GetProperty("Guilds")!.SetValue(next,book);
    next.GetType().GetProperty("Characters")!.SetValue(next,allRows);
    typeof(CharStore).GetMethod("SaveFile",Private)!.Invoke(store,[next]);
}
GuildBook Seed(bool settled){
    var groups=new Dictionary<int,GuildGroup>();var members=new Dictionary<int,GuildMember>();
    for(int i=0;i<25;i++){
        int id=71+i,leader=i==0?role.Id:i==1?foreign.Id:900+i;
        var group=new GuildGroup(id,$"公会排行{i:D2}",leader,1700000000,Tier:(byte)(1+i%5));
        var ext=group.Extension with{RankMonth=settled && (i==0||i==5)?period.Month-1:period.Month,
            LastRank=settled&&i%3==0?[(uint)(i+1),2,3,0,0,0]:new uint[6],
            MonthScores=[12,23,34,0,45,0]};
        group=group with{Extension=ext};groups[id]=group;
        members[leader]=new(Guild:id,Login:period.Day,Week:period.Week,Month:period.Month,Monthly:10+i*17,Points:11+i*7);
        if(i%2==0)members[2000+i]=new(Guild:id,Login:period.Day-10,Week:period.Week-1,Month:period.Month-1,Monthly:700);
    }
    if(settled)members[outsider.Id]=new(Guild:75,Login:period.Day,Week:period.Week,Month:period.Month,Monthly:123); // group 75 has no physical leader
    return new GuildBook(100,groups,members,new());
}
using var wire=new MemoryStream();
GameSession Session(Stream stream,string phase,bool authed,CharRow? selected)=>new(){Authed=authed,Account=authed?owner:null,Selected=selected,Roster=authed?store.ListCharacters(owner):[],Phase=phase,Town=38,Area=1,Stream=stream,Perks=SoloPerks.Legacy,GamePort=10019,IsLoopback=true};
async Task<byte[][]> Dispatch(GameServer host,GameSession session,MemoryStream stream,byte[] body,ushort op=1498){
    stream.SetLength(0);stream.Position=0;
    await(Task)core.Invoke(host,[stream,session,"guild-ranking-detail-source",op,body,null,null])!;
    stream.Position=0;var result=new List<byte[]>();
    while(stream.Position<stream.Length)result.Add(await Wire.ReadServerFrameAsync(stream,CancellationToken.None));
    return result.ToArray();
}
var variants=new List<object>();int total=0, faults=0;
foreach(bool settled in new[]{false,true}){
    Save(Seed(settled));
    var game=new GameServer(config,store,log,new AuthPending());
    var online=(ConcurrentDictionary<int,GameSession>)typeof(GameServer).GetField("_online",Private)!.GetValue(game)!;
    var retired=Session(wire,"Town",true,role);var member=Session(wire,"Town",true,role);
    var noGuild=Session(wire,"Town",true,outsider);
    register.Invoke(game,[retired]);
    if(!online.TryRemove(role.Id,out var removed)||removed!=retired)throw new InvalidOperationException("Retired fixture");
    register.Invoke(game,[member]);register.Invoke(game,[noGuild]);
    if(!ReferenceEquals(online[role.Id],member)||!ReferenceEquals(online[outsider.Id],noGuild))throw new InvalidOperationException("Registered current fixture");
    var initial=Snapshot();
    var cases=new List<object>();
    List<byte[]> requests=[[],[0],[255],[0,0],[0,1],[1,0],[255,255],[1,2],[0,0,0],[1,2,3,4]];
    byte[]? dungeonLoadAck=null;
    foreach(var (phase,session) in new[]{("PreAuth",Session(wire,"Connect",false,null)),("Roster",Session(wire,"CharacterList",true,null)),("Member",member),("NonMember",noGuild),("Dungeon",member),("Retired",retired)}){
        if(phase=="Dungeon"){
            session.Area=2;session.X=300;session.Y=250;session.Dir=5;
            var entered=await Dispatch(game,session,wire,[3,0,0,0,0],16);
            if(!entered.Any(f=>f[0]==1&&BitConverter.ToUInt16(f,1)==16&&f[16]==1))throw new InvalidOperationException("Source true C16");
            var loaded=await Dispatch(game,session,wire,[],37);
            dungeonLoadAck=loaded.Single(f=>f[0]==1&&BitConverter.ToUInt16(f,1)==37&&f.AsSpan(16).SequenceEqual(new byte[]{1}));
            if(session.Phase!="Dungeon")throw new InvalidOperationException("Source true C37");
        }else if(phase=="Member")session.Phase="Town";
        foreach(byte[] body in requests){
            string before=Physical();
            byte[][] frames=await Dispatch(game,session,wire,body);
            if(frames.Length!=1||BitConverter.ToUInt16(frames[0],1)!=1498||Physical()!=before)throw new InvalidDataException("Actual source rank detail boundary "+phase);
            var reply=frames[0].AsSpan(16);bool legal=body.Length==2&&phase=="Member";
            if(legal){
                var view=store.GuildFor(role,DateTimeOffset.UtcNow)??throw new InvalidDataException("Actual member view");
                uint currentRank=(uint)(Array.FindIndex(store.GuildRankingRows(),r=>r.G.Id==view.Group.Id)+1);
                uint previousRank=(uint)(Array.FindIndex(store.GuildRankingRows(true),r=>r.G.Id==view.Group.Id)+1);
                if(reply.Length!=117||reply[0]!=1||BitConverter.ToUInt32(reply[1..])!=71||
                    BitConverter.ToUInt32(reply[5..])!=currentRank||BitConverter.ToUInt32(reply[13..])!=previousRank||
                    BitConverter.ToSingle(reply[9..])!=(float)view.Group.Extension.MonthScores.Sum(v=>(double)v)||
                    BitConverter.ToSingle(reply[17..])!=(float)view.Group.Extension.LastRank.Sum(v=>(double)v)||
                    BitConverter.ToUInt32(reply[21..])!=view.Group.Extension.PreviousRank||
                    !settled&&(previousRank!=0||BitConverter.ToSingle(reply[17..])!=0)||
                    settled&&(previousRank==0||BitConverter.ToSingle(reply[17..])!=114))throw new InvalidDataException("Source rank detail projection");
            }else if(!reply.SequenceEqual(phase=="Retired"?new byte[]{0,20,0}:new byte[]{0,34,0}))throw new InvalidDataException("Actual detail pre-dispatch rejection "+phase);
            cases.Add(new{Phase=phase,Body=body,Frames=frames});total++;
        }
    }
    foreach(var (actor,body) in new (CharRow,byte[])[]{(role,[0,0]),(role,[255]),(outsider,[0,0])}){
        using var broken=new FaultStream();var faultGame=new GameServer(config,store,log,new AuthPending());
        var faultSession=Session(broken,"Town",true,actor);register.Invoke(faultGame,[faultSession]);
        string before=Physical();bool failed=false;
        try{await Dispatch(faultGame,faultSession,broken,body);}catch(IOException){failed=true;}
        if(!failed||broken.Attempts!=1||broken.ToArray().Length!=0||!faultSession.TransportFailed||Physical()!=before)throw new InvalidDataException("Source rank detail send fault");
        faults++;
    }
    variants.Add(new{Settled=settled,Initial=initial,Cases=cases,DungeonLoadAck=dungeonLoadAck});
}
File.WriteAllBytes(args[0],JsonSerializer.SerializeToUtf8Bytes(new{SourceCommit=source,RustCommit=rust,Now=now,Variants=variants,Faults=faults}));
Console.WriteLine($"CSHARP_GUILD_RANKING_DETAIL_PASS variants={variants.Count} cases={total} sendFaults={faults}");
sealed class FaultStream:MemoryStream{
    public int Attempts;
    public override ValueTask WriteAsync(ReadOnlyMemory<byte> buffer,CancellationToken token=default){Attempts++;throw new IOException("Guild ranking source send fault");}
}
