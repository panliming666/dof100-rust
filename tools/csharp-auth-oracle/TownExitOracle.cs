using System.Reflection;
using System.Text.Json;
using System.Text.Json.Nodes;
using FreshRoot;
using MySqlConnector;

internal static class NativeTownExitOracle
{
    private const BindingFlags Private=BindingFlags.Instance|BindingFlags.NonPublic;
    internal const int Count=18;
    internal static object Metadata(){
        Console.WriteLine("CSHARP_TOWN_EXIT_METADATA_SOURCE_PASS literals=exit345 reward-counts=original-oculus-rules");
        return new{Schema=1,SourceCommit="68d38fbd5e2a26e6cbef6a500325a27299ddac1f",Templates=new Dictionary<string,byte[]>{{"ExitOp345",S100LogBytes.ExitOp345}},OculusModes=new ushort[]{0,2,6,3}.Select(mode=>new{OculusRules.For(mode).Mode,OculusRules.For(mode).Dungeon,OculusRules.For(mode).Reward}).ToArray(),ExileCards=new uint[]{ExileRun.MapExtinction,ExileRun.GuideExtinction,ExileRun.SoloExtinction},CrowDaily=new uint[]{BlackCrowRun.DailyRuined,BlackCrowRun.DailyLosChest,BlackCrowRun.DailyFear,BlackCrowRun.DailyDespair},CrowWeekly=new uint[]{BlackCrowRun.Weekly,BlackCrowRun.Guide,BlackCrowRun.Squad,BlackCrowRun.Solo},PrivilegeBuff=FestivalRules.PrivilegeBuff};
    }
    private static JsonElement World(string connection){using var db=new MySqlConnection(connection);db.Open();using var cmd=new MySqlCommand("SELECT globals_json FROM cn100_world WHERE singleton=1",db);return JsonSerializer.Deserialize<JsonElement>((string)cmd.ExecuteScalar()!);}
    private static long Revision(string connection){using var db=new MySqlConnection(connection);db.Open();using var cmd=new MySqlCommand("SELECT revision FROM cn100_world WHERE singleton=1",db);return Convert.ToInt64(cmd.ExecuteScalar());}
    private static CharRow Physical(string connection,CharRow row){using var db=new MySqlConnection(connection);db.Open();using var cmd=new MySqlCommand("SELECT snapshot_json FROM cn100_characters WHERE character_id=@id AND account_id=@owner",db);cmd.Parameters.AddWithValue("id",row.Id);cmd.Parameters.AddWithValue("owner",row.AccountId);return JsonSerializer.Deserialize<CharRow>((string)cmd.ExecuteScalar()!)!;}
    internal static object View(GameSession s)=>new{s.Phase,s.DungeonId,s.Town,s.Area,s.X,s.Y,s.Dir,s.PreDungeonTown,s.PreDungeonArea,s.PreDungeonX,s.PreDungeonY,s.PreDungeonDir,s.PlayerDead,s.NeedTownAvatarResend,s.TownAvatarRefreshPending,s.PrivilegeBuffEntry,PotionReadyAt=s.PotionReadyAt.ToDictionary(p=>p.Key,p=>p.Value),s.PendingStoryObject,AcceptedQuests=s.AcceptedQuests.ToArray()};
    private static object RunView(GameSession s)=>new{s.MapId,s.Room,s.Kills,s.Op43Count,s.Op31Sent,s.SettlementStarted,s.SettlementPublished,RoomKills=s.RoomKills.Order().ToArray(),KilledByMap=s.KilledByMap.OrderBy(p=>p.Key).ToDictionary(p=>p.Key,p=>p.Value.Order().ToArray()),LoadedRooms=s.LoadedRooms.OrderBy(p=>p.Key.X).ThenBy(p=>p.Key.Y).Select(p=>new uint[]{p.Key.X,p.Key.Y,p.Value}).ToArray(),PendingRoom=s.PendingRoom is {} p?new uint[]{p.X,p.Y,p.Map}:null,DungeonEnteredAtTicks=s.DungeonEnteredAt.UtcTicks,s.BackpackInitSent,PickedDrops=s.PickedDrops.Order().ToArray(),GroundDrops=s.GroundDrops.Count};
    private static async Task<byte[][]> Frames(MemoryStream stream){stream.Position=0;var result=new List<byte[]>();while(stream.Position<stream.Length)result.Add(await Wire.ReadServerFrameAsync(stream,CancellationToken.None));return result.ToArray();}
    internal static CharRow Seed(CharStore store,CharRow prototype,int variant)=>NativeRoomTransitionOracle.Seed(store,prototype,variant);
    internal static async Task<object> Read(string connection,FileLog log,string output,CharRow prototype){
        var cases=new List<object>();var appearances=new List<object>();var guards=new List<object>();var counts=new List<object>();var legacy=new List<object>();var town=new List<object>();var preload=new List<object>();
        var dispatch=typeof(GameServer).GetMethod("DispatchAsync",Private)!;var unregister=typeof(GameServer).GetMethod("UnregisterOnline",Private)!;var current=typeof(GameServer).GetMethod("CurrentPlayer",Private)!;var appearance=typeof(GameServer).GetMethod("CompleteInitialTownAppearanceAsync",Private)!;
        for(int variant=0;variant<Count;variant++){
            var fixture=NativeGameOracle.PreviewStore(connection,log,Path.Combine(output,"town-exit-preview"));var seed=Seed(fixture.Store,prototype,variant);string sql=Environment.GetEnvironmentVariable("CN100_PREVIEW_CONNECTION")!;
            var initial=Physical(sql,seed);var initialWorld=World(sql);var game=new GameServer(fixture.Config,fixture.Store,log,new AuthPending());using var stream=new MemoryStream();
            var s=new GameSession{Authed=true,Account=seed.AccountId,Roster=fixture.Store.ListCharacters(seed.AccountId),Phase="Roster",Stream=stream,GamePort=10019,Perks=SoloPerks.Legacy};
            object Actor()=>new{AdventureName=s.AdventureGroup??"",AdventureLevel=fixture.Store.AdventureFor(seed.AccountId).Level,Standing=fixture.Store.SpeechStanding(s.Selected??seed),SkillContract=fixture.Store.PremiumExpirations(seed.AccountId).GetValueOrDefault((byte)27)>DateTimeOffset.UtcNow.ToUnixTimeSeconds(),SceneGuild=0,SceneCircle=0};
            async Task<byte[][]> Call(ushort opcode,byte[] body){stream.SetLength(0);stream.Position=0;await (Task)dispatch.Invoke(game,[stream,s,"town-exit-source",opcode,body])!;return await Frames(stream);}
            async Task<object> Step(string name,ushort opcode,byte[] body){var row=Physical(sql,seed);var before=View(s);var run=RunView(s);bool selected=s.Selected!=null;bool owner=(bool)current.Invoke(game,[s])!;long now=DateTimeOffset.UtcNow.ToUnixTimeSeconds();var world=World(sql);long revision=Revision(sql);var actor=Actor();var frames=await Call(opcode,body);long finalRevision=Revision(sql);return new{Name=name,Opcode=opcode,Body=body,Now=now,Row=row,Selected=selected,CurrentOwner=owner,Actor=actor,BeforeRuntime=before,AfterRuntime=View(s),RunBefore=run,RunAfter=RunView(s),BeforeWorld=world,AfterWorld=World(sql),BeforeRevision=revision,AfterRevision=finalRevision,StorageChanged=revision!=finalRevision,PhysicalAfterRow=Physical(sql,seed),Frames=frames};}
            try{
                long now=DateTimeOffset.UtcNow.ToUnixTimeSeconds();var selection=await Call(4,BitConverter.GetBytes(checked((ushort)s.Roster.FindIndex(r=>r.Id==seed.Id))));var bootstrap=await Call(120,[]);var loading=await Call(37,[]);var commands=new List<object>();
                if(s.Phase!="Dungeon")throw new InvalidDataException("Source exit fixture did not load tutorial");
                if(s.DungeonId==7115){commands.Add(await Step("potion-room",45,[2,255]));commands.Add(await Step("potion-room-confirm",37,[]));}
                commands.Add(await Step("potion-receipt",143,[0,38,0,0,0,1]));commands.Add(await Step("exit",42,variant%2==0?[]:new byte[]{255,1,2,3}));commands.Add(await Step("repeat-exit-town",42,[]));commands.Add(await Step("finished-no-bootstrap",120,[]));commands.Add(await Step("late-loading",37,[]));commands.Add(await Step("late-movement",45,[1,0]));
                cases.Add(new{Name=$"tutorial-town-exit-{variant}",Variant=variant,Now=now,PhysicalInputRow=initial,BeforeWorld=initialWorld,SelectionFrames=selection,BootstrapFrames=bootstrap,LoadingFrames=loading,Commands=commands,PhysicalFinalRow=Physical(sql,seed),AfterWorld=World(sql)});
                if(variant==0){
                    foreach((ushort opcode,int length) in new(ushort,int)[]{(143,0),(1715,0),(35,6),(35,7),(623,12),(623,13),(31,4),(42,0)}){
                        s.NeedTownAvatarResend=true;s.TownAvatarRefreshPending=true;var before=View(s);var body=new byte[length];long at=DateTimeOffset.UtcNow.ToUnixTimeSeconds();var row=Physical(sql,seed);stream.SetLength(0);stream.Position=0;await (Task)appearance.Invoke(game,[stream,s,opcode,body])!;
                        appearances.Add(new{Name=$"town-appearance-{opcode}-{length}",Opcode=opcode,Body=body,Now=at,Row=row,Actor=Actor(),Selected=s.Selected!=null,CurrentOwner=(bool)current.Invoke(game,[s])!,BeforeRuntime=before,AfterRuntime=View(s),Frames=await Frames(stream)});
                    }
                    {var before=fixture.Store.FindCharacter(seed.Id)!;var state=JsonNode.Parse(before.StateJson)!.AsObject();state.Remove("accepted_quests");state["tutorial_finished"]=false;var changed=(CharRow?)typeof(CharStore).GetMethod("CommitCharacterState",Private,null,[typeof(CharRow),typeof(string)],null)!.Invoke(fixture.Store,[before,state.ToJsonString()]);s.Selected=changed??throw new InvalidDataException("Original legacy tutorial setup rejected");s.Roster=fixture.Store.ListCharacters(seed.AccountId);s.AcceptedQuests.Clear();s.Phase="Dungeon";s.PotionReadyAt[8474]=123456789;s.PrivilegeBuffEntry=123456;
                        legacy.Add(await Step("legacy-missing-accepted",42,[]));legacy.Add(await Step("legacy-repeat-missing-accepted",42,[]));}
                    var selected=s.Selected;var dungeon=s.DungeonId;
                    foreach(string guard in new[]{"roster","selected","no-selected","retired"}){s.Phase=guard=="roster"?"Roster":guard=="selected"?"Selected":"Town";s.Selected=guard=="no-selected"?null:selected;s.DungeonId=dungeon;if(guard=="retired")unregister.Invoke(game,[s]);guards.Add(await Step(guard,42,[]));}
                    // Counter producer is the original read-only server method;
                    // these rows are explicit inputs, not fabricated SQL saves.
                    var reward=typeof(GameServer).GetMethod("RewardCountsFor",Private)!;
                    for(int counter=0;counter<12;counter++){
                        var state=JsonNode.Parse(selected!.StateJson)!.AsObject();var at=DateTimeOffset.UtcNow;int day=DateOnly.FromDateTime(at.ToOffset(TimeSpan.FromHours(8)).AddHours(-6).Date).DayNumber;
                        state["dungeon_counts_day"]=counter==2||counter==4?"19000101":CharStore.DungeonCountsDay(at);state["dungeon_counts_week"]=counter==2||counter==3?"19000101":CharStore.DungeonCountsWeek(at);
                        state["oculus_reward_weekly"]=counter==1?99:1;state["oculus_abyss_reward_daily"]=1;state["exile_boss_reward_weekly"]=1;if(counter!=5)state["exile_card_weekly"]=counter==6?0:1;else state.Remove("exile_card_weekly");state["blackcrow_reward_weekly"]=1;
                        foreach(int id in new[]{522,523,524,525})state[$"blackcrow_daily_{id}"]=id%2;
                        if(counter==7){var used=new int[29];used[28]=2;used[10]=2;used[11]=1;used[12]=2;used[13]=1;state["adventure_special_reward_daily"]=new JsonObject{["day"]=day,["counts"]=JsonSerializer.SerializeToNode(used)};}
                        if(counter is 8 or 9 or 10){state["completed_quests"]=new JsonArray(12217);state["dark_trace_special_reward"]=new JsonArray(counter==8?day+1:counter==9?day-1:day,3);}
                        if(counter==11)state["completed_quests"]=new JsonArray(12380);
                        var row=selected with{Level=100,StateJson=state.ToJsonString()};long unix=at.ToUnixTimeSeconds();counts.Add(new{Name=$"town-exit-counters-{counter}",Row=row,Now=unix,Globals=World(sql),Body=(byte[])reward.Invoke(game,[row])!});
                    }
                }
            }finally{s.Stream=null;unregister.Invoke(game,[s]);}
        }
        {
            var fixture=NativeGameOracle.PreviewStore(connection,log,Path.Combine(output,"town-exit-preload-preview"));var seed=Seed(fixture.Store,prototype,0);string sql=Environment.GetEnvironmentVariable("CN100_PREVIEW_CONNECTION")!;var game=new GameServer(fixture.Config,fixture.Store,log,new AuthPending());using var stream=new MemoryStream();
            var s=new GameSession{Authed=true,Account=seed.AccountId,Roster=fixture.Store.ListCharacters(seed.AccountId),Phase="Roster",Stream=stream,GamePort=10019,Perks=SoloPerks.Legacy};
            async Task<byte[][]> Call(ushort opcode,byte[] body){stream.SetLength(0);stream.Position=0;await (Task)dispatch.Invoke(game,[stream,s,"town-exit-preload-source",opcode,body])!;return await Frames(stream);}
            async Task<object> Exit(string name){var row=Physical(sql,seed);var before=View(s);var run=RunView(s);var world=World(sql);long revision=Revision(sql);long now=DateTimeOffset.UtcNow.ToUnixTimeSeconds();var frames=await Call(42,[]);long afterRevision=Revision(sql);return new{Name=name,Opcode=42,Body=Array.Empty<byte>(),Now=now,Row=row,Selected=true,CurrentOwner=true,Actor=new{AdventureName=s.AdventureGroup??"",AdventureLevel=fixture.Store.AdventureFor(seed.AccountId).Level,Standing=fixture.Store.SpeechStanding(s.Selected!),SkillContract=fixture.Store.PremiumExpirations(seed.AccountId).GetValueOrDefault((byte)27)>now,SceneGuild=0,SceneCircle=0},BeforeRuntime=before,AfterRuntime=View(s),RunBefore=run,RunAfter=RunView(s),BeforeWorld=world,AfterWorld=World(sql),BeforeRevision=revision,AfterRevision=afterRevision,StorageChanged=revision!=afterRevision,PhysicalAfterRow=Physical(sql,seed),Frames=frames};}
            try{await Call(4,BitConverter.GetBytes(checked((ushort)s.Roster.FindIndex(r=>r.Id==seed.Id))));town.Add(await Exit("town-without-dungeon"));await Call(120,[]);if(s.Phase!="DungeonSelect")throw new InvalidDataException("Source preload fixture did not select dungeon");preload.Add(await Exit("abort-before-c37"));}
            finally{s.Stream=null;unregister.Invoke(game,[s]);}
        }
        Console.WriteLine($"CSHARP_TOWN_EXIT_SOURCE_PASS routes={cases.Count} appearance-hooks={appearances.Count} guards={guards.Count} counter-readers={counts.Count} legacy={legacy.Count} town={town.Count} preload={preload.Count} sequence=c4,c120,c37,potion,c42,repeat,c120,late37,late45");
        return new{Metadata=Metadata(),Cases=cases,AppearanceCases=appearances,GuardCases=guards,CounterCases=counts,LegacyCases=legacy,TownCases=town,PreloadCases=preload};
    }
}
