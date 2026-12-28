using System.Reflection;
using System.Text.Json;
using System.Text.Json.Nodes;
using System.Text.RegularExpressions;
using FreshRoot;
using MySqlConnector;

internal static class NativeSkillResetRetiredOracle
{
    private const BindingFlags Private = BindingFlags.Instance | BindingFlags.NonPublic;
    private const string SourceCommit = "68d38fbd5e2a26e6cbef6a500325a27299ddac1f";
    private static long Revision(string connection)
    {
        using var db=new MySqlConnection(connection);db.Open();
        using var cmd=new MySqlCommand("SELECT revision FROM cn100_world WHERE singleton=1",db);
        return Convert.ToInt64(cmd.ExecuteScalar());
    }
    private static JsonElement ReadJson(string connection,string query)
    {
        using var db=new MySqlConnection(connection);db.Open();
        using var cmd=new MySqlCommand(query,db);
        return JsonSerializer.Deserialize<JsonElement>((string)cmd.ExecuteScalar()!);
    }
    private static JsonElement[] Rows(string connection)
    {
        using var db=new MySqlConnection(connection);db.Open();
        using var cmd=new MySqlCommand("SELECT snapshot_json FROM cn100_characters ORDER BY slot_value,character_id",db);
        using var reader=cmd.ExecuteReader();var rows=new List<JsonElement>();
        while(reader.Read())rows.Add(JsonSerializer.Deserialize<JsonElement>(reader.GetString(0)));
        return rows.ToArray();
    }
    private static void Sql(string connection,string query)
    {
        using var db=new MySqlConnection(connection);db.Open();
        using var cmd=new MySqlCommand(query,db);cmd.ExecuteNonQuery();
    }
    internal static async Task Run(string outputFile){
        var options=new MySqlConnectionStringBuilder(Environment.GetEnvironmentVariable("CN100_MYSQL_CONNECTION"));
        if(options.Server!="127.0.0.1"||options.Port!=33360||options.UserID!="cn100_audit"||
            !Regex.IsMatch(options.Database,"^dnf100_game_source_[0-9]+$")||string.IsNullOrEmpty(options.Password))throw new InvalidOperationException("Dedicated C483 retired fixture");
        if(Environment.GetEnvironmentVariable("SOURCE_COMMIT")!=SourceCommit)throw new InvalidOperationException("Source commit mismatch");
        string rustCommit=Environment.GetEnvironmentVariable("RUST_COMMIT")??"";
        if(!Regex.IsMatch(rustCommit,"^[0-9a-f]{40}$"))throw new InvalidOperationException("Rust commit mismatch");
        string output=Path.GetFullPath(outputFile);Directory.CreateDirectory(Path.GetDirectoryName(output)!);
        var log=new FileLog(Path.Combine(Path.GetDirectoryName(output)!,"reset-retired-log"));
        var config=new AppConfig();CharStore.InitializeMySql(config);
        var store=new CharStore(config,log,Path.Combine(Path.GetDirectoryName(output)!,"reset-retired-source"));
        if(store.Counts()!=(0,0)||!store.CreateAccount("reset_retired",FixtureCredentials.LoginSecret))throw new InvalidOperationException("Source seed");
        var actor=store.CreateCharacter("reset_retired","ResetA",0,0,0)??throw new InvalidOperationException("Source actor");
        _=store.CreateCharacter("reset_retired","ResetB",1,1,0)??throw new InvalidOperationException("Source sibling");
        var commit=typeof(CharStore).GetMethod("CommitCharacterState",Private,null,[typeof(CharRow),typeof(string),typeof(int)],null)!;
        var state=JsonNode.Parse(actor.StateJson)!.AsObject();
        state["level"]=10;state["exp"]=CharStore.TotalExpForLevel(10);state["sp_spent"]=20;state["tutorial_finished"]=true;
        var ranks=SkillBranches.Initial(0,10,0).ToList();ranks.Single(x=>x[0]==179)[1]=9;
        state["skills"]=JsonSerializer.SerializeToNode(ranks);state["completed_quests"]=new JsonArray();
        state["skill_commands"]=JsonSerializer.SerializeToNode(new Dictionary<int,byte[]>{{179,[1,4]}});
        actor=(CharRow)commit.Invoke(store,[actor,state.ToJsonString(),10])!;
        var account=ReadJson(options.ConnectionString,"SELECT snapshot_json FROM cn100_accounts WHERE account_id='reset_retired'");
        var register=typeof(GameServer).GetMethod("RegisterOnline",Private)!;
        var core=typeof(GameServer).GetMethod("DispatchCoreAsync",Private)!;
        var game=new GameServer(config,store,log,new AuthPending());
        using var oldStream=new MemoryStream();using var freshStream=new MemoryStream();
        GameSession Session(Stream stream)=>new(){Authed=true,Account=actor.AccountId,Selected=actor,Roster=store.ListCharacters(actor.AccountId),Phase="Town",Perks=SoloPerks.Legacy,GamePort=10019,Stream=stream};
        var old=Session(oldStream);var fresh=Session(freshStream);register.Invoke(game,[fresh]);
        string sql=options.ConnectionString;var before=Rows(sql);var globals=ReadJson(sql,"SELECT globals_json FROM cn100_world");long revision=Revision(sql);
        var cases=new List<object>();
        foreach(string name in new[]{"retired-before","active-reset","retired-after"}){
            bool active=name=="active-reset";var s=active?fresh:old;var stream=active?freshStream:oldStream;
            stream.Position=0;stream.SetLength(0);long rev=Revision(sql);var physical=Rows(sql);
            var body=new byte[]{0,0};var args=new object?[core.GetParameters().Length];args[0]=stream;args[1]=s;args[2]="C483-owner-fixture";args[3]=(ushort)483;args[4]=body;
            await (Task)core.Invoke(game,args)!;stream.Position=0;
            var frames=new List<byte[]>();while(stream.Position<stream.Length)frames.Add(await Wire.ReadServerFrameAsync(stream,CancellationToken.None));
            if(active){
                if(frames.Count!=2||frames[0][0]!=0||BitConverter.ToUInt16(frames[0],1)!=19||frames[1][0]!=1||BitConverter.ToUInt16(frames[1],1)!=483||
                    !frames[1].AsSpan(16).SequenceEqual(new byte[]{1,0,0})||Revision(sql)!=rev+1)throw new InvalidDataException("Source active C483 order/write");
            }else if(frames.Count!=1||frames[0][0]!=1||BitConverter.ToUInt16(frames[0],1)!=483||!frames[0].AsSpan(16).SequenceEqual(new byte[]{0,20,0})||
                Revision(sql)!=rev||JsonSerializer.Serialize(Rows(sql))!=JsonSerializer.Serialize(physical))throw new InvalidDataException("Source retired C483 emitted panel or wrote");
            cases.Add(new{Name=name,Body=body,Frames=frames,BeforeRevision=rev,AfterRevision=Revision(sql),AfterRows=Rows(sql),AfterGlobals=ReadJson(sql,"SELECT globals_json FROM cn100_world"),SelectedAfter=s.Selected});
        }
        File.WriteAllBytes(output,JsonSerializer.SerializeToUtf8Bytes(new{Schema=1,SourceCommit,RustCommit=rustCommit,Account=account,BeforeRows=before,BeforeGlobals=globals,BeforeRevision=revision,Cases=cases,Now=DateTimeOffset.UtcNow.ToUnixTimeSeconds()}));
        Console.WriteLine("CSHARP_SKILL_RESET_RETIRED_PASS cases=3 retired=2 active=1 ordered=N19,C483");
    }
}
