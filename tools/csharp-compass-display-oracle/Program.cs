using System.Text;
using System.Text.Json;
using System.Text.Json.Nodes;
using FreshRoot;

// This invokes original source list projection only. No listener, database,
// authentication, gameplay, acquisition or production record is accessed.
const string Pin="68d38fbd5e2a26e6cbef6a500325a27299ddac1f";
void Check(bool value){if(!value)throw new InvalidDataException("isolated source rule assertion");}
void Reject(CharRow row){try{JadeInventory.CompassBag(row);}catch(InvalidDataException){return;}throw new InvalidDataException("source invalid instance accepted");}
try{
    Check(args.Length is 2 or 4 && args[0]=="--catalog");
    Encoding.RegisterProvider(CodePagesEncodingProvider.Instance);
    var lines=File.ReadAllLines(args[1]);
    Check(lines.Length==659&&lines[0]=="schema=1"&&lines[1]=="source="+Pin&&lines[2]=="item");
    var actual=MiangCatalog.Current.CompassesByItemId.Keys.OrderBy(x=>x).ToArray();
    Check(actual.Length==656&&actual.SequenceEqual(lines.Skip(3).Select(long.Parse)));
    // Only original low-floor ordinary definitions at their original level;
    // generate authentic source-format bytes for pre-existing synthetic rows.
    var low=MiangCatalog.Current.CompassesByItemId.Values.Where(c=>c.Floor==1&&!c.Party&&!c.Special&&!c.Damaged&&c.MinLevel==100).OrderBy(c=>c.ItemId).Take(4).ToArray();
    Check(low.Length==4);
    var empty=new CharRow(7,"synthetic_compass",0,"CompassA",100,0,"{}");
    Check(JadeInventory.CompassBag(empty).SequenceEqual(new byte[]{48,0,0}));
    Check(JadeInventory.CompassBag(empty with{StateJson="{\"miang_compasses\":null}"}).SequenceEqual(new byte[]{48,0,0}));
    var slots=new[]{97,1,40};
    var rows=slots.Select((slot,i)=>new JadeItem(slot,low[i].ItemId,MiangCatalog.Current.CreateCompassRaw(low[i].ItemId,new Random(100+i)))).ToList();
    var other=new List<JadeItem>{new(5,low[3].ItemId,MiangCatalog.Current.CreateCompassRaw(low[3].ItemId,new Random(123)))};
    var row=empty with{StateJson=JadeInventory.WriteCompassState(empty.StateJson,rows)};
    var otherRow=empty with{Id=8,StateJson=JadeInventory.WriteCompassState(empty.StateJson,other)};
    Check(JadeInventory.CompassBag(otherRow).Length==156);
    var before=row.StateJson;
    var projected=JadeInventory.CompassBag(row);
    Check(projected.Length==3+153*3&&projected[0]==48&&BitConverter.ToUInt16(projected,1)==3);
    int offset=3;
    foreach(var held in rows.OrderBy(r=>r.Slot)){
        var raw=(byte[])held.Raw.Clone();
        BitConverter.GetBytes((ushort)held.Slot).CopyTo(raw,0);
        BitConverter.GetBytes(1u).CopyTo(raw,6);
        Check(projected.AsSpan(offset,153).SequenceEqual(raw));offset+=153;
    }
    Check(JadeInventory.CompassBag(row).SequenceEqual(projected)&&row.StateJson==before);
    var badLength=rows[0] with{Raw=rows[0].Raw[..152]};
    Reject(empty with{StateJson=JadeInventory.WriteCompassState(empty.StateJson,[badLength])});
    var wrong=rows[0] with{ItemId=low[1].ItemId};
    Reject(empty with{StateJson=JadeInventory.WriteCompassState(empty.StateJson,[wrong])});
    var unknown=rows[0] with{ItemId=1};
    Reject(empty with{StateJson=JadeInventory.WriteCompassState(empty.StateJson,[unknown])});
    if(args.Length==4){
        Check(args[2]=="--fixture");
        // The explicitly selected runner-private destination contains only
        // these source-generated synthetic holdings and expected source view.
        using var output=new FileStream(args[3],FileMode.CreateNew,FileAccess.Write,FileShare.None);
        JsonSerializer.Serialize(output,new{Format=1,Source=Pin,Rows=rows,Other=other,Expected=projected,Empty=new byte[]{48,0,0}});
        output.Flush(true);
    }
    Console.WriteLine("CSHARP_COMPASS_READONLY_PASS directory=656 ordinary_rows=3 source_invalid=3 copy_only=true db=not-run tcp=not-run");
    return 0;
}catch{Console.Error.WriteLine("COMPASS_SOURCE_FAILURE");return 1;}
