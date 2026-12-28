using System.Security.Cryptography;
using System.Text.Json;
using System.Text.RegularExpressions;
using FreshRoot;
using MySqlConnector;

// Independent Source entry: one real account/role, then the complete original
// TownResume oracle. It does not depend on the shared focused profile switch.
internal static class NativeTownResumeFocusedOracle
{
    private const string SourceCommit="68d38fbd5e2a26e6cbef6a500325a27299ddac1f";

    internal static async Task Run(string outputPath)
    {
        string rustCommit=Environment.GetEnvironmentVariable("FOCUSED_RUST_COMMIT")
            ??throw new InvalidOperationException("Exact Rust checkout commit required.");
        if(!Regex.IsMatch(rustCommit,"^[0-9a-f]{40}$"))
            throw new InvalidOperationException("Exact lowercase Rust checkout commit required.");
        if(Environment.GetEnvironmentVariable("TOWN_RESUME_SOURCE_COMMIT")!=SourceCommit)
            throw new InvalidOperationException("Actual pinned C# checkout commit required.");
        string connection=Environment.GetEnvironmentVariable("CN100_MYSQL_CONNECTION")
            ??throw new InvalidOperationException("Isolated Source database required.");
        var options=new MySqlConnectionStringBuilder(connection);
        if(options.Server!="127.0.0.1"||options.Port!=33360||options.UserID!="cn100_audit"||
            string.IsNullOrEmpty(options.Password)||
            !Regex.IsMatch(options.Database,"^dnf100_(auth|game)_source_[0-9]+$"))
            throw new InvalidOperationException("Dedicated loopback Source fixture required.");
        options.Database=options.Database.Replace("dnf100_auth_source_","dnf100_game_source_",StringComparison.Ordinal);
        string preview=Environment.GetEnvironmentVariable("CSHARP_GAME_PREVIEW_DATABASE")??"";
        if(!Regex.IsMatch(preview,"^dnf100_game_preview_[0-9]+$")||preview==options.Database)
            throw new InvalidOperationException("Independent Source and preview fixtures required.");
        connection=options.ConnectionString;
        Environment.SetEnvironmentVariable("CN100_MYSQL_CONNECTION",connection);

        string output=Path.GetFullPath(outputPath);
        string directory=Path.GetDirectoryName(output)!;
        Directory.CreateDirectory(directory);
        string catalogPath=Path.Combine(directory,Path.GetFileNameWithoutExtension(output)+"-town-resume-catalog.json");
        string metadataPath=Path.Combine(directory,Path.GetFileNameWithoutExtension(output)+"-metadata.json");
        var cfg=new AppConfig();
        CharStore.InitializeMySql(cfg);
        var log=new FileLog(Path.Combine(directory,"town-resume-focused-log"));
        var store=new CharStore(cfg,log,Path.Combine(directory,"town-resume-focused-world"));
        if(store.Counts()!=(0,0)||!store.CreateAccount("tcp_account",FixtureCredentials.LoginSecret))
            throw new InvalidOperationException("Source schema must be empty and accept original account creation.");
        JsonElement initial;
        using(var db=new MySqlConnection(connection)){
            db.Open();
            using var command=new MySqlCommand("SELECT snapshot_json FROM cn100_accounts WHERE account_id='tcp_account'",db);
            initial=JsonSerializer.Deserialize<JsonElement>((string)command.ExecuteScalar()!);
        }
        var prototype=store.CreateCharacter("tcp_account","联网角色",9,0,CharStore.NormalizeCareer(9,1))
            ??throw new InvalidOperationException("Original Source prototype creation rejected.");
        var component=JsonSerializer.SerializeToElement(await NativeTownResumeOracle.Read(connection,log,directory,prototype));
        if(component.GetProperty("SourceCommit").GetString()!=SourceCommit)
            throw new InvalidDataException("TownResume Source result pin mismatch.");
        foreach(var family in new[]{("RuleCases",754),("StoreCases",11),("PublicCases",8),("RestoreCases",12),("PolicyCases",48),("WorldCases",2),("ReadCases",9)})
            if(component.GetProperty(family.Item1).GetArrayLength()!=family.Item2)
                throw new InvalidDataException($"Incomplete TownResume Source result: {family.Item1}.");
        var movement=JsonSerializer.SerializeToElement(await NativeTownResumeMovementOracle.Read(connection,log,directory,prototype));
        if(movement.GetProperty("SourceCommit").GetString()!=SourceCommit||movement.GetProperty("Cases").GetArrayLength()!=18||movement.GetProperty("AdmissionCases").GetArrayLength()!=7)
            throw new InvalidDataException("Incomplete TownResume movement Source result.");
        var catalog=component.GetProperty("Metadata");
        if(catalog.GetProperty("Schema").GetInt32()!=1||catalog.GetProperty("SourceCommit").GetString()!=SourceCommit||
            catalog.GetProperty("Regions").GetArrayLength()!=92||catalog.GetProperty("Exits").GetArrayLength()!=20)
            throw new InvalidDataException("Incomplete TownResume Source catalog.");
        byte[] catalogBytes=JsonSerializer.SerializeToUtf8Bytes(catalog);
        string catalogSha256=Convert.ToHexString(SHA256.HashData(catalogBytes)).ToLowerInvariant();
        byte[] metadataBytes=JsonSerializer.SerializeToUtf8Bytes(new{TownResume=catalog});
        string metadataSha256=Convert.ToHexString(SHA256.HashData(metadataBytes)).ToLowerInvariant();
        var focused=new{Schema=1,Profile="resume",SourceCommit,RustCommit=rustCommit,Complete=true,
            Components=new[]{"TownResume","TownResumeMovement"},MetadataKeys=new[]{"TownResume"},MetadataFile=Path.GetFileName(metadataPath),MetadataSha256=metadataSha256,CatalogFile=Path.GetFileName(catalogPath),CatalogSha256=catalogSha256};
        File.WriteAllBytes(catalogPath,catalogBytes);
        File.WriteAllBytes(metadataPath,metadataBytes);
        File.WriteAllBytes(output,JsonSerializer.SerializeToUtf8Bytes(new{Focused=focused,Game=new{InitialAccount=initial,TownResume=component,TownResumeMovement=movement}}));
        Console.WriteLine($"CSHARP_FOCUSED_RESUME_SOURCE_PASS components=2 source={SourceCommit} rust={rustCommit} catalog={catalogSha256} complete=true");
        Console.WriteLine($"CSHARP_FOCUSED_SOURCE_COMPLETE profile=resume source={SourceCommit} components=2 original-oracles=true archive-history=false");
    }
}
