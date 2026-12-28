using System.Buffers.Binary;
using System.Net;
using System.Net.Sockets;
using System.Reflection;
using System.Text;
using System.Text.Json;
using System.Text.Json.Nodes;
using FreshRoot;
using MySqlConnector;

// Real production TCP. C637 fences delimit complete serialized dispatches;
// they are retained in the evidence and replayed by the native host test.
internal static class NativeTownRestHostOracle
{
    private const BindingFlags Private=BindingFlags.Instance|BindingFlags.NonPublic;
    private static object World(string connection){using var db=new MySqlConnection(connection);db.Open();using var cmd=new MySqlCommand("SELECT revision,globals_json FROM cn100_world WHERE singleton=1",db);using var r=cmd.ExecuteReader();if(!r.Read())throw new InvalidDataException();return new{Revision=r.GetInt64(0),Globals=JsonSerializer.Deserialize<JsonElement>(r.GetString(1))};}
    private static CharRow[] Rows(string connection,string owner){using var db=new MySqlConnection(connection);db.Open();using var cmd=new MySqlCommand("SELECT snapshot_json FROM cn100_characters WHERE account_id=@owner ORDER BY slot_value,character_id",db);cmd.Parameters.AddWithValue("@owner",owner);using var r=cmd.ExecuteReader();var rows=new List<CharRow>();while(r.Read())rows.Add(JsonSerializer.Deserialize<CharRow>(r.GetString(0))!);return rows.ToArray();}
    private static object[] Documents(string connection){using var db=new MySqlConnection(connection);db.Open();using var cmd=new MySqlCommand("SELECT document_key,revision,payload FROM cn100_documents ORDER BY document_key",db);using var r=cmd.ExecuteReader();var rows=new List<object>();while(r.Read())rows.Add(new{Key=r.GetString(0),Revision=r.GetInt64(1),Payload=JsonSerializer.Deserialize<JsonElement>(r.GetString(2))});return rows.ToArray();}
    private static GameSession Selected(GameServer game,int id)=>((IEnumerable<KeyValuePair<int,GameSession>>)typeof(GameServer).GetField("_online",Private)!.GetValue(game)!).Single(pair=>pair.Key==id).Value;
    private static object? Rest(GameServer game,GameSession s){var table=typeof(GameServer).GetField("_townRests",Private)!.GetValue(game)!;object?[] args=[s,null];if(!(bool)table.GetType().GetMethod("TryGetValue")!.Invoke(table,args)!)return null;var timer=args[1]!;object F(string key)=>timer.GetType().GetField(key,Private|BindingFlags.Public)!.GetValue(timer)!;return new{Character=F("Character"),LeftMs=F("LeftMs"),Tick=F("Tick"),Running=F("Running"),Display=F("Display")};}
    private static void Elapse(GameServer game,GameSession s,int age){var table=typeof(GameServer).GetField("_townRests",Private)!.GetValue(game)!;object?[] args=[s,null];if(!(bool)table.GetType().GetMethod("TryGetValue")!.Invoke(table,args)!)throw new InvalidDataException("Actual TCP C4 did not create rest cache");var timer=args[1]!;var field=timer.GetType().GetField("Tick",Private|BindingFlags.Public)!;field.SetValue(timer,checked((long)field.GetValue(timer)!-age));}
    private static void LeaveFault(string connection,bool enabled){using var db=new MySqlConnection(connection);db.Open();using var cmd=new MySqlCommand(enabled?"CREATE TRIGGER rest_tcp_leave_fault BEFORE UPDATE ON cn100_characters FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='actual TCP leave rest rejected'":"DROP TRIGGER IF EXISTS rest_tcp_leave_fault",db);cmd.ExecuteNonQuery();}
    internal static async Task<object> Read(string connection,FileLog log,string output,CharRow prototype)
    {
        var families=new List<object>();
        for(int variant=0;variant<4;variant++){
            var fixture=NativeGameOracle.PreviewStore(connection,log,Path.Combine(output,"town-rest-host-preview"));var sql=Environment.GetEnvironmentVariable("CN100_PREVIEW_CONNECTION")!;
            var state=JsonNode.Parse(CharStore.NewState(0,20,1))!.AsObject();state["tutorial_finished"]=true;state["town_rest_seconds"]=600;state["gold"]=100000;
            var seed=prototype with{Job=0,Level=20,StateJson=state.ToJsonString()};NativeGuildOracle.Seed(fixture.Store,seed,0);seed=NativeSocialStateOracle.Seed(fixture.Store,seed,0);
            var initialRows=Rows(sql,seed.AccountId);var initialWorld=World(sql);var initialDocuments=Documents(sql);
            if(!CharStore.CheckPassword(FixtureCredentials.LoginSecret,fixture.Store.GetAccount(seed.AccountId).PasswordHash))throw new InvalidDataException("Source TCP rest fixture password");
            var pending=new AuthPending();pending.Set(seed.AccountId,"aabbccddee77");using var stop=new CancellationTokenSource();var listener=new TcpListener(IPAddress.Loopback,0);listener.Start();var game=new GameServer(fixture.Config,fixture.Store,log,pending);var loop=game.RunAsync(listener,stop.Token);
            var steps=new List<object>();ushort sequence=0;
            byte[] Request(ushort op,byte[] body){var packet=new byte[13+body.Length];packet[0]=1;BinaryPrimitives.WriteUInt16LittleEndian(packet.AsSpan(1),op);BinaryPrimitives.WriteInt32LittleEndian(packet.AsSpan(3),packet.Length);BinaryPrimitives.WriteUInt16LittleEndian(packet.AsSpan(11),sequence++);body.CopyTo(packet,13);BinaryPrimitives.WriteUInt32LittleEndian(packet.AsSpan(7),Wire.Checksum(packet.AsSpan(11)));return packet;}
            using var client=new TcpClient();await client.ConnectAsync((IPEndPoint)listener.LocalEndpoint);using var stream=client.GetStream();byte[] welcome;using(var wait=new CancellationTokenSource(TimeSpan.FromSeconds(10)))welcome=await Wire.ReadServerFrameAsync(stream,wait.Token);
            GameSession? session=null;
            async Task Step(ushort opcode,byte[] body,int advance=0,bool failure=false){
                var before=World(sql);var beforeRows=Rows(sql,seed.AccountId);var beforeDocuments=Documents(sql);var cacheBefore=session==null?null:Rest(game,session);long now=DateTimeOffset.UtcNow.ToUnixTimeMilliseconds();long tick=Environment.TickCount64;
                if(advance>0)Elapse(game,session??throw new InvalidDataException("No authenticated selected rest session"),advance);
                var requests=new[]{Request(opcode,body),Request(637,[]),Request(637,[])};var frames=new List<byte[]>();int fences=0;
                if(failure)LeaveFault(sql,true);
                try{foreach(var request in requests)await stream.WriteAsync(request);using var wait=new CancellationTokenSource(TimeSpan.FromSeconds(15));while(fences<2){var frame=await Wire.ReadServerFrameAsync(stream,wait.Token);frames.Add(frame);if(frame[0]==1&&BinaryPrimitives.ReadUInt16LittleEndian(frame.AsSpan(1))==637){if(!frame.AsSpan(16).SequenceEqual(new byte[]{1,0})&&!frame.AsSpan(16).SequenceEqual(new byte[]{0,1,0}))throw new InvalidDataException("Original C637 fence shape");fences++;}}}
                finally{if(failure)LeaveFault(sql,false);}
                if(opcode==4)session=Selected(game,seed.Id);
                steps.Add(new{Opcode=opcode,Body=body,Requests=requests,Frames=frames,Now=now,TickBefore=tick,TickAfter=Environment.TickCount64,TrustedAdvance=advance,LeaveFailure=failure,BeforeWorld=before,AfterWorld=World(sql),BeforeRows=beforeRows,AfterRows=Rows(sql,seed.AccountId),BeforeDocuments=beforeDocuments,AfterDocuments=Documents(sql),CacheBefore=cacheBefore,CacheAfter=session==null?null:Rest(game,session)});
            }
            try{
                await Step(585,new byte[8].Concat(Encoding.ASCII.GetBytes("aabbccddee77")).ToArray());await Step(8,[]);await Step(4,BitConverter.GetBytes(checked((ushort)Array.FindIndex(initialRows,row=>row.Id==seed.Id))));
                if(variant==1)await Step(9,[0,0],12001);else if(variant==2)await Step(1715,[],600001);
                await Step(7,[],variant is 0 or 3?12001:0,variant==3);await Step(71,[0]);await Step(72,[2,1,1]);await Step(4,BitConverter.GetBytes(checked((ushort)Array.FindIndex(initialRows,row=>row.Id==seed.Id))));
                await Step(1715,[]);var heartbeat=new byte[16];heartbeat[13]=7;heartbeat[14]=8;heartbeat[15]=9;await Step(1715,heartbeat);await Step(1715,heartbeat);await Step(9,[1,0]);
                families.Add(new{Name=$"town-rest-real-tcp-{variant}",Variant=variant,Account=seed.AccountId,InitialRows=initialRows,InitialWorld=initialWorld,InitialDocuments=initialDocuments,Welcome=welcome,Steps=steps});
            }finally{client.Close();stop.Cancel();listener.Stop();await loop;}
        }
        Console.WriteLine($"CSHARP_TOWN_REST_HOST_SOURCE_PASS families={families.Count} transport=actual-TCP login=verified-password-and-pending c4=actual c9=actual c7=actual trusted-monotonic-advance=explicit leave-failure=real-trigger fence637=retained");return new{Cases=families};
    }
}
