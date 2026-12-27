using System.Reflection;
using System.Text.Json;
using System.Text.Json.Nodes;
using FreshRoot;
using MySqlConnector;

internal static class NativeTutorialBootstrapOracle
{
    private const BindingFlags Private=BindingFlags.Instance|BindingFlags.NonPublic;
    internal const int RouteCount=18;
    internal const int Count=26;
    private static JsonElement World(string connection){using var db=new MySqlConnection(connection);db.Open();using var cmd=new MySqlCommand("SELECT globals_json FROM cn100_world WHERE singleton=1",db);return JsonSerializer.Deserialize<JsonElement>((string)cmd.ExecuteScalar()!);}
    private static CharRow Physical(string connection,int id){using var db=new MySqlConnection(connection);db.Open();using var cmd=new MySqlCommand("SELECT snapshot_json FROM cn100_characters WHERE character_id=@id",db);cmd.Parameters.AddWithValue("@id",id);return JsonSerializer.Deserialize<CharRow>((string)cmd.ExecuteScalar()!)!;}
    private static object View(GameSession s)=>new{ s.Phase,s.Town,s.Area,s.X,s.Y,s.Dir,s.DungeonId,s.DungeonDifficulty,s.MapId,s.Room,s.PreDungeonTown,s.PreDungeonArea,s.PreDungeonX,s.PreDungeonY,s.PreDungeonDir,PendingRoom=s.PendingRoom is {} p?new uint[]{p.X,p.Y,p.Map}:null,s.BackpackInitSent};
    private static async Task<byte[][]> Frames(MemoryStream stream){stream.Position=0;var frames=new List<byte[]>();while(stream.Position<stream.Length)frames.Add(await Wire.ReadServerFrameAsync(stream,CancellationToken.None));return frames.ToArray();}
    internal static async Task<object> Read(string connection,FileLog log,string output,CharRow prototype){
        var cases=new List<object>();var dispatch=typeof(GameServer).GetMethod("DispatchAsync",Private)!;var unregister=typeof(GameServer).GetMethod("UnregisterOnline",Private)!;
        var commit=typeof(CharStore).GetMethod("CommitCharacterState",Private,null,[typeof(CharRow),typeof(string)],null)!;
        for(int variant=0;variant<Count;variant++){
            var fixture=NativeGameOracle.PreviewStore(connection,log,Path.Combine(output,"tutorial-bootstrap-preview"));
            var route=TutorialCatalog.Routes[variant<RouteCount?variant:0];
            var created=fixture.Store.CreateCharacter(prototype.AccountId,"教程源角色",route.Job,1,(byte)route.Grow)??throw new InvalidOperationException("Actual starter creation failed for tutorial fixture");
            NativeGuildOracle.Seed(fixture.Store,created,0);created=NativeSocialStateOracle.Seed(fixture.Store,created,0);
            {var state=JsonNode.Parse(created.StateJson)!.AsObject();state["tutorial_finished"]=variant==18;created=(CharRow)commit.Invoke(fixture.Store,[created,state.ToJsonString()])!;}
            if(variant==0){var state=JsonNode.Parse(created.StateJson)!.AsObject();state["inventory"]!.AsArray().Add(new JsonArray(363,3033,23));created=(CharRow)commit.Invoke(fixture.Store,[created,state.ToJsonString()])!;}
            var initial=fixture.Store.ListCharacters(created.AccountId).Single();var beforeWorld=World(Environment.GetEnvironmentVariable("CN100_PREVIEW_CONNECTION")!);
            var game=new GameServer(fixture.Config,fixture.Store,log,new AuthPending());using var stream=new MemoryStream();
            var session=new GameSession{Authed=true,Account=created.AccountId,Roster=fixture.Store.ListCharacters(created.AccountId),Phase="Roster",Stream=stream,GamePort=10019,Perks=SoloPerks.Legacy,IsLoopback=true};
            try{
                await (Task)dispatch.Invoke(game,[stream,session,"tutorial-source-select",(ushort)4,BitConverter.GetBytes(checked((ushort)session.Roster.FindIndex(r=>r.Id==created.Id)))])!;
                var selection=await Frames(stream);stream.SetLength(0);stream.Position=0;
                var row=session.Selected??throw new InvalidOperationException("Original tutorial fixture failed C4");
                if(variant==19)session.Selected=null;
                if(variant==20)session.Account="social_other_owner";
                if(variant==21){session.Selected=null;session.Authed=false;}
                if(variant==22)session.Phase="Dungeon";
                if(variant==23)session.Phase="Selected";
                if(variant==24)session.Phase="TutorialPreview";
                if(variant==25)unregister.Invoke(game,[session]);
                var before=View(session);var roomBefore=NativeRoomLoadingOracle.View(session);var inputWorld=World(Environment.GetEnvironmentVariable("CN100_PREVIEW_CONNECTION")!);var physicalInput=Physical(Environment.GetEnvironmentVariable("CN100_PREVIEW_CONNECTION")!,created.Id);long now=DateTimeOffset.UtcNow.ToUnixTimeSeconds();
                byte[] request=variant%2==0?Array.Empty<byte>():new byte[]{255,0,1,2,3};
                await (Task)dispatch.Invoke(game,[stream,session,"tutorial-source-c120",(ushort)120,request])!;
                var frames=await Frames(stream);var final=fixture.Store.ListCharacters(created.AccountId).Single();
                cases.Add(new{Name=$"tutorial-bootstrap-{variant}",Variant=variant,Now=now,Route=route,InitialRow=initial,BeforeWorld=beforeWorld,Row=row,PhysicalInputRow=physicalInput,InputWorld=inputWorld,AfterWorld=World(Environment.GetEnvironmentVariable("CN100_PREVIEW_CONNECTION")!),Account=session.Account,Authed=session.Authed,Selected=variant is not (19 or 21),CurrentOwner=variant is not (19 or 20 or 21 or 25),AdventureName=session.AdventureGroup??"",AdventureLevel=Convert.ToInt32(typeof(GameServer).GetMethod("NativeAdventureLevelFor",Private)!.Invoke(game,[session])),BeforeSession=before,Session=View(session),RoomBefore=roomBefore,RoomAfter=NativeRoomLoadingOracle.View(session),FinalRow=final,PhysicalFinalRow=Physical(Environment.GetEnvironmentVariable("CN100_PREVIEW_CONNECTION")!,created.Id),RequestBody=request,SelectionFrames=selection,Frames=frames});
            }finally{session.Stream=null;unregister.Invoke(game,[session]);}
        }
        Console.WriteLine($"CSHARP_TUTORIAL_BOOTSTRAP_SOURCE_PASS cases={cases.Count} routes={RouteCount} c4=actual c120=actual-dispatch guards=finished,no-selected,cross-owner,unauthed,dungeon,selected,preview,retired");
        return new{Metadata=NativeTutorialMetadata.Read(),Cases=cases};
    }
}
