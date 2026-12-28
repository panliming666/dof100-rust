using System.Reflection;
using System.Text.Json;
using System.Text.Json.Nodes;
using System.Text.RegularExpressions;
using FreshRoot;
using MySqlConnector;

internal static class NativeCareerPreviewReturnOracle
{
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
    private static object Runtime(GameSession s)=>new{s.Phase,s.Town,s.Area,s.X,s.Y,s.Dir,s.PreDungeonTown,s.PreDungeonArea,s.PreDungeonX,s.PreDungeonY,s.PreDungeonDir,s.DungeonId,s.MapId,s.DungeonDifficulty,s.NeedTownAvatarResend,s.TownAvatarRefreshPending,s.BackpackInitSent,s.PlayerDead,AcceptedQuests=s.AcceptedQuests.ToArray()};
    private static byte[] Move(int x,int y,byte dir=5){byte[] b=new byte[7];BitConverter.GetBytes((ushort)x).CopyTo(b,0);BitConverter.GetBytes((ushort)y).CopyTo(b,2);b[4]=dir;return b;}
    private static byte[] Area(uint town,int x,int y){byte[] b=new byte[20];BitConverter.GetBytes(town).CopyTo(b,0);b[4]=0;BitConverter.GetBytes((ushort)x).CopyTo(b,5);BitConverter.GetBytes((ushort)y).CopyTo(b,7);b[9]=5;return b;}
    private static ushort Op(byte[] f)=>BitConverter.ToUInt16(f,1);
    internal static async Task Run(string outputFile)
    {
        var options=new MySqlConnectionStringBuilder(Environment.GetEnvironmentVariable("CN100_MYSQL_CONNECTION"));
        if(options.Server!="127.0.0.1"||options.Port!=33360||options.UserID!="cn100_audit"||!Regex.IsMatch(options.Database,"^dnf100_game_source_[0-9]+$")||string.IsNullOrEmpty(options.Password))throw new InvalidOperationException("Dedicated source fixture required");
        if(Environment.GetEnvironmentVariable("SOURCE_COMMIT")!=SourceCommit)throw new InvalidOperationException("Wrong CSharp revision");
        var rustCommit=Environment.GetEnvironmentVariable("RUST_COMMIT")??"";if(!Regex.IsMatch(rustCommit,"^[0-9a-f]{40}$"))throw new InvalidOperationException("Wrong Rust revision");
        var output=Path.GetFullPath(outputFile);Directory.CreateDirectory(Path.GetDirectoryName(output)!);
        var directory=Path.Combine(Path.GetDirectoryName(output)!,"career-preview-return");
        var log=new FileLog(Path.Combine(Path.GetDirectoryName(output)!,"career-preview-return-source-log"));
        var config=new AppConfig();CharStore.InitializeMySql(config);
        var initial=new CharStore(config,log,Path.Combine(Path.GetDirectoryName(output)!,"career-preview-return-source"));
        if(initial.Counts()!=(0,0)||!initial.CreateAccount("preview_account",FixtureCredentials.LoginSecret))throw new InvalidOperationException("Source account fixture");
        var prototype=initial.CreateCharacter("preview_account","PreviewTest",0,0,0)!;
        var account=Json(options.ConnectionString,"SELECT snapshot_json FROM cn100_accounts WHERE account_id='preview_account'");
        var dispatch=typeof(GameServer).GetMethod("DispatchAsync",Private)!;
        var pre=typeof(GameServer).GetMethod("HandleCareerPreviewAsync",Private)!;
        var appearance=typeof(GameServer).GetMethod("CompleteInitialTownAppearanceAsync",Private)!;
        var daily=typeof(GameServer).GetMethod("RefreshDailyFatigueAsync",Private)!;
        var reconcile=typeof(GameServer).GetMethod("ReconcileTicketProjectionAsync",Private)!;
        var unregister=typeof(GameServer).GetMethod("UnregisterOnline",Private)!;
        var current=typeof(GameServer).GetMethod("CurrentPlayer",Private)!;
        GameSession Session(CharStore store,CharRow row,MemoryStream wire)=>new(){Authed=true,Account=row.AccountId,Roster=store.ListCharacters(row.AccountId),Phase="Roster",Stream=wire,GamePort=10019,Perks=SoloPerks.Legacy,IsLoopback=true};
        async Task Call(GameServer game,GameSession session,MemoryStream wire,ushort opcode,byte[] body)
        {
            // Source socket runs the completion ticket projection before dispatch
            // even on a zero-body C1715. Include the real original pre-hook.
            await (Task)daily.Invoke(game,[wire,session])!;
            await (Task)reconcile.Invoke(game,[wire,session,opcode])!;
            await (Task)dispatch.Invoke(game,[wire,session,"career-preview-return",opcode,body])!;
            // This is the original socket's post-dispatch avatar readiness.
            // No peers are present for its source town-presence fanout.
            await (Task)appearance.Invoke(game,[wire,session,opcode,body])!;
        }
        byte[] SelectBody(GameSession session,int id)=>BitConverter.GetBytes(checked((ushort)session.Roster.FindIndex(r=>r.Id==id)));
        byte[] selector=BitConverter.GetBytes(7142u), entry=[..selector,0,127,255];
        object publicCase,retiredCase;var wrongMap=new List<object>();

        // Legal source Town39 requires quest3156; Town38 is privilege-only and
        // is not a persistable public-resume destination.
        {
            var fixture=NativeGameOracle.PreviewStore(options.ConnectionString,log,directory);
            string sql=Environment.GetEnvironmentVariable("CN100_PREVIEW_CONNECTION")!;
            var row=NativeSwitchLoadingOracle.Seed(fixture.Store,prototype,2);
            var state=JsonNode.Parse(row.StateJson)!.AsObject();
            state["completed_quests"]=JsonSerializer.SerializeToNode(CharStore.GetCompletedQuests(row).Append(3156u).Distinct().ToArray());
            var commit=typeof(CharStore).GetMethod("CommitCharacterState",Private,null,[typeof(CharRow),typeof(string),typeof(int)],null)!;
            row=(CharRow)(commit.Invoke(fixture.Store,[row,state.ToJsonString(),row.Level])??throw new InvalidDataException("Legal source public-town role"));
            var sibling=fixture.Store.CreateCharacter(row.AccountId,"PvSibling",1,1,0)!;
            var seed=Physical(sql,row.Id);var siblingSeed=Physical(sql,sibling.Id);var seedWorld=World(sql);var seedRevision=Revision(sql);var seedDocs=Docs(sql);
            long now=DateTimeOffset.UtcNow.ToUnixTimeSeconds();
            var game=new GameServer(fixture.Config,fixture.Store,log,new AuthPending());
            using var wire=new MemoryStream();var session=Session(fixture.Store,row,wire);var steps=new List<object>();
            try
            {
                await Call(game,session,wire,4,SelectBody(session,row.Id));var selected=await Frames(wire);
                if(session.Phase!="Town"||fixture.Store.ActiveSwitch(session.Selected).Parts.Length==0)throw new InvalidDataException("Actual source nonempty switch");
                async Task Step(ushort op,byte[] body,bool setup=false)
                {
                    var before=Physical(sql,row.Id);var revision=Revision(sql);var world=World(sql);var docs=Docs(sql);var sib=Physical(sql,sibling.Id);var runtime=Runtime(session);
                    await Call(game,session,wire,op,body);
                    steps.Add(new{Opcode=op,Body=body,Setup=setup,BeforeRuntime=runtime,Runtime=Runtime(session),BeforeRole=before,AfterRole=Physical(sql,row.Id),BeforeSibling=sib,AfterSibling=Physical(sql,sibling.Id),BeforeGlobals=world,AfterGlobals=World(sql),BeforeRevision=revision,AfterRevision=Revision(sql),BeforeDocuments=docs,AfterDocuments=Docs(sql),Frames=await Frames(wire)});
                }
                await Step(1715,[],true);
                await Step(1715,[0,0,0,0,0,0,0,0,0,0,0,0,0,12,34,56],true);
                if(session.Town==38&&session.Area==1)
                {
                    await Step(35,Move(session.X,session.Y),true);
                    await Step(36,Area(38,622,196),true);
                }
                if(session.Town==38)await Step(36,Area(39,600,220),true);
                if(session.Town!=39||session.Area!=0)throw new InvalidDataException("Actual public town39");
                await Step(35,Move(650,220),true);
                if(!new TownResume(session.Town,session.Area,session.X,session.Y,session.Dir).Allowed(session.Selected))throw new InvalidDataException("Valid public street");
                var beforeEntry=Revision(sql);
                await Step(15,selector);await Step(16,entry);
                if(session.DungeonId!=7142||session.MapId!=76032||session.Phase!="DungeonSelect"||Revision(sql)!=beforeEntry+1)throw new InvalidDataException("Original public save before C16");
                // Direct source state guard only: a legal C16 cannot produce a
                // different room. Do not pretend an arbitrary map is admitted.
                uint realMap=session.MapId;session.MapId=12345;
                foreach(var pair in new (ushort Op,byte[] Body)[]{(37,[]),(191,[12,34])})
                {
                    var before=Physical(sql,row.Id);var revision=Revision(sql);var docs=Docs(sql);
                    var handled=await (Task<bool>)pre.Invoke(game,[wire,session,pair.Op,pair.Body])!;
                    wrongMap.Add(new{Opcode=pair.Op,Body=pair.Body,Handled=handled,Current=(bool)current.Invoke(game,[session])!,Map=session.MapId,Phase=session.Phase,Dungeon=session.DungeonId,Id=row.Id,Frames=await Frames(wire),Before=before,After=Physical(sql,row.Id),BeforeRevision=revision,AfterRevision=Revision(sql),BeforeDocuments=docs,AfterDocuments=Docs(sql)});
                }
                session.MapId=realMap;
                await Step(37,[255,1,2]);await Step(37,[]);await Step(191,[42,17,99]);
                foreach(ushort opcode in new ushort[]{38,39,41,46,682})await Step(opcode,[1,2,3,4]);
                await Step(28,[0,0,1,255,255,255,255,0]);await Step(29,[0,1,179,0,0,1,0]);await Step(331,[2,5,0,2,1,4,174,0,1,8]);await Step(483,[0,0]);
                await Step(44,[..BitConverter.GetBytes((ushort)65),0,..BitConverter.GetBytes(777u),..BitConverter.GetBytes(490703887u),0,0,0,0]);
                await Step(42,[255,0,1]);
                if(session.Phase!="Town"||session.Town!=39||session.Area!=0||session.X!=650||session.Y!=220||session.DungeonId!=0||session.MapId!=0||!session.NeedTownAvatarResend||!session.TownAvatarRefreshPending)throw new InvalidDataException("Actual source C42 public return");
                var final=Physical(sql,row.Id);var finalWorld=World(sql);var finalRevision=Revision(sql);var finalDocs=Docs(sql);
                session.Stream=null;unregister.Invoke(game,[session]);
                var reStore=new CharStore(fixture.Config,log,directory);var reGame=new GameServer(fixture.Config,reStore,log,new AuthPending());
                using var rewire=new MemoryStream();var re=Session(reStore,row,rewire);
                byte[][] reselected;JsonElement rePhysical;object[] reDocs;object abrupt;
                try
                {
                    await Call(reGame,re,rewire,4,SelectBody(re,row.Id));reselected=await Frames(rewire);if(re.Phase!="Town"||reStore.ActiveSwitch(re.Selected).Parts.Length==0)throw new InvalidDataException("Actual persisted source nonempty switch relogin");
                    rePhysical=Physical(sql,row.Id);reDocs=Docs(sql);
                    var abruptSteps=new List<object>();
                    foreach(var pair in new (ushort Op,byte[] Body)[]{(16,entry),(37,[]),(191,[42,17,99]),(38,[1,2,3,4]),(39,[1,2,3,4]),(46,[1,2,3,4])})
                    {
                        var before=Physical(sql,row.Id);var siblingBefore=Physical(sql,sibling.Id);var rev=Revision(sql);var world=World(sql);var docs=Docs(sql);
                        await Call(reGame,re,rewire,pair.Op,pair.Body);
                        abruptSteps.Add(new{Opcode=pair.Op,Body=pair.Body,BeforeRole=before,AfterRole=Physical(sql,row.Id),BeforeSibling=siblingBefore,AfterSibling=Physical(sql,sibling.Id),BeforeGlobals=world,AfterGlobals=World(sql),BeforeRevision=rev,AfterRevision=Revision(sql),BeforeDocuments=docs,AfterDocuments=Docs(sql),Frames=await Frames(rewire)});
                    }
                    if(re.Phase!="Dungeon"||re.DungeonId!=7142||re.MapId!=76032)throw new InvalidDataException("Disconnect while in live source preview, not after C42");
                    var beforeClose=Physical(sql,row.Id);var beforeCloseRevision=Revision(sql);var beforeCloseWorld=World(sql);var beforeCloseDocs=Docs(sql);
                    // Run the original source socket finally path for this solo
                    // interrupted preview, deliberately without C42/C7.
                    typeof(GameServer).GetMethod("RememberPublicTown",Private)!.Invoke(reGame,[re]);
                    await (Task)typeof(GameServer).GetMethod("RecordFestivalTimeAsync",Private)!.Invoke(reGame,[re,true,false])!;
                    await (Task)typeof(GameServer).GetMethod("ClearPlayerTradeAsync",Private)!.Invoke(reGame,[re])!;
                    await (Task)typeof(GameServer).GetMethod("LeaveFreeDuelAsync",Private)!.Invoke(reGame,[re])!;
                    await (Task)typeof(GameServer).GetMethod("TryIssueDamagedCompassMailAsync",Private)!.Invoke(reGame,[re])!;
                    re.Stream=null;
                    await (Task)typeof(GameServer).GetMethod("ClearPartyOnDisconnectAsync",Private)!.Invoke(reGame,[re])!;
                    var removed=(IEnumerable<int>)unregister.Invoke(reGame,[re])!;
                    foreach(var id in removed)await (Task)typeof(GameServer).GetMethod("RefreshFriendPresenceAsync",Private)!.Invoke(reGame,[id])!;
                    await (Task)typeof(GameServer).GetMethod("SyncTownPresenceAsync",Private)!.Invoke(reGame,[re,(ushort)0,Array.Empty<byte>(),true])!;
                    var afterClose=Physical(sql,row.Id);var afterCloseRevision=Revision(sql);var afterCloseWorld=World(sql);var afterCloseDocs=Docs(sql);
                    var restartStore=new CharStore(fixture.Config,log,directory);var restartGame=new GameServer(fixture.Config,restartStore,log,new AuthPending());
                    using var restartWire=new MemoryStream();var restart=Session(restartStore,row,restartWire);
                    try
                    {
                        await Call(restartGame,restart,restartWire,4,SelectBody(restart,row.Id));
                        if(restart.Phase!="Town"||restart.DungeonId!=0||restartStore.ActiveSwitch(restart.Selected).Parts.Length==0)throw new InvalidDataException("Real source interrupted preview restart");
                        abrupt=new{Steps=abruptSteps,BeforeClose=beforeClose,AfterClose=afterClose,BeforeCloseRevision=beforeCloseRevision,AfterCloseRevision=afterCloseRevision,BeforeCloseWorld=beforeCloseWorld,AfterCloseWorld=afterCloseWorld,BeforeCloseDocs=beforeCloseDocs,AfterCloseDocs=afterCloseDocs,RestartFrames=await Frames(restartWire),RestartPhysical=Physical(sql,row.Id),RestartDocs=Docs(sql),RestartRevision=Revision(sql),RestartWorld=World(sql)};
                    }
                    finally{restart.Stream=null;unregister.Invoke(restartGame,[restart]);}
                }
                finally{re.Stream=null;unregister.Invoke(reGame,[re]);}
                publicCase=new{Now=now,PhysicalBefore=seed,Sibling=siblingSeed,BeforeGlobals=seedWorld,BeforeRevision=seedRevision,BeforeDocuments=seedDocs,SelectionFrames=selected,Steps=steps,Final=final,FinalWorld=finalWorld,FinalRevision=finalRevision,FinalDocuments=finalDocs,RejoinFrames=reselected,RejoinPhysical=rePhysical,RejoinDocuments=reDocs,Abrupt=abrupt};
            }
            finally{session.Stream=null;unregister.Invoke(game,[session]);}
        }
        {
            var fixture=NativeGameOracle.PreviewStore(options.ConnectionString,log,directory);
            string sql=Environment.GetEnvironmentVariable("CN100_PREVIEW_CONNECTION")!;
            var row=NativeSwitchLoadingOracle.Seed(fixture.Store,prototype,0);var sibling=fixture.Store.CreateCharacter(row.AccountId,"PvSibling",1,1,0)!;
            var seed=Physical(sql,row.Id);var siblingSeed=Physical(sql,sibling.Id);var seedWorld=World(sql);var seedRevision=Revision(sql);var seedDocs=Docs(sql);long now=DateTimeOffset.UtcNow.ToUnixTimeSeconds();
            var game=new GameServer(fixture.Config,fixture.Store,log,new AuthPending());
            using var oldWire=new MemoryStream();using var newWire=new MemoryStream();var old=Session(fixture.Store,row,oldWire);var live=Session(fixture.Store,row,newWire);
            try
            {
                await Call(game,old,oldWire,4,SelectBody(old,row.Id));var oldSelect=await Frames(oldWire);
                await Call(game,old,oldWire,16,entry);var entryFrames=await Frames(oldWire);
                // Actual old selected session loses its source online registration
                // before a second C4. Its queued local preview commands remain.
                unregister.Invoke(game,[old]);
                await Call(game,live,newWire,4,SelectBody(live,row.Id));var liveSelect=await Frames(newWire);
                if((bool)current.Invoke(game,[old])!||!(bool)current.Invoke(game,[live])!)throw new InvalidDataException("Source retired/current ownership");
                var steps=new List<object>();
                foreach(var pair in new (ushort Op,byte[] Body)[]{
                    (37,[]),(191,[12,34]),(28,[0,0,1,255,255,255,255,0]),(29,[0,1,179,0,0,1,0]),(331,[2,5,0,2,1,4,174,0,1,8]),(483,[0,0]),
                    (31,[31,0,73,12]),(32,[32,0,73,12]),(44,[..BitConverter.GetBytes((ushort)65),0,..BitConverter.GetBytes(777u),..BitConverter.GetBytes(490703887u),0,0,0,0]),
                    (4,SelectBody(old,sibling.Id)),(15,selector),(16,entry),(42,[255])})
                {
                    var physical=Physical(sql,row.Id);var siblingBefore=Physical(sql,sibling.Id);var rev=Revision(sql);var world=World(sql);var docs=Docs(sql);var runtime=Runtime(old);
                    await Call(game,old,oldWire,pair.Op,pair.Body);
                    if((bool)current.Invoke(game,[old])!||!(bool)current.Invoke(game,[live])!)throw new InvalidDataException("Old preview command did not retain live owner");
                    steps.Add(new{Opcode=pair.Op,Body=pair.Body,BeforeRuntime=runtime,Runtime=Runtime(old),BeforeRole=physical,AfterRole=Physical(sql,row.Id),BeforeSibling=siblingBefore,AfterSibling=Physical(sql,sibling.Id),BeforeGlobals=world,AfterGlobals=World(sql),BeforeRevision=rev,AfterRevision=Revision(sql),BeforeDocuments=docs,AfterDocuments=Docs(sql),Frames=await Frames(oldWire)});
                }
                // Source same-account stale C42 is a local read-only return;
                // it cannot persist or release the actual current owner.
                if(old.Phase!="Town"||old.DungeonId!=0||old.MapId!=0)throw new InvalidDataException("Original old cached local return");
                await Call(game,live,newWire,15,selector);var liveProof=await Frames(newWire);
                if(liveProof.Length!=2)throw new InvalidDataException("Live registered owner still selects preview");
                retiredCase=new{Now=now,PhysicalBefore=seed,Sibling=siblingSeed,BeforeGlobals=seedWorld,BeforeRevision=seedRevision,BeforeDocuments=seedDocs,OldSelection=oldSelect,EntryFrames=entryFrames,LiveSelection=liveSelect,Steps=steps,LiveProof=liveProof};
            }
            finally{old.Stream=null;live.Stream=null;unregister.Invoke(game,[old]);unregister.Invoke(game,[live]);}
        }
        File.WriteAllText(output,JsonSerializer.Serialize(new{SourceCommit,RustCommit=rustCommit,Account=account,Public=publicCase,Retired=retiredCase,WrongMap=wrongMap}));
        Console.WriteLine($"CSHARP_CAREER_PREVIEW_RETURN_PASS public39=actual nonempty-switch=actual wrong-map={wrongMap.Count} retired-owner=actual source-relogin=actual");
    }
}
