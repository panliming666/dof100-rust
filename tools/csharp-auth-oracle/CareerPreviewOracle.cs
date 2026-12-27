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
    private static object[] Documents(string connection){using var db=new MySqlConnection(connection);db.Open();using var cmd=new MySqlCommand("SELECT document_key,revision,payload FROM cn100_documents ORDER BY document_key",db);using var rd=cmd.ExecuteReader();var list=new List<object>();while(rd.Read())list.Add(new{Key=rd.GetString(0),Revision=rd.GetInt64(1),Raw=rd.GetString(2)});return list.ToArray();}
    private static JsonElement World(string connection)=>SqlJson(connection,"SELECT globals_json FROM cn100_world WHERE singleton=1");
    private static async Task<byte[][]> Frames(MemoryStream stream)
    {
        stream.Position=0;var frames=new List<byte[]>();
        while(stream.Position<stream.Length)frames.Add(await Wire.ReadServerFrameAsync(stream,CancellationToken.None));
        stream.SetLength(0);stream.Position=0;return frames.ToArray();
    }
    private static byte[] MarketListing(){byte[] body=new byte[40];BitConverter.GetBytes((ushort)9).CopyTo(body,2);BitConverter.GetBytes(20195).CopyTo(body,4);BitConverter.GetBytes(1).CopyTo(body,8);BitConverter.GetBytes(1000).CopyTo(body,12);BitConverter.GetBytes(1234).CopyTo(body,16);BitConverter.GetBytes(1234).CopyTo(body,20);BitConverter.GetBytes(24).CopyTo(body,24);return body;}
    private static byte[] MarketSearch(){byte[] body=new byte[191];body[7]=1;BitConverter.GetBytes(20195).CopyTo(body,10);return body;}
    private static byte[] MarketBrowse(){byte[] body=new byte[185];BitConverter.GetBytes((ushort)50031).CopyTo(body,5);body[7]=8;body[9]=31;body[11]=100;return body;}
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
        if(store.Counts()!=(0,0)||!store.CreateAccount("preview_account","preview-test-only"))throw new InvalidOperationException("Source seed");
        var prototype=store.CreateCharacter("preview_account","PreviewTest",0,0,0)!;
        var account=SqlJson(options.ConnectionString,"SELECT snapshot_json FROM cn100_accounts WHERE account_id='preview_account'");
        var dispatch=typeof(GameServer).GetMethod("DispatchAsync",Private)!;
        var unregister=typeof(GameServer).GetMethod("UnregisterOnline",Private)!;
        var predispatch=typeof(GameServer).GetMethod("HandleCareerPreviewAsync",Private)!;
        var cases=new List<object>();var gates=new List<object>();int careerRejects=0;
        foreach(int variant in new[]{-1,0,1,2,3})
        {
            var fixture=NativeGameOracle.PreviewStore(options.ConnectionString,log,Path.Combine(Path.GetDirectoryName(output)!,"career-preview"));
            var preview=Environment.GetEnvironmentVariable("CN100_PREVIEW_CONNECTION")!;
            CharRow row;
            if(variant>=2){
                row=fixture.Store.FindCharacter(prototype.Id)!;
                var root=System.Text.Json.Nodes.JsonNode.Parse(row.StateJson)!.AsObject();
                root["level"]=35;root["grow_type"]=2;root["tutorial_finished"]=true;root["exp"]=CharStore.TotalExpForLevel(35);root["gold"]=2000000;root.Remove("low_level_career_changes");root["sp_spent"]=0;root["equipment"]=new System.Text.Json.Nodes.JsonArray();
                root["skills"]=JsonSerializer.SerializeToNode(SkillBranches.Initial(2,35,0));
                root["inventory"]=variant==3?new System.Text.Json.Nodes.JsonArray(new System.Text.Json.Nodes.JsonArray(367,3037,60)):new System.Text.Json.Nodes.JsonArray();
                var commit=typeof(CharStore).GetMethod("CommitCharacterState",Private,null,[typeof(CharRow),typeof(string),typeof(int)],null)!;
                row=(CharRow)(commit.Invoke(fixture.Store,[row,root.ToJsonString(),35])??throw new InvalidDataException("Ordinary otherwise-valid C777 practice fixture"));
            }
            else if(variant==-1)
            {
                row=fixture.Store.FindCharacter(prototype.Id)!;
                var root=System.Text.Json.Nodes.JsonNode.Parse(row.StateJson)!.AsObject();
                root["level"]=100;root["grow_type"]=0x11;root["tutorial_finished"]=true;
                root["exp"]=CharStore.TotalExpForLevel(100);
                root["skills"]=JsonSerializer.SerializeToNode(SkillBranches.Initial(0x11,100,0));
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
            var seed=Physical(preview,row.Id);var siblingSeed=Physical(preview,sibling.Id);var beforeWorld=World(preview);var beforeRevision=Revision(preview);
            var game=new GameServer(fixture.Config,fixture.Store,log,new AuthPending());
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

                    var before=Runtime(session);var physical=Physical(preview,row.Id);var rev=Revision(preview);var globals=World(preview);
                    var docsBefore=opcode==777?Documents(preview):Array.Empty<object>();
                    var sibBefore=Physical(preview,sibling.Id);var selectedBefore=session.Selected;
                    await (Task)dispatch.Invoke(game,[stream,session,"career-preview",opcode,body])!;
                    var frames=await Frames(stream);var after=Physical(preview,row.Id);var docsAfter=opcode==777?Documents(preview):Array.Empty<object>();var sibAfter=Physical(preview,sibling.Id);
                    if(opcode==777){
                        if(session.Phase is not ("DungeonSelect" or "Dungeon")||session.DungeonId!=7142||CharStore.GetGrowType(session.Selected)!=2||CharStore.CareerChangeCount(session.Selected)!=0||CharStore.GetGold(session.Selected)!=2000000||frames.Length!=1||frames[0][0]!=1||BitConverter.ToUInt16(frames[0],1)!=777||!frames[0].AsSpan(16).SequenceEqual(new byte[]{0,20,0})||
                           session.Selected.StateJson!=selectedBefore.StateJson||physical.GetRawText()!=after.GetRawText()||rev!=Revision(preview)||globals.GetRawText()!=World(preview).GetRawText()||sibBefore.GetRawText()!=sibAfter.GetRawText()||JsonSerializer.Serialize(docsBefore)!=JsonSerializer.Serialize(docsAfter))
                            throw new InvalidDataException("Original C777 practice read-only guard changed role or account");
                        careerRejects++;
                    }
                    steps.Add(new{Opcode=opcode,Body=body,BeforeRuntime=before,Runtime=Runtime(session),PhysicalBefore=physical,PhysicalAfter=after,RevisionBefore=rev,RevisionAfter=Revision(preview),GlobalsBefore=globals,GlobalsAfter=World(preview),SiblingBefore=sibBefore,SiblingAfter=sibAfter,DocumentsBefore=docsBefore,DocumentsAfter=docsAfter,Frames=frames});
                }
                if(variant>=2){
                    await Step(15,selectionRequest);await Step(16,entry);
                    if(session.Phase!="DungeonSelect"||session.MapId!=76032)throw new InvalidDataException("Actual C777 preview admission");
                    byte[] valid=[..Enumerable.Range(1,13).Select(x=>(byte)(x*7)),1,1];
                    await Step(777,valid);await Step(777,[..valid[..14],0]);await Step(777,valid[..14]);await Step(777,[..valid[..14],2]);
                    await Step(37,[]);
                    if(session.Phase!="Dungeon")throw new InvalidDataException("Actual C777 loaded preview");
                    await Step(777,valid);await Step(777,[..valid[..14],0]);await Step(777,valid[..14]);await Step(777,[..valid[..14],2]);
                    await Step(42,[]);
                    if(session.Phase!="Town"||session.DungeonId!=0||CharStore.CareerChangeCount(session.Selected)!=0||CharStore.GetGold(session.Selected)!=2000000)throw new InvalidDataException("Original C777 return preserves fee/count");
                    cases.Add(new{Variant=variant,Now=DateTimeOffset.UtcNow.ToUnixTimeSeconds(),PhysicalBefore=seed,Sibling=siblingSeed,BeforeGlobals=beforeWorld,BeforeRevision=beforeRevision,SelectionBody=selectionBody,SelectionFrames=selection,Steps=steps,Final=Physical(preview,row.Id),FinalWorld=World(preview),FinalRevision=Revision(preview)});
                    continue;
                }
                await Step(15,[..selectionRequest,1]);await Step(16,selectionRequest);await Step(16,[..selectionRequest,1]);await Step(15,selectionRequest);await Step(16,entry);
                if(session.Phase!="DungeonSelect"||session.MapId!=76032)throw new InvalidDataException("Real preview entry did not select 76032");
                await Step(15,selectionRequest);await Step(16,entry);
                await Step(191,[1]);await Step(191,[12,34,56]);
                await Step(37,[0xff,1,2]);await Step(37,[]);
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
                await Step(681,BitConverter.GetBytes(312u));
                await Step(681,BitConverter.GetBytes(uint.MaxValue));
                foreach(ushort opcode in new ushort[]{3,7,1715,1270,469,585,433,1959})
                    if(await (Task<bool>)predispatch.Invoke(game,[stream,session,opcode,Array.Empty<byte>()])!)throw new InvalidDataException("Source whitelist mismatch");
                await Step(42,[0xff,0,1]);
                if(session.Phase!="Town"||session.DungeonId!=0||session.MapId!=0||!session.NeedTownAvatarResend||!session.TownAvatarRefreshPending)throw new InvalidDataException("Preview return runtime mismatch");
                cases.Add(new{Variant=variant,Now=DateTimeOffset.UtcNow.ToUnixTimeSeconds(),PhysicalBefore=seed,Sibling=siblingSeed,BeforeGlobals=beforeWorld,BeforeRevision=beforeRevision,SelectionBody=selectionBody,SelectionFrames=selection,Steps=steps,Final=Physical(preview,row.Id),FinalWorld=World(preview),FinalRevision=Revision(preview)});
            }
            finally{session.Stream=null;unregister.Invoke(game,[session]);}
        }
        if(careerRejects!=16)throw new InvalidDataException("Actual C777 practice guard matrix");
        File.WriteAllText(output,JsonSerializer.Serialize(new{SourceCommit,RustCommit=rustCommit,Account=account,Cases=cases,Gates=gates,CareerRejects=careerRejects},new JsonSerializerOptions{WriteIndented=false}));
        Console.WriteLine($"CSHARP_CAREER_PREVIEW_C777_PASS rejects={careerRejects} original-phase-and-role=true");
        Console.WriteLine($"CSHARP_CAREER_PREVIEW_SOURCE_PASS cases={cases.Count} C4=real C15/16/37/191/42=dispatch SQL=actual");
    }
}
