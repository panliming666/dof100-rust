using System.Reflection;
using System.Text;
using System.Text.Json;
using System.Text.RegularExpressions;
using FreshRoot;
using MySqlConnector;

string checkpoint="initialize";
try
{
Encoding.RegisterProvider(CodePagesEncodingProvider.Instance);
const string pin="fd72e69992bcdf9cf46257469944832420df8a28";
const BindingFlags hidden=BindingFlags.Instance|BindingFlags.NonPublic;
if(args.Length!=1||Environment.Version.Major!=10||Environment.GetEnvironmentVariable("SOURCE_COMMIT")!=pin)throw new ArgumentException("Explicit fd72 private output required");
string connection=Environment.GetEnvironmentVariable("CN100_MYSQL_CONNECTION")??"";
string secret=Environment.GetEnvironmentVariable("CN100_SYNTHETIC_LOGIN_SECRET")??"";
var options=new MySqlConnectionStringBuilder(connection);
string mac=Environment.GetEnvironmentVariable("CN100_BAG_PROTECTION_MAC")??"";
if(options.Server!="127.0.0.1"||options.Port!=33360||!Regex.IsMatch(options.UserID,"^cn100_audit_[a-f0-9]{12}$")||!Regex.IsMatch(options.Database,"^dnf100_fresh_c4_wallet_source_[0-9]+$")||!Regex.IsMatch(secret,"^[a-f0-9]{32}$")||!Regex.IsMatch(mac,"^[a-f0-9]{12}$"))throw new InvalidDataException("Dedicated fd72 source boundary");
string directory=Path.GetDirectoryName(Path.GetFullPath(args[0]))!;Directory.CreateDirectory(directory);
var config=new AppConfig();CharStore.InitializeMySql(config);var log=new FileLog(Path.Combine(directory,"bag-protection-source-log"));
var store=new CharStore(config,log,Path.Combine(directory,"bag-protection-world"));
if(store.Counts()!=(0,0)||!store.CreateAccount("bag_protection",secret))throw new InvalidDataException("Original fresh account");
var created=store.CreateCharacter("bag_protection","BagProtect",0,0,0)??throw new InvalidDataException("Original character");
using var sql=new MySqlConnection(connection);sql.Open();
string Physical(){string[] Read(string query){using var command=new MySqlCommand(query,sql);using var reader=command.ExecuteReader();var output=new List<string>();while(reader.Read())output.Add(reader.GetString(0));return output.ToArray();}return JsonSerializer.Serialize(new{Accounts=Read("SELECT snapshot_json FROM cn100_accounts ORDER BY ordinal_value,account_id"),Characters=Read("SELECT snapshot_json FROM cn100_characters ORDER BY ordinal_value,character_id"),World=Read("SELECT CONCAT(revision,':',globals_json) FROM cn100_world"),Documents=Read("SELECT CONCAT(document_key,':',revision,':',payload) FROM cn100_documents ORDER BY document_key")});}
long Revision(){using var command=new MySqlCommand("SELECT revision FROM cn100_world",sql);return Convert.ToInt64(command.ExecuteScalar());}
async Task<byte[][]> Frames(MemoryStream output){using var input=new MemoryStream(output.ToArray());var frames=new List<byte[]>();while(input.Position<input.Length)frames.Add(await Wire.ReadServerFrameAsync(input,CancellationToken.None));return frames.ToArray();}
string entryInput=Physical();long entryMillis=DateTimeOffset.UtcNow.ToUnixTimeMilliseconds();
var pending=new AuthPending();var auth=new AuthHttpHost(store,log,pending);
var login=(ValueTuple<int,object>)typeof(AuthHttpHost).GetMethod("Login",hidden)!.Invoke(auth,[JsonSerializer.SerializeToUtf8Bytes(new{account=created.AccountId,password=secret,mac}),null])!;
if(login.Item1!=200)throw new InvalidDataException("Actual original HTTP proof");
var game=new GameServer(config,store,log,pending);using var stream=new FaultStream();
var s=new GameSession{Stream=stream,IsLoopback=true,GamePort=10019,Perks=SoloPerks.Legacy};
var dispatch=typeof(GameServer).GetMethod("DispatchTestSerializedAsync",hidden)!;
async Task Call(ushort opcode,byte[] body){var call=new object?[dispatch.GetParameters().Length];call[0]=stream;call[1]=s;call[2]="bag-protection";call[3]=opcode;call[4]=body;await(Task)dispatch.Invoke(game,call)!;}
await Call(585,new byte[8].Concat(Encoding.ASCII.GetBytes(mac)).ToArray());await Call(8,[]);await Call(637,[]);
string afterRoster=Physical();
using(var audit=new MySqlCommand("CREATE TABLE cn100_bag_c4_observer (ordinal BIGINT AUTO_INCREMENT PRIMARY KEY,world_revision BIGINT NOT NULL,wallet_present BOOL NOT NULL,login_recorded BOOL NOT NULL,challenge_recorded BOOL NOT NULL,arad_recorded BOOL NOT NULL) ENGINE=MEMORY",sql))audit.ExecuteNonQuery();
using(var audit=new MySqlCommand("CREATE TRIGGER cn100_bag_c4_observe AFTER UPDATE ON cn100_world FOR EACH ROW INSERT INTO cn100_bag_c4_observer(world_revision,wallet_present,login_recorded,challenge_recorded,arad_recorded) VALUES (NEW.revision,JSON_EXTRACT(NEW.globals_json,'$.AccountCera.bag_protection') IS NOT NULL,COALESCE(JSON_EXTRACT(NEW.globals_json,'$.AdventureAccounts.bag_protection.LoginDay')>=0,FALSE),COALESCE(LENGTH(JSON_UNQUOTE(JSON_EXTRACT(NEW.globals_json,'$.AdventureAccounts.bag_protection.ChallengeState')))>0,FALSE),COALESCE(LENGTH(JSON_UNQUOTE(JSON_EXTRACT(NEW.globals_json,'$.AdventureAccounts.bag_protection.AradState')))>0,FALSE))",sql))audit.ExecuteNonQuery();
var entryWrites=new List<object>();long observedRevision=Revision();
stream.BeforeSend=bytes=>{
    long revision=Revision();if(revision==observedRevision)return;
    string physical=Physical();var stored=JsonSerializer.Deserialize<JsonElement>(physical);string w=stored.GetProperty("World")[0].GetString()!;
    int wallets=JsonSerializer.Deserialize<JsonElement>(w[(w.IndexOf(':')+1)..]).GetProperty("AccountCera").EnumerateObject().Count();
    int opcode=BitConverter.ToUInt16(bytes.Span[1..3]);
    Console.WriteLine($"BAG_PROTECTION_C4_SAVE delta={revision-observedRevision} next-class={bytes.Span[0]} next-op={opcode} wallets={wallets}");
    entryWrites.Add(new{BeforeFrameClass=bytes.Span[0],BeforeFrameOpcode=opcode,BeforeRevision=observedRevision,Revision=revision,Physical=physical});observedRevision=revision;
};
stream.Reset(-1);checkpoint="original-c4";await Call(4,[0,0]);if(s.Selected==null||s.Phase!="Town")throw new InvalidDataException("Original C4 prerequisite");
stream.BeforeSend=null;var entryFrames=await Frames(stream);
var entrySaveAudit=new List<object>();
using(var audit=new MySqlCommand("SELECT world_revision,wallet_present,login_recorded,challenge_recorded,arad_recorded FROM cn100_bag_c4_observer ORDER BY ordinal",sql))using(var reader=audit.ExecuteReader())while(reader.Read()){
    Console.WriteLine($"BAG_PROTECTION_C4_STAGE ordinal={entrySaveAudit.Count} wallet={reader.GetBoolean(1)} login={reader.GetBoolean(2)} challenge={reader.GetBoolean(3)} arad={reader.GetBoolean(4)}");
    entrySaveAudit.Add(new{Revision=reader.GetInt64(0),WalletPresent=reader.GetBoolean(1),LoginRecorded=reader.GetBoolean(2),ChallengeRecorded=reader.GetBoolean(3),AradRecorded=reader.GetBoolean(4)});
}
using(var audit=new MySqlCommand("DROP TRIGGER cn100_bag_c4_observe",sql))audit.ExecuteNonQuery();
await Call(637,[]);string afterEntry=Physical();
var db=JsonSerializer.Deserialize<JsonElement>(afterEntry);
string worldRaw=db.GetProperty("World")[0].GetString()!;
var globals=JsonSerializer.Deserialize<JsonElement>(worldRaw[(worldRaw.IndexOf(':')+1)..]);
var campaign=JsonSerializer.Deserialize<JsonElement>(globals.GetProperty("AdventureAccounts").GetProperty(created.AccountId).GetProperty("AradState").GetString()!).GetProperty("Campaign");
var entropy=new{LimitRegion=campaign.GetProperty("LimitRegion").GetInt32(),DailyAttributes=campaign.GetProperty("DailyAttributes"),Formation=campaign.GetProperty("Formation")};
if(entryFrames.Length!=117||entrySaveAudit.Count!=3)throw new InvalidDataException("Original first-entry shape");
File.WriteAllBytes(args[0],JsonSerializer.SerializeToUtf8Bytes(new{SourceCommit=pin,EntryInput=entryInput,EntryMillis=entryMillis,AfterRoster=afterRoster,AfterEntry=afterEntry,EntryFrames=entryFrames,EntryStorageWrites=entryWrites,EntrySaveAudit=entrySaveAudit,EntryEntropy=entropy}));
File.WriteAllBytes(Path.Combine(directory,"login-proof.json"),JsonSerializer.SerializeToUtf8Bytes(new{Account=created.AccountId,LoginPassword=secret,Mac=mac}));
Console.WriteLine("CSHARP_FRESH_C4_WALLET_SOURCE_PASS frames=117 saves=3 auth=1 original-creation=true");
}
catch(Exception failure){Console.Error.WriteLine($"CSHARP_FRESH_C4_WALLET_SOURCE_FAIL checkpoint={checkpoint} type={failure.GetBaseException().GetType().Name}");Environment.ExitCode=1;}
sealed class FaultStream:MemoryStream{
    public Action<ReadOnlyMemory<byte>>? BeforeSend;
    public void Reset(int ignored){SetLength(0);Position=0;}
    public override ValueTask WriteAsync(ReadOnlyMemory<byte> value,CancellationToken token=default){BeforeSend?.Invoke(value);return base.WriteAsync(value,token);}
}