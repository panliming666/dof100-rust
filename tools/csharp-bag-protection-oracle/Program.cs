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
if(options.Server!="127.0.0.1"||options.Port!=33360||!Regex.IsMatch(options.UserID,"^cn100_audit_[a-f0-9]{12}$")||!Regex.IsMatch(options.Database,"^dnf100_bag_protection_source_[0-9]+$")||!Regex.IsMatch(secret,"^[a-f0-9]{32}$")||!Regex.IsMatch(mac,"^[a-f0-9]{12}$"))throw new InvalidDataException("Dedicated fd72 source boundary");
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
var entryWrites=new List<object>();long observedRevision=Revision();long? entryChannelMillis=null;
stream.BeforeSend=bytes=>{
    if(bytes.Length>=3&&bytes.Span[0]==0&&BitConverter.ToUInt16(bytes.Span[1..3])==1)
        entryChannelMillis=DateTimeOffset.UtcNow.ToUnixTimeMilliseconds();
    long revision=Revision();if(revision==observedRevision)return;
    string physical=Physical();var stored=JsonSerializer.Deserialize<JsonElement>(physical);string w=stored.GetProperty("World")[0].GetString()!;
    int wallets=JsonSerializer.Deserialize<JsonElement>(w[(w.IndexOf(':')+1)..]).GetProperty("AccountCera").EnumerateObject().Count();
    int opcode=BitConverter.ToUInt16(bytes.Span[1..3]);
    Console.WriteLine($"BAG_PROTECTION_C4_SAVE delta={revision-observedRevision} next-class={bytes.Span[0]} next-op={opcode} wallets={wallets}");
    entryWrites.Add(new{BeforeFrameClass=bytes.Span[0],BeforeFrameOpcode=opcode,BeforeRevision=observedRevision,Revision=revision,Physical=physical});observedRevision=revision;
};
stream.Reset(-1);checkpoint="original-c4";await Call(4,[0,0]);if(s.Selected==null||s.Phase!="Town")throw new InvalidDataException("Original C4 prerequisite");
stream.BeforeSend=null;var entryFrames=await Frames(stream);
if(entryChannelMillis==null)throw new InvalidDataException("Actual source channel clock observation");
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
var setup=new List<object>();
foreach(var source in new[]{12,13}){
    checkpoint=$"original-c19-{source}";
    var worn=CharStore.GetEquipment(s.Selected!).Single(value=>value.EquipSlot==source);
    ushort target=(ushort)(source-3);byte[] move=new byte[28];move[0]=3;BitConverter.GetBytes((ushort)CharStore.ActorSlotForEquipSlot(source)).CopyTo(move,1);BitConverter.GetBytes((uint)worn.ItemId).CopyTo(move,3);BitConverter.GetBytes(1u).CopyTo(move,7);BitConverter.GetBytes(target).CopyTo(move,12);
    string beforeSetup=Physical();stream.Reset(-1);await Call(19,move);setup.Add(new{Opcode=19,Body=move,Before=beforeSetup,After=Physical(),Frames=await Frames(stream)});
    if(!CharStore.GetInventory(s.Selected!).Any(value=>value.Slot==target&&value.ItemId==worn.ItemId))throw new InvalidDataException("Actual existing creation armor must reach bag through C19");
}
var cases=new List<object>();
foreach(var step in new(ushort Op,ushort Slot,bool Write)[]{(267,9,true),(267,9,false),(705,9,true),(267,10,true),(705,10,true),(268,9,true),(706,9,true),(268,9,false),(267,11,false),(705,11,false),(706,361,false),(268,10,true),(267,9,true),(267,10,true),(705,9,true)}){
    checkpoint=$"protection-{cases.Count}";
    string before=Physical();var selected=s.Selected;long revision=Revision();byte[] body=[0,(byte)step.Slot,(byte)(step.Slot>>8)];
    stream.Reset(-1);await Call(step.Op,body);var frames=await Frames(stream);long delta=Revision()-revision;
    bool success=step.Slot is 9 or 10;
    if(delta!=(step.Write?1:0)||frames.Length!=(success&&step.Op is 267 or 268?2:1)||frames[0][16]!=(success?1:0))throw new InvalidDataException("Source protection storage/ACK");
    cases.Add(new{Opcode=step.Op,Slot=step.Slot,Body=body,Before=before,After=Physical(),SelectedBefore=selected,Selected=s.Selected,Frames=frames,Write=step.Write,Success=success,Now=DateTimeOffset.UtcNow.ToUnixTimeSeconds()});
}
checkpoint="locked-move";
var protectedItem=CharStore.GetInventory(s.Selected!).Single(value=>value.Slot==9);
byte[] blockedBody=new byte[28];BitConverter.GetBytes((ushort)9).CopyTo(blockedBody,1);BitConverter.GetBytes((uint)protectedItem.ItemId).CopyTo(blockedBody,3);BitConverter.GetBytes(1u).CopyTo(blockedBody,7);BitConverter.GetBytes((ushort)11).CopyTo(blockedBody,12);
string blockedBefore=Physical();stream.Reset(-1);await Call(19,blockedBody);var blockedFrames=await Frames(stream);string blockedAfter=Physical();
if(blockedBefore!=blockedAfter||blockedFrames.Length==0||blockedFrames[0][0]!=1||BitConverter.ToUInt16(blockedFrames[0],1)!=19||blockedFrames[0][16]!=0)throw new InvalidDataException("Original protected gear movement must be rejected without save");
var blocked=new{Body=blockedBody,Before=blockedBefore,After=blockedAfter,Frames=blockedFrames};
checkpoint="replay";
var replay=typeof(GameServer).GetMethod("ReplayBagProtectionAsync",hidden)!;
long beforeReplay=Revision();stream.Reset(-1);await(Task)replay.Invoke(game,[stream,s])!;
var restored=await Frames(stream);
if(restored.Length!=4||Revision()!=beforeReplay)throw new InvalidDataException("Source replay is ordered and zero-write");
checkpoint="actual-c7-c4-restoration";string reentryBefore=Physical();
await Call(7,[]);stream.Reset(-1);await Call(4,[0,0]);await Call(637,[]);
var reentryFrames=await Frames(stream);var reentryAfter=Physical();
int switchEnd=Array.FindLastIndex(reentryFrames,frame=>frame[0]==0&&BitConverter.ToUInt16(frame,1)==1361);
if(switchEnd<0)throw new InvalidDataException("Actual C4 switch boundary");
var lockFrames=reentryFrames.Skip(switchEnd+1).Where(frame=>frame[0]==0&&BitConverter.ToUInt16(frame,1)==251||frame[0]==1&&BitConverter.ToUInt16(frame,1)==705).ToArray();
Console.WriteLine($"BAG_PROTECTION_REENTRY_CHECK selected={s.Selected?.Id==created.Id} locks={lockFrames.Length}");
if(s.Selected?.Id!=created.Id||lockFrames.Length!=4||lockFrames.Where((frame,index)=>!frame.AsSpan(16).SequenceEqual(restored[index].AsSpan(16))).Any())throw new InvalidDataException("Actual C7/C4 lock restoration");

var replayRow=s.Selected;var consumer=new List<object>();
foreach(var action in new(ushort Op,byte[] Body)[]{(268,[0,9,0]),(706,[0,9,0]),(19,blockedBody)}){
    checkpoint="ordinary-consumer-"+consumer.Count;string before=Physical();long revision=Revision();
    stream.Reset(-1);await Call(action.Op,action.Body);var frames=await Frames(stream);string after=Physical();
    if(Revision()!=revision+1||frames.Length==0||frames[0][0]!=1||BitConverter.ToUInt16(frames[0],1)!=action.Op||frames[0][16]!=1)throw new InvalidDataException("Actual unlock then gear move");
    if(action.Op==19&&(!CharStore.GetInventory(s.Selected!).Any(item=>item.Slot==11&&item.ItemId==protectedItem.ItemId)||!frames.Any(frame=>frame[0]==0&&BitConverter.ToUInt16(frame,1)==251)||!frames.Any(frame=>frame[0]==1&&BitConverter.ToUInt16(frame,1)==705)))throw new InvalidDataException("Original ordinary gear move restores remaining other locks");
    consumer.Add(new{Opcode=action.Op,Body=action.Body,Before=before,After=after,Frames=frames});
}
var replayInputs=new List<object>();long beforeFaults=Revision();
for(int failAt=0;failAt<4;failAt++){
    using var output=new FaultStream();var copy=new GameSession{Authed=s.Authed,Account=s.Account,Selected=replayRow,Roster=s.Roster,Phase=s.Phase,Stream=output,GamePort=s.GamePort,Perks=s.Perks};
    output.Reset(failAt);string? error=null;
    try{await(Task)replay.Invoke(game,[output,copy])!;}catch(IOException){error="IOException";}
    var prefix=await Frames(output);
    if(error==null||prefix.Length!=failAt||prefix.Where((frame,index)=>!frame.AsSpan(16).SequenceEqual(restored[index].AsSpan(16))).Any()||Revision()!=beforeFaults)throw new InvalidDataException("Source replay send-failure prefix");
    replayInputs.Add(new{FailAt=failAt,Frames=prefix,Error=error});
}
File.WriteAllBytes(args[0],JsonSerializer.SerializeToUtf8Bytes(new{SourceCommit=pin,EntryInput=entryInput,EntryMillis=entryMillis,EntryChannelMillis=entryChannelMillis.Value,AfterRoster=afterRoster,AfterEntry=afterEntry,EntryFrames=entryFrames,EntryStorageWrites=entryWrites,EntrySaveAudit=entrySaveAudit,EntryEntropy=entropy,Setup=setup,Cases=cases,Blocked=blocked,Replay=new{Row=replayRow,Frames=restored,Faults=replayInputs},Reentry=new{Before=reentryBefore,After=reentryAfter,Locks=lockFrames},Consumer=consumer}));
File.WriteAllBytes(Path.Combine(directory,"login-proof.json"),JsonSerializer.SerializeToUtf8Bytes(new{Account=created.AccountId,LoginPassword=secret,Mac=mac}));
Console.WriteLine("CSHARP_BAG_PROTECTION_SOURCE_PASS cases=15 writes=10 replay=4 send-failures=4 original-c4=true original-c19=true");
Console.WriteLine("CSHARP_BAG_PROTECTION_HTTP_PASS auth=1 original-unequip=2 commands=15 c7-c4-locks=4");
Console.WriteLine("CSHARP_BAG_PROTECTION_LOCKED_MOVE_PASS attempts=1 saved=0");
Console.WriteLine("CSHARP_BAG_PROTECTION_ORDINARY_MOVE_PASS unlocks=2 moves=1 source-replay=true");
}
catch(Exception failure){Console.Error.WriteLine($"CSHARP_BAG_PROTECTION_SOURCE_FAIL checkpoint={checkpoint} type={failure.GetBaseException().GetType().Name}");Environment.ExitCode=1;}

sealed class FaultStream:MemoryStream{
    int fail=-1,position;
    public Action<ReadOnlyMemory<byte>>? BeforeSend;
    public void Reset(int at){fail=at;position=0;SetLength(0);Position=0;}
    public override ValueTask WriteAsync(ReadOnlyMemory<byte> value,CancellationToken token=default){BeforeSend?.Invoke(value);if(position++==fail)throw new IOException("Synthetic protection send failure");return base.WriteAsync(value,token);}
}
