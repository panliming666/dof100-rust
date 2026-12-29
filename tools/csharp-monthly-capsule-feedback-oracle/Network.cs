using FreshRoot;
using MySqlConnector;
using System.Reflection;
using System.Text;
using System.Text.Json;
using System.Text.Json.Nodes;

internal static class NativeMonthlyCapsuleFeedbackNetwork
{
    const BindingFlags Private=BindingFlags.Instance|BindingFlags.NonPublic;
    internal static async Task Read(string output)
    {
        string Required(string name)=>Environment.GetEnvironmentVariable(name)??throw new InvalidDataException("Explicit capsule feedback network environment required");
        bool Hex(string value,string prefix,int length)=>value.StartsWith(prefix,StringComparison.Ordinal)&&value.Length==prefix.Length+length&&value[prefix.Length..].All(char.IsAsciiHexDigitLower);
        string owner=Required("RUST_CAPSULE_FEEDBACK_ACCOUNT")+"_tcp",user=Required("RUST_CAPSULE_FEEDBACK_SQL_USER"),password=Required("RUST_CAPSULE_FEEDBACK_LOGIN_PASSWORD"),mac=Required("RUST_CAPSULE_FEEDBACK_MAC"),connection=Required("CN100_MYSQL_CONNECTION");
        var options=new MySqlConnectionStringBuilder(connection);
        if(Required("SOURCE_COMMIT")!="fd72e69992bcdf9cf46257469944832420df8a28"||options.Server!="127.0.0.1"||options.Port!=33360||options.UserID!=user||!Hex(user,"cn100_audit_",12)||!Hex(owner[..^4],"capsulefb_",8)||!Hex(password,"",48)||!Hex(options.Password,"",48)||!Hex(mac,"",12)||!options.Database.StartsWith("dnf100_capsulefb_source_",StringComparison.Ordinal)||!options.Database["dnf100_capsulefb_source_".Length..].All(char.IsAsciiDigit))throw new InvalidDataException("Dedicated capsule feedback schema required");
        string folder=Path.GetDirectoryName(output)!;string client=Path.Combine(folder,"isolated-factory-client");Directory.CreateDirectory(client);SoloLogin.ConfigureRemoteClientDirectory(client);
        if(ModCatalog.Data.Kinds.Count!=0||ModCatalog.Data.Binding.Count!=0)throw new InvalidDataException("Original factory profile required");
        var config=new AppConfig();CharStore.InitializeMySql(config);var log=new FileLog(Path.Combine(folder,"source-log"));var store=new CharStore(config,log,Path.Combine(folder,"source-world"));
        if(store.Counts()!=(0,0)||!store.CreateAccount(owner,password))throw new InvalidOperationException("Fresh isolated account required");
        var main=store.CreateCharacter(owner,"胶囊网络",0,0,0)??throw new InvalidOperationException("Original main required");
        var sibling=store.CreateCharacter(owner,"胶囊网副",0,1,0)??throw new InvalidOperationException("Original sibling required");
        var expired=store.CreateCharacter(owner,"胶囊过期",0,2,0)??throw new InvalidOperationException("Original expired control required");
        var commit=typeof(CharStore).GetMethod("CommitCharacterState",Private,null,[typeof(CharRow),typeof(string),typeof(int)],null)!;
        foreach(var row in new[]{main,sibling,expired}){
            var state=JsonNode.Parse(row.StateJson)!.AsObject();state["tutorial_finished"]=true;state["exp"]=0;state["gold"]=1234;
            state["inventory"]=new JsonArray(new JsonArray(65,490710140,3),new JsonArray(70,6002,4),new JsonArray(363,3033,23));
            state["unknown_capsule_state"]=new JsonObject{["keep+"]=new JsonArray("保留<&",7,true)};
            foreach(string key in new[]{"equipment_lock","inventory_locks","sort_lock","cash_item_inventory_month","skill_switch_cn"})state.Remove(key);
            if(row.Id==sibling.Id)state["equipment_lock"]=new JsonObject{["65"]=false};
            if(row.Id==expired.Id)state["cash_item_inventory_month"]="200001";
            if(commit.Invoke(store,[store.FindCharacter(row.Id)!,state.ToJsonString(),row.Id==main.Id?86:85]) is not CharRow)throw new InvalidOperationException("Original capsule fixture commit rejected");
        }
        using var sql=new MySqlConnection(connection);sql.Open();
        object Checkpoint(){
            JsonArray Rows(string table){using var q=new MySqlCommand("SELECT snapshot_json FROM "+table+" ORDER BY ordinal_value",sql);using var r=q.ExecuteReader();var result=new JsonArray();while(r.Read())result.Add(JsonNode.Parse(r.GetString(0)));return result;}
            long revision;JsonNode globals;using(var q=new MySqlCommand("SELECT revision,globals_json FROM cn100_world WHERE singleton=1",sql))using(var r=q.ExecuteReader()){r.Read();revision=r.GetInt64(0);globals=JsonNode.Parse(r.GetString(1))!;}
            var documents=new JsonArray();using(var q=new MySqlCommand("SELECT document_key,revision,payload FROM cn100_documents ORDER BY document_key",sql))using(var r=q.ExecuteReader())while(r.Read())documents.Add(new JsonObject{["Key"]=r.GetString(0),["Revision"]=r.GetInt64(1),["Payload"]=JsonNode.Parse(r.GetString(2))});
            return new{Revision=revision,Globals=globals,Accounts=Rows("cn100_accounts"),Rows=Rows("cn100_characters"),Documents=documents};
        }
        var fixedProperty=typeof(CharRow).GetProperty("FixedMaterialRevision",Private|BindingFlags.Public)!;
        object[] Cache(GameSession session)=>session.Roster.Select(row=>(object)new{Row=JsonSerializer.SerializeToElement(row),FixedRevision=fixedProperty.GetValue(row)}).ToArray();
        var pending=new AuthPending();var auth=new AuthHttpHost(store,log,pending);long initialNow=DateTimeOffset.UtcNow.ToUnixTimeMilliseconds();var initial=Checkpoint();
        var login=((int,object))typeof(AuthHttpHost).GetMethod("Login",Private)!.Invoke(auth,[JsonSerializer.SerializeToUtf8Bytes(new{account=owner,password,mac}),null])!;
        if(login.Item1!=200||!JsonSerializer.SerializeToElement(login.Item2).GetProperty("ok").GetBoolean())throw new InvalidOperationException("Original HTTP login failed");
        var game=new GameServer(config,store,log,pending);using var stream=new MemoryStream();var session=new GameSession{Stream=stream,GamePort=10019,Perks=SoloPerks.Legacy,IsLoopback=true};
        var dispatch=typeof(GameServer).GetMethod("DispatchAsync",Private)!;
        async Task<byte[][]> Call(ushort opcode,byte[] body){stream.SetLength(0);stream.Position=0;await(Task)dispatch.Invoke(game,[stream,session,"capsule-feedback-network-source",opcode,body])!;stream.Position=0;var frames=new List<byte[]>();while(stream.Position<stream.Length)frames.Add(await Wire.ReadServerFrameAsync(stream,CancellationToken.None));return frames.ToArray();}
        async Task Barrier(bool selected){var before=JsonSerializer.SerializeToNode(Checkpoint());var frames=await Call(637,[]);if(frames.Length!=1||frames[0][0]!=1||BitConverter.ToUInt16(frames[0],1)!=637||!frames[0].AsSpan(16).SequenceEqual(selected?new byte[]{0,1,0}:new byte[]{1,0})||!JsonNode.DeepEquals(before,JsonSerializer.SerializeToNode(Checkpoint())))throw new InvalidOperationException("Original read-only C637 barrier changed");}
        var counter=typeof(GameServer).GetField("_peerCounter",Private)!;int peer=(int)counter.GetValue(game)!+1;counter.SetValue(game,peer);session.Peer=peer;
        var channel=typeof(GameServer).GetMethod("LoginChannelType",BindingFlags.Instance|BindingFlags.Static|BindingFlags.NonPublic)!;
        var greeting=(byte[])typeof(Packets).GetMethod("LoginBody",BindingFlags.Static|BindingFlags.Public)!.Invoke(null,[peer,config.PublicAddress,config.RelayPort,channel.Invoke(channel.IsStatic?null:game,[session])])!;
        await(Task)typeof(GameServer).GetMethod("SendAsync",Private)!.Invoke(game,[stream,session,(byte)1,(ushort)1,greeting,"login54-connect",false])!;
        var confirmation=await Call(585,new byte[8].Concat(Encoding.ASCII.GetBytes(mac)).ToArray());if(!session.Authed)throw new InvalidOperationException("Original C585 rejected");
        var rosterFrames=await Call(8,[]);await Barrier(false);var afterRoster=Checkpoint();var cases=new List<object>();int uses=0,feedbacks=0,frameCount=0;
        byte[] Body(ushort slot=65,uint code=490710140,bool compact=false){var body=new byte[compact?10:15];BitConverter.GetBytes(slot).CopyTo(body,0);BitConverter.GetBytes(37u).CopyTo(body,compact?2:3);BitConverter.GetBytes(code).CopyTo(body,compact?6:7);return body;}
        async Task Step(string name,ushort opcode,byte[] body,int? hints=null){
            Console.WriteLine("MONTHLY_CAPSULE_FEEDBACK_TCP_CASE "+name);long now=DateTimeOffset.UtcNow.ToUnixTimeMilliseconds();var before=JsonSerializer.SerializeToElement(Checkpoint());var selected=JsonSerializer.SerializeToElement(session.Selected);var cache=JsonSerializer.SerializeToElement(Cache(session));
            var frames=await Call(opcode,body);await Barrier(session.Selected!=null);var after=JsonSerializer.SerializeToElement(Checkpoint());
            if(hints.HasValue){uses++;feedbacks+=hints.Value/2;if(!JsonNode.DeepEquals(JsonNode.Parse(before.GetRawText()),JsonNode.Parse(after.GetRawText()))||!JsonNode.DeepEquals(JsonNode.Parse(cache.GetRawText()),JsonSerializer.SerializeToNode(Cache(session)))||!JsonNode.DeepEquals(JsonNode.Parse(selected.GetRawText()),JsonSerializer.SerializeToNode(session.Selected)))throw new InvalidOperationException("Original rejected capsule changed persistence or session");
                if(frames.Count(frame=>frame[0]==0&&BitConverter.ToUInt16(frame,1)==488)!=hints.Value||frames.Count(frame=>frame[0]==1&&BitConverter.ToUInt16(frame,1)==44&&frame[16]==0)!=1)throw new InvalidOperationException("Original capsule feedback frame count changed");}
            frameCount+=frames.Length;cases.Add(new{Name=name,Opcode=opcode,Body=body,NowMillis=now,Before=before,After=after,Frames=frames,IsUse=hints.HasValue,HintFrames=hints,SelectedBefore=selected,SelectedAfter=JsonSerializer.SerializeToElement(session.Selected),CacheBefore=cache,CacheAfter=JsonSerializer.SerializeToElement(Cache(session))});
        }
        await Step("entry-over-level",4,[0,0]);
        var entryWorld=JsonSerializer.SerializeToNode(Checkpoint())!;var arad=JsonNode.Parse(entryWorld["Globals"]!["AdventureAccounts"]![owner]!["AradState"]!.GetValue<string>())!["Campaign"]!;
        var entryEntropy=new{LimitRegion=arad["LimitRegion"]!.GetValue<int>(),DailyAttributes=arad["DailyAttributes"]!.DeepClone(),Formation=arad["Formation"]!.DeepClone()};
        await Step("over-level-full",44,Body(),2);await Step("over-level-repeat",44,Body(),2);await Step("over-level-compact",44,Body(compact:true),2);await Step("wildcard-full",44,Body(code:0),2);
        await Step("short-body-ack",44,Body()[..11],0);await Step("empty-slot-ack",44,Body(slot:66),0);
        await Step("deselect-main",7,[]);await Step("select-locked",4,[1,0]);await Step("full-lock-feedback",44,Body(),2);await Step("compact-lock-early",44,Body(compact:true),0);
        await Step("deselect-locked",7,[]);await Step("reselect-locked",4,[1,0]);await Step("lock-relogin-repeat",44,Body(),2);
        await Step("deselect-before-expired",7,[]);await Step("select-expired",4,[2,0]);await Step("expired-hidden-ack",44,Body(),0);
        typeof(GameServer).GetMethod("UnregisterOnline",Private)!.Invoke(game,[session]);var afterClose=Checkpoint();
        File.WriteAllBytes(output,JsonSerializer.SerializeToUtf8Bytes(new{Schema=1,SourceCommit="fd72e69992bcdf9cf46257469944832420df8a28",Owner=owner,InitialNowMillis=initialNow,Initial=initial,AfterRoster=afterRoster,ConfirmationFrames=confirmation,RosterFrames=rosterFrames,EntryEntropy=entryEntropy,Cases=cases,Uses=uses,Feedbacks=feedbacks,Frames=frameCount,AfterClose=afterClose}));
        Console.WriteLine($"CSHARP_MONTHLY_CAPSULE_FEEDBACK_TCP_SOURCE_PASS commands={cases.Count} uses={uses} feedback={feedbacks}");
    }
}
