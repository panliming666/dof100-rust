using System.Buffers.Binary;
using System.Collections.Concurrent;
using System.Net;
using System.Net.Sockets;
using System.Reflection;
using System.Text;
using System.Text.Json;
using System.Text.Json.Nodes;
using FreshRoot;
using MySqlConnector;

const string Pin="68d38fbd5e2a26e6cbef6a500325a27299ddac1f";
const string Next3150Pin="fd72e69992bcdf9cf46257469944832420df8a28";
string phase="isolated-setup";
bool journeyGold=args.Length==2&&args[1]=="--a008-natural-journey-gold-source";
bool accelerationLevelReward=args.Length==2&&args[1]=="--ordinary-job2-acceleration-first-level-reward-source";
bool natural20Story3170=args.Length==2&&args[1]=="--ordinary-job2-natural20-story3170-source";
bool natural20Map10=natural20Story3170||args.Length==2&&args[1]=="--ordinary-job2-natural20-map10-source";
bool natural20Past=natural20Map10||args.Length==2&&args[1]=="--ordinary-job2-natural20-past-source";
bool accelerationFourth=natural20Past||args.Length==2&&args[1]=="--ordinary-job2-acceleration-fourth-clear-source";
bool accelerationThird=accelerationFourth||args.Length==2&&args[1]=="--ordinary-job2-acceleration-third-clear-source";
bool accelerationNext=accelerationThird||accelerationLevelReward||args.Length==2&&args[1]=="--ordinary-job2-acceleration-next-clear-source";
bool accelerationClear=accelerationNext||args.Length==2&&args[1]=="--ordinary-job2-acceleration-clear-source";
bool accelerationEntry=accelerationClear||args.Length==2&&args[1]=="--ordinary-job2-acceleration-entry-source";
bool accelerationConfirm=accelerationEntry||args.Length==2&&args[1]=="--ordinary-job2-acceleration-confirm-source";
bool ordinaryTutorial=journeyGold||accelerationConfirm||args.Length==2&&args[1]=="--ordinary-job2-tutorial-source";
bool controlled3147=args.Length==2&&args[1]=="--controlled-3147";
bool controlled3148=args.Length==2&&args[1]=="--controlled-3148-source";
bool controlled3149=args.Length==2&&args[1]=="--controlled-3149";
// New source-only continuation. Existing 3149 evidence keeps its original pin.
bool controlled3150ReadyRecovery=args.Length==2&&args[1]=="--controlled-3150-ready-recovery-source";
bool controlled3150PendingRecovery=args.Length==2&&args[1]=="--controlled-3150-pending-recovery-source";
bool controlled3151Adjacent=args.Length==2&&args[1]=="--controlled-3151-adjacent-source";
bool controlled3151Entry=controlled3151Adjacent||args.Length==2&&args[1]=="--controlled-3151-first-room-source";
bool controlled3151Accept=controlled3151Entry||args.Length==2&&args[1]=="--controlled-3151-accept-source";
bool controlled3150Settlement=controlled3151Accept||args.Length==2&&args[1]=="--controlled-3150-settlement-source";
bool controlled3150Terminal=controlled3150ReadyRecovery||controlled3150PendingRecovery||controlled3150Settlement||args.Length==2&&args[1]=="--controlled-3150-terminal-source";
bool controlled3150MiddleCells=controlled3150Terminal||args.Length==2&&args[1]=="--controlled-3150-middle-cells-source";
bool controlled3150WholeCell=controlled3150MiddleCells||args.Length==2&&args[1]=="--controlled-3150-whole-cell-source";
bool controlled3150Effects=controlled3150WholeCell||args.Length==2&&args[1]=="--controlled-3150-event-effects-source";
bool controlled3150OneEvent=controlled3150Effects||args.Length==2&&args[1]=="--controlled-3150-one-event-source";
bool controlled3150Adjacent=controlled3150OneEvent||args.Length==2&&args[1]=="--controlled-3150-next-cell-source";
bool controlled3150FirstReturn=controlled3150Adjacent||args.Length==2&&args[1]=="--controlled-3150-first-room-return-source";
bool controlled3150Cleanup=controlled3150FirstReturn||args.Length==2&&args[1]=="--controlled-3150-entry-cleanup";
bool controlled3150Directory=controlled3150Cleanup||args.Length==2&&args[1]=="--controlled-3150-entry-directory";
bool controlled3150=controlled3150Directory||args.Length==2&&args[1]=="--controlled-3150-entry-source";
bool natural3147First=args.Length==2&&args[1]=="--story-toby-natural3147-first-compare";
bool tobyParentCompare=natural3147First||args.Length==2&&args[1]=="--story-toby-parent-compare";
bool tobyMapCompare=tobyParentCompare||args.Length==2&&args[1]=="--story-toby-map-step-compare";
bool tobyCompare=tobyMapCompare||args.Length==2&&args[1]=="--story-toby-compare";
bool privateQuestCompare=args.Length==2&&args[1]=="--private-quest-isolation-compare";
bool privateQuestIsolation=privateQuestCompare||args.Length==2&&args[1]=="--private-quest-isolation";
try
{
    string Required(string key)=>Environment.GetEnvironmentVariable(key)??throw new InvalidDataException();
    bool Temporary(string value,string prefix,int count)=>value.StartsWith(prefix,StringComparison.Ordinal)&&value.Length==prefix.Length+count&&value[prefix.Length..].All(c=>c is >= '0' and <= '9' or >= 'a' and <= 'f');
    bool controlled10100=args.Length==2&&args[1]=="--controlled-10100";
    bool nameDecoration=args.Length==2&&args[1]=="--controlled-name-decoration";
    bool nextEntryCompare=tobyCompare||args.Length==2&&args[1]=="--story-next-entry-compare";
    bool storyHandInCompare=privateQuestCompare||nextEntryCompare||args.Length==2&&args[1]=="--story-hand-in-compare";
    bool storyReturnObserve=args.Length==2&&args[1]=="--story-return-observe";
    bool storyCompare=storyReturnObserve||storyHandInCompare||args.Length==2&&args[1]=="--story-compare";
    bool nextEntrySource=nextEntryCompare||args.Length==2&&args[1]=="--story-next-entry-source";
    bool storyHandIn=privateQuestIsolation||storyHandInCompare||nextEntrySource||args.Length==2&&args[1]=="--story-hand-in";
    bool storyOnly=storyCompare||storyHandIn||args.Length==2&&args[1]=="--story-only";
    if((args.Length!=1&&!storyOnly&&!controlled10100&&!controlled3147&&!controlled3148&&!controlled3149&&!controlled3150&&!nameDecoration&&!ordinaryTutorial)||Required("SOURCE_COMMIT")!=((controlled3150||ordinaryTutorial||tobyCompare)?Next3150Pin:Pin))throw new InvalidDataException();
    string connection=Required("CN100_MYSQL_CONNECTION");
    var options=new MySqlConnectionStringBuilder(connection);
    string user=Required("NATURAL_PREFLIGHT_SQL_USER"), account=Required("NATURAL_PREFLIGHT_OWNER");
    string loginSecret=Required("NATURAL_PREFLIGHT_LOGIN_SECRET"), mac=Required("NATURAL_PREFLIGHT_MAC");
    if(options.Server!="127.0.0.1"||options.Port!=33360||options.UserID!=user||!Temporary(user,"cn100_audit_",12)||
       !Temporary(options.Password,"",48)||!options.Database.StartsWith("dnf100_natural_source_",StringComparison.Ordinal)||
       options.Database.Length=="dnf100_natural_source_".Length||!options.Database["dnf100_natural_source_".Length..].All(char.IsAsciiDigit)||
       !Temporary(account,"natural_",8)||!Temporary(loginSecret,"",48)||!Temporary(mac,"",12))
        throw new InvalidDataException();
    Encoding.RegisterProvider(CodePagesEncodingProvider.Instance);
    string output=Path.GetFullPath(args[0]),dir=Path.GetDirectoryName(output)!;
    Directory.CreateDirectory(dir);
    var cfg=new AppConfig(); CharStore.InitializeMySql(cfg);
    var log=new FileLog(Path.Combine(dir,"source-log"));
    var store=new CharStore(cfg,log,Path.Combine(dir,"source-world"));
    if(store.Counts()!=(0,0)||!store.CreateAccount(account,loginSecret)||store.ListCharacters(account).Any())
        throw new InvalidDataException();

    Physical Capture(){
        using var sql=new MySqlConnection(connection);sql.Open();
        string[] Rows(string query){using var cmd=new MySqlCommand(query,sql);using var reader=cmd.ExecuteReader();var values=new List<string>();while(reader.Read())values.Add(reader.GetString(0));return values.ToArray();}
        var accounts=Rows("SELECT snapshot_json FROM cn100_accounts ORDER BY ordinal_value,account_id");
        var characters=Rows("SELECT snapshot_json FROM cn100_characters ORDER BY ordinal_value,character_id");
        var docs=new List<PhysicalDocument>();
        using(var cmd=new MySqlCommand("SELECT document_key,revision,payload FROM cn100_documents ORDER BY document_key",sql))
        using(var reader=cmd.ExecuteReader())while(reader.Read())docs.Add(new(reader.GetString(0),reader.GetInt64(1),reader.GetString(2)));
        using var world=new MySqlCommand("SELECT revision,globals_json FROM cn100_world WHERE singleton=1",sql);using var w=world.ExecuteReader();
        if(!w.Read())throw new InvalidDataException();
        return new(w.GetInt64(0),w.GetString(1),accounts,characters,docs.ToArray());
    }
    CharRow? Role(Physical physical)=>physical.Characters.Select(raw=>JsonSerializer.Deserialize<CharRow>(raw)!).SingleOrDefault(r=>r.AccountId==account);
    object? Progress(Physical physical){
        var row=Role(physical);
        if(row==null)return null;
        var state=JsonNode.Parse(row.StateJson)!.AsObject();
        return new {
            row.Id,row.Job,row.Level,Exp=CharStore.GetExp(row),Fatigue=CharStore.GetFatigue(row),
            Tutorial=CharStore.IsTutorialFinished(row),Accepted=CharStore.GetAcceptedQuests(row).Order().ToArray(),Completed=CharStore.GetCompletedQuests(row).Order().ToArray(),
            Gold=CharStore.GetGold(row),Cera=CharStore.GetCera(row),
            Inventory=state["inventory"],Equipment=state["equipment"]
        };
    }
    void Need(bool yes){if(!yes)throw new InvalidOperationException();}
    var initial=Capture();Need(initial.Characters.Length==0&&initial.Accounts.Length==1);
    var pending=new AuthPending();var auth=new AuthHttpHost(store,log,pending);
    using var stop=new CancellationTokenSource();var authLoop=auth.RunAsync(stop.Token);
    var listener=new TcpListener(IPAddress.Loopback,0);listener.Start();
    var game=new GameServer(cfg,store,log,pending);
    var defaults=game.Activities.Read();
    game.Activities.Update(defaults.Revision,false,defaults.Events.Select(e=>e with{Enabled=false}).ToArray());
    var gameLoop=game.RunAsync(listener,stop.Token);
    var online=(ConcurrentDictionary<int,GameSession>)typeof(GameServer).GetField("_online",BindingFlags.Instance|BindingFlags.NonPublic)!.GetValue(game)!;
    using var client=new NativeClient();
    var cases=new List<object>();
    var storyReadiness=new List<object>();
    static ushort Opcode(byte[] frame)=>BinaryPrimitives.ReadUInt16LittleEndian(frame.AsSpan(1));
    static bool Has(byte[][] frames,ushort op)=>frames.Any(f=>f[0]==0&&Opcode(f)==op);
    static bool Reply(byte[][] frames,ushort op,bool ok=true)=>frames.Any(f=>f[0]==1&&Opcode(f)==op&&f.Length>16&&f[16]==(ok?1:0));
    GameSession? Current(Physical p){
        var role=Role(p);
        if(role==null||!online.TryGetValue(role.Id,out var s))return null;
        Need(s.Selected?.Id==role.Id&&s.Account==account);
        return s;
    }
    object? Runtime(Physical p){
        var s=Current(p);
        return s==null?null:new {s.Phase,s.Town,s.Area,s.MapId,s.DungeonId,s.InLoginRoom,Quest=s.ActiveDungeonRoute?.Quest??0};
    }
    // The fixture observes only the original production handler's ordinary
    // responses and state in a fresh isolated role; never assign a phase,
    // experience, quest, entry, completed actor, or wallet to the session.
    ushort[] observedNotifications=storyHandIn&&!storyHandInCompare
        ? [21,23,24,27,28,29,30,31,34,35,37,38,342,561]
        : [21,23,24,27,28,29,30,31,34,35,37,38,561];
    ushort[] observedReplies=storyHandIn&&!storyHandInCompare
        ? [4,5,7,15,16,31,33,34,37,39,42,45,46,120,475]
        : [4,5,15,16,31,34,37,39,42,45,46,120,475];
    ushort[] handInNotifications=[21,23,24,27,28,29,30,31,34,35,37,38,342,561];
    ushort[] handInReplies=[4,5,7,15,16,31,33,34,36,37,39,42,45,46,120,475];
    bool CompareNextEntryStep(string name)=>nextEntryCompare&&
        (name.StartsWith("meeting-handin-",StringComparison.Ordinal)||name.StartsWith("next-scene-",StringComparison.Ordinal));
    bool CompareHandInStep(string name)=>storyHandInCompare&&!CompareNextEntryStep(name)&&
        (name.StartsWith("handin-",StringComparison.Ordinal)||name.StartsWith("next-",StringComparison.Ordinal));
    object[] Signals(string name,byte[][] frames){
        bool tobyStep=tobyCompare&&name.StartsWith("toby-",StringComparison.Ordinal);
        var notifications=tobyParentCompare&&name.StartsWith("toby-parent-",StringComparison.Ordinal)?handInNotifications.Concat(new ushort[]{14,53}).ToArray():CompareHandInStep(name)||CompareNextEntryStep(name)||tobyStep?handInNotifications:observedNotifications;
        var replies=CompareHandInStep(name)||CompareNextEntryStep(name)||tobyStep?handInReplies:observedReplies;
        return frames.Where(f=>f.Length>16&&
            (f[0]==0&&(notifications.Contains(Opcode(f))||(nextEntryCompare&&name=="next-scene-door-rejected"&&Opcode(f)==488))||f[0]==1&&replies.Contains(Opcode(f))))
            .Select(f=>(object)new {Class=(int)f[0],Opcode=Opcode(f),Success=f[0]==1?(int?)f[16]:null}).ToArray();
    }
    // Private observations of the same genuine source role only. The actual
    // source entry ticks and its sampled card remain local to this run.
    var handInFacts=new List<object>();
    object HandInPhysical(Physical physical){
        var row=Role(physical)??throw new InvalidOperationException();
        var state=JsonNode.Parse(row.StateJson)!.AsObject();
        var owner=Current(physical);
        var worn=new JsonObject();
        if(state["durability"] is JsonObject durability)
            foreach(var pair in durability)
                if(int.TryParse(pair.Key,out int key)&&key>=65536)
                    worn[pair.Key]=pair.Value?.DeepClone();
        static bool NoPending(JsonObject state,string key)=>state[key]==null||state[key] is JsonObject{Count:0};
        return new{
            Role=row.Id,Selected=owner!=null,GrowType=CharStore.GetGrowType(row),
            Accepted=state["accepted_quests"]?.DeepClone(),Completed=state["completed_quests"]?.DeepClone(),
            Wisdom=state["wisdom_map_ready"]?.DeepClone(),NpcReady=state["npc_quest_ready"]?.DeepClone(),
            StoryReady=CharStore.WisdomReady(row,3145),NextReady=state["npc_quest_ready"]?["4873"]?.GetValue<bool>()==true,
            StoryRemaining=CharStore.QuestRemaining(row,3145),NextRemaining=CharStore.QuestRemaining(row,4873),
            Entry=state["story_clear_entry"]!.GetValue<long>(),Receipts=state["dungeon_reward_receipts"]?.DeepClone(),
            NoPending=NoPending(state,"pending_story_cards")&&NoPending(state,"pending_story_card_mail"),
            WornDurability=worn,Location=owner==null?null:new{owner.Town,owner.Area,owner.X,owner.Y,owner.Dir}
        };
    }
    var nextEntryFacts=new List<object>();
    object NextEntryPhysical(Physical physical){
        var row=Role(physical)??throw new InvalidOperationException();
        var live=Current(physical);
        var accepted=CharStore.GetAcceptedQuests(row);
        var completed=CharStore.GetCompletedQuests(row);
        var effective=QuestCatalog.EffectiveAccepted(row,accepted);
        bool parent=effective.Contains(3146u);
        bool first=effective.Contains(3157u);
        return new{
            ParentAvailable=live?.Phase=="Town"&&!parent&&QuestCatalog.CanAccept(row,3146,game.Activities)&&
                QuestCatalog.Available(row,game.Activities).Contains(3146u),
            ParentRemaining=parent?(uint?)CharStore.QuestRemaining(row,3146):null,
            FirstStepRemaining=first?(uint?)CharStore.QuestRemaining(row,3157):null,
            NextStepAccepted=accepted.Contains(3054u),NextStepActive=effective.Contains(3054u),
            FirstStepPending=parent&&first&&EpicQuests.NextStep(3146,completed)==3157u,
            ParentPending=parent&&!EpicQuests.QuestClearReady(row,3146),
            Runtime=live==null?null:new{
                live.Phase,live.Town,live.Area,live.DungeonId,live.MapId,
                Quest=live.ActiveDungeonRoute?.Quest??0,
                Loaded=live.Phase=="Dungeon"&&live.PendingRoom==null&&live.LoadedRooms.Values.Contains(live.MapId),
                live.SettlementStarted,live.SettlementPublished,
                NoPendingObject=live.PendingStoryObject==null,
                live.Kills,DestroyedCount=live.DestroyedQuestObjects.Count,GroundCount=live.GroundDrops.Count()
            }
        };
    }
    var tutorialWear=new List<object>();int tutorialWearEligible=0;
    object ObserveTutorialWear(string name,Physical before,Physical after,bool eligible,byte[][] frames){
        var prior=Role(before)!;var current=Role(after)!;
        Need(prior.Id==current.Id&&prior.AccountId==current.AccountId&&prior.Job==9&&current.Job==9);
        var a=JsonNode.Parse(prior.StateJson)!.AsObject();var b=JsonNode.Parse(current.StateJson)!.AsObject();
        Need(JsonNode.DeepEquals(a["equipment"],b["equipment"])&&JsonNode.DeepEquals(a["inventory"],b["inventory"])&&
            CharStore.GetGold(prior)==CharStore.GetGold(current)&&CharStore.GetCera(prior)==CharStore.GetCera(current));
        Need(before.Accounts.SequenceEqual(after.Accounts)&&before.Documents.SequenceEqual(after.Documents));
        var worn=CharStore.GetEquipment(prior).Where(e=>e.ItemId is >0 and <=int.MaxValue&&
            (e.EquipSlot is >=11 and <=16||e.EquipSlot==CharStore.OffHandSlot)).OrderBy(e=>e.EquipSlot).ToArray();
        Need(worn.Select(e=>e.EquipSlot).SequenceEqual(Enumerable.Range(11,6)));
        var limits=worn.Select(e=>new{Part=e.EquipSlot,Item=e.ItemId,Max=RepairCatalog.MaxDurability((int)e.ItemId)}).ToArray();
        Need(limits.All(e=>e.Max is >=20 and <=45));
        var oldRaw=a["durability"];var newRaw=b["durability"];
        Need(oldRaw==null||oldRaw is JsonObject);Need(newRaw==null||newRaw is JsonObject);
        var oldMap=oldRaw as JsonObject??new JsonObject();var newMap=newRaw as JsonObject??new JsonObject();
        int changed=0,armor=0;
        foreach(string key in oldMap.Select(p=>p.Key).Concat(newMap.Select(p=>p.Key)).Distinct()){
            bool oldPresent=oldMap.TryGetPropertyValue(key,out var oldValue);
            bool newPresent=newMap.TryGetPropertyValue(key,out var newValue);
            if(oldPresent==newPresent&&JsonNode.DeepEquals(oldValue,newValue))continue;
            var limit=limits.SingleOrDefault(e=>(65536+e.Part).ToString()==key)??throw new InvalidOperationException();
            Need(eligible&&newPresent&&newValue is JsonValue);
            int previous=oldPresent?oldValue!.GetValue<int>():limit.Max;
            int next=newValue!.GetValue<int>();
            Need(previous>0&&previous<=limit.Max&&next==previous-1);
            changed++;if(limit.Part is >=12 and <=16)armor++;
        }
        Need(armor<=1&&changed<=2&&(changed>0||JsonNode.DeepEquals(oldRaw,newRaw)));
        Need(frames.Count(f=>f[0]==0&&Opcode(f)==14)==changed);
        bool xp=CharStore.GetExp(current)>CharStore.GetExp(prior);
        bool finish=!CharStore.IsTutorialFinished(prior)&&CharStore.IsTutorialFinished(current);
        Need(xp==(name!="tutorial-repeat")&&finish==(name=="tutorial-fight-15"));
        if(eligible)Need(after.Revision-before.Revision==(xp?1:0)+(changed>0?1:0)+(finish?1:0));
        else Need(changed==0);
        return new{Name=name,Eligible=eligible,Before=oldRaw?.DeepClone(),After=newRaw?.DeepClone(),
            Limits=limits,XpCommit=xp,FinishCommit=finish,WearCommit=changed>0};
    }
    async Task<byte[][]> Step(string name,ushort op,byte[] body,bool zero=false){
        phase=name;
        bool settlementDiagnostic=storyOnly&&name=="story-settlement";
        if(settlementDiagnostic)phase="story-settlement-before-capture";
        var now=DateTimeOffset.UtcNow.ToUnixTimeMilliseconds();var before=Capture();
        bool compareHandIn=CompareHandInStep(name);
        bool compareNextEntry=CompareNextEntryStep(name);
        object? handInBefore=compareHandIn||compareNextEntry?HandInPhysical(before):null;
        object? sceneBefore=compareNextEntry?NextEntryPhysical(before):null;
        bool tutorialKill=!ordinaryTutorial&&op==39&&(name.StartsWith("tutorial-fight-",StringComparison.Ordinal)||name=="tutorial-repeat");
        bool eligible=false;
        if(tutorialKill){
            var owner=Current(before)??throw new InvalidOperationException();
            var role=Role(before)??throw new InvalidOperationException();
            var layout=TutorialCatalog.Routes.Single(r=>r.Job==9&&!r.EventOnly);
            Need(role.Job==9&&owner.Phase=="Dungeon"&&owner.DungeonId==layout.Dungeon&&
                TutorialCatalog.Find(layout.Dungeon)!.Rooms.Any(r=>r.Id==owner.MapId)&&!owner.PlayerDead&&
                !owner.SettlementStarted&&!owner.SettlementPublished);
            eligible=name!="tutorial-repeat"&&(owner.KilledByMap.GetValueOrDefault(owner.MapId)?.Count??0)==0;
        }
        if(settlementDiagnostic)phase="story-settlement-dispatch";
        var frames=await client.Exchange(op,body);
        if(settlementDiagnostic)phase="story-settlement-after-capture";
        var after=Capture();
        if(zero)Need(JsonSerializer.Serialize(before)==JsonSerializer.Serialize(after));
        if(compareHandIn)handInFacts.Add(new{Name=name,Before=handInBefore,After=HandInPhysical(after)});
        if(compareNextEntry){
            if(name=="next-scene-door-rejected"){
                int denied=Array.FindIndex(frames,f=>f.Length>16&&f[0]==1&&Opcode(f)==45&&f[16]==0);
                int feedback=Array.FindIndex(frames,f=>f.Length>16&&f[0]==0&&Opcode(f)==488);
                Need(denied>=0&&feedback>denied&&frames.Count(f=>f.Length>16&&f[0]==0&&Opcode(f)==488)==2);
            }
            if(name=="meeting-handin-4873"||name=="meeting-handin-reselect-role"){
                var actualRow=Role(after)??throw new InvalidOperationException();
                var raw=JsonNode.Parse(actualRow.StateJson)!.AsObject();
                Need(raw["completed_quests"] is JsonArray done&&done.Select(x=>x!.GetValue<uint>()).SequenceEqual(new uint[]{3145,4873})&&
                    raw["accepted_quests"] is JsonArray{Count:0}&&raw["wisdom_map_ready"] is JsonObject{Count:0}&&
                    raw["npc_quest_ready"] is JsonObject{Count:0});
            }
            nextEntryFacts.Add(new{Name=name,Before=handInBefore,After=HandInPhysical(after),
                SceneBefore=sceneBefore,SceneAfter=NextEntryPhysical(after)});
        }
        if(tutorialKill){phase=name+"-wear";tutorialWear.Add(ObserveTutorialWear(name,before,after,eligible,frames));if(eligible)tutorialWearEligible++;phase=name;}
        if(storyCompare&&name.StartsWith("story-",StringComparison.Ordinal)){
            var priorRole=Role(before);var nextRole=Role(after);
            storyReadiness.Add(new{Name=name,Before=priorRole!=null&&CharStore.WisdomReady(priorRole,3145),
                After=nextRole!=null&&CharStore.WisdomReady(nextRole,3145)});
        }
        cases.Add(new{Name=name,Opcode=op,Body=body,Now=now,Zero=zero,BeforeRevision=before.Revision,AfterRevision=after.Revision,
            Before=Progress(before),After=Progress(after),Runtime=Runtime(after),Signals=Signals(name,frames)});
        return frames;
    }
    async Task ConnectNormal(NativeClient target){
        phase="natural-login";
        var loginBody=JsonSerializer.SerializeToUtf8Bytes(new{account,password=loginSecret,mac});
        using(var http=new TcpClient()){
            await http.ConnectAsync(IPAddress.Loopback,AuthHttpHost.Port);
            using var stream=http.GetStream();using var timeout=new CancellationTokenSource(TimeSpan.FromSeconds(20));
            byte[] header=Encoding.ASCII.GetBytes($"POST /auth/login HTTP/1.1\r\nHost: localhost\r\nContent-Length: {loginBody.Length}\r\nConnection: close\r\n\r\n");
            await stream.WriteAsync(header,timeout.Token);await stream.WriteAsync(loginBody,timeout.Token);
            using var buffer=new MemoryStream();await stream.CopyToAsync(buffer,timeout.Token);
            Need(Encoding.UTF8.GetString(buffer.ToArray()).StartsWith("HTTP/1.1 200 ",StringComparison.Ordinal));
        }
        await target.Client.ConnectAsync((IPEndPoint)listener.LocalEndpoint);
        using(var timeout=new CancellationTokenSource(TimeSpan.FromSeconds(20))){
            var welcome=await target.Read(timeout.Token);Need(welcome[0]==1&&Opcode(welcome)==1);
            await target.Send(585,new byte[8].Concat(Encoding.ASCII.GetBytes(mac)).ToArray(),timeout.Token);
        }
        var mid=new List<byte>();Wire.PutU32(mid,(uint)account.Length);mid.AddRange(Encoding.ASCII.GetBytes(account));mid.Add(0);Wire.PutU32(mid,0);mid.Add(0);Wire.PutU32(mid,0);Wire.PutU32(mid,512);mid.AddRange(new byte[512+12+2]);
        Need(Reply(await target.Exchange(1,mid.ToArray()),1));
        Need((await target.Exchange(8,[])).Any(f=>Opcode(f)==2));
    }
    try{
        byte[] name=[],create=[];
        if(ordinaryTutorial){
            // Verified normal source CharStore creation from the fixed A115 fixture.
            // This is not a client C5 claim or a seeded level/quest/asset.
            phase="ordinary-job2-source-create";
            byte grow=CharStore.NormalizeCareer(2,1);
            Need(grow==1&&SkillBranches.HasBranch(2,grow));
            var made=store.CreateCharacter(account,"战歌预览见证",2,0,grow)??throw new InvalidOperationException();
            Need(made.AccountId==account&&made.Job==2&&made.Level==1&&made.Slot==0&&CharStore.GetGrowType(made)==grow);
            await ConnectNormal(client);
        }else{
            await ConnectNormal(client);
            name=Encoding.GetEncoding(54936).GetBytes("自然主线九");
            create=new byte[5+name.Length+4+4];
            create[0]=9;BitConverter.GetBytes((uint)name.Length).CopyTo(create,1);name.CopyTo(create,5);create[5+name.Length+2]=255;
            Need(Reply(await Step("fresh-create",5,create),5));
        }
        if(controlled10100)phase="controlled-10100-fresh-created";
        var born=Role(Capture())!;
        Need(born.Level==1&&born.Job==(ordinaryTutorial?2:9)&&CharStore.GetExp(born)==0&&!CharStore.IsTutorialFinished(born)&&CharStore.GetFatigue(born)==156);
        if(ordinaryTutorial)Need(CharStore.GetGrowType(born)==1&&born.AccountId==account);
        if(controlled3147){
            var summary=await Controlled3147Story.RunAsync(store,game,born,Capture,Role,Current,Step,
                Quest,Area,OrdinaryRoomMove,label=>phase=label,Pin,Required("RUST_COMMIT"));
            phase="controlled-private-summary";
            // Aggregate isolated source evidence only; never export the
            // raw prior state, account, packet cases or sampled item IDs.
            File.WriteAllBytes(output,JsonSerializer.SerializeToUtf8Bytes(summary));
            Console.WriteLine("CSHARP_CONTROLLED_3147_PASS rooms=6 kills=39 ready=1 settled=1 card=1 handin=1 controlled-prior=true");
            return;
        }
        if(controlled3148){
            var summary=await Controlled3148Story.RunAsync(store,game,born,Capture,Role,Current,Step,
                Quest,Area,OrdinaryRoomMove,label=>phase=label,Pin,Required("RUST_COMMIT"));
            phase="controlled-fourth-private-summary";
            File.WriteAllBytes(output,JsonSerializer.SerializeToUtf8Bytes(summary));
            Console.WriteLine("CSHARP_CONTROLLED_3148_PASS rooms=6 kills=25 ready=1 settled=1 card=1 handin=1 next4875=1 controlled-prior=true");
            return;
        }
        if(controlled10100){
            async Task<CharRow> ReconnectControlled(){
                phase="controlled-10100-relogin-close";
                client.Dispose();
                for(int wait=0;wait<100&&Current(Capture())!=null;wait++)await Task.Delay(20);
                Need(Current(Capture())==null);
                using var back=new NativeClient();
                phase="controlled-10100-relogin-open";
                await ConnectNormal(back);
                phase="controlled-10100-relogin-select";
                Need(Reply(await back.Exchange(4,[0,0]),4));
                phase="controlled-10100-relogin-town";
                Need(Has(await back.Exchange(36,Controlled10100Story.ExitHome()),23));
                var actual=Role(Capture())??throw new InvalidDataException();
                Need(Current(Capture())?.Town==39&&Current(Capture())?.Area==0);
                return actual;
            }
            var result=await Controlled10100Story.RunAsync(store,game,born,Capture,Role,Current,Step,
                ReconnectControlled,label=>phase=label,Pin,Required("RUST_COMMIT"));
            phase="controlled-10100-private-summary";
            File.WriteAllBytes(output,JsonSerializer.SerializeToUtf8Bytes(result));
            Console.WriteLine("CSHARP_CONTROLLED_10100_PASS accepted=1 ready=1 handin=1 duplicate-zero=1 relogin=1 controlled-prior=true");
            return;
        }
        if(controlled3149||controlled3150){
            var result=await Controlled3149Story.RunAsync(store,game,born,Capture,Role,Current,Step,
                Quest,Area,OrdinaryRoomMove,label=>phase=label,controlled3150?Next3150Pin:Pin,Required("RUST_COMMIT"),
                observeNext3150:controlled3150,captureNext3150Directory:controlled3150Directory,
                observeNext3150Cleanup:controlled3150Cleanup,observeNext3150FirstReturn:controlled3150FirstReturn,
                observeNext3150Adjacent:controlled3150Adjacent,observeNext3150OneEvent:controlled3150OneEvent,
                observeNext3150Effects:controlled3150Effects,observeNext3150WholeCell:controlled3150WholeCell,observeNext3150MiddleCells:controlled3150MiddleCells,observeNext3150Terminal:controlled3150Terminal,observeNext3150Settlement:controlled3150Settlement,observeNext3150ReadyRecovery:controlled3150ReadyRecovery,observeNext3150PendingRecovery:controlled3150PendingRecovery,observeNext3151Accept:controlled3151Accept,observeNext3151Entry:controlled3151Entry,observeNext3151Adjacent:controlled3151Adjacent);
            phase=controlled3150?"controlled-3150-private-summary":"controlled-3149-private-summary";
            File.WriteAllBytes(output,JsonSerializer.SerializeToUtf8Bytes(result));
            Console.WriteLine(controlled3150ReadyRecovery
                ?"CSHARP_CONTROLLED_3150_READY_RECOVERY_PASS actual-terminal=1 no-settlement=1 no-card=1"
                :controlled3150PendingRecovery
                ?"CSHARP_CONTROLLED_3150_PENDING_RECOVERY_PASS actual-terminal=1 settled=1 reserved-card=1 recovered-on-select=1 handin=1 repeat-zero=2 no-paid-card-claim=1"
                :controlled3151Adjacent
                ?"CSHARP_CONTROLLED_3151_ADJACENT_PASS first-room=1 wrong-door-zero=1 move-zero=1 second-load-zero=1 map=76182 no-combat=1 rest=600 no-reward=1"
                :controlled3151Entry
                ?"CSHARP_CONTROLLED_3151_FIRST_ROOM_PASS accepted=1 wrong-gate-zero=1 entry-debit=1 layered=1 first-load-zero=1 incomplete-return=1 rest=600 no-reward=1"
                :controlled3151Accept
                ?"CSHARP_CONTROLLED_3151_ACCEPT_PASS prerequisite-denied=1 prior3150=1 accepted=1 repeat-zero=1 reselect=1 exact-physical=1 no-entry=1"
                :controlled3150Settlement
                ?"CSHARP_CONTROLLED_3150_SETTLEMENT_PASS actual-terminal=1 settled=1 card=1 returned=1 ready-reselect=1 handin=1 repeat-zero=2 next3151=1 no-ground-pickup=1 no-paid-card-claim=1"
                :controlled3150Terminal
                ?"CSHARP_CONTROLLED_3150_TERMINAL_PASS prior-events=19 final-events=7 target=76176 ready=1 clear=1 settlement-published=0 no-pickup=1 no-card=1 no-handin=1"
                :controlled3150MiddleCells
                ?"CSHARP_CONTROLLED_3150_MIDDLE_CELLS_PASS middle-events=14 prior-events=5 next-map=76175 move-zero=2 load-zero=2 no-settlement=1 incomplete-return=1 rest=600"
                :controlled3150WholeCell
                ?"CSHARP_CONTROLLED_3150_WHOLE_CELL_PASS second-events=5 next-map=76173 move-zero=1 load-zero=1 no-settlement=1 incomplete-return=1 rest=600"
                :controlled3150Effects
                ?"CSHARP_CONTROLLED_3150_EVENT_EFFECTS_PASS provider-equal=1 physical-exact=1 duplicate-zero=1 no-clear=1 no-pickup=1 no-settlement=1 incomplete-return=1 rest=600"
                :controlled3150OneEvent
                ?"CSHARP_CONTROLLED_3150_ONE_EVENT_PASS actual-event=1 duplicate-zero=1 no-clear=1 no-pickup=1 no-settlement=1 incomplete-return=1 rest=600"
                :controlled3150Adjacent
                ?"CSHARP_CONTROLLED_3150_ADJACENT_PASS first-load-zero=1 nonadjacent-zero=1 next-cell=76172 next-enemies=5 move-zero=1 second-load-zero=1 incomplete-return=1 rest=600 no-reward=1"
                :controlled3150FirstReturn
                ?"CSHARP_CONTROLLED_3150_FIRST_RETURN_PASS actual-entry-match=1 first-load-zero=1 incomplete-return=1 rest=600 roster-return=1 reselect=1 no-reward=1"
                :controlled3150Cleanup
                ?"CSHARP_CONTROLLED_3150_CLEANUP_PASS actual-entry-match=1 roster-return=1 reselect=1 paid-fatigue-preserved=1 no-reward=1"
                :controlled3150Directory
                ?"CSHARP_CONTROLLED_3150_DIRECTORY_PASS prior3149=actual accepted=1 maps=6 first-map=76171 first-actors=2 first-enemies=0 actual-entry-match=1"
                :controlled3150
                ?"CSHARP_CONTROLLED_3150_ENTRY_PASS prior3149=actual accepted=1 wrong-gate-zero=1 fresh-entry=1 controlled-prior=true"
                :"CSHARP_CONTROLLED_3149_PASS rooms=6 kills=31 ready=1 settled=1 card=1 handin=1 controlled-prior=true");
            return;
        }
        if(nameDecoration){
            var result=await ControlledNameDecoration.RunAsync(store,born,Capture,Role,Current,Step,
                value=>phase=value,Pin,Required("RUST_COMMIT"));
            File.WriteAllBytes(output,JsonSerializer.SerializeToUtf8Bytes(result));
            Console.WriteLine("CSHARP_NAME_DECORATION_ACTUAL_PASS selected=1 town=1 reselect=1 controlled-preheld=true");
            return;
        }
        Need(Reply(await Step("select",4,[0,0]),4));
        Need(Current(Capture())?.Phase=="Town");

        var route=ordinaryTutorial?TutorialCatalog.For(born):TutorialCatalog.Routes.Single(x=>x.Job==9&&!x.EventOnly);
        var layout=TutorialCatalog.Find(route.Dungeon)!;
        var rooms=layout.Rooms.ToArray();Need(rooms.Length==(ordinaryTutorial?4:7));
        if(ordinaryTutorial)Need(!route.EventOnly&&route.Dungeon==7110&&rooms.Select(x=>x.Id).SequenceEqual(new uint[]{53118,53119,53120,53121}));
        var begin=await Step("tutorial-begin",120,[]);
        Need(Reply(begin,15)&&Reply(begin,16)&&Has(begin,29));
        int kills=0,notices=0;bool duplicate=false;
        for(int index=0;index<rooms.Length;index++){
            var room=rooms[index];
            var load=await Step("tutorial-load-"+index,37,[]);
            var session=Current(Capture())!;
            Need(Reply(load,37)&&Has(load,30)&&session.Phase=="Dungeon"&&session.DungeonId==route.Dungeon&&session.MapId==room.Id);
            var enemies=TutorialCatalog.Map(room.Id)!.Enemies;
            foreach(var actor in enemies){
                // Fixed native tutorial path already established by source
                // catalog; only a currently loaded original enemy in this
                // one actual role/room. No source/fixture state grants kills.
                Need(session.MapId==room.Id&&session.Phase=="Dungeon"&&
                    session.KilledByMap.GetValueOrDefault(room.Id)?.Contains((uint)actor)!=true);
                var placement=Packets.BaseRoomMonsters(room.Id).Single(a=>a.Item1==actor&&a.Item5!=1&&!Packets.IsExtendedFriend(room.Id,a.Item1));
                var before=Role(Capture())!;
                uint exp=checked(Packets.MonsterKillExp(placement.Item3,before.Level,1.0,session.DungeonDifficulty)*2);
                byte[] body=new byte[38];BitConverter.GetBytes((uint)actor).CopyTo(body,0);
                var death=await Step("tutorial-fight-"+kills,39,body);kills++;
                var after=Role(Capture())!;
                Need(Has(death,38)&&CharStore.GetExp(after)==CharStore.GetExp(before)+exp&&
                    session.KilledByMap.GetValueOrDefault(room.Id)?.Contains((uint)actor)==true);
                notices+=death.Count(f=>f[0]==0&&Opcode(f)==31);
                if(!duplicate){
                    var replay=await Step("tutorial-repeat",39,body,true);
                    Need(!Has(replay,31));duplicate=true;
                }
            }
            if(index+1<rooms.Length){
                byte[] move=new byte[64];move[0]=(byte)(index+1);
                var moved=await Step("tutorial-next-"+index,45,move);
                Need(Reply(moved,45)&&Has(moved,29));
            }
        }
        var completed=Role(Capture())!;
        if(ordinaryTutorial){
            // The original room layout has seven real enemies. Experience
            // is observed per original actor above, never copied from job9.
            phase="ordinary-job2-source-terminal";
            var terminal=Current(Capture())??throw new InvalidOperationException();
            Need(kills==7&&notices==1&&terminal.Op31Sent&&terminal.SettlementStarted&&CharStore.IsTutorialFinished(completed)&&completed.AccountId==account&&completed.Job==2);
            ulong terminalExp=CharStore.GetExp(completed);
            var settled=await Step("tutorial-finish",46,new byte[16]);
            Need(!Has(settled,34)&&!Has(settled,35)&&!Reply(settled,46)&&CharStore.GetExp(Role(Capture())!)==terminalExp);
            var beforeConfirm=Role(Capture())!;
            ulong expected=beforeConfirm.Level<2?Math.Max(CharStore.GetExp(beforeConfirm),CharStore.TotalExpForLevel(2)):CharStore.GetExp(beforeConfirm);
            var confirmed=await Step("tutorial-level-confirm",475,[]);
            var actual=Role(Capture())!;
            Need(Reply(confirmed,475)&&actual.Level==2&&CharStore.GetExp(actual)==expected&&CharStore.IsTutorialFinished(actual));
            var returned=await Step("tutorial-return",42,[]);
            var ordinaryHome=Current(Capture())!;
            Need(Reply(returned,42)&&ordinaryHome.Phase=="Town"&&ordinaryHome.Town==38&&ordinaryHome.Area==0&&!ordinaryHome.InLoginRoom&&CharStore.GetFatigue(Role(Capture())!)==156);
            var rejected=await Step("tutorial-restart-reject",120,[]);
            Need(!Reply(rejected,16)&&Current(Capture())?.Phase=="Town"&&CharStore.GetExp(Role(Capture())!)==expected);
            Need(CharStore.GetAcceptedQuests(Role(Capture())!).Count==0&&CharStore.GetCompletedQuests(Role(Capture())!).Count==0);
            if(journeyGold){
                // A008 independent continuation from this actual ordinary tutorial,
                // with no quest acceptance, artificial actor, gold or drop.
                phase="a008-actual-activity";
                int day=DateOnly.FromDateTime(DateTimeOffset.UtcNow.ToOffset(TimeSpan.FromHours(8)).DateTime.AddHours(-6)).DayNumber;
                long beginTick=Environment.TickCount64;
                var beforeSwitch=Capture();var setting=game.Activities.Read();
                var active=game.Activities.Update(setting.Revision,true,setting.Events.Select(e=>e with{Enabled=e.Id==389}).ToArray());
                Need(active.Revision==setting.Revision+1&&active.MasterEnabled&&active.Events.Where(e=>e.Enabled).Select(e=>e.Id).SequenceEqual(new ushort[]{389})&&game.Activities.VisibleEventIds().SequenceEqual(new ushort[]{312,389,414,462,482,2449}));
                Need(JsonSerializer.Serialize(beforeSwitch)==JsonSerializer.Serialize(Capture()));
                var heartbeat=await client.Exchange(1715,new byte[16]);
                Need(Reply(heartbeat,1715)&&Has(heartbeat,1292)&&Has(heartbeat,1785));
                var own=Current(Capture())!;Need(own==ordinaryHome&&own.Phase=="Town"&&own.Town==38&&own.Area==0&&own.Selected?.Id==actual.Id&&own.Selected.AccountId==account);
                Need(own.JourneyShown is { } shown&&shown.Character==actual.Id&&shown.Day==day&&shown.Version>0);
                PhysicalDocument JourneyDoc(Physical p)=>p.Documents.Single(a008X=>a008X.Key=="auction-mailbox");
                var earned=JsonNode.Parse(JourneyDoc(Capture()).Raw)!["Festivals"]![account]!["Journey"]!;
                Need(earned["Day"]!.GetValue<int>()==day&&earned["LoginDay"]!.GetValue<int>()==day&&earned["Progress"]![0]!.GetValue<long>()==1&&earned["Progress"]![7]!.GetValue<long>()==0);
                phase="a008-actual-ordinary-gate";
                await client.Exchange(36,[38,0,0,0,1,194,1,234,0,5]);
                await client.Exchange(35,[194,1,74,1,2,0,0]);
                await client.Exchange(36,[38,0,0,0,2,44,1,250,0,5]);
                Need(own.Phase=="Town"&&own.Town==38&&own.Area==2&&own.SpecialRunKind==0&&own.PartyId==0);
                var a008Selector=await client.Exchange(15,[]);Need(Reply(a008Selector,15)&&Has(a008Selector,27));
                int fatigue=CharStore.GetFatigue(Role(Capture())!);
                byte[] a008Selection=[3,0,0,0,0];
                var a008Entered=await client.Exchange(16,a008Selection);
                Need(Reply(a008Entered,16)&&Has(a008Entered,29)&&own.Phase=="DungeonSelect"&&own.DungeonId==3&&own.ActiveDungeonRoute==null&&own.SirocoChainQuest==0&&CharStore.GetFatigue(Role(Capture())!)==fatigue-1);
                var a008Loaded=await client.Exchange(37,[]);Need(Reply(a008Loaded,37)&&own.Phase=="Dungeon");
                phase="a008-real-source-rng";
                DungeonGroundDrop? sample=null;int killed=0;
                foreach(int index in new[]{0,1,3,4,2,4,5}){
                    if(sample!=null||killed>=32||own.SettlementStarted)break;
                    uint map=Packets.DungeonRooms(3)[index];
                    if(own.MapId!=map){
                        Need(Packets.TryOrdinaryRoomCoordinates(3,index,map,out var a008X,out var a008Y));
                        var a008Moved=await client.Exchange(45,[a008X,a008Y]);Need(Reply(a008Moved,45)&&Has(a008Moved,29)&&own.MapId==map);
                        var a008Ready=await client.Exchange(37,[]);Need(Reply(a008Ready,37)&&own.Phase=="Dungeon");
                    }
                    foreach(var actor in Packets.BaseRoomMonsters(map)){
                        if(sample!=null||killed>=32||own.SettlementStarted)break;
                        if(own.KilledByMap.TryGetValue(map,out var dead)&&dead.Contains(actor.Item1))continue;
                        var existing=own.GroundDrops.Keys.ToHashSet();
                        var a008Death=await client.Exchange(39,BitConverter.GetBytes((uint)actor.Item1));killed++;
                        Need(own.Phase=="Dungeon"&&own.MapId==map&&own.KilledByMap.TryGetValue(map,out var killedHere)&&killedHere.Contains(actor.Item1));
                        var first=own.GroundDrops.Values.Where(a008X=>!existing.Contains(a008X.Key)&&a008X.Map==map&&a008X.Item==0&&a008X.Count>0&&!a008X.Picked).OrderBy(a008X=>a008X.Key).FirstOrDefault();
                        if(first==null)continue;
                        bool announced=a008Death.Where(f=>f[0]==0&&Opcode(f)==38&&f[15]==0).Any(f=>{
                            var a008Body=f.AsSpan(16);if(a008Body.Length<9||BinaryPrimitives.ReadUInt16LittleEndian(a008Body)!=(ushort)actor.Item1)return false;
                            int a008Count=BinaryPrimitives.ReadUInt16LittleEndian(a008Body.Slice(2));if(a008Body.Length!=9+a008Count*161)return false;
                            for(int a008N=0;a008N<a008Count;a008N++){var a008Row=a008Body.Slice(4+a008N*161,161);
                                if(BinaryPrimitives.ReadUInt32LittleEndian(a008Row)==first.Key&&BinaryPrimitives.ReadUInt16LittleEndian(a008Row.Slice(4))==first.Scene&&BinaryPrimitives.ReadUInt32LittleEndian(a008Row.Slice(6))==0&&BinaryPrimitives.ReadUInt32LittleEndian(a008Row.Slice(10))==first.Count)return true;}
                            return false;
                        });
                        Need(announced);sample=first;
                    }
                }
                if(sample==null){phase="a008-no-natural-gold-sample";throw new InvalidOperationException();}
                var drop=sample;
                // A special seven-symbol gold title or terminal room belongs
                // to a separate verified boundary; never reroll or pick another.
                phase="a008-first-gold-scope";
                Need(!own.SettlementStarted&&!own.SettlementPublished&&drop.Count is >0 and <1000000&&drop.Count is not (7 or 77 or 777 or 1777)&&Environment.TickCount64-beginTick<45000);
                var a008Before=Capture();var a008Old=Role(a008Before)!;
                int amount=checked((int)drop.Count),gold=checked(CharStore.GetGold(a008Old)+amount);
                string receipt=$"pickup:{own.DungeonEnteredAt.UtcTicks}:{drop.Key}";
                var expectedState=JsonNode.Parse(a008Old.StateJson)!.AsObject();
                var receipts=expectedState["dungeon_reward_receipts"]?.DeepClone() as JsonObject??new JsonObject();
                Need(!receipts.ContainsKey(receipt));receipts[receipt]=true;expectedState["dungeon_reward_receipts"]=receipts;expectedState["gold"]=gold;
                var expectedWorld=JsonNode.Parse(a008Before.Globals)!;
                var adv=expectedWorld["AdventureAccounts"]![account]!;
                var ledger=ChallengeLedger.Read(adv["ChallengeState"]?.GetValue<string>());
                var completedChallenges=ledger.Finished.ToDictionary(a008X=>a008X.Key,a008X=>a008X.Value);
                foreach(var rule in ChallengeCatalog.Rules.Where(a008X=>a008X.Kind=="gain gold"))ledger.Add(rule,amount);
                Need(ledger.Finished.OrderBy(a008X=>a008X.Key).SequenceEqual(completedChallenges.OrderBy(a008X=>a008X.Key)));
                if(ledger.Dirty)adv["ChallengeState"]=JsonSerializer.Serialize(ledger);
                var expectedDoc=JsonNode.Parse(JourneyDoc(a008Before).Raw)!;
                var j=expectedDoc["Festivals"]![account]!["Journey"]!.AsObject();
                Need(j["Day"]!.GetValue<int>()==day&&j["LoginDay"]!.GetValue<int>()==day&&j["Progress"]![7]!.GetValue<long>()==0);
                j["Progress"]![7]=1;j["Version"]=checked(j["Version"]!.GetValue<long>()+1);
                phase="a008-actual-pickup";
                var pickup=await client.Exchange(43,BitConverter.GetBytes(drop.Key));
                var a008After=Capture();var credited=Role(a008After)!;
                Need(CharStore.GetGold(credited)==gold&&own.GroundDrops[drop.Key].Picked&&own.GroundDrops[drop.Key].Count==amount);
                Need(JsonNode.DeepEquals(JsonNode.Parse(credited.StateJson),expectedState));
                var oldPhysical=JsonNode.Parse(a008Before.Characters.Single())!;
                oldPhysical["StateJson"]=credited.StateJson;
                Need(a008Before.Accounts.SequenceEqual(a008After.Accounts)&&a008After.Characters.Length==1&&JsonNode.DeepEquals(oldPhysical,JsonNode.Parse(a008After.Characters.Single())));
                Need(a008After.Revision==a008Before.Revision+1&&JsonNode.DeepEquals(expectedWorld,JsonNode.Parse(a008After.Globals)));
                Need(JourneyDoc(a008After).Revision==JourneyDoc(a008Before).Revision+1&&JsonNode.DeepEquals(expectedDoc,JsonNode.Parse(JourneyDoc(a008After).Raw))&&a008Before.Documents.Where(a008X=>a008X.Key!="auction-mailbox").SequenceEqual(a008After.Documents.Where(a008X=>a008X.Key!="auction-mailbox")));
                void PickupFrames(byte[][] frames){
                    var a008Ack=frames.Where(f=>f[0]==1&&Opcode(f)==43).ToArray();
                    var point=frames.Where(f=>f[0]==0&&Opcode(f)==39).ToArray();
                    var wallet=frames.Where(f=>f[0]==0&&Opcode(f)==14).ToArray();
                    Need(a008Ack.Length==1&&a008Ack[0][15]==0&&a008Ack[0].AsSpan(16).SequenceEqual(new byte[]{1})&&point.Length==1&&point[0][15]==0&&wallet.Length==1&&wallet[0][15]==0);
                    Need(point[0].AsSpan(16).SequenceEqual(Packets.PickupGoldResult39(drop.Key,(ushort)actual.Id,(uint)amount))&&wallet[0].AsSpan(16).SequenceEqual(Packets.GoldWallet14((uint)gold)));
                }
                PickupFrames(pickup);
                phase="a008-repeat";
                var repeat=await client.Exchange(43,BitConverter.GetBytes(drop.Key));PickupFrames(repeat);
                Need(JsonSerializer.Serialize(a008After)==JsonSerializer.Serialize(Capture())&&Environment.TickCount64-beginTick<45000);
                // Close the isolated activity a008Before normal incomplete return;
                // no settlement or reward request is sent.
                var enabled=game.Activities.Read();game.Activities.Update(enabled.Revision,false,enabled.Events.Select(e=>e with{Enabled=false}).ToArray());
                phase="a008-normal-return";
                var a008Back=await client.Exchange(42,[]);
                Need(Reply(a008Back,42)&&own.Phase=="Town"&&!Has(a008Back,34)&&!Has(a008Back,35)&&CharStore.GetGold(Role(Capture())!)==gold&&JourneyDoc(Capture())==JourneyDoc(a008After));
                phase="a008-normal-exit";
                using(var a008Token=new CancellationTokenSource(TimeSpan.FromSeconds(20))){
                    await client.Send(3,[0],a008Token.Token);
                    var a008Ack=await client.Read(a008Token.Token);Need(a008Ack[0]==1&&Opcode(a008Ack)==3&&a008Ack.AsSpan(16).SequenceEqual(new byte[]{1,0,0,0,0}));
                    Need(await client.Client.GetStream().ReadAsync(new byte[1],a008Token.Token)==0);
                }
                for(int a008Wait=0;a008Wait<100&&Current(Capture())!=null;a008Wait++)await Task.Delay(20);
                Need(Current(Capture())==null&&JourneyDoc(Capture())==JourneyDoc(a008After));
                using(var a008Fresh=new NativeClient()){
                    phase="a008-a008Fresh-auth";await ConnectNormal(a008Fresh);Need(Reply(await a008Fresh.Exchange(4,[0,0]),4)&&Reply(await a008Fresh.Exchange(1715,new byte[16]),1715));
                    Need(Current(Capture()) is {Phase:"Town"} a008Retained&&a008Retained.Selected?.Id==actual.Id&&CharStore.GetGold(Role(Capture())!)==gold&&JourneyDoc(Capture())==JourneyDoc(a008After));
                    using var a008Token=new CancellationTokenSource(TimeSpan.FromSeconds(20));await a008Fresh.Send(3,[0],a008Token.Token);
                    var a008Ack=await a008Fresh.Read(a008Token.Token);Need(a008Ack[0]==1&&Opcode(a008Ack)==3&&a008Ack.AsSpan(16).SequenceEqual(new byte[]{1,0,0,0,0}));
                    Need(await a008Fresh.Client.GetStream().ReadAsync(new byte[1],a008Token.Token)==0);
                }
                for(int a008Wait=0;a008Wait<100&&Current(Capture())!=null;a008Wait++)await Task.Delay(20);
                Need(Current(Capture())==null&&DateOnly.FromDateTime(DateTimeOffset.UtcNow.ToOffset(TimeSpan.FromHours(8)).DateTime.AddHours(-6)).DayNumber==day&&JourneyDoc(Capture())==JourneyDoc(a008After));
                File.WriteAllBytes(output,JsonSerializer.SerializeToUtf8Bytes(new{SourceCommit=Next3150Pin,RustCommit=Required("RUST_COMMIT"),Job=2,Level=2,ActualNaturalGold=true,OneJourneyPickup=true,RepeatZero=true,FreshRetained=true}));
                Console.WriteLine("CSHARP_A008_NATURAL_JOURNEY_GOLD_PASS actual_auth=2 natural_lv2=1 actual_ordinary_entry=1 actual_rng_gold=1 one_source_pickup_fact=1 repeat_zero=1 fresh_retained=1 no_seed_or_claim=true");
                return;
            }
            if(accelerationConfirm){
                int Day()=>DateOnly.FromDateTime(DateTimeOffset.UtcNow.ToOffset(TimeSpan.FromHours(8)).DateTime.AddHours(-6)).DayNumber;
                int accDay=Day();Need(DateOnly.FromDateTime(DateTimeOffset.UtcNow.AddMinutes(4).ToOffset(TimeSpan.FromHours(8)).DateTime.AddHours(-6)).DayNumber==accDay&&!ModCatalog.CollectionEnabled);
                long accMono=Environment.TickCount64;
                bool Key(byte[] f,int cls,ushort op)=>f.Length>=16&&f[0]==cls&&Opcode(f)==op;
                byte[] Body(byte[] f)=>f.AsSpan(16).ToArray();
                long Num(JsonNode j,string k)=>j[k]!.GetValue<long>();
                JsonNode Global(Physical p)=>JsonNode.Parse(p.Globals)!;
                void Equal(JsonNode a,JsonNode b)=>Need(JsonNode.DeepEquals(a,b));
                void Same(Physical a,Physical b)=>Need(a.Revision==b.Revision&&a.Globals==b.Globals&&a.Accounts.SequenceEqual(b.Accounts)&&a.Characters.SequenceEqual(b.Characters)&&a.Documents.SequenceEqual(b.Documents));
                void EqualRole(Physical a,Physical b)=>Need(a.Accounts.SequenceEqual(b.Accounts)&&a.Characters.SequenceEqual(b.Characters));
                PhysicalDocument? MarketDoc(Physical p)=>p.Documents.SingleOrDefault(d=>d.Key=="auction-mailbox");
                void Configure(bool enabled){var accPrior=game.Activities.Read();var accBefore=Capture();var accOld=accPrior.Events.Single(e=>e.Id==2107);var accNext=game.Activities.Update(accPrior.Revision,enabled,accPrior.Events.Select(e=>e with{Enabled=enabled&&e.Id==2107}).ToArray());var accEntry=accNext.Events.Single(e=>e.Id==2107);Need(accOld.StartUtc==null&&accOld.EndUtc==null&&accEntry.StartUtc==null&&accEntry.EndUtc==null&&accNext.Revision==accPrior.Revision+1&&accNext.MasterEnabled==enabled&&accEntry.Enabled==enabled&&accNext.Events.Any(e=>e.Id==2403&&!e.Enabled)&&accNext.Events.Where(e=>e.Enabled).All(e=>e.Id==2107)&&BladeSongCatalog.IsOpen(accNext)==enabled);Same(accBefore,Capture());}
                async Task Exit(NativeClient peer){using var accToken=new CancellationTokenSource(TimeSpan.FromSeconds(20));await peer.Send(3,[0],accToken.Token);var accAck=await peer.Read(accToken.Token);Need(Key(accAck,1,3)&&Body(accAck).SequenceEqual(new byte[]{1,0,0,0,0}));byte[] one=new byte[1];Need(await peer.Client.GetStream().ReadAsync(one,accToken.Token)==0);long accStart=Environment.TickCount64;while(online.ContainsKey(actual.Id)&&Environment.TickCount64-accStart<5000)await Task.Delay(20);Need(online.Count==0);}
                void Prompt(byte[][] accFrames,bool active){var all=accFrames.Where(f=>Key(f,0,1605)||Key(f,0,1606)).ToArray();byte[] acc=new byte[14];acc[1]=1;BinaryPrimitives.WriteInt32LittleEndian(acc.AsSpan(2),active?1:0);BinaryPrimitives.WriteInt32LittleEndian(acc.AsSpan(6),1);BinaryPrimitives.WriteInt32LittleEndian(acc.AsSpan(10),active?1:0);Need(all.Length==2&&Key(all[0],0,1605)&&Body(all[0]).SequenceEqual(acc)&&Key(all[1],0,1606)&&Body(all[1]).SequenceEqual(new byte[12]));}
                void View(byte[][] accFrames,bool first){byte[] info=new byte[43];info[0]=1;info[4]=(byte)(first?0:1);var views=accFrames.Where(f=>Key(f,0,1589)||Key(f,0,2085)).ToArray();Need(views.Length==2&&Key(views[0],0,1589)&&Body(views[0]).SequenceEqual(info)&&Key(views[1],0,2085)&&Body(views[1]).SequenceEqual(new byte[808]));}
                async Task Ready(NativeClient peer){var accBefore=Capture();var readyActor=Current(accBefore)??throw new InvalidOperationException();Need(readyActor.Selected?.Id==actual.Id&&readyActor.Phase=="Town"&&readyActor.Town==38&&readyActor.PartyId==0&&readyActor.SpecialRunKind==0&&readyActor.AccelerationRun==null&&readyActor.GrowthRun==null&&readyActor.MiangRun==null);var accReply=await peer.Exchange(1715,new byte[16]);Need(accReply.Any(f=>Key(f,1,1715)&&Body(f).SequenceEqual(new byte[]{1,0,0,0,0}))&&ReferenceEquals(Current(Capture()),readyActor)&&readyActor.BackpackInitSent&&!readyActor.EntryQuestSyncPending);Same(accBefore,Capture());}
                // New original-only continuation. All inputs are the genuine prior
                // same-owner natural Lv20 selection above; no state is installed by the oracle.
                // Deliberately detached source fixture continuation, not a standalone oracle.
// Insert only after actual natural 9503 and actual OrdinaryPastNatural20 success.
// Existing fixture supplies Need, Capture, Role, Current, account, game,
// NativeClient, Opcode/Has/Reply. No persistent or runtime fields assigned.
// Source-only next ordinary quest, after actual complete map10 in the same current actor.
long story3170RestBefore=0,story3170RestAfter=0;
Physical Verify3170RestLeave(Physical prior,long startedBefore,long startedAfter,long exitBefore,long exitAfter)
{
    var saved=Capture();
    var old=Role(prior)??throw new InvalidDataException();var row=Role(saved)??throw new InvalidDataException();
    int remaining=CharStore.RestSeconds(old),after=CharStore.RestSeconds(row);
    Need(remaining>0&&after>0&&startedBefore<=startedAfter&&startedAfter<=exitBefore&&exitBefore<=exitAfter&&exitAfter-startedBefore<30000);
    // Real source TownRest.Current is ceil remaining milliseconds.
    // The actual reset and unregister operations occur inside observed
    // monotonic intervals; no clock substitution or synthetic duration.
    int lower=Math.Max(0,remaining-(int)((exitAfter-startedBefore)/1000));
    int upper=Math.Max(0,remaining-(int)((exitBefore-startedAfter)/1000));
    Need(after>=lower&&after<=upper);
    var expected=JsonNode.Parse(old.StateJson)!.AsObject();expected["town_rest_seconds"]=after;
    Need(saved.Revision==prior.Revision+(remaining==after?0:1)&&saved.Globals==prior.Globals&&saved.Accounts.SequenceEqual(prior.Accounts)&&saved.Documents.SequenceEqual(prior.Documents)&&saved.Characters.Length==1&&
         JsonNode.DeepEquals(JsonSerializer.SerializeToNode(old with{StateJson=expected.ToJsonString()}),JsonSerializer.SerializeToNode(row)));
    if(remaining==after)Same(prior,saved);
    return saved;
}
async Task<Physical> Ordinary3170AfterMap10(NativeClient peer,Physical before)
{
    const uint quest=3170,dungeon=13,map=57912;
    phase="natural20-3170-eligible";
    Same(before,Capture());
    var row=Role(before)??throw new InvalidDataException();
    var actor=Current(before)??throw new InvalidDataException();
    Need(row.Id==actual.Id&&row.AccountId==account&&row.Job==2&&CharStore.GetGrowType(row)==1&&row.Level>=20&&
         CharStore.GetCompletedQuests(row).Contains(3169u)&&CharStore.GetCompletedQuests(row).Contains(3167u)&&
         !CharStore.GetCompletedQuests(row).Contains(quest)&&CharStore.GetAcceptedQuests(row).Count==0&&
         actor.Phase=="Town"&&actor.Town==40&&actor.Area==7&&actor.SpecialRunKind==0&&actor.PartyId==0&&
         actor.BackpackInitSent&&!actor.EntryQuestSyncPending&&CharStore.GetFatigue(row)==143&&
         PastQuests.CanAcceptKnownQuest(row,quest)&&QuestCatalog.CharacterEligible(row,quest)&&QuestCatalog.CanAccept(row,quest,game.Activities));
    var layout=SirocoQuestChain.ForQuest(quest);
    Need(layout!=null&&layout.Dungeon==dungeon&&layout.First==map&&layout.Boss==57918&&layout.Target==57918&&
         layout.Rooms.Select(q=>q.Id).SequenceEqual(new uint[]{57912,57913,57914,57915,57916,57917,57918}));
    phase="natural20-3170-accept";
    byte[] request=new byte[4];request[0]=31;BinaryPrimitives.WriteUInt16LittleEndian(request.AsSpan(2),(ushort)quest);
    var accepted=await peer.Exchange(31,request);
    Need(Reply(accepted,31)&&Has(accepted,561)&&Has(accepted,342)&&Has(accepted,21));
    var acceptedPhysical=Capture();var acceptedRow=Role(acceptedPhysical)??throw new InvalidDataException();
    var expectedState=JsonNode.Parse(row.StateJson)!.AsObject();expectedState["accepted_quests"]=new JsonArray(JsonValue.Create(quest));
    var expectedRow=row with{StateJson=expectedState.ToJsonString()};
    Need(acceptedPhysical.Revision==before.Revision+1&&acceptedPhysical.Globals==before.Globals&&acceptedPhysical.Accounts.SequenceEqual(before.Accounts)&&
         acceptedPhysical.Documents.SequenceEqual(before.Documents)&&acceptedPhysical.Characters.Length==1&&
         JsonNode.DeepEquals(JsonSerializer.SerializeToNode(expectedRow),JsonSerializer.SerializeToNode(acceptedRow))&&
         CharStore.GetAcceptedQuests(acceptedRow).SequenceEqual(new[]{quest})&&SirocoQuestChain.ForDungeon(dungeon,CharStore.GetAcceptedQuests(acceptedRow),acceptedRow)?.Quest==quest);
    var repeat=await peer.Exchange(31,request);Need(Reply(repeat,31));Same(acceptedPhysical,Capture());
    phase="natural20-3170-select";
    var select=await peer.Exchange(15,[]);Need(Reply(select,15)&&Has(select,27));phase="natural20-3170-select-physical";Same(acceptedPhysical,Capture());
    phase="natural20-3170-enter-exchange";
    byte[] entry=new byte[5];BinaryPrimitives.WriteUInt32LittleEndian(entry,dungeon);
    var entered=await peer.Exchange(16,entry);var enteredPhysical=Capture();var enteredRow=Role(enteredPhysical)??throw new InvalidDataException();actor=Current(enteredPhysical)??throw new InvalidDataException();
    phase="natural20-3170-enter-ack";Need(Reply(entered,16)&&Has(entered,29));
    phase="natural20-3170-enter-map";Need(actor.Phase=="DungeonSelect"&&actor.DungeonId==dungeon&&actor.MapId==map);
    phase="natural20-3170-enter-route";Need(actor.SirocoChainQuest==quest&&actor.ActiveDungeonRoute?.Quest==quest&&actor.SpecialRunKind==0&&actor.Kills==0&&actor.DungeonEnteredAt!=default);
    var paidState=JsonNode.Parse(acceptedRow.StateJson)!.AsObject();paidState["fatigue"]=142;var paidRow=acceptedRow with{StateJson=paidState.ToJsonString()};
    phase="natural20-3170-enter-physical";Need(enteredPhysical.Revision==acceptedPhysical.Revision+1&&enteredPhysical.Globals==acceptedPhysical.Globals&&enteredPhysical.Accounts.SequenceEqual(acceptedPhysical.Accounts)&&enteredPhysical.Documents.SequenceEqual(acceptedPhysical.Documents)&&enteredPhysical.Characters.Length==1);
    phase="natural20-3170-enter-role";Need(JsonNode.DeepEquals(JsonSerializer.SerializeToNode(paidRow),JsonSerializer.SerializeToNode(enteredRow)));
    phase="natural20-3170-enter-panel";var room=entered.Single(f=>Key(f,0,29));byte[] panel=room[15]==1?Wire.ZlibDecompress(room[16..]):room[16..];
    Need(panel.Length==111&&panel[0]==3&&panel[1]==1&&panel[13]==1&&BinaryPrimitives.ReadUInt32LittleEndian(panel.AsSpan(14))==map&&panel[18]==4&&panel.AsSpan(107).SequenceEqual(new byte[]{0,0,0,255}));
    // ExtendedRooms applies the later explicit room override over the gzip
    // catalog: APC440 is a visible friendly placement, never a hostile actor.
    phase="natural20-3170-enter-actors";
    uint[] expectedIds=[402,403,404,440],expectedCodes=[77,65488,77,2012],expectedPlacement=[0,1,2,0],expectedTeams=[100,0,100,0];
    byte[] types=[0,0,0,5],friends=[0,1,0,1];
    var original=Packets.BaseRoomMonsters(map);
    Need(original.Length==4&&original.Where(m=>!Packets.IsExtendedFriend(map,m.Item1)).Select(m=>(uint)m.Item1).SequenceEqual(new uint[]{402,404}));
    for(int i=0;i<4;i++){
        int off=19+22*i;
        Need(BinaryPrimitives.ReadUInt16LittleEndian(panel.AsSpan(off))==0&&BinaryPrimitives.ReadUInt32LittleEndian(panel.AsSpan(off+2))==expectedPlacement[i]&&
             BinaryPrimitives.ReadUInt16LittleEndian(panel.AsSpan(off+6))==expectedIds[i]&&BinaryPrimitives.ReadUInt32LittleEndian(panel.AsSpan(off+8))==expectedCodes[i]&&
             panel[off+12]==22&&panel[off+13]==types[i]&&panel[off+14]==0&&panel[off+15]==0&&panel[off+16]==255&&
             BinaryPrimitives.ReadUInt32LittleEndian(panel.AsSpan(off+17))==expectedTeams[i]&&panel[off+21]==friends[i]);
    }
    phase="natural20-3170-enter-load";var loaded=await peer.Exchange(37,[]);actor=Current(Capture())??throw new InvalidDataException();
    Need(Reply(loaded,37)&&Has(loaded,30)&&actor.Phase=="Dungeon"&&actor.MapId==map&&actor.ActiveDungeonRoute?.Quest==quest&&actor.Kills==0&&!actor.SettlementStarted&&!actor.SettlementPublished);
    phase="natural20-3170-enter-load-physical";Same(enteredPhysical,Capture());
    phase="natural20-3170-retreat";
    Need(CharStore.RestSeconds(enteredRow)==0&&!CharStore.PcRestProtected(enteredRow,DateTimeOffset.UtcNow));
    story3170RestBefore=Environment.TickCount64;
    var returned=await peer.Exchange(42,[]);story3170RestAfter=Environment.TickCount64;
    var retreated=Capture();actor=Current(retreated)??throw new InvalidDataException();
    Need(Reply(returned,42)&&Has(returned,23)&&!Has(returned,34)&&!Has(returned,35)&&actor.Phase=="Town"&&actor.Town==40&&actor.Area==7&&
        actor.MapId==map&&actor.DungeonId==dungeon&&actor.SirocoChainQuest==quest&&actor.ActiveDungeonRoute?.Quest==quest&&actor.Kills==0&&!actor.SettlementStarted&&!actor.SettlementPublished);
    phase="natural20-3170-retreat-rest";
    var retreatedRow=Role(retreated)??throw new InvalidDataException();
    var restState=JsonNode.Parse(enteredRow.StateJson)!.AsObject();restState["town_rest_seconds"]=600;
    Need(CharStore.RestSeconds(retreatedRow)==600&&retreated.Revision==enteredPhysical.Revision+1&&retreated.Globals==enteredPhysical.Globals&&retreated.Accounts.SequenceEqual(enteredPhysical.Accounts)&&retreated.Documents.SequenceEqual(enteredPhysical.Documents)&&retreated.Characters.Length==1&&
         JsonNode.DeepEquals(JsonSerializer.SerializeToNode(enteredRow with{StateJson=restState.ToJsonString()}),JsonSerializer.SerializeToNode(retreatedRow)));
    return retreated;
}

async Task<Physical> OrdinaryMap10AfterPast(NativeClient peer,Physical past)
{
    void ExactPhysical(Physical a,Physical b)=>Need(a.Revision==b.Revision&&a.Globals==b.Globals&&a.Accounts.SequenceEqual(b.Accounts)&&a.Characters.SequenceEqual(b.Characters)&&a.Documents.SequenceEqual(b.Documents));
    CharRow Own(Physical p)=>Role(p)??throw new InvalidOperationException("source ordinary owner missing");
    GameSession Actor()=>Current(Capture())??throw new InvalidOperationException("source ordinary actor missing");
    byte[] Payload(byte[] f)=>f[15]==1?Wire.ZlibDecompress(f[16..]):f[16..];
    byte[] Only(byte[][] frames,ushort op){
        var group=frames.Where(f=>f[0]==0&&Opcode(f)==op).ToArray();Need(group.Length==1);
        return Payload(group[0]);
    }
    string Bag(CharRow row,uint omit=0)=>JsonSerializer.Serialize(CharStore.GetInventory(row).Where(x=>omit==0||x.ItemId!=omit).GroupBy(x=>x.ItemId).OrderBy(g=>g.Key).Select(g=>new{Item=g.Key,Count=g.Sum(x=>(long)x.Count)}));
    long Held(CharRow row,uint item)=>CharStore.GetInventory(row).Where(x=>x.ItemId==item).Sum(x=>(long)x.Count);
    ExactPhysical(past,Capture());
    var initial=Own(past);var gate=Actor();
    Need(initial.AccountId==account&&initial.Level==20&&initial.Job==2&&CharStore.GetGrowType(initial)==1&&
         CharStore.GetCompletedQuests(initial).Contains(3161u)&&CharStore.GetCompletedQuests(initial).Contains(3167u)&&
         !CharStore.GetAcceptedQuests(initial).Any(q=>q is 3163u or 3164u)&&
         CharStore.IsTutorialFinished(initial)&&TownResume.RegionAccessAllowed(initial,40,7)&&
         gate.Phase=="Town"&&gate.Town==38&&gate.Area==1&&gate.BackpackInitSent&&!gate.EntryQuestSyncPending);
    // Exact public source gate movement already independently actual in #574;
    // now only after genuine natural Lv20 and genuine original prior quest save.
    phase="natural20-map10-public-gate";
    byte[] exit=new byte[7];BitConverter.GetBytes((ushort)450).CopyTo(exit,0);BitConverter.GetBytes((ushort)340).CopyTo(exit,2);exit[4]=5;
    Need(Has(await peer.Exchange(35,exit),23));
    gate=Actor();Need(gate.Phase=="Town"&&gate.Town==38&&gate.Area==0&&gate.X==622&&gate.Y==196);
    const ushort targetX=300,targetY=200;
    Need(new TownResume(40,7,targetX,targetY,5).Allowed(Own(Capture())));
    byte[] precheck=new byte[17];BitConverter.GetBytes(40u).CopyTo(precheck,0);precheck[4]=7;precheck[16]=3;
    Need(Reply(await peer.Exchange(745,precheck),745));
    byte[] move=new byte[20];BitConverter.GetBytes(40u).CopyTo(move,0);move[4]=7;BitConverter.GetBytes(targetX).CopyTo(move,5);BitConverter.GetBytes(targetY).CopyTo(move,7);move[9]=5;
    BitConverter.GetBytes(gate.Town).CopyTo(move,10);move[14]=(byte)gate.Area;
    Need(Has(await peer.Exchange(36,move),23));gate=Actor();
    Need(gate.Town==40&&gate.Area==7&&gate.X==targetX&&gate.Y==targetY&&gate.Phase=="Town");
    var select=await peer.Exchange(15,[]);Need(Reply(select,15)&&Has(select,27));
    var preEntry=Own(Capture());int fatigue=CharStore.GetFatigue(preEntry);
    phase="natural20-map10-entry";
    byte[] enter=new byte[5];BitConverter.GetBytes(10u).CopyTo(enter,0);
    var entered=await peer.Exchange(16,enter);var actor=Actor();var paid=Own(Capture());
    Need(Reply(entered,16)&&Has(entered,29)&&actor.Phase=="DungeonSelect"&&actor.DungeonId==10&&actor.MapId==58597&&
         actor.SpecialRunKind==0&&actor.SirocoChainQuest==0&&(actor.ActiveDungeonRoute?.Quest??0)==0&&
         CharStore.GetFatigue(paid)==fatigue-1&&CharStore.GetExp(paid)==CharStore.GetExp(preEntry)&&Bag(paid)==Bag(preEntry));
    int paidFatigue=fatigue-1;var entry=actor.DungeonEnteredAt;Need(entry!=default);
    uint[] maps=[58597,58598,58599,58601,58602,58603,58604,58605];
    byte[] xs=[0,1,1,2,1,1,1,2],ys=[4,4,3,3,2,1,0,0];
    int[] counts=[4,7,11,8,6,12,20,10],firstIds=[402,406,413,424,432,438,450,470];
    int[] visits=[0,1,2,3,2,4,5,6,7];
    Need(Packets.DungeonRooms(10).SequenceEqual(maps)&&Packets.DungeonFirstRoom(10)==maps[0]&&counts.Sum()==78);
    var roomMethod=typeof(GameServer).GetMethod("RoomMonstersFor",System.Reflection.BindingFlags.Instance|System.Reflection.BindingFlags.NonPublic)!;
    var visited=new HashSet<uint>();int kills=0,clears=0;
    for(int visit=0;visit<visits.Length;visit++){
        int index=visits[visit];uint map=maps[index];bool revisit=!visited.Add(map);
        phase="natural20-map10-room-"+visit;
        Physical? revisitPhysical=revisit?Capture():null;
        if(revisit)Need(actor.LoadedRooms.TryGetValue((xs[index],ys[index]),out uint loadedMap)&&loadedMap==map);
        byte[][] roomFrames=entered;
        if(visit>0){
            int prior=visits[visit-1];
            Need(Math.Abs(xs[prior]-xs[index])+Math.Abs(ys[prior]-ys[index])==1&&actor.Phase=="Dungeon"&&!actor.SettlementStarted);
            roomFrames=await peer.Exchange(45,[xs[index],ys[index]]);Need(Reply(roomFrames,45)&&Has(roomFrames,29));
        }
        actor=Actor();Need(actor.MapId==map&&actor.DungeonId==10&&actor.DungeonEnteredAt==entry&&(visit==0?actor.Phase=="DungeonSelect":actor.Phase is "DungeonSelect" or "Dungeon"));
        var baseActors=Packets.BaseRoomMonsters(map);
        Need(baseActors.Length==counts[index]&&baseActors.Select(x=>(int)x.Item1).SequenceEqual(Enumerable.Range(firstIds[index],counts[index]))&&
             baseActors.All(x=>x.Item2!=0&&x.Item3==20&&x.Item4!=5&&x.Item5!=1&&!Packets.IsExtendedFriend(map,x.Item1)));
        var panel=Only(roomFrames,29);int alive=counts[index];
        if(revisit){
            // Source RoomVisitPacket compresses a previously C37-loaded cell
            // into the exact mode-0 cached room body (no map/actor/drop list).
            phase="natural20-map10-revisit-panel";
            byte[] cached=new byte[16];
            Array.Copy(Packets.StartMap(map,523124044u),cached,13);
            cached[15]=byte.MaxValue;
            Need(panel.SequenceEqual(cached)&&panel[0]==xs[index]&&panel[1]==ys[index]&&panel[13]==0);
        }else Need(panel.Length>=23+22*alive&&panel[0]==xs[index]&&panel[1]==ys[index]&&BinaryPrimitives.ReadUInt32LittleEndian(panel.AsSpan(14))==map&&panel[18]==alive);
        if(!revisit)for(int n=0;n<baseActors.Length;n++){
            var expected=baseActors[n];int off=19+22*n;
            Need(BinaryPrimitives.ReadUInt16LittleEndian(panel.AsSpan(off+6))==expected.Item1&&BinaryPrimitives.ReadUInt32LittleEndian(panel.AsSpan(off+8))==expected.Item2&&panel[off+12]==expected.Item3&&panel[off+13]==expected.Item4);
        }
        if(revisit)phase="natural20-map10-revisit-load";
        var loaded=await peer.Exchange(37,[]);actor=Actor();
        Need(Reply(loaded,37)&&Has(loaded,30)&&actor.Phase=="Dungeon"&&actor.MapId==map&&actor.DungeonEnteredAt==entry&&CharStore.GetFatigue(Own(Capture()))==paidFatigue);
        if(revisit){
            Need(map==58599&&actor.LoadedRooms.TryGetValue((xs[index],ys[index]),out uint loadedMapAfter)&&loadedMapAfter==map&&actor.KilledByMap[map].SetEquals(baseActors.Select(x=>(uint)x.Item1))&&actor.Kills==30);
            ExactPhysical(revisitPhysical!,Capture());
            continue;
        }
        var actualActors=((ushort,uint,byte,byte,byte,byte)[])roomMethod.Invoke(game,[actor])!;
        Need(actualActors.SequenceEqual(baseActors));
        for(int n=0;n<actualActors.Length;n++){
            var mob=actualActors[n];var prior=Own(Capture());
            Need(actor.Phase=="Dungeon"&&actor.MapId==map&&actor.DungeonEnteredAt==entry&&!actor.SettlementStarted&&
                 actor.KilledByMap.GetValueOrDefault(map)?.Contains(mob.Item1)!=true);
            var existing=actor.GroundDrops.ToDictionary(x=>x.Key,x=>x.Value);
            byte[] death=new byte[38];BitConverter.GetBytes((uint)mob.Item1).CopyTo(death,0);
            var response=await peer.Exchange(39,death);actor=Actor();kills++;
            var after=Own(Capture());var exp=Only(response,37);
            Need(Has(response,38)&&exp.Length>=9&&exp[0]==after.Level&&BinaryPrimitives.ReadUInt64LittleEndian(exp.AsSpan(1))==Packets.ClientExperience(after.Level,CharStore.GetExp(after))&&
                 CharStore.GetExp(after)>CharStore.GetExp(prior)&&CharStore.GetFatigue(after)==paidFatigue&&
                 CharStore.GetGold(after)==CharStore.GetGold(prior)&&CharStore.GetCera(after)==CharStore.GetCera(prior)&&Bag(after)==Bag(prior)&&
                 actor.KilledByMap[map].Contains(mob.Item1)&&actor.Kills==kills);
            var spawned=actor.GroundDrops.Where(x=>!existing.ContainsKey(x.Key)).ToArray();
            Need(existing.All(x=>actor.GroundDrops.TryGetValue(x.Key,out var retained)&&retained==x.Value)&&spawned.All(x=>x.Value.Count>0&&x.Value.Map==map));
            bool last=visit==visits.Length-1&&n==actualActors.Length-1;
            int n31=response.Count(f=>f[0]==0&&Opcode(f)==31);Need(n31==(last?1:0));clears+=n31;
            Need(actor.SettlementStarted==last&&!actor.SettlementPublished);
            if(kills==1||last){
                var stable=Capture();var repeated=await peer.Exchange(39,death);
                Need(!Has(repeated,31)&&!Has(repeated,34)&&!Has(repeated,35)&&Actor().Kills==kills);
                ExactPhysical(stable,Capture());
            }
        }
        Need(actor.KilledByMap[map].SetEquals(baseActors.Select(x=>(uint)x.Item1)));
    }
    Need(kills==78&&clears==1&&actor.Kills==78&&actor.MapId==58605&&actor.SettlementStarted&&!actor.SettlementPublished&&actor.KilledByMap.Count==8);
    phase="natural20-map10-settlement";
    var beforeClear=Own(Capture());var clear=await peer.Exchange(46,new byte[16]);actor=Actor();var settled=Own(Capture());
    Need(Has(clear,34)&&Has(clear,35)&&!Reply(clear,46)&&actor.SettlementPublished&&CharStore.GetFatigue(settled)==paidFatigue&&
         CharStore.GetGold(settled)==CharStore.GetGold(beforeClear)&&CharStore.GetCera(settled)==CharStore.GetCera(beforeClear)&&Bag(settled)==Bag(beforeClear));
    var reward=Only(clear,35);
    // N35 original fixed prefix L12765–12789. Free group 0, actual source
    // random card from packet; no target item or gold supplied to any handler.
    Need(reward.Length>=176&&reward[159]==2&&BinaryPrimitives.ReadUInt32LittleEndian(reward.AsSpan(160))==0);
    uint clearExp=BinaryPrimitives.ReadUInt32LittleEndian(reward),gold=BinaryPrimitives.ReadUInt32LittleEndian(reward.AsSpan(164)),
         item=BinaryPrimitives.ReadUInt32LittleEndian(reward.AsSpan(168)),count=BinaryPrimitives.ReadUInt32LittleEndian(reward.AsSpan(172));
    Need(clearExp>0&&CharStore.GetExp(settled)==CharStore.GetExp(beforeClear)+clearExp&&gold>0&&item>0&&count==1&&DungeonRewards.OrdinaryCardItem(item));
    var settledPhysical=Capture();var duplicate=await peer.Exchange(46,new byte[16]);
    Need(!Has(duplicate,34)&&!Has(duplicate,35));ExactPhysical(settledPhysical,Capture());
    phase="natural20-map10-return";
    var returned=await peer.Exchange(42,[]);var home=Actor();var final=Capture();var saved=Own(final);
    Need(Reply(returned,42)&&home.Phase=="Town"&&home.Town==40&&home.Area==7&&
         CharStore.GetFatigue(saved)==paidFatigue&&CharStore.GetExp(saved)==CharStore.GetExp(settled)&&
         CharStore.GetGold(saved)==CharStore.GetGold(settled)+gold&&CharStore.GetCera(saved)==CharStore.GetCera(settled)&&
         Held(saved,item)==Held(settled,item)+1&&Bag(saved,item)==Bag(settled,item)&&
         CharStore.GetCompletedQuests(saved).SequenceEqual(CharStore.GetCompletedQuests(settled)));
    // Caller must normally exit/re-authenticate and demonstrate exact retained
    // ordinary role, quest, fatigue and award on the same service day.
    return final;
}
                async Task<Physical> OrdinaryPastNatural20(NativeClient peer,Physical natural20){
                    phase="natural20-past-preview";
                    Same(natural20,Capture());
                    var row=Role(natural20)??throw new InvalidDataException();
                    var actor=Current(natural20)??throw new InvalidDataException();
                    Need(row.Level==20&&row.Job==2&&CharStore.GetGrowType(row)==1&&CharStore.IsTutorialFinished(row)&&row.Id==actual.Id&&row.AccountId==account&&actor.Selected?.Id==row.Id&&actor.Phase=="Town"&&actor.Town==38&&actor.Area==1&&actor.BackpackInitSent&&!actor.EntryQuestSyncPending&&actor.PartyId==0&&actor.SpecialRunKind==0&&actor.AccelerationRun==null&&actor.GrowthRun==null&&actor.MiangRun==null&&CharStore.GetAcceptedQuests(row).Count==0&&CharStore.GetCompletedQuests(row).Count==0&&store.GetBladeSong(account).HasAcceleration(row.Id)&&!BladeSongRestrictions.IsBladeSongChar(row)&&!TownResume.RegionAccessAllowed(row,40,7));
                    var plan=PastQuests.Plan(row);
                    var added=plan.ToHashSet();
                    Need(new uint[]{3156,3161,3167,3168,3169}.All(added.Contains)&&new uint[]{3170,3171,3172,3173}.All(id=>!added.Contains(id)));
                    var preview=await peer.Exchange(1422,new byte[4]);
                    Need(preview.Count(f=>Key(f,1,1422)&&Body(f).SequenceEqual(new byte[]{1}))==1);
                    Same(natural20,Capture());

                    // Calculate expected source image on copies of the actual prior.
                    var done=CharStore.GetCompletedQuests(row).Concat(added).ToHashSet();
                    foreach(uint id in added){uint flag=LevelStory.SceneFlag(id);if(flag!=0)done.Add(flag);}
                    var active=PastQuests.RetainedActive(row,done).ToList();
                    active.RemoveAll(id=>EpicQuests.IsSubOfCompletedParent(id,done));
                    EpicQuests.AddNextSteps(active,done);
                    var bag=CharStore.GetInventory(row);
                    Need(bag.Select(i=>i.Slot).Distinct().Count()==bag.Count);
                    var carry=LevelStory.CarryForward(row,done,added);
                    foreach(var token in carry){
                        Need(CharStore.PlaceInBag(row,bag,token.Item,token.Count,out var receipt)&&!CharStore.LockedInBag(row,receipt.Slot)&&CharStore.AllowedBagPosition(row,token.Item,receipt.Slot));
                    }
                    string state=carry.Count>0?CharStore.WriteReceivedItems(row,row.StateJson,bag)??throw new InvalidDataException():row.StateJson;
                    var expectedState=JsonNode.Parse(state)!.AsObject();
                    foreach(string key in new[]{"npc_quest_ready","epic_hunt_counts","quest_hunt_ready","wisdom_map_ready","quest_clear_counts"})
                        if(expectedState[key] is JsonObject values)foreach(uint id in added)values.Remove(id.ToString());
                    if(added.Contains(CharStore.BoardAirshipQuest))expectedState.Remove("quest_airship_used");
                    expectedState["accepted_quests"]=JsonSerializer.SerializeToNode(active);
                    expectedState["completed_quests"]=JsonSerializer.SerializeToNode(done.Order().ToArray());

                    phase="natural20-past-actual";
                    var frames=await peer.Exchange(1449,[]);
                    var after=Capture();
                    var saved=Role(after)??throw new InvalidDataException();
                    Equal(expectedState,JsonNode.Parse(saved.StateJson)!);
                    Equal(JsonSerializer.SerializeToNode(row with{StateJson=saved.StateJson})!,JsonSerializer.SerializeToNode(saved)!);
                    Need(after.Revision==natural20.Revision+1&&after.Globals==natural20.Globals&&after.Accounts.SequenceEqual(natural20.Accounts)&&after.Documents.SequenceEqual(natural20.Documents)&&after.Characters.Length==1&&ReferenceEquals(Current(after),actor)&&actor.Selected?.Id==row.Id&&actor.Phase=="Town"&&actor.Town==38&&actor.Area==1&&new uint[]{3156,3161,3167}.All(CharStore.GetCompletedQuests(saved).Contains)&&TownResume.RegionAccessAllowed(saved,40,7)&&store.GetBladeSong(account).HasAcceleration(row.Id));
                    void Snapshot(byte[][] response){
                        var qv=response.Where(f=>f[0]==0&&Opcode(f) is 561 or 342 or 21).ToArray();
                        Need(qv.Select(Opcode).SequenceEqual(new ushort[]{561,342,21}));
                        Need(Body(qv[0]).SequenceEqual(Packets.ActiveQuestList(QuestCatalog.EffectiveAccepted(saved,actor.AcceptedQuests),saved))&&qv[1][15]==1&&Body(qv[1]).SequenceEqual(QuestCatalog.Completed(saved))&&Body(qv[2]).SequenceEqual(Packets.QuestList(saved.Level,QuestCatalog.Available(saved,game.Activities))));
                    }
                    Snapshot(frames);
                    phase="natural20-past-repeat";
                    Need(PastQuests.Plan(saved).Length==0);
                    var repeat=await peer.Exchange(1449,[]);
                    Snapshot(repeat);
                    Same(after,Capture());
                    return after;
                }
                phase="ordinary-acceleration-before-registration";
                var accBaseline=Capture();Need(accBaseline.Accounts.Length==1&&accBaseline.Characters.Length==1&&Role(accBaseline)!.Id==actual.Id&&Role(accBaseline)!.Level==2&&CharStore.GetCera(Role(accBaseline)!)==0&&Global(accBaseline)["BladeSong"]!.AsObject().Count==0);
                await Exit(client);Same(accBaseline,Capture());Configure(true);
                Physical confirmedPhysical;
                using(var accMember=new NativeClient()){
                    await ConnectNormal(accMember);Same(accBaseline,Capture());Need(online.Count==0);
                    phase="ordinary-acceleration-lv2-roster";
                    phase="ordinary-acceleration-roster-prior";var accInitialMember=JsonSerializer.SerializeToNode(store.GetBladeSong(account))!;Need(Num(accInitialMember,"Revision")==0&&Num(accInitialMember,"CharId")==0&&Num(accInitialMember,"InitialLevel")==0&&Num(accInitialMember,"RosterIndex")==-1);
                    phase="ordinary-acceleration-roster-wire";long accStarted=DateTimeOffset.UtcNow.ToUnixTimeSeconds();var accReg=await accMember.Exchange(681,new[]{368u,1u,0u,0u}.SelectMany(v=>BitConverter.GetBytes(v)).ToArray());long accEnded=DateTimeOffset.UtcNow.ToUnixTimeSeconds();
                    byte[] accAck=new byte[45];accAck[0]=1;BinaryPrimitives.WriteUInt32LittleEndian(accAck.AsSpan(1),368);byte[] accRoster=new byte[9];accRoster[1]=1;BinaryPrimitives.WriteUInt16LittleEndian(accRoster.AsSpan(6),2);var accPair=accReg.Where(f=>Key(f,0,1588)||Key(f,1,681)).ToArray();Need(accPair.Length==2&&Key(accPair[0],0,1588)&&Body(accPair[0]).SequenceEqual(accRoster)&&Key(accPair[1],1,681)&&Body(accPair[1]).SequenceEqual(accAck)&&!accReg.Any(f=>Key(f,0,99)||Key(f,0,1589)||Key(f,0,2085)));
                    phase="ordinary-acceleration-roster-physical";var accRegistered=Capture();EqualRole(accBaseline,accRegistered);Need(accRegistered.Revision==accBaseline.Revision+1&&accBaseline.Documents.SequenceEqual(accRegistered.Documents));var accOld=Global(accBaseline);var accSaved=Global(accRegistered);var accRow=accSaved["BladeSong"]![account]!;long accAt=Num(accRow,"RegisteredAt");Need(accAt>=accStarted&&accAt<=accEnded);
                    accInitialMember["Revision"]=1;accInitialMember["CharId"]=actual.Id;accInitialMember["RosterIndex"]=0;accInitialMember["InitialLevel"]=2;accInitialMember["RegisteredAt"]=accAt;accInitialMember["RequiresAccelerationChoice"]=true;accInitialMember["AccelerationConfirmed"]=false;accInitialMember["AccelerationPrompt"]=0;accInitialMember["InfoFirstPending"]=true;accInitialMember["GrowthWelcomePending"]=true;
                    phase="ordinary-acceleration-roster-state";Equal(accInitialMember,accRow);accOld["BladeSong"]![account]=accInitialMember;var accWallet=accOld["AccountCera"]!.AsObject();Need(accWallet.Count==0||accWallet.Count==1&&accWallet[account]?.GetValue<int>()==0);accWallet[account]=0;Equal(accOld,accSaved);
                    // Read the genuine pre-selection default accMarket. Never insert a reward or eligibility.
                    phase="ordinary-acceleration-roster-mail-baseline";var accPriorMarket=typeof(GameServer).GetField("_auctionState",BindingFlags.Instance|BindingFlags.NonPublic)!.GetValue(game)??throw new InvalidDataException();var accExpectedMarket=JsonSerializer.SerializeToNode(accPriorMarket,accPriorMarket.GetType())!;Need(Num(accExpectedMarket,"NextId")==1&&accExpectedMarket["Mails"]!.AsArray().Count==0&&accExpectedMarket["BladeSongDeliveries"]!.AsObject().Count==0);if(MarketDoc(accRegistered) is {} accPreDoc)Equal(JsonNode.Parse(accPreDoc.Raw)!,accExpectedMarket);
                    phase="ordinary-acceleration-first-lv2-town";
                    long accBegan=DateTimeOffset.UtcNow.ToUnixTimeSeconds();var accelSelected=await accMember.Exchange(4,[0,0]);long accFinished=DateTimeOffset.UtcNow.ToUnixTimeSeconds();Need(Reply(accelSelected,4));Prompt(accelSelected,false);View(accelSelected,true);Need(accelSelected.Any(f=>Key(f,0,99)&&Body(f).SequenceEqual(new byte[]{1,0})));
                    var accOffered=Capture();Need(accOffered.Revision==accRegistered.Revision+2);EqualRole(accRegistered,accOffered);var accExpectedWorld=Global(accRegistered);var accRegisteredOwn=accExpectedWorld["BladeSong"]![account]!;accRegisteredOwn["Revision"]=3;accRegisteredOwn["GrowthWelcomePending"]=false;accRegisteredOwn["InfoFirstPending"]=false;accRegisteredOwn["FirstRewardSent"]=true;Equal(accExpectedWorld,Global(accOffered));
                    var accDoc=MarketDoc(accOffered)??throw new InvalidDataException();Need(accDoc.Revision==(MarketDoc(accRegistered)?.Revision??0)+1);var accMarket=JsonNode.Parse(accDoc.Raw)!;Need(accMarket["Mails"]!.AsArray().Count==1);var accMail=accMarket["Mails"]![0]!;long accCreated=Num(accMail,"CreatedAt"),accExpiryBase=Num(accMail,"ExpiresAt")-30*86400;Need(accCreated>=accBegan&&accCreated<=accFinished&&accExpiryBase>=accCreated&&accExpiryBase<=accFinished&&BladeSongCatalog.GrowthWelcomeBox==490025807);
                    var accExpectedMail=JsonSerializer.SerializeToNode(new{Id=1,ToCharId=actual.Id,ToAccount=account,Sender=BladeSongCatalog.GrowthTitle,Title=BladeSongCatalog.GrowthTitle,Body=BladeSongCatalog.GrowthMailBody,Gold=0,Cera=0,Items=new[]{new{RawItem=(string?)null,Transfer=(object?)null,ItemId=490025807,Count=1,Claimed=false}},CreatedAt=accCreated,ExpiresAt=accExpiryBase+30*86400,Read=false,Claimed=false,GoldClaimed=false,Saved=false})!;
                    Equal(accExpectedMail,accMail);accExpectedMarket["NextId"]=2;accExpectedMarket["BladeSongDeliveries"]![account+"/welcome"]="";accExpectedMarket["Mails"]!.AsArray().Add(accExpectedMail.DeepClone());Equal(accExpectedMarket,accMarket);Need(accRegistered.Documents.Where(d=>d.Key!="auction-mailbox").SequenceEqual(accOffered.Documents.Where(d=>d.Key!="auction-mailbox")));
                    await Ready(accMember);Same(accOffered,Capture());Need(!store.GetBladeSong(account).HasAcceleration(actual.Id));
                    phase="ordinary-acceleration-actual-confirm";
                    var accFrames=await accMember.Exchange(1593,[1]);var accReply=accFrames.Where(f=>Key(f,1,1593)).ToArray();Need(accReply.Length==1&&Body(accReply[0]).SequenceEqual(new byte[]{1}));Prompt(accFrames,true);
                    confirmedPhysical=Capture();EqualRole(accOffered,confirmedPhysical);Need(confirmedPhysical.Revision==accOffered.Revision+1&&confirmedPhysical.Documents.SequenceEqual(accOffered.Documents));var accExpectedConfirm=Global(accOffered);var accBeforeOwn=accExpectedConfirm["BladeSong"]![account]!;accBeforeOwn["Revision"]=4;accBeforeOwn["AccelerationConfirmed"]=true;Equal(accExpectedConfirm,Global(confirmedPhysical));Need(store.GetBladeSong(account).HasAcceleration(actual.Id)&&Role(confirmedPhysical)!.Level==2&&CharStore.GetExp(Role(confirmedPhysical)!)==expected&&CharStore.GetFatigue(Role(confirmedPhysical)!)==156);
                    await Exit(accMember);Same(confirmedPhysical,Capture());
                }
                phase="ordinary-acceleration-fresh-retained";
                Physical terminalPhysical=confirmedPhysical;
                using(var accelFresh=new NativeClient()){
                    await ConnectNormal(accelFresh);Same(confirmedPhysical,Capture());var accelFreshSelected=await accelFresh.Exchange(4,[0,0]);Need(Reply(accelFreshSelected,4));Prompt(accelFreshSelected,true);View(accelFreshSelected,false);Same(confirmedPhysical,Capture());await Ready(accelFresh);Need(store.GetBladeSong(account).HasAcceleration(actual.Id));
                if(accelerationEntry){
                    phase="ordinary-acceleration-first-entry";
                    var accEntryActor=Current(Capture())??throw new InvalidOperationException();
                    Need(accEntryActor.Selected?.Id==actual.Id&&accEntryActor.Selected?.Level==2&&accEntryActor.Phase=="Town"&&accEntryActor.PartyId==0&&accEntryActor.SpecialRunKind==0&&accEntryActor.AccelerationRun==null&&accEntryActor.GrowthRun==null&&accEntryActor.MiangRun==null&&BladeSongCatalog.IsOpen(game.Activities.Read())&&store.GetBladeSong(account).HasAcceleration(actual.Id)&&GmPanelRates.Cost(3)==3&&!ModCatalog.CollectionEnabled);
                    var entryFixedRoute=LevelAcceleration.Find(9501)??throw new InvalidDataException();Need(entryFixedRoute.Levels.SequenceEqual(new[]{1,2,3,4})&&entryFixedRoute.ClearExp==5260&&entryFixedRoute.Fatigue==3&&entryFixedRoute.Basis==1&&entryFixedRoute.Difficulty==2&&entryFixedRoute.Start==310307&&entryFixedRoute.Boss==310309&&entryFixedRoute.Rooms.Select(m=>m.Map).SequenceEqual(new uint[]{310307,310308,310309})&&entryFixedRoute.Rooms[0].Monsters.SequenceEqual(new uint[]{1,1}));
                    var entryHome=(accEntryActor.Town,accEntryActor.Area,accEntryActor.X,accEntryActor.Y,accEntryActor.Dir);
                    var accEntryBefore=Capture();Same(confirmedPhysical,accEntryBefore);var entryEntryRole=Role(accEntryBefore)!;Need(CharStore.GetFatigue(entryEntryRole)==156&&CharStore.GetFatigueLimit(entryEntryRole)==156&&JsonNode.Parse(entryEntryRole.StateJson)!["fatigue_day"]!.GetValue<string>()==CharStore.FatigueDay(DateTimeOffset.UtcNow));
                    var entryChooser=await accelFresh.Exchange(15,[]);Need(entryChooser.Count(f=>Key(f,1,15)&&Body(f).SequenceEqual(new byte[]{1,1,0}))==1&&entryChooser.Count(f=>Key(f,0,27)&&Body(f).SequenceEqual(new byte[47]))==1&&accEntryActor.Phase=="Town");Same(accEntryBefore,Capture());
                    byte[] entrySelection=new byte[5];BinaryPrimitives.WriteUInt32LittleEndian(entrySelection,9501);entrySelection[4]=2;
                    var entryEntered=await accelFresh.Exchange(16,entrySelection);
                    byte[] entryEntryAck=[1,3,..BitConverter.GetBytes((ushort)actual.Id)];
                    byte[] entryInfo28=new byte[38];BinaryPrimitives.WriteUInt32LittleEndian(entryInfo28,9501);entryInfo28[4]=2;entryInfo28[8]=2;entryInfo28[10]=entryInfo28[11]=255;entryInfo28[16]=12;entryInfo28.AsSpan(20,4).Fill(255);
                    byte[] entryMap29=new byte[67];BinaryPrimitives.WriteUInt32LittleEndian(entryMap29.AsSpan(3),523124044);entryMap29[7]=2;entryMap29[9]=1;entryMap29[13]=1;BinaryPrimitives.WriteUInt32LittleEndian(entryMap29.AsSpan(14),310307);entryMap29[18]=2;for(int i=0;i<2;i++){int pos=19+22*i;BinaryPrimitives.WriteUInt32LittleEndian(entryMap29.AsSpan(pos+2),(uint)i);BinaryPrimitives.WriteUInt16LittleEndian(entryMap29.AsSpan(pos+6),(ushort)(402+i));BinaryPrimitives.WriteUInt32LittleEndian(entryMap29.AsSpan(pos+8),1);entryMap29[pos+12]=1;entryMap29[pos+16]=255;}entryMap29[^1]=255;
                    byte[] entryFatigue36=new byte[10];entryFatigue36[0]=3;entryFatigue36[2]=156;
                    void One(byte[][] all,int cls,ushort op,byte[] body){var found=all.Where(f=>Key(f,cls,op)).ToArray();Need(found.Length==1&&Body(found[0]).SequenceEqual(body));}
                    void NoResult(byte[][] all)=>Need(!all.Any(f=>f[0]==0&&Opcode(f) is 31 or 34 or 35 or 38));
                    One(entryEntered,1,16,entryEntryAck);One(entryEntered,0,28,entryInfo28);One(entryEntered,0,29,entryMap29);One(entryEntered,0,36,entryFatigue36);NoResult(entryEntered);
                    var entryBound=accEntryActor.AccelerationRun??throw new InvalidDataException();Need(entryBound.Character==actual.Id&&ReferenceEquals(entryBound.Route,entryFixedRoute)&&accEntryActor.Phase=="DungeonSelect"&&accEntryActor.DungeonId==9501&&accEntryActor.MapId==310307&&accEntryActor.DungeonDifficulty==2&&accEntryActor.ActiveDungeonRoute==null&&accEntryActor.SirocoChainQuest==0&&!accEntryActor.SettlementStarted&&!accEntryActor.SettlementPublished&&!accEntryActor.Op31Sent);
                    var entryAfterEntry=Capture();var entryExpectedRoleState=JsonNode.Parse(entryEntryRole.StateJson)!.AsObject();entryExpectedRoleState["fatigue"]=153;var entryExpectedPaid=entryEntryRole with{StateJson=entryExpectedRoleState.ToJsonString()};Need(entryAfterEntry.Revision==accEntryBefore.Revision+1&&entryAfterEntry.Globals==accEntryBefore.Globals&&entryAfterEntry.Accounts.SequenceEqual(accEntryBefore.Accounts)&&entryAfterEntry.Documents.SequenceEqual(accEntryBefore.Documents)&&entryAfterEntry.Characters.Length==1);Equal(JsonSerializer.SerializeToNode(entryExpectedPaid)!,JsonSerializer.SerializeToNode(Role(entryAfterEntry)!)!);Need(CharStore.GetFatigue(Role(entryAfterEntry)!)==153&&CharStore.GetExp(Role(entryAfterEntry)!)==expected);
                    phase="ordinary-acceleration-first-load";var entryLoaded=await accelFresh.Exchange(37,[]);One(entryLoaded,1,37,new byte[]{1});One(entryLoaded,0,30,new byte[5]);One(entryLoaded,0,36,entryFatigue36);NoResult(entryLoaded);Need(accEntryActor.Phase=="Dungeon"&&ReferenceEquals(accEntryActor.AccelerationRun,entryBound)&&accEntryActor.MapId==310307&&accEntryActor.KilledByMap.Count==0&&accEntryActor.GroundDrops.Count==0);Same(entryAfterEntry,Capture());
                    Physical clearExpectedPhysical=entryAfterEntry;
                    if(accelerationClear){
                        phase="ordinary-acceleration-clear-prior";
                        var clBefore=Capture();Same(entryAfterEntry,clBefore);var clRole=Role(clBefore)??throw new InvalidDataException();
                        Need(clRole.Id==actual.Id&&clRole.Job==2&&CharStore.GetGrowType(clRole)==1&&clRole.Level==2&&CharStore.GetExp(clRole)==expected&&expected>=1000&&expected<2035&&CharStore.GetSpSpent(clRole)==0&&CharStore.GetFatigue(clRole)==153&&accEntryActor.EntryPetSerial==0&&accEntryActor.AssaultPotionClears==0&&accEntryActor.JoannPotionClears==0&&ModCatalog.Data.Coins==null&&BladeSongCatalog.IsOpen(game.Activities.Read()));
                        // Source literal skill rows derived independently from initial-job-skills, all-job-skills and AllocateSlot. Do not call a grant helper to build expected.
                        int[][] clOldSkills=[[4,1,2],[5,1,4],[18,1,105],[47,1,1],[55,1,106],[169,1,0],[174,1,103],[179,7,102],[190,1,3],[197,1,107],[501,1,108],[511,1,104]];
                        int[][] clNewSkills=[[4,1,2],[5,1,4],[12,1,5],[18,1,105],[27,1,6],[47,1,1],[55,1,106],[169,1,0],[174,1,103],[179,7,102],[190,1,3],[197,1,107],[501,1,108],[511,1,104]];
                        var clOldState=JsonNode.Parse(clRole.StateJson)!.AsObject();Equal(JsonSerializer.SerializeToNode(clOldSkills)!,clOldState["skills"]!);Need(clOldState["expert_job"]==null);
                        uint[][] clCodes=[[1,1],[1,2,1,1,2],[2,107000903,14,14]];uint[] clMaps=[310307,310308,310309];ushort[] clFirst=[402,404,409];
                        byte[] ExpBodyExact(byte lev,ulong exp,ushort sp){byte[] bytes=new byte[91];bytes[0]=lev;BinaryPrimitives.WriteUInt64LittleEndian(bytes.AsSpan(1),exp);BinaryPrimitives.WriteUInt16LittleEndian(bytes.AsSpan(13),sp);BinaryPrimitives.WriteUInt16LittleEndian(bytes.AsSpan(15),sp);return bytes;}
                        byte[] RoomBodyExact(int index){int n=clCodes[index].Length;byte[] bytes=new byte[23+22*n];bytes[0]=(byte)index;BinaryPrimitives.WriteUInt32LittleEndian(bytes.AsSpan(3),523124044);bytes[7]=2;bytes[9]=1;bytes[13]=1;BinaryPrimitives.WriteUInt32LittleEndian(bytes.AsSpan(14),clMaps[index]);bytes[18]=(byte)n;for(int j=0;j<n;j++){int pos=19+22*j;BinaryPrimitives.WriteUInt32LittleEndian(bytes.AsSpan(pos+2),(uint)j);BinaryPrimitives.WriteUInt16LittleEndian(bytes.AsSpan(pos+6),(ushort)(clFirst[index]+j));BinaryPrimitives.WriteUInt32LittleEndian(bytes.AsSpan(pos+8),clCodes[index][j]);bytes[pos+12]=1;bytes[pos+13]=(byte)(index==2&&j==1?3:0);bytes[pos+16]=255;}bytes[^1]=255;return bytes;}
                        int clKills=0,clNotices=0;
                        for(int clIndex=0;clIndex<3;clIndex++){
                            phase="ordinary-acceleration-clear-room-"+clIndex;
                            var clSpec=entryFixedRoute.Rooms[clIndex];Need(clSpec.Map==clMaps[clIndex]&&clSpec.X==clIndex&&clSpec.Y==0&&clSpec.Monsters.SequenceEqual(clCodes[clIndex])&&clSpec.BossSlots.SequenceEqual(clIndex==2?new[]{1}:Array.Empty<int>())&&clSpec.Exits==(clIndex==0?1:clIndex==1?5:4));
                            if(clIndex>0){Need(LevelAcceleration.Connected(entryFixedRoute.Rooms[clIndex-1],clSpec)&&!accEntryActor.SettlementStarted&&accEntryActor.KilledByMap[clMaps[clIndex-1]].Count==clCodes[clIndex-1].Length);var clMoved=await accelFresh.Exchange(45,[clSpec.X,clSpec.Y]);One(clMoved,1,45,new byte[]{1});One(clMoved,0,29,RoomBodyExact(clIndex));One(clMoved,0,36,entryFatigue36);NoResult(clMoved);Need(accEntryActor.MapId==clSpec.Map&&accEntryActor.Room==clIndex);Same(clBefore,Capture());var clLoad=await accelFresh.Exchange(37,[]);One(clLoad,1,37,[1]);One(clLoad,0,30,new byte[5]);One(clLoad,0,36,entryFatigue36);NoResult(clLoad);Same(clBefore,Capture());}
                            Need(accEntryActor.Phase=="Dungeon"&&ReferenceEquals(accEntryActor.AccelerationRun,entryBound)&&accEntryActor.MapId==clSpec.Map&&accEntryActor.LoadedRooms.TryGetValue((clSpec.X,clSpec.Y),out var visibleMap)&&visibleMap==clSpec.Map&&accEntryActor.GroundDrops.Count==0&&!accEntryActor.SettlementStarted);
                            var clActors=Packets.BaseRoomMonsters(clSpec.Map);Need(clActors.Length==clCodes[clIndex].Length);
                            for(int clJ=0;clJ<clActors.Length;clJ++){
                                phase="ordinary-acceleration-clear-actor-"+clKills;
                                var clActor=clActors[clJ];Need(clActor.Item1==clFirst[clIndex]+clJ&&clActor.Item2==clCodes[clIndex][clJ]&&clActor.Item3==1&&clActor.Item4==(clIndex==2&&clJ==1?3:0)&&clActor.Item5==0&&clActor.Item6==255&&!Packets.IsExtendedFriend(clSpec.Map,clActor.Item1)&&accEntryActor.KilledByMap.GetValueOrDefault(clSpec.Map)?.Contains(clActor.Item1)!=true);
                                // Genuine source loaded hostile, no fabricated session flags/HP, no synthetic kill award.
                                var clDeath=await accelFresh.Exchange(39,BitConverter.GetBytes((uint)clActor.Item1));clKills++;
                                byte[] emptyDrop=[(byte)clActor.Item1,(byte)(clActor.Item1>>8),0,0,0,0,255,0,0];One(clDeath,0,38,emptyDrop);One(clDeath,0,37,ExpBodyExact(2,expected,30));Need(!clDeath.Any(f=>Key(f,0,14)||Key(f,0,34)||Key(f,0,35)));
                                int clClearCount=clDeath.Count(f=>Key(f,0,31));bool last=clIndex==2&&clJ+1==clActors.Length;Need(clClearCount==(last?1:0));if(last)One(clDeath,0,31,new byte[1]);clNotices+=clClearCount;
                                Need(accEntryActor.KilledByMap[clSpec.Map].Contains(clActor.Item1)&&accEntryActor.GroundDrops.Count==0&&accEntryActor.SettlementStarted==last&&!accEntryActor.SettlementPublished);Same(clBefore,Capture());
                            }
                            Need(accEntryActor.KilledByMap[clSpec.Map].SetEquals(clActors.Select(m=>(uint)m.Item1)));
                        }
                        Need(clKills==11&&clNotices==1&&accEntryActor.SettlementStarted&&!accEntryActor.SettlementPublished&&accEntryActor.MapId==310309&&accEntryActor.GroundDrops.Count==0&&accEntryActor.KilledByMap.Count==3);
                        phase="ordinary-acceleration-clear-settlement";ulong clTotal=expected+5260;var clEnterAt=accEntryActor.DungeonEnteredAt;var clBegin=DateTimeOffset.UtcNow;var clResult=await accelFresh.Exchange(46,new byte[16]);var clEnd=DateTimeOffset.UtcNow;
                        var clReport=clResult.Where(f=>Key(f,0,34)).ToArray();Need(clReport.Length==1);byte[] clBody34=Body(clReport[0]);Need(clBody34.Length==16);uint clElapsed=BinaryPrimitives.ReadUInt32LittleEndian(clBody34.AsSpan(1));Need(clElapsed>=(uint)Math.Max(0,(clBegin-clEnterAt).TotalMilliseconds)&&clElapsed<=(uint)Math.Max(0,(clEnd-clEnterAt).TotalMilliseconds));byte[] clInfo34=new byte[16];BinaryPrimitives.WriteUInt32LittleEndian(clInfo34.AsSpan(1),clElapsed);clInfo34[7]=clInfo34[8]=1;BinaryPrimitives.WriteUInt16LittleEndian(clInfo34.AsSpan(9),(ushort)actual.Id);BinaryPrimitives.WriteUInt32LittleEndian(clInfo34.AsSpan(11),clElapsed);Need(clBody34.SequenceEqual(clInfo34));
                        byte[] clInfo35=new byte[261];BinaryPrimitives.WriteUInt32LittleEndian(clInfo35,5260);clInfo35[4]=1;clInfo35[139]=1;clInfo35[195]=1;One(clResult,0,35,clInfo35);One(clResult,0,37,ExpBodyExact(5,clTotal,120));One(clResult,0,36,entryFatigue36);One(clResult,0,261,[1]);
                        var clOrder=clResult.Where(f=>f[0]==0&&Opcode(f) is 34 or 37 or 35 or 36 or 261).Select(Opcode).ToArray();Need(clOrder.SequenceEqual(new ushort[]{34,37,35,36,261}));
                        var clAfter=Capture();var clExpectedState=JsonNode.Parse(clRole.StateJson)!.AsObject();clExpectedState["level"]=5;clExpectedState["exp"]=clTotal;clExpectedState["skills"]=JsonSerializer.SerializeToNode(clNewSkills);var clExpectedRow=clRole with{Level=5,StateJson=clExpectedState.ToJsonString()};Need(clAfter.Revision==clBefore.Revision+1&&clAfter.Globals==clBefore.Globals&&clAfter.Accounts.SequenceEqual(clBefore.Accounts)&&clAfter.Documents.SequenceEqual(clBefore.Documents)&&clAfter.Characters.Length==1);Equal(JsonSerializer.SerializeToNode(clExpectedRow)!,JsonSerializer.SerializeToNode(Role(clAfter)!)!);
                        Need(Role(clAfter)!.Level==5&&CharStore.GetExp(Role(clAfter)!)==clTotal&&CharStore.GetSpSpent(Role(clAfter)!)==0&&CharStore.GetFatigue(Role(clAfter)!)==153&&accEntryActor.SettlementPublished&&accEntryActor.FreeCardClaimed&&!accEntryActor.CardLayoutReady&&accEntryActor.CardRound==null&&accEntryActor.AutoCardDue==default&&accEntryActor.GroundDrops.Count==0);
                        phase="ordinary-acceleration-clear-repeat-no-award";var clRepeat=await accelFresh.Exchange(46,new byte[16]);Need(!clRepeat.Any(f=>f[0]==0&&Opcode(f) is 34 or 35 or 37 or 261));Same(clAfter,Capture());clearExpectedPhysical=clAfter;
                    }
                    phase="ordinary-acceleration-first-retreat";var entryRetreat=await accelFresh.Exchange(42,[]);One(entryRetreat,1,42,new byte[]{1});Need(entryRetreat.Any(f=>Key(f,0,23)));Prompt(entryRetreat,true);View(entryRetreat,false);NoResult(entryRetreat);Need(accEntryActor.Phase=="Town"&&(accEntryActor.Town,accEntryActor.Area,accEntryActor.X,accEntryActor.Y,accEntryActor.Dir)==entryHome&&accEntryActor.AccelerationRun==null&&accEntryActor.MapId==0&&accEntryActor.DungeonId==9501&&accEntryActor.KilledByMap.Count==0&&accEntryActor.RoomKills.Count==0&&accEntryActor.GroundDrops.Count==0&&!accEntryActor.SettlementStarted&&!accEntryActor.SettlementPublished);Same(clearExpectedPhysical,Capture());terminalPhysical=clearExpectedPhysical;
                }
                if(!accelerationEntry)Configure(false);await Exit(accelFresh);Same(terminalPhysical,Capture());
                }
                if(accelerationEntry){
                    phase="ordinary-acceleration-entry-retained";
                    using(var retainedPeer=new NativeClient()){
                        await ConnectNormal(retainedPeer);Same(terminalPhysical,Capture());var retained=await retainedPeer.Exchange(4,[0,0]);Need(Reply(retained,4));Prompt(retained,true);View(retained,false);Same(terminalPhysical,Capture());await Ready(retainedPeer);Need(store.GetBladeSong(account).HasAcceleration(actual.Id)&&CharStore.GetFatigue(Role(terminalPhysical)!)==153&&Role(terminalPhysical)!.Level==(accelerationClear?5:2)&&CharStore.GetExp(Role(terminalPhysical)!)==expected+(accelerationClear?5260UL:0UL)&&Day()==accDay&&Environment.TickCount64-accMono<180000);if(accelerationNext){
    phase="ordinary-acceleration-next-prior";
    var nxBefore=Capture();Same(terminalPhysical,nxBefore);var nxRole=Role(nxBefore)??throw new InvalidDataException();var nxActor=Current(nxBefore)??throw new InvalidOperationException();ulong nxBase=expected+5260UL;ulong nxTotal=nxBase+49100UL;
    Need(nxRole.Id==actual.Id&&nxRole.Job==2&&CharStore.GetGrowType(nxRole)==1&&nxRole.Level==5&&CharStore.GetExp(nxRole)==nxBase&&nxBase>=6260&&nxBase<7295&&CharStore.GetSpSpent(nxRole)==0&&CharStore.GetFatigue(nxRole)==153&&CharStore.GetFatigueLimit(nxRole)==156&&CharStore.GetAcceptedQuests(nxRole).Count==0&&CharStore.GetCompletedQuests(nxRole).Count==0&&nxActor.Selected?.Id==actual.Id&&nxActor.Phase=="Town"&&nxActor.PartyId==0&&nxActor.SpecialRunKind==0&&nxActor.AccelerationRun==null&&nxActor.GrowthRun==null&&nxActor.MiangRun==null&&BladeSongCatalog.IsOpen(game.Activities.Read())&&store.GetBladeSong(account).HasAcceleration(actual.Id)&&GmPanelRates.Cost(3)==3&&!ModCatalog.CollectionEnabled&&ModCatalog.Data.Coins==null);
    // Static pinned job2/grow1 Lv5 already obtained these 14 rows; Lv10 adds no new free row.
    int[][] nxSkills=[[4,1,2],[5,1,4],[12,1,5],[18,1,105],[27,1,6],[47,1,1],[55,1,106],[169,1,0],[174,1,103],[179,7,102],[190,1,3],[197,1,107],[501,1,108],[511,1,104]];
    var nxOld=JsonNode.Parse(nxRole.StateJson)!.AsObject();Equal(JsonSerializer.SerializeToNode(nxSkills)!,nxOld["skills"]!);Need(nxOld["expert_job"]==null&&nxOld["fatigue_day"]!.GetValue<string>()==CharStore.FatigueDay(DateTimeOffset.UtcNow));
    var nxHome=(nxActor.Town,nxActor.Area,nxActor.X,nxActor.Y,nxActor.Dir);
    uint[][] nxCodes=[[1,1,4],[11,4,1,1,4],[11,4,14,11],[14,15,14,11,11]];uint[] nxMaps=[310310,310311,310312,310313];ushort[] nxFirst=[402,405,410,414];
    var nxRoute=LevelAcceleration.Find(9507)??throw new InvalidDataException();Need(nxRoute.Levels.SequenceEqual(new[]{5,6,7,8,9})&&nxRoute.ClearExp==49100&&nxRoute.Fatigue==3&&nxRoute.Basis==5&&nxRoute.Difficulty==2&&nxRoute.Start==310310&&nxRoute.Boss==310313&&nxRoute.Rooms.Select(m=>m.Map).SequenceEqual(nxMaps));
    void NxOne(byte[][] all,int cls,ushort op,byte[] body){var found=all.Where(f=>Key(f,cls,op)).ToArray();Need(found.Length==1&&Body(found[0]).SequenceEqual(body));}
    void NxNoResult(byte[][] all)=>Need(!all.Any(f=>f[0]==0&&Opcode(f) is 31 or 34 or 35 or 38));
    byte[] NxExp(byte lev,ulong exp,ushort sp){byte[] bytes=new byte[91];bytes[0]=lev;BinaryPrimitives.WriteUInt64LittleEndian(bytes.AsSpan(1),exp);BinaryPrimitives.WriteUInt16LittleEndian(bytes.AsSpan(13),sp);BinaryPrimitives.WriteUInt16LittleEndian(bytes.AsSpan(15),sp);return bytes;}
    byte[] NxRoom(int index){int n=nxCodes[index].Length;byte[] bytes=new byte[23+22*n];bytes[0]=(byte)index;BinaryPrimitives.WriteUInt32LittleEndian(bytes.AsSpan(3),523124044);bytes[7]=2;bytes[9]=1;bytes[13]=1;BinaryPrimitives.WriteUInt32LittleEndian(bytes.AsSpan(14),nxMaps[index]);bytes[18]=(byte)n;for(int j=0;j<n;j++){int pos=19+22*j;BinaryPrimitives.WriteUInt32LittleEndian(bytes.AsSpan(pos+2),(uint)j);BinaryPrimitives.WriteUInt16LittleEndian(bytes.AsSpan(pos+6),(ushort)(nxFirst[index]+j));BinaryPrimitives.WriteUInt32LittleEndian(bytes.AsSpan(pos+8),nxCodes[index][j]);bytes[pos+12]=5;bytes[pos+13]=(byte)(index==3&&j==1?3:0);bytes[pos+16]=255;}bytes[^1]=255;return bytes;}
    byte[] nxFatigue=new byte[10];nxFatigue[0]=6;nxFatigue[2]=156;
    phase="ordinary-acceleration-next-entry";var nxSelector=await retainedPeer.Exchange(15,[]);NxOne(nxSelector,1,15,[1,1,0]);NxOne(nxSelector,0,27,new byte[47]);Need(nxActor.Phase=="Town");Same(nxBefore,Capture());
    byte[] nxSelection=new byte[5];BinaryPrimitives.WriteUInt32LittleEndian(nxSelection,9507);nxSelection[4]=2;var nxEntered=await retainedPeer.Exchange(16,nxSelection);
    byte[] nxInfo28=new byte[38];BinaryPrimitives.WriteUInt32LittleEndian(nxInfo28,9507);nxInfo28[4]=2;nxInfo28[8]=3;nxInfo28[10]=nxInfo28[11]=255;nxInfo28[16]=12;nxInfo28.AsSpan(20,4).Fill(255);
    NxOne(nxEntered,1,16,[1,3,..BitConverter.GetBytes((ushort)actual.Id)]);NxOne(nxEntered,0,28,nxInfo28);NxOne(nxEntered,0,29,NxRoom(0));NxOne(nxEntered,0,36,nxFatigue);NxNoResult(nxEntered);
    var nxBound=nxActor.AccelerationRun??throw new InvalidDataException();Need(nxBound.Character==actual.Id&&ReferenceEquals(nxBound.Route,nxRoute)&&nxActor.Phase=="DungeonSelect"&&nxActor.DungeonId==9507&&nxActor.MapId==310310&&nxActor.DungeonDifficulty==2&&nxActor.ActiveDungeonRoute==null&&nxActor.SirocoChainQuest==0&&!nxActor.SettlementStarted&&!nxActor.SettlementPublished&&!nxActor.Op31Sent&&nxActor.EntryPetSerial==0&&nxActor.AssaultPotionClears==0&&nxActor.JoannPotionClears==0);
    var nxPaid=Capture();var nxPaidState=JsonNode.Parse(nxRole.StateJson)!.AsObject();nxPaidState["fatigue"]=150;var nxExpectedPaid=nxRole with{StateJson=nxPaidState.ToJsonString()};Need(nxPaid.Revision==nxBefore.Revision+1&&nxPaid.Globals==nxBefore.Globals&&nxPaid.Accounts.SequenceEqual(nxBefore.Accounts)&&nxPaid.Documents.SequenceEqual(nxBefore.Documents)&&nxPaid.Characters.Length==1);Equal(JsonSerializer.SerializeToNode(nxExpectedPaid)!,JsonSerializer.SerializeToNode(Role(nxPaid)!)!);
    int nxKills=0,nxNotices=0;
    for(int nxIndex=0;nxIndex<4;nxIndex++){
        phase="ordinary-acceleration-next-room-"+nxIndex;var nxSpec=nxRoute.Rooms[nxIndex];Need(nxSpec.Map==nxMaps[nxIndex]&&nxSpec.X==nxIndex&&nxSpec.Y==0&&nxSpec.Monsters.SequenceEqual(nxCodes[nxIndex])&&nxSpec.BossSlots.SequenceEqual(nxIndex==3?new[]{1}:Array.Empty<int>())&&nxSpec.Exits==(nxIndex==0?1:nxIndex==3?4:5));
        if(nxIndex>0){Need(LevelAcceleration.Connected(nxRoute.Rooms[nxIndex-1],nxSpec)&&!nxActor.SettlementStarted&&nxActor.KilledByMap[nxMaps[nxIndex-1]].Count==nxCodes[nxIndex-1].Length);var nxMove=await retainedPeer.Exchange(45,[nxSpec.X,nxSpec.Y]);NxOne(nxMove,1,45,[1]);NxOne(nxMove,0,29,NxRoom(nxIndex));NxOne(nxMove,0,36,nxFatigue);NxNoResult(nxMove);Need(nxActor.MapId==nxSpec.Map&&nxActor.Room==nxIndex);Same(nxPaid,Capture());}
        var nxLoad=await retainedPeer.Exchange(37,[]);NxOne(nxLoad,1,37,[1]);NxOne(nxLoad,0,30,new byte[5]);NxOne(nxLoad,0,36,nxFatigue);NxNoResult(nxLoad);Same(nxPaid,Capture());
        Need(nxActor.Phase=="Dungeon"&&ReferenceEquals(nxActor.AccelerationRun,nxBound)&&nxActor.MapId==nxSpec.Map&&nxActor.LoadedRooms.TryGetValue((nxSpec.X,nxSpec.Y),out var nxVisibleMap)&&nxVisibleMap==nxSpec.Map&&nxActor.GroundDrops.Count==0&&!nxActor.SettlementStarted);
        var nxActors=Packets.BaseRoomMonsters(nxSpec.Map);Need(nxActors.Length==nxCodes[nxIndex].Length);
        for(int nxJ=0;nxJ<nxActors.Length;nxJ++){
            phase="ordinary-acceleration-next-actor-"+nxKills;var nxMob=nxActors[nxJ];Need(nxMob.Item1==nxFirst[nxIndex]+nxJ&&nxMob.Item2==nxCodes[nxIndex][nxJ]&&nxMob.Item3==5&&nxMob.Item4==(nxIndex==3&&nxJ==1?3:0)&&nxMob.Item5==0&&nxMob.Item6==255&&!Packets.IsExtendedFriend(nxSpec.Map,nxMob.Item1)&&nxActor.KilledByMap.GetValueOrDefault(nxSpec.Map)?.Contains(nxMob.Item1)!=true);
            var nxDeath=await retainedPeer.Exchange(39,BitConverter.GetBytes((uint)nxMob.Item1));nxKills++;byte[] nxEmptyDrop=[(byte)nxMob.Item1,(byte)(nxMob.Item1>>8),0,0,0,0,255,0,0];NxOne(nxDeath,0,38,nxEmptyDrop);NxOne(nxDeath,0,37,NxExp(5,nxBase,120));Need(!nxDeath.Any(f=>Key(f,0,14)||Key(f,0,34)||Key(f,0,35)));
            int nxCount=nxDeath.Count(f=>Key(f,0,31));bool nxLast=nxIndex==3&&nxJ+1==nxActors.Length;Need(nxCount==(nxLast?1:0));if(nxLast)NxOne(nxDeath,0,31,new byte[1]);nxNotices+=nxCount;Need(nxActor.KilledByMap[nxSpec.Map].Contains(nxMob.Item1)&&nxActor.GroundDrops.Count==0&&nxActor.SettlementStarted==nxLast&&!nxActor.SettlementPublished);Same(nxPaid,Capture());
        }
        Need(nxActor.KilledByMap[nxSpec.Map].SetEquals(nxActors.Select(m=>(uint)m.Item1)));
    }
    Need(nxKills==17&&nxNotices==1&&nxActor.SettlementStarted&&!nxActor.SettlementPublished&&nxActor.MapId==310313&&nxActor.GroundDrops.Count==0&&nxActor.KilledByMap.Count==4);
    phase="ordinary-acceleration-next-settlement-exchange";var nxEnterAt=nxActor.DungeonEnteredAt;var nxBegin=DateTimeOffset.UtcNow;var nxResult=await retainedPeer.Exchange(46,new byte[16]);var nxEnd=DateTimeOffset.UtcNow;
    phase="ordinary-acceleration-next-result34-shape";var nxReport=nxResult.Where(f=>Key(f,0,34)).ToArray();Need(nxReport.Length==1);byte[] nxBody34=Body(nxReport[0]);Need(nxBody34.Length==16);uint nxElapsed=BinaryPrimitives.ReadUInt32LittleEndian(nxBody34.AsSpan(1));phase="ordinary-acceleration-next-result34-elapsed";Need(nxElapsed>=(uint)Math.Max(0,(nxBegin-nxEnterAt).TotalMilliseconds)&&nxElapsed<=(uint)Math.Max(0,(nxEnd-nxEnterAt).TotalMilliseconds));byte[] nxInfo34=new byte[16];BinaryPrimitives.WriteUInt32LittleEndian(nxInfo34.AsSpan(1),nxElapsed);nxInfo34[7]=nxInfo34[8]=1;BinaryPrimitives.WriteUInt16LittleEndian(nxInfo34.AsSpan(9),(ushort)actual.Id);BinaryPrimitives.WriteUInt32LittleEndian(nxInfo34.AsSpan(11),nxElapsed);phase="ordinary-acceleration-next-result34-exact";Need(nxBody34.SequenceEqual(nxInfo34));
    byte[] nxInfo35=new byte[261];BinaryPrimitives.WriteUInt32LittleEndian(nxInfo35,49100);nxInfo35[4]=1;nxInfo35[139]=1;nxInfo35[195]=1;phase="ordinary-acceleration-next-reward35";NxOne(nxResult,0,35,nxInfo35);phase="ordinary-acceleration-next-exp37";NxOne(nxResult,0,37,NxExp(10,nxTotal,270));phase="ordinary-acceleration-next-fatigue36";NxOne(nxResult,0,36,nxFatigue);phase="ordinary-acceleration-next-return261";NxOne(nxResult,0,261,[1]);phase="ordinary-acceleration-next-result-order";Need(nxResult.Where(f=>f[0]==0&&Opcode(f) is 34 or 37 or 35 or 36 or 261).Select(Opcode).SequenceEqual(new ushort[]{34,37,35,36,261}));
    phase="ordinary-acceleration-next-snapshot-envelope";var nxAfter=Capture();var nxExpectedState=JsonNode.Parse(Role(nxPaid)!.StateJson)!.AsObject();nxExpectedState["level"]=10;nxExpectedState["exp"]=nxTotal;nxExpectedState["skills"]=JsonSerializer.SerializeToNode(nxSkills);var nxExpectedRole=(Role(nxPaid)!) with{Level=10,StateJson=nxExpectedState.ToJsonString()};Need(nxAfter.Revision==nxPaid.Revision+1&&nxAfter.Globals==nxPaid.Globals&&nxAfter.Accounts.SequenceEqual(nxPaid.Accounts)&&nxAfter.Documents.SequenceEqual(nxPaid.Documents)&&nxAfter.Characters.Length==1);phase="ordinary-acceleration-next-row-exact";Equal(JsonSerializer.SerializeToNode(nxExpectedRole)!,JsonSerializer.SerializeToNode(Role(nxAfter)!)!);phase="ordinary-acceleration-next-runtime-state";Need(Role(nxAfter)!.Level==10&&CharStore.GetExp(Role(nxAfter)!)==nxTotal&&CharStore.GetSpSpent(Role(nxAfter)!)==0&&CharStore.GetFatigue(Role(nxAfter)!)==150&&nxActor.SettlementPublished&&nxActor.FreeCardClaimed&&!nxActor.CardLayoutReady&&nxActor.CardRound==null&&nxActor.AutoCardDue==default&&nxActor.GroundDrops.Count==0);
    phase="ordinary-acceleration-next-repeat-no-award";var nxRepeat=await retainedPeer.Exchange(46,new byte[16]);Need(!nxRepeat.Any(f=>f[0]==0&&Opcode(f) is 34 or 35 or 37 or 261));Same(nxAfter,Capture());
    phase="ordinary-acceleration-next-return";var nxRetreat=await retainedPeer.Exchange(42,[]);NxOne(nxRetreat,1,42,[1]);Need(nxRetreat.Any(f=>Key(f,0,23)));Prompt(nxRetreat,true);View(nxRetreat,false);NxNoResult(nxRetreat);Need(nxActor.Phase=="Town"&&(nxActor.Town,nxActor.Area,nxActor.X,nxActor.Y,nxActor.Dir)==nxHome&&nxActor.AccelerationRun==null&&nxActor.MapId==0&&nxActor.DungeonId==9507&&nxActor.KilledByMap.Count==0&&nxActor.RoomKills.Count==0&&nxActor.GroundDrops.Count==0&&!nxActor.SettlementStarted&&!nxActor.SettlementPublished);Same(nxAfter,Capture());terminalPhysical=nxAfter;
}
if(!accelerationNext)Configure(false);await Exit(retainedPeer);Same(terminalPhysical,Capture());
                    }
                    if(accelerationNext){
    phase="ordinary-acceleration-next-fresh-retained";
    using(var nxFresh=new NativeClient()){
        await ConnectNormal(nxFresh);Same(terminalPhysical,Capture());var nxSelected=await nxFresh.Exchange(4,[0,0]);Need(Reply(nxSelected,4));Prompt(nxSelected,true);View(nxSelected,false);Same(terminalPhysical,Capture());await Ready(nxFresh);
        var nxRetainedRole=Role(terminalPhysical)!;var nxMemberState=store.GetBladeSong(account);Need(nxRetainedRole.Level==10&&CharStore.GetExp(nxRetainedRole)==expected+54360UL&&CharStore.GetFatigue(nxRetainedRole)==150&&CharStore.GetAcceptedQuests(nxRetainedRole).Count==0&&CharStore.GetCompletedQuests(nxRetainedRole).Count==0&&nxMemberState.HasAcceleration(actual.Id)&&nxMemberState.InitialLevel==2&&nxMemberState.ClaimedLevelReward==0&&Day()==accDay&&Environment.TickCount64-accMono<180000);
    if(accelerationLevelReward){
        phase="ordinary-acceleration-level10-reward-prior";
        var rewBeforeClaim=Capture();Same(terminalPhysical,rewBeforeClaim);
        var rewOwnerActor=Current(rewBeforeClaim)??throw new InvalidOperationException();
        Need(rewOwnerActor.Account==account&&rewOwnerActor.Selected?.Id==actual.Id&&rewOwnerActor.Selected.Level==10&&
            rewOwnerActor.Phase=="Town"&&rewOwnerActor.AccelerationRun==null&&rewOwnerActor.PartyId==0&&
            rewOwnerActor.SpecialRunKind==0&&BladeSongCatalog.IsOpen(game.Activities.Read())&&
            nxMemberState.DeliveryScope==account&&nxMemberState.ClaimedLevelReward==0&&
            BladeSongCatalog.NextLevelReward(2,0,10) is {Level:10,Item:490025811,Count:1});
        var rewPriorDoc=MarketDoc(rewBeforeClaim)??throw new InvalidDataException();
        var rewExpectedMarket=JsonNode.Parse(rewPriorDoc.Raw)!;
        var rewMails=rewExpectedMarket["Mails"]!.AsArray();
        var rewDeliveries=rewExpectedMarket["BladeSongDeliveries"]!.AsObject();
        string rewDelivery=account+"/level/10";
        Need(Num(rewExpectedMarket,"NextId")==2&&rewMails.Count==1&&
            rewDeliveries.Count==1&&rewDeliveries[account+"/welcome"]?.GetValue<string>()==""&&
            !rewDeliveries.ContainsKey(rewDelivery)&&!rewMails[0]!["Claimed"]!.GetValue<bool>()&&
            !rewMails[0]!["Read"]!.GetValue<bool>());
        byte[] rewClaimRequest=new[]{368u,1u}.SelectMany(x=>BitConverter.GetBytes(x)).ToArray();
        void OneRewardFrame(byte[][] frames,int cls,ushort opcode,byte[] expectedBody){
            var found=frames.Where(f=>Key(f,cls,opcode)).ToArray();
            Need(found.Length==1&&Body(found[0]).SequenceEqual(expectedBody));
        }
        void ClaimedView(byte[][] frames){
            byte[] info=new byte[43];info[0]=1;info[1]=10;info[4]=1;
            OneRewardFrame(frames,0,1589,info);OneRewardFrame(frames,0,2085,new byte[808]);
        }
        void RewardFeedback(byte[][] frames,string text){
            byte[] utf=Encoding.GetEncoding(54936).GetBytes(text);
            var notices=frames.Where(f=>Key(f,0,488)).ToArray();
            Need(notices.Length==2&&Body(notices[0]).SequenceEqual(new byte[]{2}.Concat(BitConverter.GetBytes(utf.Length)).Concat(utf))&&
                Body(notices[1]).SequenceEqual(new byte[]{3}.Concat(BitConverter.GetBytes(utf.Length)).Concat(utf)));
        }
        phase="ordinary-acceleration-level10-reward-claim";
        long rewBegan=DateTimeOffset.UtcNow.ToUnixTimeSeconds();
        var rewClaimedFrames=await nxFresh.Exchange(680,rewClaimRequest);
        long rewEnded=DateTimeOffset.UtcNow.ToUnixTimeSeconds();
        Need(ReferenceEquals(Current(Capture()),rewOwnerActor));
        byte[] rewAck=new byte[45];rewAck[0]=1;BinaryPrimitives.WriteUInt32LittleEndian(rewAck.AsSpan(1),368);
        OneRewardFrame(rewClaimedFrames,0,99,[2,0]);ClaimedView(rewClaimedFrames);
        OneRewardFrame(rewClaimedFrames,1,680,rewAck);
        RewardFeedback(rewClaimedFrames,"成长加速 · Lv.10 · Lv10达成礼盒 ×1 已寄到当前角色邮箱，请查收附件。");
        Need(rewClaimedFrames.Where(f=>Key(f,0,99)||Key(f,0,1589)||Key(f,0,2085)||Key(f,1,680)||Key(f,0,488))
            .Select(Opcode).SequenceEqual(new ushort[]{99,1589,2085,680,488,488})&&
            !rewClaimedFrames.Any(f=>f[0]==0&&Opcode(f) is 13 or 14 or 35));
        phase="ordinary-acceleration-level10-reward-physical";
        var rewPaid=Capture();EqualRole(rewBeforeClaim,rewPaid);
        Need(rewPaid.Revision==rewBeforeClaim.Revision+1);
        var rewExpectedWorld=Global(rewBeforeClaim);var rewExpectedMember=rewExpectedWorld["BladeSong"]![account]!;
        rewExpectedMember["Revision"]=Num(rewExpectedMember,"Revision")+1;rewExpectedMember["ClaimedLevelReward"]=10;
        Equal(rewExpectedWorld,Global(rewPaid));
        var rewPaidDoc=MarketDoc(rewPaid)??throw new InvalidDataException();
        Need(rewPaidDoc.Revision==rewPriorDoc.Revision+1&&
            rewPaid.Documents.Where(d=>d.Key!="auction-mailbox").SequenceEqual(rewBeforeClaim.Documents.Where(d=>d.Key!="auction-mailbox")));
        var rewMarket=JsonNode.Parse(rewPaidDoc.Raw)!;
        Need(rewMarket["Mails"]!.AsArray().Count==2);
        var rewObservedMail=rewMarket["Mails"]![1]!;
        long rewCreated=Num(rewObservedMail,"CreatedAt"), rewExpiryBase=Num(rewObservedMail,"ExpiresAt")-30*86400;
        Need(rewCreated>=rewBegan&&rewCreated<=rewEnded&&rewExpiryBase>=rewCreated&&rewExpiryBase<=rewEnded);
        var rewExpectedMail=JsonSerializer.SerializeToNode(new{
            Id=2,ToCharId=actual.Id,ToAccount=account,Sender="成长加速作战！",Title="成长加速作战！",
            Body="[成长加速作战！]活动奖励已送达， 请注意查收。",Gold=0,Cera=0,
            Items=new[]{new{RawItem=(string?)null,Transfer=(object?)null,ItemId=490025811,Count=1,Claimed=false}},
            CreatedAt=rewCreated,ExpiresAt=rewExpiryBase+30*86400,Read=false,Claimed=false,GoldClaimed=false,Saved=false})!;
        Equal(rewExpectedMail,rewObservedMail);rewExpectedMarket["NextId"]=3;
        rewDeliveries[rewDelivery]="";rewMails.Add(rewExpectedMail.DeepClone());Equal(rewExpectedMarket,rewMarket);
        Need(store.GetBladeSong(account).ClaimedLevelReward==10&&Role(rewPaid)!.Level==10&&Day()==accDay);
        async Task RepeatClaim(NativeClient peer){
            var rewRepeated=await peer.Exchange(680,rewClaimRequest);
            OneRewardFrame(rewRepeated,1,680,[0,19,0,112,1,0,0]);
            RewardFeedback(rewRepeated,"成长加速 · 下一档为 Lv.20，达到等级后再领取。");
            Need(rewRepeated.Where(f=>Key(f,1,680)||Key(f,0,488)).Select(Opcode)
                .SequenceEqual(new ushort[]{680,488,488})&&
                !rewRepeated.Any(f=>f[0]==0&&Opcode(f) is 99 or 1589 or 2085 or 13 or 14));
            Same(rewPaid,Capture());
        }
        phase="ordinary-acceleration-level10-reward-repeat";
        await RepeatClaim(nxFresh);
        await Exit(nxFresh);Same(rewPaid,Capture());
        phase="ordinary-acceleration-level10-reward-fresh";
        using(var rewardFresh=new NativeClient()){
            await ConnectNormal(rewardFresh);Same(rewPaid,Capture());
            var rewSelectedAgain=await rewardFresh.Exchange(4,[0,0]);Need(Reply(rewSelectedAgain,4));
            Prompt(rewSelectedAgain,true);ClaimedView(rewSelectedAgain);Same(rewPaid,Capture());await Ready(rewardFresh);
            await RepeatClaim(rewardFresh);
            Configure(false);await Exit(rewardFresh);Same(rewPaid,Capture());
        }
        File.WriteAllBytes(output,JsonSerializer.SerializeToUtf8Bytes(new{
            SourceCommit=Next3150Pin,RustCommit=Required("RUST_COMMIT"),Job=2,Grow=1,
            Level=10,ActualNatural9501=true,ActualNatural9507=true,FirstLevelReward=490025811,
            Quantity=1,ActualFirstClaim=true,RepeatZeros=2,FreshRetained=true,NoAttachmentClaim=true}));
        Console.WriteLine("CSHARP_A022_NATURAL_LEVEL10_REWARD_PASS level=10 item=490025811 quantity=1 first_claim=1 repeat_zero=2 fresh_retained=1 no_attachment_claim=true");
        return;
    }
        if(accelerationThird){
    phase="ordinary-acceleration-third-prior";
    var txBefore=Capture();Same(terminalPhysical,txBefore);var txRole=Role(txBefore)??throw new InvalidDataException();var txActor=Current(txBefore)??throw new InvalidOperationException();ulong txBase=expected+54360UL;ulong txTotal=txBase+465640UL;
    Need(txRole.Id==actual.Id&&txRole.Job==2&&CharStore.GetGrowType(txRole)==1&&txRole.Level==10&&CharStore.GetExp(txRole)==txBase&&txBase>=55360&&txBase<56395&&CharStore.GetSpSpent(txRole)==0&&CharStore.GetFatigue(txRole)==150&&CharStore.GetFatigueLimit(txRole)==156&&CharStore.GetAcceptedQuests(txRole).Count==0&&CharStore.GetCompletedQuests(txRole).Count==0&&txActor.Selected?.Id==actual.Id&&txActor.Phase=="Town"&&txActor.PartyId==0&&txActor.SpecialRunKind==0&&txActor.AccelerationRun==null&&txActor.GrowthRun==null&&txActor.MiangRun==null&&BladeSongCatalog.IsOpen(game.Activities.Read())&&store.GetBladeSong(account).HasAcceleration(actual.Id)&&GmPanelRates.Cost(3)==3&&!ModCatalog.CollectionEnabled&&ModCatalog.Data.Coins==null);
    // Static pinned job2/grow1 Lv10 has 14 source-granted rows; Lv15 source grants one new free skill.
    int[][] txSkills=[[4,1,2],[5,1,4],[12,1,5],[18,1,105],[27,1,6],[47,1,1],[55,1,106],[169,1,0],[174,1,103],[179,7,102],[190,1,3],[197,1,107],[501,1,108],[511,1,104]];
    int[][] txFinalSkills=[[4,1,2],[5,1,4],[7,1,7],[12,1,5],[18,1,105],[27,1,6],[47,1,1],[55,1,106],[169,1,0],[174,1,103],[179,7,102],[190,1,3],[197,1,107],[501,1,108],[511,1,104]];
    var txOld=JsonNode.Parse(txRole.StateJson)!.AsObject();Equal(JsonSerializer.SerializeToNode(txSkills)!,txOld["skills"]!);Need(txOld["expert_job"]==null&&txOld["fatigue_day"]!.GetValue<string>()==CharStore.FatigueDay(DateTimeOffset.UtcNow));
    var txHome=(txActor.Town,txActor.Area,txActor.X,txActor.Y,txActor.Dir);
    uint[][] txCodes=[[11,11,7],[7,11,4,11],[13,12,5001,4,4],[22,4,7],[210,210,210,5002,211],[210,50001,5003,210,210],[107000911,210,210,211,211]];uint[] txMaps=[310314,310315,310316,310317,310318,310319,310320];ushort[] txFirst=[402,405,409,414,417,422,427];byte[] txX=[0,1,2,3,3,4,5],txY=[1,1,1,1,0,0,0],txExits=[1,5,5,6,9,5,4];
    var txRoute=LevelAcceleration.Find(9502)??throw new InvalidDataException();Need(txRoute.Levels.SequenceEqual(new[]{10,11,12,13,14,15,16})&&txRoute.ClearExp==465640&&txRoute.Fatigue==3&&txRoute.Basis==10&&txRoute.Difficulty==2&&txRoute.Start==310314&&txRoute.Boss==310320&&txRoute.Rooms.Select(m=>m.Map).SequenceEqual(txMaps));
    void TxOne(byte[][] all,int cls,ushort op,byte[] body){var found=all.Where(f=>Key(f,cls,op)).ToArray();Need(found.Length==1&&Body(found[0]).SequenceEqual(body));}
    void TxNoResult(byte[][] all)=>Need(!all.Any(f=>f[0]==0&&Opcode(f) is 31 or 34 or 35 or 38));
    byte[] TxExp(byte lev,ulong exp,ushort sp){byte[] bytes=new byte[91];bytes[0]=lev;BinaryPrimitives.WriteUInt64LittleEndian(bytes.AsSpan(1),exp);BinaryPrimitives.WriteUInt16LittleEndian(bytes.AsSpan(13),sp);BinaryPrimitives.WriteUInt16LittleEndian(bytes.AsSpan(15),sp);return bytes;}
    byte[] TxRoom(int index){int n=txCodes[index].Length;byte[] bytes=new byte[23+22*n];bytes[0]=txX[index];bytes[1]=txY[index];BinaryPrimitives.WriteUInt32LittleEndian(bytes.AsSpan(3),523124044);bytes[7]=2;bytes[9]=1;bytes[13]=1;BinaryPrimitives.WriteUInt32LittleEndian(bytes.AsSpan(14),txMaps[index]);bytes[18]=(byte)n;for(int j=0;j<n;j++){int pos=19+22*j;BinaryPrimitives.WriteUInt32LittleEndian(bytes.AsSpan(pos+2),(uint)j);BinaryPrimitives.WriteUInt16LittleEndian(bytes.AsSpan(pos+6),(ushort)(txFirst[index]+j));BinaryPrimitives.WriteUInt32LittleEndian(bytes.AsSpan(pos+8),txCodes[index][j]);bytes[pos+12]=10;bytes[pos+13]=(byte)((index==3||index==6)&&j==0?3:0);bytes[pos+16]=255;}bytes[^1]=255;return bytes;}
    byte[] txFatigue=new byte[10];txFatigue[0]=9;txFatigue[2]=156;
    phase="ordinary-acceleration-third-entry";var txSelector=await nxFresh.Exchange(15,[]);TxOne(txSelector,1,15,[1,1,0]);TxOne(txSelector,0,27,new byte[47]);Need(txActor.Phase=="Town");Same(txBefore,Capture());
    byte[] txSelection=new byte[5];BinaryPrimitives.WriteUInt32LittleEndian(txSelection,9502);txSelection[4]=2;var txEntered=await nxFresh.Exchange(16,txSelection);
    byte[] txInfo28=new byte[38];BinaryPrimitives.WriteUInt32LittleEndian(txInfo28,9502);txInfo28[4]=2;txInfo28[8]=5;txInfo28[10]=txInfo28[11]=255;txInfo28[16]=12;txInfo28.AsSpan(20,4).Fill(255);
    TxOne(txEntered,1,16,[1,3,..BitConverter.GetBytes((ushort)actual.Id)]);TxOne(txEntered,0,28,txInfo28);TxOne(txEntered,0,29,TxRoom(0));TxOne(txEntered,0,36,txFatigue);TxNoResult(txEntered);
    var txBound=txActor.AccelerationRun??throw new InvalidDataException();Need(txBound.Character==actual.Id&&ReferenceEquals(txBound.Route,txRoute)&&txActor.Phase=="DungeonSelect"&&txActor.DungeonId==9502&&txActor.MapId==310314&&txActor.DungeonDifficulty==2&&txActor.ActiveDungeonRoute==null&&txActor.SirocoChainQuest==0&&!txActor.SettlementStarted&&!txActor.SettlementPublished&&!txActor.Op31Sent&&txActor.EntryPetSerial==0&&txActor.AssaultPotionClears==0&&txActor.JoannPotionClears==0);
    var txPaid=Capture();var txPaidState=JsonNode.Parse(txRole.StateJson)!.AsObject();txPaidState["fatigue"]=147;var txExpectedPaid=txRole with{StateJson=txPaidState.ToJsonString()};Need(txPaid.Revision==txBefore.Revision+1&&txPaid.Globals==txBefore.Globals&&txPaid.Accounts.SequenceEqual(txBefore.Accounts)&&txPaid.Documents.SequenceEqual(txBefore.Documents)&&txPaid.Characters.Length==1);Equal(JsonSerializer.SerializeToNode(txExpectedPaid)!,JsonSerializer.SerializeToNode(Role(txPaid)!)!);
    int txKills=0,txNotices=0;
    for(int txIndex=0;txIndex<7;txIndex++){
        phase="ordinary-acceleration-third-room-"+txIndex;var txSpec=txRoute.Rooms[txIndex];Need(txSpec.Map==txMaps[txIndex]&&txSpec.X==txX[txIndex]&&txSpec.Y==txY[txIndex]&&txSpec.Monsters.SequenceEqual(txCodes[txIndex])&&txSpec.BossSlots.SequenceEqual((txIndex==3||txIndex==6)?new[]{0}:Array.Empty<int>())&&txSpec.Exits==txExits[txIndex]&&txSpec.Teams.Length==0);
        if(txIndex>0){Need(LevelAcceleration.Connected(txRoute.Rooms[txIndex-1],txSpec)&&!txActor.SettlementStarted&&txActor.KilledByMap[txMaps[txIndex-1]].Count==txCodes[txIndex-1].Length);var txMove=await nxFresh.Exchange(45,[txSpec.X,txSpec.Y]);TxOne(txMove,1,45,[1]);TxOne(txMove,0,29,TxRoom(txIndex));TxOne(txMove,0,36,txFatigue);TxNoResult(txMove);Need(txActor.MapId==txSpec.Map&&txActor.Room==txIndex);Same(txPaid,Capture());}
        var txLoad=await nxFresh.Exchange(37,[]);TxOne(txLoad,1,37,[1]);TxOne(txLoad,0,30,new byte[5]);TxOne(txLoad,0,36,txFatigue);TxNoResult(txLoad);Same(txPaid,Capture());
        Need(txActor.Phase=="Dungeon"&&ReferenceEquals(txActor.AccelerationRun,txBound)&&txActor.MapId==txSpec.Map&&txActor.LoadedRooms.TryGetValue((txSpec.X,txSpec.Y),out var txVisibleMap)&&txVisibleMap==txSpec.Map&&txActor.GroundDrops.Count==0&&!txActor.SettlementStarted);
        var txActors=Packets.BaseRoomMonsters(txSpec.Map);Need(txActors.Length==txCodes[txIndex].Length);
        for(int txJ=0;txJ<txActors.Length;txJ++){
            phase="ordinary-acceleration-third-actor-"+txKills;var txMob=txActors[txJ];Need(txMob.Item1==txFirst[txIndex]+txJ&&txMob.Item2==txCodes[txIndex][txJ]&&txMob.Item3==10&&txMob.Item4==((txIndex==3||txIndex==6)&&txJ==0?3:0)&&txMob.Item5==0&&txMob.Item6==255&&!Packets.IsExtendedFriend(txSpec.Map,txMob.Item1)&&txActor.KilledByMap.GetValueOrDefault(txSpec.Map)?.Contains(txMob.Item1)!=true);
            var txDeath=await nxFresh.Exchange(39,BitConverter.GetBytes((uint)txMob.Item1));txKills++;byte[] txEmptyDrop=[(byte)txMob.Item1,(byte)(txMob.Item1>>8),0,0,0,0,255,0,0];TxOne(txDeath,0,38,txEmptyDrop);TxOne(txDeath,0,37,TxExp(10,txBase,270));Need(!txDeath.Any(f=>Key(f,0,14)||Key(f,0,34)||Key(f,0,35)));
            int txCount=txDeath.Count(f=>Key(f,0,31));bool txLast=txIndex==6&&txJ+1==txActors.Length;Need(txCount==(txLast?1:0));if(txLast)TxOne(txDeath,0,31,new byte[1]);txNotices+=txCount;Need(txActor.KilledByMap[txSpec.Map].Contains(txMob.Item1)&&txActor.GroundDrops.Count==0&&txActor.SettlementStarted==txLast&&!txActor.SettlementPublished);Same(txPaid,Capture());
        }
        Need(txActor.KilledByMap[txSpec.Map].SetEquals(txActors.Select(m=>(uint)m.Item1)));
    }
    Need(txKills==30&&txNotices==1&&txActor.SettlementStarted&&!txActor.SettlementPublished&&txActor.MapId==310320&&txActor.GroundDrops.Count==0&&txActor.KilledByMap.Count==7);
    phase="ordinary-acceleration-third-settlement-exchange";var txEnterAt=txActor.DungeonEnteredAt;var txBegin=DateTimeOffset.UtcNow;var txResult=await nxFresh.Exchange(46,new byte[16]);var txEnd=DateTimeOffset.UtcNow;
    phase="ordinary-acceleration-third-result34-shape";var txReport=txResult.Where(f=>Key(f,0,34)).ToArray();Need(txReport.Length==1);byte[] txBody34=Body(txReport[0]);Need(txBody34.Length==16);uint txElapsed=BinaryPrimitives.ReadUInt32LittleEndian(txBody34.AsSpan(1));phase="ordinary-acceleration-third-result34-elapsed";Need(txElapsed>=(uint)Math.Max(0,(txBegin-txEnterAt).TotalMilliseconds)&&txElapsed<=(uint)Math.Max(0,(txEnd-txEnterAt).TotalMilliseconds));byte[] txInfo34=new byte[16];BinaryPrimitives.WriteUInt32LittleEndian(txInfo34.AsSpan(1),txElapsed);txInfo34[7]=txInfo34[8]=1;BinaryPrimitives.WriteUInt16LittleEndian(txInfo34.AsSpan(9),(ushort)actual.Id);BinaryPrimitives.WriteUInt32LittleEndian(txInfo34.AsSpan(11),txElapsed);phase="ordinary-acceleration-third-result34-exact";Need(txBody34.SequenceEqual(txInfo34));
    byte[] txInfo35=new byte[261];BinaryPrimitives.WriteUInt32LittleEndian(txInfo35,465640);txInfo35[4]=1;txInfo35[139]=1;txInfo35[195]=1;phase="ordinary-acceleration-third-reward35";TxOne(txResult,0,35,txInfo35);phase="ordinary-acceleration-third-exp37";TxOne(txResult,0,37,TxExp(17,txTotal,690));phase="ordinary-acceleration-third-fatigue36";TxOne(txResult,0,36,txFatigue);phase="ordinary-acceleration-third-return261";TxOne(txResult,0,261,[1]);phase="ordinary-acceleration-third-result-order";Need(txResult.Where(f=>f[0]==0&&Opcode(f) is 34 or 37 or 35 or 36 or 261).Select(Opcode).SequenceEqual(new ushort[]{34,37,35,36,261}));
    phase="ordinary-acceleration-third-snapshot-envelope";var txAfter=Capture();var txExpectedState=JsonNode.Parse(Role(txPaid)!.StateJson)!.AsObject();txExpectedState["level"]=17;txExpectedState["exp"]=txTotal;txExpectedState["skills"]=JsonSerializer.SerializeToNode(txFinalSkills);var txExpectedRole=(Role(txPaid)!) with{Level=17,StateJson=txExpectedState.ToJsonString()};Need(txAfter.Revision==txPaid.Revision+1&&txAfter.Globals==txPaid.Globals&&txAfter.Accounts.SequenceEqual(txPaid.Accounts)&&txAfter.Documents.SequenceEqual(txPaid.Documents)&&txAfter.Characters.Length==1);phase="ordinary-acceleration-third-row-exact";Equal(JsonSerializer.SerializeToNode(txExpectedRole)!,JsonSerializer.SerializeToNode(Role(txAfter)!)!);phase="ordinary-acceleration-third-runtime-state";Need(Role(txAfter)!.Level==17&&CharStore.GetExp(Role(txAfter)!)==txTotal&&CharStore.GetSpSpent(Role(txAfter)!)==0&&CharStore.GetFatigue(Role(txAfter)!)==147&&txActor.SettlementPublished&&txActor.FreeCardClaimed&&!txActor.CardLayoutReady&&txActor.CardRound==null&&txActor.AutoCardDue==default&&txActor.GroundDrops.Count==0);
    phase="ordinary-acceleration-third-repeat-no-award";var txRepeat=await nxFresh.Exchange(46,new byte[16]);Need(!txRepeat.Any(f=>f[0]==0&&Opcode(f) is 34 or 35 or 37 or 261));Same(txAfter,Capture());
    phase="ordinary-acceleration-third-return";var txRetreat=await nxFresh.Exchange(42,[]);TxOne(txRetreat,1,42,[1]);Need(txRetreat.Any(f=>Key(f,0,23)));Prompt(txRetreat,true);View(txRetreat,false);TxNoResult(txRetreat);Need(txActor.Phase=="Town"&&(txActor.Town,txActor.Area,txActor.X,txActor.Y,txActor.Dir)==txHome&&txActor.AccelerationRun==null&&txActor.MapId==0&&txActor.DungeonId==9502&&txActor.KilledByMap.Count==0&&txActor.RoomKills.Count==0&&txActor.GroundDrops.Count==0&&!txActor.SettlementStarted&&!txActor.SettlementPublished);Same(txAfter,Capture());terminalPhysical=txAfter;
        }
        if(!accelerationThird)Configure(false);await Exit(nxFresh);Same(terminalPhysical,Capture());
    }
    if(accelerationThird){
        phase="ordinary-acceleration-third-fresh-retained";
        using(var txFresh=new NativeClient()){
            await ConnectNormal(txFresh);Same(terminalPhysical,Capture());var selectedThird=await txFresh.Exchange(4,[0,0]);Need(Reply(selectedThird,4));Prompt(selectedThird,true);View(selectedThird,false);Same(terminalPhysical,Capture());await Ready(txFresh);
            var roleThird=Role(terminalPhysical)!;var memberThird=store.GetBladeSong(account);Need(roleThird.Level==17&&CharStore.GetExp(roleThird)==expected+520000UL&&CharStore.GetFatigue(roleThird)==147&&CharStore.GetAcceptedQuests(roleThird).Count==0&&CharStore.GetCompletedQuests(roleThird).Count==0&&memberThird.HasAcceleration(actual.Id)&&memberThird.InitialLevel==2&&memberThird.ClaimedLevelReward==0&&Day()==accDay&&Environment.TickCount64-accMono<180000);
            if(accelerationFourth){
    phase="ordinary-acceleration-fourth-prior";
    var fxBefore=Capture();Same(terminalPhysical,fxBefore);var fxRole=Role(fxBefore)??throw new InvalidDataException();var fxActor=Current(fxBefore)??throw new InvalidOperationException();ulong fxBase=expected+520000UL;ulong fxTotal=fxBase+698958UL;
    Need(fxRole.Id==actual.Id&&fxRole.Job==2&&CharStore.GetGrowType(fxRole)==1&&fxRole.Level==17&&CharStore.GetExp(fxRole)==fxBase&&fxBase>=521000&&fxBase<522035&&CharStore.GetSpSpent(fxRole)==0&&CharStore.GetFatigue(fxRole)==147&&CharStore.GetFatigueLimit(fxRole)==156&&CharStore.GetAcceptedQuests(fxRole).Count==0&&CharStore.GetCompletedQuests(fxRole).Count==0&&fxActor.Selected?.Id==actual.Id&&fxActor.Phase=="Town"&&fxActor.PartyId==0&&fxActor.SpecialRunKind==0&&fxActor.AccelerationRun==null&&fxActor.GrowthRun==null&&fxActor.MiangRun==null&&BladeSongCatalog.IsOpen(game.Activities.Read())&&store.GetBladeSong(account).HasAcceleration(actual.Id)&&GmPanelRates.Cost(3)==3&&!ModCatalog.CollectionEnabled&&ModCatalog.Data.Coins==null);
    // Fixed source job2/grow1 Lv17 through Lv20 retains the same 15 free-skill rows.
    int[][] fxSkills=[[4,1,2],[5,1,4],[7,1,7],[12,1,5],[18,1,105],[27,1,6],[47,1,1],[55,1,106],[169,1,0],[174,1,103],[179,7,102],[190,1,3],[197,1,107],[501,1,108],[511,1,104]];
    int[][] fxFinalSkills=[[4,1,2],[5,1,4],[7,1,7],[12,1,5],[18,1,105],[27,1,6],[47,1,1],[55,1,106],[169,1,0],[174,1,103],[179,7,102],[190,1,3],[197,1,107],[501,1,108],[511,1,104]];
    var fxOld=JsonNode.Parse(fxRole.StateJson)!.AsObject();Equal(JsonSerializer.SerializeToNode(fxSkills)!,fxOld["skills"]!);Need(fxOld["expert_job"]==null&&fxOld["fatigue_day"]!.GetValue<string>()==CharStore.FatigueDay(DateTimeOffset.UtcNow));
    var fxHome=(fxActor.Town,fxActor.Area,fxActor.X,fxActor.Y,fxActor.Dir);
    uint[][] fxCodes=[[51,51,50],[70,72,50,50,51,72,72],[70,72,50,51,50,51],[50,51,71,72,50,72],[34,33,33,38,37,50094,33],[39,50008,75,75,37,50094,34],[34,3001,75,75,50094]];uint[] fxMaps=[310321,310322,310323,310324,310325,310326,310327];ushort[] fxFirst=[402,405,412,418,424,431,438];byte[] fxX=[3,2,1,0,0,1,2],fxY=[1,1,1,1,0,0,0],fxExits=[4,5,5,3,9,5,4];
    var fxRoute=LevelAcceleration.Find(9503)??throw new InvalidDataException();Need(fxRoute.Levels.SequenceEqual(new[]{17,18,19})&&fxRoute.ClearExp==698958&&fxRoute.Fatigue==3&&fxRoute.Basis==17&&fxRoute.Difficulty==2&&fxRoute.Start==310321&&fxRoute.Boss==310327&&fxRoute.Rooms.Select(m=>m.Map).SequenceEqual(fxMaps));
    void FxOne(byte[][] all,int cls,ushort op,byte[] body){var found=all.Where(f=>Key(f,cls,op)).ToArray();Need(found.Length==1&&Body(found[0]).SequenceEqual(body));}
    void FxNoResult(byte[][] all)=>Need(!all.Any(f=>f[0]==0&&Opcode(f) is 31 or 34 or 35 or 38));
    byte[] FxExp(byte lev,ulong exp,ushort sp){byte[] bytes=new byte[91];bytes[0]=lev;BinaryPrimitives.WriteUInt64LittleEndian(bytes.AsSpan(1),exp);BinaryPrimitives.WriteUInt16LittleEndian(bytes.AsSpan(13),sp);BinaryPrimitives.WriteUInt16LittleEndian(bytes.AsSpan(15),sp);return bytes;}
    byte[] FxRoom(int index){int n=fxCodes[index].Length;byte[] bytes=new byte[23+22*n];bytes[0]=fxX[index];bytes[1]=fxY[index];BinaryPrimitives.WriteUInt32LittleEndian(bytes.AsSpan(3),523124044);bytes[7]=2;bytes[9]=1;bytes[13]=1;BinaryPrimitives.WriteUInt32LittleEndian(bytes.AsSpan(14),fxMaps[index]);bytes[18]=(byte)n;for(int j=0;j<n;j++){int pos=19+22*j;BinaryPrimitives.WriteUInt32LittleEndian(bytes.AsSpan(pos+2),(uint)j);BinaryPrimitives.WriteUInt16LittleEndian(bytes.AsSpan(pos+6),(ushort)(fxFirst[index]+j));BinaryPrimitives.WriteUInt32LittleEndian(bytes.AsSpan(pos+8),fxCodes[index][j]);bytes[pos+12]=17;bytes[pos+13]=(byte)((index==3&&j==2||index==6&&j==1)?3:0);bytes[pos+16]=255;}bytes[^1]=255;return bytes;}
    byte[] fxFatigue=new byte[10];fxFatigue[0]=12;fxFatigue[2]=156;
    phase="ordinary-acceleration-fourth-entry";var fxSelector=await txFresh.Exchange(15,[]);FxOne(fxSelector,1,15,[1,1,0]);FxOne(fxSelector,0,27,new byte[47]);Need(fxActor.Phase=="Town");Same(fxBefore,Capture());
    byte[] fxSelection=new byte[5];BinaryPrimitives.WriteUInt32LittleEndian(fxSelection,9503);fxSelection[4]=2;var fxEntered=await txFresh.Exchange(16,fxSelection);
    byte[] fxInfo28=new byte[38];BinaryPrimitives.WriteUInt32LittleEndian(fxInfo28,9503);fxInfo28[4]=2;fxInfo28[8]=2;fxInfo28[10]=fxInfo28[11]=255;fxInfo28[16]=12;fxInfo28.AsSpan(20,4).Fill(255);
    FxOne(fxEntered,1,16,[1,3,..BitConverter.GetBytes((ushort)actual.Id)]);FxOne(fxEntered,0,28,fxInfo28);FxOne(fxEntered,0,29,FxRoom(0));FxOne(fxEntered,0,36,fxFatigue);FxNoResult(fxEntered);
    var fxBound=fxActor.AccelerationRun??throw new InvalidDataException();Need(fxBound.Character==actual.Id&&ReferenceEquals(fxBound.Route,fxRoute)&&fxActor.Phase=="DungeonSelect"&&fxActor.DungeonId==9503&&fxActor.MapId==310321&&fxActor.DungeonDifficulty==2&&fxActor.ActiveDungeonRoute==null&&fxActor.SirocoChainQuest==0&&!fxActor.SettlementStarted&&!fxActor.SettlementPublished&&!fxActor.Op31Sent&&fxActor.EntryPetSerial==0&&fxActor.AssaultPotionClears==0&&fxActor.JoannPotionClears==0);
    var fxPaid=Capture();var fxPaidState=JsonNode.Parse(fxRole.StateJson)!.AsObject();fxPaidState["fatigue"]=144;var fxExpectedPaid=fxRole with{StateJson=fxPaidState.ToJsonString()};Need(fxPaid.Revision==fxBefore.Revision+1&&fxPaid.Globals==fxBefore.Globals&&fxPaid.Accounts.SequenceEqual(fxBefore.Accounts)&&fxPaid.Documents.SequenceEqual(fxBefore.Documents)&&fxPaid.Characters.Length==1);Equal(JsonSerializer.SerializeToNode(fxExpectedPaid)!,JsonSerializer.SerializeToNode(Role(fxPaid)!)!);
    int fxKills=0,fxNotices=0;
    for(int fxIndex=0;fxIndex<7;fxIndex++){
        phase="ordinary-acceleration-fourth-room-"+fxIndex;var fxSpec=fxRoute.Rooms[fxIndex];Need(fxSpec.Map==fxMaps[fxIndex]&&fxSpec.X==fxX[fxIndex]&&fxSpec.Y==fxY[fxIndex]&&fxSpec.Monsters.SequenceEqual(fxCodes[fxIndex])&&fxSpec.BossSlots.SequenceEqual(fxIndex==3?new[]{2}:fxIndex==6?new[]{1}:Array.Empty<int>())&&fxSpec.Exits==fxExits[fxIndex]&&fxSpec.Teams.Length==0);
        if(fxIndex>0){Need(LevelAcceleration.Connected(fxRoute.Rooms[fxIndex-1],fxSpec)&&!fxActor.SettlementStarted&&fxActor.KilledByMap[fxMaps[fxIndex-1]].Count==fxCodes[fxIndex-1].Length);var fxMove=await txFresh.Exchange(45,[fxSpec.X,fxSpec.Y]);FxOne(fxMove,1,45,[1]);FxOne(fxMove,0,29,FxRoom(fxIndex));FxOne(fxMove,0,36,fxFatigue);FxNoResult(fxMove);Need(fxActor.MapId==fxSpec.Map&&fxActor.Room==fxIndex);Same(fxPaid,Capture());}
        var fxLoad=await txFresh.Exchange(37,[]);FxOne(fxLoad,1,37,[1]);FxOne(fxLoad,0,30,new byte[5]);FxOne(fxLoad,0,36,fxFatigue);FxNoResult(fxLoad);Same(fxPaid,Capture());
        Need(fxActor.Phase=="Dungeon"&&ReferenceEquals(fxActor.AccelerationRun,fxBound)&&fxActor.MapId==fxSpec.Map&&fxActor.LoadedRooms.TryGetValue((fxSpec.X,fxSpec.Y),out var fxVisibleMap)&&fxVisibleMap==fxSpec.Map&&fxActor.GroundDrops.Count==0&&!fxActor.SettlementStarted);
        var fxActors=Packets.BaseRoomMonsters(fxSpec.Map);Need(fxActors.Length==fxCodes[fxIndex].Length);
        for(int fxJ=0;fxJ<fxActors.Length;fxJ++){
            phase="ordinary-acceleration-fourth-actor-"+fxKills;var fxMob=fxActors[fxJ];Need(fxMob.Item1==fxFirst[fxIndex]+fxJ&&fxMob.Item2==fxCodes[fxIndex][fxJ]&&fxMob.Item3==17&&fxMob.Item4==((fxIndex==3&&fxJ==2||fxIndex==6&&fxJ==1)?3:0)&&fxMob.Item5==0&&fxMob.Item6==255&&!Packets.IsExtendedFriend(fxSpec.Map,fxMob.Item1)&&fxActor.KilledByMap.GetValueOrDefault(fxSpec.Map)?.Contains(fxMob.Item1)!=true);
            var fxDeath=await txFresh.Exchange(39,BitConverter.GetBytes((uint)fxMob.Item1));fxKills++;byte[] fxEmptyDrop=[(byte)fxMob.Item1,(byte)(fxMob.Item1>>8),0,0,0,0,255,0,0];FxOne(fxDeath,0,38,fxEmptyDrop);FxOne(fxDeath,0,37,FxExp(17,fxBase,690));Need(!fxDeath.Any(f=>Key(f,0,14)||Key(f,0,34)||Key(f,0,35)));
            int fxCount=fxDeath.Count(f=>Key(f,0,31));bool fxLast=fxIndex==6&&fxJ+1==fxActors.Length;Need(fxCount==(fxLast?1:0));if(fxLast)FxOne(fxDeath,0,31,new byte[1]);fxNotices+=fxCount;Need(fxActor.KilledByMap[fxSpec.Map].Contains(fxMob.Item1)&&fxActor.GroundDrops.Count==0&&fxActor.SettlementStarted==fxLast&&!fxActor.SettlementPublished);Same(fxPaid,Capture());
        }
        Need(fxActor.KilledByMap[fxSpec.Map].SetEquals(fxActors.Select(m=>(uint)m.Item1)));
    }
    Need(fxKills==41&&fxNotices==1&&fxActor.SettlementStarted&&!fxActor.SettlementPublished&&fxActor.MapId==310327&&fxActor.GroundDrops.Count==0&&fxActor.KilledByMap.Count==7);
    phase="ordinary-acceleration-fourth-settlement-exchange";var fxEnterAt=fxActor.DungeonEnteredAt;var fxBegin=DateTimeOffset.UtcNow;var fxResult=await txFresh.Exchange(46,new byte[16]);var fxEnd=DateTimeOffset.UtcNow;
    phase="ordinary-acceleration-fourth-result34-shape";var fxReport=fxResult.Where(f=>Key(f,0,34)).ToArray();Need(fxReport.Length==1);byte[] fxBody34=Body(fxReport[0]);Need(fxBody34.Length==16);uint fxElapsed=BinaryPrimitives.ReadUInt32LittleEndian(fxBody34.AsSpan(1));phase="ordinary-acceleration-fourth-result34-elapsed";Need(fxElapsed>=(uint)Math.Max(0,(fxBegin-fxEnterAt).TotalMilliseconds)&&fxElapsed<=(uint)Math.Max(0,(fxEnd-fxEnterAt).TotalMilliseconds));byte[] fxInfo34=new byte[16];BinaryPrimitives.WriteUInt32LittleEndian(fxInfo34.AsSpan(1),fxElapsed);fxInfo34[7]=fxInfo34[8]=1;BinaryPrimitives.WriteUInt16LittleEndian(fxInfo34.AsSpan(9),(ushort)actual.Id);BinaryPrimitives.WriteUInt32LittleEndian(fxInfo34.AsSpan(11),fxElapsed);phase="ordinary-acceleration-fourth-result34-exact";Need(fxBody34.SequenceEqual(fxInfo34));
    byte[] fxInfo35=new byte[261];BinaryPrimitives.WriteUInt32LittleEndian(fxInfo35,698958);fxInfo35[4]=1;fxInfo35[139]=1;fxInfo35[195]=1;phase="ordinary-acceleration-fourth-reward35";FxOne(fxResult,0,35,fxInfo35);phase="ordinary-acceleration-fourth-exp37";FxOne(fxResult,0,37,FxExp(20,fxTotal,870));phase="ordinary-acceleration-fourth-fatigue36";FxOne(fxResult,0,36,fxFatigue);phase="ordinary-acceleration-fourth-return261";FxOne(fxResult,0,261,[1]);phase="ordinary-acceleration-fourth-result-order";Need(fxResult.Where(f=>f[0]==0&&Opcode(f) is 34 or 37 or 35 or 36 or 261).Select(Opcode).SequenceEqual(new ushort[]{34,37,35,36,261}));
    phase="ordinary-acceleration-fourth-snapshot-envelope";var fxAfter=Capture();var fxExpectedState=JsonNode.Parse(Role(fxPaid)!.StateJson)!.AsObject();fxExpectedState["level"]=20;fxExpectedState["exp"]=fxTotal;fxExpectedState["skills"]=JsonSerializer.SerializeToNode(fxFinalSkills);var fxExpectedRole=(Role(fxPaid)!) with{Level=20,StateJson=fxExpectedState.ToJsonString()};Need(fxAfter.Revision==fxPaid.Revision+1&&fxAfter.Globals==fxPaid.Globals&&fxAfter.Accounts.SequenceEqual(fxPaid.Accounts)&&fxAfter.Documents.SequenceEqual(fxPaid.Documents)&&fxAfter.Characters.Length==1);phase="ordinary-acceleration-fourth-row-exact";Equal(JsonSerializer.SerializeToNode(fxExpectedRole)!,JsonSerializer.SerializeToNode(Role(fxAfter)!)!);phase="ordinary-acceleration-fourth-runtime-state";Need(Role(fxAfter)!.Level==20&&CharStore.GetExp(Role(fxAfter)!)==fxTotal&&CharStore.GetSpSpent(Role(fxAfter)!)==0&&CharStore.GetFatigue(Role(fxAfter)!)==144&&fxActor.SettlementPublished&&fxActor.FreeCardClaimed&&!fxActor.CardLayoutReady&&fxActor.CardRound==null&&fxActor.AutoCardDue==default&&fxActor.GroundDrops.Count==0);
    phase="ordinary-acceleration-fourth-repeat-no-award";var fxRepeat=await txFresh.Exchange(46,new byte[16]);Need(!fxRepeat.Any(f=>f[0]==0&&Opcode(f) is 34 or 35 or 37 or 261));Same(fxAfter,Capture());
    phase="ordinary-acceleration-fourth-return";var fxRetreat=await txFresh.Exchange(42,[]);FxOne(fxRetreat,1,42,[1]);Need(fxRetreat.Any(f=>Key(f,0,23)));Prompt(fxRetreat,true);View(fxRetreat,false);FxNoResult(fxRetreat);Need(fxActor.Phase=="Town"&&(fxActor.Town,fxActor.Area,fxActor.X,fxActor.Y,fxActor.Dir)==fxHome&&fxActor.AccelerationRun==null&&fxActor.MapId==0&&fxActor.DungeonId==9503&&fxActor.KilledByMap.Count==0&&fxActor.RoomKills.Count==0&&fxActor.GroundDrops.Count==0&&!fxActor.SettlementStarted&&!fxActor.SettlementPublished);Same(fxAfter,Capture());terminalPhysical=fxAfter;
            }
            if(!accelerationFourth)Configure(false);await Exit(txFresh);Same(terminalPhysical,Capture());
        }
        if(accelerationFourth){
        phase="ordinary-acceleration-fourth-fresh-retained";
        using(var fxFresh=new NativeClient()){
            await ConnectNormal(fxFresh);Same(terminalPhysical,Capture());var selectedFourth=await fxFresh.Exchange(4,[0,0]);Need(Reply(selectedFourth,4));Prompt(selectedFourth,true);View(selectedFourth,false);Same(terminalPhysical,Capture());await Ready(fxFresh);
            var roleFourth=Role(terminalPhysical)!;var memberFourth=store.GetBladeSong(account);Need(roleFourth.Level==20&&CharStore.GetExp(roleFourth)==expected+1218958UL&&CharStore.GetFatigue(roleFourth)==144&&CharStore.GetAcceptedQuests(roleFourth).Count==0&&CharStore.GetCompletedQuests(roleFourth).Count==0&&memberFourth.HasAcceleration(actual.Id)&&memberFourth.InitialLevel==2&&memberFourth.ClaimedLevelReward==0&&Day()==accDay&&Environment.TickCount64-accMono<240000);
            if(natural20Past){terminalPhysical=await OrdinaryPastNatural20(fxFresh,terminalPhysical);Need(Day()==accDay&&Environment.TickCount64-accMono<240000);}
            Configure(false);
             if(natural20Map10){terminalPhysical=await OrdinaryMap10AfterPast(fxFresh,terminalPhysical);Need(Day()==accDay&&Environment.TickCount64-accMono<480000);}
             if(natural20Story3170){terminalPhysical=await Ordinary3170AfterMap10(fxFresh,terminalPhysical);Need(Day()==accDay&&Environment.TickCount64-accMono<480000);}
             if(natural20Story3170){long closingBefore=Environment.TickCount64;await Exit(fxFresh);terminalPhysical=Verify3170RestLeave(terminalPhysical,story3170RestBefore,story3170RestAfter,closingBefore,Environment.TickCount64);}
             else{await Exit(fxFresh);Same(terminalPhysical,Capture());}
        }
        if(natural20Story3170){
            phase="natural20-3170-fresh";
            using(var storyFresh=new NativeClient()){
                long freshStartBefore=Environment.TickCount64;
                await ConnectNormal(storyFresh);Same(terminalPhysical,Capture());var frames=await storyFresh.Exchange(4,[0,0]);Need(Reply(frames,4));Same(terminalPhysical,Capture());await Ready(storyFresh);
                long freshStartAfter=Environment.TickCount64;
                var row=Role(terminalPhysical)??throw new InvalidDataException();Need(row.Id==actual.Id&&row.AccountId==account&&row.Level>=20&&CharStore.GetAcceptedQuests(row).SequenceEqual(new uint[]{3170})&&!CharStore.GetCompletedQuests(row).Contains(3170u)&&CharStore.GetCompletedQuests(row).Contains(3169u)&&TownResume.Read(row) is {Town:40,Area:7}&&CharStore.GetFatigue(row)==142&&Day()==accDay);
                long freshExitBefore=Environment.TickCount64;await Exit(storyFresh);terminalPhysical=Verify3170RestLeave(terminalPhysical,freshStartBefore,freshStartAfter,freshExitBefore,Environment.TickCount64);
            }
            File.WriteAllBytes(output,JsonSerializer.SerializeToUtf8Bytes(new{SourceCommit=Next3150Pin,RustCommit=Required("RUST_COMMIT"),Job=2,Grow=1,ActualNatural20=true,ActualMap10=true,ActualQuest3170Accept=true,DuplicateAcceptNoWrite=true,ActualDungeon=13,ActualFirstMap=57912,ActualFirstActors=4,ActualFirstHostiles=2,FinalFatigue=142,ActualLoad=true,ActualRetreat=true,ActualRest600=true,ActualRestLeaveBounded=true,FreshRetained=true,NoQuestCompletion=true,NoSettlement=true,NoExtraReward=true}));
            Console.WriteLine("CSHARP_ORDINARY_JOB2_NATURAL20_STORY3170_PASS natural-level20=1 actual-map10=1 quest3170-accepted=1 duplicate-no-write=1 dungeon=13 first-map=57912 actors=4 hostiles=2 fatigue=142 load=1 retreat=1 rest600=1 rest-leave-bounded=1 fresh-retained=1 no-quest-completion=true no-settlement=true no-extra-reward=true");return;
        }
        if(natural20Map10){
            phase="natural20-map10-fresh";
            using(var mapFresh=new NativeClient()){
                await ConnectNormal(mapFresh);Same(terminalPhysical,Capture());
                var frames=await mapFresh.Exchange(4,[0,0]);Need(Reply(frames,4));Same(terminalPhysical,Capture());await Ready(mapFresh);
                var row=Role(terminalPhysical)??throw new InvalidDataException();
                Need(row.Id==actual.Id&&row.AccountId==account&&CharStore.GetCompletedQuests(row).Contains(3161u)&&CharStore.GetCompletedQuests(row).Contains(3167u)&&TownResume.Read(row) is {Town:40,Area:7}&&CharStore.GetFatigue(row)==143&&Day()==accDay);
                await Exit(mapFresh);Same(terminalPhysical,Capture());
            }
            File.WriteAllBytes(output,JsonSerializer.SerializeToUtf8Bytes(new{SourceCommit=Next3150Pin,RustCommit=Required("RUST_COMMIT"),Job=2,Grow=1,ActualNatural20=true,ActualPast=true,ActualMap10Entry=true,DistinctRooms=8,ActualEnemies=78,FinalFatigue=143,ActualSettlement=true,ActualFreeCard=true,FreshRetained=true,DuplicateNoWrite=true,NoLevelRewardClaim=true,NoAttachmentClaim=true}));
            Console.WriteLine("CSHARP_ORDINARY_JOB2_NATURAL20_MAP10_PASS natural-level20=1 actual-past=1 actual-map10=1 rooms=8 enemies=78 fatigue=143 settlement=1 actual-free-card=1 fresh-retained=1 duplicate-no-write=1 no-level-reward-claim=true no-attachment-claim=true");return;
        }
        if(natural20Past){
            File.WriteAllBytes(output,JsonSerializer.SerializeToUtf8Bytes(new{SourceCommit=Next3150Pin,RustCommit=Required("RUST_COMMIT"),Job=2,Grow=1,Level=20,ActualNatural20=true,ActualFreshBeforePast=true,ActualPreview=true,ActualPastOnce=true,ExactRoleAndSourceCarry=true,Actual3156=true,Actual3161=true,Actual3167=true,ActualGateEligibility=true,RepeatNoWrite=true,NoMapEntry=true,NoLevelRewardClaim=true,NoAttachmentClaim=true}));
            Console.WriteLine("CSHARP_ORDINARY_JOB2_NATURAL20_PAST_PASS natural-level20=1 fresh-before-past=1 actual-preview=1 actual-past-once=1 exact-role-and-source-carry=1 quests3156-3161-3167=1 ordinary-gate-eligible=1 repeat-no-write=1 no-map-entry=true no-level-reward-claim=true no-attachment-claim=true");return;
        }
        File.WriteAllBytes(output,JsonSerializer.SerializeToUtf8Bytes(new{SourceCommit=Next3150Pin,RustCommit=Required("RUST_COMMIT"),Job=2,Grow=1,Level=20,ActualTutorial=true,ActualRosterDesignation=true,ActualConfirmation=true,ActualClear9501=true,ActualClear9507=true,ActualEntry9502=true,ActualClear9502=true,ActualEntry9503=true,ActualSevenRoomClear=true,ActualFourthEnemyCount=41,FourthAwardExp=698958,OneFourthSettlement=true,FreshRetained=true,NoLevelRewardClaim=true,NoCardOrOtherReward=true,NoAttachmentClaim=true}));
        Console.WriteLine("CSHARP_ORDINARY_JOB2_ACCELERATION_FOURTH_CLEAR_PASS natural-lv2=1 actual-clear9501=1 natural-lv5=1 actual-clear9507=1 natural-lv10=1 actual-clear9502=1 natural-lv17=1 entry9503=1 rooms=7 enemies=41 fixed-exp=698958 level=20 one-settlement=1 fresh-retained=1 no-level-reward-claim=true no-card-or-other-reward=true");return;
        }
        File.WriteAllBytes(output,JsonSerializer.SerializeToUtf8Bytes(new{SourceCommit=Next3150Pin,RustCommit=Required("RUST_COMMIT"),Job=2,Grow=1,Level=17,ActualTutorial=true,ActualRosterDesignation=true,ActualConfirmation=true,ActualClear9501=true,ActualClear9507=true,ActualEntry9502=true,ActualSevenRoomClear=true,ActualThirdEnemyCount=30,ThirdAwardExp=465640,OneThirdSettlement=true,FreshRetained=true,NoLevelRewardClaim=true,NoCardOrOtherReward=true,NoAttachmentClaim=true}));
        Console.WriteLine("CSHARP_ORDINARY_JOB2_ACCELERATION_THIRD_CLEAR_PASS natural-lv2=1 actual-clear9501=1 natural-lv5=1 actual-clear9507=1 natural-lv10=1 entry9502=1 rooms=7 enemies=30 fixed-exp=465640 level=17 one-settlement=1 fresh-retained=1 no-level-reward-claim=true no-card-or-other-reward=true");return;
    }
    File.WriteAllBytes(output,JsonSerializer.SerializeToUtf8Bytes(new{SourceCommit=Next3150Pin,RustCommit=Required("RUST_COMMIT"),Job=2,Grow=1,Level=10,ActualTutorial=true,ActualRosterDesignation=true,ActualConfirmation=true,ActualClear9501=true,ActualEntry9507=true,ActualFourRoomClear=true,ActualNextEnemyCount=17,NextAwardExp=49100,OneNextSettlement=true,FreshRetained=true,NoLevelRewardClaim=true,NoCardOrOtherReward=true,NoAttachmentClaim=true}));
    Console.WriteLine("CSHARP_ORDINARY_JOB2_ACCELERATION_NEXT_CLEAR_PASS natural-lv2=1 actual-clear9501=1 natural-lv5=1 entry9507=1 rooms=4 enemies=17 fixed-exp=49100 level=10 one-settlement=1 fresh-retained=1 no-level-reward-claim=true no-card-or-other-reward=true");return;
}
                    if(accelerationClear){File.WriteAllBytes(output,JsonSerializer.SerializeToUtf8Bytes(new{SourceCommit=Next3150Pin,RustCommit=Required("RUST_COMMIT"),Job=2,Grow=1,Level=5,ActualTutorial=true,ActualRosterDesignation=true,ActualConfirmation=true,ActualEntry9501=true,FirstLoad=true,ActualThreeRoomClear=true,ActualEnemyCount=11,AwardExp=5260,OneSettlement=true,FreshRetained=true,NoCardOrOtherReward=true,NoAttachmentClaim=true}));Console.WriteLine("CSHARP_ORDINARY_JOB2_ACCELERATION_CLEAR_PASS natural-lv2=1 actual-confirm=1 entry9501=1 rooms=3 enemies=11 fixed-exp=5260 level=5 one-settlement=1 fresh-retained=1 no-card-or-other-reward=true");return;}
                    File.WriteAllBytes(output,JsonSerializer.SerializeToUtf8Bytes(new{SourceCommit=Next3150Pin,RustCommit=Required("RUST_COMMIT"),Job=2,Grow=1,Level=2,ActualTutorial=true,ActualRosterDesignation=true,ActualConfirmation=true,ActualEntry9501=true,FirstLoad=true,Retreat=true,FreshRetained=true,NoSettlement=true,NoAttachmentClaim=true}));
                    Console.WriteLine("CSHARP_ORDINARY_JOB2_ACCELERATION_ENTRY_PASS natural-lv2=1 actual-confirm=1 entry9501=1 fatigue153=1 load=1 retreat=1 fresh-retained=1 no-settlement=true no-reward=true");return;
                }
                Need(Day()==accDay&&Environment.TickCount64-accMono<180000&&Role(confirmedPhysical)!.Level==2&&CharStore.GetAcceptedQuests(Role(confirmedPhysical)!).Count==0&&CharStore.GetCompletedQuests(Role(confirmedPhysical)!).Count==0);
                File.WriteAllBytes(output,JsonSerializer.SerializeToUtf8Bytes(new{SourceCommit=Next3150Pin,RustCommit=Required("RUST_COMMIT"),Job=2,Grow=1,Level=2,ActualTutorial=true,ActualRosterDesignation=true,ActualConfirmation=true,FreshRetained=true,NoDungeonEntry=true,NoAttachmentClaim=true}));
                Console.WriteLine("CSHARP_ORDINARY_JOB2_ACCELERATION_CONFIRM_PASS tutorial=1 level=2 designation=1 actual-confirm=1 fresh-retained=1 no-acceleration-entry=true no-attachment-claim=true");return;
            }
            // Aggregate only; do not export raw account/role/sampled state.
            File.WriteAllBytes(output,JsonSerializer.SerializeToUtf8Bytes(new{SourceCommit=Next3150Pin,RustCommit=Required("RUST_COMMIT"),Job=2,Grow=1,Rooms=4,Kills=kills,ClearNotices=notices,TerminalExp=terminalExp,Level=actual.Level,FinalExperience=expected,NormalReturn=true,Complete=true}));
            Console.WriteLine("CSHARP_ORDINARY_JOB2_NATURAL_TUTORIAL_PASS actual_rooms=4 actual_kills=7 level=2 normal_return=1 no_later_story=true");
            return;
        }
        Need(kills==16&&notices==1&&completed.Level==2&&CharStore.IsTutorialFinished(completed)&&CharStore.GetExp(completed)==1248);
        Need(tutorialWear.Count==17&&tutorialWearEligible==6);
        var settle=await Step("tutorial-finish",46,new byte[16]);
        Need(!Has(settle,34)&&!Has(settle,35)&&!Reply(settle,46)&&CharStore.GetExp(Role(Capture())!)==1248);
        var catchup=await Step("tutorial-level-confirm",475,[]);
        Need(Reply(catchup,475)&&CharStore.GetExp(Role(Capture())!)==1248);
        var exit=await Step("tutorial-return",42,[]);
        var town=Current(Capture())!;
        Need(Reply(exit,42)&&town.Phase=="Town"&&town.Town==38&&town.Area==0&&!town.InLoginRoom&&CharStore.GetFatigue(Role(Capture())!)==156);
        var restart=await Step("tutorial-restart-reject",120,[]);
        Need(!Reply(restart,16)&&Current(Capture())?.Phase=="Town"&&CharStore.GetExp(Role(Capture())!)==1248);
        Need(CharStore.GetAcceptedQuests(Role(Capture())!).Count==0&&CharStore.GetCompletedQuests(Role(Capture())!).Count==0);
        const uint quest=3145, next=4873, storyDungeon=3;
        Need(QuestCatalog.CharacterEligible(Role(Capture())!,quest)&&QuestCatalog.RequirementsMet(Role(Capture())!,quest));
        byte[] Quest(ushort op,uint id){
            byte[] body=new byte[op==31?4:6];body[0]=(byte)op;BitConverter.GetBytes((ushort)id).CopyTo(body,2);return body;
        }
        Need(Reply(await Step("early-next-reject",31,Quest(31,next),true),31,false));
        Need(Reply(await Step("accept-current-story",31,Quest(31,quest)),31));
        var accepted=Role(Capture())!;
        Need(CharStore.GetAcceptedQuests(accepted).SequenceEqual(new[]{quest})&&!CharStore.GetCompletedQuests(accepted).Contains(quest));
        Need(Reply(await Step("repeat-accept",31,Quest(31,quest),true),31));
        Need(Reply(await Step("early-handover-reject",34,Quest(34,quest),true),34,false));
        byte[] Area(byte area){
            var body=new byte[10];BitConverter.GetBytes(38u).CopyTo(body,0);body[4]=area;
            BitConverter.GetBytes((ushort)1677).CopyTo(body,5);BitConverter.GetBytes((ushort)222).CopyTo(body,7);body[9]=5;return body;
        }
        var wrong=await Step("wrong-gate-position",36,Area(0));Need(Has(wrong,23));
        byte[] OrdinaryRoomMove(int x,int y){
            byte[] move=new byte[64];move[0]=checked((byte)x);move[1]=checked((byte)y);return move;
        }
        byte[] selection=new byte[25];BitConverter.GetBytes(storyDungeon).CopyTo(selection,0);
        Need(Reply(await Step("wrong-gate-reject",16,selection,true),16,false));
        Need(Has(await Step("original-gate",36,Area(2)),23));
        var selector=await Step("original-selector",15,[]);Need(Reply(selector,15)&&Has(selector,27));
        int priorFatigue=CharStore.GetFatigue(Role(Capture())!);
        var entered=await Step("actual-story-entry",16,selection);
        var current=Current(Capture())!;var story=SirocoQuestChain.ForQuest(quest)!;
        Need(Reply(entered,16)&&Has(entered,29)&&current.Phase=="DungeonSelect"&&current.DungeonId==storyDungeon&&
            current.MapId==story.First&&current.ActiveDungeonRoute?.Quest==quest&&CharStore.GetFatigue(Role(Capture())!)==priorFatigue-1);
        if(storyOnly){
            var preconditionFinal=storyCompare?Progress(Capture()):null;
            // Continue from the real natural entry. The source owns the
            // route, enemy placements, random wear/loot and card draw.
            // No persistent row, runtime field or clock is assigned here.
            phase="story-catalog";
            var normalRooms=story.Rooms.ToArray();
            Need(cases.Count==46&&normalRooms.Length==6&&current.ActiveDungeonRoute?.Quest==quest);
            var currentEntry=current.DungeonEnteredAt;
            Need(currentEntry!=default);
            int storyKills=0,storyClears=0,storyReady=0,dropCount=0,wearCount=0;
            int paidFatigue=CharStore.GetFatigue(Role(Capture())!);
            string Assets(CharRow row)=>JsonSerializer.Serialize(CharStore.GetInventory(row)
                .GroupBy(x=>x.ItemId).OrderBy(g=>g.Key).Select(g=>new{Item=g.Key,Count=g.Sum(x=>(long)x.Count)}));
            int NaturalWear(CharRow before,CharRow after,bool first){
                var worn=CharStore.GetEquipment(before).OrderBy(e=>e.EquipSlot).ToArray();
                Need(worn.Select(e=>(e.EquipSlot,e.ItemId)).SequenceEqual(
                    CharStore.GetEquipment(after).OrderBy(e=>e.EquipSlot).Select(e=>(e.EquipSlot,e.ItemId))));
                var old=CharStore.GetDurability(before);var now=CharStore.GetDurability(after);
                var allowed=new HashSet<int>();
                int changed=0,armorChanges=0;
                foreach(var item in worn){
                    if(item.ItemId is 0 or >int.MaxValue)continue;
                    int part=item.EquipSlot,max=RepairCatalog.MaxDurability((int)item.ItemId),key=65536+part;
                    if(max<=0)continue;
                    int previous=old.TryGetValue(key,out int a)?Math.Min(max,a):max;
                    int updated=now.TryGetValue(key,out int b)?Math.Min(max,b):max;
                    bool eligible=part==11||part==CharStore.OffHandSlot||part is >=12 and <=16;
                    Need(previous-updated is 0 or 1);
                    if(previous!=updated){
                        Need(first&&eligible&&previous>0);allowed.Add(key);changed++;
                        if(part is >=12 and <=16)armorChanges++;
                    }
                }
                Need(armorChanges<=1&&old.Keys.Concat(now.Keys).Distinct().All(k=>allowed.Contains(k)||
                    (old.TryGetValue(k,out int a)==now.TryGetValue(k,out int b)&&a==b)));
                return changed;
            }
            bool Ready(CharRow row)=>CharStore.GetAcceptedQuests(row).SequenceEqual(new[]{quest})&&
                !CharStore.GetCompletedQuests(row).Contains(quest)&&CharStore.WisdomReady(row,quest)&&
                CharStore.QuestRemaining(row,quest)==0;
            for(int index=0;index<normalRooms.Length;index++){
                var room=normalRooms[index];
                phase="story-arrival-"+index;
                Need(current.MapId==room.Id&&current.Phase=="DungeonSelect"&&current.DungeonEnteredAt==currentEntry);
                var loaded=await Step("story-load-"+index,37,[]);
                Need(Reply(loaded,37)&&Has(loaded,30)&&current.Phase=="Dungeon"&&!current.SettlementStarted);
                var enemies=Packets.BaseRoomMonsters(room.Id)
                    .Where(a=>a.Item5!=1&&!Packets.IsExtendedFriend(room.Id,a.Item1)).ToArray();
                Need(enemies.Length>0&&enemies.Length==Packets.RoomMonsterCount(room.Id));
                for(int n=0;n<enemies.Length;n++){
                    var actor=enemies[n];
                    bool last=index==normalRooms.Length-1&&n==enemies.Length-1;
                    phase="story-current-"+storyKills;
                    Need(current.MapId==room.Id&&current.Phase=="Dungeon"&&current.ActiveDungeonRoute?.Quest==quest&&
                        current.DungeonEnteredAt==currentEntry&&current.KilledByMap.GetValueOrDefault(room.Id)?.Contains(actor.Item1)!=true);
                    var before=Role(Capture())!;
                    var priorDrops=current.GroundDrops.ToDictionary(p=>p.Key,p=>p.Value);
                    uint exp=checked(Packets.MonsterKillExp(actor.Item3,before.Level,1.0,current.DungeonDifficulty)*2);
                    byte[] death=new byte[38];BitConverter.GetBytes((uint)actor.Item1).CopyTo(death,0);
                    var frames=await Step("story-fight-"+storyKills,39,death);
                    storyKills++;
                    var after=Role(Capture())!;
                    wearCount+=NaturalWear(before,after,n==0);
                    var spawned=current.GroundDrops.Where(p=>!priorDrops.ContainsKey(p.Key)).ToArray();
                    dropCount+=spawned.Length;
                    Need(priorDrops.All(p=>current.GroundDrops.TryGetValue(p.Key,out var retained)&&retained==p.Value)&&
                        spawned.All(p=>p.Value.Count>0&&p.Value.Item>=0&&p.Value.Map==room.Id));
                    Need(Has(frames,38)&&Has(frames,37)&&current.KilledByMap.GetValueOrDefault(room.Id)?.Contains(actor.Item1)==true&&
                        CharStore.GetExp(after)==CharStore.GetExp(before)+exp&&CharStore.GetFatigue(after)==paidFatigue&&
                        CharStore.GetGold(after)==CharStore.GetGold(before)&&CharStore.GetCera(after)==CharStore.GetCera(before)&&Assets(after)==Assets(before));
                    int clearAt=Array.FindIndex(frames,f=>f[0]==0&&Opcode(f)==31);
                    int readyAt=Array.FindIndex(frames,f=>f[0]==0&&Opcode(f)==561);
                    storyClears+=frames.Count(f=>f[0]==0&&Opcode(f)==31);
                    if(last){
                        Need(Ready(after)&&readyAt>=0&&clearAt>readyAt&&current.SettlementStarted&&!current.SettlementPublished);
                        storyReady++;
                    }else Need(clearAt<0&&!CharStore.WisdomReady(after,quest));
                    if(storyKills==1||last){
                        var dropSnapshot=current.GroundDrops.ToDictionary(p=>p.Key,p=>p.Value);
                        var replay=await Step("story-repeat-"+storyKills,39,death,true);
                        Need(!Has(replay,31)&&current.Kills==storyKills&&
                            current.GroundDrops.Count==dropSnapshot.Count&&dropSnapshot.All(p=>current.GroundDrops.TryGetValue(p.Key,out var retained)&&retained==p.Value));
                    }
                }
                if(index+1<normalRooms.Length){
                    var target=normalRooms[index+1];
                    byte[] move=OrdinaryRoomMove(target.X,target.Y);
                    var moved=await Step("story-next-"+index,45,move);
                    Need(Reply(moved,45)&&Has(moved,29)&&current.MapId==target.Id&&current.Phase=="DungeonSelect"&&
                        CharStore.GetFatigue(Role(Capture())!)==paidFatigue);
                }
            }
            phase="story-actual-clear";
            var cleared=Role(Capture())!;
            Need(storyKills==28&&storyClears==1&&storyReady==1&&current.Kills==storyKills&&
                current.SettlementStarted&&!current.SettlementPublished&&Ready(cleared));
            // Normal C4 loads the source launcher defaults. Verify the
            // actual naturally selected role has only the legacy reward grade,
            // with no active timed/service/consumable bonus, then apply the
            // exact original ClearExperience same-base integer premium term.
            phase="story-clear-bonus-context";
            Need(current.Perks==SoloPerks.Legacy&&current.ElfRing==null&&
                current.AssaultPotionClears==0&&current.JoannPotion==0&&current.JoannPotionClears==0&&
                !SummerFruit.HasClearElixir(cleared,DateTimeOffset.UtcNow)&&!StoryEntry.NoCombatExp(storyDungeon)&&cleared.Level<100);
            uint basis=checked(Packets.ClearExpFor(storyDungeon,1.0,current.DungeonDifficulty)*3u);
            uint clearExp=AdventureRules.ClearReward(basis,current.Adventure.Level);
            int premiumRate=(current.Perks.HasRewardGrade?20:0)+(current.Perks.BlackDiamond?5:0);
            if(clearExp>0&&premiumRate!=0)
                clearExp=(uint)Math.Min(uint.MaxValue,(ulong)clearExp*(uint)(100+premiumRate)/100);
            var settlement=await Step("story-settlement",46,new byte[16]);
            phase="story-settlement-role";
            var settled=Role(Capture())!;
            phase="story-settlement-state";
            var settledState=JsonNode.Parse(settled.StateJson)!.AsObject();
            string cardKey=$"card:{currentEntry.UtcTicks}";
            phase="story-settlement-pending";
            var pendingCards=settledState[CharStore.StoryCards]!.AsObject();
            phase="story-settlement-card-key";
            var card=pendingCards[cardKey]!.AsObject();
            phase="story-settlement-card-read";
            uint cardItem=card["item"]!.GetValue<uint>();int cardGold=card["gold"]!.GetValue<int>();
            phase="story-settlement-signals";
            Need(current.SettlementPublished&&Has(settlement,34)&&Has(settlement,35)&&!Reply(settlement,46));
            phase="story-settlement-ready";
            Need(Ready(settled));
            phase="story-settlement-exp";
            Need(CharStore.GetExp(settled)==CharStore.GetExp(cleared)+clearExp);
            phase="story-settlement-fatigue";
            Need(CharStore.GetFatigue(settled)==paidFatigue);
            phase="story-settlement-assets";
            Need(CharStore.GetGold(settled)==CharStore.GetGold(cleared)&&CharStore.GetCera(settled)==CharStore.GetCera(cleared)&&Assets(settled)==Assets(cleared));
            phase="story-settlement-receipt";
            Need(settledState["story_clear_entry"]!.GetValue<long>()==currentEntry.UtcTicks&&pendingCards.Count==1);
            phase="story-settlement-card-rule";
            Need(DungeonRewards.OrdinaryCardItem(cardItem)&&cardGold is >=170 and <=23000);
            var repeatSettlement=await Step("story-repeat-settlement",46,new byte[16],true);
            Need(!Has(repeatSettlement,34)&&!Has(repeatSettlement,35));
            var returned=await Step("story-return",42,[]);
            var returnedRow=Role(Capture())!;
            var returnedState=JsonNode.Parse(returnedRow.StateJson)!.AsObject();
            var home=Current(Capture())!;
            long Held(CharRow row,uint item)=>CharStore.GetInventory(row).Where(x=>x.ItemId==item).Sum(x=>(long)x.Count);
            string OtherAssets(CharRow row)=>JsonSerializer.Serialize(CharStore.GetInventory(row).Where(x=>x.ItemId!=cardItem)
                .GroupBy(x=>x.ItemId).OrderBy(g=>g.Key).Select(g=>new{Item=g.Key,Count=g.Sum(x=>(long)x.Count)}));
            Need(Reply(returned,42)&&home.Phase=="Town"&&home.Town==38&&home.Area==2&&Ready(returnedRow)&&
                CharStore.GetExp(returnedRow)==CharStore.GetExp(settled)&&CharStore.GetFatigue(returnedRow)==paidFatigue&&
                CharStore.GetCera(returnedRow)==CharStore.GetCera(settled)&&CharStore.GetGold(returnedRow)==CharStore.GetGold(settled)+cardGold&&
                Held(returnedRow,cardItem)==Held(settled,cardItem)+1&&OtherAssets(returnedRow)==OtherAssets(settled)&&
                returnedState[CharStore.StoryCards]?[cardKey]==null&&returnedState["dungeon_reward_receipts"]?[cardKey]!=null);
            // Optional observation at the already verified C42 boundary. No
            // new command, raw response, role identifier or position is emitted.
            var storyReturnObservation=storyReturnObserve?new {
                SameLiveSession=ReferenceEquals(home,current),
                CurrentSelected=home.Selected?.Id==returnedRow.Id&&home.Account==account,
                Town=home.Phase=="Town"&&home.Town==38&&home.Area==2,
                Terminal=home.DungeonId==storyDungeon&&home.MapId==normalRooms[^1].Id,
                Tutorial=TutorialCatalog.IsTutorial(home.DungeonId),
                Forest=home.ForestRun!=null,
                Growth=home.GrowthRun!=null,
                Acceleration=home.AccelerationRun!=null,
                Special=home.SpecialRunKind!=0,
                ActiveRoute=home.ActiveDungeonRoute==null?"none":home.ActiveDungeonRoute.Quest==quest?"ordinary3145":"other",
                Chain=home.SirocoChainQuest==0?"none":home.SirocoChainQuest==quest?"ordinary3145":"other",
                PendingWalk=home.PendingStoryWalk!=null,
                PendingObject=home.PendingStoryObject!=null,
                SameEntry=home.DungeonEnteredAt==currentEntry,
                CurrentCardConsumed=returnedState["dungeon_reward_receipts"]?[cardKey] is JsonValue v&&v.TryGetValue<bool>(out bool used)&&used,
                CurrentCardPending=returnedState[CharStore.StoryCards]?[cardKey]!=null
            }:null;
            var storyReturnLocation=storyCompare?new{Role=returnedRow.Id,home.Town,home.Area,home.X,home.Y,home.Dir}:null;
            Need((await Step("story-reselect-list",7,[])).Any(f=>f[0]==1&&Opcode(f)==7)&&Current(Capture())==null);
            Need(Reply(await Step("story-reselect-role",4,[0,0]),4));
            var selected=Role(Capture())!;
            Need(Current(Capture())?.Selected?.Id==returnedRow.Id&&Ready(selected)&&
                CharStore.GetExp(selected)==CharStore.GetExp(returnedRow)&&CharStore.GetFatigue(selected)==paidFatigue&&
                CharStore.GetGold(selected)==CharStore.GetGold(returnedRow)&&CharStore.GetCera(selected)==CharStore.GetCera(returnedRow)&&Assets(selected)==Assets(returnedRow)&&
                JsonNode.Parse(selected.StateJson)?["dungeon_reward_receipts"]?[cardKey]!=null);
            if(storyHandIn){
                int handInStart=cases.Count;
                var handIn=await Natural3145HandIn.ContinueAsync(
                    store,game,Capture,Role,Current,Step,Quest,Area,label=>phase=label,handInOnly:privateQuestIsolation);
                if(privateQuestIsolation){
                    Need(handIn.HandIn==1&&handIn.DuplicateHandIn==1&&handIn.Reselect==1&&handIn.NextAccepted==0);
                    var roleA=Role(Capture())??throw new InvalidDataException();
                    var secondName=Encoding.GetEncoding(54936).GetBytes("自然支线九");
                    Need(secondName.Length==name.Length);
                    var secondCreate=(byte[])create.Clone();
                    secondName.CopyTo(secondCreate,5);
                    var result=await PrivateQuestIsolation.ObserveAsync(store,game,account,roleA,
                        Capture,online,client,secondCreate,label=>phase=label);
                    phase="private-quest-isolation-summary";
                    if(privateQuestCompare){
                        Need(handInStart==92&&cases.Count==96&&storyReadiness.Count==46&&handInFacts.Count==4);
                        // Existing private same-run natural-prefix evidence only.
                        // No new dual-role records, requests, or account data is exported.
                        File.WriteAllBytes(output,JsonSerializer.SerializeToUtf8Bytes(new{
                            SourceCommit=Pin,RustCommit=Required("RUST_COMMIT"),InitialAccounts=initial.Accounts.Length,
                            InitialCharacters=initial.Characters.Length,Cases=cases.Take(46),Final=preconditionFinal,TutorialWear=tutorialWear,
                            StoryCases=cases.Skip(46).Take(handInStart-46),StoryReadiness=storyReadiness,StoryReturnLocation=storyReturnLocation,
                            Rooms=normalRooms.Length,Kills=storyKills,Clear=storyClears,Ready=storyReady,Settled=1,Card=1,Reselect=1,
                            ClearExperience=clearExp,NaturalDropsObserved=dropCount,NaturalWearChanges=wearCount,WearLimits=CharStore.GetEquipment(selected)
                                .Where(e=>e.ItemId is >0 and <=int.MaxValue)
                                .Select(e=>new{Part=e.EquipSlot,Item=e.ItemId,Max=RepairCatalog.MaxDurability((int)e.ItemId)}),
                            HandIn=handIn,HandInCaseCount=4,HandInCases=cases.Skip(handInStart),HandInFacts=handInFacts,
                            ArchivePreserved=true,PrivateIsolation=result
                        }));
                    }else File.WriteAllBytes(output,JsonSerializer.SerializeToUtf8Bytes(result));
                    Console.WriteLine("CSHARP_PRIVATE_QUEST_ISOLATION_PASS roles=2 natural-handin=1 switches=4 private-history=true sync-no-write=true next-accepted=0");
                    return;
                }
                phase="handin-private-summary";
                Need(cases.Count-handInStart==14&&handIn.NextReadyOnly&&handIn.NextReselect==1);
                if(nextEntrySource){
                    int meetingStart=cases.Count;
                    var meeting=await Natural4873HandIn.ContinueAsync(
                        store,game,Capture,Role,Current,Step,Quest,label=>phase=label);
                    Need(cases.Count-meetingStart==4&&meeting.NextAvailable&&meeting.Reselect==1);
                    int sceneStart=cases.Count;
                    var scene=await Natural3146SceneEntry.ContinueAsync(
                        store,game,Capture,Role,Current,Step,Quest,Area,selection,
                        OrdinaryRoomMove,label=>phase=label);
                    phase="next-scene-private-summary";
                    Need(cases.Count-sceneStart==6&&scene.Accepted==1&&scene.Entered==1&&scene.Loaded==1&&scene.FirstStepPending&&scene.ParentPending&&scene.DoorRejected==1);
                    if(tobyCompare){
                        Need(handInStart==92&&meetingStart==106&&sceneStart==110&&
                            storyReadiness.Count==46&&handInFacts.Count==14&&nextEntryFacts.Count==10);
                        int tobyStart=cases.Count;
                        byte[][]? firstMapFrames=null;
                        async Task<byte[][]> TobyStep(string label,ushort op,byte[] body,bool zero){
                            var frames=await Step(label,op,body,zero);
                            if(tobyMapCompare&&label=="toby-next-door")firstMapFrames=frames;
                            return frames;
                        }
                        var toby=await NaturalTobyAfterPending.ContinueAsync(
                            game,Capture,Role,Current,TobyStep,OrdinaryRoomMove,label=>phase=label);
                        Need(cases.Count-tobyStart==4&&toby.ObjectStep==1&&toby.Duplicate==1&&
                            toby.NextDoor==1&&toby.NextLoaded==1&&toby.SameOwner&&toby.QuestOnly&&
                            toby.NoParentComplete&&toby.SourceSemanticAction);
                        if(tobyMapCompare){
                            int mapStart=cases.Count;
                            var mapStep=await Natural3146MapStep.ContinueAsync(
                                game,Capture,Role,Current,Step,OrdinaryRoomMove,NaturalWear,Assets,
                                firstMapFrames??throw new InvalidOperationException(),label=>phase=label);
                            Need(cases.Count-mapStart==44&&mapStep.Rooms==5&&mapStep.Enemies==34&&mapStep.MapStep==1&&
                                mapStep.Clear==1&&mapStep.Duplicate==2&&mapStep.NoParentComplete&&mapStep.NoSettlementPublish);
                            if(tobyParentCompare){
                                int parentStart=cases.Count;
                                var parent=await Natural3146ParentHandIn.ContinueAsync(
                                    store,game,Capture,Role,Current,Step,Quest,label=>phase=label);
                                Need(parent.Settled==1&&parent.CardReturned==1&&parent.ParentHandIn==1&&parent.NoNextEntry);
                                if(!parent.ReachedNextLevel){
                                    Need(cases.Count-parentStart==5&&parent.NextAccepted==0&&parent.Reselect==0&&parent.DuplicatesZero==2);
                                    File.WriteAllBytes(output,JsonSerializer.SerializeToUtf8Bytes(new{SourceCommit=Next3150Pin,Parent=parent}));
                                    Console.WriteLine(natural3147First?"CSHARP_NATURAL_3147_FIRST_OBSERVED reason=parent-threshold no_entry=true":"CSHARP_NATURAL_3146_PARENT_OBSERVED settled=1 card=1 handin=1 reached-next=0 no_next_entry=true");
                                    return;
                                }
                                Need(cases.Count-parentStart==9&&parent.NextAccepted==1&&parent.Reselect==1&&parent.DuplicatesZero==3);
                                if(natural3147First){
                                    int first3147Start=cases.Count;
                                    var first3147=await Natural3147FirstVisit.ContinueAsync(
                                        game,Capture,Role,Current,Step,Area,label=>phase=label);
                                    if(!first3147.Qualified){
                                        Need(cases.Count==first3147Start&&first3147.Entered==0&&first3147.Loaded==0);
                                        File.WriteAllBytes(output,JsonSerializer.SerializeToUtf8Bytes(new{SourceCommit=Next3150Pin,First3147=first3147}));
                                        Console.WriteLine("CSHARP_NATURAL_3147_FIRST_OBSERVED reason=ordinary-prereq no_entry=true");
                                        return;
                                    }
                                    Need(cases.Count-first3147Start==3+first3147.GateMove&&first3147.Selector==1&&first3147.Entered==1&&first3147.Loaded==1&&first3147.NoCombat&&first3147.NoSettlement&&first3147.FatigueAfter==first3147.FatigueBefore-1);
                                File.WriteAllBytes(output,JsonSerializer.SerializeToUtf8Bytes(new{
                                    SourceCommit=Next3150Pin,RustCommit=Required("RUST_COMMIT"),InitialAccounts=initial.Accounts.Length,
                                    InitialCharacters=initial.Characters.Length,Cases=cases.Take(46),Final=preconditionFinal,TutorialWear=tutorialWear,
                                    StoryCases=cases.Skip(46).Take(handInStart-46),StoryReadiness=storyReadiness,StoryReturnLocation=storyReturnLocation,
                                    Rooms=normalRooms.Length,Kills=storyKills,Clear=storyClears,Ready=storyReady,Settled=1,Card=1,Reselect=1,
                                    ClearExperience=clearExp,NaturalDropsObserved=dropCount,NaturalWearChanges=wearCount,WearLimits=CharStore.GetEquipment(selected)
                                        .Where(e=>e.ItemId is >0 and <=int.MaxValue)
                                        .Select(e=>new{Part=e.EquipSlot,Item=e.ItemId,Max=RepairCatalog.MaxDurability((int)e.ItemId)}),
                                    HandIn=handIn,HandInCaseCount=14,HandInCases=cases.Skip(handInStart).Take(14),HandInFacts=handInFacts,
                                    MeetingHandIn=meeting,MeetingCaseCount=4,SceneEntry=scene,SceneCaseCount=6,
                                    NextEntryCases=cases.Skip(meetingStart).Take(10),NextEntryFacts=nextEntryFacts,ArchivePreserved=true,
                                    Toby=toby,TobyCases=cases.Skip(tobyStart).Take(4),MapStep=mapStep,MapStepCases=cases.Skip(mapStart).Take(44),
                                    Parent=parent,ParentCases=cases.Skip(parentStart).Take(9),First3147=first3147,First3147Cases=cases.Skip(first3147Start)
                                }));
                                    Console.WriteLine("CSHARP_NATURAL_3147_FIRST_PASS genuine_parent=1 ordinary_entry=1 first_load=1 fatigue_paid=1 no_combat=true no_settlement=true");
                                    return;
                                }
                                File.WriteAllBytes(output,JsonSerializer.SerializeToUtf8Bytes(new{
                                    SourceCommit=Next3150Pin,RustCommit=Required("RUST_COMMIT"),InitialAccounts=initial.Accounts.Length,
                                    InitialCharacters=initial.Characters.Length,Cases=cases.Take(46),Final=preconditionFinal,TutorialWear=tutorialWear,
                                    StoryCases=cases.Skip(46).Take(handInStart-46),StoryReadiness=storyReadiness,StoryReturnLocation=storyReturnLocation,
                                    Rooms=normalRooms.Length,Kills=storyKills,Clear=storyClears,Ready=storyReady,Settled=1,Card=1,Reselect=1,
                                    ClearExperience=clearExp,NaturalDropsObserved=dropCount,NaturalWearChanges=wearCount,WearLimits=CharStore.GetEquipment(selected)
                                        .Where(e=>e.ItemId is >0 and <=int.MaxValue)
                                        .Select(e=>new{Part=e.EquipSlot,Item=e.ItemId,Max=RepairCatalog.MaxDurability((int)e.ItemId)}),
                                    HandIn=handIn,HandInCaseCount=14,HandInCases=cases.Skip(handInStart).Take(14),HandInFacts=handInFacts,
                                    MeetingHandIn=meeting,MeetingCaseCount=4,SceneEntry=scene,SceneCaseCount=6,
                                    NextEntryCases=cases.Skip(meetingStart).Take(10),NextEntryFacts=nextEntryFacts,ArchivePreserved=true,
                                    Toby=toby,TobyCases=cases.Skip(tobyStart).Take(4),MapStep=mapStep,MapStepCases=cases.Skip(mapStart).Take(44),
                                    Parent=parent,ParentCases=cases.Skip(parentStart)
                                }));
                                Console.WriteLine("CSHARP_NATURAL_3146_PARENT_PASS settled=1 card=1 handin=1 duplicates_zero=3 reselect=1 next_accepted=1 no_next_entry=true");
                                return;
                            }
                            File.WriteAllBytes(output,JsonSerializer.SerializeToUtf8Bytes(new{
                                SourceCommit=Next3150Pin,RustCommit=Required("RUST_COMMIT"),InitialAccounts=initial.Accounts.Length,
                                InitialCharacters=initial.Characters.Length,Cases=cases.Take(46),Final=preconditionFinal,TutorialWear=tutorialWear,
                                StoryCases=cases.Skip(46).Take(handInStart-46),StoryReadiness=storyReadiness,StoryReturnLocation=storyReturnLocation,
                                Rooms=normalRooms.Length,Kills=storyKills,Clear=storyClears,Ready=storyReady,Settled=1,Card=1,Reselect=1,
                                ClearExperience=clearExp,NaturalDropsObserved=dropCount,NaturalWearChanges=wearCount,WearLimits=CharStore.GetEquipment(selected)
                                    .Where(e=>e.ItemId is >0 and <=int.MaxValue)
                                    .Select(e=>new{Part=e.EquipSlot,Item=e.ItemId,Max=RepairCatalog.MaxDurability((int)e.ItemId)}),
                                HandIn=handIn,HandInCaseCount=14,HandInCases=cases.Skip(handInStart).Take(14),HandInFacts=handInFacts,
                                MeetingHandIn=meeting,MeetingCaseCount=4,SceneEntry=scene,SceneCaseCount=6,
                                NextEntryCases=cases.Skip(meetingStart).Take(10),NextEntryFacts=nextEntryFacts,ArchivePreserved=true,
                                Toby=toby,TobyCases=cases.Skip(tobyStart).Take(4),MapStep=mapStep,MapStepCases=cases.Skip(mapStart)
                            }));
                            Console.WriteLine("CSHARP_NATURAL_3146_MAP_STEP_PASS rooms=5 enemies=34 map_step=1 clear=1 duplicates_zero=2 no_parent_complete=true no_settlement_publish=true");
                            return;
                        }
                        File.WriteAllBytes(output,JsonSerializer.SerializeToUtf8Bytes(new{
                            SourceCommit=Next3150Pin,RustCommit=Required("RUST_COMMIT"),InitialAccounts=initial.Accounts.Length,
                            InitialCharacters=initial.Characters.Length,Cases=cases.Take(46),Final=preconditionFinal,TutorialWear=tutorialWear,
                            StoryCases=cases.Skip(46).Take(handInStart-46),StoryReadiness=storyReadiness,StoryReturnLocation=storyReturnLocation,
                            Rooms=normalRooms.Length,Kills=storyKills,Clear=storyClears,Ready=storyReady,Settled=1,Card=1,Reselect=1,
                            ClearExperience=clearExp,NaturalDropsObserved=dropCount,NaturalWearChanges=wearCount,WearLimits=CharStore.GetEquipment(selected)
                                .Where(e=>e.ItemId is >0 and <=int.MaxValue)
                                .Select(e=>new{Part=e.EquipSlot,Item=e.ItemId,Max=RepairCatalog.MaxDurability((int)e.ItemId)}),
                            HandIn=handIn,HandInCaseCount=14,HandInCases=cases.Skip(handInStart).Take(14),HandInFacts=handInFacts,
                            MeetingHandIn=meeting,MeetingCaseCount=4,SceneEntry=scene,SceneCaseCount=6,
                            NextEntryCases=cases.Skip(meetingStart).Take(10),NextEntryFacts=nextEntryFacts,ArchivePreserved=true,
                            Toby=toby,TobyCases=cases.Skip(tobyStart)
                        }));
                        Console.WriteLine("CSHARP_NATURAL_TOBY_SOURCE_PASS actual_normal_visit=1 object_step=1 next_step=1 duplicate_zero=1 next_door=1 next_load=1 source_semantic_action=true no_parent_complete=true");
                        return;
                    }
                    if(nextEntryCompare){
                        Need(handInStart==92&&meetingStart==106&&sceneStart==110&&
                            storyReadiness.Count==46&&handInFacts.Count==14&&nextEntryFacts.Count==10);
                        // Preserve the original 106-step projection; append
                        // only actual same-run current-role continuation facts.
                        File.WriteAllBytes(output,JsonSerializer.SerializeToUtf8Bytes(new{
                            SourceCommit=Pin,RustCommit=Required("RUST_COMMIT"),InitialAccounts=initial.Accounts.Length,
                            InitialCharacters=initial.Characters.Length,Cases=cases.Take(46),Final=preconditionFinal,TutorialWear=tutorialWear,
                            StoryCases=cases.Skip(46).Take(handInStart-46),StoryReadiness=storyReadiness,StoryReturnLocation=storyReturnLocation,
                            Rooms=normalRooms.Length,Kills=storyKills,Clear=storyClears,Ready=storyReady,Settled=1,Card=1,Reselect=1,
                            ClearExperience=clearExp,NaturalDropsObserved=dropCount,NaturalWearChanges=wearCount,WearLimits=CharStore.GetEquipment(selected)
                                .Where(e=>e.ItemId is >0 and <=int.MaxValue)
                                .Select(e=>new{Part=e.EquipSlot,Item=e.ItemId,Max=RepairCatalog.MaxDurability((int)e.ItemId)}),
                            HandIn=handIn,HandInCaseCount=14,HandInCases=cases.Skip(handInStart).Take(14),HandInFacts=handInFacts,
                            MeetingHandIn=meeting,MeetingCaseCount=4,SceneEntry=scene,SceneCaseCount=6,
                            NextEntryCases=cases.Skip(meetingStart),NextEntryFacts=nextEntryFacts,ArchivePreserved=true
                        }));
                        Console.WriteLine("CSHARP_NATURAL_3145_HAND_IN_PASS cases=14 handin=1 duplicate=1 reselect=1 archive=1 next-accepted=1 next-ready=1 next-reselect=1 next-completed=0");
                    }else
                    // Source-only aggregate; no recorded body, receipt or
                    // physical record is exported for this deferred route.
                    File.WriteAllBytes(output,JsonSerializer.SerializeToUtf8Bytes(new{
                        SourceCommit=Pin,HandIn=handIn,HandInCaseCount=14,
                        MeetingHandIn=meeting,MeetingCaseCount=4,SceneEntry=scene,SceneCaseCount=6,
                        ArchivePreserved=true}));
                    Console.WriteLine("CSHARP_NATURAL_4873_HAND_IN_PASS cases=4 handin=1 duplicate=1 reselect=1 archive=1 next-available=1 next-accepted-at-reselect=0");
                    Console.WriteLine("CSHARP_NATURAL_3146_SCENE_ENTRY_PASS cases=6 accepted=1 entered=1 loaded=1 door-rejected=1 first-step-pending=1 parent-pending=1");
                    return;
                }
                if(storyHandInCompare){
                    Need(handInStart==92&&storyReadiness.Count==46&&handInFacts.Count==14);
                    // Same-run private evidence only, consumed by the exact
                    // isolated native fixture; never uploaded or printed.
                    File.WriteAllBytes(output,JsonSerializer.SerializeToUtf8Bytes(new{
                        SourceCommit=Pin,RustCommit=Required("RUST_COMMIT"),InitialAccounts=initial.Accounts.Length,
                        InitialCharacters=initial.Characters.Length,Cases=cases.Take(46),Final=preconditionFinal,TutorialWear=tutorialWear,
                        StoryCases=cases.Skip(46).Take(handInStart-46),StoryReadiness=storyReadiness,StoryReturnLocation=storyReturnLocation,
                        Rooms=normalRooms.Length,Kills=storyKills,Clear=storyClears,Ready=storyReady,Settled=1,Card=1,Reselect=1,
                        ClearExperience=clearExp,NaturalDropsObserved=dropCount,NaturalWearChanges=wearCount,WearLimits=CharStore.GetEquipment(selected)
                            .Where(e=>e.ItemId is >0 and <=int.MaxValue)
                            .Select(e=>new{Part=e.EquipSlot,Item=e.ItemId,Max=RepairCatalog.MaxDurability((int)e.ItemId)}),
                        HandIn=handIn,HandInCaseCount=cases.Count-handInStart,
                        HandInCases=cases.Skip(handInStart),HandInFacts=handInFacts,ArchivePreserved=true
                    }));
                }else
                // The original source-only operation still reports counts,
                // never request bodies or physical snapshots.
                File.WriteAllBytes(output,JsonSerializer.SerializeToUtf8Bytes(new{
                    SourceCommit=Pin,Rooms=normalRooms.Length,Kills=storyKills,Clear=storyClears,
                    Ready=storyReady,Settled=1,Card=1,StoryReselect=1,
                    HandIn=handIn,HandInCaseCount=cases.Count-handInStart,ArchivePreserved=true}));
                Console.WriteLine("CSHARP_NATURAL_3145_HAND_IN_PASS cases=14 handin=1 duplicate=1 reselect=1 archive=1 next-accepted=1 next-ready=1 next-reselect=1 next-completed=0");
                return;
            }
            phase="story-private-summary";
            if(storyReturnObserve){
                Need(storyReadiness.Count==cases.Count-46&&storyReturnObservation!=null);
                File.WriteAllBytes(output,JsonSerializer.SerializeToUtf8Bytes(new{
                    SourceCommit=Pin,RustCommit=Required("RUST_COMMIT"),Observation=storyReturnObservation,Complete=true}));
                Console.WriteLine("CSHARP_NATURAL_3145_RETURN_OBSERVATION_PASS read-only=true new-command=false");
            }else if(storyCompare){
                Need(storyReadiness.Count==cases.Count-46);
                File.WriteAllBytes(output,JsonSerializer.SerializeToUtf8Bytes(new{
                    SourceCommit=Pin,RustCommit=Required("RUST_COMMIT"),InitialAccounts=initial.Accounts.Length,
                    InitialCharacters=initial.Characters.Length,Cases=cases.Take(46),Final=preconditionFinal,TutorialWear=tutorialWear,
                    StoryCases=cases.Skip(46),StoryReadiness=storyReadiness,StoryReturnLocation=storyReturnLocation,Rooms=normalRooms.Length,
                    Kills=storyKills,Clear=storyClears,Ready=storyReady,Settled=1,Card=1,Reselect=1,
                    ClearExperience=clearExp,NaturalDropsObserved=dropCount,NaturalWearChanges=wearCount,WearLimits=CharStore.GetEquipment(selected)
                        .Where(e=>e.ItemId is >0 and <=int.MaxValue)
                        .Select(e=>new{Part=e.EquipSlot,Item=e.ItemId,Max=RepairCatalog.MaxDurability((int)e.ItemId)})}));
            }else File.WriteAllBytes(output,JsonSerializer.SerializeToUtf8Bytes(new{SourceCommit=Pin,
                Rooms=normalRooms.Length,Kills=storyKills,Clear=storyClears,Ready=storyReady,Settled=1,Card=1,Reselect=1,
                NaturalDropsObserved=dropCount,NaturalWearChanges=wearCount,ClearExperience=clearExp}));
            Console.WriteLine($"CSHARP_NATURAL_3145_STORY_PASS rooms=6 kills=28 clear=1 ready=1 settled=1 card=1 reselect=1 drops={dropCount} wear={wearCount}");
            return;
        }
        phase="private-evidence";
        Need(cases.Count==46);
        File.WriteAllBytes(output,JsonSerializer.SerializeToUtf8Bytes(new {SourceCommit=Pin,RustCommit=Required("RUST_COMMIT"),InitialAccounts=initial.Accounts.Length,InitialCharacters=initial.Characters.Length,Cases=cases,Final=Progress(Capture()),TutorialWear=tutorialWear}));
        Console.WriteLine("CSHARP_NATURAL_3145_PREFLIGHT_PASS cases=46 kills=16 level=2 story-entry=1");
    }finally{
        client.Dispose();auth.Stop();stop.Cancel();listener.Stop();await authLoop;await gameLoop;
    }
}
catch
{
    // Fixed phase labels only, never source data, login or exception contents.
    Console.WriteLine((natural3147First?"CSHARP_NATURAL_3147_FIRST_FAIL phase=":tobyParentCompare?"CSHARP_NATURAL_3146_PARENT_FAIL phase=":tobyMapCompare?"CSHARP_NATURAL_3146_MAP_STEP_FAIL phase=":tobyCompare?"CSHARP_NATURAL_TOBY_FAIL phase=":natural20Story3170?"CSHARP_ORDINARY_JOB2_NATURAL20_STORY3170_FAIL phase=":natural20Map10?"CSHARP_ORDINARY_JOB2_NATURAL20_MAP10_FAIL phase=":natural20Past?"CSHARP_ORDINARY_JOB2_NATURAL20_PAST_FAIL phase=":accelerationFourth?"CSHARP_ORDINARY_JOB2_ACCELERATION_FOURTH_CLEAR_FAIL phase=":accelerationThird?"CSHARP_ORDINARY_JOB2_ACCELERATION_THIRD_CLEAR_FAIL phase=":accelerationLevelReward?"CSHARP_A022_NATURAL_LEVEL10_REWARD_FAIL phase=":accelerationNext?"CSHARP_ORDINARY_JOB2_ACCELERATION_NEXT_CLEAR_FAIL phase=":accelerationClear?"CSHARP_ORDINARY_JOB2_ACCELERATION_CLEAR_FAIL phase=":accelerationEntry?"CSHARP_ORDINARY_JOB2_ACCELERATION_ENTRY_FAIL phase=":accelerationConfirm?"CSHARP_ORDINARY_JOB2_ACCELERATION_CONFIRM_FAIL phase=":journeyGold?"CSHARP_A008_NATURAL_JOURNEY_GOLD_FAIL phase=":ordinaryTutorial?"CSHARP_ORDINARY_JOB2_NATURAL_TUTORIAL_FAIL phase=":privateQuestIsolation?"CSHARP_PRIVATE_QUEST_ISOLATION_FAIL phase=":controlled3147?"CSHARP_CONTROLLED_3147_FAIL phase=":controlled3148?"CSHARP_CONTROLLED_3148_FAIL phase=":controlled3150ReadyRecovery?"CSHARP_CONTROLLED_3150_READY_RECOVERY_FAIL phase=":controlled3150PendingRecovery?"CSHARP_CONTROLLED_3150_PENDING_RECOVERY_FAIL phase=":controlled3151Adjacent?"CSHARP_CONTROLLED_3151_ADJACENT_FAIL phase=":controlled3151Entry?"CSHARP_CONTROLLED_3151_FIRST_ROOM_FAIL phase=":controlled3151Accept?"CSHARP_CONTROLLED_3151_ACCEPT_FAIL phase=":controlled3150Settlement?"CSHARP_CONTROLLED_3150_SETTLEMENT_FAIL phase=":controlled3150Terminal?"CSHARP_CONTROLLED_3150_TERMINAL_FAIL phase=":controlled3150MiddleCells?"CSHARP_CONTROLLED_3150_MIDDLE_CELLS_FAIL phase=":controlled3150WholeCell?"CSHARP_CONTROLLED_3150_WHOLE_CELL_FAIL phase=":controlled3150Effects?"CSHARP_CONTROLLED_3150_EVENT_EFFECTS_FAIL phase=":controlled3150OneEvent?"CSHARP_CONTROLLED_3150_ONE_EVENT_FAIL phase=":controlled3150Adjacent?"CSHARP_CONTROLLED_3150_ADJACENT_FAIL phase=":controlled3150FirstReturn?"CSHARP_CONTROLLED_3150_FIRST_RETURN_FAIL phase=":controlled3150Cleanup?"CSHARP_CONTROLLED_3150_CLEANUP_FAIL phase=":controlled3150Directory?"CSHARP_CONTROLLED_3150_DIRECTORY_FAIL phase=":controlled3150?"CSHARP_CONTROLLED_3150_ENTRY_FAIL phase=":controlled3149?"CSHARP_CONTROLLED_3149_FAIL phase=":"CSHARP_NATURAL_3145_PREFLIGHT_FAIL phase=")+phase);
    Environment.ExitCode=1;
}
record PhysicalDocument(string Key,long Revision,string Raw);
record Physical(long Revision,string Globals,string[] Accounts,string[] Characters,PhysicalDocument[] Documents);
sealed class NativeClient:IDisposable
{
    public TcpClient Client{get;}=new();
    ushort sequence;
    public async Task<byte[]> Read(CancellationToken token)=>await Wire.ReadServerFrameAsync(Client.GetStream(),token);
    public async Task Send(ushort opcode,byte[] body,CancellationToken token)
    {
        byte[] frame=new byte[13+body.Length];frame[0]=1;BinaryPrimitives.WriteUInt16LittleEndian(frame.AsSpan(1),opcode);
        BinaryPrimitives.WriteInt32LittleEndian(frame.AsSpan(3),frame.Length);BinaryPrimitives.WriteUInt16LittleEndian(frame.AsSpan(11),sequence++);
        body.CopyTo(frame,13);BinaryPrimitives.WriteUInt32LittleEndian(frame.AsSpan(7),Wire.Checksum(frame.AsSpan(11)));
        await Client.GetStream().WriteAsync(frame,token);
    }
    public async Task<byte[][]> Exchange(ushort opcode,byte[] body)
    {
        using var timeout=new CancellationTokenSource(TimeSpan.FromSeconds(30));await Send(opcode,body,timeout.Token);await Send(637,[],timeout.Token);
        var frames=new List<byte[]>();for(int i=0;i<512;i++){var f=await Read(timeout.Token);if(f[0]==1&&BinaryPrimitives.ReadUInt16LittleEndian(f.AsSpan(1))==637)return frames.ToArray();frames.Add(f);}throw new InvalidDataException("Source C637 barrier missing");
    }
    public async Task<byte[][]> Probe()
    {
        using var timeout=new CancellationTokenSource(TimeSpan.FromSeconds(30));await Send(637,[],timeout.Token);
        var frames=new List<byte[]>();for(int i=0;i<512;i++){var f=await Read(timeout.Token);if(f[0]==1&&BinaryPrimitives.ReadUInt16LittleEndian(f.AsSpan(1))==637)return frames.ToArray();frames.Add(f);}throw new InvalidDataException("Source probe barrier missing");
    }
    public void Dispose(){Client.Dispose();}
}
