using FreshRoot;
using MySqlConnector;
using System.Reflection;
using System.Text;
using System.Text.Json;
using System.Text.Json.Nodes;

internal static class NativeCloneVisualNetwork
{
    const BindingFlags Private=BindingFlags.Instance|BindingFlags.NonPublic;
    internal static async Task Read(string output)
    {
        string Required(string name)=>Environment.GetEnvironmentVariable(name)??throw new InvalidDataException("Explicit isolated clone network environment required");
        bool Hex(string value,string prefix,int count)=>value.StartsWith(prefix,StringComparison.Ordinal)&&value.Length==prefix.Length+count&&value[prefix.Length..].All(char.IsAsciiHexDigitLower);
        string owner=Required("RUST_CLONE_VISUAL_ACCOUNT")+"_tcp",user=Required("RUST_CLONE_VISUAL_SQL_USER"),password=Required("RUST_CLONE_VISUAL_LOGIN_PASSWORD"),mac=Required("RUST_CLONE_VISUAL_MAC");
        string connection=Required("CN100_MYSQL_CONNECTION");var options=new MySqlConnectionStringBuilder(connection);
        if(Required("SOURCE_COMMIT")!=NativeCloneVisualOracle.Source||options.Server!="127.0.0.1"||options.Port!=33360||options.UserID!=user||!Hex(user,"cn100_audit_",12)||!Hex(owner[..^4],"clonefd72_",8)||!Hex(password,"",48)||!Hex(options.Password,"",48)||!Hex(mac,"",12)||!options.Database.StartsWith("dnf100_clonefd72_source_",StringComparison.Ordinal)||!options.Database["dnf100_clonefd72_source_".Length..].All(char.IsAsciiDigit))throw new InvalidDataException("Explicit temporary clone network schema required");
        string folder=Path.GetDirectoryName(output)!;string client=Path.Combine(folder,"isolated-factory-client");Directory.CreateDirectory(client);SoloLogin.ConfigureRemoteClientDirectory(client);
        if(ModCatalog.Data.Kinds.Count!=0||ModCatalog.Data.Binding.Count!=0)throw new InvalidDataException("Original factory profile required");
        var config=new AppConfig();CharStore.InitializeMySql(config);var log=new FileLog(Path.Combine(folder,"source-log"));var store=new CharStore(config,log,Path.Combine(folder,"source-world"));
        if(store.Counts()!=(0,0)||!store.CreateAccount(owner,password))throw new InvalidOperationException("Fresh isolated account required");
        var main=store.CreateCharacter(owner,"克隆网络",0,0,0)??throw new InvalidOperationException("Unique network main required");
        var sibling=store.CreateCharacter(owner,"克隆网副",0,1,0)??throw new InvalidOperationException("Unique network sibling required");
        var data=typeof(AvatarCraftCatalog).GetField("Data",BindingFlags.NonPublic|BindingFlags.Static)!.GetValue(null)!;
        var catalog=data.GetType().GetProperty("Value")!.GetValue(data)!;
        var entries=(Dictionary<long,AvatarCraftCatalog.Entry>)catalog.GetType().GetProperty("Entries")!.GetValue(catalog)!;
        long[] Clones(int part)=>entries.Keys.Where(item=>AvatarCraftCatalog.Find(0,item) is {} entry&&entry.Part==part&&entry.Name.Contains("克隆",StringComparison.Ordinal)).Order().Take(2).ToArray();
        long Donor(int part)=>entries.Keys.Where(item=>AvatarCraftCatalog.Find(0,item) is {} entry&&entry.Part==part&&!entry.Name.Contains("克隆",StringComparison.Ordinal)).Order().First();
        int Ability(CharRow row,long item)=>Enumerable.Range(1,254).First(ability=>AvatarOptionRules.CanWear(row,item,ability));
        var clones=Clones(0);long donor=Donor(0);
        var commit=typeof(CharStore).GetMethod("CommitCharacterState",Private,null,[typeof(CharRow),typeof(string),typeof(int)],null)!;
        CharRow Save(CharRow row,Action<JsonObject> change,int level){var state=JsonNode.Parse(row.StateJson)!.AsObject();change(state);return (CharRow?)commit.Invoke(store,[row,state.ToJsonString(),level])??throw new InvalidOperationException("Original network setup commit rejected");}
        foreach(var created in new[]{main,sibling}){var row=store.FindCharacter(created.Id)!;Save(row,state=>{
            state["tutorial_finished"]=true;state["inventory"]=new JsonArray(new JsonArray(363,3033,23));
            state["equipment"]=new JsonArray(new JsonArray(0,donor));state["worn_avatars"]=new JsonArray(new JsonArray(0,donor,3,101,Ability(row,donor)));
            state["avatar_inventory"]=new JsonArray(new JsonArray(0,clones[0],3,102,1,Ability(row,clones[0])),new JsonArray(1,clones[1],3,103,1,Ability(row,clones[1])));
            state["avatar_dyes"]=new JsonObject{[CharStore.WornTint.ToString()]=new JsonObject{["Item"]=donor,["Period"]=3,["Started"]=101,["Color"]=24},["0"]=new JsonObject{["Item"]=clones[0],["Period"]=3,["Started"]=102,["Color"]=16}};
            state["unknown_clone_state"]=new JsonObject{["keep+"]=new JsonArray(7,"外观<&",true)};
        },60);}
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
        async Task<byte[][]> Call(ushort opcode,byte[] body){stream.SetLength(0);stream.Position=0;await(Task)dispatch.Invoke(game,[stream,session,"clone-network-source",opcode,body])!;stream.Position=0;var frames=new List<byte[]>();while(stream.Position<stream.Length)frames.Add(await Wire.ReadServerFrameAsync(stream,CancellationToken.None));return frames.ToArray();}
        async Task Barrier(bool selected){var before=JsonSerializer.SerializeToNode(Checkpoint());var frames=await Call(637,[]);if(frames.Length!=1||frames[0][0]!=1||BitConverter.ToUInt16(frames[0],1)!=637||!frames[0].AsSpan(16).SequenceEqual(selected?new byte[]{0,1,0}:new byte[]{1,0})||!JsonNode.DeepEquals(before,JsonSerializer.SerializeToNode(Checkpoint())))throw new InvalidOperationException("Original C637 read-only barrier changed");}
        // Match the real HandleAsync greeting and sequence before auth.
        var counter=typeof(GameServer).GetField("_peerCounter",Private)!;int peer=(int)counter.GetValue(game)!+1;counter.SetValue(game,peer);session.Peer=peer;
        var channel=typeof(GameServer).GetMethod("LoginChannelType",BindingFlags.Instance|BindingFlags.Static|BindingFlags.NonPublic)!;
        var channelType=channel.Invoke(channel.IsStatic?null:game,[session]);
        var greeting=(byte[])typeof(Packets).GetMethod("LoginBody",BindingFlags.Static|BindingFlags.Public)!.Invoke(null,[peer,config.PublicAddress,config.RelayPort,channelType])!;
        await(Task)typeof(GameServer).GetMethod("SendAsync",Private)!.Invoke(game,[stream,session,(byte)1,(ushort)1,greeting,"login54-connect",false])!;
        var confirmation=await Call(585,new byte[8].Concat(Encoding.ASCII.GetBytes(mac)).ToArray());if(!session.Authed)throw new InvalidOperationException("Original C585 rejected");
        var rosterFrames=await Call(8,[]);await Barrier(false);var afterRoster=Checkpoint();
        var cases=new List<object>();int moves=0,successes=0,allFrames=0;
        byte[] Move(byte from,ushort first,long item,byte to,ushort second,long other){var body=new byte[28];body[0]=from;BitConverter.GetBytes(first).CopyTo(body,1);BitConverter.GetBytes((uint)item).CopyTo(body,3);BitConverter.GetBytes(1u).CopyTo(body,7);body[11]=to;BitConverter.GetBytes(second).CopyTo(body,12);BitConverter.GetBytes((uint)other).CopyTo(body,14);return body;}
        async Task Step(string name,ushort opcode,byte[] body,bool? success=null,string? external=null)
        {
            Console.WriteLine("CLONE_VISUAL_TCP_CASE "+name);long now=DateTimeOffset.UtcNow.ToUnixTimeMilliseconds();var beforeExternal=Checkpoint();var externalSteps=new List<object>();
            if(external=="sibling"){Save(store.FindCharacter(sibling.Id)!,state=>state["inventory"]!.AsArray().Add(new JsonArray(70,6002,7)),60);externalSteps.Add(new{Kind="sibling",Character=sibling.Id,Delta=0,After=Checkpoint()});}
            if(external=="fixed")foreach(int delta in new[]{1,-1}){Save(store.FindCharacter(sibling.Id)!,state=>{var item=state["inventory"]!.AsArray().First(value=>value![0]!.GetValue<int>()==363)!;item[2]=item[2]!.GetValue<long>()+delta;},60);externalSteps.Add(new{Kind="fixed",Character=sibling.Id,Delta=delta,After=Checkpoint()});}
            var before=Checkpoint();var cache=Cache(session);var selected=JsonSerializer.SerializeToElement(session.Selected);long? oldToken=session.Selected==null?null:(long?)fixedProperty.GetValue(session.Selected);
            var frames=await Call(opcode,body);await Barrier(session.Selected!=null);var after=Checkpoint();
            if(success.HasValue){var acks=frames.Where(frame=>frame[0]==1&&BitConverter.ToUInt16(frame,1)==19).ToArray();if(acks.Length!=1||acks[0][16]!=(success.Value?1:0))throw new InvalidOperationException("Original move outcome changed");moves++;if(success.Value)successes++;
                if(!success.Value&&!JsonNode.DeepEquals(JsonSerializer.SerializeToNode(before),JsonSerializer.SerializeToNode(after)))throw new InvalidOperationException("Rejected original move changed durable state");
                int current=session.Selected!.Id;var afterCache=Cache(session);for(int index=0;index<cache.Length;index++){var previous=JsonSerializer.SerializeToNode(cache[index])!;if(previous["Row"]!["Id"]!.GetValue<int>()!=current&&!JsonNode.DeepEquals(previous,JsonSerializer.SerializeToNode(afterCache[index])))throw new InvalidOperationException("Original move refreshed sibling cache");}
            }
            allFrames+=frames.Length;
            cases.Add(new{Name=name,Opcode=opcode,Body=body,NowMillis=now,BeforeExternal=beforeExternal,ExternalSteps=externalSteps,Before=before,After=after,Frames=frames,Success=success,SelectedBefore=selected,SelectedAfter=JsonSerializer.SerializeToElement(session.Selected),CacheBefore=cache,CacheAfter=Cache(session),SelectedFixedRevision=oldToken});
        }
        await Step("entry-c4",4,[0,0]);
        var entryWorld=JsonSerializer.SerializeToNode(Checkpoint())!;var arad=JsonNode.Parse(entryWorld["Globals"]!["AdventureAccounts"]![owner]!["AradState"]!.GetValue<string>())!["Campaign"]!;
        var entryEntropy=new{LimitRegion=arad["LimitRegion"]!.GetValue<int>(),DailyAttributes=arad["DailyAttributes"]!.DeepClone(),Formation=arad["Formation"]!.DeepClone()};
        await Step("inherit-hat",19,Move(1,0,clones[0],3,0,donor),true,"sibling");
        await Step("direct-sibling-cached",4,[1,0]);await Step("direct-main-visible",4,[0,0]);
        await Step("repeat-old-request",19,Move(1,0,clones[0],3,0,donor),false);
        await Step("chain-hat",19,Move(1,1,clones[1],3,0,clones[0]),true);
        await Step("deselect-visible-clone",7,[]);await Step("reselect-visible-clone",4,[0,0]);
        if(CharStore.CloneVisual(session.Selected!,0,clones[1])!=donor)throw new InvalidOperationException("Original visual did not survive reselect");
        await Step("bag-only-swap",19,Move(1,0,donor,1,1,clones[0]),true);
        if(CharStore.CloneVisual(session.Selected!,0,clones[1])!=donor)throw new InvalidOperationException("Bag-only move changed worn visual");
        await Step("unequip-hat",19,Move(3,0,clones[1],1,10,0),true);
        await Step("wear-empty-hat",19,Move(1,10,clones[1],3,0,0),true);
        if(CharStore.CloneVisual(session.Selected!,0,clones[1])!=0)throw new InvalidOperationException("Empty worn target gained a donor");
        await Step("ordinary-clears-visual",19,Move(1,1,donor,3,0,clones[1]),true);
        await Step("stale-hidden-token",19,Move(1,0,clones[0],3,0,donor),false,"fixed");
        await Step("repeat-stale-hidden",19,Move(1,0,clones[0],3,0,donor),false);
        await Step("deselect-stale",7,[]);await Step("reselect-fresh",4,[0,0]);
        await Step("fresh-inherit",19,Move(1,0,clones[0],3,0,donor),true);
        await Step("select-sibling",4,[1,0]);
        await Step("sibling-inherit",19,Move(1,0,clones[0],3,0,donor),true);
        await Step("deselect-final",7,[]);await Step("reselect-sibling",4,[1,0]);
        if(CharStore.CloneVisual(session.Selected!,0,clones[0])!=donor)throw new InvalidOperationException("Sibling visual did not survive reselect");
        typeof(GameServer).GetMethod("UnregisterOnline",Private)!.Invoke(game,[session]);var afterClose=Checkpoint();
        File.WriteAllBytes(output,JsonSerializer.SerializeToUtf8Bytes(new{Schema=1,SourceCommit=NativeCloneVisualOracle.Source,Owner=owner,InitialNowMillis=initialNow,Initial=initial,AfterRoster=afterRoster,ConfirmationFrames=confirmation,RosterFrames=rosterFrames,EntryEntropy=entryEntropy,Cases=cases,Moves=moves,Successes=successes,Frames=allFrames,AfterClose=afterClose}));
        Console.WriteLine($"CSHARP_CLONE_VISUAL_FD72_TCP_SOURCE_PASS commands={cases.Count} moves={moves} success={successes}");
    }
}
