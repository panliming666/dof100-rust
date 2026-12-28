using System.Reflection;
using System.Text.Json;
using System.Text.Json.Nodes;
using System.Text.RegularExpressions;
using FreshRoot;
using MySqlConnector;

internal static class NativeQuestAbandonActivityOracle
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

    private static readonly ushort[] Relevant=[364,368,455,2245,2301,2631,2646,4171,9999,10003];
    private sealed record Profile(string Name,int Level,ushort Quest,uint[] Completed,ActivityControl.Snapshot? Configuration,uint? MustOffer=null,uint? MustHide=null);
    private static ActivityControl.Snapshot Config(bool master,ushort[] enabled,ushort[] disabled,int size=0)
    {
        // Historic dates deliberately do not gate source Enabled or Sanctuary.
        var oldStart=DateTimeOffset.Parse("2020-01-01T00:00:00Z");
        var oldEnd=DateTimeOffset.Parse("2020-02-01T00:00:00Z");
        var entries=enabled.Select(id=>new ActivityControl.Entry(id,"Fixture "+id,true,oldStart,oldEnd))
            .Concat(disabled.Select(id=>new ActivityControl.Entry(id,"Fixture "+id,false))).ToList();
        for(ushort id=1000;entries.Count<size;id++)
            if(!entries.Any(e=>e.Id==id))entries.Add(new ActivityControl.Entry(id,"Unused "+id,false));
        return new ActivityControl.Snapshot(12,master,entries.ToArray());
    }
    private static byte[] Request(ushort id)=>[32,0,(byte)id,(byte)(id>>8)];
    internal static async Task Run(string outputFile)
    {
        var options=new MySqlConnectionStringBuilder(Environment.GetEnvironmentVariable("CN100_MYSQL_CONNECTION"));
        if(options.Server!="127.0.0.1"||options.Port!=33360||options.UserID!="cn100_audit"||
            !Regex.IsMatch(options.Database,"^dnf100_game_source_[0-9]+$")||string.IsNullOrEmpty(options.Password))
            throw new InvalidOperationException("Isolated C32 activity source fixture required");
        if(Environment.GetEnvironmentVariable("SOURCE_COMMIT")!=SourceCommit)throw new InvalidOperationException("Source commit");
        string rustCommit=Environment.GetEnvironmentVariable("RUST_COMMIT")??"";
        if(!Regex.IsMatch(rustCommit,"^[0-9a-f]{40}$"))throw new InvalidOperationException("Rust commit");
        string output=Path.GetFullPath(outputFile);Directory.CreateDirectory(Path.GetDirectoryName(output)!);
        var log=new FileLog(Path.Combine(Path.GetDirectoryName(output)!,"quest-abandon-activity-log"));
        var cfg=new AppConfig();CharStore.InitializeMySql(cfg);
        var initial=new CharStore(cfg,log,Path.Combine(Path.GetDirectoryName(output)!,"quest-abandon-activity-seed"));
        if(initial.Counts()!=(0,0)||!initial.CreateAccount("quest_account",FixtureCredentials.LoginSecret))throw new InvalidOperationException("Source seed");
        var seed=initial.CreateCharacter("quest_account","QuestMage",3,0,0)??throw new InvalidOperationException("Source mage");
        var account=ReadJson(options.ConnectionString,"SELECT snapshot_json FROM cn100_accounts WHERE account_id='quest_account'");
        var catalog=JsonSerializer.SerializeToElement(NativeQuestMetadata.Read());
        ushort[] exported=catalog.GetProperty("Rows").EnumerateArray()
            .Select(r=>r.GetProperty("Event").GetUInt16()).Where(id=>id!=0).Distinct().Order().ToArray();
        if(!exported.SequenceEqual(Relevant))throw new InvalidDataException("Pinned quest event directory changed");
        var cases=new List<object>();
        var core=typeof(GameServer).GetMethod("DispatchCoreAsync",Private)!;
        var register=typeof(GameServer).GetMethod("RegisterOnline",Private)!;
        var commit=typeof(CharStore).GetMethod("CommitCharacterState",Private,null,[typeof(CharRow),typeof(string),typeof(int)],null)!;
        var definitions=new Profile[]{
            new("default",1,3145,[],null,MustHide:20844),
            new("master-off",100,3145,[12422],Config(false,Relevant.Append((ushort)2107).ToArray(),[]),MustHide:8895),
            new("mage",1,3145,[],Config(true,[364],[]),20844),
            new("world-tree",1,3145,[],Config(true,[10003],[]),9758),
            new("placeholder-event",95,3145,[],Config(true,[9999],[]),17005),
            new("daily455",70,3145,[],Config(true,[455],[]),8513),
            new("daily2245",70,3145,[],Config(true,[2245],[]),8555),
            new("daily2301",85,3145,[1994],Config(true,[2301],[]),8538),
            new("alias-enabled",100,3145,[],Config(true,[2107],[368]),8895),
            new("alias-disabled",100,3145,[],Config(true,[368],[2107]),MustHide:8895),
            new("alias-migrated",100,3145,[],Config(true,[368],[]),MustHide:8895),
            new("alias-capacity256",100,3145,[],Config(true,[368],[],256),8895),
            new("alias-capacity255",100,3145,[],Config(true,[368],[],255),8895),
            new("alias-capacity252",100,3145,[],Config(true,[368],[],252),MustHide:8895),
            new("sanctuary-open",100,3145,[12422],Config(true,[2646],[]),17000),
            new("sanctuary-last-week",100,3145,[12422,17000,17001,17002],Config(true,[2646],[]),17003),
            new("sanctuary-closed",100,17003,[12422,17000,17001,17002],Config(false,[2646],[]),MustHide:17003),
            new("destiny",100,3145,[],Config(true,[4171],[]),8884),
            new("neo",100,3145,[],Config(true,[2631],[]),8891),
            new("all",100,3145,[12422,1994],Config(true,Relevant.Append((ushort)2107).ToArray(),[]),17000),
            new("active-event-hidden",1,9758,[],Config(false,[10003],[]),MustHide:9758),
            new("active-event-open",1,9758,[],Config(true,[10003],[]),9758),
        };
        foreach(var spec in definitions)
        {
            Console.WriteLine("C32 activity source "+spec.Name);
            string root=Path.Combine(Path.GetDirectoryName(output)!,"quest-abandon-activity-"+spec.Name);
            if(spec.Configuration!=null){
                Directory.CreateDirectory(Path.Combine(root,"state"));
                File.WriteAllText(Path.Combine(root,"state","activities.json"),JsonSerializer.Serialize(spec.Configuration));
            }
            var fixture=NativeGameOracle.PreviewStore(options.ConnectionString,log,root);
            string sql=Environment.GetEnvironmentVariable("CN100_PREVIEW_CONNECTION")!;
            var row=fixture.Store.FindCharacter(seed.Id)!;
            var state=JsonNode.Parse(row.StateJson)!.AsObject();
            state["level"]=spec.Level;state["exp"]=CharStore.TotalExpForLevel(spec.Level);
            state["skills"]=JsonSerializer.SerializeToNode(SkillBranches.Initial(CharStore.NormalizeCareer(row.Job,0),spec.Level,row.Job));
            state["sp_spent"]=0;state["completed_quests"]=JsonSerializer.SerializeToNode(spec.Completed);
            state["accepted_quests"]=new JsonArray((int)spec.Quest);
            row=(CharRow)(commit.Invoke(fixture.Store,[row,state.ToJsonString(),spec.Level])??throw new InvalidDataException("Source level seed"));
            using var stream=new MemoryStream();
            var s=new GameSession{Authed=true,Account=row.AccountId,Selected=row,Roster=fixture.Store.ListCharacters(row.AccountId),Phase="Town",Perks=SoloPerks.Legacy,GamePort=10019,Stream=stream};
            s.AcceptedQuests.AddRange(CharStore.GetAcceptedQuests(row));
            var game=new GameServer(fixture.Config,fixture.Store,log,new AuthPending());
            register.Invoke(game,[s]);
            var before=ReadJson(sql,"SELECT snapshot_json FROM cn100_characters");
            var globalsBefore=ReadJson(sql,"SELECT globals_json FROM cn100_world");long rev=Revision(sql);
            byte[] body=Request(spec.Quest);
            var args=new object?[core.GetParameters().Length];args[0]=stream;args[1]=s;args[2]="quest-abandon-activity-fixture";args[3]=(ushort)32;args[4]=body;
            await (Task)core.Invoke(game,args)!;
            stream.Position=0;var frames=new List<byte[]>();
            while(stream.Position<stream.Length)frames.Add(await Wire.ReadServerFrameAsync(stream,CancellationToken.None));
            if(frames.Count!=5||frames[0][0]!=1||BitConverter.ToUInt16(frames[0],1)!=32||frames[0][16]!=1||BitConverter.ToUInt16(frames[^1],1)!=21)
                throw new InvalidDataException("Source C32 activity failed "+spec.Name);
            var activities=fixture.Store.ActivitySwitches;
            ushort[] visible=activities.VisibleEventIds().Where(Relevant.Contains).Order().ToArray();
            int week=visible.Contains((ushort)2646)?activities.MayWeek(2646,DateTimeOffset.UtcNow):-1;
            uint[] offers=QuestCatalog.Available(s.Selected!,activities).ToArray();
            if(spec.MustOffer is {} offer&&!offers.Contains(offer)||spec.MustHide is {} hide&&offers.Contains(hide))
                throw new InvalidDataException("Source expected offer condition "+spec.Name);
            cases.Add(new{spec.Name,spec.Quest,Body=body,spec.Configuration,Visible=visible,SanctuaryWeek=week,Offers=offers,
                SelectedBefore=row,SelectedAfter=s.Selected,PhysicalBefore=before,PhysicalAfter=ReadJson(sql,"SELECT snapshot_json FROM cn100_characters"),
                BeforeRevision=rev,AfterRevision=Revision(sql),BeforeGlobals=globalsBefore,AfterGlobals=ReadJson(sql,"SELECT globals_json FROM cn100_world"),
                Now=DateTimeOffset.UtcNow.ToUnixTimeSeconds(),Frames=frames});
        }
        File.WriteAllBytes(output,JsonSerializer.SerializeToUtf8Bytes(new{Schema=1,SourceCommit,RustCommit=rustCommit,Account=account,Cases=cases,Relevant}));
        Console.WriteLine($"CSHARP_QUEST_ABANDON_ACTIVITY_PASS cases={cases.Count} events={Relevant.Length} actual=dispatch-core mysql=true");
    }
}
