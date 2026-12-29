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
var observations=new List<object>();
void Observe(string name,CharRow input,string who=owner,int character=1,long at=now) => observations.Add(new {
    Name=name,Row=input,Owner=who,Character=character,Now=at,Expected=CharStore.OrdinaryShowcaseReferences(input,who,character,at)
});
CharRow Set(string key,JsonNode? value) {
    var edit=JsonNode.Parse(state)!.AsObject();edit[key]=value;return row with{StateJson=edit.ToJsonString()};
}
CharRow Remove(params string[] keys) {
    var edit=JsonNode.Parse(state)!.AsObject();foreach(var key in keys)edit.Remove(key);return row with{StateJson=edit.ToJsonString()};
}
JsonNode Bag(long slot=2,long item=39032,long period=3,long started=123,long count=1) =>
    JsonSerializer.SerializeToNode(new long[][]{[slot,item,period,started,count,AvatarOptionRules.Default(item)]})!;
JsonNode Worn(long slot=1,long item=42603,long period=3) =>
    JsonSerializer.SerializeToNode(new long[][]{[slot,item,period,456,AvatarOptionRules.Default(item)]})!;
Observe("original",row);
Observe("wrong-owner",row,"another-owner");
Observe("wrong-character",row,character:2);
Observe("zero-character",row,character:0);
Observe("negative-time",row,at:-1);
Observe("missing-bag",Remove("avatar_inventory"));
Observe("null-bag",Set("avatar_inventory",null));
Observe("short-bag",Set("avatar_inventory",JsonNode.Parse("[[2,39032,3,123,1]]")));
Observe("string-bag",Set("avatar_inventory",JsonValue.Create("invalid")));
Observe("duplicate-bag",Set("avatar_inventory",JsonNode.Parse("[[2,39032,3,123,1,0],[2,39032,3,123,1,0]]")));
Observe("stacked-avatar",Set("avatar_inventory",Bag(count:2)));
Observe("expired-avatar",Set("avatar_inventory",Bag(period:1,started:1)));
Observe("negative-start",Set("avatar_inventory",Bag(started:-1)));
Observe("deadline-overflow",Set("avatar_inventory",Bag(period:1,started:long.MaxValue)));
Observe("permanent-max-start",Set("avatar_inventory",Bag(started:long.MaxValue)));
Observe("legacy-last",Set("avatar_inventory",Bag(slot:201)));
Observe("outside-legacy",Set("avatar_inventory",Bag(slot:202)));
var expanded=Set("avatar_inventory",Bag(slot:479));
var expandedState=JsonNode.Parse(expanded.StateJson)!.AsObject();expandedState["avatar_expansion_stage"]=45;
Observe("expanded-last",expanded with{StateJson=expandedState.ToJsonString()});
expandedState["avatar_inventory"]=Bag(slot:480);
Observe("expanded-outside",expanded with{StateJson=expandedState.ToJsonString()});
expandedState["avatar_inventory"]=Bag(slot:120);expandedState["avatar_expansion_stage"]=-1;
Observe("invalid-expansion",expanded with{StateJson=expandedState.ToJsonString()});
Observe("null-worn",Set("worn_avatars",null));
Observe("duplicate-worn",Set("worn_avatars",JsonNode.Parse("[[1,42603,3,456,0],[1,42603,3,456,0]]")));
Observe("wrong-part",Set("worn_avatars",Worn(slot:7)));
Observe("empty-equipment",Set("equipment",new JsonArray()));
Observe("duplicate-equipment",Set("equipment",JsonNode.Parse("[[1,42603],[1,42603]]")));
Observe("weak-equipment",Set("equipment",JsonNode.Parse("[[1,\"ignored\",42603]]")));
Observe("expired-worn",Set("equipment_craft",JsonNode.Parse("{\"65537\":{\"Item\":42603,\"GrowthUntil\":1}}")));
long equipmentDeadline=DateTimeOffset.UtcNow.ToUnixTimeSeconds()+86400;
Observe("active-worn",Set("equipment_craft",JsonSerializer.SerializeToNode(new Dictionary<string,object>{{"65537",new{Item=42603,GrowthUntil=equipmentDeadline}}})));
Observe("wrong-craft-item",Set("equipment_craft",JsonNode.Parse("{\"65537\":{\"Item\":1,\"GrowthUntil\":1}}")));
Observe("invalid-json",row with{StateJson=""});
Observe("nonobject-json",row with{StateJson="[]"});
Observe("missing-avatars",Remove("avatar_inventory","worn_avatars"));
Observe("extra-bag-cell",Set("avatar_inventory",JsonNode.Parse("[[2,39032,3,123,1,0,\"extra\"]]")));
Observe("int64-overflow",Set("avatar_inventory",JsonNode.Parse("[[2,39032,3,9223372036854775808,1,0]]")));
Observe("fractional-cell",Set("avatar_inventory",JsonNode.Parse("[[2,39032,3,123.5,1,0]]")));
Observe("zero-count",Set("avatar_inventory",Bag(count:0)));
Observe("zero-template",Set("avatar_inventory",JsonNode.Parse("[[2,0,3,123,1,0]]")));
Observe("zero-worn-period",Set("worn_avatars",Worn(period:0)));
for(int job=0;job<16;job++)Observe("job-"+job,row with{Job=job});
foreach(long panda in MayRewardsCN.PandaJobs.Keys)Observe("panda-"+panda,Set("avatar_inventory",Bag(item:panda)));
if(observations.Count!=96)throw new InvalidOperationException("Fixed observation contract");
File.WriteAllBytes(args[0],JsonSerializer.SerializeToUtf8Bytes(new{Schema=1,SourceCommit=pin,RustCommit=producer,Scope="detached-model-only",Cases=cases,Observations=observations}));
Console.WriteLine($"CSHARP_FD72_SHOWCASE_MODEL_PASS cases={cases.Count} no-mysql=true no-asset-operations=true");
Console.WriteLine("CSHARP_FD72_SHOWCASE_OBSERVATION_PASS cases=96 jobs=16 pandas=42 no-mysql=true");
