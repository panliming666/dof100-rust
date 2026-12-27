using System.Buffers.Binary;
using System.Net;
using System.Net.Sockets;
using System.Text;
using System.Text.Json;
using System.Text.Json.Nodes;
using System.Text.RegularExpressions;
using System.Reflection;
using FreshRoot;
using MySqlConnector;
const string Pin="68d38fbd5e2a26e6cbef6a500325a27299ddac1f";
string rust=Environment.GetEnvironmentVariable("RUST_COMMIT")??"";
if(args.Length!=1||Environment.GetEnvironmentVariable("SOURCE_COMMIT")!=Pin||!Regex.IsMatch(rust,"^[0-9a-f]{40}$"))throw new InvalidDataException("Source and native commit pins required");
string connection=Environment.GetEnvironmentVariable("CN100_MYSQL_CONNECTION")??throw new InvalidDataException("Dedicated database required");
var options=new MySqlConnectionStringBuilder(connection);
if(options.Server!="127.0.0.1"||options.Port!=33360||options.UserID!="cn100_audit"||string.IsNullOrEmpty(options.Password)||!Regex.IsMatch(options.Database,"^dnf100_town_resume_fixed_source_[0-9]+$"))throw new InvalidDataException("Dedicated loopback fixture required");
string output=Path.GetFullPath(args[0]),dir=Path.GetDirectoryName(output)!;
Directory.CreateDirectory(dir);

var cfg=new AppConfig();CharStore.InitializeMySql(cfg);
var log=new FileLog(Path.Combine(dir,"town-resume-fixed-source-log"));
string root=Path.Combine(dir,"town-resume-fixed-source-world"),stateDir=Path.Combine(root,"state");Directory.CreateDirectory(stateDir);
var defaults=new ActivityControl(stateDir).Read();
var settings=defaults with {Revision=7,MasterEnabled=false,Events=defaults.Events.Select(e=>e with {Enabled=false}).ToArray()};
File.WriteAllText(Path.Combine(stateDir,"activities.json"),JsonSerializer.Serialize(settings));
var store=new CharStore(cfg,log,root);
const BindingFlags Hidden=BindingFlags.NonPublic|BindingFlags.Instance;
var commit=typeof(CharStore).GetMethod("CommitCharacterState",Hidden,null,[typeof(CharRow),typeof(string),typeof(int)],null)!;
int day=(int)typeof(GameServer).GetMethod("FestivalDay",BindingFlags.Static|BindingFlags.NonPublic)!.Invoke(null,[DateTimeOffset.UtcNow])!;int week=(day-3)/7;



var roles=new Dictionary<string,List<CharRow>>();
foreach(string owner in new[]{"current","changed","aba","fault","reset","own","ownzero","ownfault","ownstale","ownaba","offline","offfault","offaba","doorwatch","door","helddelay","held","doorfault","dooraba"})
{
    if(!store.CreateAccount(owner,"tcp-test-only"))throw new InvalidDataException("Source account");
    var list=roles[owner]=new List<CharRow>();
    for(int slot=0;slot<2;slot++)
    {
        var row=store.CreateCharacter(owner,$"黑市{roles.Count:D2}{slot:D2}",0,slot,0)??throw new InvalidDataException("Source character");
        var state=JsonNode.Parse(row.StateJson)!.AsObject();state["tutorial_finished"]=true;state["accepted_quests"]=new JsonArray();state["completed_quests"]=new JsonArray(5936);state["gold"]=500000;state["cera"]=0;state["inventory"]=new JsonArray(new JsonArray(65,490012794,5),new JsonArray(66,490012797,2),new JsonArray(121,10309367,1000),new JsonArray(122,10309367,24));state["level"]=94;state["exp"]=CharStore.TotalExpForLevel(94);
        state["last_public_town"]=JsonSerializer.SerializeToNode(new TownResume(54,0,1050,494,5));
        list.Add((CharRow?)commit.Invoke(store,[store.FindCharacter(row.Id),state.ToJsonString(),94])??throw new InvalidDataException("Source role seed"));
    }
    var grants=owner=="ownzero"?new[]{(3037,1000),(3037,1000),(3037,2000)}:new[]{(3033,10),(3033,10),(3037,owner.StartsWith("own")?5000:30)};
    foreach(var (item,count) in grants)
        if(store.AddInventoryItem(owner,list[1].Id,item,count).Row==null)throw new InvalidDataException("Source actual fixed-material grant");
    for(int i=0;i<2;i++){list[i]=store.FindCharacter(list[i].Id)!;if(list[i].FixedMaterialRevision!=3)throw new InvalidDataException("Source original hidden revision3");}
}
foreach(string owner in new[]{"entry","entryfault"}){
    if(!store.CreateAccount(owner,"tcp-test-only"))throw new InvalidDataException("Source entry account");
    var row=store.CreateCharacter(owner,$"入场{roles.Count:D2}",0,0,0)??throw new InvalidDataException("Source entry role");
    var state=JsonNode.Parse(row.StateJson)!.AsObject();state["tutorial_finished"]=true;state["accepted_quests"]=new JsonArray();state["completed_quests"]=new JsonArray(3156);state["inventory"]=new JsonArray();state["gold"]=100000;state["level"]=20;state["exp"]=CharStore.TotalExpForLevel(20);
    state["last_public_town"]=JsonSerializer.SerializeToNode(new TownResume(39,0,600,220,5));
    roles[owner]=new(){(CharRow?)commit.Invoke(store,[store.FindCharacter(row.Id),state.ToJsonString(),20])??throw new InvalidDataException("Entry role seed")};
}
Physical Capture()
{
    using var sql=new MySqlConnection(connection);sql.Open();
    string[] Rows(string query){using var cmd=new MySqlCommand(query,sql);using var reader=cmd.ExecuteReader();var values=new List<string>();while(reader.Read())values.Add(reader.GetString(0));return values.ToArray();}
    var accounts=Rows("SELECT snapshot_json FROM cn100_accounts ORDER BY ordinal_value,account_id");
    var characters=Rows("SELECT snapshot_json FROM cn100_characters ORDER BY ordinal_value,character_id");
    var documents=new List<PhysicalDocument>();
    using(var cmd=new MySqlCommand("SELECT document_key,revision,payload FROM cn100_documents ORDER BY document_key",sql))
    using(var reader=cmd.ExecuteReader())while(reader.Read())documents.Add(new(reader.GetString(0),reader.GetInt64(1),reader.GetString(2)));
    using var world=new MySqlCommand("SELECT revision,globals_json FROM cn100_world WHERE singleton=1",sql);using var w=world.ExecuteReader();
    if(!w.Read())throw new InvalidDataException("Source world fixture unavailable");
    return new(w.GetInt64(0),w.GetString(1),accounts,characters,documents.ToArray());
}

// Existing archived cargo capacity 16 is the original supported material
// expansion entry (the source's 8→16 has a different purchase mechanism).
// Set only that fixture archive field and open the original store again.
{
    var physical=Capture();var g=JsonNode.Parse(physical.Globals)!.AsObject();
    foreach(string owner in roles.Keys.Where(x=>x.StartsWith("own")))g["AccountCargoCapacity"]![owner]=16;
    using var conn=new MySqlConnection(connection);conn.Open();using var cmd=new MySqlCommand("UPDATE cn100_world SET revision=@rev,globals_json=@g WHERE singleton=1 AND revision=@old",conn);
    cmd.Parameters.AddWithValue("rev",physical.Revision+1);cmd.Parameters.AddWithValue("old",physical.Revision);cmd.Parameters.AddWithValue("g",g.ToJsonString());if(cmd.ExecuteNonQuery()!=1)throw new InvalidDataException("Cargo capacity fixture seed");
}
store=new CharStore(cfg,log,root);
foreach(string owner in roles.Keys.Where(x=>x.StartsWith("own"))){if(store.AccountCargoCapacity(owner)!=16)throw new InvalidDataException("Source cargo capacity fixture");}
var initial=Capture();
var pending=new AuthPending();var auth=new AuthHttpHost(store,log,pending);
using var stop=new CancellationTokenSource();var authLoop=auth.RunAsync(stop.Token);
var listener=new TcpListener(IPAddress.Loopback,0);listener.Start();
var game=new GameServer(cfg,store,log,pending);var gameLoop=game.RunAsync(listener,stop.Token);
var sessions=new List<object>();var cases=new List<object>();var mutations=new List<object>();var cargoCases=new List<object>();object? reset=null;var offlineCases=new List<object>();var entryCases=new List<object>();object? offlineMutation=null;object? doorMutation=null;var doorCases=new List<object>();
static ushort Opcode(byte[] f)=>BinaryPrimitives.ReadUInt16LittleEndian(f.AsSpan(1));
void Sql(string statement){using var conn=new MySqlConnection(connection);conn.Open();using var cmd=new MySqlCommand(statement,conn);cmd.ExecuteNonQuery();}
async Task<NativeClient> Open(string account,string label)
{
    byte[] loginBody=JsonSerializer.SerializeToUtf8Bytes(new{account,password="tcp-test-only",mac="aabbccddee10"});
    byte[] loginReply;
    using(var http=new TcpClient())
    {
        await http.ConnectAsync(IPAddress.Loopback,AuthHttpHost.Port);
        using var stream=http.GetStream();using var timeout=new CancellationTokenSource(TimeSpan.FromSeconds(20));
        byte[] head=Encoding.ASCII.GetBytes($"POST /auth/login HTTP/1.1\r\nHost: localhost\r\nContent-Length: {loginBody.Length}\r\nConnection: close\r\n\r\n");
        await stream.WriteAsync(head,timeout.Token);await stream.WriteAsync(loginBody,timeout.Token);
        using var memory=new MemoryStream();await stream.CopyToAsync(memory,timeout.Token);loginReply=memory.ToArray();
        if(!Encoding.UTF8.GetString(loginReply).StartsWith("HTTP/1.1 200 "))throw new InvalidDataException("Original HTTP login rejected");
    }
    var c=new NativeClient();await c.Client.ConnectAsync((IPEndPoint)listener.LocalEndpoint);
    using var welcomeTimeout=new CancellationTokenSource(TimeSpan.FromSeconds(20));
    var welcome=await c.Read(welcomeTimeout.Token);
    if(welcome[0]!=1||Opcode(welcome)!=1)throw new InvalidDataException("Source welcome missing");
    await c.Send(585,new byte[8].Concat(Encoding.ASCII.GetBytes("aabbccddee10")).ToArray(),welcomeTimeout.Token);
    var mid=new List<byte>();Wire.PutU32(mid,(uint)account.Length);mid.AddRange(Encoding.ASCII.GetBytes(account));mid.Add(0);Wire.PutU32(mid,0);mid.Add(0);Wire.PutU32(mid,0);Wire.PutU32(mid,512);mid.AddRange(new byte[512+12+2]);
    var login=await c.Exchange(1,mid.ToArray());if(!login.Any(f=>f[0]==1&&Opcode(f)==1&&f[16]==1))throw new InvalidDataException("Source TCP login rejected");
    var roster=await c.Exchange(8,[]);if(!roster.Any(f=>Opcode(f)==2))throw new InvalidDataException("Source roster missing");
    sessions.Add(new{Account=account,Label=label,LoginBody=loginBody,LoginReply=loginReply,RosterFrames=roster.Where(f=>Opcode(f)==108).ToArray()});
    return c;
}




var online=(System.Collections.Concurrent.ConcurrentDictionary<int,GameSession>)typeof(GameServer).GetField("_online",Hidden)!.GetValue(game)!;
var gate=(SemaphoreSlim)typeof(GameServer).GetField("_testCommandGate",Hidden)!.GetValue(game)!;
var req=Convert.FromBase64String("JgAAAABuAsQABQAAAAAAAAAAAAA="); // exact original Ron red C36 request
byte[][] Scene(byte[][] f)=>f.Where(x=>Opcode(x) is 23 or 24).ToArray();
object Runtime(GameSession s)=>new{s.Phase,s.Town,s.Area,s.X,s.Y,Dir=(int)s.Dir,s.InLoginRoom};
JsonNode State(Physical p,int id)=>JsonNode.Parse(p.Characters.Select(x=>JsonNode.Parse(x)!).Single(r=>r["Id"]!.GetValue<int>()==id)["StateJson"]!.GetValue<string>())!;
JsonNode Pool(Physical p,string owner)=>JsonNode.Parse(p.Globals)!["AccountFixedMaterials"]![owner]!;
async Task Select(NativeClient c,string owner){
    var frames=await c.Exchange(4,[0,0]);if(!frames.Any(x=>x[0]==1&&Opcode(x)==4&&x[16]==1))throw new InvalidDataException("Source C4 "+owner);
    var sess=online[roles[owner][0].Id];if(sess.Selected is null||sess.Phase!="Town"||!sess.InLoginRoom)throw new InvalidDataException("Source physical selected "+owner);
    if(!frames.Any(x=>Opcode(x)==13&&x[16]==0))throw new InvalidDataException("Source no bag projection "+owner);
}
async Task Mutate(NativeClient c,string owner,bool aba,bool offline=false,bool door=false){
    int id=roles[owner][0].Id,sibling=roles[owner][1].Id;
    var before=Capture();var s=online[id];var cached=s.Selected!;
    await gate.WaitAsync();
    try{
        if(store.AddInventoryItem(owner,sibling,3033,1).Row==null)throw new InvalidDataException("Source actual sibling fixed credit");
        if(aba&&!store.RemoveInventoryItem(owner,sibling,3033,1).Ok)throw new InvalidDataException("Source actual sibling fixed debit");
    }finally{gate.Release();}
    var after=Capture();var current=store.FindCharacter(id)!;
    if(current.FixedMaterialRevision!=cached.FixedMaterialRevision+(aba?2:1)||(cached.StateJson==current.StateJson)!=aba)
        throw new InvalidDataException("Source exact hidden revision/raw witness "+owner);
    var roster=await c.Exchange(8,[]);if(!roster.Any(f=>Opcode(f)==2)||s.Selected!.FixedMaterialRevision!=cached.FixedMaterialRevision||s.Roster.Single(r=>r.Id==id).FixedMaterialRevision!=current.FixedMaterialRevision)
        throw new InvalidDataException("Source C8 promoted Selected authority "+owner);
    var witness=new{Account=owner,Aba=aba,Before=before,After=after,SelectedRevision=cached.FixedMaterialRevision,CurrentRevision=current.FixedMaterialRevision,RawEqual=cached.StateJson==current.StateJson,RosterFrames=roster.Where(f=>Opcode(f)==2).ToArray()};if(offline)offlineMutation=witness;else if(door)doorMutation=witness;else mutations.Add(witness);
}
void Trigger(int id,bool delay){
    string F(string side)=>$"JSON_EXTRACT(JSON_UNQUOTE(JSON_EXTRACT({side}.snapshot_json,'$.StateJson')),'$.last_public_town')";
    Sql($"CREATE TRIGGER fixed_resume_fault BEFORE UPDATE ON cn100_characters FOR EACH ROW BEGIN IF NEW.character_id={id} AND NOT ({F("NEW")}<=>{F("OLD")}) THEN "+(delay?"DO SLEEP(2);":"SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='actual town resume save failure';")+" END IF; END");
}
async Task WaitBlocked(){using var conn=new MySqlConnection(connection);conn.Open();for(int i=0;i<150;i++){using var cmd=new MySqlCommand("SELECT COUNT(*) FROM information_schema.PROCESSLIST WHERE STATE='User sleep' AND DB=DATABASE()",conn);if(Convert.ToInt64(cmd.ExecuteScalar())>0)return;await Task.Delay(10);}throw new InvalidDataException("Actual fixed resume SQL delay missing");}
async Task WaitOffline(int id){for(int i=0;i<400;i++){if(!online.ContainsKey(id))return;await Task.Delay(10);}throw new InvalidDataException("Source actor still online");}
async Task Move(NativeClient c,string owner,string name,bool saved,bool fault=false){
    int id=roles[owner][0].Id;var s=online[id];var prior=Runtime(s);var before=Capture();
    if(fault)Trigger(id,false);
    var frames=await c.Exchange(36,req);if(fault)Sql("DROP TRIGGER fixed_resume_fault");
    var after=Capture();var runtime=Runtime(s);
    if(s.Town!=54||s.Area!=1||s.X!=1050||s.Y!=494||s.InLoginRoom||Scene(frames).Length!=2||after.Revision-before.Revision!=(saved?1:0))throw new InvalidDataException("Source exact C36 "+name);
    if(State(after,id)["last_public_town"]!["Area"]!.GetValue<int>()!=(saved?1:0))throw new InvalidDataException("Source persistence "+name);
    cases.Add(new{Account=owner,Name=name,Role=id,Body=req,Saved=saved,Fault=fault,Before=before,After=after,BeforeRuntime=prior,AfterRuntime=runtime,Frames=Scene(frames),SelectedRevision=s.Selected!.FixedMaterialRevision});
}
try{
    foreach(string owner in new[]{"current","changed","aba","fault"}){
        using var c=await Open(owner,owner);await Select(c,owner);
        if(owner=="changed"||owner=="aba")await Mutate(c,owner,owner=="aba");
        bool saved=owner=="current";
        await Move(c,owner,owner,saved,owner=="fault");
        var before=Capture();await c.Exchange(7,[]);var after=Capture();int id=roles[owner][0].Id;
        bool retry=owner=="fault";
        if(State(after,id)["last_public_town"]!["Area"]!.GetValue<int>()!=(saved||retry?1:0))throw new InvalidDataException("Source C7 remembers only current-token location "+owner);
        mutations.Add(new{Account=owner,C7=true,Before=before,After=after,Retry=retry});
        await Select(c,owner);
        if(owner=="changed"||owner=="aba")await Move(c,owner,owner+"-reselected",true);
        else {
            var beforeMove=Capture();var f=await c.Exchange(36,req);var afterMove=Capture();
            if(Scene(f).Length!=2||beforeMove.Revision!=afterMove.Revision)throw new InvalidDataException("Source unchanged repeat "+owner);
            cases.Add(new{Account=owner,Name=owner+"-unchanged",Role=id,Body=req,Saved=false,Fault=false,Before=beforeMove,After=afterMove,BeforeRuntime=(object?)null,AfterRuntime=Runtime(online[id]),Frames=Scene(f),SelectedRevision=online[id].Selected!.FixedMaterialRevision});
        }
        await c.Exchange(7,[]);
    }

    foreach(string owner in new[]{"own","ownzero","ownfault","ownstale","ownaba"}){
        using var c=await Open(owner,owner);await Select(c,owner);int id=roles[owner][0].Id;
        if(owner=="ownstale")await Mutate(c,owner,true);
        var s=online[id];var beforeCargo=Capture();var oldRevision=s.Selected!.FixedMaterialRevision;
        bool fault=owner=="ownfault",success=owner!="ownfault"&&owner!="ownstale";
        if(fault)Sql("CREATE TRIGGER cargo_fixed_fault BEFORE UPDATE ON cn100_world FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='actual C306 rollback'");
        var frames=await c.Exchange(306,[]);if(fault)Sql("DROP TRIGGER cargo_fixed_fault");
        var afterCargo=Capture();var ack=frames.Single(f=>f[0]==1&&Opcode(f)==306);
        if((ack[16]==1)!=success||afterCargo.Revision-beforeCargo.Revision!=(success?1:0)||s.Selected!.FixedMaterialRevision!=oldRevision+(success?1:0))throw new InvalidDataException("Source exact C306 authority "+owner);
        cargoCases.Add(new{Account=owner,Role=id,Success=success,Fault=fault,Before=beforeCargo,After=afterCargo,BeforeSelectedRevision=oldRevision,AfterSelectedRevision=s.Selected.FixedMaterialRevision,Frames=frames});
        if(owner=="ownaba")await Mutate(c,owner,true);
        bool saved=owner!="ownstale"&&owner!="ownaba";await Move(c,owner,owner,saved);
        var before=Capture();await c.Exchange(7,[]);var after=Capture();
        if(State(after,id)["last_public_town"]!["Area"]!.GetValue<int>()!=(saved?1:0))throw new InvalidDataException("Source own-save C7 "+owner);
        mutations.Add(new{Account=owner,C7=true,Before=before,After=after,Retry=false});
        await Select(c,owner);
        if(!saved)await Move(c,owner,owner+"-reselected",true);
        else{
            var prior=Capture();var f=await c.Exchange(36,req);var post=Capture();
            if(Scene(f).Length!=2||prior.Revision!=post.Revision)throw new InvalidDataException("Source own-save unchanged "+owner);
            cases.Add(new{Account=owner,Name=owner+"-unchanged",Role=id,Body=req,Saved=false,Fault=false,Before=prior,After=post,BeforeRuntime=(object?)null,AfterRuntime=Runtime(online[id]),Frames=Scene(f),SelectedRevision=online[id].Selected!.FixedMaterialRevision});
        }
        await c.Exchange(7,[]);
    }
    using var r=await Open("reset","reset");await Select(r,"reset");int rid=roles["reset"][0].Id;var beforeReset=Capture();Trigger(rid,true);
    using(var token=new CancellationTokenSource(TimeSpan.FromSeconds(20))){await r.Send(36,req,token.Token);await WaitBlocked();r.Client.Client.LingerState=new LingerOption(true,0);r.Dispose();await WaitOffline(rid);}
    Sql("DROP TRIGGER fixed_resume_fault");var afterReset=Capture();
    var logs=File.ReadAllText(Path.Combine(dir,"town-resume-fixed-source-log","log","server.log"));if(!logs.Contains("native-send-disconnected opcode=23 account=reset"))throw new InvalidDataException("Source actual N23 RST missing");
    using var back=await Open("reset","reconnect");await Select(back,"reset");var reconnect=Capture();var f2=Scene(await back.Exchange(36,req));
    reset=new{Role=rid,Body=req,Before=beforeReset,After=afterReset,Reconnect=reconnect,Frames=f2,Blocked=true};await back.Exchange(7,[]);
    byte[] Walk(ushort x,ushort y){var b=new byte[7];BitConverter.GetBytes(x).CopyTo(b,0);BitConverter.GetBytes(y).CopyTo(b,2);b[4]=5;return b;}
    byte[] Area(uint town,byte a,ushort x,ushort y){var b=new byte[20];BitConverter.GetBytes(town).CopyTo(b,0);b[4]=a;BitConverter.GetBytes(x).CopyTo(b,5);BitConverter.GetBytes(y).CopyTo(b,7);b[9]=5;return b;}
    foreach(string owner in new[]{"offline","offfault","offaba"}){
        using var c=await Open(owner,owner);await Select(c,owner);int id=roles[owner][0].Id;
        var scene=Scene(await c.Exchange(36,req));if(scene.Length!=2||online[id].Town!=54||online[id].Area!=1)throw new InvalidDataException("Source offline scene");
        if(owner=="offaba")await Mutate(c,owner,true,true);
        var motion=Walk(1060,494);var beforeWalk=Capture();var moveFrames=await c.Exchange(35,motion);var afterWalk=Capture();
        var s=online[id];if(s.X!=1060||s.Y!=494||beforeWalk.Revision!=afterWalk.Revision||State(afterWalk,id)["last_public_town"]!["X"]!.GetValue<int>()!=1050)throw new InvalidDataException("Source C35 must only update runtime");
        long? selected=s.Selected!.FixedMaterialRevision;bool fault=owner=="offfault",saved=owner=="offline";
        if(fault)Trigger(id,false);
        try{
            var network=c.Client.GetStream();c.Client.Client.Shutdown(SocketShutdown.Send);
            using var cancellation=new CancellationTokenSource(TimeSpan.FromSeconds(20));
            var eof=new byte[1];if(await network.ReadAsync(eof,cancellation.Token)!=0)throw new InvalidDataException("Unexpected traffic at source disconnect");
            await WaitOffline(id);
        }finally{if(fault)Sql("DROP TRIGGER fixed_resume_fault");}
        var after=Capture();
        if(after.Revision-afterWalk.Revision!=(saved?1:0)||State(after,id)["last_public_town"]!["X"]!.GetValue<int>()!=(saved?1060:1050))throw new InvalidDataException("Source disconnect save "+owner);
        using var q=await Open(owner,owner+"-return");await Select(q,owner);var restoredBefore=Capture();var restore=Scene(await q.Exchange(36,req));var restoredAfter=Capture();
        if(restore.Length!=2||online[id].Town!=54||online[id].Area!=1)throw new InvalidDataException("Source reselect prior saved town");
        offlineCases.Add(new{Account=owner,Role=id,Saved=saved,Fault=fault,Body=motion,Scene=scene,MoveFrames=moveFrames,BeforeWalk=beforeWalk,Before=afterWalk,After=after,SelectedRevision=selected,RestoreBefore=restoredBefore,RestoreAfter=restoredAfter,RestoreFrames=restore,Runtime=Runtime(online[id])});await q.Exchange(7,[]);
    }
    foreach(string owner in new[]{"entry","entryfault"}){
        using var c=await Open(owner,owner);int id=roles[owner][0].Id;
        var pick=await c.Exchange(4,[0,0]);if(!pick.Any(f=>f[0]==1&&Opcode(f)==4&&f[16]==1))throw new InvalidDataException("Original entry selection");
        byte[] areaBody=Area(38,2,300,250),walk=Walk(320,250),body=[3,0,0,0,0];
        var scene=Scene(await c.Exchange(36,areaBody));if(scene.Length!=2||online[id].Town!=38||online[id].Area!=2)throw new InvalidDataException("Source ordinary entrance");
        var motion=await c.Exchange(35,walk);
        for(int index=0;index<(owner=="entryfault"?2:1);index++){
            bool fault=owner=="entryfault"&&index==0;var prior=Capture();
            if(fault)Sql("CREATE TRIGGER entry_fatigue_fault BEFORE UPDATE ON cn100_characters FOR EACH ROW BEGIN IF NOT (JSON_EXTRACT(JSON_UNQUOTE(JSON_EXTRACT(NEW.snapshot_json,'$.StateJson')),'$.fatigue')<=>JSON_EXTRACT(JSON_UNQUOTE(JSON_EXTRACT(OLD.snapshot_json,'$.StateJson')),'$.fatigue')) THEN SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='actual entry fatigue failure'; END IF; END");
            var frames=await c.Exchange(16,body);if(fault)Sql("DROP TRIGGER entry_fatigue_fault");var after=Capture();
            var ack=frames.Single(f=>f[0]==1&&Opcode(f)==16);var session=online[id];
            if((ack[16]==1)==fault||session.Phase!=(fault?"Town":"DungeonSelect")||after.Revision-prior.Revision!=(fault?0:1)||!JsonNode.DeepEquals(State(prior,id)["last_public_town"],State(after,id)["last_public_town"])||session.PreDungeonTown!=38||session.PreDungeonArea!=2||session.PreDungeonX!=320||session.PreDungeonY!=250)throw new InvalidDataException("Original entry independent fatigue and public remember boundary");
            entryCases.Add(new{Account=owner,Role=id,Index=index,Fault=fault,AreaBody=areaBody,WalkBody=walk,Body=body,Before=prior,After=after,Scene=scene,Motion=motion,Frames=frames,Runtime=Runtime(session),Pre=new{session.PreDungeonTown,session.PreDungeonArea,session.PreDungeonX,session.PreDungeonY}});
        }
        await c.Exchange(7,[]);await c.Exchange(4,[0,0]);var beforeReturn=Capture();var returnFrames=Scene(await c.Exchange(36,req));var afterReturn=Capture();
        if(returnFrames.Length!=2||online[id].Town!=39)throw new InvalidDataException("Original retained public landing after dungeon entry");
        entryCases.Add(new{Account=owner,Role=id,Return=true,Body=req,Before=beforeReturn,After=afterReturn,Frames=returnFrames,Runtime=Runtime(online[id])});
        await c.Exchange(7,[]);
    }

    using var watcher=await Open("doorwatch","doorwatch");await Select(watcher,"doorwatch");
    await watcher.Exchange(36,req);
    byte[] direct=Walk(450,330);byte[] heldBody=new byte[13];BitConverter.GetBytes((ushort)450).CopyTo(heldBody,0);BitConverter.GetBytes((ushort)250).CopyTo(heldBody,2);heldBody[4]=2;BitConverter.GetBytes((ushort)110).CopyTo(heldBody,5);heldBody[7]=3;
    byte[] late=Walk(450,360);byte[] lateArea=new byte[21];req.CopyTo(lateArea,0);BitConverter.GetBytes(38u).CopyTo(lateArea,10);lateArea[14]=1;
    foreach(string owner in new[]{"door","helddelay","held","doorfault","dooraba"}){
        using var c=await Open(owner,owner);await Select(c,owner);int id=roles[owner][0].Id;
        if(owner=="dooraba")await Mutate(c,owner,true,door:true);
        await watcher.Probe();
        bool heldExit=owner.StartsWith("held"),delay=owner is "door" or "helddelay",fault=owner=="doorfault",saved=owner!="doorfault"&&owner!="dooraba";
        var before=Capture();var body=heldExit?heldBody:direct;ushort opcode=heldExit?(ushort)623:(ushort)35;
        byte[][] start=[],frames;Physical? during=null;bool blocked=false;
        if(delay||fault)Trigger(id,delay);
        using(var token=new CancellationTokenSource(TimeSpan.FromSeconds(20))){
            if(heldExit){
                start=await c.Exchange(623,body);
                if(Scene(start).Length!=0||online[id].Town!=38||online[id].SeriaMotion==null)throw new InvalidDataException("Source actual C623 timer armed without scene");
            }else await c.Send(35,body,token.Token);
            frames=[await c.Read(token.Token),await c.Read(token.Token)];
            if(!frames.Select(Opcode).SequenceEqual(new ushort[]{23,24}))throw new InvalidDataException("Original door scene prefix");
            if(delay){await WaitBlocked();blocked=true;during=Capture();if(during.Revision!=before.Revision||!JsonNode.DeepEquals(State(during,id),State(before,id)))throw new InvalidDataException("Source door committed before both frames");}
        }
        var post=await c.Probe();if(delay||fault)Sql("DROP TRIGGER fixed_resume_fault");var after=Capture();
        var s=online[id];if(s.Town!=54||s.Area!=1||s.X!=1050||s.Y!=494||s.InLoginRoom||after.Revision-before.Revision!=(saved?1:0))throw new InvalidDataException("Source direct/held physical outcome "+owner);
        var observer=await watcher.Probe();
        if(!online[roles["doorwatch"][0].Id].KnownTownActors.ContainsKey(id))throw new InvalidDataException("Original watcher does not know new public actor");
        object? lateProof=null;
        if(owner=="held"){
            var old=Capture();var first=await c.Exchange(35,late);var second=await c.Exchange(36,lateArea);var peer=await watcher.Probe();var unchanged=Capture();
            if(first.Length!=0||!second.Select(Opcode).SequenceEqual(new ushort[]{2,2,24})||peer.Any(f=>Opcode(f)==22)||old.Revision!=unchanged.Revision||s.X!=1050||s.Y!=494||s.Town!=54||s.Area!=1)throw new InvalidDataException("Original late room movement was not suppressed");
            var valid=Walk(1060,494);var validOrigin=await c.Exchange(35,valid);var validPeer=(await watcher.Probe()).Where(f=>Opcode(f)==22).ToArray();
            if(validPeer.Length!=1||s.X!=1060||s.Y!=494||Capture().Revision!=unchanged.Revision)throw new InvalidDataException("Original legal public movement control");
            lateProof=new{Before=old,After=unchanged,Body35=late,Body36=lateArea,Frames35=first,Frames36=second,Peer=peer,Valid=valid,ValidOrigin=validOrigin,ValidPeer=validPeer};
        }
        var leaveBefore=Capture();await c.Exchange(7,[]);var leaveAfter=Capture();await watcher.Probe();
        bool leaveSaved=owner is "doorfault" or "held";
        if(leaveAfter.Revision-leaveBefore.Revision!=(leaveSaved?1:0))throw new InvalidDataException("Original C7 subsequent door save "+owner);
        await Select(c,owner);
        // Independent fresh selection restores the source entrance; a new
        // authorized C35 may save the previously refused stale position.
        await watcher.Probe();var retryBefore=Capture();var retry=await c.Exchange(35,direct);var retryAfter=Capture();await watcher.Probe();
        bool retrySaved=owner=="held"||owner=="dooraba";
        if(!retry.Select(Opcode).SequenceEqual(new ushort[]{23,24,2,2,24})||retryAfter.Revision-retryBefore.Revision!=(retrySaved?1:0)||online[id].Town!=54||online[id].Area!=1)throw new InvalidDataException("Source door fresh selected retry "+owner);
        doorCases.Add(new{Account=owner,Role=id,Opcode=opcode,Body=body,Start=start,Frames=frames,Post=post,Observer=observer,Held=heldExit,Delay=delay,Fault=fault,Saved=saved,Blocked=blocked,Before=before,During=during,After=after,Late=lateProof,LeaveBefore=leaveBefore,LeaveAfter=leaveAfter,LeaveSaved=leaveSaved,RetryBefore=retryBefore,RetryAfter=retryAfter,RetryFrames=retry,RetrySaved=retrySaved});
        await c.Exchange(7,[]);await watcher.Probe();
    }
    await watcher.Exchange(7,[]);

}
finally{auth.Stop();stop.Cancel();listener.Stop();await authLoop;await gameLoop;}
if(cases.Count!=18||mutations.Count!=13||cargoCases.Count!=5||reset==null||offlineCases.Count!=3||entryCases.Count!=5||offlineMutation==null||doorCases.Count!=5||doorMutation==null)throw new InvalidDataException("Incomplete fixed resume fixture");
File.WriteAllBytes(output,JsonSerializer.SerializeToUtf8Bytes(new{SourceCommit=Pin,RustCommit=rust,Initial=initial,Settings=settings,Now=DateTimeOffset.UtcNow.ToUnixTimeSeconds(),Day=day,Sessions=sessions,Cases=cases,Mutations=mutations,CargoCases=cargoCases,Reset=reset,OfflineCases=offlineCases,OfflineMutation=offlineMutation,EntryCases=entryCases,DoorCases=doorCases,DoorMutation=doorMutation,Complete=true}));
Console.WriteLine("CSHARP_TOWN_RESUME_FIXED_PASS cases=18 mutations=13 cargo=5 reset=1");
Console.WriteLine("CSHARP_TOWN_RESUME_EXIT_PASS offline=3 entry=3 return=2");
Console.WriteLine("CSHARP_TOWN_RESUME_DOOR_PASS cases=5 delayed=2 held=2 late=1");
record PhysicalDocument(string Key,long Revision,string Raw);
record Physical(long Revision,string Globals,string[] Accounts,string[] Characters,PhysicalDocument[] Documents);
sealed class NativeClient:IDisposable
{
    public TcpClient Client{get;}=new();
    ushort sequence;
    public async Task<byte[]> Read(CancellationToken token)=>await Wire.ReadServerFrameAsync(Client.GetStream(),token);
    public async Task Send(ushort opcode,byte[] body,CancellationToken token)
    {
        byte[] frame=new byte[13+body.Length];frame[0]=1;BinaryPrimitives.WriteUInt16LittleEndian(frame.AsSpan(1),opcode);
        BinaryPrimitives.WriteInt32LittleEndian(frame.AsSpan(3),frame.Length);BinaryPrimitives.WriteUInt16LittleEndian(frame.AsSpan(11),sequence++);
        body.CopyTo(frame,13);BinaryPrimitives.WriteUInt32LittleEndian(frame.AsSpan(7),Wire.Checksum(frame.AsSpan(11)));
        await Client.GetStream().WriteAsync(frame,token);
    }
    public async Task<byte[][]> Exchange(ushort opcode,byte[] body)
    {
        using var timeout=new CancellationTokenSource(TimeSpan.FromSeconds(30));await Send(opcode,body,timeout.Token);await Send(637,[],timeout.Token);
        var frames=new List<byte[]>();for(int i=0;i<512;i++){var f=await Read(timeout.Token);if(f[0]==1&&BinaryPrimitives.ReadUInt16LittleEndian(f.AsSpan(1))==637)return frames.ToArray();frames.Add(f);}throw new InvalidDataException("Source C637 barrier missing");
    }
    public async Task<byte[][]> Probe()
    {
        using var timeout=new CancellationTokenSource(TimeSpan.FromSeconds(30));await Send(637,[],timeout.Token);
        var frames=new List<byte[]>();for(int i=0;i<512;i++){var f=await Read(timeout.Token);if(f[0]==1&&BinaryPrimitives.ReadUInt16LittleEndian(f.AsSpan(1))==637)return frames.ToArray();frames.Add(f);}throw new InvalidDataException("Source probe barrier missing");
    }
    public void Dispose(){Client.Dispose();}
}
