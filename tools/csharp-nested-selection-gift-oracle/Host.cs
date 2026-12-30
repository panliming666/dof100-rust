using FreshRoot;
using MySqlConnector;
using System.Reflection;
using System.Text;
using System.Text.Json;
using System.Text.Json.Nodes;
using System.Text.RegularExpressions;

internal static class NestedSelectionHost
{
 public static async Task Read(string output,bool chain=false)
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
   var main=store.CreateCharacter(account,"NestedMain",0,0,0)??throw new InvalidDataException("Original main setup");var peer=store.CreateCharacter(account,"NestedPeer",0,1,0)??throw new InvalidDataException("Original sibling setup");
   var commit=typeof(CharStore).GetMethod("CommitCharacterState",hidden,null,[typeof(CharRow),typeof(string),typeof(int)],null)!;var withLevel=typeof(CharStore).GetMethod("WithExpAndLevel",BindingFlags.Static|BindingFlags.NonPublic)!;var fixedProperty=typeof(CharRow).GetProperty("FixedMaterialRevision",hidden)!;
   CharRow Archive(long box,int count,Action<JsonObject>? change=null,int level=85){var row=store.FindCharacter(main.Id)!;string leveled=(string)withLevel.Invoke(null,[row.StateJson,CharStore.TotalExpForLevel(level),level])!;var state=JsonNode.Parse(leveled)!.AsObject();state["inventory"]=new JsonArray(new JsonArray(65,box,count),new JsonArray(70,6002,7),new JsonArray(363,3033,23));foreach(string key in new[]{"equipment_craft","unsealed","durability","change_ability","equipment_lock","inventory_locks","sort_lock"})state.Remove(key);state["selection_sentinel"]=new JsonObject{["untouched"]=new JsonArray(1,"value")};change?.Invoke(state);string received=CharStore.WriteReceivedItems(row,state.ToJsonString(),CharStore.GetInventory(row with{StateJson=state.ToJsonString()}))??throw new InvalidDataException("Original archive receiving rejected");return(CharRow?)commit.Invoke(store,[row,received,level])??throw new InvalidDataException("Original archive failed");}
   using var sql=new MySqlConnection(connection);sql.Open();
   string Physical(){string[] Rows(string query){using var q=new MySqlCommand(query,sql);using var r=q.ExecuteReader();var rows=new List<string>();while(r.Read())rows.Add(r.GetString(0));return rows.ToArray();}return JsonSerializer.Serialize(new{Accounts=Rows("SELECT snapshot_json FROM cn100_accounts ORDER BY ordinal_value,account_id"),Characters=Rows("SELECT snapshot_json FROM cn100_characters ORDER BY ordinal_value,character_id"),World=Rows("SELECT CONCAT(revision,':',globals_json) FROM cn100_world"),Documents=Rows("SELECT CONCAT(document_key,':',revision,':',payload) FROM cn100_documents ORDER BY document_key")});}
   long Revision(){using var q=new MySqlCommand("SELECT revision FROM cn100_world",sql);return Convert.ToInt64(q.ExecuteScalar());}
   async Task<byte[][]> Frames(MemoryStream stream){using var input=new MemoryStream(stream.ToArray());var frames=new List<byte[]>();while(input.Position<input.Length)frames.Add(await Wire.ReadServerFrameAsync(input,CancellationToken.None));return frames.ToArray();}
   byte[] Body(long item,uint count=1,byte category=0){var body=new byte[14];BitConverter.GetBytes((ushort)65).CopyTo(body,0);BitConverter.GetBytes(count).CopyTo(body,2);body[6]=category;BitConverter.GetBytes((uint)item).CopyTo(body,8);return body;}
   checkpoint="archive";Archive(chain?10304847:10304375,1);string initial=Physical();long initialMillis=DateTimeOffset.UtcNow.ToUnixTimeMilliseconds();
   var pending=new AuthPending();var auth=new AuthHttpHost(store,log,pending);var login=(ValueTuple<int,object>)typeof(AuthHttpHost).GetMethod("Login",hidden)!.Invoke(auth,[JsonSerializer.SerializeToUtf8Bytes(new{account,password=secret,mac}),null])!;if(login.Item1!=200)throw new InvalidDataException("Original HTTP login");
   var game=new GameServer(config,store,log,pending);using var stream=new MemoryStream();var session=new GameSession{Stream=stream,IsLoopback=true,GamePort=10019,Perks=SoloPerks.Legacy};var dispatch=typeof(GameServer).GetMethod("DispatchTestSerializedAsync",hidden)!;
   async Task<byte[][]> Call(ushort opcode,byte[] body,NestedPrefixStream? fault=null){stream.SetLength(0);stream.Position=0;Stream target=fault??(Stream)stream;session.Stream=target;var args=new object?[dispatch.GetParameters().Length];args[0]=target;args[1]=session;args[2]="nested-selection";args[3]=opcode;args[4]=body;await(Task)dispatch.Invoke(game,args)!;return await Frames(fault?.Captured??stream);}
   object[] Cache()=>session.Roster.Select(row=>new{Row=row,FixedRevision=fixedProperty.GetValue(row)}).Cast<object>().ToArray();
   await Call(585,new byte[8].Concat(Encoding.ASCII.GetBytes(mac)).ToArray());await Call(8,[]);await Call(637,[]);string afterRoster=Physical();await Call(4,[0,0]);await Call(637,[]);string afterEntry=Physical();
   if(session.Selected?.Id!=main.Id||session.Phase!="Town")throw new InvalidDataException("Original selected owner");
   var world=JsonSerializer.Deserialize<JsonElement>(afterEntry).GetProperty("World")[0].GetString()!;var campaign=JsonNode.Parse(JsonNode.Parse(world[(world.IndexOf(':')+1)..])!["AdventureAccounts"]![account]!["AradState"]!.GetValue<string>())!["Campaign"]!;var entropy=new{LimitRegion=campaign["LimitRegion"]!.GetValue<int>(),DailyAttributes=campaign["DailyAttributes"]!.DeepClone(),Formation=campaign["Formation"]!.DeepClone()};
   var cases=new List<object>();var setup=new List<object>();
   async Task Prepare(long box,int amount,Action<JsonObject>? change=null,int level=85){string before=Physical();var archive=Archive(box,amount,change,level);string afterArchive=Physical();await Call(7,[]);await Call(8,[]);await Call(637,[]);await Call(4,[0,0]);await Call(637,[]);setup.Add(new{CaseIndex=cases.Count,Before=before,Archive=archive,AfterArchive=afterArchive,After=Physical()});}
   async Task Case(string name,byte[] body,bool saved,ushort opcode=160,int? failAt=null,bool sqlDenied=false,bool worldDenied=false){
    checkpoint=name;string before=Physical();long revision=Revision(),now=DateTimeOffset.UtcNow.ToUnixTimeMilliseconds();var selected=session.Selected!;var cache=Cache();
    if(sqlDenied||worldDenied)new MySqlCommand("CREATE TRIGGER selection_deny BEFORE UPDATE ON "+(worldDenied?"cn100_world":"cn100_characters")+" FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='synthetic selection persistence boundary'",sql).ExecuteNonQuery();
    using var fault=failAt.HasValue?new NestedPrefixStream(failAt.Value):null;byte[][] frames;string? error=null;
    try{frames=await Call(opcode,body,fault);}catch(Exception failure){error=failure.GetBaseException().GetType().Name;frames=await Frames(fault?.Captured??stream);}finally{if(sqlDenied||worldDenied)new MySqlCommand("DROP TRIGGER selection_deny",sql).ExecuteNonQuery();}
    long delta=Revision()-revision;
    if(delta!=(saved?1:0)||error!=(failAt.HasValue?"IOException":null)||!failAt.HasValue&&(frames.Length<1||frames[0][0]!=1||BitConverter.ToUInt16(frames[0],1)!=opcode||frames[0][16]!=(saved?1:0)))throw new InvalidDataException("Original selection save/ACK boundary changed");
    cases.Add(new{Name=name,Family=CharStore.GetInventory(selected).FirstOrDefault(entry=>entry.Slot==65).ItemId==10304847?"parent":"nested",Opcode=opcode,Body=body,Before=before,After=Physical(),SelectedBefore=selected,Selected=session.Selected,CacheBefore=cache,CacheAfter=Cache(),Phase=session.Phase,NowMillis=now,FixedRevision=fixedProperty.GetValue(selected),Saved=saved,FailAt=failAt,Error=error,SqlDenied=sqlDenied,WorldDenied=worldDenied,Frames=frames});Console.WriteLine($"NESTED_SELECTION_HOST_CASE index={cases.Count-1} saved={saved} frames={frames.Length} io={failAt.HasValue}");
   }
   void OldCopy(JsonObject state,long item){state["inventory"]!.AsArray().Add(new JsonArray(9,item,1));state["equipment_craft"]=JsonSerializer.SerializeToNode(new Dictionary<int,CharStore.CraftState>{{9,new(item,Upgrade:3)}});}
   if(!chain){
   foreach(var choice in new (long Box,long Item)[]{(10304375,100312095),(10304375,100300212),(10304375,100321954),(10304376,100343175),(10304376,100352106)})foreach(int profile in new[]{0,1}){
    await Prepare(choice.Box,profile+1,profile==0?null:state=>OldCopy(state,choice.Item));await Case("option-"+cases.Count,Body(choice.Item,(uint)(profile+1)),true);await Case("spent-repeat-"+cases.Count,Body(choice.Item,(uint)(profile+1)),false);
   }
   await Prepare(10304375,1,level:84);await Case("below-original-level",Body(100312095),false);
   await Prepare(10304375,1);await Case("other-box-product",Body(100343175),false);
   var attribute=new byte[19];Body(100312095).CopyTo(attribute,0);attribute[12]=1;BitConverter.GetBytes(100312095u).CopyTo(attribute,13);await Case("equipment-has-no-choice-ability",attribute,false);
   await Prepare(10304375,1,state=>state["sort_lock"]=new JsonObject{["65"]=10304375});await Case("locked-child",Body(100312095),false);
   await Prepare(10304375,1,state=>{for(int slot=9;slot<=40;slot++)state["inventory"]!.AsArray().Add(new JsonArray(slot,100312095,1));});await Case("full-gear-bag",Body(100312095),false);
   await Prepare(10304375,2,state=>{for(int slot=10;slot<=40;slot++)state["inventory"]!.AsArray().Add(new JsonArray(slot,100312095,1));});await Case("second-copy-fails-whole-batch",Body(100312095,2),false);
   await Prepare(10304375,1);await Case("role-sql-failure",Body(100312095),false,sqlDenied:true);await Case("role-sql-retry",Body(100312095),true);
   await Prepare(10304375,1);await Case("world-sql-failure",Body(100312095),false,worldDenied:true);await Case("world-sql-retry",Body(100312095),true);
   await Prepare(10304375,2,state=>OldCopy(state,100312095));await Case("durable-old-and-new-copy",Body(100312095),true);
   }else{await Case("parent-to-child",Body(10304375),true);await Case("child-to-gear",Body(100312095),true);}
   var reloginBefore=Physical();typeof(GameServer).GetMethod("UnregisterOnline",hidden)!.Invoke(game,[session]);
   var coldStore=new CharStore(config,log,Path.Combine(directory,"selection-source-world"));pending=new AuthPending();auth=new AuthHttpHost(coldStore,log,pending);var coldLogin=(ValueTuple<int,object>)typeof(AuthHttpHost).GetMethod("Login",hidden)!.Invoke(auth,[JsonSerializer.SerializeToUtf8Bytes(new{account,password=secret,mac}),null])!;if(coldLogin.Item1!=200)throw new InvalidDataException("Original cold HTTP login failed");game=new GameServer(config,coldStore,log,pending);session=new GameSession{Stream=stream,IsLoopback=true,GamePort=10019,Perks=SoloPerks.Legacy};long reloginMillis=DateTimeOffset.UtcNow.ToUnixTimeMilliseconds();var loginFrames=await Call(585,new byte[8].Concat(Encoding.ASCII.GetBytes(mac)).ToArray());var rosterFrames=await Call(8,[]);await Call(637,[]);var coldRoster=Physical();var selectionFrames=await Call(4,[0,0]);await Call(637,[]);var relogin=new{Before=reloginBefore,NowMillis=reloginMillis,LoginFrames=loginFrames,RosterFrames=rosterFrames,AfterRoster=coldRoster,SelectionFrames=selectionFrames,After=Physical(),Selected=session.Selected,Cache=Cache()};
   // Keep the SQL store authority fresh after the genuine cold-load boundary.
   store=coldStore;
   if(!chain){
   for(int prefix=0;prefix<3;prefix++){
    if(prefix>0){var renewed=(ValueTuple<int,object>)typeof(AuthHttpHost).GetMethod("Login",hidden)!.Invoke(auth,[JsonSerializer.SerializeToUtf8Bytes(new{account,password=secret,mac}),null])!;if(renewed.Item1!=200)throw new InvalidDataException("Original reconnect failed");session=new GameSession{Stream=stream,IsLoopback=true,GamePort=10019,Perks=SoloPerks.Legacy};await Call(585,new byte[8].Concat(Encoding.ASCII.GetBytes(mac)).ToArray());}
    await Prepare(10304375,2,state=>OldCopy(state,100312095));await Case("send-prefix-"+prefix,Body(100312095),true,failAt:prefix);typeof(GameServer).GetMethod("UnregisterOnline",hidden)!.Invoke(game,[session]);
   }
   }
   File.WriteAllBytes(output,JsonSerializer.SerializeToUtf8Bytes(new{Schema=1,SourceCommit=pin,Host=true,Chain=chain,Initial=initial,InitialMillis=initialMillis,AfterRoster=afterRoster,AfterEntry=afterEntry,EntryEntropy=entropy,Relogin=relogin,Setup=setup,Cases=cases}));
   Console.WriteLine(chain?"CSHARP_FD72_NESTED_SELECTION_CHAIN_PASS commands=2 parentToChild=true childToGear=true coldRelogin=true":$"CSHARP_FD72_NESTED_SELECTION_HOST_PASS cases={cases.Count} boxes=2 products=5 positivePool=true coldRelogin=true");
  }catch(Exception error){Console.Error.WriteLine($"NESTED_SELECTION_HOST_FAILURE checkpoint={checkpoint} type={error.GetBaseException().GetType().Name}");foreach(var frame in new System.Diagnostics.StackTrace(error.GetBaseException(),true).GetFrames().Take(6))Console.Error.WriteLine($"NESTED_SELECTION_HOST_STACK method={frame.GetMethod()?.Name} line={frame.GetFileLineNumber()}");Environment.ExitCode=1;}
 }
}

internal sealed class NestedPrefixStream(int permitted):Stream
{
 public MemoryStream Captured{get;}=new();int writes;
 public override bool CanRead=>false;public override bool CanSeek=>false;public override bool CanWrite=>true;public override long Length=>Captured.Length;public override long Position{get=>Captured.Position;set=>throw new NotSupportedException();}
 public override void Flush(){}public override int Read(byte[] b,int o,int n)=>throw new NotSupportedException();public override long Seek(long o,SeekOrigin s)=>throw new NotSupportedException();public override void SetLength(long n)=>throw new NotSupportedException();
 public override void Write(byte[] b,int o,int n){if(writes++>=permitted)throw new IOException("synthetic selection send boundary");Captured.Write(b,o,n);}
 public override ValueTask WriteAsync(ReadOnlyMemory<byte> b,CancellationToken cancellationToken=default){Write(b.ToArray(),0,b.Length);return ValueTask.CompletedTask;}
 public override Task WriteAsync(byte[] b,int o,int n,CancellationToken cancellationToken){Write(b,o,n);return Task.CompletedTask;}
}
