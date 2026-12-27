using System.Reflection;
using System.Text;
using System.Text.Json;
using System.Text.Json.Nodes;
using FreshRoot;
using MySqlConnector;
const BindingFlags Private=BindingFlags.Instance|BindingFlags.NonPublic;
if(args.Length!=1)throw new ArgumentException("Explicit output path");
Encoding.RegisterProvider(CodePagesEncodingProvider.Instance);
var path=Path.GetFullPath(args[0]);Directory.CreateDirectory(Path.GetDirectoryName(path)!);
var connection=Environment.GetEnvironmentVariable("CN100_MYSQL_CONNECTION")!;
var cfgCheck=new MySqlConnectionStringBuilder(connection);
if(cfgCheck.Server!="127.0.0.1"||cfgCheck.Port!=33360||cfgCheck.UserID!="cn100_audit"||
    !cfgCheck.Database.StartsWith("dnf100_cargo_source_")||
    cfgCheck.Database.Length<="dnf100_cargo_source_".Length||
    !cfgCheck.Database["dnf100_cargo_source_".Length..].All(char.IsAsciiDigit))
    throw new InvalidOperationException("Dedicated account cargo source schema required");
var cfg=new AppConfig();CharStore.InitializeMySql(cfg);
var log=new FileLog(Path.Combine(Path.GetDirectoryName(path)!,"source-log"));
var dir=Path.Combine(Path.GetDirectoryName(path)!,"source-world");
var seed=new CharStore(cfg,log,dir);
const string owner="cargo_legacy_test";
if(seed.Counts()!=(0,0)||!seed.CreateAccount(owner,"cargo-legacy-password"))throw new InvalidOperationException("Fresh isolated schema required");
var role=seed.CreateCharacter(owner,"旧档金币仓库",0,0,0)!;
var sibling=seed.CreateCharacter(owner,"旧档另一角色",0,1,0)!;
using var sql=new MySqlConnection(connection);sql.Open();
JsonNode Read(string command){using var q=new MySqlCommand(command,sql);return JsonNode.Parse((string)q.ExecuteScalar()!)!;}
JsonNode Physical(int id)=>Read("SELECT snapshot_json FROM cn100_characters WHERE character_id="+id);
long Revision(){using var cmd=new MySqlCommand("SELECT revision FROM cn100_world WHERE singleton=1",sql);return Convert.ToInt64(cmd.ExecuteScalar());}
JsonNode World()=>Read("SELECT globals_json FROM cn100_world WHERE singleton=1");
JsonObject State(JsonNode row)=>JsonNode.Parse(row["StateJson"]!.GetValue<string>())!.AsObject();
void WriteRole(int id,JsonNode row){using var q=new MySqlCommand("UPDATE cn100_characters SET snapshot_json=@row WHERE character_id=@id",sql);q.Parameters.AddWithValue("row",row.ToJsonString());q.Parameters.AddWithValue("id",id);q.ExecuteNonQuery();}
var baseRole=Physical(role.Id);var baseSibling=Physical(sibling.Id);var baseline=World();long baseRev=Revision();
void OldRole(int id,bool isAlias,int aliasSlot){
    var row=(id==role.Id?baseRole:baseSibling).DeepClone();var state=State(row);
    row["Level"]=60;state["level"]=60;state["gold"]=100000;state["tutorial_finished"]=true;
    if(isAlias&&aliasSlot==176)state["inventory_expansion_stage"]=3;
    var inv=state["inventory"]!.AsArray();
    for(int i=inv.Count-1;i>=0;i--)if(inv[i]![0]!.GetValue<int>()==aliasSlot||inv[i]![0]!.GetValue<int>()==367)inv.RemoveAt(i);
    inv.Add(new JsonArray(367,3037,isAlias?10:2));
    if(isAlias)inv.Add(new JsonArray(aliasSlot,3262,7));
    row["StateJson"]=state.ToJsonString();WriteRole(id,row);
}
long Amount(JsonNode row,int slot,long item)=>State(row)["inventory"]!.AsArray().Where(i=>i![0]!.GetValue<int>()==slot&&i[1]!.GetValue<long>()==item).Sum(i=>i![2]!.GetValue<long>());
var dispatch=typeof(GameServer).GetMethod("DispatchAsync",Private)!;var current=typeof(GameServer).GetMethod("CurrentPlayer",Private)!;var unregister=typeof(GameServer).GetMethod("UnregisterOnline",Private)!;
var cases=new List<object>();var account=Read("SELECT snapshot_json FROM cn100_accounts WHERE account_id='cargo_legacy_test'");
foreach(int aliasSlot in new[]{121,176}){
    OldRole(role.Id,true,aliasSlot);OldRole(sibling.Id,false,aliasSlot);
    var globals=baseline.DeepClone().AsObject();globals["AccountFixedMaterials"]?.AsObject().Remove(owner);globals["AccountFixedMaterialBlocks"]?.AsObject().Remove(owner);
    using(var q=new MySqlCommand("UPDATE cn100_world SET revision=@rev,globals_json=@root WHERE singleton=1",sql)){
        q.Parameters.AddWithValue("rev",baseRev);q.Parameters.AddWithValue("root",globals.ToJsonString());q.ExecuteNonQuery();
    }
    using(var q=new MySqlCommand("DELETE FROM cn100_documents",sql))q.ExecuteNonQuery();
    var source=new CharStore(cfg,log,dir);
    if(!CharStore.LegacyGoldCube(3262,aliasSlot)||!CharStore.AllowedBagPosition(source.FindCharacter(role.Id)!,3262,aliasSlot))
        throw new InvalidOperationException("Not a real legacy alias "+aliasSlot);
    var initial=new{Revision=Revision(),Globals=World(),Role=Physical(role.Id),Sibling=Physical(sibling.Id)};
    if(initial.Globals["AccountFixedMaterials"]?[owner]!=null||
        initial.Globals["AccountFixedMaterialBlocks"]?[owner]?.GetValue<string>()!="legacy or misplaced fixed material")
        throw new InvalidOperationException("Source did not document the real block "+aliasSlot);
    var game=new GameServer(cfg,source,log,new AuthPending());using var stream=new MemoryStream();
    var session=new GameSession{Authed=true,Account=owner,Roster=source.ListCharacters(owner),Phase="Roster",Stream=stream,GamePort=10019,Perks=SoloPerks.Legacy,IsLoopback=true};
    async Task<byte[][]> Call(ushort op,byte[] body){
        stream.SetLength(0);stream.Position=0;await(Task)dispatch.Invoke(game,[stream,session,"alias-selection-source",op,body])!;
        stream.Position=0;var frames=new List<byte[]>();while(stream.Position<stream.Length)frames.Add(await Wire.ReadServerFrameAsync(stream,CancellationToken.None));return frames.ToArray();
    }
    long rosterNow=DateTimeOffset.UtcNow.ToUnixTimeSeconds();
    var rosterFrames=await Call(8,[]);
    if(rosterFrames.Count(p=>p[0]==0&&BitConverter.ToUInt16(p,1)==173)!=1||session.NativeOptionsAccount!=owner)
        throw new InvalidOperationException("Actual source C8 must publish account options before C4");
    var afterRoster=new{Revision=Revision(),Globals=World(),Role=Physical(role.Id),Sibling=Physical(sibling.Id)};
    var selections=new List<object>();
    foreach(int slot in new[]{0,1}){
        if(slot==1)await Call(7,[]);
        long now=DateTimeOffset.UtcNow.ToUnixTimeSeconds();
        var before=new{Revision=Revision(),Globals=World(),Role=Physical(role.Id),Sibling=Physical(sibling.Id)};
        var frames=await Call(4,[(byte)slot,0]);
        if(!(bool)current.Invoke(game,[session])!||session.Phase!="Town"||session.Selected!.Id!=(slot==0?role.Id:sibling.Id))
            throw new InvalidOperationException("Source original C4 alias selection failed "+aliasSlot+":"+slot);
        if(session.Selected.FixedMaterialRevision!=null)throw new InvalidOperationException("Blocked source unexpectedly gave pooled hidden revision");
        var after=new{Revision=Revision(),Globals=World(),Role=Physical(role.Id),Sibling=Physical(sibling.Id)};
        if(Amount(after.Role,367,3037)!=10||Amount(after.Role,aliasSlot,3262)!=7||Amount(after.Sibling,367,3037)!=2||Amount(after.Sibling,aliasSlot,3262)!=0||
            after.Globals["AccountFixedMaterials"]?[owner]!=null||
            !JsonNode.DeepEquals(initial.Globals["AccountFixedMaterialBlocks"],after.Globals["AccountFixedMaterialBlocks"]))
            throw new InvalidOperationException("Source C4 must retain isolated legacy assets "+aliasSlot+":"+slot);
        var bag=frames.Where(p=>p[0]==0&&BitConverter.ToUInt16(p,1)==13&&p.Length>16&&p[16]==0).ToArray();
        if(bag.Length!=1)throw new InvalidOperationException("Source C4 main inventory missing");
        selections.Add(new{Slot=slot,Now=now,Before=before,After=after,Frames=frames,Bag=bag[0]});
    }
    session.Stream=null;unregister.Invoke(game,[session]);
    cases.Add(new{AliasSlot=aliasSlot,Initial=initial,RosterNow=rosterNow,RosterFrames=rosterFrames,AfterRoster=afterRoster,Selections=selections});
}
File.WriteAllBytes(path,JsonSerializer.SerializeToUtf8Bytes(new{Account=account,Cases=cases}));
Console.WriteLine($"CSHARP_LEGACY_ALIAS_SELECTION_SOURCE_PASS cases={cases.Count} selects={cases.Count*2}");
