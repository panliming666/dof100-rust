using System.Reflection;
using System.Text;
using System.Text.Json;
using System.Text.Json.Nodes;
using FreshRoot;
using MySqlConnector;

const BindingFlags Private=BindingFlags.Instance|BindingFlags.NonPublic;
if(args.Length!=1)throw new ArgumentException("Explicit isolated oracle output");
Encoding.RegisterProvider(CodePagesEncodingProvider.Instance);
var output=Path.GetFullPath(args[0]);Directory.CreateDirectory(Path.GetDirectoryName(output)!);
var connection=Environment.GetEnvironmentVariable("CN100_MYSQL_CONNECTION")!;
var cfgCheck=new MySqlConnectionStringBuilder(connection);
if(cfgCheck.Server!="127.0.0.1"||cfgCheck.Port!=33360||cfgCheck.UserID!="cn100_audit"||
    !cfgCheck.Database.StartsWith("dnf100_cargo_source_")||
    cfgCheck.Database.Length<="dnf100_cargo_source_".Length||
    !cfgCheck.Database["dnf100_cargo_source_".Length..].All(char.IsAsciiDigit))
    throw new InvalidOperationException("Dedicated account cargo source schema required");
var cfg=new AppConfig();CharStore.InitializeMySql(cfg);
var log=new FileLog(Path.Combine(Path.GetDirectoryName(output)!,"source-log"));
var dir=Path.Combine(Path.GetDirectoryName(output)!,"source-world");
var seedStore=new CharStore(cfg,log,dir);
const string owner="cargo_legacy_test",foreignOwner="cargo_legacy_other";
if(seedStore.Counts()!=(0,0)||!seedStore.CreateAccount(owner,"cargo-legacy-password")||!seedStore.CreateAccount(foreignOwner,"cargo-legacy-other"))
    throw new InvalidOperationException("Fresh isolated schemas required");
var role=seedStore.CreateCharacter(owner,"旧档金币仓库",0,0,0)!;
var sibling=seedStore.CreateCharacter(owner,"旧档另一角色",0,1,0)!;
var foreign=seedStore.CreateCharacter(foreignOwner,"独立账号材料",0,0,0)!;
using var sql=new MySqlConnection(connection);sql.Open();
JsonNode Read(string command){using var q=new MySqlCommand(command,sql);return JsonNode.Parse((string)q.ExecuteScalar()!)!;}
JsonNode Physical(int id)=>Read("SELECT snapshot_json FROM cn100_characters WHERE character_id="+id);
long Revision(){using var cmd=new MySqlCommand("SELECT revision FROM cn100_world WHERE singleton=1",sql);return Convert.ToInt64(cmd.ExecuteScalar());}
JsonNode World()=>Read("SELECT globals_json FROM cn100_world WHERE singleton=1");
JsonObject State(JsonNode row)=>JsonNode.Parse(row["StateJson"]!.GetValue<string>())!.AsObject();
void Exec(string command){using var q=new MySqlCommand(command,sql);q.ExecuteNonQuery();}
void WriteRole(int id,JsonNode row){using var q=new MySqlCommand("UPDATE cn100_characters SET snapshot_json=@row WHERE character_id=@id",sql);q.Parameters.AddWithValue("row",row.ToJsonString());q.Parameters.AddWithValue("id",id);q.ExecuteNonQuery();}
var baseRole=Physical(role.Id);var baseSibling=Physical(sibling.Id);var baseForeign=Physical(foreign.Id);
var baseGlobals=World();long baseRev=Revision();
var accounts=new[]{Read("SELECT snapshot_json FROM cn100_accounts WHERE account_id='cargo_legacy_test'"),Read("SELECT snapshot_json FROM cn100_accounts WHERE account_id='cargo_legacy_other'")};
object Snapshot()=>new{Revision=Revision(),Globals=World(),Role=Physical(role.Id),Sibling=Physical(sibling.Id),Foreign=Physical(foreign.Id)};
void Seed(Spec spec){
    var globals=baseGlobals.DeepClone().AsObject();
    globals["AccountFixedMaterials"]!.AsObject().Remove(owner);
    globals["AccountFixedMaterialBlocks"]?.AsObject().Remove(owner);
    globals["AccountFixedMaterials"]![foreignOwner]=new JsonObject{["Version"]=1,["Revision"]=1,["Counts"]=new JsonArray(0,0,0,0,20,0,0,0,0,0,0,0)};
    globals["AccountCera"]??=new JsonObject();globals["AccountCera"]![owner]=73;globals["AccountCera"]![foreignOwner]=11;
    globals["AccountCargoCapacity"]??=new JsonObject();
    globals["AccountCargoCapacity"]![owner]=spec.Capacity;
    globals["AccountCargoCapacity"]![foreignOwner]=8;
    if(spec.RawCargo){
        globals["AccountCargoItems"]??=new JsonObject();
        globals["AccountCargoItems"]![owner]=new JsonObject{["Capacity"]=77,["Gold"]=7,["Items"]=new JsonArray(new JsonArray(0,3027,2)),["UnknownMetadata"]=new JsonObject{["Key"]="retained"}}.ToJsonString();
    }
    using(var cmd=new MySqlCommand("UPDATE cn100_world SET revision=@rev,globals_json=@json WHERE singleton=1",sql)){
        cmd.Parameters.AddWithValue("rev",baseRev);cmd.Parameters.AddWithValue("json",globals.ToJsonString());cmd.ExecuteNonQuery();
    }
    void OldRole(JsonNode original,int id,bool isAlias){
        var row=original.DeepClone();var st=State(row);row["Level"]=spec.Level;st["level"]=spec.Level;st["gold"]=spec.Gold;st["cera"]=73;st["tutorial_finished"]=true;
        if(isAlias&&spec.AliasSlot==176)st["inventory_expansion_stage"]=3;
        var bag=st["inventory"]!.AsArray();
        for(int i=bag.Count-1;i>=0;i--)if(bag[i]![0]!.GetValue<int>()==spec.AliasSlot||bag[i]![0]!.GetValue<int>()==367)bag.RemoveAt(i);
        bag.Add(new JsonArray(367,3037,isAlias?spec.Cubes:2));
        if(isAlias)bag.Add(new JsonArray(spec.AliasSlot,3262,7));
        row["StateJson"]=st.ToJsonString();WriteRole(id,row);
    }
    OldRole(baseRole,role.Id,true);OldRole(baseSibling,sibling.Id,false);var foreignRow=baseForeign.DeepClone();var foreignState=State(foreignRow);foreignState["cera"]=11;foreignRow["StateJson"]=foreignState.ToJsonString();WriteRole(foreign.Id,foreignRow);
    Exec("DELETE FROM cn100_documents");
}
long Count(JsonNode row,int slot,long item)=>State(row)["inventory"]!.AsArray().Where(i=>i![0]!.GetValue<int>()==slot&&i[1]!.GetValue<long>()==item).Sum(i=>i![2]!.GetValue<long>());
long Money(JsonNode row)=>State(row)["gold"]!.GetValue<long>();
bool Success(byte[][] frames,ushort op)=>frames.Length>0&&frames[0][0]==1&&BitConverter.ToUInt16(frames[0],1)==op&&frames[0][16]==1;
bool Packet(byte[] f,byte cls,ushort op)=>f[0]==cls&&BitConverter.ToUInt16(f,1)==op;
byte[] Bag(byte[][] frames)=>frames.Single(p=>Packet(p,0,13)&&p.Length>16&&p[16]==0);
byte[] SharedCargo(byte[][] frames)=>frames.Single(p=>Packet(p,0,13)&&p.Length>16&&p[16]==12);
var dispatch=typeof(GameServer).GetMethod("DispatchAsync",Private)!;var current=typeof(GameServer).GetMethod("CurrentPlayer",Private)!;var unregister=typeof(GameServer).GetMethod("UnregisterOnline",Private)!;
GameSession Session(CharStore source,Stream stream)=>new(){Authed=true,Account=owner,Roster=source.ListCharacters(owner),Phase="CharacterList",Stream=stream,GamePort=10019,Perks=SoloPerks.Legacy,IsLoopback=true};
async Task<byte[][]> Call(GameServer game,GameSession session,MemoryStream stream,ushort op,byte[] body){
    stream.SetLength(0);stream.Position=0;await(Task)dispatch.Invoke(game,[stream,session,"legacy-capacity-source",op,body])!;
    return await ReadFrames(stream.ToArray());
}
async Task<byte[][]> ReadFrames(byte[] raw){
    using var stream=new MemoryStream(raw);var frames=new List<byte[]>();while(stream.Position<stream.Length)frames.Add(await Wire.ReadServerFrameAsync(stream,CancellationToken.None));return frames.ToArray();
}
void CheckAlias(CharStore source,Spec spec){
    if(!CharStore.LegacyGoldCube(3262,spec.AliasSlot)||!CharStore.AllowedBagPosition(source.FindCharacter(role.Id)!,3262,spec.AliasSlot)||
        World()["AccountFixedMaterials"]?[owner]!=null||World()["AccountFixedMaterialBlocks"]?[owner]?.GetValue<string>()!="legacy or misplaced fixed material")
        throw new InvalidOperationException("Not exact source legacy authority "+spec.Name);
}
void CheckFixed(Spec spec,JsonNode globals,JsonNode a,JsonNode b,JsonNode other,JsonNode beforeGlobals,JsonNode beforeOther,int spent=0){
    if(State(a)["cera"]?.GetValue<long>()!=73||State(b)["cera"]?.GetValue<long>()!=73||State(other)["cera"]?.GetValue<long>()!=11||
        globals["AccountCera"]?[owner]?.GetValue<long>()!=73||globals["AccountCera"]?[foreignOwner]?.GetValue<long>()!=11||
        !JsonNode.DeepEquals(globals["AccountCera"],beforeGlobals["AccountCera"])||
        Count(a,367,3037)!=spec.Cubes-spent||Count(a,spec.AliasSlot,3262)!=7||Count(b,367,3037)!=2||Count(b,spec.AliasSlot,3262)!=0||
        globals["AccountFixedMaterials"]?[owner]!=null||!JsonNode.DeepEquals(globals["AccountFixedMaterialBlocks"],beforeGlobals["AccountFixedMaterialBlocks"])||
        !JsonNode.DeepEquals(globals["AccountFixedMaterials"]?[foreignOwner],beforeGlobals["AccountFixedMaterials"]?[foreignOwner])||!JsonNode.DeepEquals(other,beforeOther))
        throw new InvalidOperationException("Legacy/foreign actual fixed custody "+spec.Name);
}
async Task<byte[][]> Enter(GameServer game,GameSession s,MemoryStream stream,int slot){
    var frames=await Call(game,s,stream,4,[(byte)slot,0]);
    if(!(bool)current.Invoke(game,[s])!||s.Phase!="Town"||s.Selected!.Id!=(slot==0?role.Id:sibling.Id)||s.Selected.FixedMaterialRevision!=null)
        throw new InvalidOperationException("Actual source legacy C4 failed");
    return frames;
}
async Task Dungeon(GameServer game,GameSession s,MemoryStream stream){
    await Call(game,s,stream,1715,[]);
    await Call(game,s,stream,36,[38,0,0,0,1,194,1,234,0,5]);
    await Call(game,s,stream,35,[194,1,74,1,2,0,0]);
    await Call(game,s,stream,36,[38,0,0,0,2,44,1,250,0,5]);
    var enter=await Call(game,s,stream,16,[3,0,0,0,0]);
    if(s.Phase!="DungeonSelect"||!enter.Any(p=>Packet(p,1,16)&&p[16]==1))throw new InvalidOperationException("Actual source DungeonSelect failed");
}
var specs=new Spec[]{
    new("create-exact-legacy",305,Expected:true,Reselect:true,RawCargo:true),
    new("create-expanded-legacy",305,Gold:200000,AliasSlot:176,Expected:true),
    new("create-sibling-owner",305,Select:1,Expected:true),
    new("create-repeat",305,Repeat:true),
    new("create-badbody",305,Body:[1]),
    new("create-level-reject",305,Level:59),
    new("create-gold-reject",305,Gold:99999),
    new("create-existing",305,Capacity:1),
    new("create-unselected",305,Select:-1),
    new("create-dungeon-phase",305,Dungeon:true),
    new("create-sql-rollback",305,Fault:true),
    new("create-stale-physical",305,Stale:true),
    new("upgrade-exact-legacy",306,Gold:2000000,Capacity:1,Expected:true,Reselect:true),
    new("upgrade-expanded-legacy",306,Gold:3000000,Capacity:1,AliasSlot:176,Expected:true),
    new("upgrade-sibling-owner",306,Gold:2000000,Capacity:1,Select:1,Expected:true),
    new("upgrade-repeat",306,Gold:2000000,Capacity:1,Repeat:true),
    new("upgrade-badbody",306,Gold:2000000,Capacity:1,Body:[1]),
    new("upgrade-level-reject",306,Level:59,Gold:2000000,Capacity:1),
    new("upgrade-gold-reject",306,Gold:1999999,Capacity:1),
    new("upgrade-unopened",306,Gold:2000000,Capacity:0),
    new("upgrade-invalid8",306,Gold:2000000,Capacity:8),
    new("upgrade-invalid32",306,Gold:2000000,Capacity:32),
    new("upgrade-unselected",306,Gold:2000000,Capacity:1,Select:-1),
    new("upgrade-dungeon-phase",306,Gold:2000000,Capacity:1,Dungeon:true),
    new("upgrade-sql-rollback",306,Gold:2000000,Capacity:1,Fault:true),
    new("upgrade-stale-physical",306,Gold:2000000,Capacity:1,Stale:true),
};
var cases=new List<object>();
foreach(var spec in specs){
    Seed(spec);var source=new CharStore(cfg,log,dir);CheckAlias(source,spec);
    var game=new GameServer(cfg,source,log,new AuthPending());using var stream=new MemoryStream();var s=Session(source,stream);
    var initial=Snapshot();long now=DateTimeOffset.UtcNow.ToUnixTimeSeconds();
    var roster=await Call(game,s,stream,8,[]);
    if(roster.Count(p=>Packet(p,0,173))!=1)throw new InvalidOperationException("Actual source C8 missed options");
    byte[][] selectFrames=[];
    if(spec.Select>=0)selectFrames=await Enter(game,s,stream,spec.Select);
    if(spec.Dungeon)await Dungeon(game,s,stream);
    object? externalBefore=null;
    if(spec.Stale){
        externalBefore=Snapshot();
        var old=s.Selected!;
        if(source.AddInventoryItem(owner,old.Id,3027,1).Row==null||old.StateJson==source.FindCharacter(old.Id)!.StateJson)
            throw new InvalidOperationException("Actual external ordinary source commit did not create stale physical role");
    }
    byte[][] first=[];
    if(spec.Repeat){
        first=await Call(game,s,stream,spec.Opcode,spec.Body??[]);
        if(!Success(first,spec.Opcode)||first.Length!=3)throw new InvalidOperationException("Source repeat prerequisite");
    }
    long revision=Revision();var beforeGlobals=World();var a=Physical(role.Id);var b=Physical(sibling.Id);var other=Physical(foreign.Id);
    var before=Snapshot();
    if(spec.Fault)Exec("CREATE TRIGGER legacy_cargo_fault BEFORE UPDATE ON cn100_world FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='legacy pure gold rollback'");
    byte[][] frames;
    try{frames=await Call(game,s,stream,spec.Opcode,spec.Body??[]);}finally{if(spec.Fault)Exec("DROP TRIGGER legacy_cargo_fault");}
    var after=Snapshot();
    bool success=Success(frames,spec.Opcode);
    if(success!=spec.Expected||frames.Length!=(success?3:1)||Revision()!=revision+(success?1:0))
        throw new InvalidOperationException("Source command outcomes/site "+spec.Name);
    if(!success&&!frames[0][16..].SequenceEqual(Packets.Fail(20)))throw new InvalidOperationException("Original Fail20 "+spec.Name);
    if(success){
        var currentRow=spec.Select==0?Physical(role.Id):Physical(sibling.Id);
        var prior=spec.Select==0?a:b;
        int cost=spec.Opcode==305?100000:2000000;
        if(Money(currentRow)!=Money(prior)-cost||World()["AccountCargoCapacity"]![owner]!.GetValue<int>()!=(spec.Opcode==305?1:8)||
            !JsonNode.DeepEquals(beforeGlobals["AccountCargoItems"],World()["AccountCargoItems"])||
            !JsonNode.DeepEquals(spec.Select==0?b:a,spec.Select==0?Physical(sibling.Id):Physical(role.Id)))
            throw new InvalidOperationException("Source exact pure gold/other role/raw cargo custody "+spec.Name);
        _=Bag(frames);_=SharedCargo(frames);
    }else if(!JsonNode.DeepEquals(beforeGlobals,World())||!JsonNode.DeepEquals(a,Physical(role.Id))||!JsonNode.DeepEquals(b,Physical(sibling.Id)))
        throw new InvalidOperationException("Source rejection modified records "+spec.Name);
    CheckFixed(spec,World(),Physical(role.Id),Physical(sibling.Id),Physical(foreign.Id),beforeGlobals,other);
    byte[][] reselectFrames=[];object? afterReselect=null;
    if(spec.Reselect){
        await Call(game,s,stream,7,[]);
        reselectFrames=await Enter(game,s,stream,1-spec.Select);
        if(!SharedCargo(reselectFrames)[16..].SequenceEqual(SharedCargo(frames)[16..]))
            throw new InvalidOperationException("Source sibling C4 shared capacity differs");
        afterReselect=Snapshot();
        CheckFixed(spec,World(),Physical(role.Id),Physical(sibling.Id),Physical(foreign.Id),beforeGlobals,other);
    }
    cases.Add(new{spec.Name,Opcode=spec.Opcode,spec.AliasSlot,spec.Select,spec.Dungeon,spec.Stale,spec.Repeat,spec.Fault,spec.Expected,
        Body=spec.Body??[],Now=now,Initial=initial,Roster=roster,SelectedFrames=selectFrames,ExternalBefore=externalBefore,First=first,Before=before,After=after,Frames=frames,ReselectFrames=reselectFrames,AfterReselect=afterReselect});
    s.Stream=null;unregister.Invoke(game,[s]);
}
var transport=new List<object>();
foreach(ushort op in new ushort[]{305,306})
foreach(int fail in new int[]{0,1,2,-1}){
    bool reject=fail==-1;int failIndex=reject?0:fail;
    var spec=new Spec($"transport-{op}-{fail}",op,Gold:reject?0:op==305?100000:2000000,Capacity:op==305?0:1);
    Seed(spec);var source=new CharStore(cfg,log,dir);CheckAlias(source,spec);
    var game=new GameServer(cfg,source,log,new AuthPending());using var entry=new MemoryStream();var s=Session(source,entry);
    await Call(game,s,entry,8,[]);await Enter(game,s,entry,0);long now=DateTimeOffset.UtcNow.ToUnixTimeSeconds();
    var before=Snapshot();var beforeGlobals=World();var beforeForeign=Physical(foreign.Id);long revision=Revision();
    var checkpoints=new List<object>();
    using var faulty=new LegacyFaultStream(failIndex,()=>checkpoints.Add(new{State=Snapshot(),Selected=s.Selected!.StateJson,Token=s.Selected!.FixedMaterialRevision}));
    s.Stream=faulty;bool thrown=false;
    try{await(Task)dispatch.Invoke(game,[faulty,s,"legacy-capacity-transport",op,Array.Empty<byte>()])!;}catch(IOException){thrown=true;}
    if(!thrown||!s.TransportFailed||faulty.CanWrite||faulty.Attempts!=failIndex+1||Revision()!=revision+(reject?0:1))
        throw new InvalidOperationException("Source transport prefix/commit "+spec.Name);
    var after=Snapshot();CheckFixed(spec,World(),Physical(role.Id),Physical(sibling.Id),Physical(foreign.Id),beforeGlobals,beforeForeign);
    var direct=typeof(GameServer).GetMethod("SendAsync",Private)!;bool closed=false;
    try{await(Task)direct.Invoke(game,[faulty,s,(byte)1,op,new byte[]{1},"closed-after-fault",false])!;}catch(IOException){closed=true;}
    if(!closed||faulty.Attempts!=failIndex+1)throw new InvalidOperationException("Source next direct after transport fail "+spec.Name);
    var frames=await ReadFrames(faulty.ToArray());if(frames.Length!=failIndex)throw new InvalidOperationException("Source prefix count "+spec.Name);
    transport.Add(new{spec.Name,Opcode=op,Now=now,FaultIndex=failIndex,Before=before,After=after,Checkpoints=checkpoints,Frames=frames,Attempts=faulty.Attempts});
    s.Stream=null;unregister.Invoke(game,[s]);
}
var protectedCases=new List<object>();
foreach(int capacity in new[]{16,24}){
    var spec=new Spec($"protected-material-{capacity}",306,Gold:0,Capacity:capacity,Cubes:5000);
    Seed(spec);var source=new CharStore(cfg,log,dir);CheckAlias(source,spec);
    var game=new GameServer(cfg,source,log,new AuthPending());using var stream=new MemoryStream();var s=Session(source,stream);
    var initial=Snapshot();long now=DateTimeOffset.UtcNow.ToUnixTimeSeconds();
    await Call(game,s,stream,8,[]);var select=await Enter(game,s,stream,0);
    var before=Snapshot();var beforeGlobals=World();var beforeForeign=Physical(foreign.Id);long rev=Revision();
    var frames=await Call(game,s,stream,306,[]);
    if(!Success(frames,306)||Revision()!=rev+1||World()["AccountCargoCapacity"]![owner]!.GetValue<int>()!=capacity+8)
        throw new InvalidOperationException("Actual source isolated material stage must remain explicitly unsupported in Rust");
    CheckFixed(spec,World(),Physical(role.Id),Physical(sibling.Id),Physical(foreign.Id),beforeGlobals,beforeForeign,spent:4000);
    protectedCases.Add(new{spec.Name,spec.Capacity,Now=now,Initial=initial,SelectedFrames=select,Before=before,After=Snapshot(),SourceFrames=frames});
    s.Stream=null;unregister.Invoke(game,[s]);
}
var concurrent=new List<object>();
foreach(ushort op in new ushort[]{305,306}){
    var spec=new Spec($"concurrent-{op}",op,Gold:op==305?100000:2000000,Capacity:op==305?0:1);
    Seed(spec);var source=new CharStore(cfg,log,dir);CheckAlias(source,spec);
    var game=new GameServer(cfg,source,log,new AuthPending());using var a=new MemoryStream();using var b=new MemoryStream();
    var first=Session(source,a);var second=Session(source,b);var initial=Snapshot();long now=DateTimeOffset.UtcNow.ToUnixTimeSeconds();
    await Call(game,first,a,8,[]);await Enter(game,first,a,0);
    await Call(game,second,b,8,[]);await Enter(game,second,b,1);
    if(!(bool)current.Invoke(game,[first])!||!(bool)current.Invoke(game,[second])!)throw new InvalidOperationException("Two current source roles required");
    var before=Snapshot();var beforeGlobals=World();var beforeForeign=Physical(foreign.Id);long rev=Revision();
    a.SetLength(0);a.Position=0;b.SetLength(0);b.Position=0;
    using var barrier=new Barrier(2);
    async Task<byte[][]> Compete(GameSession s,MemoryStream stream){barrier.SignalAndWait();return await Call(game,s,stream,op,[]);}
    var frames=await Task.WhenAll(Task.Run(()=>Compete(first,a)),Task.Run(()=>Compete(second,b)));
    var winner=Array.FindIndex(frames,r=>Success(r,op));
    if(winner<0||frames[winner].Length!=3||frames[1-winner].Length!=1||!frames[1-winner][0][16..].SequenceEqual(Packets.Fail(20))||
        Revision()!=rev+1||Money(Physical(role.Id))+Money(Physical(sibling.Id))!=spec.Gold)
        throw new InvalidOperationException("Source dual current-role single shared commit");
    CheckFixed(spec,World(),Physical(role.Id),Physical(sibling.Id),Physical(foreign.Id),beforeGlobals,beforeForeign);
    concurrent.Add(new{spec.Name,Opcode=op,Now=now,Charge=spec.Gold,Capacity=op==305?1:8,Initial=initial,Before=before,After=Snapshot(),Winner=winner,WinnerFrames=frames[winner],LoserFrames=frames[1-winner]});
    first.Stream=null;unregister.Invoke(game,[first]);second.Stream=null;unregister.Invoke(game,[second]);
}
File.WriteAllBytes(output,JsonSerializer.SerializeToUtf8Bytes(new{Accounts=accounts,Cases=cases,Transport=transport,ProtectedMaterial=protectedCases,Concurrent=concurrent}));
Console.WriteLine($"CSHARP_LEGACY_GOLD_CAPACITY_SOURCE_PASS cases={cases.Count} transport={transport.Count} concurrent={concurrent.Count} protected_material_source_positive={protectedCases.Count}");
sealed record Spec(string Name,ushort Opcode,int Level=60,int Gold=100000,int Capacity=0,int AliasSlot=121,int Cubes=10,int Select=0,
    bool Expected=false,bool Fault=false,byte[]? Body=null,bool Dungeon=false,bool Repeat=false,bool Stale=false,bool Reselect=false,bool RawCargo=false);
sealed class LegacyFaultStream(int failAfter,Action observe):MemoryStream{
    public int Attempts;
    public override ValueTask WriteAsync(ReadOnlyMemory<byte> buffer,CancellationToken token=default){
        observe();int attempt=Attempts++;
        if(attempt==failAfter)throw new IOException("Actual source legacy transport fault");
        return base.WriteAsync(buffer,token);
    }
}
