using System.Reflection;
using System.Text;
using System.Text.Json;
using System.Text.Json.Nodes;
using System.Text.RegularExpressions;
using FreshRoot;
using MySqlConnector;

Encoding.RegisterProvider(CodePagesEncodingProvider.Instance);
const string pin="c1a8d2be81b08db83ca07f8595bc9188253f1f09";
const BindingFlags hidden=BindingFlags.Instance|BindingFlags.NonPublic;
if(args.Length!=1)throw new ArgumentException("Explicit output path required");
string connection=Environment.GetEnvironmentVariable("CN100_MYSQL_CONNECTION")??throw new InvalidDataException("Dedicated source connection required");
string loginSecret=Environment.GetEnvironmentVariable("CN100_SYNTHETIC_LOGIN_SECRET")??throw new InvalidDataException("Temporary fixture secret required");
if(!Regex.IsMatch(loginSecret,"^[a-f0-9]{32}$"))throw new InvalidDataException("Temporary fixture secret format");
var options=new MySqlConnectionStringBuilder(connection);
if(options.Server!="127.0.0.1"||options.Port!=33360||options.UserID!="cn100_audit"||!Regex.IsMatch(options.Database,"^dnf100_town_ready_source_[0-9]+$"))throw new InvalidDataException("Dedicated source database required");
string directory=Path.GetDirectoryName(Path.GetFullPath(args[0]))!;Directory.CreateDirectory(directory);
var config=new AppConfig();CharStore.InitializeMySql(config);
var log=new FileLog(Path.Combine(directory,"town-ready-source-log"));
var store=new CharStore(config,log,Path.Combine(directory,"town-ready-source-world"));
if(store.Counts()!=(0,0))throw new InvalidDataException("Fresh source database required");
using var sql=new MySqlConnection(connection);sql.Open();
string Physical()
{
    string[] Rows(string text){using var command=new MySqlCommand(text,sql);using var reader=command.ExecuteReader();var rows=new List<string>();while(reader.Read())rows.Add(reader.GetString(0));return rows.ToArray();}
    return JsonSerializer.Serialize(new{Accounts=Rows("SELECT snapshot_json FROM cn100_accounts ORDER BY ordinal_value,account_id"),Characters=Rows("SELECT snapshot_json FROM cn100_characters ORDER BY ordinal_value,character_id"),World=Rows("SELECT CONCAT(revision,':',globals_json) FROM cn100_world"),Documents=Rows("SELECT CONCAT(document_key,':',revision,':',payload) FROM cn100_documents ORDER BY document_key")});
}
JsonElement Globals(){using var command=new MySqlCommand("SELECT globals_json FROM cn100_world WHERE singleton=1",sql);return JsonSerializer.Deserialize<JsonElement>((string)command.ExecuteScalar()!);}
async Task<byte[][]> Frames(MemoryStream stream){using var capture=new MemoryStream(stream.ToArray(),writable:false);var frames=new List<byte[]>();while(capture.Position<capture.Length)frames.Add(await Wire.ReadServerFrameAsync(capture,CancellationToken.None));return frames.ToArray();}
var dispatch=typeof(GameServer).GetMethod("DispatchAsync",hidden)!;
var refreshDaily=typeof(GameServer).GetMethod("RefreshDailyFatigueAsync",hidden)!;
var reconcileTicket=typeof(GameServer).GetMethod("ReconcileTicketProjectionAsync",hidden)!;
var hook=typeof(GameServer).GetMethod("CompleteInitialTownAppearanceAsync",hidden)!;
var commit=typeof(CharStore).GetMethod("CommitCharacterState",hidden,null,[typeof(CharRow),typeof(string)],null)!;
var summary=typeof(GameServer).GetMethod("UserInfo637For",hidden)!;
var details=typeof(GameServer).GetMethod("TownUserInfo549For",hidden)!;
var level=typeof(GameServer).GetMethod("NativeAdventureLevelFor",hidden)!;
var rules=((Lazy<Dictionary<long,AvatarOptionRules.Rule>>)typeof(AvatarOptionRules).GetField("Rules",BindingFlags.NonPublic|BindingFlags.Static)!.GetValue(null)!).Value;
object View(GameSession s)=>new{s.Phase,Selected=s.Selected?.Id,s.TownLoginReadySince,s.TownAvatarRefreshPending,s.NeedTownAvatarResend,s.TransportFailed};
var cases=new List<object>();int ordinal=0;
async Task Scenario(string kind,int failAfter=-1,string mode="ready",bool repeat=false)
{
    Console.WriteLine($"FIXTURE_CHECKPOINT town_ready_source index={ordinal}");
    string owner=$"town_ready_{ordinal++}";
    if(!store.CreateAccount(owner,loginSecret))throw new InvalidDataException("Source account");
    var row=store.CreateCharacter(owner,$"就绪{ordinal:D2}",0,0,kind=="switch"?(byte)0x11:(byte)0)??throw new InvalidDataException("Source character");
    if(kind=="switch")
    {
        store.AddExp(owner,row.Id,CharStore.TotalExpForLevel(100));
        row=store.FindCharacter(row.Id)!;
    }
    if(kind is "avatar" or "empty-switch")
    {
        var state=JsonNode.Parse(row.StateJson)!.AsObject();
        if(kind=="avatar")
        {
            long item=rules.Keys.Where(item=>CharStore.AvatarWornSlot(item)==0&&AvatarOptionRules.CanWear(row,item,AvatarOptionRules.Default(item))).Order().First();
            int ability=AvatarOptionRules.Default(item);long bought=DateTimeOffset.UtcNow.ToUnixTimeSeconds()-400;
            state["avatar_inventory"]=new JsonArray(new JsonArray(0,item,3,bought,1,ability));
            state["worn_avatars"]=new JsonArray(new JsonArray(0,item,3,bought,ability));
            state["equipment"]!.AsArray().Add(new JsonArray(0,item));
        }
        else state["skill_switch_cn"]=null;
        row=(CharRow?)commit.Invoke(store,[row,state.ToJsonString()])??throw new InvalidDataException("Source archived view");
    }
    var game=new GameServer(config,store,log,new AuthPending());using var stream=new FailStream();
    var s=new GameSession{Authed=true,Account=owner,Roster=store.ListCharacters(owner),Phase="CharacterList",NativeOptionsAccount=owner,Stream=stream,Perks=SoloPerks.Legacy,GamePort=10019,IsLoopback=true};
    async Task<byte[][]> Call(ushort op,byte[] body){stream.Reset(-1);await(Task)refreshDaily.Invoke(game,[stream,s])!;await(Task)reconcileTicket.Invoke(game,[stream,s,op])!;await(Task)dispatch.Invoke(game,[stream,s,"town-ready-setup",op,body])!;return await Frames(stream);}
    string selectionInput=Physical();
    await Call(4,[0,0]);
    if(kind=="switch")
    {
        if(!CharStore.GetSkills(s.Selected!).TryGetValue(38,out var learned)||learned.Level<1)await Call(29,[0,1,38,0,0,1,0]);
        if(!CharStore.GetSkills(s.Selected!).TryGetValue(38,out learned)||learned.Level<1)throw new InvalidDataException("Original skill training prerequisite");
        var picked=await Call(1421,[38,0,38,49,255,255]);
        if(!picked.Any(frame=>frame[0]==1&&BitConverter.ToUInt16(frame,1)==1421&&frame[16]==1))throw new InvalidDataException("Original switch skill selection prerequisite");
        var saved=await Call(1421,[38,0,12,3,12,0]);
        if(!saved.Any(frame=>frame[0]==1&&BitConverter.ToUInt16(frame,1)==1421&&frame[16]==1))throw new InvalidDataException("Original switch selection prerequisite");
        await Call(7,[]);selectionInput=Physical();await Call(4,[0,0]);
    }
    if(s.TownLoginReadySince==null||s.Selected==null||s.Phase!="Town"||s.TownAvatarRefreshPending)throw new InvalidDataException("Original successful TownBurst marker missing");
    if(mode=="unselected")await Call(7,[]);
    if(mode=="other-phase")
    {
        await Call(120,[]);
        if(s.Phase=="Town")throw new InvalidDataException("Original tutorial transition did not leave Town");
    }
    async Task Capture(string name,int failure)
    {
        ushort op=mode=="wrong-op"?(ushort)637:kind is "avatar" or "empty-switch"?(ushort)143:(ushort)1715;byte[] body=[];
        var commandFrames=await Call(op,body);
        var before=Physical();var runtime=View(s);var selected=s.Selected;long now=DateTimeOffset.UtcNow.ToUnixTimeSeconds();
        var loadout=selected==null?SkillSwitchCN.Empty:store.ActiveSwitch(selected);
        var actor=new{Region=99,Channel=14,AdventureName=s.AdventureGroup??"",AdventureLevel=selected==null?(byte)0:Convert.ToByte(level.Invoke(game,[s])),HasRoom=s.Perks.HasRoom,BlackDiamond=false,SkillContract=store.PremiumExpirations(owner).GetValueOrDefault((byte)27)>now,SpeechStanding=selected==null?0:store.SpeechStanding(selected),GuildId=0,GuildGroup=0};
        byte[] scene=selected==null?[]:(byte[])summary.Invoke(game,[s,(byte)2,false])!;
        byte[] detail=selected==null?[]:(byte[])details.Invoke(game,[s])!;
        stream.Reset(failure);string? error=null;
        try{await(Task)hook.Invoke(game,[stream,s,op,body])!;}catch(Exception ex){error=(ex is TargetInvocationException?ex.InnerException!:ex).GetType().Name;}
        string after=Physical();if(before!=after)throw new InvalidDataException("Readiness changed business storage");
        cases.Add(new{Name=name,Kind=kind,Mode=mode,Now=now,Opcode=op,Body=body,Selected=selected,Actor=actor,Scene=scene,Details=detail,Loadout=loadout,GrowthContract=store.PremiumExpirations(owner).GetValueOrDefault((byte)22)>now,BeforeRuntime=runtime,AfterRuntime=View(s),Before=before,After=after,Globals=Globals(),SelectionInput=selectionInput,LoginBody=JsonSerializer.SerializeToUtf8Bytes(new{account=owner,password=loginSecret,mac="aabbccddeead"}),CommandFrames=commandFrames,Frames=await Frames(stream),FailAfter=failure,Error=error});
    }
    await Capture($"{kind}-{mode}-{failAfter}",failAfter);
    if(repeat)await Capture($"{kind}-repeat",-1);
}
foreach(string kind in new[]{"plain","avatar","empty-switch","switch"})await Scenario(kind,repeat:true);
for(int n=0;n<1;n++)await Scenario("plain",n);
for(int n=0;n<4;n++)await Scenario("avatar",n);
for(int n=0;n<2;n++)await Scenario("empty-switch",n);
for(int n=0;n<3;n++)await Scenario("switch",n);
foreach(string mode in new[]{"wrong-op","unselected","other-phase"})await Scenario("plain",mode:mode);
if(cases.Count!=21)throw new InvalidDataException("Readiness source coverage");
File.WriteAllBytes(args[0],JsonSerializer.SerializeToUtf8Bytes(new{SourceCommit=pin,Cases=cases}));
Console.WriteLine("CSHARP_TOWN_LOGIN_READY_PASS cases=21 zero-sql=true marker-from-townburst=true full-targets=38");

sealed class FailStream:MemoryStream
{
    int failAfter=-1,writes;
    public void Reset(int failure){failAfter=failure;writes=0;SetLength(0);Position=0;}
    public override ValueTask WriteAsync(ReadOnlyMemory<byte> buffer,CancellationToken token=default){if(writes++==failAfter)throw new IOException("CI readiness write failure");return base.WriteAsync(buffer,token);}
}
