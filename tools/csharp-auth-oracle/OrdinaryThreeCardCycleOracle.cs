using System.Reflection;
using System.Text.Json;
using System.Text.Json.Nodes;
using FreshRoot;
using MySqlConnector;

internal static class NativeOrdinaryThreeCardCycleOracle
{
    private const BindingFlags Private=BindingFlags.Instance|BindingFlags.NonPublic;
    internal const int Count=2;
    private static JsonElement World(string connection){using var db=new MySqlConnection(connection);db.Open();using var cmd=new MySqlCommand("SELECT globals_json FROM cn100_world WHERE singleton=1",db);return JsonSerializer.Deserialize<JsonElement>((string)cmd.ExecuteScalar()!);}
    private static CharRow Physical(string connection,int id){using var db=new MySqlConnection(connection);db.Open();using var cmd=new MySqlCommand("SELECT snapshot_json FROM cn100_characters WHERE character_id=@id",db);cmd.Parameters.AddWithValue("id",id);return JsonSerializer.Deserialize<CharRow>((string)cmd.ExecuteScalar()!)!;}
    private static JsonElement? Mailbox(CharStore store){var bytes=store.ReadNativeDocument("auction-mailbox");return bytes==null?null:JsonSerializer.Deserialize<JsonElement>(bytes);}
    private static JsonElement? Cache(GameServer game){var cache=typeof(GameServer).GetField("_auctionState",Private)!.GetValue(game);return cache==null?null:JsonSerializer.SerializeToElement(cache);}
    internal static CharRow Seed(CharStore store,CharRow prototype,int variant){if(variant is <0 or >=Count)throw new ArgumentOutOfRangeException(nameof(variant));return NativeOrdinaryThreeCardClaimOracle.Seed(store,prototype,1);}
    internal static async Task<object> Read(string connection,FileLog log,string output,CharRow prototype){
        var cases=new List<object>();var dispatch=typeof(GameServer).GetMethod("DispatchAsync",Private)!;var core=typeof(GameServer).GetMethod("DispatchCoreAsync",Private)!;var unregister=typeof(GameServer).GetMethod("UnregisterOnline",Private)!;var current=typeof(GameServer).GetMethod("CurrentPlayer",Private)!;var commit=typeof(CharStore).GetMethod("CommitCharacterState",Private,null,[typeof(CharRow),typeof(string)],null)!;
        for(int variant=0;variant<Count;variant++){
            var fixture=NativeGameOracle.PreviewStore(connection,log,Path.Combine(output,"ordinary-three-card-cycle-preview"));var seed=Seed(fixture.Store,prototype,variant);string sql=Environment.GetEnvironmentVariable("CN100_PREVIEW_CONNECTION")!;var game=new GameServer(fixture.Config,fixture.Store,log,new AuthPending());using var stream=new NativeOrdinaryThreeCardFlowOracle.CheckpointStream();var s=new GameSession{Authed=true,Account=seed.AccountId,Roster=fixture.Store.ListCharacters(seed.AccountId),Phase="Roster",Stream=stream,GamePort=10019,Perks=SoloPerks.Legacy,IsLoopback=true};
            object View()=>new{Row=s.Selected,PhysicalRow=Physical(sql,seed.Id),World=World(sql),Runtime=NativeRoomLoadingOracle.View(s),Cards=NativeOrdinaryThreeSettlementOracle.Cards(s),Mailbox=Mailbox(fixture.Store),Cache=Cache(game)};
            async Task<byte[][]> Call(ushort op,byte[] body){stream.Reset();await(Task)dispatch.Invoke(game,[stream,s,"ordinary-three-card-cycle",op,body])!;return stream.Seen.Select(f=>f.ToArray()).ToArray();}
            async Task<object> Claim(ushort op,byte[] body,string name){var before=View();var clock=DateTimeOffset.UtcNow;bool owner=(bool)current.Invoke(game,[s])!;object? prefix=null;byte[][]? prefixFrames=null;stream.Reset();stream.Frame=frame=>{if(prefix==null&&frame[0]==1&&BitConverter.ToUInt16(frame,1)==72&&frame.AsSpan(16).StartsWith(new byte[]{1,1})){prefix=View();prefixFrames=stream.Seen.Select(f=>f.ToArray()).ToArray();}};string? error=null;try{var args=new object?[core.GetParameters().Length];args[0]=stream;args[1]=s;args[2]="ordinary-three-card-cycle-claim";args[3]=op;args[4]=body;await(Task)core.Invoke(game,args)!;}catch(Exception e){error=e.GetBaseException().GetType().FullName;}var after=DateTimeOffset.UtcNow;var final=View();var frames=stream.Seen.Select(f=>f.ToArray()).ToArray();return new{Name=name,Opcode=op,Body=body,Before=before,After=prefix??final,Final=final,Frames=prefixFrames??frames,TailFrames=frames.Skip(prefixFrames?.Length??frames.Length).ToArray(),TownExitRequested=prefix!=null,CurrentOwner=owner,Now=clock.ToUnixTimeSeconds(),ClockAfter=after.ToUnixTimeSeconds(),NowTicks=clock.UtcTicks,ClockAfterTicks=after.UtcTicks,Exception=error};}
            try{
                var selection=await Call(4,BitConverter.GetBytes(checked((ushort)s.Roster.FindIndex(r=>r.Id==seed.Id))));s.Phase="Town";s.Town=38;s.Area=2;s.X=300;s.Y=250;s.Dir=5;
                if(variant==1){var root=JsonNode.Parse(s.Selected!.StateJson)!.AsObject();root["inventory"]=new JsonArray(Enumerable.Range(9,32).Select(slot=>(JsonNode)new JsonArray(slot,14400,1)).ToArray());s.Selected=(CharRow?)commit.Invoke(fixture.Store,[fixture.Store.FindCharacter(seed.Id),root.ToJsonString()])??throw new InvalidDataException("Original full-bag card cycle rejected");}
                var entries=new List<object>();
                for(int entry=0;entry<2;entry++){
                    var beforeEntry=View();var enter=await Call(16,[3,0,0,0,0]);if(s.Phase!="DungeonSelect"||s.DungeonId!=3)throw new InvalidDataException("Original ordinary card cycle entry denied");var selected=View();var loading=await Call(37,[]);int killed=0;
                    foreach(int index in new[]{0,1,3,4,2,4,5}){var rooms=Packets.DungeonRooms(3);uint map=rooms[index];if(s.MapId!=map){Packets.TryOrdinaryRoomCoordinates(3,index,map,out var x,out var y);await Call(45,[x,y]);await Call(37,[]);if(s.MapId!=map||s.Phase!="Dungeon")throw new InvalidDataException("Original ordinary card cycle walk denied");}foreach(var actor in Packets.BaseRoomMonsters(map)){if(s.KilledByMap.TryGetValue(map,out var dead)&&dead.Contains(actor.Item1))continue;await Call(39,BitConverter.GetBytes((uint)actor.Item1));killed++;}}
                    if(killed!=32||!s.SettlementStarted||s.SettlementPublished)throw new InvalidDataException("Original complete card cycle boss clear not established");
                    var result=await Call(46,[]);var afterResult=View();long scrollNowTicks=DateTimeOffset.UtcNow.UtcTicks;var scroll=await Call(69,[]);var afterScroll=View();if(!s.CardScrollReady)throw new InvalidDataException("Original card cycle C69 scroll initialization denied");long layoutNowTicks=DateTimeOffset.UtcNow.UtcTicks;var layout=await Call(70,[]);var afterLayout=View();long uiClockAfterTicks=DateTimeOffset.UtcNow.UtcTicks;if(!s.CardLayoutReady)throw new InvalidDataException("Original card cycle C70 layout initialization denied");int fatigue=CharStore.GetFatigue(s.Selected!);var commands=new List<object>{await Claim(71,[0],"free"),await Claim(71,[0],"free-repeat")};
                    // Full bags use original free-mail fallback; paid gear has
                    // no mail fallback, so keep this real failure in the trace.
                    commands.Add(await Claim(71,[1,1],"paid-or-full"));commands.Add(await Claim(72,[1,1],"return-town"));
                    if(s.Phase!="Town")throw new InvalidDataException("Original card cycle return failed");var town=View();var ready=await Call(1715,[]);var afterReady=View();entries.Add(new{Index=entry,BeforeEntry=beforeEntry,AfterSelection=selected,AfterResult=afterResult,AfterScroll=afterScroll,AfterLayout=afterLayout,ScrollNowTicks=scrollNowTicks,LayoutNowTicks=layoutNowTicks,UiClockAfterTicks=uiClockAfterTicks,RemainingFatigue=fatigue,GmPanelRates.FreeFatigue,EntryFrames=enter,LoadingFrames=loading,Killed=killed,ResultFrames=result,ScrollFrames=scroll,LayoutFrames=layout,Commands=commands,Town=town,ReadyFrames=ready,AfterReady=afterReady});
                }
                cases.Add(new{Name=$"ordinary3-card-cycle-{variant}",Variant=variant,FixtureKind="actual-two-six-room-clears",SelectionFrames=selection,Entries=entries,Final=View()});
            }finally{s.Stream=null;unregister.Invoke(game,[s]);}
        }
        Console.WriteLine($"CSHARP_ORDINARY3_CARD_CYCLE_SOURCE_PASS families={cases.Count} entries=4 actual-kills=128 card-receipts=entry-specific return=72-42-ready-16");return new{Cases=cases};
    }
}
