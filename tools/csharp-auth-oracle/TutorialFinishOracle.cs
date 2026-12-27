using System.Reflection;
using System.Text.Json;
using System.Text.Json.Nodes;
using FreshRoot;
using MySqlConnector;

internal static class NativeTutorialFinishOracle
{
    private const BindingFlags Private=BindingFlags.Instance|BindingFlags.NonPublic;
    private static CharRow Physical(string connection,int id){using var db=new MySqlConnection(connection);db.Open();using var cmd=new MySqlCommand("SELECT snapshot_json FROM cn100_characters WHERE character_id=@id",db);cmd.Parameters.AddWithValue("@id",id);return JsonSerializer.Deserialize<CharRow>((string)cmd.ExecuteScalar()!)!;}
    private static string WorldHash(string connection){using var db=new MySqlConnection(connection);db.Open();using var cmd=new MySqlCommand("SELECT globals_json FROM cn100_world WHERE singleton=1",db);string json=(string)cmd.ExecuteScalar()!;return Convert.ToHexString(System.Security.Cryptography.SHA256.HashData(System.Text.Encoding.UTF8.GetBytes(json)));}
    private static async Task<byte[][]> Frames(MemoryStream stream){stream.Position=0;var frames=new List<byte[]>();while(stream.Position<stream.Length)frames.Add(await Wire.ReadServerFrameAsync(stream,CancellationToken.None));return frames.ToArray();}
    internal static Task<object> Read(string connection,FileLog log,string output,CharRow prototype)=>ReadCommands(connection,log,output,prototype,false);
    internal static Task<object> ReadBoss(string connection,FileLog log,string output,CharRow prototype)=>ReadCommands(connection,log,output,prototype,true);
    private static async Task<object> ReadCommands(string connection,FileLog log,string output,CharRow prototype,bool boss){
        var cases=new List<object>();var dispatch=typeof(GameServer).GetMethod("DispatchAsync",Private)!;var core=typeof(GameServer).GetMethod("DispatchCoreAsync",Private)!;var unregister=typeof(GameServer).GetMethod("UnregisterOnline",Private)!;var current=typeof(GameServer).GetMethod("CurrentPlayer",Private)!;var commit=typeof(CharStore).GetMethod("CommitCharacterState",Private,null,[typeof(CharRow),typeof(string)],null)!;
        for(int routeIndex=0;routeIndex<TutorialCatalog.Routes.Length;routeIndex++)for(int variant=0;variant<5;variant++){
            var route=TutorialCatalog.Routes[routeIndex];var fixture=NativeGameOracle.PreviewStore(connection,log,Path.Combine(output,"tutorial-finish-preview"));string sql=Environment.GetEnvironmentVariable("CN100_PREVIEW_CONNECTION")!;
            var created=fixture.Store.CreateCharacter(prototype.AccountId,"完成源角色",route.Job,1,(byte)route.Grow)??throw new InvalidDataException("Actual tutorial finish creation rejected");NativeGuildOracle.Seed(fixture.Store,created,0);created=NativeSocialStateOracle.Seed(fixture.Store,created,0);
            {var state=JsonNode.Parse(created.StateJson)!.AsObject();state["tutorial_finished"]=false;created=(CharRow)commit.Invoke(fixture.Store,[created,state.ToJsonString()])!;}
            var game=new GameServer(fixture.Config,fixture.Store,log,new AuthPending());using var stream=new MemoryStream();var session=new GameSession{Authed=true,Account=created.AccountId,Roster=fixture.Store.ListCharacters(created.AccountId),Stream=stream,Phase="Roster",GamePort=10019,Perks=SoloPerks.Legacy,IsLoopback=true};int command=0;bool emptyBossRoom=false;
            async Task Send(ushort op,byte[] body){stream.SetLength(0);stream.Position=0;await (Task)dispatch.Invoke(game,[stream,session,"tutorial-finish-setup",op,body])!;}
            async Task Capture(byte[] body,string kind){
                stream.SetLength(0);stream.Position=0;var row=Physical(sql,created.Id);var before=NativeRoomLoadingOracle.View(session);var world=WorldHash(sql);bool owns=(bool)current.Invoke(game,[session])!;
                ushort opcode=boss?(ushort)117:(ushort)46;await (Task)core.Invoke(game,[stream,session,"tutorial-finish-core",opcode,body,null,null])!;
                cases.Add(new{Name=$"tutorial-{(boss?"boss-check":"finish")}-{routeIndex}-{variant}-{command++}-{kind}",Route=routeIndex,Variant=variant,Kind=kind,Opcode=opcode,Body=body,CurrentOwner=owns,BossRoomWasEmpty=emptyBossRoom,PhysicalBeforeRow=row,PhysicalAfterRow=Physical(sql,created.Id),RuntimeBefore=before,RuntimeAfter=NativeRoomLoadingOracle.View(session),BeforeWorldHash=world,AfterWorldHash=WorldHash(sql),Frames=await Frames(stream)});
            }
            try{
                await Send(4,BitConverter.GetBytes(checked((ushort)session.Roster.FindIndex(row=>row.Id==created.Id))));await Send(120,Array.Empty<byte>());
                if(variant!=0)await Send(37,Array.Empty<byte>());
                uint targetActor=0;
                if(variant is 2 or 3||boss&&variant==4){
                    var tile=route.Dungeon==7115?TutorialCatalog.Find(route.Dungeon).Rooms.Single(room=>room.Id==53130):TutorialCatalog.Find(route.Dungeon).Rooms.First(room=>room.X==TutorialCatalog.Find(route.Dungeon).BossX&&room.Y==TutorialCatalog.Find(route.Dungeon).BossY);
                    if(session.MapId!=tile.Id){await Send(45,new byte[]{tile.X,tile.Y});await Send(37,Array.Empty<byte>());}
                    var enemies=route.Dungeon==7115?Enumerable.Range(416,5).Select(actor=>(uint)actor):TutorialCatalog.Map(session.MapId).Enemies.Select(actor=>(uint)actor);
                    emptyBossRoom=!enemies.Any();
                    targetActor=route.Dungeon==7115?420u:TutorialCatalog.Map(session.MapId).Monsters.Where(monster=>monster.Length>3&&(monster[3]==3||monster[3]==8)).Select(monster=>(uint)monster[0]).LastOrDefault(enemies.LastOrDefault());
                    foreach(uint actor in enemies)if(!boss||variant==3||actor!=targetActor)await Send(39,BitConverter.GetBytes(actor));
                    if((!boss||variant==3)&&!session.Op31Sent)throw new InvalidDataException("Actual tutorial boss fixture did not publish N31");
                    if(boss&&variant!=3&&!emptyBossRoom&&session.Op31Sent)throw new InvalidDataException("Actual tutorial boss fixture cleared before the final reported actor");
                    if(emptyBossRoom&&!session.Op31Sent)throw new InvalidDataException("Actual empty tutorial boss room did not complete through C37");
                    if(variant==3){var saved=session.Selected!;var state=JsonNode.Parse(saved.StateJson)!.AsObject();state["tutorial_finished"]=false;session.Selected=(CharRow)commit.Invoke(fixture.Store,[saved,state.ToJsonString()])!;}
                }
                if(variant==4)session.Phase="Town"; // Read-only dispatcher boundary probe, not a manufactured successful return.
                byte[] body=variant%2==0?Array.Empty<byte>():new byte[]{255,46,0,1,2,3,4,5,6};
                if(boss){body=variant switch{0=>Array.Empty<byte>(),1=>new byte[39],2=>new byte[4],3=>new byte[]{1,2,3},_=>new byte[44]};if(body.Length>=4)BitConverter.GetBytes(variant==1?ushort.MaxValue:checked((ushort)targetActor)).CopyTo(body,2);}
                await Capture(body,"first");await Capture(body,"repeat");
                if(routeIndex==0&&variant==4){session.Authed=false;await Capture(body,"unauthed");session.Authed=true;var owner=session.Account;session.Account="tutorial_finish_foreign";await Capture(body,"cross-owner");session.Account=owner;unregister.Invoke(game,[session]);await Capture(body,"retired");}
            }finally{session.Stream=null;unregister.Invoke(game,[session]);}
        }
        Console.WriteLine(boss?$"CSHARP_TUTORIAL_BOSS_CHECK_SOURCE_PASS cases={cases.Count} routes=18 dispatcher=actual-core setup=actual-room-kills actor=offset2 response=N115-then-conditional-N31 experience=none repeat=actual":$"CSHARP_TUTORIAL_FINISH_SOURCE_PASS cases={cases.Count} routes=18 dispatcher=actual-core setup=actual-C4-C120-C37-C45-C39 phase-body=source marker=durable settlement-ack=none repeat=actual");
        return new{Cases=cases};
    }
}
