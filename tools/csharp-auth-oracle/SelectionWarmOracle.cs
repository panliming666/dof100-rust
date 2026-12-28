using System.Reflection;
using System.Buffers.Binary;
using System.Net;
using System.Net.Sockets;
using System.Text;
using System.Text.Json;
using System.Text.Json.Nodes;
using FreshRoot;
using MySqlConnector;

internal static class NativeSelectionWarmOracle
{
    private const BindingFlags Private=BindingFlags.Instance|BindingFlags.NonPublic;
    private static object File(CharStore store)=>typeof(CharStore).GetField("_file",Private)!.GetValue(store)!;
    private static object Property(CharStore store,string name)=>File(store).GetType().GetProperty(name)!.GetValue(File(store))!;
    private static long? FixedVersion(CharRow row)=>(long?)typeof(CharRow).GetProperty("FixedMaterialRevision",Private)!.GetValue(row);
    private static object Scene(CharStore store,GameSession session){var view=store.GuildFor(session.Selected,DateTimeOffset.UtcNow);return new{Guild=view==null?0u:(uint)view.Group.Id,Circle=view==null?0u:(uint)GuildExtensionRules.Group(view.Group,session.Selected!.Id)};}
    private static void Replace(CharStore store,CharRow row){var next=File(store).GetType().GetMethod("StageRoster")!.Invoke(File(store),null)!;next.GetType().GetProperty("Characters")!.SetValue(next,((List<CharRow>)Property(store,"Characters")).Select(role=>role.Id==row.Id?row:role).ToList());typeof(CharStore).GetMethod("SaveFile",Private)!.Invoke(store,[next]);}
    private static CharRow Physical(string connection,int id){using var db=new MySqlConnection(connection);db.Open();using var cmd=new MySqlCommand("SELECT snapshot_json FROM cn100_characters WHERE character_id=@id",db);cmd.Parameters.AddWithValue("@id",id);return JsonSerializer.Deserialize<CharRow>((string)cmd.ExecuteScalar()!)!;}
    private static (long Revision,JsonElement Globals) World(string connection){using var db=new MySqlConnection(connection);db.Open();using var cmd=new MySqlCommand("SELECT revision,globals_json FROM cn100_world WHERE singleton=1",db);using var r=cmd.ExecuteReader();if(!r.Read())throw new InvalidDataException();return(r.GetInt64(0),JsonSerializer.Deserialize<JsonElement>(r.GetString(1)));}
    private static CharRow[] Rows(string connection,CharStore store)=>((List<CharRow>)Property(store,"Characters")).Select(row=>Physical(connection,row.Id)).ToArray();
    private static object[] Documents(string connection){using var db=new MySqlConnection(connection);db.Open();using var cmd=new MySqlCommand("SELECT document_key,revision,payload FROM cn100_documents ORDER BY document_key",db);using var r=cmd.ExecuteReader();var rows=new List<object>();while(r.Read())rows.Add(new{Key=r.GetString(0),Revision=r.GetInt64(1),Payload=JsonSerializer.Deserialize<JsonElement>(r.GetString(2))});return rows.ToArray();}
    private static object Adventure(GameSession s)=>new{Owner=s.AdventureOwner,Day=s.AdventureDay,Progress=s.Adventure,MasteryLevel=s.ChallengeMasteryLevel,LastExperience=s.LastMasteryExperience,Challenge1763=s.ChallengeRows==null?null:Packets.AdventureChallenges(s.ChallengeRows,s.FeaturedChallenge),s.AradRefreshAt};
    private static readonly Type Timer=typeof(GameServer).GetNestedType("TownRest",BindingFlags.NonPublic)!;
    private static object RestTable(GameServer game)=>typeof(GameServer).GetField("_townRests",Private)!.GetValue(game)!;
    private static object? Rest(GameServer game,GameSession s){var table=RestTable(game);object?[] args=[s,null];if(!(bool)table.GetType().GetMethod("TryGetValue",[typeof(GameSession),Timer.MakeByRefType()])!.Invoke(table,args)!)return null;var value=args[1]!;return new{Character=(int)Timer.GetField("Character",Private)!.GetValue(value)!,LeftMs=(long)Timer.GetField("LeftMs",Private)!.GetValue(value)!,Tick=(long)Timer.GetField("Tick",Private)!.GetValue(value)!,Running=(bool)Timer.GetField("Running",Private)!.GetValue(value)!,Display=(int)Timer.GetField("Display",Private)!.GetValue(value)!};}
    private static void Elapse(GameServer game,GameSession s){var table=RestTable(game);object?[] args=[s,null];if(!(bool)table.GetType().GetMethod("TryGetValue",[typeof(GameSession),Timer.MakeByRefType()])!.Invoke(table,args)!)throw new InvalidDataException("Actual warm C4 did not create its town rest timer");Timer.GetField("Tick",Private)!.SetValue(args[1],Environment.TickCount64-12001);}
    private static void LeaveFault(string connection,int id,bool create){using var db=new MySqlConnection(connection);db.Open();using var command=new MySqlCommand(create?$"CREATE TRIGGER selection_warm_leave_fault BEFORE UPDATE ON cn100_characters FOR EACH ROW BEGIN IF OLD.character_id={id} THEN SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='actual warm unregister rest save rejected'; END IF; END":"DROP TRIGGER IF EXISTS selection_warm_leave_fault",db);command.ExecuteNonQuery();}
    private sealed class ObservedStream:MemoryStream {internal Action<byte[]>? Observe;public override ValueTask WriteAsync(ReadOnlyMemory<byte> buffer,CancellationToken token=default){token.ThrowIfCancellationRequested();Observe?.Invoke(buffer.ToArray());return base.WriteAsync(buffer,token);}}
    private static void Audit(string connection,int id,bool create){using var db=new MySqlConnection(connection);db.Open();foreach(string sql in create?new[]{"CREATE TABLE selection_warm_audit (ordinal_value BIGINT NOT NULL AUTO_INCREMENT PRIMARY KEY,revision BIGINT NOT NULL,globals_json LONGTEXT NOT NULL,role_json LONGTEXT NOT NULL) ENGINE=InnoDB",$"CREATE TRIGGER selection_warm_world AFTER UPDATE ON cn100_world FOR EACH ROW INSERT INTO selection_warm_audit(revision,globals_json,role_json) SELECT NEW.revision,NEW.globals_json,snapshot_json FROM cn100_characters WHERE character_id={id}"}:new[]{"DROP TRIGGER IF EXISTS selection_warm_world","DROP TABLE IF EXISTS selection_warm_audit"}){using var command=new MySqlCommand(sql,db);command.ExecuteNonQuery();}}
    private static object[] Saves(string connection){using var db=new MySqlConnection(connection);db.Open();using var command=new MySqlCommand("SELECT revision,globals_json,role_json FROM selection_warm_audit ORDER BY ordinal_value",db);using var r=command.ExecuteReader();var saves=new List<object>();while(r.Read())saves.Add(new{Revision=r.GetInt64(0),Globals=JsonSerializer.Deserialize<JsonElement>(r.GetString(1)),Row=JsonSerializer.Deserialize<CharRow>(r.GetString(2))});return saves.ToArray();}
    // Use the original inventory commit to create an actual account-wide
    // fixed-material revision, not a fabricated hidden token.
    private static void ChangeFixed(CharStore store,CharRow row,bool credit)
    {
        var current=store.ListCharacters(row.AccountId).Single(role=>role.Id==row.Id);
        var commit=typeof(CharStore).GetMethod("CommitCharacterState",Private,null,[typeof(CharRow),typeof(string)],null)!;
        var write=typeof(CharStore).GetMethod("WithInventory",BindingFlags.Static|BindingFlags.NonPublic,null,[typeof(string),typeof(List<(int,long,long)>)],null)!;
        var bag=CharStore.GetInventory(current);bag.RemoveAll(item=>item.ItemId==3033);
        if(credit)bag.Add((363,3033,1));
        if(commit.Invoke(store,[current,(string)write.Invoke(null,[current.StateJson,bag])!])==null)throw new InvalidOperationException("Actual fixed-material credit/debit rejected");
    }
    // Separate live fixture: the full source and focused runners both use
    // the same isolated preview schema, leaving their original seed untouched.
    // C469/N402 is a real serialized dispatcher barrier, so no guessed C4
    // frame count or timeout-as-success is required.
    private static async Task<object> ReadTcp(string connection,FileLog log,string output,CharRow prototype,bool reconnect=false,bool landing=false,int opaque=-1,int warm=-1,bool onlineOwner=false,int cross=-1,int stale=-1,int transport=0)
    {
        var fixture=NativeGameOracle.PreviewStore(connection,log,Path.Combine(output,transport>0?$"selection-native-transport-{transport}":stale>=0?$"selection-stale-family-{stale}":cross>=0?$"selection-cross-role-tcp-preview-{cross}":onlineOwner?"selection-online-owner-tcp-preview":warm>=0?$"selection-same-role-warm-tcp-preview-{warm}":opaque>=0?$"selection-opaque-tcp-preview-{opaque}":landing?"selection-reconnect-landing-tcp-preview":reconnect?"selection-reconnect-tcp-preview":"selection-warm-tcp-preview"));
        var store=fixture.Store;string preview=Environment.GetEnvironmentVariable("CN100_PREVIEW_CONNECTION")!;
        CharRow row;
        if(opaque>=0){const string owner="opaque_ext";if(!store.CreateAccount(owner,FixtureCredentials.LoginSecret))throw new InvalidDataException("New opaque extension account rejected");row=store.CreateCharacter(owner,"存档扩展测试",0,0,1)??throw new InvalidDataException("Original opaque extension character rejected");}
        else row=NativeSelectionMutationsOracle.Seed(store,prototype,0);
        var clean=JsonNode.Parse(CharStore.NewState(0,20,1))!.AsObject();
        clean["tutorial_finished"]=true;clean["town_rest_seconds"]=reconnect||onlineOwner||transport>0||(opaque>=0&&opaque!=3)?0:600;clean["gold"]=100000;
        clean["inventory"]=onlineOwner?new JsonArray(new JsonArray(65,8474,1),new JsonArray(66,1065,1)):new JsonArray(new JsonArray(65,8474,1));
        clean[SkillSwitchCN.Key]=JsonSerializer.SerializeToNode(new SkillSwitchCN.Loadout(38,[new SkillSwitchCN.Part(12,0,65,8474,0,0,0)]));
        row=row with{Job=0,Level=20,StateJson=clean.ToJsonString()};Replace(store,row);
        CharRow? peerRow=null;
        if(cross>=0||transport>0){
            string secondOwner=transport>0?"transport_peer":row.AccountId;if(transport>0&&!store.CreateAccount(secondOwner,FixtureCredentials.LoginSecret))throw new InvalidDataException("Original second transport account creation failed");
            peerRow=store.CreateCharacter(secondOwner,"同账号切换乙",0,transport>0?0:1,1)??throw new InvalidDataException("Original cross-role peer creation failed");
            var other=JsonNode.Parse(CharStore.NewState(0,25,1))!.AsObject();
            other["tutorial_finished"]=true;other["town_rest_seconds"]=transport>0?0:300;other["gold"]=200000;
            other["inventory"]=new JsonArray(new JsonArray(65,1065,2));
            other["accepted_quests"]=new JsonArray(3146);other["completed_quests"]=new JsonArray(3145);
            peerRow=peerRow with{Job=0,Level=25,StateJson=other.ToJsonString()};Replace(store,peerRow);
        }
        if((opaque<0||opaque==3)&&(stale<0||stale==5))ChangeFixed(store,row,true);
        // Prime the real Arad/day/account data before the network fixture.
        // All random output is already durably owned by its original Source.
        var prime=new GameServer(fixture.Config,store,log,new AuthPending());
        using(var stream=new MemoryStream()){
            var session=new GameSession{Authed=true,Account=row.AccountId,Roster=store.ListCharacters(row.AccountId),Phase="Roster",Stream=stream,GamePort=10019,Perks=SoloPerks.Legacy,IsLoopback=true};
            var index=checked((ushort)session.Roster.FindIndex(role=>role.Id==row.Id));
            await(Task)typeof(GameServer).GetMethod("DispatchAsync",Private)!.Invoke(prime,[stream,session,"selection-tcp-prime",(ushort)4,BitConverter.GetBytes(index)])!;
            await(Task)typeof(GameServer).GetMethod("CompleteInitialTownAppearanceAsync",Private)!.Invoke(prime,[stream,session,(ushort)4,BitConverter.GetBytes(index)])!;
            session.Stream=null;typeof(GameServer).GetMethod("UnregisterOnline",Private)!.Invoke(prime,[session]);
        }
        if(peerRow!=null){
            using var stream=new MemoryStream();int primedPeerId=peerRow.Id;string primedAccount=peerRow.AccountId;
            var session=new GameSession{Authed=true,Account=primedAccount,Roster=store.ListCharacters(primedAccount),Phase="Roster",Stream=stream,GamePort=10019,Perks=SoloPerks.Legacy,IsLoopback=true};
            var index=checked((ushort)session.Roster.FindIndex(role=>role.Id==primedPeerId));
            await(Task)typeof(GameServer).GetMethod("DispatchAsync",Private)!.Invoke(prime,[stream,session,"selection-cross-peer-prime",(ushort)4,BitConverter.GetBytes(index)])!;
            await(Task)typeof(GameServer).GetMethod("CompleteInitialTownAppearanceAsync",Private)!.Invoke(prime,[stream,session,(ushort)4,BitConverter.GetBytes(index)])!;
            session.Stream=null;typeof(GameServer).GetMethod("UnregisterOnline",Private)!.Invoke(prime,[session]);
            peerRow=store.ListCharacters(primedAccount).Single(r=>r.Id==primedPeerId);
        }
        row=store.ListCharacters(row.AccountId).Single(r=>r.Id==row.Id);
        if(warm>=0||onlineOwner||peerRow!=null){
            // The actual original mailbox implementation persists the
            // initial unread message before starting the live host.
            var field=typeof(GameServer).GetField("_auctionState",Private)!;var book=field.GetValue(prime)!;
            typeof(GameServer).GetMethod("AppendAuctionMail",Private)!.Invoke(prime,[book,row.Id,row.AccountId,"赛丽亚",onlineOwner?"在线唯一领取见证":peerRow!=null?"跨角甲信":"选角缓存见证",onlineOwner?"仅当前角色持有者领取":peerRow!=null?"跨角共享邮箱":"同角色重选保留共享邮箱",onlineOwner?1234L:0L,0L,null,null,false]);
            // Keep the two roles' unread counts distinguishable in both the
            // focused fixture and full source suite (which can retain an
            // earlier legitimate mail for A).
            if(peerRow!=null)for(int n=0;n<(cross>=0?3:2);n++)typeof(GameServer).GetMethod("AppendAuctionMail",Private)!.Invoke(prime,[book,peerRow.Id,peerRow.AccountId,"赛丽亚",$"跨角乙信{n}","不同角色的未读计数",0L,0L,null,null,false]);
        }
        var reset=JsonNode.Parse(row.StateJson)!.AsObject();reset["town_rest_seconds"]=reconnect||onlineOwner||transport>0||(opaque>=0&&opaque!=3)?0:600;
        var commit=typeof(CharStore).GetMethod("CommitCharacterState",Private,null,[typeof(CharRow),typeof(string)],null)!;
        row=(CharRow?)commit.Invoke(store,[row,reset.ToJsonString()])??throw new InvalidOperationException("TCP rest fixture rejected");
        if(peerRow!=null){var other=JsonNode.Parse(peerRow.StateJson)!.AsObject();other["town_rest_seconds"]=transport>0?0:300;peerRow=(CharRow?)commit.Invoke(store,[peerRow,other.ToJsonString()])??throw new InvalidOperationException("Original cross-role peer rest fixture rejected");}
        if(opaque>=0){
            var updated=JsonNode.Parse(row.StateJson)!.AsObject();if(opaque==1){updated["fatigue_day"]="20000101";updated["fatigue"]=12;}updated["last_public_town"]="bad-type-legacy-value";if(opaque==2){updated["hope_maze"]=4;updated["hope_ticket_123"]="bad-known-type";}
            // The original state keeps unknown nested properties, including
            // names which are meaningful only at the top level. Escaped key
            // spelling and whitespace make the no-write raw witness explicit.
            string extension="{\n  \"unknown_test\" : {\"inner\":[1,null,{\"inventory\":\"opaque\",\"hope_ticket_123\":true}],\"text\":\"value\"},\n  \"\\u0075nknown_escaped\" : [null,\"string-not-number\",{\"n\":3}],\n  \"unknown_bad_type\" : false,\n  "+updated.ToJsonString()[1..];
            row=row with{StateJson=extension};Replace(store,row);
            if(opaque!=3&&Physical(preview,row.Id).StateJson!=extension)throw new InvalidDataException("Original raw opaque setup lost its physical bytes");
            if(opaque==3){var physical=Physical(preview,row.Id);var inside=JsonNode.Parse(physical.StateJson)!.AsObject();var logical=store.ListCharacters(row.AccountId).Single(r=>r.Id==row.Id);if(FixedVersion(logical)==null||CharStore.GetInventory(physical).Any(item=>item.ItemId==3033)||!CharStore.GetInventory(logical).Any(item=>item.ItemId==3033)||!JsonNode.DeepEquals(inside["unknown_test"],JsonNode.Parse(extension)!["unknown_test"]))throw new InvalidDataException("Original positive pool must keep unknown values physical and fixed material logical");// Establish the original canonical source view after a real
                // debit/credit cycle; user extension spelling may normalize at
                // that legitimate save, while all opaque values must survive.
                ChangeFixed(store,logical,false);ChangeFixed(store,logical,true);row=store.ListCharacters(logical.AccountId).Single(r=>r.Id==logical.Id);
                var normalized=JsonNode.Parse(Physical(preview,row.Id).StateJson)!.AsObject();foreach(string key in new[]{"unknown_test","unknown_escaped","unknown_bad_type","last_public_town"})if(!JsonNode.DeepEquals(inside[key],normalized[key]))throw new InvalidDataException("Original canonical pool cycle lost opaque field "+key);
            }
        }
        var before=World(preview);var all=Rows(preview,store);var accounts=JsonSerializer.SerializeToElement(Property(store,"Accounts"));
        var account=accounts.EnumerateArray().Single(a=>a.GetProperty("Id").GetString()==row.AccountId);
        var docs=Documents(preview);var operations=new List<object>();
        var pending=new AuthPending();var auth=new AuthHttpHost(store,log,pending);
        using var stop=new CancellationTokenSource();var authLoop=auth.RunAsync(stop.Token);
        var listener=new TcpListener(IPAddress.Loopback,0);listener.Start();
        var game=new GameServer(fixture.Config,store,log,pending,handoff:reconnect?new ChannelHandoff(log):null);var gameLoop=game.RunAsync(listener,stop.Token);
        long Now()=>DateTimeOffset.UtcNow.ToUnixTimeMilliseconds();
        ushort sequence=0;
        byte[] Packet(ushort op,byte[] body){
            var frame=new byte[13+body.Length];frame[0]=1;BinaryPrimitives.WriteUInt16LittleEndian(frame.AsSpan(1),op);
            BinaryPrimitives.WriteInt32LittleEndian(frame.AsSpan(3),frame.Length);
            BinaryPrimitives.WriteUInt16LittleEndian(frame.AsSpan(11),sequence++);body.CopyTo(frame,13);
            BinaryPrimitives.WriteUInt32LittleEndian(frame.AsSpan(7),Wire.Checksum(frame.AsSpan(11)));return frame;
        }
        async Task<byte[][]> Read(NetworkStream stream,int count){
            var frames=new List<byte[]>();using var timeout=new CancellationTokenSource(TimeSpan.FromSeconds(10));
            for(int i=0;i<count;i++)frames.Add(await Wire.ReadServerFrameAsync(stream,timeout.Token));
            return frames.ToArray();
        }
        async Task<int[]> FragmentWrite(NetworkStream stream,byte[] request){
            var sizes=new List<int>();int offset=0;
            while(offset<request.Length){
                int remain=request.Length-offset;
                int take=Math.Min(remain,offset<13?1:offset<24?2:offset<80?7:31);
                await stream.WriteAsync(request.AsMemory(offset,take));sizes.Add(take);offset+=take;
                if(offset<request.Length)await Task.Delay(2);
            }
            return sizes.ToArray();
        }
        async Task Exchange(NetworkStream stream,ushort op,byte[] body,int count){
            byte[] request=Packet(op,body);long now=Now(),tick=Environment.TickCount64;
            if(transport>0){var fragments=await FragmentWrite(stream,request);operations.Add(new{Kind="exchange",Request=request,Fragments=fragments,Responses=await Read(stream,count),Now=now,Tick=tick});}
            else{await stream.WriteAsync(request);operations.Add(new{Kind="exchange",Request=request,Responses=await Read(stream,count),Now=now,Tick=tick});}
        }
        async Task Select(NetworkStream stream,ushort index){
            byte[] request=Packet(4,BitConverter.GetBytes(index)).Concat(Packet(469,[])).ToArray();
            long now=Now(),tick=Environment.TickCount64;int[]? fragments=null;if(transport>0)fragments=await FragmentWrite(stream,request);else await stream.WriteAsync(request);
            var frames=new List<byte[]>();int notices=0;using var timeout=new CancellationTokenSource(TimeSpan.FromSeconds(30));
            for(int i=0;i<600;i++){
                var frame=await Wire.ReadServerFrameAsync(stream,timeout.Token);frames.Add(frame);
                if(frame[0]==0&&BitConverter.ToUInt16(frame,1)==402&&++notices==2)break;
            }
            if(frames.Count<100||notices!=2||frames[^1][0]!=0||BitConverter.ToUInt16(frames[^1],1)!=402||
                !frames.Any(p=>p[0]==1&&BitConverter.ToUInt16(p,1)==4&&p[16]==1))
                throw new InvalidOperationException("Actual C4 TCP barrier did not complete");
            if(transport>0)operations.Add(new{Kind="exchange",Request=request,Fragments=fragments,Responses=frames,Now=now,Tick=tick});else operations.Add(new{Kind="exchange",Request=request,Responses=frames,Now=now,Tick=tick});
        }
        CharRow final; (long Revision,JsonElement Globals) after; long? requestedFixed,currentFixed;
        try {
            byte[] body=JsonSerializer.SerializeToUtf8Bytes(new{account=row.AccountId,password=FixtureCredentials.LoginSecret,mac="aabbccddee10"});
            using(var client=new TcpClient()){
                await client.ConnectAsync(IPAddress.Loopback,AuthHttpHost.Port);
                using var stream=client.GetStream();byte[] header=Encoding.ASCII.GetBytes($"POST /auth/login HTTP/1.1\r\nHost: localhost\r\nContent-Length: {body.Length}\r\nConnection: close\r\n\r\n");
                long now=Now(),tick=Environment.TickCount64;await stream.WriteAsync(header);await stream.WriteAsync(body);using var response=new MemoryStream();await stream.CopyToAsync(response);
                operations.Add(new{Kind="http",Body=body,Response=response.ToArray(),Now=now,Tick=tick});
            }
            using var clientTcp=new TcpClient();if(transport>0)clientTcp.NoDelay=true;await clientTcp.ConnectAsync((IPEndPoint)listener.LocalEndpoint);using var tcp=clientTcp.GetStream();
            operations.Add(new{Kind="connect",Responses=await Read(tcp,1),Now=Now(),Tick=Environment.TickCount64});
            byte[] early=Packet(8,[]);if(transport>0){var fragments=await FragmentWrite(tcp,early);operations.Add(new{Kind="send",Request=early,Fragments=fragments,Now=Now(),Tick=Environment.TickCount64});}else{await tcp.WriteAsync(early);operations.Add(new{Kind="send",Request=early,Now=Now(),Tick=Environment.TickCount64});}await Task.Delay(100);
            await Exchange(tcp,585,new byte[8].Concat(Encoding.ASCII.GetBytes("aabbccddee10")).ToArray(),7);
            var mid=new List<byte>();byte[] ownerBytes=Encoding.ASCII.GetBytes(row.AccountId);Wire.PutU32(mid,(uint)ownerBytes.Length);mid.AddRange(ownerBytes);mid.Add(0);Wire.PutU32(mid,0);mid.Add(0);Wire.PutU32(mid,0);Wire.PutU32(mid,512);mid.AddRange(new byte[512+12+2]);
            await Exchange(tcp,1,mid.ToArray(),1);
            ushort index=checked((ushort)store.ListCharacters(row.AccountId).FindIndex(r=>r.Id==row.Id));
            if(opaque>=0&&opaque!=3){
                void Fault(bool enabled){using var db=new MySqlConnection(preview);db.Open();using var cmd=new MySqlCommand(enabled?$"CREATE TRIGGER selection_opaque_fatigue_fault BEFORE UPDATE ON cn100_characters FOR EACH ROW BEGIN IF OLD.character_id={row.Id} AND JSON_EXTRACT(JSON_UNQUOTE(JSON_EXTRACT(NEW.snapshot_json,'$.StateJson')),'$.fatigue_day')<>JSON_EXTRACT(JSON_UNQUOTE(JSON_EXTRACT(OLD.snapshot_json,'$.StateJson')),'$.fatigue_day') THEN SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='actual opaque extension fatigue save rejected'; END IF; END":"DROP TRIGGER IF EXISTS selection_opaque_fatigue_fault",db);cmd.ExecuteNonQuery();operations.Add(new{Kind=enabled?"opaque-fault-on":"opaque-fault-off",Now=Now(),Tick=Environment.TickCount64});}
                void Checkpoint(string label){var w=World(preview);var physical=Physical(preview,row.Id);var input=JsonNode.Parse(row.StateJson)!.AsObject();var savedNode=JsonNode.Parse(physical.StateJson)!.AsObject();foreach(string key in new[]{"unknown_test","unknown_escaped","unknown_bad_type","last_public_town"})if(!JsonNode.DeepEquals(input[key],savedNode[key]))throw new InvalidDataException("Original C4 discarded opaque/legacy value "+key);operations.Add(new{Kind="opaque-checkpoint",Label=label,w.Revision,w.Globals,Row=physical,Now=Now(),Tick=Environment.TickCount64});}
                async Task Exit(NetworkStream wire){await Exchange(wire,3,[0],1);using var timeout=new CancellationTokenSource(TimeSpan.FromSeconds(10));byte[] end=new byte[1];if(await wire.ReadAsync(end,timeout.Token)!=0)throw new InvalidDataException("Original opaque session did not retire");}
                if(opaque==1)Fault(true);
                await Select(tcp,index);Checkpoint(opaque==1?"failed-raw":"first-raw");
                if(Physical(preview,row.Id).StateJson!=row.StateJson)throw new InvalidDataException("Original no-save/failure rewrote raw opaque state");
                await Exit(tcp);if(opaque==1)Fault(false);
                // A second verified HTTP login, a fresh native connection and
                // the real roster path, not an already selected runtime object.
                using(var client=new TcpClient()){await client.ConnectAsync(IPAddress.Loopback,AuthHttpHost.Port);using var wire=client.GetStream();byte[] header=Encoding.ASCII.GetBytes($"POST /auth/login HTTP/1.1\r\nHost: localhost\r\nContent-Length: {body.Length}\r\nConnection: close\r\n\r\n");long now=Now(),tick=Environment.TickCount64;await wire.WriteAsync(header);await wire.WriteAsync(body);using var response=new MemoryStream();await wire.CopyToAsync(response);operations.Add(new{Kind="http",Body=body,Response=response.ToArray(),Now=now,Tick=tick});}
                sequence=0;using(var client=new TcpClient()){await client.ConnectAsync((IPEndPoint)listener.LocalEndpoint);var wire=client.GetStream();operations.Add(new{Kind="connect",Responses=await Read(wire,1),Now=Now(),Tick=Environment.TickCount64});byte[] req=Packet(8,[]);await wire.WriteAsync(req);operations.Add(new{Kind="send",Request=req,Now=Now(),Tick=Environment.TickCount64});await Task.Delay(100);await Exchange(wire,585,new byte[8].Concat(Encoding.ASCII.GetBytes("aabbccddee10")).ToArray(),7);await Exchange(wire,1,mid.ToArray(),1);await Select(wire,index);Checkpoint(opaque==1?"recovered-save":"relogin-raw");await Exit(wire);}
                final=Physical(preview,row.Id);after=World(preview);
                if(opaque!=1?final.StateJson!=row.StateJson:JsonNode.Parse(final.StateJson)!["fatigue_day"]!.GetValue<string>()=="20000101")throw new InvalidDataException("Original opaque raw/recovery save boundary differs");
                requestedFixed=null;currentFixed=null;
            }else{
            await Select(tcp,index);
            if(transport>0){
                if(peerRow==null)throw new InvalidDataException("Native transport missing second legitimate role");
                int peerId=peerRow.Id;string peerAccount=peerRow.AccountId;const string peerMac="aabbccddee20";ushort peerIndex=checked((ushort)store.ListCharacters(peerAccount).FindIndex(role=>role.Id==peerId));
                byte[] peerBody=JsonSerializer.SerializeToUtf8Bytes(new{account=peerAccount,password=FixtureCredentials.LoginSecret,mac=peerMac});var peerMid=new List<byte>();byte[] peerBytes=Encoding.ASCII.GetBytes(peerAccount);Wire.PutU32(peerMid,(uint)peerBytes.Length);peerMid.AddRange(peerBytes);peerMid.Add(0);Wire.PutU32(peerMid,0);peerMid.Add(0);Wire.PutU32(peerMid,0);Wire.PutU32(peerMid,512);peerMid.AddRange(new byte[512+12+2]);
                var initial=World(preview);string physical=JsonSerializer.Serialize(Rows(preview,store)),document=JsonSerializer.Serialize(Documents(preview));
                void Checkpoint(string label,params int[] online){var w=World(preview);var rows=Rows(preview,store);if(w.Revision!=initial.Revision||w.Globals.GetRawText()!=initial.Globals.GetRawText()||JsonSerializer.Serialize(rows)!=physical||JsonSerializer.Serialize(Documents(preview))!=document||game.IsOnline(row.Id)!=online.Contains(row.Id)||game.IsOnline(peerId)!=online.Contains(peerId))throw new InvalidDataException("Original transport checkpoint changed source authority/durable state "+label);operations.Add(new{Kind="transport-checkpoint",Label=label,Online=online,w.Revision,w.Globals,Rows=rows,Documents=Documents(preview),Now=Now(),Tick=Environment.TickCount64});}
                async Task LoginHttp(){using var client=new TcpClient();await client.ConnectAsync(IPAddress.Loopback,AuthHttpHost.Port);using var wire=client.GetStream();byte[] header=Encoding.ASCII.GetBytes($"POST /auth/login HTTP/1.1\r\nHost: localhost\r\nContent-Length: {peerBody.Length}\r\nConnection: close\r\n\r\n");long now=Now(),tick=Environment.TickCount64;await wire.WriteAsync(header);await wire.WriteAsync(peerBody);using var response=new MemoryStream();await wire.CopyToAsync(response);operations.Add(new{Kind="http",Body=peerBody,Response=response.ToArray(),Now=now,Tick=tick});}
                async Task<TcpClient> OpenPeer(){sequence=0;var client=new TcpClient{NoDelay=true};await client.ConnectAsync((IPEndPoint)listener.LocalEndpoint);var wire=client.GetStream();operations.Add(new{Kind="connect",Responses=await Read(wire,1),Now=Now(),Tick=Environment.TickCount64});return client;}
                byte[] report=new byte[8].Concat(Encoding.ASCII.GetBytes(peerMac)).ToArray();
                async Task Early(NetworkStream wire){byte[] request=Packet(8,[]);long now=Now(),tick=Environment.TickCount64;var fragments=await FragmentWrite(wire,request);operations.Add(new{Kind="send",Request=request,Fragments=fragments,Now=now,Tick=tick});await Task.Delay(100);}
                async Task Exit(NetworkStream wire){await Exchange(wire,3,[0],1);using var timeout=new CancellationTokenSource(TimeSpan.FromSeconds(10));if(await wire.ReadAsync(new byte[1],timeout.Token)!=0)throw new InvalidDataException("Original transport C3 did not close");}
                async Task Bad(string label,Func<byte[]> input){using var client=await OpenPeer();var wire=client.GetStream();byte[] request=input();long now=Now(),tick=Environment.TickCount64;var fragments=await FragmentWrite(wire,request);try{client.Client.Shutdown(SocketShutdown.Send);}catch(SocketException){}using var timeout=new CancellationTokenSource(TimeSpan.FromSeconds(10));int n;try{n=await wire.ReadAsync(new byte[1],timeout.Token);}catch(IOException ex)when(ex.InnerException is SocketException){n=0;}if(n!=0)throw new InvalidDataException("Original incomplete/invalid frame dispatched "+label);operations.Add(new{Kind="bad-close",Label=label,Request=request,Fragments=fragments,Now=now,Tick=tick});}
                Checkpoint("fragmented-first-role",row.Id);
                if(transport==1){
                    ushort firstSequence=sequence;operations.Add(new{Kind="suspend-connection",Now=Now(),Tick=Environment.TickCount64});await LoginHttp();
                    using(var slow=await OpenPeer()){
                        var wire=slow.GetStream();byte[] full=Packet(585,report);byte[] prefix=full[..7];long splitNow=Now(),splitTick=Environment.TickCount64;var prefixFragments=await FragmentWrite(wire,prefix);operations.Add(new{Kind="split-prefix",Request=prefix,Fragments=prefixFragments,Now=splitNow,Tick=splitTick});
                        ushort secondSequence=sequence;operations.Add(new{Kind="owner-swap",Now=Now(),Tick=Environment.TickCount64});sequence=firstSequence;
                        await Exchange(tcp,469,[],1);Checkpoint("other-owner-during-partial",row.Id);firstSequence=sequence;
                        operations.Add(new{Kind="owner-swap",Now=Now(),Tick=Environment.TickCount64});sequence=secondSequence;
                        await Task.Delay(1200);byte[] list=Packet(8,[]);byte[] tail=full[7..].Concat(list).ToArray();long now=Now(),tick=Environment.TickCount64;var tailFragments=await FragmentWrite(wire,tail);operations.Add(new{Kind="split-finish",Request=tail,Fragments=tailFragments,Responses=await Read(wire,7),Now=now,Tick=tick});
                        await Exchange(wire,1,peerMid.ToArray(),1);await Select(wire,peerIndex);Checkpoint("fragmented-second-role",row.Id,peerId);await Exit(wire);
                    }
                    operations.Add(new{Kind="resume-connection",Now=Now(),Tick=Environment.TickCount64});sequence=firstSequence;await Exchange(tcp,469,[],1);await Exit(tcp);Checkpoint("both-retired");
                    // Same legitimately approved pending report survives two
                    // incomplete disconnects and malformed wire-only sockets.
                    await LoginHttp();
                    await Bad("half-header",()=>Packet(585,report)[..7]);
                    await Bad("half-body",()=>Packet(585,report)[..17]);
                    await Bad("length-below-header",()=>{var req=Packet(8,[]);BinaryPrimitives.WriteInt32LittleEndian(req.AsSpan(3),12);return req;});
                    await Bad("length-over-limit",()=>{var req=Packet(8,[]);BinaryPrimitives.WriteInt32LittleEndian(req.AsSpan(3),1048577);return req;});
                    await Bad("invalid-checksum",()=>{var req=Packet(8,[]);req[7]^=1;return req;});
                    Checkpoint("partial-malformed-no-write");
                    using(var fresh=await OpenPeer()){var wire=fresh.GetStream();await Early(wire);await Exchange(wire,585,report,7);await Exchange(wire,1,peerMid.ToArray(),1);await Select(wire,peerIndex);Checkpoint("fresh-full-report-same-approved-grant",peerId);await Exit(wire);}
                }else{
                    await Exit(tcp);await LoginHttp();using(var slow=await OpenPeer()){
                        var wire=slow.GetStream();byte[] full=Packet(585,report);byte[] prefix=full[..7];long splitNow=Now(),splitTick=Environment.TickCount64;var prefixFragments=await FragmentWrite(wire,prefix);operations.Add(new{Kind="split-prefix",Request=prefix,Fragments=prefixFragments,Now=splitNow,Tick=splitTick});
                        await Task.Delay(5500);byte[] list=Packet(8,[]);byte[] tail=full[7..].Concat(list).ToArray();long now=Now(),tick=Environment.TickCount64;var fragments=await FragmentWrite(wire,tail);operations.Add(new{Kind="long-split-finish",Request=tail,FullRequest=full.Concat(list).ToArray(),Fragments=fragments,Responses=await Read(wire,7),Now=now,Tick=tick,Elapsed=tick-splitTick});Checkpoint("source-accepts-long-partial");await Exit(wire);
                    }
                }
                final=Physical(preview,row.Id);after=World(preview);requestedFixed=null;currentFixed=null;
            }else if(stale>=0){
                var selected=store.ListCharacters(row.AccountId).Single(r=>r.Id==row.Id);var originalRow=Physical(preview,row.Id);var originalWorld=World(preview);
                requestedFixed=FixedVersion(selected);
                if(stale==0){var updated=JsonNode.Parse(selected.StateJson)!.AsObject();updated["gold"]=CharStore.GetGold(selected)+1;if(commit.Invoke(store,[selected,updated.ToJsonString()])==null)throw new InvalidDataException("Original trusted wallet update failed");}
                else if(stale==1)Replace(store,selected with{StateJson=JsonNode.Parse(selected.StateJson)!.ToJsonString(new JsonSerializerOptions{WriteIndented=true})});
                else if(stale==2)Replace(store,selected with{Name="陈旧名单改名"});
                else if(stale==3)Replace(store,selected with{Level=99});
                else if(stale==4)Replace(store,selected with{Job=1});
                else if(stale==5){ChangeFixed(store,selected,false);ChangeFixed(store,selected,true);}
                else if(stale==6){ChangeFixed(store,selected,true);ChangeFixed(store,selected,false);}
                else throw new InvalidDataException("unknown stale fixture");
                var current=store.ListCharacters(row.AccountId).Single(r=>r.Id==row.Id);var currentPhysical=Physical(preview,row.Id);var external=World(preview);currentFixed=FixedVersion(current);
                bool headerOnly=stale is 2 or 3 or 4;
                if(headerOnly&&(selected.StateJson!=current.StateJson||selected==current))throw new InvalidDataException("Original header-only external change differs");
                if(stale==0&&CharStore.GetGold(current)!=CharStore.GetGold(selected)+1)throw new InvalidDataException("Original wallet external change missing");
                if(stale==1&&(selected.StateJson==current.StateJson||!JsonNode.DeepEquals(JsonNode.Parse(selected.StateJson),JsonNode.Parse(current.StateJson))))throw new InvalidDataException("Original formatting-only external change differs");
                if(stale>=5&&(selected.StateJson!=current.StateJson||requestedFixed==currentFixed))throw new InvalidDataException("Original hidden fixed revision witness missing");
                operations.Add(new{Kind="stale-mutation",Variant=stale,BeforeRevision=originalWorld.Revision,BeforeGlobals=originalWorld.Globals,BeforeRow=originalRow,Requested=selected,Current=current,Row=currentPhysical,RequestedFixed=requestedFixed,CurrentFixed=currentFixed,external.Revision,external.Globals,Now=Now(),Tick=Environment.TickCount64});
                Audit(preview,row.Id,true);operations.Add(new{Kind="warm-audit-on",Now=Now(),Tick=Environment.TickCount64});
                void Checkpoint(string label){var w=World(preview);operations.Add(new{Kind="stale-checkpoint",Label=label,w.Revision,w.Globals,Row=Physical(preview,row.Id),WorldSaves=Saves(preview),Documents=Documents(preview),Now=Now(),Tick=Environment.TickCount64});}
                Checkpoint("external-current");
                await Task.Delay(2250);await Select(tcp,index);Checkpoint("repeat-same-role");
                var afterRepeat=Physical(preview,row.Id);var repeatedWorld=World(preview);int left=JsonNode.Parse(afterRepeat.StateJson)!["town_rest_seconds"]!.GetValue<int>();
                if(headerOnly){
                    // Source compares the raw state and hidden version first;
                    // its successful old Selected rest save intentionally
                    // adopts the previous cached Name/Level/Job, not a new row.
                    if(left>=600||left<595||repeatedWorld.Revision!=external.Revision+1||afterRepeat.Name!=selected.Name||afterRepeat.Job!=selected.Job||afterRepeat.Level!=selected.Level)throw new InvalidDataException("Original header-only stale roster rest/adoption order differs");
                }else if(left!=600||repeatedWorld.Revision!=external.Revision||afterRepeat!=currentPhysical)throw new InvalidDataException("Original stale raw/hidden revision unexpectedly accepted old save");
                async Task Exit(NetworkStream wire){await Exchange(wire,3,[0],1);byte[] tail=new byte[1];using var timeout=new CancellationTokenSource(TimeSpan.FromSeconds(10));if(await wire.ReadAsync(tail,timeout.Token)!=0)throw new InvalidDataException("Original stale-role connection did not retire");}
                await Exit(tcp);
                using(var client=new TcpClient()){await client.ConnectAsync(IPAddress.Loopback,AuthHttpHost.Port);using var wire=client.GetStream();byte[] header=Encoding.ASCII.GetBytes($"POST /auth/login HTTP/1.1\r\nHost: localhost\r\nContent-Length: {body.Length}\r\nConnection: close\r\n\r\n");long now=Now(),tick=Environment.TickCount64;await wire.WriteAsync(header);await wire.WriteAsync(body);using var response=new MemoryStream();await wire.CopyToAsync(response);operations.Add(new{Kind="http",Body=body,Response=response.ToArray(),Now=now,Tick=tick});}
                sequence=0;using(var client=new TcpClient()){await client.ConnectAsync((IPEndPoint)listener.LocalEndpoint);var wire=client.GetStream();operations.Add(new{Kind="connect",Responses=await Read(wire,1),Now=Now(),Tick=Environment.TickCount64});byte[] req=Packet(8,[]);await wire.WriteAsync(req);operations.Add(new{Kind="send",Request=req,Now=Now(),Tick=Environment.TickCount64});await Task.Delay(100);await Exchange(wire,585,new byte[8].Concat(Encoding.ASCII.GetBytes("aabbccddee10")).ToArray(),7);await Exchange(wire,1,mid.ToArray(),1);await Select(wire,index);Checkpoint("fresh-relogin");await Exit(wire);}
                final=Physical(preview,row.Id);after=World(preview);Audit(preview,row.Id,false);
            }else if(cross>=0){
                if(peerRow==null)throw new InvalidDataException("Original missing cross role");
                int peerId=peerRow.Id;ushort peerIndex=checked((ushort)store.ListCharacters(row.AccountId).FindIndex(role=>role.Id==peerId));
                var cacheField=typeof(GameServer).GetField("_auctionState",Private)!;var cached=cacheField.GetValue(game)!;
                string initialCache=JsonSerializer.Serialize(cached,cached.GetType());
                var initialized=World(preview);var initialA=Physical(preview,row.Id);var initialB=Physical(preview,peerId);
                string documents=JsonSerializer.Serialize(Documents(preview));
                string arad=initialized.Globals.GetProperty("AdventureAccounts").GetProperty(row.AccountId).GetProperty("AradState").GetString()!;
                void Checkpoint(string label,int active){
                    var w=World(preview);var rows=Rows(preview,store);var physical=rows.Where(r=>r.AccountId==row.AccountId).OrderBy(r=>r.Slot).ToArray();
                    var logical=store.ListCharacters(row.AccountId);
                    if(physical.Length!=2||logical.Count!=2||physical.Any(r=>CharStore.GetInventory(r).Any(i=>i.ItemId==3033))||logical.Any(r=>!CharStore.GetInventory(r).Any(i=>i.ItemId==3033)))throw new InvalidDataException("Original cross-role shared fixed pool is not logical-only");
                    if(!game.IsOnline(active)||physical.Any(r=>r.Id!=active&&game.IsOnline(r.Id)))throw new InvalidDataException("Original cross-role owner adoption differs");
                    if(w.Globals.GetProperty("AdventureAccounts").GetProperty(row.AccountId).GetProperty("AradState").GetString()!=arad||!ReferenceEquals(cached,cacheField.GetValue(game))||JsonSerializer.Serialize(cacheField.GetValue(game),cached.GetType())!=initialCache||JsonSerializer.Serialize(Documents(preview))!=documents)throw new InvalidDataException("Original cross role invalidated shared Arad/mailbox");
                    operations.Add(new{Kind="cross-checkpoint",Label=label,Active=active,w.Revision,w.Globals,Rows=rows,Documents=Documents(preview),Cache=JsonSerializer.SerializeToElement(cached,cached.GetType()),WorldSaves=Saves(preview),Now=Now(),Tick=Environment.TickCount64});
                }
                if(CharStore.GetGold(initialA)!=100000||CharStore.GetGold(initialB)!=200000||!CharStore.GetInventory(initialA).Any(i=>i.ItemId==8474)||!CharStore.GetInventory(initialB).Any(i=>i.ItemId==1065))throw new InvalidDataException("Original cross-role private initial states were not distinct");
                Audit(preview,row.Id,true);operations.Add(new{Kind="warm-audit-on",Now=Now(),Tick=Environment.TickCount64});Checkpoint("first-a",row.Id);
                if(cross==1){LeaveFault(preview,row.Id,true);operations.Add(new{Kind="warm-fault-on",Now=Now(),Tick=Environment.TickCount64});}
                await Task.Delay(2250);await Select(tcp,peerIndex);Checkpoint(cross==1?"a-fault-then-b":"a-saved-then-b",peerId);
                var afterA=Physical(preview,row.Id);var afterB=Physical(preview,peerId);int left=JsonNode.Parse(afterA.StateJson)!["town_rest_seconds"]!.GetValue<int>();int otherLeft=JsonNode.Parse(afterB.StateJson)!["town_rest_seconds"]!.GetValue<int>();
                if(cross==1?(left!=600||World(preview).Revision!=initialized.Revision):(left>=600||left<595||World(preview).Revision!=initialized.Revision+1))throw new InvalidDataException("Original cross-role A rest save boundary differs");
                if(otherLeft!=300||CharStore.GetGold(afterB)!=200000||!CharStore.GetInventory(afterB).Any(i=>i.ItemId==1065)||CharStore.GetInventory(afterB).Any(i=>i.ItemId==8474))throw new InvalidDataException("Original B inherited A private state");
                var privateA=JsonNode.Parse(initialA.StateJson)!.AsObject();var privateB=JsonNode.Parse(initialB.StateJson)!.AsObject();var adoptedB=JsonNode.Parse(afterB.StateJson)!.AsObject();
                if(JsonNode.DeepEquals(privateA["accepted_quests"],privateB["accepted_quests"])&&JsonNode.DeepEquals(privateA["completed_quests"],privateB["completed_quests"]))throw new InvalidDataException("Original cross-role quests were not distinct");
                foreach(string key in new[]{"accepted_quests","completed_quests",SkillSwitchCN.Key})if(!JsonNode.DeepEquals(privateB[key],adoptedB[key]))throw new InvalidDataException("Original B private quest/skill data should retain its own state: "+key);
                if(cross==1){LeaveFault(preview,row.Id,false);operations.Add(new{Kind="warm-fault-off",Now=Now(),Tick=Environment.TickCount64});}
                async Task Exit(NetworkStream wire){await Exchange(wire,3,[0],1);byte[] tail=new byte[1];using var timeout=new CancellationTokenSource(TimeSpan.FromSeconds(10));if(await wire.ReadAsync(tail,timeout.Token)!=0)throw new InvalidDataException("Original cross-role connection did not retire");}
                await Exit(tcp);
                using(var client=new TcpClient()){await client.ConnectAsync(IPAddress.Loopback,AuthHttpHost.Port);using var wire=client.GetStream();byte[] header=Encoding.ASCII.GetBytes($"POST /auth/login HTTP/1.1\r\nHost: localhost\r\nContent-Length: {body.Length}\r\nConnection: close\r\n\r\n");long now=Now(),tick=Environment.TickCount64;await wire.WriteAsync(header);await wire.WriteAsync(body);using var response=new MemoryStream();await wire.CopyToAsync(response);operations.Add(new{Kind="http",Body=body,Response=response.ToArray(),Now=now,Tick=tick});}
                sequence=0;using(var client=new TcpClient()){await client.ConnectAsync((IPEndPoint)listener.LocalEndpoint);var wire=client.GetStream();operations.Add(new{Kind="connect",Responses=await Read(wire,1),Now=Now(),Tick=Environment.TickCount64});byte[] req=Packet(8,[]);await wire.WriteAsync(req);operations.Add(new{Kind="send",Request=req,Now=Now(),Tick=Environment.TickCount64});await Task.Delay(100);await Exchange(wire,585,new byte[8].Concat(Encoding.ASCII.GetBytes("aabbccddee10")).ToArray(),7);await Exchange(wire,1,mid.ToArray(),1);await Select(wire,index);Checkpoint("relogin-a",row.Id);await Select(wire,peerIndex);Checkpoint("relogin-b",peerId);await Exit(wire);}
                final=Physical(preview,row.Id);after=World(preview);requestedFixed=null;currentFixed=null;Audit(preview,row.Id,false);
            }else if(onlineOwner){
                var mailbox=JsonNode.Parse(store.ReadNativeDocument("auction-mailbox")!)!.AsObject();
                ulong claimId=mailbox["Mails"]!.AsArray().Single(m=>m!["Title"]!.GetValue<string>()=="在线唯一领取见证")!["Id"]!.GetValue<ulong>();
                byte[] Claim(){var data=new byte[12];BitConverter.GetBytes(1u).CopyTo(data,0);BitConverter.GetBytes(claimId).CopyTo(data,4);return data;}
                byte[] Move(bool deposit){var data=new byte[28];data[0]=deposit?(byte)0:(byte)2;BitConverter.GetBytes(deposit?(ushort)66:(ushort)0).CopyTo(data,1);BitConverter.GetBytes(1065u).CopyTo(data,3);BitConverter.GetBytes(1u).CopyTo(data,7);data[11]=deposit?(byte)2:(byte)0;BitConverter.GetBytes(deposit?(ushort)0:(ushort)66).CopyTo(data,12);return data;}
                byte[] Trade(){var data=new byte[11];BitConverter.GetBytes((ushort)row.Id).CopyTo(data,0);data[2]=1;BitConverter.GetBytes(456u).CopyTo(data,3);return data;}
                byte[] TradeAnswer()=>Trade()[..7];byte[] TradeMove(){var data=Move(false);data[0]=4;return data;}
                byte[] Area(){var input=new byte[10];BitConverter.GetBytes(38u).CopyTo(input,0);input[4]=2;BitConverter.GetBytes((ushort)300).CopyTo(input,5);BitConverter.GetBytes((ushort)250).CopyTo(input,7);input[9]=5;return input;}
                async Task<TcpClient> LoginPeer(){using(var client=new TcpClient()){await client.ConnectAsync(IPAddress.Loopback,AuthHttpHost.Port);using var wire=client.GetStream();byte[] header=Encoding.ASCII.GetBytes($"POST /auth/login HTTP/1.1\r\nHost: localhost\r\nContent-Length: {body.Length}\r\nConnection: close\r\n\r\n");long now=Now(),tick=Environment.TickCount64;await wire.WriteAsync(header);await wire.WriteAsync(body);using var response=new MemoryStream();await wire.CopyToAsync(response);operations.Add(new{Kind="http",Body=body,Response=response.ToArray(),Now=now,Tick=tick});}
                    sequence=0;var clientTcp2=new TcpClient();await clientTcp2.ConnectAsync((IPEndPoint)listener.LocalEndpoint);var wire2=clientTcp2.GetStream();operations.Add(new{Kind="connect",Responses=await Read(wire2,1),Now=Now(),Tick=Environment.TickCount64});byte[] req=Packet(8,[]);await wire2.WriteAsync(req);operations.Add(new{Kind="send",Request=req,Now=Now(),Tick=Environment.TickCount64});await Task.Delay(100);await Exchange(wire2,585,new byte[8].Concat(Encoding.ASCII.GetBytes("aabbccddee10")).ToArray(),7);await Exchange(wire2,1,mid.ToArray(),1);return clientTcp2;}
                async Task<byte[][]> Command(NetworkStream wire,ushort op,byte[] input){byte[] request=Packet(op,input).Concat(Packet(469,[])).ToArray();long now=Now(),tick=Environment.TickCount64;await wire.WriteAsync(request);var frames=new List<byte[]>();using var timeout=new CancellationTokenSource(TimeSpan.FromSeconds(30));for(int i=0;i<600;i++){var p=await Wire.ReadServerFrameAsync(wire,timeout.Token);frames.Add(p);if(p[0]==0&&BitConverter.ToUInt16(p,1)==402)break;}if(frames[^1][0]!=0||BitConverter.ToUInt16(frames[^1],1)!=402)throw new InvalidDataException("Original online-owner command barrier not reached");operations.Add(new{Kind="exchange",Request=request,Responses=frames,Now=now,Tick=tick});return frames.ToArray();}
                async Task Exit(NetworkStream wire){await Exchange(wire,3,[0],1);using var timeout=new CancellationTokenSource(TimeSpan.FromSeconds(10));if(await wire.ReadAsync(new byte[1],timeout.Token)!=0)throw new InvalidDataException("Original owner connection did not retire");}
                void Checkpoint(string label,bool online){if(game.IsOnline(row.Id)!=online)throw new InvalidDataException("Original online authority mismatch "+label);var w=World(preview);operations.Add(new{Kind="owner-checkpoint",Label=label,Online=online,w.Revision,w.Globals,Row=Physical(preview,row.Id),Documents=Documents(preview),Now=Now(),Tick=Environment.TickCount64});}
                var original=World(preview);var originalRow=Physical(preview,row.Id);string originalDocs=JsonSerializer.Serialize(Documents(preview));Checkpoint("primary-online",true);
                ushort primarySequence=sequence;operations.Add(new{Kind="suspend-connection",Now=Now(),Tick=Environment.TickCount64});
                using(var duplicate=await LoginPeer()){
                    var wire=duplicate.GetStream();byte[] queued=Packet(4,BitConverter.GetBytes(index)).Concat(Packet(95,Claim())).Concat(Packet(19,Move(true))).Concat(Packet(10,Trade())).Concat(Packet(36,Area())).ToArray();
                    long now=Now(),tick=Environment.TickCount64;await wire.WriteAsync(queued);using var timeout=new CancellationTokenSource(TimeSpan.FromSeconds(10));int read;
                    try{read=await wire.ReadAsync(new byte[1],timeout.Token);}catch(IOException ex)when(ex.InnerException is SocketException){read=0;}
                    if(read!=0)throw new InvalidDataException("Original competing C4 published or accepted delayed commands");operations.Add(new{Kind="owner-duplicate-close",Request=queued,Now=now,Tick=tick});
                }
                if(World(preview).Revision!=original.Revision||Physical(preview,row.Id).StateJson!=originalRow.StateJson||JsonSerializer.Serialize(Documents(preview))!=originalDocs)throw new InvalidDataException("Original competing queued traffic touched owner state");Checkpoint("competing-no-write",true);
                operations.Add(new{Kind="resume-connection",Now=Now(),Tick=Environment.TickCount64});sequence=primarySequence;
                var deposited=await Command(tcp,19,Move(true));if(!deposited.Any(p=>p[0]==1&&BitConverter.ToUInt16(p,1)==19&&p[16]==1)||CharStore.GetInventory(Physical(preview,row.Id)).Any(item=>item.Slot==66&&item.ItemId==1065))throw new InvalidDataException("Original primary lost legitimate asset move after competing failure");Checkpoint("primary-moved",true);
                await Exchange(tcp,7,[],7);Checkpoint("primary-returned-roster",false);
                primarySequence=sequence;operations.Add(new{Kind="suspend-connection",Now=Now(),Tick=Environment.TickCount64});
                using(var newPeer=await LoginPeer()){
                    var wire=newPeer.GetStream();await Select(wire,index);Checkpoint("new-authorized-owner",true);
                    ushort currentSequence=sequence;operations.Add(new{Kind="owner-swap",Now=Now(),Tick=Environment.TickCount64});sequence=primarySequence;
                    var prior=World(preview);var priorRow=Physical(preview,row.Id);string priorDocs=JsonSerializer.Serialize(Documents(preview));
                    foreach(var late in new[]{(Op:(ushort)95,Body:Claim()),(Op:(ushort)19,Body:Move(false)),(Op:(ushort)10,Body:Trade()),(Op:(ushort)11,Body:TradeAnswer()),(Op:(ushort)19,Body:TradeMove()),(Op:(ushort)24,Body:Array.Empty<byte>()),(Op:(ushort)36,Body:Area())}){var response=await Command(tcp,late.Op,late.Body);if(!response.Any(p=>p[0]==1&&BitConverter.ToUInt16(p,1)==late.Op&&p[16]==0))throw new InvalidDataException("Original old roster socket lacked required denial "+late.Op);}
                    await Exchange(tcp,7,[],7);await Exit(tcp);if(World(preview).Revision!=prior.Revision||Physical(preview,row.Id).StateJson!=priorRow.StateJson||JsonSerializer.Serialize(Documents(preview))!=priorDocs)throw new InvalidDataException("Original old socket altered the new owner");Checkpoint("old-late-and-exit-no-write",true);
                    operations.Add(new{Kind="resume-connection",Now=Now(),Tick=Environment.TickCount64});sequence=currentSequence;
                    var moved=await Command(wire,19,Move(false));if(!moved.Any(p=>p[0]==1&&BitConverter.ToUInt16(p,1)==19&&p[16]==1)||!CharStore.GetInventory(Physical(preview,row.Id)).Any(item=>item.Slot==66&&item.ItemId==1065))throw new InvalidDataException("Original new owner could not move actual cargo after old exit");
                    long previousGold=CharStore.GetGold(Physical(preview,row.Id));var claimed=await Command(wire,95,Claim());if(!claimed.Any(p=>p[0]==1&&BitConverter.ToUInt16(p,1)==95&&p[16]==1)||CharStore.GetGold(Physical(preview,row.Id))!=previousGold+1234)throw new InvalidDataException("Original new owner could not claim actual mail after old exit");Checkpoint("new-owner-assets-claimed",true);await Exit(wire);
                }
                using(var fresh=await LoginPeer()){await Select(fresh.GetStream(),index);Checkpoint("durable-fresh-relogin",true);await Exit(fresh.GetStream());}
                final=Physical(preview,row.Id);after=World(preview);requestedFixed=null;currentFixed=null;
            }else if(warm>=0){
                var field=typeof(GameServer).GetField("_auctionState",Private)!;var cached=field.GetValue(game)!;
                string initialCache=JsonSerializer.Serialize(cached,cached.GetType());
                var initialPhysical=Physical(preview,row.Id);var initialized=World(preview);
                if(JsonNode.Parse(initialPhysical.StateJson)!["town_rest_seconds"]!.GetValue<int>()!=600)throw new InvalidDataException("Original warm first role rest not initialized");
                void Checkpoint(string label){var w=World(preview);var physical=Physical(preview,row.Id);operations.Add(new{Kind="warm-checkpoint",Label=label,w.Revision,w.Globals,Row=physical,Documents=Documents(preview),Cache=JsonSerializer.SerializeToElement(field.GetValue(game),cached.GetType()),WorldSaves=Saves(preview),Now=Now(),Tick=Environment.TickCount64});}
                Audit(preview,row.Id,true);operations.Add(new{Kind="warm-audit-on",Now=Now(),Tick=Environment.TickCount64});Checkpoint("first");
                // A legitimate independent document write changes durable
                // unread status while the live server keeps its shared cache.
                var document=JsonNode.Parse(store.ReadNativeDocument("auction-mailbox")!)!.AsObject();
                var mail=document["Mails"]!.AsArray().Single(m=>m!["Title"]!.GetValue<string>()=="选角缓存见证")!;
                mail["Read"]=true;store.SaveNativeDocument("auction-mailbox",JsonSerializer.SerializeToUtf8Bytes(document));
                operations.Add(new{Kind="warm-document",Documents=Documents(preview),Now=Now(),Tick=Environment.TickCount64});
                if(warm==1){LeaveFault(preview,row.Id,true);operations.Add(new{Kind="warm-fault-on",Now=Now(),Tick=Environment.TickCount64});}
                await Task.Delay(2250);await Select(tcp,index);Checkpoint(warm==1?"rejected-rest":"saved-rest");
                var next=Physical(preview,row.Id);var nextWorld=World(preview);int left=JsonNode.Parse(next.StateJson)!["town_rest_seconds"]!.GetValue<int>();
                if(warm==1?(left!=600||nextWorld.Revision!=initialized.Revision):(left>=600||left<595||nextWorld.Revision!=initialized.Revision+1))throw new InvalidDataException("Original same-role rest save boundary differs");
                if(!ReferenceEquals(cached,field.GetValue(game))||JsonSerializer.Serialize(field.GetValue(game),cached.GetType())!=initialCache)throw new InvalidDataException("Original repeat C4 replaced cached mailbox");
                if(warm==1){LeaveFault(preview,row.Id,false);operations.Add(new{Kind="warm-fault-off",Now=Now(),Tick=Environment.TickCount64});}
                async Task Exit(NetworkStream wire){await Exchange(wire,3,[0],1);byte[] tail=new byte[1];using var timeout=new CancellationTokenSource(TimeSpan.FromSeconds(10));if(await wire.ReadAsync(tail,timeout.Token)!=0)throw new InvalidDataException("Original warm connection did not retire");}
                await Exit(tcp);
                using(var client=new TcpClient()){await client.ConnectAsync(IPAddress.Loopback,AuthHttpHost.Port);using var wire=client.GetStream();byte[] header=Encoding.ASCII.GetBytes($"POST /auth/login HTTP/1.1\r\nHost: localhost\r\nContent-Length: {body.Length}\r\nConnection: close\r\n\r\n");long now=Now(),tick=Environment.TickCount64;await wire.WriteAsync(header);await wire.WriteAsync(body);using var response=new MemoryStream();await wire.CopyToAsync(response);operations.Add(new{Kind="http",Body=body,Response=response.ToArray(),Now=now,Tick=tick});}
                sequence=0;using(var client=new TcpClient()){await client.ConnectAsync((IPEndPoint)listener.LocalEndpoint);var wire=client.GetStream();operations.Add(new{Kind="connect",Responses=await Read(wire,1),Now=Now(),Tick=Environment.TickCount64});byte[] req=Packet(8,[]);await wire.WriteAsync(req);operations.Add(new{Kind="send",Request=req,Now=Now(),Tick=Environment.TickCount64});await Task.Delay(100);await Exchange(wire,585,new byte[8].Concat(Encoding.ASCII.GetBytes("aabbccddee10")).ToArray(),7);await Exchange(wire,1,mid.ToArray(),1);await Select(wire,index);Checkpoint("relogin");await Exit(wire);}
                final=Physical(preview,row.Id);after=World(preview);requestedFixed=null;currentFixed=null;
                Audit(preview,row.Id,false);
            }else if(reconnect){
                async Task Exit(NetworkStream stream,byte reason){await Exchange(stream,3,[reason],1);using var timeout=new CancellationTokenSource(TimeSpan.FromSeconds(10));byte[] end=new byte[1];if(await stream.ReadAsync(end,timeout.Token)!=0)throw new InvalidDataException("Original C3 did not retire old session");}
                async Task<TcpClient> ChannelConnect(){sequence=0;var client=new TcpClient();await client.ConnectAsync((IPEndPoint)listener.LocalEndpoint);var wire=client.GetStream();operations.Add(new{Kind="connect",Responses=await Read(wire,1),Now=Now(),Tick=Environment.TickCount64});byte[] report=new byte[31];BinaryPrimitives.WriteInt32LittleEndian(report.AsSpan(15),12);Encoding.ASCII.GetBytes("aabbccddee10").CopyTo(report,19);await Exchange(wire,2,report,1);return client;}
                if(landing){
                    async Task<TcpClient> Login585(string mac,bool expected){sequence=0;var client=new TcpClient();await client.ConnectAsync((IPEndPoint)listener.LocalEndpoint);var wire=client.GetStream();operations.Add(new{Kind="connect",Responses=await Read(wire,1),Now=Now(),Tick=Environment.TickCount64});byte[] early=Packet(8,[]);await wire.WriteAsync(early);operations.Add(new{Kind="send",Request=early,Now=Now(),Tick=Environment.TickCount64});await Task.Delay(100);await Exchange(wire,585,new byte[8].Concat(Encoding.ASCII.GetBytes(mac)).ToArray(),expected?7:3);return client;}
                    async Task<byte[][]> Command(NetworkStream wire,ushort op,byte[] input){byte[] request=Packet(op,input).Concat(Packet(469,[])).ToArray();long now=Now(),tick=Environment.TickCount64;await wire.WriteAsync(request);var frames=new List<byte[]>();using var timeout=new CancellationTokenSource(TimeSpan.FromSeconds(30));for(int i=0;i<600;i++){var frame=await Wire.ReadServerFrameAsync(wire,timeout.Token);frames.Add(frame);if(frame[0]==0&&BitConverter.ToUInt16(frame,1)==402)break;}if(frames[^1][0]!=0||BitConverter.ToUInt16(frames[^1],1)!=402)throw new InvalidDataException("Original landing command did not reach its actual dispatcher barrier");operations.Add(new{Kind="exchange",Request=request,Responses=frames,Now=now,Tick=tick});return frames.ToArray();}
                    byte[] Area(){var input=new byte[10];BitConverter.GetBytes(38u).CopyTo(input,0);input[4]=2;BitConverter.GetBytes((ushort)300).CopyTo(input,5);BitConverter.GetBytes((ushort)250).CopyTo(input,7);input[9]=5;return input;}
                    byte[] Move(){var input=new byte[7];BitConverter.GetBytes((ushort)450).CopyTo(input,0);BitConverter.GetBytes((ushort)234).CopyTo(input,2);input[4]=5;return input;}
                    void Checkpoint(string label){var w=World(preview);operations.Add(new{Kind="landing-checkpoint",Label=label,w.Revision,w.Globals,Row=Physical(preview,row.Id),Now=Now(),Tick=Environment.TickCount64});}
                    await Exit(tcp,1);Checkpoint("handoff-issued");
                    // Wrong verified MAC cannot take the existing handoff; the actual
                    // matching C585 is subsequently allowed, without a new HTTP login.
                    using(var wrong=await Login585("aabbccddee99",false)){await Exchange(wrong.GetStream(),4,BitConverter.GetBytes(index),4);}Checkpoint("mismatched-no-write");
                    using(var first=await Login585("aabbccddee10",true)){
                        await Select(first.GetStream(),index);
                        var resetArea=await Command(first.GetStream(),36,Area());
                        if(!resetArea.Any(p=>p[0]==0&&BitConverter.ToUInt16(p,1)==23&&BitConverter.ToUInt32(p,18)==38&&p[22]==1&&BitConverter.ToUInt16(p,23)==450&&BitConverter.ToUInt16(p,25)==234))throw new InvalidDataException("Original reconnect did not publish corrected area");
                        var denied=await Command(first.GetStream(),16,[3,0,0,0,0]);
                        if(!denied.Any(p=>p[0]==1&&BitConverter.ToUInt16(p,1)==16&&p[16]==0))throw new InvalidDataException("Original stale area replay wrongly admitted ordinary3");
                        Checkpoint("replay-c36-keeps-login-room");
                        // Repeating C585 cannot reuse the consumed ticket, even while
                        // the authorized selected owner remains online.
                        operations.Add(new{Kind="suspend-connection",Now=Now(),Tick=Environment.TickCount64});
                        using(var repeated=await Login585("aabbccddee10",false)){await Exchange(repeated.GetStream(),4,BitConverter.GetBytes(index),4);}Checkpoint("used-no-write");
                        operations.Add(new{Kind="resume-connection",Now=Now(),Tick=Environment.TickCount64});
                        await Exit(first.GetStream(),1);
                    }
                    using(var second=await Login585("aabbccddee10",true)){
                        await Select(second.GetStream(),index);
                        var moved=await Command(second.GetStream(),35,Move());if(moved.Length!=1)throw new InvalidDataException("Original C35 must be silent here");
                        var movedArea=await Command(second.GetStream(),36,Area());if(!movedArea.Any(p=>p[0]==0&&BitConverter.ToUInt16(p,1)==23&&BitConverter.ToUInt32(p,18)==38&&p[22]==2&&BitConverter.ToUInt16(p,23)==300&&BitConverter.ToUInt16(p,25)==250))throw new InvalidDataException("Original movement clear did not restore ordinary gate");Checkpoint("c35-clears-replay-then-area");
                        var beforeEntry=Physical(preview,row.Id);var entry=await Command(second.GetStream(),16,[3,0,0,0,0]);
                        if(!entry.Any(p=>p[0]==1&&BitConverter.ToUInt16(p,1)==16&&p[16]==1)||CharStore.GetFatigue(Physical(preview,row.Id))!=CharStore.GetFatigue(beforeEntry)-1)throw new InvalidDataException("Original reconnect route did not enter ordinary3/debit exactly one fatigue");
                        Checkpoint("ordinary3-entered");await Exit(second.GetStream(),1);
                    }
                    Checkpoint("expiry-issued");await Task.Delay(30500);
                    using(var expired=await Login585("aabbccddee10",false)){await Exchange(expired.GetStream(),4,BitConverter.GetBytes(index),4);}Checkpoint("expired-no-write");
                    final=Physical(preview,row.Id);after=World(preview);
                }else{
                await Exit(tcp,1);
                using(var reconnected=await ChannelConnect()){await Select(reconnected.GetStream(),index);await Exit(reconnected.GetStream(),0);}
                var old=World(preview);using(var noTicket=await ChannelConnect()){await Exchange(noTicket.GetStream(),4,BitConverter.GetBytes(index),4);}
                final=Physical(preview,row.Id);after=World(preview);if(after.Revision!=old.Revision)throw new InvalidDataException("Unapproved reconnect changed original world");
                }
                requestedFixed=null;currentFixed=null;
            }else{
            var selected=store.ListCharacters(row.AccountId).Single(r=>r.Id==row.Id);
            requestedFixed=FixedVersion(selected);if(requestedFixed==null)throw new InvalidOperationException("No actual positive fixed view");
            // External credit/debit returns the same positive raw view with a
            // different hidden revision while the real TCP Roster is stale.
            ChangeFixed(store,row,false);ChangeFixed(store,row,true);
            var current=store.ListCharacters(row.AccountId).Single(r=>r.Id==row.Id);
            currentFixed=FixedVersion(current);
            if(requestedFixed==currentFixed||selected.StateJson!=current.StateJson){if(opaque==3)Console.WriteLine($"OPAQUE_POSITIVE_SOURCE_DIAG oldRevision={requestedFixed} currentRevision={currentFixed} old={selected.StateJson} current={current.StateJson}");throw new InvalidOperationException("Expected real raw-equal stale positive roster");}
            var mutation=World(preview);operations.Add(new{Kind="mutation",Row=Physical(preview,row.Id),mutation.Revision,mutation.Globals,Now=Now(),Tick=Environment.TickCount64});
            await Task.Delay(2200); // old rest save would attempt a changed value
            await Select(tcp,index);
            final=Physical(preview,row.Id);after=World(preview);
            if(JsonNode.Parse(final.StateJson)!["town_rest_seconds"]!.GetValue<int>()!=600)
                throw new InvalidOperationException("Stale original C4 improperly saved old elapsed rest");
            if(opaque==3){var original=JsonNode.Parse(row.StateJson)!.AsObject();var saved=JsonNode.Parse(final.StateJson)!.AsObject();foreach(string key in new[]{"unknown_test","unknown_escaped","unknown_bad_type","last_public_town"})if(!JsonNode.DeepEquals(original[key],saved[key]))throw new InvalidDataException("Original positive pool stale save lost opaque data "+key);}
            }
            }
        } finally {auth.Stop();stop.Cancel();listener.Stop();await authLoop;await gameLoop;if(warm>=0||cross>=0||stale>=0){LeaveFault(preview,row.Id,false);Audit(preview,row.Id,false);}if(opaque==1){using var db=new MySqlConnection(preview);db.Open();using var cmd=new MySqlCommand("DROP TRIGGER IF EXISTS selection_opaque_fatigue_fault",db);cmd.ExecuteNonQuery();}}
        Console.WriteLine(transport==1?"CSHARP_SELECTION_TRANSPORT_TCP_SOURCE_PASS fragmented=true two-owners=true partial-close=true length-bounds=true pending-unconsumed=true":transport==2?"CSHARP_SELECTION_TRANSPORT_LONG_PARTIAL_SOURCE_PASS accepted-after-5500ms=true no-write=true":stale>=0?$"CSHARP_SELECTION_STALE_FAMILY_TCP_SOURCE_PASS variant={stale} source-old-roster=true header-vs-raw=true hidden-fixed=true relogin=true":cross>=0?$"CSHARP_SELECTION_CROSS_ROLE_TCP_SOURCE_PASS variant={cross} private-isolated=true shared-pool=true shared-arad=true mailbox-owner-count=true relogin=true":onlineOwner?"CSHARP_SELECTION_ONLINE_OWNER_TCP_SOURCE_PASS competing-queued-denied=true primary-preserved=true legal-new-owner=true old-late-denied=true old-exit-safe=true actual-assets=true actual-mail=true fresh-relogin=true":warm>=0?$"CSHARP_SELECTION_SAME_ROLE_WARM_TCP_SOURCE_PASS variant={warm} same-role=true rest-write={warm==0} shared-cache=true relogin=true":opaque==3?"CSHARP_SELECTION_OPAQUE_POSITIVE_TCP_SOURCE_PASS raw-equal-hidden-stale=true opaque-preserved=true physical-pool-separated=true":opaque>=0?$"CSHARP_SELECTION_OPAQUE_TCP_SOURCE_PASS variant={opaque} raw-preserved=true verified-relogin=true fault={opaque==1}":landing?"CSHARP_SELECTION_RECONNECT_LANDING_TCP_SOURCE_PASS c585=authorized c35=clears-replay c36=area-corrected c16=ordinary3-entry no-write-mismatch-used-expired=true":reconnect?"CSHARP_SELECTION_RECONNECT_TCP_SOURCE_PASS ordinary=true authorized-switch=true normal-exit-no-ticket=true actual-network=true":"CSHARP_SELECTION_STALE_TCP_SOURCE_PASS positive-pool=true raw-equal-stale=true original-network=true");
        return new{Account=account,AllAccounts=accounts,AllCharacters=all,InputRoster=all.Where(r=>r.AccountId==row.AccountId).OrderBy(r=>r.Slot).ToArray(),InputRevision=before.Revision,InputGlobals=before.Globals,DocumentsBefore=docs,Operations=operations,RequestedFixedRevision=requestedFixed,CurrentFixedRevision=currentFixed,Final=final,AfterRevision=after.Revision,AfterGlobals=after.Globals};
    }
    private static async Task<object> ReadColdTcp(string connection,FileLog log,string output,bool injectFailure=true)
    {
        string directory=Path.Combine(output,injectFailure?"selection-arad-cold-failure-tcp-preview":"selection-arad-cold-clean-tcp-preview");var fixture=NativeGameOracle.PreviewStore(connection,log,directory);
        var store=fixture.Store;string preview=Environment.GetEnvironmentVariable("CN100_PREVIEW_CONNECTION")!;
        const string owner="arad_cold";
        if(!store.CreateAccount(owner,FixtureCredentials.LoginSecret))throw new InvalidDataException("Original fresh cold account creation rejected");

        for(int i=0;i<2;i++){
            var row=store.CreateCharacter(owner,i==0?"阿拉德角色甲":"阿拉德角色乙",0,i,1)??throw new InvalidDataException("Cold Arad account role creation failed");
            var clean=JsonNode.Parse(CharStore.NewState(0,20+i*5,1))!.AsObject();clean["tutorial_finished"]=true;clean["town_rest_seconds"]=0;
            clean["inventory"]=new JsonArray(new JsonArray(65,8474,1));
            row=row with{Job=0,Level=20+i*5,StateJson=clean.ToJsonString()};Replace(store,row);
        }
        var before=World(preview);if(before.Globals.TryGetProperty("AdventureAccounts",out var teams)&&teams.TryGetProperty(owner,out var team)&&team.TryGetProperty("AradState",out var arad)&&arad.ValueKind==JsonValueKind.String&&!string.IsNullOrEmpty(arad.GetString()))throw new InvalidDataException("Cold fixture unexpectedly has a prepared Arad state");var all=Rows(preview,store);var accounts=JsonSerializer.SerializeToElement(Property(store,"Accounts"));
        var account=accounts.EnumerateArray().Single(a=>a.GetProperty("Id").GetString()==owner);var docs=Documents(preview);
        var operations=new List<object>();
        var pending=new AuthPending();var auth=new AuthHttpHost(store,log,pending);
        var stop=new CancellationTokenSource();var authLoop=auth.RunAsync(stop.Token);
        var listener=new TcpListener(IPAddress.Loopback,0);listener.Start();
        var game=new GameServer(fixture.Config,store,log,pending);var gameLoop=game.RunAsync(listener,stop.Token);
        long Now()=>DateTimeOffset.UtcNow.ToUnixTimeMilliseconds();ushort seq=0;
        byte[] Packet(ushort op,byte[] body){var frame=new byte[13+body.Length];frame[0]=1;BinaryPrimitives.WriteUInt16LittleEndian(frame.AsSpan(1),op);BinaryPrimitives.WriteInt32LittleEndian(frame.AsSpan(3),frame.Length);BinaryPrimitives.WriteUInt16LittleEndian(frame.AsSpan(11),seq++);body.CopyTo(frame,13);BinaryPrimitives.WriteUInt32LittleEndian(frame.AsSpan(7),Wire.Checksum(frame.AsSpan(11)));return frame;}
        async Task<byte[][]> Read(NetworkStream stream,int count){var frames=new List<byte[]>();using var timeout=new CancellationTokenSource(TimeSpan.FromSeconds(10));for(int i=0;i<count;i++)frames.Add(await Wire.ReadServerFrameAsync(stream,timeout.Token));return frames.ToArray();}
        async Task Exchange(NetworkStream stream,ushort op,byte[] body,int count){byte[] request=Packet(op,body);long now=Now(),tick=Environment.TickCount64;await stream.WriteAsync(request);operations.Add(new{Kind="exchange",Request=request,Responses=await Read(stream,count),Now=now,Tick=tick});}
        async Task<TcpClient> Connect(){seq=0;byte[] body=JsonSerializer.SerializeToUtf8Bytes(new{account=owner,password=FixtureCredentials.LoginSecret,mac="aabbccddee11"});
            using(var client=new TcpClient()){await client.ConnectAsync(IPAddress.Loopback,AuthHttpHost.Port);using var stream=client.GetStream();byte[] header=Encoding.ASCII.GetBytes($"POST /auth/login HTTP/1.1\r\nHost: localhost\r\nContent-Length: {body.Length}\r\nConnection: close\r\n\r\n");long now=Now(),tick=Environment.TickCount64;await stream.WriteAsync(header);await stream.WriteAsync(body);using var response=new MemoryStream();await stream.CopyToAsync(response);operations.Add(new{Kind="http",Body=body,Response=response.ToArray(),Now=now,Tick=tick});}
            var tcp=new TcpClient();await tcp.ConnectAsync((IPEndPoint)listener.LocalEndpoint);var wire=tcp.GetStream();operations.Add(new{Kind="connect",Responses=await Read(wire,1),Now=Now(),Tick=Environment.TickCount64});
            byte[] early=Packet(8,[]);await wire.WriteAsync(early);operations.Add(new{Kind="send",Request=early,Now=Now(),Tick=Environment.TickCount64});await Task.Delay(100);
            await Exchange(wire,585,new byte[8].Concat(Encoding.ASCII.GetBytes("aabbccddee11")).ToArray(),7);
            var mid=new List<byte>();byte[] bytes=Encoding.ASCII.GetBytes(owner);Wire.PutU32(mid,(uint)bytes.Length);mid.AddRange(bytes);mid.Add(0);Wire.PutU32(mid,0);mid.Add(0);Wire.PutU32(mid,0);Wire.PutU32(mid,512);mid.AddRange(new byte[512+12+2]);await Exchange(wire,1,mid.ToArray(),1);return tcp;
        }
        void Fault(bool enabled){using var db=new MySqlConnection(preview);db.Open();using var cmd=new MySqlCommand(enabled?"CREATE TRIGGER selection_arad_cold_fault BEFORE UPDATE ON cn100_world FOR EACH ROW BEGIN IF COALESCE(NULLIF(JSON_UNQUOTE(JSON_EXTRACT(OLD.globals_json,'$.AdventureAccounts.arad_cold.AradState')),'null'),'')='' AND CHAR_LENGTH(COALESCE(NULLIF(JSON_UNQUOTE(JSON_EXTRACT(NEW.globals_json,'$.AdventureAccounts.arad_cold.AradState')),'null'),''))>2 THEN SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='reject actual independent cold Arad save'; END IF; END":"DROP TRIGGER IF EXISTS selection_arad_cold_fault",db);cmd.ExecuteNonQuery();operations.Add(new{Kind=enabled?"fault-on":"fault-off",Now=Now(),Tick=Environment.TickCount64});}
        void Checkpoint(string label){var world=World(preview);using var db=new MySqlConnection(preview);db.Open();using var cmd=new MySqlCommand("SELECT COUNT(*) FROM selection_arad_cold_audit",db);long writes=Convert.ToInt64(cmd.ExecuteScalar());operations.Add(new{Kind="checkpoint",Label=label,world.Revision,world.Globals,Rows=Rows(preview,store),AradWrites=writes,Now=Now(),Tick=Environment.TickCount64});}
        async Task Select(NetworkStream stream,ushort index,bool reject){byte[] request=reject?Packet(4,BitConverter.GetBytes(index)):Packet(4,BitConverter.GetBytes(index)).Concat(Packet(469,[])).ToArray();long now=Now(),tick=Environment.TickCount64;await stream.WriteAsync(request);var frames=new List<byte[]>();int notices=0;bool closed=false;using var timeout=new CancellationTokenSource(TimeSpan.FromSeconds(30));
            try{for(int i=0;i<600;i++){var frame=await Wire.ReadServerFrameAsync(stream,timeout.Token);frames.Add(frame);if(frame[0]==0&&BitConverter.ToUInt16(frame,1)==402&&++notices==2)break;}}catch(EndOfStreamException){closed=true;}
            bool arad=frames.Any(p=>p[0]==0&&BitConverter.ToUInt16(p,1)==707);if(reject?(!closed||arad||!frames.Any(p=>p[0]==0&&BitConverter.ToUInt16(p,1)==13)):(closed||!arad||notices!=2||frames.Count<100))throw new InvalidOperationException("Actual cold Arad source did not preserve independent save/publication boundary");
            operations.Add(new{Kind=reject?"close-exchange":"exchange",Request=request,Responses=frames,Now=now,Tick=tick});
        }
        async Task Exit(NetworkStream wire){await Exchange(wire,3,[0],1);byte[] end=new byte[1];using var timeout=new CancellationTokenSource(TimeSpan.FromSeconds(10));if(await wire.ReadAsync(end,timeout.Token)!=0)throw new InvalidDataException("Original cold Arad connection did not retire");}
        async Task Restart(){auth.Stop();stop.Cancel();listener.Stop();await authLoop;await gameLoop;stop.Dispose();store=new CharStore(fixture.Config,log,directory);pending=new AuthPending();auth=new AuthHttpHost(store,log,pending);stop=new CancellationTokenSource();authLoop=auth.RunAsync(stop.Token);listener=new TcpListener(IPAddress.Loopback,0);listener.Start();game=new GameServer(fixture.Config,store,log,pending);gameLoop=game.RunAsync(listener,stop.Token);operations.Add(new{Kind="cold-restart-host",Now=Now(),Tick=Environment.TickCount64});}
        try{
            using(var db=new MySqlConnection(preview)){db.Open();foreach(string query in new[]{"CREATE TABLE selection_arad_cold_audit (revision BIGINT PRIMARY KEY) ENGINE=InnoDB","CREATE TRIGGER selection_arad_cold_audit_world AFTER UPDATE ON cn100_world FOR EACH ROW BEGIN IF NOT (JSON_UNQUOTE(JSON_EXTRACT(OLD.globals_json,'$.AdventureAccounts.arad_cold.AradState')) <=> JSON_UNQUOTE(JSON_EXTRACT(NEW.globals_json,'$.AdventureAccounts.arad_cold.AradState'))) AND CHAR_LENGTH(COALESCE(NULLIF(JSON_UNQUOTE(JSON_EXTRACT(NEW.globals_json,'$.AdventureAccounts.arad_cold.AradState')),'null'),''))>2 THEN INSERT INTO selection_arad_cold_audit VALUES(NEW.revision); END IF; END"}){using var cmd=new MySqlCommand(query,db);cmd.ExecuteNonQuery();}}
            operations.Add(new{Kind="cold-audit-on",Now=Now(),Tick=Environment.TickCount64});
            if(injectFailure){Fault(true);using(var tcp=await Connect()){await Select(tcp.GetStream(),0,true);Checkpoint("failed");}Fault(false);}
            using(var tcp=await Connect()){await Select(tcp.GetStream(),0,false);Checkpoint("first");await Select(tcp.GetStream(),1,false);Checkpoint("peer");await Exit(tcp.GetStream());}
            // New authenticated HTTP/TCP, fresh source Store and GameServer
            // after the successful initialization: no cache-only witness.
            await Restart();using(var tcp=await Connect()){await Select(tcp.GetStream(),0,false);Checkpoint("relogin");await Exit(tcp.GetStream());}
        }finally{auth.Stop();stop.Cancel();listener.Stop();await authLoop;await gameLoop;stop.Dispose();using var db=new MySqlConnection(preview);db.Open();foreach(string query in new[]{"DROP TRIGGER IF EXISTS selection_arad_cold_fault","DROP TRIGGER IF EXISTS selection_arad_cold_audit_world","DROP TABLE IF EXISTS selection_arad_cold_audit"}){using var cmd=new MySqlCommand(query,db);cmd.ExecuteNonQuery();}}
        Console.WriteLine(injectFailure?"CSHARP_SELECTION_ARAD_COLD_TCP_SOURCE_PASS cold=true failure=world-save reauth=true peers=2 native=true fresh-host-relogin=true":"CSHARP_SELECTION_ARAD_COLD_CLEAN_RELOGIN_SOURCE_PASS cold=true first-C4-success=true peers=2 fresh-host-relogin=true one-write=true");
        return new{Account=account,AllAccounts=accounts,AllCharacters=all,InputRoster=all.Where(r=>r.AccountId==owner).OrderBy(r=>r.Slot).ToArray(),InputRevision=before.Revision,InputGlobals=before.Globals,DocumentsBefore=docs,Operations=operations};
    }
    private static async Task<object> ReadPcRewardTcp(string connection,FileLog log,string output)
    {
        var fixture=NativeGameOracle.PreviewStore(connection,log,Path.Combine(output,"pc-reward-native-tcp"));var store=fixture.Store;string preview=Environment.GetEnvironmentVariable("CN100_PREVIEW_CONNECTION")!;
        const string owner="pc_reward_fixture";if(!store.CreateAccount(owner,FixtureCredentials.LoginSecret))throw new InvalidDataException("Original PC reward account rejected");
        var ids=new List<int>();
        for(int i=0;i<3;i++){
            var row=store.CreateCharacter(owner,new[]{"网吧角色甲","网吧角色乙","网吧角色丙"}[i],0,i,1)??throw new InvalidDataException("Original PC reward role rejected");
            var clean=JsonNode.Parse(CharStore.NewState(0,20,1))!.AsObject();clean["tutorial_finished"]=true;clean["town_rest_seconds"]=0;clean["inventory"]=i==2?new JsonArray(Enumerable.Range(65,32).Concat(Enumerable.Range(3,6)).Select(slot=>(JsonNode)new JsonArray(slot,8474,1)).ToArray()):new JsonArray(new JsonArray(65,8474,1));
            row=row with{Level=20,Job=0,StateJson=clean.ToJsonString()};Replace(store,row);ids.Add(row.Id);
        }
        var prime=new GameServer(fixture.Config,store,log,new AuthPending());
        foreach(int id in ids){using var mem=new MemoryStream();var session=new GameSession{Authed=true,Account=owner,Roster=store.ListCharacters(owner),Phase="Roster",Stream=mem,GamePort=10019,Perks=SoloPerks.Legacy,IsLoopback=true};byte[] select=BitConverter.GetBytes(checked((ushort)session.Roster.FindIndex(r=>r.Id==id)));await(Task)typeof(GameServer).GetMethod("DispatchAsync",Private)!.Invoke(prime,[mem,session,"pc-reward-prime",(ushort)4,select])!;await(Task)typeof(GameServer).GetMethod("CompleteInitialTownAppearanceAsync",Private)!.Invoke(prime,[mem,session,(ushort)4,select])!;session.Stream=null;typeof(GameServer).GetMethod("UnregisterOnline",Private)!.Invoke(prime,[session]);}
        var before=World(preview);var all=Rows(preview,store);var accounts=JsonSerializer.SerializeToElement(Property(store,"Accounts"));var account=accounts.EnumerateArray().Single(a=>a.GetProperty("Id").GetString()==owner);var docs=Documents(preview);var operations=new List<object>();
        var stack=typeof(CharStore).GetMethod("StackCapacity",BindingFlags.Static|BindingFlags.NonPublic)!;
        var metadata=new[]{490007905L,490007906L,490018656L}.Select(item=>new{Item=item,Range=CharStore.CategoryRange(item),Capacity=(long)stack.Invoke(null,[item])!,Separate=CharStore.SeparateCopies(item)}).ToArray();
        if(metadata.Any(m=>m.Range!=(65,120))||metadata[0].Capacity!=1||metadata[1].Capacity!=1||metadata[2].Capacity!=int.MaxValue||metadata[2].Separate)throw new InvalidDataException("Source PC reward item placement classification changed");
        var pending=new AuthPending();var auth=new AuthHttpHost(store,log,pending);using var stop=new CancellationTokenSource();var authLoop=auth.RunAsync(stop.Token);var listener=new TcpListener(IPAddress.Loopback,0);listener.Start();var game=new GameServer(fixture.Config,store,log,pending);var gameLoop=game.RunAsync(listener,stop.Token);
        long Now()=>DateTimeOffset.UtcNow.ToUnixTimeMilliseconds();ushort seq=0;
        byte[] Packet(ushort op,byte[] input){var frame=new byte[13+input.Length];frame[0]=1;BinaryPrimitives.WriteUInt16LittleEndian(frame.AsSpan(1),op);BinaryPrimitives.WriteInt32LittleEndian(frame.AsSpan(3),frame.Length);BinaryPrimitives.WriteUInt16LittleEndian(frame.AsSpan(11),seq++);input.CopyTo(frame,13);BinaryPrimitives.WriteUInt32LittleEndian(frame.AsSpan(7),Wire.Checksum(frame.AsSpan(11)));return frame;}
        async Task<byte[][]> Read(NetworkStream wire,int n){var result=new List<byte[]>();using var timeout=new CancellationTokenSource(TimeSpan.FromSeconds(10));for(int i=0;i<n;i++)result.Add(await Wire.ReadServerFrameAsync(wire,timeout.Token));return result.ToArray();}
        async Task Exchange(NetworkStream wire,ushort op,byte[] input,int n){long now=Now(),tick=Environment.TickCount64;byte[] request=Packet(op,input);await wire.WriteAsync(request);operations.Add(new{Kind="exchange",Request=request,Responses=await Read(wire,n),Now=now,Tick=tick});}
        async Task<TcpClient> Connect(bool verified){seq=0;if(verified){byte[] body=JsonSerializer.SerializeToUtf8Bytes(new{account=owner,password=FixtureCredentials.LoginSecret,mac="aabbccddee12"});using var http=new TcpClient();await http.ConnectAsync(IPAddress.Loopback,AuthHttpHost.Port);using var wire=http.GetStream();byte[] header=Encoding.ASCII.GetBytes($"POST /auth/login HTTP/1.1\r\nHost: localhost\r\nContent-Length: {body.Length}\r\nConnection: close\r\n\r\n");long now=Now(),tick=Environment.TickCount64;await wire.WriteAsync(header);await wire.WriteAsync(body);using var result=new MemoryStream();await wire.CopyToAsync(result);operations.Add(new{Kind="http",Body=body,Response=result.ToArray(),Now=now,Tick=tick});}
            var client=new TcpClient();await client.ConnectAsync((IPEndPoint)listener.LocalEndpoint);var stream=client.GetStream();operations.Add(new{Kind="connect",Responses=await Read(stream,1),Now=Now(),Tick=Environment.TickCount64});if(verified){byte[] early=Packet(8,[]);await stream.WriteAsync(early);operations.Add(new{Kind="send",Request=early,Now=Now(),Tick=Environment.TickCount64});await Task.Delay(100);await Exchange(stream,585,new byte[8].Concat(Encoding.ASCII.GetBytes("aabbccddee12")).ToArray(),7);var mid=new List<byte>();byte[] bytes=Encoding.ASCII.GetBytes(owner);Wire.PutU32(mid,(uint)bytes.Length);mid.AddRange(bytes);mid.Add(0);Wire.PutU32(mid,0);mid.Add(0);Wire.PutU32(mid,0);Wire.PutU32(mid,512);mid.AddRange(new byte[512+12+2]);await Exchange(stream,1,mid.ToArray(),1);}return client;}
        async Task<byte[][]> Command(NetworkStream wire,ushort op,byte[] input,int barrierCount=1){long now=Now(),tick=Environment.TickCount64;byte[] request=Packet(op,input).Concat(Packet(469,[])).ToArray();await wire.WriteAsync(request);var frames=new List<byte[]>();int notices=0;using var timeout=new CancellationTokenSource(TimeSpan.FromSeconds(30));for(int i=0;i<600;i++){var frame=await Wire.ReadServerFrameAsync(wire,timeout.Token);frames.Add(frame);if(frame[0]==0&&BitConverter.ToUInt16(frame,1)==402&&++notices==barrierCount)break;}if(notices!=barrierCount)throw new InvalidDataException("Original PC claim socket barrier failed");operations.Add(new{Kind="exchange",Request=request,Responses=frames,Now=now,Tick=tick});return frames.ToArray();}
        async Task<byte[][]> Select(NetworkStream wire,int role){var frames=await Command(wire,4,BitConverter.GetBytes(checked((ushort)role)),2);if(!frames.Any(f=>f[0]==1&&BitConverter.ToUInt16(f,1)==4&&f[16]==1))throw new InvalidDataException("Original PC fixture selection rejected");return frames;}
        async Task Claim(NetworkStream wire,ushort op,bool accepted,byte reason=0,bool unauth=false){var frames=await Command(wire,op,[]);var ack=frames.Single(p=>p[0]==1&&BitConverter.ToUInt16(p,1)==op);if(accepted?!ack.AsSpan(16).SequenceEqual(new byte[]{1,0,0,0,0}):!ack.AsSpan(16).SequenceEqual(new byte[]{0,19,0,reason,0,0,0}))throw new InvalidDataException("Original PC claim acknowledgement differs");if(frames.Any(p=>p[0]==0&&BitConverter.ToUInt16(p,1)==14)!=accepted||(!unauth&&!frames.Any(p=>p[0]==0&&BitConverter.ToUInt16(p,1)==1505)))throw new InvalidDataException("Original PC claim publication boundary differs");}
        void Checkpoint(string label){var w=World(preview);operations.Add(new{Kind="pc-checkpoint",Label=label,w.Revision,w.Globals,Rows=Rows(preview,store),Now=Now(),Tick=Environment.TickCount64});}
        void Fault(bool on){using var db=new MySqlConnection(preview);db.Open();using var cmd=new MySqlCommand(on?"CREATE TRIGGER pc_reward_claim_fault BEFORE UPDATE ON cn100_world FOR EACH ROW BEGIN IF NOT (JSON_EXTRACT(OLD.globals_json,'$.PcRoomClaims.pc_reward_fixture') <=> JSON_EXTRACT(NEW.globals_json,'$.PcRoomClaims.pc_reward_fixture')) THEN SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='actual PC reward account receipt rejected'; END IF; END":"DROP TRIGGER IF EXISTS pc_reward_claim_fault",db);cmd.ExecuteNonQuery();operations.Add(new{Kind=on?"pc-fault-on":"pc-fault-off",Now=Now(),Tick=Environment.TickCount64});}
        async Task Exit(NetworkStream wire){await Exchange(wire,3,[0],1);byte[] end=new byte[1];using var timeout=new CancellationTokenSource(TimeSpan.FromSeconds(10));if(await wire.ReadAsync(end,timeout.Token)!=0)throw new InvalidDataException("Original PC reward connection did not retire");}
        try{
            using(var unbound=await Connect(false)){await Claim(unbound.GetStream(),1542,false,1,true);}Checkpoint("unowned-no-write");
            using(var client=await Connect(true)){var wire=client.GetStream();await Select(wire,0);Fault(true);await Claim(wire,1542,false,3);Checkpoint("sql-fault-no-write");Fault(false);await Claim(wire,1542,true);Checkpoint("login-granted");await Claim(wire,1629,true);Checkpoint("role-a-rental");await Claim(wire,1542,false,1);await Claim(wire,1629,false,1);Checkpoint("role-a-repeat-no-write");await Select(wire,1);await Claim(wire,1542,false,1);Checkpoint("role-b-account-repeat-no-write");await Claim(wire,1629,true);Checkpoint("role-b-rental");await Select(wire,2);await Claim(wire,1629,false,3);Checkpoint("full-bag-no-write");await Exit(wire);}
            using(var client=await Connect(true)){var wire=client.GetStream();await Select(wire,0);await Claim(wire,1542,false,1);await Claim(wire,1629,false,1);Checkpoint("relogin-no-write");await Exit(wire);}
        }finally{auth.Stop();stop.Cancel();listener.Stop();await authLoop;await gameLoop;using var db=new MySqlConnection(preview);db.Open();using var cmd=new MySqlCommand("DROP TRIGGER IF EXISTS pc_reward_claim_fault",db);cmd.ExecuteNonQuery();}
        Console.WriteLine("CSHARP_PC_REWARD_NATIVE_TCP_SOURCE_PASS account-login=one role-rental=two SQL-fault=true full-bag=true relog=true unowned=true");
        return new{Account=account,AllAccounts=accounts,AllCharacters=all,InputRoster=all.Where(r=>r.AccountId==owner).OrderBy(r=>r.Slot).ToArray(),InputRevision=before.Revision,InputGlobals=before.Globals,DocumentsBefore=docs,Operations=operations,Metadata=metadata.Select(m=>new{m.Item,m.Range.Start,m.Range.End,m.Capacity,m.Separate}).ToArray()};
    }
    private static object ReadPcRewardGrades(string connection,FileLog log,string output)
    {
        var cases=new List<object>();
        for(int variant=0;variant<9;variant++){
            var fixture=NativeGameOracle.PreviewStore(connection,log,Path.Combine(output,$"pc-reward-grade-{variant}"));var store=fixture.Store;string preview=Environment.GetEnvironmentVariable("CN100_PREVIEW_CONNECTION")!;const string owner="pc_grade_fixture";
            if(!store.CreateAccount(owner,FixtureCredentials.LoginSecret))throw new InvalidDataException("Original PC grade account rejected");var row=store.CreateCharacter(owner,"网吧权级角色",0,0,1)??throw new InvalidDataException("Original grade role rejected");
            var clean=JsonNode.Parse(CharStore.NewState(0,20,1))!.AsObject();clean["tutorial_finished"]=true;clean["inventory"]=variant==7?new JsonArray(new JsonArray(65,490018656,2),new JsonArray(66,490007905,1)):new JsonArray(new JsonArray(65,8474,1));if(variant==7)clean["pc_room_inventory_day"]=CharStore.FatigueDay(DateTimeOffset.UtcNow);if(variant==8){var locks=new JsonObject();foreach(int slot in Enumerable.Range(65,32).Concat(Enumerable.Range(3,6)))locks[slot.ToString()]=true;clean["inventory_locks"]=locks;}row=row with{Level=20,Job=0,StateJson=clean.ToJsonString()};Replace(store,row);
            if(variant is 4 or 5 or 6){string day=variant==4?CharStore.FatigueDay(DateTimeOffset.UtcNow):variant==5?"20000101":"99991231";var old=File(store);var next=old.GetType().GetMethod("StageRoster")!.Invoke(old,null)!;var receipts=new Dictionary<string,CharStore.PcClaimDay>((Dictionary<string,CharStore.PcClaimDay>)Property(store,"PcRoomClaims")){[owner]=new(day,Login:variant==5,Box:variant!=6)};next.GetType().GetProperty("PcRoomClaims")!.SetValue(next,receipts);typeof(CharStore).GetMethod("SaveFile",Private)!.Invoke(store,[next]);}
            var steps=new List<object>();var grade=variant<4?variant:2;var perks=new SoloPerks(grade,false);
            foreach(var probe in new[]{(Op:(ushort)1542,Stale:true),(Op:(ushort)1542,Stale:false),(Op:(ushort)1629,Stale:false)}){
                row=store.ListCharacters(owner).Single(r=>r.Id==row.Id);var stock=DateTimeOffset.UtcNow;var request=probe.Stale?stock.AddDays(-1):stock;var before=World(preview);var all=Rows(preview,store);var accounts=JsonSerializer.SerializeToElement(Property(store,"Accounts"));var account=accounts.EnumerateArray().Single(a=>a.GetProperty("Id").GetString()==owner);var docs=Documents(preview);
                var grant=store.ClaimPcReward(row,probe.Op,request,perks);var after=World(preview);var current=Physical(preview,row.Id);var claim=store.PcDay(owner,stock);
                if(probe.Stale&&grant!=null)throw new InvalidDataException("Source trusted prior-day claim improperly wrote current stock");
                steps.Add(new{Account=account,AllAccounts=accounts,AllCharacters=all,InputRoster=all.Where(r=>r.AccountId==owner).OrderBy(r=>r.Slot).ToArray(),InputRevision=before.Revision,InputGlobals=before.Globals,DocumentsBefore=docs,Grade=grade,Opcode=probe.Op,RequestNow=request.ToUnixTimeSeconds(),StockNow=stock.ToUnixTimeSeconds(),Accepted=grant!=null,Grant=grant==null?null:new{grant.Slot,grant.Item,grant.Count},Final=current,AfterRevision=after.Revision,AfterGlobals=after.Globals,Claim=claim});
            }
            cases.Add(new{Variant=variant,Steps=steps});
        }
        Console.WriteLine("CSHARP_PC_REWARD_GRADES_SOURCE_PASS cases=9 steps=27 source-storage=true stale-day-denied=true old-receipt-rollover=true future-receipt-denied=true existing-stack=true");return new{Cases=cases};
    }
    // Real C8 wait/retry and overlapping identity traffic. No direct session,
    // injected identity, store write or preconsumed pending token is used.
    private static async Task<object> ReadLoginWaitTcp(string connection,FileLog log,string output,bool race=false)
    {
        var fixture=NativeGameOracle.PreviewStore(connection,log,Path.Combine(output,race?"selection-login-replay-tcp-preview":"selection-login-wait-tcp-preview"));
        var store=fixture.Store;string preview=Environment.GetEnvironmentVariable("CN100_PREVIEW_CONNECTION")!;
        foreach(var owner in new[]{"wait_alpha","wait_beta"}){
            if(!store.CreateAccount(owner,FixtureCredentials.LoginSecret)||store.CreateCharacter(owner,owner=="wait_alpha"?"等候甲角色":"等候乙角色",0,0,1)==null)throw new InvalidDataException("Original login list account creation failed");
        }
        var before=World(preview);var all=Rows(preview,store);var accounts=JsonSerializer.SerializeToElement(Property(store,"Accounts"));var docs=Documents(preview);
        var account=accounts.EnumerateArray().Single(a=>a.GetProperty("Id").GetString()=="wait_alpha");
        var operations=new List<object>();var pending=new AuthPending();var auth=new AuthHttpHost(store,log,pending);
        using var stop=new CancellationTokenSource();var authLoop=auth.RunAsync(stop.Token);var listener=new TcpListener(IPAddress.Loopback,0);listener.Start();var game=new GameServer(fixture.Config,store,log,pending);var gameLoop=game.RunAsync(listener,stop.Token);
        long Now()=>DateTimeOffset.UtcNow.ToUnixTimeMilliseconds();
        var sequences=new Dictionary<NetworkStream,ushort>();
        byte[] Packet(NetworkStream wire,ushort op,byte[] body){ushort seq=sequences[wire];sequences[wire]=(ushort)(seq+1);var frame=new byte[13+body.Length];frame[0]=1;BinaryPrimitives.WriteUInt16LittleEndian(frame.AsSpan(1),op);BinaryPrimitives.WriteInt32LittleEndian(frame.AsSpan(3),frame.Length);BinaryPrimitives.WriteUInt16LittleEndian(frame.AsSpan(11),seq);body.CopyTo(frame,13);BinaryPrimitives.WriteUInt32LittleEndian(frame.AsSpan(7),Wire.Checksum(frame.AsSpan(11)));return frame;}
        async Task<byte[][]> Read(NetworkStream wire,int n){var frames=new List<byte[]>();using var timeout=new CancellationTokenSource(TimeSpan.FromSeconds(10));for(int i=0;i<n;i++)frames.Add(await Wire.ReadServerFrameAsync(wire,timeout.Token));return frames.ToArray();}
        async Task<TcpClient> Connect(){var client=new TcpClient();await client.ConnectAsync((IPEndPoint)listener.LocalEndpoint);var wire=client.GetStream();sequences[wire]=0;operations.Add(new{Kind="connect",Responses=await Read(wire,1),Now=Now(),Tick=Environment.TickCount64});return client;}
        async Task Login(string owner,string mac){byte[] body=JsonSerializer.SerializeToUtf8Bytes(new{account=owner,password=FixtureCredentials.LoginSecret,mac});using var client=new TcpClient();await client.ConnectAsync(IPAddress.Loopback,AuthHttpHost.Port);using var wire=client.GetStream();byte[] head=Encoding.ASCII.GetBytes($"POST /auth/login HTTP/1.1\r\nHost: localhost\r\nContent-Length: {body.Length}\r\nConnection: close\r\n\r\n");long now=Now(),tick=Environment.TickCount64;await wire.WriteAsync(head);await wire.WriteAsync(body);using var response=new MemoryStream();await wire.CopyToAsync(response);operations.Add(new{Kind="http",Body=body,Response=response.ToArray(),Now=now,Tick=tick});}
        async Task Send(NetworkStream wire,ushort op,byte[] body){byte[] request=Packet(wire,op,body);long now=Now(),tick=Environment.TickCount64;await wire.WriteAsync(request);operations.Add(new{Kind="send",Request=request,Now=now,Tick=tick});}
        async Task<byte[][]> Exchange(NetworkStream wire,ushort op,byte[] body,int n){byte[] request=Packet(wire,op,body);long now=Now(),tick=Environment.TickCount64;await wire.WriteAsync(request);var frames=await Read(wire,n);operations.Add(new{Kind="exchange",Request=request,Responses=frames,Now=now,Tick=tick});return frames;}
        async Task Silent(TcpClient client){await Task.Delay(100);if(client.Available!=0)throw new InvalidDataException("Unauthenticated early C8 published before deadline");operations.Add(new{Kind="login-wait-silent",Now=Now(),Tick=Environment.TickCount64});}
        async Task Authorize(NetworkStream wire,string owner,string mac){var frames=await Exchange(wire,585,new byte[8].Concat(Encoding.ASCII.GetBytes(mac)).ToArray(),7);if(!frames.Any(p=>p[0]==0&&BitConverter.ToUInt16(p,1)==2))throw new InvalidDataException("Verified C585 did not release deferred owner roster");var mid=new List<byte>();byte[] bytes=Encoding.ASCII.GetBytes(owner);Wire.PutU32(mid,(uint)bytes.Length);mid.AddRange(bytes);mid.Add(0);Wire.PutU32(mid,0);mid.Add(0);Wire.PutU32(mid,0);Wire.PutU32(mid,512);mid.AddRange(new byte[512+12+2]);await Exchange(wire,1,mid.ToArray(),1);}
        async Task Exit(NetworkStream wire){await Exchange(wire,3,[0],1);using var timeout=new CancellationTokenSource(TimeSpan.FromSeconds(10));if(await wire.ReadAsync(new byte[1],timeout.Token)!=0)throw new InvalidDataException("Original wait session did not retire");}
        void Checkpoint(string label){var w=World(preview);var rows=Rows(preview,store);var saved=Documents(preview);if(w.Revision!=before.Revision||w.Globals.GetRawText()!=before.Globals.GetRawText()||JsonSerializer.Serialize(rows)!=JsonSerializer.Serialize(all)||JsonSerializer.Serialize(saved)!=JsonSerializer.Serialize(docs))throw new InvalidDataException("Roster authentication modified persistent data");operations.Add(new{Kind="login-wait-checkpoint",Label=label,w.Revision,w.Globals,Rows=rows,Documents=saved,Now=Now(),Tick=Environment.TickCount64});}
        try{
            if(race){
                await Login("wait_alpha","aabbccddee10");
                using(var first=await Connect()){
                    var a=first.GetStream();await Send(a,8,[]);await Silent(first);operations.Add(new{Kind="suspend-connection",Now=Now(),Tick=Environment.TickCount64});
                    using(var second=await Connect()){
                        var b=second.GetStream();await Send(b,8,[]);await Silent(second);
                        byte[] body=new byte[8].Concat(Encoding.ASCII.GetBytes("aabbccddee10")).ToArray();byte[] requestA=Packet(a,585,body),requestB=Packet(b,585,body);
                        long now=Now(),tick=Environment.TickCount64;await Task.WhenAll(a.WriteAsync(requestA).AsTask(),b.WriteAsync(requestB).AsTask());
                        async Task<byte[][]> Outcome(NetworkStream wire){var start=(await Read(wire,1))[0];bool ok=start[0]==0&&BitConverter.ToUInt16(start,1)==2;if(!ok&&(start[0]!=1||BitConverter.ToUInt16(start,1)!=8||start[16]!=0))throw new InvalidDataException("Unexpected original concurrent C585 outcome");return new[]{start}.Concat(await Read(wire,ok?6:2)).ToArray();}
                        var result=await Task.WhenAll(Outcome(a),Outcome(b));bool aWin=result[0][0][0]==0,bWin=result[1][0][0]==0;
                        if(aWin==bWin)throw new InvalidDataException("Original simultaneous one-use pending token did not select exactly one owner");
                        operations.Add(new{Kind="login-race-report",RequestA=requestA,RequestB=requestB,Winner=aWin?0:1,Accepted=result[aWin?0:1],Rejected=result[aWin?1:0],Now=now,Tick=tick});
                        // Further business traffic is mapped by real outcome,
                        // not a predetermined scheduling/peer winner.
                        var loser=aWin?b:a;var winner=aWin?a:b;
                        var denied=await Exchange(loser,4,[0,0],4);if(!denied.Any(p=>p[0]==1&&BitConverter.ToUInt16(p,1)==4&&p[16]==0))throw new InvalidDataException("Original race loser obtained role control");
                        Checkpoint("one-winner-loser-no-write");await Exit(loser);operations.Add(new{Kind="resume-connection",Now=Now(),Tick=Environment.TickCount64});
                        // A repeated report on an already bound owner is
                        // silent and cannot create a new consumable identity.
                        await Send(winner,585,body);await Silent(aWin?first:second);await Exit(winner);
                    }
                }
                using(var old=await Connect()){var wire=old.GetStream();await Send(wire,8,[]);await Silent(old);var denied=await Exchange(wire,585,new byte[8].Concat(Encoding.ASCII.GetBytes("aabbccddee10")).ToArray(),3);if(denied[0][0]!=1||BitConverter.ToUInt16(denied[0],1)!=8||denied[0][16]!=0)throw new InvalidDataException("Original disconnected consumed report unexpectedly regained identity");await Exchange(wire,4,[0,0],4);await Exit(wire);}Checkpoint("retired-replay-no-write");
                await Login("wait_alpha","aabbccddee10");using(var fresh=await Connect()){var wire=fresh.GetStream();await Send(wire,8,[]);await Silent(fresh);await Authorize(wire,"wait_alpha","aabbccddee10");await Exit(wire);}Checkpoint("fresh-approved-same-account");
            }else{
            using(var waiting=await Connect()){
                var wire=waiting.GetStream();await Send(wire,8,[]);long first=Environment.TickCount64;await Silent(waiting);
                await Task.Delay(600);await Send(wire,8,[]);long duplicate=Environment.TickCount64;await Silent(waiting);
                // Different verified owner can complete an entire deferred
                // roster while the first connection is still waiting.
                operations.Add(new{Kind="suspend-connection",Now=Now(),Tick=Environment.TickCount64});
                await Login("wait_alpha","aabbccddee10");
                using(var other=await Connect()){var peer=other.GetStream();await Send(peer,8,[]);await Silent(other);await Authorize(peer,"wait_alpha","aabbccddee10");await Exit(peer);}
                if(Environment.TickCount64>=first+1500)throw new InvalidDataException("Other owner did not complete before original wait");
                operations.Add(new{Kind="resume-connection",Now=Now(),Tick=Environment.TickCount64});Checkpoint("parallel-complete");
                var retry=await Read(wire,3);long due=Environment.TickCount64;
                if(due<first+1400||due>=duplicate+1500||retry.Any(p=>p[0]==0&&BitConverter.ToUInt16(p,1)==2)||retry[0][0]!=1||BitConverter.ToUInt16(retry[0],1)!=8||retry[0][16]!=0)throw new InvalidDataException("Original wait deadline, retry or roster privacy differs");
                operations.Add(new{Kind="login-wait-receive",Responses=retry,OriginalElapsed=due-first,DuplicateElapsed=due-duplicate,Now=Now(),Tick=due});
                var again=await Exchange(wire,8,[],1);if(again[0][16]!=0)throw new InvalidDataException("Original duplicate timed-out request was not rejected");await Silent(waiting);Checkpoint("timeout-retry-no-write");
                await Exit(wire);
            }
            await Login("wait_beta","aabbccddee20");using(var fresh=await Connect()){var wire=fresh.GetStream();await Send(wire,8,[]);await Silent(fresh);await Authorize(wire,"wait_beta","aabbccddee20");await Exit(wire);}Checkpoint("fresh-verified-relogin");
            }
        }finally{auth.Stop();stop.Cancel();listener.Stop();await authLoop;await gameLoop;}
        Console.WriteLine(race?"CSHARP_SELECTION_LOGIN_REPLAY_RACE_TCP_SOURCE_PASS simultaneous=true winners=1 loser-role-denied=true bound-repeat-silent=true retired-replay-denied=true fresh-auth-required=true no-write=true":"CSHARP_SELECTION_LOGIN_WAIT_TCP_SOURCE_PASS early=true duplicate-original-deadline=true parallel=true timeout-retry=true two-owner-relogin=true no-write=true");
        return new{Account=account,AllAccounts=accounts,AllCharacters=all,InputRoster=all.Where(r=>r.AccountId=="wait_alpha").ToArray(),InputRevision=before.Revision,InputGlobals=before.Globals,DocumentsBefore=docs,Operations=operations};
    }
    internal static async Task<object> Read(string connection,FileLog log,string output,CharRow prototype)
    {
        var cases=new List<object>();var dispatch=typeof(GameServer).GetMethod("DispatchAsync",Private)!;var unregister=typeof(GameServer).GetMethod("UnregisterOnline",Private)!;var appearance=typeof(GameServer).GetMethod("CompleteInitialTownAppearanceAsync",Private)!;var refresh=typeof(GameServer).GetMethod("RefreshDailyFatigueAsync",Private)!;var projection=typeof(GameServer).GetMethod("ReconcileTicketProjectionAsync",Private)!;
        for(int variant=0;variant<13;variant++){
            var fixture=NativeGameOracle.PreviewStore(connection,log,Path.Combine(output,"selection-warm-preview"));var store=fixture.Store;string preview=Environment.GetEnvironmentVariable("CN100_PREVIEW_CONNECTION")!;var row=NativeSelectionMutationsOracle.Seed(store,prototype,0);
            {var clean=JsonNode.Parse(row.StateJson)!.AsObject();clean.Remove("town_rest_seconds");row=row with{StateJson=clean.ToJsonString()};Replace(store,row);}
            int oldId=row.Id;CharRow? nextRole=null;if(variant is 3 or 4){int slot=Enumerable.Range(0,16).First(value=>!store.ListCharacters(row.AccountId).Any(role=>role.Slot==value));var peer=store.CreateCharacter(row.AccountId,"重选新角色",0,slot,1)??throw new InvalidOperationException("Actual warm peer creation rejected");nextRole=row with{Id=peer.Id,Slot=peer.Slot,Name=peer.Name};Replace(store,nextRole);}
            if(variant==1||variant>=3){var state=JsonNode.Parse(CharStore.NewState(0,20,1))!.AsObject();state["tutorial_finished"]=true;state["town_rest_seconds"]=600;state["gold"]=100000;state["inventory"]=new JsonArray(new JsonArray(65,8474,1));state[SkillSwitchCN.Key]=JsonSerializer.SerializeToNode(new SkillSwitchCN.Loadout(38,[new SkillSwitchCN.Part(12,0,65,8474,0,0,0)]));row=row with{Job=0,Level=20,StateJson=state.ToJsonString()};Replace(store,row);}
            if(variant==7)ChangeFixed(store,row,true);
            var game=new GameServer(fixture.Config,store,log,new AuthPending());using var stream=new ObservedStream();var s=new GameSession{Authed=true,Account=row.AccountId,Roster=store.ListCharacters(row.AccountId),Phase="Roster",Stream=stream,GamePort=10019,Perks=SoloPerks.Legacy,IsLoopback=true};byte[] body=BitConverter.GetBytes(checked((ushort)s.Roster.FindIndex(role=>role.Id==row.Id)));
            try {
                await (Task)dispatch.Invoke(game,[stream,s,"selection-warm-first-c4",(ushort)4,body])!;await (Task)appearance.Invoke(game,[stream,s,(ushort)4,body])!;
                if(variant==5){var current=store.ListCharacters(row.AccountId).Single(role=>role.Id==row.Id);var changed=JsonNode.Parse(current.StateJson)!.AsObject();changed["gold"]=CharStore.GetGold(current)+1;var commit=typeof(CharStore).GetMethod("CommitCharacterState",Private,null,[typeof(CharRow),typeof(string)],null)!;if(commit.Invoke(store,[current,changed.ToJsonString()])==null)throw new InvalidOperationException("Actual second writer failed before stale roster C4");}
                if(variant==6){ChangeFixed(store,row,true);ChangeFixed(store,row,false);}
                if(variant==8)ChangeFixed(store,row,true);
                if(variant is >=9 and <=12){
                    var current=store.ListCharacters(row.AccountId).Single(role=>role.Id==row.Id);
                    Replace(store,variant switch{
                        9=>current with{Name="选角改名"},
                        10=>current with{Level=99},
                        11=>current with{Job=1},
                        12=>current with{StateJson=JsonNode.Parse(current.StateJson)!.ToJsonString(new JsonSerializerOptions{WriteIndented=true})},
                        _=>throw new InvalidDataException()
                    });
                }
                if(nextRole!=null){row=nextRole;body=BitConverter.GetBytes(checked((ushort)s.Roster.FindIndex(role=>role.Id==row.Id)));}
                if(variant==2)s.Adventure=s.Adventure with{Level=Math.Max(0,s.Adventure.Level-1)};
                stream.SetLength(0);stream.Position=0;var captures=new Dictionary<string,object>();var frames=new List<byte[]>();var core=new List<byte[]>();var post=new List<byte[]>();bool detail=false,profile=false;long? postTick=null;
                ushort inputSequence=s.Seq;
                var input=Physical(preview,row.Id);var world=World(preview);var all=Rows(preview,store);var accounts=JsonSerializer.SerializeToElement(Property(store,"Accounts"));var owner=accounts.EnumerateArray().Single(a=>a.GetProperty("Id").GetString()==row.AccountId);var documents=Documents(preview);var requestedFixed=FixedVersion(s.Roster.Single(role=>role.Id==row.Id));var currentFixed=FixedVersion(store.ListCharacters(row.AccountId).Single(role=>role.Id==row.Id));var inputSelected=s.Selected;var inputSessionRoster=s.Roster.ToArray();var inputRuntime=NativeRoomLoadingOracle.View(s);var inputAdventure=Adventure(s);var field=typeof(GameServer).GetField("_auctionState",Private)!;var cached=field.GetValue(game)!;var inputAuction=JsonSerializer.SerializeToElement(cached,cached.GetType());bool options=s.NativeOptionsAccount!=s.Account;bool pending=s.EntryQuestSyncPending;
                Audit(preview,oldId,true);if(variant==4)LeaveFault(preview,oldId,true);if(variant==1||variant>=3)Elapse(game,s);var rest=Rest(game,s);long tick=Environment.TickCount64,started=DateTimeOffset.UtcNow.ToUnixTimeMilliseconds();
                stream.Observe=frame=>{bool suffix=s.EntryQuestSyncPending;if(suffix){post.Add(frame);postTick??=Environment.TickCount64;}else core.Add(frame);byte cls=frame[0];ushort op=BitConverter.ToUInt16(frame,1);string? key=cls==1&&op==4?"Ack":cls!=0?null:op switch{108=>"Select",2071=>"Prelude",124 when s.Selected!.Level<100=>"Prelude",23=>"Area",1763=>"Adventure",1331 when !captures.ContainsKey("Adventure")=>"Adventure",1437=>"Details",1361=>"AfterMail",_=>null};if(op==1437&&cls==0)detail=true;if(cls==0&&op==2&&detail&&!profile){key="TownProfile";profile=true;}if(key!=null&&!captures.ContainsKey(key)){var current=World(preview);captures.Add(key,new{Index=frames.Count,Tick=Environment.TickCount64,Now=DateTimeOffset.UtcNow.ToUnixTimeSeconds(),Revision=current.Revision,Globals=current.Globals,Row=Physical(preview,row.Id),Selected=s.Selected,Rest=Rest(game,s),Characters=Rows(preview,store).Where(role=>role.AccountId==row.AccountId).OrderBy(role=>role.Slot).ToArray(),Accepted=s.AcceptedQuests.ToArray()});}frames.Add(frame);};
                string? error=null;try{await (Task)refresh.Invoke(game,[stream,s])!;await (Task)projection.Invoke(game,[stream,s,(ushort)4])!;await (Task)dispatch.Invoke(game,[stream,s,"selection-warm-repeat-c4",(ushort)4,body])!;await (Task)appearance.Invoke(game,[stream,s,(ushort)4,body])!;}catch(Exception ex){error=(ex is TargetInvocationException call&&call.InnerException!=null?call.InnerException:ex).GetType().Name;}
                stream.Observe=null;var after=World(preview);var saves=Saves(preview);var item=new{Name=$"selection-warm-{variant}",Variant=variant,FaultInjected=variant==4,BeforeMillis=started,AfterMillis=DateTimeOffset.UtcNow.ToUnixTimeMilliseconds(),TickBefore=tick,TickAfter=Environment.TickCount64,PostTick=postTick,Account=owner,AllAccounts=accounts,AllCharacters=all,InputSequence=inputSequence,Input=input,InputRevision=world.Revision,InputGlobals=world.Globals,InputRoster=all.Where(role=>role.AccountId==row.AccountId).OrderBy(role=>role.Slot).ToArray(),InputRequestedFixedRevision=requestedFixed,InputCurrentFixedRevision=currentFixed,InputSelected=inputSelected,InputSessionRoster=inputSessionRoster,InputRuntime=inputRuntime,InputAdventure=inputAdventure,InputAuctionCache=inputAuction,InputOptionsDue=options,InputQuestPending=pending,InputRestCache=rest,DocumentsBefore=documents,DocumentsAfter=Documents(preview),Captures=captures,Frames=frames.ToArray(),CoreFrames=core.ToArray(),PostFrames=post.ToArray(),WorldSaves=saves,Final=Physical(preview,row.Id),AfterCharacters=Rows(preview,store),AfterRevision=after.Revision,AfterGlobals=after.Globals,Runtime=NativeRoomLoadingOracle.View(s),AdventureAfter=Adventure(s),RestAfter=Rest(game,s),EntryQuestSyncPending=s.EntryQuestSyncPending,Scene=Scene(store,s),Error=error};cases.Add(item);Audit(preview,row.Id,false);
            } finally {stream.Observe=null;LeaveFault(preview,oldId,false);Audit(preview,row.Id,false);s.Stream=null;unregister.Invoke(game,[s]);}
        }
        Console.WriteLine($"CSHARP_SELECTION_WARM_SOURCE_PASS cases={cases.Count} c4=real-repeat cache=real-HUD unregister=SQL-audited rest=trusted-monotonic post=separate");return new{SourceCommit="68d38fbd5e2a26e6cbef6a500325a27299ddac1f",Cases=cases.Take(3).ToArray(),OtherCases=cases.Skip(3).Take(2).ToArray(),StaleCases=cases.Skip(5).Take(2).ToArray(),PositiveCases=cases.Skip(7).Take(2).ToArray(),HeaderCases=cases.Skip(9).ToArray(),TcpCase=await ReadTcp(connection,log,output,prototype),SameRoleWarmTcpCase=await ReadTcp(connection,log,output,prototype,warm:0),SameRoleWarmFaultTcpCase=await ReadTcp(connection,log,output,prototype,warm:1),OnlineOwnerTcpCase=await ReadTcp(connection,log,output,prototype,onlineOwner:true),CrossRoleTcpCase=await ReadTcp(connection,log,output,prototype,cross:0),CrossRoleFaultTcpCase=await ReadTcp(connection,log,output,prototype,cross:1),TransportTcpCase=await ReadTcp(connection,log,output,prototype,transport:1),TransportLongPartialCase=await ReadTcp(connection,log,output,prototype,transport:2),StaleFamilyTcpCases=new[]{await ReadTcp(connection,log,output,prototype,stale:0),await ReadTcp(connection,log,output,prototype,stale:1),await ReadTcp(connection,log,output,prototype,stale:2),await ReadTcp(connection,log,output,prototype,stale:3),await ReadTcp(connection,log,output,prototype,stale:4),await ReadTcp(connection,log,output,prototype,stale:5),await ReadTcp(connection,log,output,prototype,stale:6)},ColdTcpCase=await ReadColdTcp(connection,log,output),ColdCleanTcpCase=await ReadColdTcp(connection,log,output,injectFailure:false),LoginWaitTcpCase=await ReadLoginWaitTcp(connection,log,output),LoginReplayRaceTcpCase=await ReadLoginWaitTcp(connection,log,output,race:true),ReconnectTcpCase=await ReadTcp(connection,log,output,prototype,reconnect:true),ReconnectLandingTcpCase=await ReadTcp(connection,log,output,prototype,reconnect:true,landing:true),OpaqueRawTcpCase=await ReadTcp(connection,log,output,prototype,opaque:0),OpaqueFaultTcpCase=await ReadTcp(connection,log,output,prototype,opaque:1),OpaqueReservedTcpCase=await ReadTcp(connection,log,output,prototype,opaque:2),OpaquePositiveTcpCase=await ReadTcp(connection,log,output,prototype,opaque:3),PcRewardTcpCase=await ReadPcRewardTcp(connection,log,output),PcRewardGrades=ReadPcRewardGrades(connection,log,output),RosterStatusTcpCase=await NativeRosterStatusOracle.Read(connection,log,output,prototype),CharacterRenameTcpCase=await NativeCharacterRenameOracle.Read(connection,log,output,prototype)};
    }
}
