using System.Buffers.Binary;
using System.Net;
using System.Net.Sockets;
using System.Text;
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
        Console.WriteLine($"CSHARP_ORDINARY3_CARD_NETWORK_SOURCE_PASS families={cases.Count} actual-kills=128 full-DispatchAsync=true socket-post-hooks=original-order automatic-before-C70=true ACK72-real42=true Journey-shared-cache=true");return new{Cases=cases,BoundaryCases=await ReadBoundaries(connection,log,output,prototype),MailCases=await ReadMail(connection,log,output,prototype),MasteryHost=await ReadMasteryHost(connection,log,output,prototype),TobyHost=await ReadTobyHost(connection,log,output,prototype),LoadingLifecycle=await ReadLoadingLifecycle(connection,log,output,prototype),OrdinaryLife=await ReadOrdinaryLife(connection,log,output,prototype),RevivalRefill=await ReadRevivalRefill(connection,log,output,prototype),PickupCapacity=await ReadPickupCapacity(connection,log,output,prototype),EntryDifficulty=await ReadEntryDifficulty(connection,log,output,prototype),MultiMail=await ReadMultiMail(connection,log,output,prototype),DungeonFive=await ReadDungeonBase(connection,log,output,prototype,5,[0,1,2,3,4,1,6,5,7],50),DungeonSix=await ReadDungeonBase(connection,log,output,prototype,6,[0,1,3,4,2,4,5,6],63),DungeonSixLow=await ReadDungeonLow(connection,log,output,prototype,6),DungeonSeven=await ReadDungeonBase(connection,log,output,prototype,7,[0,1,2,1,3,4,5,6],52),DungeonSevenLow=await ReadDungeonLow(connection,log,output,prototype,7),DungeonEight=await ReadDungeonBase(connection,log,output,prototype,8,[0,1,2,1,3,4,5,6],61),DungeonEightLow=await ReadDungeonLow(connection,log,output,prototype,8),DungeonNine=await ReadDungeonBase(connection,log,output,prototype,9,[0,1,2,1,3,4,5,6],55),DungeonNineLow=await ReadDungeonLow(connection,log,output,prototype,9),DungeonNineFatigue=await ReadDungeonLow(connection,log,output,prototype,9,true)};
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

    // Actual TCP, original serialized dispatcher and natural C39 drops.
    // Only initial persisted bag input is prepared; no runtime ground injection.
    private static async Task<object> ReadPickupCapacity(string connection,FileLog log,string output,CharRow prototype)
    {
        var cases=new List<object>();
        var metadata=JsonSerializer.SerializeToElement(NativeOrdinaryThreeCombatOracle.Metadata());
        var items=metadata.GetProperty("Items").EnumerateArray().ToArray();
        for(int variant=0;variant<4;variant++){
            var fixture=NativeGameOracle.PreviewStore(connection,log,Path.Combine(output,$"ordinary3-pickup-capacity-{variant}"));
            string sql=Environment.GetEnvironmentVariable("CN100_PREVIEW_CONNECTION")!;
            var seed=NativeOrdinaryThreeCardClaimOracle.Seed(fixture.Store,prototype,1);
            var state=JsonNode.Parse(seed.StateJson)!.AsObject();state["inventory_expansion_stage"]=0;
            var inventory=new JsonArray();var locks=new JsonObject();
            void Add(int slot,long item,long count){inventory.Add(new JsonArray(slot,item,count));locks[slot.ToString()]=false;}
            if(variant==0){
                foreach(int slot in Enumerable.Range(9,32))Add(slot,400290164,1);
                foreach(int slot in Enumerable.Range(3,6).Concat(Enumerable.Range(65,32)))Add(slot,1065,3);
                foreach(int slot in Enumerable.Range(121,32))Add(slot,3030,3);
                foreach(int slot in Enumerable.Range(233,32))Add(slot,3619,3);
            }else{
                Add(9,400290164,1);Add(65,1065,3);Add(66,6002,7);Add(67,6004,8);
                long[] materials=[3027,3028,3030,3142,3151,3156];
                for(int i=0;i<materials.Length;i++)Add(121+i,materials[i],i+1);
                Add(233,3610,2);Add(234,3619,3);
                state["durability"]=new JsonObject{{"9",2}};
                state["equipment_craft"]=new JsonObject{{"9",new JsonObject{{"Item",400290164},{"Upgrade",3}}}};
            }
            inventory.Add(new JsonArray(363,3033,23));
            state["inventory"]=inventory;state["inventory_locks"]=locks;
            seed=(CharRow?)typeof(CharStore).GetMethod("CommitCharacterState",Private,null,[typeof(CharRow),typeof(string)],null)!.Invoke(fixture.Store,[seed,state.ToJsonString()])??throw new InvalidDataException("Source capacity seed rejected");
            var origin=new{SelectedId=seed.Id,Rows=Roster(sql,seed.AccountId),World=World(sql),Revision=Revision(sql),Mailbox=Document(fixture.Store),DocumentRevision=Revision(sql,true)};
            var pending=new AuthPending();var game=new GameServer(fixture.Config,fixture.Store,log,pending);
            if(!CharStore.CheckPassword("tcp-test-only",fixture.Store.GetAccount(seed.AccountId).PasswordHash))throw new InvalidDataException("Actual TCP source account proof");
            using var stop=new CancellationTokenSource();var listener=new TcpListener(IPAddress.Loopback,0);listener.Start();var loop=game.RunAsync(listener,stop.Token);
            TcpClient? client=null;NetworkStream? stream=null;GameSession? session=null;ushort sequence=0;var steps=new List<JsonElement>();int killed=0;
            CharRow Row()=>Roster(sql,seed.AccountId).Single(r=>r.Id==seed.Id);
            long? FixedVersion(CharRow? row)=>row==null?null:(long?)typeof(CharRow).GetProperty("FixedMaterialRevision",Private)!.GetValue(row);
            JsonElement View()=>JsonSerializer.SerializeToElement(new{Physical=Row(),Revision=Revision(sql),World=World(sql),DocumentRevision=Revision(sql,true),Mailbox=Document(fixture.Store),Runtime=session==null?null:NativeRoomLoadingOracle.View(session),SelectedFixed=FixedVersion(session?.Selected),CurrentFixed=FixedVersion(fixture.Store.ListCharacters(seed.AccountId).Single(r=>r.Id==seed.Id))});
            byte[] Request(ushort op,byte[] body){var packet=new byte[13+body.Length];packet[0]=1;BinaryPrimitives.WriteUInt16LittleEndian(packet.AsSpan(1),op);BinaryPrimitives.WriteInt32LittleEndian(packet.AsSpan(3),packet.Length);BinaryPrimitives.WriteUInt16LittleEndian(packet.AsSpan(11),sequence++);body.CopyTo(packet,13);BinaryPrimitives.WriteUInt32LittleEndian(packet.AsSpan(7),Wire.Checksum(packet.AsSpan(11)));return packet;}
            async Task<JsonElement> Step(string name,ushort op,byte[] body,bool fault=false){
                var before=View();var frames=new List<byte[]>();long now=DateTimeOffset.UtcNow.UtcTicks;int attempts=0;
                if(fault){BoundaryFault(sql,false);BoundarySql(sql,"DROP TABLE IF EXISTS card_boundary_attempts");BoundarySql(sql,"CREATE TABLE card_boundary_attempts(marker INT NOT NULL) ENGINE=MyISAM");BoundaryFault(sql,true);}
                try{using var wait=new CancellationTokenSource(TimeSpan.FromSeconds(20));foreach(var req in new[]{Request(op,body),Request(637,[]),Request(637,[])})await stream!.WriteAsync(req,wait.Token);int fences=0;while(fences<2){var f=await Wire.ReadServerFrameAsync(stream!,wait.Token);if(f[0]==1&&BitConverter.ToUInt16(f,1)==637)fences++;else frames.Add(f);}}
                finally{if(fault){attempts=Attempts(sql);BoundaryFault(sql,false);BoundarySql(sql,"DROP TABLE IF EXISTS card_boundary_attempts");}}
                if(op==4)session=((IEnumerable<KeyValuePair<int,GameSession>>)typeof(GameServer).GetField("_online",Private)!.GetValue(game)!).Single(pair=>pair.Key==seed.Id).Value;
                var result=JsonSerializer.SerializeToElement(new{Name=name,Opcode=op,Body=body,NowTicks=now,Before=before,After=View(),Frames=frames,Attempts=attempts});steps.Add(result);return result;
            }
            async Task Open(string name){
                pending.Set(seed.AccountId,"aabbccddee77");sequence=0;client=new TcpClient();await client.ConnectAsync((IPEndPoint)listener.LocalEndpoint);stream=client.GetStream();
                using(var wait=new CancellationTokenSource(TimeSpan.FromSeconds(10))){var welcome=await Wire.ReadServerFrameAsync(stream,wait.Token);if(welcome[0]!=1||BitConverter.ToUInt16(welcome,1)!=1)throw new InvalidDataException("Source TCP welcome");}
                await Step(name+"-585",585,new byte[8].Concat(Encoding.ASCII.GetBytes("aabbccddee77")).ToArray());await Step(name+"-8",8,[]);
                await Step(name+"-select",4,BitConverter.GetBytes(checked((ushort)Array.FindIndex(origin.Rows,r=>r.Id==seed.Id))));
            }
            void NoWrite(JsonElement step){var a=step.GetProperty("Before");var b=step.GetProperty("After");foreach(string name in new[]{"Physical","Revision","World","DocumentRevision","Mailbox"})if(a.GetProperty(name).GetRawText()!=b.GetProperty(name).GetRawText())throw new InvalidDataException("Source refused pickup wrote "+name+" "+step.GetProperty("Name"));}
            byte[][] PacketsOf(JsonElement step)=>step.GetProperty("Frames").EnumerateArray().Select(f=>f.GetBytesFromBase64()).ToArray();
            (byte,ushort)[] PickupKeys(JsonElement step)=>PacketsOf(step).Select(f=>(f[0],BitConverter.ToUInt16(f,1))).Where(k=>k==(1,43)||k==(0,39)||k==(0,14)||k==(0,53)).ToArray();
            bool Ack(JsonElement step,byte[] expected)=>PacketsOf(step).Any(f=>f[0]==1&&BitConverter.ToUInt16(f,1)==43&&f.AsSpan(16).SequenceEqual(expected));
            void UnchangedBag(CharRow before,CharRow after){var a=JsonNode.Parse(before.StateJson)!;var b=JsonNode.Parse(after.StateJson)!;foreach(var name in new[]{"inventory","inventory_locks","equipment_craft","adventure_item_expiry","dungeon_reward_receipts"})if(!JsonNode.DeepEquals(a[name],b[name]))throw new InvalidDataException("Re-entry changed pickup asset "+name);}
            uint? pickedKey=null;uint pickedMap=0;bool stale=false;object? natural=null;
            try{
                await Open("initial");var selectedPool=World(sql).GetProperty("AccountFixedMaterials").GetProperty(seed.AccountId);if(selectedPool.GetProperty("Counts").EnumerateArray().Sum(v=>v.GetInt64())!=23)throw new InvalidDataException("Source positive fixed pool missing");await Step("ready",1715,[]);await Step("private",36,[38,0,0,0,1,194,1,234,0,5]);await Step("move-private",35,[194,1,74,1,2,0,0]);await Step("entrance",36,[38,0,0,0,2,44,1,250,0,5]);
                await Step("entry",16,[3,0,0,0,0]);await Step("load",37,[]);
                if(session!.DungeonId!=3||session.Phase!="Dungeon"||session.ActiveDungeonRoute!=null)throw new InvalidDataException("Actual source ordinary entry");
                var unknown=await Step("unknown-key",43,BitConverter.GetBytes(uint.MaxValue));NoWrite(unknown);if(!Ack(unknown,[0,22,0]))throw new InvalidDataException("Unknown source ground key");
                var shortPick=await Step("short-key",43,[1,2,3]);NoWrite(shortPick);if(PacketsOf(shortPick).Any(f=>BitConverter.ToUInt16(f,1) is 43 or 39 or 14))throw new InvalidDataException("Ordinary story-map short C43 must be silent");
                foreach(int index in new[]{0,1,3,4,2,4,5}){
                    if(variant>=2&&pickedKey.HasValue)break;
                    uint map=Packets.DungeonRooms(3)[index];
                    if(session.MapId!=map){Packets.TryOrdinaryRoomCoordinates(3,index,map,out var x,out var y);await Step("move",45,[x,y]);await Step("load",37,[]);if(session.MapId!=map||session.Phase!="Dungeon")throw new InvalidDataException("Actual source room move");
                        if(pickedKey.HasValue&&!stale&&map!=pickedMap){var retained=session.GroundDrops.ContainsKey(pickedKey.Value);var old=await Step("stale-room-key",43,BitConverter.GetBytes(pickedKey.Value));NoWrite(old);if(retained?PacketsOf(old).Any(f=>BitConverter.ToUInt16(f,1) is 43 or 39 or 14):!Ack(old,[0,22,0]))throw new InvalidDataException("Source wrong-room pickup boundary");stale=true;}}
                    foreach(var actor in Packets.BaseRoomMonsters(map)){
                        if(session.KilledByMap.TryGetValue(map,out var dead)&&dead.Contains(actor.Item1))continue;var preceding=session.GroundDrops.Keys.ToHashSet();var kill=await Step("kill",39,BitConverter.GetBytes((uint)actor.Item1));killed++;
                        if(pickedKey.HasValue)continue;
                        var drop=session.GroundDrops.Values.FirstOrDefault(d=>d.Item>0&&!preceding.Contains(d.Key));
                        if(drop==null)continue;
                        var ground=PacketsOf(kill).Single(f=>f[0]==0&&BitConverter.ToUInt16(f,1)==38);
                        int count=BitConverter.ToUInt16(ground,18);if(!Enumerable.Range(0,count).Any(i=>BitConverter.ToUInt32(ground,20+161*i)==drop.Key&&BitConverter.ToUInt32(ground,26+161*i)==drop.Item&&BitConverter.ToUInt32(ground,30+161*i)==drop.Count))throw new InvalidDataException("Actual C39 did not publish picked item");
                        if(variant>=2){
                            var original=Row();var originalRevision=Revision(sql);
                            if(variant==3){
                                var first=await Step("token-first-grant",43,BitConverter.GetBytes(drop.Key));
                                if(!Ack(first,[1])||!PickupKeys(first).SequenceEqual(new (byte,ushort)[]{(1,43),(0,39),(0,14),(0,53)})||!session.GroundDrops[drop.Key].Picked||Revision(sql)!=originalRevision+1)throw new InvalidDataException("Actual receipt not granted before stale token");
                                if(JsonNode.Parse(Row().StateJson)?["dungeon_reward_receipts"]?[$"pickup:{session.DungeonEnteredAt.UtcTicks}:{drop.Key}"]?.GetValue<bool>()!=true)throw new InvalidDataException("Actual source receipt missing");
                            }
                            var physical=Row();var selected=session.Selected!;long? old=FixedVersion(selected);
                            foreach(bool credit in new[]{false,true}){
                                var b=View();var current=fixture.Store.ListCharacters(seed.AccountId).Single(r=>r.Id==seed.Id);
                                var bag=CharStore.GetInventory(current);bag.RemoveAll(item=>item.ItemId==3033);if(credit)bag.Add((363,3033,23));
                                var write=typeof(CharStore).GetMethod("WithInventory",BindingFlags.Static|BindingFlags.NonPublic,null,[typeof(string),typeof(List<(int,long,long)>)],null)!;
                                var json=(string)write.Invoke(null,[current.StateJson,bag])!;
                                if(typeof(CharStore).GetMethod("CommitCharacterState",Private,null,[typeof(CharRow),typeof(string)],null)!.Invoke(fixture.Store,[current,json])==null)throw new InvalidDataException("Actual source pool credit/debit rejected");
                                var a=View();if(a.GetProperty("Revision").GetInt64()!=b.GetProperty("Revision").GetInt64()+1||a.GetProperty("Physical").GetRawText()!=b.GetProperty("Physical").GetRawText())throw new InvalidDataException("Pool change altered physical row");
                                steps.Add(JsonSerializer.SerializeToElement(new{Name=credit?"pool-credit":"pool-debit",Opcode=0,Body=Array.Empty<byte>(),Before=b,After=a,Frames=Array.Empty<byte[]>(),Attempts=0}));
                            }
                            var nowCurrent=fixture.Store.ListCharacters(seed.AccountId).Single(r=>r.Id==seed.Id);
                            if(old==null||FixedVersion(nowCurrent)!=old+2||FixedVersion(session.Selected)!=old||selected.StateJson!=nowCurrent.StateJson||!RawMatchesCurrent(fixture.Store,session.Selected))throw new InvalidDataException("Actual same-value stale source token missing");
                            for(int tokenAttempt=0;tokenAttempt<2;tokenAttempt++){
                                var deniedToken=await Step("stale-token-"+tokenAttempt,43,BitConverter.GetBytes(drop.Key),true);NoWrite(deniedToken);
                                if(deniedToken.GetProperty("Attempts").GetInt32()!=0||!Ack(deniedToken,variant==2?[0,22,0]:[1])||!PickupKeys(deniedToken).SequenceEqual(variant==2?new (byte,ushort)[]{(1,43)}:new (byte,ushort)[]{(1,43),(0,39),(0,53)})||session.GroundDrops[drop.Key].Picked!=(variant==3))throw new InvalidDataException("Original stale token changed pickup or receipt");
                                if(FixedVersion(session.Selected)!=old)throw new InvalidDataException("Original stale pickup refreshed token");
                            }
                            if(!Equals(physical,Row()))throw new InvalidDataException("Stale token changed physical");
                            pickedKey=drop.Key;pickedMap=map;natural=new{drop.Key,drop.Item,drop.Count,Map=map,Kill=kill};break;
                        }
                        var before=Row();var denied=await Step("item-probe-sql",43,BitConverter.GetBytes(drop.Key),true);NoWrite(denied);
                        if(!Ack(denied,[0,22,0])||!PickupKeys(denied).SequenceEqual(new (byte,ushort)[]{(1,43)})||denied.GetProperty("Attempts").GetInt32()!=(variant==0?0:1)||session.GroundDrops[drop.Key].Picked)throw new InvalidDataException("Source full/SQL pickup failure");
                        var claimed=await Step("natural-item-pick",43,BitConverter.GetBytes(drop.Key));
                        int slot=-1;var rule=items.Single(i=>i.GetProperty("Item").GetInt64()==drop.Item);
                        if(variant==0){NoWrite(claimed);if(!Ack(claimed,[0,22,0])||!PickupKeys(claimed).SequenceEqual(new (byte,ushort)[]{(1,43)})||session.GroundDrops[drop.Key].Picked)throw new InvalidDataException("Source full bag accepted item");}
                        else{
                            var after=Row();var old=CharStore.GetInventory(before);var next=CharStore.GetInventory(after);var added=next.Where(i=>i.ItemId==drop.Item&&!old.Contains(i)).ToArray();
                            int expected=rule.GetProperty("Start").GetInt32() switch{9=>10,65=>68,121=>127,233=>235,_=>throw new InvalidDataException("Unreviewed actual loot tab")};
                            if(added.Length!=1||added[0].Slot!=expected||added[0].Count!=drop.Count||old.Any(i=>!next.Contains(i))||!Ack(claimed,[1])||!session.GroundDrops[drop.Key].Picked||session.GroundDrops[drop.Key].Slot!=expected||PacketsOf(claimed).Count(f=>f[0]==0&&BitConverter.ToUInt16(f,1)==14)!=1)throw new InvalidDataException("Source locked bag placement changed");
                            slot=expected;var b=JsonNode.Parse(before.StateJson)!;var a=JsonNode.Parse(after.StateJson)!;foreach(var name in new[]{"inventory_locks","equipment_craft"})if(!JsonNode.DeepEquals(b[name],a[name]))throw new InvalidDataException("Source pickup altered locked old instance "+name);
                            if(b["durability"] is JsonObject oldDurability && oldDurability.Any(kv=>!JsonNode.DeepEquals(kv.Value,a["durability"]?[kv.Key])))throw new InvalidDataException("Source pickup altered old durability");
                            if(!PickupKeys(claimed).SequenceEqual(new (byte,ushort)[]{(1,43),(0,39),(0,14),(0,53)}))throw new InvalidDataException("Source grant packet order");int max=rule.GetProperty("Durability").GetInt32();if(max>0&&a["durability"]?[slot.ToString()]?.GetValue<int>()!=max)throw new InvalidDataException("Source new instance durability");
                            int days=rule.GetProperty("VoucherDays").GetInt32();if(days>0){var exp=a["adventure_item_expiry"]?[slot.ToString()] as JsonArray;long start=new DateTimeOffset(claimed.GetProperty("NowTicks").GetInt64(),TimeSpan.Zero).ToUnixTimeSeconds(),end=DateTimeOffset.UtcNow.ToUnixTimeSeconds();if(exp==null||exp[0]!.GetValue<long>()!=drop.Item||exp[1]!.GetValue<long>()<start+days*86400||exp[1]!.GetValue<long>()>end+days*86400)throw new InvalidDataException("Source natural voucher expiry");}
                            if(a["dungeon_reward_receipts"]?[$"pickup:{session.DungeonEnteredAt.UtcTicks}:{drop.Key}"]?.GetValue<bool>()!=true)throw new InvalidDataException("Missing actual source receipt");
                        }
                        var repeat=await Step("repeat-natural-item",43,BitConverter.GetBytes(drop.Key));NoWrite(repeat);if(!Ack(repeat,variant==0?[0,22,0]:[1])||!PickupKeys(repeat).SequenceEqual(variant==0?new (byte,ushort)[]{(1,43)}:new (byte,ushort)[]{(1,43),(0,39),(0,53)})||PacketsOf(repeat).Any(f=>f[0]==0&&BitConverter.ToUInt16(f,1)==14))throw new InvalidDataException("Source repeated item grant");
                        pickedKey=drop.Key;pickedMap=map;natural=new{drop.Key,drop.Item,drop.Count,Slot=slot,Map=map,Kill=kill,Denied=denied,Claimed=claimed,Repeat=repeat};
                    }
                }
                if(variant<2){
                    if(killed!=32||natural==null||!stale||!session.SettlementStarted)throw new InvalidDataException("Natural source item/old room evidence unavailable in actual 32 kills");
                    await Step("exit",42,[]);if(session.Phase!="Town")throw new InvalidDataException("Source actual return to town");
                }else if(natural==null||killed<1||killed>32)throw new InvalidDataException("Actual natural stale-token ground missing");
                var persist=Row();client!.Dispose();for(int i=0;i<100&&game.IsOnline(seed.Id);i++)await Task.Delay(20);if(game.IsOnline(seed.Id))throw new InvalidDataException("Source old socket still online");session=null;
                await Open("fresh");UnchangedBag(persist,Row());var rejected=await Step("old-key-after-relog",43,BitConverter.GetBytes(pickedKey!.Value));NoWrite(rejected);if(!Ack(rejected,[0,22,0]))throw new InvalidDataException("Source old ground survived fresh selection");
                var currentPool=World(sql).GetProperty("AccountFixedMaterials").GetProperty(seed.AccountId);
                if(CharStore.GetInventory(Row()).Any(i=>i.ItemId==3033)||selectedPool.GetProperty("Counts").GetRawText()!=currentPool.GetProperty("Counts").GetRawText()||currentPool.GetProperty("Revision").GetInt64()!=selectedPool.GetProperty("Revision").GetInt64()+(variant>=2?2:0))throw new InvalidDataException("Source fixed pool leaked or changed");
                cases.Add(new{Variant=variant,EntrySeed=origin,Steps=steps,Natural=natural,Kills=killed,Final=View()});
            }finally{client?.Dispose();stop.Cancel();listener.Stop();await loop;}
        }
        Console.WriteLine("CSHARP_ORDINARY_PICKUP_CAPACITY_SOURCE_PASS families=2 actual-kills=64 natural-ground=true TCP=actual full-no-SQL=true locked-new-slot=true SQL-rejected-retry=true stale-room-relog=true");Console.WriteLine("CSHARP_ORDINARY_PICKUP_FIXED_TOKEN_SOURCE_PASS families=2 actual-natural-ground=true old-token-same-value=true no-new-grant=true receipt-readonly=true fresh-select=true");return new{Cases=cases,Items=items};
    }

    private static async Task<object> ReadEntryDifficulty(string connection,FileLog log,string output,CharRow prototype)
    {
        var cases=new List<object>();
        uint[] maps=[5,6,7,9,9,9];
        for(int variant=0;variant<maps.Length;variant++){
            uint dungeon=maps[variant];var door=StoryEntry.ForSelection(null,dungeon)!;var gate=StoryEntry.At(38,2)!;
            if(door.Gate!=gate.Id||door.Gate!=2||door.FixedDifficulty!=0||door.StartCost!=1||door.Active.Length!=0||door.Finished.Length!=0||door.LockQuest!=0)
                throw new InvalidDataException("Original ordinary fixed difficulty gate changed");
            int minimum=Math.Max(door.Level,gate.Level);byte requested=(byte)(variant<4?variant+1:4);
            var fixture=NativeGameOracle.PreviewStore(connection,log,Path.Combine(output,$"ordinary-entry-difficulty-{variant}"));
            string sql=Environment.GetEnvironmentVariable("CN100_PREVIEW_CONNECTION")!;
            var seed=Level(fixture.Store,NativeOrdinaryThreeCardClaimOracle.Seed(fixture.Store,prototype,1),variant==4?minimum-1:minimum);
            if(variant==5){
                var state=JsonNode.Parse(seed.StateJson)!.AsObject();state["fatigue"]=0;state["fatigue_day"]=CharStore.FatigueDay(DateTimeOffset.UtcNow);
                seed=(CharRow?)typeof(CharStore).GetMethod("CommitCharacterState",Private,null,[typeof(CharRow),typeof(string)],null)!.Invoke(fixture.Store,[seed,state.ToJsonString()])??throw new InvalidDataException("Actual source zero fatigue seed rejected");
            }
            var origin=new{SelectedId=seed.Id,Rows=Roster(sql,seed.AccountId),World=World(sql),Revision=Revision(sql),Mailbox=Document(fixture.Store),DocumentRevision=Revision(sql,true)};
            var pending=new AuthPending();var game=new GameServer(fixture.Config,fixture.Store,log,pending);
            if(!CharStore.CheckPassword("tcp-test-only",fixture.Store.GetAccount(seed.AccountId).PasswordHash))throw new InvalidDataException("Actual source TCP account proof");
            using var stop=new CancellationTokenSource();var listener=new TcpListener(IPAddress.Loopback,0);listener.Start();var loop=game.RunAsync(listener,stop.Token);
            TcpClient? client=null;NetworkStream? stream=null;GameSession? session=null;ushort sequence=0;var steps=new List<JsonElement>();
            CharRow Row()=>Roster(sql,seed.AccountId).Single(r=>r.Id==seed.Id);
            JsonElement View()=>JsonSerializer.SerializeToElement(new{Physical=Row(),Revision=Revision(sql),World=World(sql),DocumentRevision=Revision(sql,true),Mailbox=Document(fixture.Store),Runtime=session==null?null:NativeRoomLoadingOracle.View(session)});
            byte[] Request(ushort op,byte[] body){var packet=new byte[13+body.Length];packet[0]=1;BinaryPrimitives.WriteUInt16LittleEndian(packet.AsSpan(1),op);BinaryPrimitives.WriteInt32LittleEndian(packet.AsSpan(3),packet.Length);BinaryPrimitives.WriteUInt16LittleEndian(packet.AsSpan(11),sequence++);body.CopyTo(packet,13);BinaryPrimitives.WriteUInt32LittleEndian(packet.AsSpan(7),Wire.Checksum(packet.AsSpan(11)));return packet;}
            async Task<JsonElement> Step(string name,ushort op,byte[] body,bool fault=false){
                var before=View();var frames=new List<byte[]>();long now=DateTimeOffset.UtcNow.UtcTicks;int attempts=0;
                if(fault){BoundaryFault(sql,false);BoundarySql(sql,"DROP TABLE IF EXISTS card_boundary_attempts");BoundarySql(sql,"CREATE TABLE card_boundary_attempts(marker INT NOT NULL) ENGINE=MyISAM");BoundaryFault(sql,true);}
                try{using var wait=new CancellationTokenSource(TimeSpan.FromSeconds(20));foreach(var req in new[]{Request(op,body),Request(637,[]),Request(637,[])})await stream!.WriteAsync(req,wait.Token);int fences=0;while(fences<2){var f=await Wire.ReadServerFrameAsync(stream!,wait.Token);if(f[0]==1&&BitConverter.ToUInt16(f,1)==637)fences++;else frames.Add(f);}}
                finally{if(fault){attempts=Attempts(sql);BoundaryFault(sql,false);BoundarySql(sql,"DROP TABLE IF EXISTS card_boundary_attempts");}}
                if(op==4)session=((IEnumerable<KeyValuePair<int,GameSession>>)typeof(GameServer).GetField("_online",Private)!.GetValue(game)!).Single(pair=>pair.Key==seed.Id).Value;
                var result=JsonSerializer.SerializeToElement(new{Name=name,Opcode=op,Body=body,NowTicks=now,Before=before,After=View(),Frames=frames,Attempts=attempts});steps.Add(result);return result;
            }
            async Task Open(string name){
                pending.Set(seed.AccountId,"aabbccddee77");sequence=0;client=new TcpClient();await client.ConnectAsync((IPEndPoint)listener.LocalEndpoint);stream=client.GetStream();
                using(var wait=new CancellationTokenSource(TimeSpan.FromSeconds(10))){var welcome=await Wire.ReadServerFrameAsync(stream,wait.Token);if(welcome[0]!=1||BitConverter.ToUInt16(welcome,1)!=1)throw new InvalidDataException("Source difficulty TCP welcome");}
                await Step(name+"-585",585,new byte[8].Concat(Encoding.ASCII.GetBytes("aabbccddee77")).ToArray());await Step(name+"-8",8,[]);
                await Step(name+"-select",4,BitConverter.GetBytes(checked((ushort)Array.FindIndex(origin.Rows,r=>r.Id==seed.Id))));
            }
            void NoWrite(JsonElement step){var a=step.GetProperty("Before");var b=step.GetProperty("After");foreach(string name in new[]{"Physical","Revision","World","DocumentRevision","Mailbox"})if(a.GetProperty(name).GetRawText()!=b.GetProperty(name).GetRawText())throw new InvalidDataException("Source entry wrote "+name+" "+step.GetProperty("Name"));}
            byte[][] Frames(JsonElement step)=>step.GetProperty("Frames").EnumerateArray().Select(f=>f.GetBytesFromBase64()).ToArray();
            byte[] Packet(JsonElement step,byte cl,ushort op)=>Frames(step).Single(f=>f[0]==cl&&BitConverter.ToUInt16(f,1)==op)[16..];
            (byte,ushort)[] SelectorKeys(JsonElement step)=>Frames(step).Select(f=>(f[0],BitConverter.ToUInt16(f,1))).Where(k=>k==(0,561)||k==(0,342)||k==(0,21)||k==(1,15)||k==(0,27)).ToArray();
            byte[] Entry(byte diff)=>BitConverter.GetBytes(dungeon).Append(diff).ToArray();
            void Denied(JsonElement step,byte[] ack,int attempts=0){
                NoWrite(step);
                if(!Packet(step,1,16).SequenceEqual(ack)||step.GetProperty("Attempts").GetInt32()!=attempts||session!.Phase!="Town"||Frames(step).Any(f=>f[0]==0&&BitConverter.ToUInt16(f,1) is 28 or 29 or 36))
                    throw new InvalidDataException("Source ordinary entry refusal publication");
            }
            void Selector(JsonElement step,bool atGate){
                NoWrite(step);
                if(session!.Phase!="Town"||session.DungeonEnteredAt!=default||!Packet(step,1,15).SequenceEqual(new byte[]{1,1,0})||!Packet(step,0,27).SequenceEqual(new byte[47]))
                    throw new InvalidDataException("Source ordinary selector created a run");
                var expected=atGate?new (byte,ushort)[]{(0,561),(0,342),(0,21),(1,15),(0,27)}:new (byte,ushort)[]{(1,15),(0,27)};
                if(!SelectorKeys(step).SequenceEqual(expected))throw new InvalidDataException("Original ordinary selector sequence");
            }
            try{
                await Open("initial");await Step("ready",1715,[]);
                await Step("private",36,[38,0,0,0,1,194,1,234,0,5]);await Step("move-private",35,[194,1,74,1,2,0,0]);
                Selector(await Step("selector-away",15,[]),false);
                Denied(await Step("wrong-entrance",16,Entry(requested),true),[0,20,0]);
                await Step("entrance",36,[38,0,0,0,2,44,1,250,0,5]);
                Selector(await Step("selector-first",15,[]),true);Selector(await Step("selector-repeat",15,[]),true);
                Denied(await Step("difficulty-5",16,Entry(5),true),[0,0,0]);
                Denied(await Step("difficulty-255",16,Entry(255),true),[0,0,0]);
                Denied(await Step("short-entry",16,Entry(requested)[..4],true),[0,0,0]);
                if(variant>=4){
                    if(variant==4&&Row().Level!=minimum-1||variant==5&&CharStore.GetFatigue(Row())!=0)throw new InvalidDataException("Actual source low level/fatigue seed changed");
                    Denied(await Step("live-condition-denial",16,Entry(requested),true),[0,20,0]);
                }else{
                    Denied(await Step("entry-sql-denial",16,Entry(requested),true),[0,20,0],1);
                    var before=Row();long revision=Revision(sql);
                    var admitted=await Step("entry-success",16,Entry(requested));
                    if(session!.Phase!="DungeonSelect"||session.DungeonId!=dungeon||session.DungeonDifficulty!=0||session.MapId!=Packets.DungeonFirstRoom(dungeon)||session.ActiveDungeonRoute!=null||CharStore.GetFatigue(before)-CharStore.GetFatigue(Row())!=1||Revision(sql)!=revision+1||!Packet(admitted,0,28).SequenceEqual(Packets.DungeonInfo(dungeon,0)))
                        throw new InvalidDataException("Source fixed difficulty actual admission");
                    var entered=session.DungeonEnteredAt;var map=session.MapId;
                    var repeat=await Step("entry-loading-repeat",16,Entry(0));NoWrite(repeat);if(Frames(repeat).Length!=0||session.DungeonEnteredAt!=entered||session.MapId!=map)throw new InvalidDataException("Source duplicate loading entry");
                    var load=await Step("load",37,[]);NoWrite(load);if(session.Phase!="Dungeon")throw new InvalidDataException("Source C37 did not load ordinary map");
                    repeat=await Step("entry-dungeon-repeat",16,Entry(4));NoWrite(repeat);if(Frames(repeat).Length!=0||session.DungeonEnteredAt!=entered||session.MapId!=map)throw new InvalidDataException("Source duplicate dungeon entry");
                    await Step("exit",42,[]);if(session.Phase!="Town"||session.Town!=38||session.Area!=2||session.X!=300||session.Y!=250)throw new InvalidDataException("Source return to actual entry position");
                }
                var persisted=Row();client!.Dispose();for(int i=0;i<100&&game.IsOnline(seed.Id);i++)await Task.Delay(20);if(game.IsOnline(seed.Id))throw new InvalidDataException("Source difficulty old socket still online");session=null;
                await Open("fresh");
                var old=JsonNode.Parse(persisted.StateJson)!;var next=JsonNode.Parse(Row().StateJson)!;
                foreach(string field in new[]{"fatigue","gold","inventory","dungeon_reward_receipts"})if(!JsonNode.DeepEquals(old[field],next[field]))throw new InvalidDataException("Source fresh selection changed entry asset "+field);
                cases.Add(new{Variant=variant,Dungeon=dungeon,Requested=requested,Minimum=minimum,Door=door,Gate=gate,EntrySeed=origin,Steps=steps,Final=View()});
            }finally{client?.Dispose();stop.Cancel();listener.Stop();await loop;}
        }
        Console.WriteLine("CSHARP_ORDINARY_FIXED_DIFFICULTY_TCP_SOURCE_PASS families=6 actual-C15=18 fixed-normal=4 wrong-gate=6 invalid-difficulty=18 condition-denial=2 SQL-rollback=4 duplicate-running=8 C37-C42-relog=true");return cases;
    }

    private static async Task<object> ReadRevivalRefill(string connection,FileLog log,string output,CharRow prototype){
        var cases=new List<object>();
        var rules=new long[]{42,7180,7181,10098140}.Select(item=>{var range=CharStore.CategoryRange(item);return new{Item=item,range.Start,range.End,Added=item switch{42 or 7180=>1,7181=>5,_=>0}};}).ToArray();
        if(rules.Take(3).Any(r=>r.Start!=65||r.End!=120)||RepairCatalog.MaxDurability(1)!=0)throw new InvalidDataException("Original revival refill category/coin resource changed");
        for(int variant=0;variant<4;variant++){
            var fixture=NativeGameOracle.PreviewStore(connection,log,Path.Combine(output,$"revival-refill-{variant}"));string sql=Environment.GetEnvironmentVariable("CN100_PREVIEW_CONNECTION")!;
            var seed=NativeOrdinaryThreeCardClaimOracle.Seed(fixture.Store,prototype,1);var state=JsonNode.Parse(seed.StateJson)!.AsObject();
            state["inventory"]=variant switch{
                0=>new JsonArray(new JsonArray(1,1,1),new JsonArray(14,1,1),new JsonArray(3,7180,1),new JsonArray(65,42,2),new JsonArray(66,7181,1),new JsonArray(67,10098140,1),new JsonArray(68,42,1),new JsonArray(97,42,1),new JsonArray(363,3033,23)),
                1=>new JsonArray(new JsonArray(1,1,int.MaxValue-1),new JsonArray(65,42,1),new JsonArray(66,7181,1)),
                2=>new JsonArray(new JsonArray(1,8474,1),new JsonArray(65,42,1)),
                _=>new JsonArray(new JsonArray(65,42,1))};
            if(variant==0)state["inventory_locks"]=new JsonObject{{"68",false}};
            seed=(CharRow?)typeof(CharStore).GetMethod("CommitCharacterState",Private,null,[typeof(CharRow),typeof(string)],null)!.Invoke(fixture.Store,[seed,state.ToJsonString()])??throw new InvalidDataException("Original revival-refill seed rejected");
            var origin=new{SelectedId=seed.Id,Rows=Roster(sql,seed.AccountId),World=World(sql),Revision=Revision(sql),Mailbox=Document(fixture.Store),DocumentRevision=Revision(sql,true)};
            var game=new GameServer(fixture.Config,fixture.Store,log,new AuthPending());var stream=new LoadFaultStream();
            GameSession NewSession()=>new(){Authed=true,Account=seed.AccountId,Roster=fixture.Store.ListCharacters(seed.AccountId),Phase="Roster",Stream=stream,GamePort=10019,Perks=SoloPerks.Legacy,IsLoopback=true};
            var session=NewSession();byte[] Select()=>BitConverter.GetBytes(checked((ushort)session.Roster.FindIndex(r=>r.Id==seed.Id)));
            void Disconnect(){session.Stream=null;typeof(GameServer).GetMethod("UnregisterOnline",Private)!.Invoke(game,[session]);}
            void Restart(){Disconnect();stream.Dispose();stream=new LoadFaultStream();game=new GameServer(fixture.Config,fixture.Store,log,new AuthPending());session=NewSession();}
            CharRow Row()=>Roster(sql,seed.AccountId).Single(r=>r.Id==seed.Id);
            long Coins(CharRow row)=>CharStore.GetInventory(row).Where(e=>e.ItemId==1).Sum(e=>e.Count);
            JsonElement View()=>JsonSerializer.SerializeToElement(new{Physical=Row(),Revision=Revision(sql),World=World(sql),DocumentRevision=Revision(sql,true),Mailbox=Document(fixture.Store),Phase=session.Phase,PlayerDead=session.PlayerDead,Coins=Coins(Row())});
            var steps=new List<JsonElement>();
            async Task<JsonElement> Step(string name,ushort op,byte[] body,bool fault=false,ushort? reject=null){
                var before=View();stream.Reset();stream.Reject=reject;int attempts=0;string? error=null;
                if(fault){BoundaryFault(sql,false);BoundarySql(sql,"DROP TABLE IF EXISTS card_boundary_attempts");BoundarySql(sql,"CREATE TABLE card_boundary_attempts(marker INT NOT NULL) ENGINE=MyISAM");BoundaryFault(sql,true);}
                try{await(Task)typeof(GameServer).GetMethod("DispatchAsync",Private)!.Invoke(game,[stream,session,"revival-refill-original",op,body])!;}catch(Exception e)when(fault||reject.HasValue){error=e.GetBaseException().GetType().Name;}
                finally{if(fault){attempts=Attempts(sql);BoundaryFault(sql,false);BoundarySql(sql,"DROP TABLE IF EXISTS card_boundary_attempts");}}
                var step=JsonSerializer.SerializeToElement(new{Name=name,Opcode=op,Body=body,Before=before,After=View(),Frames=stream.Frames.ToArray(),SqlAttempts=attempts,Error=error,Rejected=stream.Rejected});steps.Add(step);
                if(fault&&(attempts!=1||error!=null)||reject.HasValue&&(stream.Rejected!=1||error!="IOException"))throw new InvalidDataException("Original revival-refill fault boundary mismatch");
                return step;
            }
            void NoWrite(JsonElement step){var before=step.GetProperty("Before");var after=step.GetProperty("After");if(before.GetProperty("Physical").GetRawText()!=after.GetProperty("Physical").GetRawText()||before.GetProperty("Revision").GetInt64()!=after.GetProperty("Revision").GetInt64()||before.GetProperty("DocumentRevision").GetInt64()!=after.GetProperty("DocumentRevision").GetInt64())throw new InvalidDataException("Original refused/repeated refill changed assets");}
            async Task Deny(string name,byte[] body,bool feedback,bool fault=false){var step=await Step(name,30,body,fault);NoWrite(step);if(!stream.Frames.Any(f=>f[0]==1&&BitConverter.ToUInt16(f,1)==30&&f.AsSpan(16).SequenceEqual(new byte[]{0,20,0}))||stream.Frames.Count(f=>f[0]==0&&BitConverter.ToUInt16(f,1)==488)!=(feedback?2:0))throw new InvalidDataException("Original C30 refusal shape changed");}
            async Task Gain(string name,ushort slot,uint amount,ushort? reject=null){
                var before=Row();var item=CharStore.GetInventory(before).Single(i=>i.Slot==slot);
                var step=await Step(name,30,BitConverter.GetBytes(slot),reject:reject);var after=Row();
                if(Coins(after)!=Coins(before)+amount||CharStore.GetInventory(after).Where(i=>i.Slot==slot&&i.ItemId==item.ItemId).Sum(i=>i.Count)!=item.Count-1||!CharStore.GetInventory(after).Where(i=>i.ItemId==1).SequenceEqual(new[]{(1,1L,Coins(after))})||step.GetProperty("After").GetProperty("Revision").GetInt64()!=step.GetProperty("Before").GetProperty("Revision").GetInt64()+1||!stream.Frames.Any(f=>f[0]==1&&BitConverter.ToUInt16(f,1)==30&&f.AsSpan(16).SequenceEqual(new byte[]{1,(byte)slot,(byte)(slot>>8),255,(byte)amount,0,0,0,0,0,0,0})))throw new InvalidDataException("Original C30 atomic coupon exchange mismatch");
                if(reject.HasValue&&(stream.Frames.Count!=1||stream.Frames[0][0]!=1||BitConverter.ToUInt16(stream.Frames[0],1)!=30))throw new InvalidDataException("Original N14 failure must retain ACK30 and saved balance");
            }
            static byte[] Wrong(ushort slot,uint item,bool compact)=>compact?[..BitConverter.GetBytes(slot),..BitConverter.GetBytes(1234u),..BitConverter.GetBytes(item)]:[..BitConverter.GetBytes(slot),0,..BitConverter.GetBytes(1234u),..BitConverter.GetBytes(item),0,0,0,0];
            try{
                await Step("select",4,Select());await Step("town",1715,[]);
                if(session.Phase!="Town")throw new InvalidDataException("Original revival refill actual Town not reached");
                if(variant==0){
                    await Deny("malformed",[65],false);
                    foreach(bool compact in new[]{true,false}){var wrong=await Step("wrong-action",44,Wrong(65,42,compact));NoWrite(wrong);if(stream.Frames.Count(f=>f[0]==0&&BitConverter.ToUInt16(f,1)==488)!=2)throw new InvalidDataException("Original C44 wrong action did not return original hint");}
                    await Deny("unknown-quantity",BitConverter.GetBytes((ushort)67),true);await Deny("locked",BitConverter.GetBytes((ushort)68),true);await Deny("outside-capacity",BitConverter.GetBytes((ushort)97),true);
                    await Gain("gain-42-first",65,1);await Gain("gain-42-second",65,1);await Deny("empty-repeat",BitConverter.GetBytes((ushort)65),true);
                    NoWrite(await Step("late-wrong-action",44,Wrong(65,42,true)));
                    await Deny("sql-rejected",BitConverter.GetBytes((ushort)3),true,true);await Gain("gain-7180",3,1);
                    await Step("area",36,[38,0,0,0,1,194,1,234,0,5]);await Step("movement",35,[194,1,74,1,2,0,0]);await Step("gate",36,[38,0,0,0,2,44,1,250,0,5]);await Step("entry",16,[3,0,0,0,0]);await Deny("unready-dungeon",BitConverter.GetBytes((ushort)66),false);await Step("load",37,[]);
                    NoWrite(await Step("death",40,new byte[6]));if(!session.PlayerDead)throw new InvalidDataException("Original dead refill fixture failed");
                    await Gain("gain-7181-dungeon",66,5);if(!session.PlayerDead)throw new InvalidDataException("Original C30 must not revive by itself");
                    long pre=Coins(Row());await Step("spend-real-C41",41,BitConverter.GetBytes((ushort)seed.Id));if(session.PlayerDead||Coins(Row())!=pre-1)throw new InvalidDataException("Original actual C41 must spend one newly redeemed coin");
                    await Step("exit",42,[]);
                }else if(variant==1){
                    await Deny("overflow-five",BitConverter.GetBytes((ushort)66),true);await Gain("gain-at-max",65,1);await Deny("overflow-at-max",BitConverter.GetBytes((ushort)66),true);
                }else if(variant==2){
                    // Original GetInventory ignores a raw slot-one row unless ItemId==1.
                    // The malformed legacy row is not an effective balance or an
                    // effective occupied slot, so the real C30 still consumes one voucher.
                    if(CharStore.GetInventory(Row()).Any(i=>i.Slot==1&&i.ItemId!=1))throw new InvalidDataException("Original slot-one effective inventory filter changed");
                    await Gain("gain-canonical-slot1",65,1);
                }else{
                    await Gain("gain-N14-send-fault",65,1,14);
                }
                long final=Coins(Row());Restart();await Step("restart-select",4,Select());if(Coins(Row())!=final)throw new InvalidDataException("Original re-login lost converted balance");
                await Step("restart-town",1715,[]);if(variant==3)await Deny("stale-coupon-after-restart",BitConverter.GetBytes((ushort)65),true);
                await Step("deselect",7,[]);await Deny("unselected",BitConverter.GetBytes((ushort)65),false);
                cases.Add(new{Variant=variant,EntrySeed=origin,Steps=steps,Now=DateTimeOffset.UtcNow.ToUnixTimeMilliseconds()});
            }finally{BoundaryFault(sql,false);BoundarySql(sql,"DROP TABLE IF EXISTS card_boundary_attempts");Disconnect();stream.Dispose();}
        }
        Console.WriteLine("CSHARP_REVIVAL_REFILL_SOURCE_PASS cases=4 C30=42,7180,7181 undefined-retained=true wrong-C44=true atomic-exchange=true overflow-and-invalid-slot1-filter=true SQL-retry=true real-C41=true N14-after-ACK30-fault=true relog=true");return new{Rules=rules,Cases=cases};
    }

    private static async Task<object> ReadOrdinaryLife(string connection,FileLog log,string output,CharRow prototype){
        var cases=new List<object>();
        for(int variant=0;variant<3;variant++){
            uint dungeon=variant==1?9u:3u;
            var fixture=NativeGameOracle.PreviewStore(connection,log,Path.Combine(output,$"ordinary-life-{variant}"));string sql=Environment.GetEnvironmentVariable("CN100_PREVIEW_CONNECTION")!;
            var seed=NativeOrdinaryThreeCardClaimOracle.Seed(fixture.Store,prototype,1);var state=JsonNode.Parse(seed.StateJson)!.AsObject();
            if(variant==0)state["inventory"]=new JsonArray(new JsonArray(1,1,1),new JsonArray(14,1,1),new JsonArray(363,3033,23));
            else if(variant==2)state["inventory"]=new JsonArray(new JsonArray(1,1,1));
            seed=(CharRow?)typeof(CharStore).GetMethod("CommitCharacterState",Private,null,[typeof(CharRow),typeof(string)],null)!.Invoke(fixture.Store,[seed,state.ToJsonString()])??throw new InvalidDataException("Original ordinary life seed rejected");
            var origin=new{SelectedId=seed.Id,Rows=Roster(sql,seed.AccountId),World=World(sql),Revision=Revision(sql),Mailbox=Document(fixture.Store),DocumentRevision=Revision(sql,true)};
            var game=new GameServer(fixture.Config,fixture.Store,log,new AuthPending());var stream=new LoadFaultStream();
            GameSession NewSession()=>new(){Authed=true,Account=seed.AccountId,Roster=fixture.Store.ListCharacters(seed.AccountId),Phase="Roster",Stream=stream,GamePort=10019,Perks=SoloPerks.Legacy,IsLoopback=true};
            var session=NewSession();
            byte[] Select()=>BitConverter.GetBytes(checked((ushort)session.Roster.FindIndex(r=>r.Id==seed.Id)));
            void Disconnect(){session.Stream=null;typeof(GameServer).GetMethod("UnregisterOnline",Private)!.Invoke(game,[session]);}
            void Restart(){Disconnect();stream.Dispose();stream=new LoadFaultStream();game=new GameServer(fixture.Config,fixture.Store,log,new AuthPending());session=NewSession();}
            CharRow Row()=>Roster(sql,seed.AccountId).Single(r=>r.Id==seed.Id);
            long Coins(CharRow row)=>CharStore.GetInventory(row).Where(e=>e.ItemId==1).Sum(e=>e.Count);
            JsonElement View()=>JsonSerializer.SerializeToElement(new{Physical=Row(),Revision=Revision(sql),World=World(sql),DocumentRevision=Revision(sql,true),Mailbox=Document(fixture.Store),Runtime=NativeRoomLoadingOracle.View(session),PaidRevivalTicks=session.PaidRevivalEntry.UtcTicks,Coins=Coins(Row())});
            var steps=new List<JsonElement>();
            async Task<JsonElement> Step(string name,ushort op,byte[] body,bool fault=false){
                var before=View();stream.Reset();int attempts=0;string? error=null;
                if(fault){BoundaryFault(sql,false);BoundarySql(sql,"DROP TABLE IF EXISTS card_boundary_attempts");BoundarySql(sql,"CREATE TABLE card_boundary_attempts(marker INT NOT NULL) ENGINE=MyISAM");BoundaryFault(sql,true);}
                try{await(Task)typeof(GameServer).GetMethod("DispatchAsync",Private)!.Invoke(game,[stream,session,"ordinary-life",op,body])!;}catch(Exception ex)when(fault){error=ex.GetBaseException().GetType().Name;}
                finally{if(fault){attempts=Attempts(sql);BoundaryFault(sql,false);BoundarySql(sql,"DROP TABLE IF EXISTS card_boundary_attempts");}}
                var result=JsonSerializer.SerializeToElement(new{Name=name,Opcode=op,Body=body,Before=before,After=View(),Frames=stream.Frames.ToArray(),SqlAttempts=attempts,Error=error});steps.Add(result);
                if(fault&&(attempts!=1||error!=null))throw new InvalidDataException("Original SpendRevivalCoin must catch one actual SQL rejection");
                return result;
            }
            void NoWrite(JsonElement step){var before=step.GetProperty("Before");var after=step.GetProperty("After");if(before.GetProperty("Physical").GetRawText()!=after.GetProperty("Physical").GetRawText()||before.GetProperty("Revision").GetInt64()!=after.GetProperty("Revision").GetInt64()||before.GetProperty("DocumentRevision").GetInt64()!=after.GetProperty("DocumentRevision").GetInt64())throw new InvalidDataException("Original ordinary life no-write boundary changed authority");}
            async Task Reject(string name,byte[] body,bool fault=false){var step=await Step(name,41,body,fault);NoWrite(step);if(!stream.Frames.Any(f=>f[0]==1&&BitConverter.ToUInt16(f,1)==41&&f.AsSpan(16).SequenceEqual(new byte[3])))throw new InvalidDataException("Original invalid self-revival must reject with ACK41 zero");}
            async Task Death(string name){NoWrite(await Step(name,40,new byte[6]));if(!session.PlayerDead||!stream.Frames.Any(f=>f[0]==0&&BitConverter.ToUInt16(f,1)==32&&f.AsSpan(16).SequenceEqual(new byte[]{(byte)seed.Id,(byte)(seed.Id>>8),0,0})))throw new InvalidDataException("Original ordinary death did not adopt and publish life32");}
            async Task Revive(string name){var step=await Step(name,41,BitConverter.GetBytes((ushort)seed.Id));var before=step.GetProperty("Before");var after=step.GetProperty("After");if(session.PlayerDead||session.PaidRevivalEntry!=session.DungeonEnteredAt||after.GetProperty("Coins").GetInt64()!=before.GetProperty("Coins").GetInt64()-1||after.GetProperty("Revision").GetInt64()!=before.GetProperty("Revision").GetInt64()+1||!stream.Frames.Any(f=>f[0]==1&&BitConverter.ToUInt16(f,1)==41&&f.AsSpan(16).SequenceEqual(new byte[]{1,(byte)seed.Id,(byte)(seed.Id>>8),0})))throw new InvalidDataException("Original ordinary self-revival must consume exactly one actual coin");}
            try{
                await Step("select",4,Select());await Step("town",1715,[]);await Step("area",36,[38,0,0,0,1,194,1,234,0,5]);await Step("movement",35,[194,1,74,1,2,0,0]);await Step("gate",36,[38,0,0,0,2,44,1,250,0,5]);
                await Step("entry",16,[(byte)dungeon,0,0,0,0]);NoWrite(await Step("death-before-load",40,new byte[6]));if(session.PlayerDead||stream.Frames.Count!=0)throw new InvalidDataException("Original novice loading death must remain silent");
                await Step("load",37,[]);
                if(variant<2){
                    long count=Coins(Row());if(count!=(variant==0?2:0))throw new InvalidDataException("Original life fixture coin balance wrong");
                    await Reject("alive-reject",BitConverter.GetBytes((ushort)seed.Id));NoWrite(await Step("malformed-death",40,new byte[5]));if(session.PlayerDead||stream.Frames.Count!=0)throw new InvalidDataException("Original malformed death must remain silent");
                    await Death("death");await Death("repeat-death");
                    NoWrite(await Step("death-reload",37,[]));if(!session.PlayerDead)throw new InvalidDataException("Original repeated loading changed dead player");
                    foreach(var actor in Packets.BaseRoomMonsters(session.MapId)){
                        var beforeKill=Row();await Step("dead-kill",39,BitConverter.GetBytes((uint)actor.Item1));
                        if(!session.PlayerDead||CharStore.GetExp(Row())<=CharStore.GetExp(beforeKill)||!session.KilledByMap[session.MapId].Contains(actor.Item1)||!JsonNode.DeepEquals(JsonNode.Parse(Row().StateJson)?["durability"],JsonNode.Parse(beforeKill.StateJson)?["durability"]))throw new InvalidDataException("Original ordinary dead player can report the actual actor but may not incur first-kill wear");
                    }
                    var nextMap=Packets.DungeonRooms(dungeon)[1];Packets.TryOrdinaryRoomCoordinates(dungeon,1,nextMap,out var x,out var y);var beforeMap=session.MapId;
                    NoWrite(await Step("dead-door",45,[x,y]));if(session.MapId!=beforeMap)throw new InvalidDataException("Original death guard allowed movement after clearing the room");
                    await Reject("wrong-target",BitConverter.GetBytes((ushort)(seed.Id+1)));await Reject("bad-target-body",[0]);
                    if(variant==0){
                        await Reject("revive-sql-rejected",BitConverter.GetBytes((ushort)seed.Id),true);if(!session.PlayerDead||Coins(Row())!=2)throw new InvalidDataException("Original SQL rejection lost coin or dead flag");
                        await Revive("revive-first");await Reject("repeat-alive",BitConverter.GetBytes((ushort)seed.Id));await Death("second-death");await Revive("revive-second");await Death("third-death");
                    }
                    await Reject("no-coin",BitConverter.GetBytes((ushort)seed.Id));if(!session.PlayerDead||Coins(Row())!=0)throw new InvalidDataException("Original no coin must preserve death");
                }else{
                    int killed=0;
                    foreach(int index in new[]{0,1,3,4,2,4,5}){uint map=Packets.DungeonRooms(3)[index];if(session.MapId!=map){Packets.TryOrdinaryRoomCoordinates(3,index,map,out var x,out var y);await Step("move",45,[x,y]);await Step("load",37,[]);}
                        foreach(var actor in Packets.BaseRoomMonsters(map)){if(session.KilledByMap.TryGetValue(map,out var dead)&&dead.Contains(actor.Item1))continue;
                            if(killed==31)await Death("boss-death");await Step(killed==31?"boss-last-kill":"kill",39,BitConverter.GetBytes((uint)actor.Item1));killed++;}}
                    if(killed!=32||!session.SettlementStarted||session.PlayerDead||Coins(Row())!=1||session.PaidRevivalEntry==session.DungeonEnteredAt||!stream.Frames.Any(f=>f[0]==0&&BitConverter.ToUInt16(f,1)==32&&f.AsSpan(16).SequenceEqual(new byte[]{(byte)seed.Id,(byte)(seed.Id>>8),1,0}))||!stream.Frames.Any(f=>f[0]==0&&BitConverter.ToUInt16(f,1)==31))throw new InvalidDataException("Original ordinary boss clear must revive dead player free before result");
                    NoWrite(await Step("death-after-clear",40,new byte[6]));if(session.PlayerDead||stream.Frames.Count!=0)throw new InvalidDataException("Original C40 after clear must be silent");
                    await Reject("revive-after-clear",BitConverter.GetBytes((ushort)seed.Id));await Step("settle",46,[]);
                }
                await Step("exit",42,[]);if(session.Phase!="Town")throw new InvalidDataException("Original ordinary life exit failed");
                await Reject("town-revive",BitConverter.GetBytes((ushort)seed.Id));NoWrite(await Step("town-death",40,new byte[6]));
                long final=Coins(Row());Restart();await Step("restart-select",4,Select());if(Coins(Row())!=final||session.PlayerDead)throw new InvalidDataException("Original fresh login lost paid balance or retained dead run");
                await Reject("restart-revive",BitConverter.GetBytes((ushort)seed.Id));
                cases.Add(new{Variant=variant,Dungeon=dungeon,EntrySeed=origin,Steps=steps,Now=DateTimeOffset.UtcNow.ToUnixTimeMilliseconds()});
            }finally{BoundaryFault(sql,false);BoundarySql(sql,"DROP TABLE IF EXISTS card_boundary_attempts");Disconnect();stream.Dispose();}
        }
        Console.WriteLine("CSHARP_ORDINARY_LIFE_SOURCE_PASS maps=3,9 paid-coins=2 split-coins=true SQL-reject-retry=true dead-kill-no-wear=true no-coins=true clear-free-revive=true old-run-reject=true relog=true");return cases;
    }

    private sealed class LoadFaultStream:MemoryStream {
        internal ushort? Reject;
        internal int Rejected;
        internal readonly List<byte[]> Frames=new();
        internal void Reset(){SetLength(0);Position=0;Frames.Clear();Reject=null;Rejected=0;}
        public override ValueTask WriteAsync(ReadOnlyMemory<byte> buffer,CancellationToken token=default){token.ThrowIfCancellationRequested();if(Reject is {} op&&buffer.Span[0]==0&&BitConverter.ToUInt16(buffer.Span[1..3])==op){Rejected++;throw new IOException("original room load send boundary");}Frames.Add(buffer.ToArray());return base.WriteAsync(buffer,token);}
    }
    private static async Task<object> ReadLoadingLifecycle(string connection,FileLog log,string output,CharRow prototype){
        var fixture=NativeGameOracle.PreviewStore(connection,log,Path.Combine(output,"ordinary-load-lifecycle"));string sql=Environment.GetEnvironmentVariable("CN100_PREVIEW_CONNECTION")!;var seed=NativeOrdinaryThreeCardClaimOracle.Seed(fixture.Store,prototype,1);
        var entrySeed=new{SelectedId=seed.Id,Rows=Roster(sql,seed.AccountId),World=World(sql),Revision=Revision(sql),Mailbox=Document(fixture.Store),DocumentRevision=Revision(sql,true)};
        var game=new GameServer(fixture.Config,fixture.Store,log,new AuthPending());var stream=new LoadFaultStream();
        GameSession NewSession()=>new(){Authed=true,Account=seed.AccountId,Roster=fixture.Store.ListCharacters(seed.AccountId),Phase="Roster",Stream=stream,GamePort=10019,Perks=SoloPerks.Legacy,IsLoopback=true};
        var session=NewSession();byte[] Select()=>BitConverter.GetBytes(checked((ushort)session.Roster.FindIndex(r=>r.Id==seed.Id)));
        void Disconnect(){session.Stream=null;typeof(GameServer).GetMethod("UnregisterOnline",Private)!.Invoke(game,[session]);}
        JsonElement View()=>JsonSerializer.SerializeToElement(new{Physical=Roster(sql,seed.AccountId).Single(row=>row.Id==seed.Id),Revision=Revision(sql),World=World(sql),DocumentRevision=Revision(sql,true),Mailbox=Document(fixture.Store),Runtime=NativeRoomLoadingOracle.View(session)});
        var steps=new List<JsonElement>();
        async Task Step(string name,ushort op,byte[] body,ushort? reject=null){
            var before=View();stream.Reset();stream.Reject=reject;string? error=null;try{await(Task)typeof(GameServer).GetMethod("DispatchAsync",Private)!.Invoke(game,[stream,session,"ordinary-load-life",op,body])!;}catch(IOException e)when(reject.HasValue){error=e.GetType().Name;}
            var after=View();var frames=stream.Frames.ToArray();steps.Add(JsonSerializer.SerializeToElement(new{Name=name,Opcode=op,Body=body,Before=before,After=after,Frames=frames,Error=error,Rejected=stream.Rejected}));
            if(op==37&&(before.GetProperty("Revision").GetInt64()!=after.GetProperty("Revision").GetInt64()||before.GetProperty("Physical").GetRawText()!=after.GetProperty("Physical").GetRawText()||before.GetProperty("DocumentRevision").GetInt64()!=after.GetProperty("DocumentRevision").GetInt64()))throw new InvalidDataException("Original C37 unexpectedly rewrote ordinary assets "+name);
            if(reject.HasValue&&(stream.Rejected!=1||error==null||frames.Length!=1||frames[0][0]!=1||BitConverter.ToUInt16(frames[0],1)!=37))throw new InvalidDataException("Original N30 send fault must preserve ACK37 prefix");
        }
        async Task Entry(string name){await Step("enter-town",1715,[]);await Step("area",36,[38,0,0,0,1,194,1,234,0,5]);await Step("movement",35,[194,1,74,1,2,0,0]);await Step("gate",36,[38,0,0,0,2,44,1,250,0,5]);await Step(name,16,[3,0,0,0,0]);if(session.Phase!="DungeonSelect")throw new InvalidDataException("Original C16 lifecycle entry failed");}
        try{
            await Step("select",4,Select());await Entry("entry");await Step("first-load",37,[]);long entered=session.DungeonEnteredAt.UtcTicks;
            await Step("repeat-load",37,[255,0,1,2,3,255]);if(session.Phase!="Dungeon"||session.DungeonEnteredAt.UtcTicks!=entered||session.LoadedRooms.Count!=1)throw new InvalidDataException("Original C37 repeated changed run");
            int killed=0;foreach(var actor in Packets.BaseRoomMonsters(session.MapId)){await Step("kill",39,BitConverter.GetBytes((uint)actor.Item1));killed++;}
            var dead=session.KilledByMap[session.MapId].Order().ToArray();await Step("load-after-kills",37,[]);if(!dead.SequenceEqual(session.KilledByMap[session.MapId].Order())||session.Kills!=killed)throw new InvalidDataException("Original post-kill load recreated actors");
            uint map=Packets.DungeonRooms(3)[1];Packets.TryOrdinaryRoomCoordinates(3,1,map,out var x,out var y);await Step("move",45,[x,y]);await Step("next-load",37,[]);await Step("next-repeat",37,[255,0,1]);if(session.MapId!=map||session.LoadedRooms.Count!=2||session.DungeonEnteredAt.UtcTicks!=entered)throw new InvalidDataException("Original next-room C37 changed run");
            await Step("return",42,[]);await Step("late-load",37,[]);await Step("roster",7,[]);await Step("deselected-load",37,[]);await Step("select-again",4,Select());await Step("town-stale-load",37,[]);
            await Entry("second-entry");await Step("send-fault",37,[],30);Disconnect();stream.Dispose();stream=new LoadFaultStream();game=new GameServer(fixture.Config,fixture.Store,log,new AuthPending());session=NewSession();await Step("restart-select",4,Select());await Step("restart-stale-load",37,[]);
            Console.WriteLine($"CSHARP_ORDINARY_LOAD_LIFECYCLE_SOURCE_PASS kills={killed} repeated=true preserved-run=true late-rejected=true deselected-rejected=true N30-fault-after-ACK37=true fresh-session-stale-rejected=true");return new{EntrySeed=entrySeed,Steps=steps,Killed=killed,Now=DateTimeOffset.UtcNow.ToUnixTimeMilliseconds()};
        }finally{Disconnect();stream.Dispose();}
    }

    private static async Task<object> ReadMultiMail(string connection,FileLog log,string output,CharRow prototype){
        var fixture=NativeGameOracle.PreviewStore(connection,log,Path.Combine(output,"ordinary-three-card-multiple-mail"));string sql=Environment.GetEnvironmentVariable("CN100_PREVIEW_CONNECTION")!;
        var seed=NativeOrdinaryThreeCardClaimOracle.Seed(fixture.Store,prototype,1);
        var state=JsonNode.Parse(seed.StateJson)!.AsObject();state["inventory"]=new JsonArray(Enumerable.Range(9,32).Select(slot=>(JsonNode)new JsonArray(slot,400290164,1)).ToArray());
        seed=(CharRow?)typeof(CharStore).GetMethod("CommitCharacterState",Private,null,[typeof(CharRow),typeof(string)],null)!.Invoke(fixture.Store,[seed,state.ToJsonString()])??throw new InvalidDataException("Original full-bag entry rejected");
        var entrySeed=new{SelectedId=seed.Id,Rows=Roster(sql,seed.AccountId),World=World(sql),Revision=Revision(sql),Mailbox=Document(fixture.Store),DocumentRevision=Revision(sql,true)};
        var game=new GameServer(fixture.Config,fixture.Store,log,new AuthPending());using var stream=new NativeOrdinaryThreeCardFlowOracle.CheckpointStream();
        GameSession NewSession()=>new(){Authed=true,Account=seed.AccountId,Roster=fixture.Store.ListCharacters(seed.AccountId),Phase="Roster",Stream=stream,GamePort=10019,Perks=SoloPerks.Legacy,IsLoopback=true};
        var session=NewSession();byte[] Select()=>BitConverter.GetBytes(checked((ushort)session.Roster.FindIndex(r=>r.Id==seed.Id)));
        void Disconnect(){session.Stream=null;typeof(GameServer).GetMethod("UnregisterOnline",Private)!.Invoke(game,[session]);}
        JsonNode Physical()=>JsonNode.Parse(fixture.Store.FindCharacter(seed.Id)!.StateJson)!;
        JsonObject Queue()=>Physical()["pending_story_card_mail"]!.AsObject();
        JsonElement View()=>JsonSerializer.SerializeToElement(new{Physical=Roster(sql,seed.AccountId).Single(row=>row.Id==seed.Id),Revision=Revision(sql),World=World(sql),DocumentRevision=Revision(sql,true),Mailbox=Document(fixture.Store),Cache=Cache(game),Cards=NativeOrdinaryThreeSettlementOracle.Cards(session),Runtime=NativeRoomLoadingOracle.View(session)});
        var steps=new List<JsonElement>();
        async Task Step(string name,ushort op,byte[] body){var before=View();stream.Reset();await(Task)typeof(GameServer).GetMethod("DispatchAsync",Private)!.Invoke(game,[stream,session,"ordinary3-card-multiple-mail",op,body])!;steps.Add(JsonSerializer.SerializeToElement(new{Name=name,Opcode=op,Body=body,Before=before,After=View(),Frames=stream.Seen.Select(f=>f.ToArray()).ToArray()}));}
        int killed=0;
        async Task Clear(int visit){
            session.Phase="Town";session.Town=38;session.Area=2;session.X=300;session.Y=250;session.Dir=5;
            await Step($"entry-{visit}",16,[3,0,0,0,0]);if(session.CardRound!=null||session.FreeCardClaimed||session.CardLayoutReady)throw new InvalidDataException("Original new entry must clear the prior card round");
            await Step("load",37,[]);
            foreach(int index in new[]{0,1,3,4,2,4,5}){uint map=Packets.DungeonRooms(3)[index];if(session.MapId!=map){Packets.TryOrdinaryRoomCoordinates(3,index,map,out var x,out var y);await Step("move",45,[x,y]);await Step("load",37,[]);if(session.MapId!=map||session.Phase!="Dungeon")throw new InvalidDataException("Original multi-mail room rejected");}foreach(var actor in Packets.BaseRoomMonsters(map)){if(session.KilledByMap.TryGetValue(map,out var dead)&&dead.Contains(actor.Item1))continue;await Step("kill",39,BitConverter.GetBytes((uint)actor.Item1));killed++;}}
            if(!session.SettlementStarted||session.SettlementPublished)throw new InvalidDataException("Original multi-mail requires actual boss clear");
            await Step("settle",46,[]);
        }
        void Fault(string? body){foreach(var pair in new[]{("card_multi_doc","UPDATE"),("card_multi_insert","INSERT")}){BoundarySql(sql,$"DROP TRIGGER IF EXISTS {pair.Item1}");if(body!=null)BoundarySql(sql,$"CREATE TRIGGER {pair.Item1} BEFORE {pair.Item2} ON cn100_documents FOR EACH ROW BEGIN IF NEW.document_key='auction-mailbox' THEN {body} END IF; END");}}
        (long Id,long Time)[] Attempts(){using var db=new MySqlConnection(sql);db.Open();using var cmd=new MySqlCommand("SELECT mail_id,created_at FROM card_multi_attempts ORDER BY ordinal",db);using var reader=cmd.ExecuteReader();var rows=new List<(long,long)>();while(reader.Read())rows.Add((reader.GetInt64(0),reader.GetInt64(1)));return rows.ToArray();}
        try{
            await Step("select",4,Select());await Step("town",1715,[]);
            Fault("SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='original held story mail';");
            await Clear(1);var firstRound=session.CardRound;await Step("direct-exit",42,[]);
            if(Queue().Count!=1||!session.FreeCardClaimed||session.Phase!="Town")throw new InvalidDataException("Original direct exit did not reserve first mail");
            string first=Queue().Single().Key;uint firstItem=Queue()[first]!.GetValue<uint>();
            await Step("roster",7,[]);await Step("select-old",4,Select());if(!ReferenceEquals(firstRound,session.CardRound)||!session.FreeCardClaimed||Queue().Count!=1)throw new InvalidDataException("Original C4/C7 changed old reward round");
            await Step("old-claim-replay",71,[0]);if(Queue().Count!=1||Queue()[first]!.GetValue<uint>()!=firstItem)throw new InvalidDataException("Original old-round replay duplicated mail");await Step("town",1715,[]);await Clear(2);await Step("owners",69,[]);await Step("layout",70,[]);await Step("claim",71,[0]);if(Queue().Count!=2||Queue()[first]!.GetValue<uint>()!=firstItem||!session.FreeCardClaimed)throw new InvalidDataException("Original next clear did not reserve separate mail");
            string second=Queue().Last().Key;if(second==first)throw new InvalidDataException("Original second receipt must not reuse first");
            await Step("exit",42,[]);await Step("roster",7,[]);int gold=CharStore.GetGold(fixture.Store.FindCharacter(seed.Id)!);
            Disconnect();Fault(null);game=new GameServer(fixture.Config,fixture.Store,log,new AuthPending());session=NewSession();
            int mailboxCount=Document(fixture.Store)?.GetProperty("Mails").GetArrayLength()??0;
            BoundarySql(sql,"DROP TABLE IF EXISTS card_multi_attempts");BoundarySql(sql,"CREATE TABLE card_multi_attempts(ordinal INT AUTO_INCREMENT PRIMARY KEY,mail_id BIGINT NOT NULL,created_at BIGINT NOT NULL) ENGINE=MyISAM");
            Fault($"IF JSON_LENGTH(NEW.payload,'$.Mails')>{mailboxCount} THEN INSERT INTO card_multi_attempts(mail_id,created_at) VALUES(CAST(JSON_UNQUOTE(JSON_EXTRACT(NEW.payload,'$.Mails[last].Id')) AS SIGNED),CAST(JSON_UNQUOTE(JSON_EXTRACT(NEW.payload,'$.Mails[last].CreatedAt')) AS SIGNED)); IF JSON_LENGTH(NEW.payload,'$.Mails')={mailboxCount+1} THEN DO SLEEP(1.2); ELSE SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='original second mail document failed'; END IF; END IF;");
            await Step("partial-select",4,Select());var attempts=Attempts();if(attempts.Length!=2||attempts[1].Id!=attempts[0].Id+1||attempts[1].Time<=attempts[0].Time||Queue().Count!=1||!Queue().ContainsKey(second)||CharStore.GetGold(fixture.Store.FindCharacter(seed.Id)!)!=gold)throw new InvalidDataException("Original partial queue/timestamp boundary incorrect");
            Fault(null);await Step("roster",7,[]);await Step("retry-select",4,Select());
            var recovered=Physical();if(recovered["pending_story_card_mail"]!=null||recovered["dungeon_reward_receipts"]?[first]?.GetValue<bool>()!=true||recovered["dungeon_reward_receipts"]?[second]?.GetValue<bool>()!=true||CharStore.GetGold(fixture.Store.FindCharacter(seed.Id)!)!=gold)throw new InvalidDataException("Original retry must confirm only pending second");
            var mails=Document(fixture.Store)!.Value.GetProperty("Mails").EnumerateArray().Where(m=>m.GetProperty("ToCharId").GetInt32()==seed.Id&&m.GetProperty("Title").GetString()=="地下城通关奖励").ToArray();
            if(mails.Length!=2||mails[0].GetProperty("Id").GetInt64()!=attempts[0].Id||mails[1].GetProperty("Id").GetInt64()!=attempts[1].Id+1)throw new InvalidDataException("Original failed in-memory mail Id must leave a gap");
            Disconnect();game=new GameServer(fixture.Config,fixture.Store,log,new AuthPending());session=NewSession();long revision=Revision(sql,true);await Step("restart-select",4,Select());if(Revision(sql,true)!=revision||killed!=64)throw new InvalidDataException("Original relog must not duplicate mail");
            Console.WriteLine("CSHARP_ORDINARY3_CARD_MULTI_MAIL_SOURCE_PASS actual-kills=64 C42-direct=true C4-C7-retain=true C16-reset=true two-receipts=true partial-queue=true independent-time=true same-host-id-gap=true restart-no-duplicate=true");
            return new{EntrySeed=entrySeed,Steps=steps,KillerCommands=killed,FirstReceipt=first,SecondReceipt=second,Attempts=attempts.Select(x=>new{x.Id,x.Time}).ToArray()};
        }finally{Fault(null);BoundarySql(sql,"DROP TABLE IF EXISTS card_multi_attempts");Disconnect();}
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

    private sealed class MasteryFaultStream:MemoryStream {
        internal ushort? Reject;
        internal int Rejected;
        internal readonly List<byte[]> Frames=new();
        internal void Reset(){SetLength(0);Position=0;Frames.Clear();Reject=null;Rejected=0;}
        public override ValueTask WriteAsync(ReadOnlyMemory<byte> buffer,CancellationToken token=default){token.ThrowIfCancellationRequested();if(Reject is {} op&&buffer.Span[0]==0&&BitConverter.ToUInt16(buffer.Span[1..3])==op){Rejected++;throw new IOException("original mastery publication failed");}Frames.Add(buffer.ToArray());return base.WriteAsync(buffer,token);}
    }
    private static async Task<object> ReadMasteryHost(string connection,FileLog log,string output,CharRow prototype){
        var cases=new List<object>();
        for(int variant=0;variant<3;variant++){
            var fixture=NativeGameOracle.PreviewStore(connection,log,Path.Combine(output,$"ordinary-mastery-host-{variant}"));string sql=Environment.GetEnvironmentVariable("CN100_PREVIEW_CONNECTION")!;var seed=NativeOrdinaryThreeSettlementOracle.Seed(fixture.Store,prototype,5);
            if(!AdventureMastery.Eligible(seed))throw new InvalidDataException("Actual full-level role must qualify for personal mastery");
            var read=typeof(CharStore).GetMethod("AdventureData",Private)!;
            var original=read.Invoke(fixture.Store,[seed.AccountId])!;
            if(variant==1){var account=JsonSerializer.SerializeToNode(original)!.AsObject();account["Extra"]=ulong.MaxValue-1;account["Capsule"]=(ulong)AdventureRules.CapsuleCapacity-1;account["MasteryByCharacter"]=new JsonObject{[seed.Id.ToString()]=AdventureMastery.Limit-1};typeof(CharStore).GetMethod("SaveAdventureData",Private)!.Invoke(fixture.Store,[seed.AccountId,account.Deserialize(original.GetType())]);}
            var entrySeed=new{SelectedId=seed.Id,Rows=Roster(sql,seed.AccountId),World=World(sql),Revision=Revision(sql),Mailbox=Document(fixture.Store),DocumentRevision=Revision(sql,true)};
            var game=new GameServer(fixture.Config,fixture.Store,log,new AuthPending());var stream=new MasteryFaultStream();
            GameSession NewSession()=>new(){Authed=true,Account=seed.AccountId,Roster=fixture.Store.ListCharacters(seed.AccountId),Phase="Roster",Stream=stream,GamePort=10019,Perks=SoloPerks.Legacy,IsLoopback=true};
            var session=NewSession();byte[] Select()=>BitConverter.GetBytes(checked((ushort)session.Roster.FindIndex(r=>r.Id==seed.Id)));
            void Disconnect(){session.Stream=null;typeof(GameServer).GetMethod("UnregisterOnline",Private)!.Invoke(game,[session]);}
            JsonElement View(){var row=fixture.Store.FindCharacter(seed.Id)!;var account=JsonSerializer.SerializeToElement(read.Invoke(fixture.Store,[seed.AccountId]));return JsonSerializer.SerializeToElement(new{Physical=Roster(sql,seed.AccountId).Single(r=>r.Id==seed.Id),Revision=Revision(sql),World=World(sql),DocumentRevision=Revision(sql,true),Runtime=NativeRoomLoadingOracle.View(session),Mastery=fixture.Store.CharacterMastery(row),LastMastery=session.LastMasteryExperience,RoleExp=CharStore.GetExp(row),Extra=account.GetProperty("Extra").GetUInt64(),Capsule=account.GetProperty("Capsule").GetUInt64(),Emotions=fixture.Store.AdventureEmotions(seed.AccountId)});}
            var steps=new List<JsonElement>();
            void EmotionFault(bool enabled){
                BoundarySql(sql,"DROP TRIGGER IF EXISTS mastery_capsule_emotion_fault");if(!enabled)return;
                string path=$"$.AdventureAccounts.{JsonSerializer.Serialize(seed.AccountId)}.ChallengeState";
                string Claimed(string value)=>$"COALESCE(JSON_CONTAINS(JSON_EXTRACT(JSON_UNQUOTE(JSON_EXTRACT({value}.globals_json,'{path}')),'$.Claimed'),'57'),0)";
                BoundarySql(sql,$"CREATE TRIGGER mastery_capsule_emotion_fault BEFORE UPDATE ON cn100_world FOR EACH ROW BEGIN IF {Claimed("NEW")}=1 AND {Claimed("OLD")}=0 THEN INSERT INTO card_boundary_attempts VALUES(1); SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='original capsule emotion57 save rejection'; END IF; END");
            }
            async Task Step(string name,ushort op,byte[] body,bool fault=false,ushort? reject=null,bool emotionFault=false){
                var before=View();stream.Reset();stream.Reject=reject;string? error=null;
                if(fault)BoundaryFault(sql,true);if(emotionFault)EmotionFault(true);
                try{await(Task)typeof(GameServer).GetMethod("DispatchAsync",Private)!.Invoke(game,[stream,session,"ordinary-mastery-host",op,body])!;}catch(Exception e)when(fault||reject.HasValue||emotionFault){error=e.GetBaseException().GetType().Name;}finally{if(fault)BoundaryFault(sql,false);if(emotionFault)EmotionFault(false);}
                var after=View();steps.Add(JsonSerializer.SerializeToElement(new{Name=name,Opcode=op,Body=body,Before=before,After=after,Frames=stream.Frames.ToArray(),Fault=fault,Rejected=stream.Rejected,Error=error}));
                if((op==39||op==46)&&before.GetProperty("RoleExp").GetUInt64()!=after.GetProperty("RoleExp").GetUInt64())throw new InvalidDataException("Original full-level role EXP changed");
                if(fault&&(error==null||Attempts(sql)!=1||before.GetProperty("Mastery").GetUInt64()!=after.GetProperty("Mastery").GetUInt64()))throw new InvalidDataException("Original mastery world rejection did not preserve authority");
                if(emotionFault&&(error==null||Attempts(sql)!=1||after.GetProperty("Emotions").EnumerateArray().Any(e=>e.GetInt32()==38)||stream.Frames.Any(f=>f[0]==0&&BitConverter.ToUInt16(f,1)==1763)))throw new InvalidDataException("Original emotion57 save failure must stop before N1763 and not claim");
                if(reject.HasValue&&(error==null||stream.Rejected!=1||after.GetProperty("Mastery").GetUInt64()<=before.GetProperty("Mastery").GetUInt64()||after.GetProperty("LastMastery").GetUInt64()!=after.GetProperty("Mastery").GetUInt64()))throw new InvalidDataException("Original mastery publication fault must leave authority and display cache at awarded amount");
            }
            async Task Enter(string name){await Step(name,4,Select());await Step("town",1715,[]);await Step("area",36,[38,0,0,0,1,194,1,234,0,5]);await Step("movement",35,[194,1,74,1,2,0,0]);await Step("gate",36,[38,0,0,0,2,44,1,250,0,5]);await Step("entry",16,[3,0,0,0,0]);await Step("load",37,[]);if(session.Phase!="Dungeon"||session.DungeonId!=3)throw new InvalidDataException("Original mastery live dungeon denied");}
            void Restart(){Disconnect();stream.Dispose();stream=new MasteryFaultStream();game=new GameServer(fixture.Config,fixture.Store,log,new AuthPending());session=NewSession();}
            try{
                BoundaryFault(sql,false);BoundarySql(sql,"DROP TABLE IF EXISTS card_boundary_attempts");BoundarySql(sql,"CREATE TABLE card_boundary_attempts(marker INT NOT NULL) ENGINE=MyISAM");
                await Enter("select");
                if(variant==0){var actor=Packets.BaseRoomMonsters(session.MapId).First();await Step("kill-save-fault",39,BitConverter.GetBytes((uint)actor.Item1),true);Restart();await Enter("recovery-select");}
                int killed=0;
                foreach(int index in new[]{0,1,3,4,2,4,5}){uint map=Packets.DungeonRooms(3)[index];if(session.MapId!=map){Packets.TryOrdinaryRoomCoordinates(3,index,map,out var x,out var y);await Step("move",45,[x,y]);await Step("load",37,[]);if(session.MapId!=map||session.Phase!="Dungeon")throw new InvalidDataException("Original mastery room denied");}foreach(var actor in Packets.BaseRoomMonsters(map)){if(session.KilledByMap.TryGetValue(map,out var dead)&&dead.Contains(actor.Item1))continue;await Step("kill",39,BitConverter.GetBytes((uint)actor.Item1));killed++;if(killed==1)await Step("repeat-kill",39,BitConverter.GetBytes((uint)actor.Item1));}}
                if(killed!=32||!session.SettlementStarted||session.SettlementPublished)throw new InvalidDataException("Original mastery route must be real 32 kills");
                await Step(variant==2?"settle-send-fault":"settle",46,[],reject:variant==2?(ushort)37:null);
                var total=fixture.Store.CharacterMastery(fixture.Store.FindCharacter(seed.Id)!);
                if(variant==1&&(total!=AdventureMastery.Limit||View().GetProperty("Extra").GetUInt64()!=ulong.MaxValue||View().GetProperty("Capsule").GetUInt64()!=(ulong)AdventureRules.CapsuleCapacity))throw new InvalidDataException("Original cap fixture must saturate all authorities");
                if(variant!=2)await Step("repeat-settle",46,[]);
                if(variant==1){
                    if(fixture.Store.AdventureEmotions(seed.AccountId).Contains(38))throw new InvalidDataException("Dungeon source must not claim emotion57");
                    Restart();await Step("roster-before-claim-fault",8,[]);await Step("restart-claim-fault",4,Select(),emotionFault:true);
                }
                Restart();if(variant==1)await Step("roster-before-restart",8,[]);await Step("restart-select",4,Select());if(fixture.Store.CharacterMastery(fixture.Store.FindCharacter(seed.Id)!)!=total)throw new InvalidDataException("Original mastery relog lost authority");
                if(variant==1){
                    if(!fixture.Store.AdventureEmotions(seed.AccountId).SequenceEqual(new[]{38})||steps.Last().GetProperty("After").GetProperty("Revision").GetInt64()!=steps.Last().GetProperty("Before").GetProperty("Revision").GetInt64()+1)throw new InvalidDataException("Original town emotion57 claim must be one independent save");
                    Restart();await Step("roster-before-repeat",8,[]);await Step("restart-repeat",4,Select());if(steps.Last().GetProperty("After").GetProperty("Revision").GetInt64()!=steps.Last().GetProperty("Before").GetProperty("Revision").GetInt64()||!fixture.Store.AdventureEmotions(seed.AccountId).SequenceEqual(new[]{38}))throw new InvalidDataException("Original repeated emotion57 login wrote twice");
                }
                cases.Add(new{Variant=variant,EntrySeed=entrySeed,Steps=steps,KillerCommands=killed,Limit=AdventureMastery.Limit,CapsuleLimit=AdventureRules.CapsuleCapacity,FinalMastery=total,Now=DateTimeOffset.UtcNow.ToUnixTimeMilliseconds()});
            }finally{EmotionFault(false);BoundaryFault(sql,false);BoundarySql(sql,"DROP TABLE IF EXISTS card_boundary_attempts");Disconnect();stream.Dispose();}
        }
        Console.WriteLine("CSHARP_ORDINARY_MASTERY_HOST_SOURCE_PASS families=3 actual-kills=96 eligible100=true saturated=true C39-world-fault=true C46-N37-send-fault=true source-cache-distinct=true emotion57-independent-reject-retry=true restart=true");return cases;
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
