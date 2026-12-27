using System.Reflection;
using System.Text.Json;
using System.Text.Json.Nodes;
using System.Text.RegularExpressions;
using FreshRoot;
using MySqlConnector;

internal static class NativeFactionQuestionOracle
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
        var directory=Path.Combine(Path.GetDirectoryName(output)!,"faction-question");
        var log=new FileLog(Path.Combine(Path.GetDirectoryName(output)!,"faction-question-source-log"));
        var config=new AppConfig();CharStore.InitializeMySql(config);
        var initial=new CharStore(config,log,Path.Combine(Path.GetDirectoryName(output)!,"faction-question-source"));
        if(initial.Counts()!=(0,0)||!initial.CreateAccount("faction_account","faction-test-only"))throw new InvalidOperationException("Source account fixture");
        var prototype=initial.CreateCharacter("faction_account","FactionRole",0,0,0)!;
        var account=Json(options.ConnectionString,"SELECT snapshot_json FROM cn100_accounts WHERE account_id='faction_account'");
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
            await (Task)dispatch.Invoke(game,[wire,session,"faction-question",op,body])!;
            await (Task)presence.Invoke(game,[session,op,body,false])!;
            await (Task)appearance.Invoke(game,[wire,session,op,body])!;
        }
        GameSession Session(CharStore store,CharRow row,MemoryStream wire)=>new(){Authed=true,Account=row.AccountId,Roster=store.ListCharacters(row.AccountId),Phase="Roster",Stream=wire,GamePort=10019,Perks=SoloPerks.Legacy,IsLoopback=true};
        byte[] SelectBody(GameSession session,int id)=>BitConverter.GetBytes(checked((ushort)session.Roster.FindIndex(r=>r.Id==id)));





        byte[] Question(uint id,byte answer)=>[33,0,..BitConverter.GetBytes((ushort)id),0,answer];
        byte[] Accept(uint id)=>[31,0,..BitConverter.GetBytes((ushort)id)];
        byte[] Finish(uint id)=>[34,0,..BitConverter.GetBytes((ushort)id)];
        byte[] Move(uint town,byte area,ushort x,ushort y)=>[..BitConverter.GetBytes(town),area,..BitConverter.GetBytes(x),..BitConverter.GetBytes(y),5];
        var cases=new List<object>();
        var completedCases=new List<object>();
        foreach(var spec in new[]{(Job:0,Question:3868u,Answer:(byte)0,Positive:false),(Job:0,Question:3868u,Answer:(byte)1,Positive:true),(Job:0,Question:3868u,Answer:(byte)2,Positive:false),(Job:11,Question:3869u,Answer:(byte)0,Positive:true),(Job:11,Question:3869u,Answer:(byte)1,Positive:false)}){
            var f=NativeGameOracle.PreviewStore(options.ConnectionString,log,directory);string sql=Environment.GetEnvironmentVariable("CN100_PREVIEW_CONNECTION")!;
            var role=spec.Job==0?f.Store.FindCharacter(prototype.Id)!:f.Store.CreateCharacter(prototype.AccountId,"SwordFaction",11,1,0)!;
            var sibling=spec.Job==0?f.Store.CreateCharacter(role.AccountId,"OtherFaction",1,1,0)!:f.Store.FindCharacter(prototype.Id)!;
            const int level=85;byte grow=0x11;
            var state=JsonNode.Parse(role.StateJson)!.AsObject();state["job"]=spec.Job;state["level"]=level;state["exp"]=CharStore.TotalExpForLevel(level);state["grow_type"]=grow;state["tutorial_finished"]=true;state["sp_spent"]=0;
            state["skills"]=JsonSerializer.SerializeToNode(SkillBranches.Initial(grow,level,spec.Job));
            // Real original prerequisites from a historical eligible character.
            // The questionnaire itself is not accepted or answered in seed.
            state["completed_quests"]=new JsonArray(3779,3867);state["accepted_quests"]=new JsonArray();
            state["last_public_town"]=JsonSerializer.SerializeToNode(new TownResume(22,3,600,300,5));state["equipment"]=new JsonArray();
            state["inventory"]=spec.Positive?new JsonArray(new JsonArray(367,3037,60)):new JsonArray();
            role=(CharRow)(commit.Invoke(f.Store,[role,state.ToJsonString(),level])??throw new InvalidDataException("Source faction historical prerequisites"));
            if(!TownResume.RegionAccessAllowed(role,22,3)||TownResume.Read(role)?.Allowed(role)!=true||!QuestCatalog.CharacterEligible(role,spec.Question)||!QuestCatalog.RequirementsMet(role,spec.Question)||CharStore.GetAcceptedQuests(role).Contains(spec.Question))throw new InvalidDataException("Original eligible town/question prerequisites");
            var warmGame=new GameServer(f.Config,f.Store,log,new AuthPending());
            using(var warmWire=new MemoryStream()){
                var warm=Session(f.Store,role,warmWire);try{await Call(warmGame,warm,warmWire,4,SelectBody(warm,role.Id));_=await Frames(warmWire);}
                finally{warm.Stream=null;unregister.Invoke(warmGame,[warm]);}
            }
            role=f.Store.FindCharacter(role.Id)!;sibling=f.Store.FindCharacter(sibling.Id)!;
            var seed=Physical(sql,role.Id);var sib=Physical(sql,sibling.Id);var seedWorld=World(sql);long seedRev=Revision(sql);var seedDocs=Docs(sql);long now=DateTimeOffset.UtcNow.ToUnixTimeSeconds();
            var game=new GameServer(f.Config,f.Store,log,new AuthPending());using var wire=new MemoryStream();using var rewire=new MemoryStream();using var doneWire=new MemoryStream();
            var session=Session(f.Store,role,wire);
            var steps=new List<object>();
            async Task Step(List<object> target,GameSession actor,MemoryStream w,string name,ushort op,byte[] body,bool sqlFault=false){
                var before=Physical(sql,role.Id);var beforeSibling=Physical(sql,sibling.Id);var rev=Revision(sql);var globals=World(sql);var docs=Docs(sql);
                if(sqlFault)Sql(sql,"CREATE TRIGGER faction_fault BEFORE UPDATE ON cn100_characters FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='original faction SQL failure'");
                try{await Call(game,actor,w,op,body);}finally{if(sqlFault)Sql(sql,"DROP TRIGGER faction_fault");}
                var frames=await Frames(w);
                if(op==33){
                    if(name.Contains("silent")&&frames.Length!=0)throw new InvalidDataException("Original malformed prefix is silent");
                    if(!name.Contains("silent")){
                        var ack=frames.Single(p=>p[0]==1&&Op(p)==33);
                        bool expected=name is "choose" or "same" or "rejoin-same" or "completed-same";
                        if((ack[16]==1)!=expected || !expected&&!ack.AsSpan(16).SequenceEqual(new byte[]{0,(byte)(name=="retired"?20:7),0}))throw new InvalidDataException("Original faction question "+name);
                        if(expected&&(!ack.AsSpan(16).SequenceEqual(new byte[]{1,(byte)spec.Question,(byte)(spec.Question>>8),0,0,0,0})||!frames.Any(p=>p[0]==0&&Op(p)==561)))throw new InvalidDataException("Original faction ACK+active list");
                    }
                }
                target.Add(new{Name=name,Opcode=op,Body=body,Frames=frames,SqlFault=sqlFault,Town=actor.Town,Area=actor.Area,Phase=actor.Phase,BeforeRole=before,AfterRole=Physical(sql,role.Id),BeforeSibling=beforeSibling,AfterSibling=Physical(sql,sibling.Id),BeforeRevision=rev,AfterRevision=Revision(sql),BeforeGlobals=globals,AfterGlobals=World(sql),BeforeDocuments=docs,AfterDocuments=Docs(sql)});
            }
            async Task Reach(List<object> target,GameSession actor,MemoryStream w){
                // Actual login-room exit resolves the saved legal Zelva
                // town to its original area1 entrance, then the real C36
                // area transition reaches NPC331 at 22/3.
                await Step(target,actor,w,"heartbeat",1715,new byte[16]);
                await Step(target,actor,w,"exit-room",36,Move(38,0,622,196));
                if(actor.Town!=22||actor.Area!=1)throw new InvalidDataException("Actual original legal Jelva return "+actor.Town+"/"+actor.Area);
                await Step(target,actor,w,"npc331-area",36,Move(22,3,600,300));
                if(actor.Town!=22||actor.Area!=3||actor.Phase!="Town"||!TownResume.RegionAccessAllowed(actor.Selected,22,3))throw new InvalidDataException("Actual original NPC331 town");
            }
            try{
                var selectionBody=SelectBody(session,role.Id);await Call(game,session,wire,4,selectionBody);var selection=await Frames(wire);
                await Step(steps,session,wire,"wrong-town",33,Question(spec.Question,spec.Answer));
                await Reach(steps,session,wire);
                await Step(steps,session,wire,"not-accepted",33,Question(spec.Question,spec.Answer));
                uint wrongQuestion=spec.Question==3868?3869u:3868u;
                await Step(steps,session,wire,"wrong-job-accept",31,Accept(wrongQuestion));
                await Step(steps,session,wire,"accept",31,Accept(spec.Question));
                if(!session.AcceptedQuests.Contains(spec.Question)||!FactionQuests.CanAnswer(session.Selected,spec.Question))throw new InvalidDataException("Actual original C31 qualification");
                var q=Question(spec.Question,spec.Answer);
                await Step(steps,session,wire,"silent-short",33,q[..5]);
                await Step(steps,session,wire,"silent-prefix",33,[0,..q[1..]]);
                await Step(steps,session,wire,"length-seven",33,[..q,0]);
                await Step(steps,session,wire,"reserved",33,[..q[..4],1,q[5]]);
                await Step(steps,session,wire,"invalid-answer",33,Question(spec.Question,255));
                await Step(steps,session,wire,"wrong-question",33,Question(wrongQuestion,0));
                await Step(steps,session,wire,"sql-failure",33,q,true);
                await Step(steps,session,wire,"choose",33,q);
                if(!FactionQuests.QuestionReady(session.Selected,spec.Question)||!FactionQuests.TryAnswer(session.Selected,spec.Question,out byte? actual)||actual!=spec.Answer||CharStore.GetCompletedQuests(session.Selected).Contains(spec.Question))throw new InvalidDataException("Original answer does not complete or reward");
                await Step(steps,session,wire,"after-answer-walk",36,Move(22,1,929,220));
                await Step(steps,session,wire,"npc331-area",36,Move(22,3,600,300));
                await Step(steps,session,wire,"same",33,q);
                byte different=(byte)(spec.Answer==0?1:0);
                await Step(steps,session,wire,"different",33,Question(spec.Question,different));
                var final=Physical(sql,role.Id);var finalWorld=World(sql);var finalRev=Revision(sql);var finalDocs=Docs(sql);
                unregister.Invoke(game,[session]);
                var live=Session(f.Store,f.Store.FindCharacter(role.Id)!,rewire);await Call(game,live,rewire,4,SelectBody(live,role.Id));var reselected=await Frames(rewire);
                var reSteps=new List<object>();
                await Reach(reSteps,live,rewire);
                await Step(reSteps,session,wire,"retired",33,q);
                await Step(reSteps,live,rewire,"rejoin-same",33,q);
                await Step(reSteps,live,rewire,"rejoin-different",33,Question(spec.Question,different));
                cases.Add(new{spec.Job,spec.Question,spec.Answer,spec.Positive,Now=now,PhysicalBefore=seed,Sibling=sib,BeforeGlobals=seedWorld,BeforeRevision=seedRev,BeforeDocuments=seedDocs,SelectionBody=selectionBody,SelectionFrames=selection,Steps=steps,Final=final,FinalWorld=finalWorld,FinalRevision=finalRev,FinalDocuments=finalDocs,RejoinFrames=reselected,RejoinSteps=reSteps});
                // Source only: normal C34 owns completion and any reward.
                // Seed the resulting *actual* source history for the separate
                // completed-answer read-only C33 replay; no Native C34 claim.
                await Call(game,live,rewire,34,Finish(spec.Question));var finish=await Frames(rewire);
                if(!finish.Any(p=>p[0]==1&&Op(p)==34&&p[16]==1)||!CharStore.GetCompletedQuests(live.Selected).Contains(spec.Question))throw new InvalidDataException("Actual source C34 history receipt");
                uint chosen=FactionQuests.Branch(spec.Question,spec.Answer);
                foreach(uint id in Enumerable.Range(3870,5).Select(x=>(uint)x))if(FactionQuests.Visible(live.Selected,id)!=(id==chosen))throw new InvalidDataException("Original completed answer branch");
                var completedSeed=Physical(sql,role.Id);var completedWorld=World(sql);long completedRev=Revision(sql);var completedDocs=Docs(sql);var completedSibling=Physical(sql,sibling.Id);
                live.Stream=null;unregister.Invoke(game,[live]);
                var done=Session(f.Store,f.Store.FindCharacter(role.Id)!,doneWire);await Call(game,done,doneWire,4,SelectBody(done,role.Id));var doneSelection=await Frames(doneWire);
                var doneSteps=new List<object>();await Reach(doneSteps,done,doneWire);
                await Step(doneSteps,done,doneWire,"completed-same",33,q);await Step(doneSteps,done,doneWire,"completed-different",33,Question(spec.Question,different));
                completedCases.Add(new{spec.Job,spec.Question,spec.Answer,Chosen=chosen,Now=now,PhysicalBefore=completedSeed,Sibling=completedSibling,BeforeGlobals=completedWorld,BeforeRevision=completedRev,BeforeDocuments=completedDocs,SelectionBody=selectionBody,SelectionFrames=doneSelection,SourceC34Frames=finish,Steps=doneSteps});
                done.Stream=null;unregister.Invoke(game,[done]);
            }finally{session.Stream=null;unregister.Invoke(game,[session]);}
        }

        async Task<(object Seed,CharStore Store,GameServer Game,GameSession Session,MemoryStream Wire,CharRow Role,CharRow Sibling,string Sql,List<object> Admission)> Start(bool positive){
            var f=NativeGameOracle.PreviewStore(options.ConnectionString,log,directory);string sql=Environment.GetEnvironmentVariable("CN100_PREVIEW_CONNECTION")!;
            var role=f.Store.FindCharacter(prototype.Id)!;var sibling=f.Store.CreateCharacter(role.AccountId,"FaultSibling",1,1,0)!;
            const int level=85;byte grow=0x11;var state=JsonNode.Parse(role.StateJson)!.AsObject();
            state["job"]=0;state["level"]=level;state["exp"]=CharStore.TotalExpForLevel(level);state["grow_type"]=grow;state["tutorial_finished"]=true;state["sp_spent"]=0;
            state["skills"]=JsonSerializer.SerializeToNode(SkillBranches.Initial(grow,level,0));
            state["completed_quests"]=new JsonArray(3779,3867);state["accepted_quests"]=new JsonArray();state["last_public_town"]=JsonSerializer.SerializeToNode(new TownResume(22,3,600,300,5));state["equipment"]=new JsonArray();
            state["inventory"]=positive?new JsonArray(new JsonArray(367,3037,60)):new JsonArray();
            role=(CharRow)(commit.Invoke(f.Store,[role,state.ToJsonString(),level])??throw new InvalidDataException("Source faction fault historical prerequisites"));
            if(!TownResume.RegionAccessAllowed(role,22,3)||!QuestCatalog.CharacterEligible(role,3868)||!QuestCatalog.RequirementsMet(role,3868))throw new InvalidDataException("Original eligible C33 fault seed");
            var warmGame=new GameServer(f.Config,f.Store,log,new AuthPending());using(var warmWire=new MemoryStream()){
                var warm=Session(f.Store,role,warmWire);try{await Call(warmGame,warm,warmWire,4,SelectBody(warm,role.Id));_=await Frames(warmWire);}finally{warm.Stream=null;unregister.Invoke(warmGame,[warm]);}
            }
            role=f.Store.FindCharacter(role.Id)!;sibling=f.Store.FindCharacter(sibling.Id)!;
            var seed=Physical(sql,role.Id);var sib=Physical(sql,sibling.Id);var seedWorld=World(sql);long seedRev=Revision(sql);var seedDocs=Docs(sql);long now=DateTimeOffset.UtcNow.ToUnixTimeSeconds();
            var game=new GameServer(f.Config,f.Store,log,new AuthPending());var wire=new MemoryStream();var session=Session(f.Store,role,wire);var selectionBody=SelectBody(session,role.Id);await Call(game,session,wire,4,selectionBody);var selection=await Frames(wire);
            var admission=new List<object>();
            await LegalRoute(game,session,wire,sql,role,sibling,admission);
            admission.Add(await Record(game,session,wire,sql,role,sibling,"accept",31,Accept(3868)));
            if(!FactionQuests.CanAnswer(session.Selected,3868))throw new InvalidDataException("Actual source fault C31");
            return(new{Positive=positive,Now=now,PhysicalBefore=seed,Sibling=sib,BeforeGlobals=seedWorld,BeforeRevision=seedRev,BeforeDocuments=seedDocs,SelectionBody=selectionBody,SelectionFrames=selection},f.Store,game,session,wire,role,sibling,sql,admission);
        }
        async Task<object> Record(GameServer game,GameSession actor,MemoryStream w,string sql,CharRow role,CharRow sibling,string name,ushort op,byte[] body){
            var before=Physical(sql,role.Id);var sib=Physical(sql,sibling.Id);long rev=Revision(sql);var world=World(sql);var docs=Docs(sql);
            await Call(game,actor,w,op,body);var frames=await Frames(w);
            return new{Name=name,Opcode=op,Body=body,Frames=frames,SqlFault=false,Town=actor.Town,Area=actor.Area,Phase=actor.Phase,BeforeRole=before,AfterRole=Physical(sql,role.Id),BeforeSibling=sib,AfterSibling=Physical(sql,sibling.Id),BeforeRevision=rev,AfterRevision=Revision(sql),BeforeGlobals=world,AfterGlobals=World(sql),BeforeDocuments=docs,AfterDocuments=Docs(sql)};
        }
        async Task LegalRoute(GameServer game,GameSession actor,MemoryStream w,string sql,CharRow role,CharRow sibling,List<object> steps){
            steps.Add(await Record(game,actor,w,sql,role,sibling,"heartbeat",1715,new byte[16]));
            steps.Add(await Record(game,actor,w,sql,role,sibling,"exit-room",36,Move(38,0,622,196)));
            if(actor.Town!=22||actor.Area!=1)throw new InvalidDataException("Actual original eligible Jelva return "+actor.Town+"/"+actor.Area);
            steps.Add(await Record(game,actor,w,sql,role,sibling,"npc331-area",36,Move(22,3,600,300)));
            if(actor.Town!=22||actor.Area!=3||actor.Phase!="Town")throw new InvalidDataException("Actual original NPC331 admission");
        }
        var faults=new List<object>();
        foreach(bool positive in new[]{false,true})
        foreach(var spec in new[]{(Kind:"choose",Count:2),(Kind:"same",Count:2),(Kind:"completed",Count:3),(Kind:"reject",Count:1),(Kind:"sql",Count:1),(Kind:"silent",Count:0)})
        foreach(int failAt in Enumerable.Range(0,spec.Count+1)){
            var f=await Start(positive);using var wire=f.Wire;var session=f.Session;var game=f.Game;string sql=f.Sql;var role=f.Role;var sibling=f.Sibling;
            try{
                var q=Question(3868,1);
                if(spec.Kind is "same" or "completed"){
                    await Call(game,session,wire,33,q);var first=await Frames(wire);
                    if(!first.Any(p=>p[0]==1&&Op(p)==33&&p[16]==1))throw new InvalidDataException("Actual source prior chosen answer");
                }
                byte[][] finish=Array.Empty<byte[]>();
                if(spec.Kind=="completed"){
                    await Call(game,session,wire,34,Finish(3868));finish=await Frames(wire);
                    if(!finish.Any(p=>p[0]==1&&Op(p)==34&&p[16]==1)||!CharStore.GetCompletedQuests(session.Selected).Contains(3868u))throw new InvalidDataException("Actual source completed answer before fault");
                }
                var before=Physical(sql,role.Id);var sib=Physical(sql,sibling.Id);var world=World(sql);long rev=Revision(sql);var docs=Docs(sql);var selectedBefore=session.Selected;long now=DateTimeOffset.UtcNow.ToUnixTimeSeconds();
                var body=spec.Kind=="reject"?Question(3868,255):spec.Kind=="silent"?q[..5]:q;
                using var faultWire=new FaultStream(failAt);session.Stream=faultWire;
                var attempts=new List<object>();var frames=new List<byte[]>();
                faultWire.BeforeWrite=packet=>{
                    attempts.Add(new{Frame=packet,Role=Physical(sql,role.Id),Sibling=Physical(sql,sibling.Id),Revision=Revision(sql),Globals=World(sql),Documents=Docs(sql),Selected=session.Selected});
                    if(faultWire.Attempts!=failAt)frames.Add(packet);
                };
                bool failed=false;
                if(spec.Kind=="sql")Sql(sql,"CREATE TRIGGER faction_send_sql BEFORE UPDATE ON cn100_characters FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='original faction before send SQL fault'");
                try{await Call(game,session,faultWire,33,body);}
                catch(IOException)when(failAt>0){failed=true;}
                finally{if(spec.Kind=="sql")Sql(sql,"DROP TRIGGER faction_send_sql");}
                if(failAt>0){if(!failed||!session.TransportFailed||attempts.Count!=failAt||frames.Count!=failAt-1)throw new InvalidDataException("Actual original C33 send failure "+spec.Kind+"/"+failAt);}
                else{
                    var recorded=await Frames(faultWire);
                    if(recorded.Length!=spec.Count||!recorded.Zip(frames).All(p=>p.First.SequenceEqual(p.Second)))throw new InvalidDataException("Actual original C33 full send "+spec.Kind);
                }
                if(spec.Kind=="choose"){
                    if(Revision(sql)!=rev+1||!FactionQuests.QuestionReady(session.Selected,3868))throw new InvalidDataException("Actual C33 answer commit before every writer");
                }else if(Revision(sql)!=rev||selectedBefore.StateJson!=session.Selected.StateJson)throw new InvalidDataException("Original C33 replay/rejected must not write");
                faults.Add(new{Positive=positive,Kind=spec.Kind,Save=spec.Kind=="choose",SqlFault=spec.Kind=="sql",FailAt=failAt,Now=now,Body=body,PhysicalBefore=before,Sibling=sib,BeforeGlobals=world,BeforeRevision=rev,BeforeDocuments=docs,SelectedBefore=selectedBefore,Token=selectedBefore.FixedMaterialRevision,SelectedAfter=session.Selected,Attempts=attempts,Frames=frames,TransportFailed=session.TransportFailed,Final=Physical(sql,role.Id),FinalSibling=Physical(sql,sibling.Id),FinalGlobals=World(sql),FinalRevision=Revision(sql),FinalDocuments=Docs(sql),Admission=f.Admission,SourceC34Frames=finish});
            }finally{session.Stream=null;unregister.Invoke(game,[session]);}
        }
        var wrongPhase=new List<object>();
        foreach(bool positive in new[]{false,true}){
            var f=await Start(positive);using var wire=f.Wire;var session=f.Session;var game=f.Game;string sql=f.Sql;var role=f.Role;var sibling=f.Sibling;
            try{
                f.Admission.Add(await Record(game,session,wire,sql,role,sibling,"choose-before-wrongphase",33,Question(3868,1)));
                if(!FactionQuests.QuestionReady(session.Selected,3868))throw new InvalidDataException("Original active answered questionnaire before real wrong phase");
                var movement=new List<object>();
                movement.Add(await Record(game,session,wire,sql,role,sibling,"elvengard",36,Move(38,0,622,196)));
                movement.Add(await Record(game,session,wire,sql,role,sibling,"gate-ready",35,[194,1,74,1,2,0,0]));
                movement.Add(await Record(game,session,wire,sql,role,sibling,"ordinary-gate",36,Move(38,2,300,250)));
                await Call(game,session,wire,16,[3,0,0,0,0]);var entered=await Frames(wire);
                if(!entered.Any(p=>p[0]==1&&Op(p)==16&&p[16]==1))throw new InvalidDataException("Source ordinary C16 legal");
                var beforeLoad=await Record(game,session,wire,sql,role,sibling,"wrongphase-select",33,Question(3868,1));
                await Call(game,session,wire,37,[]);var loaded=await Frames(wire);var loadAck=loaded.Single(p=>p[0]==1&&Op(p)==37);
                if(session.Phase!="Dungeon"||loadAck[16]!=1)throw new InvalidDataException("Source ordinary C37 legal");
                var afterLoad=await Record(game,session,wire,sql,role,sibling,"wrongphase-loaded",33,Question(3868,1));
                wrongPhase.Add(new{Seed=f.Seed,Admission=f.Admission,Movement=movement,EnterAck=entered.Single(p=>p[0]==1&&Op(p)==16),LoadAck=loadAck,BeforeLoad=beforeLoad,AfterLoad=afterLoad});
            }finally{session.Stream=null;unregister.Invoke(game,[session]);}
        }
        object stale;
        {
            var f=await Start(true);using var wire=f.Wire;using var rewire=new MemoryStream();var session=f.Session;var game=f.Game;string sql=f.Sql;var role=f.Role;var sibling=f.Sibling;
            void SetCube(long count){
                var r=f.Store.FindCharacter(sibling.Id)!;var root=JsonNode.Parse(r.StateJson)!.AsObject();
                var bag=CharStore.GetInventory(r).Where(x=>x.ItemId!=3037).Select(x=>new long[]{x.Slot,x.ItemId,x.Count}).ToList();bag.Add([367,3037,count]);root["inventory"]=JsonSerializer.SerializeToNode(bag.OrderBy(x=>x[0]));
                if(commit.Invoke(f.Store,[r,root.ToJsonString(),r.Level])==null)throw new InvalidDataException("Original fixed pool ABA fixture");
            }
            try{
                var q=Question(3868,1);
                SetCube(90);SetCube(60);
                var staleWrite=await Record(game,session,wire,sql,role,sibling,"stale-write",33,q);
                if(FactionQuests.QuestionReady(session.Selected,3868))throw new InvalidDataException("Original stale C33 must not save");
                unregister.Invoke(game,[session]);var live=Session(f.Store,f.Store.FindCharacter(role.Id)!,rewire);
                await Call(game,live,rewire,4,SelectBody(live,role.Id));var reselected=await Frames(rewire);
                var moves=new List<object>();await LegalRoute(game,live,rewire,sql,role,sibling,moves);
                var retry=await Record(game,live,rewire,sql,role,sibling,"fresh-retry",33,q);
                if(!FactionQuests.QuestionReady(live.Selected,3868))throw new InvalidDataException("Original fresh retry C33");
                SetCube(90);SetCube(60);
                var staleSame=await Record(game,live,rewire,sql,role,sibling,"stale-same",33,q);
                stale=new{Seed=f.Seed,Admission=f.Admission,Write=staleWrite,RejoinFrames=reselected,Moves=moves,Retry=retry,Same=staleSame};
                live.Stream=null;unregister.Invoke(game,[live]);
            }finally{session.Stream=null;unregister.Invoke(game,[session]);}
        }
        File.WriteAllText(output,JsonSerializer.Serialize(new{SourceCommit,RustCommit=rustCommit,Account=account,Cases=cases,CompletedCases=completedCases,Faults=faults,WrongPhase=wrongPhase,Stale=stale}));
        Console.WriteLine($"CSHARP_FACTION_QUESTION_FAULT_PASS cases={faults.Count} send-failures={faults.Count-12} wrongphase={wrongPhase.Count} stale=actual");
        Console.WriteLine($"CSHARP_FACTION_QUESTION_PASS cases={cases.Count} completed-source-C34={completedCases.Count} real-NPC331=true");
    }
}
