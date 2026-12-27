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
void Seed(int level,int gold,int capacity,int cubes,string name)
{
    var root=baseline.DeepClone().AsObject();
    root["AccountCargoCapacity"]??=new JsonObject();root["AccountCargoCapacity"]![owner]=capacity;
    root["AccountFixedMaterials"]![owner]!["Counts"]![4]=cubes;
    if(name=="create-exact-gold"){
        root["AccountCargoItems"]??=new JsonObject();
        root["AccountCargoItems"]![owner]=new JsonObject{["Capacity"]=77,["Gold"]=7,["Items"]=new JsonArray(new JsonArray(0,3027,2)),["UnknownMetadata"]=new JsonObject{["Key"]="untouched"}}.ToJsonString();
    }
    using(var q=new MySqlCommand("UPDATE cn100_world SET revision=@rev,globals_json=@root WHERE singleton=1",sql)){
        q.Parameters.AddWithValue("rev",revision);q.Parameters.AddWithValue("root",root.ToJsonString());q.ExecuteNonQuery();}
    var row=baseRole.DeepClone().AsObject();var state=JsonNode.Parse(row["StateJson"]!.GetValue<string>())!.AsObject();
    row["Level"]=level;state["level"]=level;state["gold"]=gold;state["tutorial_finished"]=true;
    if(name=="create-after-c510"){
        var inv=state["inventory"]!.AsArray();
        for(int i=inv.Count-1;i>=0;i--)if(inv[i]![0]!.GetValue<int>()==65)inv.RemoveAt(i);
        inv.Add(new JsonArray(65,490710857,1));
    }
    row["StateJson"]=state.ToJsonString();Role(role.Id,row);
    if(name.StartsWith("concurrent")){
        var sib=baseSibling.DeepClone().AsObject();sib["Level"]=level;sib["StateJson"]=state.ToJsonString();Role(sibling.Id,sib);
    }else Role(sibling.Id,baseSibling);
    Exec("DELETE FROM cn100_documents");
}
var dispatch=typeof(GameServer).GetMethod("DispatchAsync",Private)!;
var current=typeof(GameServer).GetMethod("CurrentPlayer",Private)!;
var unregister=typeof(GameServer).GetMethod("UnregisterOnline",Private)!;
var cases=new List<object>();
var transportCases=new List<object>();
var concurrentCases=new List<object>();
var specs=new (string Name,ushort Opcode,int Level,int Gold,int Capacity,int Cubes,bool Fault,byte[] Body)[]
{
    ("create-badbody",305,60,200000,0,0,false,[1]),
    ("create-unselected",305,60,200000,0,0,false,[]),
    ("create-exact-gold",305,60,100000,0,10,false,[]),
    ("create-after-c510",305,60,100000,0,10,false,[]),
    ("create-fixed-token-aba",305,60,100000,0,10,false,[]),
    ("create-repeat",305,60,100000,0,10,false,[]),
    ("create-dungeon-phase",305,60,100000,0,10,false,[]),
    ("create-level-reject",305,59,200000,0,0,false,[]),
    ("create-gold-reject",305,60,99999,0,0,false,[]),
    ("create-ok",305,60,200000,0,0,false,[]),
    ("create-existing",305,60,200000,1,0,false,[]),
    ("create-save-failure",305,60,200000,0,0,true,[]),
    ("upgrade-unopened",306,60,3000000,0,0,false,[]),
    ("upgrade-unselected",306,60,3000000,1,0,false,[]),
    ("upgrade-badbody",306,60,3000000,1,0,false,[1]),
    ("upgrade-level-reject",306,59,3000000,1,0,false,[]),
    ("upgrade-exact-gold",306,60,2000000,1,10,false,[]),
    ("upgrade-fixed-token-aba",306,60,2000000,1,10,false,[]),
    ("upgrade-dungeon-phase",306,60,2000000,1,10,false,[]),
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
    Seed(spec.Level,spec.Gold,spec.Capacity,spec.Cubes,spec.Name);
    var source=new CharStore(config,log,dir);
    var initial=new {Revision=Rev(),Globals=World(),Role=Physical(role.Id),Sibling=Physical(sibling.Id)};
    var game=new GameServer(config,source,log,new AuthPending());using var stream=new MemoryStream();
    var session=new GameSession{Authed=true,Account=owner,Roster=source.ListCharacters(owner),Phase="Roster",Stream=stream,GamePort=10019,Perks=SoloPerks.Legacy,IsLoopback=true};
    async Task<byte[][]> Call(ushort op,byte[] body){
        stream.SetLength(0);stream.Position=0;await(Task)dispatch.Invoke(game,[stream,session,"account-cargo-source",op,body])!;
        stream.Position=0;var frames=new List<byte[]>();while(stream.Position<stream.Length)frames.Add(await Wire.ReadServerFrameAsync(stream,CancellationToken.None));return frames.ToArray();
    }
    try{
        bool selected=!spec.Name.EndsWith("-unselected");
        bool dungeon=spec.Name.EndsWith("-dungeon-phase");
        bool aba=spec.Name.EndsWith("-fixed-token-aba");
        bool repeat=spec.Name=="create-repeat";
        byte[][] priorFrames=[];
        if(selected){
            await Call(4,[0,0]);
            if(!(bool)current.Invoke(game,[session])!||session.Phase!="Town")throw new InvalidOperationException("C4 source did not enter town "+spec.Name);
        }
        if(dungeon){
            await Call(1715,[]);
            await Call(36,[38,0,0,0,1,194,1,234,0,5]);
            await Call(35,[194,1,74,1,2,0,0]);
            await Call(36,[38,0,0,0,2,44,1,250,0,5]);
            await Call(16,[3,0,0,0,0]);
            if(session.Phase!="DungeonSelect")throw new InvalidOperationException("Source ordinary C16 phase route did not complete "+spec.Name+" "+session.Phase);
        }
        if(spec.Name=="create-after-c510"){
            priorFrames=await Call(510,[65,0,0]);
            if(!priorFrames.Any(p=>p[0]==1&&BitConverter.ToUInt16(p,1)==510&&p[16]==1))throw new InvalidOperationException("Source C510 precursor did not commit");
        }
        if(aba){
            var old=session.Selected!;
            if(source.AddInventoryItem(owner,sibling.Id,3037,1).Row==null||!source.RemoveInventoryItem(owner,sibling.Id,3037,1).Ok)throw new InvalidOperationException("Source ABA failed "+spec.Name);
            var fresh=source.FindCharacter(role.Id)!;
            if(old.StateJson!=fresh.StateJson||old.FixedMaterialRevision==fresh.FixedMaterialRevision)throw new InvalidOperationException("Source same-value ABA not exercised "+spec.Name);
        }
        if(repeat){
            var first=await Call(spec.Opcode,spec.Body);
            if(first.Length!=3||first[0][16]!=1)throw new InvalidOperationException("Source repeat prerequisite failure");
        }
        long now=DateTimeOffset.UtcNow.ToUnixTimeSeconds();
        var before=new {Revision=Rev(),Globals=World(),Role=Physical(role.Id),Sibling=Physical(sibling.Id)};
        if(spec.Fault)Exec("CREATE TRIGGER account_cargo_fault BEFORE UPDATE ON cn100_world FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='cargo rollback fixture'");
        byte[][] frames;
        try{frames=await Call(spec.Opcode,spec.Body);}finally{if(spec.Fault)Exec("DROP TRIGGER account_cargo_fault");}
        var after=new {Revision=Rev(),Globals=World(),Role=Physical(role.Id),Sibling=Physical(sibling.Id)};
        byte[][] siblingFrames=[];
        if(spec.Name=="create-exact-gold"){
            if(frames.Length!=3||frames[0][16]!=1||after.Globals["AccountCargoCapacity"]![owner]!.GetValue<int>()!=1||
                JsonNode.Parse(after.Role["StateJson"]!.GetValue<string>())!["gold"]!.GetValue<int>()!=0||
                !JsonNode.DeepEquals(before.Globals["AccountCargoItems"],after.Globals["AccountCargoItems"]))
                throw new InvalidOperationException("Source exact capacity/charge/raw cargo authority");
            session.Stream=null;unregister.Invoke(game,[session]);
            session=new GameSession{Authed=true,Account=owner,Roster=source.ListCharacters(owner),Phase="Roster",Stream=stream,GamePort=10019,Perks=SoloPerks.Legacy,IsLoopback=true};
            siblingFrames=(await Call(4,[1,0])).Where(v=>v[0]==0&&BitConverter.ToUInt16(v,1)==13&&v.Length>16&&v[16]==12).ToArray();
            if(siblingFrames.Length!=1||!siblingFrames[0][16..].SequenceEqual(frames[2][16..]))
                throw new InvalidOperationException("Source sibling C4 did not read shared cargo");
        }
        cases.Add(new{spec.Name,spec.Opcode,spec.Fault,spec.Body,Selected=selected,Dungeon=dungeon,Aba=aba,Repeat=repeat,Now=now,Initial=initial,Before=before,After=after,Frames=frames,SiblingFrames=siblingFrames,PriorFrames=priorFrames});
    }finally{session.Stream=null;unregister.Invoke(game,[session]);}
}
foreach(var op in new ushort[]{305,306})
foreach(var failAfter in new int[]{0,1,2,-1}){
    bool reject=failAfter==-1;
    int faultIndex=reject?0:failAfter;
    string name=$"transport-{op}-"+(reject?"reject":faultIndex.ToString());
    Seed(60,reject?0:3000000,op==305?0:1,10,name);
    var source=new CharStore(config,log,dir);
    var game=new GameServer(config,source,log,new AuthPending());
    using var entry=new MemoryStream();
    var s=new GameSession{Authed=true,Account=owner,Roster=source.ListCharacters(owner),Phase="Roster",Stream=entry,GamePort=10019,Perks=SoloPerks.Legacy,IsLoopback=true};
    await(Task)dispatch.Invoke(game,[entry,s,"account-cargo-transport", (ushort)4,new byte[]{0,0}])!;
    if(s.Phase!="Town"||!(bool)current.Invoke(game,[s])!)throw new InvalidOperationException("Source transport C4");
    long now=DateTimeOffset.UtcNow.ToUnixTimeSeconds();
    var before=new {Revision=Rev(),Globals=World(),Role=Physical(role.Id),Sibling=Physical(sibling.Id)};
    var selectedBefore=s.Selected!;
    var attempts=new List<object>();
    using var faulty=new CapacityFaultStream(faultIndex,()=>attempts.Add(new{Revision=Rev(),Globals=World(),Role=Physical(role.Id),Sibling=Physical(sibling.Id),Selected=s.Selected!.StateJson,FixedRevision=s.Selected!.FixedMaterialRevision}));
    s.Stream=faulty;
    bool thrown=false;
    try{await(Task)dispatch.Invoke(game,[faulty,s,"account-cargo-transport",op,Array.Empty<byte>()])!;}
    catch(IOException){thrown=true;}
    if(!thrown||!s.TransportFailed||faulty.CanWrite||faulty.Attempts!=faultIndex+1)throw new InvalidOperationException("Source transport boundary "+name);
    var after=new {Revision=Rev(),Globals=World(),Role=Physical(role.Id),Sibling=Physical(sibling.Id)};
    if(after.Revision!=before.Revision+(reject?0:1))throw new InvalidOperationException("Source transport commit before publication "+name);
    var direct=typeof(GameServer).GetMethod("SendAsync",Private)!;
    bool closed=false;
    try{await(Task)direct.Invoke(game,[faulty,s,(byte)1,op,new byte[]{1},"source-next-direct",false])!;}catch(IOException){closed=true;}
    if(!closed||faulty.Attempts!=faultIndex+1)throw new InvalidOperationException("Source next direct send after failure "+name);
    var frames=new List<byte[]>();using var prefix=new MemoryStream(faulty.ToArray());
    while(prefix.Position<prefix.Length)frames.Add(await Wire.ReadServerFrameAsync(prefix,CancellationToken.None));
    if(frames.Count!=faultIndex)throw new InvalidOperationException("Source prefix count "+name);
    transportCases.Add(new{Name=name,Opcode=op,Now=now,FaultIndex=faultIndex,Before=before,After=after,BeforeToken=selectedBefore.FixedMaterialRevision,AfterToken=s.Selected!.FixedMaterialRevision,FaultSnapshots=attempts,Frames=frames,WriteAttempts=faulty.Attempts,TransportFailed=s.TransportFailed});
    s.Stream=null;unregister.Invoke(game,[s]);
}
foreach(var op in new ushort[]{305,306}){
    string name=$"concurrent-{op}";
    int initialCap=op==305?0:1,charge=op==305?100000:2000000;
    int nextCap=op==305?1:8;
    // Two C4 sessions with equal wallets and bags on the same shared account.
    Seed(60,charge,initialCap,10,name);
    var source=new CharStore(config,log,dir);
    var game=new GameServer(config,source,log,new AuthPending());
    using var a=new MemoryStream();using var b=new MemoryStream();
    GameSession New(Stream stream)=>new(){Authed=true,Account=owner,Roster=source.ListCharacters(owner),Phase="Roster",Stream=stream,GamePort=10019,Perks=SoloPerks.Legacy,IsLoopback=true};
    var first=New(a);var second=New(b);
    var initial=new{Revision=Rev(),Globals=World(),Role=Physical(role.Id),Sibling=Physical(sibling.Id)};
    await(Task)dispatch.Invoke(game,[a,first,name,(ushort)4,new byte[]{0,0}])!;
    await(Task)dispatch.Invoke(game,[b,second,name,(ushort)4,new byte[]{1,0}])!;
    if(!(bool)current.Invoke(game,[first])!||!(bool)current.Invoke(game,[second])!||first.Phase!="Town"||second.Phase!="Town")
        throw new InvalidOperationException("Both source sibling peers must own their Town roles");
    var before=new{Revision=Rev(),Globals=World(),Role=Physical(role.Id),Sibling=Physical(sibling.Id)};
    a.SetLength(0);a.Position=0;b.SetLength(0);b.Position=0;
    using var start=new Barrier(2);
    async Task<byte[][]> Compete(MemoryStream stream,GameSession session){
        start.SignalAndWait();
        await(Task)dispatch.Invoke(game,[stream,session,name,op,Array.Empty<byte>()])!;
        stream.Position=0;var frames=new List<byte[]>();while(stream.Position<stream.Length)frames.Add(await Wire.ReadServerFrameAsync(stream,CancellationToken.None));
        return frames.ToArray();
    }
    var replies=await Task.WhenAll(Task.Run(()=>Compete(a,first)),Task.Run(()=>Compete(b,second)));
    var win=Array.FindIndex(replies,r=>r.Length==3&&r[0][16]==1);
    if(win<0||replies[1-win].Length!=1||!replies[1-win][0][16..].SequenceEqual(Packets.Fail(20)))
        throw new InvalidOperationException("Source concurrent one winner one fail "+name);
    var after=new {Revision=Rev(),Globals=World(),Role=Physical(role.Id),Sibling=Physical(sibling.Id)};
    long Money(JsonNode row)=>JsonNode.Parse(row["StateJson"]!.GetValue<string>())!["gold"]!.GetValue<long>();
    if(after.Revision!=before.Revision+1||after.Globals["AccountCargoCapacity"]![owner]!.GetValue<int>()!=nextCap||
        Money(win==0?after.Role:after.Sibling)!=0||Money(win==0?after.Sibling:after.Role)!=charge)
        throw new InvalidOperationException("Source concurrent exact charge/authority "+name);
    concurrentCases.Add(new{Name=name,Opcode=op,Now=DateTimeOffset.UtcNow.ToUnixTimeSeconds(),Initial=initial,Before=before,After=after,WinnerFrames=replies[win],LoserFrames=replies[1-win],Charge=charge,Capacity=nextCap});
    first.Stream=null;unregister.Invoke(game,[first]);second.Stream=null;unregister.Invoke(game,[second]);
}
File.WriteAllBytes(output,JsonSerializer.SerializeToUtf8Bytes(new {InitialAccount=initialAccount,Cases=cases,TransportCases=transportCases,ConcurrentCases=concurrentCases}));
Console.WriteLine($"CSHARP_ACCOUNT_CARGO_SOURCE_PASS cases={cases.Count} transport={transportCases.Count} concurrent={concurrentCases.Count}");
sealed class CapacityFaultStream(int failAfter,Action observe):MemoryStream{
    public int Attempts;
    public override ValueTask WriteAsync(ReadOnlyMemory<byte> buffer,CancellationToken token=default){
        observe();int index=Attempts++;
        if(index==failAfter)throw new IOException("Source cargo send fault");
        return base.WriteAsync(buffer,token);
    }
}
