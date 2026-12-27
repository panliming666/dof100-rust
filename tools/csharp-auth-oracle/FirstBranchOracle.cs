using System.Reflection;
using System.Text.Json;
using System.Text.Json.Nodes;
using System.Text.RegularExpressions;
using FreshRoot;
using MySqlConnector;

internal static class NativeFirstBranchOracle
{
    private sealed class FaultStream(int failure):MemoryStream
    {
        internal Action<byte[]>? BeforeWrite;
        internal int Attempts;
        private void Record(ReadOnlySpan<byte> bytes){
            Attempts++;BeforeWrite!(bytes.ToArray());
            if(Attempts==failure)throw new IOException("fixture switch send failure");
            base.Write(bytes);
        }
        public override ValueTask WriteAsync(ReadOnlyMemory<byte> buffer,CancellationToken token=default){
            try{Record(buffer.Span);return ValueTask.CompletedTask;}catch(IOException ex){return ValueTask.FromException(ex);}
        }
        public override Task WriteAsync(byte[] buffer,int offset,int count,CancellationToken token){
            try{Record(buffer.AsSpan(offset,count));return Task.CompletedTask;}catch(IOException ex){return Task.FromException(ex);}
        }
    }
    private const BindingFlags Private=BindingFlags.Instance|BindingFlags.NonPublic;
    private const string SourceCommit="68d38fbd5e2a26e6cbef6a500325a27299ddac1f";
    private static JsonElement Json(string connection,string query)
    {
        using var db=new MySqlConnection(connection);db.Open();using var cmd=new MySqlCommand(query,db);
        return JsonSerializer.Deserialize<JsonElement>((string)cmd.ExecuteScalar()!);
    }
    private static long Revision(string connection)
    {
        using var db=new MySqlConnection(connection);db.Open();using var cmd=new MySqlCommand("SELECT revision FROM cn100_world WHERE singleton=1",db);
        return Convert.ToInt64(cmd.ExecuteScalar());
    }
    private static void Sql(string connection,string query)
    {
        using var db=new MySqlConnection(connection);db.Open();using var cmd=new MySqlCommand(query,db);cmd.ExecuteNonQuery();
    }
    private static object[] Docs(string connection)
    {
        using var db=new MySqlConnection(connection);db.Open();using var cmd=new MySqlCommand("SELECT document_key,revision,payload FROM cn100_documents ORDER BY document_key",db);
        using var rd=cmd.ExecuteReader();var docs=new List<object>();
        while(rd.Read()){var raw=rd.GetString(2);docs.Add(new{Key=rd.GetString(0),Revision=rd.GetInt64(1),Raw=raw,Payload=JsonSerializer.Deserialize<JsonElement>(raw)});}
        return docs.ToArray();
    }
    private static JsonElement Physical(string conn,int id)=>Json(conn,$"SELECT snapshot_json FROM cn100_characters WHERE character_id={id}");
    private static JsonElement World(string conn)=>Json(conn,"SELECT globals_json FROM cn100_world WHERE singleton=1");
    private static async Task<byte[][]> Frames(MemoryStream wire)
    {
        wire.Position=0;var frames=new List<byte[]>();
        while(wire.Position<wire.Length)frames.Add(await Wire.ReadServerFrameAsync(wire,CancellationToken.None));
        wire.SetLength(0);wire.Position=0;return frames.ToArray();
    }
    private static byte[] Body(ushort skill,byte target,byte list,ushort slot)=>[..BitConverter.GetBytes(skill),target,list,..BitConverter.GetBytes(slot)];
    private static ushort Op(byte[] f)=>BitConverter.ToUInt16(f,1);
    internal static async Task Run(string outputFile)
    {
        var options=new MySqlConnectionStringBuilder(Environment.GetEnvironmentVariable("CN100_MYSQL_CONNECTION"));
        if(options.Server!="127.0.0.1"||options.Port!=33360||options.UserID!="cn100_audit"||!Regex.IsMatch(options.Database,"^dnf100_game_source_[0-9]+$")||string.IsNullOrEmpty(options.Password))throw new InvalidOperationException("Dedicated source fixture required");
        if(Environment.GetEnvironmentVariable("SOURCE_COMMIT")!=SourceCommit)throw new InvalidOperationException("Wrong CSharp revision");
        var rustCommit=Environment.GetEnvironmentVariable("RUST_COMMIT")??"";if(!Regex.IsMatch(rustCommit,"^[0-9a-f]{40}$"))throw new InvalidOperationException("Wrong Rust revision");
        var output=Path.GetFullPath(outputFile);Directory.CreateDirectory(Path.GetDirectoryName(output)!);
        var directory=Path.Combine(Path.GetDirectoryName(output)!,"first-branch");
        var log=new FileLog(Path.Combine(Path.GetDirectoryName(output)!,"first-branch-source-log"));
        var config=new AppConfig();CharStore.InitializeMySql(config);
        var initial=new CharStore(config,log,Path.Combine(Path.GetDirectoryName(output)!,"first-branch-source"));
        if(initial.Counts()!=(0,0)||!initial.CreateAccount("branch_account","branch-test-only"))throw new InvalidOperationException("Source account fixture");
        var prototype=initial.CreateCharacter("branch_account","BranchTest",0,0,0)!;
        var account=Json(options.ConnectionString,"SELECT snapshot_json FROM cn100_accounts WHERE account_id='branch_account'");
        var dispatch=typeof(GameServer).GetMethod("DispatchAsync",Private)!;
        var daily=typeof(GameServer).GetMethod("RefreshDailyFatigueAsync",Private)!;
        var reconcile=typeof(GameServer).GetMethod("ReconcileTicketProjectionAsync",Private)!;
        var appearance=typeof(GameServer).GetMethod("CompleteInitialTownAppearanceAsync",Private)!;
        var unregister=typeof(GameServer).GetMethod("UnregisterOnline",Private)!;
        var commit=typeof(CharStore).GetMethod("CommitCharacterState",Private,null,[typeof(CharRow),typeof(string),typeof(int)],null)!;
        async Task Call(GameServer game,GameSession session,MemoryStream wire,ushort op,byte[] body)
        {
            await (Task)daily.Invoke(game,[wire,session])!;
            await (Task)reconcile.Invoke(game,[wire,session,op])!;
            await (Task)dispatch.Invoke(game,[wire,session,"first-branch",op,body])!;
            await (Task)appearance.Invoke(game,[wire,session,op,body])!;
        }
        GameSession Session(CharStore store,CharRow row,MemoryStream wire)=>new(){Authed=true,Account=row.AccountId,Roster=store.ListCharacters(row.AccountId),Phase="Roster",Stream=wire,GamePort=10019,Perks=SoloPerks.Legacy,IsLoopback=true};
        byte[] SelectBody(GameSession session,int id)=>BitConverter.GetBytes(checked((ushort)session.Roster.FindIndex(r=>r.Id==id)));


        byte[] SelectBranch(byte branch)=>[..Enumerable.Range(1,13).Select(x=>(byte)(x*7)),branch];
        byte[] LearnBase()=>[0,1,12,0,0,2,0];
        var matrix=new List<object>();
        // All positive source branches: use the real persisted CharStore
        // first-branch operation on actual job fixtures. This tests the
        // complete grant/paid-rank overlap rule independently of TCP.
        for(int job=0;job<16;job++)
        for(byte branch=1;branch<=15;branch++)
        {
            if(!SkillBranches.HasBranch(job,branch))continue;
            var f=NativeGameOracle.PreviewStore(options.ConnectionString,log,directory);
            string sql=Environment.GetEnvironmentVariable("CN100_PREVIEW_CONNECTION")!;
            var role=job==0?f.Store.FindCharacter(prototype.Id)!:f.Store.CreateCharacter(prototype.AccountId,$"Branch{job}",job,1,0)!;
            var state=JsonNode.Parse(role.StateJson)!.AsObject();const int level=35;
            state["job"]=job;state["level"]=level;state["exp"]=CharStore.TotalExpForLevel(level);state["grow_type"]=0;state["tutorial_finished"]=true;
            var initialRanks=SkillBranches.Initial(0,level,job).ToDictionary(x=>x[0],x=>(Level:x[1],Slot:x[2]));
            var ranks=initialRanks.ToDictionary(x=>x.Key,x=>x.Value);
            var floors=SkillBranches.Initial(branch,level,job).ToDictionary(x=>x[0],x=>x[1]);
            long spent=0;int paid=0;
            foreach(int id in Enumerable.Range(1,511))
            {
                if(id is 174 or >=191 and <=194 || SkillBranches.Get(job,id,0) is not {} before || SkillBranches.Get(job,id,branch) is not {} after ||
                   before.UsesTp||before.Prereq.Length!=0||before.GrowMax0<=after.GrowMax0)continue;
                int oldFloor=initialRanks.GetValueOrDefault(id).Level, target=Math.Max(Math.Max(after.GrowMax0,floors.GetValueOrDefault(id))+1,oldFloor+1);
                if(target>SkillCatalog.Cap(before,level)||target>255)continue;
                long candidate=0;for(int rank=oldFloor+1;rank<=target;rank++)candidate+=SkillCatalog.Cost(before,rank);
                if(candidate<=0)continue;
                int slot=initialRanks.TryGetValue(id,out var old)?old.Slot:SkillCatalog.AllocateSlot(ranks.Values.Select(v=>v.Slot).ToHashSet(),before.Active);
                ranks[id]=(target,slot);spent=candidate;paid=id;break;
            }
            state["sp_spent"]=spent;state["skills"]=JsonSerializer.SerializeToNode(ranks.Select(x=>new[]{x.Key,x.Value.Level,x.Value.Slot}).ToArray());
            role=(CharRow)(commit.Invoke(f.Store,[role,state.ToJsonString(),level])??throw new InvalidDataException("Actual branch matrix role"));
            var beforeRole=Physical(sql,role.Id);var rev=Revision(sql);
            var next=f.Store.SelectBranch(role,branch,false)??throw new InvalidDataException("Actual source branch rejected "+job+"/"+branch);
            if(CharStore.GetGrowType(next)!=branch)throw new InvalidDataException("Actual source branch result");
            matrix.Add(new{Job=job,Branch=branch,PaidSkill=paid,Paid=spent,Before=beforeRole,After=Physical(sql,role.Id),BeforeRevision=rev,AfterRevision=Revision(sql)});
        }
        if(matrix.Count!=61)throw new InvalidDataException("Actual source positive branch catalog");
        object[] cases=new object[3];
        for(int index=0;index<cases.Length;index++)
        {
            var f=NativeGameOracle.PreviewStore(options.ConnectionString,log,directory);string sql=Environment.GetEnvironmentVariable("CN100_PREVIEW_CONNECTION")!;
            var role=NativeGuildOracle.Seed(f.Store,prototype,0);
            var state=JsonNode.Parse(role.StateJson)!.AsObject();
            state["job"]=0;state["level"]=35;state["exp"]=CharStore.TotalExpForLevel(35);state["grow_type"]=0;state["tutorial_finished"]=true;state["sp_spent"]=0;
            state["skills"]=JsonSerializer.SerializeToNode(SkillBranches.Initial(0,35,0));
            state["inventory"]=index==0?new JsonArray():new JsonArray(new JsonArray(367,3037,60));
            role=(CharRow)(commit.Invoke(f.Store,[role,state.ToJsonString(),35])??throw new InvalidDataException("Actual source branch seed"));
            var sibling=f.Store.CreateCharacter(role.AccountId,"BranchOther",1,1,0)!;
            // Preserve the original source first-login random Arad account
            // state; both actual subsequent C4s start from that exact SQL.
            var warmGame=new GameServer(f.Config,f.Store,log,new AuthPending());
            using(var warmWire=new MemoryStream()){
                var warm=Session(f.Store,role,warmWire);
                try{await Call(warmGame,warm,warmWire,4,SelectBody(warm,role.Id));_=await Frames(warmWire);if(warm.Phase!="Town")throw new InvalidDataException("Original branch C4 warmup");}
                finally{warm.Stream=null;unregister.Invoke(warmGame,[warm]);}
            }
            role=f.Store.FindCharacter(role.Id)!;
            var seed=Physical(sql,role.Id);var sibSeed=Physical(sql,sibling.Id);var seedWorld=World(sql);var seedRev=Revision(sql);var seedDocs=Docs(sql);
            long now=DateTimeOffset.UtcNow.ToUnixTimeSeconds();
            var game=new GameServer(f.Config,f.Store,log,new AuthPending());
            using var wire=new MemoryStream();var s=Session(f.Store,role,wire);var steps=new List<object>();
            CharRow SetCube(int id,long count){
                var r=f.Store.FindCharacter(id)!;var root=JsonNode.Parse(r.StateJson)!.AsObject();
                var bag=CharStore.GetInventory(r).Where(x=>x.ItemId!=3037).Select(x=>new long[]{x.Slot,x.ItemId,x.Count}).ToList();if(count>0)bag.Add([367,3037,count]);
                root["inventory"]=JsonSerializer.SerializeToNode(bag.OrderBy(x=>x[0]));
                return (CharRow)(commit.Invoke(f.Store,[r,root.ToJsonString(),r.Level])??throw new InvalidDataException("Original sibling hidden revision"));
            }
            async Task Step(GameServer host,GameSession actor,MemoryStream w,string name,ushort op,byte[] body,bool ok,bool fault=false,bool stale=false)
            {
                if(stale){_=SetCube(sibling.Id,90);_=SetCube(sibling.Id,60);}
                var before=Physical(sql,role.Id);var sib=Physical(sql,sibling.Id);var rev=Revision(sql);var world=World(sql);var docs=Docs(sql);
                if(fault)Sql(sql,"CREATE TRIGGER branch_fault BEFORE UPDATE ON cn100_characters FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='branch source SQL failure'");
                byte[][] frames;try{await Call(host,actor,w,op,body);frames=await Frames(w);}finally{if(fault)Sql(sql,"DROP TRIGGER branch_fault");}
                if(frames.Length==0||frames[0][0]!=1||Op(frames[0])!=op||frames[0][16]!=(ok?1:0))throw new InvalidDataException("Actual branch source "+name+":"+string.Join(",",frames.Select(p=>$"{p[0]}/{Op(p)}")));
                if(op==1880)
                {
                    if(!ok&&(!frames.Select(Op).SequenceEqual(new ushort[]{1880})||!frames[0].AsSpan(16).SequenceEqual(new byte[]{0,7,0})))throw new InvalidDataException("Original branch failure");
                    if(ok&&!frames.Take(5).Select(Op).SequenceEqual(new ushort[]{1880,2,2,19,21}))throw new InvalidDataException("Original branch core prefix");
                    if(ok&&name.Contains("actual")&&!frames.Any(p=>p[0]==0&&Op(p)==1331))throw new InvalidDataException("Original real branch role change must refresh Adventure");
                    if(ok&&name.Contains("repeat")&&frames.Length!=5)throw new InvalidDataException("Original idempotent branch no Adventure refresh");
                }
                var actualStore=(CharStore)typeof(GameServer).GetField("_store",Private)!.GetValue(host)!;
                var file=typeof(CharStore).GetField("_file",Private)!.GetValue(actualStore)!;
                var memoryRow=((IEnumerable<CharRow>)file.GetType().GetProperty("Characters")!.GetValue(file)!).Single(r=>r.Id==role.Id);
                bool rawMatch=actor.Selected?.StateJson==memoryRow.StateJson;
                if(ok&&op==1880&&name.Contains("actual")&&!rawMatch)throw new InvalidDataException("Actual source Arad raw Selected must match in-memory logical FileDb after branch");
                steps.Add(new{Name=name,Opcode=op,Body=body,SqlFault=fault,Success=ok,Stale=stale,BeforeRole=before,AfterRole=Physical(sql,role.Id),BeforeSibling=sib,AfterSibling=Physical(sql,sibling.Id),BeforeRevision=rev,AfterRevision=Revision(sql),BeforeGlobals=world,AfterGlobals=World(sql),BeforeDocuments=docs,AfterDocuments=Docs(sql),SelectedAfter=actor.Selected,FileLogicalMatches=rawMatch,Frames=frames});
            }
            try
            {
                // Real unselected source command before C4.
                await Call(game,s,wire,1880,SelectBranch(1));var unselected=await Frames(wire);
                if(unselected.Length!=1||!unselected[0].AsSpan(16).SequenceEqual(new byte[]{0,7,0}))throw new InvalidDataException("Original unselected branch");
                await Call(game,s,wire,4,SelectBody(s,role.Id));var selected=await Frames(wire);
                await Step(game,s,wire,"learn-base-rank",29,LearnBase(),true);
                if(CharStore.GetSkills(s.Selected).GetValueOrDefault(12).Level<2||CharStore.GetSpSpent(s.Selected)<=0)throw new InvalidDataException("Source actual paid base rank");
                if(index==0){
                    await Step(game,s,wire,"short",1880,new byte[13],false);
                    await Step(game,s,wire,"branch-zero",1880,SelectBranch(0),false);
                    await Step(game,s,wire,"invalid-branch",1880,SelectBranch(255),false);
                    await Step(game,s,wire,"sql-fault",1880,SelectBranch(1),false,true);
                }
                if(index==2)await Step(game,s,wire,"stale-write",1880,SelectBranch(1),false,stale:true);
                else{
                    await Step(game,s,wire,"actual-first-branch",1880,SelectBranch(1),true);
                    if(CharStore.GetGrowType(s.Selected)!=1||CharStore.GetSkills(s.Selected).GetValueOrDefault(12).Level!=1||CharStore.GetSpSpent(s.Selected)!=0)throw new InvalidDataException("Actual branch refund exact");
                    await Step(game,s,wire,"repeat-same-branch",1880,SelectBranch(1),true,stale:index==1);
                    await Step(game,s,wire,"different-branch",1880,SelectBranch(2),false);
                }
                var final=Physical(sql,role.Id);var finalWorld=World(sql);var finalRev=Revision(sql);var finalDocs=Docs(sql);
                s.Stream=null;unregister.Invoke(game,[s]);
                var reopened=new CharStore(f.Config,log,directory);var reGame=new GameServer(f.Config,reopened,log,new AuthPending());
                using var rewire=new MemoryStream();var re=Session(reopened,role,rewire);byte[][] reselected;object? retry=null;
                try{
                    await Call(reGame,re,rewire,4,SelectBody(re,role.Id));reselected=await Frames(rewire);
                    if(index==2){
                        int old=steps.Count;
                        await Step(reGame,re,rewire,"actual-after-stale-rejoin",1880,SelectBranch(1),true);
                        retry=steps[old];steps.RemoveAt(old);
                    }
                    if(CharStore.GetGrowType(re.Selected)!=1||CharStore.GetSpSpent(re.Selected)!=0)throw new InvalidDataException("Actual persisted branch or fresh retry");
                }finally{re.Stream=null;unregister.Invoke(reGame,[re]);}
                cases[index]=new{Now=now,PhysicalBefore=seed,Sibling=sibSeed,BeforeGlobals=seedWorld,BeforeRevision=seedRev,BeforeDocuments=seedDocs,Unselected=unselected,SelectionFrames=selected,Steps=steps,Final=final,FinalWorld=finalWorld,FinalRevision=finalRev,FinalDocuments=finalDocs,RejoinFrames=reselected,Retry=retry,RejoinPhysical=Physical(sql,role.Id),RejoinGlobals=World(sql),RejoinRevision=Revision(sql),RejoinDocuments=Docs(sql)};
            }
            finally{s.Stream=null;unregister.Invoke(game,[s]);}
        }

        var faults=new List<object>();
        foreach(var spec in new[]{(Positive:false,SqlFault:false),(Positive:true,SqlFault:false),(Positive:false,SqlFault:true)})
        foreach(int failAt in Enumerable.Range(0,spec.SqlFault?1:9))
        {
            var f=NativeGameOracle.PreviewStore(options.ConnectionString,log,directory);string sql=Environment.GetEnvironmentVariable("CN100_PREVIEW_CONNECTION")!;
            var role=NativeGuildOracle.Seed(f.Store,prototype,0);
            var state=JsonNode.Parse(role.StateJson)!.AsObject();
            state["job"]=0;state["level"]=35;state["exp"]=CharStore.TotalExpForLevel(35);state["grow_type"]=0;state["tutorial_finished"]=true;state["sp_spent"]=0;
            state["skills"]=JsonSerializer.SerializeToNode(SkillBranches.Initial(0,35,0));
            state["inventory"]=spec.Positive?new JsonArray(new JsonArray(367,3037,60)):new JsonArray();
            role=(CharRow)(commit.Invoke(f.Store,[role,state.ToJsonString(),35])??throw new InvalidDataException("Actual source fault branch seed"));
            var sibling=f.Store.CreateCharacter(role.AccountId,"BranchOther",1,1,0)!;
            var game=new GameServer(f.Config,f.Store,log,new AuthPending());
            using var wire=new MemoryStream();var s=Session(f.Store,role,wire);
            try
            {
                await Call(game,s,wire,4,SelectBody(s,role.Id));_=await Frames(wire);
                await Call(game,s,wire,29,LearnBase());var learned=await Frames(wire);
                if(learned.Length!=2||learned[0][16]!=1||CharStore.GetSkills(s.Selected).GetValueOrDefault(12).Level!=2)throw new InvalidDataException("Original fault fixture paid rank");
                var before=Physical(sql,role.Id);var sib=Physical(sql,sibling.Id);var world=World(sql);var rev=Revision(sql);var docs=Docs(sql);var selectedBefore=s.Selected;long now=DateTimeOffset.UtcNow.ToUnixTimeSeconds();
                var body=SelectBranch(1);using var faultWire=new FaultStream(failAt);s.Stream=faultWire;
                var attempts=new List<object>();var frames=new List<byte[]>();bool trigger=false;
                faultWire.BeforeWrite=packet=>{
                    attempts.Add(new{Frame=packet,Role=Physical(sql,role.Id),Sibling=Physical(sql,sibling.Id),Globals=World(sql),Revision=Revision(sql),Documents=Docs(sql),Selected=s.Selected});
                    if(faultWire.Attempts!=failAt)frames.Add(packet);
                    if(spec.SqlFault && faultWire.Attempts==5){
                        Sql(sql,"CREATE TRIGGER branch_arad_fault BEFORE UPDATE ON cn100_world FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='original Arad second-stage SQL fault'");
                        trigger=true;
                    }
                };
                bool failed=false,sqlFailed=false;string error="";
                try{await Call(game,s,faultWire,1880,body);}
                catch(IOException ex) when(failAt>0){failed=true;error=ex.GetType().Name;}
                catch(Exception ex) when(spec.SqlFault && trigger){sqlFailed=true;error=ex.GetType().Name;}
                finally{if(trigger)Sql(sql,"DROP TRIGGER branch_arad_fault");}
                if(spec.SqlFault){
                    if(!sqlFailed||attempts.Count!=5||frames.Count!=5||Revision(sql)!=rev+1||Op(frames[^1])!=21)throw new InvalidDataException("Original independent Arad save failure");
                } else if(failAt>0){
                    if(!failed||!s.TransportFailed||attempts.Count!=failAt||frames.Count!=failAt-1)throw new InvalidDataException("Original C1880 failed writer prefix "+failAt);
                }else{
                    var recorded=await Frames(faultWire);
                    if(recorded.Length!=8||!recorded.Select(Op).SequenceEqual(new ushort[]{1880,2,2,19,21,1880,1879,1331})||!recorded.Zip(frames).All(p=>p.First.SequenceEqual(p.Second)))
                        throw new InvalidDataException("Original completed branch and Adventure wrapper");
                }
                if(CharStore.GetGrowType(s.Selected)!=1||CharStore.GetSpSpent(s.Selected)!=0)throw new InvalidDataException("Original branch committed before first send");
                faults.Add(new{Positive=spec.Positive,SqlFault=spec.SqlFault,FailAt=failAt,Now=now,Body=body,PhysicalBefore=before,Sibling=sib,BeforeGlobals=world,BeforeRevision=rev,BeforeDocuments=docs,SelectedBefore=selectedBefore,Token=selectedBefore.FixedMaterialRevision,SelectedAfter=s.Selected,Attempts=attempts,Frames=frames,TransportFailed=s.TransportFailed,Error=error,Final=Physical(sql,role.Id),FinalSibling=Physical(sql,sibling.Id),FinalGlobals=World(sql),FinalRevision=Revision(sql),FinalDocuments=Docs(sql)});
            }
            finally{s.Stream=null;unregister.Invoke(game,[s]);}
        }
        File.WriteAllText(output,JsonSerializer.Serialize(new{SourceCommit,RustCommit=rustCommit,Account=account,Matrix=matrix,Cases=cases,Faults=faults}));
        Console.WriteLine($"CSHARP_FIRST_BRANCH_FAULT_PASS cases={faults.Count} send-failures={faults.Count-3} arad-sql-failure=actual");

        Console.WriteLine("CSHARP_FIRST_BRANCH_PASS matrix=61 actual-C1880=true positive-hidden=true exact-refund=true");
    }
}
