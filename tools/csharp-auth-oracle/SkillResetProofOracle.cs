using System.Reflection;
using System.Text.Json;
using System.Text.Json.Nodes;
using System.Text.RegularExpressions;
using FreshRoot;
using MySqlConnector;

internal static class NativeSkillResetProofOracle
{
    private sealed class ResetSendStream(int failure):MemoryStream
    {
        internal Action<byte[]>? BeforeWrite;
        internal int Attempts;
        private void Record(ReadOnlySpan<byte> bytes){
            Attempts++;BeforeWrite!(bytes.ToArray());
            if(Attempts==failure)throw new IOException("fixture reset send failure");
            base.Write(bytes);
        }
        public override ValueTask WriteAsync(ReadOnlyMemory<byte> buffer,CancellationToken token=default){
            try{Record(buffer.Span);return ValueTask.CompletedTask;}catch(IOException ex){return ValueTask.FromException(ex);}
        }
        public override Task WriteAsync(byte[] buffer,int offset,int count,CancellationToken token){
            try{Record(buffer.AsSpan(offset,count));return Task.CompletedTask;}catch(IOException ex){return Task.FromException(ex);}
        }
    }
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
    internal static async Task Run(string outputFile)
    {
        var options=new MySqlConnectionStringBuilder(Environment.GetEnvironmentVariable("CN100_MYSQL_CONNECTION"));
        if(options.Server!="127.0.0.1"||options.Port!=33360||options.UserID!="cn100_audit"||
           !Regex.IsMatch(options.Database,"^dnf100_game_source_[0-9]+$")||string.IsNullOrEmpty(options.Password))
            throw new InvalidOperationException("Isolated reset fixture required");
        if(Environment.GetEnvironmentVariable("SOURCE_COMMIT")!=SourceCommit)throw new InvalidOperationException("Source commit mismatch");
        string rustCommit=Environment.GetEnvironmentVariable("RUST_COMMIT")??"";
        if(!Regex.IsMatch(rustCommit,"^[0-9a-f]{40}$"))throw new InvalidOperationException("Rust commit mismatch");
        string output=Path.GetFullPath(outputFile);Directory.CreateDirectory(Path.GetDirectoryName(output)!);
        var log=new FileLog(Path.Combine(Path.GetDirectoryName(output)!,"skill-reset-proof-source-log"));
        var config=new AppConfig();CharStore.InitializeMySql(config);
        var initial=new CharStore(config,log,Path.Combine(Path.GetDirectoryName(output)!,"skill-reset-proof-source"));
        if(initial.Counts()!=(0,0)||!initial.CreateAccount("training_account",FixtureCredentials.LoginSecret))throw new InvalidOperationException("Reset seed");
        for(int job=0;job<16;job++)
            _=initial.CreateCharacter("training_account","Train"+job,job,job,0)??throw new InvalidOperationException("Training career "+job);
        var account=ReadJson(options.ConnectionString,"SELECT snapshot_json FROM cn100_accounts WHERE account_id='training_account'");
        var cases=new List<object>();
        using var skillsInput=typeof(SkillBranches).Assembly.GetManifestResourceStream(typeof(SkillBranches).Assembly.GetManifestResourceNames().Single(n=>n.EndsWith("all-job-skills.json")))!;
        var directory=JsonDocument.Parse(skillsInput).RootElement.Clone();
        if(directory.EnumerateObject().Count()!=16||directory.EnumerateObject().Sum(x=>x.Value.EnumerateObject().Count())!=3755)throw new InvalidDataException("Source skill directory");
        using var profileInput=typeof(AwakeningProfiles).Assembly.GetManifestResourceStream(typeof(AwakeningProfiles).Assembly.GetManifestResourceNames().Single(n=>n.EndsWith("awakening-profiles.json")))!;
        var profiles=JsonSerializer.Deserialize<AwakeningProfiles.Profile[]>(profileInput)!;
        if(profiles.Length!=195)throw new InvalidDataException("Source awakening profiles");
        var core=typeof(GameServer).GetMethod("DispatchCoreAsync",Private)!;
        var register=typeof(GameServer).GetMethod("RegisterOnline",Private)!;
        var commit=typeof(CharStore).GetMethod("CommitCharacterState",Private,null,[typeof(CharRow),typeof(string),typeof(int)],null)!;
        var defs=new List<(string Name,int Job,int Level,byte Grow,byte[] Body,int Variant,string Phase,bool Fault)> {
            ("paid-rank-reset",0,10,0,[0,0],1,"Town",false),
            ("nothing-to-reset",0,10,0,[1,1],0,"Town",false),
            ("tp-reset",0,50,0,[0,1],5,"Town",false),
            ("unknown-residual",0,10,0,[1,0],3,"Town",false),
            ("expert-preserve",0,20,0,[0,0],4,"Town",false),
            ("title-counter",0,10,0,[0,0],6,"Town",false),
            ("title-already-completed",0,10,0,[0,0],7,"Town",false),
            ("title-cap",0,10,0,[0,0],8,"Town",false),
            ("title-malformed-map",0,10,0,[0,0],9,"Town",false),
            ("legacy-missing-skills",0,15,0,[0,0],10,"Town",false),
            ("repair-missing-floors",0,15,0,[0,0],11,"Town",false),
            ("discount-reset-residual",0,90,33,[0,0],12,"Town",false),
            ("shared-free-cancellation",11,15,5,[0,0],16,"Town",false),
            ("negative-sp",0,10,0,[0,0],17,"Town",false),
            ("negative-title",0,10,0,[0,0],18,"Town",false),
            ("under-title-level",0,2,0,[0,0],1,"Town",false),
            ("invalid-first",0,10,0,[2,0],1,"Town",false),
            ("invalid-second",0,10,0,[0,2],1,"Town",false),
            ("invalid-length",0,10,0,[0,0,0],1,"Town",false),
            ("wrong-phase",0,10,0,[0,0],1,"Dungeon",false),
            ("no-selection",0,10,0,[0,0],14,"Town",false),
            ("save-failure",0,10,0,[0,0],1,"Town",true),
            ("positive-paid",0,10,0,[0,0],19,"Town",false),
            ("positive-stale-changed",0,10,0,[0,0],20,"Town",false),
            ("positive-stale-same",0,10,0,[0,0],21,"Town",false),
            ("zero-stale-same",0,10,0,[0,0],22,"Town",false),
            ("positive-no-paid",0,10,0,[1,1],23,"Town",false),
            ("positive-fault",0,10,0,[0,0],24,"Town",true),
            ("positive-bad-length",0,10,0,[0,0,0],25,"Town",false),
            ("positive-wrong-phase",0,10,0,[0,0],26,"Dungeon",false),
        };
        for(int job=0;job<16;job++)defs.Add(("career-"+job,job,15,0,[0,0],15,"Town",false));
        foreach(var p in profiles)defs.Add(($"profile-{p.Job}-{p.Branch}-{p.Stage}",p.Job,Math.Max(15,p.MinLevel),(byte)((p.Stage<<4)|p.Branch),[0,1],15,"Town",false));
        foreach(var spec in defs)
        foreach(int failAt in Enumerable.Range(0,spec.Name.StartsWith("profile-")?1:spec.Variant==14?2:3)) {
            var fixture=NativeGameOracle.PreviewStore(options.ConnectionString,log,Path.Combine(Path.GetDirectoryName(output)!,"skill-reset-proof-preview"));
            string sql=Environment.GetEnvironmentVariable("CN100_PREVIEW_CONNECTION")!;
            var row=fixture.Store.ListCharacters("training_account").Single(r=>r.Job==spec.Job);
            var state=JsonNode.Parse(row.StateJson)!.AsObject();
            state["level"]=spec.Level;state["exp"]=CharStore.TotalExpForLevel(spec.Level);state["grow_type"]=spec.Grow;
            state["skills"]=JsonSerializer.SerializeToNode(SkillBranches.Initial(CharStore.NormalizeCareer(spec.Job,spec.Grow),spec.Level,spec.Job));state["sp_spent"]=0;
            state["completed_quests"]=new JsonArray();
            var ranks=state["skills"]!.Deserialize<List<int[]>>()!;
            void SetRank(int id,int rank,int slot=200){
                var found=ranks.FirstOrDefault(s=>s[0]==id);
                if(found!=null)found[1]=rank;else ranks.Add([id,rank,slot]);
            }
            if(spec.Variant is 1 or 3 or 4 or 6 or 7 or 8 or 9 or 18 or 19 or 20 or 21 or 22 or 24 or 25 or 26) {
                SetRank(179,9);state["sp_spent"]=20;
            }
            switch(spec.Variant){
                case 3:SetRank(65535,1,200);state["sp_spent"]=120;break;
                case 4:SetRank(191,5,200);break;
                case 5:SetRank(142,1,254);break;
                case 6:state["title_actions"]=JsonNode.Parse("{\"6577\":2,\"6543\":7}");break;
                case 7:state["completed_quests"]=new JsonArray(6577);break;
                case 8:state["title_actions"]=JsonNode.Parse("{\"6577\":5}");break;
                case 9:state["title_actions"]="legacy-malformed";break;
                case 11:ranks=[[5,1,0]];break;
                case 12:SetRank(245,2,201);SetRank(65535,1,200);state["sp_spent"]=120;state["completed_quests"]=new JsonArray(6413);break;
                case 16:SetRank(1,1,200);SetRank(65535,1,201);state["sp_spent"]=80;break;
                case 17:state["sp_spent"]=-5;break;
                case 18:state["title_actions"]=JsonNode.Parse("{\"6577\":-2}");break;
                case 15:
                    var skills=ranks.ToDictionary(r=>r[0],r=>(Level:r[1],Slot:r[2]));
                    int candidate=Enumerable.Range(1,511).Where(id=>id is not (174 or >=191 and <=194))
                        .Where(id=>SkillBranches.Get(row.Job,id,CharStore.NormalizeCareer(spec.Job,spec.Grow)) is {} def && !def.UsesTp && def.Prereq.Length==0 &&
                            SkillCatalog.Cap(def,spec.Level)>skills.GetValueOrDefault(id).Level)
                        .First();
                    var def=SkillBranches.Get(row.Job,candidate,CharStore.NormalizeCareer(spec.Job,spec.Grow))!;
                    SetRank(candidate,skills.GetValueOrDefault(candidate).Level+1,200);
                    state["sp_spent"]=SkillCatalog.Cost(def,skills.GetValueOrDefault(candidate).Level+1);
                    break;
            }
            if(spec.Variant==10)state.Remove("skills");else state["skills"]=JsonSerializer.SerializeToNode(ranks);
            state["skill_commands"]=JsonSerializer.SerializeToNode(new Dictionary<int,byte[]>{{179,[1,4]}});
            row=(CharRow)commit.Invoke(fixture.Store,[row,state.ToJsonString(),spec.Level])!;
            CharRow SetCube(int id,long amount){
                var r=fixture.Store.FindCharacter(id)!;var root=JsonNode.Parse(r.StateJson)!.AsObject();
                var bag=CharStore.GetInventory(r).Where(x=>x.ItemId!=3037).Select(x=>new long[]{x.Slot,x.ItemId,x.Count}).ToList();
                if(amount>0)bag.Add([367,3037,amount]);
                root["inventory"]=JsonSerializer.SerializeToNode(bag.OrderBy(x=>x[0]));
                return (CharRow)(commit.Invoke(fixture.Store,[r,root.ToJsonString(),r.Level])??throw new InvalidDataException("Cube seed "+spec.Name));
            }
            var sibling=fixture.Store.ListCharacters("training_account").First(r=>r.Id!=row.Id);
            if(spec.Variant>=19) row=SetCube(row.Id,spec.Variant==22?0:60);
            var cachedRows=Rows(sql);var cachedGlobals=ReadJson(sql,"SELECT globals_json FROM cn100_world");long cachedRevision=Revision(sql);
            byte[] body=spec.Body;
            using var stream=new ResetSendStream(failAt);
            var s=new GameSession{Authed=true,Account=row.AccountId,Selected=spec.Variant==14?null:row,Roster=fixture.Store.ListCharacters(row.AccountId),Phase=spec.Phase,Perks=SoloPerks.Legacy,GamePort=10019,Stream=stream};
            var game=new GameServer(fixture.Config,fixture.Store,log,new AuthPending());
            if(s.Selected!=null)register.Invoke(game,[s]);
            if(spec.Variant is 20 or 21 or 22){
                long amount=spec.Variant==22?0:60;
                _=SetCube(sibling.Id,amount+30);
                if(spec.Variant is 21 or 22)_=SetCube(sibling.Id,amount);
            }
            var before=Rows(sql);var globals=ReadJson(sql,"SELECT globals_json FROM cn100_world");long rev=Revision(sql);
            if(spec.Fault)Sql(sql,"CREATE TRIGGER skill_training_fault BEFORE UPDATE ON cn100_characters FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='training save failed'");
            var attempts=new List<object>();var frames=new List<byte[]>();byte[]? attempted=null;
            stream.BeforeWrite=packet=>{
                attempts.Add(new{Frame=packet,Rows=Rows(sql),Globals=ReadJson(sql,"SELECT globals_json FROM cn100_world"),Revision=Revision(sql),Selected=s.Selected});
                if(stream.Attempts==failAt)attempted=packet;else frames.Add(packet);
            };
            bool sendFailed=false;
            try{
                var args=new object?[core.GetParameters().Length];args[0]=stream;args[1]=s;args[2]="skill-reset-proof-fixture";args[3]=(ushort)483;args[4]=body;
                await (Task)core.Invoke(game,args)!;
            }catch(IOException) when(failAt>0){sendFailed=true;}finally{if(spec.Fault)Sql(sql,"DROP TRIGGER skill_training_fault");}
            if(failAt>0){
                if(!sendFailed||!s.TransportFailed||stream.Attempts!=failAt||attempted==null||frames.Count!=failAt-1)
                    throw new InvalidDataException("Source failed prefix "+spec.Name);
            }else{
                stream.Position=0;var actual=new List<byte[]>();
                while(stream.Position<stream.Length)actual.Add(await Wire.ReadServerFrameAsync(stream,CancellationToken.None));
                if(actual.Count!=frames.Count||actual.Where((f,i)=>!f.AsSpan().SequenceEqual(frames[i])).Any())throw new InvalidDataException("Source recorded prefix mismatch");
                int ackIndex=frames.Count-1;
                if(frames.Count!=(spec.Variant==14?1:2)||frames[ackIndex][0]!=1||BitConverter.ToUInt16(frames[ackIndex],1)!=483||
                    (frames.Count==2&&(frames[0][0]!=0||BitConverter.ToUInt16(frames[0],1)!=19)))
                    throw new InvalidDataException("Source C483 packet order: "+spec.Name);
                if(spec.Variant==15&&frames[ackIndex][16]!=1)throw new InvalidDataException("Career reset failed: "+spec.Name);
                if(spec.Variant is 20 or 21 or 22 && frames[ackIndex][16]!=0)throw new InvalidDataException("Source stale reset unexpectedly succeeded");
            }
            var after=Rows(sql);var afterGlobals=ReadJson(sql,"SELECT globals_json FROM cn100_world");long afterRev=Revision(sql);
            if(spec.Variant>=19&&(!JsonNode.DeepEquals(JsonNode.Parse(globals.GetProperty("AccountFixedMaterials").GetRawText()),JsonNode.Parse(afterGlobals.GetProperty("AccountFixedMaterials").GetRawText()))))
                throw new InvalidDataException("Reset changed source fixed authority "+spec.Name);
            cases.Add(new{spec.Name,spec.Job,spec.Level,spec.Grow,Body=body,spec.Phase,spec.Fault,FailAt=failAt,Attempted=attempted,Attempts=attempts,TransportFailed=s.TransportFailed,
                SelectedBefore=spec.Variant==14?null:row,SelectedAfter=s.Selected,SelectedToken=row.FixedMaterialRevision,
                SelectedSnapshotRows=cachedRows,SelectedSnapshotGlobals=cachedGlobals,SelectedSnapshotRevision=cachedRevision,
                BeforeRows=before,AfterRows=after,BeforeRevision=rev,AfterRevision=afterRev,BeforeGlobals=globals,AfterGlobals=afterGlobals,
                Now=DateTimeOffset.UtcNow.ToUnixTimeSeconds(),Frames=frames});
        }
        File.WriteAllBytes(output,JsonSerializer.SerializeToUtf8Bytes(new{Schema=1,SourceCommit,RustCommit=rustCommit,Account=account,Directory=directory,Profiles=profiles,Cases=cases}));
        Console.WriteLine($"CSHARP_SKILL_RESET_PROOF_PASS cases={cases.Count} careers=16 profiles=195 directory=3755 handler=C483 actual=dispatch-core mysql=true");
    }
}
