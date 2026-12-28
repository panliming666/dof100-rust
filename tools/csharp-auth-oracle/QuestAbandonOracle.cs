using System.Reflection;
using System.Text.Json;
using System.Text.Json.Nodes;
using System.Text.RegularExpressions;
using FreshRoot;
using MySqlConnector;

internal static class NativeQuestAbandonOracle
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
    private static byte[] Request(ushort id,bool compact=false) => compact?[(byte)id,(byte)(id>>8)]:[32,0,(byte)id,(byte)(id>>8)];

    internal static async Task Run(string outputFile)
    {
        var options = new MySqlConnectionStringBuilder(Environment.GetEnvironmentVariable("CN100_MYSQL_CONNECTION"));
        if (options.Server!="127.0.0.1" || options.Port!=33360 || options.UserID!="cn100_audit" ||
            !Regex.IsMatch(options.Database,"^dnf100_game_source_[0-9]+$") || string.IsNullOrEmpty(options.Password))
            throw new InvalidOperationException("Dedicated quest abandon source fixture required");
        if (Environment.GetEnvironmentVariable("SOURCE_COMMIT")!=SourceCommit)
            throw new InvalidOperationException("Wrong CSharp revision");
        var rustCommit=Environment.GetEnvironmentVariable("RUST_COMMIT")??"";
        if(!Regex.IsMatch(rustCommit,"^[0-9a-f]{40}$"))throw new InvalidOperationException("Wrong Rust revision");
        var output=Path.GetFullPath(outputFile);
        Directory.CreateDirectory(Path.GetDirectoryName(output)!);
        var log=new FileLog(Path.Combine(Path.GetDirectoryName(output)!,"quest-abandon-source-log"));
        var config=new AppConfig(); CharStore.InitializeMySql(config);
        var initial = new CharStore(config,log,Path.Combine(Path.GetDirectoryName(output)!,"quest-abandon-source"));
        if(initial.Counts()!=(0,0)||!initial.CreateAccount("quest_account",FixtureCredentials.LoginSecret))throw new InvalidOperationException("Source fixture seed");
        var seed=initial.CreateCharacter("quest_account","QuestTest",0,0,0)!;
        var account=ReadJson(options.ConnectionString,"SELECT snapshot_json FROM cn100_accounts WHERE account_id='quest_account'");
        var cases=new List<object>();
        var core=typeof(GameServer).GetMethod("DispatchCoreAsync",Private)!;
        var register=typeof(GameServer).GetMethod("RegisterOnline",Private)!;
        var commit=typeof(CharStore).GetMethod("CommitCharacterState",Private,null,[typeof(CharRow),typeof(string),typeof(int)],null)!;
        var definitions = new (string Name,ushort Quest,byte[] Body,int Variant,bool Fault)[] {
            ("regular",3145,Request(3145),0,false),
            ("compact",3145,Request(3145,true),0,false),
            ("three-byte-compact",3145,[..Request(3145,true),77],0,false),
            ("extended",3145,[..Request(3145),77,88],0,false),
            ("not-accepted",3145,Request(3145),1,false),
            ("short",3145,[32],0,false),
            ("zero",0,Request(0),0,false),
            ("out-of-range",30000,Request(30000),0,false),
            ("enlightenment",12313,Request(12313),0,false),
            ("awakening-dialogue",6420,Request(6420),0,false),
            ("locked",8660,Request(8660),0,false),
            ("parent",3146,Request(3146),2,false),
            ("child-cannot-abandon",3157,Request(3157),2,false),
            ("parallel-trial-parent",8736,Request(8736),3,false),
            ("faction-choice",3870,Request(3870),4,false),
            ("completed-faction-question",3868,Request(3868),5,false),
            ("airship",12122,Request(12122),6,false),
            ("tower",6401,Request(6401),7,false),
            ("pet-step",2102,Request(2102),8,false),
            ("expert-final",11009,Request(11009),9,false),
            ("chalice-remove",5654,Request(5654),10,false),
            ("chalice-reduce",5654,Request(5654),11,false),
            ("chalice-locked",5654,Request(5654),12,false),
            ("no-selection",3145,Request(3145),13,false),
            ("fault",3145,Request(3145),0,true),
        };
        foreach (var spec in definitions)
        {
            var fixture=NativeGameOracle.PreviewStore(options.ConnectionString,log,Path.Combine(Path.GetDirectoryName(output)!,"quest-abandon-preview"));
            string sql=Environment.GetEnvironmentVariable("CN100_PREVIEW_CONNECTION")!;
            var row=fixture.Store.FindCharacter(seed.Id)!;
            var state=JsonNode.Parse(row.StateJson)!.AsObject();
            var active=new List<uint>{spec.Quest};
            switch(spec.Variant) {
                case 1:active.Clear();break;
                case 2:active=[3146,3157,3054,3146];break;
                case 3:active=[8736,8737,8738,8739,8740,8741,8742,8743];break;
                case 4:state["faction_choice"]=3870;break;
                case 5:state["completed_quests"]=new JsonArray(3868);break;
                case 6:state["quest_airship_used"]=true;break;
                case 7:state["tower_dazzlement"]=JsonNode.Parse("{\"Tasks\":[6400,6401,6402,6401],\"Last\":5,\"Boxes\":{\"0\":{\"Depth\":4,\"Unknown\":7,\"Items\":[{\"Item\":123,\"Count\":2}]}},\"Unknown\":7}");break;
                case 8:state["pet_quest_serial"]=JsonSerializer.SerializeToNode(new Dictionary<uint,int>{{2102,77},{2104,88}});break;
                case 9:state["expert_job"]=JsonNode.Parse("{\"id\":1,\"practice\":true,\"Keep\":4}");break;
                case 10:case 11:case 12:
                    state["inventory"]=new JsonArray(new JsonArray(177,4365,spec.Variant==11?2:1),new JsonArray(178,1065,2));
                    if(spec.Variant==12)state["inventory_locks"]=JsonNode.Parse("{\"177\":true}");
                    break;
            }
            if(spec.Variant!=5)state["completed_quests"]=new JsonArray();
            state["accepted_quests"]=JsonSerializer.SerializeToNode(active);
            foreach(string f in new[]{"npc_quest_ready","epic_hunt_counts","wisdom_map_ready","quest_hunt_ready","quest_clear_counts","story_map_ready","faction_question_answers"})
            {
                var progress=new JsonObject();
                foreach(uint id in active.Distinct())
                    progress[id.ToString()] = f=="epic_hunt_counts" ? new JsonArray(1) :
                        f is "quest_clear_counts" or "faction_question_answers" ? JsonValue.Create(1) : JsonValue.Create(true);
                progress["123456"]=9;
                state[f]=progress;
            }
            row=(CharRow)commit.Invoke(fixture.Store,[row,state.ToJsonString(),row.Level])!;
            using var stream=new MemoryStream();
            var s=new GameSession{Authed=true,Account=row.AccountId,Selected=spec.Variant==13?null:row,Roster=fixture.Store.ListCharacters(row.AccountId),Phase="Town",Perks=SoloPerks.Legacy,GamePort=10019,Stream=stream};
            s.AcceptedQuests.AddRange(CharStore.GetAcceptedQuests(row));
            var game=new GameServer(fixture.Config,fixture.Store,log,new AuthPending());
            if(s.Selected!=null)register.Invoke(game,[s]);
            var before=ReadJson(sql,"SELECT snapshot_json FROM cn100_characters");
            var globalsBefore=ReadJson(sql,"SELECT globals_json FROM cn100_world");
            long rev=Revision(sql);
            if(spec.Fault)Sql(sql,"CREATE TRIGGER quest_abandon_fault BEFORE UPDATE ON cn100_characters FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='quest abandon failed'");
            try {
                var args=new object?[core.GetParameters().Length];args[0]=stream;args[1]=s;args[2]="quest-abandon-fixture";args[3]=(ushort)32;args[4]=spec.Body;
                await (Task)core.Invoke(game,args)!;
            } finally { if(spec.Fault)Sql(sql,"DROP TRIGGER quest_abandon_fault"); }
            stream.Position=0;var frames=new List<byte[]>();
            while(stream.Position<stream.Length)frames.Add(await Wire.ReadServerFrameAsync(stream,CancellationToken.None));
            var ack=frames.SingleOrDefault(f=>f[0]==1&&BitConverter.ToUInt16(f,1)==32)??throw new InvalidDataException("Missing actual C32 ACK "+spec.Name);
            if(ack[16]==0&&frames.Count!=1)throw new InvalidDataException("Unexpected failed C32 packets "+spec.Name);
            if(ack[16]==1&&frames.Count is not (5 or 6))throw new InvalidDataException("Unexpected successful C32 packets "+spec.Name);
            cases.Add(new{spec.Name,spec.Quest,spec.Body,spec.Fault,SelectedBefore=spec.Variant==13?null:row,SelectedAfter=s.Selected,
                PhysicalBefore=before,PhysicalAfter=ReadJson(sql,"SELECT snapshot_json FROM cn100_characters"),
                BeforeRevision=rev,AfterRevision=Revision(sql),BeforeGlobals=globalsBefore,AfterGlobals=ReadJson(sql,"SELECT globals_json FROM cn100_world"),
                Now=DateTimeOffset.UtcNow.ToUnixTimeSeconds(),Frames=frames});
        }
        File.WriteAllBytes(output,JsonSerializer.SerializeToUtf8Bytes(new{Schema=1,SourceCommit,RustCommit=rustCommit,Account=account,Cases=cases}));
        Console.WriteLine($"CSHARP_QUEST_ABANDON_SOURCE_PASS cases={cases.Count} handler=C32 actual=dispatch-core mysql=true");
    }
}
