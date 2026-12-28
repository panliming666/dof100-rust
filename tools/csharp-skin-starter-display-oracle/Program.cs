using FreshRoot;
using System.Text.Json;
using System.Text.Json.Nodes;
if(Environment.GetEnvironmentVariable("SOURCE_COMMIT")!="68d38fbd5e2a26e6cbef6a500325a27299ddac1f")
    throw new InvalidOperationException("source-pin");
int cases=0,trainedCases=0;
foreach(var (job,grow,expected) in new (int Job,int Grow,bool Trained)[]{
    (0,0,false),(0,1,true),(9,0,true),(11,0,false),(11,4,true)})
{
    var baseState=new JsonObject{["grow_type"]=grow};
    var row=new CharRow(1,"synthetic-skin-starter",0,"SkinStarter",50,job,baseState.ToJsonString());
    int[] available=SkinUnlocks.All(row,4);
    if(available.Length==0||WeaponRules.HasWeaponSkill(row)!=expected)
        throw new InvalidOperationException("source starter rule");
    int selected=available.First(id=>SkinUnlocks.Allowed(row,4,id));
    baseState["skin_choices_cn"]=new JsonObject{["4"]=new JsonArray(selected)};
    row=row with{StateJson=baseState.ToJsonString()};
    var explicitState=baseState.DeepClone().AsObject();
    explicitState["skills"]=JsonSerializer.SerializeToNode(CharStore.GetSkills(row)
        .Select(p=>new[]{p.Key,p.Value.Level,p.Value.Slot}).ToArray());
    var explicitRow=row with{StateJson=explicitState.ToJsonString()};
    var expectedWarehouse=SkinStorage.Warehouse(explicitRow,4,null);
    var expectedSelection=SkinStorage.Selection(explicitRow,4,null);
    foreach(bool missing in new[]{true,false}){
        var state=baseState.DeepClone().AsObject();
        if(!missing)state["skills"]=new JsonArray();
        var existing=row with{StateJson=state.ToJsonString()};
        var before=existing.StateJson;
        if(WeaponRules.HasWeaponSkill(existing)!=expected||
            !expectedWarehouse.SequenceEqual(SkinStorage.Warehouse(existing,4,null))||
            !expectedSelection.SequenceEqual(SkinStorage.Selection(existing,4,null))||
            existing.StateJson!=before)
            throw new InvalidOperationException("source read-only skin starter");
        cases++;
        if(expected)trainedCases++;
    }
}
if(cases!=10||trainedCases!=6)throw new InvalidOperationException("source coverage");
Console.WriteLine("CSHARP_SKIN_STARTER_DISPLAY_PASS cases=10 contexts=5 trained=6 read_only=true");
