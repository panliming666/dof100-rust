using System.Reflection;
using System.Text.Json;
using System.Text.Json.Nodes;
using System.Text.RegularExpressions;
using FreshRoot;
using MySqlConnector;

internal static class NativeTutorialLevelOracle
{
    private const BindingFlags Private=BindingFlags.Instance|BindingFlags.NonPublic;
    private const string SourceCommit="68d38fbd5e2a26e6cbef6a500325a27299ddac1f";
    private static long Revision(string connection){
        using var db=new MySqlConnection(connection);db.Open();
        using var cmd=new MySqlCommand("SELECT revision FROM cn100_world WHERE singleton=1",db);
        return Convert.ToInt64(cmd.ExecuteScalar());
    }
    private static JsonElement ReadJson(string connection,string query){
        using var db=new MySqlConnection(connection);db.Open();
        using var cmd=new MySqlCommand(query,db);return JsonSerializer.Deserialize<JsonElement>((string)cmd.ExecuteScalar()!);
    }
    private static JsonElement[] Rows(string connection){
        using var db=new MySqlConnection(connection);db.Open();
        using var cmd=new MySqlCommand("SELECT snapshot_json FROM cn100_characters ORDER BY slot_value,character_id",db);
        using var reader=cmd.ExecuteReader();var rows=new List<JsonElement>();
        while(reader.Read())rows.Add(JsonSerializer.Deserialize<JsonElement>(reader.GetString(0)));
        return rows.ToArray();
    }
    private static void Sql(string connection,string query){
        using var db=new MySqlConnection(connection);db.Open();
        using var cmd=new MySqlCommand(query,db);cmd.ExecuteNonQuery();
    }
    internal static async Task Run(string outputFile){
        var options=new MySqlConnectionStringBuilder(Environment.GetEnvironmentVariable("CN100_MYSQL_CONNECTION"));
        if(options.Server!="127.0.0.1"||options.Port!=33360||options.UserID!="cn100_audit"||
            !Regex.IsMatch(options.Database,"^dnf100_game_source_[0-9]+$")||string.IsNullOrEmpty(options.Password))
            throw new InvalidOperationException("Dedicated C475 fixture required");
        if(Environment.GetEnvironmentVariable("SOURCE_COMMIT")!=SourceCommit)throw new InvalidOperationException("Source commit mismatch");
        string rustCommit=Environment.GetEnvironmentVariable("RUST_COMMIT")??"";
        if(!Regex.IsMatch(rustCommit,"^[0-9a-f]{40}$"))throw new InvalidOperationException("Rust commit mismatch");
        string output=Path.GetFullPath(outputFile);Directory.CreateDirectory(Path.GetDirectoryName(output)!);
        var log=new FileLog(Path.Combine(Path.GetDirectoryName(output)!,"tutorial-level-source-log"));
        var config=new AppConfig();CharStore.InitializeMySql(config);
        var initial=new CharStore(config,log,Path.Combine(Path.GetDirectoryName(output)!,"tutorial-level-source"));
        if(initial.Counts()!=(0,0)||!initial.CreateAccount("tutorial_account",FixtureCredentials.LoginSecret))throw new InvalidOperationException("Tutorial seed");
        for(int job=0;job<16;job++)
            _=initial.CreateCharacter("tutorial_account","Tutorial"+job,job,job,0)??throw new InvalidOperationException("Tutorial career "+job);
        var account=ReadJson(options.ConnectionString,"SELECT snapshot_json FROM cn100_accounts WHERE account_id='tutorial_account'");
        var cases=new List<object>();
        var core=typeof(GameServer).GetMethod("DispatchCoreAsync",Private)!;
        var register=typeof(GameServer).GetMethod("RegisterOnline",Private)!;
        var commit=typeof(CharStore).GetMethod("CommitCharacterState",Private,null,[typeof(CharRow),typeof(string),typeof(int)],null)!;
        var defs=new List<(string Name,int Job,int Level,uint Dungeon,int Variant,byte[] Body,bool Fault)>{
            ("tutorial-first",0,1,7110,0,[],false),
            ("tutorial-partial",0,1,7110,1,[1,2,3,4],false),
            ("tutorial-already-level2",0,2,7110,0,[],false),
            ("ordinary-unmodified",0,1,3,0,[],false),
            ("town-legacy-floor",0,39,0,2,[255],false),
            ("town-exp-recompute",0,1,0,3,[],false),
            ("unselected",0,1,0,4,[],false),
            ("capped-level100",0,100,3,5,[],false),
            ("tutorial-malformed-exp",0,1,7110,6,[],false),
            ("whitespace-normalization",0,2,0,7,[],false),
            ("save-failure",0,1,7110,0,[],true),
            ("header-level5-state1",0,5,7110,8,[],false),
            ("header-level1-state2",0,1,7110,9,[],false),
            ("missing-skill-list",0,1,7110,10,[],false),
        };
        uint[] tutorials=[7110,7111,7112,7113,7114,7115,7116,7117,7118,7119,7124,7125,7145,10001,10002,10005,100002457,100002493];
        for(int index=0;index<tutorials.Length;index++){
            uint dungeon=tutorials[index];
            if(!TutorialCatalog.IsTutorial(dungeon))throw new InvalidDataException("Pinned tutorial dungeon "+dungeon);
            defs.Add(("tutorial-map-"+dungeon,index%16,1,dungeon,0,[],false));
        }
        foreach(var spec in defs){
            var fixture=NativeGameOracle.PreviewStore(options.ConnectionString,log,Path.Combine(Path.GetDirectoryName(output)!,"tutorial-level-preview"));
            string sql=Environment.GetEnvironmentVariable("CN100_PREVIEW_CONNECTION")!;
            var row=fixture.Store.ListCharacters("tutorial_account").Single(r=>r.Job==spec.Job);
            var state=JsonNode.Parse(row.StateJson)!.AsObject();
            state["level"]=spec.Level;state["exp"]=CharStore.TotalExpForLevel(spec.Level);state["skills"]=JsonSerializer.SerializeToNode(SkillBranches.Initial(0,spec.Level,spec.Job));
            state["sp_spent"]=0;
            switch(spec.Variant){
                case 1:state["exp"]=500;break;
                case 2:state["exp"]=0;break;
                case 3:state["exp"]=CharStore.TotalExpForLevel(3);break;
                case 5:state["exp"]=CharStore.TotalExpForLevel(100)+123456UL;break;
                case 6:state["exp"]="legacy-exp";break;
                case 8:state["level"]=1;state["exp"]=0;break;
                case 9:state["level"]=2;state["exp"]=0;break;
                case 10:state.Remove("skills");break;
            }
            string raw=spec.Variant==7?state.ToJsonString(new JsonSerializerOptions{WriteIndented=true}):state.ToJsonString();
            row=(CharRow)commit.Invoke(fixture.Store,[row,raw,spec.Level])!;
            using var stream=new MemoryStream();
            var s=new GameSession{Authed=true,Account=row.AccountId,Selected=spec.Variant==4?null:row,Roster=fixture.Store.ListCharacters(row.AccountId),Phase=spec.Dungeon==0?"Town":"Dungeon",DungeonId=spec.Dungeon,Perks=SoloPerks.Legacy,GamePort=10019,Stream=stream};
            var game=new GameServer(fixture.Config,fixture.Store,log,new AuthPending());
            if(s.Selected!=null)register.Invoke(game,[s]);
            var before=Rows(sql);var globals=ReadJson(sql,"SELECT globals_json FROM cn100_world");long rev=Revision(sql);
            if(spec.Fault)Sql(sql,"CREATE TRIGGER tutorial_level_fault BEFORE UPDATE ON cn100_characters FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='tutorial level save failed'");
            bool threw=false;
            try{
                var args=new object?[core.GetParameters().Length];args[0]=stream;args[1]=s;args[2]="tutorial-level-fixture";args[3]=(ushort)475;args[4]=spec.Body;
                await (Task)core.Invoke(game,args)!;
            }catch(Exception)when(spec.Fault){threw=true;}
            finally{if(spec.Fault)Sql(sql,"DROP TRIGGER tutorial_level_fault");}
            if(threw!=spec.Fault)throw new InvalidDataException("Expected C475 persistence exception");
            stream.Position=0;var frames=new List<byte[]>();
            while(stream.Position<stream.Length)frames.Add(await Wire.ReadServerFrameAsync(stream,CancellationToken.None));
            if(frames.Count==0||frames[0][0]!=1||BitConverter.ToUInt16(frames[0],1)!=475||frames[0][16]!=1)
                throw new InvalidDataException("Missing first C475 ACK "+spec.Name);
            if(spec.Fault?frames.Count!=1:frames.Count<2||frames[1][0]!=0||BitConverter.ToUInt16(frames[1],1)!=37)
                throw new InvalidDataException("Source C475 EXP ordering "+spec.Name);
            cases.Add(new{spec.Name,spec.Job,spec.Level,spec.Dungeon,spec.Body,spec.Fault,Threw=threw,SelectedBefore=spec.Variant==4?null:row,SelectedAfter=s.Selected,
                BeforeRows=before,AfterRows=Rows(sql),BeforeRevision=rev,AfterRevision=Revision(sql),BeforeGlobals=globals,AfterGlobals=ReadJson(sql,"SELECT globals_json FROM cn100_world"),
                Now=DateTimeOffset.UtcNow.ToUnixTimeSeconds(),Frames=frames});
        }
        File.WriteAllBytes(output,JsonSerializer.SerializeToUtf8Bytes(new{Schema=1,SourceCommit,RustCommit=rustCommit,Account=account,Cases=cases}));
        Console.WriteLine($"CSHARP_TUTORIAL_LEVEL_SOURCE_PASS cases={cases.Count} tutorial-maps=18 careers=16 handler=C475 actual=dispatch-core mysql=true");
    }
}
