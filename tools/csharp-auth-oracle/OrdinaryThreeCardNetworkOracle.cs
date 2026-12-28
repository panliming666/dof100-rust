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
        Console.WriteLine($"CSHARP_ORDINARY3_CARD_NETWORK_SOURCE_PASS families={cases.Count} actual-kills=128 full-DispatchAsync=true socket-post-hooks=original-order automatic-before-C70=true ACK72-real42=true Journey-shared-cache=true");return new{Cases=cases,BoundaryCases=await ReadBoundaries(connection,log,output,prototype),MailCases=await ReadMail(connection,log,output,prototype),MasteryHost=await ReadMasteryHost(connection,log,output,prototype),TobyHost=await ReadTobyHost(connection,log,output,prototype),LoadingLifecycle=await ReadLoadingLifecycle(connection,log,output,prototype),EntryTransport=await ReadEntryTransport(connection,log,output,prototype),PaidPublication=await ReadPaidPublication(connection,log,output,prototype),SettlementRecovery=await ReadSettlementRecovery(connection,log,output,prototype),OrdinaryLife=await ReadOrdinaryLife(connection,log,output,prototype),RevivalRefill=await ReadRevivalRefill(connection,log,output,prototype),MultiMail=await ReadMultiMail(connection,log,output,prototype),DungeonFive=await ReadDungeonBase(connection,log,output,prototype,5,[0,1,2,3,4,1,6,5,7],50),DungeonSix=await ReadDungeonBase(connection,log,output,prototype,6,[0,1,3,4,2,4,5,6],63),DungeonSixLow=await ReadDungeonLow(connection,log,output,prototype,6),DungeonSeven=await ReadDungeonBase(connection,log,output,prototype,7,[0,1,2,1,3,4,5,6],52),DungeonSevenLow=await ReadDungeonLow(connection,log,output,prototype,7),DungeonEight=await ReadDungeonBase(connection,log,output,prototype,8,[0,1,2,1,3,4,5,6],61),DungeonEightLow=await ReadDungeonLow(connection,log,output,prototype,8),DungeonNine=await ReadDungeonBase(connection,log,output,prototype,9,[0,1,2,1,3,4,5,6],55),DungeonNineLow=await ReadDungeonLow(connection,log,output,prototype,9),DungeonNineFatigue=await ReadDungeonLow(connection,log,output,prototype,9,true),DungeonThousand=await ReadDungeonBase(connection,log,output,prototype,1000,[0,1,2,4,3,4,5,6],63),DungeonThousandLow=await ReadDungeonLow(connection,log,output,prototype,1000),DungeonThousandFatigue=await ReadDungeonLow(connection,log,output,prototype,1000,true)};
    }

    // Narrow source profile for the dungeon-owned loot catalog regression.
    // Reuse existing original dungeon observations without unrelated card/UI families.
    internal static async Task<object> ReadRegisteredDungeonBases(string connection,FileLog log,string output,CharRow prototype)
    {
        return new{
            DungeonFive=await ReadDungeonBase(connection,log,output,prototype,5,[0,1,2,3,4,1,6,5,7],50),
            DungeonSix=await ReadDungeonBase(connection,log,output,prototype,6,[0,1,3,4,2,4,5,6],63),
            DungeonSixLow=await ReadDungeonLow(connection,log,output,prototype,6),
            DungeonSeven=await ReadDungeonBase(connection,log,output,prototype,7,[0,1,2,1,3,4,5,6],52),
            DungeonSevenLow=await ReadDungeonLow(connection,log,output,prototype,7),
            DungeonEight=await ReadDungeonBase(connection,log,output,prototype,8,[0,1,2,1,3,4,5,6],61),
            DungeonEightLow=await ReadDungeonLow(connection,log,output,prototype,8),
            DungeonNine=await ReadDungeonBase(connection,log,output,prototype,9,[0,1,2,1,3,4,5,6],55),
            DungeonNineLow=await ReadDungeonLow(connection,log,output,prototype,9),
            DungeonNineFatigue=await ReadDungeonLow(connection,log,output,prototype,9,true),
            DungeonThousand=await ReadDungeonBase(connection,log,output,prototype,1000,[0,1,2,4,3,4,5,6],63),
            DungeonThousandLow=await ReadDungeonLow(connection,log,output,prototype,1000),
            DungeonThousandFatigue=await ReadDungeonLow(connection,log,output,prototype,1000,true)
        };
    }

    internal static async Task<object> ReadGate19Bases(string connection,FileLog log,string output,CharRow prototype)
    {
        return new{
            DungeonGate19One=await ReadDungeonBase(connection,log,output,prototype,101,[0,1,2,3,6,5,4,7,4,5,8,9,10],88),
            DungeonGate19Two=await ReadDungeonBase(connection,log,output,prototype,102,[0,1,2,5,4,3,6,3,4,7,8,9,10],80)
        };
    }

    internal static async Task<object> ReadGate19ExtendedBases(string connection,FileLog log,string output,CharRow prototype)
    {
        return new{
            DungeonGate19Three=await ReadDungeonBase(connection,log,output,prototype,103,[0,1,2,3,6,5,4,7,8],62),
            DungeonGate19Four=await ReadDungeonBase(connection,log,output,prototype,104,[0,1,2,4,3,5,6,7,8],86)
        };
    }

    internal static async Task<object> ReadGate32Bases(string connection,FileLog log,string output,CharRow prototype)
    {
        return new{
            DungeonGate32One=await ReadDungeonBase(connection,log,output,prototype,190,[0,1,2,3,4,5,6,7,9,8,11,10,13,12,14,12,15],106),
            DungeonGate32Two=await ReadDungeonBase(connection,log,output,prototype,191,[0,1,2,3,11,4,5,6,8,7,9,10,9,12,13],110),
            DungeonGate32Three=await ReadDungeonBase(connection,log,output,prototype,192,[0,1,2,5,4,3,6,7,8,7,11,10,6,7,8,9],88),
            DungeonGate32Four=await ReadDungeonBase(connection,log,output,prototype,193,[0,1,2,3,5,4,7,6,11,10,9,8,7,10,12],105),
            DungeonGate32Five=await ReadDungeonBase(connection,log,output,prototype,194,[0,1,2,3,4,10,7,6,5,6,9,8,11,12,11,13,14],130)
        };
    }

    internal static async Task<object> ReadDistrictPowerBases(string connection,FileLog log,string output,CharRow prototype)
    {
        return new{
            DungeonGate19One=await ReadDungeonBase(connection,log,output,prototype,101,[0,1,2,3,6,5,4,7,4,5,8,9,10],88),
            DungeonGate19Two=await ReadDungeonBase(connection,log,output,prototype,102,[0,1,2,5,4,3,6,3,4,7,8,9,10],80),
            DungeonGate19Three=await ReadDungeonBase(connection,log,output,prototype,103,[0,1,2,3,6,5,4,7,8],62),
            DungeonGate19Four=await ReadDungeonBase(connection,log,output,prototype,104,[0,1,2,4,3,5,6,7,8],86),
            DungeonGate32One=await ReadDungeonBase(connection,log,output,prototype,190,[0,1,2,3,4,5,6,7,9,8,11,10,13,12,14,12,15],106),
            DungeonGate32Two=await ReadDungeonBase(connection,log,output,prototype,191,[0,1,2,3,11,4,5,6,8,7,9,10,9,12,13],110),
            DungeonGate32Three=await ReadDungeonBase(connection,log,output,prototype,192,[0,1,2,5,4,3,6,7,8,7,11,10,6,7,8,9],88),
            DungeonGate32Four=await ReadDungeonBase(connection,log,output,prototype,193,[0,1,2,3,5,4,7,6,11,10,9,8,7,10,12],105),
            DungeonGate32Five=await ReadDungeonBase(connection,log,output,prototype,194,[0,1,2,3,4,10,7,6,5,6,9,8,11,12,11,13,14],130)
        };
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

    private sealed class CardAckFaultStream:MemoryStream{
        internal bool RejectAck;
        internal int Rejected;
        internal Action? ObserveFault;
        internal readonly List<byte[]> Frames=new();
        internal void Reset(){SetLength(0);Position=0;Frames.Clear();RejectAck=false;Rejected=0;ObserveFault=null;}
        public override ValueTask WriteAsync(ReadOnlyMemory<byte> buffer,CancellationToken token=default){token.ThrowIfCancellationRequested();if(RejectAck&&buffer.Span[0]==1&&BitConverter.ToUInt16(buffer.Span[1..3])==71){Rejected++;ObserveFault?.Invoke();throw new IOException("original settlement ACK71 write rejected");}Frames.Add(buffer.ToArray());return base.WriteAsync(buffer,token);}
    }
    private static async Task<object> ReadPaidPublication(string connection,FileLog log,string output,CharRow prototype){
        var cases=new List<object>();
        for(int variant=0;variant<4;variant++){
            var fixture=NativeGameOracle.PreviewStore(connection,log,Path.Combine(output,$"ordinary-paid-publication-{variant}"));string sql=Environment.GetEnvironmentVariable("CN100_PREVIEW_CONNECTION")!;
            var seed=NativeOrdinaryThreeCardClaimOracle.Seed(fixture.Store,prototype,1);
            var setup=JsonNode.Parse(seed.StateJson)!.AsObject();
            if(variant==0)setup["gold"]=3999;
            if(variant==1)setup["inventory"]=new JsonArray(Enumerable.Range(9,32).Select(slot=>(JsonNode)new JsonArray(slot,400290164,1)).ToArray());
            seed=(CharRow?)typeof(CharStore).GetMethod("CommitCharacterState",Private,null,[typeof(CharRow),typeof(string)],null)!.Invoke(fixture.Store,[seed,setup.ToJsonString()])??throw new InvalidDataException("Original paid-publication seed rejected");
            var origin=new{SelectedId=seed.Id,Rows=Roster(sql,seed.AccountId),World=World(sql),Revision=Revision(sql),Mailbox=Document(fixture.Store),DocumentRevision=Revision(sql,true)};
            var game=new GameServer(fixture.Config,fixture.Store,log,new AuthPending());var stream=new CardAckFaultStream();
            GameSession NewSession()=>new(){Authed=true,Account=seed.AccountId,Roster=fixture.Store.ListCharacters(seed.AccountId),Phase="Roster",Stream=stream,GamePort=10019,Perks=SoloPerks.Legacy,IsLoopback=true};
            var session=NewSession();
            byte[] Select()=>BitConverter.GetBytes(checked((ushort)session.Roster.FindIndex(r=>r.Id==seed.Id)));
            void Disconnect(){session.Stream=null;typeof(GameServer).GetMethod("UnregisterOnline",Private)!.Invoke(game,[session]);}
            void Restart(){Disconnect();stream.Dispose();stream=new CardAckFaultStream();game=new GameServer(fixture.Config,fixture.Store,log,new AuthPending());session=NewSession();}
            CharRow Row()=>Roster(sql,seed.AccountId).Single(r=>r.Id==seed.Id);
            JsonElement View()=>JsonSerializer.SerializeToElement(new{Physical=Row(),Revision=Revision(sql),DocumentRevision=Revision(sql,true),Mailbox=Document(fixture.Store),Cards=NativeOrdinaryThreeSettlementOracle.Cards(session)});
            var steps=new List<JsonElement>();
            async Task<JsonElement> Step(string name,ushort op,byte[] body,bool failAck=false){
                var before=View();stream.Reset();stream.RejectAck=failAck;string? error=null;bool emptyAtWrite=false;
                stream.ObserveFault=()=>{var round=session.CardRound!;emptyAtWrite=round.PublishedFree.TryGetValue(session,out var free)&&free.Count==0&&round.PublishedPaid.TryGetValue(session,out var paid)&&paid.Count==0;if(!emptyAtWrite)throw new InvalidDataException("Original ACK71 must initialize both viewer buckets without adopting owners until write success");};
                try{await(Task)typeof(GameServer).GetMethod("DispatchAsync",Private)!.Invoke(game,[stream,session,"ordinary-paid-publication",op,body])!;}catch(IOException e)when(failAck){error=e.GetType().Name;}
                var result=JsonSerializer.SerializeToElement(new{Name=name,Opcode=op,Body=body,Before=before,After=View(),Frames=stream.Frames.ToArray(),Error=error,Rejected=stream.Rejected,EmptyAtWrite=emptyAtWrite});steps.Add(result);
                if(failAck&&(error!="IOException"||stream.Rejected!=1||!emptyAtWrite||stream.Frames.Any(f=>f[0]==1&&BitConverter.ToUInt16(f,1)==71)))throw new InvalidDataException("Original ACK71 write failure was not observed");
                return result;
            }
            void NoWrite(JsonElement step,byte code){var before=step.GetProperty("Before");var after=step.GetProperty("After");
                if(before.GetProperty("Physical").GetRawText()!=after.GetProperty("Physical").GetRawText()||before.GetProperty("Revision").GetInt64()!=after.GetProperty("Revision").GetInt64()||before.GetProperty("DocumentRevision").GetInt64()!=after.GetProperty("DocumentRevision").GetInt64())throw new InvalidDataException("Original rejected card wrote durable assets");
                var rejection=(byte[])typeof(GameServer).GetMethod("CardRejection",BindingFlags.Static|BindingFlags.NonPublic)!.Invoke(null,[code])!;
                if(!stream.Frames.Any(f=>f[0]==1&&BitConverter.ToUInt16(f,1)==71&&f.AsSpan(16).SequenceEqual(rejection)))throw new InvalidDataException("Original rejection ACK71 changed");
            }
            void NoDuplicate(JsonElement step){var before=step.GetProperty("Before");var after=step.GetProperty("After");if(before.GetProperty("Physical").GetRawText()!=after.GetProperty("Physical").GetRawText()||before.GetProperty("Revision").GetInt64()!=after.GetProperty("Revision").GetInt64()||before.GetProperty("DocumentRevision").GetInt64()!=after.GetProperty("DocumentRevision").GetInt64())throw new InvalidDataException("Original repeated card must not write");}
            long Count(CharRow row,uint item)=>CharStore.GetInventory(row).Where(i=>i.ItemId==item).Sum(i=>i.Count);
            bool Receipt(CharRow row,string key)=>JsonNode.Parse(row.StateJson)?["dungeon_reward_receipts"]?[key]?.GetValue<bool>()==true;
            try{
                await Step("select",4,Select());await Step("town",1715,[]);await Step("area",36,[38,0,0,0,1,194,1,234,0,5]);await Step("movement",35,[194,1,74,1,2,0,0]);await Step("gate",36,[38,0,0,0,2,44,1,250,0,5]);await Step("entry",16,[3,0,0,0,0]);await Step("load",37,[]);
                int killed=0;
                foreach(int index in new[]{0,1,3,4,2,4,5}){uint map=Packets.DungeonRooms(3)[index];if(session.MapId!=map){Packets.TryOrdinaryRoomCoordinates(3,index,map,out var x,out var y);await Step("move",45,[x,y]);await Step("load",37,[]);if(session.MapId!=map||session.Phase!="Dungeon")throw new InvalidDataException("Original paid-publication route denied");}foreach(var actor in Packets.BaseRoomMonsters(map)){if(session.KilledByMap.TryGetValue(map,out var dead)&&dead.Contains(actor.Item1))continue;await Step("kill",39,BitConverter.GetBytes((uint)actor.Item1));killed++;}}
                if(killed!=32||!session.SettlementStarted||session.SettlementPublished)throw new InvalidDataException("Original paid-publication requires a real clear");
                await Step("settle",46,[]);await Step("scroll",69,[]);await Step("layout",70,[]);
                uint free=session.CardEquipment,paid=session.CardRound!.PaidRewards[0],amount=session.CardRound.Gold[0];
                string freeKey=$"card:{session.DungeonEnteredAt.UtcTicks}",paidKey=$"paid-card:{session.DungeonEnteredAt.UtcTicks}";
                var initial=Row();
                if(variant<2){
                    if(variant==0&&CharStore.GetGold(initial)!=3999)throw new InvalidDataException("Original insufficient wallet fixture changed");
                    NoWrite(await Step("paid-denied",71,[1,1]),22);if(session.PaidCardRevealed||Receipt(Row(),paidKey))throw new InvalidDataException("Original denied paid card must not adopt reward");
                    var beforeFree=Row();var freeStep=await Step("free-success",71,[0]);var afterFree=Row();
                    if(!session.FreeCardClaimed||!Receipt(afterFree,freeKey)||CharStore.GetGold(afterFree)-CharStore.GetGold(beforeFree)!=amount)throw new InvalidDataException("Original free card credit missing");
                    if(variant==0){
                        if(Count(afterFree,free)-Count(beforeFree,free)!=1||CharStore.GetGold(afterFree)<SettlementCardRound.PaidCost)throw new InvalidDataException("Original free card must make wallet sufficient");
                        await Step("paid-success",71,[1,1]);var afterPaid=Row();if(!session.PaidCardRevealed||!Receipt(afterPaid,paidKey)||CharStore.GetGold(afterFree)-CharStore.GetGold(afterPaid)!=SettlementCardRound.PaidCost||Count(afterPaid,paid)-Count(afterFree,paid)!=1)throw new InvalidDataException("Original paid retry not granted once");
                        NoDuplicate(await Step("paid-repeat",71,[1,1]));
                    }else{
                        if(!CharStore.GetInventory(beforeFree).SequenceEqual(CharStore.GetInventory(afterFree))||freeStep.GetProperty("After").GetProperty("DocumentRevision").GetInt64()!=freeStep.GetProperty("Before").GetProperty("DocumentRevision").GetInt64()+1)throw new InvalidDataException("Original full bag free card must create one mail, not an item in the bag");
                        NoWrite(await Step("paid-full-after-free",71,[1,1]),22);if(Receipt(Row(),paidKey)||session.PaidCardRevealed)throw new InvalidDataException("Original full bag paid card must not reserve mail or debit gold");
                    }
                    NoDuplicate(await Step("free-repeat",71,[0]));
                }else{
                    bool isPaid=variant==3;var failure=await Step("ack-send-fault",71,isPaid?[1,1]:[0],true);var saved=Row();var round=session.CardRound!;
                    if(!Receipt(saved,isPaid?paidKey:freeKey)||(isPaid?!session.PaidCardRevealed:!session.FreeCardClaimed)||Count(saved,isPaid?paid:free)-Count(initial,isPaid?paid:free)!=1||CharStore.GetGold(saved)-CharStore.GetGold(initial)!=(isPaid?-SettlementCardRound.PaidCost:(long)amount)||failure.GetProperty("After").GetProperty("Revision").GetInt64()!=failure.GetProperty("Before").GetProperty("Revision").GetInt64()+1||stream.Frames.Count(f=>f[0]==0&&BitConverter.ToUInt16(f,1)==14)!=2||round.PublishedFree[session].Count!=0||round.PublishedPaid[session].Count!=0||(isPaid?round.PaidOwners[1]:round.FreeOwners[0])!=0)throw new InvalidDataException("Original failed ACK must preserve one committed grant and empty published owner sets");
                }
                var final=Row();Restart();await Step("restart-select",4,Select());if(CharStore.GetGold(Row())!=CharStore.GetGold(final)||!CharStore.GetInventory(Row()).SequenceEqual(CharStore.GetInventory(final))||!JsonNode.DeepEquals(JsonNode.Parse(Row().StateJson)?["dungeon_reward_receipts"],JsonNode.Parse(final.StateJson)?["dungeon_reward_receipts"]))throw new InvalidDataException("Original relog changed card assets and receipts");
                NoWrite(await Step("old-paid",71,[1,1]),20);NoWrite(await Step("old-free",71,[0]),20);
                cases.Add(new{Variant=variant,EntrySeed=origin,Steps=steps,Killed=killed,Free=free,Paid=paid,Amount=amount,Cost=SettlementCardRound.PaidCost,FreeReceipt=freeKey,PaidReceipt=paidKey,Now=DateTimeOffset.UtcNow.ToUnixTimeMilliseconds()});
            }finally{Disconnect();stream.Dispose();}
        }
        Console.WriteLine("CSHARP_ORDINARY_PAID_PUBLICATION_SOURCE_PASS families=4 actual-kills=128 insufficient-3999=true fullbag-paid-no-mail=true free-mail=true free-paid-ACK71-fault=true empty-viewer-buckets-at-send=true fresh-relog=true");return cases;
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
    // The production server commits the ordinary fatigue/run before publishing
    // N28/N29/N36. Exercise the original sender with a deterministic failure,
    // never substitute captured fixture runtime for the real C16 entry.
    private static async Task<object> ReadEntryTransport(string connection,FileLog log,string output,CharRow prototype){
        var cases=new List<object>();
        foreach(ushort reject in new ushort[]{28,29,36}){
            var fixture=NativeGameOracle.PreviewStore(connection,log,Path.Combine(output,$"ordinary-entry-transport-{reject}"));string sql=Environment.GetEnvironmentVariable("CN100_PREVIEW_CONNECTION")!;
            var seed=NativeOrdinaryThreeCardClaimOracle.Seed(fixture.Store,prototype,1);
            seed=Level(fixture.Store,seed,StoryEntry.ForSelection(null,9)!.Level);
            var origin=new{SelectedId=seed.Id,Rows=Roster(sql,seed.AccountId),World=World(sql),Revision=Revision(sql),Mailbox=Document(fixture.Store),DocumentRevision=Revision(sql,true)};
            var game=new GameServer(fixture.Config,fixture.Store,log,new AuthPending());var stream=new LoadFaultStream();
            GameSession NewSession()=>new(){Authed=true,Account=seed.AccountId,Roster=fixture.Store.ListCharacters(seed.AccountId),Phase="Roster",Stream=stream,GamePort=10019,Perks=SoloPerks.Legacy,IsLoopback=true};
            var session=NewSession();
            byte[] Select()=>BitConverter.GetBytes(checked((ushort)session.Roster.FindIndex(r=>r.Id==seed.Id)));
            void Disconnect(){session.Stream=null;typeof(GameServer).GetMethod("UnregisterOnline",Private)!.Invoke(game,[session]);}
            void Restart(){Disconnect();stream.Dispose();stream=new LoadFaultStream();game=new GameServer(fixture.Config,fixture.Store,log,new AuthPending());session=NewSession();}
            CharRow Row()=>Roster(sql,seed.AccountId).Single(row=>row.Id==seed.Id);
            JsonElement View()=>JsonSerializer.SerializeToElement(new{Physical=Row(),Revision=Revision(sql),DocumentRevision=Revision(sql,true),Mailbox=Document(fixture.Store),Runtime=NativeRoomLoadingOracle.View(session),Fatigue=CharStore.GetFatigue(Row())});
            var steps=new List<JsonElement>();
            async Task<JsonElement> Step(string name,ushort op,byte[] body,ushort? fault=null){
                var before=View();stream.Reset();stream.Reject=fault;string? error=null;
                try{await(Task)typeof(GameServer).GetMethod("DispatchAsync",Private)!.Invoke(game,[stream,session,"ordinary-entry-transport",op,body])!;}catch(IOException e)when(fault.HasValue){error=e.GetType().Name;}
                var after=View();var result=JsonSerializer.SerializeToElement(new{Name=name,Opcode=op,Body=body,Before=before,After=after,Frames=stream.Frames.ToArray(),Error=error,Rejected=stream.Rejected});steps.Add(result);
                if(fault.HasValue&&(stream.Rejected!=1||error!="IOException"||!stream.Frames.Any(f=>f[0]==1&&BitConverter.ToUInt16(f,1)==16)||stream.Frames.Any(f=>f[0]==0&&BitConverter.ToUInt16(f,1)==fault)))throw new InvalidDataException("Original C16 send failure prefix changed");
                return result;
            }
            async Task Gate(){await Step("town",1715,[]);await Step("area",36,[38,0,0,0,1,194,1,234,0,5]);await Step("movement",35,[194,1,74,1,2,0,0]);await Step("gate",36,[38,0,0,0,2,44,1,250,0,5]);if(session.Phase!="Town"||session.Town!=38||session.Area!=2)throw new InvalidDataException("Original entry fault gate not reached");}
            void CheckPaid(JsonElement step){var before=step.GetProperty("Before");var after=step.GetProperty("After");if(after.GetProperty("Fatigue").GetInt32()!=before.GetProperty("Fatigue").GetInt32()-1||after.GetProperty("Revision").GetInt64()!=before.GetProperty("Revision").GetInt64()+1||after.GetProperty("DocumentRevision").GetInt64()!=before.GetProperty("DocumentRevision").GetInt64()||session.Phase!="DungeonSelect"||session.DungeonId!=9||session.MapId!=Packets.DungeonFirstRoom(9)||session.DungeonEnteredAt==default||session.Kills!=0)throw new InvalidDataException("Original C16 must already have one durable fatigue payment and an adopted fresh run before publishing");}
            void NoWrite(JsonElement step){var before=step.GetProperty("Before");var after=step.GetProperty("After");if(before.GetProperty("Physical").GetRawText()!=after.GetProperty("Physical").GetRawText()||before.GetProperty("Revision").GetInt64()!=after.GetProperty("Revision").GetInt64()||before.GetProperty("DocumentRevision").GetInt64()!=after.GetProperty("DocumentRevision").GetInt64())throw new InvalidDataException("Original stale/repeated entry command wrote physical state");}
            try{
                await Step("select",4,Select());await Gate();
                var failed=await Step("entry-send-fault",16,[9,0,0,0,4],reject);CheckPaid(failed);
                long oldEntry=session.DungeonEnteredAt.UtcTicks;int firstFatigue=CharStore.GetFatigue(Row());
                var keys=stream.Frames.Select(f=>(f[0],BitConverter.ToUInt16(f,1))).ToArray();
                if(keys.Contains(((byte)0,(ushort)28))!=(reject>28)||keys.Contains(((byte)0,(ushort)29))!=(reject>29)||keys.Contains(((byte)0,(ushort)36)))throw new InvalidDataException("Original C16 failure has wrong N28/N29/N36 frontier");
                Restart();await Step("restart-select",4,Select());if(CharStore.GetFatigue(Row())!=firstFatigue||session.DungeonEnteredAt!=default)throw new InvalidDataException("Original reconnect cannot refund consumed fatigue or restore stale run");
                var stale=await Step("restart-stale-load",37,[]);NoWrite(stale);if(!stream.Frames.Any(f=>f[0]==1&&BitConverter.ToUInt16(f,1)==37&&f.AsSpan(16).SequenceEqual(new byte[]{0,20,0})))throw new InvalidDataException("Original stale C37 must reject");
                await Gate();var recovered=await Step("new-entry",16,[9,0,0,0,0]);CheckPaid(recovered);if(session.DungeonEnteredAt.UtcTicks==oldEntry)throw new InvalidDataException("Original fresh admitted visit must own a different timestamp");
                var duplicate=await Step("repeat-entry",16,[9,0,0,0,0]);NoWrite(duplicate);if(stream.Frames.Count!=0)throw new InvalidDataException("Original duplicate entry during loading must be silent");
                var load=await Step("load",37,[]);NoWrite(load);if(session.Phase!="Dungeon"||session.MapId!=Packets.DungeonFirstRoom(9))throw new InvalidDataException("Original newly admitted run failed to load");
                var repeatLoad=await Step("repeat-load",37,[]);NoWrite(repeatLoad);
                await Step("exit",42,[]);if(session.Phase!="Town"||session.Town!=38||session.Area!=2||session.X!=300||session.Y!=250||CharStore.GetFatigue(Row())!=firstFatigue-1)throw new InvalidDataException("Original source exit must preserve both fatigue payments and restore entrance");
                Restart();await Step("final-select",4,Select());if(CharStore.GetFatigue(Row())!=firstFatigue-1||session.DungeonEnteredAt!=default)throw new InvalidDataException("Original final login lost fatigue payment");
                cases.Add(new{Reject=reject,EntrySeed=origin,Steps=steps,Now=DateTimeOffset.UtcNow.ToUnixTimeMilliseconds()});
            }finally{Disconnect();stream.Dispose();}
        }
        Console.WriteLine("CSHARP_ORDINARY_ENTRY_TRANSPORT_SOURCE_PASS N28-N29-N36-rejected=true independent-fatigue=true fresh-run=true stale-C37-no-write=true repeat-entry-load-no-write=true relog=true");return cases;
    }
    private static async Task<object> ReadSettlementRecovery(string connection,FileLog log,string output,CharRow prototype){
        var cases=new List<object>();
        for(int variant=0;variant<4;variant++){
            var fixture=NativeGameOracle.PreviewStore(connection,log,Path.Combine(output,$"ordinary-settlement-recovery-{variant}"));string sql=Environment.GetEnvironmentVariable("CN100_PREVIEW_CONNECTION")!;
            var seed=variant==1?NativeOrdinaryThreeSettlementOracle.Seed(fixture.Store,prototype,5):NativeOrdinaryThreeCardClaimOracle.Seed(fixture.Store,prototype,1);
            var origin=new{SelectedId=seed.Id,Rows=Roster(sql,seed.AccountId),World=World(sql),Revision=Revision(sql),Mailbox=Document(fixture.Store),DocumentRevision=Revision(sql,true)};
            var game=new GameServer(fixture.Config,fixture.Store,log,new AuthPending());var stream=new LoadFaultStream();
            GameSession NewSession()=>new(){Authed=true,Account=seed.AccountId,Roster=fixture.Store.ListCharacters(seed.AccountId),Phase="Roster",Stream=stream,GamePort=10019,Perks=SoloPerks.Legacy,IsLoopback=true};
            var session=NewSession();
            byte[] Select()=>BitConverter.GetBytes(checked((ushort)session.Roster.FindIndex(r=>r.Id==seed.Id)));
            void Disconnect(){session.Stream=null;typeof(GameServer).GetMethod("UnregisterOnline",Private)!.Invoke(game,[session]);}
            void Restart(){Disconnect();stream.Dispose();stream=new LoadFaultStream();game=new GameServer(fixture.Config,fixture.Store,log,new AuthPending());session=NewSession();}
            CharRow Row()=>Roster(sql,seed.AccountId).Single(r=>r.Id==seed.Id);
            JsonElement View()=>JsonSerializer.SerializeToElement(new{Physical=Row(),Revision=Revision(sql),World=World(sql),DocumentRevision=Revision(sql,true),Mailbox=Document(fixture.Store),Runtime=NativeRoomLoadingOracle.View(session),Cards=NativeOrdinaryThreeSettlementOracle.Cards(session),RoleExp=CharStore.GetExp(Row()),Mastery=fixture.Store.CharacterMastery(Row())});
            var steps=new List<JsonElement>();
            void Fault(bool enable,bool role){
                BoundarySql(sql,"DROP TRIGGER IF EXISTS settlement_recovery_role_fault");BoundaryFault(sql,false);
                if(!enable)return;
                BoundarySql(sql,"DROP TABLE IF EXISTS card_boundary_attempts");BoundarySql(sql,"CREATE TABLE card_boundary_attempts(marker INT NOT NULL) ENGINE=MyISAM");
                if(role)BoundarySql(sql,$"CREATE TRIGGER settlement_recovery_role_fault BEFORE UPDATE ON cn100_characters FOR EACH ROW BEGIN IF NEW.character_id={seed.Id} THEN INSERT INTO card_boundary_attempts VALUES(1); SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='original C46 role EXP rejected'; END IF; END");
                else BoundaryFault(sql,true);
            }
            async Task<JsonElement> Step(string name,ushort op,byte[] body,ushort? reject=null,bool sqlFault=false){
                var before=View();stream.Reset();stream.Reject=reject;string? error=null;int attempts=0;
                if(sqlFault)Fault(true,variant==0);
                try{await(Task)typeof(GameServer).GetMethod("DispatchAsync",Private)!.Invoke(game,[stream,session,"ordinary-settlement-recovery",op,body])!;}catch(Exception e)when(sqlFault||reject.HasValue){error=e.GetBaseException().GetType().Name;}
                finally{if(sqlFault){attempts=Attempts(sql);Fault(false,variant==0);BoundarySql(sql,"DROP TABLE IF EXISTS card_boundary_attempts");}}
                var result=JsonSerializer.SerializeToElement(new{Name=name,Opcode=op,Body=body,Before=before,After=View(),Frames=stream.Frames.ToArray(),Error=error,Rejected=stream.Rejected,SqlAttempts=attempts});steps.Add(result);
                if(sqlFault&&(error==null||attempts!=1)||reject.HasValue&&(error!="IOException"||stream.Rejected!=1))throw new InvalidDataException("Original settlement failure did not reach intended independent stage");
                return result;
            }
            void NoWrite(JsonElement step){var before=step.GetProperty("Before");var after=step.GetProperty("After");if(before.GetProperty("Physical").GetRawText()!=after.GetProperty("Physical").GetRawText()||before.GetProperty("Revision").GetInt64()!=after.GetProperty("Revision").GetInt64()||before.GetProperty("DocumentRevision").GetInt64()!=after.GetProperty("DocumentRevision").GetInt64()||before.GetProperty("World").GetRawText()!=after.GetProperty("World").GetRawText())throw new InvalidDataException("Original settlement no-write boundary changed authority");}
            async Task Gate(){await Step("town",1715,[]);await Step("area",36,[38,0,0,0,1,194,1,234,0,5]);await Step("movement",35,[194,1,74,1,2,0,0]);await Step("gate",36,[38,0,0,0,2,44,1,250,0,5]);}
            try{
                await Step("select",4,Select());await Gate();await Step("entry",16,[3,0,0,0,0]);await Step("load",37,[]);
                int killed=0;
                foreach(int index in new[]{0,1,3,4,2,4,5}){uint map=Packets.DungeonRooms(3)[index];if(session.MapId!=map){Packets.TryOrdinaryRoomCoordinates(3,index,map,out var x,out var y);await Step("move",45,[x,y]);await Step("load",37,[]);if(session.MapId!=map||session.Phase!="Dungeon")throw new InvalidDataException("Original settlement recovery route rejected");}foreach(var actor in Packets.BaseRoomMonsters(map)){if(session.KilledByMap.TryGetValue(map,out var dead)&&dead.Contains(actor.Item1))continue;await Step("kill",39,BitConverter.GetBytes((uint)actor.Item1));killed++;}}
                if(killed!=32||!session.SettlementStarted||session.SettlementPublished)throw new InvalidDataException("Original settlement recovery needs actual clear");
                if(variant<2){
                    var failed=await Step("settlement-sql-fault",46,[],sqlFault:true);NoWrite(failed);
                    if(!session.SettlementPublished||session.CardRound==null||session.CardEquipment==0||stream.Frames.Count!=0)throw new InvalidDataException("Original C46 SQL fault must keep adopted/frozen result in memory but not publish or alter any physical EXP");
                }else if(variant==2){
                    var failed=await Step("settlement-N35-fault",46,[],35);var before=failed.GetProperty("Before");var after=failed.GetProperty("After");
                    if(!session.SettlementPublished||session.CardRound==null||session.CardEquipment==0||after.GetProperty("RoleExp").GetUInt64()<=before.GetProperty("RoleExp").GetUInt64()||after.GetProperty("Revision").GetInt64()!=before.GetProperty("Revision").GetInt64()+1||!stream.Frames.Any(f=>f[0]==0&&BitConverter.ToUInt16(f,1)==34)||!stream.Frames.Any(f=>f[0]==0&&BitConverter.ToUInt16(f,1)==37)||stream.Frames.Any(f=>f[0]==0&&BitConverter.ToUInt16(f,1)==35))throw new InvalidDataException("Original C46 N35 failure must retain saved EXP and N34/N37");
                }else{
                    await Step("settle",46,[]);await Step("scroll",69,[]);await Step("layout",70,[]);await Step("free",71,[0]);await Step("paid",71,[1,1]);
                    var round=session.CardRound!;if(!session.FreeCardClaimed||!session.PaidCardRevealed||!round.PublishedFree[session].SetEquals(new[]{0})||!round.PublishedPaid[session].SetEquals(new[]{1}))throw new InvalidDataException("Original C70 fixture must have both paid and free owners");
                    var frozen=JsonSerializer.Serialize(new{round.Rewards,round.PaidRewards,round.Gold,round.FreeOwners,round.PaidOwners,round.Deadline});
                    byte[]? first=null;
                    for(int i=0;i<2;i++){var reopened=await Step("reopen-layout",70,[]);NoWrite(reopened);
                        var owners=stream.Frames.Single(f=>f[0]==1&&BitConverter.ToUInt16(f,1)==71)[16..];
                        if(first!=null&&!owners.SequenceEqual(first))throw new InvalidDataException("Original repeated C70 did not restore identical owners");first=owners;
                        if(!round.PublishedFree[session].SetEquals(new[]{0})||!round.PublishedPaid[session].SetEquals(new[]{1})||frozen!=JsonSerializer.Serialize(new{round.Rewards,round.PaidRewards,round.Gold,round.FreeOwners,round.PaidOwners,round.Deadline}))throw new InvalidDataException("Original repeated C70 changed frozen round or owner buckets");
                    }
                    var failure=await Step("layout-N261-fault",70,[],261);NoWrite(failure);
                    if(stream.Frames.Count!=1||stream.Frames[0][0]!=1||BitConverter.ToUInt16(stream.Frames[0],1)!=70||round.PublishedFree.ContainsKey(session)||round.PublishedPaid.ContainsKey(session)||frozen!=JsonSerializer.Serialize(new{round.Rewards,round.PaidRewards,round.Gold,round.FreeOwners,round.PaidOwners,round.Deadline}))throw new InvalidDataException("Original N261 failure must retain owners/frozen round but not republish cleared viewer buckets");
                }
                var final=Row();var finalMastery=fixture.Store.CharacterMastery(final);Restart();await Step("restart-select",4,Select());if(CharStore.GetGold(Row())!=CharStore.GetGold(final)||CharStore.GetExp(Row())!=CharStore.GetExp(final)||fixture.Store.CharacterMastery(Row())!=finalMastery||!CharStore.GetInventory(Row()).SequenceEqual(CharStore.GetInventory(final))||!JsonNode.DeepEquals(JsonNode.Parse(Row().StateJson)?["dungeon_reward_receipts"],JsonNode.Parse(final.StateJson)?["dungeon_reward_receipts"]))throw new InvalidDataException("Original restart changed settlement authority");
                var stale=await Step("old-result",46,[]);NoWrite(stale);if(stream.Frames.Count!=0)throw new InvalidDataException("Original old C46 after reconnect must be silent");
                foreach(ushort op in new ushort[]{69,70}){var denied=await Step("old-ui",op,[]);NoWrite(denied);if(!stream.Frames.Any(f=>f[0]==1&&BitConverter.ToUInt16(f,1)==op&&f.AsSpan(16).SequenceEqual(new byte[]{0,20,0})))throw new InvalidDataException("Original stale settlement UI did not reject");}
                await Step("deselect",7,[]);if(session.Selected!=null||session.Phase!="CharacterList"||session.DungeonId!=0)throw new InvalidDataException("Original stale UI deselection failed");
                foreach(ushort op in new ushort[]{69,70}){var denied=await Step("old-ui",op,[]);NoWrite(denied);if(!stream.Frames.Any(f=>f[0]==1&&BitConverter.ToUInt16(f,1)==op&&f.AsSpan(16).SequenceEqual(new byte[]{0,20,0})))throw new InvalidDataException("Original deselected settlement UI did not reject");}
                cases.Add(new{Variant=variant,EntrySeed=origin,Steps=steps,Killed=killed,Now=DateTimeOffset.UtcNow.ToUnixTimeMilliseconds()});
            }finally{Fault(false,variant==0);BoundarySql(sql,"DROP TABLE IF EXISTS card_boundary_attempts");Disconnect();stream.Dispose();}
        }
        Console.WriteLine("CSHARP_ORDINARY_SETTLEMENT_RECOVERY_SOURCE_PASS families=4 actual-kills=128 C46-role-world-SQL-stage=true C46-N35-after-EXP=true C70-repeat-frozen-owners=true C70-N261-cleared-viewer-buckets=true fresh-relog=true");return cases;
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
        for(int variant=0;variant<4;variant++){
            var fixture=NativeGameOracle.PreviewStore(connection,log,Path.Combine(output,$"ordinary-mastery-host-{variant}"));string sql=Environment.GetEnvironmentVariable("CN100_PREVIEW_CONNECTION")!;var seed=NativeOrdinaryThreeSettlementOracle.Seed(fixture.Store,prototype,variant==3?4:5);
            if(seed.Level!=100||AdventureMastery.Eligible(seed)!=(variant!=3))throw new InvalidDataException("Actual full-level role must match the intended branch eligibility");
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
                if(variant==3&&(op==39||op==46)){
                    var data=JsonSerializer.SerializeToElement(read.Invoke(fixture.Store,[seed.AccountId]));
                    if(after.GetProperty("Mastery").GetUInt64()!=0||after.GetProperty("LastMastery").GetUInt64()!=0||(data.TryGetProperty("MasteryByCharacter",out var totals)&&totals.ValueKind==JsonValueKind.Object&&totals.TryGetProperty(seed.Id.ToString(),out _)))throw new InvalidDataException("Original ineligible role must not receive a personal mastery ledger entry");
                    if(name=="kill"||name=="settle"){if(after.GetProperty("Extra").GetUInt64()<=before.GetProperty("Extra").GetUInt64()||after.GetProperty("Capsule").GetUInt64()<=before.GetProperty("Capsule").GetUInt64())throw new InvalidDataException("Original ineligible role must still credit capped team EXP and capsule");}
                    if(name.StartsWith("repeat-")&&(after.GetProperty("Extra").GetUInt64()!=before.GetProperty("Extra").GetUInt64()||after.GetProperty("Capsule").GetUInt64()!=before.GetProperty("Capsule").GetUInt64()||after.GetProperty("Revision").GetInt64()!=before.GetProperty("Revision").GetInt64()))throw new InvalidDataException("Original ineligible duplicate must not write");
                }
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
        Console.WriteLine("CSHARP_ORDINARY_MASTERY_HOST_SOURCE_PASS families=4 actual-kills=128 eligible100=true ineligible100-team-only=true saturated=true C39-world-fault=true C46-N37-send-fault=true source-cache-distinct=true emotion57-independent-reject-retry=true restart=true");return cases;
    }

    private static CharRow Level(CharStore store,CharRow row,int level){
        var root=JsonNode.Parse(row.StateJson)!.AsObject();root["level"]=level;root["exp"]=CharStore.TotalExpForLevel(level);
        return (CharRow?)typeof(CharStore).GetMethod("CommitCharacterState",Private,null,[typeof(CharRow),typeof(string),typeof(int)],null)!.Invoke(store,[row,root.ToJsonString(),level])??throw new InvalidDataException("Original source level fixture rejected");
    }
    private static byte[] DungeonRequest(uint dungeon,byte difficulty)=>BitConverter.GetBytes(dungeon).Append(difficulty).ToArray();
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
            await Invoke(16,DungeonRequest(dungeon,0));var after=Roster(sql,seed.AccountId).Single(r=>r.Id==seed.Id);
            if(before.Level!=(exhausted?minimum:minimum-1)||exhausted&&CharStore.GetFatigue(before)!=0||before!=after||Revision(sql)!=rev||session.Phase!="Town"||!stream.Seen.Any(f=>f[0]==1&&BitConverter.ToUInt16(f,1)==16&&f.AsSpan(16).SequenceEqual(new byte[]{0,20,0})))throw new InvalidDataException("Original minimum-level rejection changed authority");
            Console.WriteLine($"CSHARP_ORDINARY_DUNGEON{dungeon}_{(exhausted?"FATIGUE":"LOW")}_SOURCE_PASS level={before.Level} source-min={minimum} no-write=true");
            return new{EntrySeed=entrySeed,Select=select,Before=before,After=after,Frames=stream.Seen.Select(f=>f.ToArray()).ToArray(),NowTicks=now,Minimum=minimum,Exhausted=exhausted};
        }finally{session.Stream=null;typeof(GameServer).GetMethod("UnregisterOnline",Private)!.Invoke(game,[session]);}
    }
    private static async Task<object> ReadDungeonBase(string connection,FileLog log,string output,CharRow prototype,uint dungeon,int[] path,int expectedKills){
        var fixture=NativeGameOracle.PreviewStore(connection,log,Path.Combine(output,$"ordinary-dungeon-{dungeon}-native"));string sql=Environment.GetEnvironmentVariable("CN100_PREVIEW_CONNECTION")!;var seed=NativeOrdinaryThreeCardClaimOracle.Seed(fixture.Store,prototype,1);if(dungeon!=5)seed=Level(fixture.Store,seed,StoryEntry.ForSelection(null,dungeon)!.Level);
        bool gate32=dungeon is 190 or 191 or 192 or 193 or 194;
        bool district=gate32||dungeon is 101 or 102 or 103 or 104;
        uint districtTown=gate32?22u:14u, districtArea=gate32?1u:0u;
        uint gateQuest=gate32?3779u:3697u, nextQuest=gate32?3944u:3757u;
        uint autoQuest=gate32?13053u:13050u;
        long powerItem=gate32?10099829L:3341L;
        string districtName=gate32?"GATE32":"GATE19";
        if(district){
            // Source normal Gate19 admission at the chapter level.
            seed=Level(fixture.Store,seed,gate32?(dungeon>=193?86:85):(dungeon==104?83:82));
            var state=JsonNode.Parse(seed.StateJson)!.AsObject();
            state["completed_quests"]=JsonSerializer.SerializeToNode(new uint[]{gateQuest});
            state["accepted_quests"]=new JsonArray();
            state["last_public_town"]=JsonSerializer.SerializeToNode(new TownResume(districtTown,districtArea,gate32?929:600,gate32?258:250,5));
            seed=(CharRow?)typeof(CharStore).GetMethod("CommitCharacterState",Private,null,[typeof(CharRow),typeof(string),typeof(int)],null)!.Invoke(fixture.Store,[seed,state.ToJsonString(),seed.Level])??throw new InvalidDataException("Gate19 source lawful town fixture rejected");
        }
        var origin=new{SelectedId=seed.Id,Rows=Roster(sql,seed.AccountId),World=World(sql),Revision=Revision(sql),Mailbox=Document(fixture.Store),DocumentRevision=Revision(sql,true)};
        var game=new GameServer(fixture.Config,fixture.Store,log,new AuthPending());using var stream=new NativeOrdinaryThreeCardFlowOracle.CheckpointStream();
        var session=new GameSession{Authed=true,Account=seed.AccountId,Roster=fixture.Store.ListCharacters(seed.AccountId),Phase="Roster",Stream=stream,GamePort=10019,Perks=SoloPerks.Legacy,IsLoopback=true};
        async Task Invoke(string method,params object?[] args)=>await(Task)typeof(GameServer).GetMethod(method,Private)!.Invoke(game,args)!;
        JsonElement View()=>JsonSerializer.SerializeToElement(new{Physical=Roster(sql,seed.AccountId).Single(row=>row.Id==seed.Id),World=World(sql),Revision=Revision(sql),DocumentRevision=Revision(sql,true),Mailbox=Document(fixture.Store),Runtime=NativeRoomLoadingOracle.View(session),Cards=NativeOrdinaryThreeSettlementOracle.Cards(session)});
        async Task<JsonElement> Step(ushort op,byte[] body,string name){var before=View();stream.Reset();long now=DateTimeOffset.UtcNow.UtcTicks;await Invoke("DispatchAsync",stream,session,$"ordinary-dungeon-{dungeon}",op,body);return JsonSerializer.SerializeToElement(new{Name=name,Opcode=op,Body=body,Before=before,After=View(),Frames=stream.Seen.Select(f=>f.ToArray()).ToArray(),NowTicks=now});}
        var steps=new List<JsonElement>();var pickups=new List<object>();int killed=0;bool picked=false;var rooms=Packets.DungeonRooms(dungeon);
        var powerObjects=district?JsonSerializer.SerializeToElement((gate32?NativeOrdinaryCatalogOracle.MapGate32(dungeon):NativeOrdinaryCatalogOracle.MapGate19(dungeon))).GetProperty("PowerObjects").EnumerateArray().ToArray():Array.Empty<JsonElement>();
        var seenPower=new HashSet<(uint Map,uint Code)>();
        bool wrongPowerRoomChecked=false;
        byte[] PowerReport(uint code){
            byte[] report=new byte[70];BitConverter.GetBytes(code).CopyTo(report,0);
            report[4]=255;report[5]=255;report[37]=1;return report;
        }
        int powerAttempts=0,powerExhausted=0,powerHits=0,questBosses=0;
        var objectives=JsonSerializer.SerializeToElement(typeof(EpicQuests).GetProperty("Objectives",BindingFlags.Static|BindingFlags.NonPublic)!.GetValue(null)!);var clears=objectives.GetProperty("DungeonClears").Deserialize<EpicQuests.ClearDef[]>()!;
        var entryCandidates=clears.Where(clear=>Enumerable.Range(0,5).Any(difficulty=>clear.AppliesTo(dungeon,difficulty))&&QuestCatalog.IsAutoMission(clear.Quest)).Select(clear=>clear.Quest).Concat(objectives.GetProperty("AutoAccept").EnumerateArray().Where(auto=>auto.GetProperty("Dungeons").EnumerateArray().Any(d=>d.GetUInt32()==dungeon)).Select(auto=>auto.GetProperty("Quest").GetUInt32())).Distinct().ToArray();
        if(district){
            if(!entryCandidates.SequenceEqual(new uint[]{autoQuest}))
                throw new InvalidDataException("Gate19 source auto-entry mission catalog changed");
            var activities=new ActivityControl(Path.Combine(output,$"district-eligibility-{dungeon}"));
            var chapter=JsonNode.Parse(seed.StateJson)!.AsObject();
            chapter["completed_quests"]=JsonSerializer.SerializeToNode(new uint[]{gateQuest});
            foreach(var level in gate32?new[]{85,86,87}:new[]{81,84,85}){
                var offered=seed with{Level=level,StateJson=chapter.ToJsonString()};
                if(!EpicQuests.OnEntry(offered,dungeon,4,activities).SequenceEqual(new uint[]{autoQuest}))
                    throw new InvalidDataException("Original Gate19 eligible auto daily mission did not appear");
            }
            if(!EpicQuests.OnEntry(seed,dungeon,4,activities).SequenceEqual(new uint[]{autoQuest}))
                throw new InvalidDataException("Original Gate19 chapter base has no auto daily mission");
            chapter["completed_quests"]=JsonSerializer.SerializeToNode(new uint[]{gateQuest,nextQuest});
            var post=seed with{Level=gate32?87:85,StateJson=chapter.ToJsonString()};
            if(EpicQuests.OnEntry(post,dungeon,4,activities).Count!=0)
                throw new InvalidDataException("Original Gate19 post-chapter base still has automatic entry mission");
            Console.WriteLine($"CSHARP_{districtName}_AUTO_ENTRY_CHECK_PASS dungeon={dungeon} eligible={autoQuest} post-chapter-ineligible=true");
        }else if(entryCandidates.Length!=0)throw new InvalidDataException("Native ordinary scope requires no independent auto-entry missions");
        try{
            steps.Add(await Step(4,BitConverter.GetBytes(checked((ushort)session.Roster.FindIndex(r=>r.Id==seed.Id))),"select"));steps.Add(await Step(1715,[],"ready"));
            if(district){
                if(session.Phase!="Town"||session.Town!=38||session.Area!=1||!session.InLoginRoom)
                    throw new InvalidDataException($"Original lawful Gate19 expected login room, got {session.Phase} {session.Town}/{session.Area} InLoginRoom={session.InLoginRoom}");
                var departure=new byte[20];BitConverter.GetBytes(38u).CopyTo(departure,0);
                BitConverter.GetBytes((ushort)622).CopyTo(departure,5);
                BitConverter.GetBytes((ushort)196).CopyTo(departure,7);departure[9]=5;
                steps.Add(await Step(36,departure,"gate19-login-departure"));
                if(session.Phase!="Town"||session.Town!=districtTown||session.Area!=districtArea)
                    throw new InvalidDataException($"Original lawful Gate19 stored town resume failed at {session.Phase} {session.Town}/{session.Area} xy={session.X},{session.Y}");
            }else{session.Phase="Town";session.Town=38;session.Area=1;session.X=450;session.Y=234;session.Dir=5;}
            var denied=await Step(16,DungeonRequest(dungeon,0),"wrong-entrance");steps.Add(denied);if(session.Phase!="Town"||denied.GetProperty("Before").GetProperty("Revision").GetInt64()!=denied.GetProperty("After").GetProperty("Revision").GetInt64())throw new InvalidDataException("Original dungeon5 wrong entrance changed authority");
            if(district){
                steps.Add(await Step(36,[(byte)districtTown,0,0,0,2,44,1,250,0,5],"gate19-entrance"));
                if(session.Phase!="Town"||session.Town!=districtTown||session.Area!=2||session.X!=300||session.Y!=250)
                    throw new InvalidDataException("Original lawful Gate19 C36 movement failed");
            }else{session.Area=2;session.X=300;session.Y=250;}
            int faultAttempts=0,pickupFaultAttempts=0,cardFaultAttempts=0,paidFaultAttempts=0;
            if(dungeon is 9 or 1000 || district){for(int repeat=0;repeat<2;repeat++){var selector=await Step(15,[],"selector-no-run");steps.Add(selector);if(session.Phase!="Town"||session.DungeonEnteredAt!=default||selector.GetProperty("Before").GetProperty("Revision").GetInt64()!=selector.GetProperty("After").GetProperty("Revision").GetInt64())throw new InvalidDataException("Original selection page must not create a run");}}
            if(dungeon>=6){
                BoundaryFault(sql,false);BoundarySql(sql,"DROP TABLE IF EXISTS card_boundary_attempts");BoundarySql(sql,"CREATE TABLE card_boundary_attempts(marker INT NOT NULL) ENGINE=MyISAM");
                try{BoundaryFault(sql,true);var failed=await Step(16,DungeonRequest(dungeon,4),"entry-sql-rejected");steps.Add(failed);faultAttempts=Attempts(sql);if(faultAttempts!=1||session.Phase!="Town"||failed.GetProperty("Before").GetProperty("Revision").GetInt64()!=failed.GetProperty("After").GetProperty("Revision").GetInt64())throw new InvalidDataException("Original dungeon6 failed entry did not preserve SQL assets");}
                finally{BoundaryFault(sql,false);BoundarySql(sql,"DROP TABLE IF EXISTS card_boundary_attempts");}
            }
            steps.Add(await Step(16,DungeonRequest(dungeon,4),district?"entry-selected-difficulty":"entry-fixed-normal"));
            async Task SilentStep(ushort op,byte[] body,string name){var before=session.DungeonEnteredAt;var runtime=NativeRoomLoadingOracle.View(session);var check=await Step(op,body,name);steps.Add(check);if(check.GetProperty("Frames").GetArrayLength()!=0||session.DungeonEnteredAt!=before||check.GetProperty("Before").GetProperty("Revision").GetInt64()!=check.GetProperty("After").GetProperty("Revision").GetInt64()||JsonSerializer.Serialize(runtime)!=JsonSerializer.Serialize(NativeRoomLoadingOracle.View(session)))throw new InvalidDataException($"Original wrong phase/stale request changed authority: {name}");}
            if(dungeon is 9 or 1000 || district){
                await SilentStep(16,DungeonRequest(dungeon,4),"repeat-entry-loading");
                var knownEnemy=rooms.SelectMany(map=>Packets.BaseRoomMonsters(map)).First();
                await SilentStep(39,BitConverter.GetBytes((uint)knownEnemy.Item1),"kill-before-ready");
            }
            if(district)await SilentStep(39,PowerReport(powerObjects.First().GetProperty("Code").GetUInt32()),"power-before-ready");
            steps.Add(await Step(37,[],"load"));
            if(dungeon is 9 or 1000 || district)await SilentStep(16,DungeonRequest(dungeon,0),"repeat-entry-dungeon");
            if(session.DungeonId!=dungeon||session.ActiveDungeonRoute!=null||(district?!session.AcceptedQuests.SequenceEqual(new uint[]{autoQuest}):session.AcceptedQuests.Count!=0)||session.Phase!="Dungeon"||session.DungeonDifficulty!=(district?4:0))throw new InvalidDataException("Original ordinary base admission rejected");
            bool staleActorChecked=false,earlyDoorChecked=false;
            for(int pathIndex=0;pathIndex<path.Length;pathIndex++){
                int index=path[pathIndex];
                uint map=rooms[index];
                if(session.MapId!=map){
                    uint previousMap=session.MapId;
                    Packets.TryOrdinaryRoomCoordinates(dungeon,index,map,out var x,out var y);
                    steps.Add(await Step(45,[x,y],"move"));steps.Add(await Step(37,[],"load"));
                    if(session.MapId!=map||session.Phase!="Dungeon")throw new InvalidDataException("Original ordinary move rejected");
                    if((dungeon is 9 or 1000 || district)&&!staleActorChecked){
                        var currentIds=Packets.BaseRoomMonsters(map).Select(actor=>actor.Item1).ToHashSet();
                        var stale=Packets.BaseRoomMonsters(previousMap).FirstOrDefault(actor=>!currentIds.Contains(actor.Item1));
                        if(stale.Item1!=0){
                            await SilentStep(39,BitConverter.GetBytes((uint)stale.Item1),"stale-old-room-kill");
                            staleActorChecked=true;
                        }
                    }
                }
                // Original dungeon 190 genuinely begins in an empty room.
                // Test the uncleared door only once a real enemy room exists.
                if(!earlyDoorChecked&&Packets.BaseRoomMonsters(map).Any()&&pathIndex+1<path.Length){
                    int nextIndex=path[pathIndex+1];
                    Packets.TryOrdinaryRoomCoordinates(dungeon,nextIndex,rooms[nextIndex],out var x1,out var y1);
                    var early=await Step(45,[x1,y1],"uncleared-door-denied");steps.Add(early);
                    if(session.MapId!=map)throw new InvalidDataException("Original ordinary admitted uncleared exit");
                    earlyDoorChecked=true;
                }
                if(district&&!wrongPowerRoomChecked){
                    var stalePower=seenPower.FirstOrDefault(old=>old.Map!=map&&!powerObjects.Any(row=>row.GetProperty("Map").GetUInt32()==map&&row.GetProperty("Code").GetUInt32()==old.Code));
                    if(stalePower.Code!=0){
                        await SilentStep(39,PowerReport(stalePower.Code),"power-wrong-room");
                        wrongPowerRoomChecked=true;
                    }
                }
                if(district)foreach(var power in powerObjects.Where(row=>row.GetProperty("Map").GetUInt32()==map)){
                    uint code=power.GetProperty("Code").GetUInt32();
                    int total=power.GetProperty("Count").GetInt32();
                    byte[] report=PowerReport(code);
                    if(seenPower.Add((map,code)))for(int attempt=1;attempt<=total;attempt++){
                        var step=await Step(39,report,"power-attempt");steps.Add(step);powerAttempts++;
                        if(session.DestroyedQuestObjects.GetValueOrDefault((map,code))!=attempt)
                            throw new InvalidDataException("Original power object attempt was not consumed");
                        long Count(JsonElement value)=>CharStore.GetInventory(value.GetProperty("Physical").Deserialize<CharRow>()!).Where(item=>item.ItemId==powerItem).Sum(item=>(long)item.Count);
                        long delta=Count(step.GetProperty("After"))-Count(step.GetProperty("Before"));
                        if(delta is <0 or >1)throw new InvalidDataException("Original power object grant was not conserved");
                        if(delta==1){
                            powerHits++;
                            var saved=step.GetProperty("After").GetProperty("Physical").Deserialize<CharRow>()!;
                            if(JsonNode.Parse(saved.StateJson)?["dungeon_reward_receipts"]?[$"power:{session.DungeonEnteredAt.UtcTicks}:{map}:{code}:{attempt}"]?.GetValue<bool>()!=true)
                                throw new InvalidDataException("Original power object receipt missing");
                        }
                    }
                    var exhausted=await Step(39,report,"power-exhausted");steps.Add(exhausted);powerExhausted++;
                    if(session.DestroyedQuestObjects.GetValueOrDefault((map,code))!=total ||
                       exhausted.GetProperty("Frames").GetArrayLength()!=0 ||
                       exhausted.GetProperty("Before").GetProperty("Revision").GetInt64()!=exhausted.GetProperty("After").GetProperty("Revision").GetInt64())
                        throw new InvalidDataException("Original power object budget reset or produced an extra result");
                }
                foreach(var actor in Packets.BaseRoomMonsters(map)){
                    if(session.KilledByMap.TryGetValue(map,out var dead)&&dead.Contains(actor.Item1))continue;
                    var prior=session.GroundDrops.Keys.ToHashSet();var kill=await Step(39,BitConverter.GetBytes((uint)actor.Item1),"kill");steps.Add(kill);killed++;
                    if(district){
                        if(actor.Item4==3)questBosses++;
                        var saved=kill.GetProperty("After").GetProperty("Physical").Deserialize<CharRow>()!;
                        var progress=JsonNode.Parse(saved.StateJson)?["epic_hunt_counts"]?[autoQuest.ToString()]?.AsArray()??throw new InvalidDataException("Original Gate19 hunt counters missing");
                        if(progress[0]?.GetValue<int>()!=killed||progress[1]?.GetValue<int>()!=questBosses)
                            throw new InvalidDataException("Original Gate19 kill progress drift");
                        var ops=stream.Seen.Select(frame=>(frame[0],BitConverter.ToUInt16(frame,1))).ToList();
                        if(ops.IndexOf((0,561))<0||ops.IndexOf((0,561))>ops.IndexOf((0,38)))
                            throw new InvalidDataException("Original Gate19 hunt publication order drift");
                    }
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
            if(!earlyDoorChecked||((dungeon is 9 or 1000 || district)&&!staleActorChecked))throw new InvalidDataException("Original ordinary guard coverage missing");
            if(killed!=expectedKills||!session.SettlementStarted||session.SettlementPublished||!picked)throw new InvalidDataException("Original dungeon5 requires full eight-room clear and observed pickup");
            steps.Add(await Step(46,[],"clear"));steps.Add(await Step(46,[],"repeat-clear"));steps.Add(await Step(69,[],"scroll"));steps.Add(await Step(70,[],"card-layout"));
            var reward=new{FreeItem=session.CardEquipment,FreeGold=session.CardRound!.Gold[0]};
            if(dungeon==8){
                BoundaryFault(sql,false);BoundarySql(sql,"DROP TABLE IF EXISTS card_boundary_attempts");BoundarySql(sql,"CREATE TABLE card_boundary_attempts(marker INT NOT NULL) ENGINE=MyISAM");
                try{BoundaryFault(sql,true);var failed=await Step(71,[0],"free-card-sql-rejected");steps.Add(failed);cardFaultAttempts=Attempts(sql);if(cardFaultAttempts!=1||session.FreeCardClaimed||session.FreeCardIndex>=0||failed.GetProperty("Before").GetProperty("Revision").GetInt64()!=failed.GetProperty("After").GetProperty("Revision").GetInt64()||!stream.Seen.Any(f=>f[0]==1&&BitConverter.ToUInt16(f,1)==71&&f.AsSpan(16).SequenceEqual((byte[])typeof(GameServer).GetMethod("CardRejection",BindingFlags.Static|BindingFlags.NonPublic)!.Invoke(null,[(byte)22])!))||session.CardEquipment!=reward.FreeItem||session.CardRound!.Gold[0]!=reward.FreeGold||failed.GetProperty("Before").GetProperty("Physical").GetRawText()!=failed.GetProperty("After").GetProperty("Physical").GetRawText()||failed.GetProperty("Before").GetProperty("DocumentRevision").GetInt64()!=failed.GetProperty("After").GetProperty("DocumentRevision").GetInt64())throw new InvalidDataException("Original manual card SQL refusal must retain frozen reward and not write assets");}
                finally{BoundaryFault(sql,false);BoundarySql(sql,"DROP TABLE IF EXISTS card_boundary_attempts");}
            }
            steps.Add(await Step(71,[0],"free-card"));steps.Add(await Step(71,[0],"repeat-card"));
            if(dungeon is 9 or 1000){
                BoundaryFault(sql,false);BoundarySql(sql,"DROP TABLE IF EXISTS card_boundary_attempts");BoundarySql(sql,"CREATE TABLE card_boundary_attempts(marker INT NOT NULL) ENGINE=MyISAM");
                var paid=session.CardRound!.PaidRewards[0];
                try{BoundaryFault(sql,true);var failed=await Step(71,[1,1],"paid-card-sql-rejected");steps.Add(failed);paidFaultAttempts=Attempts(sql);if(paidFaultAttempts!=1||session.PaidCardRevealed||session.PaidCardIndex>=0||session.CardRound.PaidRewards[0]!=paid||failed.GetProperty("Before").GetProperty("Revision").GetInt64()!=failed.GetProperty("After").GetProperty("Revision").GetInt64()||!stream.Seen.Any(f=>f[0]==1&&BitConverter.ToUInt16(f,1)==71&&f.AsSpan(16).SequenceEqual((byte[])typeof(GameServer).GetMethod("CardRejection",BindingFlags.Static|BindingFlags.NonPublic)!.Invoke(null,[(byte)22])!)))throw new InvalidDataException("Original paid card SQL refusal must retain reward and not debit wallet");}
                finally{BoundaryFault(sql,false);BoundarySql(sql,"DROP TABLE IF EXISTS card_boundary_attempts");}
                var granted=await Step(71,[1,1],"paid-card");steps.Add(granted);var paidBefore=granted.GetProperty("Before").GetProperty("Physical").Deserialize<CharRow>()!;var paidAfter=granted.GetProperty("After").GetProperty("Physical").Deserialize<CharRow>()!;if(CharStore.GetGold(paidBefore)-CharStore.GetGold(paidAfter)!=SettlementCardRound.PaidCost||CharStore.GetInventory(paidAfter).Where(i=>i.ItemId==paid).Sum(i=>(long)i.Count)-CharStore.GetInventory(paidBefore).Where(i=>i.ItemId==paid).Sum(i=>(long)i.Count)!=1||JsonNode.Parse(paidAfter.StateJson)?["dungeon_reward_receipts"]?[$"paid-card:{session.DungeonEnteredAt.UtcTicks}"]?.GetValue<bool>()!=true)throw new InvalidDataException("Original paid card cost/reward/receipt mismatch");var replay=await Step(71,[1,1],"repeat-paid-card");steps.Add(replay);
                if(!session.PaidCardRevealed||session.PaidCardIndex!=1||replay.GetProperty("Before").GetProperty("Revision").GetInt64()!=replay.GetProperty("After").GetProperty("Revision").GetInt64())throw new InvalidDataException("Original paid card repeat did not retain authority");
            }
            steps.Add(await Step(42,[],"exit"));
            if(session.Phase!="Town"||session.Town!=(district?districtTown:38u)||session.Area!=2||session.X!=300||session.Y!=250)throw new InvalidDataException("Original dungeon5 did not restore entry position");
            if(dungeon==1000){
                var before=fixture.Store.FindCharacter(seed.Id)!;
                session.Stream=null;typeof(GameServer).GetMethod("UnregisterOnline",Private)!.Invoke(game,[session]);
                game=new GameServer(fixture.Config,fixture.Store,log,new AuthPending());
                session=new GameSession{Authed=true,Account=seed.AccountId,Roster=fixture.Store.ListCharacters(seed.AccountId),Phase="Roster",Stream=stream,GamePort=10019,Perks=SoloPerks.Legacy,IsLoopback=true};
                var relog=await Step(4,BitConverter.GetBytes(checked((ushort)session.Roster.FindIndex(r=>r.Id==seed.Id))),"restart-select");steps.Add(relog);
                var after=fixture.Store.FindCharacter(seed.Id)!;
                if(CharStore.GetGold(before)!=CharStore.GetGold(after)||CharStore.GetFatigue(before)!=CharStore.GetFatigue(after)||CharStore.GetExp(before)!=CharStore.GetExp(after)||!CharStore.GetInventory(before).SequenceEqual(CharStore.GetInventory(after))||session.Selected?.Id!=seed.Id)throw new InvalidDataException("Original map1000 restart did not retain assets");
                Console.WriteLine("CSHARP_ORDINARY_DUNGEON1000_RELOG_SOURCE_PASS assets-preserved=true");
            }
            if(district){
                if(powerAttempts!=(dungeon switch{101=>5,102 or 103=>23,104=>44,190=>15,191=>14,192=>12,193 or 194=>11,_=>0})||powerExhausted<=0||questBosses!=1||!wrongPowerRoomChecked)throw new InvalidDataException("Original Gate19 power coverage missing");
                Console.WriteLine($"CSHARP_{districtName}_HUNT_SOURCE_PASS dungeon={dungeon} kills={killed} boss=1 auto-quest={autoQuest}");
                Console.WriteLine($"CSHARP_{districtName}_POWER_SOURCE_PASS dungeon={dungeon} attempts={powerAttempts} exhausted={powerExhausted} observed-hits={powerHits}");
            }
            Console.WriteLine($"CSHARP_ORDINARY_DUNGEON{dungeon}_TCP_SOURCE_PASS kills={killed} rooms={rooms.Length} actual-pickups={pickups.Count} clear=true repeated=true exit-original-position=true entry-sql-fault-attempts={faultAttempts} pickup-sql-fault-attempts={pickupFaultAttempts} card-sql-fault-attempts={cardFaultAttempts} paid-sql-fault-attempts={paidFaultAttempts}");
            return new{EntrySeed=origin,Commands=steps,Pickups=pickups,Rewards=reward,KillerCommands=killed,EntryFaultAttempts=faultAttempts,PickupFaultAttempts=pickupFaultAttempts,CardFaultAttempts=cardFaultAttempts,PaidFaultAttempts=paidFaultAttempts,PowerAttempts=powerAttempts,PowerExhausted=powerExhausted,PowerHits=powerHits,LootTapes=dungeon>=8?NativeOrdinaryThreeCombatOracle.BaseLootTapes(dungeon):null,OnEntryCandidates=entryCandidates,Directory=NativeOrdinaryCatalogOracle.Directory(),Metadata=dungeon switch{5=>NativeOrdinaryCatalogOracle.MapFive(),6=>NativeOrdinaryCatalogOracle.MapSix(),7=>NativeOrdinaryCatalogOracle.MapSeven(),8=>NativeOrdinaryCatalogOracle.MapEight(),9=>NativeOrdinaryCatalogOracle.MapNine(),1000=>NativeOrdinaryCatalogOracle.MapThousand(),101 or 102 or 103 or 104=>NativeOrdinaryCatalogOracle.MapGate19(dungeon),190 or 191 or 192 or 193 or 194=>NativeOrdinaryCatalogOracle.MapGate32(dungeon),_=>throw new InvalidDataException("Unimplemented source fixture")}};
        }finally{session.Stream=null;typeof(GameServer).GetMethod("UnregisterOnline",Private)!.Invoke(game,[session]);}
    }
}
