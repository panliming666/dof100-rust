using System.Reflection;
using System.Text.Json;
using System.Text.RegularExpressions;
using FreshRoot;
using MySqlConnector;

internal static class NativeCareerPreviewOracle
{
    private const BindingFlags Private=BindingFlags.Instance|BindingFlags.NonPublic;
    private const string SourceCommit="68d38fbd5e2a26e6cbef6a500325a27299ddac1f";
    private static JsonElement SqlJson(string connection,string query)
    {
        using var db=new MySqlConnection(connection);db.Open();
        using var cmd=new MySqlCommand(query,db);
        return JsonSerializer.Deserialize<JsonElement>((string)cmd.ExecuteScalar()!);
    }
    private static long Revision(string connection)
    {
        using var db=new MySqlConnection(connection);db.Open();
        using var cmd=new MySqlCommand("SELECT revision FROM cn100_world WHERE singleton=1",db);
        return Convert.ToInt64(cmd.ExecuteScalar());
    }
    private static JsonElement Physical(string connection,int id)=>SqlJson(connection,$"SELECT snapshot_json FROM cn100_characters WHERE character_id={id}");
    private static JsonElement World(string connection)=>SqlJson(connection,"SELECT globals_json FROM cn100_world WHERE singleton=1");
    private static object[] Documents(string connection)
    {
        using var db=new MySqlConnection(connection);db.Open();
        using var cmd=new MySqlCommand("SELECT document_key,revision,payload FROM cn100_documents ORDER BY document_key",db);
        using var reader=cmd.ExecuteReader();var docs=new List<object>();
        while(reader.Read()){var raw=reader.GetString(2);docs.Add(new{Key=reader.GetString(0),Revision=reader.GetInt64(1),Raw=raw,Payload=JsonSerializer.Deserialize<JsonElement>(raw)});}
        return docs.ToArray();
    }
    private static async Task<byte[][]> Frames(MemoryStream stream)
    {
        stream.Position=0;var frames=new List<byte[]>();
        while(stream.Position<stream.Length)frames.Add(await Wire.ReadServerFrameAsync(stream,CancellationToken.None));
        stream.SetLength(0);stream.Position=0;return frames.ToArray();
    }
    private static byte[] MarketListing(){byte[] body=new byte[40];BitConverter.GetBytes((ushort)9).CopyTo(body,2);BitConverter.GetBytes(20195).CopyTo(body,4);BitConverter.GetBytes(1).CopyTo(body,8);BitConverter.GetBytes(1000).CopyTo(body,12);BitConverter.GetBytes(1234).CopyTo(body,16);BitConverter.GetBytes(1234).CopyTo(body,20);BitConverter.GetBytes(24).CopyTo(body,24);return body;}
    private static byte[] MarketSearch(){byte[] body=new byte[191];body[7]=1;BitConverter.GetBytes(20195).CopyTo(body,10);return body;}
    private static byte[] MarketBrowse(){byte[] body=new byte[185];BitConverter.GetBytes((ushort)50031).CopyTo(body,5);body[7]=8;body[9]=31;body[11]=100;return body;}
    private static string TerraniumPhysical(string connection)
    {
        using var db=new MySqlConnection(connection);db.Open();
        var result=new List<string[]>();
        foreach(var query in new[]{"SELECT snapshot_json FROM cn100_accounts ORDER BY ordinal_value","SELECT snapshot_json FROM cn100_characters ORDER BY ordinal_value","SELECT CONCAT(revision,':',globals_json) FROM cn100_world ORDER BY singleton","SELECT CONCAT(document_key,':',revision,':',payload) FROM cn100_documents ORDER BY document_key"})
        {
            using var cmd=new MySqlCommand(query,db);using var reader=cmd.ExecuteReader();var rows=new List<string>();
            while(reader.Read())rows.Add(reader.GetString(0));result.Add(rows.ToArray());
        }
        return JsonSerializer.Serialize(result);
    }
    private static byte[] TerraniumBuy(uint item,byte mode)
    {
        var body=new List<byte>();Wire.PutU32(body,item);Wire.PutU32(body,1);Wire.PutU32(body,uint.MaxValue);Wire.PutU32(body,609);body.Add(mode);return body.ToArray();
    }
    private static (ushort Opcode,byte[] Body)[] TerraniumRequests()
    {
        var sale=new List<byte>();Wire.PutU32(sale,609);Wire.PutU32(sale,uint.MaxValue);sale.Add(1);sale.Add(0);Wire.PutU16(sale,121);Wire.PutU32(sale,1);Wire.PutU32(sale,244);
        return [(21,TerraniumBuy(10158700,1)),(21,TerraniumBuy(10158700,2)),(21,TerraniumBuy(10158964,0)),(22,sale.ToArray()),(707,BitConverter.GetBytes(609u)),(885,BitConverter.GetBytes(609u))];
    }
    private static object Runtime(GameSession s)=>new{s.Phase,s.Town,s.Area,s.X,s.Y,s.Dir,s.PreDungeonTown,s.PreDungeonArea,s.PreDungeonX,s.PreDungeonY,s.PreDungeonDir,s.DungeonId,s.DungeonDifficulty,s.MapId,s.Room,s.BackpackInitSent,s.PlayerDead,s.NeedTownAvatarResend,s.TownAvatarRefreshPending,s.MaterialRunPaid,s.PetFatiguePaid,s.SettlementStarted,s.SettlementPublished,s.Op31Sent,s.CardScrollReady,s.CardLayoutReady};
    internal static async Task Run(string outputFile)
    {
        var options=new MySqlConnectionStringBuilder(Environment.GetEnvironmentVariable("CN100_MYSQL_CONNECTION"));
        if(options.Server!="127.0.0.1"||options.Port!=33360||options.UserID!="cn100_audit"||!Regex.IsMatch(options.Database,"^dnf100_game_source_[0-9]+$")||string.IsNullOrEmpty(options.Password))throw new InvalidOperationException("Dedicated source fixture required");
        if(Environment.GetEnvironmentVariable("SOURCE_COMMIT")!=SourceCommit)throw new InvalidOperationException("Wrong CSharp commit");
        var rustCommit=Environment.GetEnvironmentVariable("RUST_COMMIT")??"";if(!Regex.IsMatch(rustCommit,"^[0-9a-f]{40}$"))throw new InvalidOperationException("Wrong Rust commit");
        var output=Path.GetFullPath(outputFile);Directory.CreateDirectory(Path.GetDirectoryName(output)!);
        var log=new FileLog(Path.Combine(Path.GetDirectoryName(output)!,"career-preview-source-log"));
        var config=new AppConfig();CharStore.InitializeMySql(config);
        var store=new CharStore(config,log,Path.Combine(Path.GetDirectoryName(output)!,"career-preview-source"));
        if(store.Counts()!=(0,0)||!store.CreateAccount("preview_account",FixtureCredentials.LoginSecret))throw new InvalidOperationException("Source seed");
        var prototype=store.CreateCharacter("preview_account","PreviewTest",0,0,0)!;
        var account=SqlJson(options.ConnectionString,"SELECT snapshot_json FROM cn100_accounts WHERE account_id='preview_account'");
        var dispatch=typeof(GameServer).GetMethod("DispatchAsync",Private)!;
        var unregister=typeof(GameServer).GetMethod("UnregisterOnline",Private)!;
        var predispatch=typeof(GameServer).GetMethod("HandleCareerPreviewAsync",Private)!;
        var cases=new List<object>();var gates=new List<object>();int terraniumChecks=0;
        foreach(int variant in new[]{-1,0,1,3})
        {
            var fixture=NativeGameOracle.PreviewStore(options.ConnectionString,log,Path.Combine(Path.GetDirectoryName(output)!,"career-preview"));
            var preview=Environment.GetEnvironmentVariable("CN100_PREVIEW_CONNECTION")!;
            CharRow row;
            if(variant is -1 or 3)
            {
                row=fixture.Store.FindCharacter(prototype.Id)!;
                var root=System.Text.Json.Nodes.JsonNode.Parse(row.StateJson)!.AsObject();
                root["level"]=100;root["grow_type"]=0x11;root["tutorial_finished"]=true;
                root["exp"]=CharStore.TotalExpForLevel(100);
                root["skills"]=JsonSerializer.SerializeToNode(SkillBranches.Initial(0x11,100,0));
                if(variant==-1)
                {
                    // A genuinely funded, material-bearing role exercises the
                    // original preview guard, not an insufficient-asset fallback.
                    root["gold"]=50_000_000;
                    var bag=CharStore.GetInventory(row).Where(x=>x.Slot is not (121 or 122 or 123)).Select(x=>new long[]{x.Slot,x.ItemId,x.Count}).ToList();
                    bag.Add([121,10158700,80]);bag.Add([122,10312876,10]);bag.Add([123,10158964,5]);
                    root["inventory"]=JsonSerializer.SerializeToNode(bag.OrderBy(x=>x[0]));
                }
                var commit=typeof(CharStore).GetMethod("CommitCharacterState",Private,null,[typeof(CharRow),typeof(string),typeof(int)],null)!;
                row=(CharRow)(commit.Invoke(fixture.Store,[row,root.ToJsonString(),100])??throw new InvalidDataException("Ordinary successful role seed"));
            }
            else row=NativeSwitchLoadingOracle.Seed(fixture.Store,prototype,variant);
            if(variant==1)
            {
                var commit=typeof(CharStore).GetMethod("CommitCharacterState",Private,null,[typeof(CharRow),typeof(string),typeof(int)],null)!;
                var root=System.Text.Json.Nodes.JsonNode.Parse(row.StateJson)!.AsObject();
                var bag=CharStore.GetInventory(row).Where(x=>x.ItemId!=3037).Select(x=>new long[]{x.Slot,x.ItemId,x.Count}).ToList();
                bag.Add([367,3037,60]);root["inventory"]=JsonSerializer.SerializeToNode(bag.OrderBy(x=>x[0]));
                row=(CharRow)(commit.Invoke(fixture.Store,[row,root.ToJsonString(),row.Level])??throw new InvalidDataException("Shared cube seed"));
            }
            var sibling=fixture.Store.CreateCharacter(row.AccountId,"PvSibling",1,1,0)??throw new InvalidDataException("Sibling fixture");
            var seed=Physical(preview,row.Id);var siblingSeed=Physical(preview,sibling.Id);var beforeWorld=World(preview);var beforeRevision=Revision(preview);var beforeDocuments=Documents(preview);
            var game=new GameServer(fixture.Config,fixture.Store,log,new AuthPending());
            object? settings=null;
            if(variant==3)
            {
                // Actual original operator configuration; no Journey window,
                // reward claim or other recognized activity is opened.
                var configNow=game.Activities.Read();
                var active=game.Activities.Update(configNow.Revision,true,configNow.Events.Select(entry=>entry with{Enabled=entry.Id==389}).ToArray());
                if(!ActivityControl.VisibleEventIds(active).Contains((ushort)389))throw new InvalidDataException("Actual Journey master-open fixture");
                settings=active;
            }
            using var stream=new MemoryStream();
            var session=new GameSession{Authed=true,Account=row.AccountId,Roster=fixture.Store.ListCharacters(row.AccountId),Phase="Roster",Stream=stream,GamePort=10019,Perks=SoloPerks.Legacy,IsLoopback=true};
            var selectionBody=BitConverter.GetBytes(checked((ushort)session.Roster.FindIndex(role=>role.Id==row.Id)));
            var steps=new List<object>();
            try
            {
                await (Task)dispatch.Invoke(game,[stream,session,"preview-c4",(ushort)4,selectionBody])!;
                var selection=await Frames(stream);
                if(variant==0)
                {
                    async Task Gate(string name,ushort opcode,byte[] request)
                    {
                        var handled=await (Task<bool>)predispatch.Invoke(game,[stream,session,opcode,request])!;
                        gates.Add(new{Name=name,Opcode=opcode,Body=request,Handled=handled,Phase=session.Phase,Dungeon=session.DungeonId,Map=session.MapId,Party=session.PartyId,Special=session.SpecialRunKind!=0||session.SpecialRunPartyId!=0,Current=(bool)typeof(GameServer).GetMethod("CurrentPlayer",Private)!.Invoke(game,[session])!,Frames=await Frames(stream)});
                    }
                    session.PartyId=1;await Gate("party15",15,BitConverter.GetBytes(7142u));await Gate("party16",16,[..BitConverter.GetBytes(7142u),0]);session.PartyId=0;
                    session.SpecialRunKind=1;await Gate("special15",15,BitConverter.GetBytes(7142u));await Gate("special16",16,[..BitConverter.GetBytes(7142u),0]);session.SpecialRunKind=0;
                    session.SpecialRunPartyId=1;await Gate("special-party15",15,BitConverter.GetBytes(7142u));await Gate("special-party16",16,[..BitConverter.GetBytes(7142u),0]);session.SpecialRunPartyId=0;
                    session.Authed=false;await Gate("unauthed15",15,BitConverter.GetBytes(7142u));await Gate("unauthed16",16,[..BitConverter.GetBytes(7142u),0]);session.Authed=true;
                    var phase=session.Phase;session.Phase="Roster";await Gate("roster15",15,BitConverter.GetBytes(7142u));await Gate("roster16",16,[..BitConverter.GetBytes(7142u),0]);session.Phase=phase;
                }
                byte[] selectionRequest=BitConverter.GetBytes(7142u), entry=[..selectionRequest,0,0x7f,0xff];
                async Task Step(ushort opcode,byte[] body)
                {
                    var before=Runtime(session);var physical=Physical(preview,row.Id);var rev=Revision(preview);var globals=World(preview);var docs=Documents(preview);var shown=JsonSerializer.SerializeToElement(session.JourneyShown);
                    bool terranium=opcode is 21 or 22 or 707 or 885;
                    string? physicalRaw=terranium?TerraniumPhysical(preview):null;
                    await (Task)dispatch.Invoke(game,[stream,session,"career-preview",opcode,body])!;
                    var frames=await Frames(stream);
                    if(terranium)
                    {
                        if(session.Phase is not ("DungeonSelect" or "Dungeon")||frames.Length!=1||frames[0][0]!=1||BitConverter.ToUInt16(frames[0],1)!=opcode||!frames[0].AsSpan(16).SequenceEqual(new byte[]{0,20,0})||TerraniumPhysical(preview)!=physicalRaw)throw new InvalidDataException("Original Terranium preview Fail20 and no physical write C"+opcode);
                        terraniumChecks++;
                    }
                    steps.Add(new{Opcode=opcode,Body=body,BeforeRuntime=before,Runtime=Runtime(session),PhysicalBefore=physical,PhysicalAfter=Physical(preview,row.Id),RevisionBefore=rev,RevisionAfter=Revision(preview),GlobalsBefore=globals,GlobalsAfter=World(preview),DocumentsBefore=docs,DocumentsAfter=Documents(preview),ShownBefore=shown,ShownAfter=JsonSerializer.SerializeToElement(session.JourneyShown),Frames=frames});
                }
                await Step(15,[..selectionRequest,1]);await Step(16,selectionRequest);await Step(16,[..selectionRequest,1]);await Step(15,selectionRequest);await Step(16,entry);
                if(session.Phase!="DungeonSelect"||session.MapId!=76032)throw new InvalidDataException("Real preview entry did not select 76032");
                if(variant!=3)foreach(var request in TerraniumRequests())await Step(request.Opcode,request.Body);
                await Step(15,selectionRequest);await Step(16,entry);
                await Step(191,[1]);await Step(191,[12,34,56]);
                await Step(37,[0xff,1,2]);await Step(37,[]);
                if(variant!=3)foreach(var request in TerraniumRequests())await Step(request.Opcode,request.Body);
                foreach(ushort opcode in new ushort[]{38,39,41,46,682})await Step(opcode,[1,2,3,4]);
                foreach(ushort opcode in new ushort[]{28,29,331,483,31,32,205,204,100,857,393,182,183,184,185,186,187,188,189,190,334,1498,1499,680,681,613,614,4,8,44,18,64})
                    await Step(opcode,opcode switch {
                        4=>BitConverter.GetBytes(checked((ushort)session.Roster.FindIndex(role=>role.Id==sibling.Id))),
                        28=>[0,0,1,255,255,255,255,0],
                        29=>[0,1,179,0,0,1,0],
                        331=>[2,5,0,2,1,4,174,0,1,8],
                        483=>[0,0],
                        31=>[31,0,73,12],
                        32=>[32,0,73,12],
                        205=>[0,..BitConverter.GetBytes((ushort)9),..BitConverter.GetBytes(10135u),..BitConverter.GetBytes((ushort)65),..BitConverter.GetBytes(1286u),2],
                        204=>[..BitConverter.GetBytes((ushort)9),..BitConverter.GetBytes(10135u),..BitConverter.GetBytes((ushort)65),..BitConverter.GetBytes(1286u)],
                        100=>[..BitConverter.GetBytes((ushort)9),7,..BitConverter.GetBytes(4),65,66,67,68],
                        44=>[..BitConverter.GetBytes((ushort)65),0,..BitConverter.GetBytes(777u),..BitConverter.GetBytes(490703887u),0,0,0,0],
                        857=>[121,0,11,0],393=>[9,0,255,255],
                        182=>[0,..BitConverter.GetBytes(20195u)],
                        183=>MarketListing(),
                        184=>[0,..BitConverter.GetBytes(1234u)],
                        185=>[0,..BitConverter.GetBytes(1000u),..BitConverter.GetBytes(1234u),..BitConverter.GetBytes(20195u)],
                        186=>MarketSearch(),187=>MarketBrowse(),188 or 189=>[0],190=>[],
                        334=>[..BitConverter.GetBytes(1234u),..BitConverter.GetBytes(1u),..BitConverter.GetBytes(1234u),..BitConverter.GetBytes(20195u)],
                        1498=>BitConverter.GetBytes(1u),1499=>[0,0,1,0],
                        18=>[16,0,0,0,16,0,26,10,8,2,16,239,2,24,221,23,32,1,32,0,0],
                        680=>[..BitConverter.GetBytes(312u),..BitConverter.GetBytes(0u)],
                        681=>BitConverter.GetBytes(389u),613=>[1],614=>[1],
                        _=>[1,2,3,4,5,6,7,8]
                    });
                await Step(38,[1,2,3,4]);
                await Step(44,[..BitConverter.GetBytes((ushort)65),..BitConverter.GetBytes(777u),..BitConverter.GetBytes(490703887u)]);
                await Step(44,[1,2,3,4,5,6,7,8]);
                await Step(680,[..BitConverter.GetBytes(389u),..BitConverter.GetBytes(0u)]);
                await Step(680,BitConverter.GetBytes(uint.MaxValue));
                await Step(680,BitConverter.GetBytes(54321u));
                await Step(680,[..BitConverter.GetBytes(389u),..BitConverter.GetBytes(2u)]);
                await Step(681,BitConverter.GetBytes(312u));
                await Step(681,BitConverter.GetBytes(uint.MaxValue));
                await Step(681,BitConverter.GetBytes(54321u));
                await Step(614,[..BitConverter.GetBytes(54321u),1,2,3,4,5,6,7,8,9]);
                foreach(ushort opcode in new ushort[]{3,7,1715,1270,469,585,433,1959})
                    if(await (Task<bool>)predispatch.Invoke(game,[stream,session,opcode,Array.Empty<byte>()])!)throw new InvalidDataException("Source whitelist mismatch");
                await Step(42,[0xff,0,1]);
                if(session.Phase!="Town"||session.DungeonId!=0||session.MapId!=0||!session.NeedTownAvatarResend||!session.TownAvatarRefreshPending)throw new InvalidDataException("Preview return runtime mismatch");
                var final=Physical(preview,row.Id);var finalWorld=World(preview);var finalRevision=Revision(preview);var finalDocs=Documents(preview);
                byte[][]? rejoinFrames=null,restartFrames=null;JsonElement? rejoinPhysical=null,restartPhysical=null;object[]? rejoinDocs=null,restartDocs=null;
                if(variant==3)
                {
                    // Client relogin is a new session on the same live master-open
                    // world. No activity window or reward operation is issued.
                    session.Stream=null;unregister.Invoke(game,[session]);
                    using var nextStream=new MemoryStream();
                    var next=new GameSession{Authed=true,Account=row.AccountId,Roster=fixture.Store.ListCharacters(row.AccountId),Phase="Roster",Stream=nextStream,GamePort=10019,Perks=SoloPerks.Legacy,IsLoopback=true};
                    try{
                        await (Task)dispatch.Invoke(game,[nextStream,next,"career-preview-rejoin",(ushort)4,BitConverter.GetBytes(checked((ushort)next.Roster.FindIndex(role=>role.Id==row.Id)))])!;
                        if(next.Phase!="Town"||next.Selected?.Id!=row.Id)throw new InvalidDataException("Actual source active relogin");
                        rejoinFrames=await Frames(nextStream);rejoinPhysical=Physical(preview,row.Id);rejoinDocs=Documents(preview);
                    }finally{next.Stream=null;unregister.Invoke(game,[next]);}
                    // Reopen the authoritative SQL store and GameServer rather
                    // than copying/reseeding the world. This is the source
                    // persisted-server relogin counterpart.
                    var reopened=new CharStore(fixture.Config,log,Path.Combine(Path.GetDirectoryName(output)!,"career-preview"));
                    var restarted=new GameServer(fixture.Config,reopened,log,new AuthPending());
                    if(!ActivityControl.VisibleEventIds(restarted.Activities.Read()).Contains((ushort)389))throw new InvalidDataException("Source master activity did not persist");
                    using var restartStream=new MemoryStream();
                    var reloaded=new GameSession{Authed=true,Account=row.AccountId,Roster=reopened.ListCharacters(row.AccountId),Phase="Roster",Stream=restartStream,GamePort=10019,Perks=SoloPerks.Legacy,IsLoopback=true};
                    try{
                        await (Task)dispatch.Invoke(restarted,[restartStream,reloaded,"career-preview-server-restart",(ushort)4,BitConverter.GetBytes(checked((ushort)reloaded.Roster.FindIndex(role=>role.Id==row.Id)))])!;
                        if(reloaded.Phase!="Town"||reloaded.Selected?.Id!=row.Id)throw new InvalidDataException("Actual source persisted active restart");
                        restartFrames=await Frames(restartStream);restartPhysical=Physical(preview,row.Id);restartDocs=Documents(preview);
                    }finally{reloaded.Stream=null;unregister.Invoke(restarted,[reloaded]);}
                }
                cases.Add(new{Variant=variant,Settings=settings,BeforeDocuments=beforeDocuments,Now=DateTimeOffset.UtcNow.ToUnixTimeSeconds(),PhysicalBefore=seed,Sibling=siblingSeed,BeforeGlobals=beforeWorld,BeforeRevision=beforeRevision,SelectionBody=selectionBody,SelectionFrames=selection,Steps=steps,Final=final,FinalWorld=finalWorld,FinalRevision=finalRevision,FinalDocuments=finalDocs,RejoinFrames=rejoinFrames,RejoinPhysical=rejoinPhysical,RejoinDocuments=rejoinDocs,RestartFrames=restartFrames,RestartPhysical=restartPhysical,RestartDocuments=restartDocs});
            }
            finally{session.Stream=null;unregister.Invoke(game,[session]);}
        }
        if(terraniumChecks!=36)throw new InvalidDataException("Both preview phases and every Terranium entry not covered");
        File.WriteAllText(output,JsonSerializer.Serialize(new{SourceCommit,RustCommit=rustCommit,Account=account,Cases=cases,Gates=gates,TerraniumChecks=terraniumChecks},new JsonSerializerOptions{WriteIndented=false}));
        Console.WriteLine($"CSHARP_CAREER_PREVIEW_SOURCE_PASS cases={cases.Count} C4=real C15/16/37/191/42=dispatch SQL=actual terranium=36");
    }
}
