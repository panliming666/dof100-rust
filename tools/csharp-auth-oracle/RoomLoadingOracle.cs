using System.Reflection;
using System.Text.Json;
using System.Text.Json.Nodes;
using FreshRoot;
using MySqlConnector;

internal static class NativeRoomLoadingOracle
{
    private const BindingFlags Private=BindingFlags.Instance|BindingFlags.NonPublic;
    internal const int Count=43;
    internal static object View(GameSession s)=>new{
        PaidRevivalEntryTicks=s.PaidRevivalEntry.UtcTicks,
        DestroyedQuestObjects=s.DestroyedQuestObjects.GroupBy(p=>p.Key.Map).ToDictionary(group=>group.Key,group=>group.ToDictionary(p=>p.Key.Code,p=>p.Value)),
        s.Phase,s.Town,s.Area,s.X,s.Y,s.Dir,s.PreDungeonTown,s.PreDungeonArea,s.PreDungeonX,s.PreDungeonY,s.PreDungeonDir,s.DungeonId,s.DungeonDifficulty,s.MapId,s.Room,PendingRoom=s.PendingRoom is {} p?new uint[]{p.X,p.Y,p.Map}:null,
        LoadedRooms=s.LoadedRooms.Select(p=>new uint[]{p.Key.X,p.Key.Y,p.Value}).ToArray(),
        DungeonEnteredAtTicks=s.DungeonEnteredAt.UtcTicks,RoomKills=s.RoomKills.Order().ToArray(),
        KilledByMap=s.KilledByMap.ToDictionary(p=>p.Key,p=>p.Value.Order().ToArray()),PickedDrops=s.PickedDrops.Order().ToArray(),GroundDrops=s.GroundDrops.ToDictionary(p=>p.Key,p=>new{p.Value.Key,p.Value.Scene,p.Value.Item,p.Value.Count,p.Value.Map,p.Value.Picked,p.Value.Slot,p.Value.Raw,CoinSource=p.Value.CoinSource is {} coin?new{coin.Owner,coin.Run,coin.Dungeon,coin.Room}:null}),s.SpecialPeerReadyMap,s.SpecialPeerPublishedMap,s.Kills,s.Op43Count,
        s.Op31Sent,s.SettlementStarted,s.SettlementPublished,Cards=NativeOrdinaryThreeSettlementOracle.Cards(s),s.PlayerDead,s.PcRoomBuff,s.PrivilegeBuffEntry,RoomLoad=s.RoomLoad!=null,s.NeedTownAvatarResend,s.TownAvatarRefreshPending,s.PotionReadyAt,s.PendingStoryObject,AcceptedQuests=s.AcceptedQuests.ToArray(),s.BackpackInitSent,s.ChannelEntryAreaPending,s.InLoginRoom,s.SeriaEntryTown,s.SeriaDoorSentUntil,s.SeriaMotion,PendingStoryWalk=s.PendingStoryWalk is {} walk?new{walk.Owner,walk.Quest,walk.Town,walk.Area,walk.Tick}:null,s.ActiveDungeonRoute,s.SirocoChainQuest,s.EntryPetSerial,s.MaterialRunPaid,s.PetFatiguePaid};
    private static JsonElement World(string connection){using var db=new MySqlConnection(connection);db.Open();using var cmd=new MySqlCommand("SELECT globals_json FROM cn100_world WHERE singleton=1",db);return JsonSerializer.Deserialize<JsonElement>((string)cmd.ExecuteScalar()!);}
    private static CharRow Physical(string connection,int id){using var db=new MySqlConnection(connection);db.Open();using var cmd=new MySqlCommand("SELECT snapshot_json FROM cn100_characters WHERE character_id=@id",db);cmd.Parameters.AddWithValue("@id",id);return JsonSerializer.Deserialize<CharRow>((string)cmd.ExecuteScalar()!)!;}
    private static async Task<byte[][]> Frames(MemoryStream stream){stream.Position=0;var frames=new List<byte[]>();while(stream.Position<stream.Length)frames.Add(await Wire.ReadServerFrameAsync(stream,CancellationToken.None));return frames.ToArray();}
    private static void Clear(MemoryStream stream){stream.SetLength(0);stream.Position=0;}
    private static void Contract(CharStore store,string owner){
        var old=typeof(CharStore).GetField("_file",Private)!.GetValue(store)!;var next=old.GetType().GetMethod("StageRoster")!.Invoke(old,null)!;var property=old.GetType().GetProperty("PremiumExpirations")!;
        var copy=new Dictionary<string,Dictionary<byte,long>>((Dictionary<string,Dictionary<byte,long>>)property.GetValue(old)!){[owner]=new(){{27,DateTimeOffset.UtcNow.ToUnixTimeSeconds()+3600}}};property.SetValue(next,copy);typeof(CharStore).GetMethod("SaveFile",Private)!.Invoke(store,[next]);
    }
    internal static async Task<object> Read(string connection,FileLog log,string output,CharRow prototype){
        var cases=new List<object>();var dispatch=typeof(GameServer).GetMethod("DispatchAsync",Private)!;var unregister=typeof(GameServer).GetMethod("UnregisterOnline",Private)!;var current=typeof(GameServer).GetMethod("CurrentPlayer",Private)!;
        var refresh=typeof(GameServer).GetMethod("RefreshDailyFatigueAsync",Private)!;var projection=typeof(GameServer).GetMethod("ReconcileTicketProjectionAsync",Private)!;var privilege=typeof(GameServer).GetMethod("FestivalDiscount",Private)!;
        var commit=typeof(CharStore).GetMethod("CommitCharacterState",Private,null,[typeof(CharRow),typeof(string)],null)!;
        for(int variant=0;variant<Count;variant++){
            var fixture=NativeGameOracle.PreviewStore(connection,log,Path.Combine(output,"room-loading-preview"));var preview=Environment.GetEnvironmentVariable("CN100_PREVIEW_CONNECTION")!;
            var route=TutorialCatalog.Routes[variant<18?variant:0];var created=fixture.Store.CreateCharacter(prototype.AccountId,"加载源角色",route.Job,1,(byte)route.Grow)??throw new InvalidOperationException("Actual room fixture creation failed");
            NativeGuildOracle.Seed(fixture.Store,created,0);created=NativeSocialStateOracle.Seed(fixture.Store,created,0);
            {var state=JsonNode.Parse(created.StateJson)!.AsObject();state["tutorial_finished"]=false;created=(CharRow)commit.Invoke(fixture.Store,[created,state.ToJsonString()])!;}
            if(variant==40)Contract(fixture.Store,created.AccountId);
            var game=new GameServer(fixture.Config,fixture.Store,log,new AuthPending());using var stream=new MemoryStream();var session=new GameSession{Authed=true,Account=created.AccountId,Roster=fixture.Store.ListCharacters(created.AccountId),Phase="Roster",Stream=stream,GamePort=10019,Perks=SoloPerks.Legacy,IsLoopback=true};
            try{
                await (Task)dispatch.Invoke(game,[stream,session,"room-source-c4",(ushort)4,BitConverter.GetBytes(checked((ushort)session.Roster.FindIndex(row=>row.Id==created.Id)))])!;var selection=await Frames(stream);Clear(stream);
                await (Task)dispatch.Invoke(game,[stream,session,"room-source-c120",(ushort)120,Array.Empty<byte>()])!;var entry=await Frames(stream);Clear(stream);
                if(session.Phase!="DungeonSelect"||session.MapId==0)throw new InvalidOperationException($"Real C120 did not prepare tutorial route {variant}");
                if(variant is 18 or 19){await (Task)dispatch.Invoke(game,[stream,session,"room-source-first-c37",(ushort)37,Array.Empty<byte>()])!;Clear(stream);}
                if(variant==20)session.Phase="Town";
                if(variant==21)session.Phase="Roster";
                if(variant==22)session.DungeonId=0;
                if(variant==23)session.MapId=0;
                if(variant==24)session.Selected=null;
                if(variant==25)session.Account="room_other_owner";
                if(variant==26)session.Authed=false;
                if(variant==27)unregister.Invoke(game,[session]);
                if(variant is >=28 and <=31){session.LoadedRooms[(4,5)]=999;session.LoadedRooms[(8,9)]=777;session.PendingRoom=variant==28?(2,3,session.MapId):variant==29?(2,3,session.MapId+1):variant==31?(4,5,session.MapId):null;}
                if(variant==32){session.Perks=new SoloPerks(1,false);session.PcRoomBuff=1249;}
                if(variant==33){session.Perks=default;session.PcRoomBuff=1249;}
                if(variant==34){session.Perks=new SoloPerks(3,false);session.PcRoomBuff=1250;}
                if(variant==35)session.PcRoomBuff=uint.MaxValue;
                if(variant==36)session.PlayerDead=true;
                if(variant==37)session.PrivilegeBuffEntry=session.DungeonEnteredAt.UtcTicks;
                if(variant==38){session.RoomKills.UnionWith(new uint[]{1,2,77});session.KilledByMap[session.MapId]=new(){1,2};session.KilledByMap[999]=new(){88};session.Kills=3;session.Op43Count=7;}
                if(variant==39){await (Task)dispatch.Invoke(game,[stream,session,"room-source-c7",(ushort)7,Array.Empty<byte>()])!;Clear(stream);}
                if(variant==41){session.PendingRoom=(255,254,session.MapId);session.SettlementStarted=true;session.SettlementPublished=true;}
                if(variant==42){
                    await (Task)dispatch.Invoke(game,[stream,session,"room-source-return42",(ushort)42,Array.Empty<byte>()])!;Clear(stream);
                    var area=new byte[10];BitConverter.GetBytes(38u).CopyTo(area,0);area[4]=2;BitConverter.GetBytes((ushort)1677).CopyTo(area,5);BitConverter.GetBytes((ushort)222).CopyTo(area,7);area[9]=5;
                    await (Task)dispatch.Invoke(game,[stream,session,"room-source-ordinary-gate36",(ushort)36,area])!;Clear(stream);
                    if(session.Town!=38||session.Area!=2)throw new InvalidOperationException("Real C36 did not reach ordinary gate2");
                    var request=new byte[21];BitConverter.GetBytes(3u).CopyTo(request,0);await (Task)dispatch.Invoke(game,[stream,session,"room-source-ordinary16",(ushort)16,request])!;entry=await Frames(stream);Clear(stream);
                    if(session.Phase!="DungeonSelect"||session.DungeonId!=3||session.MapId==0)throw new InvalidOperationException("Real C42/C16 ordinary dungeon3 entry failed");
                }
                var physicalInput=Physical(preview,created.Id);var before=View(session);var inputWorld=World(preview);var hasSelected=session.Selected!=null;var owns=(bool)current.Invoke(game,[session])!;var now=DateTimeOffset.UtcNow.ToUnixTimeSeconds();
                var enabled=(bool)privilege.Invoke(game,[session])!;var until=session.PrivilegeTo.ToUnixTimeSeconds();byte[] body=variant%2==0?Array.Empty<byte>():new byte[]{255,0,1,2,3,255};
                // These are the same predecessors invoked by HandleAsync before DispatchAsync.
                await (Task)refresh.Invoke(game,[stream,session])!;await (Task)projection.Invoke(game,[stream,session,(ushort)37])!;
                await (Task)dispatch.Invoke(game,[stream,session,"room-source-c37",(ushort)37,body])!;
                cases.Add(new{Name=$"room-loading-{variant}",Variant=variant,Now=now,Route=route,Input=physicalInput,Final=Physical(preview,created.Id),InputWorld=inputWorld,AfterWorld=World(preview),Selected=hasSelected,CurrentOwner=owns,BeforeRuntime=before,Runtime=View(session),HasRoom=session.Perks.HasRoom,RoomType=session.Perks.RoomType,SkillContract=fixture.Store.PremiumExpirations(created.AccountId).GetValueOrDefault((byte)27)>now,PrivilegeEnabled=enabled,PrivilegeUntil=until,RequestBody=body,SelectionFrames=selection,EntryFrames=entry,Frames=await Frames(stream)});
            }finally{session.Stream=null;unregister.Invoke(game,[session]);}
        }
        var pcCases=new List<object>();var pc=typeof(GameServer).GetMethod("SendPcRoomBuffAsync",Private)!;
        var pcFixture=NativeGameOracle.PreviewStore(connection,log,Path.Combine(output,"room-pc-preview"));var pcGame=new GameServer(pcFixture.Config,pcFixture.Store,log,new AuthPending());
        foreach(var at in new[]{new DateTimeOffset(2026,12,31,21,59,59,TimeSpan.Zero),new DateTimeOffset(2026,12,31,22,0,0,TimeSpan.Zero),new DateTimeOffset(2000,2,29,22,0,0,TimeSpan.Zero)})foreach(int room in new[]{0,1,2,3})foreach(uint old in new[]{0u,1249u,1250u,uint.MaxValue}){
            using var stream=new MemoryStream();var session=new GameSession{Perks=new SoloPerks(room,false),PcRoomBuff=old,Stream=stream};await (Task)pc.Invoke(pcGame,[stream,session,"room-pc-frozen",at])!;
            pcCases.Add(new{Now=at.ToUnixTimeSeconds(),RoomType=session.Perks.RoomType,Previous=old,Current=session.PcRoomBuff,Frames=await Frames(stream)});
        }
        Console.WriteLine($"CSHARP_ROOM_LOADING_SOURCE_PASS cases={cases.Count} routes=18 ordinary=3 pc-cases={pcCases.Count} dispatch=actual predecessors=HandleAsync first,replay,late,pending,pcbuff,dead,privilege=actual");
        return new{Metadata=NativeRoomLoadingMetadata.Read(),Cases=cases,PcCases=pcCases};
    }
}
