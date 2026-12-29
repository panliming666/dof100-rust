using System.Text;
try
{
    Encoding.RegisterProvider(CodePagesEncodingProvider.Instance);
    if(args.Length is not (1 or 2))throw new ArgumentException("Explicit private source output required");
    if(args.Length==2 && args[0]=="--network") await NativeMonthlyCapsuleFeedbackNetwork.Read(Path.GetFullPath(args[1]));
    else if(args.Length==1) await NativeMonthlyCapsuleFeedback.Read(Path.GetFullPath(args[0]));
    else throw new ArgumentException("Unknown source scope");
}
catch(Exception error)
{
    Console.Error.WriteLine("CSHARP_MONTHLY_CAPSULE_FEEDBACK_FAILURE type="+error.GetType().Name);
    Console.Error.WriteLine(error);Environment.ExitCode=1;
}
