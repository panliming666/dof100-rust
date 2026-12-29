using FreshRoot;
using MySqlConnector;
using System.Reflection;
using System.Text;
using System.Text.Json;
using System.Text.Json.Nodes;

internal static class NativeTemporaryRelicSaleStore
{
    const BindingFlags Private=BindingFlags.Instance|BindingFlags.NonPublic;
    const string Pin="fd72e69992bcdf9cf46257469944832420df8a28";
    internal static async Task Read(string output,bool publicationOnly=false)
    {
        Encoding.RegisterProvider(CodePagesEncodingProvider.Instance);
        string Required(string name)=>Environment.GetEnvironmentVariable(name)??throw new InvalidDataException("Explicit temporary relic environment required");
        bool Hex(string value,string prefix,int length)=>value.StartsWith(prefix,StringComparison.Ordinal)&&value.Length==prefix.Length+length&&value[prefix.Length..].All(char.IsAsciiHexDigitLower);
        string connection=Required("CN100_MYSQL_CONNECTION"),owner=Required("RUST_RELIC_SALE_ACCOUNT"),user=Required("RUST_RELIC_SALE_SQL_USER"),password=Required("RUST_RELIC_SALE_LOGIN_PASSWORD"),mac=Required("RUST_RELIC_SALE_MAC");
        var options=new MySqlConnectionStringBuilder(connection);
        if(Required("SOURCE_COMMIT")!=Pin||options.Server!="127.0.0.1"||options.Port!=33360||options.UserID!=user||!Hex(user,"cn100_audit_",12)||!Hex(owner,"relicfd72_",8)||!Hex(password,"",48)||!Hex(mac,"",12)||!Hex(options.Password,"",48)||!options.Database.StartsWith("dnf100_relicfd72_source_",StringComparison.Ordinal)||!options.Database["dnf100_relicfd72_source_".Length..].All(char.IsAsciiDigit))throw new InvalidDataException("Dedicated temporary relic instance required");
        string directory=Path.GetDirectoryName(output)!,client=Path.Combine(directory,"isolated-factory-client");Directory.CreateDirectory(client);SoloLogin.ConfigureRemoteClientDirectory(client);
        if(ModCatalog.Data.Kinds.Count!=0||ModCatalog.Data.Binding.Count!=0)throw new InvalidDataException("Original factory profile required");
        var lazy=typeof(EquipmentMetadata).GetField("WearSale",BindingFlags.Static|BindingFlags.NonPublic)!.GetValue(null)!;
        var entries=(Dictionary<long,int[]>)lazy.GetType().GetProperty("Value")!.GetValue(lazy)!;
        var free=entries.Keys.Where(item=>GrowingRelic.Equipment(item)&&CharStore.CategoryRange(item).Start==9&&EquipmentMetadata.SellPrice(item)<=0).Order().ToArray();
        if(free.Length!=25)throw new InvalidDataException("Original 25 nonpositive relics required");
        long positive=entries.Keys.Where(item=>GrowingRelic.Equipment(item)&&EquipmentMetadata.SellPrice(item)>0&&CharStore.CategoryRange(item).Start==9).Order().First();
        long excluded=entries.Keys.Where(item=>!GrowingRelic.Equipment(item)&&EquipmentMetadata.SellPrice(item)==0&&CharStore.CategoryRange(item).Start==9).Order().First();
        var config=new AppConfig();CharStore.InitializeMySql(config);var log=new FileLog(Path.Combine(directory,"source-log"));var store=new CharStore(config,log,Path.Combine(directory,"source-world"));
        if(store.Counts()!=(0,0)||!store.CreateAccount(owner,password))throw new InvalidOperationException("Fresh isolated account required");
        var main=store.CreateCharacter(owner,"圣物主角",0,0,0)??throw new InvalidOperationException("Unique main required");
        var sibling=store.CreateCharacter(owner,"圣物同户",0,1,0)??throw new InvalidOperationException("Unique sibling required");
        var commit=typeof(CharStore).GetMethod("CommitCharacterState",Private,null,[typeof(CharRow),typeof(string),typeof(int)],null)!;
        CharRow? Save(CharRow row,JsonObject state)=>(CharRow?)commit.Invoke(store,[row,state.ToJsonString(),60]);
        var initial=JsonNode.Parse(main.StateJson)!.AsObject();initial["tutorial_finished"]=true;initial["gold"]=1000;initial["inventory"]!.AsArray().Add(new JsonArray(363,3033,23));
        if(Save(main,initial)==null)throw new InvalidOperationException("Original initial account setup rejected");
        var pending=new AuthPending();var auth=new AuthHttpHost(store,log,pending);var login=((int,object))typeof(AuthHttpHost).GetMethod("Login",Private)!.Invoke(auth,[JsonSerializer.SerializeToUtf8Bytes(new{account=owner,password,mac}),null])!;
        if(login.Item1!=200)throw new InvalidOperationException("Original HTTP login rejected");
        var game=new GameServer(config,store,log,pending);using var stream=new MemoryStream();var session=new GameSession{Stream=stream,GamePort=10019,Perks=SoloPerks.Legacy,IsLoopback=true};
        var dispatch=typeof(GameServer).GetMethod("DispatchAsync",Private)!;var core=typeof(GameServer).GetMethod("DispatchCoreAsync",Private)!;
        async Task Call(ushort op,byte[] body)=>await(Task)dispatch.Invoke(game,[stream,session,"relic-sale-source",op,body])!;
        await Call(585,new byte[8].Concat(Encoding.ASCII.GetBytes(mac)).ToArray());await Call(8,[]);await Call(4,[0,0]);
        if(session.Selected?.Id!=main.Id||session.Phase!="Town")throw new InvalidOperationException("Original current town role required");
        using var sql=new MySqlConnection(connection);sql.Open();
        void Sql(string command){using var query=new MySqlCommand(command,sql);query.ExecuteNonQuery();}
        object Checkpoint(){
            JsonArray Rows(string table){using var query=new MySqlCommand("SELECT snapshot_json FROM "+table+" ORDER BY ordinal_value",sql);using var reader=query.ExecuteReader();var rows=new JsonArray();while(reader.Read())rows.Add(JsonNode.Parse(reader.GetString(0)));return rows;}
            long revision;JsonNode globals;using(var query=new MySqlCommand("SELECT revision,globals_json FROM cn100_world WHERE singleton=1",sql))using(var reader=query.ExecuteReader()){reader.Read();revision=reader.GetInt64(0);globals=JsonNode.Parse(reader.GetString(1))!;}
            var documents=new JsonArray();using(var query=new MySqlCommand("SELECT document_key,revision,payload FROM cn100_documents ORDER BY document_key",sql))using(var reader=query.ExecuteReader())while(reader.Read())documents.Add(new JsonObject{["Key"]=reader.GetString(0),["Revision"]=reader.GetInt64(1),["Payload"]=JsonNode.Parse(reader.GetString(2))});
            return new{Revision=revision,Globals=globals,Accounts=Rows("cn100_accounts"),Rows=Rows("cn100_characters"),Documents=documents};
        }
        var baseline=JsonNode.Parse(store.FindCharacter(main.Id)!.StateJson)!.AsObject();
        var apply=typeof(GameServer).GetMethod("ApplyTicketRow",BindingFlags.Static|BindingFlags.NonPublic)!;
        var fixedProperty=typeof(CharRow).GetProperty("FixedMaterialRevision",Private|BindingFlags.Public)!;
        object[] Cache()=>session.Roster.Select(row=>(object)new{Row=JsonSerializer.SerializeToElement(row),FixedRevision=fixedProperty.GetValue(row)}).ToArray();
        bool Seed(long item,Action<JsonObject>? change=null){
            long now=DateTimeOffset.UtcNow.ToUnixTimeSeconds();var state=baseline.DeepClone().AsObject();
            state["inventory"]=new JsonArray(new JsonArray(9,item,1),new JsonArray(65,6002,7),new JsonArray(70,6002,3),new JsonArray(363,3033,23));state["gold"]=1000;state["cera"]=321;
            state["equipment_craft"]=new JsonObject{["9"]=new JsonObject{["Item"]=item,["GrowthUntil"]=now+3600}};
            state["unknown_relic_state"]=new JsonObject{["keep+"]=new JsonArray(7,"售价<&",true)};
            foreach(string key in new[]{"equipment_lock","sort_lock","inventory_locks","unsealed","durability","change_ability","skill_switch_cn"})state.Remove(key);
            change?.Invoke(state);var saved=Save(store.FindCharacter(main.Id)!,state);if(saved==null)return false;
            apply.Invoke(null,[session,saved]);session.Phase="Town";return true;
        }
        byte[] Body(params (byte List,ushort Slot,uint Count)[] lines){var body=new byte[9+11*lines.Length];body[8]=(byte)lines.Length;for(int index=0;index<lines.Length;index++){var (list,slot,count)=lines[index];int at=9+11*index;body[at]=list;BitConverter.GetBytes(slot).CopyTo(body,at+1);BitConverter.GetBytes(count).CopyTo(body,at+3);BitConverter.GetBytes(unchecked(((uint)list+slot+count)*2)).CopyTo(body,at+7);}return body;}
        var cases=new List<object>();int savedCount=0,frameCount=0,setupRejected=0;
        async Task Step(string name,byte[] body,bool expected,bool feedback=false,string? fault=null,bool setupCommitted=true){
            Console.WriteLine("TEMPORARY_RELIC_SALE_CASE "+name);
            if(!setupCommitted){setupRejected++;cases.Add(new{Name=name,SetupCommitted=false});return;}
            long now=DateTimeOffset.UtcNow.ToUnixTimeSeconds();var before=JsonSerializer.SerializeToElement(Checkpoint());var selected=JsonSerializer.SerializeToElement(session.Selected);var cache=Cache();
            stream.SetLength(0);stream.Position=0;
            if(fault!=null)Sql("CREATE TRIGGER relic_sale_fault BEFORE UPDATE ON "+fault+" FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='isolated relic sale rollback'");
            string? error=null;try{await(Task)core.Invoke(game,[stream,session,"relic-sale-source",(ushort)22,body,null,null])!;}catch(Exception failure){error=(failure is TargetInvocationException invocation?invocation.InnerException:failure)!.GetType().Name;}finally{if(fault!=null)Sql("DROP TRIGGER relic_sale_fault");}
            using var capture=new MemoryStream(stream.ToArray(),false);var frames=new List<byte[]>();while(capture.Position<capture.Length)frames.Add(await Wire.ReadServerFrameAsync(capture,CancellationToken.None));
            var after=JsonSerializer.SerializeToElement(Checkpoint());bool saved=after.GetProperty("Revision").GetInt64()==before.GetProperty("Revision").GetInt64()+1;
            if(error!=null||saved!=expected||frames.Count==0||frames[0][0]!=1||BitConverter.ToUInt16(frames[0],1)!=22||frames[0][16]!=(expected?1:0))throw new InvalidOperationException("Original sale boundary changed "+name+"/"+error);
            if(!saved&&!JsonNode.DeepEquals(JsonNode.Parse(before.GetRawText()),JsonNode.Parse(after.GetRawText())))throw new InvalidOperationException("Rejected original sale changed persistence");
            if(!saved&&frames.Count!=(feedback?3:1))throw new InvalidOperationException("Original feedback scope changed "+name);
            if(!JsonNode.DeepEquals(JsonSerializer.SerializeToNode(cache),JsonSerializer.SerializeToNode(Cache())))throw new InvalidOperationException("Original ordinary sale refreshed cached roster");
            if(saved)savedCount++;frameCount+=frames.Count;
            cases.Add(new{Name=name,SetupCommitted=true,Body=body,Now=now,Before=before,After=after,Selected=selected,SelectedAfter=JsonSerializer.SerializeToElement(session.Selected),RosterBefore=cache,RosterAfter=Cache(),Frames=frames,Saved=saved,Feedback=feedback,Fault=fault});
        }
        if(publicationOnly)
        {
            var failures=new List<object>();int commits=0,prefixes=0;
            foreach(bool success in new[]{true,false})for(int failAt=0;failAt<(success?4:3);failAt++)
            {
                if(!Seed(free[0],state=>{
                    if(success){state["equipment_lock"]=new JsonObject{["+70"]=false};state["sort_lock"]=new JsonObject{[" 70 "]=null};}
                    else state["equipment_lock"]=new JsonObject{["9"]=false};
                }))throw new InvalidOperationException("Original publication setup rejected");
                // Every trial gets genuine fresh HTTP/585/8/C4 admission;
                // a failed transport flag is never manually reset for reuse.
                typeof(GameServer).GetMethod("UnregisterOnline",Private)!.Invoke(game,[session]);
                pending=new AuthPending();auth=new AuthHttpHost(store,log,pending);
                login=((int,object))typeof(AuthHttpHost).GetMethod("Login",Private)!.Invoke(auth,[JsonSerializer.SerializeToUtf8Bytes(new{account=owner,password,mac}),null])!;
                if(login.Item1!=200)throw new InvalidOperationException("Original publication relog rejected");
                game=new GameServer(config,store,log,pending);session=new GameSession{Stream=stream,GamePort=10019,Perks=SoloPerks.Legacy,IsLoopback=true};
                await Call(585,new byte[8].Concat(Encoding.ASCII.GetBytes(mac)).ToArray());await Call(8,[]);await Call(4,[0,0]);
                if(session.Selected?.Id!=main.Id||session.Phase!="Town")throw new InvalidOperationException("Original publication current role required");
                long now=DateTimeOffset.UtcNow.ToUnixTimeSeconds();var before=JsonSerializer.SerializeToElement(Checkpoint());var selected=JsonSerializer.SerializeToElement(session.Selected);var cache=Cache();
                using var failing=new FrameFaultStream(failAt);session.Stream=failing;string? error=null;
                try{await(Task)core.Invoke(game,[failing,session,"relic-sale-publication",(ushort)22,Body((0,9,1)),null,null])!;}catch(Exception failure){error=(failure is TargetInvocationException invocation?invocation.InnerException:failure)!.GetType().Name;}
                var after=JsonSerializer.SerializeToElement(Checkpoint());var frames=new List<byte[]>();using(var captured=new MemoryStream(failing.Bytes,false))while(captured.Position<captured.Length)frames.Add(await Wire.ReadServerFrameAsync(captured,CancellationToken.None));
                long delta=after.GetProperty("Revision").GetInt64()-before.GetProperty("Revision").GetInt64();
                if(error!="IOException"||!session.TransportFailed||delta!=(success?1:0)||frames.Count!=failAt)throw new InvalidOperationException("Original send failure boundary changed");
                if(!success&&!JsonNode.DeepEquals(JsonNode.Parse(before.GetRawText()),JsonNode.Parse(after.GetRawText())))throw new InvalidOperationException("Original rejected send failure changed persistence");
                if(!JsonNode.DeepEquals(JsonSerializer.SerializeToNode(cache),JsonSerializer.SerializeToNode(Cache())))throw new InvalidOperationException("Original send failure changed cached roster");
                if(success)commits++;prefixes+=frames.Count;
                failures.Add(new{Name=(success?"saved-prefix-":"rejected-prefix-")+failAt,FailAt=failAt,Now=now,Body=Body((0,9,1)),Before=before,After=after,Selected=selected,SelectedAfter=JsonSerializer.SerializeToElement(session.Selected),RosterBefore=cache,RosterAfter=Cache(),Frames=frames,Saved=success,Error=error,TransportFailed=session.TransportFailed});
            }
            typeof(GameServer).GetMethod("UnregisterOnline",Private)!.Invoke(game,[session]);
            File.WriteAllBytes(output,JsonSerializer.SerializeToUtf8Bytes(new{Schema=1,SourceCommit=Pin,Owner=owner,Publication=failures}));
            Console.WriteLine($"CSHARP_TEMPORARY_RELIC_SALE_FD72_PUBLICATION_PASS cases={failures.Count} saves={commits} frames={prefixes}");return;
        }
        for(int index=0;index<free.Length;index++){bool setup=Seed(free[index]);await Step("zero-relic-"+index,Body((0,9,1)),true,setupCommitted:setup);}
        long relic=free[0];
        async Task Case(string name,bool success,Action<JsonObject>? change=null,byte[]? body=null,bool feedback=true,string? fault=null){bool setup=Seed(relic,change);await Step(name,body??Body((0,9,1)),success,feedback,fault,setup);}
        await Step("positive-relic",Body((0,9,1)),true,setupCommitted:Seed(positive));
        await Step("non-relic-zero",Body((0,9,1)),false,true,setupCommitted:Seed(excluded));
        await Case("missing-craft",false,state=>state.Remove("equipment_craft"));
        await Case("wrong-item-record",false,state=>state["equipment_craft"]!["9"]!["Item"]=positive);
        await Case("null-craft-record",false,state=>state["equipment_craft"]!["9"]=null);
        foreach(var (name,end) in new[]{("expired",DateTimeOffset.UtcNow.ToUnixTimeSeconds()-60),("equal-current",DateTimeOffset.UtcNow.ToUnixTimeSeconds()),("permanent",0L),("negative",-1L)})await Case(name,false,state=>state["equipment_craft"]!["9"]!["GrowthUntil"]=end);
        foreach(string key in new[]{"equipment_lock","sort_lock","inventory_locks"})await Case("locked-"+key.Replace('_','-'),false,state=>state[key]=new JsonObject{["9"]=false});
        await Case("multiple-held-gear",false,state=>state["inventory"]![0]![2]=2);
        await Case("multiple-request-gear",false,body:Body((0,9,2)));
        await Case("mixed-complete-success",true,body:Body((0,65,2),(0,9,1)));
        await Case("mixed-rollback-invalid-later",false,body:Body((0,65,2),(0,9,2)));
        await Case("other-lock-replay",true,state=>{state["equipment_lock"]=new JsonObject{["+70"]=false};state["sort_lock"]=new JsonObject{[" 70 "]=null};});
        await Case("gold-overflow-mixed",false,state=>state["gold"]=int.MaxValue,Body((0,9,1),(0,65,1)));
        await Case("duplicate-request-slot",false,body:Body((0,9,1),(0,9,1)),feedback:false);
        await Case("wrong-list",false,body:Body((1,9,1)),feedback:false);
        await Case("truncated-body",false,body:Body((0,9,1))[..^1],feedback:false);
        await Case("bad-checksum",false,body:Body((0,9,1)).Select((value,index)=>(byte)(index==16?value^8:value)).ToArray(),feedback:false);
        foreach(string table in new[]{"cn100_characters","cn100_world"})await Case("rollback-"+table.Replace('_','-'),false,fault:table,feedback:false);
        await Case("retry-after-rollback",true);await Step("repeat-sold-row",Body((0,9,1)),false,true);
        typeof(GameServer).GetMethod("UnregisterOnline",Private)!.Invoke(game,[session]);
        File.WriteAllBytes(output,JsonSerializer.SerializeToUtf8Bytes(new{Schema=1,SourceCommit=Pin,Owner=owner,Cases=cases,Saved=savedCount,Frames=frameCount,SetupRejected=setupRejected}));
        Console.WriteLine($"CSHARP_TEMPORARY_RELIC_SALE_FD72_STORE_PASS commands={cases.Count} saved={savedCount} frames={frameCount} setupRejected={setupRejected}");
    }

    sealed class FrameFaultStream(int failAt):Stream
    {
        readonly MemoryStream bytes=new();int accepted;bool disposed;
        internal byte[] Bytes=>bytes.ToArray();
        void Accept(ReadOnlySpan<byte> packet){if(disposed)throw new ObjectDisposedException(nameof(FrameFaultStream));if(packet.Length<16||BitConverter.ToUInt32(packet[3..7])!=packet.Length)throw new InvalidDataException("Original complete frame write required");if(accepted==failAt)throw new IOException("Isolated original sale send boundary");bytes.Write(packet);accepted++;}
        public override bool CanRead=>false;public override bool CanSeek=>false;public override bool CanWrite=>true;
        public override long Length=>bytes.Length;public override long Position{get=>bytes.Position;set=>throw new NotSupportedException();}
        public override void Flush(){}public override int Read(byte[] buffer,int offset,int count)=>throw new NotSupportedException();public override long Seek(long offset,SeekOrigin origin)=>throw new NotSupportedException();public override void SetLength(long value)=>throw new NotSupportedException();
        public override void Write(byte[] buffer,int offset,int count)=>Accept(buffer.AsSpan(offset,count));
        public override Task WriteAsync(byte[] buffer,int offset,int count,CancellationToken cancellationToken){cancellationToken.ThrowIfCancellationRequested();Accept(buffer.AsSpan(offset,count));return Task.CompletedTask;}
        public override ValueTask WriteAsync(ReadOnlyMemory<byte> buffer,CancellationToken cancellationToken=default){cancellationToken.ThrowIfCancellationRequested();Accept(buffer.Span);return ValueTask.CompletedTask;}
        protected override void Dispose(bool disposing){disposed=true;}
    }
}
