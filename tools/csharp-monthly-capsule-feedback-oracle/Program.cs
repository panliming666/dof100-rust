using System.Text;
try
{
    Encoding.RegisterProvider(CodePagesEncodingProvider.Instance);
    if(args.Length!=1)throw new ArgumentException("Explicit private source output required");
    await NativeMonthlyCapsuleFeedback.Read(Path.GetFullPath(args[0]));
}
catch(Exception error)
{
    Console.Error.WriteLine("CSHARP_MONTHLY_CAPSULE_FEEDBACK_FAILURE type="+error.GetType().Name);
    Console.Error.WriteLine(error);Environment.ExitCode=1;
}
