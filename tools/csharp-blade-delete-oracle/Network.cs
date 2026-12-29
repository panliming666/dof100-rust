using FreshRoot;
using MySqlConnector;
using System.Net;
using System.Net.Sockets;
using System.Reflection;
using System.Text;
using System.Text.Json;
using System.Text.Json.Nodes;

internal static class NativeBladeDeleteNetwork
{
    const BindingFlags Private=BindingFlags.Instance|BindingFlags.NonPublic;
    internal static async Task Read(string output,bool conversionFailure=false,bool deleteFailure=false,bool registeredClosed=false)
    {
        if(Environment.Version.Major!=10||Environment.GetEnvironmentVariable("SOURCE_COMMIT")!="fd72e69992bcdf9cf46257469944832420df8a28")throw new InvalidDataException("Explicit original fd72 source required");
        Encoding.RegisterProvider(CodePagesEncodingProvider.Instance);
        string Required(string name)=>Environment.GetEnvironmentVariable(name)??throw new InvalidDataException("Explicit isolated deletion environment required");
        bool Hex(string value,string prefix,int length)=>value.StartsWith(prefix,StringComparison.Ordinal)&&value.Length==prefix.Length+length&&value[prefix.Length..].All(char.IsAsciiHexDigitLower);
        string account=Required("RUST_GOLDEN_CAPSULE_ACCOUNT"),owner=account+"_delete",user=Required("RUST_GOLDEN_CAPSULE_SQL_USER"),password=Required("RUST_GOLDEN_CAPSULE_LOGIN_PASSWORD"),mac=Required("RUST_GOLDEN_CAPSULE_MAC"),connection=Required("CN100_MYSQL_CONNECTION");
        var options=new MySqlConnectionStringBuilder(connection);
        if(options.Server!="127.0.0.1"||options.Port!=33360||options.UserID!=user||!Hex(user,"cn100_audit_",12)||!Hex(account,"goldenfd72_",8)||!Hex(password,"",48)||!Hex(options.Password,"",48)||!Hex(mac,"",12)||!options.Database.StartsWith("dnf100_golden_source_",StringComparison.Ordinal)||!options.Database["dnf100_golden_source_".Length..].All(char.IsAsciiDigit))throw new InvalidDataException("Dedicated deletion schema required");
        string folder=Path.GetDirectoryName(output)!;string clientFolder=Path.Combine(folder,"isolated-factory-client");Directory.CreateDirectory(clientFolder);SoloLogin.ConfigureRemoteClientDirectory(clientFolder);
        if(ModCatalog.Data.Kinds.Count!=0||ModCatalog.Data.Binding.Count!=0)throw new InvalidDataException("Original factory profile required");
        var config=new AppConfig();CharStore.InitializeMySql(config);var log=new FileLog(Path.Combine(folder,"source-log"));var store=new CharStore(config,log,Path.Combine(folder,"source-world"));
        if(store.Counts()!=(0,0)||!store.CreateAccount(owner,password)||!store.CreateAccount(owner+"_foreign",password))throw new InvalidOperationException("Fresh deletion accounts required");
        var commit=typeof(CharStore).GetMethod("CommitCharacterState",Private,null,[typeof(CharRow),typeof(string),typeof(int)],null)!;
        var growth=typeof(CharStore).GetMethod("WithExpAndLevel",BindingFlags.Static|BindingFlags.NonPublic)!;
        var total=typeof(CharStore).GetMethod("TotalExpForLevel",BindingFlags.Static|BindingFlags.Public|BindingFlags.NonPublic)!;
        var inputs=new (string Name,string? Blade,int Header,int Physical,bool Pool,bool BadJob,bool Allowed)[]{
            ("ordinary",null,1,1,false,false,true),
            ("blade-null","null",1,1,true,false,true),
            ("blade-array","[]",1,1,false,false,true),
            ("blade-number","1",1,1,false,false,true),
            ("blade-text","\"legacy\"",1,1,false,false,true),
            ("blade-empty","{}",1,1,false,false,false),
            ("converted-true","{\"converted\":true}",1,1,true,false,true),
            ("converted-false","{\"converted\":false}",99,99,false,false,false),
            ("converted-text","{\"converted\":\"true\"}",99,99,false,false,false),
            ("converted-case","{\"Converted\":true}",99,99,false,false,false),
            ("unconverted-cap","{}",100,100,true,false,true),
            ("converted-cap","{\"converted\":true}",100,100,false,false,true),
            ("physical-under-cap","{}",100,99,false,false,false),
            ("header-under-cap","{}",99,100,false,false,false),
            ("physical-job-fallback","{}",100,100,false,true,false),
            ("legacy-unknown","{\"v\":1,\"trainLevel\":42,\"keep+\":\"旧<&\"}",95,95,false,false,false),
        };
        if(conversionFailure)inputs=[inputs[12],inputs[10]];
        else if(deleteFailure)inputs=[inputs[11]];
        else if(registeredClosed)inputs=[inputs[0]];
        var targets=new List<CharRow>();int variant=0;
        foreach(var input in inputs){
            Console.WriteLine("BLADE_DELETE_SEED_CASE "+input.Name);
            var row=store.CreateCharacter(owner,"Blade"+variant.ToString("D2"),0,variant,0)??throw new InvalidOperationException("Unique deletion role required");
            var root=JsonNode.Parse((string)growth.Invoke(null,[row.StateJson,total.Invoke(null,[input.Physical])!,input.Physical])!)!.AsObject();
            root["tutorial_finished"]=true;root["unknown_delete_state"]=new JsonObject{["keep+"]=new JsonArray("保留<&",7,true)};
            if(input.Blade!=null)root["blade_song"]=JsonNode.Parse(input.Blade);
            // CreateCharacter may already return the current positive owner
            // pool. Preserve that legitimate projection instead of adding a
            // second fixed row to an existing canonical cell.
            if(input.Pool&&!root["inventory"]!.AsArray().Any(v=>v is JsonArray a&&a[0]?.GetValue<int>()==363))root["inventory"]!.AsArray().Add(new JsonArray(363,3033,23));
            if(input.BadJob)root["job"]="old";
            targets.Add((CharRow?)commit.Invoke(store,[row,root.ToJsonString(),input.Header])??throw new InvalidOperationException("Original deletion input rejected"));variant++;
        }
        var foreign=store.CreateCharacter(owner+"_foreign","ForeignDel",0,0,0)??throw new InvalidOperationException("Foreign deletion sentinel required");
        using var sql=new MySqlConnection(connection);sql.Open();
        object Checkpoint(){
            JsonArray Rows(string table){using var q=new MySqlCommand("SELECT snapshot_json FROM "+table+" ORDER BY ordinal_value",sql);using var r=q.ExecuteReader();var values=new JsonArray();while(r.Read())values.Add(JsonNode.Parse(r.GetString(0)));return values;}
            long revision;JsonNode globals;using(var q=new MySqlCommand("SELECT revision,globals_json FROM cn100_world WHERE singleton=1",sql))using(var r=q.ExecuteReader()){r.Read();revision=r.GetInt64(0);globals=JsonNode.Parse(r.GetString(1))!;}
            var docs=new JsonArray();using(var q=new MySqlCommand("SELECT document_key,revision,payload FROM cn100_documents ORDER BY document_key",sql))using(var r=q.ExecuteReader())while(r.Read())docs.Add(new JsonObject{["Key"]=r.GetString(0),["Revision"]=r.GetInt64(1),["Payload"]=JsonNode.Parse(r.GetString(2))});
            return new{Revision=revision,Globals=globals,Accounts=Rows("cn100_accounts"),Rows=Rows("cn100_characters"),Documents=docs};
        }
        var initial=JsonSerializer.SerializeToElement(Checkpoint());var pending=new AuthPending();var auth=new AuthHttpHost(store,log,pending);var game=new GameServer(config,store,log,pending);
        if(conversionFailure){
            using(var q=new MySqlCommand("CREATE TABLE blade_delete_save_audit(n INT NOT NULL) ENGINE=MEMORY",sql))q.ExecuteNonQuery();
            using(var q=new MySqlCommand("INSERT INTO blade_delete_save_audit VALUES(0)",sql))q.ExecuteNonQuery();
            using(var q=new MySqlCommand("CREATE TRIGGER blade_delete_save_guard BEFORE UPDATE ON cn100_characters FOR EACH ROW BEGIN IF OLD.character_id="+targets[0].Id+" THEN UPDATE blade_delete_save_audit SET n=n+1;SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='isolated conversion';END IF;END",sql))q.ExecuteNonQuery();
        }
        long loginAt=DateTimeOffset.UtcNow.ToUnixTimeMilliseconds();var login=((int,object))typeof(AuthHttpHost).GetMethod("Login",Private)!.Invoke(auth,[JsonSerializer.SerializeToUtf8Bytes(new{account=owner,password,mac}),null])!;
        if(login.Item1!=200)throw new InvalidOperationException("Original deletion HTTP login failed");var afterLogin=JsonSerializer.SerializeToElement(Checkpoint());
        async Task Send(TcpClient client,ushort opcode,byte[] body){var frame=new byte[13+body.Length];frame[0]=1;BitConverter.GetBytes(opcode).CopyTo(frame,1);BitConverter.GetBytes((uint)frame.Length).CopyTo(frame,3);body.CopyTo(frame,13);BitConverter.GetBytes(Wire.Checksum(frame.AsSpan(11))).CopyTo(frame,7);await client.GetStream().WriteAsync(frame);}
        async Task<List<byte[]>> Barrier(TcpClient client){using var timeout=new CancellationTokenSource(TimeSpan.FromSeconds(20));var frames=new List<byte[]>();while(true){var frame=await Wire.ReadServerFrameAsync(client.GetStream(),timeout.Token);if(frame[0]==1&&BitConverter.ToUInt16(frame,1)==637){if(!frame.AsSpan(16).SequenceEqual(new byte[]{1,0}))throw new InvalidOperationException("Original roster barrier changed");break;}frames.Add(frame);}return frames;}
        object? preparation=null;
        if(registeredClosed){
            // Obtain the binding from the actual authenticated C681 route,
            // then use the original operator switch to close the activity.
            // No enrollment/history flag is manufactured in the fixture.
            var proofBefore=JsonSerializer.SerializeToElement(Checkpoint());
            string prepMac=((Convert.ToUInt64(mac,16)+2)&0xffffffffffffUL).ToString("x12");
            var prepLogin=((int,object))typeof(AuthHttpHost).GetMethod("Login",Private)!.Invoke(auth,[JsonSerializer.SerializeToUtf8Bytes(new{account=owner,password,mac=prepMac}),null])!;
            if(prepLogin.Item1!=200)throw new InvalidOperationException("Original registration preparation login failed");
            var prepListener=new TcpListener(IPAddress.Loopback,0);prepListener.Start();using var prepCancel=new CancellationTokenSource();using var prepClient=new TcpClient{NoDelay=true};
            await prepClient.ConnectAsync((IPEndPoint)prepListener.LocalEndpoint);var prepAccepted=await prepListener.AcceptTcpClientAsync();var prepHandler=(Task)typeof(GameServer).GetMethod("HandleAsync",Private)!.Invoke(game,[prepAccepted,prepCancel.Token])!;
            try{
                using var wait=new CancellationTokenSource(TimeSpan.FromSeconds(20));await Wire.ReadServerFrameAsync(prepClient.GetStream(),wait.Token);
                await Send(prepClient,585,new byte[8].Concat(Encoding.ASCII.GetBytes(prepMac)).ToArray());await Send(prepClient,8,[]);await Send(prepClient,637,[]);await Barrier(prepClient);
                var activity=game.Activities.Read();game.Activities.Update(activity.Revision,true,activity.Events.Select(e=>e with{Enabled=e.Id==2107}).ToArray());
                var enrollment=new uint[]{368,1,0,0}.SelectMany(BitConverter.GetBytes).ToArray();
                await Send(prepClient,681,enrollment);await Send(prepClient,637,[]);var enrollmentFrames=await Barrier(prepClient);
                var enrollmentAck=enrollmentFrames.Single(frame=>frame[0]==1&&BitConverter.ToUInt16(frame,1)==681);
                var bound=store.GetBladeSong(owner,targets[0].Id);
                if(enrollmentAck[16]!=1||bound.CharId!=targets[0].Id)throw new InvalidOperationException("Actual original C681 enrollment required");
                var enrolled=JsonSerializer.SerializeToElement(Checkpoint());
                if(enrolled.GetProperty("Revision").GetInt64()!=proofBefore.GetProperty("Revision").GetInt64()+1)throw new InvalidOperationException("Original enrollment must save exactly once");
                var target=targets[0];var text=Encoding.GetEncoding(54936).GetBytes(target.Name);var deletion=BitConverter.GetBytes((ushort)target.Id).Concat(BitConverter.GetBytes(text.Length)).Concat(text).ToArray();
                await Send(prepClient,6,deletion);await Send(prepClient,637,[]);var openFrames=await Barrier(prepClient);
                var refused=openFrames.Single(frame=>frame[0]==1&&BitConverter.ToUInt16(frame,1)==6);
                if(!refused.AsSpan(16).SequenceEqual(new byte[]{0,20,0})||JsonSerializer.SerializeToElement(Checkpoint()).GetRawText()!=enrolled.GetRawText())throw new InvalidOperationException("Original open activity must retain registered role");
                activity=game.Activities.Read();game.Activities.Update(activity.Revision,false,activity.Events);
                preparation=new{EnrollmentAcknowledged=true,OpenDeleteRejected=true,EnrollmentOpcode=681,EnrollmentBody=enrollment,EnrollmentFrames=enrollmentFrames,OpenDeleteFrames=openFrames,Before=proofBefore,Enrolled=enrolled,ClosedMaster=game.Activities.Read().MasterEnabled};
            }finally{prepClient.Dispose();prepCancel.Cancel();prepListener.Stop();await prepHandler.WaitAsync(TimeSpan.FromSeconds(20));}
            // A fresh original host has the same peer numbering and closed
            // operator profile as the Native acceptance connection.
            game=new GameServer(config,store,log,pending);initial=JsonSerializer.SerializeToElement(Checkpoint());loginAt=DateTimeOffset.UtcNow.ToUnixTimeMilliseconds();
            login=((int,object))typeof(AuthHttpHost).GetMethod("Login",Private)!.Invoke(auth,[JsonSerializer.SerializeToUtf8Bytes(new{account=owner,password,mac}),null])!;
            if(login.Item1!=200)throw new InvalidOperationException("Original closed-activity login failed");afterLogin=JsonSerializer.SerializeToElement(Checkpoint());
        }
        var listener=new TcpListener(IPAddress.Loopback,0);listener.Start();using var cancel=new CancellationTokenSource();var client=new TcpClient{NoDelay=true};await client.ConnectAsync((IPEndPoint)listener.LocalEndpoint);var accepted=await listener.AcceptTcpClientAsync();var handler=(Task)typeof(GameServer).GetMethod("HandleAsync",Private)!.Invoke(game,[accepted,cancel.Token])!;
        var steps=new List<object>();object? setup=null;object? reconnect=null;
        try{
            using var timeout=new CancellationTokenSource(TimeSpan.FromSeconds(20));var welcome=await Wire.ReadServerFrameAsync(client.GetStream(),timeout.Token);
            await Send(client,585,new byte[8].Concat(Encoding.ASCII.GetBytes(mac)).ToArray());long rosterAt=DateTimeOffset.UtcNow.ToUnixTimeMilliseconds();await Send(client,8,[]);await Send(client,637,[]);var frames=await Barrier(client);
            int failureHits=0;if(conversionFailure){
                using(var q=new MySqlCommand("SELECT n FROM blade_delete_save_audit",sql))failureHits=Convert.ToInt32(q.ExecuteScalar());
                if(failureHits!=1)throw new InvalidOperationException("Original conversion must attempt and reject exactly once");
                using(var q=new MySqlCommand("DROP TRIGGER blade_delete_save_guard",sql))q.ExecuteNonQuery();using(var q=new MySqlCommand("DROP TABLE blade_delete_save_audit",sql))q.ExecuteNonQuery();
                if(BladeSongRestrictions.Parse(store.FindCharacter(targets[0].Id)!).Converted||!BladeSongRestrictions.Parse(store.FindCharacter(targets[1].Id)!).Converted)throw new InvalidOperationException("Original rejected conversion must continue to next role");
            }
            setup=new{NowMillis=loginAt,RosterMillis=rosterAt,AfterMillis=DateTimeOffset.UtcNow.ToUnixTimeMilliseconds(),Mac=mac,AfterLogin=afterLogin,After=JsonSerializer.SerializeToElement(Checkpoint()),Welcome=welcome,Frames=frames,ConversionFailureHits=failureHits};
            async Task Step(string name,CharRow row,bool permitted,Action? external=null,int rosterConversions=0){
                Console.WriteLine("BLADE_DELETE_TCP_CASE "+name);var before=JsonSerializer.SerializeToElement(Checkpoint());long now=DateTimeOffset.UtcNow.ToUnixTimeMilliseconds();external?.Invoke();var commandBefore=JsonSerializer.SerializeToElement(Checkpoint());
                byte[] nameBytes=Encoding.GetEncoding(54936).GetBytes(row.Name);byte[] body=BitConverter.GetBytes((ushort)row.Id).Concat(BitConverter.GetBytes(nameBytes.Length)).Concat(nameBytes).ToArray();
                await Send(client,6,body);await Send(client,637,[]);var replies=await Barrier(client);var after=JsonSerializer.SerializeToElement(Checkpoint());var ack=replies.Single(f=>f[0]==1&&BitConverter.ToUInt16(f,1)==6);
                byte[] expected=permitted?new byte[]{1}.Concat(BitConverter.GetBytes((ushort)row.Id)).ToArray():new byte[]{0,20,0};
                if(!ack.AsSpan(16).SequenceEqual(expected))throw new InvalidOperationException("Original deletion qualification changed");
                if(after.GetProperty("Revision").GetInt64()!=commandBefore.GetProperty("Revision").GetInt64()+(permitted?1:0)+rosterConversions)throw new InvalidOperationException("Original deletion commit count changed");
                steps.Add(new{Name=name,NowMillis=now,AfterMillis=DateTimeOffset.UtcNow.ToUnixTimeMilliseconds(),Body=body,Allowed=permitted,Before=before,CommandBefore=commandBefore,After=after,Frames=replies,Id=row.Id,RosterConversions=rosterConversions});
            }
            void RestoreUnconverted(CharRow original){
                var row=store.FindCharacter(original.Id)!;var root=JsonNode.Parse(row.StateJson)!.AsObject();var blade=root["blade_song"]!.AsObject();blade["converted"]=false;blade.Remove("converted_reason");blade.Remove("converted_at");
                if(commit.Invoke(store,[row,root.ToJsonString(),row.Level]) is not CharRow)throw new InvalidOperationException("Original negative physical-level setup rejected");
            }
            if(deleteFailure){
                var row=targets[0];var before=JsonSerializer.SerializeToElement(Checkpoint());long now=DateTimeOffset.UtcNow.ToUnixTimeMilliseconds();
                using(var q=new MySqlCommand("CREATE TRIGGER blade_delete_world_guard BEFORE UPDATE ON cn100_world FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='isolated delete rollback'",sql))q.ExecuteNonQuery();
                byte[] nameBytes=Encoding.GetEncoding(54936).GetBytes(row.Name);byte[] body=BitConverter.GetBytes((ushort)row.Id).Concat(BitConverter.GetBytes(nameBytes.Length)).Concat(nameBytes).ToArray();
                Console.WriteLine("BLADE_DELETE_TCP_CASE delete-save-world-close");await Send(client,6,body);
                var prefix=new List<byte[]>();using(var stop=new CancellationTokenSource(TimeSpan.FromSeconds(20))){
                    while(true){try{prefix.Add(await Wire.ReadServerFrameAsync(client.GetStream(),stop.Token));}catch(EndOfStreamException){break;}catch(IOException){break;}}
                }
                await handler.WaitAsync(TimeSpan.FromSeconds(20));
                if(prefix.Count!=0)throw new InvalidOperationException("Original delete SQL failure emitted an unexpected prefix");
                var after=JsonSerializer.SerializeToElement(Checkpoint());
                if(before.GetRawText()!=after.GetRawText())throw new InvalidOperationException("Original failed delete must roll back complete physical world");
                steps.Add(new{Name="delete-save-world-close",NowMillis=now,AfterMillis=DateTimeOffset.UtcNow.ToUnixTimeMilliseconds(),Body=body,Allowed=false,Before=before,CommandBefore=before,After=after,Frames=prefix,Id=row.Id,RosterConversions=0,Closed=true});
                using(var q=new MySqlCommand("DROP TRIGGER blade_delete_world_guard",sql))q.ExecuteNonQuery();
                client.Dispose();string secondMac=(Convert.ToUInt64(mac,16)+1).ToString("x12");long secondAt=DateTimeOffset.UtcNow.ToUnixTimeMilliseconds();var reconnectBefore=JsonSerializer.SerializeToElement(Checkpoint());
                var secondLogin=((int,object))typeof(AuthHttpHost).GetMethod("Login",Private)!.Invoke(auth,[JsonSerializer.SerializeToUtf8Bytes(new{account=owner,password,mac=secondMac}),null])!;
                if(secondLogin.Item1!=200)throw new InvalidOperationException("Original delete reconnect login failed");var reconnectLogin=JsonSerializer.SerializeToElement(Checkpoint());
                client=new TcpClient{NoDelay=true};await client.ConnectAsync((IPEndPoint)listener.LocalEndpoint);accepted=await listener.AcceptTcpClientAsync();handler=(Task)typeof(GameServer).GetMethod("HandleAsync",Private)!.Invoke(game,[accepted,cancel.Token])!;
                using var secondTimeout=new CancellationTokenSource(TimeSpan.FromSeconds(20));var secondWelcome=await Wire.ReadServerFrameAsync(client.GetStream(),secondTimeout.Token);
                await Send(client,585,new byte[8].Concat(Encoding.ASCII.GetBytes(secondMac)).ToArray());await Send(client,8,[]);await Send(client,637,[]);var secondFrames=await Barrier(client);
                reconnect=new{Before=reconnectBefore,AfterLogin=reconnectLogin,After=JsonSerializer.SerializeToElement(Checkpoint()),NowMillis=secondAt,Mac=secondMac,Welcome=secondWelcome,Frames=secondFrames};
                await Step("delete-after-reconnect",row,true);
            }else{
            for(int i=0;i<inputs.Length;i++){
                bool restore=inputs[i].Name is "physical-under-cap" or "physical-job-fallback";
                await Step(inputs[i].Name,targets[i],inputs[i].Allowed,restore&&!conversionFailure?()=>RestoreUnconverted(targets[i]):null,restore?1:0);
                // The failed C6 still runs the original independent roster
                // conversion. The next identical identity is then eligible.
                await Step(inputs[i].Name+"-repeat",targets[i],restore);
            }
            await Step("foreign-identity",foreign,false);
            }
        }finally{client.Dispose();cancel.Cancel();listener.Stop();await handler.WaitAsync(TimeSpan.FromSeconds(20));}
        File.WriteAllBytes(output,JsonSerializer.SerializeToUtf8Bytes(new{Schema=1,SourceCommit="fd72e69992bcdf9cf46257469944832420df8a28",Owner=owner,Initial=initial,Setup=setup,Steps=steps,AfterClose=Checkpoint(),SourceTransport="GameServer.HandleAsync actual loopback TCP",Activity="factory-master-off",AccountGrowthRegistration=registeredClosed?"original-enrolled-then-master-off":"absent",ConversionFailure=conversionFailure,ConversionFailureId=conversionFailure?targets[0].Id:0,DeleteFailure=deleteFailure,Reconnect=reconnect,RegisteredClosed=registeredClosed,Preparation=preparation}));
        Console.WriteLine(registeredClosed?"CSHARP_BLADE_DELETE_REGISTERED_OFF_PASS commands=3 enrollment=actual681 openBlocked=true closedSaved=1":deleteFailure?"CSHARP_BLADE_DELETE_STORAGE_PASS commands=2 rollback=true noAck=true reconnect=true saved=1":conversionFailure?"CSHARP_BLADE_DELETE_SAVE_FAILURE_PASS variants=2 commands=5 saved=2 conversions=2 faultHits=1 independent=true":"CSHARP_BLADE_DELETE_NETWORK_PASS variants=16 commands=33 saved=10 conversions=5 identity=true activity=factory-off");
    }
}
