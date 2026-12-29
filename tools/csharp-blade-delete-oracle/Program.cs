using FreshRoot;
using System.Security.Cryptography;
using System.Text.Json;

if(args.Length==2&&args[0] is "--network" or "--conversion-failure" or "--delete-failure" or "--registered-off"){
    try{await NativeBladeDeleteNetwork.Read(Path.GetFullPath(args[1]),args[0]=="--conversion-failure",args[0]=="--delete-failure",args[0]=="--registered-off");}
    catch(Exception error){Console.Error.WriteLine("CSHARP_BLADE_DELETE_FAILURE type="+error.GetType().Name);Console.Error.WriteLine(error);Environment.ExitCode=1;return;}
    args=[Path.GetFullPath(args[1])+".guard.json"];
}

const string pin="fd72e69992bcdf9cf46257469944832420df8a28";
if(args.Length!=1 || Environment.Version.Major!=10 || Environment.GetEnvironmentVariable("SOURCE_COMMIT")!=pin)
    throw new InvalidDataException("Explicit fixed original BladeSong deletion guard");
var inputs=new (string Name,string State)[]{
    ("ordinary","{}"),("state-null","null"),("invalid-json","{"),
    ("blade-null","{\"blade_song\":null}"),("blade-array","{\"blade_song\":[]}"),
    ("blade-number","{\"blade_song\":1}"),("blade-text","{\"blade_song\":\"legacy\"}"),
    ("blade-empty","{\"blade_song\":{}}"),
    ("converted-true","{\"blade_song\":{\"converted\":true}}"),
    ("converted-false","{\"blade_song\":{\"converted\":false}}"),
    ("converted-null","{\"blade_song\":{\"converted\":null}}"),
    ("converted-number","{\"blade_song\":{\"converted\":1}}"),
    ("converted-text","{\"blade_song\":{\"converted\":\"true\"}}"),
    ("converted-case","{\"blade_song\":{\"Converted\":true}}"),
    ("train-camel","{\"blade_song\":{\"trainLevel\":42,\"trainExp\":123,\"claimed\":[\"a\",\"a\"]}}"),
    ("train-underscore","{\"blade_song\":{\"train_level\":43,\"train_exp\":124,\"converted_reason\":\"archive\"}}"),
    ("claimed-null","{\"blade_song\":{\"claimed\":null}}"),
    ("claimed-mixed","{\"blade_song\":{\"claimed\":[1,null,\"a\"]}}")};
var cases=new List<object>();
foreach(var input in inputs)
foreach(int level in new[]{-1,0,1,99,100,101})
foreach(bool ended in new[]{false,true})
{
    var row=new CharRow(1,"blade_delete",0,"BladeProbe",level,0,input.State);
    var parsed=BladeSongRestrictions.Parse(row);
    bool restricted=BladeSongRestrictions.IsRestricted(row,ended),canDelete=BladeSongRestrictions.CanDelete(row,ended);
    if(canDelete==restricted)throw new InvalidDataException("Original inverse guard");
    cases.Add(new{input.Name,Row=row,EventEnded=ended,Parsed=parsed,Restricted=restricted,CanDelete=canDelete});
}
cases.Add(new{Name="null-row",Row=(CharRow?)null,EventEnded=false,Parsed=BladeSongRestrictions.Parse(null!),Restricted=BladeSongRestrictions.IsRestricted(null!),CanDelete=BladeSongRestrictions.CanDelete(null!)});
File.WriteAllBytes(args[0],JsonSerializer.SerializeToUtf8Bytes(new{Schema=1,SourceCommit=pin,AssemblySha256=Convert.ToHexString(SHA256.HashData(File.ReadAllBytes(typeof(CharStore).Assembly.Location))).ToLowerInvariant(),Cases=cases,Host=false,Store=false}));
Console.WriteLine($"CSHARP_FD72_BLADE_DELETE_GUARD_PASS cases={cases.Count} host=false store=false");
