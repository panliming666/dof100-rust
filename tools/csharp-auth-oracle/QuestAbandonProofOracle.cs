using System.Reflection;
using System.Text.Json;
using System.Text.Json.Nodes;
using System.Text.RegularExpressions;
using FreshRoot;
using MySqlConnector;

internal static class NativeQuestAbandonProofOracle
{
    private sealed class AbandonSendStream(int failure):MemoryStream
    {
        internal Action<byte[]>? BeforeWrite;
        internal int Attempts;
        private void Record(ReadOnlySpan<byte> bytes){
            Attempts++;BeforeWrite!(bytes.ToArray());
            if(Attempts==failure)throw new IOException("fixture abandon send failure");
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
    private static byte[] Request(ushort id,bool compact=false) => compact?[(byte)id,(byte)(id>>8)]:[32,0,(byte)id,(byte)(id>>8)];

    internal static async Task Run(string outputFile)
    {
        var options = new MySqlConnectionStringBuilder(Environment.GetEnvironmentVariable("CN100_MYSQL_CONNECTION"));
        if (options.Server!="127.0.0.1" || options.Port!=33360 || options.UserID!="cn100_audit" ||
            !Regex.IsMatch(options.Database,"^dnf100_game_source_[0-9]+$") || string.IsNullOrEmpty(options.Password))
            throw new InvalidOperationException("Dedicated quest abandon source fixture required");
        if (Environment.GetEnvironmentVariable("SOURCE_COMMIT")!=SourceCommit)
            throw new InvalidOperationException("Wrong CSharp revision");
        var rustCommit=Environment.GetEnvironmentVariable("RUST_COMMIT")??"";
        if(!Regex.IsMatch(rustCommit,"^[0-9a-f]{40}$"))throw new InvalidOperationException("Wrong Rust revision");
        var output=Path.GetFullPath(outputFile);
        Directory.CreateDirectory(Path.GetDirectoryName(output)!);
        var log=new FileLog(Path.Combine(Path.GetDirectoryName(output)!,"quest-abandon-proof-source-log"));
        var config=new AppConfig(); CharStore.InitializeMySql(config);
        var initial = new CharStore(config,log,Path.Combine(Path.GetDirectoryName(output)!,"quest-abandon-proof-source"));
        if(initial.Counts()!=(0,0)||!initial.CreateAccount("quest_account",FixtureCredentials.LoginSecret))throw new InvalidOperationException("Source fixture seed");
        var seed=initial.CreateCharacter("quest_account","QuestTest",0,0,0)!;
        var sibling=initial.CreateCharacter("quest_account","QuestSibling",1,1,0)??throw new InvalidDataException("Source sibling seed");
        var account=ReadJson(options.ConnectionString,"SELECT snapshot_json FROM cn100_accounts WHERE account_id='quest_account'");
        var cases=new List<object>();
        var core=typeof(GameServer).GetMethod("DispatchCoreAsync",Private)!;
        var register=typeof(GameServer).GetMethod("RegisterOnline",Private)!;
        var commit=typeof(CharStore).GetMethod("CommitCharacterState",Private,null,[typeof(CharRow),typeof(string),typeof(int)],null)!;
        var definitions = new List<(string Name,ushort Quest,byte[] Body,int Variant,bool Fault)> {
            ("regular",3145,Request(3145),0,false),
            ("compact",3145,Request(3145,true),0,false),
            ("three-byte-compact",3145,[..Request(3145,true),77],0,false),
            ("extended",3145,[..Request(3145),77,88],0,false),
            ("not-accepted",3145,Request(3145),1,false),
            ("short",3145,[32],0,false),
            ("zero",0,Request(0),0,false),
            ("out-of-range",30000,Request(30000),0,false),
            ("enlightenment",12313,Request(12313),0,false),
            ("awakening-dialogue",6420,Request(6420),0,false),
            ("locked",8660,Request(8660),0,false),
            ("parent",3146,Request(3146),2,false),
            ("child-cannot-abandon",3157,Request(3157),2,false),
            ("parallel-trial-parent",8736,Request(8736),3,false),
            ("faction-choice",3870,Request(3870),4,false),
            ("completed-faction-question",3868,Request(3868),5,false),
            ("airship",12122,Request(12122),6,false),
            ("tower",6401,Request(6401),7,false),
            ("pet-step",2102,Request(2102),8,false),
            ("expert-final",11009,Request(11009),9,false),
            ("chalice-remove",5654,Request(5654),10,false),
            ("chalice-reduce",5654,Request(5654),11,false),
            ("chalice-locked",5654,Request(5654),12,false),
            ("no-selection",3145,Request(3145),13,false),
            ("fault",3145,Request(3145),0,true),
        };
        foreach(ushort id in Enumerable.Range(1,29999).Where(i=>EpicQuests.CannotAbandon((uint)i)).Select(i=>(ushort)i))
            definitions.Add(("locked-all-"+id,id,Request(id),0,false));
        foreach(ushort id in PetProgress.Steps.Keys.Select(i=>(ushort)i))
            definitions.Add(("pet-all-"+id,id,Request(id),8,false));
        foreach(ushort id in ExpertJobs.Paths.Select(p=>(ushort)p.Quests[^1]))
            definitions.Add(("expert-all-"+id,id,Request(id),9,false));
        for(ushort id=3870;id<=3874;id++)definitions.Add(("faction-choice-"+id,id,Request(id),4,false));
        for(ushort id=6400;id<=6403;id++)definitions.Add(("tower-"+id,id,Request(id),7,false));
        definitions.Add(("faction-question-other",3869,Request(3869),5,false));
        definitions.Add(("faction-choice-completed",3870,Request(3870),14,false));
        definitions.Add(("faction-other-choice",3870,Request(3870),15,false));
        definitions.Add(("chalice-none",5654,Request(5654),0,false));
        definitions.Add(("chalice-multiple",5654,Request(5654),16,false));
        definitions.Add(("dungeon-phase",3145,Request(3145),17,false));
        definitions.Add(("select-phase",3145,Request(3145),18,false));
        definitions.Add(("positive-pool",3145,Request(3145),19,false));
        definitions.Add(("positive-pool-chalice",5654,Request(5654),20,false));
        definitions.Add(("stale-pool-changed",3145,Request(3145),21,false));
        definitions.Add(("stale-pool-same",3145,Request(3145),22,false));
        definitions.Add(("stale-pool-zero",3145,Request(3145),23,false));
        definitions.Add(("empty",3145,[],0,false));
        definitions.Add(("retired",3145,Request(3145),24,false));
        definitions.Add(("chalice-extra-cell",5654,Request(5654),25,false));
        definitions.Add(("chalice-with-inventory-catch",5654,Request(5654),26,false));
        definitions.Add(("chalice-numeric-reader-catch",5654,Request(5654),27,false));
        definitions.Add(("default-accepted",3145,Request(3145),28,false));
        definitions.Add(("fallback-accepted",3145,Request(3145),29,false));
        definitions.Add(("sibling-raw-changed",3145,Request(3145),30,false));
        var tasks=definitions.Select(s=>(Spec:s,FailAt:0)).ToList();
        foreach(var spec in definitions.Where(s=>s.Name is "regular" or "chalice-remove" or "chalice-reduce" or "not-accepted" or "fault" or "positive-pool" or "positive-pool-chalice" or "stale-pool-same" or "sibling-raw-changed"))
            for(int n=1;n<=(spec.Name is "chalice-remove" or "chalice-reduce" or "positive-pool-chalice"?6:spec.Name is "not-accepted" or "fault" or "stale-pool-same"?1:5);n++)tasks.Add((spec,n));
        foreach (var task in tasks)
        {
            var spec=task.Spec;int failAt=task.FailAt;
            Console.WriteLine($"C32 source fixture {spec.Name} failed-send={failAt}");
            var fixture=NativeGameOracle.PreviewStore(options.ConnectionString,log,Path.Combine(Path.GetDirectoryName(output)!,"quest-abandon-proof-preview"));
            string sql=Environment.GetEnvironmentVariable("CN100_PREVIEW_CONNECTION")!;
            var row=fixture.Store.FindCharacter(seed.Id)!;
            var state=JsonNode.Parse(row.StateJson)!.AsObject();
            var active=new List<uint>{spec.Quest};
            switch(spec.Variant) {
                case 1:active.Clear();break;
                case 2:active=[3146,3157,3054,3146];break;
                case 3:active=[8736,8737,8738,8739,8740,8741,8742,8743];break;
                case 4:state["faction_choice"]=spec.Quest;break;
                case 5:state["completed_quests"]=new JsonArray((int)spec.Quest);break;
                case 6:state["quest_airship_used"]=true;break;
                case 7:state["tower_dazzlement"]=JsonNode.Parse("{\"Tasks\":[6400,6401,6402,6401],\"Last\":5,\"Boxes\":{\"0\":{\"Depth\":4,\"Unknown\":7,\"Items\":[{\"Item\":123,\"Count\":2}]}},\"Unknown\":7}");break;
                case 8:state["pet_quest_serial"]=JsonSerializer.SerializeToNode(new Dictionary<uint,int>{{spec.Quest,77},{123456,88}});break;
                case 9:state["expert_job"]=JsonNode.Parse("{\"id\":1,\"practice\":true,\"Keep\":4}");break;
                case 10:case 11:case 12:case 20:
                    state["inventory"]=new JsonArray(new JsonArray(177,4365,spec.Variant==11?2:1),new JsonArray(178,1065,2));
                    if(spec.Variant==12)state["inventory_locks"]=JsonNode.Parse("{\"177\":true}");
                    break;
                case 14:state["faction_choice"]=spec.Quest;state["completed_quests"]=new JsonArray((int)spec.Quest);break;
                case 15:state["faction_choice"]=3871;break;
                case 25:state["inventory"]=JsonNode.Parse("[[177,4365,1,99],{},[178,1065,2,7]]");break;
                case 26:state["inventory"]=new JsonArray(new JsonArray(177,4365,1),new JsonArray(178,1065,2));state["adventure_item_expiry"]=JsonNode.Parse("{\"178\":[]}");break;
                case 27:state["inventory"]=JsonNode.Parse("[[177,4365,1],[178,1065,0.5]]");break;
                case 28:case 29:state["tutorial_finished"]=true;break;
                case 16:state["inventory"]=new JsonArray(new JsonArray(177,4365,3),new JsonArray(178,4365,2),new JsonArray(179,4365,1));state["inventory_locks"]=JsonNode.Parse("{\"179\":true}");break;
            }
            if(spec.Variant is not (5 or 14))state["completed_quests"]=new JsonArray();
            state["accepted_quests"]=JsonSerializer.SerializeToNode(active);
            if(spec.Variant==28)state.Remove("accepted_quests");
            if(spec.Variant==29)state["accepted_quests"]="legacy";
            foreach(string f in new[]{"npc_quest_ready","epic_hunt_counts","wisdom_map_ready","quest_hunt_ready","quest_clear_counts","story_map_ready","faction_question_answers"})
            {
                var progress=new JsonObject();
                foreach(uint id in active.Distinct())
                    progress[id.ToString()] = f=="epic_hunt_counts" ? new JsonArray(1) :
                        f is "quest_clear_counts" or "faction_question_answers" ? JsonValue.Create(1) : JsonValue.Create(true);
                progress["123456"]=9;
                state[f]=progress;
            }
            row=(CharRow)commit.Invoke(fixture.Store,[row,state.ToJsonString(),row.Level])!;
            CharRow SetCube(int id,long amount){
                var r=fixture.Store.FindCharacter(id)!;var root=JsonNode.Parse(r.StateJson)!.AsObject();
                var bag=CharStore.GetInventory(r).Where(x=>x.ItemId!=3037).Select(x=>new long[]{x.Slot,x.ItemId,x.Count}).ToList();
                if(amount>0)bag.Add([367,3037,amount]);
                root["inventory"]=JsonSerializer.SerializeToNode(bag.OrderBy(x=>x[0]));
                return (CharRow)(commit.Invoke(fixture.Store,[r,root.ToJsonString(),r.Level])??throw new InvalidDataException("Fixture pool save"));
            }
            if(spec.Variant is >=19 and <=23)row=SetCube(row.Id,spec.Variant==23?0:60);
            string query="SELECT snapshot_json FROM cn100_characters WHERE character_id="+row.Id;
            string siblingQuery="SELECT snapshot_json FROM cn100_characters WHERE character_id="+sibling.Id;
            var cached=ReadJson(sql,query);var cachedSibling=ReadJson(sql,siblingQuery);var cachedGlobals=ReadJson(sql,"SELECT globals_json FROM cn100_world");
            long cachedRevision=Revision(sql);
            using var stream=new AbandonSendStream(failAt);
            var s=new GameSession{Authed=true,Account=row.AccountId,Selected=spec.Variant==13?null:row,Roster=fixture.Store.ListCharacters(row.AccountId),Phase=spec.Variant==17?"Dungeon":spec.Variant==18?"DungeonSelect":"Town",Perks=SoloPerks.Legacy,GamePort=10019,Stream=stream};
            s.AcceptedQuests.AddRange(CharStore.GetAcceptedQuests(row));
            s.PendingStoryWalk=(row.Id,123456,1,2,3);
            var rosterBefore=s.Roster.ToArray();var acceptedBefore=s.AcceptedQuests.ToArray();
            var game=new GameServer(fixture.Config,fixture.Store,log,new AuthPending());
            if(s.Selected!=null&&spec.Variant!=24)register.Invoke(game,[s]);
            if(spec.Variant is >=21 and <=23){
                long amount=spec.Variant==23?0:60;_=SetCube(sibling.Id,amount+30);
                if(spec.Variant>=22)_=SetCube(sibling.Id,amount);
            }
            if(spec.Variant==30){
                var side=fixture.Store.FindCharacter(sibling.Id)!;var change=JsonNode.Parse(side.StateJson)!.AsObject();
                change["C32_sibling_probe"]=true;_=commit.Invoke(fixture.Store,[side,change.ToJsonString(),side.Level])??throw new InvalidDataException("Sibling old authority fixture");
            }
            var before=ReadJson(sql,query);var siblingBefore=ReadJson(sql,siblingQuery);
            var globalsBefore=ReadJson(sql,"SELECT globals_json FROM cn100_world");long rev=Revision(sql);
            if(spec.Fault)Sql(sql,"CREATE TRIGGER quest_abandon_fault BEFORE UPDATE ON cn100_characters FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='quest abandon failed'");
            var frames=new List<byte[]>();var attempts=new List<byte[]>();byte[]? attempted=null;
            var sendStates=new List<object>();
            stream.BeforeWrite=packet=>{
                attempts.Add(packet);
                sendStates.Add(new{Physical=ReadJson(sql,query),Revision=Revision(sql),Pending=s.PendingStoryWalk!=null,Selected=s.Selected,Accepted=s.AcceptedQuests.ToArray(),Roster=s.Roster.ToArray()});
                if(stream.Attempts==failAt)attempted=packet;else frames.Add(packet);
            };
            bool sendFailed=false;
            try {
                var args=new object?[core.GetParameters().Length];args[0]=stream;args[1]=s;args[2]="quest-abandon-proof-fixture";args[3]=(ushort)32;args[4]=spec.Body;
                await (Task)core.Invoke(game,args)!;
            }catch(IOException) when(failAt>0){sendFailed=true;}finally { if(spec.Fault)Sql(sql,"DROP TRIGGER quest_abandon_fault"); }
            if(failAt>0){
                if(!sendFailed||!s.TransportFailed||stream.Attempts!=failAt||attempted==null||frames.Count!=failAt-1)
                    throw new InvalidDataException("Source failed C32 prefix "+spec.Name);
            }else{
                stream.Position=0;var actual=new List<byte[]>();
                while(stream.Position<stream.Length)actual.Add(await Wire.ReadServerFrameAsync(stream,CancellationToken.None));
                if(actual.Count!=frames.Count||actual.Where((f,i)=>!f.AsSpan().SequenceEqual(frames[i])).Any())throw new InvalidDataException("Source recorded prefix mismatch "+spec.Name);
                var ack=frames.SingleOrDefault(f=>f[0]==1&&BitConverter.ToUInt16(f,1)==32)??throw new InvalidDataException("Missing C32 ACK "+spec.Name);
                if(ack[16]==0&&frames.Count!=1||ack[16]==1&&frames.Count is not (5 or 6))throw new InvalidDataException("Source C32 packet order "+spec.Name);
                if(spec.Variant is >=21 and <=24&&ack[16]!=0)throw new InvalidDataException("Source stale/retired accepted "+spec.Name);
            }
            var selectedAfter=s.Selected;var acceptedAfter=s.AcceptedQuests.ToArray();bool pendingAfter=s.PendingStoryWalk!=null;
            var rosterAfter=s.Roster.ToArray();var physicalAfter=ReadJson(sql,query);var siblingAfter=ReadJson(sql,siblingQuery);
            long afterRevision=Revision(sql);var globalsAfter=ReadJson(sql,"SELECT globals_json FROM cn100_world");
            object? retry=null;
            if(spec.Fault&&failAt==0){
                stream.Position=0;stream.SetLength(0);
                var retryFrames=new List<byte[]>();stream.BeforeWrite=packet=>retryFrames.Add(packet);
                var args=new object?[core.GetParameters().Length];args[0]=stream;args[1]=s;args[2]="quest-abandon-proof-retry";args[3]=(ushort)32;args[4]=spec.Body;
                await (Task)core.Invoke(game,args)!;
                if(retryFrames.Count!=5||retryFrames[0][16]!=1||s.PendingStoryWalk!=null)
                    throw new InvalidDataException("Source C32 SQL rollback retry");
                retry=new{Frames=retryFrames,Physical=ReadJson(sql,query),Globals=ReadJson(sql,"SELECT globals_json FROM cn100_world"),Revision=Revision(sql),Selected=s.Selected,Accepted=s.AcceptedQuests.ToArray(),Roster=s.Roster.ToArray()};
            }
            cases.Add(new{spec.Name,spec.Quest,spec.Body,spec.Fault,FailAt=failAt,Retired=spec.Variant==24,SelectedBefore=spec.Variant==13?null:row,SelectedAfter=selectedAfter,AcceptedAfter=acceptedAfter,PendingAfter=pendingAfter,
                Cached=cached,CachedSibling=cachedSibling,RosterBefore=rosterBefore,RosterAfter=rosterAfter,AcceptedBefore=acceptedBefore,CachedGlobals=cachedGlobals,CachedRevision=cachedRevision,PhysicalBefore=before,PhysicalAfter=physicalAfter,SiblingBefore=siblingBefore,SiblingAfter=siblingAfter,
                BeforeRevision=rev,AfterRevision=afterRevision,BeforeGlobals=globalsBefore,AfterGlobals=globalsAfter,
                Now=DateTimeOffset.UtcNow.ToUnixTimeSeconds(),Frames=frames,Attempts=attempts,SendStates=sendStates,Retry=retry});
        }
        File.WriteAllBytes(output,JsonSerializer.SerializeToUtf8Bytes(new{Schema=1,SourceCommit,RustCommit=rustCommit,Account=account,Cases=cases}));
        Console.WriteLine($"CSHARP_QUEST_ABANDON_PROOF_PASS cases={cases.Count} handler=C32 actual=dispatch-core mysql=true");
    }
}
