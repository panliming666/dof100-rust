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
if(options.Server!="127.0.0.1"||options.Port!=33360||options.UserID!="cn100_audit"||!Regex.IsMatch(options.Database,"^dnf100_skill_command_legacy_source_[0-9]+$"))throw new InvalidDataException("Dedicated source database boundary");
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
    ("negative-clear",0,true,"Town"),("negative-replace",1,true,"Town"),
    ("detached-and-current",2,true,"Town"),("minimum-key-clear",3,false,"Town"),
    ("zero-and-negative-clear",4,true,"Town"),("maximum-key-clear",5,false,"Town"),
    ("positive-unchanged",6,true,"Town"),("negative-bad-length",7,false,"Town"),
    ("negative-bad-terminal",8,false,"Town"),("negative-save-failure",9,true,"Town"),
    ("negative-in-dungeon",10,false,"Dungeon"),("unselected-rejected",11,false,"CharacterList"),
    ("negative-duplicate-id",12,false,"Town"),("negative-send-failure",13,false,"Town")};
var cases=new List<object>();int writes=0;int declined=0;int ordinal=0;
foreach(var spec in specs)
{
    Console.WriteLine($"FIXTURE_CHECKPOINT skill_command_source index={ordinal}");
    string owner=$"skill_command_{ordinal++}";if(!store.CreateAccount(owner,secret))throw new InvalidDataException("Original source account");
    var row=store.CreateCharacter(owner,$"Command{ordinal:D2}",0,0,0)??throw new InvalidDataException("Original source character");
    ushort skill=checked((ushort)CharStore.GetSkills(row).Keys.Where(id=>id>0&&id<ushort.MaxValue).Order().First());
    var old=new Dictionary<int,byte[]>();
    switch(spec.Variant){
        case 2:old[-7]=[4];old[skill]=[4];break;
        case 3:old[int.MinValue]=[4];break;
        case 4:old[0]=[4];old[-1]=[4];break;
        case 5:old[int.MaxValue]=[4];break;
        case 6:old[skill]=[4];break;
        default:old[-7]=[4];break;
    }
    // This is a signed legacy data field, not an eligibility or skill grant.
    // Keep the actual CreateCharacter result and every qualification intact.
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
    byte[] body=spec.Variant switch{
        1 or 2 or 6 or 10=>Command(skill,4),7=>[1,(byte)skill,(byte)(skill>>8),2,4],
        8=>Command(skill,5),12=>[2,(byte)skill,(byte)(skill>>8),1,4,(byte)skill,(byte)(skill>>8),1,4],_=>[0]};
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
    bool rejected=spec.Variant is 7 or 8 or 9 or 11 or 12;
    await Capture(spec.Name,spec.Variant==9,!rejected&&spec.Variant!=6,!rejected,spec.Variant==13);
    if(spec.Repeat)await Capture(spec.Name+"-repeat",false,spec.Variant==9,true);
}
if(cases.Count!=20||writes!=9||declined!=5)throw new InvalidDataException("Legacy command source coverage");
File.WriteAllBytes(args[0],JsonSerializer.SerializeToUtf8Bytes(new{SourceCommit=pin,Cases=cases}));
Console.WriteLine("CSHARP_SKILL_COMMAND_LEGACY_PASS cases=20 writes=9 rejected=5 send-failures=1 original-c4=true signed-keys=true");
}
catch
{
    Console.Error.WriteLine("CSHARP_SKILL_COMMAND_LEGACY_FAIL unhandled=true");
    Environment.ExitCode=1;
}

sealed class FaultStream:MemoryStream
{
    bool fault;
    public void Reset(bool value){fault=value;SetLength(0);Position=0;}
    public override ValueTask WriteAsync(ReadOnlyMemory<byte> buffer,CancellationToken token=default){if(fault)throw new IOException("Synthetic ACK failure");return base.WriteAsync(buffer,token);}
}
