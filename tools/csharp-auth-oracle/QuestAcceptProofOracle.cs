using System.Reflection;
using System.Text.Json;
using System.Text.Json.Nodes;
using System.Text.RegularExpressions;
using FreshRoot;
using MySqlConnector;

internal static class NativeQuestAcceptProofOracle
{
    private sealed class AcceptSendStream(int failure):MemoryStream
    {
        internal Action<byte[]>? BeforeWrite;
        internal int Attempts;
        private void Record(ReadOnlySpan<byte> bytes){
            Attempts++;BeforeWrite!(bytes.ToArray());
            if(Attempts==failure)throw new IOException("fixture accept send failure");
            base.Write(bytes);
        }
        public override ValueTask WriteAsync(ReadOnlyMemory<byte> buffer,CancellationToken token=default){
            try{Record(buffer.Span);return ValueTask.CompletedTask;}catch(IOException ex){return ValueTask.FromException(ex);}
        }
        public override Task WriteAsync(byte[] buffer,int offset,int count,CancellationToken token){
            try{Record(buffer.AsSpan(offset,count));return Task.CompletedTask;}catch(IOException ex){return Task.FromException(ex);}
        }
    }
    private const BindingFlags Private = BindingFlags.Instance | BindingFlags.NonPublic;
    private const string SourceCommit = "68d38fbd5e2a26e6cbef6a500325a27299ddac1f";
    private static long Revision(string connection)
    {
        using var db = new MySqlConnection(connection); db.Open();
        using var cmd = new MySqlCommand("SELECT revision FROM cn100_world WHERE singleton=1", db);
        return Convert.ToInt64(cmd.ExecuteScalar());
    }
    private static JsonElement ReadJson(string connection, string query)
    {
        using var db = new MySqlConnection(connection); db.Open();
        using var cmd = new MySqlCommand(query, db);
        return JsonSerializer.Deserialize<JsonElement>((string)cmd.ExecuteScalar()!);
    }
    private static void Sql(string connection, string query)
    {
        using var db = new MySqlConnection(connection); db.Open();
        using var cmd = new MySqlCommand(query, db); cmd.ExecuteNonQuery();
    }
    private static byte[] Request(ushort id,bool compact=false) => compact?[(byte)id,(byte)(id>>8)]:[31,0,(byte)id,(byte)(id>>8)];
    internal static byte[] KnownAbsentRequest()=>Request(29999);

    internal static async Task Run(string outputFile)
    {
        var options = new MySqlConnectionStringBuilder(Environment.GetEnvironmentVariable("CN100_MYSQL_CONNECTION"));
        if (options.Server!="127.0.0.1" || options.Port!=33360 || options.UserID!="cn100_audit" ||
            !Regex.IsMatch(options.Database,"^dnf100_game_source_[0-9]+$") || string.IsNullOrEmpty(options.Password))
            throw new InvalidOperationException("Dedicated quest accept source fixture required");
        if (Environment.GetEnvironmentVariable("SOURCE_COMMIT")!=SourceCommit)
            throw new InvalidOperationException("Wrong CSharp revision");
        var rustCommit=Environment.GetEnvironmentVariable("RUST_COMMIT")??"";
        if(!Regex.IsMatch(rustCommit,"^[0-9a-f]{40}$"))throw new InvalidOperationException("Wrong Rust revision");
        var output=Path.GetFullPath(outputFile);
        Directory.CreateDirectory(Path.GetDirectoryName(output)!);
        var log=new FileLog(Path.Combine(Path.GetDirectoryName(output)!,"quest-accept-proof-source-log"));
        var config=new AppConfig(); CharStore.InitializeMySql(config);
        var initial = new CharStore(config,log,Path.Combine(Path.GetDirectoryName(output)!,"quest-accept-proof-source"));
        if(initial.Counts()!=(0,0)||!initial.CreateAccount("quest_account",FixtureCredentials.LoginSecret))throw new InvalidOperationException("Source fixture seed");
        var seed=initial.CreateCharacter("quest_account","QuestTest",0,0,0)!;
        var sibling=initial.CreateCharacter("quest_account","QuestSibling",1,1,0)??throw new InvalidDataException("Sibling seed");
        var account=ReadJson(options.ConnectionString,"SELECT snapshot_json FROM cn100_accounts WHERE account_id='quest_account'");
        var cases=new List<object>();
        var core=typeof(GameServer).GetMethod("DispatchCoreAsync",Private)!;
        var register=typeof(GameServer).GetMethod("RegisterOnline",Private)!;
        var commit=typeof(CharStore).GetMethod("CommitCharacterState",Private,null,[typeof(CharRow),typeof(string),typeof(int)],null)!;
        var definitions = new List<(string Name,ushort Quest,byte[] Body,int Level,uint[] Active,uint[] Done,string Phase,int Variant,bool Fault)> {
            ("regular",3145,Request(3145),20,[],[],"Town",0,false),
            ("duplicate",3145,Request(3145),20,[3145],[],"Town",0,false),
            ("extended",3145,[77,88,73,12,55,66],20,[],[],"Town",0,false),
            ("wrong-prefix",3145,[123,255,..Request(3145)[2..]],20,[],[],"Dungeon",0,false),
            ("short",3145,[31],20,[],[],"Town",0,false),
            ("compact",3145,Request(3145,true),20,[],[],"Town",0,false),
            ("three-byte",3145,[31,0,73],20,[],[],"Town",0,false),
            ("zero",0,Request(0),20,[],[],"Town",0,false),
            ("unknown",29999,Request(29999),20,[],[],"Town",0,false),
            ("no-selection",3145,Request(3145),20,[],[],"Town",1,false),
            ("not-current",3145,Request(3145),20,[],[],"Town",2,false),
            ("completed-stale",3145,Request(3145),20,[3145],[3145],"Town",0,false),
            ("completed-clean",3145,Request(3145),20,[],[3145],"Town",0,false),
            ("parent",3146,Request(3146),20,[],[4873],"Town",0,false),
            ("parent-prerequisite-missing",3146,Request(3146),20,[],[],"Town",0,false),
            ("parent-minimum-level",3146,Request(3146),1,[],[4873],"Town",0,false),
            ("parent-retry-repair",3146,Request(3146),20,[3146],[4873],"Town",0,false),
            ("child-no-parent",3157,Request(3157),20,[],[4873],"Town",0,false),
            ("child-in-order",3157,Request(3157),20,[3146],[4873],"Town",0,false),
            ("child-out-of-order",3054,Request(3054),20,[3146],[4873],"Town",0,false),
            ("child-second",3054,Request(3054),20,[3146],[4873,3157],"Town",0,false),
            ("side",649,Request(649),65,[],[674],"Town",0,false),
            ("side-missing",649,Request(649),65,[],[],"Town",0,false),
            ("historical-collision",4873,Request(4873),20,[],[3145,3156],"Town",0,false),
            ("side-late-exception",6250,Request(6250),89,[],[3944],"Town",0,false),
            ("faction-town",3870,Request(3870),85,[],[3868],"Town",3,false),
            ("faction-not-town",3870,Request(3870),85,[],[3868],"Dungeon",3,false),
            ("faction-answer-mismatch",3872,Request(3872),85,[],[3868],"Town",3,false),
            ("orphan-sub",3879,Request(3879),87,[],[],"Town",0,false),
            ("fault",3145,Request(3145),20,[],[],"Town",0,true),
            ("stale-selected",3145,Request(3145),20,[],[],"Town",4,false),
        };
        definitions.AddRange([
            ("completed-fault",3145,Request(3145),20,[3145],[3145],"Town",0,true),
            ("completed-duplicate",3145,Request(3145),20,[3145,3145],[3145],"Town",0,false),
            ("session-new-no-write",3145,Request(3145),20,[3145],[],"Town",5,false),
            ("session-repeat-save",3145,Request(3145),20,[],[],"Town",6,false),
            ("session-repeat-fault",3145,Request(3145),20,[],[],"Town",6,true),
            ("positive-pool",3145,Request(3145),20,[],[],"Town",7,false),
            ("stale-pool-changed",3145,Request(3145),20,[],[],"Town",8,false),
            ("stale-pool-same",3145,Request(3145),20,[],[],"Town",9,false),
            ("stale-pool-zero",3145,Request(3145),20,[],[],"Town",10,false),
            ("stale-pool-repeat",3145,Request(3145),20,[3145],[],"Town",9,false),
            ("stale-completed-view",3145,Request(3145),20,[3145,2702],[3145],"Town",11,false),
            ("sibling-raw-change",3145,Request(3145),20,[],[],"Town",12,false),
            ("unknown-legacy-repeat",29999,Request(29999),20,[29999],[],"Town",0,false),
            ("unknown-legacy-completed",29999,Request(29999),20,[29999],[29999],"Town",0,false),
            ("invisible-manual",6218,Request(6218),94,[],[],"Town",0,false),
            ("invisible-effective-done",6218,Request(6218),94,[],[6211],"Town",0,false),
            ("system-manual",8581,Request(8581),20,[],[],"Town",0,false),
            ("auto-new-declined",9000,Request(9000),96,[],[],"Town",0,false),
            ("auto-existing",9000,Request(9000),96,[9000],[],"Town",0,false),
            ("daily-assigned-new",6051,Request(6051),92,[],[6050],"Town",0,false),
            ("daily-assigned-existing",6051,Request(6051),92,[6051],[6050],"Town",0,false),
            ("daily-assigned-collision",6051,Request(6051),92,[6052],[6050],"Town",0,false),
            ("title",6501,Request(6501),20,[],[4303],"Town",0,false),
            ("title-history-missing",6501,Request(6501),20,[],[],"Town",0,false),
            ("title-obsolete",6600,Request(6600),100,[],[],"Town",0,false),
            ("title-town-stay",6595,Request(6595),20,[],[],"Town",0,false),
            ("expert-level",2702,Request(2702),19,[],[],"Town",0,false),
            ("expert-start-wrong-current",2702,Request(2702),20,[],[],"Town",14,false),
            ("expert-later",11007,Request(11007),20,[],[2702],"Town",13,false),
            ("expert-later-wrong-current",11007,Request(11007),20,[],[2702],"Town",14,false),
            ("expert-final",11009,Request(11009),20,[],[2702,11007,11019],"Town",13,false),
            ("story-repeat-not-earned",3249,Request(3249),35,[3249,3609],[3248],"Town",0,false),
            ("story-repeat-repair-not-earned",3249,Request(3249),35,[3249],[3248],"Town",0,false)
        ]);
        foreach(var path in ExpertJobs.Paths)
            definitions.Add(("expert-start-"+path.Id,(ushort)path.Quests[0],Request((ushort)path.Quests[0]),20,[],[],"Town",0,false));
        var tasks=definitions.Select(s=>(Spec:s,FailAt:0)).ToList();
        foreach(var spec in definitions.Where(s=>s.Name is "regular" or "duplicate" or "completed-stale" or "completed-fault" or "fault" or "stale-completed-view" or "positive-pool" or "stale-pool-repeat" or "session-repeat-save" or "session-repeat-fault" or "sibling-raw-change" or "faction-town"))
            for(int n=1;n<=(spec.Name is "duplicate" or "fault" or "stale-pool-repeat" or "session-repeat-save" or "session-repeat-fault"?1:5);n++)tasks.Add((spec,n));
        foreach (var task in tasks)
        {
            var spec=task.Spec;int failAt=task.FailAt;
            Console.WriteLine($"C31 source fixture {spec.Name} failed-send={failAt}");
            var fixture=NativeGameOracle.PreviewStore(options.ConnectionString,log,Path.Combine(Path.GetDirectoryName(output)!,"quest-accept-proof-preview"));
            string sql=Environment.GetEnvironmentVariable("CN100_PREVIEW_CONNECTION")!;
            var row=fixture.Store.FindCharacter(seed.Id)!;
            var state=JsonNode.Parse(row.StateJson)!.AsObject();
            state["level"]=spec.Level;
            state["exp"]=CharStore.TotalExpForLevel(spec.Level);
            state["skills"]=JsonSerializer.SerializeToNode(SkillBranches.Initial(0,spec.Level,0));
            state["tutorial_finished"]=true;
            state["completed_quests"]=JsonSerializer.SerializeToNode(spec.Done);
            state["accepted_quests"]=JsonSerializer.SerializeToNode(spec.Active);
            if(spec.Variant is 13 or 14)state["expert_job"]=JsonSerializer.SerializeToNode(new {id=spec.Variant==13?1:2,level=1});
            if(spec.Variant==3)state["faction_question_answers"]=JsonNode.Parse("{\"3868\":0}");
            row=(CharRow)commit.Invoke(fixture.Store,[row,state.ToJsonString(),spec.Level])!;
            CharRow SetCube(int id,long amount){
                var r=fixture.Store.FindCharacter(id)!;var root=JsonNode.Parse(r.StateJson)!.AsObject();
                var bag=CharStore.GetInventory(r).Where(x=>x.ItemId!=3037).Select(x=>new long[]{x.Slot,x.ItemId,x.Count}).ToList();
                if(amount>0)bag.Add([367,3037,amount]);
                root["inventory"]=JsonSerializer.SerializeToNode(bag.OrderBy(x=>x[0]));
                return (CharRow)(commit.Invoke(fixture.Store,[r,root.ToJsonString(),r.Level])??throw new InvalidDataException("Fixture pool save"));
            }
            if(spec.Variant is >=7 and <=11)row=SetCube(row.Id,spec.Variant==10?0:60);
            string query="SELECT snapshot_json FROM cn100_characters WHERE character_id="+row.Id;
            string siblingQuery="SELECT snapshot_json FROM cn100_characters WHERE character_id="+sibling.Id;
            var cached=ReadJson(sql,query);var cachedSibling=ReadJson(sql,siblingQuery);var cachedGlobals=ReadJson(sql,"SELECT globals_json FROM cn100_world");
            long cachedRevision=Revision(sql);
            using var stream=new AcceptSendStream(failAt);
            var s=new GameSession{Authed=true,Account=row.AccountId,Selected=spec.Variant==1?null:row,Roster=fixture.Store.ListCharacters(row.AccountId),Phase=spec.Phase,Perks=SoloPerks.Legacy,GamePort=10019,Stream=stream};
            s.AcceptedQuests.AddRange(CharStore.GetAcceptedQuests(row));
            if(spec.Variant==5)s.AcceptedQuests.Clear();
            if(spec.Variant==6)s.AcceptedQuests.Add(3145);
            var rosterBefore=s.Roster.ToArray();var acceptedBefore=s.AcceptedQuests.ToArray();
            var game=new GameServer(fixture.Config,fixture.Store,log,new AuthPending());
            if(s.Selected!=null&&spec.Variant!=2)register.Invoke(game,[s]);
            if(spec.Variant==4){var concurrent=JsonNode.Parse(row.StateJson)!.AsObject(); concurrent["gm_sp"]=7;_=commit.Invoke(fixture.Store,[row,concurrent.ToJsonString(),row.Level]);}
            if(spec.Variant is >=8 and <=11){
                long amount=spec.Variant==10?0:60;_=SetCube(sibling.Id,amount+60);
                if(spec.Variant is 9 or 10)_=SetCube(sibling.Id,amount);
            }
            if(spec.Variant==12){
                var side=fixture.Store.FindCharacter(sibling.Id)!;var change=JsonNode.Parse(side.StateJson)!.AsObject();
                change["C31_sibling_probe"]=true;_=commit.Invoke(fixture.Store,[side,change.ToJsonString(),side.Level])??throw new InvalidDataException("Sibling authority fixture");
            }
            var before=ReadJson(sql,query);var siblingBefore=ReadJson(sql,siblingQuery);
            var globalsBefore=ReadJson(sql,"SELECT globals_json FROM cn100_world");long rev=Revision(sql);
            if(spec.Fault)Sql(sql,"CREATE TRIGGER quest_accept_fault BEFORE UPDATE ON cn100_characters FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='quest accept failed'");
            var frames=new List<byte[]>();var attempts=new List<byte[]>();byte[]? attempted=null;
            var sendStates=new List<object>();
            stream.BeforeWrite=packet=>{
                attempts.Add(packet);
                sendStates.Add(new{Physical=ReadJson(sql,query),Revision=Revision(sql),Selected=s.Selected,Accepted=s.AcceptedQuests.ToArray(),Roster=s.Roster.ToArray()});
                if(stream.Attempts==failAt)attempted=packet;else frames.Add(packet);
            };
            bool sendFailed=false;
            try {
                var args=new object?[core.GetParameters().Length];args[0]=stream;args[1]=s;args[2]="quest-accept-proof-fixture";args[3]=(ushort)31;args[4]=spec.Body;
                await (Task)core.Invoke(game,args)!;
            }catch(IOException) when(failAt>0){sendFailed=true;}finally { if(spec.Fault)Sql(sql,"DROP TRIGGER quest_accept_fault"); }
            if(failAt>0){
                if(!sendFailed||!s.TransportFailed||stream.Attempts!=failAt||attempted==null||frames.Count!=failAt-1)
                    throw new InvalidDataException("Source failed C31 prefix "+spec.Name);
            }else{
                stream.Position=0;var actual=new List<byte[]>();
                while(stream.Position<stream.Length)actual.Add(await Wire.ReadServerFrameAsync(stream,CancellationToken.None));
                if(actual.Count!=frames.Count||actual.Where((f,i)=>!f.AsSpan().SequenceEqual(frames[i])).Any())throw new InvalidDataException("Source recorded prefix "+spec.Name);
                var ack=frames.SingleOrDefault(f=>f[0]==1&&BitConverter.ToUInt16(f,1)==31)??throw new InvalidDataException("Missing C31 ACK "+spec.Name);
                if(frames.Count is not (1 or 5))throw new InvalidDataException("Unexpected C31 packets "+spec.Name);
                if(spec.Name is "positive-pool" or "stale-pool-repeat" or "invisible-manual" or "system-manual" or "title" or "title-town-stay" or "expert-later" or "expert-final" or "story-repeat-not-earned" or "story-repeat-repair-not-earned" && ack[16]!=1)
                    throw new InvalidDataException("Source intended accept condition "+spec.Name);
            }
            var selectedAfter=s.Selected;var acceptedAfter=s.AcceptedQuests.ToArray();var rosterAfter=s.Roster.ToArray();
            var physicalAfter=ReadJson(sql,query);var siblingAfter=ReadJson(sql,siblingQuery);
            long afterRevision=Revision(sql);var globalsAfter=ReadJson(sql,"SELECT globals_json FROM cn100_world");
            object? retry=null;
            if(spec.Name=="fault"&&failAt==0){
                stream.Position=0;stream.SetLength(0);
                var retryFrames=new List<byte[]>();stream.BeforeWrite=packet=>retryFrames.Add(packet);
                var args=new object?[core.GetParameters().Length];args[0]=stream;args[1]=s;args[2]="quest-accept-proof-retry";args[3]=(ushort)31;args[4]=spec.Body;
                await (Task)core.Invoke(game,args)!;
                if(retryFrames.Count!=5||retryFrames[0][16]!=1)throw new InvalidDataException("Source C31 SQL rollback retry");
                retry=new{Frames=retryFrames,Physical=ReadJson(sql,query),Globals=ReadJson(sql,"SELECT globals_json FROM cn100_world"),Revision=Revision(sql),Selected=s.Selected,Accepted=s.AcceptedQuests.ToArray(),Roster=s.Roster.ToArray()};
            }
            cases.Add(new{spec.Name,spec.Quest,spec.Body,spec.Fault,spec.Phase,FailAt=failAt,Current=spec.Variant!=1&&spec.Variant!=2,SelectedBefore=spec.Variant==1?null:row,SelectedAfter=selectedAfter,AcceptedAfter=acceptedAfter,
                Cached=cached,CachedSibling=cachedSibling,RosterBefore=rosterBefore,RosterAfter=rosterAfter,AcceptedBefore=acceptedBefore,CachedGlobals=cachedGlobals,CachedRevision=cachedRevision,PhysicalBefore=before,PhysicalAfter=physicalAfter,SiblingBefore=siblingBefore,SiblingAfter=siblingAfter,
                BeforeRevision=rev,AfterRevision=afterRevision,BeforeGlobals=globalsBefore,AfterGlobals=globalsAfter,
                Now=DateTimeOffset.UtcNow.ToUnixTimeSeconds(),Frames=frames,Attempts=attempts,SendStates=sendStates,Retry=retry});
        }
        File.WriteAllBytes(output,JsonSerializer.SerializeToUtf8Bytes(new{Schema=1,SourceCommit,RustCommit=rustCommit,Account=account,Cases=cases}));
        Console.WriteLine($"CSHARP_QUEST_ACCEPT_PROOF_PASS cases={cases.Count} handler=C31 actual=dispatch-core mysql=true");
    }
}
