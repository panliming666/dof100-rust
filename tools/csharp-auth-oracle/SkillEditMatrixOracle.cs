using System.Reflection;
using System.Text.Json;
using System.Text.Json.Nodes;
using System.Text.RegularExpressions;
using FreshRoot;
using MySqlConnector;

internal static class NativeSkillEditMatrixOracle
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
    private static byte[] Slot(byte from, byte to, byte tree=0) => [tree, from, to,255,255,255,255,0];
    private static byte[] Command(ushort id, params byte[] keys) => [(byte)1,(byte)id,(byte)(id>>8),(byte)keys.Length,..keys];

    private static JsonElement[] Rows(string connection){
        using var db=new MySqlConnection(connection);db.Open();
        using var cmd=new MySqlCommand("SELECT snapshot_json FROM cn100_characters ORDER BY slot_value,character_id",db);
        using var reader=cmd.ExecuteReader();var rows=new List<JsonElement>();
        while(reader.Read())rows.Add(JsonSerializer.Deserialize<JsonElement>(reader.GetString(0)));
        return rows.ToArray();
    }

    internal static async Task Run(string outputFile){
        var options=new MySqlConnectionStringBuilder(Environment.GetEnvironmentVariable("CN100_MYSQL_CONNECTION"));
        if(options.Server!="127.0.0.1"||options.Port!=33360||options.UserID!="cn100_audit"||
            !Regex.IsMatch(options.Database,"^dnf100_game_source_[0-9]+$")||string.IsNullOrEmpty(options.Password))
            throw new InvalidOperationException("Dedicated skill matrix fixture required");
        if(Environment.GetEnvironmentVariable("SOURCE_COMMIT")!=SourceCommit)throw new InvalidOperationException("Source commit mismatch");
        string rustCommit=Environment.GetEnvironmentVariable("RUST_COMMIT")??"";
        if(!Regex.IsMatch(rustCommit,"^[0-9a-f]{40}$"))throw new InvalidOperationException("Rust commit mismatch");
        // Extract the exact actual source resource, not the Rust table.
        using var input=typeof(SkillBranches).Assembly.GetManifestResourceStream(typeof(SkillBranches).Assembly.GetManifestResourceNames().Single(n=>n.EndsWith("all-job-skills.json")))!;
        var all=JsonDocument.Parse(input).RootElement.EnumerateObject().ToDictionary(x=>int.Parse(x.Name),x=>x.Value.EnumerateObject().Select(y=>ushort.Parse(y.Name)).Order().ToArray());
        if(all.Count!=16||all.Values.Sum(x=>x.Length)!=3755)throw new InvalidDataException("Source full skill directory");
        foreach(var (job,ids) in all)foreach(ushort id in ids)
            if(SkillBranches.Get(job,id,0)==null)throw new InvalidDataException($"Source known skill {job}/{id}");
        string output=Path.GetFullPath(outputFile);Directory.CreateDirectory(Path.GetDirectoryName(output)!);
        var log=new FileLog(Path.Combine(Path.GetDirectoryName(output)!,"skill-matrix-source-log"));
        var config=new AppConfig();CharStore.InitializeMySql(config);
        var initial=new CharStore(config,log,Path.Combine(Path.GetDirectoryName(output)!,"skill-matrix-source"));
        if(initial.Counts()!=(0,0)||!initial.CreateAccount("skill_matrix",FixtureCredentials.LoginSecret))throw new InvalidOperationException("Source seed");
        for(int job=0;job<16;job++)
            _=initial.CreateCharacter("skill_matrix","Matrix"+job,job,job,0)??throw new InvalidOperationException("Source job "+job);
        var account=ReadJson(options.ConnectionString,"SELECT snapshot_json FROM cn100_accounts WHERE account_id='skill_matrix'");
        var core=typeof(GameServer).GetMethod("DispatchCoreAsync",Private)!;
        var register=typeof(GameServer).GetMethod("RegisterOnline",Private)!;
        var render=typeof(GameServer).GetMethod("SkillPacketFor",Private)!;
        var commit=typeof(CharStore).GetMethod("CommitCharacterState",Private,null,[typeof(CharRow),typeof(string),typeof(int)],null)!;
        var cases=new List<object>();int saves=0;
        foreach(int job in Enumerable.Range(0,16)){
            foreach(string variant in new[]{"slot","known-unlearned","other-job","invalid-grow","branch-one"}){
                var fixture=NativeGameOracle.PreviewStore(options.ConnectionString,log,Path.Combine(Path.GetDirectoryName(output)!,"skill-matrix-preview"));
                string sql=Environment.GetEnvironmentVariable("CN100_PREVIEW_CONNECTION")!;
                var row=fixture.Store.ListCharacters("skill_matrix").Single(x=>x.Job==job);
                var state=JsonNode.Parse(row.StateJson)!.AsObject();
                byte grow=variant=="invalid-grow"?(byte)6:variant=="branch-one"?(byte)1:(byte)0;
                state["grow_type"]=grow;state["level"]=20;state["exp"]=CharStore.TotalExpForLevel(20);
                state["skills"]=JsonSerializer.SerializeToNode(SkillBranches.Initial(CharStore.NormalizeCareer(job,0),20,job));
                state["tutorial_finished"]=true;
                row=(CharRow)commit.Invoke(fixture.Store,[row,state.ToJsonString(),20])!;
                var learned=CharStore.GetSkills(row);
                ushort id=all[job].First(i=>i>0&&!learned.ContainsKey(i));
                ushort foreign=all.Values.SelectMany(x=>x).First(i=>i>0&&!all[job].Contains(i)&&!learned.ContainsKey(i));
                ushort op=variant=="slot"?(ushort)28:(ushort)331;
                byte[] body;
                if(op==28){
                    int slot=learned.Values.First(x=>x.Slot<102).Slot;byte next=(byte)Enumerable.Range(0,102).First(i=>!learned.Values.Any(x=>x.Slot==i));
                    body=Slot((byte)slot,next);
                }else body=Command(variant=="other-job"?foreign:id,1,4);
                bool success=variant is "slot" or "known-unlearned" or "branch-one";
                using var stream=new MemoryStream();
                var session=new GameSession{Authed=true,Account=row.AccountId,Selected=row,Roster=fixture.Store.ListCharacters(row.AccountId),Phase="Town",Perks=SoloPerks.Legacy,GamePort=10019,Stream=stream};
                var game=new GameServer(fixture.Config,fixture.Store,log,new AuthPending());register.Invoke(game,[session]);
                var before=Rows(sql);var globals=ReadJson(sql,"SELECT globals_json FROM cn100_world");long revision=Revision(sql);
                var args=new object?[core.GetParameters().Length];args[0]=stream;args[1]=session;args[2]="skill-matrix";args[3]=op;args[4]=body;
                await (Task)core.Invoke(game,args)!;
                stream.Position=0;var frame=await Wire.ReadServerFrameAsync(stream,CancellationToken.None);
                if(stream.Position!=stream.Length||frame[0]!=1||BitConverter.ToUInt16(frame,1)!=op||(frame[16]==1)!=success)
                   throw new InvalidDataException($"Source matrix {job}/{variant} expected {success}, got {frame[16]}");
                if(success)saves++;
                cases.Add(new{Job=job,Grow=grow,Name=variant,Opcode=op,Body=body,Success=success,SelectedBefore=row,SelectedAfter=session.Selected,
                    BeforeRows=before,AfterRows=Rows(sql),BeforeGlobals=globals,AfterGlobals=ReadJson(sql,"SELECT globals_json FROM cn100_world"),BeforeRevision=revision,AfterRevision=Revision(sql),
                    Now=DateTimeOffset.UtcNow.ToUnixTimeSeconds(),Frame=frame,Panel19=(byte[])render.Invoke(game,[session])!});
            }
        }
        // An old selected row is intentionally retained only in this fixture.
        // Source RegisterOnline rejects duplicate live owners, so stage the
        // exact retired registry shape and then dispatch both old callbacks.
        var view=NativeGameOracle.PreviewStore(options.ConnectionString,log,Path.Combine(Path.GetDirectoryName(output)!,"skill-stale-preview"));
        string staleSql=Environment.GetEnvironmentVariable("CN100_PREVIEW_CONNECTION")!;
        var staleRow=view.Store.ListCharacters("skill_matrix").First();
        using var staleStream=new MemoryStream();using var ownerStream=new MemoryStream();
        var stale=new GameSession{Authed=true,Account=staleRow.AccountId,Selected=staleRow,Roster=view.Store.ListCharacters(staleRow.AccountId),Phase="Town",Stream=staleStream};
        var owner=new GameSession{Authed=true,Account=staleRow.AccountId,Selected=staleRow,Roster=view.Store.ListCharacters(staleRow.AccountId),Phase="Town",Stream=ownerStream};
        var staleGame=new GameServer(view.Config,view.Store,log,new AuthPending());register.Invoke(staleGame,[owner]);
        var staleBefore=Rows(staleSql);var staleGlobals=ReadJson(staleSql,"SELECT globals_json FROM cn100_world");long staleRevision=Revision(staleSql);
        var retired=new List<object>();
        foreach(ushort op in new ushort[]{28,331}){
            staleStream.Position=0;staleStream.SetLength(0);byte[] body=op==28?Slot(0,1):Command(5,1,4);
            var args=new object?[core.GetParameters().Length];args[0]=staleStream;args[1]=stale;args[2]="skill-stale";args[3]=op;args[4]=body;
            await (Task)core.Invoke(staleGame,args)!;staleStream.Position=0;var frame=await Wire.ReadServerFrameAsync(staleStream,CancellationToken.None);
            if(staleStream.Position!=staleStream.Length||!frame.AsSpan(16).SequenceEqual(new byte[]{0,20,0})||Revision(staleSql)!=staleRevision||
                JsonSerializer.Serialize(Rows(staleSql))!=JsonSerializer.Serialize(staleBefore)||ReadJson(staleSql,"SELECT globals_json FROM cn100_world").GetRawText()!=staleGlobals.GetRawText())
                throw new InvalidDataException("Source retired edit modified state");
            retired.Add(new{Opcode=op,Body=body,Frame=frame});
        }
        File.WriteAllBytes(output,JsonSerializer.SerializeToUtf8Bytes(new{Schema=1,SourceCommit,RustCommit=rustCommit,Account=account,Directory=all,Cases=cases,Retired=retired,StaleRows=staleBefore,StaleGlobals=staleGlobals,StaleRevision=staleRevision}));
        Console.WriteLine($"CSHARP_SKILL_EDIT_MATRIX_PASS jobs=16 directory=3755 cases={cases.Count} saves={saves} retired={retired.Count}");
    }
}
