using System.Reflection;
using System.Text.Json;
using System.Text.Json.Nodes;
using System.Text.RegularExpressions;
using FreshRoot;
using MySqlConnector;

internal static class NativeLowCareerOracle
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
        var directory=Path.Combine(Path.GetDirectoryName(output)!,"low-career");
        var log=new FileLog(Path.Combine(Path.GetDirectoryName(output)!,"low-career-source-log"));
        var config=new AppConfig();CharStore.InitializeMySql(config);
        var initial=new CharStore(config,log,Path.Combine(Path.GetDirectoryName(output)!,"low-career-source"));
        if(initial.Counts()!=(0,0)||!initial.CreateAccount("lowcareer_account","lowcareer-test-only"))throw new InvalidOperationException("Source account fixture");
        var prototype=initial.CreateCharacter("lowcareer_account","LowCareer",0,0,0)!;
        var account=Json(options.ConnectionString,"SELECT snapshot_json FROM cn100_accounts WHERE account_id='lowcareer_account'");
        var dispatch=typeof(GameServer).GetMethod("DispatchAsync",Private)!;
        var daily=typeof(GameServer).GetMethod("RefreshDailyFatigueAsync",Private)!;
        var reconcile=typeof(GameServer).GetMethod("ReconcileTicketProjectionAsync",Private)!;
        var appearance=typeof(GameServer).GetMethod("CompleteInitialTownAppearanceAsync",Private)!;
        var presence=typeof(GameServer).GetMethod("SyncTownPresenceAsync",Private)!;
        var unregister=typeof(GameServer).GetMethod("UnregisterOnline",Private)!;
        var commit=typeof(CharStore).GetMethod("CommitCharacterState",Private,null,[typeof(CharRow),typeof(string),typeof(int)],null)!;
        async Task Call(GameServer game,GameSession session,MemoryStream wire,ushort op,byte[] body)
        {
            await (Task)daily.Invoke(game,[wire,session])!;
            await (Task)reconcile.Invoke(game,[wire,session,op])!;
            await (Task)dispatch.Invoke(game,[wire,session,"low-career",op,body])!;
            await (Task)presence.Invoke(game,[session,op,body,false])!;
            await (Task)appearance.Invoke(game,[wire,session,op,body])!;
        }
        GameSession Session(CharStore store,CharRow row,MemoryStream wire)=>new(){Authed=true,Account=row.AccountId,Roster=store.ListCharacters(row.AccountId),Phase="Roster",Stream=wire,GamePort=10019,Perks=SoloPerks.Legacy,IsLoopback=true};
        byte[] SelectBody(GameSession session,int id)=>BitConverter.GetBytes(checked((ushort)session.Roster.FindIndex(r=>r.Id==id)));




        byte[] Change(byte branch,byte confirm=1)=>[..Enumerable.Range(1,13).Select(x=>(byte)(x*7)),branch,confirm];
        var matrix=new List<object>();
        for(int job=0;job<16;job++){
            if(job is 9 or 10)continue;
            var branches=Enumerable.Range(1,5).Where(b=>SkillBranches.HasBranch(job,b)).ToArray();
            if(branches.Length<2)continue;
            foreach(int stage in new[]{0,1})
            foreach(int target in branches.Skip(1)){
                if(stage==1&&(AwakeningProfiles.Get(job,branches[0],1)==null||AwakeningProfiles.Get(job,target,1)==null))continue;
                var f=NativeGameOracle.PreviewStore(options.ConnectionString,log,directory);string sql=Environment.GetEnvironmentVariable("CN100_PREVIEW_CONNECTION")!;
                var role=job==0?f.Store.FindCharacter(prototype.Id)!:f.Store.CreateCharacter(prototype.AccountId,$"LowCareer{job}",job,1,0)!;
                var state=JsonNode.Parse(role.StateJson)!.AsObject();
                int level=stage==0?35:55;byte old=(byte)((stage<<4)|branches[0]);
                state["job"]=job;state["level"]=level;state["exp"]=CharStore.TotalExpForLevel(level);state["grow_type"]=old;state["tutorial_finished"]=true;state["gold"]=1000000;state["equipment"]=new JsonArray();state["inventory"]=new JsonArray();
                var skills=SkillBranches.Initial(old,level,job).ToDictionary(r=>r[0],r=>(Level:r[1],Slot:r[2]));
                var used=skills.Values.Select(p=>p.Slot).ToHashSet();
                int expert=SkillCatalog.AllocateSlot(used,false);skills[191]=(2,expert);
                // Persisted source getter permits a surviving shortcut and
                // a valid paid rank; career migration resets free floors.
                int paid=0;long spent=0;
                foreach(int id in Enumerable.Range(1,511)){
                    if(id is 174 or >=191 and <=194||SkillBranches.Get(job,id,old) is not {} d||d.UsesTp||d.Prereq.Length!=0)continue;
                    int rank=skills.GetValueOrDefault(id).Level+1;if(rank>SkillCatalog.Cap(d,level)||rank>255)continue;
                    int price=SkillCatalog.Cost(d,rank);if(price<=0)continue;
                    int slot=skills.TryGetValue(id,out var found)?found.Slot:SkillCatalog.AllocateSlot(used,d.Active);
                    skills[id]=(rank,slot);paid=id;spent=price;break;
                }
                state["skills"]=JsonSerializer.SerializeToNode(skills.Select(x=>new[]{x.Key,x.Value.Level,x.Value.Slot}).ToArray());state["sp_spent"]=spent;
                role=(CharRow)(commit.Invoke(f.Store,[role,state.ToJsonString(),level])??throw new InvalidDataException("Actual low career matrix seed"));
                var before=Physical(sql,role.Id);long rev=Revision(sql);var next=f.Store.ChangeLowLevelCareer(role,(byte)target,out string why)??throw new InvalidDataException("Original low career matrix "+job+"/"+target+" "+why);
                if(CharStore.GetSkills(next)[191]!=(2,expert)||CharStore.GetSpSpent(next)!=0)throw new InvalidDataException("Source expert/paid refund");
                matrix.Add(new{Before=before,After=Physical(sql,role.Id),Target=target,Stage=stage,Paid=paid,BeforeRevision=rev,AfterRevision=Revision(sql)});
            }
        }
        if(matrix.Count<70)throw new InvalidDataException("Original career matrix missing");
        var variants=new List<object>();
        foreach(bool positive in new[]{false,true}){
            var f=NativeGameOracle.PreviewStore(options.ConnectionString,log,directory);string sql=Environment.GetEnvironmentVariable("CN100_PREVIEW_CONNECTION")!;
            var role=NativeGuildOracle.Seed(f.Store,prototype,0);
            var state=JsonNode.Parse(role.StateJson)!.AsObject();
            const int level=35;
            state["job"]=0;state["level"]=level;state["exp"]=CharStore.TotalExpForLevel(level);state["grow_type"]=2;state["tutorial_finished"]=true;state["sp_spent"]=0;state["gold"]=110000;
            state["skills"]=JsonSerializer.SerializeToNode(SkillBranches.Initial(2,level,0));state["equipment"]=new JsonArray();
            state["inventory"]=positive?new JsonArray(new JsonArray(367,3037,60)):new JsonArray();
            role=(CharRow)(commit.Invoke(f.Store,[role,state.ToJsonString(),level])??throw new InvalidDataException("Actual C777 seed"));
            var sibling=f.Store.CreateCharacter(role.AccountId,"OtherRole",1,1,0)!;
            var warmGame=new GameServer(f.Config,f.Store,log,new AuthPending());
            using(var warmWire=new MemoryStream()){
                var warm=Session(f.Store,role,warmWire);
                try{await Call(warmGame,warm,warmWire,4,SelectBody(warm,role.Id));_=await Frames(warmWire);}
                finally{warm.Stream=null;unregister.Invoke(warmGame,[warm]);}
            }
            role=f.Store.FindCharacter(role.Id)!;sibling=f.Store.FindCharacter(sibling.Id)!;
            var seed=Physical(sql,role.Id);var sib=Physical(sql,sibling.Id);var seedWorld=World(sql);long seedRev=Revision(sql);var seedDocs=Docs(sql);long now=DateTimeOffset.UtcNow.ToUnixTimeSeconds();
            var game=new GameServer(f.Config,f.Store,log,new AuthPending());
            using var wire=new MemoryStream();using var secondWire=new MemoryStream();
            var session=Session(f.Store,role,wire);
            var steps=new List<object>();
            try{
                await Call(game,session,wire,777,Change(1));var unselected=await Frames(wire);
                if(unselected.Length!=1||!unselected[0].AsSpan(16).SequenceEqual(new byte[]{0,7,0}))throw new InvalidDataException("Original unselected C777");
                await Call(game,session,wire,4,SelectBody(session,role.Id));var selection=await Frames(wire);
                async Task Step(string name,GameSession active,MemoryStream outputWire,byte[] request,bool success,bool fault=false){
                    var before=Physical(sql,role.Id);var world=World(sql);var rev=Revision(sql);var docs=Docs(sql);
                    if(fault)Sql(sql,"CREATE TRIGGER career_fault BEFORE UPDATE ON cn100_characters FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='career original SQL failure'");
                    try{await Call(game,active,outputWire,777,request);}
                    finally{if(fault)Sql(sql,"DROP TRIGGER career_fault");}
                    var frames=await Frames(outputWire);var ack=frames.Single(p=>p[0]==1&&Op(p)==777);
                    if((ack[16]==1)!=success)throw new InvalidDataException("Actual original C777 "+name);
                    if(success){
                        var expected=(name=="first-free"?new ushort[]{2,2,19,777,1361,21,561,342,1880,1879,1331}:new ushort[]{14,2,2,19,777,1361,21,561,342,1880,1879,1331});
                        if(!frames.Select(Op).SequenceEqual(expected))throw new InvalidDataException("Original C777 exact successful publication "+name);
                    }
                    steps.Add(new{Name=name,Body=request,Frames=frames,Success=success,SqlFault=fault,BeforeRole=before,AfterRole=Physical(sql,role.Id),BeforeSibling=sib,AfterSibling=Physical(sql,sibling.Id),BeforeRevision=rev,AfterRevision=Revision(sql),BeforeGlobals=world,AfterGlobals=World(sql),BeforeDocuments=docs,AfterDocuments=Docs(sql)});
                }
                await Step("bad-length",session,wire,Change(1)[..14],false);
                await Step("bad-flag",session,wire,Change(1,2),false);
                await Step("same-before",session,wire,Change(2),false);
                await Step("unknown-target",session,wire,Change(255),false);
                await Step("sql-failure",session,wire,Change(1),false,true);
                await Step("first-free",session,wire,Change(1),true);
                await Step("first-repeat",session,wire,Change(1),false);
                await Step("second-paid",session,wire,Change(2,0),true);
                await Step("insufficient",session,wire,Change(1),false);
                if(CharStore.GetGold(session.Selected)!=9887||CharStore.CareerChangeCount(session.Selected)!=2)throw new InvalidDataException("Original career price/count");
                unregister.Invoke(game,[session]);
                var live=Session(f.Store,f.Store.FindCharacter(role.Id)!,secondWire);
                await Call(game,live,secondWire,4,SelectBody(live,role.Id));var reselected=await Frames(secondWire);
                var count=reselected.Single(p=>p[0]==0&&Op(p)==1141);
                if(!count.AsSpan(16).SequenceEqual(new byte[]{2,0,0,0,0,0}))throw new InvalidDataException("Actual source count after rejoin");
                await Step("retired",session,wire,Change(1),false);
                await Step("rejoin-insufficient",live,secondWire,Change(1),false);
                foreach(var pair in new (ushort Op,byte[] Body)[]{
                    (1715,new byte[16]),(36,[38,0,0,0,1,194,1,234,0,5]),(35,[194,1,74,1,2,0,0]),(36,[38,0,0,0,2,44,1,250,0,5])
                }){await Call(game,live,secondWire,pair.Op,pair.Body);_=await Frames(secondWire);_=await Frames(wire);}
                await Call(game,live,secondWire,16,[3,0,0,0,0]);var entered=await Frames(secondWire);
                if(!entered.Any(p=>p[0]==1&&Op(p)==16&&p[16]==1))throw new InvalidDataException("Actual source ordinary C16");
                await Call(game,live,secondWire,37,[]);var loaded=await Frames(secondWire);var loadAck=loaded.Single(p=>p[0]==1&&Op(p)==37);
                if(live.Phase!="Dungeon"||loadAck[16]!=1)throw new InvalidDataException("Actual source ordinary C37");
                await Step("wrong-phase",live,secondWire,Change(1),false);
                live.Stream=null;unregister.Invoke(game,[live]);
                variants.Add(new{Positive=positive,Now=now,PhysicalBefore=seed,Sibling=sib,BeforeGlobals=seedWorld,BeforeRevision=seedRev,BeforeDocuments=seedDocs,Unselected=unselected,SelectionFrames=selection,Steps=steps,RejoinFrames=reselected,DungeonLoadAck=loadAck});
            }
            finally{session.Stream=null;unregister.Invoke(game,[session]);}
        }

        var ladder=new List<object>();
        foreach(int initialCount in new[]{-1,0,1,2,3,4,5,6,7,8,9,10,126,127,128,int.MaxValue}){
            var f=NativeGameOracle.PreviewStore(options.ConnectionString,log,directory);string sql=Environment.GetEnvironmentVariable("CN100_PREVIEW_CONNECTION")!;
            bool awakened=(initialCount&1)==0;bool positive=awakened;
            int level=awakened?55:35;byte old=(byte)(awakened?0x12:2);
            var role=NativeGuildOracle.Seed(f.Store,prototype,0);
            var state=JsonNode.Parse(role.StateJson)!.AsObject();
            state["job"]=0;state["level"]=level;state["exp"]=CharStore.TotalExpForLevel(level);state["grow_type"]=old;state["tutorial_finished"]=true;state["sp_spent"]=0;state["gold"]=2000000;state["low_level_career_changes"]=initialCount;
            state["skills"]=JsonSerializer.SerializeToNode(SkillBranches.Initial(old,level,0));state["equipment"]=new JsonArray();
            state["inventory"]=positive?new JsonArray(new JsonArray(367,3037,60)):new JsonArray();
            role=(CharRow)(commit.Invoke(f.Store,[role,state.ToJsonString(),level])??throw new InvalidDataException("Ladder source seed"));
            var sibling=f.Store.CreateCharacter(role.AccountId,"OtherRole",1,1,0)!;
            var warmGame=new GameServer(f.Config,f.Store,log,new AuthPending());
            using(var warmWire=new MemoryStream()){
                var warm=Session(f.Store,role,warmWire);
                try{await Call(warmGame,warm,warmWire,4,SelectBody(warm,role.Id));_=await Frames(warmWire);}
                finally{warm.Stream=null;unregister.Invoke(warmGame,[warm]);}
            }
            role=f.Store.FindCharacter(role.Id)!;sibling=f.Store.FindCharacter(sibling.Id)!;
            var seed=Physical(sql,role.Id);var sib=Physical(sql,sibling.Id);var world=World(sql);long seedRev=Revision(sql);var docs=Docs(sql);long now=DateTimeOffset.UtcNow.ToUnixTimeSeconds();
            var game=new GameServer(f.Config,f.Store,log,new AuthPending());
            using var wire=new MemoryStream();using var secondWire=new MemoryStream();
            var session=Session(f.Store,role,wire);
            try{
                await Call(game,session,wire,4,SelectBody(session,role.Id));var selection=await Frames(wire);
                var before=Physical(sql,role.Id);var beforeWorld=World(sql);long beforeRev=Revision(sql);var beforeDocs=Docs(sql);
                int count=CharStore.CareerChangeCount(session.Selected);
                if(count!=Math.Max(0,initialCount)||CharStore.GetGrowType(session.Selected)!=old||selection.Single(p=>Op(p)==1141)[16]!=Math.Min(count,127))throw new InvalidDataException("Original ladder C4");
                await Call(game,session,wire,777,Change(1));var frames=await Frames(wire);
                var ack=frames.Single(p=>p[0]==1&&Op(p)==777);
                int next=count==int.MaxValue?count:count+1;
                var prices=new[]{0,100113,133484,177979,237305,316406,421875,562500,750000,1000000};
                if(ack[16]!=1||ack[21]!=Math.Min(next,127)||CharStore.CareerChangeCount(session.Selected)!=next||CharStore.GetGold(session.Selected)!=2000000-prices[Math.Min(count,9)]||CharStore.GetGrowType(session.Selected)!=(awakened?0x11:1))
                    throw new InvalidDataException("Original ladder fee/awakening "+initialCount);
                var after=Physical(sql,role.Id);var afterWorld=World(sql);long afterRev=Revision(sql);var afterDocs=Docs(sql);
                unregister.Invoke(game,[session]);
                var live=Session(f.Store,f.Store.FindCharacter(role.Id)!,secondWire);
                await Call(game,live,secondWire,4,SelectBody(live,role.Id));var reselected=await Frames(secondWire);
                if(reselected.Single(p=>Op(p)==1141)[16]!=Math.Min(next,127))throw new InvalidDataException("Original ladder rejoin count");
                live.Stream=null;unregister.Invoke(game,[live]);
                ladder.Add(new{InitialCount=initialCount,Awakened=awakened,Fee=prices[Math.Min(count,9)],Now=now,PhysicalBefore=seed,Sibling=sib,BeforeGlobals=world,BeforeRevision=seedRev,BeforeDocuments=docs,SelectionFrames=selection,Step=new{Name="ladder",Body=Change(1),Frames=frames,BeforeRole=before,AfterRole=after,BeforeSibling=sib,AfterSibling=Physical(sql,sibling.Id),BeforeRevision=beforeRev,AfterRevision=afterRev,BeforeGlobals=beforeWorld,AfterGlobals=afterWorld,BeforeDocuments=beforeDocs,AfterDocuments=afterDocs},RejoinFrames=reselected,RejoinPhysical=Physical(sql,role.Id),RejoinRevision=Revision(sql),RejoinGlobals=World(sql),RejoinDocuments=Docs(sql)});
            }
            finally{session.Stream=null;unregister.Invoke(game,[session]);}
        }
        var faults=new List<object>();
        foreach(var spec in new[]{
            (Positive:false,Kind:"free",Count:11,SqlFault:false),
            (Positive:true,Kind:"paid",Count:12,SqlFault:false),
            (Positive:false,Kind:"free",Count:8,SqlFault:true),
            (Positive:true,Kind:"paid",Count:9,SqlFault:true),
            (Positive:true,Kind:"denied",Count:3,SqlFault:false),
            (Positive:false,Kind:"malformed",Count:1,SqlFault:false)})
        foreach(int failAt in Enumerable.Range(0,spec.SqlFault?1:spec.Count+1)){
            var f=NativeGameOracle.PreviewStore(options.ConnectionString,log,directory);string sql=Environment.GetEnvironmentVariable("CN100_PREVIEW_CONNECTION")!;
            var role=NativeGuildOracle.Seed(f.Store,prototype,0);var state=JsonNode.Parse(role.StateJson)!.AsObject();
            const int level=35;
            state["job"]=0;state["level"]=level;state["exp"]=CharStore.TotalExpForLevel(level);state["grow_type"]=2;state["tutorial_finished"]=true;state["sp_spent"]=0;state["gold"]=2000000;
            state["low_level_career_changes"]=spec.Kind=="paid"?3:0;
            state["skills"]=JsonSerializer.SerializeToNode(SkillBranches.Initial(2,level,0));state["equipment"]=new JsonArray();
            state["inventory"]=spec.Positive?new JsonArray(new JsonArray(367,3037,60)):new JsonArray();
            role=(CharRow)(commit.Invoke(f.Store,[role,state.ToJsonString(),level])??throw new InvalidDataException("Original low career fault seed"));
            var sibling=f.Store.CreateCharacter(role.AccountId,"OtherRole",1,1,0)!;
            var game=new GameServer(f.Config,f.Store,log,new AuthPending());using var wire=new MemoryStream();var session=Session(f.Store,role,wire);
            try{
                await Call(game,session,wire,4,SelectBody(session,role.Id));_=await Frames(wire);
                var before=Physical(sql,role.Id);var sib=Physical(sql,sibling.Id);var world=World(sql);long rev=Revision(sql);var docs=Docs(sql);var selectedBefore=session.Selected;long now=DateTimeOffset.UtcNow.ToUnixTimeSeconds();
                bool success=spec.Kind is "free" or "paid";
                var body=spec.Kind=="malformed"?Change(1)[..14]:Change((byte)(spec.Kind=="denied"?2:1));
                using var faultWire=new FaultStream(failAt);session.Stream=faultWire;
                var attempts=new List<object>();var frames=new List<byte[]>();bool trigger=false;
                faultWire.BeforeWrite=packet=>{
                    attempts.Add(new{Frame=packet,Role=Physical(sql,role.Id),Sibling=Physical(sql,sibling.Id),Globals=World(sql),Revision=Revision(sql),Documents=Docs(sql),Selected=session.Selected});
                    if(faultWire.Attempts!=failAt)frames.Add(packet);
                    if(spec.SqlFault&&faultWire.Attempts==spec.Count){
                        Sql(sql,"CREATE TRIGGER career_arad_fault BEFORE UPDATE ON cn100_world FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='original career Arad second-stage SQL fault'");
                        trigger=true;
                    }
                };
                bool failed=false,sqlFailed=false;string error="";
                try{await Call(game,session,faultWire,777,body);}
                catch(IOException ex) when(failAt>0){failed=true;error=ex.GetType().Name;}
                catch(Exception ex) when(spec.SqlFault&&trigger){sqlFailed=true;error=ex.GetType().Name;}
                finally{if(trigger)Sql(sql,"DROP TRIGGER career_arad_fault");}
                if(spec.SqlFault){
                    if(!sqlFailed||attempts.Count!=spec.Count||frames.Count!=spec.Count||Revision(sql)!=rev+1||Op(frames[^1])!=342)throw new InvalidDataException("Original C777 second SQL failure");
                }else if(failAt>0){
                    if(!failed||!session.TransportFailed||attempts.Count!=failAt||frames.Count!=failAt-1)throw new InvalidDataException("Original C777 exact failed prefix "+spec.Kind+"/"+failAt);
                }else{
                    var recorded=await Frames(faultWire);
                    if(recorded.Length!=spec.Count||!recorded.Zip(frames).All(p=>p.First.SequenceEqual(p.Second)))throw new InvalidDataException("Original C777 complete prefix "+spec.Kind);
                }
                if(success){
                    if(CharStore.GetGrowType(session.Selected)!=1||CharStore.GetSpSpent(session.Selected)!=0||CharStore.CareerChangeCount(session.Selected)!=(spec.Kind=="paid"?4:1))throw new InvalidDataException("Original role commit precedes every frame");
                }else if(Revision(sql)!=rev||session.Selected.StateJson!=selectedBefore.StateJson)throw new InvalidDataException("Original failed validation cannot alter role/world");
                faults.Add(new{Positive=spec.Positive,Kind=spec.Kind,Success=success,SqlFault=spec.SqlFault,CoreCount=spec.SqlFault?spec.Count:0,FailAt=failAt,Now=now,Body=body,PhysicalBefore=before,Sibling=sib,BeforeGlobals=world,BeforeRevision=rev,BeforeDocuments=docs,SelectedBefore=selectedBefore,Token=selectedBefore.FixedMaterialRevision,SelectedAfter=session.Selected,Attempts=attempts,Frames=frames,TransportFailed=session.TransportFailed,Error=error,Final=Physical(sql,role.Id),FinalSibling=Physical(sql,sibling.Id),FinalGlobals=World(sql),FinalRevision=Revision(sql),FinalDocuments=Docs(sql)});
            }finally{session.Stream=null;unregister.Invoke(game,[session]);}
        }
        File.WriteAllText(output,JsonSerializer.Serialize(new{SourceCommit,RustCommit=rustCommit,Account=account,Matrix=matrix,Variants=variants,Ladder=ladder,Faults=faults}));
        Console.WriteLine($"CSHARP_LOW_CAREER_FAULT_PASS cases={faults.Count} send-failures={faults.Count-6} arad-sql-failures=2 ladder={ladder.Count}");
        Console.WriteLine($"CSHARP_LOW_CAREER_PASS matrix={matrix.Count} variants=2 actual-C777=true fee-count=true expert=true");
    }
}
