using FreshRoot;
using MySqlConnector;
using System.Reflection;
using System.Text;
using System.Text.Json;
using System.Text.Json.Nodes;

internal static class NativeMonthlyCapsuleFeedback
{
    const BindingFlags Private=BindingFlags.Instance|BindingFlags.NonPublic;
    const string Pin="fd72e69992bcdf9cf46257469944832420df8a28";
    const long Capsule=490710140;
    internal static async Task Read(string output)
    {
        string Required(string name)=>Environment.GetEnvironmentVariable(name)??throw new InvalidDataException("Explicit monthly feedback environment required");
        bool Hex(string value,string prefix,int length)=>value.StartsWith(prefix,StringComparison.Ordinal)&&value.Length==prefix.Length+length&&value[prefix.Length..].All(char.IsAsciiHexDigitLower);
        string owner=Required("RUST_CAPSULE_FEEDBACK_ACCOUNT"),user=Required("RUST_CAPSULE_FEEDBACK_SQL_USER"),password=Required("RUST_CAPSULE_FEEDBACK_LOGIN_PASSWORD"),mac=Required("RUST_CAPSULE_FEEDBACK_MAC"),connection=Required("CN100_MYSQL_CONNECTION");
        var options=new MySqlConnectionStringBuilder(connection);
        if(Required("SOURCE_COMMIT")!=Pin||options.Server!="127.0.0.1"||options.Port!=33360||options.UserID!=user||!Hex(user,"cn100_audit_",12)||!Hex(owner,"capsulefb_",8)||!Hex(password,"",48)||!Hex(options.Password,"",48)||!Hex(mac,"",12)||!options.Database.StartsWith("dnf100_capsulefb_source_",StringComparison.Ordinal)||!options.Database["dnf100_capsulefb_source_".Length..].All(char.IsAsciiDigit))throw new InvalidDataException("Dedicated monthly feedback schema required");
        string directory=Path.GetDirectoryName(output)!;Directory.CreateDirectory(directory);string client=Path.Combine(directory,"isolated-factory-client");Directory.CreateDirectory(client);SoloLogin.ConfigureRemoteClientDirectory(client);
        if(ModCatalog.Data.Kinds.Count!=0||ModCatalog.Data.Binding.Count!=0)throw new InvalidDataException("Original factory profile required");
        var config=new AppConfig();CharStore.InitializeMySql(config);var log=new FileLog(Path.Combine(directory,"source-log"));var store=new CharStore(config,log,Path.Combine(directory,"source-world"));
        if(store.Counts()!=(0,0)||!store.CreateAccount(owner,password))throw new InvalidOperationException("Fresh source account required");
        var main=store.CreateCharacter(owner,"胶囊主角",0,0,0)??throw new InvalidOperationException("Unique main required");
        _=store.CreateCharacter(owner,"胶囊同户",0,1,0)??throw new InvalidOperationException("Unique sibling required");
        var commit=typeof(CharStore).GetMethod("CommitCharacterState",Private,null,[typeof(CharRow),typeof(string),typeof(int)],null)!;
        CharRow Save(CharRow row,JsonObject state,int level)=>(CharRow?)commit.Invoke(store,[row,state.ToJsonString(),level])??throw new InvalidOperationException("Original capsule setup rejected");
        var initial=JsonNode.Parse(main.StateJson)!.AsObject();initial["tutorial_finished"]=true;initial["inventory"]!.AsArray().Add(new JsonArray(363,3033,23));Save(main,initial,85);
        var pending=new AuthPending();var auth=new AuthHttpHost(store,log,pending);var login=((int,object))typeof(AuthHttpHost).GetMethod("Login",Private)!.Invoke(auth,[JsonSerializer.SerializeToUtf8Bytes(new{account=owner,password,mac}),null])!;
        if(login.Item1!=200)throw new InvalidOperationException("Original HTTP login rejected");
        var game=new GameServer(config,store,log,pending);using var stream=new MemoryStream();var session=new GameSession{Stream=stream,GamePort=10019,Perks=SoloPerks.Legacy,IsLoopback=true};
        var dispatch=typeof(GameServer).GetMethod("DispatchAsync",Private)!;var core=typeof(GameServer).GetMethod("DispatchCoreAsync",Private)!;
        async Task Call(ushort op,byte[] body)=>await(Task)dispatch.Invoke(game,[stream,session,"capsule-feedback-source",op,body])!;
        await Call(585,new byte[8].Concat(Encoding.ASCII.GetBytes(mac)).ToArray());await Call(8,[]);await Call(4,[0,0]);
        if(session.Selected?.Id!=main.Id||session.Phase!="Town")throw new InvalidOperationException("Original current owner town required");
        using var sql=new MySqlConnection(connection);sql.Open();
        object Checkpoint(){
            JsonArray Rows(string table){using var query=new MySqlCommand("SELECT snapshot_json FROM "+table+" ORDER BY ordinal_value",sql);using var reader=query.ExecuteReader();var rows=new JsonArray();while(reader.Read())rows.Add(JsonNode.Parse(reader.GetString(0)));return rows;}
            long revision;JsonNode globals;using(var query=new MySqlCommand("SELECT revision,globals_json FROM cn100_world WHERE singleton=1",sql))using(var reader=query.ExecuteReader()){reader.Read();revision=reader.GetInt64(0);globals=JsonNode.Parse(reader.GetString(1))!;}
            var documents=new JsonArray();using(var query=new MySqlCommand("SELECT document_key,revision,payload FROM cn100_documents ORDER BY document_key",sql))using(var reader=query.ExecuteReader())while(reader.Read())documents.Add(new JsonObject{["Key"]=reader.GetString(0),["Revision"]=reader.GetInt64(1),["Payload"]=JsonNode.Parse(reader.GetString(2))});
            return new{Revision=revision,Globals=globals,Accounts=Rows("cn100_accounts"),Rows=Rows("cn100_characters"),Documents=documents};
        }
        var baseline=JsonNode.Parse(store.FindCharacter(main.Id)!.StateJson)!.AsObject();var apply=typeof(GameServer).GetMethod("ApplyTicketRow",BindingFlags.Static|BindingFlags.NonPublic)!;
        void Seed(int level=85,int slot=65,Action<JsonObject>? change=null){
            var state=baseline.DeepClone().AsObject();state["inventory"]=new JsonArray(new JsonArray(slot,Capsule,2),new JsonArray(70,6002,3),new JsonArray(363,3033,23));state["exp"]=0;
            foreach(string key in new[]{"equipment_lock","sort_lock","inventory_locks","cash_item_inventory_month","skill_switch_cn"})state.Remove(key);
            change?.Invoke(state);apply.Invoke(null,[session,Save(store.FindCharacter(main.Id)!,state,level)]);session.Phase="Town";session.Town=38;session.Area=1;
        }
        byte[] Body(ushort slot=65,uint code=(uint)Capsule,uint instance=37,byte list=0,bool compact=false){
            var body=new byte[compact?10:15];BitConverter.GetBytes(slot).CopyTo(body,0);if(compact){BitConverter.GetBytes(instance).CopyTo(body,2);BitConverter.GetBytes(code).CopyTo(body,6);}else{body[2]=list;BitConverter.GetBytes(instance).CopyTo(body,3);BitConverter.GetBytes(code).CopyTo(body,7);}return body;
        }
        var cases=new List<object>();int feedbacks=0,framesTotal=0;
        async Task Step(string name,byte[] body,bool feedback,bool handled=true){
            Console.WriteLine("MONTHLY_CAPSULE_FEEDBACK_CASE "+name);long now=DateTimeOffset.UtcNow.ToUnixTimeSeconds();var before=JsonSerializer.SerializeToElement(Checkpoint());var selected=JsonSerializer.SerializeToElement(session.Selected);string phase=session.Phase;uint town=session.Town,area=session.Area;
            stream.SetLength(0);stream.Position=0;await(Task)core.Invoke(game,[stream,session,"capsule-feedback-source",(ushort)44,body,null,null])!;
            var after=JsonSerializer.SerializeToElement(Checkpoint());using var captured=new MemoryStream(stream.ToArray(),false);var frames=new List<byte[]>();while(captured.Position<captured.Length)frames.Add(await Wire.ReadServerFrameAsync(captured,CancellationToken.None));
            if(handled){if(!JsonNode.DeepEquals(JsonNode.Parse(before.GetRawText()),JsonNode.Parse(after.GetRawText()))||frames.Count!=(feedback?3:1)||frames[0][0]!=1||BitConverter.ToUInt16(frames[0],1)!=44||frames[0][16]!=0)throw new InvalidOperationException("Original capsule rejection boundary changed "+name);}
            else if(frames.Count==0||frames[0][16]!=1||session.Selected!.Level!=95)throw new InvalidOperationException("Original eligible success control changed");
            if(feedback)feedbacks++;framesTotal+=frames.Count;
            cases.Add(new{Name=name,Body=body,Now=now,Selected=selected,Phase=phase,Town=town,Area=area,CurrentOwner=true,Handled=handled,Before=before,After=after,Frames=frames});
        }
        Seed(86);await Step("over-level",Body(),true);
        Seed(95);session.Area=2;await Step("over-level-wrong-place-priority",Body(),true);
        Seed();session.Area=2;await Step("outside-seria",Body(),true);
        Seed();session.Town=39;await Step("wrong-town",Body(),true);
        Seed();session.Phase="Dungeon";await Step("non-town-phase",Body(),true);
        foreach(string key in new[]{"equipment_lock","sort_lock","inventory_locks"}){Seed(change:state=>state[key]=new JsonObject{["65"]=false});await Step("full-locked-"+key.Replace('_','-'),Body(),true);}
        Seed(86,change:state=>state["equipment_lock"]=new JsonObject{["65"]=true});session.Area=2;await Step("level-lock-place-priority",Body(),true);
        Seed(change:state=>state["equipment_lock"]=new JsonObject{["65"]=true});await Step("compact-lock-early",Body(compact:true),false);
        Seed(86);await Step("compact-over-level",Body(compact:true),true);
        Seed(86);await Step("zero-item-code-full",Body(code:0),true);
        Seed();await Step("zero-code-compact-early",Body(code:0,compact:true),false);
        Seed();await Step("wrong-list",Body(list:1),false);
        Seed();await Step("wrong-item-code",Body(code:6002),false);
        Seed();await Step("empty-slot",Body(slot:66),false);
        Seed();await Step("short-full-body",Body()[..11],false);
        Seed(change:state=>state["cash_item_inventory_month"]="200001");await Step("expired-month-hidden",Body(),false);
        Seed(86,slot:3);await Step("quickbar-over-level",Body(slot:3),true);
        Seed(slot:120);await Step("locked-capacity-position",Body(slot:120),true);
        Seed();await Step("eligible-original-success-control",Body(),false,false);
        typeof(GameServer).GetMethod("UnregisterOnline",Private)!.Invoke(game,[session]);
        File.WriteAllBytes(output,JsonSerializer.SerializeToUtf8Bytes(new{Schema=1,SourceCommit=Pin,Owner=owner,Cases=cases}));
        Console.WriteLine($"CSHARP_MONTHLY_CAPSULE_FEEDBACK_PASS cases={cases.Count} feedback={feedbacks} successControls=1");
    }
}
