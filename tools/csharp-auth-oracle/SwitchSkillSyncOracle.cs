using System.Reflection;
using System.Text.Json;
using System.Text.Json.Nodes;
using System.Text.RegularExpressions;
using FreshRoot;
using MySqlConnector;

internal static class NativeSwitchSkillSyncOracle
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
        var directory=Path.Combine(Path.GetDirectoryName(output)!,"switch-skill-sync");
        var log=new FileLog(Path.Combine(Path.GetDirectoryName(output)!,"switch-skill-sync-source-log"));
        var config=new AppConfig();CharStore.InitializeMySql(config);
        var initial=new CharStore(config,log,Path.Combine(Path.GetDirectoryName(output)!,"switch-skill-sync-source"));
        if(initial.Counts()!=(0,0)||!initial.CreateAccount("switchsync_account",FixtureCredentials.LoginSecret))throw new InvalidOperationException("Source account fixture");
        var prototype=initial.CreateCharacter("switchsync_account","SyncTest",0,0,0)!;
        var account=Json(options.ConnectionString,"SELECT snapshot_json FROM cn100_accounts WHERE account_id='switchsync_account'");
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
            await (Task)dispatch.Invoke(game,[wire,session,"switch-skill-sync",op,body])!;
            await (Task)appearance.Invoke(game,[wire,session,op,body])!;
        }
        GameSession Session(CharStore store,CharRow row,MemoryStream wire)=>new(){Authed=true,Account=row.AccountId,Roster=store.ListCharacters(row.AccountId),Phase="Roster",Stream=wire,GamePort=10019,Perks=SoloPerks.Legacy,IsLoopback=true};
        byte[] SelectBody(GameSession session,int id)=>BitConverter.GetBytes(checked((ushort)session.Roster.FindIndex(r=>r.Id==id)));

        byte[] Learn(bool refund=false)=>[0,1,38,0,refund?(byte)1:(byte)0,1,0];
        async Task<(AppConfig Config,CharStore Store,CharRow Row,CharRow Sibling)> Prepare()
        {
            var fixture=NativeGameOracle.PreviewStore(options.ConnectionString,log,directory);
            var row=NativeGuildOracle.Seed(fixture.Store,prototype,0);
            var state=JsonNode.Parse(row.StateJson)!.AsObject();
            state["job"]=0;state["level"]=35;state["exp"]=CharStore.TotalExpForLevel(35);state["grow_type"]=1;
            state["tutorial_finished"]=true;state["sp_spent"]=0;
            state["skills"]=JsonSerializer.SerializeToNode(SkillBranches.Initial(1,35,0));
            var starter=CharStore.StarterWeaponForJob(0);
            state["inventory"]=new JsonArray(new JsonArray(9,starter,1),new JsonArray(367,3037,60));
            row=(CharRow)(commit.Invoke(fixture.Store,[row,state.ToJsonString(),35])??throw new InvalidDataException("Original level/branch/shared seed"));
            var sibling=fixture.Store.CreateCharacter(row.AccountId,"SyncOther",1,1,0)!;
            // Settle any original first-login randomized account data before
            // collecting the shared exact SQL baseline, as in C1421 proof.
            var warmGame=new GameServer(fixture.Config,fixture.Store,log,new AuthPending());
            using var warmWire=new MemoryStream();var warm=Session(fixture.Store,row,warmWire);
            try{
                await Call(warmGame,warm,warmWire,4,SelectBody(warm,row.Id));_=await Frames(warmWire);
                if(warm.Phase!="Town"||CharStore.GetSkills(warm.Selected).GetValueOrDefault(38).Level>0) throw new InvalidDataException("Original optional skill38 must be unlearned initially");
            }finally{warm.Stream=null;unregister.Invoke(warmGame,[warm]);}
            return(fixture.Config,fixture.Store,fixture.Store.FindCharacter(row.Id)!,sibling);
        }
        async Task Setup(GameServer game,GameSession s,MemoryStream wire)
        {
            await Call(game,s,wire,29,Learn());var learned=await Frames(wire);
            if(learned.Length!=2||Op(learned[0])!=29||learned[0][16]!=1)throw new InvalidDataException("Actual source optional Buff learn");
            await Call(game,s,wire,1421,Body(38,38,49,65535));var select=await Frames(wire);
            if(select.Length!=2||select[0][16]!=1)throw new InvalidDataException("Actual source select buff");
            await Call(game,s,wire,1421,Body(38,12,3,12));var part=await Frames(wire);
            if(part.Length!=2||part[0][16]!=1)throw new InvalidDataException("Actual source bind equipped weapon");
        }
        var f=await Prepare();string sql=Environment.GetEnvironmentVariable("CN100_PREVIEW_CONNECTION")!;
        var seed=Physical(sql,f.Row.Id);var siblingSeed=Physical(sql,f.Sibling.Id);var seedWorld=World(sql);var seedRevision=Revision(sql);var seedDocs=Docs(sql);long now=DateTimeOffset.UtcNow.ToUnixTimeSeconds();
        var game=new GameServer(f.Config,f.Store,log,new AuthPending());
        using var wire=new MemoryStream();var s=Session(f.Store,f.Row,wire);
        var steps=new List<object>();var deltas=new List<object>();object normal;
        try
        {
            await Call(game,s,wire,4,SelectBody(s,f.Row.Id));var selected=await Frames(wire);
            async Task Step(string name,ushort op,byte[] body,ushort[] expected,bool ok=true,bool sqlFault=false)
            {
                var before=Physical(sql,f.Row.Id);var sib=Physical(sql,f.Sibling.Id);var rev=Revision(sql);var world=World(sql);var docs=Docs(sql);
                var beforeActive=f.Store.ActiveSwitch(s.Selected);
                if(sqlFault)Sql(sql,"CREATE TRIGGER switch_sync_fault BEFORE UPDATE ON cn100_characters FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='original skill switch save failure'");
                byte[][] frames;try{await Call(game,s,wire,op,body);frames=await Frames(wire);}finally{if(sqlFault)Sql(sql,"DROP TRIGGER switch_sync_fault");}
                if(!frames.Select(Op).SequenceEqual(expected)||frames.Single(p=>p[0]==1&&Op(p)==op)[16]!=(ok?1:0))throw new InvalidDataException(name+" source="+string.Join(",",frames.Select(p=>$"{p[0]}/{Op(p)}/{Convert.ToHexString(p.AsSpan(16))}")));
                steps.Add(new{Name=name,Opcode=op,Body=body,SqlFault=sqlFault,Success=ok,BeforeRole=before,AfterRole=Physical(sql,f.Row.Id),BeforeSibling=sib,AfterSibling=Physical(sql,f.Sibling.Id),BeforeRevision=rev,AfterRevision=Revision(sql),BeforeGlobals=world,AfterGlobals=World(sql),BeforeDocuments=docs,AfterDocuments=Docs(sql),BeforeActive=beforeActive,Active=f.Store.ActiveSwitch(s.Selected),Frames=frames});
            }
            await Step("initial-learn",29,Learn(),[29,19]);
            await Step("select",1421,Body(38,38,49,65535),[1421,488]);
            await Step("register-bag",1421,Body(38,12,0,9),[1421,488]);
            var bag=f.Store.ActiveSwitch(s.Selected);
            await Step("register-worn",1421,Body(38,12,3,12),[1421,488]);
            var worn=f.Store.ActiveSwitch(s.Selected);
            await Step("remove-worn",1421,Body(38,12,49,65535),[1421,488]);
            var empty=f.Store.ActiveSwitch(s.Selected);
            // Direct original SwitchPacket on three actual persisted active
            // snapshots; this proves delta shape only, not an asset action.
            var switchPacket=typeof(GameServer).GetMethod("SwitchPacket",BindingFlags.Static|BindingFlags.NonPublic)!;
            foreach(var pair in new[]{(Prior:bag,Next:worn),(Prior:worn,Next:empty),(Prior:empty,Next:bag),(Prior:bag,Next:bag)})
                deltas.Add(new{Prior=pair.Prior,Next=pair.Next,Body=(byte[])switchPacket.Invoke(null,[pair.Next,pair.Prior])!});
            await Step("restore-worn",1421,Body(38,12,3,12),[1421,488]);
            await Step("reset-sql-failure",483,[0,0],[19,483],false,true);
            await Step("reset-bound",483,[0,0],[19,483,1361]);
            if(f.Store.ActiveSwitch(s.Selected).Skill!=0||f.Store.ActiveSwitch(s.Selected).Parts.Length!=1||SkillSwitchCN.Read(s.Selected)?.Skill!=38)throw new InvalidDataException("Original disabled switch preserves raw selected skill and binding");
            await Step("repeat-reset",483,[0,0],[19,483]);
            await Step("relearn-sql-failure",29,Learn(),[29,19],false,true);
            await Step("relearn-bound",29,Learn(),[29,19,1361]);
            if(f.Store.ActiveSwitch(s.Selected).Skill!=38||f.Store.ActiveSwitch(s.Selected).Parts.Length!=1)throw new InvalidDataException("Original skill restores the same active binding");
            await Step("refund-bound",29,Learn(true),[29,19,1361]);
            await Step("refund-too-much",29,Learn(true),[29,19],false);
            await Step("final-relearn",29,Learn(),[29,19,1361]);
            var final=Physical(sql,f.Row.Id);var finalWorld=World(sql);var finalRev=Revision(sql);var finalDocs=Docs(sql);
            s.Stream=null;unregister.Invoke(game,[s]);
            var reopened=new CharStore(f.Config,log,directory);var reGame=new GameServer(f.Config,reopened,log,new AuthPending());
            using var rewire=new MemoryStream();var re=Session(reopened,f.Row,rewire);byte[][] reselected;
            try{await Call(reGame,re,rewire,4,SelectBody(re,f.Row.Id));reselected=await Frames(rewire);if(reopened.ActiveSwitch(re.Selected).Skill!=38||reopened.ActiveSwitch(re.Selected).Parts.Length!=1)throw new InvalidDataException("Original C4 restores bound buff");}
            finally{re.Stream=null;unregister.Invoke(reGame,[re]);}
            normal=new{Now=now,PhysicalBefore=seed,Sibling=siblingSeed,BeforeGlobals=seedWorld,BeforeRevision=seedRevision,BeforeDocuments=seedDocs,SelectionFrames=selected,Steps=steps,Final=final,FinalWorld=finalWorld,FinalRevision=finalRev,FinalDocuments=finalDocs,RejoinFrames=reselected,RejoinPhysical=Physical(sql,f.Row.Id),RejoinGlobals=World(sql),RejoinRevision=Revision(sql),RejoinDocuments=Docs(sql)};
        }
        finally{s.Stream=null;unregister.Invoke(game,[s]);}
        var faults=new List<object>();
        foreach(ushort opcode in new ushort[]{483,29})
        foreach(int failAt in Enumerable.Range(0,4))
        {
            f=await Prepare();sql=Environment.GetEnvironmentVariable("CN100_PREVIEW_CONNECTION")!;
            var fixtureGame=new GameServer(f.Config,f.Store,log,new AuthPending());
            using var fixtureWire=new MemoryStream();var live=Session(f.Store,f.Row,fixtureWire);
            try
            {
                await Call(fixtureGame,live,fixtureWire,4,SelectBody(live,f.Row.Id));_=await Frames(fixtureWire);
                await Setup(fixtureGame,live,fixtureWire);
                byte[] body=opcode==483?[0,0]:Learn();
                if(opcode==29){await Call(fixtureGame,live,fixtureWire,483,[0,0]);var reset=await Frames(fixtureWire);if(!reset.Select(Op).SequenceEqual(new ushort[]{19,483,1361}))throw new InvalidDataException("Native source prerequisite reset");}
                var before=Physical(sql,f.Row.Id);var sib=Physical(sql,f.Sibling.Id);var world=World(sql);var rev=Revision(sql);var docs=Docs(sql);var selectedBefore=live.Selected;
                using var faultWire=new FaultStream(failAt);live.Stream=faultWire;var attempts=new List<object>();var frames=new List<byte[]>();
                faultWire.BeforeWrite=packet=>{
                    attempts.Add(new{Frame=packet,Role=Physical(sql,f.Row.Id),Sibling=Physical(sql,f.Sibling.Id),Globals=World(sql),Revision=Revision(sql),Documents=Docs(sql),Selected=live.Selected});
                    if(faultWire.Attempts!=failAt)frames.Add(packet);
                };
                bool failed=false;try{await Call(fixtureGame,live,faultWire,opcode,body);}catch(IOException)when(failAt>0){failed=true;}
                if(failAt>0){if(!failed||!live.TransportFailed||attempts.Count!=failAt||frames.Count!=failAt-1)throw new InvalidDataException("Original actual wrapper failed prefix");}
                else{var recorded=await Frames(faultWire);if(recorded.Length!=3||Op(recorded[^1])!=1361||!recorded.Zip(frames).All(p=>p.First.SequenceEqual(p.Second)))throw new InvalidDataException("Original full wrapper normal switch suffix");}
                faults.Add(new{Opcode=opcode,Body=body,FailAt=failAt,Now=DateTimeOffset.UtcNow.ToUnixTimeSeconds(),PhysicalBefore=before,Sibling=sib,BeforeGlobals=world,BeforeRevision=rev,BeforeDocuments=docs,SelectedBefore=selectedBefore,Token=selectedBefore.FixedMaterialRevision,SelectedAfter=live.Selected,Attempts=attempts,Frames=frames,TransportFailed=live.TransportFailed,Final=Physical(sql,f.Row.Id),FinalSibling=Physical(sql,f.Sibling.Id),FinalGlobals=World(sql),FinalRevision=Revision(sql),FinalDocuments=Docs(sql)});
            }
            finally{live.Stream=null;unregister.Invoke(fixtureGame,[live]);}
        }
        File.WriteAllText(output,JsonSerializer.Serialize(new{SourceCommit,RustCommit=rustCommit,Account=account,Normal=normal,Deltas=deltas,Faults=faults}));
        Console.WriteLine($"CSHARP_SWITCH_SKILL_SYNC_PASS commands={steps.Count} actual-delta-shapes={deltas.Count} faults={faults.Count-2} actual-source-wrapper=true");
    }
}
