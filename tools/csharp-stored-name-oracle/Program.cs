using System.Reflection;
using System.Text;
using System.Text.Json;
using FreshRoot;
Encoding.RegisterProvider(CodePagesEncodingProvider.Instance);
try{
const string pin="fd72e69992bcdf9cf46257469944832420df8a28";
if(args.Length!=2||Environment.Version.Major!=10||Environment.GetEnvironmentVariable("SOURCE_COMMIT")!=pin)throw new InvalidDataException("Fixed pure source context");
bool pure=args[0]=="--pure"; var source=pure?default:JsonSerializer.Deserialize<JsonElement>(File.ReadAllText(args[0]));if(!pure&&source.GetProperty("SourceCommit").GetString()!=pin)throw new InvalidDataException("Actual original prototype pin");
var prototype=pure?new CharRow(1,"stored_name_pure",0,"Original",1,0,"{}"):source.GetProperty("Cases")[0].GetProperty("SelectedBefore").Deserialize<CharRow>()!;
byte[]? template=pure?S100LogBytes.TownUserInfo637.ToArray():null;if(!pure)foreach(var step in source.GetProperty("Setup").EnumerateArray())foreach(var value in step.GetProperty("Frames").EnumerateArray()){var frame=value.GetBytesFromBase64();if(frame[0]==0&&BitConverter.ToUInt16(frame,1)==2&&frame[16]==1){template=frame[16..];break;}if(template!=null)break;}
if(template==null)throw new InvalidDataException("Actual source town actor template");
var write=typeof(Packets).GetMethod("PutStr32Gbk",BindingFlags.Static|BindingFlags.NonPublic)!;
var fill=typeof(GameServer).GetMethod("FillActorName",BindingFlags.Static|BindingFlags.NonPublic)!;
var read=typeof(GameServer).GetMethod("TryDecodeClientName",BindingFlags.Static|BindingFlags.NonPublic)!;
string[] inputs=[new string('A',11),new string('A',12),new string('A',13),"角色名字测试","角色名字测试甲","ABC角色名字测","ABCDEFG角色名","😀😀😀","😀😀😀A","", "A\tB","A\nB",new string('A',128),new string('A',129),"\uFFFF","𐀀", "\uFFFD",new string((char)0xd800,1),new string((char)0xdc00,1)];
var cases=new List<object>();
foreach(var text in inputs){var raw=Encoding.GetEncoding(54936).GetBytes(text);var bytes=new List<byte>();write.Invoke(null,[bytes,text]);var row=prototype with{Name=text};var roster=Packets.Roster([row],50);object?[] parameters=[raw,0,raw.Length,12,null];bool create=(bool)read.Invoke(null,parameters)!;
byte[]? actor=null;string? error=null;try{actor=(byte[])fill.Invoke(null,[template,new GameSession{Selected=row}])!;}catch(Exception ex){error=ex.GetBaseException().GetType().Name;}
if((raw.Length is 0 or >128)!=(error=="InvalidDataException"))throw new InvalidDataException("Original actor display boundary");
cases.Add(new{Units=text.Select(c=>(ushort)c).ToArray(),ScalarString=!text.Any(char.IsSurrogate)||!text.Any(c=>char.IsSurrogate(c))||Valid(text),Bytes=bytes.ToArray(),Roster=roster,Actor=actor,ActorError=error,NewNameAccepted=create});}
File.WriteAllBytes(args[1],JsonSerializer.SerializeToUtf8Bytes(new{SourceCommit=pin,Prototype=prototype,Template=template,Cases=cases}));
Console.WriteLine("CSHARP_STORED_NAME_PURE_PASS cases=19 source-roster=true actor-bound128=true write-admission12=true");
}catch(Exception ex){Console.Error.WriteLine("CSHARP_STORED_NAME_PURE_FAIL type="+ex.GetBaseException().GetType().Name);Environment.ExitCode=1;}
static bool Valid(string text){for(int i=0;i<text.Length;i++){if(char.IsHighSurrogate(text[i])){if(i+1==text.Length||!char.IsLowSurrogate(text[++i]))return false;}else if(char.IsLowSurrogate(text[i]))return false;}return true;}
