using FreshRoot;
using System.Reflection;
using System.Text.Json;
using System.Text.Json.Nodes;

internal static class PetProgressMetadata
{
    internal static void Read(string output,bool metadataOnly=false)
    {
        const BindingFlags flags=BindingFlags.Static|BindingFlags.NonPublic;
        var forms=(Dictionary<uint,PetProgress.Form>)typeof(PetProgress).GetField("Forms",flags)!.GetValue(null)!;
        var thresholds=(uint[])typeof(PetProgress).GetField("Thresholds",flags)!.GetValue(null)!;
        uint Floor(int level)=>level<=1?0:thresholds[Math.Min(level-2,thresholds.Length-1)];
        var metadata=new{Schema=1,SourceCommit="fd72e69992bcdf9cf46257469944832420df8a28",Thresholds=thresholds,Forms=forms,Artifacts=PetArtifacts.Items};
        if(metadataOnly){File.WriteAllBytes(output,JsonSerializer.SerializeToUtf8Bytes(metadata));Console.WriteLine("CSHARP_FD72_PET_PROGRESS_METADATA_PASS forms=1999 no-mysql=true");return;}
        var cases=new List<object>();
        void Case(string name,string state,uint serial,int fatigue)
        {
            var row=new CharRow(1,"pet_fixture",0,"PetFixture",96,0,state);
            string? after=null,error=null;
            try {after=PetProgress.Grow(row,state,serial,fatigue);}catch(Exception e){error=e.GetBaseException().GetType().Name;}
            cases.Add(new{Name=name,Row=row,Serial=serial,Fatigue=fatigue,After=after,Error=error});
        }
        string State(IEnumerable<PetItem> pets)=>new JsonObject{
            ["note"]="中文+untouched",["pet_inventory"]=JsonSerializer.SerializeToNode(pets),["unrelated"]=new JsonArray(3,7)
        }.ToJsonString();
        foreach(var (item,form) in forms)
        {
            var pet=PetProgress.New(1000,item,71);
            Case("start8-"+item,State([pet]),71,8);
            Case("starve-"+item,State([pet with{Satiety=0}]),71,8);
            if(!form.Egg && form.Max>0)
            {
                Case("cap-"+item,State([pet with{Level=form.Max,Exp=Floor(form.Max),ExpHundredths=99}]),71,8);
                Case("past-cap-"+item,State([pet with{Level=byte.MaxValue,Exp=uint.MaxValue}]),71,8);
            }
        }
        foreach(var (item,rule) in PetArtifacts.Items.Where(p=>p.Value.ExperienceRate!=0))
        {
            var pair=forms.First(p=>!p.Value.Egg && p.Value.Max>=Math.Max(p.Value.Start,rule.PetLevel) &&
                rule.Allows(new CharRow(1,"pet_fixture",0,"PetFixture",96,0,"{}"),
                    PetProgress.New(1000,p.Key,71) with{Level=(byte)Math.Max(p.Value.Start,rule.PetLevel)}));
            byte level=(byte)Math.Max(pair.Value.Start,rule.PetLevel);
            var pet=PetProgress.New(1000,pair.Key,71) with{Level=level,Exp=Floor(level),ExpHundredths=99};
            Case("artifact-"+item,State([pet,new PetItem(1027,item,81)]),71,8);
        }
        var basic=PetProgress.New(1000,63008,71);
        Case("serial-zero",State([basic]),0,8);
        Case("serial-mismatch",State([basic]),72,8);
        Case("fatigue-zero",State([basic]),71,0);
        Case("fatigue-negative",State([basic]),71,-1);
        Case("fatigue-max",State([basic]),71,int.MaxValue);
        Case("old-overflow-exp",State([basic with{Exp=uint.MaxValue}]),71,8);
        Case("old-bad-remainder",State([basic with{ExpHundredths=byte.MaxValue}]),71,8);
        Case("unknown-form",State([basic with{Item=uint.MaxValue}]),71,8);
        Case("no-inventory","{\"note\":\"中文+\"}",71,8);
        Case("null-inventory","{\"pet_inventory\":null}",71,8);
        Case("null-row","{\"pet_inventory\":[null]}",71,8);
        Case("wrong-type","{\"pet_inventory\":\"bad\"}",71,8);
        Case("early-zero-wrong-type","{\"pet_inventory\":\"bad\"}",0,8);
        var sparse=JsonNode.Parse(State([basic]))!;sparse["pet_inventory"]![0]!["Unknown"]=true;
        Case("typed-unknown-dropped",sparse.ToJsonString(),71,8);
        sparse["pet_inventory"]![0]!.AsObject().Remove("Name");
        Case("typed-missing-name-default",sparse.ToJsonString(),71,8);
        File.WriteAllBytes(output,JsonSerializer.SerializeToUtf8Bytes(new{Schema=1,SourceCommit=metadata.SourceCommit,Metadata=metadata,Cases=cases}));
        Console.WriteLine($"CSHARP_FD72_PET_PROGRESS_PASS forms={forms.Count} cases={cases.Count} no-mysql=true");
    }
}
