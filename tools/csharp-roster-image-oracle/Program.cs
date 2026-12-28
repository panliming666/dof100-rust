using System.Reflection;
using System.Text.Json;
using System.Buffers.Binary;
using FreshRoot;

if(args.Length!=1)throw new ArgumentException("explicit output path required");
string testClient=Path.Combine(Path.GetDirectoryName(Path.GetFullPath(args[0]))!,"empty-client-profile");
Directory.CreateDirectory(testClient);
SoloLogin.ConfigureRemoteClientDirectory(testClient);
if(ModCatalog.GalleryEnabled)throw new InvalidOperationException("factory gallery only");
var type=typeof(GameServer).GetNestedType("Festival",BindingFlags.NonPublic)??throw new InvalidOperationException("missing source Festival");
var allow=type.GetMethod("CanSelectImage",BindingFlags.Instance|BindingFlags.NonPublic)!;
var display=type.GetMethod("Images1767",BindingFlags.Instance|BindingFlags.NonPublic)!;
object Profile(byte group,ushort number,long until,bool forest){
    object value=Activator.CreateInstance(type,nonPublic:true)!;
    foreach(var (name,field) in new (string,object)[]{("RosterImageGroup",group),("RosterImageNumber",number),("DestinyImageUntil",until),("HasForestImage",forest)})
        type.GetProperty(name)!.SetValue(value,field);
    return value;
}
var cases=new List<object>();
void Case(string name,byte group,ushort number,long until,bool forest,byte targetGroup,ushort targetNumber,long now){
    var before=Profile(group,number,until,forest);
    bool accepted=(bool)allow.Invoke(before,new object[]{targetGroup,targetNumber,now})!;
    bool changed=accepted&&(group!=targetGroup||number!=targetNumber);
    var after=changed?Profile(targetGroup,targetNumber,until,forest):before;
    var body=new byte[3];body[0]=targetGroup;BinaryPrimitives.WriteUInt16LittleEndian(body.AsSpan(1),targetNumber);
    cases.Add(new{Name=name,Before=before,After=after,Body=body,Now=now,Changed=changed,Accepted=accepted,BeforeDisplay=(byte[])display.Invoke(before,new object[]{now})!,AfterDisplay=(byte[])display.Invoke(after,new object[]{now})!});
}
Case("basic-first",0,0,0,false,0,5,100);
Case("basic-invalid",0,0,0,false,0,6,100);
Case("basic-duplicate",0,5,0,false,0,5,100);
Case("no-destiny",0,0,0,false,1,5,100);
Case("no-forest",0,0,0,false,1,8,100);
Case("destiny-valid",0,0,200,false,1,5,100);
Case("destiny-boundary",1,5,100,false,1,5,100);
Case("destiny-expired",1,5,99,false,1,5,100);
Case("destiny-beyond-int",0,0,(long)int.MaxValue+1,false,1,5,100);
Case("forest-valid",0,0,0,true,1,8,100);
Case("forest-duplicate",1,8,0,true,1,8,100);
Case("both-owned",1,5,200,true,1,8,100);
Case("unknown-group",1,8,200,true,2,5,100);
Case("corrupt-selected-choice",2,2,200,true,0,1,100);
Case("expired-to-basic",1,5,99,true,0,3,100);
Case("two-owned-order",0,2,200,true,0,2,100);
File.WriteAllBytes(args[0],JsonSerializer.SerializeToUtf8Bytes(new{SourceCommit="68d38fbd5e2a26e6cbef6a500325a27299ddac1f",Cases=cases}));
Console.WriteLine($"CSHARP_ROSTER_IMAGE_PASS cases={cases.Count} gallery=false");
