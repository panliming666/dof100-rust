using System.Reflection;
using System.Text.Json;
using System.Text.Json.Nodes;
using System.Text.RegularExpressions;
using FreshRoot;
using MySqlConnector;

internal static class NativeSwitchDeleteOracle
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
        var directory=Path.Combine(Path.GetDirectoryName(output)!,"switch-delete");
        var log=new FileLog(Path.Combine(Path.GetDirectoryName(output)!,"switch-delete-source-log"));
        var config=new AppConfig();CharStore.InitializeMySql(config);
        var initial=new CharStore(config,log,Path.Combine(Path.GetDirectoryName(output)!,"switch-delete-source"));
        if(initial.Counts()!=(0,0)||!initial.CreateAccount("switchdelete_account",FixtureCredentials.LoginSecret))throw new InvalidOperationException("Source account fixture");
        var prototype=initial.CreateCharacter("switchdelete_account","DeleteTest",0,0,0)!;
        var account=Json(options.ConnectionString,"SELECT snapshot_json FROM cn100_accounts WHERE account_id='switchdelete_account'");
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
            await (Task)dispatch.Invoke(game,[wire,session,"switch-delete",op,body])!;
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
            state["inventory"]=new JsonArray(new JsonArray(9,starter,1),new JsonArray(65,6002,1),new JsonArray(367,3037,60));
            row=(CharRow)(commit.Invoke(fixture.Store,[row,state.ToJsonString(),35])??throw new InvalidDataException("Original level/branch/shared seed"));
            var sibling=fixture.Store.CreateCharacter(row.AccountId,"DeleteOther",1,1,0)!;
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

        byte[] Delete(uint slot,uint item,uint count=1){
            void V(List<byte> b,uint v){while(v>=128){b.Add((byte)((v&127)|128));v>>=7;}b.Add((byte)v);}
            void F(List<byte> b,uint t,uint v){V(b,t<<3);V(b,v);}
            var row=new List<byte>();F(row,1,0);F(row,2,slot);F(row,3,item);F(row,4,count);
            var proto=new List<byte>();F(proto,2,0);V(proto,26);V(proto,(uint)row.Count);proto.AddRange(row);F(proto,4,0);
            return [..BitConverter.GetBytes(proto.Count),..proto,0];
        }
        async Task Setup(GameServer game,GameSession s,MemoryStream wire)
        {
            await Call(game,s,wire,29,Learn());var learned=await Frames(wire);
            if(learned.Length!=2||Op(learned[0])!=29||learned[0][16]!=1)throw new InvalidDataException("Actual source optional Buff learn");
            foreach(var b in new[]{Body(38,38,49,65535),Body(38,12,0,9),Body(38,14,3,14)}){
                await Call(game,s,wire,1421,b);var actual=await Frames(wire);
                if(actual.Length!=2||actual[0][16]!=1)throw new InvalidDataException("Actual source bind two parts");
            }
        }
        var f=await Prepare();string sql=Environment.GetEnvironmentVariable("CN100_PREVIEW_CONNECTION")!;
        var seed=Physical(sql,f.Row.Id);var siblingSeed=Physical(sql,f.Sibling.Id);var seedWorld=World(sql);var seedRevision=Revision(sql);var seedDocs=Docs(sql);long now=DateTimeOffset.UtcNow.ToUnixTimeSeconds();
        var game=new GameServer(f.Config,f.Store,log,new AuthPending());
        using var wire=new MemoryStream();var s=Session(f.Store,f.Row,wire);
        var steps=new List<object>();object normal;uint starter=(uint)CharStore.StarterWeaponForJob(0);
        try
        {
            await Call(game,s,wire,4,SelectBody(s,f.Row.Id));var selected=await Frames(wire);
            CharRow SetCube(int id,long amount){
                var r=f.Store.FindCharacter(id)!;var root=JsonNode.Parse(r.StateJson)!.AsObject();
                var bag=CharStore.GetInventory(r).Where(x=>x.ItemId!=3037).Select(x=>new long[]{x.Slot,x.ItemId,x.Count}).ToList();if(amount>0)bag.Add([367,3037,amount]);
                root["inventory"]=JsonSerializer.SerializeToNode(bag.OrderBy(x=>x[0]));
                return (CharRow)(commit.Invoke(f.Store,[r,root.ToJsonString(),r.Level])??throw new InvalidDataException("Original external sibling hidden revision"));
            }
            async Task Step(string name,ushort op,byte[] body,ushort[] expected,bool ok=true,bool sqlFault=false,bool stale=false)
            {
                if(stale){_=SetCube(f.Sibling.Id,90);_=SetCube(f.Sibling.Id,60);}
                var before=Physical(sql,f.Row.Id);var sib=Physical(sql,f.Sibling.Id);var rev=Revision(sql);var world=World(sql);var docs=Docs(sql);
                var beforeActive=f.Store.ActiveSwitch(s.Selected);
                if(sqlFault)Sql(sql,"CREATE TRIGGER switch_delete_fault BEFORE UPDATE ON cn100_world FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='original bound gear delete save failure'");
                byte[][] frames;try{await Call(game,s,wire,op,body);frames=await Frames(wire);}finally{if(sqlFault)Sql(sql,"DROP TRIGGER switch_delete_fault");}
                if(!frames.Select(Op).SequenceEqual(expected)||frames.Single(p=>p[0]==1&&Op(p)==op)[16]!=(ok?1:0))throw new InvalidDataException(name+" source="+string.Join(",",frames.Select(p=>$"{p[0]}/{Op(p)}/{Convert.ToHexString(p.AsSpan(16))}")));
                steps.Add(new{Name=name,Opcode=op,Body=body,SqlFault=sqlFault,Success=ok,Stale=stale,BeforeRole=before,AfterRole=Physical(sql,f.Row.Id),BeforeSibling=sib,AfterSibling=Physical(sql,f.Sibling.Id),BeforeRevision=rev,AfterRevision=Revision(sql),BeforeGlobals=world,AfterGlobals=World(sql),BeforeDocuments=docs,AfterDocuments=Docs(sql),BeforeActive=beforeActive,Active=f.Store.ActiveSwitch(s.Selected),Frames=frames});
            }
            await Step("learn",29,Learn(),[29,19]);
            await Step("select",1421,Body(38,38,49,65535),[1421,488]);
            await Step("bind-bag",1421,Body(38,12,0,9),[1421,488]);
            await Step("bind-worn",1421,Body(38,14,3,14),[1421,488]);
            if(f.Store.ActiveSwitch(s.Selected).Parts.Length!=2)throw new InvalidDataException("Actual source two active parts");
            await Step("wrong-template",18,Delete(9,starter+1),[18],false);
            await Step("bound-sql-failure",18,Delete(9,starter),[18],false,true);
            await Step("unrelated-tool",18,Delete(65,6002),[18,13]);
            if(f.Store.ActiveSwitch(s.Selected).Parts.Length!=2)throw new InvalidDataException("Unrelated source deletion cannot alter binding");
            await Step("bound-fresh-after-hidden-change",18,Delete(9,starter),[18,13,1360],stale:true);
            var active=f.Store.ActiveSwitch(s.Selected);
            if(active.Skill!=38||active.Parts.Length!=1||active.Parts[0].Target!=14||SkillSwitchCN.Read(s.Selected)?.Parts.Length!=1)throw new InvalidDataException("Original deletion prunes only removed bag reference");
            await Step("repeat-delete",18,Delete(9,starter),[18],false);
            await Step("cannot-rebind-missing",1421,Body(38,12,0,9),[1421,1361,488,488],false);
            var final=Physical(sql,f.Row.Id);var finalWorld=World(sql);var finalRev=Revision(sql);var finalDocs=Docs(sql);
            s.Stream=null;unregister.Invoke(game,[s]);
            var reopened=new CharStore(f.Config,log,directory);var reGame=new GameServer(f.Config,reopened,log,new AuthPending());
            using var rewire=new MemoryStream();var re=Session(reopened,f.Row,rewire);byte[][] reselected;
            try{await Call(reGame,re,rewire,4,SelectBody(re,f.Row.Id));reselected=await Frames(rewire);var view=reopened.ActiveSwitch(re.Selected);if(view.Skill!=38||view.Parts.Length!=1||view.Parts[0].Target!=14)throw new InvalidDataException("Original persisted deleted binding relogin");}
            finally{re.Stream=null;unregister.Invoke(reGame,[re]);}
            normal=new{Now=now,PhysicalBefore=seed,Sibling=siblingSeed,BeforeGlobals=seedWorld,BeforeRevision=seedRevision,BeforeDocuments=seedDocs,SelectionFrames=selected,Steps=steps,Final=final,FinalWorld=finalWorld,FinalRevision=finalRev,FinalDocuments=finalDocs,RejoinFrames=reselected,RejoinPhysical=Physical(sql,f.Row.Id),RejoinGlobals=World(sql),RejoinRevision=Revision(sql),RejoinDocuments=Docs(sql)};
        }
        finally{s.Stream=null;unregister.Invoke(game,[s]);}
        var faults=new List<object>();
        foreach(int failAt in Enumerable.Range(0,4))
        {
            f=await Prepare();sql=Environment.GetEnvironmentVariable("CN100_PREVIEW_CONNECTION")!;
            var fixtureGame=new GameServer(f.Config,f.Store,log,new AuthPending());
            using var fixtureWire=new MemoryStream();var live=Session(f.Store,f.Row,fixtureWire);
            try
            {
                await Call(fixtureGame,live,fixtureWire,4,SelectBody(live,f.Row.Id));_=await Frames(fixtureWire);
                await Setup(fixtureGame,live,fixtureWire);
                byte[] body=Delete(9,starter);
                var before=Physical(sql,f.Row.Id);var sib=Physical(sql,f.Sibling.Id);var world=World(sql);var rev=Revision(sql);var docs=Docs(sql);var selectedBefore=live.Selected;
                using var faultWire=new FaultStream(failAt);live.Stream=faultWire;var attempts=new List<object>();var frames=new List<byte[]>();
                faultWire.BeforeWrite=packet=>{
                    attempts.Add(new{Frame=packet,Role=Physical(sql,f.Row.Id),Sibling=Physical(sql,f.Sibling.Id),Globals=World(sql),Revision=Revision(sql),Documents=Docs(sql),Selected=live.Selected});
                    if(faultWire.Attempts!=failAt)frames.Add(packet);
                };
                bool failed=false;try{await Call(fixtureGame,live,faultWire,18,body);}catch(IOException)when(failAt>0){failed=true;}
                if(failAt>0){if(!failed||!live.TransportFailed||attempts.Count!=failAt||frames.Count!=failAt-1)throw new InvalidDataException("Original actual C18 wrapper failed prefix");}
                else{var recorded=await Frames(faultWire);if(!recorded.Select(Op).SequenceEqual(new ushort[]{18,13,1360})||!recorded.Zip(frames).All(p=>p.First.SequenceEqual(p.Second)))throw new InvalidDataException("Original full wrapper normal delta");}
                faults.Add(new{Opcode=18,Body=body,FailAt=failAt,Now=DateTimeOffset.UtcNow.ToUnixTimeSeconds(),PhysicalBefore=before,Sibling=sib,BeforeGlobals=world,BeforeRevision=rev,BeforeDocuments=docs,SelectedBefore=selectedBefore,Token=selectedBefore.FixedMaterialRevision,SelectedAfter=live.Selected,Attempts=attempts,Frames=frames,TransportFailed=live.TransportFailed,Final=Physical(sql,f.Row.Id),FinalSibling=Physical(sql,f.Sibling.Id),FinalGlobals=World(sql),FinalRevision=Revision(sql),FinalDocuments=Docs(sql)});
            }
            finally{live.Stream=null;unregister.Invoke(fixtureGame,[live]);}
        }
        File.WriteAllText(output,JsonSerializer.Serialize(new{SourceCommit,RustCommit=rustCommit,Account=account,Normal=normal,Faults=faults}));
        Console.WriteLine($"CSHARP_SWITCH_DELETE_PASS commands={steps.Count} actual-N1360=1 faults={faults.Count-1} actual-C18-wrapper=true");
    }
}
