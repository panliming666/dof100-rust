using System.Text.Json;
using System.Text.RegularExpressions;
using FreshRoot;
using MySqlConnector;

internal static class NativeTrainingProjectionRegressionOracle
{
    internal static async Task Run(string outputFile){
        var options=new MySqlConnectionStringBuilder(Environment.GetEnvironmentVariable("CN100_MYSQL_CONNECTION"));
        if(options.Server!="127.0.0.1"||options.Port!=33360||options.UserID!="cn100_audit"||
            !Regex.IsMatch(options.Database,"^dnf100_game_source_[0-9]+$")||string.IsNullOrEmpty(options.Password))
            throw new InvalidOperationException("Dedicated completion projection regression fixture");
        if(Environment.GetEnvironmentVariable("SOURCE_COMMIT")!="68d38fbd5e2a26e6cbef6a500325a27299ddac1f")throw new InvalidOperationException("Source commit mismatch");
        string output=Path.GetFullPath(outputFile);Directory.CreateDirectory(Path.GetDirectoryName(output)!);
        var log=new FileLog(Path.Combine(Path.GetDirectoryName(output)!,"training-projection-source-log"));
        var config=new AppConfig();CharStore.InitializeMySql(config);
        var initial=new CharStore(config,log,Path.Combine(Path.GetDirectoryName(output)!,"training-projection-source"));
        if(initial.Counts()!=(0,0)||!initial.CreateAccount("completion_regression",FixtureCredentials.LoginSecret))throw new InvalidOperationException("Source seed");
        var actor=initial.CreateCharacter("completion_regression","Projection",0,0,0)??throw new InvalidOperationException("Source actor");
        using var db=new MySqlConnection(options.ConnectionString);db.Open();
        using var cmd=new MySqlCommand("SELECT snapshot_json FROM cn100_accounts WHERE account_id='completion_regression'",db);
        var account=JsonSerializer.Deserialize<JsonElement>((string)cmd.ExecuteScalar()!);
        db.Close();
        var completion=await NativeCompletionProjectionOracle.Read(options.ConnectionString,log,Path.GetDirectoryName(output)!,actor);
        File.WriteAllBytes(output,JsonSerializer.SerializeToUtf8Bytes(new{Game=new{InitialAccount=account,CompletionProjection=completion}}));
    }
}
