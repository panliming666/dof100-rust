using System.Reflection;
using System.Text.Json;
using System.Text.Json.Nodes;
using System.Text.RegularExpressions;
using FreshRoot;
using MySqlConnector;

internal static class NativeSkillTrainingOracle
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
    private static byte[] Body(byte tree,byte mode,params (ushort Id,byte Refund,byte Count)[] skills)
    {
        var b=new List<byte>{tree,(byte)skills.Length};
        foreach(var entry in skills){Wire.PutU16(b,entry.Id);b.Add(entry.Refund);b.Add(entry.Count);}
        b.Add(mode);return b.ToArray();
    }
    private static void SetContract(CharStore store,string account,long expiry)
    {
        var old=typeof(CharStore).GetField("_file",Private)!.GetValue(store)!;
        var next=old.GetType().GetMethod("StageRoster")!.Invoke(old,null)!;
        var field=next.GetType().GetProperty("PremiumExpirations")!;
        var data=new Dictionary<string,Dictionary<byte,long>>((Dictionary<string,Dictionary<byte,long>>)field.GetValue(old)!);
        data[account]=new(){{27,expiry}};
        field.SetValue(next,data);
        typeof(CharStore).GetMethod("SaveFile",Private)!.Invoke(store,[next]);
    }
    internal static async Task Run(string outputFile)
    {
        var options=new MySqlConnectionStringBuilder(Environment.GetEnvironmentVariable("CN100_MYSQL_CONNECTION"));
        if(options.Server!="127.0.0.1"||options.Port!=33360||options.UserID!="cn100_audit"||
           !Regex.IsMatch(options.Database,"^dnf100_game_source_[0-9]+$")||string.IsNullOrEmpty(options.Password))
            throw new InvalidOperationException("Isolated training fixture required");
        if(Environment.GetEnvironmentVariable("SOURCE_COMMIT")!=SourceCommit)throw new InvalidOperationException("Source commit mismatch");
        string rustCommit=Environment.GetEnvironmentVariable("RUST_COMMIT")??"";
        if(!Regex.IsMatch(rustCommit,"^[0-9a-f]{40}$"))throw new InvalidOperationException("Rust commit mismatch");
        string output=Path.GetFullPath(outputFile);Directory.CreateDirectory(Path.GetDirectoryName(output)!);
        var log=new FileLog(Path.Combine(Path.GetDirectoryName(output)!,"skill-training-source-log"));
        var config=new AppConfig();CharStore.InitializeMySql(config);
        var initial=new CharStore(config,log,Path.Combine(Path.GetDirectoryName(output)!,"skill-training-source"));
        if(initial.Counts()!=(0,0)||!initial.CreateAccount("training_account",FixtureCredentials.LoginSecret))throw new InvalidOperationException("Training seed");
        for(int job=0;job<16;job++)
            _=initial.CreateCharacter("training_account","Train"+job,job,job,0)??throw new InvalidOperationException("Training career "+job);
        var account=ReadJson(options.ConnectionString,"SELECT snapshot_json FROM cn100_accounts WHERE account_id='training_account'");
        var cases=new List<object>();
        var core=typeof(GameServer).GetMethod("DispatchCoreAsync",Private)!;
        var register=typeof(GameServer).GetMethod("RegisterOnline",Private)!;
        var commit=typeof(CharStore).GetMethod("CommitCharacterState",Private,null,[typeof(CharRow),typeof(string),typeof(int)],null)!;
        var defs=new List<(string Name,int Job,int Level,byte Grow,byte[] Body,int Variant,string Phase,bool Fault)> {
            ("learn-common",0,2,0,Body(0,0,(179,0,1)),0,"Town",false),
            ("refund-common",0,2,0,Body(1,1,(179,1,2)),1,"Town",false),
            ("cap",0,2,0,Body(0,0,(179,0,4)),0,"Town",false),
            ("floor",0,2,0,Body(0,0,(179,1,1)),0,"Town",false),
            ("bulk-sp",0,6,0,Body(255,3,(179,0,1),(5,0,1)),0,"Town",false),
            ("atomic-reject",0,6,0,Body(0,0,(179,0,1),(174,0,1)),0,"Town",false),
            ("duplicate",0,2,0,Body(0,0,(179,0,1),(179,0,1)),0,"Town",false),
            ("bad-direction",0,2,0,Body(0,0,(179,2,1)),0,"Town",false),
            ("zero-ranks",0,2,0,Body(0,0,(179,0,0)),0,"Town",false),
            ("bad-mode",0,2,0,Body(0,2,(179,0,1)),0,"Town",false),
            ("bad-tree",0,2,0,Body(2,0,(179,0,1)),0,"Town",false),
            ("short",0,2,0,[0,1,179],0,"Town",false),
            ("trailing",0,2,0,[..Body(0,0,(179,0,1)),1],0,"Town",false),
            ("extended",0,2,0,[..Body(0,3,(179,0,1)),1,2,3,4],0,"Town",false),
            ("fixed-basic",0,2,0,Body(0,0,(174,0,1)),0,"Town",false),
            ("fixed-awakening",0,60,17,Body(0,0,(86,0,1)),0,"Town",false),
            ("expert",0,30,0,Body(0,0,(191,0,1)),0,"Town",false),
            ("unknown",0,2,0,Body(0,0,(65535,0,1)),0,"Town",false),
            ("wrong-phase",0,2,0,Body(0,0,(179,0,1)),0,"Dungeon",false),
            ("no-selection",0,2,0,Body(0,0,(179,0,1)),2,"Town",false),
            ("poor-sp",0,2,0,Body(0,0,(179,0,1)),3,"Town",false),
            ("slot-full",0,20,0,Body(0,0,(179,0,8)),4,"Town",false),
            ("tp-learn",0,50,0,Body(0,0,(142,0,1)),0,"Town",false),
            ("tp-refund",0,50,0,Body(0,0,(142,1,1)),5,"Town",false),
            ("tp-insufficient",0,50,0,Body(0,0,(142,0,2)),0,"Town",false),
            ("tp-prereq",0,50,0,Body(0,0,(140,0,1)),0,"Town",false),
            ("contract-cap",0,2,0,Body(0,0,(5,0,1)),6,"Town",false),
            ("no-contract-cap",0,2,0,Body(0,0,(5,0,1)),0,"Town",false),
            ("discounted-awake",0,90,33,Body(0,0,(245,0,1)),7,"Town",false),
            ("undiscounted-awake",0,90,33,Body(0,0,(245,0,1)),0,"Town",false),
            ("legacy-fallback",0,2,0,Body(0,0,(179,0,1)),8,"Town",false),
            ("save-failure",0,2,0,Body(0,0,(179,0,1)),0,"Town",true),
        };
        for(int job=0;job<16;job++)defs.Add(("career-"+job,job,15,0,[],9,"Town",false));
        foreach(var spec in defs) {
            var fixture=NativeGameOracle.PreviewStore(options.ConnectionString,log,Path.Combine(Path.GetDirectoryName(output)!,"skill-training-preview"));
            string sql=Environment.GetEnvironmentVariable("CN100_PREVIEW_CONNECTION")!;
            var row=fixture.Store.ListCharacters("training_account").Single(r=>r.Job==spec.Job);
            var state=JsonNode.Parse(row.StateJson)!.AsObject();
            state["level"]=spec.Level;state["exp"]=CharStore.TotalExpForLevel(spec.Level);state["grow_type"]=spec.Grow;
            state["skills"]=JsonSerializer.SerializeToNode(SkillBranches.Initial(spec.Grow,spec.Level,spec.Job));state["sp_spent"]=0;
            state["completed_quests"]=new JsonArray();
            switch(spec.Variant){
                case 1:
                    var ranks=state["skills"]!.Deserialize<int[][]>()!;
                    ranks.Single(r=>r[0]==179)[1]=9;
                    state["skills"]=JsonSerializer.SerializeToNode(ranks);state["sp_spent"]=20;break;
                case 3:state["sp_spent"]=65535;break;
                case 4:
                    var slots=new JsonArray();
                    for(int slot=0;slot<14;slot++)slots.Add(new JsonArray(1000+slot,1,slot));
                    for(int slot=102;slot<255;slot++)slots.Add(new JsonArray(1000+slot,1,slot));
                    state["skills"]=slots;break;
                case 5:
                    state["skills"]!.AsArray().Add(new JsonArray(142,1,254));break;
                case 7:state["completed_quests"]=new JsonArray(6413);break;
                case 8:state.Remove("skills");break;
            }
            row=(CharRow)commit.Invoke(fixture.Store,[row,state.ToJsonString(),spec.Level])!;
            if(spec.Variant==6)SetContract(fixture.Store,row.AccountId,DateTimeOffset.UtcNow.ToUnixTimeSeconds()+7200);
            byte[] body=spec.Body;
            if(spec.Variant==9) {
                var skills=CharStore.GetSkills(row);
                uint candidate=Enumerable.Range(1,511).Where(id=>id is not (174 or >=191 and <=194))
                    .Where(id=>SkillBranches.Get(row.Job,id,spec.Grow) is {} def && !def.UsesTp && def.Prereq.Length==0 &&
                        SkillCatalog.Cap(def,row.Level)>skills.GetValueOrDefault(id).Level &&
                        SkillCatalog.Cost(def,skills.GetValueOrDefault(id).Level+1)<=CharStore.AvailableSp(row))
                    .Select(id=>(uint)id).First();
                body=Body(0,0,((ushort)candidate,0,1));
            }
            using var stream=new MemoryStream();
            var s=new GameSession{Authed=true,Account=row.AccountId,Selected=spec.Variant==2?null:row,Roster=fixture.Store.ListCharacters(row.AccountId),Phase=spec.Phase,Perks=SoloPerks.Legacy,GamePort=10019,Stream=stream};
            var game=new GameServer(fixture.Config,fixture.Store,log,new AuthPending());
            if(s.Selected!=null)register.Invoke(game,[s]);
            var before=Rows(sql);var globals=ReadJson(sql,"SELECT globals_json FROM cn100_world");long rev=Revision(sql);
            if(spec.Fault)Sql(sql,"CREATE TRIGGER skill_training_fault BEFORE UPDATE ON cn100_characters FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='training save failed'");
            try{
                var args=new object?[core.GetParameters().Length];args[0]=stream;args[1]=s;args[2]="skill-training-fixture";args[3]=(ushort)29;args[4]=body;
                await (Task)core.Invoke(game,args)!;
            }finally{if(spec.Fault)Sql(sql,"DROP TRIGGER skill_training_fault");}
            stream.Position=0;var frames=new List<byte[]>();
            while(stream.Position<stream.Length)frames.Add(await Wire.ReadServerFrameAsync(stream,CancellationToken.None));
            if(frames.Count!=(spec.Variant==2?1:2)||frames[0][0]!=1||BitConverter.ToUInt16(frames[0],1)!=29||
                (frames.Count==2&&(frames[1][0]!=0||BitConverter.ToUInt16(frames[1],1)!=19)))
                throw new InvalidDataException("Source C29 packet order: "+spec.Name);
            if(spec.Variant==9&&frames[0][16]!=1)throw new InvalidDataException("Career training failed: "+spec.Job);
            cases.Add(new{spec.Name,spec.Job,spec.Level,spec.Grow,Body=body,spec.Phase,spec.Fault,SelectedBefore=spec.Variant==2?null:row,SelectedAfter=s.Selected,
                BeforeRows=before,AfterRows=Rows(sql),BeforeRevision=rev,AfterRevision=Revision(sql),BeforeGlobals=globals,AfterGlobals=ReadJson(sql,"SELECT globals_json FROM cn100_world"),
                Now=DateTimeOffset.UtcNow.ToUnixTimeSeconds(),Frames=frames});
        }
        File.WriteAllBytes(output,JsonSerializer.SerializeToUtf8Bytes(new{Schema=1,SourceCommit,RustCommit=rustCommit,Account=account,Cases=cases}));
        Console.WriteLine($"CSHARP_SKILL_TRAINING_SOURCE_PASS cases={cases.Count} careers=16 handler=C29 actual=dispatch-core mysql=true");
    }
}
