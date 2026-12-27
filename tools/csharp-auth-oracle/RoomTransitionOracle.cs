using System.Reflection;
using System.Text.Json;
using System.Text.Json.Nodes;
using FreshRoot;
using MySqlConnector;

internal static class NativeRoomTransitionOracle
{
    private const BindingFlags Private=BindingFlags.Instance|BindingFlags.NonPublic;
    internal const int Count=18;
    internal static object Metadata(){
        var templates=new Dictionary<string,byte[]>();
        foreach(string name in new[]{"DungeonRoom2_Op29","DungeonRoom3_Op29","DungeonRoom4_Op29"})templates[name]=(byte[])typeof(S100LogBytes).GetField(name,BindingFlags.Public|BindingFlags.Static)!.GetValue(null)!;
        Console.WriteLine($"CSHARP_ROOM_TRANSITION_METADATA_SOURCE_PASS templates={templates.Count} source=original-7115 map-seed=523124044");
        return new{Schema=1,SourceCommit="68d38fbd5e2a26e6cbef6a500325a27299ddac1f",MapSeed=523124044u,Templates=templates};
    }
    private static JsonElement World(string connection){using var db=new MySqlConnection(connection);db.Open();using var cmd=new MySqlCommand("SELECT globals_json FROM cn100_world WHERE singleton=1",db);return JsonSerializer.Deserialize<JsonElement>((string)cmd.ExecuteScalar()!);}
    private static CharRow Physical(string connection,CharRow row){using var db=new MySqlConnection(connection);db.Open();using var cmd=new MySqlCommand("SELECT snapshot_json FROM cn100_characters WHERE character_id=@id AND account_id=@owner",db);cmd.Parameters.AddWithValue("id",row.Id);cmd.Parameters.AddWithValue("owner",row.AccountId);return JsonSerializer.Deserialize<CharRow>((string)cmd.ExecuteScalar()!)!;}
    private static object View(GameSession s)=>new{s.Phase,s.DungeonId,s.DungeonDifficulty,s.MapId,s.Room,RoomKills=s.RoomKills.Order().ToArray(),KilledByMap=s.KilledByMap.OrderBy(p=>p.Key).ToDictionary(p=>p.Key,p=>p.Value.Order().ToArray()),LoadedRooms=s.LoadedRooms.OrderBy(p=>p.Key.X).ThenBy(p=>p.Key.Y).Select(p=>new uint[]{p.Key.X,p.Key.Y,p.Value}).ToArray(),PendingRoom=s.PendingRoom is {} pending?new uint[]{pending.X,pending.Y,pending.Map}:null,s.SpecialPeerReadyMap,s.SpecialPeerPublishedMap,s.SettlementStarted,s.PlayerDead};
    private static async Task<byte[][]> Frames(MemoryStream stream){stream.Position=0;var result=new List<byte[]>();while(stream.Position<stream.Length)result.Add(await Wire.ReadServerFrameAsync(stream,CancellationToken.None));return result.ToArray();}
    internal static CharRow Seed(CharStore store,CharRow prototype,int variant){
        if(variant is <0 or >=Count)throw new ArgumentOutOfRangeException(nameof(variant));var route=TutorialCatalog.Routes[variant];
        var file=typeof(CharStore).GetField("_file",Private)!.GetValue(store)!;int next=Convert.ToInt32(file.GetType().GetProperty("NextCharId")!.GetValue(file));
        var created=store.CreateCharacter(prototype.AccountId,$"移源{variant:D2}_{next}",route.Job,1,(byte)route.Grow)??throw new InvalidDataException("Original tutorial character creation rejected");
        NativeGuildOracle.Seed(store,created,0);var state=JsonNode.Parse(created.StateJson)!.AsObject();state["tutorial_finished"]=false;
        var row=(CharRow?)typeof(CharStore).GetMethod("CommitCharacterState",Private,null,[typeof(CharRow),typeof(string)],null)!.Invoke(store,[store.FindCharacter(created.Id),state.ToJsonString()]);
        return row??throw new InvalidDataException("Original tutorial movement seed commit rejected");
    }
    internal static async Task<object> Read(string connection,FileLog log,string output,CharRow prototype){
        var cases=new List<object>();var projections=new List<object>();var guards=new List<object>();
        var dispatch=typeof(GameServer).GetMethod("DispatchAsync",Private)!;var unregister=typeof(GameServer).GetMethod("UnregisterOnline",Private)!;var current=typeof(GameServer).GetMethod("CurrentPlayer",Private)!;
        for(int variant=0;variant<Count;variant++){
            var fixture=NativeGameOracle.PreviewStore(connection,log,Path.Combine(output,"room-transition-preview"));var seeded=Seed(fixture.Store,prototype,variant);string sql=Environment.GetEnvironmentVariable("CN100_PREVIEW_CONNECTION")!;
            var physicalInput=Physical(sql,seeded);var beforeWorld=World(sql);var game=new GameServer(fixture.Config,fixture.Store,log,new AuthPending());using var stream=new MemoryStream();
            var s=new GameSession{Authed=true,Account=seeded.AccountId,Roster=fixture.Store.ListCharacters(seeded.AccountId),Phase="Roster",Stream=stream,GamePort=10019,Perks=SoloPerks.Legacy};
            async Task<byte[][]> Call(ushort opcode,byte[] body){stream.SetLength(0);stream.Position=0;await (Task)dispatch.Invoke(game,[stream,s,"room-transition-source",opcode,body])!;return await Frames(stream);}
            async Task<object> Step(string name,ushort opcode,byte[] body){var row=Physical(sql,seeded);var before=View(s);bool selected=s.Selected!=null;bool owner=(bool)current.Invoke(game,[s])!;long now=DateTimeOffset.UtcNow.ToUnixTimeSeconds();var world=World(sql);var frames=await Call(opcode,body);return new{Name=name,Opcode=opcode,Body=body,Now=now,Row=row,Selected=selected,CurrentOwner=owner,BeforeRuntime=before,AfterRuntime=View(s),BeforeWorld=world,AfterWorld=World(sql),PhysicalAfterRow=Physical(sql,seeded),Frames=frames};}
            try{
                long initialNow=DateTimeOffset.UtcNow.ToUnixTimeSeconds();var selection=await Call(4,BitConverter.GetBytes(checked((ushort)s.Roster.FindIndex(r=>r.Id==seeded.Id))));var bootstrap=await Call(120,[]);var loading=await Call(37,[]);
                if(s.Phase!="Dungeon"||s.DungeonId!=TutorialCatalog.Routes[variant].Dungeon)throw new InvalidDataException("Source tutorial did not reach Dungeon through C4/C120/C37");
                var runtime=View(s);var commands=new List<object>();var layout=TutorialCatalog.Find(s.DungeonId);var first=layout.Rooms[0];
                commands.Add(await Step("empty",45,[]));commands.Add(await Step("short",45,[255]));commands.Add(await Step("outside",45,[255,255]));commands.Add(await Step("same-cell",45,[first.X,first.Y]));
                for(int room=1;room<layout.Rooms.Length;room++){
                    var target=layout.Rooms[room];byte[] body=s.DungeonId==7115?[(byte)room,255,7,8]:[target.X,target.Y,7,8];
                    commands.Add(await Step($"forward-{room}",45,body));commands.Add(await Step($"confirm-{room}",37,[]));
                }
                byte[] back=s.DungeonId==7115?[1,0]:[first.X,first.Y];commands.Add(await Step("return-loaded",45,back));commands.Add(await Step("confirm-return",37,[255,0,1]));
                cases.Add(new{Name=$"tutorial-movement-{variant}",Variant=variant,Now=initialNow,Route=TutorialCatalog.Routes[variant],PhysicalInputRow=physicalInput,BeforeWorld=beforeWorld,Row=s.Selected,Runtime=runtime,SelectionFrames=selection,BootstrapFrames=bootstrap,LoadingFrames=loading,Commands=commands,PhysicalFinalRow=Physical(sql,seeded),AfterWorld=World(sql)});
                if(s.DungeonId!=7115){
                    var target=layout.Rooms[^1];var actors=Packets.BaseRoomMonsters(target.Id).Select(m=>(uint)m.Item1).ToArray();
                    for(int scenario=0;scenario<4;scenario++){
                        s.Phase="Dungeon";s.Room=0;s.MapId=first.Id;s.RoomKills.Clear();s.RoomKills.UnionWith([9999u,actors.FirstOrDefault()]);s.PendingRoom=(99,99,first.Id);s.KilledByMap.Clear();
                        s.KilledByMap[target.Id]=scenario switch{0=>actors.Take(1).ToHashSet(),1 or 2=>actors.ToHashSet(),_=>new HashSet<uint>{uint.MaxValue}};
                        s.LoadedRooms.Clear();if(scenario==1)s.LoadedRooms[(target.X,target.Y)]=target.Id;if(scenario==2)s.LoadedRooms[(target.X,target.Y)]=first.Id;
                        s.SpecialPeerReadyMap=123;s.SpecialPeerPublishedMap=456;s.SettlementStarted=scenario==3;s.PlayerDead=scenario==3;
                        projections.Add(await Step($"tutorial-{variant}-explicit-filter-{scenario}",45,[target.X,target.Y]));
                    }
                }
                if(variant==0){
                    var selected=s.Selected;var dungeon=s.DungeonId;var map=s.MapId;
                    foreach(string guard in new[]{"town","select","zero-map","zero-dungeon","no-selected","retired"}){
                        s.Phase=guard=="town"?"Town":guard=="select"?"DungeonSelect":"Dungeon";s.DungeonId=guard=="zero-dungeon"?0:dungeon;s.MapId=guard=="zero-map"?0:map;s.Selected=guard=="no-selected"?null:selected;
                        if(guard=="retired")unregister.Invoke(game,[s]);guards.Add(await Step(guard,45,[1,0]));
                    }
                }
            }finally{s.Stream=null;unregister.Invoke(game,[s]);}
        }
        Console.WriteLine($"CSHARP_ROOM_TRANSITION_SOURCE_PASS routes={cases.Count} filtered={projections.Count} guards={guards.Count} entry=c4,c120,c37 c45=actual-dispatch revisit=loaded-map");
        return new{Metadata=Metadata(),Cases=cases,ProjectionCases=projections,GuardCases=guards};
    }
}
