using System.Reflection;
using System.Text.Json;
using System.Text.Json.Nodes;
using System.Text.RegularExpressions;
using FreshRoot;
using MySqlConnector;

internal static class NativeQuestAcceptOracle
{
    private const BindingFlags Private = BindingFlags.Instance | BindingFlags.NonPublic;
    private const string SourceCommit = "68d38fbd5e2a26e6cbef6a500325a27299ddac1f";
    private static long Revision(string connection)
    {
        using var db = new MySqlConnection(connection); db.Open();
        using var cmd = new MySqlCommand("SELECT revision FROM cn100_world WHERE singleton=1", db);
        return Convert.ToInt64(cmd.ExecuteScalar());
    }
    private static JsonElement ReadJson(string connection, string query)
    {
        using var db = new MySqlConnection(connection); db.Open();
        using var cmd = new MySqlCommand(query, db);
        return JsonSerializer.Deserialize<JsonElement>((string)cmd.ExecuteScalar()!);
    }
    private static void Sql(string connection, string query)
    {
        using var db = new MySqlConnection(connection); db.Open();
        using var cmd = new MySqlCommand(query, db); cmd.ExecuteNonQuery();
    }
    private static byte[] Request(ushort id,bool compact=false) => compact?[(byte)id,(byte)(id>>8)]:[31,0,(byte)id,(byte)(id>>8)];

    internal static async Task Run(string outputFile)
    {
        var options = new MySqlConnectionStringBuilder(Environment.GetEnvironmentVariable("CN100_MYSQL_CONNECTION"));
        if (options.Server!="127.0.0.1" || options.Port!=33360 || options.UserID!="cn100_audit" ||
            !Regex.IsMatch(options.Database,"^dnf100_game_source_[0-9]+$") || string.IsNullOrEmpty(options.Password))
            throw new InvalidOperationException("Dedicated quest accept source fixture required");
        if (Environment.GetEnvironmentVariable("SOURCE_COMMIT")!=SourceCommit)
            throw new InvalidOperationException("Wrong CSharp revision");
        var rustCommit=Environment.GetEnvironmentVariable("RUST_COMMIT")??"";
        if(!Regex.IsMatch(rustCommit,"^[0-9a-f]{40}$"))throw new InvalidOperationException("Wrong Rust revision");
        var output=Path.GetFullPath(outputFile);
        Directory.CreateDirectory(Path.GetDirectoryName(output)!);
        var log=new FileLog(Path.Combine(Path.GetDirectoryName(output)!,"quest-accept-source-log"));
        var config=new AppConfig(); CharStore.InitializeMySql(config);
        var initial = new CharStore(config,log,Path.Combine(Path.GetDirectoryName(output)!,"quest-accept-source"));
        if(initial.Counts()!=(0,0)||!initial.CreateAccount("quest_account",FixtureCredentials.LoginSecret))throw new InvalidOperationException("Source fixture seed");
        var seed=initial.CreateCharacter("quest_account","QuestTest",0,0,0)!;
        var account=ReadJson(options.ConnectionString,"SELECT snapshot_json FROM cn100_accounts WHERE account_id='quest_account'");
        var cases=new List<object>();
        var core=typeof(GameServer).GetMethod("DispatchCoreAsync",Private)!;
        var register=typeof(GameServer).GetMethod("RegisterOnline",Private)!;
        var commit=typeof(CharStore).GetMethod("CommitCharacterState",Private,null,[typeof(CharRow),typeof(string),typeof(int)],null)!;
        var definitions = new (string Name,ushort Quest,byte[] Body,int Level,uint[] Active,uint[] Done,string Phase,int Variant,bool Fault)[] {
            ("regular",3145,Request(3145),20,[],[],"Town",0,false),
            ("duplicate",3145,Request(3145),20,[3145],[],"Town",0,false),
            ("extended",3145,[77,88,73,12,55,66],20,[],[],"Town",0,false),
            ("wrong-prefix",3145,[123,255,..Request(3145)[2..]],20,[],[],"Dungeon",0,false),
            ("short",3145,[31],20,[],[],"Town",0,false),
            ("compact",3145,Request(3145,true),20,[],[],"Town",0,false),
            ("three-byte",3145,[31,0,73],20,[],[],"Town",0,false),
            ("zero",0,Request(0),20,[],[],"Town",0,false),
            ("unknown",29999,Request(29999),20,[],[],"Town",0,false),
            ("no-selection",3145,Request(3145),20,[],[],"Town",1,false),
            ("not-current",3145,Request(3145),20,[],[],"Town",2,false),
            ("completed-stale",3145,Request(3145),20,[3145],[3145],"Town",0,false),
            ("completed-clean",3145,Request(3145),20,[],[3145],"Town",0,false),
            ("parent",3146,Request(3146),20,[],[4873],"Town",0,false),
            ("parent-prerequisite-missing",3146,Request(3146),20,[],[],"Town",0,false),
            ("parent-minimum-level",3146,Request(3146),1,[],[4873],"Town",0,false),
            ("parent-retry-repair",3146,Request(3146),20,[3146],[4873],"Town",0,false),
            ("child-no-parent",3157,Request(3157),20,[],[4873],"Town",0,false),
            ("child-in-order",3157,Request(3157),20,[3146],[4873],"Town",0,false),
            ("child-out-of-order",3054,Request(3054),20,[3146],[4873],"Town",0,false),
            ("child-second",3054,Request(3054),20,[3146],[4873,3157],"Town",0,false),
            ("side",649,Request(649),65,[],[674],"Town",0,false),
            ("side-missing",649,Request(649),65,[],[],"Town",0,false),
            ("historical-collision",4873,Request(4873),20,[],[3145,3156],"Town",0,false),
            ("side-late-exception",6250,Request(6250),89,[],[3944],"Town",0,false),
            ("faction-town",3870,Request(3870),85,[],[3868],"Town",3,false),
            ("faction-not-town",3870,Request(3870),85,[],[3868],"Dungeon",3,false),
            ("faction-answer-mismatch",3872,Request(3872),85,[],[3868],"Town",3,false),
            ("orphan-sub",3879,Request(3879),87,[],[],"Town",0,false),
            ("fault",3145,Request(3145),20,[],[],"Town",0,true),
            ("stale-selected",3145,Request(3145),20,[],[],"Town",4,false),
        };
        foreach (var spec in definitions)
        {
            var fixture=NativeGameOracle.PreviewStore(options.ConnectionString,log,Path.Combine(Path.GetDirectoryName(output)!,"quest-accept-preview"));
            string sql=Environment.GetEnvironmentVariable("CN100_PREVIEW_CONNECTION")!;
            var row=fixture.Store.FindCharacter(seed.Id)!;
            var state=JsonNode.Parse(row.StateJson)!.AsObject();
            state["level"]=spec.Level;
            state["exp"]=CharStore.TotalExpForLevel(spec.Level);
            state["skills"]=JsonSerializer.SerializeToNode(SkillBranches.Initial(0,spec.Level,0));
            state["tutorial_finished"]=true;
            state["completed_quests"]=JsonSerializer.SerializeToNode(spec.Done);
            state["accepted_quests"]=JsonSerializer.SerializeToNode(spec.Active);
            if(spec.Variant==3)state["faction_question_answers"]=JsonNode.Parse("{\"3868\":0}");
            row=(CharRow)commit.Invoke(fixture.Store,[row,state.ToJsonString(),spec.Level])!;
            using var stream=new MemoryStream();
            var s=new GameSession{Authed=true,Account=row.AccountId,Selected=spec.Variant==1?null:row,Roster=fixture.Store.ListCharacters(row.AccountId),Phase=spec.Phase,Perks=SoloPerks.Legacy,GamePort=10019,Stream=stream};
            s.AcceptedQuests.AddRange(CharStore.GetAcceptedQuests(row));
            var game=new GameServer(fixture.Config,fixture.Store,log,new AuthPending());
            if(s.Selected!=null&&spec.Variant!=2)register.Invoke(game,[s]);
            if(spec.Variant==4){var concurrent=JsonNode.Parse(row.StateJson)!.AsObject(); concurrent["gm_sp"]=7; _=commit.Invoke(fixture.Store,[row,concurrent.ToJsonString(),row.Level]);}
            var before=ReadJson(sql,"SELECT snapshot_json FROM cn100_characters");
            var globalsBefore=ReadJson(sql,"SELECT globals_json FROM cn100_world");
            long rev=Revision(sql);
            if(spec.Fault)Sql(sql,"CREATE TRIGGER quest_accept_fault BEFORE UPDATE ON cn100_characters FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='quest accept failed'");
            try {
                var args=new object?[core.GetParameters().Length];args[0]=stream;args[1]=s;args[2]="quest-accept-fixture";args[3]=(ushort)31;args[4]=spec.Body;
                await (Task)core.Invoke(game,args)!;
            } finally { if(spec.Fault)Sql(sql,"DROP TRIGGER quest_accept_fault"); }
            stream.Position=0;var frames=new List<byte[]>();
            while(stream.Position<stream.Length)frames.Add(await Wire.ReadServerFrameAsync(stream,CancellationToken.None));
            var ack=frames.SingleOrDefault(f=>f[0]==1&&BitConverter.ToUInt16(f,1)==31)??throw new InvalidDataException("Missing actual C31 ACK "+spec.Name);
            if(ack[16]==0&&frames.Count is not (1 or 5))throw new InvalidDataException("Unexpected failed C31 packets "+spec.Name);
            if(ack[16]==1&&frames.Count is not (1 or 5))throw new InvalidDataException("Unexpected successful C31 packets "+spec.Name);
            cases.Add(new{spec.Name,spec.Quest,spec.Body,spec.Fault,spec.Phase,Current=spec.Variant!=1&&spec.Variant!=2,SelectedBefore=spec.Variant==1?null:row,SelectedAfter=s.Selected,
                PhysicalBefore=before,PhysicalAfter=ReadJson(sql,"SELECT snapshot_json FROM cn100_characters"),
                BeforeRevision=rev,AfterRevision=Revision(sql),BeforeGlobals=globalsBefore,AfterGlobals=ReadJson(sql,"SELECT globals_json FROM cn100_world"),
                Now=DateTimeOffset.UtcNow.ToUnixTimeSeconds(),Frames=frames});
        }
        File.WriteAllBytes(output,JsonSerializer.SerializeToUtf8Bytes(new{Schema=1,SourceCommit,RustCommit=rustCommit,Account=account,Cases=cases}));
        Console.WriteLine($"CSHARP_QUEST_ACCEPT_SOURCE_PASS cases={cases.Count} handler=C31 actual=dispatch-core mysql=true");
    }
}
