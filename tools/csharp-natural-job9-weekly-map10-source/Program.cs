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
bool accelerationThird=args.Length==2&&args[1]=="--ordinary-job2-acceleration-third-clear-source";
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
bool privateQuestCompare=args.Length==2&&args[1]=="--private-quest-isolation-compare";
bool privateQuestIsolation=privateQuestCompare||args.Length==2&&args[1]=="--private-quest-isolation";
try
{
    string Required(string key)=>Environment.GetEnvironmentVariable(key)??throw new InvalidDataException();
    bool Temporary(string value,string prefix,int count)=>value.StartsWith(prefix,StringComparison.Ordinal)&&value.Length==prefix.Length+count&&value[prefix.Length..].All(c=>c is >= '0' and <= '9' or >= 'a' and <= 'f');
    bool naturalMap6=args.Length==2&&args[1]=="--ordinary-job9-natural18-weekly-map10-source";
    bool controlled10100=args.Length==2&&args[1]=="--controlled-10100";
    bool nameDecoration=args.Length==2&&args[1]=="--controlled-name-decoration";
    bool nextEntryCompare=args.Length==2&&args[1]=="--story-next-entry-compare";
    bool earnedCoatFameCompare=args.Length==2&&args[1]=="--natural-3145-earned-coat-fame-compare";
    bool earnedCoatCompare=earnedCoatFameCompare||args.Length==2&&args[1]=="--natural-3145-earned-coat-compare";
    bool storyHandInCompare=naturalMap6||earnedCoatCompare||privateQuestCompare||nextEntryCompare||args.Length==2&&args[1]=="--story-hand-in-compare";
    bool storyReturnObserve=args.Length==2&&args[1]=="--story-return-observe";
    bool storyCompare=storyReturnObserve||storyHandInCompare||args.Length==2&&args[1]=="--story-compare";
    bool nextEntrySource=nextEntryCompare||args.Length==2&&args[1]=="--story-next-entry-source";
    bool earnedCoat=earnedCoatCompare||args.Length==2&&args[1]=="--natural-3145-earned-coat-source";
    bool storyHandIn=earnedCoat||privateQuestIsolation||storyHandInCompare||nextEntrySource||args.Length==2&&args[1]=="--story-hand-in";
    bool storyOnly=storyCompare||storyHandIn||args.Length==2&&args[1]=="--story-only";
    // This independent project accepts only the actual ordinary Lv18 history prerequisite and normal map10 continuation.
    if(!naturalMap6||Required("SOURCE_COMMIT")!=Next3150Pin)throw new InvalidDataException();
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
        bool coatCase=earnedCoatCompare&&name.StartsWith("earned-coat-",StringComparison.Ordinal);
        ushort[] notifications=coatCase?[2,13,14,19,1880,1879]:CompareHandInStep(name)||CompareNextEntryStep(name)?handInNotifications:observedNotifications;
        ushort[] replies=coatCase?[4,7,19]:CompareHandInStep(name)||CompareNextEntryStep(name)?handInReplies:observedReplies;
        return frames.Where(f=>f.Length>16&&
            (f[0]==0&&(notifications.Contains(Opcode(f))||(nextEntryCompare&&name=="next-scene-door-rejected"&&Opcode(f)==488))||f[0]==1&&replies.Contains(Opcode(f))))
            .Select(f=>(object)new {Class=(int)f[0],Opcode=Opcode(f),Success=f[0]==1?(int?)f[16]:null}).ToArray();
    }
    // Private observations of the same genuine source role only. The actual
    // source entry ticks and its sampled card remain local to this run.
    var handInFacts=new List<object>();
    var coatReplies=new List<object>();
    var coatFame=new List<object>();
    void ObserveCoatFame(Physical physical,bool equipped){
        // Read only a real selected role that the prior ordinary flow earned.
        // No score, inventory, level, or stage qualification is written.
        var row=Role(physical)??throw new InvalidOperationException();
        var current=Current(physical)??throw new InvalidOperationException();
        Need(current.Selected?.Id==row.Id&&current.Account==row.AccountId&&current.Phase=="Town"&&
             row.Job==9&&row.Level>=5&&CharStore.GetGrowType(row)==0);
        (int Slot,uint Item)[] known=[(11,101010912),(12,400180181),(13,equipped?400080187u:400080184u),
            (14,400230179),(15,400130181),(16,400280186)];
        Need(CharStore.GetEquipment(row).OrderBy(x=>x.EquipSlot).SequenceEqual(known)&&
            CharStore.GetCraftState(row).Count==0&&CharStore.GetChangeAbility(row).Count==0&&
            CharStore.GetWornAvatars(row).Count==0&&PetInventory.Read(row).Count==0&&
            CharStore.GetWornTalismans(row).Count==0&&CharStore.GetTalismanItems(row).Count==0&&
            JadeInventory.Read(row).Count==0);
        var collect=store.CollectBoxes(row)??throw new InvalidOperationException();
        Need(collect.Items.Count==0&&collect.Current.Fame==0);
        int equipment=AradRoster.GrowthFame(row,out bool equipmentMissing);
        int total=store.EquippedFame(row,out bool missing);
        Need(!equipmentMissing&&!missing&&equipment==(equipped?38:16)&&total==equipment&&
            total<9500&&total<10600&&JsonSerializer.Serialize(physical)==JsonSerializer.Serialize(Capture()));
        coatFame.Add(new{Equipped=equipped,Equipment=equipment,Collection=collect.Current.Fame,Total=total,Missing=missing,NoWrite=true});
    }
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
        if(earnedCoatFameCompare&&name=="earned-coat-current-move"){phase="earned-coat-fame-before";ObserveCoatFame(before,false);phase=name;}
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
        if(earnedCoatCompare&&(name=="earned-coat-current-move"||name=="earned-coat-replay")){
            var ack=frames.Single(f=>f.Length>16&&f[0]==1&&Opcode(f)==19);
            var worn=name=="earned-coat-current-move"?frames.Single(f=>f.Length>16&&f[0]==0&&Opcode(f)==14):null;
            coatReplies.Add(new{Name=name,Ack=ack.AsSpan(16).ToArray(),Worn=worn==null?null:worn.AsSpan(16).ToArray()});
        }
        if(settlementDiagnostic)phase="story-settlement-after-capture";
        var after=Capture();
        if(earnedCoatFameCompare&&name=="earned-coat-current-move"){phase="earned-coat-fame-after";ObserveCoatFame(after,true);phase=name;}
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
            Configure(false);await Exit(txFresh);Same(terminalPhysical,Capture());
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
                    store,game,Capture,Role,Current,Step,Quest,Area,label=>phase=label,handInOnly:privateQuestIsolation||naturalMap6);
                if(naturalMap6){
                    Need(handIn.HandIn==1&&handIn.DuplicateHandIn==1&&handIn.Reselect==1&&handIn.NextAccepted==0);
                    phase="natural-map6-prior";
                    var m6PriorPhysical=Capture();var m6PriorRole=Role(m6PriorPhysical)??throw new InvalidDataException();
                    var m6Actor=Current(m6PriorPhysical)??throw new InvalidDataException();
                    bool m6OrdinaryOwn(GameSession m6LocalLive,CharRow m6LocalRow)=>m6LocalLive.Selected?.Id==m6LocalRow.Id&&m6LocalLive.Account==m6LocalRow.AccountId&&m6LocalRow.AccountId==account&&m6LocalRow.Id==m6PriorRole.Id&&m6LocalRow.Job==9&&CharStore.GetGrowType(m6LocalRow)==0&&CharStore.IsTutorialFinished(m6LocalRow)&&m6LocalLive.SpecialRunKind==0&&m6LocalLive.PartyId==0&&m6LocalLive.AccelerationRun==null&&m6LocalLive.GrowthRun==null&&m6LocalLive.ForestRun==null;
                    void m6Exact(Physical m6LocalA,Physical m6LocalB)=>Need(m6LocalA.Revision==m6LocalB.Revision&&m6LocalA.Globals==m6LocalB.Globals&&m6LocalA.Accounts.SequenceEqual(m6LocalB.Accounts)&&m6LocalA.Characters.SequenceEqual(m6LocalB.Characters)&&m6LocalA.Documents.SequenceEqual(m6LocalB.Documents));
                    byte[] m6Payload(byte[] m6LocalFrame)=>m6LocalFrame[15]==1?Wire.ZlibDecompress(m6LocalFrame[16..]):m6LocalFrame[16..];
                    byte[] m6Notice(byte[][] m6Frames,ushort m6LocalOp){
                        var m6LocalGroup=m6Frames.Where(m6LocalF=>m6LocalF[0]==0&&Opcode(m6LocalF)==m6LocalOp).ToArray();Need(m6LocalGroup.Length==1);return m6Payload(m6LocalGroup[0]);
                    }
                    string m6Bag(CharRow m6LocalRow,uint m6LocalOmit=0)=>JsonSerializer.Serialize(CharStore.GetInventory(m6LocalRow).Where(m6LocalX=>m6LocalOmit==0||m6LocalX.ItemId!=m6LocalOmit).GroupBy(m6LocalX=>m6LocalX.ItemId).OrderBy(m6LocalG=>m6LocalG.Key).Select(m6LocalG=>new{Item=m6LocalG.Key,Count=m6LocalG.Sum(m6LocalX=>(long)m6LocalX.Count)}));
                    long m6Held(CharRow m6LocalRow,uint m6LocalItem)=>CharStore.GetInventory(m6LocalRow).Where(m6LocalX=>m6LocalX.ItemId==m6LocalItem).Sum(m6LocalX=>(long)m6LocalX.Count);
                    Need(m6OrdinaryOwn(m6Actor,m6PriorRole)&&m6PriorRole.Level>=5&&CharStore.GetFatigue(m6PriorRole)>0&&m6Actor.Phase=="Town"&&m6Actor.Town==38&&CharStore.GetAcceptedQuests(m6PriorRole).Count==0&&CharStore.GetCompletedQuests(m6PriorRole).SequenceEqual(new uint[]{3145})&&!game.Activities.Read().MasterEnabled&&!ModCatalog.CollectionEnabled);
                    int m6PriorLevel=m6PriorRole.Level;ulong m6PriorExp=CharStore.GetExp(m6PriorRole);
                    var m6PriorRaw=JsonNode.Parse(m6PriorRole.StateJson)!.AsObject();
                    var m6PriorReceipts=m6PriorRaw["dungeon_reward_receipts"]?.DeepClone();
                    Need(m6PriorReceipts is JsonObject&&m6PriorRaw["wisdom_map_ready"] is JsonObject{Count:0});
                    if(m6Actor.Area!=2)Need(Has(await Step("natural-map6-gate",36,Area(2)),23));
                    m6Actor=Current(Capture())??throw new InvalidDataException();
                    Need(m6Actor.Town==38&&m6Actor.Area==2&&m6Actor.Phase=="Town"&&m6OrdinaryOwn(m6Actor,Role(Capture())!));
                    phase="natural-map6-selector";
                    var m6Selector6=await Step("natural-map6-select",15,[]);Need(Reply(m6Selector6,15)&&Has(m6Selector6,27));
                    var m6BeforeEntry=Role(Capture())!;int m6Fatigue=CharStore.GetFatigue(m6BeforeEntry);
                    Need(m6Fatigue>0&&m6BeforeEntry.Level==m6PriorLevel&&CharStore.GetExp(m6BeforeEntry)==m6PriorExp&&CharStore.GetAcceptedQuests(m6BeforeEntry).Count==0);
                    phase="natural-map6-entry";
                    byte[] m6Selection6=new byte[5];BitConverter.GetBytes(6u).CopyTo(m6Selection6,0);
                    var m6Entry6=await Step("natural-map6-enter",16,m6Selection6);m6Actor=Current(Capture())??throw new InvalidDataException();
                    var m6Paid=Role(Capture())!;
                    Need(Reply(m6Entry6,16)&&Has(m6Entry6,29)&&m6OrdinaryOwn(m6Actor,m6Paid)&&m6Actor.Phase=="DungeonSelect"&&m6Actor.DungeonId==6&&m6Actor.DungeonDifficulty==0&&m6Actor.MapId==58562&&m6Actor.SirocoChainQuest==0&&(m6Actor.ActiveDungeonRoute?.Quest??0)==0&&CharStore.GetFatigue(m6Paid)==m6Fatigue-1&&CharStore.GetExp(m6Paid)==m6PriorExp&&m6Bag(m6Paid)==m6Bag(m6BeforeEntry));
                    int m6PaidFatigue=m6Fatigue-1;var m6EntryTime=m6Actor.DungeonEnteredAt;Need(m6EntryTime!=default);
                    uint[] m6Maps=[58562,58563,58564,58565,58566,58567,58568];
                    byte[] m6Xs=[3,2,1,2,1,0,0],m6Ys=[2,2,2,1,1,1,0];
                    int[] m6Counts=[5,7,7,9,10,10,15],m6Visits=[0,1,2,1,3,4,5,6];
                    Need(Packets.DungeonRooms(6).SequenceEqual(m6Maps)&&Packets.DungeonFirstRoom(6)==m6Maps[0]&&m6Counts.Sum()==63);
                    var m6RoomMethod=typeof(GameServer).GetMethod("RoomMonstersFor",BindingFlags.Instance|BindingFlags.NonPublic)??throw new InvalidDataException();
                    var m6Visited=new HashSet<uint>();int m6Kills=0,m6Clears=0;
                    for(int m6Visit=0;m6Visit<m6Visits.Length;m6Visit++){
                        int m6Ix=m6Visits[m6Visit];uint m6Map=m6Maps[m6Ix];bool m6Revisit=!m6Visited.Add(m6Map);
                        phase="natural-map6-room-"+m6Visit;
                        var m6Stable=m6Revisit?Capture():null;
                        if(m6Revisit)Need(m6Actor.LoadedRooms.TryGetValue((m6Xs[m6Ix],m6Ys[m6Ix]),out uint m6OldMap)&&m6OldMap==m6Map);
                        var m6Frames=m6Entry6;
                        if(m6Visit>0){
                            int m6LocalP=m6Visits[m6Visit-1];Need(Math.Abs(m6Xs[m6LocalP]-m6Xs[m6Ix])+Math.Abs(m6Ys[m6LocalP]-m6Ys[m6Ix])==1&&m6Actor.Phase=="Dungeon"&&!m6Actor.SettlementStarted);
                            m6Frames=await Step("natural-map6-move-"+m6Visit,45,OrdinaryRoomMove(m6Xs[m6Ix],m6Ys[m6Ix]));Need(Reply(m6Frames,45)&&Has(m6Frames,29));
                        }
                        m6Actor=Current(Capture())??throw new InvalidDataException();
                        Need(m6Actor.DungeonId==6&&m6Actor.MapId==m6Map&&m6Actor.DungeonEnteredAt==m6EntryTime&&m6Actor.DungeonDifficulty==0&&m6OrdinaryOwn(m6Actor,Role(Capture())!));
                        var m6BaseActors=Packets.BaseRoomMonsters(m6Map);
                        Need(m6BaseActors.Length==m6Counts[m6Ix]&&m6BaseActors.All(m6LocalM=>m6LocalM.Item2!=0&&m6LocalM.Item3==8&&m6LocalM.Item4!=5&&m6LocalM.Item5!=1&&!Packets.IsExtendedFriend(m6Map,m6LocalM.Item1)));
                        byte[] m6Panel=m6Notice(m6Frames,29);
                        if(m6Revisit){
                            byte[] m6Cached=new byte[16];Array.Copy(Packets.StartMap(m6Map,523124044u),m6Cached,13);m6Cached[15]=byte.MaxValue;
                            Need(m6Panel.SequenceEqual(m6Cached));
                        }else{
                            Need(m6Panel.Length>=23+22*m6BaseActors.Length&&m6Panel[0]==m6Xs[m6Ix]&&m6Panel[1]==m6Ys[m6Ix]&&BinaryPrimitives.ReadUInt32LittleEndian(m6Panel.AsSpan(14))==m6Map&&m6Panel[18]==m6BaseActors.Length);
                            for(int m6LocalI=0;m6LocalI<m6BaseActors.Length;m6LocalI++){
                                int m6LocalOff=19+22*m6LocalI;var m6LocalM=m6BaseActors[m6LocalI];
                                Need(BinaryPrimitives.ReadUInt16LittleEndian(m6Panel.AsSpan(m6LocalOff+6))==m6LocalM.Item1&&BinaryPrimitives.ReadUInt32LittleEndian(m6Panel.AsSpan(m6LocalOff+8))==m6LocalM.Item2&&m6Panel[m6LocalOff+12]==m6LocalM.Item3&&m6Panel[m6LocalOff+13]==m6LocalM.Item4);
                            }
                        }
                        var m6Loaded=await Step("natural-map6-load-"+m6Visit,37,[]);
                        m6Actor=Current(Capture())??throw new InvalidDataException();
                        Need(Reply(m6Loaded,37)&&Has(m6Loaded,30)&&m6Actor.Phase=="Dungeon"&&m6Actor.MapId==m6Map&&m6Actor.DungeonEnteredAt==m6EntryTime&&CharStore.GetFatigue(Role(Capture())!)==m6PaidFatigue);
                        if(m6Revisit){
                            Need(m6Actor.KilledByMap[m6Map].SetEquals(m6BaseActors.Select(m6LocalM=>(uint)m6LocalM.Item1)));m6Exact(m6Stable!,Capture());continue;
                        }
                        var m6LiveActors=((ushort,uint,byte,byte,byte,byte)[])m6RoomMethod.Invoke(game,[m6Actor])!;
                        Need(m6LiveActors.SequenceEqual(m6BaseActors));
                        foreach(var m6Mob in m6LiveActors){
                            var m6Before=Role(Capture())!;Need(m6Actor.Phase=="Dungeon"&&m6Actor.MapId==m6Map&&m6Actor.DungeonEnteredAt==m6EntryTime&&!m6Actor.SettlementStarted&&m6Actor.KilledByMap.GetValueOrDefault(m6Map)?.Contains(m6Mob.Item1)!=true);
                            var m6Ground=m6Actor.GroundDrops.ToDictionary(m6LocalX=>m6LocalX.Key,m6LocalX=>m6LocalX.Value);
                            byte[] m6Death=new byte[38];BitConverter.GetBytes((uint)m6Mob.Item1).CopyTo(m6Death,0);
                            var m6Killed=await Step("natural-map6-kill-"+m6Kills,39,m6Death);m6Kills++;
                            m6Actor=Current(Capture())??throw new InvalidDataException();var m6After=Role(Capture())!;
                            byte[] m6Exp=m6Notice(m6Killed,37);
                            Need(Has(m6Killed,38)&&m6Exp.Length>=9&&m6Exp[0]==m6After.Level&&BinaryPrimitives.ReadUInt64LittleEndian(m6Exp.AsSpan(1))==Packets.ClientExperience(m6After.Level,CharStore.GetExp(m6After))&&CharStore.GetExp(m6After)>CharStore.GetExp(m6Before)&&CharStore.GetFatigue(m6After)==m6PaidFatigue&&CharStore.GetGold(m6After)==CharStore.GetGold(m6Before)&&CharStore.GetCera(m6After)==CharStore.GetCera(m6Before)&&m6Bag(m6After)==m6Bag(m6Before)&&m6Actor.KilledByMap[m6Map].Contains(m6Mob.Item1)&&m6Actor.Kills==m6Kills);
                            Need(m6Ground.All(m6LocalX=>m6Actor.GroundDrops.TryGetValue(m6LocalX.Key,out var m6LocalKeep)&&m6LocalKeep==m6LocalX.Value)&&m6Actor.GroundDrops.Where(m6LocalX=>!m6Ground.ContainsKey(m6LocalX.Key)).All(m6LocalX=>m6LocalX.Value.Count>0&&m6LocalX.Value.Map==m6Map));
                            bool m6Last=m6Kills==63;int m6Ready=m6Killed.Count(m6LocalF=>m6LocalF[0]==0&&Opcode(m6LocalF)==31);m6Clears+=m6Ready;
                            Need(m6Ready==(m6Last?1:0)&&m6Actor.SettlementStarted==m6Last&&!m6Actor.SettlementPublished);
                            if(m6Kills==1||m6Last){
                                var m6ReplayPhysical=Capture();var m6Repeated=await Step("natural-map6-repeat-kill-"+m6Kills,39,m6Death,true);
                                Need(!Has(m6Repeated,31)&&!Has(m6Repeated,34)&&!Has(m6Repeated,35)&&Current(Capture())?.Kills==m6Kills);
                                m6Exact(m6ReplayPhysical,Capture());
                            }
                        }
                        Need(m6Actor.KilledByMap[m6Map].SetEquals(m6BaseActors.Select(m6LocalM=>(uint)m6LocalM.Item1)));
                    }
                    Need(m6Kills==63&&m6Clears==1&&m6Visited.Count==7&&m6Actor.Kills==63&&m6Actor.MapId==58568&&m6Actor.SettlementStarted&&!m6Actor.SettlementPublished);
                    phase="natural-map6-settlement";
                    var m6BeforeClear=Role(Capture())!;var m6ClearFrames=await Step("natural-map6-clear",46,new byte[16]);
                    m6Actor=Current(Capture())??throw new InvalidDataException();var m6Settled=Role(Capture())!;
                    Need(Has(m6ClearFrames,34)&&Has(m6ClearFrames,35)&&!Reply(m6ClearFrames,46)&&m6Actor.SettlementPublished&&CharStore.GetFatigue(m6Settled)==m6PaidFatigue&&CharStore.GetGold(m6Settled)==CharStore.GetGold(m6BeforeClear)&&CharStore.GetCera(m6Settled)==CharStore.GetCera(m6BeforeClear)&&m6Bag(m6Settled)==m6Bag(m6BeforeClear));
                    byte[] m6Reward=m6Notice(m6ClearFrames,35);
                    Need(m6Reward.Length>=176&&m6Reward[159]==2&&BinaryPrimitives.ReadUInt32LittleEndian(m6Reward.AsSpan(160))==0);
                    uint m6ClearXp=BinaryPrimitives.ReadUInt32LittleEndian(m6Reward),m6CardGold=BinaryPrimitives.ReadUInt32LittleEndian(m6Reward.AsSpan(164)),m6CardItem=BinaryPrimitives.ReadUInt32LittleEndian(m6Reward.AsSpan(168)),m6CardCount=BinaryPrimitives.ReadUInt32LittleEndian(m6Reward.AsSpan(172));
                    Need(m6ClearXp>0&&CharStore.GetExp(m6Settled)==CharStore.GetExp(m6BeforeClear)+m6ClearXp&&m6CardGold>0&&m6CardItem>0&&m6CardCount==1&&DungeonRewards.OrdinaryCardItem(m6CardItem));
                    var m6ExactSettled=Capture();var m6RepeatedClear=await Step("natural-map6-repeat-clear",46,new byte[16],true);
                    Need(!Has(m6RepeatedClear,34)&&!Has(m6RepeatedClear,35));m6Exact(m6ExactSettled,Capture());
                    phase="natural-map6-return";
                    var m6Returned6=await Step("natural-map6-return",42,[]);var m6Home=Current(Capture())??throw new InvalidDataException();var m6Saved=Role(Capture())!;
                    var m6SavedRaw=JsonNode.Parse(m6Saved.StateJson)!.AsObject();
                    Need(Reply(m6Returned6,42)&&m6OrdinaryOwn(m6Home,m6Saved)&&m6Home.Phase=="Town"&&m6Home.Town==38&&m6Home.Area==2&&CharStore.GetFatigue(m6Saved)==m6PaidFatigue&&CharStore.GetExp(m6Saved)==CharStore.GetExp(m6Settled)&&CharStore.GetExp(m6Saved)>m6PriorExp&&CharStore.GetGold(m6Saved)==CharStore.GetGold(m6Settled)+m6CardGold&&CharStore.GetCera(m6Saved)==CharStore.GetCera(m6Settled)&&m6Held(m6Saved,m6CardItem)==m6Held(m6Settled,m6CardItem)+1&&m6Bag(m6Saved,m6CardItem)==m6Bag(m6Settled,m6CardItem)&&CharStore.GetAcceptedQuests(m6Saved).Count==0&&CharStore.GetCompletedQuests(m6Saved).SequenceEqual(new uint[]{3145}));
                    foreach(var m6Receipt in m6PriorReceipts!.AsObject())Need(JsonNode.DeepEquals(m6SavedRaw["dungeon_reward_receipts"]?[m6Receipt.Key],m6Receipt.Value));
                    var m6Final6=Capture();
                    Need((await Step("natural-map6-reselect-list",7,[],false)).Any(m6LocalF=>m6LocalF[0]==1&&Opcode(m6LocalF)==7)&&Current(Capture())==null);
                    Need(Reply(await Step("natural-map6-reselect-role",4,[0,0],false),4));
                    Need(Current(Capture())?.Selected?.Id==m6Saved.Id);m6Exact(m6Final6,Capture());
                    phase="natural-map9-prior";
                    var m9PriorPhysical=Capture();var m9PriorRole=Role(m9PriorPhysical)??throw new InvalidDataException();
                    var m9Actor=Current(m9PriorPhysical)??throw new InvalidDataException();
                    bool m9OrdinaryOwn(GameSession m9LocalLive,CharRow m9LocalRow)=>m9LocalLive.Selected?.Id==m9LocalRow.Id&&m9LocalLive.Account==m9LocalRow.AccountId&&m9LocalRow.AccountId==account&&m9LocalRow.Id==m9PriorRole.Id&&m9LocalRow.Job==9&&CharStore.GetGrowType(m9LocalRow)==0&&CharStore.IsTutorialFinished(m9LocalRow)&&m9LocalLive.SpecialRunKind==0&&m9LocalLive.PartyId==0&&m9LocalLive.AccelerationRun==null&&m9LocalLive.GrowthRun==null&&m9LocalLive.ForestRun==null;
                    void m9Exact(Physical m9LocalA,Physical m9LocalB)=>Need(m9LocalA.Revision==m9LocalB.Revision&&m9LocalA.Globals==m9LocalB.Globals&&m9LocalA.Accounts.SequenceEqual(m9LocalB.Accounts)&&m9LocalA.Characters.SequenceEqual(m9LocalB.Characters)&&m9LocalA.Documents.SequenceEqual(m9LocalB.Documents));
                    byte[] m9Payload(byte[] m9LocalFrame)=>m9LocalFrame[15]==1?Wire.ZlibDecompress(m9LocalFrame[16..]):m9LocalFrame[16..];
                    byte[] m9Notice(byte[][] m9Frames,ushort m9LocalOp){
                        var m9LocalGroup=m9Frames.Where(m9LocalF=>m9LocalF[0]==0&&Opcode(m9LocalF)==m9LocalOp).ToArray();Need(m9LocalGroup.Length==1);return m9Payload(m9LocalGroup[0]);
                    }
                    string m9Bag(CharRow m9LocalRow,uint m9LocalOmit=0)=>JsonSerializer.Serialize(CharStore.GetInventory(m9LocalRow).Where(m9LocalX=>m9LocalOmit==0||m9LocalX.ItemId!=m9LocalOmit).GroupBy(m9LocalX=>m9LocalX.ItemId).OrderBy(m9LocalG=>m9LocalG.Key).Select(m9LocalG=>new{Item=m9LocalG.Key,Count=m9LocalG.Sum(m9LocalX=>(long)m9LocalX.Count)}));
                    long m9Held(CharRow m9LocalRow,uint m9LocalItem)=>CharStore.GetInventory(m9LocalRow).Where(m9LocalX=>m9LocalX.ItemId==m9LocalItem).Sum(m9LocalX=>(long)m9LocalX.Count);
                    Need(m9OrdinaryOwn(m9Actor,m9PriorRole)&&m9PriorRole.Id==m6Saved.Id&&m9PriorRole.Level>=8&&CharStore.GetFatigue(m9PriorRole)>0&&m9Actor.Phase=="Town"&&m9Actor.Town==38&&CharStore.GetAcceptedQuests(m9PriorRole).Count==0&&CharStore.GetCompletedQuests(m9PriorRole).SequenceEqual(new uint[]{3145})&&!game.Activities.Read().MasterEnabled&&!ModCatalog.CollectionEnabled);
                    int m9PriorLevel=m9PriorRole.Level;ulong m9PriorExp=CharStore.GetExp(m9PriorRole);
                    var m9PriorRaw=JsonNode.Parse(m9PriorRole.StateJson)!.AsObject();
                    var m9PriorReceipts=m9PriorRaw["dungeon_reward_receipts"]?.DeepClone();
                    Need(m9PriorReceipts is JsonObject&&m9PriorRaw["wisdom_map_ready"] is JsonObject{Count:0});
                    bool m9GateMoveActual=m9Actor.Area!=2;
                    if(m9GateMoveActual)Need(Has(await Step("natural-map9-gate",36,Area(2)),23));
                    m9Actor=Current(Capture())??throw new InvalidDataException();
                    Need(m9Actor.Town==38&&m9Actor.Area==2&&m9Actor.Phase=="Town"&&m9OrdinaryOwn(m9Actor,Role(Capture())!));
                    phase="natural-map9-selector";
                    var m9Selector6=await Step("natural-map9-select",15,[]);Need(Reply(m9Selector6,15)&&Has(m9Selector6,27));
                    var m9BeforeEntry=Role(Capture())!;int m9Fatigue=CharStore.GetFatigue(m9BeforeEntry);
                    Need(m9Fatigue>0&&m9BeforeEntry.Level==m9PriorLevel&&CharStore.GetExp(m9BeforeEntry)==m9PriorExp&&CharStore.GetAcceptedQuests(m9BeforeEntry).Count==0);
                    phase="natural-map9-entry";
                    byte[] m9Selection9=new byte[5];BitConverter.GetBytes(9u).CopyTo(m9Selection9,0);
                    var m9Entry9=await Step("natural-map9-enter",16,m9Selection9);m9Actor=Current(Capture())??throw new InvalidDataException();
                    var m9Paid=Role(Capture())!;
                    Need(Reply(m9Entry9,16)&&Has(m9Entry9,29)&&m9OrdinaryOwn(m9Actor,m9Paid)&&m9Actor.Phase=="DungeonSelect"&&m9Actor.DungeonId==9&&m9Actor.DungeonDifficulty==0&&m9Actor.MapId==58569&&m9Actor.SirocoChainQuest==0&&(m9Actor.ActiveDungeonRoute?.Quest??0)==0&&CharStore.GetFatigue(m9Paid)==m9Fatigue-1&&CharStore.GetExp(m9Paid)==m9PriorExp&&m9Bag(m9Paid)==m9Bag(m9BeforeEntry));
                    int m9PaidFatigue=m9Fatigue-1;var m9EntryTime=m9Actor.DungeonEnteredAt;Need(m9EntryTime!=default);
                    uint[] m9Maps=[58569,58570,58571,58572,58573,58574,58575];
                    byte[] m9Xs=[0,1,1,2,3,3,2],m9Ys=[1,1,0,1,1,0,0];
                    int[] m9Counts=[5,8,8,10,8,8,8],m9Visits=[0,1,2,1,3,4,5,6];
                    Need(Packets.DungeonRooms(9).SequenceEqual(m9Maps)&&Packets.DungeonFirstRoom(9)==m9Maps[0]&&m9Counts.Sum()==55);
                    var m9RoomMethod=typeof(GameServer).GetMethod("RoomMonstersFor",BindingFlags.Instance|BindingFlags.NonPublic)??throw new InvalidDataException();
                    var m9Visited=new HashSet<uint>();int m9Kills=0,m9Clears=0;
                    for(int m9Visit=0;m9Visit<m9Visits.Length;m9Visit++){
                        int m9Ix=m9Visits[m9Visit];uint m9Map=m9Maps[m9Ix];bool m9Revisit=!m9Visited.Add(m9Map);
                        phase="natural-map9-room-"+m9Visit;
                        var m9Stable=m9Revisit?Capture():null;
                        if(m9Revisit)Need(m9Actor.LoadedRooms.TryGetValue((m9Xs[m9Ix],m9Ys[m9Ix]),out uint m9OldMap)&&m9OldMap==m9Map);
                        var m9Frames=m9Entry9;
                        if(m9Visit>0){
                            int m9LocalP=m9Visits[m9Visit-1];Need(Math.Abs(m9Xs[m9LocalP]-m9Xs[m9Ix])+Math.Abs(m9Ys[m9LocalP]-m9Ys[m9Ix])==1&&m9Actor.Phase=="Dungeon"&&!m9Actor.SettlementStarted);
                            m9Frames=await Step("natural-map9-move-"+m9Visit,45,OrdinaryRoomMove(m9Xs[m9Ix],m9Ys[m9Ix]));Need(Reply(m9Frames,45)&&Has(m9Frames,29));
                        }
                        m9Actor=Current(Capture())??throw new InvalidDataException();
                        Need(m9Actor.DungeonId==9&&m9Actor.MapId==m9Map&&m9Actor.DungeonEnteredAt==m9EntryTime&&m9Actor.DungeonDifficulty==0&&m9OrdinaryOwn(m9Actor,Role(Capture())!));
                        var m9BaseActors=Packets.BaseRoomMonsters(m9Map);
                        Need(m9BaseActors.Length==m9Counts[m9Ix]&&m9BaseActors.All(m9LocalM=>m9LocalM.Item2!=0&&m9LocalM.Item3==11&&m9LocalM.Item4!=5&&m9LocalM.Item5!=1&&!Packets.IsExtendedFriend(m9Map,m9LocalM.Item1)));
                        Need(m9BaseActors.Count(m9LocalM=>m9LocalM.Item4==3)==(m9Map==58575?1:0));
                        byte[] m9Panel=m9Notice(m9Frames,29);
                        if(m9Revisit){
                            byte[] m9Cached=new byte[16];Array.Copy(Packets.StartMap(m9Map,523124044u),m9Cached,13);m9Cached[15]=byte.MaxValue;
                            Need(m9Panel.SequenceEqual(m9Cached));
                        }else{
                            Need(m9Panel.Length>=23+22*m9BaseActors.Length&&m9Panel[0]==m9Xs[m9Ix]&&m9Panel[1]==m9Ys[m9Ix]&&BinaryPrimitives.ReadUInt32LittleEndian(m9Panel.AsSpan(14))==m9Map&&m9Panel[18]==m9BaseActors.Length);
                            for(int m9LocalI=0;m9LocalI<m9BaseActors.Length;m9LocalI++){
                                int m9LocalOff=19+22*m9LocalI;var m9LocalM=m9BaseActors[m9LocalI];
                                Need(BinaryPrimitives.ReadUInt16LittleEndian(m9Panel.AsSpan(m9LocalOff+6))==m9LocalM.Item1&&BinaryPrimitives.ReadUInt32LittleEndian(m9Panel.AsSpan(m9LocalOff+8))==m9LocalM.Item2&&m9Panel[m9LocalOff+12]==m9LocalM.Item3&&m9Panel[m9LocalOff+13]==m9LocalM.Item4);
                            }
                        }
                        var m9Loaded=await Step("natural-map9-load-"+m9Visit,37,[]);
                        m9Actor=Current(Capture())??throw new InvalidDataException();
                        Need(Reply(m9Loaded,37)&&Has(m9Loaded,30)&&m9Actor.Phase=="Dungeon"&&m9Actor.MapId==m9Map&&m9Actor.DungeonEnteredAt==m9EntryTime&&CharStore.GetFatigue(Role(Capture())!)==m9PaidFatigue);
                        if(m9Revisit){
                            Need(m9Actor.KilledByMap[m9Map].SetEquals(m9BaseActors.Select(m9LocalM=>(uint)m9LocalM.Item1)));m9Exact(m9Stable!,Capture());continue;
                        }
                        var m9LiveActors=((ushort,uint,byte,byte,byte,byte)[])m9RoomMethod.Invoke(game,[m9Actor])!;
                        Need(m9LiveActors.SequenceEqual(m9BaseActors));
                        foreach(var m9Mob in m9LiveActors){
                            var m9Before=Role(Capture())!;Need(m9Actor.Phase=="Dungeon"&&m9Actor.MapId==m9Map&&m9Actor.DungeonEnteredAt==m9EntryTime&&!m9Actor.SettlementStarted&&m9Actor.KilledByMap.GetValueOrDefault(m9Map)?.Contains(m9Mob.Item1)!=true);
                            Need(m9Before.Level<100&&!game.Activities.Read().MasterEnabled&&!StoryEntry.NoCombatExp(9));
                            uint m9ExpectedKill=store.GrowthContractExp(m9Before,checked(Packets.MonsterKillExp(m9Mob.Item3,m9Before.Level,1.0,0)*2u),quest:false);
                            Need(m9ExpectedKill>0);
                            var m9Ground=m9Actor.GroundDrops.ToDictionary(m9LocalX=>m9LocalX.Key,m9LocalX=>m9LocalX.Value);
                            byte[] m9Death=new byte[38];BitConverter.GetBytes((uint)m9Mob.Item1).CopyTo(m9Death,0);
                            var m9Killed=await Step("natural-map9-kill-"+m9Kills,39,m9Death);m9Kills++;
                            m9Actor=Current(Capture())??throw new InvalidDataException();var m9After=Role(Capture())!;
                            byte[] m9Exp=m9Notice(m9Killed,37);
                            Need(Has(m9Killed,38)&&m9Exp.Length>=9&&m9Exp[0]==m9After.Level&&BinaryPrimitives.ReadUInt64LittleEndian(m9Exp.AsSpan(1))==Packets.ClientExperience(m9After.Level,CharStore.GetExp(m9After))&&CharStore.GetExp(m9After)==CharStore.GetExp(m9Before)+m9ExpectedKill&&CharStore.GetFatigue(m9After)==m9PaidFatigue&&CharStore.GetGold(m9After)==CharStore.GetGold(m9Before)&&CharStore.GetCera(m9After)==CharStore.GetCera(m9Before)&&m9Bag(m9After)==m9Bag(m9Before)&&m9Actor.KilledByMap[m9Map].Contains(m9Mob.Item1)&&m9Actor.Kills==m9Kills);
                            Need(m9Ground.All(m9LocalX=>m9Actor.GroundDrops.TryGetValue(m9LocalX.Key,out var m9LocalKeep)&&m9LocalKeep==m9LocalX.Value)&&m9Actor.GroundDrops.Where(m9LocalX=>!m9Ground.ContainsKey(m9LocalX.Key)).All(m9LocalX=>m9LocalX.Value.Count>0&&m9LocalX.Value.Map==m9Map));
                            bool m9Last=m9Kills==55;int m9Ready=m9Killed.Count(m9LocalF=>m9LocalF[0]==0&&Opcode(m9LocalF)==31);m9Clears+=m9Ready;
                            Need(m9Ready==(m9Last?1:0)&&m9Actor.SettlementStarted==m9Last&&!m9Actor.SettlementPublished);
                            if(m9Kills==1||m9Last){
                                var m9ReplayPhysical=Capture();var m9Repeated=await Step("natural-map9-repeat-kill-"+m9Kills,39,m9Death,true);
                                Need(!Has(m9Repeated,31)&&!Has(m9Repeated,34)&&!Has(m9Repeated,35)&&Current(Capture())?.Kills==m9Kills);
                                m9Exact(m9ReplayPhysical,Capture());
                            }
                        }
                        Need(m9Actor.KilledByMap[m9Map].SetEquals(m9BaseActors.Select(m9LocalM=>(uint)m9LocalM.Item1)));
                    }
                    Need(m9Kills==55&&m9Clears==1&&m9Visited.Count==7&&m9Actor.Kills==55&&m9Actor.MapId==58575&&m9Actor.SettlementStarted&&!m9Actor.SettlementPublished);
                    phase="natural-map9-settlement";
                    var m9BeforeClear=Role(Capture())!;
                    Need(m9BeforeClear.Level<100&&!game.Activities.Read().MasterEnabled&&!StoryEntry.NoCombatExp(9)&&!SummerFruit.HasClearElixir(m9BeforeClear,DateTimeOffset.UtcNow)&&m9Actor.AssaultPotionClears==0&&m9Actor.JoannPotionClears==0);
                    uint m9ClearBasis=checked(Packets.ClearExpFor(9,1.0,0)*3u);Need(m9ClearBasis==9369);
                    uint m9ExpectedClear=AdventureRules.ClearReward(m9ClearBasis,m9Actor.Adventure.Level);
                    int m9PremiumRate=(m9Actor.Perks.HasRewardGrade?20:0)+(m9Actor.Perks.BlackDiamond?5:0);
                    m9ExpectedClear=checked((uint)((ulong)m9ExpectedClear*(uint)(100+m9PremiumRate)/100));
                    var m9ClearFrames=await Step("natural-map9-clear",46,new byte[16]);
                    m9Actor=Current(Capture())??throw new InvalidDataException();var m9Settled=Role(Capture())!;
                    Need(Has(m9ClearFrames,34)&&Has(m9ClearFrames,35)&&!Reply(m9ClearFrames,46)&&m9Actor.SettlementPublished&&CharStore.GetFatigue(m9Settled)==m9PaidFatigue&&CharStore.GetGold(m9Settled)==CharStore.GetGold(m9BeforeClear)&&CharStore.GetCera(m9Settled)==CharStore.GetCera(m9BeforeClear)&&m9Bag(m9Settled)==m9Bag(m9BeforeClear));
                    byte[] m9Reward=m9Notice(m9ClearFrames,35);
                    Need(m9Reward.Length>=176&&m9Reward[159]==2&&BinaryPrimitives.ReadUInt32LittleEndian(m9Reward.AsSpan(160))==0);
                    uint m9ClearXp=BinaryPrimitives.ReadUInt32LittleEndian(m9Reward),m9CardGold=BinaryPrimitives.ReadUInt32LittleEndian(m9Reward.AsSpan(164)),m9CardItem=BinaryPrimitives.ReadUInt32LittleEndian(m9Reward.AsSpan(168)),m9CardCount=BinaryPrimitives.ReadUInt32LittleEndian(m9Reward.AsSpan(172));
                    Need(m9ExpectedClear>0&&m9ClearXp==m9ExpectedClear&&CharStore.GetExp(m9Settled)==CharStore.GetExp(m9BeforeClear)+m9ClearXp&&m9CardGold>0&&m9CardItem>0&&m9CardCount==1&&DungeonRewards.OrdinaryCardItem(m9CardItem));
                    var m9ExactSettled=Capture();var m9RepeatedClear=await Step("natural-map9-repeat-clear",46,new byte[16],true);
                    Need(!Has(m9RepeatedClear,34)&&!Has(m9RepeatedClear,35));m9Exact(m9ExactSettled,Capture());
                    phase="natural-map9-return";
                    var m9Returned9=await Step("natural-map9-return",42,[]);var m9Home=Current(Capture())??throw new InvalidDataException();var m9Saved=Role(Capture())!;
                    var m9SavedRaw=JsonNode.Parse(m9Saved.StateJson)!.AsObject();
                    Need(Reply(m9Returned9,42)&&m9OrdinaryOwn(m9Home,m9Saved)&&m9Home.Phase=="Town"&&m9Home.Town==38&&m9Home.Area==2&&CharStore.GetFatigue(m9Saved)==m9PaidFatigue&&CharStore.GetExp(m9Saved)==CharStore.GetExp(m9Settled)&&CharStore.GetExp(m9Saved)>m9PriorExp&&CharStore.GetGold(m9Saved)==CharStore.GetGold(m9Settled)+m9CardGold&&CharStore.GetCera(m9Saved)==CharStore.GetCera(m9Settled)&&m9Held(m9Saved,m9CardItem)==m9Held(m9Settled,m9CardItem)+1&&m9Bag(m9Saved,m9CardItem)==m9Bag(m9Settled,m9CardItem)&&CharStore.GetAcceptedQuests(m9Saved).Count==0&&CharStore.GetCompletedQuests(m9Saved).SequenceEqual(new uint[]{3145}));
                    foreach(var m9Receipt in m9PriorReceipts!.AsObject())Need(JsonNode.DeepEquals(m9SavedRaw["dungeon_reward_receipts"]?[m9Receipt.Key],m9Receipt.Value));
                    var m9Final9=Capture();
                    Need((await Step("natural-map9-reselect-list",7,[],false)).Any(m9LocalF=>m9LocalF[0]==1&&Opcode(m9LocalF)==7)&&Current(Capture())==null);
                    Need(Reply(await Step("natural-map9-reselect-role",4,[0,0],false),4));
                    Need(Current(Capture())?.Selected?.Id==m9Saved.Id);m9Exact(m9Final9,Capture());
                    Need(m9PriorRole.Id==m6Saved.Id&&m9PriorLevel==m6Saved.Level&&m9PriorExp==CharStore.GetExp(m6Saved)&&m9Fatigue==CharStore.GetFatigue(m6Saved));
                    phase="natural-map7-prior";
                    var m7PriorPhysical=Capture();var m7PriorRole=Role(m7PriorPhysical)??throw new InvalidDataException();
                    var m7Actor=Current(m7PriorPhysical)??throw new InvalidDataException();
                    bool m7OrdinaryOwn(GameSession m7LocalLive,CharRow m7LocalRow)=>m7LocalLive.Selected?.Id==m7LocalRow.Id&&m7LocalLive.Account==m7LocalRow.AccountId&&m7LocalRow.AccountId==account&&m7LocalRow.Id==m7PriorRole.Id&&m7LocalRow.Job==9&&CharStore.GetGrowType(m7LocalRow)==0&&CharStore.IsTutorialFinished(m7LocalRow)&&m7LocalLive.SpecialRunKind==0&&m7LocalLive.PartyId==0&&m7LocalLive.AccelerationRun==null&&m7LocalLive.GrowthRun==null&&m7LocalLive.ForestRun==null;
                    void m7Exact(Physical m7LocalA,Physical m7LocalB)=>Need(m7LocalA.Revision==m7LocalB.Revision&&m7LocalA.Globals==m7LocalB.Globals&&m7LocalA.Accounts.SequenceEqual(m7LocalB.Accounts)&&m7LocalA.Characters.SequenceEqual(m7LocalB.Characters)&&m7LocalA.Documents.SequenceEqual(m7LocalB.Documents));
                    byte[] m7Payload(byte[] m7LocalFrame)=>m7LocalFrame[15]==1?Wire.ZlibDecompress(m7LocalFrame[16..]):m7LocalFrame[16..];
                    byte[] m7Notice(byte[][] m7Frames,ushort m7LocalOp){
                        var m7LocalGroup=m7Frames.Where(m7LocalF=>m7LocalF[0]==0&&Opcode(m7LocalF)==m7LocalOp).ToArray();Need(m7LocalGroup.Length==1);return m7Payload(m7LocalGroup[0]);
                    }
                    string m7Bag(CharRow m7LocalRow,uint m7LocalOmit=0)=>JsonSerializer.Serialize(CharStore.GetInventory(m7LocalRow).Where(m7LocalX=>m7LocalOmit==0||m7LocalX.ItemId!=m7LocalOmit).GroupBy(m7LocalX=>m7LocalX.ItemId).OrderBy(m7LocalG=>m7LocalG.Key).Select(m7LocalG=>new{Item=m7LocalG.Key,Count=m7LocalG.Sum(m7LocalX=>(long)m7LocalX.Count)}));
                    long m7Held(CharRow m7LocalRow,uint m7LocalItem)=>CharStore.GetInventory(m7LocalRow).Where(m7LocalX=>m7LocalX.ItemId==m7LocalItem).Sum(m7LocalX=>(long)m7LocalX.Count);
                    Need(m7OrdinaryOwn(m7Actor,m7PriorRole)&&m7PriorRole.Id==m9Saved.Id&&m7PriorRole.Level>=11&&CharStore.GetFatigue(m7PriorRole)>0&&m7Actor.Phase=="Town"&&m7Actor.Town==38&&CharStore.GetAcceptedQuests(m7PriorRole).Count==0&&CharStore.GetCompletedQuests(m7PriorRole).SequenceEqual(new uint[]{3145})&&!game.Activities.Read().MasterEnabled&&!ModCatalog.CollectionEnabled);
                    int m7PriorLevel=m7PriorRole.Level;ulong m7PriorExp=CharStore.GetExp(m7PriorRole);
                    var m7PriorRaw=JsonNode.Parse(m7PriorRole.StateJson)!.AsObject();
                    var m7PriorReceipts=m7PriorRaw["dungeon_reward_receipts"]?.DeepClone();
                    Need(m7PriorReceipts is JsonObject&&m7PriorRaw["wisdom_map_ready"] is JsonObject{Count:0});
                    bool m7GateMoveActual=m7Actor.Area!=2;
                    if(m7GateMoveActual)Need(Has(await Step("natural-map7-gate",36,Area(2)),23));
                    m7Actor=Current(Capture())??throw new InvalidDataException();
                    Need(m7Actor.Town==38&&m7Actor.Area==2&&m7Actor.Phase=="Town"&&m7OrdinaryOwn(m7Actor,Role(Capture())!));
                    phase="natural-map7-selector";
                    var m7Selector6=await Step("natural-map7-select",15,[]);Need(Reply(m7Selector6,15)&&Has(m7Selector6,27));
                    var m7BeforeEntry=Role(Capture())!;int m7Fatigue=CharStore.GetFatigue(m7BeforeEntry);
                    Need(m7Fatigue>0&&m7BeforeEntry.Level==m7PriorLevel&&CharStore.GetExp(m7BeforeEntry)==m7PriorExp&&CharStore.GetAcceptedQuests(m7BeforeEntry).Count==0);
                    phase="natural-map7-entry";
                    byte[] m7Selection7=new byte[5];BitConverter.GetBytes(7u).CopyTo(m7Selection7,0);
                    var m7Entry7=await Step("natural-map7-enter",16,m7Selection7);m7Actor=Current(Capture())??throw new InvalidDataException();
                    var m7Paid=Role(Capture())!;
                    Need(Reply(m7Entry7,16)&&Has(m7Entry7,29)&&m7OrdinaryOwn(m7Actor,m7Paid)&&m7Actor.Phase=="DungeonSelect"&&m7Actor.DungeonId==7&&m7Actor.DungeonDifficulty==0&&m7Actor.MapId==58576&&m7Actor.SirocoChainQuest==0&&(m7Actor.ActiveDungeonRoute?.Quest??0)==0&&CharStore.GetFatigue(m7Paid)==m7Fatigue-1&&CharStore.GetExp(m7Paid)==m7PriorExp&&m7Bag(m7Paid)==m7Bag(m7BeforeEntry));
                    int m7PaidFatigue=m7Fatigue-1;var m7EntryTime=m7Actor.DungeonEnteredAt;Need(m7EntryTime!=default);
                    uint[] m7Maps=[58576,58577,58578,58579,58580,58581,58582];
                    byte[] m7Xs=[4,3,3,2,1,1,0],m7Ys=[1,1,0,1,1,0,0];
                    int[] m7Counts=[5,8,9,8,6,8,8],m7Visits=[0,1,2,1,3,4,5,6];
                    Need(Packets.DungeonRooms(7).SequenceEqual(m7Maps)&&Packets.DungeonFirstRoom(7)==m7Maps[0]&&m7Counts.Sum()==52);
                    var m7RoomMethod=typeof(GameServer).GetMethod("RoomMonstersFor",BindingFlags.Instance|BindingFlags.NonPublic)??throw new InvalidDataException();
                    var m7Visited=new HashSet<uint>();int m7Kills=0,m7Clears=0;
                    for(int m7Visit=0;m7Visit<m7Visits.Length;m7Visit++){
                        int m7Ix=m7Visits[m7Visit];uint m7Map=m7Maps[m7Ix];bool m7Revisit=!m7Visited.Add(m7Map);
                        phase="natural-map7-room-"+m7Visit;
                        var m7Stable=m7Revisit?Capture():null;
                        if(m7Revisit)Need(m7Actor.LoadedRooms.TryGetValue((m7Xs[m7Ix],m7Ys[m7Ix]),out uint m7OldMap)&&m7OldMap==m7Map);
                        var m7Frames=m7Entry7;
                        if(m7Visit>0){
                            int m7LocalP=m7Visits[m7Visit-1];Need(Math.Abs(m7Xs[m7LocalP]-m7Xs[m7Ix])+Math.Abs(m7Ys[m7LocalP]-m7Ys[m7Ix])==1&&m7Actor.Phase=="Dungeon"&&!m7Actor.SettlementStarted);
                            m7Frames=await Step("natural-map7-move-"+m7Visit,45,OrdinaryRoomMove(m7Xs[m7Ix],m7Ys[m7Ix]));Need(Reply(m7Frames,45)&&Has(m7Frames,29));
                        }
                        m7Actor=Current(Capture())??throw new InvalidDataException();
                        Need(m7Actor.DungeonId==7&&m7Actor.MapId==m7Map&&m7Actor.DungeonEnteredAt==m7EntryTime&&m7Actor.DungeonDifficulty==0&&m7OrdinaryOwn(m7Actor,Role(Capture())!));
                        var m7BaseActors=Packets.BaseRoomMonsters(m7Map);
                        Need(m7BaseActors.Length==m7Counts[m7Ix]&&m7BaseActors.All(m7LocalM=>m7LocalM.Item2!=0&&m7LocalM.Item3==13&&m7LocalM.Item4!=5&&m7LocalM.Item5!=1&&!Packets.IsExtendedFriend(m7Map,m7LocalM.Item1)));
                        Need(m7BaseActors.Count(m7LocalM=>m7LocalM.Item4==3)==(m7Map==58582?1:0));
                        byte[] m7Panel=m7Notice(m7Frames,29);
                        if(m7Revisit){
                            byte[] m7Cached=new byte[16];Array.Copy(Packets.StartMap(m7Map,523124044u),m7Cached,13);m7Cached[15]=byte.MaxValue;
                            Need(m7Panel.SequenceEqual(m7Cached));
                        }else{
                            Need(m7Panel.Length>=23+22*m7BaseActors.Length&&m7Panel[0]==m7Xs[m7Ix]&&m7Panel[1]==m7Ys[m7Ix]&&BinaryPrimitives.ReadUInt32LittleEndian(m7Panel.AsSpan(14))==m7Map&&m7Panel[18]==m7BaseActors.Length);
                            for(int m7LocalI=0;m7LocalI<m7BaseActors.Length;m7LocalI++){
                                int m7LocalOff=19+22*m7LocalI;var m7LocalM=m7BaseActors[m7LocalI];
                                Need(BinaryPrimitives.ReadUInt16LittleEndian(m7Panel.AsSpan(m7LocalOff+6))==m7LocalM.Item1&&BinaryPrimitives.ReadUInt32LittleEndian(m7Panel.AsSpan(m7LocalOff+8))==m7LocalM.Item2&&m7Panel[m7LocalOff+12]==m7LocalM.Item3&&m7Panel[m7LocalOff+13]==m7LocalM.Item4);
                            }
                        }
                        var m7Loaded=await Step("natural-map7-load-"+m7Visit,37,[]);
                        m7Actor=Current(Capture())??throw new InvalidDataException();
                        Need(Reply(m7Loaded,37)&&Has(m7Loaded,30)&&m7Actor.Phase=="Dungeon"&&m7Actor.MapId==m7Map&&m7Actor.DungeonEnteredAt==m7EntryTime&&CharStore.GetFatigue(Role(Capture())!)==m7PaidFatigue);
                        if(m7Revisit){
                            Need(m7Actor.KilledByMap[m7Map].SetEquals(m7BaseActors.Select(m7LocalM=>(uint)m7LocalM.Item1)));m7Exact(m7Stable!,Capture());continue;
                        }
                        var m7LiveActors=((ushort,uint,byte,byte,byte,byte)[])m7RoomMethod.Invoke(game,[m7Actor])!;
                        Need(m7LiveActors.SequenceEqual(m7BaseActors));
                        foreach(var m7Mob in m7LiveActors){
                            var m7Before=Role(Capture())!;Need(m7Actor.Phase=="Dungeon"&&m7Actor.MapId==m7Map&&m7Actor.DungeonEnteredAt==m7EntryTime&&!m7Actor.SettlementStarted&&m7Actor.KilledByMap.GetValueOrDefault(m7Map)?.Contains(m7Mob.Item1)!=true);
                            Need(m7Before.Level<100&&!game.Activities.Read().MasterEnabled&&!StoryEntry.NoCombatExp(7));
                            uint m7ExpectedKill=store.GrowthContractExp(m7Before,checked(Packets.MonsterKillExp(m7Mob.Item3,m7Before.Level,1.0,0)*2u),quest:false);
                            Need(m7ExpectedKill>0);
                            var m7Ground=m7Actor.GroundDrops.ToDictionary(m7LocalX=>m7LocalX.Key,m7LocalX=>m7LocalX.Value);
                            byte[] m7Death=new byte[38];BitConverter.GetBytes((uint)m7Mob.Item1).CopyTo(m7Death,0);
                            var m7Killed=await Step("natural-map7-kill-"+m7Kills,39,m7Death);m7Kills++;
                            m7Actor=Current(Capture())??throw new InvalidDataException();var m7After=Role(Capture())!;
                            byte[] m7Exp=m7Notice(m7Killed,37);
                            Need(Has(m7Killed,38)&&m7Exp.Length>=9&&m7Exp[0]==m7After.Level&&BinaryPrimitives.ReadUInt64LittleEndian(m7Exp.AsSpan(1))==Packets.ClientExperience(m7After.Level,CharStore.GetExp(m7After))&&CharStore.GetExp(m7After)==CharStore.GetExp(m7Before)+m7ExpectedKill&&CharStore.GetFatigue(m7After)==m7PaidFatigue&&CharStore.GetGold(m7After)==CharStore.GetGold(m7Before)&&CharStore.GetCera(m7After)==CharStore.GetCera(m7Before)&&m7Bag(m7After)==m7Bag(m7Before)&&m7Actor.KilledByMap[m7Map].Contains(m7Mob.Item1)&&m7Actor.Kills==m7Kills);
                            Need(m7Ground.All(m7LocalX=>m7Actor.GroundDrops.TryGetValue(m7LocalX.Key,out var m7LocalKeep)&&m7LocalKeep==m7LocalX.Value)&&m7Actor.GroundDrops.Where(m7LocalX=>!m7Ground.ContainsKey(m7LocalX.Key)).All(m7LocalX=>m7LocalX.Value.Count>0&&m7LocalX.Value.Map==m7Map));
                            bool m7Last=m7Kills==52;int m7Ready=m7Killed.Count(m7LocalF=>m7LocalF[0]==0&&Opcode(m7LocalF)==31);m7Clears+=m7Ready;
                            Need(m7Ready==(m7Last?1:0)&&m7Actor.SettlementStarted==m7Last&&!m7Actor.SettlementPublished);
                            if(m7Kills==1||m7Last){
                                var m7ReplayPhysical=Capture();var m7Repeated=await Step("natural-map7-repeat-kill-"+m7Kills,39,m7Death,true);
                                Need(!Has(m7Repeated,31)&&!Has(m7Repeated,34)&&!Has(m7Repeated,35)&&Current(Capture())?.Kills==m7Kills);
                                m7Exact(m7ReplayPhysical,Capture());
                            }
                        }
                        Need(m7Actor.KilledByMap[m7Map].SetEquals(m7BaseActors.Select(m7LocalM=>(uint)m7LocalM.Item1)));
                    }
                    Need(m7Kills==52&&m7Clears==1&&m7Visited.Count==7&&m7Actor.Kills==52&&m7Actor.MapId==58582&&m7Actor.SettlementStarted&&!m7Actor.SettlementPublished);
                    phase="natural-map7-settlement";
                    var m7BeforeClear=Role(Capture())!;
                    Need(m7BeforeClear.Level<100&&!game.Activities.Read().MasterEnabled&&!StoryEntry.NoCombatExp(7)&&!SummerFruit.HasClearElixir(m7BeforeClear,DateTimeOffset.UtcNow)&&m7Actor.AssaultPotionClears==0&&m7Actor.JoannPotionClears==0);
                    uint m7ClearBasis=checked(Packets.ClearExpFor(7,1.0,0)*3u);Need(m7ClearBasis==15036);
                    uint m7ExpectedClear=AdventureRules.ClearReward(m7ClearBasis,m7Actor.Adventure.Level);
                    int m7PremiumRate=(m7Actor.Perks.HasRewardGrade?20:0)+(m7Actor.Perks.BlackDiamond?5:0);
                    m7ExpectedClear=checked((uint)((ulong)m7ExpectedClear*(uint)(100+m7PremiumRate)/100));
                    var m7ClearFrames=await Step("natural-map7-clear",46,new byte[16]);
                    m7Actor=Current(Capture())??throw new InvalidDataException();var m7Settled=Role(Capture())!;
                    Need(Has(m7ClearFrames,34)&&Has(m7ClearFrames,35)&&!Reply(m7ClearFrames,46)&&m7Actor.SettlementPublished&&CharStore.GetFatigue(m7Settled)==m7PaidFatigue&&CharStore.GetGold(m7Settled)==CharStore.GetGold(m7BeforeClear)&&CharStore.GetCera(m7Settled)==CharStore.GetCera(m7BeforeClear)&&m7Bag(m7Settled)==m7Bag(m7BeforeClear));
                    byte[] m7Reward=m7Notice(m7ClearFrames,35);
                    Need(m7Reward.Length>=176&&m7Reward[159]==2&&BinaryPrimitives.ReadUInt32LittleEndian(m7Reward.AsSpan(160))==0);
                    uint m7ClearXp=BinaryPrimitives.ReadUInt32LittleEndian(m7Reward),m7CardGold=BinaryPrimitives.ReadUInt32LittleEndian(m7Reward.AsSpan(164)),m7CardItem=BinaryPrimitives.ReadUInt32LittleEndian(m7Reward.AsSpan(168)),m7CardCount=BinaryPrimitives.ReadUInt32LittleEndian(m7Reward.AsSpan(172));
                    Need(m7ExpectedClear>0&&m7ClearXp==m7ExpectedClear&&CharStore.GetExp(m7Settled)==CharStore.GetExp(m7BeforeClear)+m7ClearXp&&m7CardGold>0&&m7CardItem>0&&m7CardCount==1&&DungeonRewards.OrdinaryCardItem(m7CardItem));
                    var m7ExactSettled=Capture();var m7RepeatedClear=await Step("natural-map7-repeat-clear",46,new byte[16],true);
                    Need(!Has(m7RepeatedClear,34)&&!Has(m7RepeatedClear,35));m7Exact(m7ExactSettled,Capture());
                    phase="natural-map7-return";
                    var m7Returned7=await Step("natural-map7-return",42,[]);var m7Home=Current(Capture())??throw new InvalidDataException();var m7Saved=Role(Capture())!;
                    var m7SavedRaw=JsonNode.Parse(m7Saved.StateJson)!.AsObject();
                    Need(Reply(m7Returned7,42)&&m7OrdinaryOwn(m7Home,m7Saved)&&m7Home.Phase=="Town"&&m7Home.Town==38&&m7Home.Area==2&&CharStore.GetFatigue(m7Saved)==m7PaidFatigue&&CharStore.GetExp(m7Saved)==CharStore.GetExp(m7Settled)&&CharStore.GetExp(m7Saved)>m7PriorExp&&CharStore.GetGold(m7Saved)==CharStore.GetGold(m7Settled)+m7CardGold&&CharStore.GetCera(m7Saved)==CharStore.GetCera(m7Settled)&&m7Held(m7Saved,m7CardItem)==m7Held(m7Settled,m7CardItem)+1&&m7Bag(m7Saved,m7CardItem)==m7Bag(m7Settled,m7CardItem)&&CharStore.GetAcceptedQuests(m7Saved).Count==0&&CharStore.GetCompletedQuests(m7Saved).SequenceEqual(new uint[]{3145}));
                    foreach(var m7Receipt in m7PriorReceipts!.AsObject())Need(JsonNode.DeepEquals(m7SavedRaw["dungeon_reward_receipts"]?[m7Receipt.Key],m7Receipt.Value));
                    var m7Final7=Capture();
                    Need((await Step("natural-map7-reselect-list",7,[],false)).Any(m7LocalF=>m7LocalF[0]==1&&Opcode(m7LocalF)==7)&&Current(Capture())==null);
                    Need(Reply(await Step("natural-map7-reselect-role",4,[0,0],false),4));
                    Need(Current(Capture())?.Selected?.Id==m7Saved.Id);m7Exact(m7Final7,Capture());
                    Need(m7PriorRole.Id==m9Saved.Id&&m7PriorLevel==m9Saved.Level&&m7PriorExp==CharStore.GetExp(m9Saved)&&m7Fatigue==CharStore.GetFatigue(m9Saved));
                    var m8ExpectedPrior=m7Saved;
                    int m8Map7Rounds=1;
                    void m8Observed(string stop){
                        var final=Role(Capture())??throw new InvalidDataException();
                        var live=Current(Capture())??throw new InvalidDataException();
                        Need(m7OrdinaryOwn(live,final)&&live.Phase=="Town"&&live.Town==38&&final.Id==m8ExpectedPrior.Id&&final.Level==m8ExpectedPrior.Level&&CharStore.GetExp(final)==CharStore.GetExp(m8ExpectedPrior)&&CharStore.GetFatigue(final)==CharStore.GetFatigue(m8ExpectedPrior)&&CharStore.GetAcceptedQuests(final).Count==0&&CharStore.GetCompletedQuests(final).SequenceEqual(new uint[]{3145}));
                        bool reached=final.Level>=13;
                        Need((stop=="level-not-reached"&&m8Map7Rounds==2&&!reached)||(stop=="fatigue-exhausted"&&CharStore.GetFatigue(final)==0)||(stop=="map7-entry-refused"&&m8Map7Rounds==1&&!reached)||(stop=="map8-entry-refused"&&reached));
                        File.WriteAllBytes(output,JsonSerializer.SerializeToUtf8Bytes(new{SourceCommit=Next3150Pin,RustCommit=Required("RUST_COMMIT"),ActualNatural3145HandIn=true,ActualMap6=true,ActualMap9=true,ActualMap7=true,Map7Rounds=m8Map7Rounds,ActualMap8=false,ActualFinalLevel=final.Level,FinalExp=CharStore.GetExp(final),FinalFatigue=CharStore.GetFatigue(final),ReachedNatural13=reached,StopReason=stop,NoAcceptedQuest=true,NoAcceleration=true}));
                        Console.WriteLine("CSHARP_NATURAL18_MAP10_PREFIX_OBSERVED map7-rounds="+m8Map7Rounds+" reached-level13="+(reached?1:0)+" stop="+stop+" no-map8=true no-acceleration=true");
                    }
                    if(m8ExpectedPrior.Level<13){
                        if(CharStore.GetFatigue(m8ExpectedPrior)==0){m8Observed("fatigue-exhausted");return;}
                    phase="natural-map7-extra-prior";
                    var m7xPriorPhysical=Capture();var m7xPriorRole=Role(m7xPriorPhysical)??throw new InvalidDataException();
                    var m7xActor=Current(m7xPriorPhysical)??throw new InvalidDataException();
                    bool m7xOrdinaryOwn(GameSession m7xLocalLive,CharRow m7xLocalRow)=>m7xLocalLive.Selected?.Id==m7xLocalRow.Id&&m7xLocalLive.Account==m7xLocalRow.AccountId&&m7xLocalRow.AccountId==account&&m7xLocalRow.Id==m7xPriorRole.Id&&m7xLocalRow.Job==9&&CharStore.GetGrowType(m7xLocalRow)==0&&CharStore.IsTutorialFinished(m7xLocalRow)&&m7xLocalLive.SpecialRunKind==0&&m7xLocalLive.PartyId==0&&m7xLocalLive.AccelerationRun==null&&m7xLocalLive.GrowthRun==null&&m7xLocalLive.ForestRun==null;
                    void m7xExact(Physical m7xLocalA,Physical m7xLocalB)=>Need(m7xLocalA.Revision==m7xLocalB.Revision&&m7xLocalA.Globals==m7xLocalB.Globals&&m7xLocalA.Accounts.SequenceEqual(m7xLocalB.Accounts)&&m7xLocalA.Characters.SequenceEqual(m7xLocalB.Characters)&&m7xLocalA.Documents.SequenceEqual(m7xLocalB.Documents));
                    byte[] m7xPayload(byte[] m7xLocalFrame)=>m7xLocalFrame[15]==1?Wire.ZlibDecompress(m7xLocalFrame[16..]):m7xLocalFrame[16..];
                    byte[] m7xNotice(byte[][] m7xFrames,ushort m7xLocalOp){
                        var m7xLocalGroup=m7xFrames.Where(m7xLocalF=>m7xLocalF[0]==0&&Opcode(m7xLocalF)==m7xLocalOp).ToArray();Need(m7xLocalGroup.Length==1);return m7xPayload(m7xLocalGroup[0]);
                    }
                    string m7xBag(CharRow m7xLocalRow,uint m7xLocalOmit=0)=>JsonSerializer.Serialize(CharStore.GetInventory(m7xLocalRow).Where(m7xLocalX=>m7xLocalOmit==0||m7xLocalX.ItemId!=m7xLocalOmit).GroupBy(m7xLocalX=>m7xLocalX.ItemId).OrderBy(m7xLocalG=>m7xLocalG.Key).Select(m7xLocalG=>new{Item=m7xLocalG.Key,Count=m7xLocalG.Sum(m7xLocalX=>(long)m7xLocalX.Count)}));
                    long m7xHeld(CharRow m7xLocalRow,uint m7xLocalItem)=>CharStore.GetInventory(m7xLocalRow).Where(m7xLocalX=>m7xLocalX.ItemId==m7xLocalItem).Sum(m7xLocalX=>(long)m7xLocalX.Count);
                    Need(m7xOrdinaryOwn(m7xActor,m7xPriorRole)&&m7xPriorRole.Id==m7Saved.Id&&m7xPriorRole.Level>=11&&m7xPriorRole.Level<13&&CharStore.GetFatigue(m7xPriorRole)>0&&m7xActor.Phase=="Town"&&m7xActor.Town==38&&CharStore.GetAcceptedQuests(m7xPriorRole).Count==0&&CharStore.GetCompletedQuests(m7xPriorRole).SequenceEqual(new uint[]{3145})&&!game.Activities.Read().MasterEnabled&&!ModCatalog.CollectionEnabled);
                    int m7xPriorLevel=m7xPriorRole.Level;ulong m7xPriorExp=CharStore.GetExp(m7xPriorRole);
                    var m7xPriorRaw=JsonNode.Parse(m7xPriorRole.StateJson)!.AsObject();
                    var m7xPriorReceipts=m7xPriorRaw["dungeon_reward_receipts"]?.DeepClone();
                    Need(m7xPriorReceipts is JsonObject&&m7xPriorRaw["wisdom_map_ready"] is JsonObject{Count:0});
                    bool m7xGateMoveActual=m7xActor.Area!=2;
                    if(m7xGateMoveActual)Need(Has(await Step("natural-map7-extra-gate",36,Area(2)),23));
                    m7xActor=Current(Capture())??throw new InvalidDataException();
                    Need(m7xActor.Town==38&&m7xActor.Area==2&&m7xActor.Phase=="Town"&&m7xOrdinaryOwn(m7xActor,Role(Capture())!));
                    phase="natural-map7-extra-selector";
                    var m7xSelector6=await Step("natural-map7-extra-select",15,[]);Need(Reply(m7xSelector6,15)&&Has(m7xSelector6,27));
                    var m7xBeforeEntry=Role(Capture())!;int m7xFatigue=CharStore.GetFatigue(m7xBeforeEntry);
                    Need(m7xFatigue>0&&m7xBeforeEntry.Level==m7xPriorLevel&&CharStore.GetExp(m7xBeforeEntry)==m7xPriorExp&&CharStore.GetAcceptedQuests(m7xBeforeEntry).Count==0);
                    phase="natural-map7-extra-entry";
                    byte[] m7xSelection7=new byte[5];BitConverter.GetBytes(7u).CopyTo(m7xSelection7,0);
                    var m7xBeforeEntryPhysical=Capture();
                    var m7xEntry7=await Step("natural-map7-extra-enter",16,m7xSelection7);m7xActor=Current(Capture())??throw new InvalidDataException();
                    if(!Reply(m7xEntry7,16)){
                        var denied7=m7xEntry7.Where(f=>f[0]==1&&Opcode(f)==16).ToArray();
                        Need(denied7.Length==1&&m7xPayload(denied7[0]).SequenceEqual(new byte[]{0,20,0})&&!Has(m7xEntry7,29)&&m7xActor.Phase=="Town"&&m7xOrdinaryOwn(m7xActor,Role(Capture())!));
                        m7xExact(m7xBeforeEntryPhysical,Capture());m8Observed("map7-entry-refused");return;
                    }
                    var m7xPaid=Role(Capture())!;
                    Need(Reply(m7xEntry7,16)&&Has(m7xEntry7,29)&&m7xOrdinaryOwn(m7xActor,m7xPaid)&&m7xActor.Phase=="DungeonSelect"&&m7xActor.DungeonId==7&&m7xActor.DungeonDifficulty==0&&m7xActor.MapId==58576&&m7xActor.SirocoChainQuest==0&&(m7xActor.ActiveDungeonRoute?.Quest??0)==0&&CharStore.GetFatigue(m7xPaid)==m7xFatigue-1&&CharStore.GetExp(m7xPaid)==m7xPriorExp&&m7xBag(m7xPaid)==m7xBag(m7xBeforeEntry));
                    int m7xPaidFatigue=m7xFatigue-1;var m7xEntryTime=m7xActor.DungeonEnteredAt;Need(m7xEntryTime!=default);
                    uint[] m7xMaps=[58576,58577,58578,58579,58580,58581,58582];
                    byte[] m7xXs=[4,3,3,2,1,1,0],m7xYs=[1,1,0,1,1,0,0];
                    int[] m7xCounts=[5,8,9,8,6,8,8],m7xVisits=[0,1,2,1,3,4,5,6];
                    Need(Packets.DungeonRooms(7).SequenceEqual(m7xMaps)&&Packets.DungeonFirstRoom(7)==m7xMaps[0]&&m7xCounts.Sum()==52);
                    var m7xRoomMethod=typeof(GameServer).GetMethod("RoomMonstersFor",BindingFlags.Instance|BindingFlags.NonPublic)??throw new InvalidDataException();
                    var m7xVisited=new HashSet<uint>();int m7xKills=0,m7xClears=0;
                    for(int m7xVisit=0;m7xVisit<m7xVisits.Length;m7xVisit++){
                        int m7xIx=m7xVisits[m7xVisit];uint m7xMap=m7xMaps[m7xIx];bool m7xRevisit=!m7xVisited.Add(m7xMap);
                        phase="natural-map7-extra-room-"+m7xVisit;
                        var m7xStable=m7xRevisit?Capture():null;
                        if(m7xRevisit)Need(m7xActor.LoadedRooms.TryGetValue((m7xXs[m7xIx],m7xYs[m7xIx]),out uint m7xOldMap)&&m7xOldMap==m7xMap);
                        var m7xFrames=m7xEntry7;
                        if(m7xVisit>0){
                            int m7xLocalP=m7xVisits[m7xVisit-1];Need(Math.Abs(m7xXs[m7xLocalP]-m7xXs[m7xIx])+Math.Abs(m7xYs[m7xLocalP]-m7xYs[m7xIx])==1&&m7xActor.Phase=="Dungeon"&&!m7xActor.SettlementStarted);
                            m7xFrames=await Step("natural-map7-extra-move-"+m7xVisit,45,OrdinaryRoomMove(m7xXs[m7xIx],m7xYs[m7xIx]));Need(Reply(m7xFrames,45)&&Has(m7xFrames,29));
                        }
                        m7xActor=Current(Capture())??throw new InvalidDataException();
                        Need(m7xActor.DungeonId==7&&m7xActor.MapId==m7xMap&&m7xActor.DungeonEnteredAt==m7xEntryTime&&m7xActor.DungeonDifficulty==0&&m7xOrdinaryOwn(m7xActor,Role(Capture())!));
                        var m7xBaseActors=Packets.BaseRoomMonsters(m7xMap);
                        Need(m7xBaseActors.Length==m7xCounts[m7xIx]&&m7xBaseActors.All(m7xLocalM=>m7xLocalM.Item2!=0&&m7xLocalM.Item3==13&&m7xLocalM.Item4!=5&&m7xLocalM.Item5!=1&&!Packets.IsExtendedFriend(m7xMap,m7xLocalM.Item1)));
                        Need(m7xBaseActors.Count(m7xLocalM=>m7xLocalM.Item4==3)==(m7xMap==58582?1:0));
                        byte[] m7xPanel=m7xNotice(m7xFrames,29);
                        if(m7xRevisit){
                            byte[] m7xCached=new byte[16];Array.Copy(Packets.StartMap(m7xMap,523124044u),m7xCached,13);m7xCached[15]=byte.MaxValue;
                            Need(m7xPanel.SequenceEqual(m7xCached));
                        }else{
                            Need(m7xPanel.Length>=23+22*m7xBaseActors.Length&&m7xPanel[0]==m7xXs[m7xIx]&&m7xPanel[1]==m7xYs[m7xIx]&&BinaryPrimitives.ReadUInt32LittleEndian(m7xPanel.AsSpan(14))==m7xMap&&m7xPanel[18]==m7xBaseActors.Length);
                            for(int m7xLocalI=0;m7xLocalI<m7xBaseActors.Length;m7xLocalI++){
                                int m7xLocalOff=19+22*m7xLocalI;var m7xLocalM=m7xBaseActors[m7xLocalI];
                                Need(BinaryPrimitives.ReadUInt16LittleEndian(m7xPanel.AsSpan(m7xLocalOff+6))==m7xLocalM.Item1&&BinaryPrimitives.ReadUInt32LittleEndian(m7xPanel.AsSpan(m7xLocalOff+8))==m7xLocalM.Item2&&m7xPanel[m7xLocalOff+12]==m7xLocalM.Item3&&m7xPanel[m7xLocalOff+13]==m7xLocalM.Item4);
                            }
                        }
                        var m7xLoaded=await Step("natural-map7-extra-load-"+m7xVisit,37,[]);
                        m7xActor=Current(Capture())??throw new InvalidDataException();
                        Need(Reply(m7xLoaded,37)&&Has(m7xLoaded,30)&&m7xActor.Phase=="Dungeon"&&m7xActor.MapId==m7xMap&&m7xActor.DungeonEnteredAt==m7xEntryTime&&CharStore.GetFatigue(Role(Capture())!)==m7xPaidFatigue);
                        if(m7xRevisit){
                            Need(m7xActor.KilledByMap[m7xMap].SetEquals(m7xBaseActors.Select(m7xLocalM=>(uint)m7xLocalM.Item1)));m7xExact(m7xStable!,Capture());continue;
                        }
                        var m7xLiveActors=((ushort,uint,byte,byte,byte,byte)[])m7xRoomMethod.Invoke(game,[m7xActor])!;
                        Need(m7xLiveActors.SequenceEqual(m7xBaseActors));
                        foreach(var m7xMob in m7xLiveActors){
                            var m7xBefore=Role(Capture())!;Need(m7xActor.Phase=="Dungeon"&&m7xActor.MapId==m7xMap&&m7xActor.DungeonEnteredAt==m7xEntryTime&&!m7xActor.SettlementStarted&&m7xActor.KilledByMap.GetValueOrDefault(m7xMap)?.Contains(m7xMob.Item1)!=true);
                            Need(m7xBefore.Level<100&&!game.Activities.Read().MasterEnabled&&!StoryEntry.NoCombatExp(7));
                            uint m7xExpectedKill=store.GrowthContractExp(m7xBefore,checked(Packets.MonsterKillExp(m7xMob.Item3,m7xBefore.Level,1.0,0)*2u),quest:false);
                            Need(m7xExpectedKill>0);
                            var m7xGround=m7xActor.GroundDrops.ToDictionary(m7xLocalX=>m7xLocalX.Key,m7xLocalX=>m7xLocalX.Value);
                            byte[] m7xDeath=new byte[38];BitConverter.GetBytes((uint)m7xMob.Item1).CopyTo(m7xDeath,0);
                            var m7xKilled=await Step("natural-map7-extra-kill-"+m7xKills,39,m7xDeath);m7xKills++;
                            m7xActor=Current(Capture())??throw new InvalidDataException();var m7xAfter=Role(Capture())!;
                            byte[] m7xExp=m7xNotice(m7xKilled,37);
                            Need(Has(m7xKilled,38)&&m7xExp.Length>=9&&m7xExp[0]==m7xAfter.Level&&BinaryPrimitives.ReadUInt64LittleEndian(m7xExp.AsSpan(1))==Packets.ClientExperience(m7xAfter.Level,CharStore.GetExp(m7xAfter))&&CharStore.GetExp(m7xAfter)==CharStore.GetExp(m7xBefore)+m7xExpectedKill&&CharStore.GetFatigue(m7xAfter)==m7xPaidFatigue&&CharStore.GetGold(m7xAfter)==CharStore.GetGold(m7xBefore)&&CharStore.GetCera(m7xAfter)==CharStore.GetCera(m7xBefore)&&m7xBag(m7xAfter)==m7xBag(m7xBefore)&&m7xActor.KilledByMap[m7xMap].Contains(m7xMob.Item1)&&m7xActor.Kills==m7xKills);
                            Need(m7xGround.All(m7xLocalX=>m7xActor.GroundDrops.TryGetValue(m7xLocalX.Key,out var m7xLocalKeep)&&m7xLocalKeep==m7xLocalX.Value)&&m7xActor.GroundDrops.Where(m7xLocalX=>!m7xGround.ContainsKey(m7xLocalX.Key)).All(m7xLocalX=>m7xLocalX.Value.Count>0&&m7xLocalX.Value.Map==m7xMap));
                            bool m7xLast=m7xKills==52;int m7xReady=m7xKilled.Count(m7xLocalF=>m7xLocalF[0]==0&&Opcode(m7xLocalF)==31);m7xClears+=m7xReady;
                            Need(m7xReady==(m7xLast?1:0)&&m7xActor.SettlementStarted==m7xLast&&!m7xActor.SettlementPublished);
                            if(m7xKills==1||m7xLast){
                                var m7xReplayPhysical=Capture();var m7xRepeated=await Step("natural-map7-extra-repeat-kill-"+m7xKills,39,m7xDeath,true);
                                Need(!Has(m7xRepeated,31)&&!Has(m7xRepeated,34)&&!Has(m7xRepeated,35)&&Current(Capture())?.Kills==m7xKills);
                                m7xExact(m7xReplayPhysical,Capture());
                            }
                        }
                        Need(m7xActor.KilledByMap[m7xMap].SetEquals(m7xBaseActors.Select(m7xLocalM=>(uint)m7xLocalM.Item1)));
                    }
                    Need(m7xKills==52&&m7xClears==1&&m7xVisited.Count==7&&m7xActor.Kills==52&&m7xActor.MapId==58582&&m7xActor.SettlementStarted&&!m7xActor.SettlementPublished);
                    phase="natural-map7-extra-settlement";
                    var m7xBeforeClear=Role(Capture())!;
                    Need(m7xBeforeClear.Level<100&&!game.Activities.Read().MasterEnabled&&!StoryEntry.NoCombatExp(7)&&!SummerFruit.HasClearElixir(m7xBeforeClear,DateTimeOffset.UtcNow)&&m7xActor.AssaultPotionClears==0&&m7xActor.JoannPotionClears==0);
                    uint m7xClearBasis=checked(Packets.ClearExpFor(7,1.0,0)*3u);Need(m7xClearBasis==15036);
                    uint m7xExpectedClear=AdventureRules.ClearReward(m7xClearBasis,m7xActor.Adventure.Level);
                    int m7xPremiumRate=(m7xActor.Perks.HasRewardGrade?20:0)+(m7xActor.Perks.BlackDiamond?5:0);
                    m7xExpectedClear=checked((uint)((ulong)m7xExpectedClear*(uint)(100+m7xPremiumRate)/100));
                    var m7xClearFrames=await Step("natural-map7-extra-clear",46,new byte[16]);
                    m7xActor=Current(Capture())??throw new InvalidDataException();var m7xSettled=Role(Capture())!;
                    Need(Has(m7xClearFrames,34)&&Has(m7xClearFrames,35)&&!Reply(m7xClearFrames,46)&&m7xActor.SettlementPublished&&CharStore.GetFatigue(m7xSettled)==m7xPaidFatigue&&CharStore.GetGold(m7xSettled)==CharStore.GetGold(m7xBeforeClear)&&CharStore.GetCera(m7xSettled)==CharStore.GetCera(m7xBeforeClear)&&m7xBag(m7xSettled)==m7xBag(m7xBeforeClear));
                    byte[] m7xReward=m7xNotice(m7xClearFrames,35);
                    Need(m7xReward.Length>=176&&m7xReward[159]==2&&BinaryPrimitives.ReadUInt32LittleEndian(m7xReward.AsSpan(160))==0);
                    uint m7xClearXp=BinaryPrimitives.ReadUInt32LittleEndian(m7xReward),m7xCardGold=BinaryPrimitives.ReadUInt32LittleEndian(m7xReward.AsSpan(164)),m7xCardItem=BinaryPrimitives.ReadUInt32LittleEndian(m7xReward.AsSpan(168)),m7xCardCount=BinaryPrimitives.ReadUInt32LittleEndian(m7xReward.AsSpan(172));
                    Need(m7xExpectedClear>0&&m7xClearXp==m7xExpectedClear&&CharStore.GetExp(m7xSettled)==CharStore.GetExp(m7xBeforeClear)+m7xClearXp&&m7xCardGold>0&&m7xCardItem>0&&m7xCardCount==1&&DungeonRewards.OrdinaryCardItem(m7xCardItem));
                    var m7xExactSettled=Capture();var m7xRepeatedClear=await Step("natural-map7-extra-repeat-clear",46,new byte[16],true);
                    Need(!Has(m7xRepeatedClear,34)&&!Has(m7xRepeatedClear,35));m7xExact(m7xExactSettled,Capture());
                    phase="natural-map7-extra-return";
                    var m7xReturned7=await Step("natural-map7-extra-return",42,[]);var m7xHome=Current(Capture())??throw new InvalidDataException();var m7xSaved=Role(Capture())!;
                    var m7xSavedRaw=JsonNode.Parse(m7xSaved.StateJson)!.AsObject();
                    Need(Reply(m7xReturned7,42)&&m7xOrdinaryOwn(m7xHome,m7xSaved)&&m7xHome.Phase=="Town"&&m7xHome.Town==38&&m7xHome.Area==2&&CharStore.GetFatigue(m7xSaved)==m7xPaidFatigue&&CharStore.GetExp(m7xSaved)==CharStore.GetExp(m7xSettled)&&CharStore.GetExp(m7xSaved)>m7xPriorExp&&CharStore.GetGold(m7xSaved)==CharStore.GetGold(m7xSettled)+m7xCardGold&&CharStore.GetCera(m7xSaved)==CharStore.GetCera(m7xSettled)&&m7xHeld(m7xSaved,m7xCardItem)==m7xHeld(m7xSettled,m7xCardItem)+1&&m7xBag(m7xSaved,m7xCardItem)==m7xBag(m7xSettled,m7xCardItem)&&CharStore.GetAcceptedQuests(m7xSaved).Count==0&&CharStore.GetCompletedQuests(m7xSaved).SequenceEqual(new uint[]{3145}));
                    foreach(var m7xReceipt in m7xPriorReceipts!.AsObject())Need(JsonNode.DeepEquals(m7xSavedRaw["dungeon_reward_receipts"]?[m7xReceipt.Key],m7xReceipt.Value));
                    var m7xFinal7=Capture();
                    Need((await Step("natural-map7-extra-reselect-list",7,[],false)).Any(m7xLocalF=>m7xLocalF[0]==1&&Opcode(m7xLocalF)==7)&&Current(Capture())==null);
                    Need(Reply(await Step("natural-map7-extra-reselect-role",4,[0,0],false),4));
                    Need(Current(Capture())?.Selected?.Id==m7xSaved.Id);m7xExact(m7xFinal7,Capture());
                        Need(m7xPriorRole.Id==m7Saved.Id&&m7xPriorLevel==m7Saved.Level&&m7xPriorExp==CharStore.GetExp(m7Saved)&&m7xFatigue==CharStore.GetFatigue(m7Saved));
                        m8ExpectedPrior=m7xSaved;m8Map7Rounds=2;
                    }
                    if(m8ExpectedPrior.Level<13){m8Observed("level-not-reached");return;}
                    if(CharStore.GetFatigue(m8ExpectedPrior)==0){m8Observed("fatigue-exhausted");return;}
                    phase="natural-map8-prior";
                    var m8PriorPhysical=Capture();var m8PriorRole=Role(m8PriorPhysical)??throw new InvalidDataException();
                    var m8Actor=Current(m8PriorPhysical)??throw new InvalidDataException();
                    bool m8OrdinaryOwn(GameSession m8LocalLive,CharRow m8LocalRow)=>m8LocalLive.Selected?.Id==m8LocalRow.Id&&m8LocalLive.Account==m8LocalRow.AccountId&&m8LocalRow.AccountId==account&&m8LocalRow.Id==m8PriorRole.Id&&m8LocalRow.Job==9&&CharStore.GetGrowType(m8LocalRow)==0&&CharStore.IsTutorialFinished(m8LocalRow)&&m8LocalLive.SpecialRunKind==0&&m8LocalLive.PartyId==0&&m8LocalLive.AccelerationRun==null&&m8LocalLive.GrowthRun==null&&m8LocalLive.ForestRun==null;
                    void m8Exact(Physical m8LocalA,Physical m8LocalB)=>Need(m8LocalA.Revision==m8LocalB.Revision&&m8LocalA.Globals==m8LocalB.Globals&&m8LocalA.Accounts.SequenceEqual(m8LocalB.Accounts)&&m8LocalA.Characters.SequenceEqual(m8LocalB.Characters)&&m8LocalA.Documents.SequenceEqual(m8LocalB.Documents));
                    byte[] m8Payload(byte[] m8LocalFrame)=>m8LocalFrame[15]==1?Wire.ZlibDecompress(m8LocalFrame[16..]):m8LocalFrame[16..];
                    byte[] m8Notice(byte[][] m8Frames,ushort m8LocalOp){
                        var m8LocalGroup=m8Frames.Where(m8LocalF=>m8LocalF[0]==0&&Opcode(m8LocalF)==m8LocalOp).ToArray();Need(m8LocalGroup.Length==1);return m8Payload(m8LocalGroup[0]);
                    }
                    string m8Bag(CharRow m8LocalRow,uint m8LocalOmit=0)=>JsonSerializer.Serialize(CharStore.GetInventory(m8LocalRow).Where(m8LocalX=>m8LocalOmit==0||m8LocalX.ItemId!=m8LocalOmit).GroupBy(m8LocalX=>m8LocalX.ItemId).OrderBy(m8LocalG=>m8LocalG.Key).Select(m8LocalG=>new{Item=m8LocalG.Key,Count=m8LocalG.Sum(m8LocalX=>(long)m8LocalX.Count)}));
                    long m8Held(CharRow m8LocalRow,uint m8LocalItem)=>CharStore.GetInventory(m8LocalRow).Where(m8LocalX=>m8LocalX.ItemId==m8LocalItem).Sum(m8LocalX=>(long)m8LocalX.Count);
                    Need(m8OrdinaryOwn(m8Actor,m8PriorRole)&&m8PriorRole.Id==m8ExpectedPrior.Id&&m8PriorRole.Level>=13&&CharStore.GetFatigue(m8PriorRole)>0&&m8Actor.Phase=="Town"&&m8Actor.Town==38&&CharStore.GetAcceptedQuests(m8PriorRole).Count==0&&CharStore.GetCompletedQuests(m8PriorRole).SequenceEqual(new uint[]{3145})&&!game.Activities.Read().MasterEnabled&&!ModCatalog.CollectionEnabled);
                    int m8PriorLevel=m8PriorRole.Level;ulong m8PriorExp=CharStore.GetExp(m8PriorRole);
                    var m8PriorRaw=JsonNode.Parse(m8PriorRole.StateJson)!.AsObject();
                    var m8PriorReceipts=m8PriorRaw["dungeon_reward_receipts"]?.DeepClone();
                    Need(m8PriorReceipts is JsonObject&&m8PriorRaw["wisdom_map_ready"] is JsonObject{Count:0});
                    bool m8GateMoveActual=m8Actor.Area!=2;
                    if(m8GateMoveActual)Need(Has(await Step("natural-map8-gate",36,Area(2)),23));
                    m8Actor=Current(Capture())??throw new InvalidDataException();
                    Need(m8Actor.Town==38&&m8Actor.Area==2&&m8Actor.Phase=="Town"&&m8OrdinaryOwn(m8Actor,Role(Capture())!));
                    phase="natural-map8-selector";
                    var m8Selector6=await Step("natural-map8-select",15,[]);Need(Reply(m8Selector6,15)&&Has(m8Selector6,27));
                    var m8BeforeEntry=Role(Capture())!;int m8Fatigue=CharStore.GetFatigue(m8BeforeEntry);
                    Need(m8Fatigue>0&&m8BeforeEntry.Level==m8PriorLevel&&CharStore.GetExp(m8BeforeEntry)==m8PriorExp&&CharStore.GetAcceptedQuests(m8BeforeEntry).Count==0);
                    phase="natural-map8-entry";
                    byte[] m8Selection8=new byte[5];BitConverter.GetBytes(8u).CopyTo(m8Selection8,0);
                    var m8BeforeEntryPhysical=Capture();
                    var m8Entry8=await Step("natural-map8-enter",16,m8Selection8);m8Actor=Current(Capture())??throw new InvalidDataException();
                    if(!Reply(m8Entry8,16)){
                        var denied8=m8Entry8.Where(f=>f[0]==1&&Opcode(f)==16).ToArray();
                        Need(denied8.Length==1&&m8Payload(denied8[0]).SequenceEqual(new byte[]{0,20,0})&&!Has(m8Entry8,29)&&m8Actor.Phase=="Town"&&m8OrdinaryOwn(m8Actor,Role(Capture())!));
                        m8Exact(m8BeforeEntryPhysical,Capture());m8Observed("map8-entry-refused");return;
                    }
                    var m8Paid=Role(Capture())!;
                    Need(Reply(m8Entry8,16)&&Has(m8Entry8,29)&&m8OrdinaryOwn(m8Actor,m8Paid)&&m8Actor.Phase=="DungeonSelect"&&m8Actor.DungeonId==8&&m8Actor.DungeonDifficulty==0&&m8Actor.MapId==58583&&m8Actor.SirocoChainQuest==0&&(m8Actor.ActiveDungeonRoute?.Quest??0)==0&&CharStore.GetFatigue(m8Paid)==m8Fatigue-1&&CharStore.GetExp(m8Paid)==m8PriorExp&&m8Bag(m8Paid)==m8Bag(m8BeforeEntry));
                    int m8PaidFatigue=m8Fatigue-1;var m8EntryTime=m8Actor.DungeonEnteredAt;Need(m8EntryTime!=default);
                    uint[] m8Maps=[58583,58584,58585,58586,58587,58588,58589];
                    byte[] m8Xs=[0,1,1,2,3,3,2],m8Ys=[1,1,0,1,1,0,0];
                    int[] m8Counts=[6,7,8,10,8,5,17],m8Visits=[0,1,2,1,3,4,5,6];
                    Need(Packets.DungeonRooms(8).SequenceEqual(m8Maps)&&Packets.DungeonFirstRoom(8)==m8Maps[0]&&m8Counts.Sum()==61);
                    var m8RoomMethod=typeof(GameServer).GetMethod("RoomMonstersFor",BindingFlags.Instance|BindingFlags.NonPublic)??throw new InvalidDataException();
                    var m8Visited=new HashSet<uint>();int m8Kills=0,m8Clears=0;
                    for(int m8Visit=0;m8Visit<m8Visits.Length;m8Visit++){
                        int m8Ix=m8Visits[m8Visit];uint m8Map=m8Maps[m8Ix];bool m8Revisit=!m8Visited.Add(m8Map);
                        phase="natural-map8-room-"+m8Visit;
                        var m8Stable=m8Revisit?Capture():null;
                        if(m8Revisit)Need(m8Actor.LoadedRooms.TryGetValue((m8Xs[m8Ix],m8Ys[m8Ix]),out uint m8OldMap)&&m8OldMap==m8Map);
                        var m8Frames=m8Entry8;
                        if(m8Visit>0){
                            int m8LocalP=m8Visits[m8Visit-1];Need(Math.Abs(m8Xs[m8LocalP]-m8Xs[m8Ix])+Math.Abs(m8Ys[m8LocalP]-m8Ys[m8Ix])==1&&m8Actor.Phase=="Dungeon"&&!m8Actor.SettlementStarted);
                            m8Frames=await Step("natural-map8-move-"+m8Visit,45,OrdinaryRoomMove(m8Xs[m8Ix],m8Ys[m8Ix]));Need(Reply(m8Frames,45)&&Has(m8Frames,29));
                        }
                        m8Actor=Current(Capture())??throw new InvalidDataException();
                        Need(m8Actor.DungeonId==8&&m8Actor.MapId==m8Map&&m8Actor.DungeonEnteredAt==m8EntryTime&&m8Actor.DungeonDifficulty==0&&m8OrdinaryOwn(m8Actor,Role(Capture())!));
                        var m8BaseActors=Packets.BaseRoomMonsters(m8Map);
                        Need(m8BaseActors.Length==m8Counts[m8Ix]&&m8BaseActors.All(m8LocalM=>m8LocalM.Item2!=0&&m8LocalM.Item3==15&&m8LocalM.Item4!=5&&m8LocalM.Item5!=1&&!Packets.IsExtendedFriend(m8Map,m8LocalM.Item1)));
                        Need(m8BaseActors.Count(m8LocalM=>m8LocalM.Item4==3)==(m8Map==58589?1:0));
                        byte[] m8Panel=m8Notice(m8Frames,29);
                        if(m8Revisit){
                            byte[] m8Cached=new byte[16];Array.Copy(Packets.StartMap(m8Map,523124044u),m8Cached,13);m8Cached[15]=byte.MaxValue;
                            Need(m8Panel.SequenceEqual(m8Cached));
                        }else{
                            Need(m8Panel.Length>=23+22*m8BaseActors.Length&&m8Panel[0]==m8Xs[m8Ix]&&m8Panel[1]==m8Ys[m8Ix]&&BinaryPrimitives.ReadUInt32LittleEndian(m8Panel.AsSpan(14))==m8Map&&m8Panel[18]==m8BaseActors.Length);
                            for(int m8LocalI=0;m8LocalI<m8BaseActors.Length;m8LocalI++){
                                int m8LocalOff=19+22*m8LocalI;var m8LocalM=m8BaseActors[m8LocalI];
                                Need(BinaryPrimitives.ReadUInt16LittleEndian(m8Panel.AsSpan(m8LocalOff+6))==m8LocalM.Item1&&BinaryPrimitives.ReadUInt32LittleEndian(m8Panel.AsSpan(m8LocalOff+8))==m8LocalM.Item2&&m8Panel[m8LocalOff+12]==m8LocalM.Item3&&m8Panel[m8LocalOff+13]==m8LocalM.Item4);
                            }
                        }
                        var m8Loaded=await Step("natural-map8-load-"+m8Visit,37,[]);
                        m8Actor=Current(Capture())??throw new InvalidDataException();
                        Need(Reply(m8Loaded,37)&&Has(m8Loaded,30)&&m8Actor.Phase=="Dungeon"&&m8Actor.MapId==m8Map&&m8Actor.DungeonEnteredAt==m8EntryTime&&CharStore.GetFatigue(Role(Capture())!)==m8PaidFatigue);
                        if(m8Revisit){
                            Need(m8Actor.KilledByMap[m8Map].SetEquals(m8BaseActors.Select(m8LocalM=>(uint)m8LocalM.Item1)));m8Exact(m8Stable!,Capture());continue;
                        }
                        var m8LiveActors=((ushort,uint,byte,byte,byte,byte)[])m8RoomMethod.Invoke(game,[m8Actor])!;
                        Need(m8LiveActors.SequenceEqual(m8BaseActors));
                        foreach(var m8Mob in m8LiveActors){
                            var m8Before=Role(Capture())!;Need(m8Actor.Phase=="Dungeon"&&m8Actor.MapId==m8Map&&m8Actor.DungeonEnteredAt==m8EntryTime&&!m8Actor.SettlementStarted&&m8Actor.KilledByMap.GetValueOrDefault(m8Map)?.Contains(m8Mob.Item1)!=true);
                            Need(m8Before.Level<100&&!game.Activities.Read().MasterEnabled&&!StoryEntry.NoCombatExp(8));
                            uint m8ExpectedKill=store.GrowthContractExp(m8Before,checked(Packets.MonsterKillExp(m8Mob.Item3,m8Before.Level,1.0,0)*2u),quest:false);
                            Need(m8ExpectedKill>0);
                            var m8Ground=m8Actor.GroundDrops.ToDictionary(m8LocalX=>m8LocalX.Key,m8LocalX=>m8LocalX.Value);
                            byte[] m8Death=new byte[38];BitConverter.GetBytes((uint)m8Mob.Item1).CopyTo(m8Death,0);
                            var m8Killed=await Step("natural-map8-kill-"+m8Kills,39,m8Death);m8Kills++;
                            m8Actor=Current(Capture())??throw new InvalidDataException();var m8After=Role(Capture())!;
                            byte[] m8Exp=m8Notice(m8Killed,37);
                            Need(Has(m8Killed,38)&&m8Exp.Length>=9&&m8Exp[0]==m8After.Level&&BinaryPrimitives.ReadUInt64LittleEndian(m8Exp.AsSpan(1))==Packets.ClientExperience(m8After.Level,CharStore.GetExp(m8After))&&CharStore.GetExp(m8After)==CharStore.GetExp(m8Before)+m8ExpectedKill&&CharStore.GetFatigue(m8After)==m8PaidFatigue&&CharStore.GetGold(m8After)==CharStore.GetGold(m8Before)&&CharStore.GetCera(m8After)==CharStore.GetCera(m8Before)&&m8Bag(m8After)==m8Bag(m8Before)&&m8Actor.KilledByMap[m8Map].Contains(m8Mob.Item1)&&m8Actor.Kills==m8Kills);
                            Need(m8Ground.All(m8LocalX=>m8Actor.GroundDrops.TryGetValue(m8LocalX.Key,out var m8LocalKeep)&&m8LocalKeep==m8LocalX.Value)&&m8Actor.GroundDrops.Where(m8LocalX=>!m8Ground.ContainsKey(m8LocalX.Key)).All(m8LocalX=>m8LocalX.Value.Count>0&&m8LocalX.Value.Map==m8Map));
                            bool m8Last=m8Kills==61;int m8Ready=m8Killed.Count(m8LocalF=>m8LocalF[0]==0&&Opcode(m8LocalF)==31);m8Clears+=m8Ready;
                            Need(m8Ready==(m8Last?1:0)&&m8Actor.SettlementStarted==m8Last&&!m8Actor.SettlementPublished);
                            if(m8Kills==1||m8Last){
                                var m8ReplayPhysical=Capture();var m8Repeated=await Step("natural-map8-repeat-kill-"+m8Kills,39,m8Death,true);
                                Need(!Has(m8Repeated,31)&&!Has(m8Repeated,34)&&!Has(m8Repeated,35)&&Current(Capture())?.Kills==m8Kills);
                                m8Exact(m8ReplayPhysical,Capture());
                            }
                        }
                        Need(m8Actor.KilledByMap[m8Map].SetEquals(m8BaseActors.Select(m8LocalM=>(uint)m8LocalM.Item1)));
                    }
                    Need(m8Kills==61&&m8Clears==1&&m8Visited.Count==7&&m8Actor.Kills==61&&m8Actor.MapId==58589&&m8Actor.SettlementStarted&&!m8Actor.SettlementPublished);
                    phase="natural-map8-settlement";
                    var m8BeforeClear=Role(Capture())!;
                    Need(m8BeforeClear.Level<100&&!game.Activities.Read().MasterEnabled&&!StoryEntry.NoCombatExp(8)&&!SummerFruit.HasClearElixir(m8BeforeClear,DateTimeOffset.UtcNow)&&m8Actor.AssaultPotionClears==0&&m8Actor.JoannPotionClears==0);
                    uint m8ClearBasis=checked(Packets.ClearExpFor(8,1.0,0)*3u);Need(m8ClearBasis==22536);
                    uint m8ExpectedClear=AdventureRules.ClearReward(m8ClearBasis,m8Actor.Adventure.Level);
                    int m8PremiumRate=(m8Actor.Perks.HasRewardGrade?20:0)+(m8Actor.Perks.BlackDiamond?5:0);
                    m8ExpectedClear=checked((uint)((ulong)m8ExpectedClear*(uint)(100+m8PremiumRate)/100));
                    var m8ClearFrames=await Step("natural-map8-clear",46,new byte[16]);
                    m8Actor=Current(Capture())??throw new InvalidDataException();var m8Settled=Role(Capture())!;
                    Need(Has(m8ClearFrames,34)&&Has(m8ClearFrames,35)&&!Reply(m8ClearFrames,46)&&m8Actor.SettlementPublished&&CharStore.GetFatigue(m8Settled)==m8PaidFatigue&&CharStore.GetGold(m8Settled)==CharStore.GetGold(m8BeforeClear)&&CharStore.GetCera(m8Settled)==CharStore.GetCera(m8BeforeClear)&&m8Bag(m8Settled)==m8Bag(m8BeforeClear));
                    byte[] m8Reward=m8Notice(m8ClearFrames,35);
                    Need(m8Reward.Length>=176&&m8Reward[159]==2&&BinaryPrimitives.ReadUInt32LittleEndian(m8Reward.AsSpan(160))==0);
                    uint m8ClearXp=BinaryPrimitives.ReadUInt32LittleEndian(m8Reward),m8CardGold=BinaryPrimitives.ReadUInt32LittleEndian(m8Reward.AsSpan(164)),m8CardItem=BinaryPrimitives.ReadUInt32LittleEndian(m8Reward.AsSpan(168)),m8CardCount=BinaryPrimitives.ReadUInt32LittleEndian(m8Reward.AsSpan(172));
                    Need(m8ExpectedClear>0&&m8ClearXp==m8ExpectedClear&&CharStore.GetExp(m8Settled)==CharStore.GetExp(m8BeforeClear)+m8ClearXp&&m8CardGold>0&&m8CardItem>0&&m8CardCount==1&&DungeonRewards.OrdinaryCardItem(m8CardItem));
                    var m8ExactSettled=Capture();var m8RepeatedClear=await Step("natural-map8-repeat-clear",46,new byte[16],true);
                    Need(!Has(m8RepeatedClear,34)&&!Has(m8RepeatedClear,35));m8Exact(m8ExactSettled,Capture());
                    phase="natural-map8-return";
                    var m8Returned8=await Step("natural-map8-return",42,[]);var m8Home=Current(Capture())??throw new InvalidDataException();var m8Saved=Role(Capture())!;
                    var m8SavedRaw=JsonNode.Parse(m8Saved.StateJson)!.AsObject();
                    Need(Reply(m8Returned8,42)&&m8OrdinaryOwn(m8Home,m8Saved)&&m8Home.Phase=="Town"&&m8Home.Town==38&&m8Home.Area==2&&CharStore.GetFatigue(m8Saved)==m8PaidFatigue&&CharStore.GetExp(m8Saved)==CharStore.GetExp(m8Settled)&&CharStore.GetExp(m8Saved)>m8PriorExp&&CharStore.GetGold(m8Saved)==CharStore.GetGold(m8Settled)+m8CardGold&&CharStore.GetCera(m8Saved)==CharStore.GetCera(m8Settled)&&m8Held(m8Saved,m8CardItem)==m8Held(m8Settled,m8CardItem)+1&&m8Bag(m8Saved,m8CardItem)==m8Bag(m8Settled,m8CardItem)&&CharStore.GetAcceptedQuests(m8Saved).Count==0&&CharStore.GetCompletedQuests(m8Saved).SequenceEqual(new uint[]{3145}));
                    foreach(var m8Receipt in m8PriorReceipts!.AsObject())Need(JsonNode.DeepEquals(m8SavedRaw["dungeon_reward_receipts"]?[m8Receipt.Key],m8Receipt.Value));
                    var m8Final8=Capture();
                    Need((await Step("natural-map8-reselect-list",7,[],false)).Any(m8LocalF=>m8LocalF[0]==1&&Opcode(m8LocalF)==7)&&Current(Capture())==null);
                    Need(Reply(await Step("natural-map8-reselect-role",4,[0,0],false),4));
                    Need(Current(Capture())?.Selected?.Id==m8Saved.Id);m8Exact(m8Final8,Capture());
                    Need(m8PriorRole.Id==m8ExpectedPrior.Id&&m8PriorLevel==m8ExpectedPrior.Level&&m8PriorExp==CharStore.GetExp(m8ExpectedPrior)&&m8Fatigue==CharStore.GetFatigue(m8ExpectedPrior));
                    var chainOrigin=m8Saved;
                    var chainPrior=m8Saved;
                    int chainExtraRounds=0;
                    string chainStop=chainPrior.Level>=18?"level-observed":"round-bound";
                    long chainStart=Environment.TickCount64;
                    int ChainDay(DateTimeOffset now)=>DateOnly.FromDateTime(now.ToOffset(TimeSpan.FromHours(8)).DateTime.AddHours(-6)).DayNumber;
                    int chainDay=ChainDay(DateTimeOffset.UtcNow);
                    Need(ChainDay(DateTimeOffset.UtcNow.AddMinutes(20))==chainDay);
                    for(int chainRound=0;chainRound<5&&chainPrior.Level<18;chainRound++){
                        var chainBefore=Role(Capture())??throw new InvalidDataException();
                        var chainLive=Current(Capture())??throw new InvalidDataException();
                        Need(m8OrdinaryOwn(chainLive,chainBefore)&&chainBefore.Id==chainPrior.Id&&chainBefore.Level==chainPrior.Level&&CharStore.GetExp(chainBefore)==CharStore.GetExp(chainPrior)&&CharStore.GetFatigue(chainBefore)==CharStore.GetFatigue(chainPrior)&&chainLive.Phase=="Town"&&chainLive.Town==38&&CharStore.GetAcceptedQuests(chainBefore).Count==0&&CharStore.GetCompletedQuests(chainBefore).SequenceEqual(new uint[]{3145})&&ChainDay(DateTimeOffset.UtcNow)==chainDay);
                        if(CharStore.GetFatigue(chainBefore)==0){chainStop="fatigue-exhausted";break;}
                        if(Environment.TickCount64-chainStart>=600000){chainStop="wall-bound";break;}
                        int chainCaseStart=cases.Count;
                    phase="natural-map8-extra-prior";
                    var mx8PriorPhysical=Capture();var mx8PriorRole=Role(mx8PriorPhysical)??throw new InvalidDataException();
                    var mx8Actor=Current(mx8PriorPhysical)??throw new InvalidDataException();
                    bool mx8OrdinaryOwn(GameSession mx8LocalLive,CharRow mx8LocalRow)=>mx8LocalLive.Selected?.Id==mx8LocalRow.Id&&mx8LocalLive.Account==mx8LocalRow.AccountId&&mx8LocalRow.AccountId==account&&mx8LocalRow.Id==mx8PriorRole.Id&&mx8LocalRow.Job==9&&CharStore.GetGrowType(mx8LocalRow)==0&&CharStore.IsTutorialFinished(mx8LocalRow)&&mx8LocalLive.SpecialRunKind==0&&mx8LocalLive.PartyId==0&&mx8LocalLive.AccelerationRun==null&&mx8LocalLive.GrowthRun==null&&mx8LocalLive.ForestRun==null;
                    void mx8Exact(Physical mx8LocalA,Physical mx8LocalB)=>Need(mx8LocalA.Revision==mx8LocalB.Revision&&mx8LocalA.Globals==mx8LocalB.Globals&&mx8LocalA.Accounts.SequenceEqual(mx8LocalB.Accounts)&&mx8LocalA.Characters.SequenceEqual(mx8LocalB.Characters)&&mx8LocalA.Documents.SequenceEqual(mx8LocalB.Documents));
                    byte[] mx8Payload(byte[] mx8LocalFrame)=>mx8LocalFrame[15]==1?Wire.ZlibDecompress(mx8LocalFrame[16..]):mx8LocalFrame[16..];
                    byte[] mx8Notice(byte[][] mx8Frames,ushort mx8LocalOp){
                        var mx8LocalGroup=mx8Frames.Where(mx8LocalF=>mx8LocalF[0]==0&&Opcode(mx8LocalF)==mx8LocalOp).ToArray();Need(mx8LocalGroup.Length==1);return mx8Payload(mx8LocalGroup[0]);
                    }
                    string mx8Bag(CharRow mx8LocalRow,uint mx8LocalOmit=0)=>JsonSerializer.Serialize(CharStore.GetInventory(mx8LocalRow).Where(mx8LocalX=>mx8LocalOmit==0||mx8LocalX.ItemId!=mx8LocalOmit).GroupBy(mx8LocalX=>mx8LocalX.ItemId).OrderBy(mx8LocalG=>mx8LocalG.Key).Select(mx8LocalG=>new{Item=mx8LocalG.Key,Count=mx8LocalG.Sum(mx8LocalX=>(long)mx8LocalX.Count)}));
                    long mx8Held(CharRow mx8LocalRow,uint mx8LocalItem)=>CharStore.GetInventory(mx8LocalRow).Where(mx8LocalX=>mx8LocalX.ItemId==mx8LocalItem).Sum(mx8LocalX=>(long)mx8LocalX.Count);
                    Need(mx8OrdinaryOwn(mx8Actor,mx8PriorRole)&&mx8PriorRole.Id==chainPrior.Id&&mx8PriorRole.Level>=13&&mx8PriorRole.Level<18&&CharStore.GetFatigue(mx8PriorRole)>0&&mx8Actor.Phase=="Town"&&mx8Actor.Town==38&&CharStore.GetAcceptedQuests(mx8PriorRole).Count==0&&CharStore.GetCompletedQuests(mx8PriorRole).SequenceEqual(new uint[]{3145})&&!game.Activities.Read().MasterEnabled&&!ModCatalog.CollectionEnabled);
                    int mx8PriorLevel=mx8PriorRole.Level;ulong mx8PriorExp=CharStore.GetExp(mx8PriorRole);
                    var mx8PriorRaw=JsonNode.Parse(mx8PriorRole.StateJson)!.AsObject();
                    var mx8PriorReceipts=mx8PriorRaw["dungeon_reward_receipts"]?.DeepClone();
                    Need(mx8PriorReceipts is JsonObject&&mx8PriorRaw["wisdom_map_ready"] is JsonObject{Count:0});
                    bool mx8GateMoveActual=mx8Actor.Area!=2;
                    if(mx8GateMoveActual)Need(Has(await Step("natural-map8-extra-gate",36,Area(2)),23));
                    mx8Actor=Current(Capture())??throw new InvalidDataException();
                    Need(mx8Actor.Town==38&&mx8Actor.Area==2&&mx8Actor.Phase=="Town"&&mx8OrdinaryOwn(mx8Actor,Role(Capture())!));
                    phase="natural-map8-extra-selector";
                    var mx8Selector6=await Step("natural-map8-extra-select",15,[]);Need(Reply(mx8Selector6,15)&&Has(mx8Selector6,27));
                    var mx8BeforeEntry=Role(Capture())!;int mx8Fatigue=CharStore.GetFatigue(mx8BeforeEntry);
                    Need(mx8Fatigue>0&&mx8BeforeEntry.Level==mx8PriorLevel&&CharStore.GetExp(mx8BeforeEntry)==mx8PriorExp&&CharStore.GetAcceptedQuests(mx8BeforeEntry).Count==0);
                    phase="natural-map8-extra-entry";
                    byte[] mx8Selection8=new byte[5];BitConverter.GetBytes(8u).CopyTo(mx8Selection8,0);
                    var mx8BeforeEntryPhysical=Capture();
                    var mx8Entry8=await Step("natural-map8-extra-enter",16,mx8Selection8);mx8Actor=Current(Capture())??throw new InvalidDataException();
                    if(!Reply(mx8Entry8,16)){
                        var denied8=mx8Entry8.Where(f=>f[0]==1&&Opcode(f)==16).ToArray();
                        Need(denied8.Length==1&&mx8Payload(denied8[0]).SequenceEqual(new byte[]{0,20,0})&&!Has(mx8Entry8,29)&&mx8Actor.Phase=="Town"&&mx8OrdinaryOwn(mx8Actor,Role(Capture())!));
                        mx8Exact(mx8BeforeEntryPhysical,Capture());chainStop="entry-refused";break;
                    }
                    var mx8Paid=Role(Capture())!;
                    Need(Reply(mx8Entry8,16)&&Has(mx8Entry8,29)&&mx8OrdinaryOwn(mx8Actor,mx8Paid)&&mx8Actor.Phase=="DungeonSelect"&&mx8Actor.DungeonId==8&&mx8Actor.DungeonDifficulty==0&&mx8Actor.MapId==58583&&mx8Actor.SirocoChainQuest==0&&(mx8Actor.ActiveDungeonRoute?.Quest??0)==0&&CharStore.GetFatigue(mx8Paid)==mx8Fatigue-1&&CharStore.GetExp(mx8Paid)==mx8PriorExp&&mx8Bag(mx8Paid)==mx8Bag(mx8BeforeEntry));
                    int mx8PaidFatigue=mx8Fatigue-1;var mx8EntryTime=mx8Actor.DungeonEnteredAt;Need(mx8EntryTime!=default);
                    uint[] mx8Maps=[58583,58584,58585,58586,58587,58588,58589];
                    byte[] mx8Xs=[0,1,1,2,3,3,2],mx8Ys=[1,1,0,1,1,0,0];
                    int[] mx8Counts=[6,7,8,10,8,5,17],mx8Visits=[0,1,2,1,3,4,5,6];
                    Need(Packets.DungeonRooms(8).SequenceEqual(mx8Maps)&&Packets.DungeonFirstRoom(8)==mx8Maps[0]&&mx8Counts.Sum()==61);
                    var mx8RoomMethod=typeof(GameServer).GetMethod("RoomMonstersFor",BindingFlags.Instance|BindingFlags.NonPublic)??throw new InvalidDataException();
                    var mx8Visited=new HashSet<uint>();int mx8Kills=0,mx8Clears=0;
                    for(int mx8Visit=0;mx8Visit<mx8Visits.Length;mx8Visit++){
                        int mx8Ix=mx8Visits[mx8Visit];uint mx8Map=mx8Maps[mx8Ix];bool mx8Revisit=!mx8Visited.Add(mx8Map);
                        phase="natural-map8-extra-room-"+mx8Visit;
                        var mx8Stable=mx8Revisit?Capture():null;
                        if(mx8Revisit)Need(mx8Actor.LoadedRooms.TryGetValue((mx8Xs[mx8Ix],mx8Ys[mx8Ix]),out uint mx8OldMap)&&mx8OldMap==mx8Map);
                        var mx8Frames=mx8Entry8;
                        if(mx8Visit>0){
                            int mx8LocalP=mx8Visits[mx8Visit-1];Need(Math.Abs(mx8Xs[mx8LocalP]-mx8Xs[mx8Ix])+Math.Abs(mx8Ys[mx8LocalP]-mx8Ys[mx8Ix])==1&&mx8Actor.Phase=="Dungeon"&&!mx8Actor.SettlementStarted);
                            mx8Frames=await Step("natural-map8-extra-move-"+mx8Visit,45,OrdinaryRoomMove(mx8Xs[mx8Ix],mx8Ys[mx8Ix]));Need(Reply(mx8Frames,45)&&Has(mx8Frames,29));
                        }
                        mx8Actor=Current(Capture())??throw new InvalidDataException();
                        Need(mx8Actor.DungeonId==8&&mx8Actor.MapId==mx8Map&&mx8Actor.DungeonEnteredAt==mx8EntryTime&&mx8Actor.DungeonDifficulty==0&&mx8OrdinaryOwn(mx8Actor,Role(Capture())!));
                        var mx8BaseActors=Packets.BaseRoomMonsters(mx8Map);
                        Need(mx8BaseActors.Length==mx8Counts[mx8Ix]&&mx8BaseActors.All(mx8LocalM=>mx8LocalM.Item2!=0&&mx8LocalM.Item3==15&&mx8LocalM.Item4!=5&&mx8LocalM.Item5!=1&&!Packets.IsExtendedFriend(mx8Map,mx8LocalM.Item1)));
                        Need(mx8BaseActors.Count(mx8LocalM=>mx8LocalM.Item4==3)==(mx8Map==58589?1:0));
                        byte[] mx8Panel=mx8Notice(mx8Frames,29);
                        if(mx8Revisit){
                            byte[] mx8Cached=new byte[16];Array.Copy(Packets.StartMap(mx8Map,523124044u),mx8Cached,13);mx8Cached[15]=byte.MaxValue;
                            Need(mx8Panel.SequenceEqual(mx8Cached));
                        }else{
                            Need(mx8Panel.Length>=23+22*mx8BaseActors.Length&&mx8Panel[0]==mx8Xs[mx8Ix]&&mx8Panel[1]==mx8Ys[mx8Ix]&&BinaryPrimitives.ReadUInt32LittleEndian(mx8Panel.AsSpan(14))==mx8Map&&mx8Panel[18]==mx8BaseActors.Length);
                            for(int mx8LocalI=0;mx8LocalI<mx8BaseActors.Length;mx8LocalI++){
                                int mx8LocalOff=19+22*mx8LocalI;var mx8LocalM=mx8BaseActors[mx8LocalI];
                                Need(BinaryPrimitives.ReadUInt16LittleEndian(mx8Panel.AsSpan(mx8LocalOff+6))==mx8LocalM.Item1&&BinaryPrimitives.ReadUInt32LittleEndian(mx8Panel.AsSpan(mx8LocalOff+8))==mx8LocalM.Item2&&mx8Panel[mx8LocalOff+12]==mx8LocalM.Item3&&mx8Panel[mx8LocalOff+13]==mx8LocalM.Item4);
                            }
                        }
                        var mx8Loaded=await Step("natural-map8-extra-load-"+mx8Visit,37,[]);
                        mx8Actor=Current(Capture())??throw new InvalidDataException();
                        Need(Reply(mx8Loaded,37)&&Has(mx8Loaded,30)&&mx8Actor.Phase=="Dungeon"&&mx8Actor.MapId==mx8Map&&mx8Actor.DungeonEnteredAt==mx8EntryTime&&CharStore.GetFatigue(Role(Capture())!)==mx8PaidFatigue);
                        if(mx8Revisit){
                            Need(mx8Actor.KilledByMap[mx8Map].SetEquals(mx8BaseActors.Select(mx8LocalM=>(uint)mx8LocalM.Item1)));mx8Exact(mx8Stable!,Capture());continue;
                        }
                        var mx8LiveActors=((ushort,uint,byte,byte,byte,byte)[])mx8RoomMethod.Invoke(game,[mx8Actor])!;
                        Need(mx8LiveActors.SequenceEqual(mx8BaseActors));
                        foreach(var mx8Mob in mx8LiveActors){
                            var mx8Before=Role(Capture())!;Need(mx8Actor.Phase=="Dungeon"&&mx8Actor.MapId==mx8Map&&mx8Actor.DungeonEnteredAt==mx8EntryTime&&!mx8Actor.SettlementStarted&&mx8Actor.KilledByMap.GetValueOrDefault(mx8Map)?.Contains(mx8Mob.Item1)!=true);
                            Need(mx8Before.Level<100&&!game.Activities.Read().MasterEnabled&&!StoryEntry.NoCombatExp(8));
                            uint mx8ExpectedKill=store.GrowthContractExp(mx8Before,checked(Packets.MonsterKillExp(mx8Mob.Item3,mx8Before.Level,1.0,0)*2u),quest:false);
                            Need(mx8ExpectedKill>0);
                            var mx8Ground=mx8Actor.GroundDrops.ToDictionary(mx8LocalX=>mx8LocalX.Key,mx8LocalX=>mx8LocalX.Value);
                            byte[] mx8Death=new byte[38];BitConverter.GetBytes((uint)mx8Mob.Item1).CopyTo(mx8Death,0);
                            var mx8Killed=await Step("natural-map8-extra-kill-"+mx8Kills,39,mx8Death);mx8Kills++;
                            mx8Actor=Current(Capture())??throw new InvalidDataException();var mx8After=Role(Capture())!;
                            byte[] mx8Exp=mx8Notice(mx8Killed,37);
                            Need(Has(mx8Killed,38)&&mx8Exp.Length>=9&&mx8Exp[0]==mx8After.Level&&BinaryPrimitives.ReadUInt64LittleEndian(mx8Exp.AsSpan(1))==Packets.ClientExperience(mx8After.Level,CharStore.GetExp(mx8After))&&CharStore.GetExp(mx8After)==CharStore.GetExp(mx8Before)+mx8ExpectedKill&&CharStore.GetFatigue(mx8After)==mx8PaidFatigue&&CharStore.GetGold(mx8After)==CharStore.GetGold(mx8Before)&&CharStore.GetCera(mx8After)==CharStore.GetCera(mx8Before)&&mx8Bag(mx8After)==mx8Bag(mx8Before)&&mx8Actor.KilledByMap[mx8Map].Contains(mx8Mob.Item1)&&mx8Actor.Kills==mx8Kills);
                            Need(mx8Ground.All(mx8LocalX=>mx8Actor.GroundDrops.TryGetValue(mx8LocalX.Key,out var mx8LocalKeep)&&mx8LocalKeep==mx8LocalX.Value)&&mx8Actor.GroundDrops.Where(mx8LocalX=>!mx8Ground.ContainsKey(mx8LocalX.Key)).All(mx8LocalX=>mx8LocalX.Value.Count>0&&mx8LocalX.Value.Map==mx8Map));
                            bool mx8Last=mx8Kills==61;int mx8Ready=mx8Killed.Count(mx8LocalF=>mx8LocalF[0]==0&&Opcode(mx8LocalF)==31);mx8Clears+=mx8Ready;
                            Need(mx8Ready==(mx8Last?1:0)&&mx8Actor.SettlementStarted==mx8Last&&!mx8Actor.SettlementPublished);
                            if(mx8Kills==1||mx8Last){
                                var mx8ReplayPhysical=Capture();var mx8Repeated=await Step("natural-map8-extra-repeat-kill-"+mx8Kills,39,mx8Death,true);
                                Need(!Has(mx8Repeated,31)&&!Has(mx8Repeated,34)&&!Has(mx8Repeated,35)&&Current(Capture())?.Kills==mx8Kills);
                                mx8Exact(mx8ReplayPhysical,Capture());
                            }
                        }
                        Need(mx8Actor.KilledByMap[mx8Map].SetEquals(mx8BaseActors.Select(mx8LocalM=>(uint)mx8LocalM.Item1)));
                    }
                    Need(mx8Kills==61&&mx8Clears==1&&mx8Visited.Count==7&&mx8Actor.Kills==61&&mx8Actor.MapId==58589&&mx8Actor.SettlementStarted&&!mx8Actor.SettlementPublished);
                    phase="natural-map8-extra-settlement";
                    var mx8BeforeClear=Role(Capture())!;
                    Need(mx8BeforeClear.Level<100&&!game.Activities.Read().MasterEnabled&&!StoryEntry.NoCombatExp(8)&&!SummerFruit.HasClearElixir(mx8BeforeClear,DateTimeOffset.UtcNow)&&mx8Actor.AssaultPotionClears==0&&mx8Actor.JoannPotionClears==0);
                    uint mx8ClearBasis=checked(Packets.ClearExpFor(8,1.0,0)*3u);Need(mx8ClearBasis==22536);
                    uint mx8ExpectedClear=AdventureRules.ClearReward(mx8ClearBasis,mx8Actor.Adventure.Level);
                    int mx8PremiumRate=(mx8Actor.Perks.HasRewardGrade?20:0)+(mx8Actor.Perks.BlackDiamond?5:0);
                    mx8ExpectedClear=checked((uint)((ulong)mx8ExpectedClear*(uint)(100+mx8PremiumRate)/100));
                    var mx8ClearFrames=await Step("natural-map8-extra-clear",46,new byte[16]);
                    mx8Actor=Current(Capture())??throw new InvalidDataException();var mx8Settled=Role(Capture())!;
                    Need(Has(mx8ClearFrames,34)&&Has(mx8ClearFrames,35)&&!Reply(mx8ClearFrames,46)&&mx8Actor.SettlementPublished&&CharStore.GetFatigue(mx8Settled)==mx8PaidFatigue&&CharStore.GetGold(mx8Settled)==CharStore.GetGold(mx8BeforeClear)&&CharStore.GetCera(mx8Settled)==CharStore.GetCera(mx8BeforeClear)&&mx8Bag(mx8Settled)==mx8Bag(mx8BeforeClear));
                    byte[] mx8Reward=mx8Notice(mx8ClearFrames,35);
                    Need(mx8Reward.Length>=176&&mx8Reward[159]==2&&BinaryPrimitives.ReadUInt32LittleEndian(mx8Reward.AsSpan(160))==0);
                    uint mx8ClearXp=BinaryPrimitives.ReadUInt32LittleEndian(mx8Reward),mx8CardGold=BinaryPrimitives.ReadUInt32LittleEndian(mx8Reward.AsSpan(164)),mx8CardItem=BinaryPrimitives.ReadUInt32LittleEndian(mx8Reward.AsSpan(168)),mx8CardCount=BinaryPrimitives.ReadUInt32LittleEndian(mx8Reward.AsSpan(172));
                    Need(mx8ExpectedClear>0&&mx8ClearXp==mx8ExpectedClear&&CharStore.GetExp(mx8Settled)==CharStore.GetExp(mx8BeforeClear)+mx8ClearXp&&mx8CardGold>0&&mx8CardItem>0&&mx8CardCount==1&&DungeonRewards.OrdinaryCardItem(mx8CardItem));
                    var mx8ExactSettled=Capture();var mx8RepeatedClear=await Step("natural-map8-extra-repeat-clear",46,new byte[16],true);
                    Need(!Has(mx8RepeatedClear,34)&&!Has(mx8RepeatedClear,35));mx8Exact(mx8ExactSettled,Capture());
                    phase="natural-map8-extra-return";
                    var mx8Returned8=await Step("natural-map8-extra-return",42,[]);var mx8Home=Current(Capture())??throw new InvalidDataException();var mx8Saved=Role(Capture())!;
                    var mx8SavedRaw=JsonNode.Parse(mx8Saved.StateJson)!.AsObject();
                    Need(Reply(mx8Returned8,42)&&mx8OrdinaryOwn(mx8Home,mx8Saved)&&mx8Home.Phase=="Town"&&mx8Home.Town==38&&mx8Home.Area==2&&CharStore.GetFatigue(mx8Saved)==mx8PaidFatigue&&CharStore.GetExp(mx8Saved)==CharStore.GetExp(mx8Settled)&&CharStore.GetExp(mx8Saved)>mx8PriorExp&&CharStore.GetGold(mx8Saved)==CharStore.GetGold(mx8Settled)+mx8CardGold&&CharStore.GetCera(mx8Saved)==CharStore.GetCera(mx8Settled)&&mx8Held(mx8Saved,mx8CardItem)==mx8Held(mx8Settled,mx8CardItem)+1&&mx8Bag(mx8Saved,mx8CardItem)==mx8Bag(mx8Settled,mx8CardItem)&&CharStore.GetAcceptedQuests(mx8Saved).Count==0&&CharStore.GetCompletedQuests(mx8Saved).SequenceEqual(new uint[]{3145}));
                    foreach(var mx8Receipt in mx8PriorReceipts!.AsObject())Need(JsonNode.DeepEquals(mx8SavedRaw["dungeon_reward_receipts"]?[mx8Receipt.Key],mx8Receipt.Value));
                    var mx8Final8=Capture();
                    Need((await Step("natural-map8-extra-reselect-list",7,[],false)).Any(mx8LocalF=>mx8LocalF[0]==1&&Opcode(mx8LocalF)==7)&&Current(Capture())==null);
                    Need(Reply(await Step("natural-map8-extra-reselect-role",4,[0,0],false),4));
                    Need(Current(Capture())?.Selected?.Id==mx8Saved.Id);mx8Exact(mx8Final8,Capture());
                        Need(mx8PriorRole.Id==chainPrior.Id&&mx8PriorLevel==chainPrior.Level&&mx8PriorExp==CharStore.GetExp(chainPrior)&&mx8Fatigue==CharStore.GetFatigue(chainPrior)&&ChainDay(DateTimeOffset.UtcNow)==chainDay);
                        chainPrior=mx8Saved;chainExtraRounds++;cases.RemoveRange(chainCaseStart,cases.Count-chainCaseStart);
                        if(chainPrior.Level>=18){chainStop="level-observed";break;}
                    }
                    var chainFinal=Role(Capture())??throw new InvalidDataException();
                    var chainFinalLive=Current(Capture())??throw new InvalidDataException();
                    ulong chainExperience=checked(CharStore.GetExp(chainFinal)-CharStore.GetExp(chainOrigin));
                    bool chainReached=chainFinal.Level>=18;
                    Need(m8OrdinaryOwn(chainFinalLive,chainFinal)&&chainFinalLive.Phase=="Town"&&chainFinalLive.Town==38&&chainFinal.Id==chainOrigin.Id&&chainFinal.Id==chainPrior.Id&&chainFinal.Level==chainPrior.Level&&chainFinal.Level>=chainOrigin.Level&&CharStore.GetExp(chainFinal)==CharStore.GetExp(chainPrior)&&CharStore.GetFatigue(chainFinal)==CharStore.GetFatigue(chainPrior)&&CharStore.GetFatigue(chainFinal)==CharStore.GetFatigue(chainOrigin)-chainExtraRounds&&CharStore.GetAcceptedQuests(chainFinal).Count==0&&CharStore.GetCompletedQuests(chainFinal).SequenceEqual(new uint[]{3145})&&ChainDay(DateTimeOffset.UtcNow)==chainDay);
                    Need((chainExtraRounds==0?chainExperience==0:chainExperience>0)&&chainReached==(chainStop=="level-observed")&&(chainStop!="round-bound"||chainExtraRounds==5));
                    int priorScopeRounds=Math.Min(3,chainExtraRounds);
                    int additionalRounds=Math.Max(0,chainExtraRounds-3);
                    Need(priorScopeRounds is >=0 and <=3&&additionalRounds is >=0 and <=2&&priorScopeRounds+additionalRounds==chainExtraRounds);
                    bool pastPreviewObserved=false,skyPrerequisitesPlanned=false;
                    bool pastSubmitObserved=false,pastRepeatZero=false,pastSameOwnerReselect=false,skyPrerequisitesCompleted=false;
                    int pastPlanCount=0,pastCarryEntries=0,pastPostAcceptedCount=0;
                    string pastSubmitStop="not-reached";
                    if(chainReached){
                        phase="natural18-past-preview";
                        var pastBefore=Capture();
                        var pastRow=Role(pastBefore)??throw new InvalidDataException();
                        var pastActor=Current(pastBefore)??throw new InvalidDataException();
                        Need(m8OrdinaryOwn(pastActor,pastRow)&&pastActor.Authed&&pastActor.Phase=="Town"&&pastActor.Town==38&&pastRow.Id==chainFinal.Id&&pastRow.Level>=18&&pastRow.Level==chainFinal.Level&&CharStore.GetExp(pastRow)==CharStore.GetExp(chainFinal)&&CharStore.GetFatigue(pastRow)==CharStore.GetFatigue(chainFinal)&&!BladeSongRestrictions.IsBladeSongChar(pastRow)&&!game.Activities.Read().MasterEnabled&&CharStore.GetAcceptedQuests(pastRow).Count==0&&CharStore.GetCompletedQuests(pastRow).SequenceEqual(new uint[]{3145}));
                        var plan=PastQuests.Plan(pastRow);
                        Need(plan.Length==plan.Distinct().Count());
                        var preview=await Step("natural18-past-preview",1422,new byte[4],true);
                        var previewAcks=preview.Where(f=>f[0]==1&&Opcode(f)==1422).ToArray();
                        Need(previewAcks.Length==1&&m8Payload(previewAcks[0]).SequenceEqual(new byte[]{1}));
                        var pastAfter=Capture();
                        m8Exact(pastBefore,pastAfter);
                        var pastAfterRow=Role(pastAfter)??throw new InvalidDataException();
                        Need(ReferenceEquals(Current(pastAfter),pastActor)&&pastAfterRow.Id==pastRow.Id&&PastQuests.Plan(pastAfterRow).SequenceEqual(plan)&&CharStore.GetAcceptedQuests(pastAfterRow).Count==0&&CharStore.GetCompletedQuests(pastAfterRow).SequenceEqual(new uint[]{3145})&&ChainDay(DateTimeOffset.UtcNow)==chainDay);
                        pastPlanCount=plan.Length;
                        skyPrerequisitesPlanned=new uint[]{3156,3161,3167}.All(plan.Contains);
                        pastPreviewObserved=true;
                        pastSubmitStop=pastAfterRow.Level!=18?"level-not-exact18":plan.Length==0||!skyPrerequisitesPlanned?"plan-missing":"source-ready";
                        if(pastSubmitStop=="source-ready"){
                            phase="natural18-past-plan";
                            // The actual same owner/current source Town role and the actual preview
                            // have already been checked. Copy the dynamic source plan only to
                            // build the expected normal image; this does not complete a quest.
                            var row18=pastAfterRow;
                            Need(pastActor.Authed&&m8OrdinaryOwn(pastActor,row18)&&pastActor.Phase=="Town"&&pastActor.Town==38&&row18.Level==18&&!store.GetBladeSong(account).HasAcceleration(row18.Id)&&!BladeSongRestrictions.IsBladeSongChar(row18)&&PastQuests.Plan(row18).SequenceEqual(plan));
                            var added18=plan.ToHashSet();
                            var done18=CharStore.GetCompletedQuests(row18).Concat(added18).ToHashSet();
                            foreach(uint id in added18){uint flag=LevelStory.SceneFlag(id);if(flag!=0)done18.Add(flag);}
                            var active18=PastQuests.RetainedActive(row18,done18).ToList();
                            active18.RemoveAll(id=>EpicQuests.IsSubOfCompletedParent(id,done18));
                            EpicQuests.AddNextSteps(active18,done18);
                            var bag18=CharStore.GetInventory(row18);
                            Need(bag18.Select(i=>i.Slot).Distinct().Count()==bag18.Count);
                            var carry18=LevelStory.CarryForward(row18,done18,added18);
                            foreach(var token18 in carry18){
                                Need(CharStore.PlaceInBag(row18,bag18,token18.Item,token18.Count,out var receipt18)&&!CharStore.LockedInBag(row18,receipt18.Slot)&&CharStore.AllowedBagPosition(row18,token18.Item,receipt18.Slot));
                            }
                            string state18=carry18.Count>0?CharStore.WriteReceivedItems(row18,row18.StateJson,bag18)??throw new InvalidDataException():row18.StateJson;
                            var expected18=JsonNode.Parse(state18)!.AsObject();
                            foreach(string key18 in new[]{"npc_quest_ready","epic_hunt_counts","quest_hunt_ready","wisdom_map_ready","quest_clear_counts"})
                                if(expected18[key18] is JsonObject values18)foreach(uint id in added18)values18.Remove(id.ToString());
                            if(added18.Contains(CharStore.BoardAirshipQuest))expected18.Remove("quest_airship_used");
                            expected18["accepted_quests"]=JsonSerializer.SerializeToNode(active18);
                            expected18["completed_quests"]=JsonSerializer.SerializeToNode(done18.Order().ToArray());

                            phase="natural18-past-actual";
                            m8Exact(pastAfter,Capture());
                            Need(ReferenceEquals(Current(Capture()),pastActor)&&PastQuests.Plan(Role(Capture())!).SequenceEqual(plan));
                            var town18=pastActor.Town;var area18=pastActor.Area;
                            var frames18=await Step("natural18-past-actual",1449,[]);
                            var committed18=Capture();
                            var saved18=Role(committed18)??throw new InvalidDataException();
                            Need(JsonNode.DeepEquals(expected18,JsonNode.Parse(saved18.StateJson))&&JsonNode.DeepEquals(JsonSerializer.SerializeToNode(row18 with{StateJson=saved18.StateJson}),JsonSerializer.SerializeToNode(saved18)));
                            Need(committed18.Revision==pastAfter.Revision+1&&committed18.Globals==pastAfter.Globals&&committed18.Accounts.SequenceEqual(pastAfter.Accounts)&&committed18.Documents.SequenceEqual(pastAfter.Documents)&&committed18.Characters.Length==1&&ReferenceEquals(Current(committed18),pastActor)&&m8OrdinaryOwn(pastActor,saved18)&&pastActor.Phase=="Town"&&pastActor.Town==town18&&pastActor.Area==area18&&new uint[]{3156,3161,3167}.All(CharStore.GetCompletedQuests(saved18).Contains)&&!store.GetBladeSong(account).HasAcceleration(saved18.Id));
                            void PastSnapshot18(byte[][] response18){
                                var qv18=response18.Where(f=>f[0]==0&&Opcode(f) is 561 or 342 or 21).ToArray();
                                Need(qv18.Select(Opcode).SequenceEqual(new ushort[]{561,342,21})&&!response18.Any(f=>f[0]==1&&Opcode(f)==1449));
                                Need(qv18[0].AsSpan(16).SequenceEqual(Packets.ActiveQuestList(QuestCatalog.EffectiveAccepted(saved18,pastActor.AcceptedQuests),saved18))&&qv18[1][15]==1&&qv18[1].AsSpan(16).SequenceEqual(QuestCatalog.Completed(saved18))&&qv18[2].AsSpan(16).SequenceEqual(Packets.QuestList(saved18.Level,QuestCatalog.Available(saved18,game.Activities))));
                            }
                            PastSnapshot18(frames18);
                            phase="natural18-past-repeat";
                            Need(PastQuests.Plan(saved18).Length==0);
                            var repeat18=await Step("natural18-past-repeat",1449,[],true);
                            PastSnapshot18(repeat18);
                            m8Exact(committed18,Capture());
                            phase="natural18-past-reselect";
                            Need((await Step("natural18-past-reselect-list",7,[],false)).Any(f=>f[0]==1&&Opcode(f)==7)&&Current(Capture())==null);
                            Need(Reply(await Step("natural18-past-reselect-role",4,[0,0],false),4));
                            var restored18=Capture();var restoredActor18=Current(restored18)??throw new InvalidDataException();var restoredRole18=Role(restored18)??throw new InvalidDataException();
                            Need(m8OrdinaryOwn(restoredActor18,restoredRole18)&&restoredActor18.Authed&&restoredActor18.Phase=="Town"&&restoredRole18.Id==saved18.Id&&PastQuests.Plan(restoredRole18).Length==0&&ChainDay(DateTimeOffset.UtcNow)==chainDay);
                            m8Exact(committed18,restored18);
                            pastCarryEntries=carry18.Count;pastPostAcceptedCount=CharStore.GetAcceptedQuests(restoredRole18).Count;
                            pastSubmitObserved=true;pastRepeatZero=true;pastSameOwnerReselect=true;skyPrerequisitesCompleted=true;pastSubmitStop="completed";
                        }
                    }
                    Need(pastPreviewObserved==chainReached&&pastSubmitObserved==(pastSubmitStop=="completed"));
                    async Task<(int PriorLevel,int FinalLevel,ulong PriorExp,ulong FinalExp,int PriorFatigue,int FinalFatigue,uint ClearExp,bool RecommendedKill,bool RecommendedClear)> NormalMap10AfterCommittedPast(Physical past)
                    {
                        void ExactPhysical(Physical a,Physical b)=>Need(a.Revision==b.Revision&&a.Globals==b.Globals&&a.Accounts.SequenceEqual(b.Accounts)&&a.Characters.SequenceEqual(b.Characters)&&a.Documents.SequenceEqual(b.Documents));
                        CharRow Own(Physical p)=>Role(p)??throw new InvalidOperationException("source ordinary owner missing");
                        GameSession Actor(){var p=Capture();var row=Own(p);var current=Current(p)??throw new InvalidOperationException("source ordinary actor missing");Need(m8OrdinaryOwn(current,row)&&current.Authed);return current;}
                        byte[] Payload(byte[] f)=>f[15]==1?Wire.ZlibDecompress(f[16..]):f[16..];
                        byte[] Only(byte[][] frames,ushort op){
                            var group=frames.Where(f=>f[0]==0&&Opcode(f)==op).ToArray();Need(group.Length==1);
                            return Payload(group[0]);
                        }
                        string Bag(CharRow row,uint omit=0)=>JsonSerializer.Serialize(CharStore.GetInventory(row).Where(x=>omit==0||x.ItemId!=omit).GroupBy(x=>x.ItemId).OrderBy(g=>g.Key).Select(g=>new{Item=g.Key,Count=g.Sum(x=>(long)x.Count)}));
                        long Held(CharRow row,uint item)=>CharStore.GetInventory(row).Where(x=>x.ItemId==item).Sum(x=>(long)x.Count);
                        ExactPhysical(past,Capture());
                        var initial=Own(past);var gate=Actor();
                        Need(initial.AccountId==account&&initial.Level==18&&initial.Job==9&&CharStore.GetGrowType(initial)==0&&
                             new uint[]{3156,3161,3167}.All(CharStore.GetCompletedQuests(initial).Contains)&&
                             CharStore.GetAcceptedQuests(initial).Count==0&&CharStore.IsTutorialFinished(initial)&&
                             !BladeSongRestrictions.IsBladeSongChar(initial)&&!store.GetBladeSong(account).HasAcceleration(initial.Id)&&
                             TownResume.RegionAccessAllowed(initial,40,7)&&gate.Phase=="Town"&&gate.Town==38&&gate.Area is 0 or 1 or 2&&
                             !game.Activities.Read().MasterEnabled&&CharStore.GetFatigue(initial)>0&&pastSubmitObserved&&skyPrerequisitesCompleted);
                        if(!gate.BackpackInitSent||gate.EntryQuestSyncPending){
                            var ready=await Step("natural18-map10-ready",1715,new byte[16],true);
                            var readyAcks=ready.Where(f=>f[0]==1&&Opcode(f)==1715).ToArray();
                            Need(readyAcks.Length==1&&Payload(readyAcks[0]).SequenceEqual(new byte[]{1,0,0,0,0}));
                            gate=Actor();Need(gate.BackpackInitSent&&!gate.EntryQuestSyncPending&&gate.Phase=="Town"&&gate.Town==38);
                        }
                        // Turn on only the original weekly event, on this isolated source
                        // test server, after the entire actual natural/history prefix.
                        bool WeeklyOnly(){
                            var cfg=game.Activities.Read();
                            return cfg.MasterEnabled&&cfg.Events.Where(e=>e.Enabled).Select(e=>e.Id).SequenceEqual(new ushort[]{2615})&&
                                ActivityControl.VisibleEventIds(cfg).SequenceEqual(new ushort[]{414,462,482,2449,2615});
                        }
                        byte[] Panel(params byte[][][] batches){
                            var rows=batches.SelectMany(x=>x).Where(f=>f[0]==0&&Opcode(f)==2110).Select(Payload).ToArray();
                            Need(rows.Length>0&&rows.All(x=>x.Length==225&&x.SequenceEqual(rows[0])));
                            return rows[0];
                        }
                        Natural18WeeklyMap10Observation.Seen WeeklyObserved(Physical physical,long entered){
                            var row=Own(physical);var doc=physical.Documents.Single(d=>d.Key=="auction-mailbox");
                            return new(row.Id,row.AccountId,ChainDay(DateTimeOffset.UtcNow),entered,doc.Revision,
                                JsonNode.Parse(physical.Globals)!.AsObject(),JsonNode.Parse(doc.Raw)!.AsObject());
                        }
                        var weeklyPrior=Capture();
                        // Exact expected initial weekly-only document from the actual
                        // original closed-login market and read-only source default,
                        // the independently proven #591 baseline rule. No DB seed.
                        var actualMarket=typeof(GameServer).GetField("_auctionState",BindingFlags.Instance|BindingFlags.NonPublic)?.GetValue(game)??throw new InvalidOperationException("original market missing");
                        var baselineExpected=JsonSerializer.SerializeToNode(actualMarket,actualMarket.GetType())!.AsObject();
                        var baselineFestivals=baselineExpected["Festivals"]!.AsObject();
                        Need(baselineFestivals.Count==0);
                        var priorMarketDoc=weeklyPrior.Documents.SingleOrDefault(d=>d.Key=="auction-mailbox");
                        if(priorMarketDoc!=null)Need(JsonNode.DeepEquals(JsonNode.Parse(priorMarketDoc.Raw),baselineExpected));
                        var readFestival=typeof(GameServer).GetMethod("ReadFestival",BindingFlags.Static|BindingFlags.NonPublic)??throw new InvalidOperationException("source festival reader missing");
                        var sourceDefault=readFestival.Invoke(null,new[]{actualMarket,(object)account})??throw new InvalidOperationException("source festival default missing");
                        var ownerDefault=JsonSerializer.SerializeToNode(sourceDefault,sourceDefault.GetType())!.AsObject();
                        var defaultWeek=ownerDefault["Weekly"]!.AsObject();
                        Need(defaultWeek["Week"]!.GetValue<int>()==-1&&defaultWeek["LastLogin"]!.GetValue<int>()==-1&&defaultWeek["Counts"]!.AsArray().All(n=>n!.GetValue<int>()==0));
                        defaultWeek["Week"]=(chainDay-3)/7;defaultWeek["LastLogin"]=chainDay;defaultWeek["Counts"]![7]=1;
                        baselineFestivals[account]=ownerDefault;
                        var weeklyConfig=game.Activities.Read();
                        game.Activities.Update(weeklyConfig.Revision,true,weeklyConfig.Events.Select(e=>e with{Enabled=e.Id==2615}).ToArray());
                        Need(WeeklyOnly());ExactPhysical(weeklyPrior,Capture());
                        // Existing original normal reselect/ready procedure, not a fixture-created
                        // role or membership. The actual source must naturally create the book.
                        Need((await Step("natural18-weekly-baseline-list",7,[],false)).Any(f=>f[0]==1&&Opcode(f)==7)&&Current(Capture())==null);
                        var weeklySelected=await Step("natural18-weekly-baseline-role",4,[0,0],false);
                        Need(Reply(weeklySelected,4));
                        var weeklyReady=await Step("natural18-weekly-baseline-ready",1715,new byte[16],false);
                        var weeklyBeforePanel=Panel(weeklySelected,weeklyReady);
                        gate=Actor();Need(gate.BackpackInitSent&&!gate.EntryQuestSyncPending&&gate.Phase=="Town"&&gate.Town==38&&WeeklyOnly());
                        var weeklyBaseline=Capture();
                        Need(weeklyBaseline.Accounts.SequenceEqual(weeklyPrior.Accounts)&&weeklyBaseline.Characters.SequenceEqual(weeklyPrior.Characters)&&
                             weeklyBaseline.Documents.Where(d=>d.Key!="auction-mailbox").SequenceEqual(weeklyPrior.Documents.Where(d=>d.Key!="auction-mailbox"))&&
                             weeklyBaseline.Globals==weeklyPrior.Globals&&weeklyBaseline.Revision==weeklyPrior.Revision);
                        var baselineDoc=WeeklyObserved(weeklyBaseline,0);
                        Need(baselineDoc.MailboxRevision==(priorMarketDoc?.Revision??0)+1&&JsonNode.DeepEquals(baselineExpected,baselineDoc.Mailbox));
                        var baselineBook=baselineDoc.Mailbox["Festivals"]?[account]?["Weekly"]?.AsObject()??throw new InvalidOperationException("missing observed weekly book");
                        Need(baselineBook["Counts"]!.AsArray().Count==8&&baselineBook["Counts"]![3]!.GetValue<int>()==0&&
                             baselineBook["Counts"]![7]!.GetValue<int>()==1&&baselineBook["LastLogin"]!.GetValue<int>()==chainDay);
                        // The exact ordinary public source exit was already actual in #790;
                        // the ordinary same-town Area(0) move was actual in the prior natural3145 source.
                        phase="natural18-map10-public-gate";
                        if(gate.Area==1){
                            byte[] exit=new byte[7];BitConverter.GetBytes((ushort)450).CopyTo(exit,0);BitConverter.GetBytes((ushort)340).CopyTo(exit,2);exit[4]=5;
                            Need(Has(await client.Exchange(35,exit),23));
                            gate=Actor();Need(gate.Phase=="Town"&&gate.Town==38&&gate.Area==0&&gate.X==622&&gate.Y==196);
                        }else if(gate.Area==2){
                            Need(Has(await Step("natural18-map10-same-town-gate",36,Area(0)),23));
                            gate=Actor();
                        }
                        Need(gate.Phase=="Town"&&gate.Town==38&&gate.Area==0);
                        const ushort targetX=300,targetY=200;
                        Need(new TownResume(40,7,targetX,targetY,5).Allowed(Own(Capture())));
                        byte[] precheck=new byte[17];BitConverter.GetBytes(40u).CopyTo(precheck,0);precheck[4]=7;precheck[16]=3;
                        Need(Reply(await client.Exchange(745,precheck),745));
                        byte[] move=new byte[20];BitConverter.GetBytes(40u).CopyTo(move,0);move[4]=7;BitConverter.GetBytes(targetX).CopyTo(move,5);BitConverter.GetBytes(targetY).CopyTo(move,7);move[9]=5;
                        BitConverter.GetBytes(gate.Town).CopyTo(move,10);move[14]=(byte)gate.Area;
                        Need(Has(await client.Exchange(36,move),23));gate=Actor();
                        Need(gate.Town==40&&gate.Area==7&&gate.X==targetX&&gate.Y==targetY&&gate.Phase=="Town");
                        var select=await client.Exchange(15,[]);Need(Reply(select,15)&&Has(select,27));
                        var preEntryPhysical=Capture();var preEntry=Own(preEntryPhysical);int fatigue=CharStore.GetFatigue(preEntry);
                        Need(preEntry.Id==initial.Id&&preEntry.Level==initial.Level&&CharStore.GetExp(preEntry)==CharStore.GetExp(initial)&&fatigue==CharStore.GetFatigue(initial)&&CharStore.GetCompletedQuests(preEntry).SequenceEqual(CharStore.GetCompletedQuests(initial))&&CharStore.GetAcceptedQuests(preEntry).Count==0&&preEntryPhysical.Documents.SequenceEqual(weeklyBaseline.Documents));
                        phase="natural18-map10-entry";
                        byte[] enter=new byte[5];BitConverter.GetBytes(10u).CopyTo(enter,0);
                        var entered=await client.Exchange(16,enter);var actor=Actor();var paid=Own(Capture());
                        Need(Reply(entered,16)&&Has(entered,29)&&actor.Phase=="DungeonSelect"&&actor.DungeonId==10&&actor.DungeonDifficulty==0&&actor.MapId==58597&&
                             actor.SpecialRunKind==0&&actor.SirocoChainQuest==0&&(actor.ActiveDungeonRoute?.Quest??0)==0&&
                             CharStore.GetFatigue(paid)==fatigue-1&&CharStore.GetExp(paid)==CharStore.GetExp(preEntry)&&Bag(paid)==Bag(preEntry));
                        int paidFatigue=fatigue-1;var entry=actor.DungeonEnteredAt;Need(entry!=default);
                        uint[] maps=[58597,58598,58599,58601,58602,58603,58604,58605];
                        byte[] xs=[0,1,1,2,1,1,1,2],ys=[4,4,3,3,2,1,0,0];
                        int[] counts=[4,7,11,8,6,12,20,10],firstIds=[402,406,413,424,432,438,450,470];
                        int[] visits=[0,1,2,3,2,4,5,6,7];
                        Need(Packets.DungeonRooms(10).SequenceEqual(maps)&&Packets.DungeonFirstRoom(10)==maps[0]&&counts.Sum()==78);
                        var roomMethod=typeof(GameServer).GetMethod("RoomMonstersFor",System.Reflection.BindingFlags.Instance|System.Reflection.BindingFlags.NonPublic)!;
                        var recommendedMethod=typeof(GameServer).GetMethod("ActivityRecommended",BindingFlags.Instance|BindingFlags.NonPublic)??throw new InvalidOperationException();
                        bool Recommended(GameSession live,CharRow current,bool clear)=>(bool)(recommendedMethod.Invoke(game,[live,current,clear])??throw new InvalidOperationException());
                        Need(!AdventureRules.RecommendedDungeon(10,paid.Level)&&!Recommended(actor,paid,false)&&!Recommended(actor,paid,true));
                        bool actualRecommendedKill=false;
                        var visited=new HashSet<uint>();int kills=0,clears=0;
                        for(int visit=0;visit<visits.Length;visit++){
                            int index=visits[visit];uint map=maps[index];bool revisit=!visited.Add(map);
                            phase="natural18-map10-room-"+visit;
                            Physical? revisitPhysical=revisit?Capture():null;
                            if(revisit)Need(actor.LoadedRooms.TryGetValue((xs[index],ys[index]),out uint loadedMap)&&loadedMap==map);
                            byte[][] roomFrames=entered;
                            if(visit>0){
                                int prior=visits[visit-1];
                                Need(Math.Abs(xs[prior]-xs[index])+Math.Abs(ys[prior]-ys[index])==1&&actor.Phase=="Dungeon"&&!actor.SettlementStarted);
                                roomFrames=await client.Exchange(45,[xs[index],ys[index]]);Need(Reply(roomFrames,45)&&Has(roomFrames,29));
                            }
                            actor=Actor();Need(actor.MapId==map&&actor.DungeonId==10&&actor.DungeonEnteredAt==entry&&(visit==0?actor.Phase=="DungeonSelect":actor.Phase is "DungeonSelect" or "Dungeon"));
                            var baseActors=Packets.BaseRoomMonsters(map);
                            Need(baseActors.Length==counts[index]&&baseActors.Select(x=>(int)x.Item1).SequenceEqual(Enumerable.Range(firstIds[index],counts[index]))&&
                                 baseActors.All(x=>x.Item2!=0&&x.Item3==20&&x.Item4!=5&&x.Item5!=1&&!Packets.IsExtendedFriend(map,x.Item1)));
                            var panel=Only(roomFrames,29);int alive=counts[index];
                            if(revisit){
                                // Source RoomVisitPacket compresses a previously C37-loaded cell
                                // into the exact mode-0 cached room body (no map/actor/drop list).
                                phase="natural18-map10-revisit-panel";
                                byte[] cached=new byte[16];
                                Array.Copy(Packets.StartMap(map,523124044u),cached,13);
                                cached[15]=byte.MaxValue;
                                Need(panel.SequenceEqual(cached)&&panel[0]==xs[index]&&panel[1]==ys[index]&&panel[13]==0);
                            }else Need(panel.Length>=23+22*alive&&panel[0]==xs[index]&&panel[1]==ys[index]&&BinaryPrimitives.ReadUInt32LittleEndian(panel.AsSpan(14))==map&&panel[18]==alive);
                            if(!revisit)for(int n=0;n<baseActors.Length;n++){
                                var expected=baseActors[n];int off=19+22*n;
                                Need(BinaryPrimitives.ReadUInt16LittleEndian(panel.AsSpan(off+6))==expected.Item1&&BinaryPrimitives.ReadUInt32LittleEndian(panel.AsSpan(off+8))==expected.Item2&&panel[off+12]==expected.Item3&&panel[off+13]==expected.Item4);
                            }
                            if(revisit)phase="natural18-map10-revisit-load";
                            var loaded=await client.Exchange(37,[]);actor=Actor();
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
                                Need(prior.Level<100&&WeeklyOnly()&&!StoryEntry.NoCombatExp(10));
                                uint expectedKill=store.GrowthContractExp(prior,checked(Packets.MonsterKillExp(mob.Item3,prior.Level,1.0,0)*2u),quest:false);
                                Need(expectedKill>0);
                                var existing=actor.GroundDrops.ToDictionary(x=>x.Key,x=>x.Value);
                                byte[] death=new byte[38];BitConverter.GetBytes((uint)mob.Item1).CopyTo(death,0);
                                var response=await client.Exchange(39,death);actor=Actor();kills++;
                                var after=Own(Capture());var exp=Only(response,37);
                                Need(Has(response,38)&&exp.Length>=9&&exp[0]==after.Level&&BinaryPrimitives.ReadUInt64LittleEndian(exp.AsSpan(1))==Packets.ClientExperience(after.Level,CharStore.GetExp(after))&&
                                     CharStore.GetExp(after)==CharStore.GetExp(prior)+expectedKill&&CharStore.GetFatigue(after)==paidFatigue&&
                                     CharStore.GetGold(after)==CharStore.GetGold(prior)&&CharStore.GetCera(after)==CharStore.GetCera(prior)&&Bag(after)==Bag(prior)&&
                                     actor.KilledByMap[map].Contains(mob.Item1)&&actor.Kills==kills);
                                var spawned=actor.GroundDrops.Where(x=>!existing.ContainsKey(x.Key)).ToArray();
                                Need(existing.All(x=>actor.GroundDrops.TryGetValue(x.Key,out var retained)&&retained==x.Value)&&spawned.All(x=>x.Value.Count>0&&x.Value.Map==map));
                                if(kills==1){actualRecommendedKill=Recommended(actor,after,false);Need(actualRecommendedKill&&!Recommended(actor,after,true));}
                                bool last=visit==visits.Length-1&&n==actualActors.Length-1;
                                int n31=response.Count(f=>f[0]==0&&Opcode(f)==31);Need(n31==(last?1:0));clears+=n31;
                                Need(actor.SettlementStarted==last&&!actor.SettlementPublished);
                                if(kills==1||last){
                                    var stable=Capture();var repeated=await client.Exchange(39,death);
                                    Need(!Has(repeated,31)&&!Has(repeated,34)&&!Has(repeated,35)&&Actor().Kills==kills);
                                    ExactPhysical(stable,Capture());
                                }
                            }
                            Need(actor.KilledByMap[map].SetEquals(baseActors.Select(x=>(uint)x.Item1)));
                        }
                        Need(kills==78&&clears==1&&actor.Kills==78&&actor.MapId==58605&&actor.SettlementStarted&&!actor.SettlementPublished&&actor.KilledByMap.Count==8);
                        phase="natural18-map10-settlement";
                        var weeklyBeforeClear=Capture();var beforeClear=Own(weeklyBeforeClear);
                        long observedEntry=actor.DungeonEnteredAt.UtcTicks;
                        Natural18WeeklyMap10Observation.VerifyMailboxRetained(baselineDoc,WeeklyObserved(weeklyBeforeClear,observedEntry));
                        Need(actualRecommendedKill&&Recommended(actor,beforeClear,false)&&!Recommended(actor,beforeClear,true)&&beforeClear.Level<100&&WeeklyOnly()&&!StoryEntry.NoCombatExp(10)&&!SummerFruit.HasClearElixir(beforeClear,DateTimeOffset.UtcNow)&&actor.AssaultPotionClears==0&&actor.JoannPotionClears==0);
                        uint clearBasis=checked(Packets.ClearExpFor(10,1.0,0)*3u);Need(clearBasis>0);
                        uint expectedClear=AdventureRules.ClearReward(clearBasis,actor.Adventure.Level);
                        int premiumRate=(actor.Perks.HasRewardGrade?20:0)+(actor.Perks.BlackDiamond?5:0);
                        expectedClear=checked((uint)((ulong)expectedClear*(uint)(100+premiumRate)/100));
                        var clear=await client.Exchange(46,new byte[16]);actor=Actor();var settled=Own(Capture());
                        bool actualRecommendedClear=Recommended(actor,settled,true);Need(actualRecommendedClear);
                        Need(Has(clear,34)&&Has(clear,35)&&!Reply(clear,46)&&actor.SettlementPublished&&CharStore.GetFatigue(settled)==paidFatigue&&
                             CharStore.GetGold(settled)==CharStore.GetGold(beforeClear)&&CharStore.GetCera(settled)==CharStore.GetCera(beforeClear)&&Bag(settled)==Bag(beforeClear));
                        var reward=Only(clear,35);
                        // N35 original fixed prefix L12765–12789. Free group 0, actual source
                        // random card from packet; no target item or gold supplied to any handler.
                        Need(reward.Length>=176&&reward[159]==2&&BinaryPrimitives.ReadUInt32LittleEndian(reward.AsSpan(160))==0);
                        uint clearExp=BinaryPrimitives.ReadUInt32LittleEndian(reward),gold=BinaryPrimitives.ReadUInt32LittleEndian(reward.AsSpan(164)),
                             item=BinaryPrimitives.ReadUInt32LittleEndian(reward.AsSpan(168)),count=BinaryPrimitives.ReadUInt32LittleEndian(reward.AsSpan(172));
                        Need(expectedClear>0&&clearExp==expectedClear&&CharStore.GetExp(settled)==CharStore.GetExp(beforeClear)+clearExp&&gold>0&&item>0&&count==1&&DungeonRewards.OrdinaryCardItem(item));
                        var settledPhysical=Capture();
                        Need(WeeklyOnly());
                        var weeklyAfterClear=WeeklyObserved(settledPhysical,observedEntry);
                        Natural18WeeklyMap10Observation.VerifyFirstClear(WeeklyObserved(weeklyBeforeClear,observedEntry),weeklyAfterClear);
                        var duplicate=await client.Exchange(46,new byte[16]);
                        Need(!Has(duplicate,34)&&!Has(duplicate,35));ExactPhysical(settledPhysical,Capture());
                        phase="natural18-map10-return";
                        var returned=await client.Exchange(42,[]);var home=Actor();var final=Capture();var saved=Own(final);
                        Need(Reply(returned,42)&&home.Phase=="Town"&&home.Town==40&&home.Area==7&&
                             CharStore.GetFatigue(saved)==paidFatigue&&CharStore.GetExp(saved)==CharStore.GetExp(settled)&&
                             CharStore.GetGold(saved)==CharStore.GetGold(settled)+gold&&CharStore.GetCera(saved)==CharStore.GetCera(settled)&&
                             Held(saved,item)==Held(settled,item)+1&&Bag(saved,item)==Bag(settled,item)&&
                             CharStore.GetCompletedQuests(saved).SequenceEqual(CharStore.GetCompletedQuests(settled))&&CharStore.GetCompletedQuests(saved).SequenceEqual(CharStore.GetCompletedQuests(initial))&&CharStore.GetAcceptedQuests(saved).Count==0&&final.Documents.Where(d=>d.Key!="auction-mailbox").SequenceEqual(past.Documents.Where(d=>d.Key!="auction-mailbox"))&&final.Accounts.SequenceEqual(past.Accounts));
                        Natural18WeeklyMap10Observation.VerifyMailboxRetained(weeklyAfterClear,WeeklyObserved(final,observedEntry));
                        phase="natural18-map10-reselect";
                        Need((await Step("natural18-map10-reselect-list",7,[],false)).Any(f=>f[0]==1&&Opcode(f)==7)&&Current(Capture())==null);
                        var retainedSelected=await Step("natural18-map10-reselect-role",4,[0,0],false);
                        Need(Reply(retainedSelected,4));
                        var retained=Capture();var retainedRole=Own(retained);var retainedActor=Actor();
                        // Ordinary C4 starts the actual normal login room, while the persisted
                        // previous public town remains available to its normal source exit.
                        Need(retainedRole.Id==initial.Id&&retainedActor.Phase=="Town"&&retainedActor.Town==38&&retainedActor.Area==1&&retainedActor.X==450&&retainedActor.Y==234&&retainedActor.Dir==5&&retainedActor.InLoginRoom&&retainedActor.SeriaEntryTown==0&&TownResume.Read(retainedRole) is {Town:40,Area:7}&&ChainDay(DateTimeOffset.UtcNow)==chainDay);
                        ExactPhysical(final,retained);
                        var retainedReady=await Step("natural18-weekly-retained-ready",1715,new byte[16],true);
                        Need(WeeklyOnly());ExactPhysical(final,Capture());
                        Natural18WeeklyMap10Observation.VerifyMailboxRetained(weeklyAfterClear,WeeklyObserved(Capture(),observedEntry));
                        Natural18WeeklyMap10Observation.VerifyFirstPanelChange(weeklyBeforePanel,Panel(retainedSelected,retainedReady));
                        return (preEntry.Level,retainedRole.Level,CharStore.GetExp(preEntry),CharStore.GetExp(retainedRole),fatigue,CharStore.GetFatigue(retainedRole),clearExp,actualRecommendedKill,actualRecommendedClear);
                    }
                                        Need(pastSubmitObserved);
                                        if(pastSubmitObserved){
                        var map10=await NormalMap10AfterCommittedPast(Capture());
                        File.WriteAllBytes(output,JsonSerializer.SerializeToUtf8Bytes(new{SourceCommit=Next3150Pin,RustCommit=Required("RUST_COMMIT"),ActualNatural3145HandIn=true,ActualMap6=true,ActualMap9=true,ActualMap7=true,Map7Rounds=m8Map7Rounds,ActualMap8=true,PriorScopeMap8Rounds=priorScopeRounds,AdditionalMap8Rounds=additionalRounds,ActualPastSubmit=true,ActualSkyPrerequisites=true,ActualPublicGate=true,ActualMap10=true,ActualRooms=8,ActualKills=78,OneSettlement=true,RealFreeCard=true,SameOwnerReselect=true,PriorLevel=map10.PriorLevel,FinalLevel=map10.FinalLevel,PriorExp=map10.PriorExp,FinalExp=map10.FinalExp,ExperienceDelta=map10.FinalExp-map10.PriorExp,ClearExperience=map10.ClearExp,PriorFatigue=map10.PriorFatigue,FinalFatigue=map10.FinalFatigue,ActualRecommendedKillPredicate=map10.RecommendedKill,ActualRecommendedClearPredicate=map10.RecommendedClear,ActualWeeklyOnly=true,ActualRecommendedReceipt=true,ActualWeeklyTask4Once=true,ActualRetainedWeeklyPanel=true,NoActivityRewardOrClaim=true,NoAdditionalTaskSubmit=true,NoAcceleration=true}));
                        Console.WriteLine("CSHARP_NATURAL18_WEEKLY_MAP10_SOURCE_PASS actual-past=1 actual-sky-prereqs=1 actual-public-gate=1 actual-map10=1 rooms=8 enemies=78 one-settlement=1 real-free-card=1 same-owner-reselect=1 recommended-kill-predicate="+(map10.RecommendedKill?1:0)+" recommended-clear-predicate="+(map10.RecommendedClear?1:0)+" weekly-only=true recommended-receipt=1 task4-once=1 retained-panel=1 no-activity-reward=true no-acceleration=true");
                        return;
                    }
                    File.WriteAllBytes(output,JsonSerializer.SerializeToUtf8Bytes(new{SourceCommit=Next3150Pin,RustCommit=Required("RUST_COMMIT"),ActualNatural3145HandIn=true,ActualMap6=true,ActualMap9=true,ActualMap7=true,Map7Rounds=m8Map7Rounds,ActualMap8=true,PriorScopeMap8Rounds=priorScopeRounds,AdditionalMap8Rounds=additionalRounds,PriorLevel=chainOrigin.Level,ActualFinalLevel=chainFinal.Level,PriorExp=CharStore.GetExp(chainOrigin),FinalExp=CharStore.GetExp(chainFinal),ExtraExperienceDelta=chainExperience,PriorFatigue=CharStore.GetFatigue(chainOrigin),FinalFatigue=CharStore.GetFatigue(chainFinal),ReachedNatural18=chainReached,StopReason=chainStop,PastPreviewObserved=pastPreviewObserved,PastPlanCount=pastPlanCount,SkyPrerequisitesPlanned=skyPrerequisitesPlanned,ActualPastSubmit=pastSubmitObserved,PastCarryEntries=pastCarryEntries,PriorNoAcceptedQuest=true,PostAcceptedCount=pastPostAcceptedCount,OnePastCommit=pastSubmitObserved,PastRepeatZero=pastRepeatZero,PastSameOwnerReselect=pastSameOwnerReselect,SkyPrerequisitesCompleted=skyPrerequisitesCompleted,PastSubmitStop=pastSubmitStop,NoNewMapEntry=true,NoExtraReward=true,NoAcceleration=true}));
                    Console.WriteLine("CSHARP_NATURAL18_MAP10_SOURCE_OBSERVED prior-scope-rounds="+priorScopeRounds+" additional-rounds="+additionalRounds+" reached-level18="+(chainReached?1:0)+" preview="+(pastPreviewObserved?1:0)+" plan-count="+pastPlanCount+" sky-prereqs-planned="+(skyPrerequisitesPlanned?1:0)+" growth-stop="+chainStop+" submit-stop="+pastSubmitStop+" no-task-submit=true no-new-map-entry=true no-acceleration=true");
                    return;
                }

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
                if(earnedCoat){
                    int coatStart=cases.Count;
                    var coat=await Natural3145EarnedCoat.ContinueAsync(store,Capture,Role,Current,Step,label=>phase=label);
                    phase="earned-coat-summary";
                    Need(cases.Count-coatStart==4&&coat.Equipped==1&&coat.ReplayZero==1&&coat.Reselect==1&&coat.Level>=5);
                    if(earnedCoatCompare){
                        Need(handInStart==92&&coatStart==106&&storyReadiness.Count==46&&handInFacts.Count==14&&coatReplies.Count==2);
                        // Same-run private ordinary prior and actual current coat evidence;
                        // no account credential, raw full world, or external artifact.
                        var privateReceipt=new{
                            SourceCommit=Next3150Pin,RustCommit=Required("RUST_COMMIT"),InitialAccounts=initial.Accounts.Length,
                            InitialCharacters=initial.Characters.Length,Cases=cases.Take(46),Final=preconditionFinal,TutorialWear=tutorialWear,
                            StoryCases=cases.Skip(46).Take(handInStart-46),StoryReadiness=storyReadiness,StoryReturnLocation=storyReturnLocation,
                            Rooms=normalRooms.Length,Kills=storyKills,Clear=storyClears,Ready=storyReady,Settled=1,Card=1,Reselect=1,
                            ClearExperience=clearExp,NaturalDropsObserved=dropCount,NaturalWearChanges=wearCount,WearLimits=CharStore.GetEquipment(selected)
                                .Where(e=>e.ItemId is >0 and <=int.MaxValue)
                                .Select(e=>new{Part=e.EquipSlot,Item=e.ItemId,Max=RepairCatalog.MaxDurability((int)e.ItemId)}),
                            HandIn=handIn,HandInCaseCount=14,HandInCases=cases.Skip(handInStart).Take(14),HandInFacts=handInFacts,
                            ArchivePreserved=true,EarnedCoat=coat,CoatCases=cases.Skip(coatStart),CoatReplies=coatReplies
                        };
                        if(earnedCoatFameCompare){
                            Need(coatFame.Count==2);
                            var outputNode=JsonSerializer.SerializeToNode(privateReceipt)!.AsObject();
                            outputNode["CoatFame"]=JsonSerializer.SerializeToNode(coatFame);
                            File.WriteAllBytes(output,JsonSerializer.SerializeToUtf8Bytes(outputNode));
                        }else File.WriteAllBytes(output,JsonSerializer.SerializeToUtf8Bytes(privateReceipt));
                    }else File.WriteAllBytes(output,JsonSerializer.SerializeToUtf8Bytes(new{
                        SourceCommit=Next3150Pin,RustCommit=Required("RUST_COMMIT"),Actual3145=true,ActualEarnedCoat=400080187,
                        MinimumLevel=5,ActualLevel=coat.Level,PhysicalSwap=1,ReplayZero=1,Reselect=1,NoFixtureGrant=true
                    }));
                    Console.WriteLine("CSHARP_NATURAL_3145_EARNED_COAT_PASS actual_3145=1 earned_coat=1 level_minimum=5 equipped=1 replay_zero=1 reselect=1");
                    if(earnedCoatFameCompare)Console.WriteLine("CSHARP_CAP_STG02_NATURAL_COAT_FAME_PASS before=16 after=38 missing=0 read-only=2 threshold-attained=0");
                    return;
                }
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
    Console.WriteLine("CSHARP_NATURAL18_MAP10_FAIL phase="+phase);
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
