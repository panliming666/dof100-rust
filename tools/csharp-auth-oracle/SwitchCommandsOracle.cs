using System.Reflection;
using System.Text.Json;
using System.Text.Json.Nodes;
using System.Text.RegularExpressions;
using FreshRoot;
using MySqlConnector;

internal static class NativeSwitchCommandsOracle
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
        var directory=Path.Combine(Path.GetDirectoryName(output)!,"switch-commands");
        var log=new FileLog(Path.Combine(Path.GetDirectoryName(output)!,"switch-commands-source-log"));
        var config=new AppConfig();CharStore.InitializeMySql(config);
        var initial=new CharStore(config,log,Path.Combine(Path.GetDirectoryName(output)!,"switch-commands-source"));
        if(initial.Counts()!=(0,0)||!initial.CreateAccount("switch_account",FixtureCredentials.LoginSecret))throw new InvalidOperationException("Source account fixture");
        var prototype=initial.CreateCharacter("switch_account","SwitchTest",0,0,0)!;
        var account=Json(options.ConnectionString,"SELECT snapshot_json FROM cn100_accounts WHERE account_id='switch_account'");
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
            await (Task)dispatch.Invoke(game,[wire,session,"switch-commands",op,body])!;
            await (Task)appearance.Invoke(game,[wire,session,op,body])!;
        }
        GameSession Session(CharStore store,CharRow row,MemoryStream wire)=>new(){Authed=true,Account=row.AccountId,Roster=store.ListCharacters(row.AccountId),Phase="Roster",Stream=wire,GamePort=10019,Perks=SoloPerks.Legacy,IsLoopback=true};
        byte[] SelectBody(GameSession session,int id)=>BitConverter.GetBytes(checked((ushort)session.Roster.FindIndex(r=>r.Id==id)));
        object[] cases=new object[2];
        for(int fixtureIndex=0;fixtureIndex<cases.Length;fixtureIndex++)
        {
            var fixture=NativeGameOracle.PreviewStore(options.ConnectionString,log,directory);
            string sql=Environment.GetEnvironmentVariable("CN100_PREVIEW_CONNECTION")!;
            var row=NativeSkillSwitchOracle.Seed(fixture.Store,prototype,fixtureIndex==0?0:10);
            var sibling=fixture.Store.CreateCharacter(row.AccountId,"SwitchOther",1,1,0)!;
            CharRow SetCube(int id,long amount){
                var r=fixture.Store.FindCharacter(id)!;var root=JsonNode.Parse(r.StateJson)!.AsObject();
                var bag=CharStore.GetInventory(r).Where(x=>x.ItemId!=3037).Select(x=>new long[]{x.Slot,x.ItemId,x.Count}).ToList();
                if(amount>0)bag.Add([367,3037,amount]);
                root["inventory"]=JsonSerializer.SerializeToNode(bag.OrderBy(x=>x[0]));
                return (CharRow)(commit.Invoke(fixture.Store,[r,root.ToJsonString(),r.Level])??throw new InvalidDataException("Source shared cube setup"));
            }
            if(fixtureIndex==0)row=SetCube(row.Id,60);
            // The original first Lv100 login persists random Arad daily
            // attributes. Retain that actual source state as the fixture
            // baseline so the next C4 on both servers uses the same already
            // saved account data; never mask or rewrite random fields.
            var warmGame=new GameServer(fixture.Config,fixture.Store,log,new AuthPending());
            using(var warmWire=new MemoryStream()){
                var warm=Session(fixture.Store,row,warmWire);
                try{await Call(warmGame,warm,warmWire,4,SelectBody(warm,row.Id));if(warm.Phase!="Town")throw new InvalidDataException("Actual source initial random account state");_=await Frames(warmWire);}
                finally{warm.Stream=null;unregister.Invoke(warmGame,[warm]);}
            }
            row=fixture.Store.FindCharacter(row.Id)!;
            var seed=Physical(sql,row.Id);var siblingSeed=Physical(sql,sibling.Id);var seedWorld=World(sql);var seedRevision=Revision(sql);var seedDocs=Docs(sql);
            long now=DateTimeOffset.UtcNow.ToUnixTimeSeconds();
            var game=new GameServer(fixture.Config,fixture.Store,log,new AuthPending());
            using var wire=new MemoryStream();var s=Session(fixture.Store,row,wire);var steps=new List<object>();
            try
            {
                await Call(game,s,wire,4,SelectBody(s,row.Id));var selected=await Frames(wire);
                if(s.Phase!="Town")throw new InvalidDataException("Actual source C4");
                async Task Step(string name,byte[] body,bool success,bool fault=false,bool stale=false)
                {
                    if(stale){_=SetCube(sibling.Id,90);_=SetCube(sibling.Id,60);}
                    var before=Physical(sql,row.Id);var siblingBefore=Physical(sql,sibling.Id);var rev=Revision(sql);var world=World(sql);var docs=Docs(sql);
                    if(fault)Sql(sql,"CREATE TRIGGER switch_commands_fault BEFORE UPDATE ON cn100_characters FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='switch save failed'");
                    byte[][] frames;
                    try{await Call(game,s,wire,1421,body);frames=await Frames(wire);}
                    finally{if(fault)Sql(sql,"DROP TRIGGER switch_commands_fault");}
                    if(frames.Length!=(success?2:4) || frames[0][0]!=1 || Op(frames[0])!=1421 || (frames[0][16]==1)!=success)
                        throw new InvalidDataException($"Original source C1421 {name}: "+string.Join(",",frames.Select(f=>$"{f[0]}/{Op(f)}/{Convert.ToHexString(f.AsSpan(16))}")));
                    if(!success && (Op(frames[1])!=1361||Op(frames[2])!=488||Op(frames[3])!=488))
                        throw new InvalidDataException("Incorrect original rejection restore "+name);
                    steps.Add(new{Name=name,Body=body,Success=success,Fault=fault,Stale=stale,BeforeRole=before,AfterRole=Physical(sql,row.Id),BeforeSibling=siblingBefore,AfterSibling=Physical(sql,sibling.Id),BeforeGlobals=world,AfterGlobals=World(sql),BeforeRevision=rev,AfterRevision=Revision(sql),BeforeDocuments=docs,AfterDocuments=Docs(sql),Active=fixture.Store.ActiveSwitch(s.Selected),Frames=frames});
                }
                if(fixtureIndex==0)
                {
                    await Step("invalid-length",[],false);
                    await Step("part-before-selection",Body(38,12,0,9),false);
                    await Step("wrong-skill",Body(65535,38,49,65535),false);
                    await Step("select",Body(38,38,49,65535),true);
                    await Step("select-repeat",Body(38,38,49,65535),true);
                    await Step("bad-select-list",Body(38,38,0,9),false);
                    await Step("bad-target",Body(38,11,49,65535),false);
                    await Step("bad-list",Body(38,12,49,9),false);
                    await Step("wrong-part",Body(38,12,0,10),false);
                    await Step("first-part-sql-failure",Body(38,12,0,9),false,fault:true);
                    var targets=Enumerable.Range(0,11).Concat(Enumerable.Range(12,12)).Append(25).Append(26).ToArray();
                    foreach(var target in targets){
                        byte list=target<=10?(byte)1:target==26?(byte)7:(byte)0;
                        ushort slot=target<=10?(ushort)target:target==26?(ushort)0:(ushort)(9+Array.IndexOf(targets.Where(t=>t is >=12 and <=25).ToArray(),target));
                        await Step($"register-bag-{target}",Body(38,(byte)target,list,slot),true);
                    }
                    if(fixture.Store.ActiveSwitch(s.Selected).Parts.Length!=25)throw new InvalidDataException("Original source 25 part registration");
                    foreach(var target in targets)
                        await Step($"register-worn-{target}",Body(38,(byte)target,3,(ushort)target),true);
                    await Step("wrong-worn-index",Body(38,12,3,13),false);
                    await Step("remove-selection-keep-parts",Body(0,38,49,65535),true);
                    await Step("cannot-register-zero",Body(0,12,3,12),false);
                    await Step("remove-part-with-zero",Body(0,12,49,65535),true);
                    await Step("reselect",Body(38,38,49,65535),true);
                    await Step("restore-weapon",Body(38,12,3,12),true);
                    await Step("same-value-stale-noop",Body(38,12,3,12),true,stale:true);
                    await Step("same-value-stale-write",Body(38,12,49,65535),false);
                }
                else
                {
                    await Step("malformed-saved-loadout",Body(38,38,49,65535),false);
                    await Step("malformed-precedence-wrong-skill",Body(65535,38,49,65535),false);
                }
                var final=Physical(sql,row.Id);var finalWorld=World(sql);var finalRevision=Revision(sql);var finalDocs=Docs(sql);
                s.Stream=null;unregister.Invoke(game,[s]);
                var reStore=new CharStore(fixture.Config,log,directory);var reGame=new GameServer(fixture.Config,reStore,log,new AuthPending());
                using var rewire=new MemoryStream();var re=Session(reStore,row,rewire);byte[][] reselected;byte[][] retry=Array.Empty<byte[]>();
                try{
                    await Call(reGame,re,rewire,4,SelectBody(re,row.Id));reselected=await Frames(rewire);
                    if(fixtureIndex==0){
                        if(reStore.ActiveSwitch(re.Selected).Parts.Length!=25)throw new InvalidDataException("Source persisted 25 parts");
                        await Call(reGame,re,rewire,1421,Body(38,12,49,65535));retry=await Frames(rewire);
                        if(retry.Length!=2||retry[0][16]!=1||reStore.ActiveSwitch(re.Selected).Parts.Length!=24)throw new InvalidDataException("Source fresh authority retry");
                    }
                }finally{re.Stream=null;unregister.Invoke(reGame,[re]);}
                cases[fixtureIndex]=new{Now=now,PhysicalBefore=seed,Sibling=siblingSeed,BeforeGlobals=seedWorld,BeforeRevision=seedRevision,BeforeDocuments=seedDocs,SelectionFrames=selected,Steps=steps,Final=final,FinalWorld=finalWorld,FinalRevision=finalRevision,FinalDocuments=finalDocs,RejoinFrames=reselected,RetryFrames=retry,RejoinPhysical=Physical(sql,row.Id),RejoinDocuments=Docs(sql),RejoinGlobals=World(sql),RejoinRevision=Revision(sql)};
            }
            finally{s.Stream=null;unregister.Invoke(game,[s]);}
        }
        var faultCases=new List<object>();
        var core=typeof(GameServer).GetMethod("DispatchCoreAsync",Private)!;
        var register=typeof(GameServer).GetMethod("RegisterOnline",Private)!;
        foreach(var spec in new (string Name,int Variant,byte[] Body,int Packets,bool SqlFault)[]{
            ("select-commit",0,Body(38,38,49,65535),2,false),
            ("register-commit",1,Body(38,12,0,9),2,false),
            ("no-op",1,Body(38,38,49,65535),2,false),
            ("invalid-length",0,[],4,false),
            ("sql-fault",0,Body(38,38,49,65535),4,true)
        })
        for(int failAt=0;failAt<=spec.Packets;failAt++)
        {
            var fixture=NativeGameOracle.PreviewStore(options.ConnectionString,log,directory);
            string sql=Environment.GetEnvironmentVariable("CN100_PREVIEW_CONNECTION")!;
            var row=NativeSkillSwitchOracle.Seed(fixture.Store,prototype,spec.Variant);
            var sibling=fixture.Store.CreateCharacter(row.AccountId,"SwitchOther",1,1,0)!;
            row=fixture.Store.FindCharacter(row.Id)!;
            var seed=Physical(sql,row.Id);var siblingSeed=Physical(sql,sibling.Id);var seedWorld=World(sql);var seedRevision=Revision(sql);var seedDocs=Docs(sql);
            long now=DateTimeOffset.UtcNow.ToUnixTimeSeconds();
            using var stream=new FaultStream(failAt);
            var s=new GameSession{Authed=true,Account=row.AccountId,Roster=fixture.Store.ListCharacters(row.AccountId),Selected=row,Phase="Town",Stream=stream,GamePort=10019,Perks=SoloPerks.Legacy,IsLoopback=true};
            var game=new GameServer(fixture.Config,fixture.Store,log,new AuthPending());
            register.Invoke(game,[s]);
            var attempts=new List<object>();var frames=new List<byte[]>();
            stream.BeforeWrite=packet=>{
                attempts.Add(new{Frame=packet,Role=Physical(sql,row.Id),Sibling=Physical(sql,sibling.Id),Globals=World(sql),Revision=Revision(sql),Documents=Docs(sql),Selected=s.Selected});
                if(stream.Attempts!=failAt)frames.Add(packet);
            };
            bool sendFailed=false;
            if(spec.SqlFault)Sql(sql,"CREATE TRIGGER switch_commands_fault BEFORE UPDATE ON cn100_characters FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='switch send SQL failure'");
            try{
                var args=new object?[core.GetParameters().Length];args[0]=stream;args[1]=s;args[2]="switch-fault-fixture";args[3]=(ushort)1421;args[4]=spec.Body;
                await (Task)core.Invoke(game,args)!;
            }catch(IOException) when(failAt>0){sendFailed=true;}
            finally{
                if(spec.SqlFault)Sql(sql,"DROP TRIGGER switch_commands_fault");
                s.Stream=null;unregister.Invoke(game,[s]);
            }
            if(failAt>0)
            {
                if(!sendFailed||!s.TransportFailed||attempts.Count!=failAt||frames.Count!=failAt-1)
                    throw new InvalidDataException("Original actual writer prefix "+spec.Name);
            }
            else
            {
                var recorded=await Frames(stream);
                if(recorded.Length!=spec.Packets||!recorded.Zip(frames).All(p=>p.First.SequenceEqual(p.Second)))
                    throw new InvalidDataException("Original actual writer normal "+spec.Name);
            }
            faultCases.Add(new{Name=spec.Name,Body=spec.Body,SqlFault=spec.SqlFault,FailAt=failAt,Now=now,PhysicalBefore=seed,Sibling=siblingSeed,BeforeGlobals=seedWorld,BeforeRevision=seedRevision,BeforeDocuments=seedDocs,SelectedBefore=row,SelectedAfter=s.Selected,Token=row.FixedMaterialRevision,Attempts=attempts,Frames=frames,TransportFailed=s.TransportFailed,Final=Physical(sql,row.Id),FinalSibling=Physical(sql,sibling.Id),FinalWorld=World(sql),FinalRevision=Revision(sql),FinalDocuments=Docs(sql)});
        }
        File.WriteAllText(output,JsonSerializer.Serialize(new{SourceCommit,RustCommit=rustCommit,Account=account,Cases=cases,FaultCases=faultCases}));
        Console.WriteLine($"CSHARP_SWITCH_FAULT_PASS cases={faultCases.Count} failures={faultCases.Count-5} every-original-send=true actual-core=true");

        Console.WriteLine("CSHARP_SWITCH_COMMANDS_PASS cases=2 targets=25 bag+worn=actual stale-noop=actual stale-write=actual sql-failure=actual retries=actual");
    }
}
