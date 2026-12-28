// Original ordinary held consumable legacy read and N13 serialization.
// Detached records only. The ambiguous/malformed legacy rows below are
// read-only evidence, never a valid write, move, use, or item acquisition.
using System.Text.Json.Nodes;
using FreshRoot;

const string Pin="68d38fbd5e2a26e6cbef6a500325a27299ddac1f";
string phase="source-pin";
void Need(bool ok){if(!ok)throw new InvalidDataException();}
try{
    Need(args.Length==0&&Environment.GetEnvironmentVariable("SOURCE_COMMIT")==Pin);
    var cases=new (string Name,string Raw,(int Slot,long Item,long Count)[] Visible)[]{
        ("ordinary","[[65,8474,2],[66,1107,3],[67,1113,1],[3,8,1]]",
            [(65,8474,2),(66,1107,3),(67,1113,1),(3,8,1)]),
        ("legacy-long-and-stable-duplicate","[[66,1107,3,\"legacy\"],[66,1113,4],[3,8,1],[65,8474,2],[66,1107,1]]",
            [(66,1107,3),(66,1113,4),(3,8,1),(65,8474,2),(66,1107,1)]),
        ("legacy-skipped-rows","[[2,8474,3],[65,8474,2],[\"66\",1107,3],[67,1113,0],[68,8,-1],[69,1107,\"2\"],[70,null,1],[71,8],\"opaque\",[3,8,1]]",
            [(65,8474,2),(3,8,1)]),
        ("legacy-slot-overflow","[[65,8474,2],[2147483648,1107,1],[3,8,1]]",[]),
        ("legacy-fractional-count","[[65,8474,2],[66,1107,1.5],[3,8,1]]",[]),
        ("legacy-count-overflow","[[65,8474,2],[66,1107,9223372036854775808],[3,8,1]]",[]),
        // An oversized stored count is not legal to acquire or move. The
        // original read still serializes a clamped display field only.
        ("legacy-display-count-clamp","[[66,1107,4294967296],[3,8,1]]",[(66,1107,4294967296L),(3,8,1)])
    };
    ulong aggregate=14695981039346656037UL;
    int visible=0,wireRows=0;
    void Add(byte value){aggregate=unchecked((aggregate^value)*1099511628211UL);}
    for(int i=0;i<cases.Length;i++){
        var c=cases[i];phase=c.Name;
        var state=JsonNode.Parse(CharStore.NewState(0))!.AsObject();
        state["gold"]=7;
        state["inventory"]=JsonNode.Parse(c.Raw);
        var row=new CharRow(1,"",0,"",1,0,state.ToJsonString());
        string original=row.StateJson;
        var inventory=CharStore.GetInventory(row);
        Need(inventory.SequenceEqual(c.Visible.Select(r=>(r.Slot,r.Item,r.Count)))&&
            CharStore.GetGold(row)==7&&CharStore.GetExpansionExtraSlots(row)==0);
        var bytes=Packets.ItemMain13Town(7,inventory,CharStore.GetExpansionExtraSlots(row),
            CharStore.GetUnsealed(row),CharStore.GetDurability(row));
        var expected=new List<(int Slot,long Item,long Count)>{(0,0,7),(1,1,0)};
        expected.AddRange(c.Visible.OrderBy(r=>r.Slot));
        Need(bytes.Length==5+153*expected.Count&&bytes[0]==0&&
            BitConverter.ToUInt16(bytes,1)==0&&BitConverter.ToUInt16(bytes,3)==expected.Count);
        for(int n=0;n<expected.Count;n++){
            int at=5+153*n;var r=expected[n];
            Need(BitConverter.ToUInt16(bytes,at)==r.Slot&&
                BitConverter.ToUInt32(bytes,at+2)==r.Item&&
                BitConverter.ToUInt32(bytes,at+6)==Math.Clamp(r.Count,0L,(long)uint.MaxValue)&&
                bytes.AsSpan(at+10,143).ToArray().All(x=>x==0));
        }
        Need(row.StateJson==original&&state.ToJsonString()==original&&CharStore.GetInventory(row).SequenceEqual(inventory));
        Add((byte)i);
        foreach(byte value in BitConverter.GetBytes((uint)bytes.Length))Add(value);
        foreach(byte value in bytes)Add(value);
        visible+=inventory.Count;wireRows+=expected.Count;
    }
    Need(visible==13&&wireRows==27);
    Console.WriteLine($"CSHARP_ORDINARY_LEGACY_CONSUMABLE_READ_PASS templates=4 cases={cases.Length} visible={visible} wire-rows={wireRows} aggregate={aggregate:x16} writes=0");
    return 0;
}catch{
    Console.WriteLine("CSHARP_ORDINARY_LEGACY_CONSUMABLE_READ_FAIL phase="+phase);
    return 1;
}
