using System.Buffers.Binary;
using System.Security.Cryptography;
using FreshRoot;

const string Pin = "68d38fbd5e2a26e6cbef6a500325a27299ddac1f";
static void Check(bool ok)
{
    if (!ok) throw new InvalidDataException("ordinary avatar display assertion");
}
try
{
    Check(args.Length == 0 && Environment.GetEnvironmentVariable("SOURCE_COMMIT") == Pin);
    // Fixed calculator inputs to the original pure serializers. Ordinary
    // avatar 39000 was already verified in the original avatar move fixture.
    // No role, clock, inventory, purchase, renewal or expiry mutation exists here.
    const uint Item = 39000;
    const long Now = 1700000000, Week = 7*86400, Month = 30*86400;
    (int Period,long Started,uint Remaining)[] cases = [
        (1,Now,checked((uint)Week)),
        (1,Now-Week,uint.MaxValue),
        (1,Now-Week-1,uint.MaxValue),
        (2,Now,checked((uint)Month)),
        (2,Now-Month,uint.MaxValue),
        (2,Now-Month-1,uint.MaxValue),
        (3,Now,0),
        (1,Now+(long)int.MaxValue+1,(uint)int.MaxValue),
        // An anomalous legacy signed timestamp is display-only and expired.
        (1,long.MaxValue,uint.MaxValue),
        (2,long.MaxValue,uint.MaxValue),
        (1,long.MinValue,uint.MaxValue),
        (2,Now+10,checked((uint)(Month+10)))
    ];
    using var digest=IncrementalHash.CreateHash(HashAlgorithmName.SHA256);
    foreach(var row in cases)
    {
        var (remaining,end)=Packets.AvatarExpiry(row.Period,row.Started,Now);
        Check(remaining==row.Remaining);
        byte[] bag=Packets.AvatarRow168(0,Item,row.Period,row.Started,1,Now);
        byte[] actor=Packets.AvatarRow123(0,Item,remaining,1,end);
        Check(bag.Length==168&&actor.Length==123);
        Check(BinaryPrimitives.ReadUInt32LittleEndian(bag.AsSpan(9))==remaining&&
              BinaryPrimitives.ReadUInt32LittleEndian(bag.AsSpan(59))==end&&
              BinaryPrimitives.ReadUInt32LittleEndian(actor.AsSpan(5))==remaining&&
              BinaryPrimitives.ReadUInt32LittleEndian(actor.AsSpan(39))==end);
        digest.AppendData(bag);
        digest.AppendData(actor);
    }
    Console.WriteLine($"CSHARP_AVATAR_PERIOD_DISPLAY_PASS cases={cases.Length} sha256={Convert.ToHexString(digest.GetHashAndReset()).ToLowerInvariant()} no_state=true");
    return 0;
}
catch
{
    Console.Error.WriteLine("CSHARP_AVATAR_PERIOD_DISPLAY_FAIL");
    return 1;
}
