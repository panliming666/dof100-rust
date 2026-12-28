using System.Reflection;
using System.Buffers.Binary;
using System.Net;
using System.Net.Sockets;
using System.Text;
using System.Text.Json;
using FreshRoot;
using MySqlConnector;

internal static class NativeRosterStatusTransportOracle
{
    private const BindingFlags Private=BindingFlags.Instance|BindingFlags.NonPublic;
    private static object File(CharStore store)=>typeof(CharStore).GetField("_file",Private)!.GetValue(store)!;
    private static object Property(CharStore store,string name)=>File(store).GetType().GetProperty(name)!.GetValue(File(store))!;
    private static CharRow[] Rows(string db){using var c=new MySqlConnection(db);c.Open();using var cmd=new MySqlCommand("SELECT snapshot_json FROM cn100_characters ORDER BY ordinal_value",c);using var r=cmd.ExecuteReader();var rows=new List<CharRow>();while(r.Read())rows.Add(JsonSerializer.Deserialize<CharRow>(r.GetString(0))!);return rows.ToArray();}
    private static (long Revision,JsonElement Globals) World(string db){using var c=new MySqlConnection(db);c.Open();using var cmd=new MySqlCommand("SELECT revision,globals_json FROM cn100_world WHERE singleton=1",c);using var r=cmd.ExecuteReader();if(!r.Read())throw new InvalidDataException("native C4 fault world absent");return(r.GetInt64(0),JsonSerializer.Deserialize<JsonElement>(r.GetString(1)));}
    private static object[] Documents(string db){using var c=new MySqlConnection(db);c.Open();using var cmd=new MySqlCommand("SELECT document_key,revision,payload FROM cn100_documents ORDER BY document_key",c);using var r=cmd.ExecuteReader();var rows=new List<object>();while(r.Read())rows.Add(new{Key=r.GetString(0),Revision=r.GetInt64(1),Payload=JsonSerializer.Deserialize<JsonElement>(r.GetString(2))});return rows.ToArray();}
    private static void Sql(string db,string query){using var c=new MySqlConnection(db);c.Open();using var cmd=new MySqlCommand(query,c);cmd.ExecuteNonQuery();}
    private static long Attempts(string db){using var c=new MySqlConnection(db);c.Open();using var cmd=new MySqlCommand("SELECT COUNT(*) FROM roster_status_transport_attempts",c);return Convert.ToInt64(cmd.ExecuteScalar());}
    private static readonly string[] ProbeTriggers=["roster_status_transport_world","roster_status_transport_role","roster_status_transport_doc_update","roster_status_transport_doc_insert"];
    internal static async Task<object> Read(string connection,FileLog log,string output,CharRow prototype,bool malformed)
    {
        string mode=malformed?"wrong-length":"normal";
        string dir=Path.Combine(output,"roster-status-transport-"+mode);
        var fixture=NativeGameOracle.PreviewStore(connection,log,dir);var store=fixture.Store;string db=Environment.GetEnvironmentVariable("CN100_PREVIEW_CONNECTION")!;
        // All data belongs to one synthetic account in the independent fixture.
        // The original HandleAsync below creates and authenticates its own GameSession.
        var target=NativeSelectionMutationsOracle.Seed(store,prototype,0);int id=target.Id;string owner=target.AccountId;
        var before=World(db);var all=Rows(db);var accountList=JsonSerializer.SerializeToElement(Property(store,"Accounts"));var account=accountList.EnumerateArray().Single(a=>a.GetProperty("Id").GetString()==owner);var docs=Documents(db);var input=all.Single(r=>r.Id==id);
        var caseLog=new FileLog(Path.Combine(dir,"transport-evidence"));const string physicalMac="aabbccddee62";
        var pending=new AuthPending();var auth=new AuthHttpHost(store,caseLog,pending);var stop=new CancellationTokenSource();var authLoop=auth.RunAsync(stop.Token);var listener=new TcpListener(IPAddress.Loopback,0);listener.Start();var game=new GameServer(fixture.Config,store,caseLog,pending);
        var operations=new List<object>();long Now()=>DateTimeOffset.UtcNow.ToUnixTimeMilliseconds();ushort seq=0;
        byte[] Packet(ushort op,byte[] body){var frame=new byte[13+body.Length];frame[0]=1;BinaryPrimitives.WriteUInt16LittleEndian(frame.AsSpan(1),op);BinaryPrimitives.WriteInt32LittleEndian(frame.AsSpan(3),frame.Length);BinaryPrimitives.WriteUInt16LittleEndian(frame.AsSpan(11),seq++);body.CopyTo(frame,13);BinaryPrimitives.WriteUInt32LittleEndian(frame.AsSpan(7),Wire.Checksum(frame.AsSpan(11)));return frame;}
        async Task<byte[][]> ReadFrames(NetworkStream wire,int n){var frames=new List<byte[]>();using var timeout=new CancellationTokenSource(TimeSpan.FromSeconds(30));for(int i=0;i<n;i++)frames.Add(await Wire.ReadServerFrameAsync(wire,timeout.Token));return frames.ToArray();}
        async Task<byte[][]> Exchange(NetworkStream wire,ushort op,byte[] body,int count){var request=Packet(op,body);long now=Now(),tick=Environment.TickCount64;await wire.WriteAsync(request);var responses=await ReadFrames(wire,count);operations.Add(new{Kind="exchange",Request=request,Responses=responses,Now=now,Tick=tick});return responses;}
        void Checkpoint(string label){var w=World(db);if(Attempts(db)!=0)throw new InvalidDataException("source C637 transport attempted durable write "+label);operations.Add(new{Kind="checkpoint",Label=label,w.Revision,w.Globals,Rows=Rows(db),Documents=Documents(db),Attempts=Attempts(db),Now=Now(),Tick=Environment.TickCount64});}
        void GuardOn(string name,string action,string table){Sql(db,$"CREATE TRIGGER {name} BEFORE {action} ON {table} FOR EACH ROW BEGIN INSERT INTO roster_status_transport_attempts VALUES('attempt'); SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='read-only C637 socket proof'; END");}
        async Task<(TcpClient Client,TcpClient Accepted,Task Handler)> Connect(){
            seq=0;byte[] body=JsonSerializer.SerializeToUtf8Bytes(new{account=owner,password=FixtureCredentials.LoginSecret,mac=physicalMac});
            using(var http=new TcpClient()){await http.ConnectAsync(IPAddress.Loopback,AuthHttpHost.Port);using var wire=http.GetStream();byte[] header=Encoding.ASCII.GetBytes($"POST /auth/login HTTP/1.1\r\nHost: localhost\r\nContent-Length: {body.Length}\r\nConnection: close\r\n\r\n");long now=Now(),tick=Environment.TickCount64;await wire.WriteAsync(header);await wire.WriteAsync(body);using var response=new MemoryStream();await wire.CopyToAsync(response);operations.Add(new{Kind="http",Body=body,Response=response.ToArray(),Now=now,Tick=tick});}
            var tcp=new TcpClient();var incoming=listener.AcceptTcpClientAsync();await tcp.ConnectAsync((IPEndPoint)listener.LocalEndpoint);var accepted=await incoming;
            // Exact original RunAsync acceptance path calls HandleAsync. Holding
            // this synthetic accepted socket only gives the test a local write cut.
            var handler=(Task)typeof(GameServer).GetMethod("HandleAsync",Private)!.Invoke(game,[accepted,stop.Token])!;
            var stream=tcp.GetStream();operations.Add(new{Kind="connect",Responses=await ReadFrames(stream,1),Now=Now(),Tick=Environment.TickCount64});
            var request=Packet(585,new byte[8].Concat(Encoding.ASCII.GetBytes(physicalMac)).ToArray()).Concat(Packet(8,[])).ToArray();
            long at=Now(),elapsed=Environment.TickCount64;await stream.WriteAsync(request);var frames=new List<byte[]>();using(var timeout=new CancellationTokenSource(TimeSpan.FromSeconds(30))){
                for(int i=0;i<30;i++){var f=await Wire.ReadServerFrameAsync(stream,timeout.Token);frames.Add(f);if(f[0]==0&&BitConverter.ToUInt16(f,1)==1767)break;}
            }
            if(!frames.Any(p=>p[0]==0&&BitConverter.ToUInt16(p,1)==2)||frames.Count==0||BitConverter.ToUInt16(frames[^1],1)!=1767)throw new InvalidDataException("source own legitimate C8 roster missing");
            operations.Add(new{Kind="exchange",Request=request,Responses=frames,Now=at,Tick=elapsed});
            var mid=new List<byte>();byte[] name=Encoding.ASCII.GetBytes(owner);Wire.PutU32(mid,(uint)name.Length);mid.AddRange(name);mid.Add(0);Wire.PutU32(mid,0);mid.Add(0);Wire.PutU32(mid,0);Wire.PutU32(mid,512);mid.AddRange(new byte[512+12+2]);
            var login=(await Exchange(stream,1,mid.ToArray(),1))[0];if(login[0]!=1||BitConverter.ToUInt16(login,1)!=1||login[16]!=1)throw new InvalidDataException("source original verified login acknowledgement");
            return(tcp,accepted,handler);
        }
        byte[] probe=malformed?[0]:[];byte[] expected=malformed?[0,1,0]:[1,0];
        async Task<byte[]> Probe(NetworkStream wire){
            var frame=(await Exchange(wire,637,probe,1))[0];
            if(frame[0]!=1||BitConverter.ToUInt16(frame,1)!=637||!frame.AsSpan(16).SequenceEqual(expected))throw new InvalidDataException("source C637 original response "+mode);
            return frame;
        }
        void Unchanged(string label){var w=World(db);if(w.Revision!=before.Revision||w.Globals.GetRawText()!=before.Globals.GetRawText()||!Rows(db).SequenceEqual(all)||JsonSerializer.Serialize(Documents(db))!=JsonSerializer.Serialize(docs)||Attempts(db)!=0)throw new InvalidDataException("source lawful roster transport changed persisted state "+mode+" "+label);}
        async Task Restart(){auth.Stop();stop.Cancel();listener.Stop();await authLoop;stop.Dispose();store=new CharStore(fixture.Config,log,dir);pending=new AuthPending();auth=new AuthHttpHost(store,caseLog,pending);stop=new CancellationTokenSource();authLoop=auth.RunAsync(stop.Token);listener=new TcpListener(IPAddress.Loopback,0);listener.Start();game=new GameServer(fixture.Config,store,caseLog,pending);operations.Add(new{Kind="restart-host",Now=Now(),Tick=Environment.TickCount64});}
        try{
            Sql(db,"CREATE TABLE roster_status_transport_attempts (field VARCHAR(32)) ENGINE=MyISAM");
            GuardOn(ProbeTriggers[0],"UPDATE","cn100_world");GuardOn(ProbeTriggers[1],"UPDATE","cn100_characters");GuardOn(ProbeTriggers[2],"UPDATE","cn100_documents");GuardOn(ProbeTriggers[3],"INSERT","cn100_documents");
            operations.Add(new{Kind="audit-on",Now=Now(),Tick=Environment.TickCount64});Checkpoint("initial");
            var live=await Connect();using(var client=live.Client)using(var accepted=live.Accepted){
                var wire=client.GetStream();var normal=await Probe(wire);Unchanged("normal response");Checkpoint("before-fault");
                long offset=new FileInfo(caseLog.Path).Length;long now=Now(),tick=Environment.TickCount64;byte[] request=Packet(637,probe);
                // Write-side shutdown of the test's own loopback accepted socket
                // leaves the original server HandleAsync reading the legal request.
                // C# WriteNativeAsync logs the attempted packet before OS WriteAsync
                // and logs the actual IOException on that same opcode afterward.
                accepted.Client.Shutdown(SocketShutdown.Send);await wire.WriteAsync(request);
                using(var timeout=new CancellationTokenSource(TimeSpan.FromSeconds(15))){if(await wire.ReadAsync(new byte[1],timeout.Token)!=0)throw new InvalidDataException("source failed C637 wrote a success prefix");await live.Handler.WaitAsync(timeout.Token);}
                string appended;using(var stream=System.IO.File.OpenRead(caseLog.Path)){stream.Seek(offset,SeekOrigin.Begin);using var reader=new StreamReader(stream);appended=await reader.ReadToEndAsync();}
                var lines=appended.Split('\n',StringSplitOptions.RemoveEmptyEntries);
                string tag=malformed?"transfer-roster-rejected637":"transfer-roster-empty637";
                var attempted=lines.Single(l=>l.Contains($"op S2C game opcode=637 body={expected.Length} {tag} seq="));
                var disconnected=lines.Single(l=>l.Contains($"native-send-disconnected opcode=637 account={owner} type=IOException"));
                if(lines.Count(l=>l.Contains("op C2S game opcode=637 "))!=1||lines.Count(l=>l.Contains("op S2C game "))!=1||Array.IndexOf(lines,attempted)>=Array.IndexOf(lines,disconnected))throw new InvalidDataException("source original C637 actual write order "+mode);
                ushort attemptSeq=ushort.Parse(attempted[(attempted.LastIndexOf("seq=",StringComparison.Ordinal)+4)..].Trim());
                if(attemptSeq!=unchecked((ushort)(BitConverter.ToUInt16(normal,11)+1)))throw new InvalidDataException("source actual failed attempted sequence "+mode);
                // The failed write is witnessed by the original production log;
                // encode its exact original body from the immediately prior real
                // response and its observed sequence, never claim received bytes.
                byte[] attemptedFrame=Wire.EncodeServer(1,637,attemptSeq,normal[16..],false);
                operations.Add(new{Kind="transport-close",Request=request,Responses=Array.Empty<byte[]>(),AttemptedFrame=attemptedFrame,ActualSourceWriteError=true,SourceAttemptTag=tag,SourceAttemptedSequence=attemptSeq,SourceAttemptedBodyLength=expected.Length,SourceNativeLog=true,Now=now,Tick=tick});
            }
            Unchanged("failed C637");Checkpoint("fault-result");await Restart();Unchanged("fresh store");Checkpoint("after-fresh-store");
            var fresh=await Connect();using(var client=fresh.Client)using(var accepted=fresh.Accepted){await Probe(client.GetStream());Unchanged("fresh normal authentication/roster");Checkpoint("fresh-retry");await Exchange(client.GetStream(),3,[0],1);using var timeout=new CancellationTokenSource(TimeSpan.FromSeconds(10));if(await client.GetStream().ReadAsync(new byte[1],timeout.Token)!=0)throw new InvalidDataException("source C3 did not close");await fresh.Handler.WaitAsync(timeout.Token);}
            Unchanged("final");Checkpoint("final");
        }finally{auth.Stop();stop.Cancel();listener.Stop();await authLoop;stop.Dispose();foreach(string name in ProbeTriggers)Sql(db,$"DROP TRIGGER IF EXISTS {name}");Sql(db,"DROP TABLE IF EXISTS roster_status_transport_attempts");}
        Console.WriteLine($"CSHARP_ROSTER_STATUS_TRANSPORT_SOURCE_PASS mode={mode} original-handle-auth=true actual-socket-write=true received-prefix=0 sql-attempts=0 fresh-host=true");
        return new{Mode=mode,TargetId=id,Account=account,AllAccounts=accountList,AllCharacters=all,Input=input,InputRevision=before.Revision,InputGlobals=before.Globals,InputRoster=all.Where(r=>r.AccountId==owner).OrderBy(r=>r.Slot).ToArray(),DocumentsBefore=docs,Operations=operations,AfterRows=Rows(db),AfterRevision=World(db).Revision,AfterGlobals=World(db).Globals,DocumentsAfter=Documents(db)};
    }
}
