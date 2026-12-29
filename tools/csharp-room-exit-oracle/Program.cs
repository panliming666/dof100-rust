using System.Reflection;
using System.Text;
using System.Text.Json;
using System.Text.RegularExpressions;
using FreshRoot;
using MySqlConnector;

const string pin="c1a8d2be81b08db83ca07f8595bc9188253f1f09";
const BindingFlags hidden=BindingFlags.Instance|BindingFlags.NonPublic;
Encoding.RegisterProvider(CodePagesEncodingProvider.Instance);
if(args.Length!=1)throw new ArgumentException("Explicit output path required");
string connection=Environment.GetEnvironmentVariable("CN100_MYSQL_CONNECTION")??throw new InvalidDataException("Dedicated source connection required");
var options=new MySqlConnectionStringBuilder(connection);
if(options.Server!="127.0.0.1"||options.Port!=33360||options.UserID!="cn100_audit"||
    !Regex.IsMatch(options.Database,"^dnf100_room_exit_source_[0-9]+$"))throw new InvalidDataException("Dedicated source database required");
string directory=Path.GetDirectoryName(Path.GetFullPath(args[0]))!;Directory.CreateDirectory(directory);
var config=new AppConfig();CharStore.InitializeMySql(config);
var log=new FileLog(Path.Combine(directory,"room-exit-source-log"));
var store=new CharStore(config,log,Path.Combine(directory,"room-exit-source-world"));
if(store.Counts()!=(0,0))throw new InvalidDataException("Fresh source database required");
var dispatch=typeof(GameServer).GetMethod("DispatchCoreAsync",hidden)!;
var register=typeof(GameServer).GetMethod("RegisterOnline",hidden)!;
var channel=typeof(GameServer).GetMethod("LoginChannelType",hidden)!;
var blade=typeof(GameServer).GetMethod("BladeSongRestricted",hidden)!;
using var sql=new MySqlConnection(connection);sql.Open();
void Sql(string text){using var command=new MySqlCommand(text,sql);command.ExecuteNonQuery();}
long Hits(){using var command=new MySqlCommand("SELECT hits FROM room_exit_trigger_hits WHERE singleton=1",sql);return Convert.ToInt64(command.ExecuteScalar());}
// Nontransactional fixture observation only: no business row is changed.
Sql("CREATE TABLE room_exit_trigger_hits(singleton TINYINT PRIMARY KEY,hits INT NOT NULL) ENGINE=MEMORY");
Sql("INSERT INTO room_exit_trigger_hits VALUES(1,0)");
JsonElement[] Rows(string query){using var command=new MySqlCommand(query,sql);using var reader=command.ExecuteReader();var rows=new List<JsonElement>();while(reader.Read())rows.Add(JsonSerializer.Deserialize<JsonElement>(reader.GetString(0)));return rows.ToArray();}
object Snapshot()
{
    var accounts=Rows("SELECT snapshot_json FROM cn100_accounts ORDER BY ordinal_value,account_id");
    var characters=Rows("SELECT snapshot_json FROM cn100_characters ORDER BY ordinal_value,character_id");
    using var command=new MySqlCommand("SELECT revision,globals_json FROM cn100_world WHERE singleton=1",sql);
    using var reader=command.ExecuteReader();if(!reader.Read())throw new InvalidDataException("Missing world");
    return new{Revision=reader.GetInt64(0),Globals=JsonSerializer.Deserialize<JsonElement>(reader.GetString(1)),Accounts=accounts,Characters=characters};
}
object View(GameSession s)=>new{s.Phase,s.DungeonId,s.Town,s.Area,s.X,s.Y,s.Dir,s.PreDungeonTown,s.PreDungeonArea,s.PreDungeonX,s.PreDungeonY,s.PreDungeonDir,s.PlayerDead,s.NeedTownAvatarResend,s.TownAvatarRefreshPending,s.PrivilegeBuffEntry,PotionReadyAt=s.PotionReadyAt.ToDictionary(p=>p.Key,p=>p.Value),s.PendingStoryObject,AcceptedQuests=s.AcceptedQuests.ToArray(),s.BackpackInitSent,s.ChannelEntryAreaPending,s.InLoginRoom,s.SeriaEntryTown,s.SeriaDoorSentUntil,SeriaMotion=s.SeriaMotion is {} m?new{m.Character,m.X,m.Y,m.Speed,m.Started}:null,PendingStoryWalk=s.PendingStoryWalk is {} w?(object)new{w.Owner,w.Quest,w.Town,w.Area,w.Tick}:null};
async Task<byte[][]> Frames(MemoryStream stream){using var capture=new MemoryStream(stream.ToArray(),writable:false);var frames=new List<byte[]>();while(capture.Position<capture.Length)frames.Add(await Wire.ReadServerFrameAsync(capture,CancellationToken.None));return frames.ToArray();}
var cases=new List<object>();
async Task Case(string name,Action<GameSession>? setup=null,bool finished=true,bool selected=true,bool current=true,byte[]? body=null,int failAfter=-1,bool saveFault=false,bool repeat=false,bool stale=false,bool publicArchive=false)
{
    string owner=$"room_exit_{cases.Count}";
    if(!store.CreateAccount(owner,"fixture-only"))throw new InvalidDataException("Source account");
    var row=store.CreateCharacter(owner,$"退场{cases.Count:D2}",0,0,0)??throw new InvalidDataException("Source character");
    // Declare the archived character's prerequisite through the original
    // store method. The request never edits tutorial/channel/owner eligibility.
    if(finished)row=store.SetTutorialFinished(owner,row.Id)??throw new InvalidDataException("Source completed archive");
    if(publicArchive)
    {
        // Separate public archives use original progression and remember APIs.
        // No original Elvengard specimen or qualification is changed.
        store.AddExp(owner,row.Id,CharStore.TotalExpForLevel(50));
        row=store.FindCharacter(row.Id)??throw new InvalidDataException("Source progressed archive");
        var street=new TownResume(17,1,1321,190,5);
        var door=new TownResume(17,1,1320,190,5);
        if(!street.Allowed(row)||street.SeriaExit(row)!=door)throw new InvalidDataException("Original public archive prerequisite");
        row=store.RememberTown(row,street)??throw new InvalidDataException("Original public archive save");
    }
    var host=new GameServer(config,store,log,new AuthPending());
    using var stream=new FailStream(failAfter);
    var session=new GameSession{Authed=true,Account=owner,Selected=selected?row:null,Roster=store.ListCharacters(owner),Phase="Town",Town=38,Area=1,X=450,Y=234,Dir=2,BackpackInitSent=true,InLoginRoom=true,Stream=stream,Perks=SoloPerks.Legacy,GamePort=10019,IsLoopback=true};
    setup?.Invoke(session);if(selected&&current)register.Invoke(host,[session]);
    if(stale&&store.AddInventoryItem(owner,row.Id,1065,1).Row==null)throw new InvalidDataException("Source concurrent inventory grant");
    async Task Step(string stepName,byte[] request,int fail)
    {
        stream.Reset(fail);
        var before=Snapshot();var runtime=View(session);var selectedBefore=session.Selected;
        long now=DateTimeOffset.UtcNow.ToUnixTimeSeconds(),tick=Environment.TickCount64;
        long until=session.SeriaDoorSentUntil;
        Sql("UPDATE room_exit_trigger_hits SET hits=0 WHERE singleton=1");
        if(saveFault)Sql("CREATE TRIGGER reject_room_exit BEFORE UPDATE ON cn100_world FOR EACH ROW BEGIN UPDATE room_exit_trigger_hits SET hits=hits+1 WHERE singleton=1; SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='CI room exit save failure'; END");
        string? error=null;
        try{try{await(Task)dispatch.Invoke(host,[stream,session,"room-exit-source",(ushort)1418,request,null,null])!;}catch(Exception ex){error=(ex is TargetInvocationException?ex.InnerException!:ex).GetType().Name;}}
        finally{if(saveFault)Sql("DROP TRIGGER reject_room_exit");}
        if(session.SeriaDoorSentUntil!=until)tick=session.SeriaDoorSentUntil-2000;
        cases.Add(new{Name=stepName,Owner=owner,PublicArchive=publicArchive,TriggerHits=Hits(),Body=request,Now=now,Tick=tick,CurrentOwner=current&&selected,ChannelType=(byte)channel.Invoke(host,[session])!,session.SpecialRunKind,BladeRestricted=(bool)blade.Invoke(host,[session])!,SelectedBefore=selectedBefore,SelectedAfter=session.Selected,BeforeRuntime=runtime,AfterRuntime=View(session),Before=before,After=Snapshot(),Frames=await Frames(stream),FailAfter=fail,SaveFault=saveFault,Error=error,session.TransportFailed});
    }
    await Step(name,body??[],failAfter);
    if(repeat)await Step("recent-repeat",[], -1);
}
await Case("inside-without-door-position",repeat:true);
await Case("nonempty-body",body:[0]);
await Case("unselected",selected:false,current:false);
await Case("retired",current:false);
await Case("tutorial-unfinished",finished:false);
await Case("backpack-uninitialized",s=>s.BackpackInitSent=false);
await Case("channel-area-pending",s=>s.ChannelEntryAreaPending=true);
await Case("story-walk-pending",s=>s.PendingStoryWalk=(s.Selected!.Id,3145,38,1,Environment.TickCount64));
await Case("wrong-phase",s=>s.Phase="Dungeon");
await Case("special-run",s=>s.SpecialRunKind=1);
await Case("expired-replay",s=>{s.Town=38;s.Area=0;s.SeriaDoorSentUntil=0;});
await Case("first-area-send-failure",failAfter:0);
await Case("second-area-send-failure",failAfter:1);
await Case("ack-send-failure",failAfter:2);
await Case("save-failure",saveFault:true);
await Case("stale-raw-cas",stale:true);
if(cases.Count!=17)throw new InvalidDataException("Original room exit cases changed");
await Case("public-archive-success",publicArchive:true);
await Case("public-archive-save-failure",publicArchive:true,saveFault:true);
await Case("public-archive-first-area-send-failure",publicArchive:true,failAfter:0);
await Case("public-archive-second-area-send-failure",publicArchive:true,failAfter:1);
await Case("public-archive-ack-send-failure",publicArchive:true,failAfter:2);
await Case("public-archive-stale-raw-cas",publicArchive:true,stale:true);
File.WriteAllBytes(args[0],JsonSerializer.SerializeToUtf8Bytes(new{SourceCommit=pin,Cases=cases}));
Console.WriteLine($"CSHARP_ROOM_EXIT_PASS cases={cases.Count}");

sealed class FailStream(int failAfter):MemoryStream
{
    int writes;
    public void Reset(int failure){failAfter=failure;writes=0;SetLength(0);Position=0;}
    public override ValueTask WriteAsync(ReadOnlyMemory<byte> buffer,CancellationToken token=default)
    {
        if(writes++==failAfter)throw new IOException("CI source write failure");
        return base.WriteAsync(buffer,token);
    }
}
