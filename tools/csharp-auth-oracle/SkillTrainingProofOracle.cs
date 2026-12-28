using System.Reflection;
using System.Text.Json;
using System.Text.Json.Nodes;
using System.Text.RegularExpressions;
using FreshRoot;
using MySqlConnector;

internal static class NativeSkillTrainingProofOracle
{
    private sealed class TrainingSendStream(int failure):MemoryStream
    {
        internal Action<byte[]>? BeforeWrite;
        internal int Attempts;
        private void Record(ReadOnlySpan<byte> bytes){
            Attempts++;BeforeWrite!(bytes.ToArray());
            if(Attempts==failure)throw new IOException("fixture training send failure");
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
        var log=new FileLog(Path.Combine(Path.GetDirectoryName(output)!,"skill-training-proof-source-log"));
        var config=new AppConfig();CharStore.InitializeMySql(config);
        var initial=new CharStore(config,log,Path.Combine(Path.GetDirectoryName(output)!,"skill-training-proof-source"));
        if(initial.Counts()!=(0,0)||!initial.CreateAccount("training_account",FixtureCredentials.LoginSecret))throw new InvalidOperationException("Training seed");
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
            ("positive-learn",0,2,0,Body(0,0,(179,0,1)),14,"Town",false),
            ("positive-refund",0,2,0,Body(1,1,(179,1,2)),15,"Town",false),
            ("positive-stale-changed",0,2,0,Body(0,0,(179,0,1)),16,"Town",false),
            ("positive-stale-same",0,2,0,Body(0,0,(179,0,1)),17,"Town",false),
            ("zero-stale-same",0,2,0,Body(0,0,(179,0,1)),18,"Town",false),
            ("positive-fault",0,2,0,Body(0,0,(179,0,1)),19,"Town",true),
            ("positive-wrong-phase",0,2,0,Body(0,0,(179,0,1)),20,"Dungeon",false),
            ("positive-invalid",0,2,0,Body(0,2,(179,0,1)),21,"Town",false),
        };
        for(int job=0;job<16;job++)defs.Add(("career-"+job,job,15,0,[],9,"Town",false));
        foreach(var p in profiles){
            defs.Add(($"profile-learn-{p.Job}-{p.Branch}-{p.Stage}",p.Job,p.MinLevel,(byte)((p.Stage<<4)|p.Branch),[],10,"Town",false));
            defs.Add(($"profile-refund-{p.Job}-{p.Branch}-{p.Stage}",p.Job,p.MinLevel,(byte)((p.Stage<<4)|p.Branch),[],11,"Town",false));
        }
        for(int job=0;job<16;job++){
            var p=profiles.First(v=>v.Job==job&&v.Stage==3);byte grow=(byte)((p.Stage<<4)|p.Branch);
            defs.Add(($"tp-career-learn-{job}",job,100,grow,[],12,"Town",false));
            defs.Add(($"tp-career-refund-{job}",job,100,grow,[],13,"Town",false));
        }
        foreach(var spec in defs)
        foreach(int failAt in Enumerable.Range(0,spec.Variant is >=10 and <=13?1:spec.Variant==2?2:3)){
            var fixture=NativeGameOracle.PreviewStore(options.ConnectionString,log,Path.Combine(Path.GetDirectoryName(output)!,"skill-training-proof-preview"));
            string sql=Environment.GetEnvironmentVariable("CN100_PREVIEW_CONNECTION")!;
            var row=fixture.Store.ListCharacters("training_account").Single(r=>r.Job==spec.Job);
            var state=JsonNode.Parse(row.StateJson)!.AsObject();
            state["level"]=spec.Level;state["exp"]=CharStore.TotalExpForLevel(spec.Level);state["grow_type"]=spec.Grow;
            state["skills"]=JsonSerializer.SerializeToNode(SkillBranches.Initial(CharStore.NormalizeCareer(spec.Job,spec.Grow),spec.Level,spec.Job));state["sp_spent"]=0;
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
            CharRow Save(CharRow r,JsonObject root)=>(CharRow)(commit.Invoke(fixture.Store,[r,root.ToJsonString(),r.Level])??throw new InvalidDataException("Fixture save failed "+spec.Name));
            CharRow SetCube(int id,long amount){
                var r=fixture.Store.FindCharacter(id)!;var root=JsonNode.Parse(r.StateJson)!.AsObject();
                var bag=CharStore.GetInventory(r).Where(x=>x.ItemId!=3037).Select(x=>new long[]{x.Slot,x.ItemId,x.Count}).ToList();
                if(amount>0)bag.Add([367,3037,amount]);
                root["inventory"]=JsonSerializer.SerializeToNode(bag.OrderBy(x=>x[0]));return Save(r,root);
            }
            var sibling=fixture.Store.ListCharacters(row.AccountId).First(r=>r.Id!=row.Id);
            if(spec.Variant>=14)row=SetCube(row.Id,spec.Variant==18?0:60);
            if(spec.Variant==6)SetContract(fixture.Store,row.AccountId,DateTimeOffset.UtcNow.ToUnixTimeSeconds()+7200);
            if(spec.Variant==15){
                // The refund fixture starts at the exact physical state of
                // two successful original C29 learns, not an unsorted seed.
                using var prepStream=new MemoryStream();
                var prep=new GameSession{Authed=true,Account=row.AccountId,Selected=row,Roster=fixture.Store.ListCharacters(row.AccountId),Phase="Town",Perks=SoloPerks.Legacy,GamePort=10019,Stream=prepStream};
                var prepGame=new GameServer(fixture.Config,fixture.Store,log,new AuthPending());register.Invoke(prepGame,[prep]);
                for(int n=0;n<2;n++){
                    prepStream.Position=0;prepStream.SetLength(0);
                    var args=new object?[core.GetParameters().Length];args[0]=prepStream;args[1]=prep;args[2]="skill-training-proof-paid-prefix";args[3]=(ushort)29;args[4]=Body(0,0,(179,0,1));
                    await (Task)core.Invoke(prepGame,args)!;
                    prepStream.Position=0;var first=await Wire.ReadServerFrameAsync(prepStream,CancellationToken.None);var panel=await Wire.ReadServerFrameAsync(prepStream,CancellationToken.None);
                    if(first[0]!=1||BitConverter.ToUInt16(first,1)!=29||first[16]!=1||panel[0]!=0||BitConverter.ToUInt16(panel,1)!=19||prepStream.Position!=prepStream.Length)
                        throw new InvalidDataException("Original paid prefix failed "+n);
                }
                row=prep.Selected!;
                if(CharStore.GetSkills(row)[179].Level!=9||CharStore.GetSpSpent(row)!=20)throw new InvalidDataException("Original paid prefix incorrect");
            }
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
            if(spec.Variant is >=10 and <=13){
                byte grow=CharStore.GetGrowType(row);int awakening=FixedSkillLevels.Awakening(row.Job,grow);
                bool tp=spec.Variant>=12, refund=spec.Variant is 11 or 13;
                bool discount=!tp&&(grow>>4)>=2;
                var learned=CharStore.GetSkills(row);var used=learned.Values.Select(v=>v.Slot).ToHashSet();
                var ids=directory.GetProperty(row.Job.ToString()).EnumerateObject().Select(x=>int.Parse(x.Name)).Order().ToArray();
                bool LegalBase(int id)=>id>0&&id!=174&&id!=awakening&&!ExpertJobs.IsSkill(id);
                bool Eligible(int id){
                    var d=SkillBranches.Get(row.Job,id,grow);
                    if(!LegalBase(id)||d==null||d.UsesTp!=tp||SkillCatalog.Cap(d,row.Level)<=learned.GetValueOrDefault(id).Level)return false;
                    int price=AwakeningSp.Cost(discount,row.Job,id,d,learned.GetValueOrDefault(id).Level+1);
                    if(price<=0)return false;
                    if(!tp)return d.Prereq.Length==0&&price<=CharStore.AvailableSp(row);
                    if(price>CharStore.AvailableTp(row))return false;
                    for(int i=0;i+1<d.Prereq.Length;i+=2){
                        int pre=d.Prereq[i],rank=d.Prereq[i+1];
                        var req=SkillBranches.Get(row.Job,pre,grow);
                        if(FixedSkillLevels.Rank(pre,learned.GetValueOrDefault(pre).Level,awakening,row.Level,false)>=rank)continue;
                        if(!LegalBase(pre)||req==null||req.UsesTp||SkillCatalog.Cap(req,row.Level)<rank)return false;
                    }
                    return true;
                }
                int id=ids.First(Eligible);
                var def=SkillBranches.Get(row.Job,id,grow)!;
                void Put(int skill,int rank){
                    if(learned.TryGetValue(skill,out var prior))learned[skill]=(Math.Max(prior.Level,rank),prior.Slot);
                    else{var d=SkillBranches.Get(row.Job,skill,grow)!;int slot=SkillCatalog.AllocateSlot(used,d.Active);used.Add(slot);learned[skill]=(rank,slot);}
                }
                if(tp)for(int i=0;i+1<def.Prereq.Length;i+=2)
                    if(FixedSkillLevels.Rank(def.Prereq[i],learned.GetValueOrDefault(def.Prereq[i]).Level,awakening,row.Level,false)<def.Prereq[i+1])Put(def.Prereq[i],def.Prereq[i+1]);
                int target=learned.GetValueOrDefault(id).Level+1;
                int cost=AwakeningSp.Cost(discount,row.Job,id,def,target);
                if(refund)Put(id,target);
                var updated=JsonNode.Parse(row.StateJson)!.AsObject();
                updated["skills"]=JsonSerializer.SerializeToNode(learned.OrderBy(x=>x.Key).Select(x=>new[]{x.Key,x.Value.Level,x.Value.Slot}));
                updated["sp_spent"]=!tp&&refund?cost:0;
                if(discount)updated["completed_quests"]=new JsonArray(6413);
                row=Save(row,updated);
                body=Body(tp?(byte)1:(byte)0,refund?(byte)1:(byte)0,((ushort)id,refund?(byte)1:(byte)0,1));
            }
            var cachedRows=Rows(sql);var cachedGlobals=ReadJson(sql,"SELECT globals_json FROM cn100_world");long cachedRevision=Revision(sql);
            using var stream=new TrainingSendStream(failAt);
            var s=new GameSession{Authed=true,Account=row.AccountId,Selected=spec.Variant==2?null:row,Roster=fixture.Store.ListCharacters(row.AccountId),Phase=spec.Phase,Perks=SoloPerks.Legacy,GamePort=10019,Stream=stream};
            var game=new GameServer(fixture.Config,fixture.Store,log,new AuthPending());
            if(s.Selected!=null)register.Invoke(game,[s]);
            if(spec.Variant is 16 or 17 or 18){
                long amount=spec.Variant==18?0:60;
                _=SetCube(sibling.Id,amount+30);
                if(spec.Variant is 17 or 18)_=SetCube(sibling.Id,amount);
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
                var args=new object?[core.GetParameters().Length];args[0]=stream;args[1]=s;args[2]="skill-training-proof-fixture";args[3]=(ushort)29;args[4]=body;
                await (Task)core.Invoke(game,args)!;
            }catch(IOException) when(failAt>0){sendFailed=true;}finally{if(spec.Fault)Sql(sql,"DROP TRIGGER skill_training_fault");}
            if(failAt>0){
                if(!sendFailed||!s.TransportFailed||stream.Attempts!=failAt||attempted==null||frames.Count!=failAt-1)
                    throw new InvalidDataException("Source failed training prefix "+spec.Name);
            }else{
                stream.Position=0;var actual=new List<byte[]>();
                while(stream.Position<stream.Length)actual.Add(await Wire.ReadServerFrameAsync(stream,CancellationToken.None));
                if(actual.Count!=frames.Count||actual.Where((f,i)=>!f.AsSpan().SequenceEqual(frames[i])).Any())throw new InvalidDataException("Source recorded prefix mismatch");
                if(frames.Count!=(spec.Variant==2?1:2)||frames[0][0]!=1||BitConverter.ToUInt16(frames[0],1)!=29||
                    (frames.Count==2&&(frames[1][0]!=0||BitConverter.ToUInt16(frames[1],1)!=19)))
                    throw new InvalidDataException("Source C29 packet order: "+spec.Name);
                if(spec.Variant is >=9 and <=15 && frames[0][16]!=1)throw new InvalidDataException("Source matrix training failed: "+spec.Name);
                if(spec.Variant is 16 or 17 or 18 && frames[0][16]!=0)throw new InvalidDataException("Source stale training unexpectedly succeeded");
            }
            var after=Rows(sql);var afterGlobals=ReadJson(sql,"SELECT globals_json FROM cn100_world");long afterRev=Revision(sql);
            if(spec.Variant>=14&&(!JsonNode.DeepEquals(JsonNode.Parse(globals.GetProperty("AccountFixedMaterials").GetRawText()),JsonNode.Parse(afterGlobals.GetProperty("AccountFixedMaterials").GetRawText()))))
                throw new InvalidDataException("Training changed source fixed authority "+spec.Name);
            cases.Add(new{spec.Name,spec.Job,spec.Level,spec.Grow,Body=body,spec.Phase,spec.Fault,FailAt=failAt,Attempted=attempted,Attempts=attempts,TransportFailed=s.TransportFailed,
                SelectedBefore=spec.Variant==2?null:row,SelectedAfter=s.Selected,SelectedToken=row.FixedMaterialRevision,
                SelectedSnapshotRows=cachedRows,SelectedSnapshotGlobals=cachedGlobals,SelectedSnapshotRevision=cachedRevision,
                BeforeRows=before,AfterRows=after,BeforeRevision=rev,AfterRevision=afterRev,BeforeGlobals=globals,AfterGlobals=afterGlobals,
                Now=DateTimeOffset.UtcNow.ToUnixTimeSeconds(),Frames=frames});
        }
        File.WriteAllBytes(output,JsonSerializer.SerializeToUtf8Bytes(new{Schema=1,SourceCommit,RustCommit=rustCommit,Account=account,Directory=directory,Profiles=profiles,Cases=cases}));
        Console.WriteLine($"CSHARP_SKILL_TRAINING_PROOF_PASS cases={cases.Count} careers=16 profiles=195 directory=3755 handler=C29 actual=dispatch-core mysql=true");
    }
}
