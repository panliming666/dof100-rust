using System.Reflection;
using System.Text;
using System.Text.Json;
using System.Text.Json.Nodes;
using System.Text.RegularExpressions;
using FreshRoot;
using MySqlConnector;
string checkpoint="initialize";
try {
    Encoding.RegisterProvider(CodePagesEncodingProvider.Instance);
    const string pin="fd72e69992bcdf9cf46257469944832420df8a28";
    const BindingFlags hidden=BindingFlags.Instance|BindingFlags.NonPublic;
    bool encoding=args.Length==2&&args[1]=="--encoding";
    if((args.Length!=1&&!encoding)||Environment.Version.Major!=10||Environment.GetEnvironmentVariable("SOURCE_COMMIT")!=pin)throw new InvalidDataException("Fixed original source");
    string connection=Environment.GetEnvironmentVariable("CN100_MYSQL_CONNECTION")??"",secret=Environment.GetEnvironmentVariable("CN100_SYNTHETIC_LOGIN_SECRET")??"",mac=Environment.GetEnvironmentVariable("CN100_BAG_PROTECTION_MAC")??"";
    var options=new MySqlConnectionStringBuilder(connection);
    if(options.Server!="127.0.0.1"||options.Port!=33360||!Regex.IsMatch(options.UserID,"^cn100_audit_[a-f0-9]{12}$")||!Regex.IsMatch(options.Database,encoding?"^dnf100_sort_encoding_source_[0-9]+$":"^dnf100_sort_replay_source_[0-9]+$")||!Regex.IsMatch(secret,"^[a-f0-9]{32}$")||!Regex.IsMatch(mac,"^[a-f0-9]{12}$"))throw new InvalidDataException("Isolated original store");
    string directory=Path.GetDirectoryName(Path.GetFullPath(args[0]))!;Directory.CreateDirectory(directory);
    var config=new AppConfig();CharStore.InitializeMySql(config);var log=new FileLog(Path.Combine(directory,"sort-source-log"));string world=Path.Combine(directory,"sort-world");var store=new CharStore(config,log,world);
    const string owner="sort_replay";
    if(store.Counts()!=(0,0)||!store.CreateAccount(owner,secret))throw new InvalidDataException("Original account creation");
    var main=store.CreateCharacter(owner,"SortReplay",0,0,0)??throw new InvalidDataException("Original character creation");
    var commit=typeof(CharStore).GetMethod("CommitCharacterState",hidden,null,[typeof(CharRow),typeof(string)],null)!;
    var dispatch=typeof(GameServer).GetMethod("DispatchTestSerializedAsync",hidden)!;
    using var sql=new MySqlConnection(connection);sql.Open();
    string Physical(){string[] Read(string query){using var q=new MySqlCommand(query,sql);using var r=q.ExecuteReader();var list=new List<string>();while(r.Read())list.Add(r.GetString(0));return list.ToArray();}return JsonSerializer.Serialize(new{Accounts=Read("SELECT snapshot_json FROM cn100_accounts ORDER BY ordinal_value,account_id"),Characters=Read("SELECT snapshot_json FROM cn100_characters ORDER BY ordinal_value,character_id"),World=Read("SELECT CONCAT(revision,':',globals_json) FROM cn100_world"),Documents=Read("SELECT CONCAT(document_key,':',revision,':',payload) FROM cn100_documents ORDER BY document_key")});}
    long Revision(){using var q=new MySqlCommand("SELECT revision FROM cn100_world",sql);return Convert.ToInt64(q.ExecuteScalar());}
    string baseline=Physical();
    void Restore(){var root=JsonSerializer.Deserialize<JsonElement>(baseline);foreach(string table in new[]{"cn100_documents","cn100_characters","cn100_accounts"})new MySqlCommand("DELETE FROM "+table,sql).ExecuteNonQuery();int ordinal=0;foreach(var raw in root.GetProperty("Accounts").EnumerateArray()){var row=JsonSerializer.Deserialize<JsonElement>(raw.GetString()!);using var q=new MySqlCommand("INSERT INTO cn100_accounts(account_id,ordinal_value,snapshot_json) VALUES(@id,@o,@j)",sql);q.Parameters.AddWithValue("id",row.GetProperty("Id").GetString());q.Parameters.AddWithValue("o",ordinal++);q.Parameters.AddWithValue("j",raw.GetString());q.ExecuteNonQuery();}ordinal=0;foreach(var raw in root.GetProperty("Characters").EnumerateArray()){var row=JsonSerializer.Deserialize<CharRow>(raw.GetString()!)!;using var q=new MySqlCommand("INSERT INTO cn100_characters(character_id,account_id,slot_value,character_name,ordinal_value,snapshot_json) VALUES(@id,@a,@s,@n,@o,@j)",sql);q.Parameters.AddWithValue("id",row.Id);q.Parameters.AddWithValue("a",row.AccountId);q.Parameters.AddWithValue("s",row.Slot);q.Parameters.AddWithValue("n",row.Name);q.Parameters.AddWithValue("o",ordinal++);q.Parameters.AddWithValue("j",raw.GetString());q.ExecuteNonQuery();}if(root.GetProperty("Documents").GetArrayLength()!=0)throw new InvalidDataException("Empty original baseline documents");var value=root.GetProperty("World")[0].GetString()!;int colon=value.IndexOf(':');using var update=new MySqlCommand("UPDATE cn100_world SET revision=@r,globals_json=@g WHERE singleton=1",sql);update.Parameters.AddWithValue("r",long.Parse(value[..colon]));update.Parameters.AddWithValue("g",value[(colon+1)..]);update.ExecuteNonQuery();}
    async Task<byte[][]> Frames(FaultStream stream){using var input=new MemoryStream(stream.ToArray());var frames=new List<byte[]>();while(input.Position<input.Length)frames.Add(await Wire.ReadServerFrameAsync(input,CancellationToken.None));return frames.ToArray();}
    byte[] Body(byte list,byte category,byte order)=>[6,0,0,0,16,list,24,category,32,order];
    var cases=new List<object>();
    (string Name,bool Sorted,bool Alias,byte List,byte Category,byte Order,int Stop)[] specs=[(Name:"main-save",Sorted:false,Alias:false,List:(byte)0,Category:(byte)2,Order:(byte)0,Stop:-1),("main-repeat",true,false,(byte)0,(byte)2,(byte)0,-1),("main-alias-repeat",true,true,(byte)0,(byte)2,(byte)0,-1),("main-order-rejected",false,false,(byte)0,(byte)2,(byte)1,-1),("main-category-rejected",false,false,(byte)0,(byte)99,(byte)0,-1),("personal-empty",false,false,(byte)2,(byte)2,(byte)0,-1),("main-frame-io",false,false,(byte)0,(byte)2,(byte)0,0),("ack-io",false,false,(byte)0,(byte)2,(byte)0,1),("first-lock-io",false,false,(byte)0,(byte)2,(byte)0,2),("later-lock-io",false,false,(byte)0,(byte)2,(byte)0,4)];
    if(encoding)specs=[("main-alias-save",false,true,0,2,0,-1)];
    foreach(var spec in specs){
        checkpoint=spec.Name;Restore();store=new CharStore(config,log,world);var row=store.FindCharacter(main.Id)!;var state=JsonNode.Parse(row.StateJson)!.AsObject();
        state["inventory"]=new JsonArray(new JsonArray(spec.Sorted?65:73,1107,2),new JsonArray(spec.Sorted?66:76,1113,1));
        state["personal_cargo_items"]=new JsonArray();state["equipment_lock"]=new JsonObject{[spec.Alias?"09":"9"]=null,["10"]=false};state["sort_lock"]=new JsonObject{[spec.Alias?"+67":"67"]=null,[spec.Alias?(encoding?"068":"066"):"68"]=true};
        if(commit.Invoke(store,[row,state.ToJsonString()])==null)throw new InvalidDataException("Original existing archive commit");
        string initial=Physical();long initialMillis=DateTimeOffset.UtcNow.ToUnixTimeMilliseconds();var pending=new AuthPending();var auth=new AuthHttpHost(store,log,pending);
        var login=(ValueTuple<int,object>)typeof(AuthHttpHost).GetMethod("Login",hidden)!.Invoke(auth,[JsonSerializer.SerializeToUtf8Bytes(new{account=owner,password=secret,mac}),null])!;if(login.Item1!=200)throw new InvalidDataException("Original HTTP proof");
        var game=new GameServer(config,store,log,pending);using var stream=new FaultStream();var s=new GameSession{Stream=stream,IsLoopback=true,GamePort=10019,Perks=SoloPerks.Legacy};
        async Task<byte[][]> Call(ushort op,byte[] body){stream.Reset(-1);var call=new object?[dispatch.GetParameters().Length];call[0]=stream;call[1]=s;call[2]="sort-replay";call[3]=op;call[4]=body;await(Task)dispatch.Invoke(game,call)!;return await Frames(stream);}
        await Call(585,new byte[8].Concat(Encoding.ASCII.GetBytes(mac)).ToArray());await Call(8,[]);await Call(637,[]);await Call(4,[0,0]);await Call(637,[]);
        if(s.Selected?.Id!=main.Id||s.Phase!="Town")throw new InvalidDataException("Original actual selected owner");
        string afterEntry=Physical();var physical=JsonSerializer.Deserialize<JsonElement>(afterEntry);string global=physical.GetProperty("World")[0].GetString()!;var campaign=JsonNode.Parse(JsonNode.Parse(global[(global.IndexOf(':')+1)..])!["AdventureAccounts"]![owner]!["AradState"]!.GetValue<string>())!["Campaign"]!;var entropy=new{LimitRegion=campaign["LimitRegion"]!.GetValue<int>(),DailyAttributes=campaign["DailyAttributes"]!.DeepClone(),Formation=campaign["Formation"]!.DeepClone()};
        var selected=s.Selected;string before=Physical();long revision=Revision(),now=DateTimeOffset.UtcNow.ToUnixTimeMilliseconds();byte[] body=Body(spec.List,spec.Category,spec.Order);stream.Reset(spec.Stop);string? error=null;
        try{var call=new object?[dispatch.GetParameters().Length];call[0]=stream;call[1]=s;call[2]="sort-replay";call[3]=(ushort)20;call[4]=body;await(Task)dispatch.Invoke(game,call)!;}catch(Exception ex){error=ex.GetBaseException().GetType().Name;}
        var frames=await Frames(stream);string after=Physical();long delta=Revision()-revision;bool save=!spec.Sorted&&spec.List==0&&spec.Category==2&&spec.Order==0;
        if(delta!=(save?1:0))throw new InvalidDataException("Original sort save count");
        if(spec.Stop>=0){if(error!="IOException"||frames.Length!=spec.Stop)throw new InvalidDataException("Original lazy send prefix");}
        else {if(error!=null)throw new InvalidDataException("Original normal response");bool accepted=spec.Order==0&&spec.Category!=99;if(frames.Any(f=>f[0]==0&&BitConverter.ToUInt16(f,1)==251)!=(accepted&&spec.List==0))throw new InvalidDataException("Original main-only lock replay");}
        typeof(GameServer).GetMethod("UnregisterOnline",hidden)!.Invoke(game,[s]);string afterClose=Physical();
        cases.Add(new{Name=spec.Name,List=spec.List,Stop=spec.Stop,Initial=initial,InitialMillis=initialMillis,AfterEntry=afterEntry,EntryEntropy=entropy,Before=before,After=after,AfterClose=afterClose,NowMillis=now,SelectedBefore=selected,SelectedAfter=s.Selected,Body=body,Frames=frames,Error=error,Saved=delta==1});
    }
    if(cases.Count!=(encoding?1:10))throw new InvalidDataException("Complete supplemental scenarios");
    File.WriteAllBytes(args[0],JsonSerializer.SerializeToUtf8Bytes(new{SourceCommit=pin,Owner=owner,Cases=cases}));File.WriteAllBytes(Path.Combine(directory,"login-proof.json"),JsonSerializer.SerializeToUtf8Bytes(new{Account=owner,LoginPassword=secret,Mac=mac}));
    if(encoding)Console.WriteLine("CSHARP_SORT_ENCODING_PASS cases=1 saves=1 actual-http=true");
    else Console.WriteLine("CSHARP_SORT_REPLAY_PASS cases=10 normal=6 io=4 saves=5 actual-http=true");
}catch(Exception ex){Console.Error.WriteLine($"CSHARP_SORT_REPLAY_FAIL checkpoint={checkpoint} type={ex.GetBaseException().GetType().Name}");if(args.Length>=1)File.WriteAllText(Path.Combine(Path.GetDirectoryName(Path.GetFullPath(args[0]))!,"source-error.log"),ex.ToString());Environment.ExitCode=1;}
sealed class FaultStream:MemoryStream {int stop=-1,writes;public void Reset(int at){stop=at;writes=0;SetLength(0);Position=0;}public override ValueTask WriteAsync(ReadOnlyMemory<byte> bytes,CancellationToken token=default){if(writes++==stop)throw new IOException("Isolated sort publication failure");return base.WriteAsync(bytes,token);}}
