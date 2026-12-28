using System.Reflection;
using System.Text.Json;
using System.Text.RegularExpressions;
using FreshRoot;
using MySqlConnector;

internal static class NativeCareerPreviewFaultOracle
{
    private const BindingFlags Private=BindingFlags.Instance|BindingFlags.NonPublic;
    private const string SourceCommit="68d38fbd5e2a26e6cbef6a500325a27299ddac1f";
    private sealed class FaultStream : MemoryStream
    {
        internal int Attempts,FailAt;
        internal bool Track;
        internal Action<byte[]>? BeforeWrite;
        private void Record(ReadOnlySpan<byte> data)
        {
            if(Track){Attempts++;BeforeWrite!(data.ToArray());if(Attempts==FailAt)throw new IOException("fixture preview send failure");}
            base.Write(data);
        }
        public override ValueTask WriteAsync(ReadOnlyMemory<byte> buffer,CancellationToken token=default)
        {
            try{Record(buffer.Span);return ValueTask.CompletedTask;}catch(IOException ex){return ValueTask.FromException(ex);}
        }
        public override Task WriteAsync(byte[] buffer,int offset,int count,CancellationToken token)
        {
            try{Record(buffer.AsSpan(offset,count));return Task.CompletedTask;}catch(IOException ex){return Task.FromException(ex);}
        }
    }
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
    private static void Sql(string connection,string query)
    {
        using var db=new MySqlConnection(connection);db.Open();
        using var cmd=new MySqlCommand(query,db);cmd.ExecuteNonQuery();
    }
    private static JsonElement Physical(string connection,int id)=>SqlJson(connection,$"SELECT snapshot_json FROM cn100_characters WHERE character_id={id}");
    private static JsonElement World(string connection)=>SqlJson(connection,"SELECT globals_json FROM cn100_world WHERE singleton=1");
    private static object[] Documents(string connection)
    {
        using var db=new MySqlConnection(connection);db.Open();
        using var cmd=new MySqlCommand("SELECT document_key,revision,payload FROM cn100_documents ORDER BY document_key",db);
        using var reader=cmd.ExecuteReader();var docs=new List<object>();
        while(reader.Read())docs.Add(new{Key=reader.GetString(0),Revision=reader.GetInt64(1),Raw=reader.GetString(2)});
        return docs.ToArray();
    }
    private static async Task<byte[][]> Frames(MemoryStream stream)
    {
        // The actual source transport disposes on failed writes. ToArray
        // retains the completed prefix without reopening the failed stream.
        using var capture=new MemoryStream(stream.ToArray(),writable:false);
        var frames=new List<byte[]>();
        while(capture.Position<capture.Length)frames.Add(await Wire.ReadServerFrameAsync(capture,CancellationToken.None));
        return frames.ToArray();
    }
    private static object Runtime(GameSession s)=>new{s.Phase,s.Town,s.Area,s.X,s.Y,s.Dir,s.PreDungeonTown,s.PreDungeonArea,s.PreDungeonX,s.PreDungeonY,s.PreDungeonDir,s.DungeonId,s.DungeonDifficulty,s.MapId,s.Room,s.BackpackInitSent,s.PlayerDead,s.NeedTownAvatarResend,s.TownAvatarRefreshPending,s.MaterialRunPaid,s.PetFatiguePaid,s.SettlementStarted,s.SettlementPublished,s.Op31Sent,s.CardScrollReady,s.CardLayoutReady,s.InLoginRoom,s.SeriaEntryTown,s.EntryPetSerial,s.SirocoChainQuest,GroundDropCount=s.GroundDrops.Count};
    private static byte[] Move(int x,int y,byte dir=5){var body=new byte[7];BitConverter.GetBytes((ushort)x).CopyTo(body,0);BitConverter.GetBytes((ushort)y).CopyTo(body,2);body[4]=dir;return body;}
    private static byte[] Area(uint town,int x,int y){var body=new byte[20];BitConverter.GetBytes(town).CopyTo(body,0);body[4]=0;BitConverter.GetBytes((ushort)x).CopyTo(body,5);BitConverter.GetBytes((ushort)y).CopyTo(body,7);body[9]=5;return body;}
    internal static async Task Run(string outputFile)
    {
        var options=new MySqlConnectionStringBuilder(Environment.GetEnvironmentVariable("CN100_MYSQL_CONNECTION"));
        if(options.Server!="127.0.0.1"||options.Port!=33360||options.UserID!="cn100_audit"||!Regex.IsMatch(options.Database,"^dnf100_game_source_[0-9]+$")||string.IsNullOrEmpty(options.Password))throw new InvalidOperationException("Dedicated source fixture required");
        if(Environment.GetEnvironmentVariable("SOURCE_COMMIT")!=SourceCommit)throw new InvalidOperationException("Wrong CSharp commit");
        var rustCommit=Environment.GetEnvironmentVariable("RUST_COMMIT")??"";if(!Regex.IsMatch(rustCommit,"^[0-9a-f]{40}$"))throw new InvalidOperationException("Wrong Rust commit");
        var output=Path.GetFullPath(outputFile);Directory.CreateDirectory(Path.GetDirectoryName(output)!);
        var log=new FileLog(Path.Combine(Path.GetDirectoryName(output)!,"career-preview-fault-source-log"));
        var config=new AppConfig();CharStore.InitializeMySql(config);
        var store=new CharStore(config,log,Path.Combine(Path.GetDirectoryName(output)!,"career-preview-fault-source"));
        if(store.Counts()!=(0,0)||!store.CreateAccount("preview_account",FixtureCredentials.LoginSecret))throw new InvalidOperationException("Source seed");
        var prototype=store.CreateCharacter("preview_account","PreviewTest",0,0,0)!;
        var account=SqlJson(options.ConnectionString,"SELECT snapshot_json FROM cn100_accounts WHERE account_id='preview_account'");
        var dispatch=typeof(GameServer).GetMethod("DispatchAsync",Private)!;
        var unregister=typeof(GameServer).GetMethod("UnregisterOnline",Private)!;
        var appearance=typeof(GameServer).GetMethod("CompleteInitialTownAppearanceAsync",Private)!;
        var cases=new List<object>();var counts=new Dictionary<string,int>();
        var definitions=new (string Name,ushort Opcode,bool Loaded,bool PublicTown,int Variant)[]{
            ("selector",15,false,false,0),("entry",16,false,true,0),
            ("first-load",37,false,false,0),("replay-load",37,true,false,0),
            ("state-select",191,false,false,0),("state-loaded",191,true,false,0),
            ("denied-skill",28,true,false,0),("denied-consume",44,true,false,0),
            ("exit-real-switch-and-location",42,true,true,2)
        };
        foreach(var spec in definitions)
        {
            async Task<int> Case(int fail)
            {
                var fixture=NativeGameOracle.PreviewStore(options.ConnectionString,log,Path.Combine(Path.GetDirectoryName(output)!,"career-preview-fault"));
                var preview=Environment.GetEnvironmentVariable("CN100_PREVIEW_CONNECTION")!;
                var row=NativeSwitchLoadingOracle.Seed(fixture.Store,prototype,spec.Variant);
                if(spec.PublicTown)
                {
                    // Town38 is explicitly PrivilegeOnly, never a saved public
                    // resume destination. Real Town39/0 requires quest3156.
                    var state=System.Text.Json.Nodes.JsonNode.Parse(row.StateJson)!.AsObject();
                    state["completed_quests"]=JsonSerializer.SerializeToNode(CharStore.GetCompletedQuests(row).Append(3156u).Distinct().ToArray());
                    var commit=typeof(CharStore).GetMethod("CommitCharacterState",Private,null,[typeof(CharRow),typeof(string),typeof(int)],null)!;
                    row=(CharRow)(commit.Invoke(fixture.Store,[row,state.ToJsonString(),row.Level])??throw new InvalidDataException("Source Town39 prerequisite seed"));
                }
                var sibling=fixture.Store.CreateCharacter(row.AccountId,"PvSibling",1,1,0)??throw new InvalidDataException("Sibling fixture");
                var game=new GameServer(fixture.Config,fixture.Store,log,new AuthPending());
                using var stream=new FaultStream();
                var session=new GameSession{Authed=true,Account=row.AccountId,Roster=fixture.Store.ListCharacters(row.AccountId),Phase="Roster",Stream=stream,GamePort=10019,Perks=SoloPerks.Legacy,IsLoopback=true};
                var selector=BitConverter.GetBytes(7142u);byte[] entry=[..selector,0,127,255];
                async Task Call(ushort opcode,byte[] request)=>await (Task)dispatch.Invoke(game,[stream,session,"career-preview-fault",opcode,request])!;
                try
                {
                    await Call(4,BitConverter.GetBytes(checked((ushort)session.Roster.FindIndex(role=>role.Id==row.Id))));
                    await (Task)appearance.Invoke(game,[stream,session,(ushort)1715,Array.Empty<byte>()])!;
                    if(spec.PublicTown)
                    {
                        if(session.Town==38&&session.Area==1){
                            await Call(35,Move(session.X,session.Y));
                            await Call(36,Area(38,622,196));
                        }
                        if(session.Town==38)await Call(36,Area(39,600,220));
                        if(session.Town!=39||session.Area!=0)throw new InvalidDataException($"Actual saveable public town fixture {session.Town}/{session.Area}");
                        await Call(35,Move(650,220));
                        if(session.X!=650||session.Y!=220||!new TownResume(session.Town,session.Area,session.X,session.Y,session.Dir).Allowed(session.Selected))throw new InvalidDataException("Actual saveable movement fixture");
                        if(TownResume.Read(session.Selected)==new TownResume(session.Town,session.Area,session.X,session.Y,session.Dir))throw new InvalidDataException("Movement already saved before preview remember");
                    }
                    if(spec.Opcode==16)
                    {
                        // Explicit direct runtime marker probe: original
                        // initial profile may already set BackpackInitSent.
                        // The legal C16 guard does not depend on the marker.
                        session.BackpackInitSent=false;
                    }
                    if(spec.Opcode is 37 or 191 or 28 or 44 or 42)
                    {
                        if(spec.Opcode==42)
                        {
                            // Source definite pre-entry SQL failure leaves the
                            // real saved public location behind the live move.
                            // Exit must independently remember it before N23.
                            var before=Revision(preview);
                            Sql(preview,"CREATE TRIGGER career_preview_world_fault BEFORE UPDATE ON cn100_world FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='preview location rollback'");
                            try{await Call(16,entry);}finally{Sql(preview,"DROP TRIGGER career_preview_world_fault");}
                            if(Revision(preview)!=before||session.Phase!="DungeonSelect")throw new InvalidDataException("Actual source entry remember rollback");
                            var switchView=fixture.Store.ActiveSwitch(session.Selected);
                            if(switchView.Skill==0||switchView.Parts.Length==0)throw new InvalidDataException("Original nonempty real switch fixture");
                        }
                        else await Call(16,entry);
                    }
                    if(spec.Loaded)await Call(37,Array.Empty<byte>());
                    stream.SetLength(0);stream.Position=0;
                    var beforeRuntime=Runtime(session);var physical=Physical(preview,row.Id);var siblingPhysical=Physical(preview,sibling.Id);
                    var globals=World(preview);var docs=Documents(preview);long revision=Revision(preview);
                    var attempted=new List<object>();stream.FailAt=fail;stream.Track=true;
                    stream.BeforeWrite=bytes=>attempted.Add(new{Packet=bytes,Runtime=Runtime(session),Physical=Physical(preview,row.Id),Globals=World(preview),Documents=Documents(preview),Revision=Revision(preview)});
                    byte[] body=spec.Opcode switch {
                        15=>selector,16=>entry,191=>[12,34,56],28=>[0,0,1,255,255,255,255,0],
                        44=>[..BitConverter.GetBytes((ushort)65),0,..BitConverter.GetBytes(777u),..BitConverter.GetBytes(490703887u),0,0,0,0],_=>[]};
                    bool failed=false;
                    try{await Call(spec.Opcode,body);}catch(IOException)when(fail>0){failed=true;}
                    var frames=await Frames(stream);
                    if(fail>0&&(!failed||stream.Attempts!=fail||!session.TransportFailed||frames.Length!=fail-1))throw new InvalidDataException($"Expected actual source transport failure {spec.Name}/{fail}, attempts={stream.Attempts}");
                    if(fail==0&&(session.TransportFailed||frames.Length!=stream.Attempts))throw new InvalidDataException("Actual source baseline");
                    if(spec.PublicTown&&Revision(preview)!=revision+1)throw new InvalidDataException($"Actual source public-location save {spec.Name}: {revision}->{Revision(preview)} expected one revision");
                    cases.Add(new{Name=spec.Name,Opcode=spec.Opcode,FailAt=fail,Body=body,BeforeRuntime=beforeRuntime,Runtime=Runtime(session),PhysicalBefore=physical,Sibling=siblingPhysical,PhysicalAfter=Physical(preview,row.Id),SiblingAfter=Physical(preview,sibling.Id),BeforeGlobals=globals,AfterGlobals=World(preview),BeforeDocuments=docs,AfterDocuments=Documents(preview),BeforeRevision=revision,AfterRevision=Revision(preview),TransportFailed=session.TransportFailed,Attempted=attempted,Frames=frames,Now=DateTimeOffset.UtcNow.ToUnixTimeSeconds()});
                    return stream.Attempts;
                }
                finally{session.Stream=null;unregister.Invoke(game,[session]);}
            }
            int count=await Case(0);if(count<1)throw new InvalidDataException("Empty source send matrix "+spec.Name);
            counts[spec.Name]=count;
            for(int at=1;at<=count;at++)await Case(at);
        }
        File.WriteAllText(output,JsonSerializer.Serialize(new{SourceCommit,RustCommit=rustCommit,Account=account,Counts=counts,Cases=cases}));
        Console.WriteLine($"CSHARP_CAREER_PREVIEW_FAULT_PASS cases={cases.Count} faults={counts.Values.Sum()} actual-source-dispatch SQL=actual nonempty-switch=actual");
    }
}
