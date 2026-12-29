using FreshRoot;
using MySqlConnector;
using System.Reflection;
using System.Text;
using System.Text.Json;
using System.Text.Json.Nodes;

internal static class NativeStaleGround
{
    const BindingFlags Private=BindingFlags.Instance|BindingFlags.NonPublic;
    const string Pin="fd72e69992bcdf9cf46257469944832420df8a28";
    internal static async Task Read(string output,bool network=false)
    {
        string Required(string name)=>Environment.GetEnvironmentVariable(name)??throw new InvalidDataException("Explicit stale ground environment required");
        bool Hex(string value,string prefix,int length)=>value.StartsWith(prefix,StringComparison.Ordinal)&&value.Length==prefix.Length+length&&value[prefix.Length..].All(char.IsAsciiHexDigitLower);
        string owner=Required("RUST_STALE_GROUND_ACCOUNT"),user=Required("RUST_STALE_GROUND_SQL_USER"),password=Required("RUST_STALE_GROUND_LOGIN_PASSWORD"),mac=Required("RUST_STALE_GROUND_MAC"),connection=Required("CN100_MYSQL_CONNECTION");
        var options=new MySqlConnectionStringBuilder(connection);
        if(Required("SOURCE_COMMIT")!=Pin||options.Server!="127.0.0.1"||options.Port!=33360||options.UserID!=user||!Hex(user,"cn100_audit_",12)||!Hex(owner,"groundfd72_",8)||!Hex(password,"",48)||!Hex(options.Password,"",48)||!Hex(mac,"",12)||!options.Database.StartsWith("dnf100_groundfd72_source_",StringComparison.Ordinal)||!options.Database["dnf100_groundfd72_source_".Length..].All(char.IsAsciiDigit))throw new InvalidDataException("Dedicated stale ground schema required");
        string folder=Path.GetDirectoryName(output)!;string client=Path.Combine(folder,"isolated-factory-client");Directory.CreateDirectory(client);SoloLogin.ConfigureRemoteClientDirectory(client);
        if(ModCatalog.Data.Kinds.Count!=0||ModCatalog.Data.Binding.Count!=0)throw new InvalidDataException("Original factory profile required");
        var config=new AppConfig();CharStore.InitializeMySql(config);var log=new FileLog(Path.Combine(folder,"source-log"));var store=new CharStore(config,log,Path.Combine(folder,"source-world"));
        if(store.Counts()!=(0,0)||!store.CreateAccount(owner,password))throw new InvalidOperationException("Fresh isolated account required");
        var main=store.CreateCharacter(owner,"地面实例",0,0,0)??throw new InvalidOperationException("Unique main required");
        var commit=typeof(CharStore).GetMethod("CommitCharacterState",Private,null,[typeof(CharRow),typeof(string),typeof(int)],null)!;
        var state=JsonNode.Parse(main.StateJson)!.AsObject();state["tutorial_finished"]=true;state["unknown_ground_state"]=new JsonObject{["keep+"]=new JsonArray("迟到<&",7,true)};
        if(commit.Invoke(store,[main,state.ToJsonString(),5]) is not CharRow)throw new InvalidOperationException("Original seed rejected");
        using var sql=new MySqlConnection(connection);sql.Open();
        object Checkpoint(){
            JsonArray Rows(string table){using var q=new MySqlCommand("SELECT snapshot_json FROM "+table+" ORDER BY ordinal_value",sql);using var r=q.ExecuteReader();var result=new JsonArray();while(r.Read())result.Add(JsonNode.Parse(r.GetString(0)));return result;}
            long revision;JsonNode globals;using(var q=new MySqlCommand("SELECT revision,globals_json FROM cn100_world WHERE singleton=1",sql))using(var r=q.ExecuteReader()){r.Read();revision=r.GetInt64(0);globals=JsonNode.Parse(r.GetString(1))!;}
            var documents=new JsonArray();using(var q=new MySqlCommand("SELECT document_key,revision,payload FROM cn100_documents ORDER BY document_key",sql))using(var r=q.ExecuteReader())while(r.Read())documents.Add(new JsonObject{["Key"]=r.GetString(0),["Revision"]=r.GetInt64(1),["Payload"]=JsonNode.Parse(r.GetString(2))});
            return new{Revision=revision,Globals=globals,Accounts=Rows("cn100_accounts"),Rows=Rows("cn100_characters"),Documents=documents};
        }
        long initialNow=DateTimeOffset.UtcNow.ToUnixTimeMilliseconds();var initial=JsonSerializer.SerializeToElement(Checkpoint());
        var pending=new AuthPending();var auth=new AuthHttpHost(store,log,pending);
        var login=((int,object))typeof(AuthHttpHost).GetMethod("Login",Private)!.Invoke(auth,[JsonSerializer.SerializeToUtf8Bytes(new{account=owner,password,mac}),null])!;
        if(login.Item1!=200)throw new InvalidOperationException("Original HTTP login rejected");
        var game=new GameServer(config,store,log,pending);using var stream=new MemoryStream();var session=new GameSession{Stream=stream,GamePort=10019,Perks=SoloPerks.Legacy,IsLoopback=true};
        var dispatch=typeof(GameServer).GetMethod("DispatchAsync",Private)!;var pickup=typeof(GameServer).GetMethod("HandleDungeonPickupAsync",Private)!;var current=typeof(GameServer).GetMethod("CurrentPlayer",Private)!;
        async Task<byte[][]> Frames(){using var captured=new MemoryStream(stream.ToArray(),false);var frames=new List<byte[]>();while(captured.Position<captured.Length)frames.Add(await Wire.ReadServerFrameAsync(captured,CancellationToken.None));return frames.ToArray();}
        async Task<byte[][]> Call(ushort opcode,byte[] body){stream.SetLength(0);stream.Position=0;await(Task)dispatch.Invoke(game,[stream,session,"stale-ground-source",opcode,body])!;return await Frames();}
        await Call(585,new byte[8].Concat(Encoding.ASCII.GetBytes(mac)).ToArray());await Call(8,[]);await Call(4,[0,0]);
        var entryWorld=JsonSerializer.SerializeToNode(Checkpoint())!;var arad=JsonNode.Parse(entryWorld["Globals"]!["AdventureAccounts"]![owner]!["AradState"]!.GetValue<string>())!["Campaign"]!;
        var entryEntropy=new{LimitRegion=arad["LimitRegion"]!.GetValue<int>(),DailyAttributes=arad["DailyAttributes"]!.DeepClone(),Formation=arad["Formation"]!.DeepClone()};
        var area=new byte[10];BitConverter.GetBytes(38u).CopyTo(area,0);area[4]=2;BitConverter.GetBytes((ushort)300).CopyTo(area,5);BitConverter.GetBytes((ushort)250).CopyTo(area,7);area[9]=5;
        await Call(36,area);await Call(16,[3,0,0,0,0]);await Call(37,[]);
        if(session.Selected?.Id!=main.Id||session.Phase!="Dungeon"||session.DungeonId!=3||session.MapId==0||!(bool)current.Invoke(game,[session])!)throw new InvalidOperationException("Original ordinary entry required");
        var publications=new List<byte[]>();DungeonGroundDrop? gold=null;
        // Qualify only an actually published instance. An empty original RNG
        // run is retired and another legal entry is attempted without changing
        // drop rates, inventory, fatigue or any server eligibility.
        for(int attempt=0;attempt<24 && gold==null;attempt++){
            publications.Clear();
            foreach(var actor in Packets.BaseRoomMonsters(session.MapId)){
                publications.AddRange(await Call(39,BitConverter.GetBytes((uint)actor.Item1)));
                gold=session.GroundDrops.Values.FirstOrDefault(drop=>drop.Item==0&&drop.Count>0&&drop.CoinSource==null);
                if(gold!=null)break;
            }
            if(gold==null && attempt<23){await Call(42,[]);await Call(36,area);await Call(16,[3,0,0,0,0]);await Call(37,[]);}
        }
        if(gold==null)throw new InvalidOperationException("Original bounded legal entries did not publish a gold instance");        if(!publications.Any(frame=>frame[0]==0&&BitConverter.ToUInt16(frame,1)==38&&frame.Length>=24&&Enumerable.Range(0,BitConverter.ToUInt16(frame,18)).Any(index=>20+161*index+4<=frame.Length&&BitConverter.ToUInt32(frame,20+161*index)==gold.Key)))throw new InvalidOperationException("Original N38 publication witness required");
        if(network){
            var result=await NativeStaleGroundNetwork.Run(game,session,store,Call,Checkpoint,gold,publications,owner,initialNow,initial,entryEntropy,area);
            typeof(GameServer).GetMethod("UnregisterOnline",Private)!.Invoke(game,[session]);
            File.WriteAllBytes(output,JsonSerializer.SerializeToUtf8Bytes(result));return;
        }
        object View()=>new{session.Phase,session.Account,session.Selected,session.MapId,GroundDrops=session.GroundDrops.Values.ToArray()};
        var cases=new List<object>();uint map=session.MapId;var selected=session.Selected;byte[] body=BitConverter.GetBytes(gold.Key);
        async Task Step(string name,bool full,bool intercept,byte[]? request=null){
            Console.WriteLine("STALE_GROUND_CASE "+name);var before=JsonSerializer.SerializeToElement(Checkpoint());var runtime=JsonSerializer.SerializeToElement(View());bool owns=(bool)current.Invoke(game,[session])!;var data=request??body;
            stream.SetLength(0);stream.Position=0;bool? handled=null;if(full)await(Task)dispatch.Invoke(game,[stream,session,"stale-ground-source",(ushort)43,data])!;else handled=await(Task<bool>)pickup.Invoke(game,[stream,session,data])!;
            var frames=await Frames();var after=JsonSerializer.SerializeToElement(Checkpoint());var next=JsonSerializer.SerializeToElement(View());
            if(intercept){if(!JsonNode.DeepEquals(JsonNode.Parse(before.GetRawText()),JsonNode.Parse(after.GetRawText()))||!JsonNode.DeepEquals(JsonNode.Parse(runtime.GetRawText()),JsonNode.Parse(next.GetRawText()))||frames.Length!=1||frames[0][0]!=1||BitConverter.ToUInt16(frames[0],1)!=43||!frames[0].AsSpan(16).SequenceEqual(new byte[]{0,(byte)(full&&!owns&&selected!=null&&session.Selected!=null?20:22),0}))throw new InvalidOperationException("Original stale rejection changed assets/runtime or prefix");}
            cases.Add(new{Name=name,Mode=full?"dispatch":"helper",Body=data,Before=before,After=after,Runtime=runtime,RuntimeAfter=next,CurrentOwner=owns,Intercept=intercept,SourceHandled=handled,Frames=frames});
            session.Selected=selected;session.Account=owner;session.Phase="Dungeon";session.MapId=map;
        }
        foreach(string phase in new[]{"Town","DungeonSelect","Roster","CharacterList"}){session.Phase=phase;await Step("phase-"+phase.ToLowerInvariant(),false,true);}
        session.MapId=0;await Step("zero-map",false,true);session.MapId=map+1;await Step("different-map",false,true);
        session.Selected=null;await Step("no-selected-helper",false,true);session.Account=owner+"_foreign";await Step("foreign-account-helper",false,true);session.Account=null;await Step("no-account-helper",false,true);
        session.Phase="Town";await Step("trailing-body-town",false,true,[..body,7,8]);
        session.Phase="Town";await Step("phase-town-dispatch",true,true);session.Selected=null;await Step("no-selected-dispatch",true,true);
        session.Account=owner+"_foreign";await Step("foreign-account-outer-guard",true,true);session.Account=null;await Step("no-account-outer-guard",true,true);
        await Step("unknown-key-original-branch",false,false,BitConverter.GetBytes(uint.MaxValue));await Step("short-original-branch",false,false,body[..3]);
        await Step("original-valid-retry",true,false);selected=session.Selected=store.FindCharacter(main.Id);await Step("original-valid-repeat",true,false);
        if(!session.GroundDrops[gold.Key].Picked)throw new InvalidOperationException("Original retry did not consume original instance");session.Phase="Town";await Step("picked-instance-stale",false,true);
        typeof(GameServer).GetMethod("UnregisterOnline",Private)!.Invoke(game,[session]);
        File.WriteAllBytes(output,JsonSerializer.SerializeToUtf8Bytes(new{Schema=1,SourceCommit=Pin,Owner=owner,Published=gold,PublicationFrames=publications,Cases=cases}));
        Console.WriteLine($"CSHARP_STALE_GROUND_PASS cases={cases.Count} rejected=15 published=actual39 retry=original-instance");
    }
}
