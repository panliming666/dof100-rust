using System.Reflection;
using System.Text.Json;
using System.Text.Json.Nodes;
using FreshRoot;
using MySqlConnector;

// Invoke the actual socket-loop hooks around DispatchAsync, in their original
// order. Nothing below substitutes a card, exit, Adventure or Journey plan.
internal static class NativeOrdinaryThreeCardNetworkOracle
{
    private const BindingFlags Private=BindingFlags.Instance|BindingFlags.NonPublic;
    internal const int Count=4;
    private static JsonElement World(string sql){using var db=new MySqlConnection(sql);db.Open();using var cmd=new MySqlCommand("SELECT globals_json FROM cn100_world WHERE singleton=1",db);return JsonSerializer.Deserialize<JsonElement>((string)cmd.ExecuteScalar()!);}
    private static long Revision(string sql,bool document=false){using var db=new MySqlConnection(sql);db.Open();using var cmd=new MySqlCommand(document?"SELECT revision FROM cn100_documents WHERE document_key='auction-mailbox'":"SELECT revision FROM cn100_world WHERE singleton=1",db);var value=cmd.ExecuteScalar();return value==null?0:Convert.ToInt64(value);}
    private static CharRow[] Roster(string sql,string owner){using var db=new MySqlConnection(sql);db.Open();using var cmd=new MySqlCommand("SELECT snapshot_json FROM cn100_characters WHERE account_id=@owner ORDER BY ordinal_value,character_id",db);cmd.Parameters.AddWithValue("owner",owner);using var reader=cmd.ExecuteReader();var rows=new List<CharRow>();while(reader.Read())rows.Add(JsonSerializer.Deserialize<CharRow>(reader.GetString(0))!);return rows.ToArray();}
    private static JsonElement? Document(CharStore store){var bytes=store.ReadNativeDocument("auction-mailbox");return bytes==null?null:JsonSerializer.Deserialize<JsonElement>(bytes);}
    private static JsonElement? Cache(GameServer game){var value=typeof(GameServer).GetField("_auctionState",Private)!.GetValue(game);return value==null?null:JsonSerializer.SerializeToElement(value);}
    private static bool RawMatchesCurrent(CharStore store,CharRow? selected){if(selected==null)return false;var file=typeof(CharStore).GetField("_file",Private)!.GetValue(store)!;return ((IEnumerable<CharRow>)file.GetType().GetProperty("Characters")!.GetValue(file)!).Any(row=>row.Id==selected.Id&&row.AccountId==selected.AccountId&&row.StateJson==selected.StateJson);}
    private static object Adventure(GameSession s)=>new{s.AdventureOwner,s.AdventureDay,s.Adventure,s.LastMasteryExperience,s.ChallengeMasteryLevel,s.LastChallengeState,s.ChallengeRows,s.FeaturedChallenge,s.AradRefreshAt,Challenge1763=s.ChallengeRows==null?null:Packets.AdventureChallenges(s.ChallengeRows,s.FeaturedChallenge)};
    private static object? Rest(GameServer game,GameSession s){var table=typeof(GameServer).GetField("_townRests",Private)!.GetValue(game)!;object?[] args=[s,null];if(!(bool)table.GetType().GetMethod("TryGetValue")!.Invoke(table,args)!)return null;var value=args[1]!;object F(string key)=>value.GetType().GetField(key,Private|BindingFlags.Public)!.GetValue(value)!;return new{Character=F("Character"),LeftMs=F("LeftMs"),Tick=F("Tick"),Running=F("Running"),Display=F("Display")};}
    private static void TitleFault(string sql,int id,bool enabled){using var db=new MySqlConnection(sql);db.Open();using var cmd=new MySqlCommand(enabled?$"CREATE TRIGGER card_network_title_fault BEFORE UPDATE ON cn100_characters FOR EACH ROW BEGIN IF NEW.character_id={id} AND COALESCE(CAST(JSON_UNQUOTE(JSON_EXTRACT(JSON_UNQUOTE(JSON_EXTRACT(NEW.snapshot_json,'$.StateJson')),'$.title_actions.\"6539\"')) AS SIGNED),0)=1 THEN SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='card ACK72 then original title-save rejection'; END IF; END":"DROP TRIGGER IF EXISTS card_network_title_fault",db);cmd.ExecuteNonQuery();}
    internal static CharRow Seed(CharStore store,CharRow prototype,int variant){if(variant is <0 or >=Count)throw new ArgumentOutOfRangeException(nameof(variant));return variant==2?NativeOrdinaryThreeExitOracle.Seed(store,prototype,20):NativeOrdinaryThreeCardClaimOracle.Seed(store,prototype,1);}
    internal static async Task<object> Read(string connection,FileLog log,string output,CharRow prototype)
    {
        var cases=new List<object>();
        for(int variant=0;variant<Count;variant++){
            var fixture=NativeGameOracle.PreviewStore(connection,log,Path.Combine(output,$"ordinary-three-card-network-{variant}"));string sql=Environment.GetEnvironmentVariable("CN100_PREVIEW_CONNECTION")!;var seed=Seed(fixture.Store,prototype,variant);
            // Seed clears the old roster. Create this fixture's independent
            // same-account peer through the real store after that clear.
            var seededRoster=fixture.Store.ListCharacters(seed.AccountId);
            int peerSlot=Enumerable.Range(0,fixture.Config.RosterSlots).First(slot=>seededRoster.All(row=>row.Slot!=slot));
            if(fixture.Store.CreateCharacter(seed.AccountId,$"翻牌旁源{variant}",0,peerSlot,0)==null)throw new InvalidDataException("Original card network peer creation rejected");
            // Native-host TCP replay begins at this real persisted authority,
            // not at a synthetic already-settled Rust runtime. Keep it frozen
            // before C4 or any random/asset-mutating setup command.
            var entrySeed=new{SelectedId=seed.Id,Rows=Roster(sql,seed.AccountId),World=World(sql),Revision=Revision(sql),Mailbox=Document(fixture.Store),DocumentRevision=Revision(sql,true)};
            var game=new GameServer(fixture.Config,fixture.Store,log,new AuthPending());
            if(variant==3){var events=game.Activities.Read();game.Activities.Update(events.Revision,true,events.Events.Select(entry=>entry with{Enabled=entry.Id==389}).ToArray());}
            using var stream=new NativeOrdinaryThreeCardFlowOracle.CheckpointStream();var s=new GameSession{Authed=true,Account=seed.AccountId,Roster=fixture.Store.ListCharacters(seed.AccountId),Phase="Roster",Stream=stream,GamePort=10019,Perks=SoloPerks.Legacy,IsLoopback=true};
            async Task Invoke(string method,params object?[] args){await(Task)typeof(GameServer).GetMethod(method,Private)!.Invoke(game,args)!;}
            JsonElement View()=>JsonSerializer.SerializeToElement(new{Row=s.Selected,RawMatchesCurrent=RawMatchesCurrent(fixture.Store,s.Selected),CurrentRow=fixture.Store.FindCharacter(seed.Id),Rows=Roster(sql,seed.AccountId),Revision=Revision(sql),DocumentRevision=Revision(sql,true),World=World(sql),Runtime=NativeRoomLoadingOracle.View(s),Cards=NativeOrdinaryThreeSettlementOracle.Cards(s),Mailbox=Document(fixture.Store),Cache=Cache(game),Adventure=Adventure(s),Rest=Rest(game,s),JourneyShown=typeof(GameSession).GetField("JourneyShown",Private)!.GetValue(s)});
            var setup=new List<object>();JsonElement? externalBeforeStep=null;
            async Task Setup(ushort op,byte[] body){stream.Reset();await Invoke("DispatchAsync",stream,s,"ordinary3-card-network-setup",op,body);setup.Add(new{Opcode=op,Body=body,Frames=stream.Seen.Select(f=>f.ToArray()).ToArray()});}
            async Task<object> Step(string name,ushort op,byte[] body,bool fault=false){
                var external=externalBeforeStep;externalBeforeStep=null;var before=View();var published=new List<object>();var checkpoints=new List<object>();string stage="daily-fatigue";var now=DateTimeOffset.UtcNow;long tick=Environment.TickCount64;bool owner=(bool)typeof(GameServer).GetMethod("CurrentPlayer",Private)!.Invoke(game,[s])!;stream.Reset();
                stream.Frame=frame=>{var state=View();published.Add(new{Stage=stage,Frame=frame,State=state});if(frame[0]==1&&BitConverter.ToUInt16(frame,1)==72&&frame.AsSpan(16).StartsWith(new byte[]{1,1}))checkpoints.Add(new{Stage="ACK72-before-real-goto42",State=state});};
                void Check(string label){checkpoints.Add(new{Stage=label,State=View()});}
                string? error=null;if(fault)TitleFault(sql,seed.Id,true);
                try{
                    await Invoke("RefreshDailyFatigueAsync",stream,s);typeof(GameServer).GetMethod("TracePlayerInteraction",Private)!.Invoke(game,[s,op,body]);
                    stage="ticket-projection";await Invoke("ReconcileTicketProjectionAsync",stream,s,op);Check("before-DispatchAsync");
                    stage="DispatchAsync";await Invoke("DispatchAsync",stream,s,"ordinary3-card-network",op,body);Check("after-DispatchAsync");
                    stage="held-seria-door";await Invoke("CheckHeldSeriaDoorAsync",stream,s);Check(stage);
                    stage="altar-result";await Invoke("PublishAltarResultAsync",stream,s,Environment.TickCount64);Check(stage);
                    stage="login-wait";await Invoke("CheckLoginWaitAsync",stream,s);Check(stage);
                    stage="town-presence";await Invoke("SyncTownPresenceAsync",s,op,body,false);Check(stage);
                    stage="initial-town-appearance";await Invoke("CompleteInitialTownAppearanceAsync",stream,s,op,body);Check(stage);
                }catch(Exception e){error=e.GetBaseException().GetType().FullName;}finally{if(fault)TitleFault(sql,seed.Id,false);}
                var after=DateTimeOffset.UtcNow;return new{Name=name,Opcode=op,Body=body,External=external,CurrentOwner=owner,Before=before,After=View(),Frames=stream.Seen.Select(f=>f.ToArray()).ToArray(),Published=published,Checkpoints=checkpoints,Now=now.ToUnixTimeSeconds(),ClockAfter=after.ToUnixTimeSeconds(),NowTicks=now.UtcTicks,ClockAfterTicks=after.UtcTicks,TickBefore=tick,TickAfter=Environment.TickCount64,TitleFailure=fault,Exception=error};
            }
            try{
                await Setup(4,BitConverter.GetBytes(checked((ushort)s.Roster.FindIndex(r=>r.Id==seed.Id))));
                setup.Add(await Step("initial-readiness-original-socket-hooks",1715,[]));
                s.Phase="Town";s.Town=38;s.Area=2;s.X=300;s.Y=250;s.Dir=5;
                await Setup(16,[3,0,0,0,0]);await Setup(37,[]);int killed=0;
                foreach(int index in new[]{0,1,3,4,2,4,5}){uint map=Packets.DungeonRooms(3)[index];if(s.MapId!=map){Packets.TryOrdinaryRoomCoordinates(3,index,map,out var x,out var y);await Setup(45,[x,y]);await Setup(37,[]);if(s.MapId!=map||s.Phase!="Dungeon")throw new InvalidDataException("Original card network route rejected");}foreach(var actor in Packets.BaseRoomMonsters(map)){if(s.KilledByMap.TryGetValue(map,out var dead)&&dead.Contains(actor.Item1))continue;await Setup(39,BitConverter.GetBytes((uint)actor.Item1));killed++;}}
                if(killed!=32||!s.SettlementStarted||s.SettlementPublished)throw new InvalidDataException("Original card network requires actual six-room boss clear");
                await Setup(46,[]);await Setup(69,[]);await Setup(70,[]);if(!s.CardLayoutReady||s.CardRound==null)throw new InvalidDataException("Original card network UI initialization failed");
                var commit=typeof(CharStore).GetMethod("CommitCharacterState",Private,null,[typeof(CharRow),typeof(string)],null)!;
                if(variant is 2 or 3){var state=JsonNode.Parse(s.Selected!.StateJson)!.AsObject();if(variant==2){state["sp_spent"]=CharStore.TotalSpForLevel(s.Selected.Level);state.Remove("title_actions");state.Remove("gm_sp");}else state["inventory"]=new JsonArray(Enumerable.Range(9,32).Select(slot=>(JsonNode)new JsonArray(slot,s.CardEquipment,1)).ToArray());s.Selected=(CharRow?)commit.Invoke(fixture.Store,[fixture.Store.FindCharacter(seed.Id),state.ToJsonString()])??throw new InvalidDataException("Original card network persisted input rejected");s.AcceptedQuests=CharStore.GetAcceptedQuests(s.Selected);}
                if(variant==1){s.CardRound.Deadline=DateTimeOffset.UtcNow.AddSeconds(-1);s.AutoCardDue=s.CardRound.Deadline;}
                var initial=View();var commands=new List<object>();
                if(variant==0){commands.Add(await Step("free-gold-Adventure",71,[0]));
                    var counterBefore=View();var peer=fixture.Store.ListCharacters(seed.AccountId).FirstOrDefault(row=>row.Id!=seed.Id)??throw new InvalidDataException("Original card network needs its existing owner prototype peer");
                    if(fixture.Store.GrantDungeonLoot(peer,$"pickup:{s.DungeonEnteredAt.UtcTicks}:61000",new List<(long,long)>(),gold:1)==null)throw new InvalidDataException("Original external peer gold counter rejected");
                    externalBeforeStep=JsonSerializer.SerializeToElement(new{Kind="original-peer-GrantDungeonLoot-gold",CharacterId=peer.Id,Before=counterBefore,After=View()});
                    commands.Add(await Step("free-repeat-keeps-prior-challenge-cache",71,[0]));commands.Add(await Step("paid",71,[1,1]));
                    var before=View();var original=fixture.Store.FindCharacter(seed.Id)!;var changed=JsonNode.Parse(original.StateJson)!.ToJsonString(new JsonSerializerOptions{WriteIndented=true});
                    if(changed==original.StateJson||!JsonNode.DeepEquals(JsonNode.Parse(changed),JsonNode.Parse(original.StateJson)))throw new InvalidDataException("Original post-card stale edit must preserve every value");
                    var file=typeof(CharStore).GetField("_file",Private)!.GetValue(fixture.Store)!;int index=((IEnumerable<CharRow>)file.GetType().GetProperty("Characters")!.GetValue(file)!).ToList().FindIndex(row=>row.Id==seed.Id);typeof(CharStore).GetMethod("SaveRosterRow",Private)!.Invoke(fixture.Store,[index,original with{StateJson=changed}]);
                    if(RawMatchesCurrent(fixture.Store,s.Selected))throw new InvalidDataException("Original post-card stale edit accidentally refreshed Selected");externalBeforeStep=JsonSerializer.SerializeToElement(new{Kind="original-SaveRosterRow-format-only",CharacterId=seed.Id,Before=before,After=View()});
                    commands.Add(await Step("choice-return-keeps-stale-Selected",72,[1,1]));}
                else if(variant==1){commands.Add(await Step("past-deadline-C70-runs-auto-first",70,[]));
                    var before=View();var original=fixture.Store.FindCharacter(seed.Id)!;var renamed=original with{Name=original.Name+"M"};
                    var file=typeof(CharStore).GetField("_file",Private)!.GetValue(fixture.Store)!;int index=((IEnumerable<CharRow>)file.GetType().GetProperty("Characters")!.GetValue(file)!).ToList().FindIndex(row=>row.Id==seed.Id);typeof(CharStore).GetMethod("SaveRosterRow",Private)!.Invoke(fixture.Store,[index,renamed]);
                    if(!RawMatchesCurrent(fixture.Store,s.Selected)||s.Selected!.Name==fixture.Store.FindCharacter(seed.Id)!.Name)throw new InvalidDataException("Original metadata-only edit must retain raw CAS and stale Selected name");
                    externalBeforeStep=JsonSerializer.SerializeToElement(new{Kind="original-SaveRosterRow-name-only",CharacterId=seed.Id,Before=before,After=View()});commands.Add(await Step("choice-return-keeps-old-metadata",72,[1,1]));}
                else if(variant==2)commands.Add(await Step("ACK72-free-then-title-save-rejected",72,[1,1],true));
                else{
                    commands.Add(await Step("free-mail-runtime-only-confirm-cleanup",71,[0]));
                    if(Document(fixture.Store)!.Value.GetRawText()==Cache(game)!.Value.GetRawText())throw new InvalidDataException("Original card confirmation must leave distinct runtime and stored mail payloads");
                    const uint key=60000;s.GroundDrops[key]=new(key,60000,0,1,s.MapId);
                    commands.Add(await Step("same-cache-original-C43-Journey",43,BitConverter.GetBytes(key)));commands.Add(await Step("picked-repeat-no-new-Journey",43,BitConverter.GetBytes(key)));commands.Add(await Step("choice-return",72,[1,1]));
                }
                if(s.Phase!="Town")throw new InvalidDataException("Original card network did not execute actual C42 continuation");commands.Add(await Step("town-readiness-complete-appearance",1715,[]));
                cases.Add(new{Name=$"ordinary3-card-network-{variant}",Variant=variant,FixtureKind="actual-six-room-clear-46-69-70",KillerCommands=killed,JourneyVisible=variant==3,PickupRules=fixture.Store.OperatingRules().Pickup,EntrySeed=entrySeed,Setup=setup,Initial=initial,Commands=commands,Final=View(),TrustedDeadlineAdvance=variant==1,InjectedGroundAuthority=variant==3?new{Key=60000,Scene=60000,Item=0,Count=1}:null});
            }finally{TitleFault(sql,seed.Id,false);s.Stream=null;typeof(GameServer).GetMethod("UnregisterOnline",Private)!.Invoke(game,[s]);}
        }
        Console.WriteLine($"CSHARP_ORDINARY3_CARD_NETWORK_SOURCE_PASS families={cases.Count} actual-kills=128 full-DispatchAsync=true socket-post-hooks=original-order automatic-before-C70=true ACK72-real42=true Journey-shared-cache=true");return new{Cases=cases,BoundaryCases=await ReadBoundaries(connection,log,output,prototype),MailCases=await ReadMail(connection,log,output,prototype),TobyHost=await ReadTobyHost(connection,log,output,prototype),DungeonFive=await ReadDungeonBase(connection,log,output,prototype,5,[0,1,2,3,4,1,6,5,7],50),DungeonSix=await ReadDungeonBase(connection,log,output,prototype,6,[0,1,3,4,2,4,5,6],63),DungeonSixLow=await ReadDungeonLow(connection,log,output,prototype,6),DungeonSeven=await ReadDungeonBase(connection,log,output,prototype,7,[0,1,2,1,3,4,5,6],52),DungeonSevenLow=await ReadDungeonLow(connection,log,output,prototype,7),DungeonEight=await ReadDungeonBase(connection,log,output,prototype,8,[0,1,2,1,3,4,5,6],61),DungeonEightLow=await ReadDungeonLow(connection,log,output,prototype,8),DungeonNine=await ReadDungeonBase(connection,log,output,prototype,9,[0,1,2,1,3,4,5,6],55),DungeonNineLow=await ReadDungeonLow(connection,log,output,prototype,9),DungeonNineFatigue=await ReadDungeonLow(connection,log,output,prototype,9,true)};
    }

    // Test-only observation: a nontransactional counter retains proof that the
    // real InnoDB update reached its trigger even though the update rolls back.
    // Nothing in production or the source dispatcher reads this table.
    private static void BoundarySql(string sql,string command){using var db=new MySqlConnection(sql);db.Open();using var cmd=new MySqlCommand(command,db);cmd.ExecuteNonQuery();}
    private static int Attempts(string sql){using var db=new MySqlConnection(sql);db.Open();using var cmd=new MySqlCommand("SELECT COUNT(*) FROM card_boundary_attempts",db);return Convert.ToInt32(cmd.ExecuteScalar());}
    private static void BoundaryFault(string sql,bool enable)=>BoundarySql(sql,enable?"CREATE TRIGGER card_boundary_idle_fault BEFORE UPDATE ON cn100_world FOR EACH ROW BEGIN INSERT INTO card_boundary_attempts(marker) VALUES(1); SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='original automatic card SQL rollback'; END":"DROP TRIGGER IF EXISTS card_boundary_idle_fault");

    private static async Task<object> ReadBoundaries(string connection,FileLog log,string output,CharRow prototype){
        var cases=new List<object>();
        for(int variant=0;variant<2;variant++){
            var fixture=NativeGameOracle.PreviewStore(connection,log,Path.Combine(output,$"ordinary-three-card-boundary-{variant}"));string sql=Environment.GetEnvironmentVariable("CN100_PREVIEW_CONNECTION")!;var seed=NativeOrdinaryThreeCardClaimOracle.Seed(fixture.Store,prototype,1);
            var entrySeed=new{SelectedId=seed.Id,Rows=Roster(sql,seed.AccountId),World=World(sql),Revision=Revision(sql),Mailbox=Document(fixture.Store),DocumentRevision=Revision(sql,true)};
            var game=new GameServer(fixture.Config,fixture.Store,log,new AuthPending());using var stream=new NativeOrdinaryThreeCardFlowOracle.CheckpointStream();var session=new GameSession{Authed=true,Account=seed.AccountId,Roster=fixture.Store.ListCharacters(seed.AccountId),Phase="Roster",Stream=stream,GamePort=10019,Perks=SoloPerks.Legacy,IsLoopback=true};
            async Task Invoke(string method,params object?[] args)=>await(Task)typeof(GameServer).GetMethod(method,Private)!.Invoke(game,args)!;
            JsonElement View()=>JsonSerializer.SerializeToElement(new{Row=session.Selected,RawMatchesCurrent=RawMatchesCurrent(fixture.Store,session.Selected),CurrentRow=fixture.Store.FindCharacter(seed.Id),Rows=Roster(sql,seed.AccountId),Revision=Revision(sql),DocumentRevision=Revision(sql,true),World=World(sql),Runtime=NativeRoomLoadingOracle.View(session),Cards=NativeOrdinaryThreeSettlementOracle.Cards(session),Mailbox=Document(fixture.Store),Cache=Cache(game),Adventure=Adventure(session),Rest=Rest(game,session),JourneyShown=typeof(GameSession).GetField("JourneyShown",Private)!.GetValue(session)});
            var setup=new List<object>();
            async Task Setup(ushort op,byte[] body){stream.Reset();await Invoke("DispatchAsync",stream,session,"ordinary3-card-boundary-setup",op,body);setup.Add(new{Opcode=op,Body=body,Frames=stream.Seen.Select(f=>f.ToArray()).ToArray()});}
            BoundaryFault(sql,false);BoundarySql(sql,"DROP TABLE IF EXISTS card_boundary_attempts");BoundarySql(sql,"CREATE TABLE card_boundary_attempts(marker INT NOT NULL) ENGINE=MyISAM");
            async Task<JsonElement> Step(string name,ushort? op,byte[] body,DateTimeOffset? poll=null,bool fault=false){
                var before=View();var frames=new List<object>();var now=DateTimeOffset.UtcNow;long tick=Environment.TickCount64;int attemptsBefore=Attempts(sql);stream.Reset();stream.Frame=frame=>frames.Add(new{Frame=frame,State=View()});
                if(fault)BoundaryFault(sql,true);
                try{
                    if(op.HasValue){await Invoke("RefreshDailyFatigueAsync",stream,session);typeof(GameServer).GetMethod("TracePlayerInteraction",Private)!.Invoke(game,[session,op.Value,body]);await Invoke("ReconcileTicketProjectionAsync",stream,session,op.Value);await Invoke("DispatchAsync",stream,session,"ordinary3-card-boundary-source",op.Value,body);await Invoke("CheckHeldSeriaDoorAsync",stream,session);await Invoke("PublishAltarResultAsync",stream,session,Environment.TickCount64);await Invoke("CheckLoginWaitAsync",stream,session);await Invoke("SyncTownPresenceAsync",session,op.Value,body,false);await Invoke("CompleteInitialTownAppearanceAsync",stream,session,op.Value,body);}
                    else await Invoke("MaybeAutomaticCardAsync",stream,session,poll??throw new InvalidDataException("No trusted automatic poll timestamp"));
                }finally{if(fault)BoundaryFault(sql,false);}
                var after=DateTimeOffset.UtcNow;return JsonSerializer.SerializeToElement(new{Name=name,Opcode=op,Body=body,PollTicks=poll?.UtcTicks,Before=before,After=View(),Frames=stream.Seen.Select(f=>f.ToArray()).ToArray(),Published=frames,Now=now.ToUnixTimeSeconds(),ClockAfter=after.ToUnixTimeSeconds(),NowTicks=now.UtcTicks,ClockAfterTicks=after.UtcTicks,TickBefore=tick,TickAfter=Environment.TickCount64,SqlFault=fault,AttemptsBefore=attemptsBefore,AttemptsAfter=Attempts(sql)});
            }
            try{
                await Setup(4,BitConverter.GetBytes(checked((ushort)session.Roster.FindIndex(r=>r.Id==seed.Id))));await Setup(1715,[]);session.Phase="Town";session.Town=38;session.Area=2;session.X=300;session.Y=250;session.Dir=5;await Setup(16,[3,0,0,0,0]);await Setup(37,[]);int killed=0;
                foreach(int index in new[]{0,1,3,4,2,4,5}){uint map=Packets.DungeonRooms(3)[index];if(session.MapId!=map){Packets.TryOrdinaryRoomCoordinates(3,index,map,out var x,out var y);await Setup(45,[x,y]);await Setup(37,[]);if(session.MapId!=map||session.Phase!="Dungeon")throw new InvalidDataException("Original boundary route rejected");}foreach(var actor in Packets.BaseRoomMonsters(map)){if(session.KilledByMap.TryGetValue(map,out var dead)&&dead.Contains(actor.Item1))continue;await Setup(39,BitConverter.GetBytes((uint)actor.Item1));killed++;}}
                if(killed!=32||!session.SettlementStarted||session.SettlementPublished)throw new InvalidDataException("Original boundary requires actual ordinary3 boss clear");await Setup(46,[]);if(session.CardRound==null||session.CardLayoutReady||session.FreeCardClaimed)throw new InvalidDataException("Original C46 must freeze unopened card");
                var steps=new List<JsonElement>();
                if(variant==0){
                    var denied=await Step("valid-C16-in-dungeon-is-silent",16,[3,0,0,0,0]);steps.Add(denied);if(denied.GetProperty("Frames").GetArrayLength()!=0||denied.GetProperty("Before").GetProperty("Revision").GetInt64()!=denied.GetProperty("After").GetProperty("Revision").GetInt64()||session.Phase!="Dungeon"||session.FreeCardClaimed)throw new InvalidDataException("Original ordinary C16 improperly entered another map");
                    steps.Add(await Step("C42-before-card-layout-opens-and-claims",42,[]));if(session.Phase!="Town"||!session.FreeCardClaimed||session.FreeCardIndex<0)throw new InvalidDataException("Original direct C42 failed to claim before teardown");
                }else{
                    await Setup(69,[]);await Setup(70,[]);session.CardRound!.Deadline=DateTimeOffset.UtcNow.AddSeconds(-1);session.AutoCardDue=session.CardRound.Deadline;
                    var failed=await Step("idle-asset-save-fails-silently",null,[],DateTimeOffset.UtcNow,true);steps.Add(failed);long retry=session.AutoCardDue.UtcTicks;if(session.FreeCardClaimed||session.FreeCardIndex>=0||failed.GetProperty("Frames").GetArrayLength()!=0||failed.GetProperty("AttemptsAfter").GetInt32()!=1||failed.GetProperty("Before").GetProperty("Revision").GetInt64()!=failed.GetProperty("After").GetProperty("Revision").GetInt64()||retry<failed.GetProperty("NowTicks").GetInt64()+TimeSpan.TicksPerSecond*5||retry>failed.GetProperty("ClockAfterTicks").GetInt64()+TimeSpan.TicksPerSecond*5)throw new InvalidDataException("Original failed idle attempt did not preserve card and defer exactly five seconds");
                    var deferred=await Step("idle-one-tick-before-retry-is-silent",null,[],session.AutoCardDue.AddTicks(-1));steps.Add(deferred);if(deferred.GetProperty("Frames").GetArrayLength()!=0||deferred.GetProperty("Before").GetProperty("Revision").GetInt64()!=deferred.GetProperty("After").GetProperty("Revision").GetInt64()||session.FreeCardClaimed||session.AutoCardDue.UtcTicks!=retry)throw new InvalidDataException("Original idle retry ran early");
                    var due=session.AutoCardDue;steps.Add(await Step("idle-retry-at-exact-deadline",null,[],due));if(!session.FreeCardClaimed||session.FreeCardIndex<0||session.AutoCardDue!=default)throw new InvalidDataException("Original idle retry failed to grant");steps.Add(await Step("idle-replay-does-not-grant-again",null,[],due.AddTicks(1)));
                }
                cases.Add(new{Name=$"ordinary3-card-boundary-{variant}",Variant=variant,EntrySeed=entrySeed,Setup=setup,KillerCommands=killed,Commands=steps,Final=View(),PickupRules=fixture.Store.OperatingRules().Pickup});
            }finally{BoundaryFault(sql,false);BoundarySql(sql,"DROP TABLE IF EXISTS card_boundary_attempts");session.Stream=null;typeof(GameServer).GetMethod("UnregisterOnline",Private)!.Invoke(game,[session]);}
        }
        Console.WriteLine($"CSHARP_ORDINARY3_CARD_BOUNDARY_SOURCE_PASS families={cases.Count} actual-kills=64 direct-C16-silent=true direct-C42-unopened-card=true idle-world-trigger-attempt=1 retry-exact-five-seconds=true");return cases;
    }

    private static async Task<object> ReadMail(string connection,FileLog log,string output,CharRow prototype){
        var cases=new List<object>();
        for(int variant=0;variant<2;variant++){
            var fixture=NativeGameOracle.PreviewStore(connection,log,Path.Combine(output,$"ordinary-three-card-mail-{variant}"));string sql=Environment.GetEnvironmentVariable("CN100_PREVIEW_CONNECTION")!;var seed=NativeOrdinaryThreeCardClaimOracle.Seed(fixture.Store,prototype,1);
            var commit=typeof(CharStore).GetMethod("CommitCharacterState",Private,null,[typeof(CharRow),typeof(string)],null)!;
            var state=JsonNode.Parse(seed.StateJson)!.AsObject();state["inventory"]=new JsonArray(Enumerable.Range(9,32).Select(slot=>(JsonNode)new JsonArray(slot,400290164,1)).ToArray());
            seed=(CharRow?)commit.Invoke(fixture.Store,[seed,state.ToJsonString()])??throw new InvalidDataException("Original full-bag entry rejected");
            var entrySeed=new{SelectedId=seed.Id,Rows=Roster(sql,seed.AccountId),World=World(sql),Revision=Revision(sql),Mailbox=Document(fixture.Store),DocumentRevision=Revision(sql,true)};
            var game=new GameServer(fixture.Config,fixture.Store,log,new AuthPending());using var stream=new NativeOrdinaryThreeCardFlowOracle.CheckpointStream();
            GameSession NewSession()=>new(){Authed=true,Account=seed.AccountId,Roster=fixture.Store.ListCharacters(seed.AccountId),Phase="Roster",Stream=stream,GamePort=10019,Perks=SoloPerks.Legacy,IsLoopback=true};
            var session=NewSession();
            byte[] Select()=>BitConverter.GetBytes(checked((ushort)session.Roster.FindIndex(r=>r.Id==seed.Id)));
            void Disconnect(){session.Stream=null;typeof(GameServer).GetMethod("UnregisterOnline",Private)!.Invoke(game,[session]);}
            async Task Invoke(string method,params object?[] args)=>await(Task)typeof(GameServer).GetMethod(method,Private)!.Invoke(game,args)!;
            JsonElement View()=>JsonSerializer.SerializeToElement(new{Row=session.Selected,Physical=Roster(sql,seed.AccountId).Single(row=>row.Id==seed.Id),World=World(sql),Revision=Revision(sql),DocumentRevision=Revision(sql,true),Mailbox=Document(fixture.Store),Cache=Cache(game),Cards=NativeOrdinaryThreeSettlementOracle.Cards(session)});
            async Task<JsonElement> Step(ushort op,byte[] body){var before=View();stream.Reset();var publications=new List<object>();stream.Frame=frame=>{if(BitConverter.ToUInt16(frame,1) is 4 or 14 or 23 or 71 or 99)publications.Add(new{Frame=frame,State=View()});};var now=DateTimeOffset.UtcNow;await Invoke("DispatchAsync",stream,session,"ordinary3-card-mail",op,body);stream.Frame=null;return JsonSerializer.SerializeToElement(new{Opcode=op,Body=body,Before=before,After=View(),Frames=stream.Seen.Select(f=>f.ToArray()).ToArray(),Published=publications,NowTicks=now.UtcTicks});}
            var setup=new List<object>();async Task Setup(ushort op,byte[] body){stream.Reset();await Invoke("DispatchAsync",stream,session,"ordinary3-card-mail-setup",op,body);setup.Add(new{Opcode=op,Body=body});}
            void Fault(bool enabled){
                BoundarySql(sql,"DROP TRIGGER IF EXISTS card_mail_relog_doc");BoundarySql(sql,"DROP TRIGGER IF EXISTS card_mail_relog_insert");BoundarySql(sql,"DROP TRIGGER IF EXISTS card_mail_relog_confirm");
                if(!enabled)return;
                if(variant==0){BoundarySql(sql,"CREATE TRIGGER card_mail_relog_insert BEFORE INSERT ON cn100_documents FOR EACH ROW BEGIN IF NEW.document_key='auction-mailbox' THEN SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='original card document fault'; END IF; END");BoundarySql(sql,"CREATE TRIGGER card_mail_relog_doc BEFORE UPDATE ON cn100_documents FOR EACH ROW BEGIN IF NEW.document_key='auction-mailbox' THEN SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='original card document fault'; END IF; END");}
                else BoundarySql(sql,$"CREATE TRIGGER card_mail_relog_confirm BEFORE UPDATE ON cn100_characters FOR EACH ROW BEGIN IF NEW.character_id={seed.Id} AND JSON_CONTAINS_PATH(JSON_UNQUOTE(JSON_EXTRACT(OLD.snapshot_json,'$.StateJson')),'one','$.pending_story_card_mail')=1 AND JSON_CONTAINS_PATH(JSON_UNQUOTE(JSON_EXTRACT(NEW.snapshot_json,'$.StateJson')),'one','$.pending_story_card_mail')=0 THEN SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='original card confirm fault'; END IF; END");
            }
            try{
                await Setup(4,Select());await Setup(1715,[]);session.Phase="Town";session.Town=38;session.Area=2;session.X=300;session.Y=250;session.Dir=5;await Setup(16,[3,0,0,0,0]);await Setup(37,[]);int killed=0;
                foreach(int index in new[]{0,1,3,4,2,4,5}){uint map=Packets.DungeonRooms(3)[index];if(session.MapId!=map){Packets.TryOrdinaryRoomCoordinates(3,index,map,out var x,out var y);await Setup(45,[x,y]);await Setup(37,[]);if(session.MapId!=map||session.Phase!="Dungeon")throw new InvalidDataException("Original mail relog route rejected");}foreach(var actor in Packets.BaseRoomMonsters(map)){if(session.KilledByMap.TryGetValue(map,out var dead)&&dead.Contains(actor.Item1))continue;await Setup(39,BitConverter.GetBytes((uint)actor.Item1));killed++;}}
                if(killed!=32||!session.SettlementStarted||session.SettlementPublished)throw new InvalidDataException("Original mail fixture requires actual boss clear");await Setup(46,[]);await Setup(69,[]);await Setup(70,[]);
                var free=session.CardEquipment;var amount=session.CardRound!.Gold[0];var steps=new List<JsonElement>();Fault(true);steps.Add(await Step(71,[0]));steps.Add(await Step(71,[0]));
                var pending=JsonNode.Parse(fixture.Store.FindCharacter(seed.Id)!.StateJson)!;var queue=pending["pending_story_card_mail"]!.AsObject();string key=queue.Single().Key;
                if(queue[key]!.GetValue<uint>()!=free||pending["dungeon_reward_receipts"]?[key]?.GetValue<bool>()!=true||!session.FreeCardClaimed)throw new InvalidDataException("Original pending mail did not preserve reward receipt");
                if(steps[0].GetProperty("After").GetProperty("DocumentRevision").GetInt64()-steps[0].GetProperty("Before").GetProperty("DocumentRevision").GetInt64()!=variant)throw new InvalidDataException("Original mail document partial boundary incorrect");
                if(steps[1].GetProperty("After").GetProperty("Revision").GetInt64()!=steps[1].GetProperty("Before").GetProperty("Revision").GetInt64())throw new InvalidDataException("Original card replay unexpectedly wrote");
                Disconnect();Fault(false);
                // New source server instance reloads the physical document,
                // not the previous server's in-memory delivery markers.
                game=new GameServer(fixture.Config,fixture.Store,log,new AuthPending());session=NewSession();steps.Add(await Step(4,Select()));
                var resumed=JsonNode.Parse(fixture.Store.FindCharacter(seed.Id)!.StateJson)!;if(resumed["pending_story_card_mail"]!=null||resumed["dungeon_reward_receipts"]?[key]?.GetValue<bool>()!=true||CharStore.GetGold(fixture.Store.FindCharacter(seed.Id)!)!=pending["gold"]!.GetValue<int>())throw new InvalidDataException("Original relog must confirm, not regrant");
                Disconnect();game=new GameServer(fixture.Config,fixture.Store,log,new AuthPending());session=NewSession();steps.Add(await Step(4,Select()));
                if(steps[3].GetProperty("After").GetProperty("DocumentRevision").GetInt64()!=steps[2].GetProperty("After").GetProperty("DocumentRevision").GetInt64())throw new InvalidDataException("Original second relog unexpectedly saved mailbox");
                cases.Add(new{Variant=variant,EntrySeed=entrySeed,Setup=setup,KillerCommands=killed,FreeItem=free,FreeGold=amount,Receipt=key,Commands=steps});
            }finally{Fault(false);Disconnect();}
        }
        Console.WriteLine("CSHARP_ORDINARY3_CARD_MAIL_RELOG_SOURCE_PASS families=2 actual-kills=64 document-failure=true confirm-failure=true repeated-card=true fresh-server-relog=true");return cases;
    }

    private static async Task<object> ReadTobyHost(string connection,FileLog log,string output,CharRow prototype){
        var cases=new List<object>();
        for(int variant=0;variant<6;variant++){
            var fixture=NativeGameOracle.PreviewStore(connection,log,Path.Combine(output,$"ordinary-toby-host-{variant}"));string sql=Environment.GetEnvironmentVariable("CN100_PREVIEW_CONNECTION")!;var seed=NativeOrdinaryThreeObjectOracle.Seed(fixture.Store,prototype,0);
            long? FixedVersion(CharRow? row)=>row==null?null:(long?)typeof(CharRow).GetProperty("FixedMaterialRevision",Private)!.GetValue(row);
            void ChangeFixed(bool credit){
                var current=fixture.Store.ListCharacters(seed.AccountId).Single(r=>r.Id==seed.Id);var bag=CharStore.GetInventory(current);bag.RemoveAll(item=>item.ItemId==3033);if(credit)bag.Add((363,3033,1));
                var write=typeof(CharStore).GetMethod("WithInventory",BindingFlags.Static|BindingFlags.NonPublic,null,[typeof(string),typeof(List<(int,long,long)>)],null)!;
                var state=(string)write.Invoke(null,[current.StateJson,bag])!;
                if(typeof(CharStore).GetMethod("CommitCharacterState",Private,null,[typeof(CharRow),typeof(string)],null)!.Invoke(fixture.Store,[current,state])==null)throw new InvalidDataException("Actual Toby fixed credit/debit rejected");
            }
            if(variant>=3)ChangeFixed(true);
            var entrySeed=new{SelectedId=seed.Id,Rows=Roster(sql,seed.AccountId),World=World(sql),Revision=Revision(sql),Mailbox=Document(fixture.Store),DocumentRevision=Revision(sql,true)};
            var game=new GameServer(fixture.Config,fixture.Store,log,new AuthPending());using var stream=new NativeOrdinaryThreeCardFlowOracle.CheckpointStream();
            GameSession NewSession()=>new(){Authed=true,Account=seed.AccountId,Roster=fixture.Store.ListCharacters(seed.AccountId),Phase="Roster",Stream=stream,GamePort=10019,Perks=SoloPerks.Legacy,IsLoopback=true};
            var session=NewSession();byte[] Select()=>BitConverter.GetBytes(checked((ushort)session.Roster.FindIndex(r=>r.Id==seed.Id)));
            void Disconnect(){session.Stream=null;typeof(GameServer).GetMethod("UnregisterOnline",Private)!.Invoke(game,[session]);}
            JsonElement View()=>JsonSerializer.SerializeToElement(new{Physical=Roster(sql,seed.AccountId).Single(row=>row.Id==seed.Id),Revision=Revision(sql),World=World(sql),DocumentRevision=Revision(sql,true),Runtime=NativeRoomLoadingOracle.View(session),SelectedRaw=session.Selected?.StateJson,SelectedFixed=FixedVersion(session.Selected),CurrentFixed=FixedVersion(fixture.Store.ListCharacters(seed.AccountId).Single(r=>r.Id==seed.Id))});
            var steps=new List<JsonElement>();
            async Task Step(string name,ushort op,byte[] body,bool fault=false){var before=View();stream.Reset();if(fault)BoundaryFault(sql,true);try{await(Task)typeof(GameServer).GetMethod("DispatchAsync",Private)!.Invoke(game,[stream,session,"ordinary-toby-host",op,body])!;}finally{if(fault)BoundaryFault(sql,false);}steps.Add(JsonSerializer.SerializeToElement(new{Name=name,Opcode=op,Body=body,Before=before,After=View(),Frames=stream.Seen.Select(f=>f.ToArray()).ToArray(),Fault=fault}));}
            byte[] ObjectBody(int size=70){var b=new byte[size];BitConverter.GetBytes(13099u).CopyTo(b,0);b[4]=b[5]=255;b[37]=1;if(size>70)b[size-1]=255;return b;}
            async Task Entry(string name){await Step(name,4,Select());await Step("town",1715,[]);await Step("area",36,[38,0,0,0,1,194,1,234,0,5]);await Step("movement",35,[194,1,74,1,2,0,0]);await Step("gate",36,[38,0,0,0,2,44,1,250,0,5]);await Step("entry",16,[3,0,0,0,0]);if(session.ActiveDungeonRoute?.Quest!=3146||session.MapId!=76131||session.Phase!="DungeonSelect")throw new InvalidDataException("Source Toby live entry wrong route");}
            void MutatePool(){
                var raw=session.Selected!.StateJson;var old=FixedVersion(session.Selected);
                foreach(bool credit in new[]{false,true}){var before=View();ChangeFixed(credit);var after=View();steps.Add(JsonSerializer.SerializeToElement(new{Name=credit?"pool-credit":"pool-debit",Opcode=0,Body=Array.Empty<byte>(),Before=before,After=after,Frames=Array.Empty<byte[]>(),Fault=false}));}
                var current=fixture.Store.ListCharacters(seed.AccountId).Single(r=>r.Id==seed.Id);
                if(old==null||old==FixedVersion(current)||raw!=current.StateJson||!RawMatchesCurrent(fixture.Store,session.Selected))throw new InvalidDataException("Actual Toby same-value stale fixed token not established");
            }
            void CheckPool(){
                if(variant<3)return;
                var physical=Roster(sql,seed.AccountId).Single(r=>r.Id==seed.Id);
                var logical=fixture.Store.ListCharacters(seed.AccountId).Single(r=>r.Id==seed.Id);
                if(CharStore.GetInventory(physical).Any(i=>i.ItemId==3033)||!CharStore.GetInventory(logical).Any(i=>i.ItemId==3033&&i.Count==1)||FixedVersion(logical)==null)throw new InvalidDataException("Actual Toby positive pool leaked or vanished");
            }
            try{
                BoundaryFault(sql,false);BoundarySql(sql,"DROP TABLE IF EXISTS card_boundary_attempts");BoundarySql(sql,"CREATE TABLE card_boundary_attempts(marker INT NOT NULL) ENGINE=MyISAM");
                await Entry("select");CheckPool();
                if(variant is 1 or 2 or 5){await Step("early",39,ObjectBody(100));await Step("early-repeat",39,ObjectBody());if(session.PendingStoryObject==null||CharStore.GetCompletedQuests(fixture.Store.FindCharacter(seed.Id)!).Contains(3157))throw new InvalidDataException("Source early passive object should wait for C37");}
                if(variant==5)MutatePool();
                await Step("load",37,[],variant==1);
                if(variant==4)MutatePool();
                byte[] door=new byte[64];door[1]=1;
                if(variant is 0 or 1){
                    if(CharStore.GetCompletedQuests(fixture.Store.FindCharacter(seed.Id)!).Contains(3157))throw new InvalidDataException("Source rejected early save must retain task");
                    await Step("door-before-object",45,door);
                    await Step("bad-object",39,ObjectBody()[..69]);
                    if(variant==0)await Step("object-save-fault",39,ObjectBody(),true);
                    if(Attempts(sql)!=1)throw new InvalidDataException("Source Toby SQL failure must try one physical save");
                    await Step("object-retry",39,ObjectBody());
                }else if(variant==3){
                    await Step("positive-object",39,ObjectBody());
                }else if(variant>=4){
                    if(variant==4)await Step("stale-token-direct",39,ObjectBody());else await Step("stale-token-repeat",39,ObjectBody());
                    if(CharStore.GetCompletedQuests(fixture.Store.FindCharacter(seed.Id)!).Contains(3157)||session.PendingStoryObject!=null)throw new InvalidDataException("Original stale Toby fixed token incorrectly saved");
                    var rejected=steps.Last().GetProperty("After");var before=steps.Last().GetProperty("Before");if(rejected.GetProperty("Revision").GetInt64()!=before.GetProperty("Revision").GetInt64())throw new InvalidDataException("Original stale-token C39 changed world");
                    CheckPool();Disconnect();game=new GameServer(fixture.Config,fixture.Store,log,new AuthPending());session=NewSession();await Entry("recovery-select");await Step("recovery-load",37,[]);await Step("positive-object",39,ObjectBody());
                }
                CheckPool();
                if(!CharStore.GetCompletedQuests(fixture.Store.FindCharacter(seed.Id)!).Contains(3157)||!session.AcceptedQuests.Contains(3054)||session.PendingStoryObject!=null)throw new InvalidDataException("Source Toby task completion must advance 3054");
                await Step("object-repeat",39,ObjectBody());await Step("door-after-object",45,door);if(session.MapId==76131)throw new InvalidDataException("Source Toby object must unlock door");await Step("next-load",37,[]);await Step("stale-object",39,ObjectBody());
                await Step("return",42,[]);Disconnect();game=new GameServer(fixture.Config,fixture.Store,log,new AuthPending());session=NewSession();await Step("restart-select",4,Select());await Step("town-object-stale",39,ObjectBody());
                if(!CharStore.GetCompletedQuests(fixture.Store.FindCharacter(seed.Id)!).Contains(3157))throw new InvalidDataException("Source Toby completed task lost on restart");CheckPool();
                cases.Add(new{Variant=variant,EntrySeed=entrySeed,Steps=steps,SqlAttempts=Attempts(sql),Now=DateTimeOffset.UtcNow.ToUnixTimeMilliseconds()});
            }finally{BoundaryFault(sql,false);BoundarySql(sql,"DROP TABLE IF EXISTS card_boundary_attempts");Disconnect();}
        }
        Console.WriteLine("CSHARP_ORDINARY_TOBY_HOST_SOURCE_PASS families=6 positive-pool=3 same-value-stale-token=2 actual-C16=true early-C39-deferred=true source-C37-resume=true direct/early-SQL-failure=2 door-deny/open=true duplicate/stale=true restart-preserved=true");return cases;
    }

    private static CharRow Level(CharStore store,CharRow row,int level){
        var root=JsonNode.Parse(row.StateJson)!.AsObject();root["level"]=level;root["exp"]=CharStore.TotalExpForLevel(level);
        return (CharRow?)typeof(CharStore).GetMethod("CommitCharacterState",Private,null,[typeof(CharRow),typeof(string),typeof(int)],null)!.Invoke(store,[row,root.ToJsonString(),level])??throw new InvalidDataException("Original source level fixture rejected");
    }
    private static async Task<object> ReadDungeonLow(string connection,FileLog log,string output,CharRow prototype,uint dungeon,bool exhausted=false){
        int minimum=StoryEntry.ForSelection(null,dungeon)?.Level??throw new InvalidDataException("Missing source gate");
        var fixture=NativeGameOracle.PreviewStore(connection,log,Path.Combine(output,$"ordinary-dungeon-{dungeon}-{(exhausted?"fatigue":"low")}"));string sql=Environment.GetEnvironmentVariable("CN100_PREVIEW_CONNECTION")!;var seed=Level(fixture.Store,NativeOrdinaryThreeCardClaimOracle.Seed(fixture.Store,prototype,1),exhausted?minimum:minimum-1);
        if(exhausted){var state=JsonNode.Parse(seed.StateJson)!.AsObject();state["fatigue"]=0;state["fatigue_day"]=CharStore.FatigueDay(DateTimeOffset.UtcNow);seed=(CharRow?)typeof(CharStore).GetMethod("CommitCharacterState",Private,null,[typeof(CharRow),typeof(string)],null)!.Invoke(fixture.Store,[seed,state.ToJsonString()])??throw new InvalidDataException("Original no-fatigue input rejected");}
        var entrySeed=new{SelectedId=seed.Id,Rows=Roster(sql,seed.AccountId),World=World(sql),Revision=Revision(sql),Mailbox=Document(fixture.Store),DocumentRevision=Revision(sql,true)};
        var game=new GameServer(fixture.Config,fixture.Store,log,new AuthPending());using var stream=new NativeOrdinaryThreeCardFlowOracle.CheckpointStream();var session=new GameSession{Authed=true,Account=seed.AccountId,Roster=fixture.Store.ListCharacters(seed.AccountId),Phase="Roster",Stream=stream,GamePort=10019,Perks=SoloPerks.Legacy,IsLoopback=true};
        async Task Invoke(ushort op,byte[] body){stream.Reset();await(Task)typeof(GameServer).GetMethod("DispatchAsync",Private)!.Invoke(game,[stream,session,$"ordinary-dungeon-{dungeon}-low",op,body])!;}
        byte[] select=BitConverter.GetBytes(checked((ushort)session.Roster.FindIndex(r=>r.Id==seed.Id)));
        try{await Invoke(4,select);await Invoke(1715,[]);session.Phase="Town";session.Town=38;session.Area=2;session.X=300;session.Y=250;session.Dir=5;
            var before=Roster(sql,seed.AccountId).Single(r=>r.Id==seed.Id);long rev=Revision(sql);long now=DateTimeOffset.UtcNow.UtcTicks;
            await Invoke(16,[(byte)dungeon,0,0,0,0]);var after=Roster(sql,seed.AccountId).Single(r=>r.Id==seed.Id);
            if(before.Level!=(exhausted?minimum:minimum-1)||exhausted&&CharStore.GetFatigue(before)!=0||before!=after||Revision(sql)!=rev||session.Phase!="Town"||!stream.Seen.Any(f=>f[0]==1&&BitConverter.ToUInt16(f,1)==16&&f.AsSpan(16).SequenceEqual(new byte[]{0,20,0})))throw new InvalidDataException("Original minimum-level rejection changed authority");
            Console.WriteLine($"CSHARP_ORDINARY_DUNGEON{dungeon}_{(exhausted?"FATIGUE":"LOW")}_SOURCE_PASS level={before.Level} source-min={minimum} no-write=true");
            return new{EntrySeed=entrySeed,Select=select,Before=before,After=after,Frames=stream.Seen.Select(f=>f.ToArray()).ToArray(),NowTicks=now,Minimum=minimum,Exhausted=exhausted};
        }finally{session.Stream=null;typeof(GameServer).GetMethod("UnregisterOnline",Private)!.Invoke(game,[session]);}
    }
    private static async Task<object> ReadDungeonBase(string connection,FileLog log,string output,CharRow prototype,uint dungeon,int[] path,int expectedKills){
        var fixture=NativeGameOracle.PreviewStore(connection,log,Path.Combine(output,$"ordinary-dungeon-{dungeon}-native"));string sql=Environment.GetEnvironmentVariable("CN100_PREVIEW_CONNECTION")!;var seed=NativeOrdinaryThreeCardClaimOracle.Seed(fixture.Store,prototype,1);if(dungeon!=5)seed=Level(fixture.Store,seed,StoryEntry.ForSelection(null,dungeon)!.Level);
        var origin=new{SelectedId=seed.Id,Rows=Roster(sql,seed.AccountId),World=World(sql),Revision=Revision(sql),Mailbox=Document(fixture.Store),DocumentRevision=Revision(sql,true)};
        var game=new GameServer(fixture.Config,fixture.Store,log,new AuthPending());using var stream=new NativeOrdinaryThreeCardFlowOracle.CheckpointStream();
        var session=new GameSession{Authed=true,Account=seed.AccountId,Roster=fixture.Store.ListCharacters(seed.AccountId),Phase="Roster",Stream=stream,GamePort=10019,Perks=SoloPerks.Legacy,IsLoopback=true};
        async Task Invoke(string method,params object?[] args)=>await(Task)typeof(GameServer).GetMethod(method,Private)!.Invoke(game,args)!;
        JsonElement View()=>JsonSerializer.SerializeToElement(new{Physical=Roster(sql,seed.AccountId).Single(row=>row.Id==seed.Id),World=World(sql),Revision=Revision(sql),DocumentRevision=Revision(sql,true),Mailbox=Document(fixture.Store),Runtime=NativeRoomLoadingOracle.View(session),Cards=NativeOrdinaryThreeSettlementOracle.Cards(session)});
        async Task<JsonElement> Step(ushort op,byte[] body,string name){var before=View();stream.Reset();long now=DateTimeOffset.UtcNow.UtcTicks;await Invoke("DispatchAsync",stream,session,$"ordinary-dungeon-{dungeon}",op,body);return JsonSerializer.SerializeToElement(new{Name=name,Opcode=op,Body=body,Before=before,After=View(),Frames=stream.Seen.Select(f=>f.ToArray()).ToArray(),NowTicks=now});}
        var steps=new List<JsonElement>();var pickups=new List<object>();int killed=0;bool picked=false;var rooms=Packets.DungeonRooms(dungeon);
        var objectives=JsonSerializer.SerializeToElement(typeof(EpicQuests).GetProperty("Objectives",BindingFlags.Static|BindingFlags.NonPublic)!.GetValue(null)!);var clears=objectives.GetProperty("DungeonClears").Deserialize<EpicQuests.ClearDef[]>()!;
        var entryCandidates=clears.Where(clear=>Enumerable.Range(0,5).Any(difficulty=>clear.AppliesTo(dungeon,difficulty))&&QuestCatalog.IsAutoMission(clear.Quest)).Select(clear=>clear.Quest).Concat(objectives.GetProperty("AutoAccept").EnumerateArray().Where(auto=>auto.GetProperty("Dungeons").EnumerateArray().Any(d=>d.GetUInt32()==dungeon)).Select(auto=>auto.GetProperty("Quest").GetUInt32())).Distinct().ToArray();
        if(entryCandidates.Length!=0)throw new InvalidDataException("Native ordinary scope requires no independent auto-entry missions");
        try{
            steps.Add(await Step(4,BitConverter.GetBytes(checked((ushort)session.Roster.FindIndex(r=>r.Id==seed.Id))),"select"));steps.Add(await Step(1715,[],"ready"));
            session.Phase="Town";session.Town=38;session.Area=1;session.X=450;session.Y=234;session.Dir=5;
            var denied=await Step(16,[(byte)dungeon,0,0,0,0],"wrong-entrance");steps.Add(denied);if(session.Phase!="Town"||denied.GetProperty("Before").GetProperty("Revision").GetInt64()!=denied.GetProperty("After").GetProperty("Revision").GetInt64())throw new InvalidDataException("Original dungeon5 wrong entrance changed authority");
            session.Area=2;session.X=300;session.Y=250;
            int faultAttempts=0,pickupFaultAttempts=0,cardFaultAttempts=0,paidFaultAttempts=0;
            if(dungeon==9){for(int repeat=0;repeat<2;repeat++){var selector=await Step(15,[],"selector-no-run");steps.Add(selector);if(session.Phase!="Town"||session.DungeonEnteredAt!=default||selector.GetProperty("Before").GetProperty("Revision").GetInt64()!=selector.GetProperty("After").GetProperty("Revision").GetInt64())throw new InvalidDataException("Original selection page must not create a run");}}
            if(dungeon>=6){
                BoundaryFault(sql,false);BoundarySql(sql,"DROP TABLE IF EXISTS card_boundary_attempts");BoundarySql(sql,"CREATE TABLE card_boundary_attempts(marker INT NOT NULL) ENGINE=MyISAM");
                try{BoundaryFault(sql,true);var failed=await Step(16,[(byte)dungeon,0,0,0,4],"entry-sql-rejected");steps.Add(failed);faultAttempts=Attempts(sql);if(faultAttempts!=1||session.Phase!="Town"||failed.GetProperty("Before").GetProperty("Revision").GetInt64()!=failed.GetProperty("After").GetProperty("Revision").GetInt64())throw new InvalidDataException("Original dungeon6 failed entry did not preserve SQL assets");}
                finally{BoundaryFault(sql,false);BoundarySql(sql,"DROP TABLE IF EXISTS card_boundary_attempts");}
            }
            steps.Add(await Step(16,[(byte)dungeon,0,0,0,4],"entry-fixed-normal"));
            async Task SilentStep(ushort op,byte[] body,string name){var before=session.DungeonEnteredAt;var runtime=NativeRoomLoadingOracle.View(session);var check=await Step(op,body,name);steps.Add(check);if(check.GetProperty("Frames").GetArrayLength()!=0||session.DungeonEnteredAt!=before||check.GetProperty("Before").GetProperty("Revision").GetInt64()!=check.GetProperty("After").GetProperty("Revision").GetInt64()||JsonSerializer.Serialize(runtime)!=JsonSerializer.Serialize(NativeRoomLoadingOracle.View(session)))throw new InvalidDataException($"Original wrong phase/stale request changed authority: {name}");}
            if(dungeon==9){await SilentStep(16,[(byte)dungeon,0,0,0,4],"repeat-entry-loading");await SilentStep(39,BitConverter.GetBytes((uint)Packets.BaseRoomMonsters(rooms[0]).First().Item1),"kill-before-ready");}
            steps.Add(await Step(37,[],"load"));
            if(dungeon==9)await SilentStep(16,[(byte)dungeon,0,0,0,0],"repeat-entry-dungeon");
            if(session.DungeonId!=dungeon||session.ActiveDungeonRoute!=null||session.AcceptedQuests.Count!=0||session.Phase!="Dungeon"||session.DungeonDifficulty!=0)throw new InvalidDataException("Original dungeon5 base admission rejected");
            Packets.TryOrdinaryRoomCoordinates(dungeon,1,rooms[1],out var x1,out var y1);
            var early=await Step(45,[x1,y1],"uncleared-door-denied");steps.Add(early);if(session.MapId!=rooms[0])throw new InvalidDataException("Original dungeon5 admitted uncleared exit");
            bool staleActorChecked=false;
            foreach(int index in path){
                uint map=rooms[index];if(session.MapId!=map){Packets.TryOrdinaryRoomCoordinates(dungeon,index,map,out var x,out var y);steps.Add(await Step(45,[x,y],"move"));steps.Add(await Step(37,[],"load"));if(session.MapId!=map||session.Phase!="Dungeon")throw new InvalidDataException("Original dungeon5 move rejected");if(dungeon==9&&!staleActorChecked){await SilentStep(39,BitConverter.GetBytes((uint)Packets.BaseRoomMonsters(rooms[0]).First().Item1),"stale-old-room-kill");staleActorChecked=true;}}
                foreach(var actor in Packets.BaseRoomMonsters(map)){
                    if(session.KilledByMap.TryGetValue(map,out var dead)&&dead.Contains(actor.Item1))continue;
                    var prior=session.GroundDrops.Keys.ToHashSet();steps.Add(await Step(39,BitConverter.GetBytes((uint)actor.Item1),"kill"));killed++;
                    if(killed==1){var repeat=await Step(39,BitConverter.GetBytes((uint)actor.Item1),"repeat-kill");steps.Add(repeat);if(repeat.GetProperty("Before").GetProperty("Revision").GetInt64()!=repeat.GetProperty("After").GetProperty("Revision").GetInt64())throw new InvalidDataException("Original repeated kill wrote assets");}
                    if(!picked && session.GroundDrops.Values.FirstOrDefault(d=>!prior.Contains(d.Key)) is {} drop){
                        JsonElement? failedPickup=null;
                        if(dungeon==7){
                            BoundaryFault(sql,false);BoundarySql(sql,"DROP TABLE IF EXISTS card_boundary_attempts");BoundarySql(sql,"CREATE TABLE card_boundary_attempts(marker INT NOT NULL) ENGINE=MyISAM");
                            try{BoundaryFault(sql,true);var rejected=await Step(43,BitConverter.GetBytes(drop.Key),"pickup-sql-rejected");failedPickup=rejected;pickupFaultAttempts=Attempts(sql);if(pickupFaultAttempts!=1||session.GroundDrops[drop.Key].Picked||rejected.GetProperty("Before").GetProperty("Revision").GetInt64()!=rejected.GetProperty("After").GetProperty("Revision").GetInt64()||!stream.Seen.Any(f=>f[0]==1&&BitConverter.ToUInt16(f,1)==43&&f.AsSpan(16).SequenceEqual(new byte[]{0,22,0})))throw new InvalidDataException("Original pickup SQL refusal must preserve retryable ground and assets");}
                            finally{BoundaryFault(sql,false);BoundarySql(sql,"DROP TABLE IF EXISTS card_boundary_attempts");}
                        }
                        var first=await Step(43,BitConverter.GetBytes(drop.Key),"actual-pickup");var replay=await Step(43,BitConverter.GetBytes(drop.Key),"repeat-pickup");pickups.Add(new{drop.Key,drop.Item,drop.Count,Failed=failedPickup,First=first,Replay=replay});picked=true;
                    }
                }
            }
            if(killed!=expectedKills||!session.SettlementStarted||session.SettlementPublished||!picked)throw new InvalidDataException("Original dungeon5 requires full eight-room clear and observed pickup");
            steps.Add(await Step(46,[],"clear"));steps.Add(await Step(46,[],"repeat-clear"));steps.Add(await Step(69,[],"scroll"));steps.Add(await Step(70,[],"card-layout"));
            var reward=new{FreeItem=session.CardEquipment,FreeGold=session.CardRound!.Gold[0]};
            if(dungeon==8){
                BoundaryFault(sql,false);BoundarySql(sql,"DROP TABLE IF EXISTS card_boundary_attempts");BoundarySql(sql,"CREATE TABLE card_boundary_attempts(marker INT NOT NULL) ENGINE=MyISAM");
                try{BoundaryFault(sql,true);var failed=await Step(71,[0],"free-card-sql-rejected");steps.Add(failed);cardFaultAttempts=Attempts(sql);if(cardFaultAttempts!=1||session.FreeCardClaimed||session.FreeCardIndex>=0||failed.GetProperty("Before").GetProperty("Revision").GetInt64()!=failed.GetProperty("After").GetProperty("Revision").GetInt64()||!stream.Seen.Any(f=>f[0]==1&&BitConverter.ToUInt16(f,1)==71&&f.AsSpan(16).SequenceEqual((byte[])typeof(GameServer).GetMethod("CardRejection",BindingFlags.Static|BindingFlags.NonPublic)!.Invoke(null,[(byte)22])!))||session.CardEquipment!=reward.FreeItem||session.CardRound!.Gold[0]!=reward.FreeGold||failed.GetProperty("Before").GetProperty("Physical").GetRawText()!=failed.GetProperty("After").GetProperty("Physical").GetRawText()||failed.GetProperty("Before").GetProperty("DocumentRevision").GetInt64()!=failed.GetProperty("After").GetProperty("DocumentRevision").GetInt64())throw new InvalidDataException("Original manual card SQL refusal must retain frozen reward and not write assets");}
                finally{BoundaryFault(sql,false);BoundarySql(sql,"DROP TABLE IF EXISTS card_boundary_attempts");}
            }
            steps.Add(await Step(71,[0],"free-card"));steps.Add(await Step(71,[0],"repeat-card"));
            if(dungeon==9){
                BoundaryFault(sql,false);BoundarySql(sql,"DROP TABLE IF EXISTS card_boundary_attempts");BoundarySql(sql,"CREATE TABLE card_boundary_attempts(marker INT NOT NULL) ENGINE=MyISAM");
                var paid=session.CardRound!.PaidRewards[0];
                try{BoundaryFault(sql,true);var failed=await Step(71,[1,1],"paid-card-sql-rejected");steps.Add(failed);paidFaultAttempts=Attempts(sql);if(paidFaultAttempts!=1||session.PaidCardRevealed||session.PaidCardIndex>=0||session.CardRound.PaidRewards[0]!=paid||failed.GetProperty("Before").GetProperty("Revision").GetInt64()!=failed.GetProperty("After").GetProperty("Revision").GetInt64()||!stream.Seen.Any(f=>f[0]==1&&BitConverter.ToUInt16(f,1)==71&&f.AsSpan(16).SequenceEqual((byte[])typeof(GameServer).GetMethod("CardRejection",BindingFlags.Static|BindingFlags.NonPublic)!.Invoke(null,[(byte)22])!)))throw new InvalidDataException("Original paid card SQL refusal must retain reward and not debit wallet");}
                finally{BoundaryFault(sql,false);BoundarySql(sql,"DROP TABLE IF EXISTS card_boundary_attempts");}
                var granted=await Step(71,[1,1],"paid-card");steps.Add(granted);var paidBefore=granted.GetProperty("Before").GetProperty("Physical").Deserialize<CharRow>()!;var paidAfter=granted.GetProperty("After").GetProperty("Physical").Deserialize<CharRow>()!;if(CharStore.GetGold(paidBefore)-CharStore.GetGold(paidAfter)!=SettlementCardRound.PaidCost||CharStore.GetInventory(paidAfter).Where(i=>i.ItemId==paid).Sum(i=>(long)i.Count)-CharStore.GetInventory(paidBefore).Where(i=>i.ItemId==paid).Sum(i=>(long)i.Count)!=1||JsonNode.Parse(paidAfter.StateJson)?["dungeon_reward_receipts"]?[$"paid-card:{session.DungeonEnteredAt.UtcTicks}"]?.GetValue<bool>()!=true)throw new InvalidDataException("Original paid card cost/reward/receipt mismatch");var replay=await Step(71,[1,1],"repeat-paid-card");steps.Add(replay);
                if(!session.PaidCardRevealed||session.PaidCardIndex!=1||replay.GetProperty("Before").GetProperty("Revision").GetInt64()!=replay.GetProperty("After").GetProperty("Revision").GetInt64())throw new InvalidDataException("Original paid card repeat did not retain authority");
            }
            steps.Add(await Step(42,[],"exit"));
            if(session.Phase!="Town"||session.Town!=38||session.Area!=2||session.X!=300||session.Y!=250)throw new InvalidDataException("Original dungeon5 did not restore entry position");
            Console.WriteLine($"CSHARP_ORDINARY_DUNGEON{dungeon}_TCP_SOURCE_PASS kills={killed} rooms={rooms.Length} actual-pickups={pickups.Count} clear=true repeated=true exit-original-position=true entry-sql-fault-attempts={faultAttempts} pickup-sql-fault-attempts={pickupFaultAttempts} card-sql-fault-attempts={cardFaultAttempts} paid-sql-fault-attempts={paidFaultAttempts}");
            return new{EntrySeed=origin,Commands=steps,Pickups=pickups,Rewards=reward,KillerCommands=killed,EntryFaultAttempts=faultAttempts,PickupFaultAttempts=pickupFaultAttempts,CardFaultAttempts=cardFaultAttempts,PaidFaultAttempts=paidFaultAttempts,LootTapes=dungeon>=8?NativeOrdinaryThreeCombatOracle.BaseLootTapes(dungeon):null,OnEntryCandidates=entryCandidates,Directory=NativeOrdinaryCatalogOracle.Directory(),Metadata=dungeon switch{5=>NativeOrdinaryCatalogOracle.MapFive(),6=>NativeOrdinaryCatalogOracle.MapSix(),7=>NativeOrdinaryCatalogOracle.MapSeven(),8=>NativeOrdinaryCatalogOracle.MapEight(),9=>NativeOrdinaryCatalogOracle.MapNine(),_=>throw new InvalidDataException("Unimplemented source fixture")}};
        }finally{session.Stream=null;typeof(GameServer).GetMethod("UnregisterOnline",Private)!.Invoke(game,[session]);}
    }
}
