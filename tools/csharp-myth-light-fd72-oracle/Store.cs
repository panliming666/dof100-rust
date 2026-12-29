using System.Reflection;
using System.Text;
using System.Text.Json;
using System.Text.Json.Nodes;
using FreshRoot;
using MySqlConnector;

internal static class NativeMythLightFd72Source
{
    private const BindingFlags Private=BindingFlags.Instance|BindingFlags.NonPublic;
    internal static async Task Read(string output,bool repairOnly=false)
    {
        string Required(string key)=>Environment.GetEnvironmentVariable(key)??throw new InvalidOperationException("Explicit isolated environment required");
        bool Hex(string value,string prefix,int count)=>value.StartsWith(prefix)&&value.Length==prefix.Length+count&&value[prefix.Length..].All(c=>c is >= '0' and <= '9' or >= 'a' and <= 'f');
        string owner=Required("RUST_MYTH_LIGHT_FD72_ACCOUNT"),password=Required("RUST_MYTH_LIGHT_FD72_LOGIN_PASSWORD"),mac=Required("RUST_MYTH_LIGHT_FD72_MAC"),connection=Required("CN100_MYSQL_CONNECTION");
        var options=new MySqlConnectionStringBuilder(connection);
        if(options.Server!="127.0.0.1"||options.Port!=33360||!Hex(options.UserID,"cn100_audit_",12)||!Hex(options.Password,"",48)||!Hex(owner,"mythfd72_",8)||!Hex(password,"",48)||!Hex(mac,"",12)||!options.Database.StartsWith("dnf100_mythfd72_source_")||!options.Database["dnf100_mythfd72_source_".Length..].All(char.IsAsciiDigit))throw new InvalidOperationException("Isolated fd72 warehouse schema required");
        var metadata=NativeMythLightFd72Metadata.Read();output=Path.GetFullPath(output);Directory.CreateDirectory(Path.GetDirectoryName(output)!);
        var config=new AppConfig();CharStore.InitializeMySql(config);var log=new FileLog(Path.Combine(Path.GetDirectoryName(output)!,"source-log"));
        string world=Path.Combine(Path.GetDirectoryName(output)!,"source-world");var store=new CharStore(config,log,world);
        if(store.Counts()!=(0,0)||!store.CreateAccount(owner,password)||!store.CreateAccount(owner+"_peer",password))throw new InvalidOperationException("Fresh source accounts required");
        var main=store.CreateCharacter(owner,"神光主角",0,0,0)??throw new InvalidOperationException("Unique main required");
        var sibling=store.CreateCharacter(owner,"神光副角",0,1,0)??throw new InvalidOperationException("Unique sibling required");
        var foreign=store.CreateCharacter(owner+"_peer","神光异户",0,0,0)??throw new InvalidOperationException("Unique foreign role required");
        var commit=typeof(CharStore).GetMethod("CommitCharacterState",Private,null,[typeof(CharRow),typeof(string),typeof(int)],null)!;
        CharRow Save(CharRow row,Action<JsonObject> edit,int? level=null){var state=JsonNode.Parse(row.StateJson)!.AsObject();edit(state);return (CharRow?)commit.Invoke(store,[row,state.ToJsonString(),level??row.Level])??throw new InvalidOperationException("Original fixture commit rejected");}
        foreach(var actor in new[]{main,foreign})
        {
            var ready=Save(store.FindCharacter(actor.Id)!,state=>{state["gold"]=3_000_000;state["cera"]=50000;state["tutorial_finished"]=true;state["inventory"]=new JsonArray(new JsonArray(363,3033,23));},60);
            var created=store.CreateAccountCargo(ready)??throw new InvalidOperationException("Original paid warehouse creation required");
            var upgraded=store.UpgradeAccountCargo(created)??throw new InvalidOperationException("Original paid warehouse upgrade required");
            if(store.AccountCargoCapacity(actor.AccountId)!=8||CharStore.GetGold(upgraded)!=900000)throw new InvalidOperationException("Original warehouse qualification and gold payment required");
        }
        var otherReady=Save(store.FindCharacter(foreign.Id)!,state=>state["inventory"]=new JsonArray(new JsonArray(121,490023249,4),new JsonArray(363,3033,23)));
        if(store.MoveAccountCargo(otherReady,true,121,0,4,490023249).Row==null)throw new InvalidOperationException("Original foreign warehouse setup required");
        using var sql=new MySqlConnection(connection);sql.Open();
        JsonArray Table(string table){using var query=new MySqlCommand("SELECT snapshot_json FROM "+table+" ORDER BY ordinal_value",sql);using var rows=query.ExecuteReader();var result=new JsonArray();while(rows.Read())result.Add(JsonNode.Parse(rows.GetString(0)));return result;}
        JsonObject Checkpoint(){long revision;JsonNode globals;using(var query=new MySqlCommand("SELECT revision,globals_json FROM cn100_world WHERE singleton=1",sql))using(var row=query.ExecuteReader()){row.Read();revision=row.GetInt64(0);globals=JsonNode.Parse(row.GetString(1))!;}var documents=new JsonArray();using(var query=new MySqlCommand("SELECT document_key,revision,payload FROM cn100_documents ORDER BY document_key",sql))using(var rows=query.ExecuteReader())while(rows.Read())documents.Add(new JsonObject{["Key"]=rows.GetString(0),["Revision"]=rows.GetInt64(1),["Payload"]=JsonNode.Parse(rows.GetString(2))});return new JsonObject{["Revision"]=revision,["Globals"]=globals,["Accounts"]=Table("cn100_accounts"),["Rows"]=Table("cn100_characters"),["Documents"]=documents};}
        var baseline=Checkpoint();
        void Restore(){
            foreach(string table in new[]{"cn100_characters","cn100_accounts","cn100_documents"})new MySqlCommand("DELETE FROM "+table,sql).ExecuteNonQuery();
            int ordinal=0;foreach(var account in baseline["Accounts"]!.AsArray()){using var insert=new MySqlCommand("INSERT INTO cn100_accounts(account_id,ordinal_value,snapshot_json) VALUES(@id,@ordinal,@json)",sql);insert.Parameters.AddWithValue("id",account!["Id"]!.GetValue<string>());insert.Parameters.AddWithValue("ordinal",ordinal++);insert.Parameters.AddWithValue("json",account.ToJsonString());insert.ExecuteNonQuery();}
            ordinal=0;foreach(var role in baseline["Rows"]!.AsArray()){var row=role!.Deserialize<CharRow>()!;using var insert=new MySqlCommand("INSERT INTO cn100_characters(character_id,account_id,slot_value,character_name,ordinal_value,snapshot_json) VALUES(@id,@owner,@slot,@name,@ordinal,@json)",sql);insert.Parameters.AddWithValue("id",row.Id);insert.Parameters.AddWithValue("owner",row.AccountId);insert.Parameters.AddWithValue("slot",row.Slot);insert.Parameters.AddWithValue("name",row.Name);insert.Parameters.AddWithValue("ordinal",ordinal++);insert.Parameters.AddWithValue("json",role.ToJsonString());insert.ExecuteNonQuery();}
            foreach(var document in baseline["Documents"]!.AsArray()){using var insert=new MySqlCommand("INSERT INTO cn100_documents(document_key,revision,payload) VALUES(@key,@revision,@payload)",sql);insert.Parameters.AddWithValue("key",document!["Key"]!.GetValue<string>());insert.Parameters.AddWithValue("revision",document["Revision"]!.GetValue<long>());insert.Parameters.AddWithValue("payload",document["Payload"]!.ToJsonString());insert.ExecuteNonQuery();}
            using var update=new MySqlCommand("UPDATE cn100_world SET revision=@revision,globals_json=@globals WHERE singleton=1",sql);update.Parameters.AddWithValue("revision",baseline["Revision"]!.GetValue<long>());update.Parameters.AddWithValue("globals",baseline["Globals"]!.ToJsonString());update.ExecuteNonQuery();
        }
        GameServer? game=null;GameSession? session=null;MemoryStream? stream=null;
        var dispatch=typeof(GameServer).GetMethod("DispatchAsync",Private)!;var core=typeof(GameServer).GetMethod("DispatchCoreAsync",Private)!;
        void Close(){if(game!=null&&session!=null)typeof(GameServer).GetMethod("UnregisterOnline",Private)!.Invoke(game,[session]);stream?.Dispose();session=null;game=null;}
        async Task Setup(long item,long quantity=3,long stored=0,bool full=false,Action<JsonObject>? edit=null){
            Close();Restore();store=new CharStore(config,log,world);
            CharRow Give(long amount)=>Save(store.FindCharacter(main.Id)!,state=>{state["inventory"]=amount==0?new JsonArray(new JsonArray(363,3033,23)):new JsonArray(new JsonArray(121,item,amount),new JsonArray(363,3033,23));state["personal_cargo_items"]=new JsonArray(new JsonArray(0,6002,7));state["future_asset_state"]=new JsonObject{["keep"]="opaque"};});
            if(stored>0){var ready=Give(stored);if(store.MoveAccountCargo(ready,true,121,0,(uint)stored,item).Row==null)throw new InvalidOperationException("Original source cargo setup required");}
            if(full)for(int slot=0;slot<8;slot++){var ready=Save(store.FindCharacter(main.Id)!,state=>state["inventory"]=new JsonArray(new JsonArray(66,6002,1),new JsonArray(363,3033,23)));if(store.MoveAccountCargo(ready,true,66,slot,1,6002).Row==null)throw new InvalidOperationException("Original full cargo setup required");}
            Give(quantity);if(edit!=null)Save(store.FindCharacter(main.Id)!,edit);
            var pending=new AuthPending();var auth=new AuthHttpHost(store,log,pending);var login=(ValueTuple<int,object>)typeof(AuthHttpHost).GetMethod("Login",Private)!.Invoke(auth,[JsonSerializer.SerializeToUtf8Bytes(new{account=owner,password,mac}),null])!;
            if(login.Item1!=200)throw new InvalidOperationException("Original HTTP login required");
            stream=new MemoryStream();game=new GameServer(config,store,log,pending);session=new GameSession{Stream=stream,GamePort=10019,Perks=SoloPerks.Legacy,IsLoopback=true};
            foreach(var command in new(ushort Op,byte[] Body)[]{(585,new byte[8].Concat(Encoding.ASCII.GetBytes(mac)).ToArray()),(8,[]),(4,[0,0])})await(Task)dispatch.Invoke(game,[stream,session,"myth-light-fd72",command.Op,command.Body])!;
            if(session.Selected?.Id!=main.Id||session.Phase!="Town")throw new InvalidOperationException("Original C4 selected owner required");
        }
        byte[] Body(long item,bool deposit,uint count,int from=121,int target=0,int custody=12,uint second=0){var body=new byte[28];body[0]=(byte)(deposit?0:custody);BitConverter.GetBytes((ushort)from).CopyTo(body,1);BitConverter.GetBytes((uint)item).CopyTo(body,3);BitConverter.GetBytes(count).CopyTo(body,7);body[11]=(byte)(deposit?custody:0);BitConverter.GetBytes((ushort)target).CopyTo(body,12);BitConverter.GetBytes(second).CopyTo(body,14);return body;}
        var property=typeof(CharRow).GetProperty("FixedMaterialRevision",BindingFlags.Instance|BindingFlags.Public|BindingFlags.NonPublic)!;
        var cases=new List<object>();
        async Task Case(string name,long item,bool deposit,uint count,bool success,int from=121,int target=0,bool resync=false,string? fault=null,int custody=12,uint second=0){
            Console.WriteLine("MYTH_LIGHT_FD72_CASE "+name);var before=Checkpoint();var selected=JsonSerializer.SerializeToElement(session!.Selected);var current=JsonSerializer.SerializeToElement(store.FindCharacter(main.Id));var token=property.GetValue(session.Selected);var currentToken=property.GetValue(store.FindCharacter(main.Id));bool raw=store.FindCharacter(main.Id)!.StateJson==session.Selected!.StateJson;
            if(fault!=null)new MySqlCommand("CREATE TRIGGER account_box_guard BEFORE UPDATE ON "+fault+" FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='fixture'",sql).ExecuteNonQuery();
            long now=DateTimeOffset.UtcNow.ToUnixTimeSeconds();stream!.SetLength(0);stream.Position=0;byte[] body=Body(item,deposit,count,from,target,custody,second);
            try{await(Task)core.Invoke(game,[stream,session,"myth-light-fd72",(ushort)19,body,null!,null!])!;}finally{if(fault!=null)new MySqlCommand("DROP TRIGGER account_box_guard",sql).ExecuteNonQuery();}
            var frames=new List<byte[]>();stream.Position=0;while(stream.Position<stream.Length)frames.Add(await Wire.ReadServerFrameAsync(stream,CancellationToken.None));var after=Checkpoint();
            if(frames.Count!=(success?(custody==0?2:3):resync?3:1)||frames[0][0]!=1||BitConverter.ToUInt16(frames[0],1)!=19||frames[0][16]!=(success?1:0))throw new InvalidOperationException("Original warehouse frame boundary changed");
            if(after["Revision"]!.GetValue<long>()!=before["Revision"]!.GetValue<long>()+(success?1:0)||!success&&!JsonNode.DeepEquals(before,after))throw new InvalidOperationException("Original warehouse durable boundary changed");
            cases.Add(new{Name=name,Item=item,Body=body,Now=now,Selected=selected,CurrentBefore=current,SelectedFixedRevision=token,CurrentFixedRevision=currentToken,RawMatchesCurrent=raw,Before=before,After=after,FinalSelected=JsonSerializer.SerializeToElement(session.Selected),Success=success,Resync=resync,FaultTable=fault,Frames=frames});
        }
        const long item=490023249;
        if(!repairOnly){
        foreach(int custody in new[]{12,2}){
            string suffix=custody==12?"-account":"-personal";int cargoSlot=custody==12?0:1;
            await Setup(item);await Case("deposit"+suffix,item,true,1,true,target:cargoSlot,custody:custody);await Case("repeat-deposit"+suffix,item,true,1,true,target:cargoSlot,custody:custody);
            await Case("withdraw"+suffix,item,false,1,true,cargoSlot,122,custody:custody);await Case("repeat-withdraw"+suffix,item,false,1,true,cargoSlot,122,custody:custody);await Case("empty-withdraw"+suffix,item,false,1,false,cargoSlot,122,custody:custody);
            await Case("auto-deposit"+suffix,item,true,1,true,121,ushort.MaxValue,custody:custody);await Case("auto-withdraw"+suffix,item,false,1,true,cargoSlot,ushort.MaxValue,custody:custody);
        }
        await Setup(item);await Case("main-split",item,true,1,true,121,122,custody:0);await Case("main-repeat",item,true,1,true,121,122,custody:0,second:(uint)item);
        await Case("main-drag-merge",item,true,0,true,121,122,custody:0,second:(uint)item);await Case("main-empty-reverse",0,true,0,true,121,122,custody:0,second:(uint)item);
        await Case("main-wrong-tab",item,true,1,false,121,65,custody:0);await Case("main-stale-codes",0,true,0,false,121,122,resync:true,custody:0);
        foreach(int custody in new[]{12,2,0}){
            string suffix=custody==12?"-account":custody==2?"-personal":"-main";int target=custody==0?122:custody==2?1:0;
            await Setup(item);await Case("role-save-failure"+suffix,item,true,1,false,121,target,fault:"cn100_characters",custody:custody);
            await Setup(item);await Case("world-save-failure"+suffix,item,true,1,false,121,target,fault:"cn100_world",custody:custody);
            await Setup(item);Save(store.FindCharacter(main.Id)!,state=>state["gold"]=CharStore.GetGold(store.FindCharacter(main.Id)!)+1);await Case("stale-raw"+suffix,item,true,1,false,121,target,custody:custody);
            await Setup(item);foreach(int delta in new[]{1,-1})Save(store.FindCharacter(sibling.Id)!,state=>{var fixedRow=state["inventory"]!.AsArray().Single(row=>row![0]!.GetValue<int>()==363)!;fixedRow[2]=fixedRow[2]!.GetValue<long>()+delta;});await Case("stale-hidden"+suffix,item,true,1,false,121,target,custody:custody);
            await Setup(item);var fresh=store.FindCharacter(main.Id)!;var advanced=(CharRow?)commit.Invoke(store,[fresh,fresh.StateJson,61])??throw new InvalidOperationException("Original header setup required");if(advanced.StateJson!=session!.Selected!.StateJson||advanced.Level!=61||session.Selected.Level!=60)throw new InvalidOperationException("Original raw-equal stale header required");await Case("old-header"+suffix,item,true,1,true,121,target,custody:custody);
            await Setup(item,edit:state=>state["inventory_locks"]=new JsonObject{["121"]=false});await Case("source-locked"+suffix,item,true,1,false,121,target,custody:custody);
            await Setup(item,edit:state=>state["inventory_locks"]=new JsonObject{[(custody==0?122:custody==2?131073:131072).ToString()]=true});await Case("target-locked"+suffix,item,true,1,false,121,target,custody:custody);
        }
        foreach(int custody in new[]{12,2}){await Setup(item);await Case(custody==12?"count-resync-account":"count-resync-personal",item,true,4,false,resync:true,target:custody==2?1:0,custody:custody);}
        if(cases.Count!=43)throw new InvalidOperationException("All original MythLight custody cases required");Close();
        }
        var repairs=repairOnly?await NativeMythLightFd72Repairs.Read(()=>Setup(item),()=>store,Checkpoint,commit,main.Id,sql):Array.Empty<object>();
        Close();
        var profiles=repairOnly?NativeSelectedProfilesFd72.Read(store.FindCharacter(main.Id)!):Array.Empty<object>();
        var network=await NativeMythLightFd72Network.Read(config,store,log,connection,owner,password,mac,repairOnly);
        File.WriteAllText(output,JsonSerializer.Serialize(new{SourceCommit=NativeMythLightFd72Metadata.Source,Owner=owner,RepairOnly=repairOnly,Metadata=metadata,Cases=cases,Repairs=repairs,SelectedProfiles=profiles,Network=network}));
        if(!repairOnly)Console.WriteLine("CSHARP_MYTH_LIGHT_FD72_STORE_PASS cases=43 template=1");
    }
}
