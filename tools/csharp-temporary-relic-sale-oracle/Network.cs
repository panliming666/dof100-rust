using FreshRoot;
using MySqlConnector;
using System.Reflection;
using System.Text;
using System.Text.Json;
using System.Text.Json.Nodes;

internal static class NativeTemporaryRelicSaleNetwork
{
    const BindingFlags Private=BindingFlags.Instance|BindingFlags.NonPublic;
    internal static async Task Read(string output)
    {
        string Required(string name)=>Environment.GetEnvironmentVariable(name)??throw new InvalidDataException("Explicit isolated relic sale network environment required");
        bool Hex(string value,string prefix,int count)=>value.StartsWith(prefix,StringComparison.Ordinal)&&value.Length==prefix.Length+count&&value[prefix.Length..].All(char.IsAsciiHexDigitLower);
        string owner=Required("RUST_RELIC_SALE_ACCOUNT")+"_tcp",user=Required("RUST_RELIC_SALE_SQL_USER"),password=Required("RUST_RELIC_SALE_LOGIN_PASSWORD"),mac=Required("RUST_RELIC_SALE_MAC");
        string connection=Required("CN100_MYSQL_CONNECTION");var options=new MySqlConnectionStringBuilder(connection);
        if(Required("SOURCE_COMMIT")!="fd72e69992bcdf9cf46257469944832420df8a28"||options.Server!="127.0.0.1"||options.Port!=33360||options.UserID!=user||!Hex(user,"cn100_audit_",12)||!Hex(owner[..^4],"relicfd72_",8)||!Hex(password,"",48)||!Hex(options.Password,"",48)||!Hex(mac,"",12)||!options.Database.StartsWith("dnf100_relicfd72_source_",StringComparison.Ordinal)||!options.Database["dnf100_relicfd72_source_".Length..].All(char.IsAsciiDigit))throw new InvalidDataException("Explicit temporary relic sale network schema required");
        string folder=Path.GetDirectoryName(output)!;string client=Path.Combine(folder,"isolated-factory-client");Directory.CreateDirectory(client);SoloLogin.ConfigureRemoteClientDirectory(client);
        if(ModCatalog.Data.Kinds.Count!=0||ModCatalog.Data.Binding.Count!=0)throw new InvalidDataException("Original factory profile required");
        var config=new AppConfig();CharStore.InitializeMySql(config);var log=new FileLog(Path.Combine(folder,"source-log"));var store=new CharStore(config,log,Path.Combine(folder,"source-world"));
        if(store.Counts()!=(0,0)||!store.CreateAccount(owner,password))throw new InvalidOperationException("Fresh isolated account required");
        var main=store.CreateCharacter(owner,"圣物网络",0,0,0)??throw new InvalidOperationException("Unique network main required");
        var sibling=store.CreateCharacter(owner,"圣物网副",0,1,0)??throw new InvalidOperationException("Unique network sibling required");
        var lazy=typeof(EquipmentMetadata).GetField("WearSale",BindingFlags.Static|BindingFlags.NonPublic)!.GetValue(null)!;
        var entries=(Dictionary<long,int[]>)lazy.GetType().GetProperty("Value")!.GetValue(lazy)!;
        var relics=entries.Keys.Where(item=>GrowingRelic.Equipment(item)&&CharStore.CategoryRange(item).Start==9&&EquipmentMetadata.SellPrice(item)<=0).Order().Take(5).ToArray();
        if(relics.Length!=5)throw new InvalidDataException("Original temporary relic inputs required");
        long excluded=entries.Keys.Where(item=>!GrowingRelic.Equipment(item)&&CharStore.CategoryRange(item).Start==9&&EquipmentMetadata.SellPrice(item)==0).Order().First();
        var commit=typeof(CharStore).GetMethod("CommitCharacterState",Private,null,[typeof(CharRow),typeof(string),typeof(int)],null)!;
        CharRow Save(CharRow row,Action<JsonObject> change,int level){var state=JsonNode.Parse(row.StateJson)!.AsObject();change(state);return (CharRow?)commit.Invoke(store,[row,state.ToJsonString(),level])??throw new InvalidOperationException("Original network setup commit rejected");}
        foreach(var created in new[]{main,sibling}){var row=store.FindCharacter(created.Id)!;Save(row,state=>{
            state["tutorial_finished"]=true;state["gold"]=1000;state["cera"]=321;
            state["inventory"]=created.Id==main.Id ? new JsonArray(new JsonArray(9,relics[0],1),new JsonArray(10,relics[1],1),new JsonArray(11,relics[2],1),new JsonArray(12,excluded,1),new JsonArray(13,relics[3],1),new JsonArray(65,6002,7),new JsonArray(70,6002,3),new JsonArray(363,3033,23)) : new JsonArray(new JsonArray(65,6002,5),new JsonArray(363,3033,23));
            var craft=new JsonObject();if(created.Id==main.Id)for(int slot=9;slot<=13;slot++)craft[slot.ToString()]=new JsonObject{["Item"]=slot==13?relics[4]:slot==12?excluded:relics[slot-9],["GrowthUntil"]=DateTimeOffset.UtcNow.ToUnixTimeSeconds()+3600};
            state["equipment_craft"]=craft;state["unknown_relic_state"]=new JsonObject{["keep+"]=new JsonArray(7,"售价<&",true)};
            if(created.Id==main.Id){state["equipment_lock"]=new JsonObject{["+70"]=false};state["sort_lock"]=new JsonObject{[" 70 "]=null};}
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
        async Task<byte[][]> Call(ushort opcode,byte[] body){stream.SetLength(0);stream.Position=0;await(Task)dispatch.Invoke(game,[stream,session,"relic-sale-network-source",opcode,body])!;stream.Position=0;var frames=new List<byte[]>();while(stream.Position<stream.Length)frames.Add(await Wire.ReadServerFrameAsync(stream,CancellationToken.None));return frames.ToArray();}
        async Task Barrier(bool selected){var before=JsonSerializer.SerializeToNode(Checkpoint());var frames=await Call(637,[]);if(frames.Length!=1||frames[0][0]!=1||BitConverter.ToUInt16(frames[0],1)!=637||!frames[0].AsSpan(16).SequenceEqual(selected?new byte[]{0,1,0}:new byte[]{1,0})||!JsonNode.DeepEquals(before,JsonSerializer.SerializeToNode(Checkpoint())))throw new InvalidOperationException("Original C637 read-only barrier changed");}
        // Match the real HandleAsync greeting and sequence before auth.
        var counter=typeof(GameServer).GetField("_peerCounter",Private)!;int peer=(int)counter.GetValue(game)!+1;counter.SetValue(game,peer);session.Peer=peer;
        var channel=typeof(GameServer).GetMethod("LoginChannelType",BindingFlags.Instance|BindingFlags.Static|BindingFlags.NonPublic)!;
        var channelType=channel.Invoke(channel.IsStatic?null:game,[session]);
        var greeting=(byte[])typeof(Packets).GetMethod("LoginBody",BindingFlags.Static|BindingFlags.Public)!.Invoke(null,[peer,config.PublicAddress,config.RelayPort,channelType])!;
        await(Task)typeof(GameServer).GetMethod("SendAsync",Private)!.Invoke(game,[stream,session,(byte)1,(ushort)1,greeting,"login54-connect",false])!;
        var confirmation=await Call(585,new byte[8].Concat(Encoding.ASCII.GetBytes(mac)).ToArray());if(!session.Authed)throw new InvalidOperationException("Original C585 rejected");
        var rosterFrames=await Call(8,[]);await Barrier(false);var afterRoster=Checkpoint();
        var cases=new List<object>();int sales=0,successes=0,allFrames=0;
        byte[] Sale(params (ushort Slot,uint Count)[] lines){var body=new byte[9+11*lines.Length];body[8]=(byte)lines.Length;for(int index=0;index<lines.Length;index++){var (slot,count)=lines[index];int at=9+11*index;BitConverter.GetBytes(slot).CopyTo(body,at+1);BitConverter.GetBytes(count).CopyTo(body,at+3);BitConverter.GetBytes(unchecked(((uint)slot+count)*2)).CopyTo(body,at+7);}return body;}
        async Task Step(string name,ushort opcode,byte[] body,bool? success=null,string? external=null)
        {
            Console.WriteLine("TEMPORARY_RELIC_SALE_TCP_CASE "+name);long now=DateTimeOffset.UtcNow.ToUnixTimeMilliseconds();var beforeExternal=Checkpoint();var externalSteps=new List<object>();
            if(external=="sibling"){Save(store.FindCharacter(sibling.Id)!,state=>state["inventory"]!.AsArray().Add(new JsonArray(70,6002,7)),60);externalSteps.Add(new{Kind="sibling",Character=sibling.Id,Delta=0,After=Checkpoint()});}
            if(external=="fixed")foreach(int delta in new[]{1,-1}){Save(store.FindCharacter(sibling.Id)!,state=>{var item=state["inventory"]!.AsArray().First(value=>value![0]!.GetValue<int>()==363)!;item[2]=item[2]!.GetValue<long>()+delta;},60);externalSteps.Add(new{Kind="fixed",Character=sibling.Id,Delta=delta,After=Checkpoint()});}
            if(external=="gold"){Save(store.FindCharacter(main.Id)!,state=>state["gold"]=state["gold"]!.GetValue<long>()+1,60);externalSteps.Add(new{Kind="gold",Character=main.Id,Delta=1,After=Checkpoint()});}
            var before=Checkpoint();var cache=Cache(session);var selected=JsonSerializer.SerializeToElement(session.Selected);long? oldToken=session.Selected==null?null:(long?)fixedProperty.GetValue(session.Selected);
            var fresh=session.Selected==null?null:store.FindCharacter(session.Selected.Id);bool rawMatches=session.Selected!=null&&fresh!=null&&session.Selected.StateJson==fresh.StateJson;long? freshToken=fresh==null?null:(long?)fixedProperty.GetValue(fresh);
            if(external=="gold"&&rawMatches)throw new InvalidOperationException("Original stale Selected raw witness required");
            if(external=="fixed"&&(!rawMatches||oldToken==freshToken))throw new InvalidOperationException("Original same-value stale hidden witness required");
            var frames=await Call(opcode,body);await Barrier(session.Selected!=null);var after=Checkpoint();
            if(success.HasValue){var acks=frames.Where(frame=>frame[0]==1&&BitConverter.ToUInt16(frame,1)==22).ToArray();if(acks.Length!=1||acks[0][16]!=(success.Value?1:0))throw new InvalidOperationException("Original sale outcome changed");sales++;if(success.Value)successes++;
                if(!success.Value&&!JsonNode.DeepEquals(JsonSerializer.SerializeToNode(before),JsonSerializer.SerializeToNode(after)))throw new InvalidOperationException("Rejected original sale changed durable state");
                if(!JsonNode.DeepEquals(JsonSerializer.SerializeToNode(cache),JsonSerializer.SerializeToNode(Cache(session))))throw new InvalidOperationException("Original ordinary C22 refreshed cached roster");
            }
            allFrames+=frames.Length;
            cases.Add(new{Name=name,Opcode=opcode,Body=body,NowMillis=now,BeforeExternal=beforeExternal,ExternalSteps=externalSteps,Before=before,After=after,Frames=frames,Success=success,SelectedBefore=selected,SelectedAfter=JsonSerializer.SerializeToElement(session.Selected),CacheBefore=cache,CacheAfter=Cache(session),SelectedFixedRevision=oldToken,CurrentFixedRevision=freshToken,RawMatchesCurrent=rawMatches});
        }
        await Step("entry-c4",4,[0,0]);
        var entryWorld=JsonSerializer.SerializeToNode(Checkpoint())!;var arad=JsonNode.Parse(entryWorld["Globals"]!["AdventureAccounts"]![owner]!["AradState"]!.GetValue<string>())!["Campaign"]!;
        var entryEntropy=new{LimitRegion=arad["LimitRegion"]!.GetValue<int>(),DailyAttributes=arad["DailyAttributes"]!.DeepClone(),Formation=arad["Formation"]!.DeepClone()};
        await Step("mixed-first-sale",22,Sale((9,1),(65,2)),true,"sibling");
        await Step("repeat-sold-row",22,Sale((9,1)),false);
        await Step("stale-raw-fresh-sale",22,Sale((10,1)),true,"gold");
        await Step("same-value-hidden-fresh-sale",22,Sale((11,1)),true,"fixed");
        await Step("non-relic-zero-rejected",22,Sale((12,1)),false);
        await Step("mixed-whole-rejected",22,Sale((65,1),(13,1)),false);
        await Step("truncated-rejected",22,Sale((65,1))[..^1],false);
        var invalid=Sale((65,1));invalid[16]^=8;await Step("checksum-rejected",22,invalid,false);
        await Step("deselect-main",7,[]);await Step("reselect-main",4,[0,0]);
        await Step("select-sibling",4,[1,0]);
        await Step("sibling-stack-sale",22,Sale((65,2)),true);
        await Step("deselect-sibling",7,[]);await Step("reselect-sibling",4,[1,0]);
        typeof(GameServer).GetMethod("UnregisterOnline",Private)!.Invoke(game,[session]);var afterClose=Checkpoint();
        File.WriteAllBytes(output,JsonSerializer.SerializeToUtf8Bytes(new{Schema=1,SourceCommit="fd72e69992bcdf9cf46257469944832420df8a28",Owner=owner,InitialNowMillis=initialNow,Initial=initial,AfterRoster=afterRoster,ConfirmationFrames=confirmation,RosterFrames=rosterFrames,EntryEntropy=entryEntropy,Cases=cases,Sales=sales,Successes=successes,Frames=allFrames,AfterClose=afterClose}));
        Console.WriteLine($"CSHARP_TEMPORARY_RELIC_SALE_FD72_TCP_SOURCE_PASS commands={cases.Count} sales={sales} success={successes}");
    }
}
