using FreshRoot;
using MySqlConnector;
using System.Reflection;
using System.Text;
using System.Text.Json;
using System.Text.Json.Nodes;

internal static class NativeCloneVisualStore
{
    const BindingFlags Private=BindingFlags.Instance|BindingFlags.NonPublic;
    internal static async Task Read(string output)
    {
        string Required(string name)=>Environment.GetEnvironmentVariable(name)??throw new InvalidDataException("Explicit isolated clone environment required");
        bool Hex(string value,string prefix,int count)=>value.StartsWith(prefix,StringComparison.Ordinal)&&value.Length==prefix.Length+count&&value[prefix.Length..].All(char.IsAsciiHexDigitLower);
        string owner=Required("RUST_CLONE_VISUAL_ACCOUNT"),user=Required("RUST_CLONE_VISUAL_SQL_USER"),password=Required("RUST_CLONE_VISUAL_LOGIN_PASSWORD"),mac=Required("RUST_CLONE_VISUAL_MAC");
        string connection=Required("CN100_MYSQL_CONNECTION");var options=new MySqlConnectionStringBuilder(connection);
        if(Required("SOURCE_COMMIT")!=NativeCloneVisualOracle.Source||options.Server!="127.0.0.1"||options.Port!=33360||options.UserID!=user||!Hex(user,"cn100_audit_",12)||!Hex(owner,"clonefd72_",8)||!Hex(password,"",48)||!Hex(options.Password,"",48)||!Hex(mac,"",12)||!options.Database.StartsWith("dnf100_clonefd72_source_",StringComparison.Ordinal)||!options.Database["dnf100_clonefd72_source_".Length..].All(char.IsAsciiDigit))throw new InvalidDataException("Explicit temporary clone schema required");
        string folder=Path.GetDirectoryName(output)!;string client=Path.Combine(folder,"isolated-factory-client");Directory.CreateDirectory(client);SoloLogin.ConfigureRemoteClientDirectory(client);
        if(ModCatalog.Data.Kinds.Count!=0||ModCatalog.Data.Binding.Count!=0)throw new InvalidDataException("Original factory profile required");
        var config=new AppConfig();CharStore.InitializeMySql(config);var log=new FileLog(Path.Combine(folder,"source-log"));var store=new CharStore(config,log,Path.Combine(folder,"source-world"));
        if(store.Counts()!=(0,0)||!store.CreateAccount(owner,password))throw new InvalidOperationException("Fresh isolated account required");
        var main=store.CreateCharacter(owner,"克隆主角",0,0,0)??throw new InvalidOperationException("Unique main required");
        var sibling=store.CreateCharacter(owner,"克隆同户",0,1,0)??throw new InvalidOperationException("Unique sibling required");
        var commit=typeof(CharStore).GetMethod("CommitCharacterState",Private,null,[typeof(CharRow),typeof(string),typeof(int)],null)!;
        CharRow Save(CharRow before,JsonObject root)=>(CharRow?)commit.Invoke(store,[before,root.ToJsonString(),60])??throw new InvalidOperationException("Original clone setup rejected");
        var root=JsonNode.Parse(main.StateJson)!.AsObject();root["tutorial_finished"]=true;root["inventory"]!.AsArray().Add(new JsonArray(363,3033,23));main=Save(main,root);
        var pending=new AuthPending();var auth=new AuthHttpHost(store,log,pending);
        var login=((int,object))typeof(AuthHttpHost).GetMethod("Login",Private)!.Invoke(auth,[JsonSerializer.SerializeToUtf8Bytes(new{account=owner,password,mac}),null])!;
        if(login.Item1!=200)throw new InvalidOperationException("Original HTTP login failed");
        var game=new GameServer(config,store,log,pending);using var stream=new MemoryStream();var session=new GameSession{Stream=stream,GamePort=10019,Perks=SoloPerks.Legacy,IsLoopback=true};
        var dispatch=typeof(GameServer).GetMethod("DispatchAsync",Private)!;var core=typeof(GameServer).GetMethod("DispatchCoreAsync",Private)!;
        async Task Call(ushort opcode,byte[] body)=>await(Task)dispatch.Invoke(game,[stream,session,"clone-store-source",opcode,body])!;
        await Call(585,new byte[8].Concat(Encoding.ASCII.GetBytes(mac)).ToArray());await Call(8,[]);await Call(4,[0,0]);
        if(session.Selected?.Id!=main.Id||session.Phase!="Town"||!session.Authed)throw new InvalidOperationException("Original selected town required");
        using var sql=new MySqlConnection(connection);sql.Open();
        void Sql(string command){using var q=new MySqlCommand(command,sql);q.ExecuteNonQuery();}
        object Checkpoint()
        {
            JsonArray Rows(string table){using var q=new MySqlCommand("SELECT snapshot_json FROM "+table+" ORDER BY ordinal_value",sql);using var r=q.ExecuteReader();var result=new JsonArray();while(r.Read())result.Add(JsonNode.Parse(r.GetString(0)));return result;}
            long revision;JsonNode globals;using(var q=new MySqlCommand("SELECT revision,globals_json FROM cn100_world WHERE singleton=1",sql))using(var r=q.ExecuteReader()){r.Read();revision=r.GetInt64(0);globals=JsonNode.Parse(r.GetString(1))!;}
            var documents=new JsonArray();using(var q=new MySqlCommand("SELECT document_key,revision,payload FROM cn100_documents ORDER BY document_key",sql))using(var r=q.ExecuteReader())while(r.Read())documents.Add(new JsonObject{["Key"]=r.GetString(0),["Revision"]=r.GetInt64(1),["Payload"]=JsonNode.Parse(r.GetString(2))});
            return new{Revision=revision,Globals=globals,Accounts=Rows("cn100_accounts"),Rows=Rows("cn100_characters"),Documents=documents};
        }
        var data=typeof(AvatarCraftCatalog).GetField("Data",BindingFlags.NonPublic|BindingFlags.Static)!.GetValue(null)!;
        var catalog=data.GetType().GetProperty("Value")!.GetValue(data)!;
        var entries=(Dictionary<long,AvatarCraftCatalog.Entry>)catalog.GetType().GetProperty("Entries")!.GetValue(catalog)!;
        long[] Clones(int part)=>entries.Keys.Where(item=>AvatarCraftCatalog.Find(0,item) is {} entry&&entry.Part==part&&entry.Name.Contains("克隆",StringComparison.Ordinal)).Order().Take(2).ToArray();
        long Donor(int part)=>entries.Keys.Where(item=>AvatarCraftCatalog.Find(0,item) is {} entry&&entry.Part==part&&!entry.Name.Contains("克隆",StringComparison.Ordinal)).Order().First();
        int Ability(CharRow row,long item)=>Enumerable.Range(1,254).First(ability=>AvatarOptionRules.CanWear(row,item,ability));
        var baseline=JsonNode.Parse(store.FindCharacter(main.Id)!.StateJson)!.AsObject();
        var apply=typeof(GameServer).GetMethod("ApplyTicketRow",BindingFlags.NonPublic|BindingFlags.Static)!;
        var fixedProperty=typeof(CharRow).GetProperty("FixedMaterialRevision",Private|BindingFlags.Public)!;
        object[] Cache()=>session.Roster.Select(row=>(object)new{Row=JsonSerializer.SerializeToElement(row),FixedRevision=fixedProperty.GetValue(row)}).ToArray();
        void Seed(int part,Action<JsonObject>? change=null)
        {
            var state=baseline.DeepClone().AsObject();var clones=Clones(part);long donor=Donor(part);
            var selected=store.FindCharacter(main.Id)!;int ca=Ability(selected,clones[0]),cb=Ability(selected,clones[1]),da=Ability(selected,donor);
            state["equipment"]=new JsonArray(new JsonArray(part,donor));
            state["worn_avatars"]=new JsonArray(new JsonArray(part,donor,3,101,da));
            state["avatar_inventory"]=new JsonArray(new JsonArray(0,clones[0],3,102,1,ca),new JsonArray(1,clones[1],3,103,1,cb));
            state["avatar_dyes"]=new JsonObject{[(CharStore.WornTint+part).ToString()]=new JsonObject{["Item"]=donor,["Period"]=3,["Started"]=101,["Color"]=24},["0"]=new JsonObject{["Item"]=clones[0],["Period"]=3,["Started"]=102,["Color"]=16}};
            state.Remove("worn_clone_visuals");state["unknown_clone_state"]=new JsonObject{["keep+"]=new JsonArray(7,"外观<&",true)};
            change?.Invoke(state);var saved=Save(selected,state);apply.Invoke(null,[session,saved]);session.Phase="Town";
        }
        byte[] Move(byte from,ushort first,long item,byte to,ushort second,long other,uint count=1)
        {
            var body=new byte[28];body[0]=from;BitConverter.GetBytes(first).CopyTo(body,1);BitConverter.GetBytes((uint)item).CopyTo(body,3);BitConverter.GetBytes(count).CopyTo(body,7);body[11]=to;BitConverter.GetBytes(second).CopyTo(body,12);BitConverter.GetBytes((uint)other).CopyTo(body,14);return body;
        }
        var cases=new List<object>();int savedCount=0,frameCount=0;
        async Task Step(string name,byte[] body,bool saved,bool fault=false)
        {
            var before=JsonSerializer.SerializeToElement(Checkpoint());var selected=JsonSerializer.SerializeToElement(session.Selected);var roster=Cache();long? token=(long?)fixedProperty.GetValue(session.Selected);
            long now=DateTimeOffset.UtcNow.ToUnixTimeSeconds();stream.SetLength(0);stream.Position=0;
            if(fault)Sql("CREATE TRIGGER clone_visual_fault BEFORE UPDATE ON cn100_world FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='isolated clone visual failure'");
            try{await(Task)core.Invoke(game,[stream,session,"clone-store-source",(ushort)19,body,null,null])!;}finally{if(fault)Sql("DROP TRIGGER clone_visual_fault");}
            using var capture=new MemoryStream(stream.ToArray(),false);var frames=new List<byte[]>();while(capture.Position<capture.Length)frames.Add(await Wire.ReadServerFrameAsync(capture,CancellationToken.None));
            var after=JsonSerializer.SerializeToElement(Checkpoint());long delta=after.GetProperty("Revision").GetInt64()-before.GetProperty("Revision").GetInt64();
            if(delta!=(saved?1:0))throw new InvalidOperationException("Original clone save boundary "+name);
            if(!saved&&!JsonNode.DeepEquals(JsonNode.Parse(before.GetRawText()),JsonNode.Parse(after.GetRawText())))throw new InvalidOperationException("Rejected source changed durable state");
            if(frames.Count!=(saved?5:1))throw new InvalidOperationException("Original clone complete core frame count "+name+":"+frames.Count);
            if(saved){savedCount++;var state=JsonNode.Parse(session.Selected!.StateJson)!.AsObject();if(state["unknown_clone_state"] is not JsonObject)throw new InvalidOperationException("Original unknown state lost");}
            frameCount+=frames.Count;
            cases.Add(new{Name=name,Now=now,Body=body,Before=before,After=after,Selected=selected,SelectedAfter=JsonSerializer.SerializeToElement(session.Selected),RosterBefore=roster,RosterAfter=Cache(),FixedRevision=token,Frames=frames,Saved=saved,Fault=fault});
        }
        for(ushort part=0;part<8;part++)
        {
            Seed(part);var clones=Clones(part);long donor=Donor(part);
            await Step($"inherit-{part}",Move(1,0,clones[0],3,part,donor),true);
            if(CharStore.CloneVisual(session.Selected!,part,clones[0])!=donor)throw new InvalidOperationException("Original direct donor lost");
            await Step($"chain-{part}",Move(1,1,clones[1],3,part,clones[0]),true);
            if(CharStore.CloneVisual(session.Selected!,part,clones[1])!=donor)throw new InvalidOperationException("Original chain donor lost");
            await Step($"unequip-{part}",Move(3,part,clones[1],1,10,0),true);
            if(session.Selected!.StateJson.Contains("worn_clone_visuals",StringComparison.Ordinal))throw new InvalidOperationException("Original empty clone map not removed");
        }
        Seed(0);var first=Clones(0);long normal=Donor(0);
        await Step("wrong-current-item",Move(1,0,first[1],3,0,normal),false);
        await Step("wrong-part",Move(1,0,first[0],3,1,0),false);
        await Step("excess-count",Move(1,0,first[0],3,0,normal,2),false);
        await Step("world-trigger-rollback",Move(1,0,first[0],3,0,normal),false,true);
        await Step("retry-after-rollback",Move(1,0,first[0],3,0,normal),true);
        await Step("repeat-old-request",Move(1,0,first[0],3,0,normal),false);
        await Step("normal-clears-visual",Move(1,0,normal,3,0,first[0]),true);
        if(session.Selected!.StateJson.Contains("worn_clone_visuals",StringComparison.Ordinal))throw new InvalidOperationException("Original ordinary wear kept clone map");
        var account=Checkpoint();
        File.WriteAllBytes(output,JsonSerializer.SerializeToUtf8Bytes(new{Schema=1,SourceCommit=NativeCloneVisualOracle.Source,Owner=owner,Cases=cases,Commands=cases.Count,Saved=savedCount,Frames=frameCount,Final=account}));
        Console.WriteLine($"CSHARP_CLONE_VISUAL_FD72_STORE_PASS commands={cases.Count} saved={savedCount} frames={frameCount}");
    }
}
