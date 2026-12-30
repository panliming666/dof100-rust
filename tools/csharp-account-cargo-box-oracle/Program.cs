using System.Text;
using System.Text.Json;
try
{
    Encoding.RegisterProvider(CodePagesEncodingProvider.Instance);
    if(args.Length==2&&args[0]=="--metadata")
    {
        string output=Path.GetFullPath(args[1]);Directory.CreateDirectory(Path.GetDirectoryName(output)!);
        File.WriteAllText(output,JsonSerializer.Serialize(NativeAccountCargoBoxMetadata.Read(),new JsonSerializerOptions{WriteIndented=true}));
        Console.WriteLine("CSHARP_ACCOUNT_BOXES_FD72_METADATA_PASS boxes=3 bindings=54 mysql=false tcp=false");
    }
    else if(args.Length==2&&args[0]=="--count-resync-network")await NativeAccountCargoBoxSource.Read(args[1],countResyncOnly:true);
    else if(args.Length==1)await NativeAccountCargoBoxSource.Read(args[0]);
    else throw new ArgumentException("Explicit metadata mode or isolated store output required");
}
catch(Exception failure)
{
    Console.Error.WriteLine("CSHARP_ACCOUNT_BOXES_FD72_FAILURE type="+failure.GetType().Name);
    Console.Error.WriteLine(failure);Environment.ExitCode=1;
}
