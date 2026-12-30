using FreshRoot;
using MySqlConnector;
using System.Reflection;
using System.Text;
using System.Text.Json;
using System.Text.Json.Nodes;
using System.Text.RegularExpressions;

internal static class SelectionHost
{
 public static async Task Read(string output,bool authority=false)
 {
  string checkpoint="preflight";
  try{
   Encoding.RegisterProvider(CodePagesEncodingProvider.Instance);
   const BindingFlags hidden=BindingFlags.Instance|BindingFlags.NonPublic;
   const string pin="fd72e69992bcdf9cf46257469944832420df8a28";
   string connection=Environment.GetEnvironmentVariable("CN100_MYSQL_CONNECTION")??"",account=Environment.GetEnvironmentVariable("RUST_GOLDEN_CAPSULE_ACCOUNT")??"",secret=Environment.GetEnvironmentVariable("RUST_GOLDEN_CAPSULE_LOGIN_PASSWORD")??"",mac=Environment.GetEnvironmentVariable("RUST_GOLDEN_CAPSULE_MAC")??"";
   var options=new MySqlConnectionStringBuilder(connection);
   if(Environment.Version.Major!=10||Environment.GetEnvironmentVariable("SOURCE_COMMIT")!=pin||options.Server!="127.0.0.1"||options.Port!=33360||!Regex.IsMatch(options.UserID,"^cn100_audit_[a-f0-9]{12}$")||!Regex.IsMatch(options.Database,"^dnf100_golden_source_[0-9]+$")||!Regex.IsMatch(account,"^goldenfd72_[a-f0-9]{8}$")||!Regex.IsMatch(secret,"^[a-f0-9]{48}$")||!Regex.IsMatch(mac,"^[a-f0-9]{12}$"))throw new InvalidDataException("Isolated original ordinary selection host required");
   string directory=Path.GetDirectoryName(Path.GetFullPath(output))!;Directory.CreateDirectory(directory);SoloLogin.ConfigureRemoteClientDirectory(Path.Combine(directory,"factory-client"));
   var config=new AppConfig();CharStore.InitializeMySql(config);var log=new FileLog(Path.Combine(directory,"selection-source-log"));var store=new CharStore(config,log,Path.Combine(directory,"selection-source-world"));
   if(store.Counts()!=(0,0)||!store.CreateAccount(account,secret))throw new InvalidDataException("Original account setup");
   var main=store.CreateCharacter(account,"ChoiceMain",0,0,0)??throw new InvalidDataException("Original main setup");var peer=store.CreateCharacter(account,"ChoicePeer",0,1,0)??throw new InvalidDataException("Original sibling setup");
   var commit=typeof(CharStore).GetMethod("CommitCharacterState",hidden,null,[typeof(CharRow),typeof(string)],null)!;var fixedProperty=typeof(CharRow).GetProperty("FixedMaterialRevision",hidden)!;
   CharRow Archive(long box,int count,Action<JsonObject>? change=null){var row=store.FindCharacter(main.Id)!;var state=JsonNode.Parse(row.StateJson)!.AsObject();state["inventory"]=new JsonArray(new JsonArray(65,box,count),new JsonArray(70,6002,7),new JsonArray(363,3033,23));foreach(string key in new[]{"equipment_craft","unsealed","durability","change_ability","equipment_lock","inventory_locks","sort_lock"})state.Remove(key);state["selection_sentinel"]=new JsonObject{["untouched"]=new JsonArray(1,"value")};change?.Invoke(state);return(CharRow?)commit.Invoke(store,[row,state.ToJsonString()])??throw new InvalidDataException("Original archive failed");}
   using var sql=new MySqlConnection(connection);sql.Open();
   string Physical(){string[] Rows(string query){using var q=new MySqlCommand(query,sql);using var r=q.ExecuteReader();var rows=new List<string>();while(r.Read())rows.Add(r.GetString(0));return rows.ToArray();}return JsonSerializer.Serialize(new{Accounts=Rows("SELECT snapshot_json FROM cn100_accounts ORDER BY ordinal_value,account_id"),Characters=Rows("SELECT snapshot_json FROM cn100_characters ORDER BY ordinal_value,character_id"),World=Rows("SELECT CONCAT(revision,':',globals_json) FROM cn100_world"),Documents=Rows("SELECT CONCAT(document_key,':',revision,':',payload) FROM cn100_documents ORDER BY document_key")});}
   long Revision(){using var q=new MySqlCommand("SELECT revision FROM cn100_world",sql);return Convert.ToInt64(q.ExecuteScalar());}
   async Task<byte[][]> Frames(MemoryStream stream){using var input=new MemoryStream(stream.ToArray());var frames=new List<byte[]>();while(input.Position<input.Length)frames.Add(await Wire.ReadServerFrameAsync(input,CancellationToken.None));return frames.ToArray();}
   byte[] Body(long item,uint count=1,byte category=0){var body=new byte[14];BitConverter.GetBytes((ushort)65).CopyTo(body,0);BitConverter.GetBytes(count).CopyTo(body,2);body[6]=category;BitConverter.GetBytes((uint)item).CopyTo(body,8);return body;}
   checkpoint="archive";Archive(10304847,1);string initial=Physical();long initialMillis=DateTimeOffset.UtcNow.ToUnixTimeMilliseconds();
   var pending=new AuthPending();var auth=new AuthHttpHost(store,log,pending);var login=(ValueTuple<int,object>)typeof(AuthHttpHost).GetMethod("Login",hidden)!.Invoke(auth,[JsonSerializer.SerializeToUtf8Bytes(new{account,password=secret,mac}),null])!;if(login.Item1!=200)throw new InvalidDataException("Original HTTP login");
   var game=new GameServer(config,store,log,pending);using var stream=new MemoryStream();var session=new GameSession{Stream=stream,IsLoopback=true,GamePort=10019,Perks=SoloPerks.Legacy};var dispatch=typeof(GameServer).GetMethod("DispatchTestSerializedAsync",hidden)!;
   async Task<byte[][]> Call(ushort opcode,byte[] body,SelectionPrefixStream? fault=null){stream.SetLength(0);stream.Position=0;Stream target=fault??(Stream)stream;session.Stream=target;var args=new object?[dispatch.GetParameters().Length];args[0]=target;args[1]=session;args[2]="ordinary-selection";args[3]=opcode;args[4]=body;await(Task)dispatch.Invoke(game,args)!;return await Frames(fault?.Captured??stream);}
   object[] Cache()=>session.Roster.Select(row=>new{Row=row,FixedRevision=fixedProperty.GetValue(row)}).Cast<object>().ToArray();
   await Call(585,new byte[8].Concat(Encoding.ASCII.GetBytes(mac)).ToArray());await Call(8,[]);await Call(637,[]);string afterRoster=Physical();await Call(4,[0,0]);await Call(637,[]);string afterEntry=Physical();
   if(session.Selected?.Id!=main.Id||session.Phase!="Town")throw new InvalidDataException("Original selected owner");
   var world=JsonSerializer.Deserialize<JsonElement>(afterEntry).GetProperty("World")[0].GetString()!;var campaign=JsonNode.Parse(JsonNode.Parse(world[(world.IndexOf(':')+1)..])!["AdventureAccounts"]![account]!["AradState"]!.GetValue<string>())!["Campaign"]!;var entropy=new{LimitRegion=campaign["LimitRegion"]!.GetValue<int>(),DailyAttributes=campaign["DailyAttributes"]!.DeepClone(),Formation=campaign["Formation"]!.DeepClone()};
   var cases=new List<object>();var setup=new List<object>();
   async Task Prepare(long box,int amount,Action<JsonObject>? change=null){string before=Physical();var archive=Archive(box,amount,change);string afterArchive=Physical();await Call(7,[]);await Call(8,[]);await Call(637,[]);await Call(4,[0,0]);await Call(637,[]);setup.Add(new{CaseIndex=cases.Count,Before=before,Archive=archive,AfterArchive=afterArchive,After=Physical()});}
   async Task Case(string name,byte[] body,bool saved,ushort opcode=160,int? failAt=null,bool sqlDenied=false,string? beforeExternal=null,object[]? externalSteps=null){
    checkpoint=name;string before=Physical();long revision=Revision(),now=DateTimeOffset.UtcNow.ToUnixTimeMilliseconds();var selected=session.Selected!;var cache=Cache();
    if(sqlDenied)new MySqlCommand("CREATE TRIGGER selection_deny BEFORE UPDATE ON cn100_characters FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='synthetic selection persistence boundary'",sql).ExecuteNonQuery();
    using var fault=failAt.HasValue?new SelectionPrefixStream(failAt.Value):null;byte[][] frames;string? error=null;
    try{frames=await Call(opcode,body,fault);}catch(Exception failure){error=failure.GetBaseException().GetType().Name;frames=await Frames(fault?.Captured??stream);}finally{if(sqlDenied)new MySqlCommand("DROP TRIGGER selection_deny",sql).ExecuteNonQuery();}
    long delta=Revision()-revision;
    if(delta!=(saved?1:0)||error!=(failAt.HasValue?"IOException":null)||!failAt.HasValue&&(frames.Length<1||frames[0][0]!=1||BitConverter.ToUInt16(frames[0],1)!=opcode||frames[0][16]!=(saved?1:0)))throw new InvalidDataException("Original selection save/ACK boundary changed");
    cases.Add(new{Name=name,Opcode=opcode,Body=body,BeforeExternal=beforeExternal??before,ExternalSteps=externalSteps??[],RawMatchesCurrent=store.FindCharacter(selected.Id)!.StateJson==selected.StateJson,CurrentFixedRevision=fixedProperty.GetValue(store.FindCharacter(selected.Id)),Before=before,After=Physical(),SelectedBefore=selected,Selected=session.Selected,CacheBefore=cache,CacheAfter=Cache(),Phase=session.Phase,NowMillis=now,FixedRevision=fixedProperty.GetValue(selected),Saved=saved,FailAt=failAt,Error=error,SqlDenied=sqlDenied,Frames=frames});Console.WriteLine($"ORDINARY_SELECTION_HOST_CASE index={cases.Count-1} saved={saved} frames={frames.Length} io={failAt.HasValue}");
   }
   if(!authority){
   foreach(var choice in new (long Box,long Item,byte Category)[]{(10304847,10304375,0),(10304847,10304376,0),(10304848,10304375,0),(10304848,10304376,0),(10155152,10155197,0),(10155152,10155198,1)})foreach(uint amount in new uint[]{1,2}){
    await Prepare(choice.Box,(int)amount);await Case("option-"+cases.Count,Body(choice.Item,amount,choice.Category),true);await Case("spent-repeat-"+cases.Count,Body(choice.Item,amount,choice.Category),false);
   }
   await Prepare(10304847,2,s=>s["sort_lock"]=new JsonObject{["65"]=10304847});await Case("locked-source",Body(10304375),false);
   await Prepare(10304847,2);await Case("category-invalid",Body(10304375,1,1),false);await Case("batch-insufficient",Body(10304375,3),false);await Case("c510-selection",[65,0,0],false,510);
   await Prepare(10304847,2,s=>{var bag=new JsonArray();for(int slot=65;slot<=96;slot++)bag.Add(new JsonArray(slot,slot==65?10304847:6002,slot==65?2:1));for(int slot=3;slot<=8;slot++)bag.Add(new JsonArray(slot,6002,1));bag.Add(new JsonArray(363,3033,23));s["inventory"]=bag;});await Case("full-bag-whole-plan",Body(10304375,2),false);
   await Prepare(10304847,1);await Case("sql-failure",Body(10304375),false,sqlDenied:true);await Case("sql-retry",Body(10304375),true);
   for(int prefix=0;prefix<3;prefix++){
    if(prefix>0){var renewed=(ValueTuple<int,object>)typeof(AuthHttpHost).GetMethod("Login",hidden)!.Invoke(auth,[JsonSerializer.SerializeToUtf8Bytes(new{account,password=secret,mac}),null])!;if(renewed.Item1!=200)throw new InvalidDataException("Original reconnect failed");session=new GameSession{Stream=stream,IsLoopback=true,GamePort=10019,Perks=SoloPerks.Legacy};await Call(585,new byte[8].Concat(Encoding.ASCII.GetBytes(mac)).ToArray());}
    await Prepare(10304847,2);await Case("send-prefix-"+prefix,Body(10304375),true,failAt:prefix);typeof(GameServer).GetMethod("UnregisterOnline",hidden)!.Invoke(game,[session]);
   }
   }else{
    async Task External(string name,bool fixedMaterial,bool sibling,bool success){
     await Prepare(10304847,1);var beforeExternal=Physical();var steps=new List<object>();
     foreach(int delta in fixedMaterial?new[]{1,-1}:new[]{1}){
      var fresh=store.FindCharacter(sibling?peer.Id:main.Id)!;var state=JsonNode.Parse(fresh.StateJson)!.AsObject();
      if(fixedMaterial){var cell=state["inventory"]!.AsArray().Single(node=>node![0]!.GetValue<int>()==363)!;cell[2]=cell[2]!.GetValue<long>()+delta;}else state["gold"]=(state["gold"]?.GetValue<long>()??0)+delta;
      if(commit.Invoke(store,[fresh,state.ToJsonString()])==null)throw new InvalidDataException("Original external archive failed");steps.Add(new{Kind=fixedMaterial?"fixed":"gold",Delta=delta,Character=fresh.Id,After=Physical()});
     }
     bool raw=store.FindCharacter(main.Id)!.StateJson==session.Selected!.StateJson;bool version=Equals(fixedProperty.GetValue(store.FindCharacter(main.Id)),fixedProperty.GetValue(session.Selected));
     if(fixedMaterial&&(!raw||version)||!fixedMaterial&&!sibling&&raw)throw new InvalidDataException("Original retained authority witness required");
     await Case(name,Body(10304375),success,beforeExternal:beforeExternal,externalSteps:steps.ToArray());
    }
    await External("stale-current-raw",false,false,false);
    await External("same-value-hidden-version",true,true,false);
    await External("sibling-archive-current-only",false,true,true);
   }
   object? siblingSelection=null;
   if(authority){var before=Physical();var cache=Cache();var selected=session.Selected;var frames=await Call(4,[1,0]);await Call(637,[]);if(session.Selected?.Id!=peer.Id)throw new InvalidDataException("Original cached sibling selection failed");siblingSelection=new{Before=before,After=Physical(),CacheBefore=cache,CacheAfter=Cache(),SelectedBefore=selected,Selected=session.Selected,Frames=frames};}
   File.WriteAllBytes(output,JsonSerializer.SerializeToUtf8Bytes(new{Schema=1,SourceCommit=pin,Host=true,Authority=authority,Initial=initial,InitialMillis=initialMillis,AfterRoster=afterRoster,AfterEntry=afterEntry,EntryEntropy=entropy,SiblingSelection=siblingSelection,Setup=setup,Cases=cases}));
   Console.WriteLine($"{(authority?"CSHARP_FD72_ORDINARY_SELECTION_AUTHORITY_PASS":"CSHARP_FD72_ORDINARY_SELECTION_HOST_PASS")} cases={cases.Count} options=6 positivePool=true original-entry=true");
  }catch(Exception error){Console.Error.WriteLine($"ORDINARY_SELECTION_HOST_FAILURE checkpoint={checkpoint} type={error.GetBaseException().GetType().Name}");foreach(var frame in new System.Diagnostics.StackTrace(error.GetBaseException(),true).GetFrames().Take(6))Console.Error.WriteLine($"ORDINARY_SELECTION_HOST_STACK method={frame.GetMethod()?.Name} line={frame.GetFileLineNumber()}");Environment.ExitCode=1;}
 }
}

internal sealed class SelectionPrefixStream(int permitted):Stream
{
 public MemoryStream Captured{get;}=new();int writes;
 public override bool CanRead=>false;public override bool CanSeek=>false;public override bool CanWrite=>true;public override long Length=>Captured.Length;public override long Position{get=>Captured.Position;set=>throw new NotSupportedException();}
 public override void Flush(){}public override int Read(byte[] b,int o,int n)=>throw new NotSupportedException();public override long Seek(long o,SeekOrigin s)=>throw new NotSupportedException();public override void SetLength(long n)=>throw new NotSupportedException();
 public override void Write(byte[] b,int o,int n){if(writes++>=permitted)throw new IOException("synthetic selection send boundary");Captured.Write(b,o,n);}
 public override ValueTask WriteAsync(ReadOnlyMemory<byte> b,CancellationToken cancellationToken=default){Write(b.ToArray(),0,b.Length);return ValueTask.CompletedTask;}
 public override Task WriteAsync(byte[] b,int o,int n,CancellationToken cancellationToken){Write(b,o,n);return Task.CompletedTask;}
}
