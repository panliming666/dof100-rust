using System.Buffers.Binary;
using System.Net;
using System.Net.Sockets;
using System.Text;
using System.Text.Json;
using System.Text.Json.Nodes;
using FreshRoot;
using MySqlConnector;

internal static class NativeGameOracle
{
    private static JsonElement[] ReadDocuments(string connection){
        var rows=new List<JsonElement>();using var db=new MySqlConnection(connection);db.Open();
        using var command=new MySqlCommand("SELECT document_key,revision,payload FROM cn100_documents ORDER BY document_key",db);using var reader=command.ExecuteReader();
        while(reader.Read())rows.Add(JsonSerializer.SerializeToElement(new{Key=reader.GetString(0),Revision=reader.GetInt64(1),Payload=JsonSerializer.Deserialize<JsonElement>(reader.GetString(2))}));
        return rows.ToArray();
    }
    internal static (AppConfig Config,CharStore Store) PreviewStore(string connection,FileLog log,string directory){
        var options=new MySqlConnectionStringBuilder(connection);string source=options.Database;
        string preview=Environment.GetEnvironmentVariable("CSHARP_GAME_PREVIEW_DATABASE")??"";
        bool Fixture(string name,string prefix)=>name.StartsWith(prefix,StringComparison.Ordinal)&&name.Length>prefix.Length&&name[prefix.Length..].All(char.IsAsciiDigit);
        if(!Fixture(source,"dnf100_game_source_")||!Fixture(preview,"dnf100_game_preview_"))throw new InvalidOperationException("Isolated source/preview fixtures required");
        options.Database=preview;Environment.SetEnvironmentVariable("CN100_PREVIEW_CONNECTION",options.ConnectionString);
        var cfg=new AppConfig{MySql=new(){ConnectionStringEnvironment="CN100_PREVIEW_CONNECTION"}};CharStore.InitializeMySql(cfg);
        using(var db=new MySqlConnection(connection)){db.Open();using var tx=db.BeginTransaction();
            foreach(string table in new[]{"cn100_characters","cn100_accounts","cn100_world","cn100_documents"}){using var clear=new MySqlCommand($"DELETE FROM `{preview}`.{table}",db,tx);clear.ExecuteNonQuery();}
            foreach(string table in new[]{"cn100_world","cn100_accounts","cn100_characters","cn100_documents"}){using var copy=new MySqlCommand($"INSERT INTO `{preview}`.{table} SELECT * FROM `{source}`.{table}",db,tx);copy.ExecuteNonQuery();}
            tx.Commit();}
        return (cfg,new CharStore(cfg,log,directory));
    }
    internal static async Task<object> Run(string sourceConnection,string output)
    {
        var options=new MySqlConnectionStringBuilder(sourceConnection);
        options.Database=options.Database.Replace("dnf100_auth_source_","dnf100_game_source_",StringComparison.Ordinal);
        if(!options.Database.StartsWith("dnf100_game_source_",StringComparison.Ordinal))throw new InvalidOperationException("Game source schema");
        Environment.SetEnvironmentVariable("CN100_MYSQL_CONNECTION",options.ConnectionString);
        var cfg=new AppConfig();CharStore.InitializeMySql(cfg);
        var log=new FileLog(Path.Combine(output,"game-log"));
        var store=new CharStore(cfg,log,Path.Combine(output,"game-world"));
        if(store.Counts()!=(0,0)||!store.CreateAccount("tcp_account",FixtureCredentials.LoginSecret))throw new InvalidOperationException("Game source seed");
        JsonElement initial;
        using(var sql=new MySqlConnection(options.ConnectionString)){
            sql.Open();using var cmd=new MySqlCommand("SELECT snapshot_json FROM cn100_accounts WHERE account_id='tcp_account'",sql);
            initial=JsonSerializer.Deserialize<JsonElement>((string)cmd.ExecuteScalar()!);
        }
        var pending=new AuthPending();var auth=new AuthHttpHost(store,log,pending);
        using var stop=new CancellationTokenSource();var authLoop=auth.RunAsync(stop.Token);
        var listener=new TcpListener(IPAddress.Loopback,0);listener.Start();
        var game=new GameServer(cfg,store,log,pending);var gameLoop=game.RunAsync(listener,stop.Token);
        var operations=new List<object>();
        long Now()=>DateTimeOffset.UtcNow.ToUnixTimeMilliseconds();
        async Task<HttpResult> Login(){
            byte[] body=JsonSerializer.SerializeToUtf8Bytes(new{account="tcp_account",password=FixtureCredentials.LoginSecret,mac="aabbccddee10"});
            using var client=new TcpClient();await client.ConnectAsync(IPAddress.Loopback,AuthHttpHost.Port);
            using var stream=client.GetStream();byte[] head=Encoding.ASCII.GetBytes($"POST /auth/login HTTP/1.1\r\nHost: localhost\r\nContent-Length: {body.Length}\r\nConnection: close\r\n\r\n");
            await stream.WriteAsync(head);await stream.WriteAsync(body);using var result=new MemoryStream();await stream.CopyToAsync(result);
            return new(body,result.ToArray());
        }
        async Task<byte[][]> Read(NetworkStream stream,int count){
            var frames=new List<byte[]>();using var timeout=new CancellationTokenSource(TimeSpan.FromSeconds(10));
            for(int i=0;i<count;i++)frames.Add(await Wire.ReadServerFrameAsync(stream,timeout.Token));
            return frames.ToArray();
        }
        ushort sequence=0;
        byte[] Packet(ushort op,byte[] body){
            var frame=new byte[13+body.Length];frame[0]=1;BinaryPrimitives.WriteUInt16LittleEndian(frame.AsSpan(1),op);
            BinaryPrimitives.WriteInt32LittleEndian(frame.AsSpan(3),frame.Length);
            BinaryPrimitives.WriteUInt16LittleEndian(frame.AsSpan(11),sequence++);body.CopyTo(frame,13);
            BinaryPrimitives.WriteUInt32LittleEndian(frame.AsSpan(7),Wire.Checksum(frame.AsSpan(11)));return frame;
        }
        async Task Exchange(NetworkStream stream,ushort op,byte[] body,int count){
            byte[] request=Packet(op,body);await stream.WriteAsync(request);var frames=await Read(stream,count);
            long now=Now();
            if(op==5&&frames[0][16]==1)now=CharStore.GetCreated(store.ListCharacters("tcp_account").Single())*1000;
            operations.Add(new{Kind="exchange",Request=request,Responses=frames,Now=now});
        }
        try{
            var login=await Login();operations.Add(new{Kind="http",login.Body,login.Response,Now=Now()});
            using(var client=new TcpClient()){
                await client.ConnectAsync((IPEndPoint)listener.LocalEndpoint);using var stream=client.GetStream();
                operations.Add(new{Kind="connect",Responses=await Read(stream,1),Now=Now()});
                // A real early C8 stays pending on this connection until the verified report.
                byte[] early=Packet(8,[]);await stream.WriteAsync(early);
                operations.Add(new{Kind="send",Request=early,Now=Now()});await Task.Delay(100);
                await Exchange(stream,585,new byte[8].Concat(Encoding.ASCII.GetBytes("aabbccddee10")).ToArray(),7);
                var mid=new List<byte>();Wire.PutU32(mid,11);mid.AddRange("tcp_account"u8.ToArray());mid.Add(0);Wire.PutU32(mid,0);mid.Add(0);Wire.PutU32(mid,0);Wire.PutU32(mid,512);mid.AddRange(new byte[512+12+2]);
                await Exchange(stream,1,mid.ToArray(),1);
                byte[] name=CharacterRenameRequest.Codec.GetBytes("联网角色");
                var probe=new List<byte>();Wire.PutU32(probe,(uint)name.Length);probe.AddRange(name);
                await Exchange(stream,684,probe.ToArray(),1);
                var create=new List<byte>{9};create.AddRange(probe);create.AddRange(new byte[]{0,0,255,0,1,0,0,0});
                await Exchange(stream,5,create.ToArray(),7);
                await Exchange(stream,5,create.ToArray(),1);
                await Exchange(stream,684,probe.ToArray(),1);
                await Exchange(stream,637,[],1);
                await Exchange(stream,4,[0],1);await Exchange(stream,4,[255,255],1);
                await Exchange(stream,3,[0],1);
            }
            using(var client=new TcpClient()){
                await client.ConnectAsync((IPEndPoint)listener.LocalEndpoint);using var stream=client.GetStream();
                operations.Add(new{Kind="connect",Responses=await Read(stream,1),Now=Now()});
                await Exchange(stream,585,new byte[8].Concat(Encoding.ASCII.GetBytes("aabbccddee10")).ToArray(),3);
                await Exchange(stream,4,[0,0],4);
                await Exchange(stream,5,[0],4);await Exchange(stream,8,[],1);
                await Exchange(stream,3,[0],1);
            }
        }finally{auth.Stop();stop.Cancel();listener.Stop();await authLoop;await gameLoop;}
        var role=store.ListCharacters("tcp_account").Single();
        // Capture original final-entry state separately from the already
        // verified TCP login trace. Runtime Rust never consumes this evidence.
        object World(){using var sql=new MySqlConnection(options.ConnectionString);sql.Open();using var cmd=new MySqlCommand("SELECT revision,globals_json FROM cn100_world WHERE singleton=1",sql);using var r=cmd.ExecuteReader();if(!r.Read())throw new InvalidOperationException("Entry world");return new{Revision=r.GetInt64(0),Globals=JsonSerializer.Deserialize<JsonElement>(r.GetString(1))};}
        using var entryStream=new MemoryStream();
        var entrySession=new GameSession{Authed=true,Account=role.AccountId,Roster=store.ListCharacters(role.AccountId),Stream=entryStream,GamePort=10019};
        var dispatch=typeof(GameServer).GetMethod("DispatchAsync",System.Reflection.BindingFlags.Instance|System.Reflection.BindingFlags.NonPublic)!;
        var appearance=typeof(GameServer).GetMethod("CompleteInitialTownAppearanceAsync",System.Reflection.BindingFlags.Instance|System.Reflection.BindingFlags.NonPublic)!;
        async Task<object> EntryCommand(ushort opcode,byte[] body){
            entryStream.SetLength(0);entryStream.Position=0;long before=Now();
            await (Task)dispatch.Invoke(game,new object[]{entryStream,entrySession,"source-entry-fixture",opcode,body})!;
            await (Task)appearance.Invoke(game,new object[]{entryStream,entrySession,opcode,body})!;
            entryStream.Position=0;var frames=new List<byte[]>();
            while(entryStream.Position<entryStream.Length)frames.Add(await Wire.ReadServerFrameAsync(entryStream,CancellationToken.None));
            if(frames.Count>256)throw new InvalidOperationException("Entry frame bound");
            return new{Opcode=opcode,Body=body,Frames=frames,BeforeMillis=before,AfterMillis=Now(),entrySession.Phase,entrySession.EntryQuestSyncPending};
        }
        var beforeWorld=World();var entry=await EntryCommand(4,[0,0]);var afterWorld=World();
        var heartbeat=new byte[16];heartbeat[13]=0x12;heartbeat[14]=0x34;heartbeat[15]=0x56;
        var ready143=await EntryCommand(143,[]);var ready1715=await EntryCommand(1715,heartbeat);
        if(entrySession.EntryQuestSyncPending)throw new InvalidOperationException("Actual entry quest readiness did not complete");
        var repeated=await EntryCommand(1715,heartbeat);
        string aradSaved;
        using(var sql=new MySqlConnection(options.ConnectionString)){
            sql.Open();using var cmd=new MySqlCommand("SELECT globals_json FROM cn100_world WHERE singleton=1",sql);
            using var root=JsonDocument.Parse((string)cmd.ExecuteScalar()!);
            aradSaved=root.RootElement.GetProperty("AdventureAccounts").GetProperty(role.AccountId).GetProperty("AradState").GetString()!;
        }
        var aradCases=NativeAradOracle.Read(role,aradSaved);
        var aradProgressCases=NativeAradOracle.Advance(aradSaved);
        var aradSyncCases=NativeAradOracle.Synchronize(role,aradSaved);
        var aradMaterialCases=NativeAradOracle.Materials();
        var aradPrepareBefore=World();long aradPrepareNow=Now()/1000;
        var aradView=store.AradAction(role,1395,[])??throw new InvalidOperationException("Original Arad overview");
        var aradPrepareAfter=World();
        var aradPreparePackets=new[]{new{Opcode=1878,Body=Packets.AradSkills(aradView)},new{Opcode=1879,Body=Packets.AradPresets(aradView)},
            new{Opcode=1880,Body=Packets.AradMembers(aradView,0,true,false)},new{Opcode=1882,Body=Packets.AradMembers(aradView,0,false,false)},
            new{Opcode=1881,Body=AradBattleWire.Progress(aradView.State.Campaign)},new{Opcode=1883,Body=Packets.AradStatus(aradView)},
            new{Opcode=1884,Body=Packets.AradGabrielShop(aradView.State.Gabriel)},new{Opcode=1970,Body=Packets.AradConquestCounts(aradView)},new{Opcode=1969,Body=Packets.AradConquest(aradView,0)}};
        var aradPrepare=new{Before=aradPrepareBefore,After=aradPrepareAfter,Now=aradPrepareNow,Packets=aradPreparePackets};
        long channelBefore=Now()/1000;
        var channelBody=(byte[])typeof(GameServer).GetMethod("ChannelOp1For",System.Reflection.BindingFlags.Instance|System.Reflection.BindingFlags.NonPublic)!.Invoke(game,[entrySession])!;
        var channelTime=new{Before=channelBefore,After=Now()/1000,Body=channelBody};
        var loginOperations=operations;
        try{await EntryCommand(3,[0]);}
        catch(IOException error) when(error.Message=="client exit (op3)"){}
        operations=new List<object>();
        var townBefore=World();
        const int personalStart=98;int accountStart=personalStart+NativePersonalCargoOracle.Count;int bagPeriodStart=accountStart+NativeAccountCargoOracle.Count;int premiumStart=bagPeriodStart+NativeCargoIntegrationOracle.BagCount;int socialStart=premiumStart+NativePremiumStateOracle.Count;int tutorialStart=socialStart+NativeSocialStateOracle.Count;int roomStart=tutorialStart+NativeTutorialFlagsOracle.Count;int historyCount=roomStart+NativeTutorialNetworkOracle.Count;int entries=2;CharRow? componentPrototype=null;
        bool Reentry(int history)=>history is 26 or 35 or 48 or 61 or 71 or 81 or 89 or 91||history==accountStart-1||history==bagPeriodStart-1||history==bagPeriodStart+1||history==premiumStart-1||history==socialStart-1||history==tutorialStart-1||history==roomStart-1||history==historyCount-1;
        using(var townStop=new CancellationTokenSource()){
            var townPending=new AuthPending();var townAuth=new AuthHttpHost(store,log,townPending);
            var townAuthLoop=townAuth.RunAsync(townStop.Token);
            var townListener=new TcpListener(IPAddress.Loopback,0);townListener.Start();
            var townGame=new GameServer(cfg,store,log,townPending);var townGameLoop=townGame.RunAsync(townListener,townStop.Token);
            try{
                var login=await Login();operations.Add(new{Kind="http",login.Body,login.Response,Now=Now()});
                using var client=new TcpClient();await client.ConnectAsync((IPEndPoint)townListener.LocalEndpoint);using var stream=client.GetStream();
                operations.Add(new{Kind="connect",Responses=await Read(stream,1),Now=Now()});
                byte[] early=Packet(8,[]);await stream.WriteAsync(early);operations.Add(new{Kind="send",Request=early,Now=Now()});await Task.Delay(100);
                await Exchange(stream,585,new byte[8].Concat(Encoding.ASCII.GetBytes("aabbccddee10")).ToArray(),7);
                var mid=new List<byte>();Wire.PutU32(mid,11);mid.AddRange("tcp_account"u8.ToArray());mid.Add(0);Wire.PutU32(mid,0);mid.Add(0);Wire.PutU32(mid,0);Wire.PutU32(mid,512);mid.AddRange(new byte[512+12+2]);
                await Exchange(stream,1,mid.ToArray(),1);
                await Exchange(stream,4,[0,0],117);
                var primaryOperations=operations;operations=new List<object>();
                var duplicateLogin=await Login();operations.Add(new{Kind="http",duplicateLogin.Body,duplicateLogin.Response,Now=Now()});
                using(var duplicate=new TcpClient()){
                    await duplicate.ConnectAsync((IPEndPoint)townListener.LocalEndpoint);using var other=duplicate.GetStream();
                    operations.Add(new{Kind="connect",Responses=await Read(other,1),Now=Now()});
                    byte[] wait=Packet(8,[]);await other.WriteAsync(wait);operations.Add(new{Kind="send",Request=wait,Now=Now()});await Task.Delay(100);
                    await Exchange(other,585,new byte[8].Concat(Encoding.ASCII.GetBytes("aabbccddee10")).ToArray(),7);
                    byte[] attempt=Packet(4,[0,0]);await other.WriteAsync(attempt);
                    operations.Add(new{Kind="send",Request=attempt,Now=Now()});
                    using var timeout=new CancellationTokenSource(TimeSpan.FromSeconds(10));
                    if(await other.ReadAsync(new byte[1],timeout.Token)!=0)throw new InvalidOperationException("Duplicate native character was admitted");
                    operations.Add(new{Kind="eof",Now=Now()});
                }
                var duplicateOperations=operations;operations=primaryOperations;
                operations.Add(new{Kind="competing",Operations=duplicateOperations,Now=Now()});
                await Exchange(stream,143,[],1);await Exchange(stream,1715,[],0);
                await Exchange(stream,1715,heartbeat,17);await Exchange(stream,1715,heartbeat,1);
                await Exchange(stream,9,[],1);
                await Exchange(stream,9,[0,0],2);await Exchange(stream,9,[1,0],2);
                await Exchange(stream,9,[2,0],1);await Exchange(stream,9,[0,0,0],1);
                await Exchange(stream,7,[],7);
                await Exchange(stream,9,[0,0],1);
                await Exchange(stream,4,[0,0],117);await Exchange(stream,1715,heartbeat,17);
                await Exchange(stream,3,[0],1);
                await Task.Delay(50);
                var commitCharacter=typeof(CharStore).GetMethod("CommitCharacterState",System.Reflection.BindingFlags.Instance|System.Reflection.BindingFlags.NonPublic,null,new[]{typeof(CharRow),typeof(string)},null)!;
                CharRow CommitFixture(CharRow expected,string state,int history,string phase)=>
                    (CharRow?)commitCharacter.Invoke(store,[expected,state])??throw new InvalidOperationException($"Original fixture commit rejected: history={history} phase={phase}");
                for(int history=0;history<historyCount;history++){
                    bool cacheReset=false;
                    int level=history<3?new[]{2,50,99}[history]:100;
                    var current=store.ListCharacters("tcp_account").Single();
                    ulong target=CharStore.TotalExpForLevel(level);ulong saved=CharStore.GetExp(current);
                    store.AddExp("tcp_account",current.Id,target>saved?target-saved:0);
                    current=store.ListCharacters("tcp_account").Single();
                    var state=System.Text.Json.Nodes.JsonNode.Parse(current.StateJson)!.AsObject();
                    state["accepted_quests"]=JsonSerializer.SerializeToNode(history==0?new uint[]{3145}:history==1?new uint[]{3146}:new uint[]{3146,3147});
                    state["completed_quests"]=JsonSerializer.SerializeToNode(history==0?Array.Empty<uint>():history==1?new uint[]{3145}:new uint[]{3145,3147});
                    state["npc_quest_ready"]=JsonSerializer.SerializeToNode(new Dictionary<uint,bool>{{3145,true}});
                    state["epic_hunt_counts"]=JsonSerializer.SerializeToNode(new Dictionary<uint,int[]>{{3147,[1]}});
                    state["inventory"]=JsonSerializer.SerializeToNode(new[]{new[]{177L,1065L,5L}});
                    if(history==1){
                        state["fatigue"]=12;
                        state["fatigue_day"]=CharStore.FatigueDay(DateTimeOffset.UtcNow.AddDays(-1));
                        state["quest_daily_day"]=CharStore.FatigueDay(DateTimeOffset.UtcNow.AddDays(-1));
                        state["completed_quests"]=new JsonArray(3145,6051,2901);
                    }
                    if(history==2){
                        var stamp=DateTimeOffset.UtcNow;
                        int day=DateOnly.FromDateTime(stamp.ToOffset(TimeSpan.FromHours(8)).DateTime.AddHours(-6)).DayNumber;
                        int week=(day-3)/7;
                        state["altar_entry_day"]=CharStore.DungeonCountsDay(stamp);
                        state["infinite_altar_entries"]=2;state["ultimate_altar_entries"]=3;
                        state["lost_land_day"]=JsonSerializer.SerializeToNode(new{day,used=true,ticket=true});
                        state["tower_dazzlement"]=JsonSerializer.SerializeToNode(new{
                            Last=day,Tasks=Array.Empty<uint>(),Boxes=new Dictionary<int,object>{
                                [week]=new{LastDay=day,Depth=3,Fixed=4,Items=Array.Empty<object>()},
                                [week-1]=new{LastDay=day-7,Depth=7,Fixed=9,Items=new[]{
                                    new{Item=10307460,Count=2,ClaimedSlot=1},
                                    new{Item=10307439,Count=1,ClaimedSlot=0}}}}});
                    }
                    if(history==3)state["ozma_compound_v1"]=JsonSerializer.SerializeToNode(new{Result=EpicChoiceCN.CompoundPool[^1],Excluded=EpicChoiceCN.CompoundPool.Take(6).ToArray()});
                    if(history>=5&&history<8)state["level100_highest_mail_sent"]=false;
                    if(history==6||history==7){
                        var mailbox=JsonNode.Parse(store.ReadNativeDocument("auction-mailbox")!)!.AsObject();
                        if(history==6){mailbox["Level100Deliveries"]=null;mailbox["NextId"]=0;mailbox["BotGoldPool"]=0;}
                        else mailbox["Mails"]=new JsonArray();
                        store.SaveNativeDocument("auction-mailbox",JsonSerializer.SerializeToUtf8Bytes(mailbox));
                        typeof(GameServer).GetField("_auctionState",System.Reflection.BindingFlags.Instance|System.Reflection.BindingFlags.NonPublic)!.SetValue(townGame,null);cacheReset=true;
                    }
                    if(history>=8&&history!=12){
                        var mailbox=JsonNode.Parse(store.ReadNativeDocument("auction-mailbox")!)!.AsObject();
                        mailbox["Festivals"]!.AsObject()[current.AccountId]=NativeFestivalOracle.FullAccount(NativeFestivalOracle.EntryAccount(history-8));
                        store.SaveNativeDocument("auction-mailbox",JsonSerializer.SerializeToUtf8Bytes(mailbox));
                        typeof(GameServer).GetField("_auctionState",System.Reflection.BindingFlags.Instance|System.Reflection.BindingFlags.NonPublic)!.SetValue(townGame,null);cacheReset=true;
                    }
                    current=CommitFixture(current,state.ToJsonString(),history,"base");
                    if(history>=15&&history<29)current=NativeGuildOracle.Seed(store,current,history-15,history>=26);
                    if(history>=29&&history<49)current=CommitFixture(current,NativeAppearanceOracle.Row(current,history-29).StateJson,history,"appearance");
                    if(history==81)current=NativeGuildOracle.Seed(store,current,6);
                    if(history>=49&&history<82)current=CommitFixture(current,NativeCraftOracle.Row(current,history-49).StateJson,history,"craft");
                    if(history>=82&&history<98)current=CommitFixture(current,NativeMedalRuneOracle.Row(current,history-82).StateJson,history,"medal-rune");
                    if(history>=personalStart&&history<accountStart)current=CommitFixture(current,NativePersonalCargoOracle.Row(current,history-personalStart).StateJson,history,"personal-cargo");
                    if(history>=accountStart&&history<bagPeriodStart)current=NativeAccountCargoOracle.Seed(store,current,history-accountStart);
                    if(history>=bagPeriodStart&&history<premiumStart)current=CommitFixture(current,NativeCargoIntegrationOracle.BagRow(current,history-bagPeriodStart).StateJson,history,"bag-period");
                    if(history==accountStart-1||history==bagPeriodStart-1)current=CommitFixture(current,NativeCargoIntegrationOracle.WithRepair(current).StateJson,history,"cargo-repair");
                    if(history>=premiumStart&&history<socialStart)current=NativePremiumStateOracle.Seed(store,current,history-premiumStart);
                    if(history>=socialStart&&history<tutorialStart)current=NativeSocialStateOracle.Seed(store,current,history-socialStart);
                    if(history>=tutorialStart&&history<roomStart)current=NativeTutorialFlagsOracle.Seed(store,current,history-tutorialStart);
                    if(history>=roomStart)current=NativeTutorialNetworkOracle.Seed(store,current,history-roomStart);
                    byte[][] tutorialCommands=history>=tutorialStart&&history<roomStart?NativeTutorialFlagsOracle.Commands(history-tutorialStart):[];
                    bool socialCommand=history>=socialStart&&history<tutorialStart;
                    var roomCommands=history>=roomStart?NativeTutorialNetworkOracle.Commands(history-roomStart):Array.Empty<(ushort Opcode,byte[] Body)>();
                    // Count on a complete clone. The actual original store,
                    // world, character and mailbox remain cold for real TCP.
                    var probe=PreviewStore(options.ConnectionString,log,Path.Combine(output,"game-preview"));
                    var probeGame=new GameServer(probe.Config,probe.Store,log,new AuthPending());
                    using var preview=new MemoryStream();
                    var previewSession=new GameSession{Authed=true,Account=current.AccountId,Roster=probe.Store.ListCharacters(current.AccountId),Stream=preview,GamePort=10019};
                    await (Task)dispatch.Invoke(probeGame,[preview,previewSession,"history-count",(ushort)4,new byte[]{0,0}])!;
                    preview.Position=0;var previewFrames=new List<byte[]>();while(preview.Position<preview.Length)previewFrames.Add(await Wire.ReadServerFrameAsync(preview,CancellationToken.None));
                    var commandCounts=new List<int>();
                    foreach(var command in tutorialCommands){
                        preview.SetLength(0);preview.Position=0;
                        await (Task)dispatch.Invoke(probeGame,[preview,previewSession,"history-tutorial-count",(ushort)143,command])!;
                        preview.Position=0;int commands=0;while(preview.Position<preview.Length){await Wire.ReadServerFrameAsync(preview,CancellationToken.None);commands++;}
                        commandCounts.Add(commands);
                    }
                    async Task<int> CountReady(){
                        preview.SetLength(0);preview.Position=0;
                        await (Task)typeof(GameServer).GetMethod("ReconcileTicketProjectionAsync",System.Reflection.BindingFlags.Instance|System.Reflection.BindingFlags.NonPublic)!.Invoke(probeGame,[preview,previewSession,(ushort)1715])!;
                        await (Task)dispatch.Invoke(probeGame,[preview,previewSession,"history-ready-count",(ushort)1715,heartbeat])!;
                        preview.Position=0;int count=0;while(preview.Position<preview.Length){await Wire.ReadServerFrameAsync(preview,CancellationToken.None);count++;}
                        return count;
                    }
                    int readyCount=await CountReady();
                    int socialCount=0;
                    if(socialCommand){
                        preview.SetLength(0);preview.Position=0;
                        await (Task)dispatch.Invoke(probeGame,[preview,previewSession,"history-social-count",(ushort)120,Array.Empty<byte>()])!;
                        preview.Position=0;while(preview.Position<preview.Length){await Wire.ReadServerFrameAsync(preview,CancellationToken.None);socialCount++;}
                    }
                    var roomCounts=new List<int>();
                    foreach(var command in roomCommands){
                        preview.SetLength(0);preview.Position=0;
                        await (Task)dispatch.Invoke(probeGame,[preview,previewSession,"room-network-count",command.Opcode,command.Body])!;
                        await (Task)typeof(GameServer).GetMethod("CompleteInitialTownAppearanceAsync",System.Reflection.BindingFlags.Instance|System.Reflection.BindingFlags.NonPublic)!.Invoke(probeGame,[preview,previewSession,command.Opcode,command.Body])!;
                        preview.Position=0;int roomFrameCount=0;while(preview.Position<preview.Length){await Wire.ReadServerFrameAsync(preview,CancellationToken.None);roomFrameCount++;}roomCounts.Add(roomFrameCount);
                    }
                    int reentryCount=0;int reentryReadyCount=0;
                    if(Reentry(history)){
                        await (Task)dispatch.Invoke(probeGame,[preview,previewSession,"roster-return-count",(ushort)7,Array.Empty<byte>()])!;
                        preview.SetLength(0);preview.Position=0;
                        await (Task)dispatch.Invoke(probeGame,[preview,previewSession,"roster-return-count",(ushort)4,new byte[]{0,0}])!;
                        preview.Position=0;while(preview.Position<preview.Length){await Wire.ReadServerFrameAsync(preview,CancellationToken.None);reentryCount++;}
                        reentryReadyCount=await CountReady();
                    }
                    try{await (Task)dispatch.Invoke(probeGame,[preview,previewSession,"history-count",(ushort)3,new byte[]{0}])!;}catch(IOException error) when(error.Message=="client exit (op3)"){}
                    // Direct dispatch has no network HandleAsync finally.
                    // Perform that same original cleanup for the count probe.
                    previewSession.Stream=null;
                    typeof(GameServer).GetMethod("UnregisterOnline",System.Reflection.BindingFlags.Instance|System.Reflection.BindingFlags.NonPublic)!.Invoke(probeGame,[previewSession]);
                    JsonElement nativeRow;
                    using(var sql=new MySqlConnection(options.ConnectionString)){sql.Open();using var command=new MySqlCommand("SELECT snapshot_json FROM cn100_characters WHERE character_id=1",sql);nativeRow=JsonSerializer.Deserialize<JsonElement>((string)command.ExecuteScalar()!);}
                    operations.Add(new{Kind="native-record",ResetAuctionCache=cacheReset,PersonalCargoVariant=history>=personalStart&&history<accountStart?history-personalStart:-1,AccountCargoVariant=history>=accountStart&&history<bagPeriodStart?history-accountStart:-1,BagPeriodVariant=history>=bagPeriodStart&&history<premiumStart?history-bagPeriodStart:-1,AppearanceVariant=history>=29&&history<49?history-29:-1,MedalRuneVariant=history>=82&&history<98?history-82:-1,CraftVariant=history>=49&&history<82?history-49:-1,PremiumVariant=history>=premiumStart&&history<socialStart?history-premiumStart:-1,SocialVariant=socialCommand?history-socialStart:-1,RoomVariant=history>=roomStart?history-roomStart:-1,TutorialVariant=history>=tutorialStart&&history<roomStart?history-tutorialStart:-1,Row=nativeRow,OtherRows=NativeGuildOracle.OtherRows(store,current.AccountId),OtherAccounts=NativeGuildOracle.OtherAccounts(store,current.AccountId),World=World(),Documents=ReadDocuments(options.ConnectionString),Now=Now()});
                    var historyLogin=await Login();operations.Add(new{Kind="http",historyLogin.Body,historyLogin.Response,Now=Now()});
                    using var historyClient=new TcpClient();await historyClient.ConnectAsync((IPEndPoint)townListener.LocalEndpoint);using var historyStream=historyClient.GetStream();
                    operations.Add(new{Kind="connect",Responses=await Read(historyStream,1),Now=Now()});
                    byte[] historyWait=Packet(8,[]);await historyStream.WriteAsync(historyWait);operations.Add(new{Kind="send",Request=historyWait,Now=Now()});await Task.Delay(100);
                    await Exchange(historyStream,585,new byte[8].Concat(Encoding.ASCII.GetBytes("aabbccddee10")).ToArray(),7);
                    await Exchange(historyStream,1,mid.ToArray(),1);
                    int count=previewFrames.Count-1; // C8 already sent N173.
                    if(count<117||count>600)throw new InvalidOperationException("Original history entry frame count");
                    await Exchange(historyStream,4,[0,0],count);entries++;
                    for(int ci=0;ci<tutorialCommands.Length;ci++)await Exchange(historyStream,143,tutorialCommands[ci],commandCounts[ci]);
                    await Exchange(historyStream,1715,heartbeat,readyCount);
                    if(socialCommand)await Exchange(historyStream,120,[],socialCount);
                    for(int ri=0;ri<roomCommands.Length;ri++)await Exchange(historyStream,roomCommands[ri].Opcode,roomCommands[ri].Body,roomCounts[ri]);
                    if(Reentry(history)){await Exchange(historyStream,7,[],7);await Exchange(historyStream,4,[0,0],reentryCount);entries++;await Exchange(historyStream,1715,heartbeat,reentryReadyCount);}
                    operations.Add(new{Kind="native-check",PersonalCargoVariant=history>=personalStart&&history<accountStart?history-personalStart:-1,AccountCargoVariant=history>=accountStart&&history<bagPeriodStart?history-accountStart:-1,BagPeriodVariant=history>=bagPeriodStart&&history<premiumStart?history-bagPeriodStart:-1,AppearanceVariant=history>=29&&history<49?history-29:-1,MedalRuneVariant=history>=82&&history<98?history-82:-1,CraftVariant=history>=49&&history<82?history-49:-1,PremiumVariant=history>=premiumStart&&history<socialStart?history-premiumStart:-1,SocialVariant=socialCommand?history-socialStart:-1,RoomVariant=history>=roomStart?history-roomStart:-1,TutorialVariant=history>=tutorialStart&&history<roomStart?history-tutorialStart:-1,Row=store.ListCharacters("tcp_account").Single(),World=World(),Documents=ReadDocuments(options.ConnectionString),Now=Now()});
                    await Exchange(historyStream,3,[0],1);await Task.Delay(50);
                    if(history==premiumStart-1)componentPrototype=store.ListCharacters("tcp_account").Single();
                }
            }finally{townAuth.Stop();townStop.Cancel();townListener.Stop();await townAuthLoop;await townGameLoop;}
        }
        var townTrace=new{HistoryCount=historyCount,EntryCount=entries,PersonalCargoCount=NativePersonalCargoOracle.Count,AccountCargoCount=NativeAccountCargoOracle.Count,BagPeriodCount=NativeCargoIntegrationOracle.BagCount,PremiumCount=NativePremiumStateOracle.Count,SocialCount=NativeSocialStateOracle.Count,TutorialCount=NativeTutorialFlagsOracle.Count,RoomCount=NativeTutorialNetworkOracle.Count,Before=townBefore,After=World(),Operations=operations,FinalRole=store.ListCharacters("tcp_account").Single()};
        Console.WriteLine($"CSHARP_TCP_TOWN_SOURCE_PASS operations={operations.Count} entries={entries} personal-cargo={NativePersonalCargoOracle.Count} account-cargo={NativeAccountCargoOracle.Count} bag-period={NativeCargoIntegrationOracle.BagCount} history=2,50,99,100 guild=14 appearance=20 craft=33 medal-rune=16 upgrade,amplify,enchant,emblem,fusion,growth,legacy ready=valid,empty,repeated roster-return=true competing=reject");
        Console.WriteLine($"CSHARP_TCP_GAME_SOURCE_PASS operations={loginOperations.Count} role={role.Id}");
        Console.WriteLine("CSHARP_ENTRY_STATE_SOURCE_PASS final-entry=actual readiness=143,1715,repeated");
        if(componentPrototype==null)throw new InvalidOperationException("Missing stable legacy component prototype");
        var completionProjection=await NativeCompletionProjectionOracle.Read(options.ConnectionString,log,output,componentPrototype!);
        var tutorialCombat=await NativeTutorialCombatOracle.ReadCombat(options.ConnectionString,log,output,componentPrototype!);
        var tutorialNetworkChains=await NativeTutorialCombatOracle.ReadNetworkChains(options.ConnectionString,log,output,componentPrototype!);
        var skillSwitch=await NativeSkillSwitchOracle.Read(options.ConnectionString,log,output,componentPrototype!);
        var townExit=await NativeTownExitOracle.Read(options.ConnectionString,log,output,componentPrototype!);
        var eliteDeployment=NativeEliteDeploymentOracle.Read(options.ConnectionString,log,output,componentPrototype!);
        var ordinaryThreeExit=await NativeOrdinaryThreeExitOracle.Read(options.ConnectionString,log,output,componentPrototype!);
        var townMovement=await NativeTownMovementOracle.Read(options.ConnectionString,log,output,componentPrototype!);
        var ordinaryThreeRoom=await NativeOrdinaryThreeRoomOracle.Read(options.ConnectionString,log,output,componentPrototype!);
        var eliteLoading=await NativeEliteLoadingOracle.Read(options.ConnectionString,log,output,componentPrototype!);
        var townRestClock=NativeTownRestOracle.ReadClock(componentPrototype!);
        var switchLoading=await NativeSwitchLoadingOracle.Read(options.ConnectionString,log,output,componentPrototype!);
        var ordinaryThreeObject=await NativeOrdinaryThreeObjectOracle.Read(options.ConnectionString,log,output,componentPrototype!);
        var townRest=await NativeTownRestOracle.Read(options.ConnectionString,log,output,componentPrototype!);
        var townRestNetwork=await NativeTownRestOracle.ReadNetwork(options.ConnectionString,log,output,componentPrototype!);
        var townRestHost=await NativeTownRestHostOracle.Read(options.ConnectionString,log,output,componentPrototype!);
        var townRestExitReadiness=await NativeTownRestOracle.ReadExitReadiness(options.ConnectionString,log,output,componentPrototype!);
        var selectionSwitch=NativeSelectionSwitchOracle.Read(options.ConnectionString,log,output,componentPrototype!);
        var ordinaryThreeCombat=NativeOrdinaryThreeCombatOracle.Metadata();
        var ordinaryThreeCombatFlow=await NativeOrdinaryThreeCombatOracle.Read(options.ConnectionString,log,output,componentPrototype!);
        var ordinaryThreePickup=await NativeOrdinaryThreePickupOracle.Read(options.ConnectionString,log,output,componentPrototype!);
        var ordinaryThreeSettlement=await NativeOrdinaryThreeSettlementOracle.Read(options.ConnectionString,log,output,componentPrototype!);
        var ordinaryThreeCardUi=await NativeOrdinaryThreeSettlementOracle.ReadUi(options.ConnectionString,log,output,componentPrototype!);
        var ordinaryThreeCardClaim=await NativeOrdinaryThreeCardClaimOracle.Read(options.ConnectionString,log,output,componentPrototype!);
        var ordinaryThreeNetwork=await NativeOrdinaryThreeNetworkOracle.Read(options.ConnectionString,log,output,componentPrototype!);
        var ordinaryThreeSelectedBoundaries=await NativeOrdinaryThreeNetworkOracle.ReadSelectedBoundaries(options.ConnectionString,log,output,componentPrototype!);
        var ordinaryThreePickupSelectedBoundaries=await NativeOrdinaryThreeNetworkOracle.ReadPickupSelectedBoundaries(options.ConnectionString,log,output,componentPrototype!);
        var ordinaryThreeCardNetwork=await NativeOrdinaryThreeCardNetworkOracle.Read(options.ConnectionString,log,output,componentPrototype!);
        var ordinaryThreeSettlementPublishFailures=await NativeOrdinaryThreeSettlementPublishOracle.Read(options.ConnectionString,log,output,componentPrototype!);
        var ordinaryThreePublishFailures=await NativeOrdinaryThreeNetworkOracle.ReadPublishFailures(options.ConnectionString,log,output,componentPrototype!);
        var ordinaryThreeReceipt=await NativeOrdinaryThreeReceiptOracle.Read(options.ConnectionString,log,output,componentPrototype!);
        var ordinaryThreeNetworkFailures=await NativeOrdinaryThreeNetworkOracle.ReadFailures(options.ConnectionString,log,output,componentPrototype!);
        var ordinaryThreePickupNetworkFailures=await NativeOrdinaryThreeNetworkOracle.ReadPickupFailures(options.ConnectionString,log,output,componentPrototype!);
        var selectionMutations=await NativeSelectionMutationsOracle.Read(options.ConnectionString,log,output,componentPrototype!);
        var ordinaryThreeCardFlow=await NativeOrdinaryThreeCardFlowOracle.Read(options.ConnectionString,log,output,componentPrototype!);
        var ordinaryThreeCardCycle=await NativeOrdinaryThreeCardCycleOracle.Read(options.ConnectionString,log,output,componentPrototype!);
        var ordinaryThreeCardSelection=await NativeOrdinaryThreeCardSelectionOracle.Read(options.ConnectionString,log,output,componentPrototype!);
        var journeyCardHandoff=await NativeJourneyCardHandoffOracle.Read(options.ConnectionString,log,output,componentPrototype!);
        var journeyRestore=await NativeJourneyRestoreOracle.Read(options.ConnectionString,log,output,componentPrototype!);
        var ordinaryThreePickupLoadFailures=await NativeOrdinaryThreeNetworkOracle.ReadPickupLoadFailures(options.ConnectionString,log,output,componentPrototype!);
        var ordinaryThreeNetworkGuards=await NativeOrdinaryThreeNetworkOracle.ReadGuards(options.ConnectionString,log,output,componentPrototype!);
        var selectionFragments=NativeSelectionFragmentsOracle.Read(options.ConnectionString,log,output,componentPrototype!);
        var selectionPackets=await NativeSelectionPacketsOracle.Read(options.ConnectionString,log,output,componentPrototype!);
        var selectionFailures=await NativeSelectionFailuresOracle.Read(options.ConnectionString,log,output,componentPrototype!);
        var selectionWarm=await NativeSelectionWarmOracle.Read(options.ConnectionString,log,output,componentPrototype!);
        var selectionTransport=await NativeSelectionTransportOracle.Read(options.ConnectionString,log,output,componentPrototype!);
        var dailySession=await NativeDailySessionOracle.Read(options.ConnectionString,log,output,componentPrototype!);
        var journey=await NativeJourneyOracle.Read(options.ConnectionString,log,output,componentPrototype!);
        var journeyProjection=await NativeJourneyOracle.ReadProjection(options.ConnectionString,log,output,componentPrototype!);
        var journeyPickup=await NativeJourneyOracle.ReadPickupBoundaries(options.ConnectionString,log,output,componentPrototype!);
        var selectionFixedShape=NativeSelectionFixedShapeOracle.Read(options.ConnectionString,log,output,componentPrototype!);
        var selectionStoryHunt=NativeSelectionStoryHuntOracle.Read(options.ConnectionString,log,output,componentPrototype!);
        var selectionAccepted=NativeSelectionAcceptedOracle.Read(options.ConnectionString,log,output,componentPrototype!);
        var selectionSync=NativeSelectionSyncOracle.Read(options.ConnectionString,log,output,componentPrototype!);
        var selectionAllowance=NativeSelectionAllowanceOracle.Read(options.ConnectionString,log,output,componentPrototype!);
        var townRestSelectionSessions=await NativeTownRestOracle.ReadSelectionSessions(options.ConnectionString,log,output,componentPrototype!);
        var tutorialDeath=await NativeTutorialLifeOracle.ReadDeath(options.ConnectionString,log,output,componentPrototype!);
        var tutorialRevival=await NativeTutorialLifeOracle.ReadRevival(options.ConnectionString,log,output,componentPrototype!);
        var tutorialLifeNetwork=await NativeTutorialLifeOracle.ReadNetwork(options.ConnectionString,log,output,componentPrototype!);
        var tutorialFinish=await NativeTutorialFinishOracle.Read(options.ConnectionString,log,output,componentPrototype!);
        var tutorialBossCheck=await NativeTutorialFinishOracle.ReadBoss(options.ConnectionString,log,output,componentPrototype!);
        var tutorialAdvancedNetwork=await NativeTutorialCombatOracle.ReadAdvancedNetwork(options.ConnectionString,log,output,componentPrototype!);
        var tutorialAccepted=await NativeTutorialCombatOracle.ReadAccepted(options.ConnectionString,log,output,componentPrototype!);
        var tutorialAdvanced=await NativeTutorialCombatOracle.ReadAdvanced(options.ConnectionString,log,output,componentPrototype!);
        var tutorialGold=await NativeTutorialCombatOracle.ReadGold(options.ConnectionString,log,output,componentPrototype!);
        var tutorialGrowth=NativeTutorialCombatOracle.ReadGrowth();
        var tutorialCompletion=await NativeTutorialCombatOracle.ReadCompletion(options.ConnectionString,log,output,componentPrototype!);
        var roomTransition=await NativeRoomTransitionOracle.Read(options.ConnectionString,log,output,componentPrototype!);
        var roomLoading=await NativeRoomLoadingOracle.Read(options.ConnectionString,log,output,componentPrototype!);
        var tutorialBootstrap=await NativeTutorialBootstrapOracle.Read(options.ConnectionString,log,output,componentPrototype!);
        var premiumState=await NativePremiumStateOracle.Read(options.ConnectionString,log,output,componentPrototype!);
        var socialState=await NativeSocialStateOracle.Read(options.ConnectionString,log,output,componentPrototype!);
        var tutorialFlags=await NativeTutorialFlagsOracle.Read(options.ConnectionString,log,output,componentPrototype!);
        var festivals=await NativeFestivalOracle.Read(store,cfg,log,role);
        var guilds=await NativeGuildOracle.Read(options.ConnectionString,log,output,componentPrototype!);
        var appearanceViews=await NativeAppearanceOracle.Read(options.ConnectionString,log,output,componentPrototype!);
        var craftViews=await NativeCraftOracle.Read(options.ConnectionString,log,output,componentPrototype!);
        var medalRune=await NativeMedalRuneOracle.Read(options.ConnectionString,log,output,componentPrototype!);
        var cargoPeriods=NativeCargoPeriodOracle.Read();var personalCargo=NativePersonalCargoOracle.Read(componentPrototype!);var accountCargo=await NativeAccountCargoOracle.Read(options.ConnectionString,log,output,componentPrototype!);
        return new{DailySession=dailySession,SelectionTransport=selectionTransport,OrdinaryThreePublishFailures=ordinaryThreePublishFailures,OrdinaryThreeReceipt=ordinaryThreeReceipt,SelectionWarm=selectionWarm,OrdinaryThreePickupSelectedBoundaries=ordinaryThreePickupSelectedBoundaries,OrdinaryThreeCardNetwork=ordinaryThreeCardNetwork,OrdinaryThreeSettlementPublishFailures=ordinaryThreeSettlementPublishFailures,OrdinaryThreeSelectedBoundaries=ordinaryThreeSelectedBoundaries,JourneyRestore=journeyRestore,SelectionFailures=selectionFailures,OrdinaryThreeCardFlow=ordinaryThreeCardFlow,OrdinaryThreeCardCycle=ordinaryThreeCardCycle,OrdinaryThreeCardSelection=ordinaryThreeCardSelection,JourneyCardHandoff=journeyCardHandoff,OrdinaryThreePickupLoadFailures=ordinaryThreePickupLoadFailures,OrdinaryThreeNetworkGuards=ordinaryThreeNetworkGuards,SelectionFragments=selectionFragments,SelectionPackets=selectionPackets,SelectionMutations=selectionMutations,OrdinaryThreePickupNetworkFailures=ordinaryThreePickupNetworkFailures,OrdinaryThreeCardClaim=ordinaryThreeCardClaim,OrdinaryThreeNetwork=ordinaryThreeNetwork,OrdinaryThreeNetworkFailures=ordinaryThreeNetworkFailures,TownRestHost=townRestHost,SourceBaselineDocuments=ReadDocuments(options.ConnectionString),JourneyPickup=journeyPickup,SelectionAccepted=selectionAccepted,SelectionStoryHunt=selectionStoryHunt,Journey=journey,JourneyProjection=journeyProjection,SelectionFixedShape=selectionFixedShape,OrdinaryThreeSettlementFlow=ordinaryThreeSettlement,OrdinaryThreeSettlement=ordinaryThreeSettlement,OrdinaryThreeCardUi=ordinaryThreeCardUi,SelectionAllowance=selectionAllowance,SelectionSync=selectionSync,OrdinaryThreePickup=ordinaryThreePickup,OrdinaryThreeCombatFlow=ordinaryThreeCombatFlow,TownRestSelectionSessions=townRestSelectionSessions,TownRestExitReadiness=townRestExitReadiness,OrdinaryThreeCombat=ordinaryThreeCombat,SelectionSwitch=selectionSwitch,TownRestNetwork=townRestNetwork,TownRest=townRest,SwitchLoading=switchLoading,OrdinaryThreeObject=ordinaryThreeObject,OrdinaryThreeRoom=ordinaryThreeRoom,EliteLoading=eliteLoading,TownRestClock=townRestClock,OrdinaryThreeExit=ordinaryThreeExit,TownMovement=townMovement,TutorialDeath=tutorialDeath,TutorialRevival=tutorialRevival,TutorialLifeNetwork=tutorialLifeNetwork,TutorialFinish=tutorialFinish,TutorialBossCheck=tutorialBossCheck,TutorialAdvancedNetwork=tutorialAdvancedNetwork,TutorialAccepted=tutorialAccepted,EliteDeployment=eliteDeployment,TutorialAdvanced=tutorialAdvanced,TutorialGold=tutorialGold,SkillSwitch=skillSwitch,TownExit=townExit,TutorialCombat=tutorialCombat,TutorialNetworkChains=tutorialNetworkChains,TutorialCompletion=tutorialCompletion,RoomLoading=roomLoading,TutorialGrowth=tutorialGrowth,RoomTransition=roomTransition,CompletionProjection=completionProjection,TutorialBootstrap=tutorialBootstrap,PremiumState=premiumState,SocialState=socialState,TutorialFlags=tutorialFlags,CargoPeriods=cargoPeriods,PersonalCargo=personalCargo,AccountCargo=accountCargo,MedalRune=medalRune,InitialAccount=initial,Operations=loginOperations,Role=role,MailItems=NativeMailOracle.Items(role),OzmaCases=NativeMailOracle.OzmaCases(role),Festivals=festivals,Guilds=guilds,Appearance=appearanceViews,Craft=craftViews,AradCases=aradCases,AradProgressCases=aradProgressCases,AradSyncCases=aradSyncCases,AradMaterialCases=aradMaterialCases,AradPrepare=aradPrepare,TownTrace=townTrace,Constants=NativeEntryConstants.Read(),ChannelTime=channelTime,Entry=new{AradDefaults=new AradAccount(),BeforeWorld=beforeWorld,AfterWorld=afterWorld,Initial=entry,Ready143=ready143,Ready1715=ready1715,Repeated=repeated}};
    }
    private sealed record HttpResult(byte[] Body,byte[] Response);
}
