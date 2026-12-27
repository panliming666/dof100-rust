using System.Reflection;
using System.Text.Json;
using System.Text.Json.Nodes;
using FreshRoot;
using MySqlConnector;

internal static class NativeOrdinaryThreeSettlementOracle
{
    private const BindingFlags StaticPrivate=BindingFlags.Static|BindingFlags.NonPublic;
    private const BindingFlags Private=BindingFlags.Instance|BindingFlags.NonPublic;
    internal const int Count=16;
    internal static object Metadata()=>Metadata(new CharRow(1,"ordinary_settlement_metadata",0,"settlement",1,0,CharStore.NewState(0,1,0)));
    internal static object Metadata(CharRow prototype){
        var source=typeof(DungeonRewards);
        var original=((Lazy<DungeonRewards.Gear[]>)source.GetField("CardGear",StaticPrivate)!.GetValue(null)!).Value;
        // Use the compiler-emitted original static local predicate rather than
        // duplicating the source's exclusion list in the metadata generator.
        var excluded=source.GetMethods(StaticPrivate).Single(m=>m.Name.Contains("g__Excluded",StringComparison.Ordinal)&&m.ReturnType==typeof(bool)&&m.GetParameters() is [{ParameterType:var p}]&&p==typeof(long));
        bool Excluded(long item)=>(bool)excluded.Invoke(null,[item])!;
        var usable=original.Where(g=>!Excluded(g.Id)).ToArray();
        var pools=Enumerable.Range(1,100).Select(level=>{var all=usable.Where(g=>g.Level<=level).ToArray();int top=all.Max(g=>g.Level);return new{Level=level,Top=top,Items=all.Where(g=>g.Level>=top-5).Select(g=>g.Id).ToArray()};}).ToArray();
        var basis=typeof(GameServer).GetMethod("OrdinaryClearBasis",StaticPrivate)!;
        var clear=Enumerable.Range(0,5).Select(difficulty=>{var s=new GameSession{DungeonId=3,DungeonDifficulty=(byte) difficulty};uint value=(uint)basis.Invoke(null,[s])!;return new{Difficulty=difficulty,Base=Packets.ClearExpFor(3,1,difficulty),Basis=value,Adventure=Enumerable.Range(0,101).Select(level=>new{Level=level,Experience=AdventureRules.ClearReward(value,level)}).ToArray()};}).ToArray();
        var rewards=new List<object>();foreach(int level in new[]{1,5,10,17,69,99,100}){var selected=prototype with{Level=level,StateJson=CharStore.NewState(prototype.Job,level,0)};var s=new GameSession{Selected=selected,DungeonId=3,MapId=58553,Phase="Dungeon",SettlementStarted=true,CardEquipment=checked((uint)pools.Single(p=>p.Level==level).Items[0])};for(int sample=0;sample<4;sample++){var round=new SettlementCardRound([s]);rewards.Add(new{Level=level,Sample=sample,Free=round.Rewards[0],Paid=round.PaidRewards[0],Gold=round.Gold[0]});}}
        var row=new GameSession{DungeonId=3,MapId=58553};
        uint free=checked((uint)pools[0].Items[0]);uint paid=checked((uint)pools[9].Items[0]);
        var play=Packets.PlayResult(7,123456,99,[7]);var reward=Packets.ClearReward(1234,free,0,new Dictionary<int,uint>{{0,free}},null,new Dictionary<int,uint>{{0,222}},new Dictionary<int,uint>{{0,paid}},4000);
        return new{Schema=1,SourceCommit="68d38fbd5e2a26e6cbef6a500325a27299ddac1f",Dungeon=3,BossMap=58553,IsOrdinaryStory=(bool)typeof(GameServer).GetMethod("IsOrdinaryStory",StaticPrivate)!.Invoke(null,[row])!,NoOrdinaryCard=(bool)typeof(GameServer).GetMethod("NoOrdinaryCard",StaticPrivate)!.Invoke(null,[row])!,NoPaidCard=(bool)typeof(GameServer).GetMethod("NoPaidCard",StaticPrivate)!.Invoke(null,[row])!,CardGear=original,Excluded=original.Where(g=>Excluded(g.Id)).Select(g=>g.Id).ToArray(),CardPools=pools,Clear=clear,RoundSamples=rewards,Packets=new{PlayResult=play,ClearReward=reward,Free=free,Paid=paid,Experience=1234,Gold=222,Cost=4000},LegacyPerks=SoloPerks.Legacy};
    }
    private static JsonElement World(string connection){using var db=new MySqlConnection(connection);db.Open();using var cmd=new MySqlCommand("SELECT globals_json FROM cn100_world WHERE singleton=1",db);return JsonSerializer.Deserialize<JsonElement>((string)cmd.ExecuteScalar()!);}
    private static long Revision(string connection){using var db=new MySqlConnection(connection);db.Open();using var cmd=new MySqlCommand("SELECT revision FROM cn100_world WHERE singleton=1",db);return Convert.ToInt64(cmd.ExecuteScalar());}
    private static CharRow Physical(string connection,int id){using var db=new MySqlConnection(connection);db.Open();using var cmd=new MySqlCommand("SELECT snapshot_json FROM cn100_characters WHERE character_id=@id",db);cmd.Parameters.AddWithValue("id",id);return JsonSerializer.Deserialize<CharRow>((string)cmd.ExecuteScalar()!)!;}
    private static JsonElement? Mailbox(CharStore store){var data=store.ReadNativeDocument("auction-mailbox");return data==null?null:JsonSerializer.Deserialize<JsonElement>(data);}
    private static async Task<byte[][]> Frames(MemoryStream stream){stream.Position=0;var frames=new List<byte[]>();while(stream.Position<stream.Length)frames.Add(await Wire.ReadServerFrameAsync(stream,CancellationToken.None));return frames.ToArray();}
    private static void Fault(string connection,bool add){using var db=new MySqlConnection(connection);db.Open();using var cmd=new MySqlCommand(add?"CREATE TRIGGER ordinary_settlement_world_fault BEFORE UPDATE ON cn100_world FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='ordinary settlement partial-save proof'":"DROP TRIGGER IF EXISTS ordinary_settlement_world_fault",db);cmd.ExecuteNonQuery();}
    internal static object Cards(GameSession s){
        var round=s.CardRound;
        // Freeze at the command checkpoint: later C71 mutates the same round
        // dictionaries, while the complete oracle document is serialized last.
        return JsonSerializer.SerializeToElement(new{s.CardEquipment,s.FreeCardIndex,s.FreeCardClaimed,s.PaidCardIndex,s.PaidCardRevealed,s.CardScrollReady,s.CardLayoutReady,AutoCardDueTicks=s.AutoCardDue.UtcTicks,Round=round==null?null:new{Members=round.Members.Select(m=>m.Selected?.Id??0).ToArray(),round.Rewards,round.Gold,round.PaidRewards,round.FreeOwners,round.PaidOwners,PublishedFree=round.PublishedFree.ToDictionary(p=>p.Key.Selected?.Id??0,p=>p.Value.Order().ToArray()),PublishedPaid=round.PublishedPaid.ToDictionary(p=>p.Key.Selected?.Id??0,p=>p.Value.Order().ToArray()),DeadlineTicks=round.Deadline.UtcTicks,round.DaybreakCounts,round.HopeCounts,FieldCardMail=round.FieldCardMail.Order().ToArray(),PublishedRaidLoot=round.PublishedRaidLoot.Order().ToArray()}});
    }
    internal static CharRow Seed(CharStore store,CharRow prototype,int variant){if(variant is <0 or >=Count)throw new ArgumentOutOfRangeException(nameof(variant));return NativeOrdinaryThreeCombatOracle.Seed(store,prototype,variant);}
    internal static async Task<object> ReadUi(string connection,FileLog log,string output,CharRow prototype){
        var fixture=NativeGameOracle.PreviewStore(connection,log,Path.Combine(output,"ordinary-three-card-ui-preview"));var seed=Seed(fixture.Store,prototype,6);string sql=Environment.GetEnvironmentVariable("CN100_PREVIEW_CONNECTION")!;var game=new GameServer(fixture.Config,fixture.Store,log,new AuthPending());using var stream=new MemoryStream();var s=new GameSession{Authed=true,Account=seed.AccountId,Roster=fixture.Store.ListCharacters(seed.AccountId),Phase="Roster",Stream=stream,GamePort=10019,Perks=SoloPerks.Legacy,IsLoopback=true};var dispatch=typeof(GameServer).GetMethod("DispatchAsync",Private)!;var core=typeof(GameServer).GetMethod("DispatchCoreAsync",Private)!;var unregister=typeof(GameServer).GetMethod("UnregisterOnline",Private)!;var current=typeof(GameServer).GetMethod("CurrentPlayer",Private)!;var cases=new List<object>();
        async Task Call(ushort op,byte[] body){stream.SetLength(0);stream.Position=0;await(Task)dispatch.Invoke(game,[stream,s,"ordinary-three-card-ui-setup",op,body])!;}
        try{
            await Call(4,BitConverter.GetBytes(checked((ushort)s.Roster.FindIndex(r=>r.Id==seed.Id))));s.Phase="Town";s.Town=38;s.Area=2;s.X=300;s.Y=250;s.Dir=5;await Call(16,[3,0,0,0,0]);await Call(37,[]);var baseline=s.Selected!;
            for(int variant=0;variant<20;variant++){
                ushort op=variant<4?(ushort)69:(ushort)70;byte[] body=variant is 1 or 5?[0]:[];
                s.Selected=baseline;s.Phase="Dungeon";s.SettlementStarted=s.SettlementPublished=true;s.FreeCardClaimed=s.PaidCardRevealed=false;s.FreeCardIndex=s.PaidCardIndex=-1;s.CardLayoutReady=false;s.CardScrollReady=op==70;s.AutoCardDue=default;s.CardEquipment=DungeonRewards.Card(baseline.Level);s.CardRound=new SettlementCardRound([s]);
                if(variant is 2 or 6)s.Phase="Town";if(variant is 3 or 7)s.SettlementPublished=false;if(variant==4)s.CardScrollReady=false;if(variant==9)s.CardRound.Deadline=DateTimeOffset.UtcNow.AddSeconds(-10);
                if(variant is 10 or 12 or 15){s.FreeCardIndex=variant==15?3:0;s.FreeCardClaimed=true;s.CardRound.FreeOwners[s.FreeCardIndex]=0;}
                if(variant is 11 or 12){s.PaidCardIndex=1;s.PaidCardRevealed=true;s.CardRound.PaidOwners[1]=0;}
                if(variant==12){s.CardRound.PublishedFree[s]=new(){0};s.CardRound.PublishedPaid[s]=new(){1};}
                if(variant==13){var state=JsonNode.Parse(baseline.StateJson)!.AsObject();state["fatigue"]=0;state["fatigue_day"]=CharStore.FatigueDay(DateTimeOffset.UtcNow);s.Selected=baseline with{StateJson=state.ToJsonString()};}
                if(variant==14){s.CardLayoutReady=true;s.CardRound.Deadline=DateTimeOffset.UtcNow.AddMinutes(1);s.AutoCardDue=s.CardRound.Deadline;}
                if(variant is 16 or 17){s.CardRound.FreeOwners[0]=0;s.CardRound.PublishedFree[s]=new(){0};if(variant==17)s.CardRound.PublishedFree[new GameSession{Selected=baseline with{Id=99}}]=new(){0};}
                if(variant==18){s.CardRound=null;s.CardEquipment=0;}if(variant==19)unregister.Invoke(game,[s]);
                var row=s.Selected!;var physical=Physical(sql,seed.Id);var world=World(sql);long revision=Revision(sql);var before=NativeRoomLoadingOracle.View(s);var cards=Cards(s);int fatigue=CharStore.GetFatigue(row);bool owner=(bool)current.Invoke(game,[s])!;long now=DateTimeOffset.UtcNow.UtcTicks;
                stream.SetLength(0);stream.Position=0;var args=new object?[core.GetParameters().Length];args[0]=stream;args[1]=s;args[2]="ordinary-three-card-ui-core";args[3]=op;args[4]=body;await(Task)core.Invoke(game,args)!;long after=DateTimeOffset.UtcNow.UtcTicks;
                cases.Add(new{Name=$"ordinary3-card-ui-{variant}",Variant=variant,Opcode=op,Body=body,Row=row,PhysicalBeforeRow=physical,PhysicalAfterRow=Physical(sql,seed.Id),BeforeWorld=world,AfterWorld=World(sql),RevisionBefore=revision,RevisionAfter=Revision(sql),BeforeRuntime=before,AfterRuntime=NativeRoomLoadingOracle.View(s),CardsBefore=cards,CardsAfter=Cards(s),NowTicks=now,ClockAfterTicks=after,CurrentOwner=owner,RemainingFatigue=fatigue,GmPanelRates.FreeFatigue,Frames=await Frames(stream)});
            }
        }finally{s.Stream=null;unregister.Invoke(game,[s]);}
        Console.WriteLine($"CSHARP_ORDINARY3_CARD_UI_SOURCE_PASS cases={cases.Count} readonly-world=true scroll=69 layout=70 owner-published=actual deadline=source");return new{Metadata=Metadata(prototype),Cases=cases};
    }
    internal static async Task<object> Read(string connection,FileLog log,string output,CharRow prototype){
        var cases=new List<object>();var dispatch=typeof(GameServer).GetMethod("DispatchAsync",Private)!;var core=typeof(GameServer).GetMethod("DispatchCoreAsync",Private)!;var unregister=typeof(GameServer).GetMethod("UnregisterOnline",Private)!;var commit=typeof(CharStore).GetMethod("CommitCharacterState",Private,null,[typeof(CharRow),typeof(string)],null)!;
        for(int variant=0;variant<Count;variant++){
            var fixture=NativeGameOracle.PreviewStore(connection,log,Path.Combine(output,"ordinary-three-settlement-preview"));var seed=Seed(fixture.Store,prototype,variant);string sql=Environment.GetEnvironmentVariable("CN100_PREVIEW_CONNECTION")!;var game=new GameServer(fixture.Config,fixture.Store,log,new AuthPending());using var stream=new MemoryStream();var s=new GameSession{Authed=true,Account=seed.AccountId,Roster=fixture.Store.ListCharacters(seed.AccountId),Phase="Roster",Stream=stream,GamePort=10019,Perks=SoloPerks.Legacy,IsLoopback=true};
            async Task<byte[][]> Call(ushort op,byte[] body){stream.SetLength(0);stream.Position=0;await(Task)dispatch.Invoke(game,[stream,s,"ordinary-three-settlement-source",op,body])!;return await Frames(stream);}
            async Task<object> Step(ushort op,byte[] body,string name){var row=s.Selected!;var physical=Physical(sql,seed.Id);var world=World(sql);long revision=Revision(sql);var runtime=NativeRoomLoadingOracle.View(s);var cards=Cards(s);var mailbox=Mailbox(fixture.Store);var at=DateTimeOffset.UtcNow;
                var inputs=new{ActivitiesMasterEnabled=game.Activities.Read().MasterEnabled,GuildPresent=fixture.Store.GuildFor(row,at)!=null,GuildSolo=GuildCN.Solo,AdventureLevel=s.Adventure.Level,s.Perks.HasRewardGrade,s.Perks.BlackDiamond,Fruit=SummerFruit.HasClearElixir(row,at),Assault=(bool)typeof(GameServer).GetMethod("AssaultPotionActive",Private)!.Invoke(game,[s])!,Joann=(bool)typeof(GameServer).GetMethod("JoannBonus",StaticPrivate)!.Invoke(null,[s,Packets.ExperienceDungeonLevel(s.DungeonId)])!,OpalActive=(bool)typeof(GameServer).GetMethod("OpalExp",Private)!.Invoke(game,[s])!,CurrentOwner=(bool)typeof(GameServer).GetMethod("CurrentPlayer",Private)!.Invoke(game,[s])!,RemainingFatigue=CharStore.GetFatigue(row),FatigueLimit=CharStore.GetFatigueLimit(row)};
                var clock=DateTimeOffset.UtcNow;stream.SetLength(0);stream.Position=0;string? error=null;try{var args=new object?[core.GetParameters().Length];args[0]=stream;args[1]=s;args[2]="ordinary-three-settlement-core";args[3]=op;args[4]=body;await(Task)core.Invoke(game,args)!;}catch(Exception e){error=e.GetBaseException().GetType().FullName;}var after=DateTimeOffset.UtcNow;
                return new{Name=name,Opcode=op,Body=body,NowMilliseconds=clock.ToUnixTimeMilliseconds(),ClockAfterMilliseconds=after.ToUnixTimeMilliseconds(),NowTicks=clock.UtcTicks,ClockAfterTicks=after.UtcTicks,Inputs=inputs,Row=row,PhysicalBeforeRow=physical,PhysicalAfterRow=Physical(sql,seed.Id),SelectedAfter=s.Selected,BeforeWorld=world,AfterWorld=World(sql),RevisionBefore=revision,RevisionAfter=Revision(sql),BeforeRuntime=runtime,AfterRuntime=NativeRoomLoadingOracle.View(s),CardsBefore=cards,CardsAfter=Cards(s),MailboxBefore=mailbox,MailboxAfter=Mailbox(fixture.Store),Exception=error,MasteryAfter=s.LastMasteryExperience,Frames=await Frames(stream)};
            }
            try{
                await Call(4,BitConverter.GetBytes(checked((ushort)s.Roster.FindIndex(r=>r.Id==seed.Id))));s.Phase="Town";s.Town=38;s.Area=2;s.X=300;s.Y=250;s.Dir=5;await Call(16,[3,0,0,0,0]);await Call(37,[]);
                foreach(int index in new[]{0,1,3,4,2,4,5}){var rooms=Packets.DungeonRooms(3);uint map=rooms[index];if(s.MapId!=map){Packets.TryOrdinaryRoomCoordinates(3,index,map,out var x,out var y);await Call(45,[x,y]);await Call(37,[]);if(s.MapId!=map||s.Phase!="Dungeon")throw new InvalidDataException("Original settlement six-room walk denied");}foreach(var actor in Packets.BaseRoomMonsters(map)){if(s.KilledByMap.TryGetValue(map,out var dead)&&dead.Contains(actor.Item1))continue;await Call(39,BitConverter.GetBytes((uint)actor.Item1));}}
                if(!s.SettlementStarted||s.SettlementPublished||s.MapId!=58553)throw new InvalidDataException("Original ordinary settlement clear not established");
                if(variant is 2 or 3 or 6 or 7){var state=JsonNode.Parse(s.Selected!.StateJson)!.AsObject();if(variant is 2 or 3)state["exp"]=CharStore.TotalExpForLevel(s.Selected.Level+1)-1;if(variant==6)state["gold"]=100000;if(variant==7){long item=DungeonRewards.Card(s.Selected.Level);state["inventory"]=new JsonArray(Enumerable.Range(9,32+CharStore.GetExpansionExtraSlots(s.Selected)).Select(slot=>(JsonNode)new JsonArray(slot,item,1)).ToArray());}s.Selected=(CharRow?)commit.Invoke(fixture.Store,[fixture.Store.FindCharacter(seed.Id),state.ToJsonString()])??throw new InvalidDataException("Original settlement pre-result setup rejected");s.AcceptedQuests=CharStore.GetAcceptedQuests(s.Selected);}
                if(variant==11)s.PlayerDead=true;if(variant==12)s.SettlementStarted=false;if(variant==13)s.SettlementPublished=true;
                if(variant==15){var state=JsonNode.Parse(s.Selected!.StateJson)!.AsObject();state["gold"]=1;if(commit.Invoke(fixture.Store,[fixture.Store.FindCharacter(seed.Id),state.ToJsonString()])==null)throw new InvalidDataException("Original settlement stale setup rejected");}
                var commands=new List<object>();byte[] body=variant is 1 or 10?new byte[11]:[];if(variant==1)body[10]=99;if(variant==10)body[10]=255;
                if(variant==14)Fault(sql,true);try{commands.Add(await Step(46,body,"result"));}finally{if(variant==14)Fault(sql,false);}
                commands.Add(await Step(46,body,"result-repeat"));commands.Add(await Step(69,[],"scroll"));commands.Add(await Step(70,[],"layout"));commands.Add(await Step(71,[0],"free"));commands.Add(await Step(71,[0],"free-repeat"));commands.Add(await Step(71,[1],"different-free"));commands.Add(await Step(71,[1,0],"paid"));commands.Add(await Step(71,[1,0],"paid-repeat"));commands.Add(await Step(72,[2,1,1],"preview-return"));
                cases.Add(new{Name=$"ordinary3-settlement-family-{variant}",Variant=variant,Commands=commands,FinalPhysicalRow=Physical(sql,seed.Id),FinalWorld=World(sql),FinalMailbox=Mailbox(fixture.Store),FinalRuntime=NativeRoomLoadingOracle.View(s),FinalCards=Cards(s)});
            }finally{s.Stream=null;unregister.Invoke(game,[s]);}
        }
        Console.WriteLine($"CSHARP_ORDINARY3_SETTLEMENT_SOURCE_PASS families={cases.Count} actual-six-room-clear=true result=46 scroll=69 layout=70 free-paid=71 preview=72 staged-failure=source");return new{Cases=cases};
    }
}
