using FreshRoot;
using MySqlConnector;
using System.Collections.Concurrent;
using System.Net;
using System.Net.Sockets;
using System.Reflection;
using System.Text;
using System.Text.Json;
using System.Text.Json.Nodes;

internal static class NativeGoldenCapsulePeers
{
    const BindingFlags Private=BindingFlags.Instance|BindingFlags.NonPublic;
    sealed class PeerWriteCut(Stream stream,ushort opcode,Func<object> observe):Stream
    {
        internal byte[]? Attempted;internal object? AtAttempt;internal int Failures;
        public override bool CanRead=>stream.CanRead;public override bool CanSeek=>false;public override bool CanWrite=>stream.CanWrite;
        public override long Length=>throw new NotSupportedException();public override long Position{get=>throw new NotSupportedException();set=>throw new NotSupportedException();}
        public override void Flush()=>stream.Flush();public override int Read(byte[] b,int o,int n)=>stream.Read(b,o,n);
        public override void Write(byte[] b,int o,int n)=>WriteAsync(b.AsMemory(o,n)).AsTask().GetAwaiter().GetResult();
        public override long Seek(long o,SeekOrigin origin)=>throw new NotSupportedException();public override void SetLength(long n)=>throw new NotSupportedException();
        public override async ValueTask WriteAsync(ReadOnlyMemory<byte> buffer,CancellationToken token=default){
            if(BitConverter.ToUInt16(buffer.Span[1..3])==opcode){Attempted=buffer.ToArray();AtAttempt=observe();Failures++;throw new IOException("original peer publication cut");}
            await stream.WriteAsync(buffer,token);
        }
        protected override void Dispose(bool disposing){if(disposing)stream.Dispose();base.Dispose(disposing);}
    }
    internal static async Task Read(string output,bool dungeonRecipient=false,bool progressOnly=false,ushort? sendFault=null)
    {
        string Required(string name)=>Environment.GetEnvironmentVariable(name)??throw new InvalidDataException("Explicit peer environment required");
        bool Hex(string value,string prefix,int length)=>value.StartsWith(prefix,StringComparison.Ordinal)&&value.Length==prefix.Length+length&&value[prefix.Length..].All(char.IsAsciiHexDigitLower);
        string account=Required("RUST_GOLDEN_CAPSULE_ACCOUNT"),owner=account+"_peers",user=Required("RUST_GOLDEN_CAPSULE_SQL_USER"),password=Required("RUST_GOLDEN_CAPSULE_LOGIN_PASSWORD"),mac=Required("RUST_GOLDEN_CAPSULE_MAC"),connection=Required("CN100_MYSQL_CONNECTION");
        var options=new MySqlConnectionStringBuilder(connection);
        if(options.Server!="127.0.0.1"||options.Port!=33360||options.UserID!=user||!Hex(user,"cn100_audit_",12)||!Hex(account,"goldenfd72_",8)||!Hex(password,"",48)||!Hex(options.Password,"",48)||!Hex(mac,"",12)||!options.Database.StartsWith("dnf100_golden_source_",StringComparison.Ordinal)||!options.Database["dnf100_golden_source_".Length..].All(char.IsAsciiDigit))throw new InvalidDataException("Dedicated peer schema required");
        string folder=Path.GetDirectoryName(output)!;string clientFolder=Path.Combine(folder,"isolated-factory-client");Directory.CreateDirectory(clientFolder);SoloLogin.ConfigureRemoteClientDirectory(clientFolder);
        if(ModCatalog.Data.Kinds.Count!=0||ModCatalog.Data.Binding.Count!=0)throw new InvalidDataException("Original factory profile required");
        var config=new AppConfig();CharStore.InitializeMySql(config);var log=new FileLog(Path.Combine(folder,"source-log"));var store=new CharStore(config,log,Path.Combine(folder,"source-world"));
        if(store.Counts()!=(0,0)||!store.CreateAccount(owner,password))throw new InvalidOperationException("Fresh peer account required");
        var commit=typeof(CharStore).GetMethod("CommitCharacterState",Private,null,[typeof(CharRow),typeof(string),typeof(int)],null)!;
        var growth=typeof(CharStore).GetMethod("WithExpAndLevel",BindingFlags.Static|BindingFlags.NonPublic)!;
        var total=typeof(CharStore).GetMethod("TotalExpForLevel",BindingFlags.Static|BindingFlags.Public|BindingFlags.NonPublic)!;
        var rows=new List<CharRow>();
        for(int slot=0;slot<3;slot++){
            var row=store.CreateCharacter(owner,"双连接成长"+slot,0,slot,0)??throw new InvalidOperationException("Unique peer role required");int level=slot==1?(progressOnly?100:1):85;
            var root=JsonNode.Parse((string)growth.Invoke(null,[row.StateJson,total.Invoke(null,[level])!,level])!)!.AsObject();root["tutorial_finished"]=true;root["inventory"]=new JsonArray(new JsonArray(65,490710140,3),new JsonArray(70,6002,4),new JsonArray(363,3033,23));
            root["unknown_golden_peer"]=new JsonObject{["keep+"]=new JsonArray("旧视图<&",7,true)};
            rows.Add((CharRow?)commit.Invoke(store,[row,root.ToJsonString(),level])??throw new InvalidOperationException("Original peer seed rejected"));
        }
        if(progressOnly){
            // Existing capped-role quest XP is booked by the original public
            // store authority. Each event remains within the original U32
            // quest-XP range; no adventure points/ledger flags are injected.
            var credit=typeof(CharStore).GetMethod("CreditMaxLevelAdventure",Private)!;
            for(int award=0;award<250;award++)credit.Invoke(store,[store.FindCharacter(rows[1].Id)!, (ulong)uint.MaxValue]);
            var progress=store.AdventureFor(owner);
            if(progress.Level!=40||progress.Points!=AdventureRules.PointsLimit)throw new InvalidOperationException("Original earned team cap required");
        }
        using var sql=new MySqlConnection(connection);sql.Open();
        object Checkpoint(){
            JsonArray ReadRows(string table){using var q=new MySqlCommand("SELECT snapshot_json FROM "+table+" ORDER BY ordinal_value",sql);using var r=q.ExecuteReader();var result=new JsonArray();while(r.Read())result.Add(JsonNode.Parse(r.GetString(0)));return result;}
            long revision;JsonNode globals;using(var q=new MySqlCommand("SELECT revision,globals_json FROM cn100_world WHERE singleton=1",sql))using(var r=q.ExecuteReader()){r.Read();revision=r.GetInt64(0);globals=JsonNode.Parse(r.GetString(1))!;}
            var documents=new JsonArray();using(var q=new MySqlCommand("SELECT document_key,revision,payload FROM cn100_documents ORDER BY document_key",sql))using(var r=q.ExecuteReader())while(r.Read())documents.Add(new JsonObject{["Key"]=r.GetString(0),["Revision"]=r.GetInt64(1),["Payload"]=JsonNode.Parse(r.GetString(2))});
            return new{Revision=revision,Globals=globals,Accounts=ReadRows("cn100_accounts"),Rows=ReadRows("cn100_characters"),Documents=documents};
        }
        var pending=new AuthPending();var auth=new AuthHttpHost(store,log,pending);var game=new GameServer(config,store,log,pending);
        var online=(ConcurrentDictionary<int,GameSession>)typeof(GameServer).GetField("_online",Private)!.GetValue(game)!;
        object SessionView(GameSession s)=>new{Selected=JsonSerializer.SerializeToElement(s.Selected),s.AdventureOwner,s.AdventureDay,s.AdventureGroup,s.Adventure,s.LastMasteryExperience,s.ChallengeMasteryLevel,s.LastChallengeState,s.ChallengeAwardPending,Challenge1763=s.ChallengeRows==null?null:Packets.AdventureChallenges(s.ChallengeRows,s.FeaturedChallenge),s.Phase,s.Town,s.Area,s.BackpackInitSent};
        object? View(int slot){var s=online.Values.SingleOrDefault(s=>s.Selected?.Slot==slot);return s==null?null:SessionView(s);}
        async Task Send(TcpClient client,ushort opcode,byte[] body){var frame=new byte[13+body.Length];frame[0]=1;BitConverter.GetBytes(opcode).CopyTo(frame,1);BitConverter.GetBytes((uint)frame.Length).CopyTo(frame,3);body.CopyTo(frame,13);BitConverter.GetBytes(Wire.Checksum(frame.AsSpan(11))).CopyTo(frame,7);await client.GetStream().WriteAsync(frame);}
        async Task<List<byte[]>> ReadBarrier(TcpClient client,bool selected){using var timeout=new CancellationTokenSource(TimeSpan.FromSeconds(20));var frames=new List<byte[]>();while(true){var frame=await Wire.ReadServerFrameAsync(client.GetStream(),timeout.Token);if(frame[0]==1&&BitConverter.ToUInt16(frame,1)==637){if(!frame.AsSpan(16).SequenceEqual(selected?new byte[]{0,1,0}:new byte[]{1,0}))throw new InvalidOperationException("Original peer barrier ACK changed");break;}frames.Add(frame);}return frames;}
        void Quiet(TcpClient client){if(client.Client.Poll(100_000,SelectMode.SelectRead))throw new InvalidOperationException("Original peer had a packet beyond read-only barrier");}
        var listener=new TcpListener(IPAddress.Loopback,0);listener.Start();using var cancel=new CancellationTokenSource();var clients=new List<TcpClient>();var handlers=new List<Task>();var connections=new List<object>();var steps=new List<object>();
        var initial=JsonSerializer.SerializeToElement(Checkpoint());JsonNode? entropy=null;PeerWriteCut? cut=null;GameSession? failedRecipient=null;bool recipientClosed=false;
        try{
            for(int i=0;i<2;i++){
                string currentMac=(Convert.ToUInt64(mac,16)+(ulong)i).ToString("x12");long now=DateTimeOffset.UtcNow.ToUnixTimeMilliseconds();var before=JsonSerializer.SerializeToElement(Checkpoint());
                var login=((int,object))typeof(AuthHttpHost).GetMethod("Login",Private)!.Invoke(auth,[JsonSerializer.SerializeToUtf8Bytes(new{account=owner,password,mac=currentMac}),null])!;
                if(login.Item1!=200)throw new InvalidOperationException("Original peer HTTP login failed");var afterLogin=JsonSerializer.SerializeToElement(Checkpoint());
                var client=new TcpClient{NoDelay=true};await client.ConnectAsync((IPEndPoint)listener.LocalEndpoint);var accepted=await listener.AcceptTcpClientAsync();clients.Add(client);handlers.Add((Task)typeof(GameServer).GetMethod("HandleAsync",Private)!.Invoke(game,[accepted,cancel.Token])!);
                using var timeout=new CancellationTokenSource(TimeSpan.FromSeconds(20));var welcome=await Wire.ReadServerFrameAsync(client.GetStream(),timeout.Token);
                await Send(client,585,new byte[8].Concat(Encoding.ASCII.GetBytes(currentMac)).ToArray());await Send(client,8,[]);await Send(client,637,[]);var setup=await ReadBarrier(client,false);Quiet(client);
                connections.Add(new{Client=i,NowMillis=now,Mac=currentMac,Before=before,AfterLogin=afterLogin,After=JsonSerializer.SerializeToElement(Checkpoint()),Welcome=welcome,Frames=setup});
            }
            byte[] Body(){var body=new byte[15];BitConverter.GetBytes((ushort)65).CopyTo(body,0);BitConverter.GetBytes(37u).CopyTo(body,3);BitConverter.GetBytes(490710140u).CopyTo(body,7);return body;}
            async Task Step(string name,int clientIndex,ushort opcode,byte[] body,Action? setup=null){
                Console.WriteLine("GOLDEN_CAPSULE_PEER_TCP_CASE "+name);long now=DateTimeOffset.UtcNow.ToUnixTimeMilliseconds();var before=JsonSerializer.SerializeToElement(Checkpoint());var viewBefore=JsonSerializer.SerializeToElement(new[]{View(0),View(1),View(2)});setup?.Invoke();var commandBefore=JsonSerializer.SerializeToElement(Checkpoint());
                await Send(clients[clientIndex],opcode,body);await Send(clients[clientIndex],637,[]);
                bool selected=opcode!=7;var own=await ReadBarrier(clients[clientIndex],selected);
                int other=1-clientIndex;var shared=new List<byte[]>();
                if(cut?.Attempted!=null&&!recipientClosed){
                    using var timeout=new CancellationTokenSource(TimeSpan.FromSeconds(20));
                    while(true){try{shared.Add(await Wire.ReadServerFrameAsync(clients[other].GetStream(),timeout.Token));}catch(EndOfStreamException){break;}catch(IOException){break;}}
                    await handlers[other].WaitAsync(TimeSpan.FromSeconds(20));
                    recipientClosed=true;
                }else if(!recipientClosed){await Send(clients[other],637,[]);bool otherSelected=online.Values.Any(s=>s.Peer==other+1);shared=await ReadBarrier(clients[other],otherSelected);Quiet(clients[other]);}
                Quiet(clients[clientIndex]);
                var frames=new[]{clientIndex==0?own:shared,clientIndex==1?own:shared};
                var after=JsonSerializer.SerializeToElement(Checkpoint());var viewAfter=JsonSerializer.SerializeToElement(new[]{View(0),View(1),View(2)});
                steps.Add(new{Name=name,Client=clientIndex,Opcode=opcode,Body=body,NowMillis=now,Before=before,CommandBefore=commandBefore,After=after,ViewsBefore=viewBefore,ViewsAfter=viewAfter,Frames=frames});
                if(entropy==null&&opcode==4){var world=JsonNode.Parse(after.GetRawText())!;var campaign=JsonNode.Parse(world["Globals"]!["AdventureAccounts"]![owner]!["AradState"]!.GetValue<string>())!["Campaign"]!;entropy=new JsonObject{["LimitRegion"]=campaign["LimitRegion"]!.DeepClone(),["DailyAttributes"]=campaign["DailyAttributes"]!.DeepClone(),["Formation"]=campaign["Formation"]!.DeepClone()};}
            }
            await Step("enter-origin",0,4,[0,0]);await Step("enter-recipient",1,4,[1,0]);
            if(sendFault is {} failureOpcode){
                if(failureOpcode is not (1331 or 1878 or 2 or 1337)||progressOnly!=(failureOpcode==1337))throw new InvalidOperationException("Explicit original peer fault required");
                failedRecipient=online.Values.Single(s=>s.Selected?.Slot==1);cut=new PeerWriteCut(failedRecipient.Stream!,failureOpcode,()=>JsonSerializer.SerializeToElement(SessionView(failedRecipient)));failedRecipient.Stream=cut;
            }
            if(dungeonRecipient){
                var gate=new byte[10];BitConverter.GetBytes(38u).CopyTo(gate,0);gate[4]=2;BitConverter.GetBytes((ushort)300).CopyTo(gate,5);BitConverter.GetBytes((ushort)250).CopyTo(gate,7);gate[9]=5;
                await Step("recipient-walk-to-original-gate",1,36,gate);
                byte[] entry=[3,0,0,0,0,255,3];
                await Step("recipient-enter-ordinary-three",1,16,entry);
                await Step("recipient-load-real-room",1,37,[]);
                if(!online.Values.Any(s=>s.Selected?.Id==rows[1].Id&&s.Phase=="Dungeon"&&s.DungeonId==3&&s.MapId!=0))throw new InvalidOperationException("Original recipient dungeon path required");
            }
            void ExternalEquipment(){var row=store.FindCharacter(rows[1].Id)!;var root=JsonNode.Parse(row.StateJson)!.AsObject();root["equipment"]=new JsonArray();root["unknown_external_peer"]=true;if(commit.Invoke(store,[row,root.ToJsonString(),row.Level]) is not CharRow)throw new InvalidOperationException("Original external actor change failed");}
            await Step(progressOnly?"capsule-shares-only-progress-at-cap":"capsule-shares-level-using-old-recipient",0,44,Body(),ExternalEquipment);
            await Step("repeat-origin-no-double-share",0,44,Body());
            if(sendFault!=null){
                if(cut?.Attempted==null||cut.Failures!=1||!recipientClosed||failedRecipient?.TransportFailed!=true)throw new InvalidOperationException("Original peer failure was not observed exactly once");
            }else{
            await Step("recipient-deselect",1,7,[]);await Step("origin-deselect",0,7,[]);await Step("origin-next-role",0,4,[2,0]);
            await Step("retired-recipient-receives-nothing",0,44,Body());
            await Step("recipient-reselect",1,4,[1,0]);
            if(steps.Count!=(dungeonRecipient?12:9))throw new InvalidOperationException("Original peer cycle changed");
            var grant=JsonSerializer.SerializeToElement(steps[dungeonRecipient?5:2]);var otherFrames=grant.GetProperty("Frames")[1].EnumerateArray().Select(frame=>Convert.FromBase64String(frame.GetString()!)).ToArray();
            if(progressOnly){if(otherFrames.Length!=1||BitConverter.ToUInt16(otherFrames[0],1)!=1337)throw new InvalidOperationException("Original capped team must share only progress");}
            else if(!otherFrames.Any(frame=>BitConverter.ToUInt16(frame,1)==1878)||!otherFrames.Any(frame=>BitConverter.ToUInt16(frame,1)==2&&frame[16]==1))throw new InvalidOperationException("Original peer skill and actor refresh absent");
            }
        }finally{foreach(var client in clients)client.Dispose();cancel.Cancel();listener.Stop();await Task.WhenAll(handlers).WaitAsync(TimeSpan.FromSeconds(20));}
        File.WriteAllBytes(output,JsonSerializer.SerializeToUtf8Bytes(new{Schema=1,SourceCommit="fd72e69992bcdf9cf46257469944832420df8a28",Owner=owner,Initial=initial,Connections=connections,EntryEntropy=entropy,Steps=steps,AfterClose=Checkpoint(),RecipientDungeon=dungeonRecipient,ProgressOnly=progressOnly,SendFault=sendFault,FaultFrame=cut?.Attempted,FaultView=cut?.AtAttempt,RetiredView=failedRecipient==null?null:SessionView(failedRecipient),SourceTransport="GameServer.HandleAsync actual loopback TCP"}));
        Console.WriteLine(sendFault!=null?$"CSHARP_GOLDEN_CAPSULE_PEER_SEND_PASS connections=2 commands=4 opcode={sendFault} retired=true originAlive=true":progressOnly?"CSHARP_GOLDEN_CAPSULE_PROGRESS_PEERS_PASS connections=2 commands=9 actualSocket=true only1337=true retired=true":dungeonRecipient?"CSHARP_GOLDEN_CAPSULE_DUNGEON_PEERS_PASS connections=2 commands=12 actualSocket=true staleActor=true retired=true":"CSHARP_GOLDEN_CAPSULE_PEERS_PASS connections=2 commands=9 actualSocket=true staleActor=true retired=true");
    }
}
