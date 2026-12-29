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
    !Regex.IsMatch(options.Database,"^dnf100_story_display_source_[0-9]+$"))throw new InvalidDataException("Dedicated source database required");
string directory=Path.GetDirectoryName(Path.GetFullPath(args[0]))!;Directory.CreateDirectory(directory);
var config=new AppConfig();CharStore.InitializeMySql(config);
var log=new FileLog(Path.Combine(directory,"story-display-source-log"));
var store=new CharStore(config,log,Path.Combine(directory,"story-display-source-world"));
if(store.Counts()!=(0,0)||!store.CreateAccount("story_readers","fixture-only")||!store.CreateAccount("story_selection","fixture-only"))throw new InvalidDataException("Fresh source database required");
var host=new GameServer(config,store,log,new AuthPending());
var send=typeof(GameServer).GetMethod("SendAsync",hidden)!;
var dispatch=typeof(GameServer).GetMethod("DispatchAsync",hidden)!;
JsonElement Globals(){using var sql=new MySqlConnection(connection);sql.Open();using var command=new MySqlCommand("SELECT globals_json FROM cn100_world WHERE singleton=1",sql);return JsonSerializer.Deserialize<JsonElement>((string)command.ExecuteScalar()!);}
async Task<byte[][]> Frames(MemoryStream stream){using var capture=new MemoryStream(stream.ToArray(),writable:false);var frames=new List<byte[]>();while(capture.Position<capture.Length)frames.Add(await Wire.ReadServerFrameAsync(capture,CancellationToken.None));return frames.ToArray();}
var readers=new List<object>();
for(int index=0;index<5;index++)
{
    uint saved=new uint[]{0,1,17,50,100}[index];
    var role=store.CreateCharacter("story_readers",$"剧情{index:D2}",0,index,0)??throw new InvalidDataException("Source reader character");
    store.SaveNativeOptions(role.AccountId,role.Id,1438,BitConverter.GetBytes(saved));
    foreach(bool hide in new[]{true,false})foreach(int level in new[]{1,17,50,100})
    {
        store.SaveClientViews(store.ClientViews() with {HideStory=hide});
        var view=role with {Level=level};
        using var stream=new MemoryStream();
        var session=new GameSession{Authed=true,Account=view.AccountId,Selected=view,Phase="Town",Stream=stream,Perks=SoloPerks.Legacy};
        byte[] original=[9,8,7,6,5];
        await(Task)send.Invoke(host,[stream,session,(byte)0,(ushort)1370,original,"story-reader-source",false])!;
        readers.Add(new{Name=$"receipt-{saved}-level-{level}-hidden-{hide}",Row=view,HideStory=hide,Globals=Globals(),Original=original,Expected=store.StoryLevel(view),Frames=await Frames(stream)});
    }
}
var selectedRole=store.CreateCharacter("story_selection","剧情选角",0,0,0)??throw new InvalidDataException("Source selection character");
using var selectedStream=new MemoryStream();
var actor=new GameSession{Authed=true,Account=selectedRole.AccountId,Roster=store.ListCharacters(selectedRole.AccountId),Phase="CharacterList",NativeOptionsAccount=selectedRole.AccountId,Stream=selectedStream,Perks=SoloPerks.Legacy,GamePort=10019,IsLoopback=true};
var cases=new List<object>();
async Task<byte[][]> Call(ushort opcode,byte[] body){selectedStream.SetLength(0);selectedStream.Position=0;await(Task)dispatch.Invoke(host,[selectedStream,actor,"story-display-selection",opcode,body])!;return await Frames(selectedStream);}
async Task Step(string name,ushort opcode,byte[] body)
{
    var frames=await Call(opcode,body);
    var stories=frames.Where(frame=>frame[0]==0&&BitConverter.ToUInt16(frame,1)==1370).ToArray();
    if(opcode==1438 ? stories.Length!=0 : stories.Length!=1)throw new InvalidDataException("Actual source story send count: "+name);
    cases.Add(new{Name=name,Opcode=opcode,Body=body,Selected=actor.Selected,HideStory=store.ClientViews().HideStory,Globals=Globals(),Frames=stories});
}
store.SaveClientViews(store.ClientViews() with {HideStory=true});
await Step("default-hidden-selection",4,[0,0]);
await Step("default-hidden-post-entry",63,[]);
await Call(7,[]);
store.SaveClientViews(store.ClientViews() with {HideStory=false});
await Step("visible-old-missing-receipt-selection",4,[0,0]);
await Step("visible-old-missing-receipt-post-entry",63,[]);
await Step("visible-record-selected-level",1438,[99,0,0,0]);
await Call(7,[]);
await Step("visible-saved-receipt-selection",4,[0,0]);
await Step("visible-saved-receipt-post-entry",63,[]);
if(readers.Count!=40||cases.Count!=7)throw new InvalidDataException("Source story display coverage");
File.WriteAllBytes(args[0],JsonSerializer.SerializeToUtf8Bytes(new{SourceCommit=pin,ReaderCases=readers,SelectionCases=cases}));
Console.WriteLine("CSHARP_NATIVE_STORY_DISPLAY_PASS selection=7 readers=40 hidden=true visible=true old-receipt=true level-clamp=true");
