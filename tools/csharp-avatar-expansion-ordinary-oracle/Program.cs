using FreshRoot;
using MySqlConnector;
using System.Collections.Concurrent;
using System.Reflection;
using System.Text.Json;
using System.Text.Json.Nodes;
using System.Text.RegularExpressions;
string sourcePhase="metadata";
try
{
System.Text.Encoding.RegisterProvider(System.Text.CodePagesEncodingProvider.Instance);
const BindingFlags Private=BindingFlags.Instance|BindingFlags.NonPublic;
var stackCapacity=typeof(CharStore).GetMethod("StackCapacity",BindingFlags.Static|BindingFlags.NonPublic)!;
var advance=typeof(CharStore).GetMethod("AdvanceAvatarBag",BindingFlags.Static|BindingFlags.NonPublic)!;
var metadata=Enumerable.Range(2683901,15).Select(id=>{
    var offers=CashShopCatalog.Offers.Values.Where(v=>v.Item==id&&v.Count==1&&v.Cera==1980).ToArray();
    long cap=(long)stackCapacity.Invoke(null,[(long)id])!;
    if(offers.Length<1||CharStore.AvatarExpansionTarget(id)!=id-2683900||CharStore.CategoryRange(id)!=(65,120)||
       CharStore.VoucherDays(id)!=0||FestivalSupplies.EventOf(id)!=0||cap!=int.MaxValue)
        throw new InvalidOperationException("Original ordinary old coupon metadata mismatch");
    return new long[]{id,id-2683900,1980,cap};
}).ToArray();
if(args.Length==1&&args[0]=="--metadata"){
    for(int i=0;i<15;i++){
        var before=new JsonObject{["avatar_expansion_stage"]=i,["avatar_inventory"]=new JsonArray(new JsonArray(0,39000,3,101,1,1))};
        if(!(bool)advance.Invoke(null,[before,(long)(2683901+i)])!||before["avatar_expansion_stage"]!.GetValue<int>()!=i+1||
           (bool)advance.Invoke(null,[before,(long)(2683901+i)])!||
           CharStore.AvatarExtraSlots(new CharRow(1,"pure",0,"纯目录",17,0,before.ToJsonString()))!=8*(i+1))
            throw new InvalidOperationException("Actual pure source stage transition mismatch");
    }
    Console.WriteLine("CSHARP_AVATAR_EXPANSION_ORDINARY_PURE_PASS coupons=15 stages=15 base=120");
    return;
}
if(args.Length!=1)throw new ArgumentException("Explicit evidence output");
sourcePhase="environment";
var source=Environment.GetEnvironmentVariable("SOURCE_COMMIT")!;
var rust=Environment.GetEnvironmentVariable("RUST_COMMIT")!;
if(source!="68d38fbd5e2a26e6cbef6a500325a27299ddac1f"||!Regex.IsMatch(rust,"^[a-f0-9]{40}$"))throw new InvalidOperationException("Pinned source and rust commits");
var connection=Environment.GetEnvironmentVariable("CN100_MYSQL_CONNECTION")!;
var options=new MySqlConnectionStringBuilder(connection);
var dbUser=Environment.GetEnvironmentVariable("CN100_DB_USER")??throw new InvalidOperationException("Temporary database identity required");
if(!Regex.IsMatch(dbUser,"^audit_[a-f0-9]{12}$")||options.Server!="127.0.0.1"||options.Port!=33360||options.UserID!=dbUser||
    !Regex.IsMatch(options.Database,"^dnf100_game_source_[0-9]+$"))throw new InvalidOperationException("Dedicated source DB");
var dir=Path.GetDirectoryName(Path.GetFullPath(args[0]))!;Directory.CreateDirectory(dir);
sourcePhase="source-database-initialize";
var config=new AppConfig();CharStore.InitializeMySql(config);
var log=new FileLog(Path.Combine(dir,"source-log"));
var store=new CharStore(config,log,Path.Combine(dir,"source-world"));
sourcePhase="source-account";
var owner=Environment.GetEnvironmentVariable("AVATAR_EXPANSION_ORDINARY_TEST_OWNER")??throw new InvalidOperationException("Temporary game identity required");
var gamePassword=Environment.GetEnvironmentVariable("AVATAR_EXPANSION_ORDINARY_TEST_PASSWORD")??throw new InvalidOperationException("Temporary game credential required");
if(!Regex.IsMatch(owner,"^axo_[a-f0-9]{12}$")||!Regex.IsMatch(gamePassword,"^[a-f0-9]{48}$")||store.Counts()!=(0,0)||!store.CreateAccount(owner,gamePassword))throw new InvalidOperationException("Fresh source DB or temporary credential rejected");
sourcePhase="source-role-create";
var roles=new[]{store.CreateCharacter(owner,"扩栏主角",0,0,0)!,store.CreateCharacter(owner,"扩栏旁角",0,1,0)!};
var commit=typeof(CharStore).GetMethod("CommitCharacterState",Private,null,[typeof(CharRow),typeof(string)],null)!;


sourcePhase="source-database-open";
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


sourcePhase="source-existing-assets";
var seed=store.SetLevel(owner,roles[0].Id,17)!;
var state=JsonNode.Parse(seed.StateJson)!.AsObject();
state["tutorial_finished"]=true;state["accepted_quests"]=new JsonArray();state["completed_quests"]=new JsonArray();
state["avatar_expansion_stage"]=0;
state["avatar_inventory"]=new JsonArray(new JsonArray(0,39000,3,101,1,1),new JsonArray(1,39032,3,102,1,1));
state["avatar_dyes"]=new JsonObject{
    ["0"]=new JsonObject{["Item"]=39000,["Period"]=3,["Started"]=101,["Color"]=24},
    ["1"]=new JsonObject{["Item"]=39032,["Period"]=3,["Started"]=102,["Color"]=16}
};
state["skill_switch_cn"]=new JsonObject{["Skill"]=0,["Parts"]=new JsonArray(new JsonObject{["Target"]=0,["List"]=1,["Slot"]=0,["Item"]=39000,["Mark"]=101,["Period"]=3,["Ability"]=1})};
var bag=new JsonArray();
for(int i=0;i<15;i++)bag.Add(new JsonArray(65+i,2683901+i,i==0?2:1));
bag.Add(new JsonArray(81,2683902,1));
state["inventory"]=bag;state["sort_lock"]=new JsonObject{["66"]=true};
if(commit.Invoke(store,[store.FindCharacter(seed.Id)!,state.ToJsonString()])==null)throw new InvalidOperationException("Source existing old coupons");
GameSession Session(Stream stream)=>new(){Authed=true,Account=owner,Roster=store.ListCharacters(owner),Phase="CharacterList",Stream=stream,Perks=SoloPerks.Legacy,GamePort=10019,IsLoopback=true};
var dispatch=typeof(GameServer).GetMethod("DispatchAsync",Private)!;
async Task<byte[][]> Dispatch(GameServer host,GameSession session,MemoryStream stream,ushort op,byte[] body){
    stream.SetLength(0);stream.Position=0;
    await(Task)dispatch.Invoke(host,[stream,session,"ordinary-avatar-expanded-source",op,body])!;
    using var capture=new MemoryStream(stream.ToArray(),writable:false);
    var frames=new List<byte[]>();while(capture.Position<capture.Length)frames.Add(await Wire.ReadServerFrameAsync(capture,CancellationToken.None));return frames.ToArray();
}
sourcePhase="source-warm-role";
var warmGame=new GameServer(config,store,log,new AuthPending());
using(var warmWire=new MemoryStream()){
    var warm=Session(warmWire);
    for(byte i=0;i<2;i++){var frames=await Dispatch(warmGame,warm,warmWire,4,[i,0]);if(!frames.Any(f=>f[0]==1&&BitConverter.ToUInt16(f,1)==4&&f[16]==1))throw new InvalidOperationException("Source warm role");await Dispatch(warmGame,warm,warmWire,7,[]);}
}
sourcePhase="source-initial-snapshot";
var initial=Snapshot();long now=DateTimeOffset.UtcNow.ToUnixTimeSeconds();
var game=new GameServer(config,store,log,new AuthPending());using var wire=new MemoryStream();var actor=Session(wire);
var steps=new List<object>();int commits=0,redeems=0;
byte[] Use(ushort slot,uint item,uint instance=123)=>[..BitConverter.GetBytes(slot),0,..BitConverter.GetBytes(instance),..BitConverter.GetBytes(item),..new byte[4]];
byte[] Compact(ushort slot,uint item,uint instance=123)=>[..BitConverter.GetBytes(slot),..BitConverter.GetBytes(instance),..BitConverter.GetBytes(item)];
byte[] Move(byte from,ushort first,uint item,byte to,ushort second,uint other,uint count=1){
    var body=new byte[28];body[0]=from;BitConverter.GetBytes(first).CopyTo(body,1);BitConverter.GetBytes(item).CopyTo(body,3);BitConverter.GetBytes(count).CopyTo(body,7);
    body[11]=to;BitConverter.GetBytes(second).CopyTo(body,12);BitConverter.GetBytes(other).CopyTo(body,14);return body;
}
async Task Step(string name,ushort op,byte[] body,bool? saved=null,bool sqlFault=false,bool movement=false){
    sourcePhase=name+"-before";
    var before=Snapshot();var physical=Physical();long rev=Revision();
    var prior=actor.Selected==null?null:store.FindCharacter(actor.Selected.Id);
    int oldWallet=prior==null?0:CharStore.GetCera(prior);
    int oldGold=prior==null?0:CharStore.GetGold(prior);
    ushort oldExtra=prior==null?(ushort)0:CharStore.AvatarExtraSlots(prior);
    sourcePhase=name+"-fault-setup";
    if(sqlFault)Sql("CREATE TRIGGER ordinary_avatar_expand_fault BEFORE UPDATE ON cn100_world FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='isolated old avatar expansion failure'");
    byte[][] frames;
    sourcePhase=name+"-dispatch";
    try{frames=await Dispatch(game,actor,wire,op,body);}finally{if(sqlFault)Sql("DROP TRIGGER ordinary_avatar_expand_fault");}
    sourcePhase=name+"-verify";
    if(saved==true){
        if(Revision()!=rev+1||actor.Selected==null||CharStore.GetCera(actor.Selected)!=oldWallet||CharStore.GetGold(actor.Selected)!=oldGold)
            throw new InvalidOperationException("Source original zero fee/commit "+name);
        commits++;
        if(op==44){
            var current=actor.Selected;redeems++;
            if(CharStore.AvatarExtraSlots(current)!=oldExtra+8||
               !CharStore.GetAvatarInventory(current).SequenceEqual(CharStore.GetAvatarInventory(prior!)))
                throw new InvalidOperationException("Source original avatar capacity and assets "+name);
            var old=JsonNode.Parse(prior!.StateJson)!.AsObject();var next=JsonNode.Parse(current.StateJson)!.AsObject();
            foreach(var field in new[]{"avatar_inventory","worn_avatars","avatar_dyes","skill_switch_cn"})
                if(!JsonNode.DeepEquals(old[field],next[field]))throw new InvalidOperationException("Source unrelated avatar attributes "+name);
        }
    }else if(saved==false&&Physical()!=physical)throw new InvalidOperationException("Source rejection mutated "+name);
    if(saved.HasValue&&!frames.Any(f=>f[0]==1&&BitConverter.ToUInt16(f,1)==op&&f[16]==(saved.Value?1:0)))throw new InvalidOperationException("Actual source result ACK "+name);
    sourcePhase=name+"-snapshot";
    steps.Add(new{Name=name,Opcode=op,Body=body,Frames=frames,Before=before,After=Snapshot(),Saved=saved,SqlFault=sqlFault,Movement=movement});
}
// Reuse the previously verified ordinary pet-feed source route out of
// the login room. These are ordinary real moves, never a synthetic phase.
async Task PublicTown(string role)
{
    await Step(role+"-room-ready",36,[38,0,0,0,1,194,1,234,0,5],movement:true);
    await Step(role+"-exit-room",35,[194,1,74,1,2,0,0],movement:true);
    sourcePhase=role+"-public-town-verify";
    if(actor.Phase!="Town"||actor.Town!=38||actor.Area!=0||actor.InLoginRoom)
        throw new InvalidOperationException("Original ordinary public town movement did not arrive");
}
await Step("select-main",4,[0,0]);await Step("town-ready",1715,[]);
await PublicTown("main");
await Step("wrong-next-stage",44,Use(81,2683902),false);
await Step("wrong-source-template",44,Use(65,2683903),false);
await Step("atomic-rollback",44,Use(65,2683901),false,sqlFault:true);
await Step("stage-1",44,Use(65,2683901),true);
await Step("repeat-original-held-copy",44,Use(65,2683901),false);
await Step("actual-new-slot-use",19,Move(1,0,39000,1,120,0),true);
if(!CharStore.GetAvatarInventory(actor.Selected!).Any(v=>v.Slot==120&&v.ItemId==39000))throw new InvalidOperationException("Source expanded first slot not usable");
await Step("locked-stage-2",44,Use(66,2683902),false);
await Step("stage-2-zero-code",44,Use(81,0),true);
await Step("stage-3-compact",44,Compact(67,2683903),true);
await Step("consumed-coupon-repeat",44,Use(67,2683903),false);
for(int stage=4;stage<=15;stage++)await Step("stage-"+stage,44,Use((ushort)(64+stage),(uint)(2683900+stage)),true);
await Step("actual-final-expanded-slot",19,Move(1,1,39032,1,239,0),true);
if(CharStore.AvatarExtraSlots(actor.Selected!)!=120||!CharStore.GetAvatarInventory(actor.Selected!).Any(v=>v.Slot==239&&v.ItemId==39032))throw new InvalidOperationException("Source expanded final slot not usable");
await Step("roster",7,[]);await Step("select-sibling",4,[1,0]);await Step("town-ready",1715,[]);
await PublicTown("sibling");
await Step("other-character-no-coupon",44,Use(65,2683901),false);
if(CharStore.AvatarExtraSlots(actor.Selected!)!=0)throw new InvalidOperationException("Source role capacity leaked");
await Step("roster",7,[]);await Step("reselect-main",4,[0,0]);await Step("town-ready",1715,[]);
if(CharStore.AvatarExtraSlots(actor.Selected!)!=120||CharStore.GetAvatarInventory(actor.Selected!).Count!=2||commits!=17||redeems!=15)
    throw new InvalidOperationException("Source old full sequential expansion did not persist");
sourcePhase="source-final-snapshot";
var final=Snapshot();
File.WriteAllBytes(args[0],JsonSerializer.SerializeToUtf8Bytes(new{SourceCommit=source,RustCommit=rust,Initial=initial,Now=now,Steps=steps,Commits=commits,Redeems=redeems,Final=final,Metadata=metadata}));
Console.WriteLine($"CSHARP_AVATAR_EXPANSION_ORDINARY_PASS redeems={redeems} commits={commits} slots=120");

}
catch(Exception error)
{
    // Never print exception messages, query text, source records, or credentials.
    // Only fixed local phase, allowlisted exception family, and our source line.
    string category=error switch
    {
        MySqlException=>"mysql",
        System.Reflection.TargetInvocationException=>"reflection",
        InvalidOperationException=>"invalid-operation",
        ArgumentException=>"argument",
        IOException=>"io",
        JsonException=>"json",
        _=>"other"
    };
    var frame=new System.Diagnostics.StackTrace(error,true).GetFrames()
        .FirstOrDefault(f=>Path.GetFileName(f.GetFileName())=="Program.cs"&&f.GetFileLineNumber()>0);
    int line=frame?.GetFileLineNumber()??0;
    if(!Regex.IsMatch(sourcePhase,"^[a-z0-9-]{1,80}$"))sourcePhase="unknown";
    Console.WriteLine($"CSHARP_AVATAR_EXPANSION_DIAGNOSTIC phase={sourcePhase} category={category} line={line}");
    Environment.ExitCode=1;
}
