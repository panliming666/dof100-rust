using FreshRoot;
using MySqlConnector;
using System.Collections;
using System.Reflection;
using System.Text;
using System.Text.Json;
using System.Text.Json.Nodes;
using System.Text.RegularExpressions;

Encoding.RegisterProvider(CodePagesEncodingProvider.Instance);
const string pin="c1a8d2be81b08db83ca07f8595bc9188253f1f09";
if(args.Length!=1 || Environment.GetEnvironmentVariable("SOURCE_COMMIT")!=pin)throw new InvalidDataException("Explicit pinned Source output");
string rust=Environment.GetEnvironmentVariable("RUST_COMMIT")??"";
if(!Regex.IsMatch(rust,"^[a-f0-9]{40}$"))throw new InvalidDataException("Explicit Rust commitment");
var options=new MySqlConnectionStringBuilder(Environment.GetEnvironmentVariable("CN100_MYSQL_CONNECTION")??"");
if(options.Server!="127.0.0.1"||options.Port!=33360||
    !(options.UserID=="cn100_audit"||Regex.IsMatch(options.UserID,"^cn100_returnready_[a-f0-9]{12}$"))||
    !Regex.IsMatch(options.Database,"^dnf100_returnready_source_[0-9]+$"))throw new InvalidDataException("Isolated return ready DB");
string directory=Path.GetDirectoryName(Path.GetFullPath(args[0]))!; Directory.CreateDirectory(directory);
const BindingFlags hidden=BindingFlags.Instance|BindingFlags.NonPublic;
var config=new AppConfig();CharStore.InitializeMySql(config);
var log=new FileLog(Path.Combine(directory,"source-log"));
var store=new CharStore(config,log,Path.Combine(directory,"source-world"));
if(store.Counts()!=(0,0))throw new InvalidDataException("Fresh Source DB required");
using var sql=new MySqlConnection(options.ConnectionString);sql.Open();
string[] Rows(string text){using var command=new MySqlCommand(text,sql);using var reader=command.ExecuteReader();var rows=new List<string>();while(reader.Read())rows.Add(reader.GetString(0));return rows.ToArray();}
string Physical()=>JsonSerializer.Serialize(new{Accounts=Rows("SELECT snapshot_json FROM cn100_accounts ORDER BY ordinal_value,account_id"),Characters=Rows("SELECT snapshot_json FROM cn100_characters ORDER BY ordinal_value,character_id"),World=Rows("SELECT CONCAT(revision,':',globals_json) FROM cn100_world"),Documents=Rows("SELECT CONCAT(document_key,':',revision,':',payload) FROM cn100_documents ORDER BY document_key")});
JsonElement Globals(){using var command=new MySqlCommand("SELECT globals_json FROM cn100_world WHERE singleton=1",sql);return JsonSerializer.Deserialize<JsonElement>((string)command.ExecuteScalar()!);}
async Task<byte[][]> Frames(MemoryStream stream){using var copy=new MemoryStream(stream.ToArray(),false);var result=new List<byte[]>();while(copy.Position<copy.Length)result.Add(await Wire.ReadServerFrameAsync(copy,CancellationToken.None));return result.ToArray();}
var dispatch=typeof(GameServer).GetMethod("DispatchAsync",hidden)!;
var hook=typeof(GameServer).GetMethod("CompleteInitialTownAppearanceAsync",hidden)!;
var summary=typeof(GameServer).GetMethod("UserInfo637For",hidden)!;
var details=typeof(GameServer).GetMethod("TownUserInfo549For",hidden)!;
var level=typeof(GameServer).GetMethod("NativeAdventureLevelFor",hidden)!;
var adventure=typeof(CharStore).GetMethod("AdventureData",hidden)!;
var save=typeof(CharStore).GetMethod("SaveFile",hidden)!;
var file=typeof(CharStore).GetField("_file",hidden)!.GetValue(store)!;
var accountProperty=file.GetType().GetProperty("AdventureAccounts")!;
var accounts=(IDictionary)accountProperty.GetValue(file)!;
var accountType=accountProperty.PropertyType.GetGenericArguments()[1];
void SetGauge(string owner,int gauge){var node=JsonSerializer.SerializeToNode(adventure.Invoke(store,[owner]),accountType)!.AsObject();node["UniqueGauge"]=gauge;accounts[owner]=JsonSerializer.Deserialize(node.ToJsonString(),accountType);save.Invoke(store,[null]);}
object View(GameSession session)=>new{session.Phase,Selected=session.Selected?.Id,session.TownLoginReadySince,session.TownAvatarRefreshPending,session.NeedTownAvatarResend,session.TransportFailed};
var cases=new List<object>();int ordinal=0;
async Task Scenario(string name,int gauge=0,ushort opcode=1715,string mode="return",int failAfter=-1,bool activeSwitch=false,bool repeat=false)
{
    Console.WriteLine("FIXTURE_CHECKPOINT return_ready index="+ordinal);
    string owner="return_ready_"+ordinal++;
    if(!store.CreateAccount(owner,"economy-test-only"))throw new InvalidDataException("Source account");
    var row=store.CreateCharacter(owner,"Ready"+ordinal,job:0,slot:0,growType:activeSwitch?(byte)0x11:(byte)0)??throw new InvalidDataException("Source character");
    if(activeSwitch){store.AddExp(owner,row.Id,CharStore.TotalExpForLevel(100));row=store.FindCharacter(row.Id)!;}
    var game=new GameServer(config,store,log,new AuthPending());using var wire=new FailStream();
    var session=new GameSession{Authed=true,Account=owner,Roster=store.ListCharacters(owner),Phase="CharacterList",NativeOptionsAccount=owner,Stream=wire,Perks=SoloPerks.Legacy,GamePort=10019,IsLoopback=true};
    async Task<byte[][]> Call(ushort op,byte[] body){wire.Reset(-1);await(Task)dispatch.Invoke(game,[wire,session,"return-ready-source",op,body])!;return await Frames(wire);}
    await Call(4,[0,0]);
    if(activeSwitch)
    {
        if(!CharStore.GetSkills(session.Selected!).TryGetValue(38,out var learned)||learned.Level<1)await Call(29,[0,1,38,0,0,1,0]);
        var picked=await Call(1421,[38,0,38,49,255,255]);
        if(!picked.Any(frame=>frame[0]==1&&BitConverter.ToUInt16(frame,1)==1421&&frame[16]==1))throw new InvalidDataException("Original switch prerequisite");
    }
    // Move the real starter weapon through C19. The following first room has
    // no worn durability target and introduces no source/native wear RNG.
    var weapon=CharStore.GetEquipment(session.Selected!).FirstOrDefault(item=>item.EquipSlot==11);
    if(weapon.ItemId!=0)
    {
        int free=Enumerable.Range(9,32).First(slot=>CharStore.GetInventory(session.Selected!).All(item=>item.Slot!=slot));
        var move=new byte[28];move[0]=3;BitConverter.GetBytes((ushort)12).CopyTo(move,1);
        BitConverter.GetBytes(weapon.ItemId).CopyTo(move,3);BitConverter.GetBytes(1u).CopyTo(move,7);
        move[11]=0;BitConverter.GetBytes((ushort)free).CopyTo(move,12);
        var moved=await Call(19,move);
        if(!moved.Any(frame=>frame[0]==1&&BitConverter.ToUInt16(frame,1)==19&&frame[16]==1)||CharStore.GetEquipment(session.Selected!).Any(item=>item.EquipSlot==11&&item.ItemId!=0))throw new InvalidDataException("Original weapon unequip prerequisite");
    }
    SetGauge(owner,gauge);
    await Call(7,[]);string selectionInput=Physical();await Call(4,[0,0]);
    if(mode!="initial")
    {
        await Call(120,[]); await Call(37,[]); await Call(42,[]);
        if(session.Phase!="Town"||!session.TownAvatarRefreshPending||!session.NeedTownAvatarResend)throw new InvalidDataException("Original C42 return prerequisite");
    }
    if(mode=="unselected")session.Selected=null;
    if(mode=="phase")session.Phase="Dungeon";
    if(mode=="not-pending")session.TownAvatarRefreshPending=false;
    if(mode=="no-resend")session.NeedTownAvatarResend=false;
    if(mode=="cross-owner")session.Account="other_owner";
    string afterSetup=Physical();
    byte[] body=opcode==35?new byte[mode=="short"?6:7]:opcode==623?new byte[mode=="short"?12:13]:[];
    async Task Capture(string label,int failure)
    {
        var commandFrames=await Call(opcode,body);
        var before=Physical();var beforeRuntime=View(session);var selected=session.Selected;long now=DateTimeOffset.UtcNow.ToUnixTimeSeconds();
        var actor=new{Region=99,Channel=14,AdventureName=session.AdventureGroup??"",AdventureLevel=selected==null?(byte)0:Convert.ToByte(level.Invoke(game,[session])),HasRoom=session.Perks.HasRoom,BlackDiamond=false,SkillContract=store.PremiumExpirations(owner).GetValueOrDefault((byte)27)>now,SpeechStanding=selected==null?0:store.SpeechStanding(selected),GuildId=0,GuildGroup=0};
        var loadout=selected==null?SkillSwitchCN.Empty:store.ActiveSwitch(selected);
        wire.Reset(failure);string? error=null;
        try{await(Task)hook.Invoke(game,[wire,session,opcode,body])!;}catch(Exception exception){error=(exception is TargetInvocationException?exception.InnerException!:exception).GetType().Name;}
        var after=Physical();if(before!=after)throw new InvalidDataException("Readiness wrote business state");
        var frames=await Frames(wire);int gaugeCount=frames.Count(frame=>frame[0]==0&&BitConverter.ToUInt16(frame,1)==1929);
        if(mode=="initial"&&gaugeCount!=0)throw new InvalidDataException("Initial login emitted return gauge");
        cases.Add(new{Name=label,Mode=mode,Now=now,Opcode=opcode,Body=body,Selected=selected,Actor=actor,Loadout=loadout,GrowthContract=store.PremiumExpirations(owner).GetValueOrDefault((byte)22)>now,BeforeRuntime=beforeRuntime,AfterRuntime=View(session),Before=before,After=after,Globals=Globals(),Frames=frames,CommandFrames=commandFrames,SelectionInput=selectionInput,AfterSetup=afterSetup,Owner=owner,FailAfter=failure,Error=error,Gauge=gauge});
    }
    await Capture(name,failAfter);if(repeat)await Capture(name+"-repeat",-1);
    wire.Reset(-1);typeof(GameServer).GetMethod("UnregisterOnline",hidden)!.Invoke(game,[session]);
}
foreach(int gauge in new[]{int.MinValue,-1,0,1,4,37,int.MaxValue})await Scenario("signed-"+gauge,gauge);
await Scenario("ready143",37,143);await Scenario("movement35",37,35);await Scenario("movement623",37,623);
await Scenario("client1929",37,1929);await Scenario("short35",37,35,"short");await Scenario("short623",37,623,"short");
await Scenario("no-resend35",37,35,"no-resend");await Scenario("not-pending",37,1715,"not-pending");
await Scenario("wrong-phase",37,1715,"phase");await Scenario("unselected",37,1715,"unselected");
await Scenario("once",37,repeat:true);
await Scenario("first-login1715",37,1715,"initial");await Scenario("first-login143",37,143,"initial");
for(int failure=0;failure<10;failure++)await Scenario("send-failure-"+failure,37,failAfter:failure,activeSwitch:true);
await Scenario("active-switch",37,activeSwitch:true);await Scenario("cross-owner",37,mode:"cross-owner");
if(cases.Count!=33)throw new InvalidDataException("Return readiness exact coverage");
File.WriteAllBytes(args[0],JsonSerializer.SerializeToUtf8Bytes(new{SourceCommit=pin,RustCommit=rust,Cases=cases}));
Console.WriteLine("CSHARP_C1_RETURN_READY_PASS cases=33 sends=10 initial-gauge=false");

sealed class FailStream:MemoryStream
{
    private int writes,failAfter=-1;
    internal void Reset(int failure){SetLength(0);Position=0;writes=0;failAfter=failure;}
    public override ValueTask WriteAsync(ReadOnlyMemory<byte> buffer,CancellationToken token=default)
    {if(writes++==failAfter)throw new IOException("Isolated readiness publication failure");return base.WriteAsync(buffer,token);}
}
