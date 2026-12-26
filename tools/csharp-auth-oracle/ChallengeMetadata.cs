using System.Reflection;
using FreshRoot;

internal static class NativeChallengeMetadata
{
    internal static object Read()=>new{Schema=1,Source="panliming666/dof100",Branch="dev",Commit="68d38fbd5e2a26e6cbef6a500325a27299ddac1f",
        Rules=typeof(ChallengeCatalog).GetField("Rules",BindingFlags.Static|BindingFlags.NonPublic)!.GetValue(null)};
}
