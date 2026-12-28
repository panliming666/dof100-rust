using System.Reflection;
using System.Text.Json;
using System.Text.Json.Nodes;
using System.Text.RegularExpressions;
using FreshRoot;
using MySqlConnector;

internal static class NativeQuestCompleteOracle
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
    private static byte[] Request(ushort id,bool compact=false) => compact?[(byte)id,(byte)(id>>8)]:[34,0,(byte)id,(byte)(id>>8)];

    internal static async Task Run(string outputFile)
    {
        var options = new MySqlConnectionStringBuilder(Environment.GetEnvironmentVariable("CN100_MYSQL_CONNECTION"));
        if (options.Server!="127.0.0.1" || options.Port!=33360 || options.UserID!="cn100_audit" ||
            !Regex.IsMatch(options.Database,"^dnf100_game_source_[0-9]+$") || string.IsNullOrEmpty(options.Password))
            throw new InvalidOperationException("Dedicated quest complete source fixture required");
        if (Environment.GetEnvironmentVariable("SOURCE_COMMIT")!=SourceCommit)
            throw new InvalidOperationException("Wrong CSharp revision");
        var rustCommit=Environment.GetEnvironmentVariable("RUST_COMMIT")??"";
        if(!Regex.IsMatch(rustCommit,"^[0-9a-f]{40}$"))throw new InvalidOperationException("Wrong Rust revision");
        var output=Path.GetFullPath(outputFile);
        Directory.CreateDirectory(Path.GetDirectoryName(output)!);
        var log=new FileLog(Path.Combine(Path.GetDirectoryName(output)!,"quest-complete-source-log"));
        var config=new AppConfig(); CharStore.InitializeMySql(config);
        var initial = new CharStore(config,log,Path.Combine(Path.GetDirectoryName(output)!,"quest-complete-source"));
        if(initial.Counts()!=(0,0)||!initial.CreateAccount("quest_account",FixtureCredentials.LoginSecret))throw new InvalidOperationException("Source fixture seed");
        var seed=initial.CreateCharacter("quest_account","QuestTest",9,0,0)!;
        var account=ReadJson(options.ConnectionString,"SELECT snapshot_json FROM cn100_accounts WHERE account_id='quest_account'");
        var cases=new List<object>();
        var core=typeof(GameServer).GetMethod("DispatchCoreAsync",Private)!;
        var register=typeof(GameServer).GetMethod("RegisterOnline",Private)!;
        var commit=typeof(CharStore).GetMethod("CommitCharacterState",Private,null,[typeof(CharRow),typeof(string),typeof(int)],null)!;
        var definitions = new (string Name,ushort Quest,byte[] Body,int Level,uint[] Active,uint[] Done,string Phase,int Variant,bool Fault)[] {
            ("regular",4873,Request(4873),20,[4873],[3145],"Town",0,false),
            ("already-completed",4873,Request(4873),20,[],[3145,4873],"Town",0,false),
            ("not-ready",4873,Request(4873),20,[4873],[3145],"Town",5,false),
            ("wrong-phase",4873,Request(4873),20,[4873],[3145],"Dungeon",0,false),
            ("short",4873,[34],20,[4873],[3145],"Town",0,false),
            ("compact",4873,Request(4873,true),20,[4873],[3145],"Town",0,false),
            ("five-byte",4873,[..Request(4873),88],20,[4873],[3145],"Town",0,false),
            ("extended",4873,[77,88,..Request(4873)[2..],0,0,99],20,[4873],[3145],"Town",0,false),
            ("no-selection",4873,Request(4873),20,[4873],[3145],"Town",1,false),
            ("not-current",4873,Request(4873),20,[4873],[3145],"Town",2,false),
            ("unknown",29999,Request(29999),20,[4873],[3145],"Town",0,false),
            ("early-catch-up",4873,Request(4873),2,[4873],[3145],"Town",0,false),
            ("drug-exp",4873,Request(4873),20,[4873],[3145],"Town",6,false),
            ("first-gear",3145,Request(3145),2,[3145],[],"Town",0,false),
            ("gear-full",3145,Request(3145),2,[3145],[],"Town",7,false),
            ("children-incomplete",3146,Request(3146),3,[3146,3157],[4873],"Town",0,false),
            ("parent-complete",3146,Request(3146),3,[3146,3054],[4873,3157,3054],"Town",0,false),
            ("child-object-complete",3157,Request(3157),3,[3146,3157],[4873],"Dungeon",0,false),
            ("child-no-parent",3157,Request(3157),3,[3157],[4873],"Dungeon",0,false),
            ("child-not-ready",3157,Request(3157),3,[3146,3157],[4873],"Dungeon",5,false),
            ("map-step-refused",3054,Request(3054),3,[3146,3054],[4873,3157],"Dungeon",0,false),
            ("potions",3147,Request(3147),5,[3147],[3146],"Town",0,false),
            ("ordinary-next",3148,Request(3148),8,[3148],[3147],"Dungeon",0,false),
            ("side-material",5651,Request(5651),60,[5651],[5650],"Town",8,false),
            ("side-material-locked",5651,Request(5651),60,[5651],[5650],"Town",9,false),
            ("side-material-missing",5651,Request(5651),60,[5651],[5650],"Town",0,false),
            ("main-material-stacks",3229,Request(3229),30,[3229],[3228],"Town",10,false),
            ("main-material-short",3229,Request(3229),30,[3229],[3228],"Town",11,false),
            ("main-multi-material",3291,Request(3291),41,[3291],[3290],"Town",12,false),
            ("child-material",3426,Request(3426),48,[3347,3426],[3425],"Town",13,false),
            ("gold-overflow",4873,Request(4873),20,[4873],[3145],"Town",14,false),
            ("fault",4873,Request(4873),20,[4873],[3145],"Town",0,true),
            ("stale-selected",4873,Request(4873),20,[4873],[3145],"Town",4,false),
        };
        foreach (var spec in definitions)
        {
            var fixture=NativeGameOracle.PreviewStore(options.ConnectionString,log,Path.Combine(Path.GetDirectoryName(output)!,"quest-complete-preview"));
            string sql=Environment.GetEnvironmentVariable("CN100_PREVIEW_CONNECTION")!;
            var row=fixture.Store.FindCharacter(seed.Id)!;
            var state=JsonNode.Parse(row.StateJson)!.AsObject();
            state["level"]=spec.Level;
            state["exp"]=CharStore.TotalExpForLevel(spec.Level);
            state["skills"]=JsonSerializer.SerializeToNode(SkillBranches.Initial(0,spec.Level,9));
            state["tutorial_finished"]=true;
            state["completed_quests"]=JsonSerializer.SerializeToNode(spec.Done);
            state["accepted_quests"]=JsonSerializer.SerializeToNode(spec.Active);
            if(spec.Variant!=5){
                state["wisdom_map_ready"]=JsonSerializer.SerializeToNode(new Dictionary<uint,bool>{{spec.Quest,true}});
                state["npc_quest_ready"]=JsonSerializer.SerializeToNode(new Dictionary<uint,bool>{{spec.Quest,true}});
                state["epic_hunt_counts"]=JsonSerializer.SerializeToNode(new Dictionary<uint,int[]>{{spec.Quest,new[]{1000,1000,1000}}});
            }
            switch(spec.Variant){
                case 6:state["adventure_quest_exp_until"]=DateTimeOffset.UtcNow.AddDays(2).ToUnixTimeSeconds();break;
                case 7:state["inventory"]=JsonSerializer.SerializeToNode(Enumerable.Range(9,32).Select(i=>new long[]{i,20002,1}).ToArray());break;
                case 8:state["inventory"]=new JsonArray(new JsonArray(177,4363,2));break;
                case 9:state["inventory"]=new JsonArray(new JsonArray(177,4363,1));state["inventory_locks"]=JsonNode.Parse("{\"177\":true}");break;
                case 10:state["inventory"]=new JsonArray(new JsonArray(177,10164820,18),new JsonArray(178,10164820,10));break;
                case 11:state["inventory"]=new JsonArray(new JsonArray(177,10164820,24));break;
                case 12:state["inventory"]=JsonSerializer.SerializeToNode(Enumerable.Range(0,6).Select(i=>new long[]{177+i,10165048+i,1}).ToArray());break;
                case 13:state["inventory"]=new JsonArray(new JsonArray(177,10164764,1));break;
                case 14:state["gold"]=int.MaxValue;break;
            }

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
            if(spec.Fault)Sql(sql,"CREATE TRIGGER quest_complete_fault BEFORE UPDATE ON cn100_characters FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='quest complete failed'");
            try {
                var args=new object?[core.GetParameters().Length];args[0]=stream;args[1]=s;args[2]="quest-complete-fixture";args[3]=(ushort)34;args[4]=spec.Body;
                await (Task)core.Invoke(game,args)!;
            } finally { if(spec.Fault)Sql(sql,"DROP TRIGGER quest_complete_fault"); }
            stream.Position=0;var frames=new List<byte[]>();
            while(stream.Position<stream.Length)frames.Add(await Wire.ReadServerFrameAsync(stream,CancellationToken.None));
            var ack=frames.SingleOrDefault(f=>f[0]==1&&BitConverter.ToUInt16(f,1)==34)??throw new InvalidDataException("Missing actual C34 ACK "+spec.Name);
            if(ack[16]==0&&frames.Count is not (1 or 3))throw new InvalidDataException("Unexpected failed C34 packets "+spec.Name);
            if(ack[16]==1&&frames.Count<4)throw new InvalidDataException("Unexpected successful C34 packets "+spec.Name);
            cases.Add(new{spec.Name,spec.Quest,spec.Body,spec.Fault,spec.Phase,Current=spec.Variant!=1&&spec.Variant!=2,SelectedBefore=spec.Variant==1?null:row,SelectedAfter=s.Selected,
                PhysicalBefore=before,PhysicalAfter=ReadJson(sql,"SELECT snapshot_json FROM cn100_characters"),
                BeforeRevision=rev,AfterRevision=Revision(sql),BeforeGlobals=globalsBefore,AfterGlobals=ReadJson(sql,"SELECT globals_json FROM cn100_world"),
                Now=DateTimeOffset.UtcNow.ToUnixTimeSeconds(),Frames=frames});
        }
        File.WriteAllBytes(output,JsonSerializer.SerializeToUtf8Bytes(new{Schema=1,SourceCommit,RustCommit=rustCommit,Account=account,Cases=cases}));
        Console.WriteLine($"CSHARP_QUEST_COMPLETE_SOURCE_PASS cases={cases.Count} handler=C34 actual=dispatch-core mysql=true");
    }
}
