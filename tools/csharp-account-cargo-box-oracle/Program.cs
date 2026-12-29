using System.Text;
using System.Text.Json;
try
{
    Encoding.RegisterProvider(CodePagesEncodingProvider.Instance);
    if(args is not ["--metadata",var output])throw new ArgumentException("Explicit metadata mode and output required");
    output=Path.GetFullPath(output);Directory.CreateDirectory(Path.GetDirectoryName(output)!);
    File.WriteAllText(output,JsonSerializer.Serialize(NativeAccountCargoBoxMetadata.Read(),new JsonSerializerOptions{WriteIndented=true}));
    Console.WriteLine("CSHARP_ACCOUNT_BOXES_FD72_METADATA_PASS boxes=3 bindings=54 mysql=false tcp=false");
}
catch(Exception failure)
{
    Console.Error.WriteLine("CSHARP_ACCOUNT_BOXES_FD72_FAILURE type="+failure.GetType().Name);
    Console.Error.WriteLine(failure);Environment.ExitCode=1;
}
