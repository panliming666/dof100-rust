// Pure fixed-source observation of existing collection-box benefits.
// No role change, collection acquisition, activity, account or database.
using FreshRoot;
using System.Reflection;
using System.Buffers.Binary;

const string Pin="68d38fbd5e2a26e6cbef6a500325a27299ddac1f";
void Need(bool condition){if(!condition)throw new InvalidDataException("Original collect box benefits");}
Need(args.Length==0&&Environment.GetEnvironmentVariable("SOURCE_COMMIT")==Pin);
var field=typeof(CollectBoxCN).GetField("Layout",BindingFlags.Static|BindingFlags.NonPublic)!;
var groups=(CollectBoxCN.Slot[][])(field.GetValue(null)??throw new InvalidDataException());
Need(groups.Length==13&&groups[0].Length==0&&CollectBoxCN.Last==12);
var all=groups.SelectMany(group=>group).Select(slot=>slot.Item).Where(item=>item>0).ToArray();
Need(all.Distinct().Count()==all.Length);
ulong digest=14695981039346656037UL;
void Add(int value)
{
    Span<byte> bytes=stackalloc byte[4];
    BinaryPrimitives.WriteInt32LittleEndian(bytes,value);
    foreach(byte b in bytes)digest=unchecked((digest^b)*1099511628211UL);
}
int cases=0;
for(byte selected=1;selected<=12;selected++)
{
    var items=groups[selected].Select(slot=>slot.Item).Where(item=>item>0).ToArray();
    Need(items.Length is >=1 and <=15&&items.All(item=>CollectBoxCN.Group(item)==selected));
    var outside=all.Except(items).ToArray();
    for(int mask=0;mask<(1<<items.Length);mask++)
    {
        var own=items.Where((item,index)=>(mask&(1<<index))!=0).ToHashSet();
        var baseline=own.ToHashSet();
        var view=new CharStore.BoxView(selected,own);
        var bonus=view.Current;
        Need(own.SetEquals(baseline)&&view.Group(selected).SequenceEqual(items.Where(own.Contains)));
        var mixed=own.Concat(outside).ToHashSet();
        var before=mixed.ToHashSet();
        var mixedView=new CharStore.BoxView(selected,mixed);
        Need(mixedView.Current==bonus&&mixed.SetEquals(before)&&mixedView.Group(selected).SequenceEqual(view.Group(selected)));
        Add(selected);Add(mask);Add(bonus.Stats);Add(bonus.Attack);Add(bonus.Independent);
        Add(bonus.Element);Add(bonus.Resist);Add(bonus.Fame);
        cases++;
    }
}
Need(new CharStore.BoxView(0,all.ToHashSet()).Current==default&&
    new CharStore.BoxView(13,all.ToHashSet()).Current==default);
Console.WriteLine($"CSHARP_COLLECT_BOX_BENEFITS_PURE_PASS groups=12 templates={all.Length} subsets={cases} mixed={cases} invalid=2 digest={digest:x16}");
