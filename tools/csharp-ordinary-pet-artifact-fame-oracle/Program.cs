// Pure source observation of already-existing ordinary artifact effects.
// Detached records only: no real pet/equipment creation, level progression,
// authority, applied combat stats, Fame update, or stored state.
using FreshRoot;

const string Pin="68d38fbd5e2a26e6cbef6a500325a27299ddac1f";
void Need(bool condition){if(!condition)throw new InvalidDataException("Original ordinary pet artifact observation");}
Need(args.Length==0&&Environment.GetEnvironmentVariable("SOURCE_COMMIT")==Pin);
uint[] legacy=[2747155,2747156,2747170,2747171,2747185,2747186];
var rules=PetArtifacts.Items.Where(pair=>(pair.Key<100000||legacy.Contains(pair.Key))&&
    pair.Value.ExperienceRate==0&&pair.Value.First==0&&pair.Value.Second==0)
    .OrderBy(pair=>pair.Key).ToArray();
Need(rules.Length==56&&rules.All(pair=>FestivalSupplies.EventOf(pair.Key)==0&&
    CharStore.VoucherDays(pair.Key)==0&&!ModCatalog.Data.Gifts.ContainsKey(pair.Key)&&
    pair.Value.OwnerLevel is >=0 and <=100&&pair.Value.PetLevel>=0));
var form=PetProgress.Definition(63008);
Need(form is {Egg:false,Start:1,Max:50,Kind:not(178 or 377),Output:0,At:0,Quest:false});
var detached=new CharRow(1,"ordinary-fame-observation",0,"FameObservation",1,0,"{}");
var main=new PetItem(1000,63008,101,Level:1);
ulong digest=14695981039346656037UL;
void Add(uint value)
{
    for(int shift=0;shift<32;shift+=8)digest=unchecked((digest^(byte)(value>>shift))*1099511628211UL);
}
void Result(IReadOnlyList<PetArtifacts.Rule> active)
{
    Add((uint)active.Count);Add(checked((uint)active.Sum(rule=>rule.Fame)));
    Add(checked((uint)active.Sum(rule=>rule.ExperienceRate)));
}
int boundaryCases=0,eligible=0,rejected=0,combinations=0;
int[] Boundaries(int requirement,int maximum)=>new[]{1,maximum,
    Math.Clamp(requirement-1,1,maximum),Math.Clamp(requirement,1,maximum),
    Math.Clamp(requirement+1,1,maximum)}.Distinct().Order().ToArray();
foreach(var (id,rule) in rules)
{
    foreach(int owner in Boundaries(rule.OwnerLevel,100))
        foreach(int petLevel in Boundaries(rule.PetLevel,50))
            foreach(int slot in new[]{1027,1028,1029})
            {
                var role=detached with{Level=(byte)owner};
                var pet=main with{Level=(byte)petLevel};
                PetItem[] held=[pet,new PetItem(slot,id,102)];
                var before=held.ToArray();
                bool allowed=rule.Allows(role,pet);
                Need(allowed==(owner>=rule.OwnerLevel&&petLevel>=rule.PetLevel));
                var active=PetArtifacts.Active(role,held).ToArray();
                Need(active.SequenceEqual(allowed?new[]{rule}:Array.Empty<PetArtifacts.Rule>())&&
                    held.SequenceEqual(before)&&role.StateJson=="{}");
                Add(0);Add(id);Add((uint)owner);Add((uint)petLevel);Add((uint)slot);
                Result(active);
                if(allowed)eligible++;else rejected++;
                boundaryCases++;
            }
}
var highOwner=detached with{Level=100};
var highPet=main with{Level=50};
var reachable=rules.Where(pair=>pair.Value.Allows(highOwner,highPet)).ToArray();
Need(reachable.Length==53&&rules.Count(pair=>pair.Value.PetLevel>50)==3);
uint[] Group(PetArtifacts.Color color)=>new uint[]{0}
    .Concat(reachable.Where(pair=>pair.Value.Group==color).Select(pair=>pair.Key)).ToArray();
var red=Group(PetArtifacts.Color.Red);
var blue=Group(PetArtifacts.Color.Blue);
var green=Group(PetArtifacts.Color.Green);
foreach(uint r in red)foreach(uint b in blue)foreach(uint g in green)
{
    uint[] ids=[r,b,g];
    var held=new List<PetItem>{highPet};
    var expected=new List<PetArtifacts.Rule>();
    for(int i=0;i<ids.Length;i++)
    {
        if(ids[i]==0)continue;
        held.Add(new PetItem(1027+i,ids[i],(uint)(102+i)));
        expected.Add(PetArtifacts.Items[ids[i]]);
    }
    var before=held.ToArray();
    var active=PetArtifacts.Active(highOwner,held).ToArray();
    Need(active.SequenceEqual(expected)&&active.All(rule=>rule.ExperienceRate==0)&&
        held.SequenceEqual(before)&&highOwner.StateJson=="{}");
    Add(1);Add(r);Add(b);Add(g);Result(active);
    combinations++;
}
Need(main.Level==1&&detached.Level==1&&detached.StateJson=="{}"&&
    boundaryCases==eligible+rejected&&combinations==red.Length*blue.Length*green.Length);
Console.WriteLine($"CSHARP_ORDINARY_PET_ARTIFACT_FAME_PURE_PASS templates=56 reachable=53 overMax=3 boundaries={boundaryCases} eligible={eligible} rejected={rejected} combinations={combinations} red={red.Length-1} blue={blue.Length-1} green={green.Length-1} digest={digest:x16}");
