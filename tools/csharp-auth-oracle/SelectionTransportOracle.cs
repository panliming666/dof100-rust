using FreshRoot;

internal static class NativeSelectionTransportOracle
{
    internal static async Task<object> Read(string connection,FileLog log,string output,CharRow prototype)
    {
        var cases=new List<object>();
        foreach(string boundary in new[]{"Ack","Select","Area","Adventure","Details","AfterMail","Ready"})
            cases.Add(await NativeSelectionPacketsOracle.ReadCase(connection,log,output,prototype,11,freshHighest:true,breakAt:boundary));
        Console.WriteLine($"CSHARP_SELECTION_TRANSPORT_SOURCE_PASS cases={cases.Count} writes=actual-IOException frames=successful-prefix document+role=original-commit-boundaries");
        return new{SourceCommit="68d38fbd5e2a26e6cbef6a500325a27299ddac1f",Cases=cases};
    }
}
