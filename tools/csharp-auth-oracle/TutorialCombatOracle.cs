using System.Reflection;
using System.Text.Json;
using System.Text.Json.Nodes;
using FreshRoot;
using MySqlConnector;

// Only original rule inputs and constructor templates are exported here.
// Actual dispatch/state cases are kept separate from production metadata.
internal static class NativeTutorialCombatOracle
{
    private const BindingFlags Static=BindingFlags.Static|BindingFlags.Public|BindingFlags.NonPublic;
    private const BindingFlags Private=BindingFlags.Instance|BindingFlags.NonPublic;
    private static JsonElement World(string connection){using var db=new MySqlConnection(connection);db.Open();using var cmd=new MySqlCommand("SELECT globals_json FROM cn100_world WHERE singleton=1",db);return JsonSerializer.Deserialize<JsonElement>((string)cmd.ExecuteScalar()!);}
    private static CharRow Physical(string connection,int id){using var db=new MySqlConnection(connection);db.Open();using var cmd=new MySqlCommand("SELECT snapshot_json FROM cn100_characters WHERE character_id=@id",db);cmd.Parameters.AddWithValue("@id",id);return JsonSerializer.Deserialize<CharRow>((string)cmd.ExecuteScalar()!)!;}
    private static async Task<byte[][]> Frames(MemoryStream stream){stream.Position=0;var frames=new List<byte[]>();while(stream.Position<stream.Length)frames.Add(await Wire.ReadServerFrameAsync(stream,CancellationToken.None));return frames.ToArray();}
    private static CharRow[] Roster(string connection,string owner){using var db=new MySqlConnection(connection);db.Open();using var cmd=new MySqlCommand("SELECT snapshot_json FROM cn100_characters WHERE account_id=@owner ORDER BY ordinal_value,character_id",db);cmd.Parameters.AddWithValue("@owner",owner);using var r=cmd.ExecuteReader();var rows=new List<CharRow>();while(r.Read())rows.Add(JsonSerializer.Deserialize<CharRow>(r.GetString(0))!);return rows.ToArray();}
    private static void AdvancedAccount(CharStore store,CharRow row,bool saturated,bool growth){
        var old=typeof(CharStore).GetField("_file",Private)!.GetValue(store)!;var next=old.GetType().GetMethod("StageRoster")!.Invoke(old,null)!;
        if(saturated){var property=next.GetType().GetProperty("AdventureAccounts")!;var accounts=JsonSerializer.SerializeToNode(property.GetValue(old))!.AsObject();var account=JsonSerializer.SerializeToNode(typeof(CharStore).GetMethod("AdventureData",Private)!.Invoke(store,[row.AccountId]))!.AsObject();account["Extra"]=ulong.MaxValue-1;account["Capsule"]=116914949UL;account["MasteryByCharacter"]=new JsonObject{[row.Id.ToString()]=3918030043167UL};accounts[row.AccountId]=account;property.SetValue(next,accounts.Deserialize(property.PropertyType));}
        if(growth){var property=next.GetType().GetProperty("PremiumExpirations")!;var accounts=JsonSerializer.SerializeToNode(property.GetValue(old))!.AsObject();accounts[row.AccountId]=new JsonObject{["84"]=DateTimeOffset.UtcNow.ToUnixTimeSeconds()+7200};property.SetValue(next,accounts.Deserialize(property.PropertyType));}
        typeof(CharStore).GetMethod("SaveFile",Private)!.Invoke(store,[next]);
    }
    internal static Task<object> ReadAdvanced(string connection,FileLog log,string output,CharRow prototype)=>ReadLegacy(connection,log,output,prototype,false);
    internal static Task<object> ReadAccepted(string connection,FileLog log,string output,CharRow prototype)=>ReadLegacy(connection,log,output,prototype,true);
    internal static Task<object> ReadAdvancedNetwork(string connection,FileLog log,string output,CharRow prototype)=>ReadLegacy(connection,log,output,prototype,false,true);
    private static object QuestTargetProof(){
        object Lazy(Type type,string name){var lazy=type.GetField(name,Static)!.GetValue(null)!;return lazy.GetType().GetProperty("Value")!.GetValue(lazy)!;}
        var hunts=(Dictionary<uint,EpicQuests.HuntDef>)Lazy(typeof(EpicQuests),"HuntMap");
        var collections=(Dictionary<uint,QuestCollectionDrops.Definition>)Lazy(typeof(QuestCollectionDrops),"Catalog");
        var huntMatches=new List<object>();var collectionMatches=new List<object>();long huntChecks=0,collectionChecks=0;int placements=0;
        foreach(var route in TutorialCatalog.Routes)foreach(var tile in TutorialCatalog.Find(route.Dungeon).Rooms)foreach(var monster in Packets.BaseRoomMonsters(tile.Id)){
            if(Packets.IsExtendedFriend(tile.Id,monster.Item1))continue;placements++;int kind=monster.Item4==5?2:1;bool boss=Packets.RoomBossPlacement(tile.Id,monster.Item1,monster.Item2,monster.Item4);
            for(int difficulty=0;difficulty<=4;difficulty++){
                foreach(var hunt in hunts.Values)for(int index=0;index<hunt.Targets.Length;index++){huntChecks++;if(EpicQuests.MatchesTarget(hunt.Targets[index],route.Dungeon,difficulty,monster.Item2,kind,boss))huntMatches.Add(new{Quest=hunt.Quest,Index=index,route.Dungeon,Map=tile.Id,Actor=monster.Item1,Difficulty=difficulty});}
                foreach(var collection in collections.Values)for(int index=0;index<collection.Rules.Length;index++){collectionChecks++;if(QuestCollectionDrops.Matches(collection,collection.Rules[index],route.Dungeon,difficulty,monster.Item2,kind))collectionMatches.Add(new{Quest=collection.Id,Index=index,route.Dungeon,Map=tile.Id,Actor=monster.Item1,Difficulty=difficulty});}
            }
        }
        var tutorialIds=TutorialCatalog.Routes.Select(route=>route.Dungeon).ToHashSet();var stories=SirocoQuestChain.Layouts.Value.Where(layout=>tutorialIds.Contains(layout.Dungeon)).ToArray();
        if(huntMatches.Count!=0||collectionMatches.Count!=0||stories.Length!=0)throw new InvalidDataException("Original tutorial has a matching quest target; implement its actual side effect before admitting retained quests");
        return new{Routes=tutorialIds.Count,Placements=placements,HuntDefinitions=hunts.Count,CollectionDefinitions=collections.Count,HuntChecks=huntChecks,CollectionChecks=collectionChecks,HuntMatches=huntMatches,CollectionMatches=collectionMatches,StoryLayouts=stories};
    }
    private static async Task<object> ReadLegacy(string connection,FileLog log,string output,CharRow prototype,bool accepted,bool full=false){
        var proof=accepted?QuestTargetProof():null;
        var cases=new List<object>();var dispatch=typeof(GameServer).GetMethod("DispatchAsync",Private)!;var core=typeof(GameServer).GetMethod("DispatchCoreAsync",Private)!;var unregister=typeof(GameServer).GetMethod("UnregisterOnline",Private)!;var commit=typeof(CharStore).GetMethod("CommitCharacterState",Private,null,[typeof(CharRow),typeof(string)],null)!;
        for(int routeIndex=0;routeIndex<TutorialCatalog.Routes.Length;routeIndex++)for(int variant=0;variant<(full?3:accepted?2:10);variant++){
            var route=TutorialCatalog.Routes[routeIndex];int level=variant switch{0=>17,1 or 8=>50,2 or 6 or 7=>99,_=>100};byte grow=(byte)(route.EventOnly?route.Grow:variant is 0 or 3?0:route.Job is 9 or 10?16:1);
            var fixture=NativeGameOracle.PreviewStore(connection,log,Path.Combine(output,"tutorial-advanced-preview"));string sql=Environment.GetEnvironmentVariable("CN100_PREVIEW_CONNECTION")!;
            var state=JsonNode.Parse(CharStore.NewState(route.Job,level,grow))!.AsObject();if(variant is 3 or 6)state["exp"]=0UL;if(variant==7)state["exp"]=CharStore.TotalExpForLevel(100)-1;
            if(full){level=variant switch{0=>99,1=>49,_=>59};state=JsonNode.Parse(CharStore.NewState(route.Job,level,grow))!.AsObject();state["exp"]=CharStore.TotalExpForLevel(level+1)-1;if(variant!=0)state["expert_job"]=new JsonObject{["id"]=variant,["level"]=1,["exp"]=1195,["machine_level"]=1,["durability"]=37,["recipes"]=new JsonArray()};}
            if(accepted){state["accepted_quests"]=JsonSerializer.SerializeToNode(new uint[]{3203,3346,13607,12476,17004,20738});state["epic_hunt_counts"]=new JsonObject{["3203"]=new JsonArray(-7,999),["12476"]=new JsonArray(2),["17004"]=new JsonArray(1)};}
            var created=prototype with{Job=route.Job,Level=level,StateJson=state.ToJsonString()};NativeGuildOracle.Seed(fixture.Store,created,0);created=NativeSocialStateOracle.Seed(fixture.Store,created,0);{var seed=JsonNode.Parse(created.StateJson)!.AsObject();seed["tutorial_finished"]=false;created=(CharRow)commit.Invoke(fixture.Store,[created,seed.ToJsonString()])!;}
            if(full&&fixture.Store.ReadNativeDocument("auction-mailbox") is {} oldMailbox){var mailbox=JsonNode.Parse(oldMailbox)!.AsObject();if(mailbox["Level100Deliveries"] is JsonArray receipts)for(int i=receipts.Count-1;i>=0;i--)if(receipts[i]?.GetValue<string>()==$"{created.AccountId}/{created.Id}")receipts.RemoveAt(i);if(mailbox["Mails"] is JsonArray mails)for(int i=mails.Count-1;i>=0;i--)if(mails[i]?["ToCharId"]?.GetValue<int>()==created.Id&&mails[i]?["ToAccount"]?.GetValue<string>()==created.AccountId)mails.RemoveAt(i);fixture.Store.SaveNativeDocument("auction-mailbox",JsonSerializer.SerializeToUtf8Bytes(mailbox));}
            var game=new GameServer(fixture.Config,fixture.Store,log,new AuthPending());using var stream=new MemoryStream();var session=new GameSession{Authed=true,Account=created.AccountId,Roster=fixture.Store.ListCharacters(created.AccountId),Stream=stream,Phase="Roster",GamePort=10019,Perks=SoloPerks.Legacy,IsLoopback=true};int command=0;
            async Task Send(ushort op,byte[] body){stream.SetLength(0);stream.Position=0;await (Task)dispatch.Invoke(game,[stream,session,"tutorial-advanced-setup",op,body])!;}
            async Task Capture(byte[] body){
                stream.SetLength(0);stream.Position=0;var row=session.Selected!;var physical=Physical(sql,row.Id);var world=World(sql);var roster=Roster(sql,row.AccountId);var before=NativeRoomLoadingOracle.View(session);var adventureBefore=new{session.AdventureOwner,session.AdventureDay,session.Adventure,session.LastMasteryExperience,session.ChallengeMasteryLevel};long now=DateTimeOffset.UtcNow.ToUnixTimeSeconds();
                if(full){
                    var mailbox=JsonNode.Parse(fixture.Store.ReadNativeDocument("auction-mailbox")??"null"u8.ToArray());
                    await (Task)dispatch.Invoke(game,[stream,session,"tutorial-advanced-full-dispatch",(ushort)39,body])!;
                    cases.Add(new{Name=$"tutorial-advanced-network-{routeIndex}-{variant}-{command++}",Route=routeIndex,Variant=variant,Now=now,ClockAfter=DateTimeOffset.UtcNow.ToUnixTimeSeconds(),Body=body,PhysicalBeforeRow=physical,PhysicalAfterRow=Physical(sql,row.Id),BeforeWorld=world,AfterWorld=World(sql),SourceOwnerRoster=roster,RuntimeBefore=before,RuntimeAfter=NativeRoomLoadingOracle.View(session),CurrentOwner=true,Frames=await Frames(stream),MailboxBefore=mailbox,MailboxAfter=JsonNode.Parse(fixture.Store.ReadNativeDocument("auction-mailbox")??"null"u8.ToArray()),AdventureBefore=adventureBefore,AdventureAfter=new{session.AdventureOwner,session.AdventureDay,session.Adventure,session.LastMasteryExperience,session.ChallengeMasteryLevel},ExpertDetails205=ExpertJobs.Details(session.Selected)});
                    return;
                }
                await (Task)core.Invoke(game,[stream,session,"tutorial-advanced-core",(ushort)39,body,null,null])!;
                long after=DateTimeOffset.UtcNow.ToUnixTimeSeconds();var frames=await Frames(stream);var afterRow=Physical(sql,row.Id);var afterWorld=World(sql);var afterRuntime=NativeRoomLoadingOracle.View(session);ulong mastery=session.LastMasteryExperience;stream.SetLength(0);stream.Position=0;long postNow=DateTimeOffset.UtcNow.ToUnixTimeSeconds();
                await (Task)typeof(GameServer).GetMethod("SyncAdventureAfterCommandAsync",Private)!.Invoke(game,[stream,session,row,(ushort)39])!;var postFrames=await Frames(stream);
                cases.Add(new{Name=$"tutorial-advanced-{routeIndex}-{variant}-{command++}",Route=routeIndex,Variant=variant,Now=now,ClockAfter=after,Body=body,PhysicalBeforeRow=physical,PhysicalAfterRow=afterRow,BeforeWorld=world,AfterWorld=afterWorld,SourceOwnerRoster=roster,RuntimeBefore=before,RuntimeAfter=afterRuntime,CurrentOwner=true,Frames=frames,MasteryAfter=mastery,PostNow=postNow,PostClockAfter=DateTimeOffset.UtcNow.ToUnixTimeSeconds(),PostFrames=postFrames,PostWorld=World(sql),PostRow=Physical(sql,row.Id),AdventureBefore=adventureBefore,AdventureAfter=new{session.AdventureOwner,session.AdventureDay,session.Adventure,session.LastMasteryExperience,session.ChallengeMasteryLevel}});
            }
            try{
                await Send(4,BitConverter.GetBytes(checked((ushort)session.Roster.FindIndex(row=>row.Id==created.Id))));await Send(120,Array.Empty<byte>());await Send(37,Array.Empty<byte>());
                if(session.DungeonId!=route.Dungeon)throw new InvalidDataException("Actual advanced career selected a different tutorial route");
                var tile=TutorialCatalog.Find(route.Dungeon).Rooms.First(room=>TutorialCatalog.Map(room.Id).Enemies.Length>0);if(session.MapId!=tile.Id){await Send(45,new byte[]{tile.X,tile.Y});await Send(37,Array.Empty<byte>());}
                if(variant is 5 or 8 or 9)AdvancedAccount(fixture.Store,session.Selected!,variant==5,variant is 8 or 9);
                if(accepted&&CharStore.GetAcceptedQuests(session.Selected!).Count==0)throw new InvalidDataException("Original C4 removed every retained tutorial quest");
                uint actor=route.Dungeon==7115?402u:(uint)TutorialCatalog.Map(session.MapId).Enemies.First();await Capture(BitConverter.GetBytes(actor));await Capture(BitConverter.GetBytes(actor));
            }finally{session.Stream=null;unregister.Invoke(game,[session]);}
        }
        Console.WriteLine(full?$"CSHARP_TUTORIAL_ADVANCED_NETWORK_SOURCE_PASS cases={cases.Count} routes=18 dispatch=actual cross-100-mail=actual expert-205=actual repeat=actual":accepted?$"CSHARP_TUTORIAL_ACCEPTED_SOURCE_PASS cases={cases.Count} routes=18 accepted=retained-through-C4 hunt=actual-MatchesTarget collection=actual-Matches story=actual-layouts repeat=actual":$"CSHARP_TUTORIAL_ADVANCED_SOURCE_PASS cases={cases.Count} routes=18 levels=17,50,99,100 legacy-exp=zero,cross-cap capped=extra,capsule,mastery growth-contract=real repeat=actual");
        return new{Cases=cases,QuestTargetProof=proof};
    }
    internal static async Task<object> ReadGold(string connection,FileLog log,string output,CharRow prototype){
        var cases=new List<object>();var dispatch=typeof(GameServer).GetMethod("DispatchAsync",Private)!;var core=typeof(GameServer).GetMethod("DispatchCoreAsync",Private)!;var unregister=typeof(GameServer).GetMethod("UnregisterOnline",Private)!;var current=typeof(GameServer).GetMethod("CurrentPlayer",Private)!;var commit=typeof(CharStore).GetMethod("CommitCharacterState",Private,null,[typeof(CharRow),typeof(string)],null)!;
        for(int variant=0;variant<17;variant++){
            var fixture=NativeGameOracle.PreviewStore(connection,log,Path.Combine(output,"tutorial-gold-preview"));string sql=Environment.GetEnvironmentVariable("CN100_PREVIEW_CONNECTION")!;
            var created=fixture.Store.CreateCharacter(prototype.AccountId,"金币源角色",0,1)??throw new InvalidDataException("Actual tutorial gold creation rejected");NativeGuildOracle.Seed(fixture.Store,created,0);created=NativeSocialStateOracle.Seed(fixture.Store,created,0);
            {var state=JsonNode.Parse(created.StateJson)!.AsObject();state["tutorial_finished"]=false;state["gold"]=variant==7?int.MaxValue:variant==8?int.MaxValue-18:variant==9?int.MaxValue-17:0;created=(CharRow)commit.Invoke(fixture.Store,[created,state.ToJsonString()])!;}
            var game=new GameServer(fixture.Config,fixture.Store,log,new AuthPending());using var stream=new MemoryStream();var session=new GameSession{Authed=true,Account=created.AccountId,Roster=fixture.Store.ListCharacters(created.AccountId),Stream=stream,Phase="Roster",GamePort=10019,Perks=SoloPerks.Legacy,IsLoopback=true};int command=0;
            async Task Send(ushort op,byte[] body){stream.SetLength(0);stream.Position=0;await (Task)dispatch.Invoke(game,[stream,session,"tutorial-gold-setup",op,body])!;}
            async Task Capture(byte[] body,string kind){
                stream.SetLength(0);stream.Position=0;var row=session.Selected!;var before=NativeRoomLoadingOracle.View(session);var physical=Physical(sql,row.Id);var world=World(sql);var roster=Roster(sql,row.AccountId);var adventureBefore=new{session.AdventureOwner,session.AdventureDay,session.Adventure,session.LastMasteryExperience,session.ChallengeMasteryLevel};long now=DateTimeOffset.UtcNow.ToUnixTimeSeconds();bool owns=(bool)current.Invoke(game,[session])!;
                await (Task)core.Invoke(game,[stream,session,"tutorial-gold-core",(ushort)43,body,null,null])!;
                var frames=await Frames(stream);var afterRow=Physical(sql,row.Id);var afterWorld=World(sql);var afterRuntime=NativeRoomLoadingOracle.View(session);stream.SetLength(0);stream.Position=0;
                await (Task)typeof(GameServer).GetMethod("SyncAdventureAfterCommandAsync",Private)!.Invoke(game,[stream,session,row,(ushort)43])!;var postFrames=await Frames(stream);
                cases.Add(new{Name=$"tutorial-gold-{variant}-{command++}-{kind}",Variant=variant,Kind=kind,Now=now,Body=body,PhysicalBeforeRow=physical,PhysicalAfterRow=afterRow,SourceOwnerRoster=roster,BeforeWorld=world,AfterWorld=afterWorld,RuntimeBefore=before,RuntimeAfter=afterRuntime,CurrentOwner=owns,Frames=frames,PostFrames=postFrames,PostWorld=World(sql),PostRow=Physical(sql,row.Id),AdventureBefore=adventureBefore,AdventureAfter=new{session.AdventureOwner,session.AdventureDay,session.Adventure,session.LastMasteryExperience,session.ChallengeMasteryLevel}});
            }
            try{
                await Send(4,BitConverter.GetBytes(checked((ushort)session.Roster.FindIndex(row=>row.Id==created.Id))));await Send(120,Array.Empty<byte>());await Send(37,Array.Empty<byte>());
                int room=variant is 5 or 6?3:2;await Send(45,new byte[]{(byte)room,0});await Send(37,Array.Empty<byte>());
                if(variant is not (1 or 6))await Send(39,BitConverter.GetBytes(room==2?412u:416u));
                if(variant==10){await Send(43,BitConverter.GetBytes(415u));session.PickedDrops.Clear();}
                if(variant==16){await Send(43,BitConverter.GetBytes(415u));await Send(45,new byte[]{3,0});await Send(37,Array.Empty<byte>());await Send(39,BitConverter.GetBytes(416u));}
                if(variant==11)session.Phase="Town";
                if(variant==12)unregister.Invoke(game,[session]);
                if(variant==13)session.Account="gold_other_owner";
                uint key=variant==0?0u:variant is 4 or 5 or 6 or 16?421u:415u;
                byte[] request=variant==14?new byte[]{1,2,3}:variant==15?BitConverter.GetBytes(key).Concat(new byte[]{255,9,8,7,6}).ToArray():BitConverter.GetBytes(key);
                await Capture(request,"first");if(variant is 2 or 3 or 5 or 15 or 16)await Capture(request,"repeat");
            }finally{session.Stream=null;unregister.Invoke(game,[session]);}
        }
        Console.WriteLine($"CSHARP_TUTORIAL_GOLD_SOURCE_PASS variants=17 cases={cases.Count} source=C43-actual-core gold=18,17 receipt=real-store challenge=gain-gold cap=checked retry=actual");
        return new{Cases=cases};
    }
    internal static async Task<object> ReadNetworkChains(string connection,FileLog log,string output,CharRow prototype){
        var chains=new List<object>();var dispatch=typeof(GameServer).GetMethod("DispatchAsync",Private)!;var unregister=typeof(GameServer).GetMethod("UnregisterOnline",Private)!;var commit=typeof(CharStore).GetMethod("CommitCharacterState",Private,null,[typeof(CharRow),typeof(string)],null)!;
        for(int routeIndex=0;routeIndex<TutorialCatalog.Routes.Length;routeIndex++){
            var route=TutorialCatalog.Routes[routeIndex];var fixture=NativeGameOracle.PreviewStore(connection,log,Path.Combine(output,"tutorial-network-preview"));string sql=Environment.GetEnvironmentVariable("CN100_PREVIEW_CONNECTION")!;
            var created=fixture.Store.CreateCharacter(prototype.AccountId,"链路源角色",route.Job,1,(byte)route.Grow)??throw new InvalidDataException("Actual tutorial network creation rejected");NativeGuildOracle.Seed(fixture.Store,created,0);created=NativeSocialStateOracle.Seed(fixture.Store,created,0);
            {var state=JsonNode.Parse(created.StateJson)!.AsObject();state["tutorial_finished"]=false;created=(CharRow)commit.Invoke(fixture.Store,[created,state.ToJsonString()])!;}
            var game=new GameServer(fixture.Config,fixture.Store,log,new AuthPending());using var stream=new MemoryStream();var session=new GameSession{Authed=true,Account=created.AccountId,Roster=fixture.Store.ListCharacters(created.AccountId),Stream=stream,Phase="Roster",GamePort=10019,Perks=SoloPerks.Legacy,IsLoopback=true};var steps=new List<object>();
            object Adventure()=>new{session.AdventureOwner,session.AdventureDay,session.Adventure,session.LastMasteryExperience,session.ChallengeMasteryLevel};
            async Task Send(ushort op,byte[] body){
                stream.SetLength(0);stream.Position=0;var before=NativeRoomLoadingOracle.View(session);var beforeRow=Physical(sql,created.Id);var beforeWorld=World(sql);var adventure=Adventure();var ownerRoster=Roster(sql,created.AccountId);long now=DateTimeOffset.UtcNow.ToUnixTimeSeconds();
                await (Task)dispatch.Invoke(game,[stream,session,"tutorial-full-dispatch",op,body])!;
                steps.Add(new{Opcode=op,Body=body,Now=now,BeforeRow=beforeRow,AfterRow=Physical(sql,created.Id),SourceOwnerRoster=ownerRoster,BeforeWorld=beforeWorld,AfterWorld=World(sql),RuntimeBefore=before,RuntimeAfter=NativeRoomLoadingOracle.View(session),AdventureBefore=adventure,AdventureAfter=Adventure(),Frames=await Frames(stream)});
            }
            try{
                await Send(4,BitConverter.GetBytes(checked((ushort)session.Roster.FindIndex(row=>row.Id==created.Id))));await Send(120,Array.Empty<byte>());await Send(37,Array.Empty<byte>());
                var tile=route.Dungeon==7115?TutorialCatalog.Find(route.Dungeon).Rooms.Single(room=>room.Id==53129):TutorialCatalog.Find(route.Dungeon).Rooms.First(room=>TutorialCatalog.Map(room.Id).Enemies.Length>0);
                if(session.MapId!=tile.Id){await Send(45,new byte[]{tile.X,tile.Y});await Send(37,Array.Empty<byte>());}
                if(session.Phase!="Dungeon")throw new InvalidDataException("Actual C37 did not load tutorial network fixture");
                await Send(143,new byte[]{0,38,0,0,0,1});await Send(143,new byte[]{0,38,0,0,0,1});
                uint actor=route.Dungeon==7115?408u:(uint)TutorialCatalog.Map(session.MapId).Enemies.First();
                await Send(39,BitConverter.GetBytes(actor));await Send(39,BitConverter.GetBytes(actor));await Send(43,BitConverter.GetBytes(0u));
                chains.Add(new{Route=routeIndex,route.Job,route.Grow,route.Dungeon,InitialAccount=prototype.AccountId,Steps=steps});
            }finally{session.Stream=null;unregister.Invoke(game,[session]);}
        }
        Console.WriteLine($"CSHARP_TUTORIAL_NETWORK_CHAIN_SOURCE_PASS routes={chains.Count} dispatcher=actual-full flow=C4,C120,C37,C45-if-needed,C143-first-repeat,C39-first-repeat,C43-unknown adventure=before-after");
        return new{Chains=chains};
    }
    internal static async Task<object> ReadCombat(string connection,FileLog log,string output,CharRow prototype){
        var cases=new List<object>();var chains=new List<object>();var dispatch=typeof(GameServer).GetMethod("DispatchAsync",Private)!;var core=typeof(GameServer).GetMethod("DispatchCoreAsync",Private)!;var unregister=typeof(GameServer).GetMethod("UnregisterOnline",Private)!;
        var commit=typeof(CharStore).GetMethod("CommitCharacterState",Private,null,[typeof(CharRow),typeof(string)],null)!;
        for(int routeIndex=0;routeIndex<TutorialCatalog.Routes.Length;routeIndex++){
            var route=TutorialCatalog.Routes[routeIndex];var fixture=NativeGameOracle.PreviewStore(connection,log,Path.Combine(output,"tutorial-combat-preview"));string sql=Environment.GetEnvironmentVariable("CN100_PREVIEW_CONNECTION")!;
            var created=fixture.Store.CreateCharacter(prototype.AccountId,"战斗源角色",route.Job,1,(byte)route.Grow)??throw new InvalidDataException("Actual combat creation rejected");NativeGuildOracle.Seed(fixture.Store,created,0);created=NativeSocialStateOracle.Seed(fixture.Store,created,0);
            {var state=JsonNode.Parse(created.StateJson)!.AsObject();state["tutorial_finished"]=false;created=(CharRow)commit.Invoke(fixture.Store,[created,state.ToJsonString()])!;}
            var game=new GameServer(fixture.Config,fixture.Store,log,new AuthPending());using var stream=new MemoryStream();var session=new GameSession{Authed=true,Account=created.AccountId,Roster=fixture.Store.ListCharacters(created.AccountId),Stream=stream,Phase="Roster",GamePort=10019,Perks=SoloPerks.Legacy,IsLoopback=true};int command=0;
            void Clear(){stream.SetLength(0);stream.Position=0;}
            async Task Send(ushort op,byte[] body){Clear();await (Task)dispatch.Invoke(game,[stream,session,"tutorial-combat-setup",op,body])!;}
            async Task Capture(byte[] body,string kind){
                Clear();var before=NativeRoomLoadingOracle.View(session);var row=session.Selected!;var physical=Physical(sql,row.Id);var world=World(sql);var roster=Roster(sql,row.AccountId);long now=DateTimeOffset.UtcNow.ToUnixTimeSeconds();bool current=(bool)typeof(GameServer).GetMethod("CurrentPlayer",Private)!.Invoke(game,[session])!;
                await (Task)core.Invoke(game,[stream,session,"tutorial-combat-core",(ushort)39,body,null,null])!;
                cases.Add(new{Name=$"tutorial-combat-{routeIndex}-{command++}-{kind}",Route=routeIndex,Kind=kind,Now=now,Body=body,Row=row,PhysicalBeforeRow=physical,PhysicalAfterRow=Physical(sql,row.Id),SourceOwnerRoster=roster,BeforeWorld=world,AfterWorld=World(sql),RuntimeBefore=before,RuntimeAfter=NativeRoomLoadingOracle.View(session),Frames=await Frames(stream),CurrentOwner=current});
            }
            try{
                await Send(4,BitConverter.GetBytes(checked((ushort)session.Roster.FindIndex(row=>row.Id==created.Id))));var selection=await Frames(stream);
                await Send(120,Array.Empty<byte>());var entry=await Frames(stream);
                if(session.Phase!="DungeonSelect")throw new InvalidDataException("Actual combat C120 did not select tutorial");
                await Capture(BitConverter.GetBytes(402u),"before-load");await Send(37,Array.Empty<byte>());var loaded=await Frames(stream);
                foreach(var tile in TutorialCatalog.Find(route.Dungeon).Rooms){
                    if(session.MapId!=tile.Id){await Send(45,new byte[]{tile.X,tile.Y});if(session.MapId!=tile.Id)throw new InvalidDataException("Actual tutorial C45 did not reach original map");await Send(37,Array.Empty<byte>());}
                    await Capture(Array.Empty<byte>(),"short0");await Capture(new byte[]{1,2,3},"short3");await Capture(BitConverter.GetBytes(65536u),"wide-actor");await Capture(BitConverter.GetBytes(401u),"absent-actor");
                    var monsters=Packets.BaseRoomMonsters(session.MapId);
                    if(monsters.Length>0){var obj=new byte[70];BitConverter.GetBytes(monsters[0].Item2).CopyTo(obj,0);obj[4]=255;obj[5]=255;obj[37]=1;await Capture(obj,"object-code");await Capture(BitConverter.GetBytes((uint)monsters[0].Item1),"short-valid4");}
                    foreach(var monster in monsters){
                        var body=new byte[74];BitConverter.GetBytes((uint)monster.Item1).CopyTo(body,0);BitConverter.GetBytes((ushort)session.Selected!.Id).CopyTo(body,4);
                        if(monster.Item1%3==0)body[68]=7;
                        await Capture(body,body[68]==7?"scene-drop":"enemy");await Capture(body,"repeat");
                    }
                }
                string priorPhase=session.Phase;session.Phase="Town";await Capture(BitConverter.GetBytes(402u),"wrong-phase");session.Phase=priorPhase;
                session.Authed=false;await Capture(BitConverter.GetBytes(402u),"unauthed");session.Authed=true;
                string owner=session.Account!;session.Account="tutorial_other_owner";await Capture(BitConverter.GetBytes(402u),"cross-owner");session.Account=owner;
                unregister.Invoke(game,[session]);await Capture(BitConverter.GetBytes(402u),"retired");
                chains.Add(new{Route=routeIndex,SelectionFrames=selection,EntryFrames=entry,LoadingFrames=loaded,Runtime=NativeRoomLoadingOracle.View(session),Final=Physical(sql,created.Id)});
            }finally{session.Stream=null;unregister.Invoke(game,[session]);}
        }
        Console.WriteLine($"CSHARP_TUTORIAL_COMBAT_CORE_SOURCE_PASS cases={cases.Count} routes=18 core=actual-dispatch setup=C4,C120,C37,C45 entropy=original-shared quest=none-native-fresh");
        return new{Metadata=ReadMetadata(),Cases=cases,Chains=chains};
    }
    internal static async Task<object> ReadCompletion(string connection,FileLog log,string output,CharRow prototype){
        var cases=new List<object>();var complete=typeof(GameServer).GetMethod("CompleteNativeTutorialRoomAsync",Private)!;
        for(int routeIndex=0;routeIndex<TutorialCatalog.Routes.Length;routeIndex++)for(int variant=0;variant<7;variant++){
            var route=TutorialCatalog.Routes[routeIndex];var layout=TutorialCatalog.Find(route.Dungeon);var map=variant==6?layout.Rooms.First():layout.Rooms.First(room=>room.X==layout.BossX&&room.Y==layout.BossY);var room=TutorialCatalog.Map(map.Id);
            var fixture=NativeGameOracle.PreviewStore(connection,log,Path.Combine(output,"tutorial-completion-preview"));var sql=Environment.GetEnvironmentVariable("CN100_PREVIEW_CONNECTION")!;
            var state=JsonNode.Parse(CharStore.NewState(route.Job,growType:(byte)route.Grow))!.AsObject();state["tutorial_finished"]=variant==4;
            var seeded=prototype with{Job=route.Job,Level=1,StateJson=state.ToJsonString()};NativeGuildOracle.Seed(fixture.Store,seeded,0);var row=fixture.Store.FindCharacter(seeded.Id)!;
            var game=new GameServer(fixture.Config,fixture.Store,log,new AuthPending());using var stream=new MemoryStream();var session=new GameSession{Authed=true,Account=row.AccountId,Selected=row,Roster=fixture.Store.ListCharacters(row.AccountId),Stream=stream,Phase="Dungeon",DungeonId=route.Dungeon,MapId=map.Id,DungeonEnteredAt=DateTimeOffset.UnixEpoch.AddDays(1),Op31Sent=variant==5,Perks=SoloPerks.Legacy,GamePort=10019};
            var kills=variant switch{1=>room.Monsters.Where(m=>m.Length>3&&(m[3]==3||m[3]==8)).Select(m=>(uint)m[0]),2 or 4 or 5 or 6=>room.Enemies.Select(n=>(uint)n),3=>room.Enemies.SkipLast(1).Select(n=>(uint)n),_=>Enumerable.Empty<uint>()};
            session.RoomKills.UnionWith(kills);var before=NativeRoomLoadingOracle.View(session);var physical=Physical(sql,row.Id);var world=World(sql);
            await (Task)complete.Invoke(game,[stream,session])!;var frames=await Frames(stream);
            cases.Add(new{Name=$"tutorial-completion-{routeIndex}-{variant}",Route=routeIndex,Variant=variant,Input=physical,RuntimeBefore=before,BeforeWorld=world,Final=Physical(sql,row.Id),RuntimeAfter=NativeRoomLoadingOracle.View(session),AfterWorld=World(sql),Frames=frames});
        }
        Console.WriteLine($"CSHARP_TUTORIAL_COMPLETION_SOURCE_PASS cases={cases.Count} routes=18 source=CompleteNativeTutorialRoomAsync enemies=actual bosses=actual flag=real-store");
        return new{Cases=cases};
    }
    internal static object ReadGrowth(){
        var method=typeof(CharStore).GetMethod("WithExpAndLevel",Static)!;var cases=new List<object>();
        foreach(int job in Enumerable.Range(0,16))foreach(int branch in Enumerable.Range(0,6)){
            if(!SkillBranches.HasBranch(job,branch))continue;
            foreach(var (oldLevel,level) in new[]{(1,2),(4,5),(9,10),(14,15),(49,50),(74,75),(94,95),(99,100)})foreach(int variation in new[]{0,1,2}){
                byte grow=(byte)(branch+(variation==2&&oldLevel>=49?16:0));
                var state=JsonNode.Parse(CharStore.NewState(job,oldLevel,grow))!.AsObject();
                if(variation==1){
                    var previous=SkillBranches.Initial(grow,oldLevel,job).ToDictionary(r=>r[0],r=>r);
                    var next=SkillBranches.Initial(grow,level,job);var skills=CharStore.GetSkills(new CharRow(1,"growth",0,"growth",oldLevel,job,state.ToJsonString()));
                    foreach(var floor in next)if(floor[1]>(previous.TryGetValue(floor[0],out var prior)?prior[1]:0))skills[floor[0]]=(floor[1],skills.TryGetValue(floor[0],out var known)?known.Slot:floor[2]);
                    state["skills"]=JsonSerializer.SerializeToNode(skills.OrderBy(p=>p.Key).Select(p=>new[]{p.Key,p.Value.Level,p.Value.Slot}).ToArray());state["sp_spent"]=9999;
                    state["completed_quests"]=new JsonArray(6413);
                }
                if(variation==2){
                    state["expert_job"]=new JsonObject{["id"]=1,["level"]=1,["exp"]=500,["machine_level"]=0,["recipes"]=new JsonArray()};
                }
                var row=new CharRow(1,"tutorial_growth",0,"growth",oldLevel,job,state.ToJsonString());ulong total=CharStore.TotalExpForLevel(level);
                string expected=(string)method.Invoke(null,[row.StateJson,total,level])!;
                cases.Add(new{Name=$"tutorial-growth-{job}-{grow}-{oldLevel}-{level}-{variation}",Input=row,TotalExperience=total,Level=level,Final=row with{Level=level,StateJson=expected}});
            }
        }
        Console.WriteLine($"CSHARP_TUTORIAL_GROWTH_SOURCE_PASS cases={cases.Count} source=WithExpAndLevel free-skills=grant refund=overlap expert=refresh");
        return new{Cases=cases};
    }
    internal static object ReadMetadata(){
        var assembly=typeof(GameServer).Assembly;
        var mod=assembly.GetType("FreshRoot.ModCatalog")!.GetProperty("Data",Static)!.GetValue(null)!;
        var coins=JsonSerializer.SerializeToElement(mod.GetType().GetProperty("Coins",BindingFlags.Instance|BindingFlags.Public|BindingFlags.NonPublic)!.GetValue(mod));
        var story=typeof(GameServer).GetMethod("IsStoryDropRoom",Static)!;
        var noExp=assembly.GetType("FreshRoot.StoryEntry")!.GetMethod("NoCombatExp",Static)!;
        var routes=TutorialCatalog.Routes.Select(route=>{
            var row=new CharRow(1,"tutorial_metadata_owner",0,"metadata",1,route.Job,CharStore.NewState(route.Job,growType:(byte)route.Grow));
            var session=new GameSession{Account=row.AccountId,Authed=true,Selected=row,Phase="Dungeon",DungeonId=route.Dungeon,MapId=Packets.DungeonFirstRoom(route.Dungeon),DungeonEnteredAt=DateTimeOffset.UnixEpoch.AddDays(1)};
            var worn=CharStore.GetEquipment(row).Select(e=>new{Part=e.EquipSlot,Item=e.ItemId,Maximum=RepairCatalog.MaxDurability((int)e.ItemId)}).ToArray();
            return new{route.Job,route.Grow,route.Dungeon,route.EventOnly,StoryDrops=(bool)story.Invoke(null,[session])!,NoCombatExp=(bool)noExp.Invoke(null,[route.Dungeon])!,BladeBasis=BladeSongDungeons.Find(route.Dungeon)?.BasisLevel??0,StarterWear=worn};
        }).ToArray();
        var rooms=TutorialCatalog.Rooms.Select(room=>new{
            Map=room.Id,room.X,room.Y,room.Enemies,Boss=TutorialCatalog.IsBoss(room.Id),NativeBoss=Packets.IsBossRoom(room.Id),
            Monsters=Packets.BaseRoomMonsters(room.Id).Select(m=>new{Actor=m.Item1,Code=m.Item2,Level=m.Item3,WireType=m.Item4,Special=m.Item5,Team=m.Item6,Friend=Packets.IsExtendedFriend(room.Id,m.Item1)}).ToArray()
        }).ToArray();
        var templates=new{
            Experience37=Packets.ExpBody(1,0,0),
            Clear170=S100LogBytes.Op38_Clear170(0,0,0,0),
            EmptyGround=Packets.GroundDeath(0,0,Array.Empty<DungeonGroundDrop>())
        };
        var monsterExp=(uint[])typeof(Packets).GetField("MonsterExpTable",Static)!.GetValue(null)!;
        var difficulty=(double[])typeof(Packets).GetField("DifficultyExpRate",Static)!.GetValue(null)!;
        var penalty=Enumerable.Range(-20,41).Select(diff=>new{Difference=diff,Rate=Packets.LevelPenalty(50,50+diff)}).ToArray();
        Console.WriteLine($"CSHARP_TUTORIAL_COMBAT_METADATA_SOURCE_PASS routes={routes.Length} rooms={rooms.Length} monster-exp={monsterExp.Length} rules=original templates=constructors");
        var bladeBonus=(double[])typeof(BladeSongDungeons).GetField("ExpLevelBonus",Static)!.GetValue(null)!;
        var bladePenalty=(double[])typeof(BladeSongDungeons).GetField("ExpPenaltyTable",Static)!.GetValue(null)!;
        return new{Schema=1,SourceCommit="68d38fbd5e2a26e6cbef6a500325a27299ddac1f",Routes=routes,Rooms=rooms,MonsterExperience=monsterExp,DifficultyRates=difficulty,LevelPenalties=penalty,BladeBonus=bladeBonus,BladePenalty=bladePenalty,ModCoins=coins,Templates=templates};
    }
}
