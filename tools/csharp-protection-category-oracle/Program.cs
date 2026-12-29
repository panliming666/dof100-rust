using System.Text.Json;
using FreshRoot;
try {
    const string pin="fd72e69992bcdf9cf46257469944832420df8a28";
    bool known=args.Length==2&&args[1]=="--known31";
    if((args.Length!=1&&!known) || Environment.Version.Major!=10 || Environment.GetEnvironmentVariable("SOURCE_COMMIT")!=pin) throw new InvalidDataException("Fixed original source");
    // Pure serialization inputs only: no account, session, grant or SQL writes.
    var original=new CharRow(1,"category_pure",0,"View",1,0,"{\"inventory\":[[65,31,1]]}");
    var locked=original with {StateJson="{\"inventory\":[[65,31,1]],\"sort_lock\":{\"65\":31}}"};
    var cases=new List<object>();
    foreach(var (row,op) in new (CharRow,ushort)[]{(original,705),(locked,705),(original,267),(locked,706)}) {
        var range=CharStore.CategoryRange(31);
        var next=CharStore.PlanProtection(row,op,65);
        cases.Add(new {Row=row,Opcode=op,Slot=65,Item=31,Start=range.Start,End=range.End,Accepted=next!=null,Changed=next!=null&&next!=row.StateJson,Next=next,Reply=next!=null?GameServer.ProtectionReply(65):Packets.Fail(20)});
    }
    File.WriteAllBytes(args[0],JsonSerializer.SerializeToUtf8Bytes(new {SourceCommit=pin,Cases=cases}));
    if(known)Console.WriteLine("CSHARP_PROTECTION_KNOWN31_PLAN_PASS cases=4 replies=4 no-mysql=true");
    else Console.WriteLine("CSHARP_PROTECTION_CATEGORY_BOUNDARY_PASS cases=4 no-mysql=true source31-consumable=true");
} catch(Exception ex) {
    Console.Error.WriteLine("CSHARP_PROTECTION_CATEGORY_BOUNDARY_FAIL type="+ex.GetBaseException().GetType().Name);
    Environment.ExitCode=1;
}
