using FreshRoot;
using MySqlConnector;
using System.Reflection;
using System.Text;
using System.Text.Json;
using System.Text.Json.Nodes;
using System.Text.RegularExpressions;

internal static class WisdomFlow
{
    const BindingFlags Instance=BindingFlags.Instance|BindingFlags.NonPublic;
    const BindingFlags Static=BindingFlags.Static|BindingFlags.NonPublic;
    internal static string Stage="preflight";
    private sealed class FaultStream:MemoryStream
    {
        internal int? Stop;internal ushort? StopOpcode;internal int Written;internal bool Armed;
        internal Func<object>? Observe;
        internal readonly List<object> Published=new();
        private void Frame(ReadOnlySpan<byte> bytes){if(Armed&&(Written==Stop||StopOpcode.HasValue&&bytes.Length>=3&&BitConverter.ToUInt16(bytes[1..3])==StopOpcode))throw new IOException("isolated wisdom publication");base.Write(bytes);if(Armed)Written++;if(Observe!=null)Published.Add(new{Frame=bytes.ToArray(),State=Observe()});}
        public override ValueTask WriteAsync(ReadOnlyMemory<byte> bytes,CancellationToken token=default){Frame(bytes.Span);return ValueTask.CompletedTask;}
        public override Task WriteAsync(byte[] bytes,int offset,int count,CancellationToken token){Frame(bytes.AsSpan(offset,count));return Task.CompletedTask;}
    }
    internal static async Task Read(string output,bool publication=false,bool roomPublication=false,bool hostFlow=false,bool settlementPublication=false,bool settlementFaults=false,bool petFlow=false,bool guildFlow=false,bool guildFaults=false,bool pickupFlow=false,bool pickupFaults=false,bool pickupPublication=false,bool inventoryBoundary=false,bool lifeFlow=false,bool lifeFaults=false,bool lifePublication=false,bool lifePositive=false,bool guildWeekShop=false,bool guildWeekPaid=false,bool guildNaturalWeek=false)
    {
        Encoding.RegisterProvider(CodePagesEncodingProvider.Instance);
        string connection=Environment.GetEnvironmentVariable("CN100_MYSQL_CONNECTION")??"";
        var options=new MySqlConnectionStringBuilder(connection);
        if(options.Server!="127.0.0.1"||options.Port!=33360||!Regex.IsMatch(options.UserID,"^cn100_wisdom_[a-f0-9]{12}$")||!Regex.IsMatch(options.Database,"^dnf100_wisdom_source_[0-9]{23}$"))throw new InvalidDataException("Explicit isolated Wisdom database");
        var directory=Path.GetDirectoryName(Path.GetFullPath(output))!;
        var config=new AppConfig();CharStore.InitializeMySql(config);
        var log=new FileLog(Path.Combine(directory,"source-log"));var store=new CharStore(config,log,Path.Combine(directory,"source-world"));
        if(store.Counts()!=(0,0))throw new InvalidDataException("Fresh Wisdom source schema");
        using var sql=new MySqlConnection(connection);sql.Open();
        string Scalar(string command){using var q=new MySqlCommand(command,sql);return Convert.ToString(q.ExecuteScalar())!;}
        JsonElement[] Rows(string command){using var q=new MySqlCommand(command,sql);using var r=q.ExecuteReader();var result=new List<JsonElement>();while(r.Read())result.Add(JsonSerializer.Deserialize<JsonElement>(r.GetString(0)));return result.ToArray();}
        object Snapshot()=>new{Accounts=Rows("SELECT snapshot_json FROM cn100_accounts ORDER BY ordinal_value"),Characters=Rows("SELECT snapshot_json FROM cn100_characters ORDER BY ordinal_value"),Revision=long.Parse(Scalar("SELECT revision FROM cn100_world WHERE singleton=1")),Globals=JsonSerializer.Deserialize<JsonElement>(Scalar("SELECT globals_json FROM cn100_world WHERE singleton=1")),Documents=Rows("SELECT JSON_OBJECT('Key',document_key,'Revision',revision,'Payload',CAST(payload AS JSON)) FROM cn100_documents ORDER BY document_key")};
        JsonElement Adventure(GameSession s)=>JsonSerializer.SerializeToElement(new{s.AdventureOwner,s.AdventureDay,s.Adventure,s.LastMasteryExperience,s.ChallengeMasteryLevel,s.LastChallengeState,s.ChallengeAwardPending,s.AradRefreshAt,Challenge1763=s.ChallengeRows==null?null:Packets.AdventureChallenges(s.ChallengeRows,s.FeaturedChallenge)});
        var dispatch=typeof(GameServer).GetMethod("DispatchTestSerializedAsync",Instance)!;
        var commit=typeof(CharStore).GetMethod("CommitCharacterState",Instance,null,[typeof(CharRow),typeof(string)],null)!;
        var save=typeof(CharStore).GetMethod("SaveRosterRow",Instance)!;
        var file=typeof(CharStore).GetField("_file",Instance)!;
        JsonElement Runtime(GameSession s)=>JsonSerializer.SerializeToElement(new{s.Phase,s.Town,s.Area,s.X,s.Y,s.Dir,s.PreDungeonTown,s.PreDungeonArea,s.PreDungeonX,s.PreDungeonY,s.PreDungeonDir,s.NeedTownAvatarResend,s.TownAvatarRefreshPending,s.AcceptedQuests,s.DungeonId,s.DungeonDifficulty,s.MapId,s.Room,PendingRoom=s.PendingRoom is {} pending?new uint[]{pending.X,pending.Y,pending.Map}:null,LoadedRooms=s.LoadedRooms.Select(p=>new uint[]{p.Key.X,p.Key.Y,p.Value}).ToArray(),DungeonEnteredAtTicks=s.DungeonEnteredAt.UtcTicks,s.WisdomBossMap,s.WisdomPillarInitialized,s.WisdomLootGranted,WisdomRewardPlan=s.WisdomRewardPlan is {} p?new{p.NativeType,p.PillarType,Rewards=p.Rewards.Select(r=>new[]{r.Item,r.Count}).ToArray()}:null,WisdomLootPlan=s.WisdomLootPlan?.Select(r=>new[]{r.Item,r.Count}).ToArray(),s.Kills,s.RoomKills,s.KilledByMap,s.GroundDrops,s.SettlementStarted,s.SettlementPublished,s.PlayerDead,PaidRevivalEntryTicks=s.PaidRevivalEntry.UtcTicks,s.PotionReadyAt,s.TransportFailed,s.BackpackInitSent,RoomLoad=s.RoomLoad!=null,s.EntryPetSerial,s.PetFatiguePaid,s.MaterialRunPaid,s.PcRoomBuff,s.PrivilegeBuffEntry});
        var families=new List<object>();object? pickupFacts=null;
        var scenarios=lifePositive
            ? Enumerable.Range(0,2).Select(index=>(Difficulty:(byte)0,Stop:index,Target:"lifep")).ToArray()
            : lifePublication
            ? Enumerable.Range(0,5).Select(index=>(Difficulty:(byte)0,Stop:index,Target:"lifeio")).ToArray()
            : lifeFlow
            ? Enumerable.Range(0,3).Select(index=>(Difficulty:(byte)0,Stop:index,Target:"life")).ToArray()
            : inventoryBoundary
            ? Enumerable.Range(0,2).Select(index=>(Difficulty:(byte)0,Stop:index,Target:"inv")).ToArray()
            : pickupFaults
            ? Enumerable.Range(0,3).Select(index=>(Difficulty:(byte)0,Stop:index,Target:"pickup-fault")).ToArray()
            : pickupPublication
            ? Enumerable.Range(0,4).Select(index=>(Difficulty:(byte)0,Stop:index,Target:"pickup-io")).ToArray()
            : guildWeekShop
            ? new[]{(Difficulty:(byte)0,Stop:0,Target:"guild")}
            : guildFlow
            ? Enumerable.Range(0,3).Select(index=>(Difficulty:(byte)0,Stop:index,Target:"guild")).ToArray()
            : petFlow && !(settlementFaults||settlementPublication)
            ? Enumerable.Range(0,4).Select(index=>(Difficulty:(byte)0,Stop:index,Target:"pet")).ToArray()
            : settlementFaults
            ? Enumerable.Range(0,3).Select(stop=>(Difficulty:(byte)0,Stop:stop,Target:"settle-pieces")).ToArray()
            : settlementPublication
            ? Enumerable.Range(0,petFlow?15:7).Select(stop=>(Difficulty:(byte)0,Stop:stop,Target:"settle-pieces")).ToArray()
            : roomPublication
            ? new[]{("first-load",0),("first-load",1),("first-load",2),("first-load",3),("first-load",10),("boss-room",0),("boss-room",1),("boss-room",2),("boss-room",3)}.Select(p=>(Difficulty:(byte)0,Stop:p.Item2,Target:p.Item1)).ToArray()
            : publication ? new[]{0,1,2,39,40,41}.Select(stop=>(Difficulty:(byte)0,Stop:stop,Target:"entry")).ToArray()
            : new[]{(Difficulty:(byte)0,Stop:-1,Target:"none"),(Difficulty:(byte)1,Stop:-1,Target:"none")};
        foreach(var scenario in scenarios)
        {
            byte difficulty=scenario.Difficulty;
            Stage="wisdom-family-"+difficulty;
            string owner="wisdom_owner_"+difficulty+(lifeFlow||inventoryBoundary||pickupFaults||pickupPublication||guildFlow||petFlow||roomPublication||settlementPublication||settlementFaults?"_"+scenario.Target.Replace('-','_')+"_f"+scenario.Stop:publication?"_f"+scenario.Stop:"");
            string password="wisdom-fixture-only";
            if(guildWeekShop)
            {
                owner=Environment.GetEnvironmentVariable("F082_FIXTURE_OWNER")??"";
                password=Environment.GetEnvironmentVariable("F082_FIXTURE_PASSWORD")??"";
                if(!Regex.IsMatch(owner,"^f082_[a-f0-9]{12}$")||!Regex.IsMatch(password,"^[a-f0-9]{48}$"))throw new InvalidDataException("Explicit disposable guild week fixture");
            }
            if(!store.CreateAccount(owner,password))throw new InvalidDataException("Wisdom fixture owner");
            var created=store.CreateCharacter(owner,"WisdomOwner"+(lifeFlow||inventoryBoundary||pickupFaults||pickupPublication||guildFlow||petFlow||roomPublication||settlementPublication||settlementFaults?families.Count:publication?scenario.Stop:difficulty),0,0,0)!;
            // Existing normal character with the actual gate and door quests completed.
            // Admission is still dispatched through the original complete C16 checks/payment.
            var state=JsonNode.Parse(created.StateJson)!.AsObject();
            state["tutorial_finished"]=true;state["completed_quests"]=new JsonArray(12173,12177);state["accepted_quests"]=new JsonArray();
            state["inventory"]=new JsonArray(new JsonArray(3,10312874,36));
            if(lifeFlow&&(scenario.Stop>0||lifeFaults||lifePositive)){state["inventory"]!.AsArray().Add(new JsonArray(1,1,scenario.Stop==1||lifeFaults||lifePositive?2:1));if(scenario.Stop==2||lifePublication&&scenario.Stop==4||lifePositive&&scenario.Stop==1)state["inventory"]!.AsArray().Add(new JsonArray(65,1,1));}
            state["fatigue"]=156;state["fatigue_day"]=CharStore.FatigueDay(DateTimeOffset.UtcNow);
            if(hostFlow){state["level"]=96;state["exp"]=CharStore.TotalExpForLevel(96);}
            if(guildFlow)state["gold"]=500000;
            if(petFlow){
                int petCase=settlementFaults||settlementPublication?2:scenario.Stop;
                var pet=PetProgress.New(1000,petCase==2?63000u:63008u,71);
                var thresholds=(uint[])typeof(PetProgress).GetField("Thresholds",Static)!.GetValue(null)!;
                if(petCase==1)pet=pet with{Level=50,Exp=thresholds[48],ExpHundredths=99};
                if(petCase==2)pet=pet with{Level=19,Exp=314};
                if(petCase==3)pet=pet with{Satiety=0};
                state["pet_inventory"]=JsonSerializer.SerializeToNode(new[]{pet});
            }
            if(guildFlow&&scenario.Stop==2)state["pet_inventory"]=JsonSerializer.SerializeToNode(new[]{PetProgress.New(1000,63000,71) with{Level=19,Exp=314}});
            var staged=created with{Level=96,StateJson=state.ToJsonString()};
            var all=(System.Collections.IEnumerable)file.GetValue(store)!.GetType().GetProperty("Characters")!.GetValue(file.GetValue(store))!;
            int index=all.Cast<CharRow>().ToList().FindIndex(r=>r.Id==created.Id);save.Invoke(store,[index,staged]);
            if(inventoryBoundary||lifePositive){
                var current=store.FindCharacter(created.Id)!;
                var bag=CharStore.GetInventory(current);bag.Add((363,3033,23));
                if(inventoryBoundary&&scenario.Stop==1)for(int slot=121;slot<=152;slot++)bag.Add((slot,10313659,1));
                var inventory=typeof(CharStore).GetMethod("WithInventory",Static,null,[typeof(string),typeof(List<(int,long,long)>)],null)!;
                string next=(string)inventory.Invoke(null,[current.StateJson,bag])!;
                var committed=(CharRow?)commit.Invoke(store,[current,next]);
                if(committed==null||CharStore.GetInventory(store.FindCharacter(created.Id)!).Single(i=>i.Slot==363).Count!=23)throw new InvalidDataException("Actual canonical shared-material commit");
            }
            if(guildFlow){
                var built=store.GuildDo(store.FindCharacter(created.Id)!,GuildAction.Create,DateTimeOffset.UtcNow,text:"WisdomGuild"+families.Count);
                if(!built.Ok)throw new InvalidDataException("Original qualified guild creation");
                if(scenario.Stop>0&&!store.GuildDo(built.Row,GuildAction.Goal,DateTimeOffset.UtcNow).Ok)throw new InvalidDataException("Original solo guild goal");
            }
            var game=new GameServer(config,store,log,new AuthPending());using var wire=new FaultStream();
            if(pickupFlow)pickupFacts=new{JourneyVisible=(bool)typeof(GameServer).GetMethod("VisibleTogether",Instance)!.Invoke(game,[new ushort[]{389}])!,PickupRules=JsonSerializer.SerializeToElement(store.OperatingRules().Pickup)};
            var actor=new GameSession{Authed=true,Account=owner,Roster=store.ListCharacters(owner),Phase="CharacterList",Town=38,Area=1,Stream=wire,Perks=SoloPerks.Legacy,GamePort=10019,IsLoopback=true};
            var steps=new List<object>();
            async Task<byte[][]> Step(string name,ushort op,byte[] body)
            {
                Stage=name;
                var before=Snapshot();var beforeRuntime=Runtime(actor);var beforeAdventure=Adventure(actor);var beforeRow=actor.Selected;bool rawMatchesCurrent=beforeRow!=null&&store.FindCharacter(beforeRow.Id)?.StateJson==beforeRow.StateJson;long now=DateTimeOffset.UtcNow.ToUnixTimeSeconds();long clockBefore=DateTimeOffset.UtcNow.UtcTicks;
                wire.SetLength(0);wire.Position=0;
                wire.Published.Clear();
                wire.Observe=hostFlow?()=>new{Sql=Snapshot(),Selected=actor.Selected,Runtime=Runtime(actor),Adventure=Adventure(actor)}:null;
                if((publication||roomPublication||settlementPublication)&&name==scenario.Target){wire.Armed=true;wire.Stop=scenario.Stop;wire.Written=0;}
                var a=new object?[dispatch.GetParameters().Length];a[0]=wire;a[1]=actor;a[2]="wisdom-source-flow";a[3]=op;a[4]=body;
                string? error=null;
                try{await(Task)dispatch.Invoke(game,a)!;}catch(Exception e){error=e.GetBaseException().GetType().Name;if(!(lifePublication&&name=="life-publication")&&!(pickupPublication&&name==scenario.Target)&&!guildFaults&&(!(publication||roomPublication||settlementPublication||settlementFaults)||name!=scenario.Target))throw;}
                finally{wire.Observe=null;}
                using var input=new MemoryStream(wire.ToArray(),false);var frames=new List<byte[]>();while(input.Position<input.Length)frames.Add(await Wire.ReadServerFrameAsync(input,CancellationToken.None));
                steps.Add(new{Name=name,Opcode=op,Body=body,Now=now,ClockBefore=clockBefore,ClockAfter=DateTimeOffset.UtcNow.UtcTicks,Error=error,RawMatchesCurrent=rawMatchesCurrent,Before=before,After=Snapshot(),Row=beforeRow,SelectedAfter=actor.Selected,RuntimeBefore=beforeRuntime,RuntimeAfter=Runtime(actor),AdventureBefore=beforeAdventure,AdventureAfter=Adventure(actor),Frames=frames,Published=wire.Published.ToArray()});
                return frames.ToArray();
            }
            await Step("select",4,[0,0]);if(actor.Selected?.Id!=created.Id)throw new InvalidDataException("Original Wisdom C4");
            await Step("ready",1715,[]);
            await Step("movement",35,[44,1,250,0,5,0,0]);
            byte[] area=new byte[10];BitConverter.TryWriteBytes(area,78u);area[4]=0;BitConverter.TryWriteBytes(area.AsSpan(5),(ushort)300);BitConverter.TryWriteBytes(area.AsSpan(7),(ushort)250);area[9]=5;
            await Step("wisdom-gate",36,area);
            if(actor.Town!=78||actor.Area!=0)throw new InvalidDataException("Original Wisdom C36 gate");
            var entryBefore=actor.Selected!;long stones=CharStore.GetInventory(entryBefore).Where(r=>r.ItemId==10312874).Sum(r=>r.Count);int fatigue=CharStore.GetFatigue(entryBefore);
            byte[] entry=new byte[5];BitConverter.TryWriteBytes(entry,100000151u);entry[4]=difficulty;
            var entryFrames=await Step("entry",16,entry);
            if(publication){
                var observed=JsonSerializer.SerializeToElement(steps[^1]);
                if(observed.GetProperty("Error").GetString()!="IOException"||entryFrames.Length!=scenario.Stop||CharStore.GetInventory(actor.Selected!).Where(r=>r.ItemId==10312874).Sum(r=>r.Count)!=stones-18)throw new InvalidDataException("Original paid Wisdom publication prefix");
                families.Add(new{Difficulty=difficulty,Stop=scenario.Stop,Owner=owner,Created=created,Seed=staged,Commands=steps});continue;
            }
            if(actor.DungeonId!=100000151||actor.MapId!=100000221||actor.Phase!="DungeonSelect"||actor.WisdomRewardPlan==null||actor.WisdomPillarInitialized)throw new InvalidDataException("Original paid Wisdom entry");
            if(CharStore.GetInventory(actor.Selected!).Where(r=>r.ItemId==10312874).Sum(r=>r.Count)!=stones-18||CharStore.GetFatigue(actor.Selected!)!=Math.Max(0,fatigue-8))throw new InvalidDataException("Original Wisdom debit");
            if(lifeFlow){await Step("life-before-load-death",40,new byte[6]);await Step("life-before-load-revive",41,BitConverter.GetBytes((ushort)created.Id));if(actor.PlayerDead)throw new InvalidDataException("Original select phase cannot die");}
            bool RoomFailure(){var observed=JsonSerializer.SerializeToElement(steps[^1]);if(observed.GetProperty("Error").GetString()!="IOException"||observed.GetProperty("Frames").GetArrayLength()!=scenario.Stop)throw new InvalidDataException("Original Wisdom room publication prefix");families.Add(new{Difficulty=difficulty,Stop=scenario.Stop,Target=scenario.Target,Owner=owner,Created=created,Seed=staged,Commands=steps});return true;}
            await Step("first-load",37,[]);
            if(roomPublication&&scenario.Target=="first-load"&&RoomFailure())continue;
            if(lifeFlow){
                long Coins()=>CharStore.GetInventory(actor.Selected!).Where(i=>i.ItemId==1).Sum(i=>i.Count);
                if(lifePublication){
                    bool death=scenario.Stop==0;
                    if(!death)await Step("life-death",40,new byte[6]);
                    int stop=death?0:scenario.Stop-1;
                    wire.Armed=true;wire.Stop=stop;wire.Written=0;
                    await Step("life-publication",death?(ushort)40:(ushort)41,death?new byte[6]:BitConverter.GetBytes((ushort)created.Id));
                    var observed=JsonSerializer.SerializeToElement(steps[^1]);
                    long delta=observed.GetProperty("After").GetProperty("Revision").GetInt64()-observed.GetProperty("Before").GetProperty("Revision").GetInt64();
                    if(delta!=(death?0:1)||actor.PlayerDead!=death||observed.GetProperty("Frames").GetArrayLength()!=stop||!actor.TransportFailed)throw new InvalidDataException("Original life publication durable/runtime prefix");
                    if((observed.GetProperty("Error").ValueKind!=JsonValueKind.Null)!=!death)throw new InvalidDataException("Original life SendToSession catch boundary");
                    families.Add(new{Difficulty=difficulty,LifeStop=stop,LifeDeath=death,Owner=owner,Created=created,Seed=staged,Commands=steps});continue;
                }
                if(lifeFaults){
                    await Step("life-death",40,new byte[6]);
                    if(scenario.Stop<2){
                        string trigger=scenario.Stop==0?$"BEFORE UPDATE ON cn100_characters FOR EACH ROW BEGIN IF NEW.character_id={created.Id} THEN SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='isolated wisdom life role'; END IF; END":"AFTER UPDATE ON cn100_world FOR EACH ROW BEGIN IF NEW.revision<>OLD.revision THEN SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='isolated wisdom life world'; END IF; END";
                        using var q=new MySqlCommand("CREATE TRIGGER wisdom_life_fault "+trigger,sql);q.ExecuteNonQuery();
                    }else{
                        var current=store.FindCharacter(created.Id)!;
                        var indented=current with{StateJson=JsonNode.Parse(current.StateJson)!.ToJsonString(new JsonSerializerOptions{WriteIndented=true})};
                        var rows=(System.Collections.IEnumerable)file.GetValue(store)!.GetType().GetProperty("Characters")!.GetValue(file.GetValue(store))!;
                        save.Invoke(store,[rows.Cast<CharRow>().ToList().FindIndex(r=>r.Id==created.Id),indented]);
                        if(store.FindCharacter(created.Id)!.StateJson==actor.Selected!.StateJson||!JsonNode.DeepEquals(JsonNode.Parse(store.FindCharacter(created.Id)!.StateJson),JsonNode.Parse(actor.Selected.StateJson)))throw new InvalidDataException("Original life literal CAS witness");
                    }
                    long faultCoins=Coins();
                    try{await Step("life-store-fault",41,BitConverter.GetBytes((ushort)created.Id));}
                    finally{if(scenario.Stop<2){using var q=new MySqlCommand("DROP TRIGGER wisdom_life_fault",sql);q.ExecuteNonQuery();}}
                    var observed=JsonSerializer.SerializeToElement(steps[^1]);
                    if(observed.GetProperty("After").GetProperty("Revision").GetInt64()!=observed.GetProperty("Before").GetProperty("Revision").GetInt64()||!actor.PlayerDead||Coins()!=faultCoins||observed.GetProperty("Error").ValueKind!=JsonValueKind.Null)throw new InvalidDataException("Original caught coin save or raw CAS");
                    await Step("life-store-retry",41,BitConverter.GetBytes((ushort)created.Id));
                    if(actor.PlayerDead!=(scenario.Stop==2)||Coins()!=faultCoins-(scenario.Stop==2?0:1))throw new InvalidDataException("Original coin retry once");
                    families.Add(new{Difficulty=difficulty,LifeFault=scenario.Stop,Owner=owner,Created=created,Seed=staged,Commands=steps});continue;
                }
                await Step("life-alive-revive",41,BitConverter.GetBytes((ushort)created.Id));
                await Step("life-short-death",40,new byte[5]);if(actor.PlayerDead)throw new InvalidDataException("Original short death ignored");
                await Step("life-death",40,new byte[6]);if(!actor.PlayerDead||actor.PotionReadyAt.Count!=0)throw new InvalidDataException("Original death state and cooldown clear");
                if(lifePositive){
                    await Step("life-dead-load",37,[]);if(!actor.PlayerDead)throw new InvalidDataException("Original repeated loading preserves death");
                    uint map=actor.MapId;
                    var sameRoom=await Step("life-dead-same-room",45,[0,0]);
                    var nextRoom=await Step("life-dead-other-room",45,[1,0]);
                    if(sameRoom.Length!=1||sameRoom[0][16]!=1||nextRoom.Length!=1||nextRoom[0][16]!=0||actor.MapId!=map||!actor.PlayerDead)throw new InvalidDataException("Original dead same-cell replay and blocked transition");
                }
                await Step("life-death-repeat",40,new byte[6]);
                long coins=Coins();await Step("life-other-target",41,BitConverter.GetBytes((ushort)(created.Id+1)));
                await Step("life-self-revive",41,BitConverter.GetBytes((ushort)created.Id));
                if(actor.PlayerDead!=(coins==0)||Coins()!=Math.Max(0,coins-1)||(coins>0&&actor.PaidRevivalEntry!=actor.DungeonEnteredAt))throw new InvalidDataException("Original self revival coin and run ledger");
                await Step("life-self-repeat",41,BitConverter.GetBytes((ushort)created.Id));
                long firstRun=actor.DungeonEnteredAt.UtcTicks;
                await Step("life-return",42,[]);if(actor.PlayerDead||actor.Phase!="Town")throw new InvalidDataException("Original dead/alive return clears death");
                await Step("life-return-movement",35,[44,1,250,0,5,0,0]);await Step("life-return-gate",36,area);
                long beforeStones=CharStore.GetInventory(actor.Selected!).Where(i=>i.ItemId==10312874).Sum(i=>i.Count);
                await Step("life-reenter",16,entry);
                if(actor.DungeonEnteredAt.UtcTicks<=firstRun||actor.PlayerDead||actor.Phase!="DungeonSelect"||CharStore.GetInventory(actor.Selected!).Where(i=>i.ItemId==10312874).Sum(i=>i.Count)!=beforeStones-18)throw new InvalidDataException("Original new paid run after return");
                await Step("life-reload",37,[]);await Step("life-final-return",42,[]);
                if(lifePositive){
                    await Step("life-positive-roster",7,[]);if(actor.Selected!=null)throw new InvalidDataException("Original C7 removes selection");
                    await Step("life-positive-c8",8,[]);await Step("life-positive-reselect",4,[0,0]);await Step("life-positive-ready",1715,[]);
                    if(actor.Selected?.Id!=created.Id||actor.PlayerDead||CharStore.GetInventory(actor.Selected).Single(i=>i.Slot==363).Count!=23)throw new InvalidDataException("Original positive view after C7 reselect");
                }
                families.Add(new{Difficulty=difficulty,LifeVariant=scenario.Stop,Owner=owner,Created=created,Seed=staged,Commands=steps});continue;
            }
            uint[] Enemies(uint map){var lazy=typeof(Packets).GetField("ExtendedQuestRooms",Static)!.GetValue(null)!;var rooms=(System.Collections.IDictionary)lazy.GetType().GetProperty("Value")!.GetValue(lazy)!;return JsonSerializer.SerializeToElement(rooms[map]).GetProperty("Enemies").EnumerateArray().Select(v=>v.GetUInt32()).ToArray();}
            byte[] Death(uint id){var body=new byte[38];BitConverter.TryWriteBytes(body,id);return body;}
            await Step("old-map-pillar",39,Death(Packets.WisdomRewardActor(actor.WisdomBossMap)));
            foreach(uint enemy in Enemies(actor.MapId))await Step("first-enemy-"+enemy,39,Death(enemy));
            await Step("boss-room",45,[1,0]);
            if(roomPublication&&scenario.Target=="boss-room"&&RoomFailure())continue;
            if(actor.MapId!=actor.WisdomBossMap||!actor.WisdomPillarInitialized)throw new InvalidDataException("Original Wisdom pillar initialized by C45");
            await Step("boss-load",37,[]);
            uint pillar=Packets.WisdomRewardActor(actor.MapId);await Step("pillar-before-clear",39,Death(pillar));
            if(actor.WisdomLootGranted)throw new InvalidDataException("Original pillar waits ordinary enemies");
            foreach(uint enemy in Enemies(actor.MapId))await Step("boss-enemy-"+enemy,39,Death(enemy));
            if(actor.SettlementStarted||actor.WisdomLootGranted)throw new InvalidDataException("Original no clear before pillar");
            int kills=actor.Kills;var groundBefore=actor.GroundDrops.Keys.ToHashSet();
            var grant=await Step("pillar-grant",39,Death(pillar));
            if(!actor.WisdomLootGranted||!actor.SettlementStarted||actor.Kills!=kills||grant.Count(f=>f[0]==0&&BitConverter.ToUInt16(f,1)==38)!=1)throw new InvalidDataException("Original single carrying pillar report");
            if(actor.GroundDrops.Count<groundBefore.Count+actor.WisdomLootPlan!.Count)throw new InvalidDataException("Original retained pillar ground drops");
            var replay=await Step("pillar-repeat",39,Death(pillar));
            if(replay.Any(f=>f[0]==0&&BitConverter.ToUInt16(f,1)==38))throw new InvalidDataException("Original granted pillar silent repeat");
            uint? oldPickupKey=null;
            if(inventoryBoundary||lifePositive){
                if(CharStore.GetInventory(actor.Selected!).Single(i=>i.Slot==363).Count!=23)throw new InvalidDataException("Original paid run retains positive shared pool");
                var drop=actor.GroundDrops.Values.Single(d=>d.Map==actor.MapId&&d.Item==10313459&&!d.Picked);
                if(scenario.Stop==1&&CharStore.GetInventory(actor.Selected!).Count(i=>i.Slot is >=121 and <=152)!=32)throw new InvalidDataException("Original full effective material cells");
                long revision=long.Parse(Scalar("SELECT revision FROM cn100_world WHERE singleton=1"));
                var response=await Step("pickup-inventory",43,BitConverter.GetBytes(drop.Key));
                bool accepted=scenario.Stop==0;
                if(actor.GroundDrops[drop.Key].Picked!=accepted||long.Parse(Scalar("SELECT revision FROM cn100_world WHERE singleton=1"))!=revision+(accepted?1:0)||!response.Any(f=>f[0]==1&&BitConverter.ToUInt16(f,1)==43&&f[16]==(accepted?1:0)))throw new InvalidDataException("Original positive-pool full-bag pickup boundary");
                await Step("pickup-inventory-repeat",43,BitConverter.GetBytes(drop.Key));
                if(long.Parse(Scalar("SELECT revision FROM cn100_world WHERE singleton=1"))!=revision+(accepted?1:0))throw new InvalidDataException("Original inventory boundary repeat no write");
                await Step("settle-pieces",46,[]);await Step("settle-repeat",46,[]);await Step("exit",42,[]);
                if(actor.Phase!="Town"||CharStore.GetInventory(store.FindCharacter(created.Id)!).Single(i=>i.Slot==363).Count!=23)throw new InvalidDataException("Original positive pool survives clear and return");
                families.Add(new{Difficulty=difficulty,InventoryFull=scenario.Stop==1,Owner=owner,Created=created,Seed=staged,Commands=steps});continue;
            }
            if(pickupFaults||pickupPublication){
                var drop=actor.GroundDrops.Values.Single(d=>d.Map==actor.MapId&&d.Item==10313459&&!d.Picked);
                string receipt=$"pickup:{actor.DungeonEnteredAt.UtcTicks}:{drop.Key}";
                if(pickupFaults&&scenario.Stop<2){
                    string trigger=scenario.Stop==0
                        ? $"BEFORE UPDATE ON cn100_characters FOR EACH ROW BEGIN IF NEW.character_id={created.Id} AND JSON_EXTRACT(JSON_UNQUOTE(JSON_EXTRACT(NEW.snapshot_json,'$.StateJson')),'$.dungeon_reward_receipts.\"{receipt}\"')=true THEN SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='isolated wisdom pickup role'; END IF; END"
                        : "AFTER UPDATE ON cn100_world FOR EACH ROW BEGIN IF NEW.revision<>OLD.revision THEN SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='isolated wisdom pickup world'; END IF; END";
                    using var q=new MySqlCommand("CREATE TRIGGER wisdom_pickup_fault "+trigger,sql);q.ExecuteNonQuery();
                }
                if(pickupFaults&&scenario.Stop==2){
                    var current=store.FindCharacter(created.Id)!;
                    var same=JsonNode.Parse(current.StateJson)!;
                    var indented=current with{StateJson=same.ToJsonString(new JsonSerializerOptions{WriteIndented=true})};
                    var currentRows=(System.Collections.IEnumerable)file.GetValue(store)!.GetType().GetProperty("Characters")!.GetValue(file.GetValue(store))!;
                    int actualIndex=currentRows.Cast<CharRow>().ToList().FindIndex(r=>r.Id==created.Id);
                    save.Invoke(store,[actualIndex,indented]);
                    if(store.FindCharacter(created.Id)!.StateJson==actor.Selected!.StateJson||!JsonNode.DeepEquals(JsonNode.Parse(store.FindCharacter(created.Id)!.StateJson),JsonNode.Parse(actor.Selected.StateJson)))throw new InvalidDataException("Actual literal stale selected witness");
                }
                if(pickupPublication){wire.Armed=true;wire.Written=0;wire.Stop=scenario.Stop;}
                try{await Step(scenario.Target,43,BitConverter.GetBytes(drop.Key));}
                finally{if(pickupFaults&&scenario.Stop<2){using var q=new MySqlCommand("DROP TRIGGER wisdom_pickup_fault",sql);q.ExecuteNonQuery();}wire.Armed=false;}
                var observed=JsonSerializer.SerializeToElement(steps[^1]);
                long delta=observed.GetProperty("After").GetProperty("Revision").GetInt64()-observed.GetProperty("Before").GetProperty("Revision").GetInt64();
                if(pickupPublication){
                    if(delta!=1||!actor.GroundDrops[drop.Key].Picked||observed.GetProperty("Frames").GetArrayLength()!=scenario.Stop||observed.GetProperty("Error").GetString()!="IOException")throw new InvalidDataException("Actual committed pickup publication prefix");
                }else{
                    if(delta!=0||actor.GroundDrops[drop.Key].Picked||observed.GetProperty("Error").ValueKind!=JsonValueKind.Null||observed.GetProperty("Frames").GetArrayLength()!=1)throw new InvalidDataException("Actual pickup rollback or literal CAS failure");
                    await Step(scenario.Stop==2?"pickup-stale-repeat":"pickup-retry",43,BitConverter.GetBytes(drop.Key));
                    if(actor.GroundDrops[drop.Key].Picked!=(scenario.Stop!=2))throw new InvalidDataException("Actual pickup retry eligibility");
                }
                families.Add(new{Difficulty=difficulty,PickupFault=pickupFaults?(int?)scenario.Stop:null,PickupStop=pickupPublication?(int?)scenario.Stop:null,Owner=owner,Created=created,Seed=staged,Commands=steps});continue;
            }
            if(pickupFlow){
                await Step("pickup-short",43,[0]);await Step("pickup-unknown",43,BitConverter.GetBytes(uint.MaxValue));
                var drops=actor.GroundDrops.Values.Where(d=>d.Map==actor.MapId&&!d.Picked).ToArray();
                if(drops.Length==0)throw new InvalidDataException("Original paid pillar pickup ground");
                oldPickupKey=drops[0].Key;
                foreach(var drop in drops){
                    long revision=long.Parse(Scalar("SELECT revision FROM cn100_world WHERE singleton=1"));
                    var picked=await Step("pickup-"+drop.Key,43,BitConverter.GetBytes(drop.Key));
                    if(!actor.GroundDrops[drop.Key].Picked||!picked.Any(f=>f[0]==1&&BitConverter.ToUInt16(f,1)==43&&f[16]==1)||long.Parse(Scalar("SELECT revision FROM cn100_world WHERE singleton=1"))!=revision+1)throw new InvalidDataException("Original one committed pickup");
                    revision++;
                    await Step("pickup-repeat-"+drop.Key,43,BitConverter.GetBytes(drop.Key));
                    if(long.Parse(Scalar("SELECT revision FROM cn100_world WHERE singleton=1"))!=revision)throw new InvalidDataException("Original picked replay no second save");
                }
                await Step("pickup-clear-move-denied",45,[0,0]);
                if(actor.MapId!=actor.WisdomBossMap)throw new InvalidDataException("Original cleared Wisdom cannot leave reward room");
                await Step("pickup-after-denied-repeat",43,BitConverter.GetBytes(drops[0].Key));
            }
            if(difficulty==0){
                if(guildFaults){
                    if(scenario.Stop<2){
                        string condition=$"NOT(JSON_EXTRACT(NEW.globals_json,'$.Guilds.People.\"{created.Id}\".LastClear') <=> JSON_EXTRACT(OLD.globals_json,'$.Guilds.People.\"{created.Id}\".LastClear'))";
                        string timing=scenario.Stop==0?"BEFORE":"AFTER";
                        using var q=new MySqlCommand($"CREATE TRIGGER wisdom_guild_fault {timing} UPDATE ON cn100_world FOR EACH ROW BEGIN IF {condition} THEN SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='isolated wisdom guild'; END IF; END",sql);q.ExecuteNonQuery();
                    }else{wire.Armed=true;wire.StopOpcode=488;}
                }
                if(settlementFaults){
                    string condition=scenario.Stop switch{
                        0=>$"NOT(JSON_EXTRACT(NEW.globals_json,'$.AdventureAccounts.{owner}.EpicPieces') <=> JSON_EXTRACT(OLD.globals_json,'$.AdventureAccounts.{owner}.EpicPieces'))",
                        1=>$"NOT(JSON_EXTRACT(NEW.globals_json,'$.AdventureAccounts.{owner}.Record.Recommended') <=> JSON_EXTRACT(OLD.globals_json,'$.AdventureAccounts.{owner}.Record.Recommended'))",
                        _=>"NOT(JSON_EXTRACT(JSON_UNQUOTE(JSON_EXTRACT(NEW.snapshot_json,'$.StateJson')),'$.quest_clear_counts.\"9000\"') <=> JSON_EXTRACT(JSON_UNQUOTE(JSON_EXTRACT(OLD.snapshot_json,'$.StateJson')),'$.quest_clear_counts.\"9000\"'))"
                    };
                    string table=scenario.Stop==2?"cn100_characters":"cn100_world";
                    using var q=new MySqlCommand($"CREATE TRIGGER wisdom_settlement_fault BEFORE UPDATE ON {table} FOR EACH ROW BEGIN IF {condition} THEN SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='isolated wisdom stage'; END IF; END",sql);q.ExecuteNonQuery();
                }
                try{await Step("settle-pieces",46,[]);}finally{if(settlementFaults){using var q=new MySqlCommand("DROP TRIGGER wisdom_settlement_fault",sql);q.ExecuteNonQuery();}if(guildFaults&&scenario.Stop<2){using var q=new MySqlCommand("DROP TRIGGER wisdom_guild_fault",sql);q.ExecuteNonQuery();}wire.Armed=false;wire.StopOpcode=null;}
                if(guildFlow){
                    var observed=JsonSerializer.SerializeToElement(steps[^1]);string id=created.Id.ToString();
                    var b=observed.GetProperty("Before");var a=observed.GetProperty("After");
                    var beforeMember=b.GetProperty("Globals").GetProperty("Guilds").GetProperty("People").GetProperty(id);
                    var afterMember=a.GetProperty("Globals").GetProperty("Guilds").GetProperty("People").GetProperty(id);
                    long gain=afterMember.GetProperty("Points").GetInt64()-beforeMember.GetProperty("Points").GetInt64();
                    bool failed=guildFaults&&scenario.Stop<2;
                    if(a.GetProperty("Revision").GetInt64()-b.GetProperty("Revision").GetInt64()!=(failed?3:4)||gain!=(failed?0:scenario.Stop>0?15:10)||(!failed&&afterMember.GetProperty("LastClear").GetInt64()!=actor.DungeonEnteredAt.UtcTicks))throw new InvalidDataException("Original independent guild clear ledger");
                    if(guildFaults){
                        if((observed.GetProperty("Error").ValueKind!=JsonValueKind.Null)!=(scenario.Stop==2))throw new InvalidDataException("Original guild feedback failure boundary");
                        if(scenario.Stop<2)await Step("settle-retry",46,[]);
                        families.Add(new{Difficulty=difficulty,GuildFault=scenario.Stop,Owner=owner,Created=created,Seed=staged,Commands=steps});continue;
                    }
                }
                if(settlementFaults){
                    var failed=JsonSerializer.SerializeToElement(steps[^1]);
                    int delta=(int)(failed.GetProperty("After").GetProperty("Revision").GetInt64()-failed.GetProperty("Before").GetProperty("Revision").GetInt64());
                    if(delta!=scenario.Stop||actor.SettlementPublished!=(scenario.Stop!=0)||((failed.GetProperty("Error").ValueKind!=JsonValueKind.Null)!=(scenario.Stop==1)))throw new InvalidDataException("Original Wisdom separate failed store stages");
                    await Step("settle-retry",46,[]);
                    families.Add(new{Difficulty=difficulty,Fault=scenario.Stop,Target=scenario.Target,Owner=owner,Created=created,Seed=staged,Commands=steps});continue;
                }
                if(settlementPublication){
                    var observed=JsonSerializer.SerializeToElement(steps[^1]);
                    if(observed.GetProperty("Error").GetString()!="IOException"||observed.GetProperty("Frames").GetArrayLength()!=scenario.Stop)throw new InvalidDataException("Original Wisdom settlement publication prefix");
                    families.Add(new{Difficulty=difficulty,Stop=scenario.Stop,Target=scenario.Target,Owner=owner,Created=created,Seed=staged,Commands=steps});continue;
                }
                if(!actor.SettlementPublished)throw new InvalidDataException("Original Wisdom settlement published");await Step("settle-repeat",46,[]);}
            var beforeExit=Snapshot();var exit=await Step("exit",42,[]);if(actor.Phase!="Town")throw new InvalidDataException("Original Wisdom return");
            if(oldPickupKey is {} oldKey){
                var stale=await Step("pickup-after-return",43,BitConverter.GetBytes(oldKey));
                if(stale.Count(f=>f[0]==1&&BitConverter.ToUInt16(f,1)==43&&f[16]==0&&f[17]==22)!=1)throw new InvalidDataException("Original old ground after actual return rejected");
            }
            if(difficulty==1&&(exit.Any(f=>BitConverter.ToUInt16(f,1)==1140)||JsonSerializer.SerializeToElement(beforeExit).GetProperty("Revision").GetInt64()!=JsonSerializer.SerializeToElement(Snapshot()).GetProperty("Revision").GetInt64()))throw new InvalidDataException("Original C42 does not substitute Wisdom C46");
            if(guildNaturalWeek)
            {
                Stage="natural-owner";
                var proof=await GuildNaturalWeekEvidence.Read(config,store,log,actor,created.Id,owner,password,Snapshot);
                File.WriteAllBytes(output,JsonSerializer.SerializeToUtf8Bytes(new{Schema=1,SourceCommit="fd72e69992bcdf9cf46257469944832420df8a28",RustCommit=Environment.GetEnvironmentVariable("RUST_COMMIT"),Scope="source-actual-natural-week-runtime",ContributionFlow=new{Owner=owner,Created=created,Seed=staged,Commands=steps},NaturalWeek=proof}));
                Console.WriteLine("CSHARP_FD72_GUILD_NATURAL_WEEK_PASS real-edge=1 prior-clear=1 source-runtime=1 claim=300 donation=60000 contract=3000 hall=1 paid=60 product=1");
                return;
            }
            if(guildWeekShop)
            {
                Stage="guild-week-store";
                var proof=GuildWeekShopEvidence.Read(store,sql,actor,created.Id,owner,Snapshot,guildWeekPaid);
                File.WriteAllBytes(output,JsonSerializer.SerializeToUtf8Bytes(new{Schema=1,SourceCommit="fd72e69992bcdf9cf46257469944832420df8a28",RustCommit=Environment.GetEnvironmentVariable("RUST_COMMIT"),Scope=guildWeekPaid?"source-store-explicit-calendar-paid-only":"source-store-explicit-calendar-only",ContributionFlow=new{Owner=owner,Created=created,Seed=staged,Commands=steps},WeekShop=proof}));
                Console.WriteLine(guildWeekPaid?"CSHARP_FD72_GUILD_WEEK_PAID_PASS genuine-clear=1 claim=1 purchase=5 cost=60 depleted=1 rollback=2 store-only=true":"CSHARP_FD72_GUILD_WEEK_SHOP_PASS genuine-clear=1 weekly-due=300 claim=1 purchase=1 cost=60 rollback=2 store-only=true");
                return;
            }
            families.Add(new{Difficulty=difficulty,Owner=owner,Created=created,Seed=staged,Commands=steps});
        }

        if(pickupFlow&&(guildFlow||petFlow||families.Count!=(pickupFaults?3:pickupPublication?4:2)))throw new InvalidDataException("Dedicated original pickup family count");
        File.WriteAllBytes(output,JsonSerializer.SerializeToUtf8Bytes(new{Schema=1,SourceCommit="fd72e69992bcdf9cf46257469944832420df8a28",RustCommit=Environment.GetEnvironmentVariable("RUST_COMMIT"),LifePositive=lifePositive,LifeFaults=lifeFaults,LifePublication=lifePublication,LifeFlow=lifeFlow,PickupFlow=pickupFlow,InventoryBoundary=inventoryBoundary,PickupFaults=pickupFaults,PickupPublication=pickupPublication,PickupFacts=pickupFacts,GuildFlow=guildFlow,GuildFaults=guildFaults,PetFlow=petFlow,PublicationKind=settlementPublication?"settlement-io":settlementFaults?"settlement-faults":"normal",GuildFacts=guildFlow?GuildClearMetadata.Read():null,CombatFacts=hostFlow?CombatMetadata.Read():null,SettlementFacts=hostFlow?SettlementMetadata.Read():null,WisdomFlow=new{Families=families}}));
        Console.WriteLine(lifePositive?"CSHARP_FD72_WISDOM_LIFE_POSITIVE_PASS families=2 actual-pool-commit=true paid-reentry=true c7-reselect=true":lifePublication?"CSHARP_FD72_WISDOM_LIFE_IO_PASS families=5 original-caught32=true committed-prefix=true":lifeFaults?"CSHARP_FD72_WISDOM_LIFE_FAULT_PASS families=3 actual-trigger=true raw-cas=true retry=true":lifeFlow?"CSHARP_FD72_WISDOM_LIFE_FLOW_PASS families=3 actual-paid-entry=true actual-death=true actual-revival=true actual-reenter=true":inventoryBoundary?"CSHARP_FD72_WISDOM_INVENTORY_BOUNDARY_PASS cases=2 original-positive-pool=true original-full-materials=true":pickupFaults?"CSHARP_FD72_WISDOM_PICKUP_FAULT_PASS cases=3 actual-trigger=true literal-cas=true retry=true":pickupPublication?"CSHARP_FD72_WISDOM_PICKUP_IO_PASS cases=4 actual-paid-ground=true committed-prefix=true":pickupFlow?"CSHARP_FD72_WISDOM_PICKUP_FLOW_PASS families=2 actual-pillar-ground=true actual-repeat=true old-map=true":guildFaults?"CSHARP_FD72_WISDOM_GUILD_FAULT_PASS cases=3 actual-trigger=true actual-feedback=true":guildFlow?"CSHARP_FD72_WISDOM_GUILD_FLOW_PASS families=3 actual-create=true actual-clear=true":petFlow && settlementPublication?"CSHARP_FD72_WISDOM_PET_IO_PASS cases=15 actual-entry=true actual-prefix=true":petFlow && settlementFaults?"CSHARP_FD72_WISDOM_PET_SQL_FAULT_PASS cases=3 actual-trigger=true retry=true":petFlow?"CSHARP_FD72_WISDOM_PET_FLOW_PASS families=4 actual-entry=true actual-pet-fatigue=true":settlementFaults?"CSHARP_FD72_WISDOM_SETTLEMENT_SQL_FAULT_PASS cases=3 actual-trigger=true retry=true":settlementPublication?"CSHARP_FD72_WISDOM_SETTLEMENT_IO_PASS cases=7 actual-entry=true actual-prefix=true":hostFlow?"CSHARP_FD72_WISDOM_HOST_FLOW_PASS families=2 actual-entry=true publication-observed=true":roomPublication?"CSHARP_FD72_WISDOM_ROOM_IO_PASS cases=9 actual-entry=true actual-prefix=true":publication?"CSHARP_FD72_WISDOM_ENTRY_IO_PASS cases=6 actual-paid-prefix=true":"CSHARP_FD72_WISDOM_FLOW_PASS families=2 actual-entry=true actual-kills=true");
    }
}
