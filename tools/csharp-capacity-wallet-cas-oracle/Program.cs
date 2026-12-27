using System.Reflection;
using System.Text;
using System.Text.Json;
using System.Text.Json.Nodes;
using FreshRoot;
using MySqlConnector;

const BindingFlags Hidden=BindingFlags.Instance|BindingFlags.NonPublic;
if(args.Length!=1)throw new InvalidOperationException("Explicit isolated output required");
Encoding.RegisterProvider(CodePagesEncodingProvider.Instance);
var output=Path.GetFullPath(args[0]);Directory.CreateDirectory(Path.GetDirectoryName(output)!);
var connection=Environment.GetEnvironmentVariable("CN100_MYSQL_CONNECTION")!;
var options=new MySqlConnectionStringBuilder(connection);
if(options.Server!="127.0.0.1"||options.Port!=33360||options.UserID!="cn100_audit"||
    !options.Database.StartsWith("dnf100_capacity_wallet_cas_source_")||
    !options.Database["dnf100_capacity_wallet_cas_source_".Length..].All(char.IsAsciiDigit))
    throw new InvalidOperationException("Dedicated capacity wallet source schema required");
var config=new AppConfig();CharStore.InitializeMySql(config);
var log=new FileLog(Path.Combine(Path.GetDirectoryName(output)!,"source-log"));
var dir=Path.Combine(Path.GetDirectoryName(output)!,"source-world");
var seed=new CharStore(config,log,dir);
const string owner="capacity_wallet",foreignOwner="wallet_foreign",password="capacity-wallet-only";
if(seed.Counts()!=(0,0)||!seed.CreateAccount(owner,password)||!seed.CreateAccount(foreignOwner,"capacity-foreign-only"))
    throw new InvalidOperationException("Empty source schema required");
var role=seed.CreateCharacter(owner,"材料仓库钱包",0,0,0)!;var sibling=seed.CreateCharacter(owner,"同账号另角色",0,1,0)!;
var foreign=seed.CreateCharacter(foreignOwner,"外账号角色一",0,0,0)!;var other=seed.CreateCharacter(foreignOwner,"外账号角色二",0,1,0)!;
using var sql=new MySqlConnection(connection);sql.Open();
void Exec(string command){using var q=new MySqlCommand(command,sql);q.ExecuteNonQuery();}
string Scalar(string command){using var q=new MySqlCommand(command,sql);return (string)q.ExecuteScalar()!;}
string[] Rows(string command){using var q=new MySqlCommand(command,sql);using var rr=q.ExecuteReader();var rows=new List<string>();while(rr.Read())rows.Add(rr.GetString(0));return rows.ToArray();}
Physical Capture(){
    var accounts=Rows("SELECT snapshot_json FROM cn100_accounts ORDER BY ordinal_value,account_id");
    var chars=Rows("SELECT snapshot_json FROM cn100_characters ORDER BY ordinal_value,character_id");
    var docs=new List<PhysicalDocument>();
    using(var q=new MySqlCommand("SELECT document_key,revision,payload FROM cn100_documents ORDER BY document_key",sql))
    using(var rr=q.ExecuteReader()){while(rr.Read())docs.Add(new(rr.GetString(0),rr.GetInt64(1),rr.GetString(2)));}
    using var world=new MySqlCommand("SELECT revision,globals_json FROM cn100_world WHERE singleton=1",sql);using var w=world.ExecuteReader();
    if(!w.Read())throw new InvalidOperationException("Source physical world missing");
    return new(w.GetInt64(0),w.GetString(1),accounts,chars,docs.ToArray());
}
JsonNode Record(Physical p,int id)=>p.Characters.Select(v=>JsonNode.Parse(v)!).Single(v=>v["Id"]!.GetValue<int>()==id);
JsonObject State(JsonNode row)=>JsonNode.Parse(row["StateJson"]!.GetValue<string>())!.AsObject();
JsonObject Global(Physical p)=>JsonNode.Parse(p.Globals)!.AsObject();
int Cera(JsonNode row)=>State(row)["cera"]?.GetValue<int>()??0;
int Gold(JsonNode row)=>State(row)["gold"]?.GetValue<int>()??0;
long Cube(Physical p,string account)=>Global(p)["AccountFixedMaterials"]![account]!["Counts"]![4]!.GetValue<long>();
long Capacity(Physical p)=>Global(p)["AccountCargoCapacity"]![owner]!.GetValue<long>();
long PoolVersion(Physical p)=>Global(p)["AccountFixedMaterials"]![owner]!["Revision"]!.GetValue<long>();
void WriteRole(JsonNode row){using var q=new MySqlCommand("UPDATE cn100_characters SET snapshot_json=@raw WHERE character_id=@id",sql);q.Parameters.AddWithValue("raw",row.ToJsonString());q.Parameters.AddWithValue("id",row["Id"]!.GetValue<int>());q.ExecuteNonQuery();}
void WriteWorld(JsonNode globals,long revision){
    using var q=new MySqlCommand("UPDATE cn100_world SET revision=@rev,globals_json=@raw WHERE singleton=1",sql);
    q.Parameters.AddWithValue("rev",revision);q.Parameters.AddWithValue("raw",globals.ToJsonString());q.ExecuteNonQuery();
}
var first=Capture();var globals=Global(first);
globals["AccountFixedMaterials"]??=new JsonObject();
globals["AccountFixedMaterials"]![owner]=new JsonObject{["Version"]=1,["Revision"]=7,["Counts"]=new JsonArray(0,0,0,0,5000,0,0,0,0,0,0,0)};
globals["AccountFixedMaterials"]![foreignOwner]=new JsonObject{["Version"]=1,["Revision"]=2,["Counts"]=new JsonArray(0,0,0,0,20,0,0,0,0,0,0,0)};
globals["AccountCera"]??=new JsonObject();globals["AccountCera"]![owner]=300;globals["AccountCera"]![foreignOwner]=12;
globals["AccountCargoCapacity"]??=new JsonObject();globals["AccountCargoCapacity"]![owner]=16;globals["AccountCargoCapacity"]![foreignOwner]=8;
WriteWorld(globals,first.Revision);
foreach(var r in new[]{role,sibling,foreign,other}){
    var raw=Record(first,r.Id);var state=State(raw);raw["Level"]=60;state["level"]=60;state["gold"]=123456;state["cera"]=r.AccountId==owner?300:12;state["tutorial_finished"]=true;
    state["exp"]=CharStore.TotalExpForLevel(60);state["accepted_quests"]=new JsonArray();state["completed_quests"]=new JsonArray();
    state["inventory"]=new JsonArray(new JsonArray(65,6002,3));raw["StateJson"]=state.ToJsonString();WriteRole(raw);
}
var dispatch=typeof(GameServer).GetMethod("DispatchAsync",Hidden)!;var current=typeof(GameServer).GetMethod("CurrentPlayer",Hidden)!;var unregister=typeof(GameServer).GetMethod("UnregisterOnline",Hidden)!;
bool Packet(byte[] frame,byte cls,ushort opcode)=>frame[0]==cls&&BitConverter.ToUInt16(frame,1)==opcode;
bool Success(byte[][] frames,ushort opcode)=>frames.Any(f=>Packet(f,1,opcode)&&f[16]==1);
GameSession Session(CharStore source,MemoryStream stream,string account)=>new(){Authed=true,Account=account,Roster=source.ListCharacters(account),Phase="CharacterList",Stream=stream,GamePort=10019,Perks=SoloPerks.Legacy,IsLoopback=true};
async Task<byte[][]> Call(GameServer game,GameSession session,MemoryStream stream,ushort op,byte[] body){
    stream.SetLength(0);stream.Position=0;await(Task)dispatch.Invoke(game,[stream,session,"capacity-wallet-source",op,body])!;
    stream.Position=0;var frames=new List<byte[]>();while(stream.Position<stream.Length)frames.Add(await Wire.ReadServerFrameAsync(stream,CancellationToken.None));return frames.ToArray();
}
async Task<byte[][]> Select(GameServer game,GameSession session,MemoryStream stream,int slot){
    await Call(game,session,stream,8,[]);var frames=await Call(game,session,stream,4,[(byte)slot,0]);
    if(!Success(frames,4)||!(bool)current.Invoke(game,[session])!||session.Phase!="Town")throw new InvalidOperationException("Source real C4 select failed");
    return frames;
}
var warmStore=new CharStore(config,log,dir);var warmGame=new GameServer(config,warmStore,log,new AuthPending());
foreach(var r in new[]{role,sibling,foreign,other}){
    using var stream=new MemoryStream();var session=Session(warmStore,stream,r.AccountId);
    await Select(warmGame,session,stream,r.Slot);
    await Call(warmGame,session,stream,7,[]);session.Stream=null;unregister.Invoke(warmGame,[session]);
}
var warm=Capture();
if(Cube(warm,owner)!=5000||Global(warm)["AccountCera"]![owner]!.GetValue<int>()!=300)throw new InvalidOperationException("Source warm original assets");
void Restore(Spec spec){
    var root=Global(warm);root["AccountCargoCapacity"]![owner]=spec.Capacity;
    root["AccountFixedMaterials"]![owner]!["Counts"]![4]=spec.Cubes;
    root["AccountFixedMaterials"]![owner]!["Revision"]=7;
    if(spec.OwnerWallet is null)root["AccountCera"]!.AsObject().Remove(owner);else root["AccountCera"]![owner]=spec.OwnerWallet.Value;
    if(spec.ForeignWallet is null)root["AccountCera"]!.AsObject().Remove(foreignOwner);else root["AccountCera"]![foreignOwner]=spec.ForeignWallet.Value;
    WriteWorld(root,warm.Revision);
    var roles=new[]{(role.Id,spec.First),(sibling.Id,spec.Second),(foreign.Id,spec.Third),(other.Id,spec.Fourth)};
    foreach(var (id,cera) in roles){var raw=Record(warm,id);var state=State(raw);state["cera"]=cera;if(id==role.Id)state["gold"]=spec.Gold;
        if(spec.Locked&&id==role.Id){
            var locks=(state["inventory_locks"] as JsonObject)??new JsonObject();
            if(state["inventory_locks"]==null)state["inventory_locks"]=locks;
            locks["367"]=true;
        }
        raw["StateJson"]=state.ToJsonString();WriteRole(raw);
    }
    Exec("DELETE FROM cn100_documents");
    foreach(var d in warm.Documents){
        using var q=new MySqlCommand("INSERT INTO cn100_documents(document_key,revision,payload) VALUES(@k,@r,@p)",sql);
        q.Parameters.AddWithValue("k",d.Key);q.Parameters.AddWithValue("r",d.Revision);q.Parameters.AddWithValue("p",d.Raw);q.ExecuteNonQuery();
    }
}
bool RawSame(Physical a,Physical b)=>a.Revision==b.Revision&&a.Globals==b.Globals&&a.Accounts.SequenceEqual(b.Accounts)&&a.Characters.SequenceEqual(b.Characters)&&a.Documents.SequenceEqual(b.Documents);
void FixedPhysical(Physical p){
    foreach(var raw in p.Characters){
        var inv=State(JsonNode.Parse(raw)!)["inventory"]?.AsArray();
        if(inv!=null&&inv.Any(v=>v![0]!.GetValue<int>() is >=363 and <=374))throw new InvalidOperationException("Source duplicated persisted fixed material");
    }
}
void ValidWallet(Physical p,int expectedOwner,int expectedForeign){
    var g=Global(p);
    if(g["AccountCera"]?[owner]?.GetValue<int>()!=expectedOwner||g["AccountCera"]?[foreignOwner]?.GetValue<int>()!=expectedForeign||
        Cera(Record(p,role.Id))!=expectedOwner||Cera(Record(p,sibling.Id))!=expectedOwner||
        Cera(Record(p,foreign.Id))!=expectedForeign||Cera(Record(p,other.Id))!=expectedForeign)
        throw new InvalidOperationException("Source original no-Cera-delta commit did not reconcile wallets");
}
Exec("CREATE TABLE capacity_wallet_probe(n BIGINT NOT NULL) ENGINE=MyISAM");Exec("INSERT INTO capacity_wallet_probe VALUES(0)");
void OnFault(){Exec("UPDATE capacity_wallet_probe SET n=0");Exec("CREATE TRIGGER capacity_wallet_fault BEFORE UPDATE ON cn100_world FOR EACH ROW BEGIN UPDATE capacity_wallet_probe SET n=n+1; SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='capacity wallet actual SQL failure'; END");}
int OffFault(){Exec("DROP TRIGGER capacity_wallet_fault");using var q=new MySqlCommand("SELECT n FROM capacity_wallet_probe",sql);return Convert.ToInt32(q.ExecuteScalar());}
var specs=new[]{
    new Spec("canonical-16",16,5000,300,300,300,12,12,12),
    new Spec("canonical-24",24,4000,300,300,300,12,12,12),
    new Spec("owner-wallet-missing-16",16,5000,null,101,202,12,12,12),
    new Spec("owner-wallet-divergent-24",24,4000,333,77,88,12,12,12),
    new Spec("foreign-wallet-missing-16",16,5000,300,300,300,null,5,7),
    new Spec("foreign-wallet-divergent-24",24,4000,300,300,300,44,5,7),
    new Spec("owner-wallet-missing-rollback",16,5000,null,101,202,12,12,12,Fault:true),
    new Spec("foreign-wallet-missing-rollback",24,4000,300,300,300,null,5,7,Fault:true),
    new Spec("insufficient-material-no-write",16,3999,300,300,300,12,12,12,Fault:true),
    new Spec("gold-create-owner-wallet-missing",0,5000,null,101,202,12,12,12,Opcode:305,Gold:100000),
    new Spec("gold-upgrade-foreign-wallet-divergent",1,4000,300,300,300,44,5,7,Gold:2000000),
    new Spec("gold-create-owner-wallet-divergent-rollback",0,5000,333,77,88,null,5,7,Fault:true,Opcode:305,Gold:100000),
    new Spec("blocked-fixed-lock-conflicting-pool",16,5000,300,300,300,12,12,12,Blocked:true,Locked:true)
};
var cases=new List<object>();
foreach(var spec in specs){
    Restore(spec);var source=new CharStore(config,log,dir);var game=new GameServer(config,source,log,new AuthPending());
    var initial=Capture();var logical=new[]{CharStore.GetCera(source.FindCharacter(role.Id)!),CharStore.GetCera(source.FindCharacter(sibling.Id)!),CharStore.GetCera(source.FindCharacter(foreign.Id)!),CharStore.GetCera(source.FindCharacter(other.Id)!)};
    int expectedOwner=spec.OwnerWallet??spec.First+spec.Second,expectedForeign=spec.ForeignWallet??spec.Third+spec.Fourth;
    if(!logical.SequenceEqual(new[]{expectedOwner,expectedOwner,expectedForeign,expectedForeign}))throw new InvalidOperationException("Source original logical wallet "+spec.Name);
    if(spec.Blocked!=(Global(initial)["AccountFixedMaterialBlocks"]?[owner]!=null))throw new InvalidOperationException("Source fixed authority block classification "+spec.Name);
    using var stream=new MemoryStream();var session=Session(source,stream,owner);
    var select=await Select(game,session,stream,0);var before=Capture();
    long now=DateTimeOffset.UtcNow.ToUnixTimeSeconds();
    int materialCost=spec.Opcode==306&&(spec.Capacity is 16 or 24)?4000:0;
    int goldCost=spec.Opcode==305?100000:spec.Capacity==1?2000000:0;
    int target=spec.Opcode==305?1:spec.Capacity==1?8:spec.Capacity+8;
    if(spec.Fault)OnFault();
    byte[][] firstFrames;int attempts=-1;
    try{firstFrames=await Call(game,session,stream,spec.Opcode,[]);}finally{if(spec.Fault)attempts=OffFault();}
    var afterFirst=Capture();
    bool can=spec.Cubes>=materialCost&&spec.Gold>=goldCost&&!spec.Blocked;
    bool expected=can&&!spec.Fault;
    if(Success(firstFrames,spec.Opcode)!=expected||firstFrames.Length!=(expected?3:1))throw new InvalidOperationException("Source first C306 "+spec.Name);
    if(spec.Fault&&attempts!=(can?1:0))throw new InvalidOperationException("Source actual material write attempt "+spec.Name);
    if(!expected&&!RawSame(before,afterFirst))throw new InvalidOperationException("Source failure changed raw world "+spec.Name);
    byte[][] retry=[];var after=afterFirst;
    if(spec.Fault&&can){retry=await Call(game,session,stream,spec.Opcode,[]);after=Capture();if(!Success(retry,spec.Opcode)||retry.Length!=3)throw new InvalidOperationException("Actual source retry failed "+spec.Name);}
    if(can){
        if(Capacity(after)!=target||Cube(after,owner)!=spec.Cubes-materialCost||PoolVersion(after)!=PoolVersion(before)+(materialCost>0?1:0)||
            Cube(after,foreignOwner)!=20||after.Revision!=before.Revision+1)throw new InvalidOperationException("Source material debit/capacity/authority "+spec.Name);
        if(Gold(Record(after,role.Id))!=Gold(Record(before,role.Id))-goldCost||Gold(Record(after,sibling.Id))!=Gold(Record(before,sibling.Id))||Gold(Record(after,foreign.Id))!=Gold(Record(before,foreign.Id))||Gold(Record(after,other.Id))!=Gold(Record(before,other.Id)))throw new InvalidOperationException("Source exact independent gold charge");
        ValidWallet(after,expectedOwner,expectedForeign);FixedPhysical(after);
    }else{
        if(Cube(after,owner)!=spec.Cubes||Capacity(after)!=spec.Capacity)throw new InvalidOperationException("Source blocked/insufficient asset change "+spec.Name);
    }
    byte[][] repeat=[];var afterRepeat=after;
    if(can){repeat=await Call(game,session,stream,spec.Opcode,[]);afterRepeat=Capture();if(Success(repeat,spec.Opcode)||!RawSame(after,afterRepeat))throw new InvalidOperationException("Source repeat extra material spend "+spec.Name);}
    await Call(game,session,stream,7,[]);session.Stream=null;unregister.Invoke(game,[session]);
    var next=Session(source,stream,owner);byte[][] siblingFrames=await Select(game,next,stream,1);var final=Capture();
    if(can&&(!siblingFrames.Any(f=>Packet(f,0,13)&&f[16]==12)||Cube(final,owner)!=spec.Cubes-materialCost||Capacity(final)!=target))throw new InvalidOperationException("Source sibling physical visibility "+spec.Name);
    next.Stream=null;unregister.Invoke(game,[next]);
    cases.Add(new{spec.Name,spec.Opcode,spec.Capacity,spec.Cubes,spec.Gold,spec.Fault,spec.Blocked,MaterialCost=materialCost,GoldCost=goldCost,TargetCapacity=target,Expected=expected,Can=can,Attempts=attempts,Now=now,LogicalCera=logical,Initial=initial,Selected=before,AfterFirst=afterFirst,After=after,AfterRepeat=afterRepeat,Final=final,SelectFrames=select,Frames=firstFrames,RetryFrames=retry,RepeatFrames=repeat,SiblingFrames=siblingFrames,OwnerWallet=expectedOwner,ForeignWallet=expectedForeign});
    Console.WriteLine($"SOURCE_CAPACITY_WALLET_OBSERVED name={spec.Name} c4_revision_delta={before.Revision-initial.Revision} capacity_after={Capacity(after)} cubes_after={Cube(after,owner)} owner_wallet_before={Global(before)["AccountCera"]?[owner]} foreign_wallet_before={Global(before)["AccountCera"]?[foreignOwner]} owner_wallet_after={Global(after)["AccountCera"]?[owner]} foreign_wallet_after={Global(after)["AccountCera"]?[foreignOwner]} blocked={spec.Blocked}");
}
File.WriteAllBytes(output,JsonSerializer.SerializeToUtf8Bytes(new{Owner=owner,ForeignOwner=foreignOwner,Role=role.Id,Sibling=sibling.Id,Foreign=foreign.Id,Other=other.Id,Cases=cases,Complete=true}));
Console.WriteLine($"CSHARP_CAPACITY_WALLET_CAS_SOURCE_PASS cases={cases.Count} warm_c4=actual physical=actual");
record PhysicalDocument(string Key,long Revision,string Raw);
record Physical(long Revision,string Globals,string[] Accounts,string[] Characters,PhysicalDocument[] Documents);
record Spec(string Name,int Capacity,int Cubes,int? OwnerWallet,int First,int Second,int? ForeignWallet,int Third,int Fourth,bool Fault=false,bool Blocked=false,bool Locked=false,ushort Opcode=306,int Gold=123456);
