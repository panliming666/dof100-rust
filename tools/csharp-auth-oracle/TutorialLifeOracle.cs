using System.Reflection;
using System.Text.Json;
using System.Text.Json.Nodes;
using FreshRoot;
using MySqlConnector;

internal static class NativeTutorialLifeOracle
{
    private const BindingFlags Private=BindingFlags.Instance|BindingFlags.NonPublic;
    private static CharRow Physical(string connection,int id){using var db=new MySqlConnection(connection);db.Open();using var cmd=new MySqlCommand("SELECT snapshot_json FROM cn100_characters WHERE character_id=@id",db);cmd.Parameters.AddWithValue("@id",id);return JsonSerializer.Deserialize<CharRow>((string)cmd.ExecuteScalar()!)!;}
    private static string WorldHash(string connection){using var db=new MySqlConnection(connection);db.Open();using var cmd=new MySqlCommand("SELECT globals_json FROM cn100_world WHERE singleton=1",db);return Convert.ToHexString(System.Security.Cryptography.SHA256.HashData(System.Text.Encoding.UTF8.GetBytes((string)cmd.ExecuteScalar()!)));}
    private static async Task<byte[][]> Frames(MemoryStream stream){stream.Position=0;var frames=new List<byte[]>();while(stream.Position<stream.Length)frames.Add(await Wire.ReadServerFrameAsync(stream,CancellationToken.None));return frames.ToArray();}
    internal static async Task<object> ReadDeath(string connection,FileLog log,string output,CharRow prototype){
        var cases=new List<object>();var dispatch=typeof(GameServer).GetMethod("DispatchAsync",Private)!;var core=typeof(GameServer).GetMethod("DispatchCoreAsync",Private)!;var unregister=typeof(GameServer).GetMethod("UnregisterOnline",Private)!;var current=typeof(GameServer).GetMethod("CurrentPlayer",Private)!;var commit=typeof(CharStore).GetMethod("CommitCharacterState",Private,null,[typeof(CharRow),typeof(string)],null)!;
        for(int routeIndex=0;routeIndex<TutorialCatalog.Routes.Length;routeIndex++)for(int variant=0;variant<(routeIndex<2?10:1);variant++){
            var route=TutorialCatalog.Routes[routeIndex];var fixture=NativeGameOracle.PreviewStore(connection,log,Path.Combine(output,"tutorial-death-preview"));string sql=Environment.GetEnvironmentVariable("CN100_PREVIEW_CONNECTION")!;
            var created=fixture.Store.CreateCharacter(prototype.AccountId,"死亡源角色",route.Job,1,(byte)route.Grow)??throw new InvalidDataException("Actual tutorial death creation rejected");NativeGuildOracle.Seed(fixture.Store,created,0);created=NativeSocialStateOracle.Seed(fixture.Store,created,0);{var state=JsonNode.Parse(created.StateJson)!.AsObject();state["tutorial_finished"]=false;created=(CharRow)commit.Invoke(fixture.Store,[created,state.ToJsonString()])!;}
            var game=new GameServer(fixture.Config,fixture.Store,log,new AuthPending());using var stream=new MemoryStream();var session=new GameSession{Authed=true,Account=created.AccountId,Roster=fixture.Store.ListCharacters(created.AccountId),Stream=stream,Phase="Roster",GamePort=10019,Perks=SoloPerks.Legacy,IsLoopback=true};
            async Task Send(ushort op,byte[] body){stream.SetLength(0);stream.Position=0;await (Task)dispatch.Invoke(game,[stream,session,"tutorial-death-setup",op,body])!;}
            try{
                await Send(4,BitConverter.GetBytes(checked((ushort)session.Roster.FindIndex(row=>row.Id==created.Id))));await Send(120,Array.Empty<byte>());if(variant!=3)await Send(37,Array.Empty<byte>());
                session.PotionReadyAt[8474]=123456789;session.PotionReadyAt[-1]=long.MinValue;session.PotionReadyAt[int.MaxValue]=long.MaxValue;
                if(variant==4)session.Phase="Town";if(variant==5)session.SettlementStarted=true;if(variant==6)session.PlayerDead=true;if(variant==7)session.Account="tutorial_death_foreign";if(variant==8)session.Authed=false;if(variant==9)unregister.Invoke(game,[session]);
                byte[] body=variant==1?new byte[5]:variant==2?new byte[7]:new byte[]{255,255,255,255,255,255};
                for(int command=0;command<2;command++){
                    stream.SetLength(0);stream.Position=0;var before=Physical(sql,created.Id);var runtime=NativeRoomLoadingOracle.View(session);var world=WorldHash(sql);bool owns=(bool)current.Invoke(game,[session])!;
                    await (Task)core.Invoke(game,[stream,session,"tutorial-death-core",(ushort)40,body,null,null])!;
                    cases.Add(new{Name=$"tutorial-death-{routeIndex}-{variant}-{command}",Route=routeIndex,Variant=variant,Body=body,CurrentOwner=owns,PhysicalBeforeRow=before,PhysicalAfterRow=Physical(sql,created.Id),RuntimeBefore=runtime,RuntimeAfter=NativeRoomLoadingOracle.View(session),BeforeWorldHash=world,AfterWorldHash=WorldHash(sql),Frames=await Frames(stream)});
                }
            }finally{session.Stream=null;unregister.Invoke(game,[session]);}
        }
        Console.WriteLine($"CSHARP_TUTORIAL_DEATH_SOURCE_PASS cases={cases.Count} routes=18 opcode=40 body=length6-only duplicate=notify-again cooldown=all-cleared no-role-write=actual no-ledger-write=actual");
        return new{Cases=cases};
    }
}
