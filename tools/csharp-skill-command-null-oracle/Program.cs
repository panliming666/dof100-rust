using System.Reflection;
using System.Text;
using System.Text.Json;
using System.Text.Json.Nodes;
using System.Text.RegularExpressions;
using FreshRoot;
using MySqlConnector;

try
{
Encoding.RegisterProvider(CodePagesEncodingProvider.Instance);
const string pin="c1a8d2be81b08db83ca07f8595bc9188253f1f09";
const BindingFlags hidden=BindingFlags.Instance|BindingFlags.NonPublic;
if(args.Length!=1)throw new ArgumentException("Explicit output path required");
string connection=Environment.GetEnvironmentVariable("CN100_MYSQL_CONNECTION")??throw new InvalidDataException("Dedicated source database required");
string secret=Environment.GetEnvironmentVariable("CN100_SYNTHETIC_LOGIN_SECRET")??throw new InvalidDataException("Temporary fixture secret required");
if(!Regex.IsMatch(secret,"^[a-f0-9]{32}$"))throw new InvalidDataException("Temporary secret format");
var options=new MySqlConnectionStringBuilder(connection);
if(options.Server!="127.0.0.1"||options.Port!=33360||options.UserID!="cn100_audit"||!Regex.IsMatch(options.Database,"^dnf100_skill_command_null_source_[0-9]+$"))throw new InvalidDataException("Dedicated source database boundary");
string directory=Path.GetDirectoryName(Path.GetFullPath(args[0]))!;Directory.CreateDirectory(directory);
var config=new AppConfig();CharStore.InitializeMySql(config);
var log=new FileLog(Path.Combine(directory,"skill-command-source-log"));
var store=new CharStore(config,log,Path.Combine(directory,"skill-command-source-world"));
if(store.Counts()!=(0,0))throw new InvalidDataException("Fresh source database required");
using var sql=new MySqlConnection(connection);sql.Open();
string Physical()
{
    string[] Read(string text){using var command=new MySqlCommand(text,sql);using var reader=command.ExecuteReader();var values=new List<string>();while(reader.Read())values.Add(reader.GetString(0));return values.ToArray();}
    return JsonSerializer.Serialize(new{Accounts=Read("SELECT snapshot_json FROM cn100_accounts ORDER BY ordinal_value,account_id"),Characters=Read("SELECT snapshot_json FROM cn100_characters ORDER BY ordinal_value,character_id"),World=Read("SELECT CONCAT(revision,':',globals_json) FROM cn100_world"),Documents=Read("SELECT CONCAT(document_key,':',revision,':',payload) FROM cn100_documents ORDER BY document_key")});
}
long Revision(){using var command=new MySqlCommand("SELECT revision FROM cn100_world WHERE singleton=1",sql);return Convert.ToInt64(command.ExecuteScalar());}
async Task<byte[][]> Frames(MemoryStream stream){using var input=new MemoryStream(stream.ToArray(),false);var frames=new List<byte[]>();while(input.Position<input.Length)frames.Add(await Wire.ReadServerFrameAsync(input,CancellationToken.None));return frames.ToArray();}
byte[] Command(ushort skill,params byte[] keys)=>[1,(byte)skill,(byte)(skill>>8),(byte)keys.Length,..keys];
var dispatch=typeof(GameServer).GetMethod("DispatchAsync",hidden)!;
var render=typeof(GameServer).GetMethod("SkillPacketFor",hidden)!;
var commit=typeof(CharStore).GetMethod("CommitCharacterState",hidden,null,[typeof(CharRow),typeof(string)],null)!;
var specs=new (string Name,int Variant,bool Repeat,string Mode)[]{
    ("null-negative-clear",0,true,"Town"),("null-negative-replace",1,true,"Town"),
    ("null-minimum-clear",2,false,"Town"),("null-zero-clear",3,true,"Town"),
    ("null-and-current-replace",4,true,"Town"),("null-save-failure",5,true,"Town"),
    ("null-in-dungeon",6,false,"Dungeon"),("null-unselected",7,false,"CharacterList"),
    ("null-send-failure",8,false,"Town")};
var cases=new List<object>();int writes=0;int declined=0;int ordinal=0;
foreach(var spec in specs)
{
    Console.WriteLine($"FIXTURE_CHECKPOINT skill_command_source index={ordinal}");
    string owner=$"skill_command_{ordinal++}";if(!store.CreateAccount(owner,secret))throw new InvalidDataException("Original source account");
    var row=store.CreateCharacter(owner,$"Command{ordinal:D2}",0,0,0)??throw new InvalidDataException("Original source character");
    ushort skill=checked((ushort)CharStore.GetSkills(row).Keys.Where(id=>id>0&&id<ushort.MaxValue).Order().First());
    var old=new JsonObject();
    string key=spec.Variant==2?int.MinValue.ToString(System.Globalization.CultureInfo.InvariantCulture):spec.Variant==3?"0":"-7";
    old[key]=null;
    if(spec.Variant==4)old[skill.ToString(System.Globalization.CultureInfo.InvariantCulture)]=JsonSerializer.SerializeToNode(new byte[]{4});
    // Only this legacy metadata field differs from original CreateCharacter.
    // Non-positive entries never match a displayed positive skill in N19.
    var state=JsonNode.Parse(row.StateJson)!.AsObject();state["skill_commands"]=JsonSerializer.SerializeToNode(old);
    row=(CharRow?)commit.Invoke(store,[row,state.ToJsonString()])??throw new InvalidDataException("Original archived command map");
    string entryInput=Physical();
    var game=new GameServer(config,store,log,new AuthPending());using var stream=new FaultStream();
    var s=new GameSession{Authed=true,Account=owner,Roster=store.ListCharacters(owner),Phase="CharacterList",NativeOptionsAccount=owner,Stream=stream,Perks=SoloPerks.Legacy,GamePort=10019,IsLoopback=true};
    async Task Call(ushort opcode,byte[] payload){stream.Reset(false);await(Task)dispatch.Invoke(game,[stream,s,"skill-command-setup",opcode,payload])!;}
    await Call(4,[0,0]);if(s.Selected==null||s.Phase!="Town")throw new InvalidDataException("Original legacy map C4 prerequisite");
    var setup=new List<object>();
    if(spec.Mode=="Dungeon"){
        await Call(120,[]);setup.Add(new{Opcode=120,Body=Array.Empty<byte>()});
        if(s.Phase!="DungeonSelect")throw new InvalidDataException("Original C120 tutorial selection prerequisite");
        await Call(37,[]);setup.Add(new{Opcode=37,Body=Array.Empty<byte>()});
        if(s.Phase!="Dungeon"||s.Selected==null||s.DungeonId!=TutorialCatalog.For(s.Selected).Dungeon)
            throw new InvalidDataException("Original C37 loaded tutorial prerequisite");
    }
    if(spec.Mode=="CharacterList"){await Call(7,[]);setup.Add(new{Opcode=7,Body=Array.Empty<byte>()});if(s.Selected!=null)throw new InvalidDataException("Original C7 prerequisite");}
    byte[] body=spec.Variant is 1 or 4 or 6?Command(skill,4):[0];
    async Task Capture(string name,bool fault,bool expectWrite,bool expectSuccess,bool sendFault=false)
    {
        var before=Physical();long revision=Revision();var selected=s.Selected;
        byte[]? panel=selected==null?null:(byte[])render.Invoke(game,[s])!;
        if(fault){using var create=new MySqlCommand("CREATE TRIGGER command_save_fault BEFORE UPDATE ON cn100_characters FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='synthetic command save rejected'",sql);create.ExecuteNonQuery();}
        stream.Reset(sendFault);string? error=null;
        try{await(Task)dispatch.Invoke(game,[stream,s,"skill-command",(ushort)331,body])!;}
        catch(IOException ex)when(sendFault){error=ex.GetType().Name;}
        finally{if(fault){using var drop=new MySqlCommand("DROP TRIGGER command_save_fault",sql);drop.ExecuteNonQuery();}}
        var frames=await Frames(stream);long delta=Revision()-revision;
        if(delta!=(expectWrite?1:0)||sendFault!=(error!=null))throw new InvalidDataException("Original C331 storage/transport outcome mismatch");
        if(sendFault){if(frames.Length!=0||!s.TransportFailed)throw new InvalidDataException("Original failed ACK prefix");}
        else if(frames.Length!=1||frames[0][0]!=1||BitConverter.ToUInt16(frames[0],1)!=331||frames[0][16]!=(expectSuccess?1:0))throw new InvalidDataException("Original C331 ACK mismatch");
        if(expectWrite)writes++;if(!expectSuccess)declined++;
        cases.Add(new{Name=name,Owner=owner,Now=DateTimeOffset.UtcNow.ToUnixTimeSeconds(),Opcode=331,Body=body,Mode=spec.Mode,Skill=skill,Fault=fault,SendFault=sendFault,Error=error,Write=expectWrite,Success=expectSuccess,EntryInput=entryInput,Setup=setup,SelectedBefore=selected,Selected=s.Selected,Before=before,After=Physical(),BeforePanel=panel,AfterPanel=s.Selected==null?null:(byte[])render.Invoke(game,[s])!,Frames=frames,LoginBody=JsonSerializer.SerializeToUtf8Bytes(new{account=owner,password=secret,mac="aabbccddeec3"})});
    }
    bool rejected=spec.Variant is 5 or 7;
    await Capture(spec.Name,spec.Variant==5,!rejected,!rejected,spec.Variant==8);
    if(spec.Repeat)await Capture(spec.Name+"-repeat",false,spec.Variant==5,true);
}
if(cases.Count!=14||writes!=8||declined!=2)throw new InvalidDataException("Legacy command source coverage");
File.WriteAllBytes(args[0],JsonSerializer.SerializeToUtf8Bytes(new{SourceCommit=pin,Cases=cases}));
Console.WriteLine("CSHARP_SKILL_COMMAND_NULL_PASS cases=14 writes=8 rejected=2 send-failures=1 original-c4=true nonpositive-null=true");
}
catch
{
    Console.Error.WriteLine("CSHARP_SKILL_COMMAND_NULL_FAIL unhandled=true");
    Environment.ExitCode=1;
}

sealed class FaultStream:MemoryStream
{
    bool fault;
    public void Reset(bool value){fault=value;SetLength(0);Position=0;}
    public override ValueTask WriteAsync(ReadOnlyMemory<byte> buffer,CancellationToken token=default){if(fault)throw new IOException("Synthetic ACK failure");return base.WriteAsync(buffer,token);}
}
