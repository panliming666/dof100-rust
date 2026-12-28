using System;
using System.Globalization;
using System.Linq;

// A job-scoped synthetic fixture secret, supplied by the CI runner. Never
// substitute production credentials, a checked-in value or a public artifact.
internal static class FixtureCredentials
{
    internal static string LoginSecret { get; } = RequireRuntimeSecret();

    private static string RequireRuntimeSecret()
    {
        string? value = Environment.GetEnvironmentVariable("CN100_SYNTHETIC_LOGIN_SECRET");
        if (value is null || value.Length != 32 || !value.All(Uri.IsHexDigit))
            throw new InvalidOperationException("Missing ephemeral synthetic fixture secret");
        return value;
    }

    // Preserve independent registration and Unicode-length test cases without
    // using a deterministic accepted login credential.
    internal static string RegistrationSecret => LoginSecret[..12];
    internal static string ShortProbe => LoginSecret[..1];
    internal static string IncorrectProbe => LoginSecret[..5];
    internal static string SupplementaryProbe(int count)
    {
        int code = 0x1F300 + int.Parse(LoginSecret[..2], NumberStyles.HexNumber, CultureInfo.InvariantCulture);
        return string.Concat(Enumerable.Repeat(char.ConvertFromUtf32(code), count));
    }
}
