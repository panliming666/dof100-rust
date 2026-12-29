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
List<object> FullCases()
{
    var encode=typeof(GameServer).GetMethod("SwitchPacket",BindingFlags.Static|BindingFlags.NonPublic)!;
    var values=new List<object>();
    void Full(string name,SkillSwitchCN.Loadout view)=>values.Add(new{Name=name,View=view,
        Body=(byte[])encode.Invoke(null,[view,null])!,ClearBody=(byte[])encode.Invoke(null,[view with{Skill=0},null])!,
        DeltaFromEmpty=(byte[])encode.Invoke(null,[view,new SkillSwitchCN.Loadout(view.Skill,[])])!,
        DeltaToEmpty=(byte[])encode.Invoke(null,[new SkillSwitchCN.Loadout(view.Skill,[]),view])!});
    Full("empty-zero",SkillSwitchCN.Empty);Full("empty-selected",new(38,[]));Full("empty-max",new(ushort.MaxValue,[]));
    for(byte target=0;target<38;target++)Full($"target-{target}",new(38,[new(target,(byte)(target%8),(ushort)(target+1),1000+target)]));
    Full("first-duplicate-wins",new(38,[new(12,3,12,123),new(12,0,9,456)]));
    Full("unlisted-target-ignored",new(38,[new(255,255,ushort.MaxValue,789)]));
    if(values.Count!=43)throw new InvalidDataException("Original pure switch coverage");
    return values;
}
List<object> DenseCases()
{
    var encode=typeof(GameServer).GetMethod("SwitchPacket",BindingFlags.Static|BindingFlags.NonPublic)!;
    return new ushort[]{0,38}.Select(skill=>{
        var view=new SkillSwitchCN.Loadout(skill,Enumerable.Range(0,38).Select(t=>new SkillSwitchCN.Part((byte)t,3,(ushort)t,1000+t)).ToArray());
        var state=JsonSerializer.Serialize(new Dictionary<string,object>{{SkillSwitchCN.Key,view}});
        // A pure malformed-archive reader case, not a qualified dense loadout.
        var record=new CharRow(1,"projection",0,"Projection",1,0,state);
        return (object)new{View=view,State=state,Role=record,ReadAccepted=SkillSwitchCN.Read(record)!=null,
            Body=(byte[])encode.Invoke(null,[view,null])!,ClearBody=(byte[])encode.Invoke(null,[view with{Skill=0},null])!};
    }).ToList();
}
if(args is ["--dense-pure",var denseOutput])
{
    var values=DenseCases();var path=Path.GetFullPath(denseOutput);Directory.CreateDirectory(Path.GetDirectoryName(path)!);
    File.WriteAllBytes(path,JsonSerializer.SerializeToUtf8Bytes(new{SourceCommit=pin,Pure=true,Dense=values}));
    Console.WriteLine("CSHARP_SWITCH_C1_DENSE_PURE_PASS cases=2 parts=38 saved-reader-rejected=true mysql=false");
    return;
}
if(args is ["--pure",var pureOutput])
{
    var values=FullCases();var path=Path.GetFullPath(pureOutput);Directory.CreateDirectory(Path.GetDirectoryName(path)!);
    File.WriteAllBytes(path,JsonSerializer.SerializeToUtf8Bytes(new{SourceCommit=pin,Pure=true,Full=values}));
    Console.WriteLine("CSHARP_SWITCH_C1_PURE_PASS full=43 targets=38 original-switch-packet=true mysql=false");
    return;
}
if(args.Length!=1)throw new ArgumentException("Explicit output path required");
string connection=Environment.GetEnvironmentVariable("CN100_MYSQL_CONNECTION")??throw new InvalidDataException("Dedicated source connection required");
string secret=Environment.GetEnvironmentVariable("CN100_SYNTHETIC_LOGIN_SECRET")??throw new InvalidDataException("Temporary fixture secret required");
if(!Regex.IsMatch(secret,"^[a-f0-9]{32}$"))throw new InvalidDataException("Temporary fixture secret format");
var options=new MySqlConnectionStringBuilder(connection);
if(options.Server!="127.0.0.1"||options.Port!=33360||options.UserID!="cn100_audit"||!Regex.IsMatch(options.Database,"^dnf100_switch_c1_source_[0-9]+$"))throw new InvalidDataException("Dedicated source database required");
string directory=Path.GetDirectoryName(Path.GetFullPath(args[0]))!;Directory.CreateDirectory(directory);
var config=new AppConfig();CharStore.InitializeMySql(config);
var log=new FileLog(Path.Combine(directory,"switch-c1-source-log"));
var store=new CharStore(config,log,Path.Combine(directory,"switch-c1-source-world"));
if(store.Counts()!=(0,0)||!store.CreateAccount("switch_c1",secret))throw new InvalidDataException("Fresh source database required");
var row=store.CreateCharacter("switch_c1","完整强化",0,0,1)??throw new InvalidDataException("Source character");
store.AddExp(row.AccountId,row.Id,CharStore.TotalExpForLevel(35));row=store.FindCharacter(row.Id)!;
using var sql=new MySqlConnection(connection);sql.Open();
string Physical()
{
    string[] Rows(string query){using var cmd=new MySqlCommand(query,sql);using var rd=cmd.ExecuteReader();var result=new List<string>();while(rd.Read())result.Add(rd.GetString(0));return result.ToArray();}
    return JsonSerializer.Serialize(new{Accounts=Rows("SELECT snapshot_json FROM cn100_accounts ORDER BY ordinal_value,account_id"),Characters=Rows("SELECT snapshot_json FROM cn100_characters ORDER BY ordinal_value,character_id"),World=Rows("SELECT CONCAT(revision,':',globals_json) FROM cn100_world"),Documents=Rows("SELECT CONCAT(document_key,':',revision,':',payload) FROM cn100_documents ORDER BY document_key")});
}
async Task<byte[][]> Frames(MemoryStream stream){using var input=new MemoryStream(stream.ToArray(),false);var frames=new List<byte[]>();while(input.Position<input.Length)frames.Add(await Wire.ReadServerFrameAsync(input,CancellationToken.None));return frames.ToArray();}
ushort Op(byte[] frame)=>BitConverter.ToUInt16(frame,1);
byte[] Binding(ushort skill,byte target,byte list,ushort slot)=>[..BitConverter.GetBytes(skill),target,list,..BitConverter.GetBytes(slot)];
byte[] Learn(bool refund=false)=>[0,1,38,0,refund?(byte)1:(byte)0,1,0];
var dispatch=typeof(GameServer).GetMethod("DispatchAsync",hidden)!;
var original=typeof(GameServer).GetMethod("SwitchPacket",BindingFlags.Static|BindingFlags.NonPublic)!;
var full=FullCases();
var game=new GameServer(config,store,log,new AuthPending());using var stream=new MemoryStream();
var s=new GameSession{Authed=true,Account=row.AccountId,Roster=store.ListCharacters(row.AccountId),Phase="CharacterList",NativeOptionsAccount=row.AccountId,Stream=stream,Perks=SoloPerks.Legacy,GamePort=10019,IsLoopback=true};
var steps=new List<object>();var deltas=new List<object>();
async Task Step(string name,ushort opcode,byte[] body,bool fault=false)
{
    Console.WriteLine($"FIXTURE_CHECKPOINT switch_c1_source index={steps.Count}");
    var selected=s.Selected;var before=Physical();var prior=selected==null?SkillSwitchCN.Empty:store.ActiveSwitch(selected);long now=DateTimeOffset.UtcNow.ToUnixTimeSeconds();
    if(fault){using var create=new MySqlCommand("CREATE TRIGGER switch_c1_save_fault BEFORE UPDATE ON cn100_characters FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='synthetic switch save rejected'",sql);create.ExecuteNonQuery();}
    stream.SetLength(0);stream.Position=0;
    try{await(Task)dispatch.Invoke(game,[stream,s,"switch-c1",opcode,body])!;}
    finally{if(fault){using var drop=new MySqlCommand("DROP TRIGGER switch_c1_save_fault",sql);drop.ExecuteNonQuery();}}
    var frames=await Frames(stream);var next=s.Selected==null?SkillSwitchCN.Empty:store.ActiveSwitch(s.Selected);
    steps.Add(new{Name=name,Opcode=opcode,Body=body,Fault=fault,Now=now,SelectedBefore=selected,Selected=s.Selected,Before=before,After=Physical(),Prior=prior,Active=next,Frames=frames,SwitchFrames=frames.Where(f=>f[0]==0&&Op(f) is 1360 or 1361).ToArray()});
    deltas.Add(new{Prior=prior,Next=next,Body=(byte[])original.Invoke(null,[next,prior])!});
}
await Step("initial-c4",4,[0,0]);
if(CharStore.GetSkills(s.Selected!).TryGetValue(38,out var skill)&&skill.Level>0)throw new InvalidDataException("Original optional skill prerequisite");
await Step("original-learn",29,Learn());
if(!CharStore.GetSkills(s.Selected!).TryGetValue(38,out skill)||skill.Level<1)throw new InvalidDataException("Original skill training prerequisite");
await Step("select",1421,Binding(38,38,49,ushort.MaxValue));
await Step("bind-worn",1421,Binding(38,12,3,12));
if(store.ActiveSwitch(s.Selected!).Skill!=38||store.ActiveSwitch(s.Selected!).Parts.Length!=1)throw new InvalidDataException("Original selected weapon prerequisite");
await Step("repeat-bind",1421,Binding(38,12,3,12));
await Step("bad-body",1421,[1]);
await Step("clear-selected",1421,Binding(0,38,49,ushort.MaxValue));
await Step("reselect",1421,Binding(38,38,49,ushort.MaxValue));
await Step("save-fault-clear",1421,Binding(0,38,49,ushort.MaxValue),true);
await Step("roster",7,[]);await Step("restored-c4",4,[0,0]);
await Step("reset-bound",483,[0,0]);await Step("repeat-reset",483,[0,0]);
await Step("relearn-bound",29,Learn());await Step("refund-bound",29,Learn(true));
await Step("refund-rejected",29,Learn(true));await Step("final-relearn",29,Learn());
int fullSnapshots=0;
foreach(var step in steps.Select(step=>JsonSerializer.SerializeToElement(step)))
{
    var view=step.GetProperty("Active").Deserialize<SkillSwitchCN.Loadout>()!;
    var frames=step.GetProperty("SwitchFrames").EnumerateArray().Select(f=>f.GetBytesFromBase64()).Where(f=>Op(f)==1361).ToArray();
    fullSnapshots+=frames.Length;
    if(frames.Any(f=>f.Length!=209||f[18]!=38))throw new InvalidDataException("Original full 38 selector length");
    if(frames.Length==2&&(BitConverter.ToUInt16(frames[0],16)!=0||BitConverter.ToUInt16(frames[1],16)!=view.Skill))throw new InvalidDataException("Original clear replay order");
}
if(full.Count!=43||steps.Count!=17||fullSnapshots!=22)throw new InvalidDataException("Original switch coverage");
var faults=new List<object>();
for(int failAt=0;failAt<5;failAt++)
{
    var owner=new GameServer(config,store,log,new AuthPending());using var output=new FaultStream();
    var live=new GameSession{Authed=true,Account=row.AccountId,Roster=store.ListCharacters(row.AccountId),Phase="CharacterList",NativeOptionsAccount=row.AccountId,Stream=output,Perks=SoloPerks.Legacy,GamePort=10019,IsLoopback=true};
    await(Task)dispatch.Invoke(owner,[output,live,"switch-c1-fault-setup",(ushort)4,new byte[]{0,0}])!;
    if(store.ActiveSwitch(live.Selected!).Skill!=38)throw new InvalidDataException("Original nonzero fault prerequisite");
    var before=Physical();var selected=live.Selected;var active=store.ActiveSwitch(selected!);output.Reset(failAt);string? error=null;
    try{await(Task)dispatch.Invoke(owner,[output,live,"switch-c1-fault",(ushort)1421,new byte[]{1}])!;}
    catch(Exception ex){error=(ex is TargetInvocationException?ex.InnerException!:ex).GetType().Name;}
    var frames=await Frames(output);var after=Physical();
    if(error==null||frames.Length!=failAt||before!=after)throw new InvalidDataException("Original switch failed prefix");
    faults.Add(new{FailAt=failAt,Now=DateTimeOffset.UtcNow.ToUnixTimeSeconds(),Selected=selected,Active=active,Before=before,After=after,Frames=frames,Error=error,live.TransportFailed});
}
var denseSend=new List<object>();
var sendInventory=typeof(GameServer).GetMethod("SendSwitchInventoryAsync",hidden)!;
var commitState=typeof(CharStore).GetMethod("CommitCharacterState",hidden,null,[typeof(CharRow),typeof(string)],null)!;
foreach(var pure in DenseCases().Select(value=>JsonSerializer.SerializeToElement(value)))
{
    var actual=store.FindCharacter(row.Id)!;var root=JsonNode.Parse(actual.StateJson)!.AsObject();
    root[SkillSwitchCN.Key]=JsonNode.Parse(pure.GetProperty("State").GetString()!)![SkillSwitchCN.Key]!.DeepClone();
    var archived=(CharRow?)commitState.Invoke(store,[actual,root.ToJsonString()])??throw new InvalidDataException("Original dense archive save");
    var active=store.ActiveSwitch(archived);using var output=new MemoryStream();
    var owner=new GameSession{Selected=archived,Account=archived.AccountId,Phase="Town",Stream=output,Perks=SoloPerks.Legacy};
    await(Task)sendInventory.Invoke(game,[output,owner,"dense-reader-inventory"])!;
    var frames=await Frames(output);
    if(SkillSwitchCN.Read(archived)!=null||active.Skill!=0||active.Parts.Length!=0||frames.Length!=1||Op(frames[0])!=1361||!frames[0].AsSpan(16).SequenceEqual((byte[])original.Invoke(null,[SkillSwitchCN.Empty,null])!))throw new InvalidDataException("Original dense saved archive must degrade to empty");
    denseSend.Add(new{Role=archived,Active=active,Frames=frames,ReadAccepted=false,Direct=pure});
}
File.WriteAllBytes(args[0],JsonSerializer.SerializeToUtf8Bytes(new{SourceCommit=pin,Full=full,Deltas=deltas,Steps=steps,Faults=faults,DenseSend=denseSend,LoginBody=JsonSerializer.SerializeToUtf8Bytes(new{account=row.AccountId,password=secret,mac="aabbccddeec1"})}));
Console.WriteLine("CSHARP_SWITCH_C1_DENSE_SEND_PASS cases=2 saved-reader-rejected=true actual-send-empty=true");
Console.WriteLine($"CSHARP_SWITCH_C1_PASS full={full.Count} steps={steps.Count} faults=5 targets=38 clear-replay=true actual-dispatch=true");

sealed class FaultStream:MemoryStream
{
    int failAfter=-1,writes;
    public void Reset(int value){failAfter=value;writes=0;SetLength(0);Position=0;}
    public override ValueTask WriteAsync(ReadOnlyMemory<byte> buffer,CancellationToken token=default){if(writes++==failAfter)throw new IOException("Synthetic switch send failure");return base.WriteAsync(buffer,token);}
}
