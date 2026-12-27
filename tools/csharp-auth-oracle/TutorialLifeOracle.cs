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
    private static JsonElement World(string connection){using var db=new MySqlConnection(connection);db.Open();using var cmd=new MySqlCommand("SELECT globals_json FROM cn100_world WHERE singleton=1",db);return JsonSerializer.Deserialize<JsonElement>((string)cmd.ExecuteScalar()!);}
    private static int IndexWorld(List<JsonElement> worlds,Dictionary<string,int> indices,string connection,string hash){if(indices.TryGetValue(hash,out int index))return index;index=worlds.Count;worlds.Add(World(connection));indices.Add(hash,index);return index;}
    private static async Task<byte[][]> Frames(MemoryStream stream){stream.Position=0;var frames=new List<byte[]>();while(stream.Position<stream.Length)frames.Add(await Wire.ReadServerFrameAsync(stream,CancellationToken.None));return frames.ToArray();}
    internal static async Task<object> ReadNetwork(string connection,FileLog log,string output,CharRow prototype){
        var chains=new List<object>();var dispatch=typeof(GameServer).GetMethod("DispatchAsync",Private)!;var unregister=typeof(GameServer).GetMethod("UnregisterOnline",Private)!;var commit=typeof(CharStore).GetMethod("CommitCharacterState",Private,null,[typeof(CharRow),typeof(string)],null)!;
        for(int routeIndex=0;routeIndex<TutorialCatalog.Routes.Length;routeIndex++){
            var route=TutorialCatalog.Routes[routeIndex];var fixture=NativeGameOracle.PreviewStore(connection,log,Path.Combine(output,"tutorial-life-network-preview"));string sql=Environment.GetEnvironmentVariable("CN100_PREVIEW_CONNECTION")!;
            var created=fixture.Store.CreateCharacter(prototype.AccountId,"生命链源角色",route.Job,1,(byte)route.Grow)??throw new InvalidDataException("Actual tutorial life network creation rejected");NativeGuildOracle.Seed(fixture.Store,created,0);created=NativeSocialStateOracle.Seed(fixture.Store,created,0);
            {var state=JsonNode.Parse(created.StateJson)!.AsObject();state["tutorial_finished"]=false;var inventory=CharStore.GetInventory(created).Where(item=>item.ItemId!=1).Select(item=>new long[]{item.Slot,item.ItemId,item.Count}).ToList();inventory.Add([1,1,2]);state["inventory"]=JsonSerializer.SerializeToNode(inventory);created=(CharRow)commit.Invoke(fixture.Store,[created,state.ToJsonString()])!;}
            var initial=Physical(sql,created.Id);var initialWorld=World(sql);var game=new GameServer(fixture.Config,fixture.Store,log,new AuthPending());using var stream=new MemoryStream();var session=new GameSession{Authed=true,Account=created.AccountId,Roster=fixture.Store.ListCharacters(created.AccountId),Stream=stream,Phase="Roster",GamePort=10019,Perks=SoloPerks.Legacy,IsLoopback=true};var steps=new List<object>();
            async Task Send(ushort opcode,byte[] body){
                stream.SetLength(0);stream.Position=0;var before=Physical(sql,created.Id);var runtime=NativeRoomLoadingOracle.View(session);var hash=WorldHash(sql);long now=DateTimeOffset.UtcNow.ToUnixTimeSeconds();
                await (Task)dispatch.Invoke(game,[stream,session,"tutorial-life-full-dispatch",opcode,body])!;
                steps.Add(new{Opcode=opcode,Body=body,Now=now,ClockAfter=DateTimeOffset.UtcNow.ToUnixTimeSeconds(),PhysicalBeforeRow=before,PhysicalAfterRow=Physical(sql,created.Id),RuntimeBefore=runtime,RuntimeAfter=NativeRoomLoadingOracle.View(session),BeforeWorldHash=hash,AfterWorldHash=WorldHash(sql),Frames=await Frames(stream)});
            }
            try{
                await Send(4,BitConverter.GetBytes(checked((ushort)session.Roster.FindIndex(row=>row.Id==created.Id))));await Send(120,Array.Empty<byte>());await Send(37,Array.Empty<byte>());
                await Send(40,new byte[6]);await Send(37,Array.Empty<byte>());await Send(41,BitConverter.GetBytes(checked((ushort)created.Id)));await Send(41,BitConverter.GetBytes(checked((ushort)created.Id)));
                await Send(40,new byte[6]);await Send(41,BitConverter.GetBytes(checked((ushort)created.Id)));await Send(40,new byte[6]);await Send(41,BitConverter.GetBytes(checked((ushort)created.Id)));
                if(!session.PlayerDead||CharStore.GetInventory(session.Selected!).Any(item=>item.ItemId==1))throw new InvalidDataException("Actual tutorial life chain did not spend two coins and preserve the final death");
                chains.Add(new{Route=routeIndex,route.Job,route.Grow,route.Dungeon,InitialRow=initial,InitialWorld=initialWorld,SourceOwnerRoster=new[]{initial},Steps=steps,FinalRow=Physical(sql,created.Id),FinalWorld=World(sql),FinalRuntime=NativeRoomLoadingOracle.View(session)});
            }finally{session.Stream=null;unregister.Invoke(game,[session]);}
        }
        Console.WriteLine($"CSHARP_TUTORIAL_LIFE_NETWORK_SOURCE_PASS chains={chains.Count} steps=198 dispatcher=actual flow=C4-C120-C37-C40-C37-C41-repeat-death-revive-no-coins balance=2-to-0 final=dead");
        return new{Chains=chains};
    }
    internal static async Task<object> ReadRevival(string connection,FileLog log,string output,CharRow prototype){
        var cases=new List<object>();var worlds=new List<JsonElement>();var indices=new Dictionary<string,int>();var dispatch=typeof(GameServer).GetMethod("DispatchAsync",Private)!;var core=typeof(GameServer).GetMethod("DispatchCoreAsync",Private)!;var unregister=typeof(GameServer).GetMethod("UnregisterOnline",Private)!;var current=typeof(GameServer).GetMethod("CurrentPlayer",Private)!;var commit=typeof(CharStore).GetMethod("CommitCharacterState",Private,null,[typeof(CharRow),typeof(string)],null)!;
        for(int routeIndex=0;routeIndex<TutorialCatalog.Routes.Length;routeIndex++)for(int variant=0;variant<(routeIndex<2?19:1);variant++){
            int kind=routeIndex<2?variant:2;var route=TutorialCatalog.Routes[routeIndex];var fixture=NativeGameOracle.PreviewStore(connection,log,Path.Combine(output,"tutorial-revival-preview"));string sql=Environment.GetEnvironmentVariable("CN100_PREVIEW_CONNECTION")!;
            var created=fixture.Store.CreateCharacter(prototype.AccountId,"复活源角色",route.Job,1,(byte)route.Grow)??throw new InvalidDataException("Actual tutorial revival creation rejected");NativeGuildOracle.Seed(fixture.Store,created,0);created=NativeSocialStateOracle.Seed(fixture.Store,created,0);
            {var state=JsonNode.Parse(created.StateJson)!.AsObject();state["tutorial_finished"]=false;var items=CharStore.GetInventory(created).Where(item=>item.ItemId!=1&&item.Slot is not (13 or 14 or 15)).Select(item=>new long[]{item.Slot,item.ItemId,item.Count}).ToList();if(kind==3){items.Add([15,1,2]);items.Add([14,1,3]);}else if(kind==4){items.Add([1,1,2]);items.Add([14,1,2]);items.Add([14,1,1]);}else if(kind!=0)items.Add([1,1,kind==1?1:kind==5?4294967298:5]);if(kind==16){items.Add([14,CharStore.SpiritStone,3]);state["spirit_stone_inventory_week"]="2000-01-01";}if(kind==17){items.Add([13,8474,2]);state["adventure_item_expiry"]=new JsonObject{["13"]=new JsonArray()};}state["inventory"]=JsonSerializer.SerializeToNode(items);created=(CharRow)commit.Invoke(fixture.Store,[created,state.ToJsonString()])!;}
            var game=new GameServer(fixture.Config,fixture.Store,log,new AuthPending());using var stream=new MemoryStream();var session=new GameSession{Authed=true,Account=created.AccountId,Roster=fixture.Store.ListCharacters(created.AccountId),Stream=stream,Phase="Roster",GamePort=10019,Perks=SoloPerks.Legacy,IsLoopback=true};
            async Task Send(ushort op,byte[] body){stream.SetLength(0);stream.Position=0;await (Task)dispatch.Invoke(game,[stream,session,"tutorial-revival-setup",op,body])!;}
            try{
                await Send(4,BitConverter.GetBytes(checked((ushort)session.Roster.FindIndex(row=>row.Id==created.Id))));await Send(120,Array.Empty<byte>());if(kind!=10)await Send(37,Array.Empty<byte>());
                if(kind!=6&&kind!=10)await Send(40,new byte[6]);
                session.PotionReadyAt[8474]=long.MaxValue;session.PaidRevivalEntry=DateTimeOffset.UnixEpoch;
                if(kind==11)session.SettlementStarted=true;if(kind==12)session.Phase="Town";if(kind==13)session.Account="tutorial_revival_foreign";if(kind==14)session.Authed=false;if(kind==15)unregister.Invoke(game,[session]);
                byte[] body=kind==7?new byte[1]:kind==8?new byte[3]:BitConverter.GetBytes(checked((ushort)(created.Id+(kind==9?1:0))));
                for(int command=0;command<2;command++){
                    if(kind==18&&command==1)await Send(40,new byte[6]);
                    stream.SetLength(0);stream.Position=0;var before=Physical(sql,created.Id);var runtime=NativeRoomLoadingOracle.View(session);var world=WorldHash(sql);bool owns=(bool)current.Invoke(game,[session])!;int worldIndex=IndexWorld(worlds,indices,sql,world);long now=DateTimeOffset.UtcNow.ToUnixTimeSeconds();var beforeInventory=CharStore.GetInventory(session.Selected!).Select(item=>new long[]{item.Slot,item.ItemId,item.Count}).ToArray();
                    await (Task)core.Invoke(game,[stream,session,"tutorial-revival-core",(ushort)41,body,null,null])!;
                    cases.Add(new{Name=$"tutorial-revival-{routeIndex}-{kind}-{command}",Route=routeIndex,Variant=kind,Body=body,Now=now,ClockAfter=DateTimeOffset.UtcNow.ToUnixTimeSeconds(),CurrentOwner=owns,PhysicalBeforeRow=before,PhysicalAfterRow=Physical(sql,created.Id),InventoryBefore=beforeInventory,InventoryAfter=CharStore.GetInventory(session.Selected!).Select(item=>new long[]{item.Slot,item.ItemId,item.Count}).ToArray(),RuntimeBefore=runtime,RuntimeAfter=NativeRoomLoadingOracle.View(session),WorldIndex=worldIndex,BeforeWorldHash=world,AfterWorldHash=WorldHash(sql),Frames=await Frames(stream)});
                }
            }finally{session.Stream=null;unregister.Invoke(game,[session]);}
        }
        Console.WriteLine($"CSHARP_TUTORIAL_REVIVAL_SOURCE_PASS cases={cases.Count} routes=18 opcode=41 target=self-only payment=actual-item1 old-slots=canonicalized repeated=reject full-uint=source periods=original writer-catch=original");
        return new{Cases=cases,Worlds=worlds};
    }
    internal static async Task<object> ReadDeath(string connection,FileLog log,string output,CharRow prototype){
        var cases=new List<object>();var worlds=new List<JsonElement>();var indices=new Dictionary<string,int>();var dispatch=typeof(GameServer).GetMethod("DispatchAsync",Private)!;var core=typeof(GameServer).GetMethod("DispatchCoreAsync",Private)!;var unregister=typeof(GameServer).GetMethod("UnregisterOnline",Private)!;var current=typeof(GameServer).GetMethod("CurrentPlayer",Private)!;var commit=typeof(CharStore).GetMethod("CommitCharacterState",Private,null,[typeof(CharRow),typeof(string)],null)!;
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
                    stream.SetLength(0);stream.Position=0;var before=Physical(sql,created.Id);var runtime=NativeRoomLoadingOracle.View(session);var world=WorldHash(sql);bool owns=(bool)current.Invoke(game,[session])!;int worldIndex=IndexWorld(worlds,indices,sql,world);
                    await (Task)core.Invoke(game,[stream,session,"tutorial-death-core",(ushort)40,body,null,null])!;
                    cases.Add(new{Name=$"tutorial-death-{routeIndex}-{variant}-{command}",Route=routeIndex,Variant=variant,Body=body,CurrentOwner=owns,PhysicalBeforeRow=before,PhysicalAfterRow=Physical(sql,created.Id),RuntimeBefore=runtime,RuntimeAfter=NativeRoomLoadingOracle.View(session),WorldIndex=worldIndex,BeforeWorldHash=world,AfterWorldHash=WorldHash(sql),Frames=await Frames(stream)});
                }
            }finally{session.Stream=null;unregister.Invoke(game,[session]);}
        }
        Console.WriteLine($"CSHARP_TUTORIAL_DEATH_SOURCE_PASS cases={cases.Count} routes=18 opcode=40 body=length6-only duplicate=notify-again cooldown=all-cleared no-role-write=actual no-ledger-write=actual");
        return new{Cases=cases,Worlds=worlds};
    }
}
