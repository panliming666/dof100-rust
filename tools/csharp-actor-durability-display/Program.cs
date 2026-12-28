using System.Buffers.Binary;
using System.Security.Cryptography;
using System.Text.Json;
using System.Text.Json.Nodes;
using FreshRoot;

const string Pin = "68d38fbd5e2a26e6cbef6a500325a27299ddac1f";
static void Check(bool ok)
{
    if (!ok) throw new InvalidDataException("ordinary actor durability display assertion");
}
try
{
    Check(args.Length == 0 && Environment.GetEnvironmentVariable("SOURCE_COMMIT") == Pin);
    // The ordinary worn item/slot already used in the original repair
    // oracle. Only read detached original numerical display inputs here;
    // no equip, repair, acquisition, skill, account or actual clock change.
    const uint Item=100160672;
    const int Slot=12, Canonical=65536+Slot;
    Check(EquipmentMetadata.WornSlot(Item)==Slot);
    int maximum=RepairCatalog.MaxDurability((int)Item);
    Check(maximum>0 && maximum<=ushort.MaxValue);
    var raw=new CharRow(1,"durability-display-fixture",0,"Local",1,0,
        JsonSerializer.Serialize(new {equipment=new[]{new long[]{Slot,Item}},skills=Array.Empty<int[]>()}));
    byte[] Render(CharRow row, byte[] template,bool worn)
    {
        var gear=worn ? CharStore.EquipmentForClient(row) : Array.Empty<(int,uint)>();
        return Packets.Mode1Dynamic(gear,Array.Empty<(int,int)>(),CharStore.GetExp(row),
            template,null,null,row.Job,row.Level,CharStore.GetGrowType(row),
            durability:CharStore.GetDurability(row),adventureLevel:1);
    }
    byte[] initial=Render(raw,S100LogBytes.DungeonOp2_549,false);
    using var digest=IncrementalHash.CreateHash(HashAlgorithmName.SHA256);
    string?[] cases=[null,"{}","{\"65548\":0}","{\"65548\":7}",
        "{\"65548\":7,\" +065548 \":4}",
        "{\"65548\":7,\"9\":1.5,\"065548\":2}",
        "{\"9\":2147483648,\"65548\":3}",
        "{\"65548\":0,\"065548\":-1,\"+65548\":null}",
        "{\"65548\":2147483647}","{\"65547\":1}"];
    foreach(string? value in cases)
    {
        var state=JsonNode.Parse(raw.StateJson)!.AsObject();
        if(value!=null) state["durability"]=JsonNode.Parse(value);
        var row=raw with {StateJson=state.ToJsonString()};
        string before=row.StateJson;
        Check(CharStore.GetEquipment(row).SequenceEqual(new[]{(Slot,Item)}));
        int expected=CharStore.GetDurabilityFor(row,(int)Item,Canonical);
        Check(expected>=0&&expected<=maximum);
        Check(Render(row,S100LogBytes.DungeonOp2_549,false).SequenceEqual(initial));
        foreach(byte[] template in new[]{S100LogBytes.TownUserInfo549,S100LogBytes.DungeonOp2_549})
        {
            var body=Render(row,template,true);
            Check(body[133]==1);
            var worn=body.AsSpan(134,115);
            Check(BinaryPrimitives.ReadUInt32LittleEndian(worn[1..])==Item&&
                BinaryPrimitives.ReadUInt16LittleEndian(worn[10..])==expected);
            digest.AppendData(worn);
        }
        Check(row.StateJson==before);
    }
    Console.WriteLine($"CSHARP_ACTOR_DURABILITY_DISPLAY_PASS cases={cases.Length} worn_views=2 select=empty sha256={Convert.ToHexString(digest.GetHashAndReset()).ToLowerInvariant()} no_state=true");
    return 0;
}
catch
{
    Console.Error.WriteLine("CSHARP_ACTOR_DURABILITY_DISPLAY_FAIL");
    return 1;
}
