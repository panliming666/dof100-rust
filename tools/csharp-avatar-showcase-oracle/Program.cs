using System.Text.Json;
using System.Text.Json.Nodes;
using System.Text.RegularExpressions;
using FreshRoot;

const string pin = "fd72e69992bcdf9cf46257469944832420df8a28";
if (args.Length != 1 || Environment.GetEnvironmentVariable("SOURCE_COMMIT") != pin)
    throw new ArgumentException("Explicit source pin and output required");
string producer = Environment.GetEnvironmentVariable("RUST_COMMIT") ?? "";
if (!Regex.IsMatch(producer,"^[a-f0-9]{40}$")) throw new ArgumentException("Rust commit required");
const string owner="showcase_model_observation";
const long now=1_800_000_000;
var root=JsonNode.Parse(CharStore.NewState(0,100,0))!.AsObject();
root["avatar_inventory"]=JsonSerializer.SerializeToNode(new long[][]{[2,39032,3,123,1,AvatarOptionRules.Default(39032)]});
root["worn_avatars"]=JsonSerializer.SerializeToNode(new long[][]{[1,42603,3,456,AvatarOptionRules.Default(42603)]});
root["equipment"]=JsonSerializer.SerializeToNode(new long[][]{[1,42603]});
root["opaque"]=JsonNode.Parse("{\"value\":[null,42,\"preserve\"]}");
string state=root.ToJsonString();
var row=new CharRow(1,owner,0,"Showcase",100,0,state);
var observed=CharStore.OrdinaryShowcaseReferences(row,owner,1,now)!;
if(observed.Length!=2)throw new InvalidOperationException("Original observation fixture");
var bag=observed.Single(x=>!x.Worn);
var worn=observed.Single(x=>x.Worn);
var defaults=AvatarShowcaseModel.Default();
var next=new AvatarShowcaseData(1,0,[new(1,"收藏",[bag]),new(0,"当前",[])]);
var cases=new List<object>();
void Add(string name,string input,AvatarShowcaseData data,AvatarShowcaseRef[] refs)
{
    var read=AvatarShowcaseModel.Read(input);
    var projection=AvatarShowcaseModel.Project(data,refs);
    string? plan=AvatarShowcaseModel.Plan(input,data,refs);
    cases.Add(new {Name=name,State=input,Data=data,Observed=refs,Read=read,Project=projection,
        Plan=plan==null?null:JsonNode.Parse(plan),OriginalKept=plan!=null && plan==input,
        RepeatKept=plan!=null && AvatarShowcaseModel.Plan(plan,data,refs)==plan});
}
Add("default-no-write",state,defaults,observed);
Add("metadata-order",state,next,observed);
Add("stale-reference",state,next,[bag with{Started=999},worn]);
Add("duplicate-observed",state,next,[bag,bag,worn]);
Add("active-change",state,new(1,1,[new(0,"旧页",[bag]),new(1,"新页",[])]),observed);
foreach(string invalid in new[]{"", "null","[]","42","{\"avatar_showcase\":null}","{\"avatar_showcase\":{\"Version\":2}}"})
    Add("bad-read-"+cases.Count,invalid,next,observed);
foreach(string name in new[]{"", "bad\nname", "bad\u0085name",new string('x',32),new string('x',33),string.Concat(Enumerable.Repeat("😀",16)),string.Concat(Enumerable.Repeat("😀",17))})
    Add("name-"+cases.Count,state,new(1,0,[new(0,"当前",[]),new(1,name,[bag])]),observed);
foreach(int version in new[]{0,2,int.MaxValue}) Add("version-"+version,state,next with{Version=version},observed);
Add("duplicate-pages",state,new(1,0,[new(0,"A",[]),new(0,"B",[])]),observed);
Add("active-items",state,new(1,0,[new(0,"A",[worn]),new(1,"B",[])]),observed);
Add("duplicate-part",state,new(1,0,[new(0,"A",[]),new(1,"B",[bag,bag with{Slot=3}])]),[bag,bag with{Slot=3},worn]);
var invalidRefs=new[]{bag with{Slot=-1},bag with{Item=0},bag with{Item=uint.MaxValue},bag with{Period=0},bag with{Period=4},bag with{Started=-1},bag with{Part=8},worn with{Slot=2}};
foreach(var invalid in invalidRefs)Add("reference-"+cases.Count,state,next,[invalid,worn]);
var planned=AvatarShowcaseModel.Plan(state,next,observed)!;
Add("saved-no-op",planned,next,observed);
Add("saved-stale-project",planned,next,[worn]);
Add("observed-worn-order",state,defaults,[worn with{Slot=7,Part=7},worn with{Slot=0,Part=0},bag]);
File.WriteAllBytes(args[0],JsonSerializer.SerializeToUtf8Bytes(new{Schema=1,SourceCommit=pin,RustCommit=producer,Scope="detached-model-only",Cases=cases}));
Console.WriteLine($"CSHARP_FD72_SHOWCASE_MODEL_PASS cases={cases.Count} no-mysql=true no-asset-operations=true");
