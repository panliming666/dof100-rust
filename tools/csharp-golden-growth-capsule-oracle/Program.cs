using FreshRoot;
using System.Security.Cryptography;
using System.Text;
try
{
    Encoding.RegisterProvider(CodePagesEncodingProvider.Instance);
    if(Environment.Version.Major!=10||Environment.GetEnvironmentVariable("SOURCE_COMMIT")!="fd72e69992bcdf9cf46257469944832420df8a28")throw new InvalidDataException("Explicit fd72 source required");
    if(Environment.GetEnvironmentVariable("SOURCE_REFERENCE_SHA256") is {} expected && Convert.ToHexString(SHA256.HashData(File.ReadAllBytes(typeof(CharStore).Assembly.Location))).ToLowerInvariant()!=expected)throw new InvalidDataException("Reference assembly hash changed");
    if(args.Length==2&&args[0]=="--metadata")NativeGoldenCapsuleMetadata.Read(Path.GetFullPath(args[1]));
    else if(args.Length==2&&args[0]=="--core")await NativeGoldenCapsuleCore.Read(Path.GetFullPath(args[1]));
    else if(args.Length==2&&args[0]=="--network")await NativeGoldenCapsuleNetwork.Read(Path.GetFullPath(args[1]));
    else if(args.Length==2&&args[0]=="--peers")await NativeGoldenCapsulePeers.Read(Path.GetFullPath(args[1]));
    else if(args.Length==2&&args[0]=="--peers-dungeon")await NativeGoldenCapsulePeers.Read(Path.GetFullPath(args[1]),true);
    else if(args.Length==2&&args[0]=="--peers-progress")await NativeGoldenCapsulePeers.Read(Path.GetFullPath(args[1]),false,true);
    else if(args.Length==2&&args[0].StartsWith("--peer-send-",StringComparison.Ordinal)&&ushort.TryParse(args[0][12..],out ushort failed))await NativeGoldenCapsulePeers.Read(Path.GetFullPath(args[1]),false,failed==1337,failed);
    else throw new ArgumentException("Explicit golden capsule source scope required");
}
catch(Exception error)
{
    Console.Error.WriteLine("CSHARP_GOLDEN_CAPSULE_FAILURE type="+error.GetType().Name);
    Console.Error.WriteLine(error);Environment.ExitCode=1;
}
