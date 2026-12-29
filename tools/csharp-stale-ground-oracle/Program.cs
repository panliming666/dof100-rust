using System.Text;
try
{
    Encoding.RegisterProvider(CodePagesEncodingProvider.Instance);
    if(args.Length!=1)throw new ArgumentException("Explicit private stale ground output required");
    await NativeStaleGround.Read(Path.GetFullPath(args[0]));
}
catch(Exception error)
{
    Console.Error.WriteLine("CSHARP_STALE_GROUND_FAILURE type="+error.GetType().Name);
    Console.Error.WriteLine(error);Environment.ExitCode=1;
}
