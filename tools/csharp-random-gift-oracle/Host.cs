using FreshRoot;
using MySqlConnector;
using System.Reflection;
using System.Text;
using System.Text.Json;
using System.Text.Json.Nodes;
using System.Text.RegularExpressions;

internal static class RandomGiftHost
{
 public static async Task Read(string output,bool lateBag=false)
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
   var config=new AppConfig();CharStore.InitializeMySql(config);var log=new FileLog(Path.Combine(directory,"random-gift-source-log"));var store=new CharStore(config,log,Path.Combine(directory,"random-gift-source-world"));
   if(store.Counts()!=(0,0)||!store.CreateAccount(account,secret))throw new InvalidDataException("Original account setup");
   var main=store.CreateCharacter(account,"RandomMain",0,0,0)??throw new InvalidDataException("Original main setup");var peer=store.CreateCharacter(account,"RandomPeer",0,1,0)??throw new InvalidDataException("Original sibling setup");
   var commit=typeof(CharStore).GetMethod("CommitCharacterState",hidden,null,[typeof(CharRow),typeof(string)],null)!;var fixedProperty=typeof(CharRow).GetProperty("FixedMaterialRevision",hidden)!;
   CharRow Archive(long box,int count,Action<JsonObject>? change=null){var row=store.FindCharacter(main.Id)!;var state=JsonNode.Parse(row.StateJson)!.AsObject();state["inventory"]=new JsonArray(new JsonArray(65,box,count),new JsonArray(70,6002,7),new JsonArray(363,3033,23));foreach(string key in new[]{"equipment_craft","unsealed","durability","change_ability","equipment_lock","inventory_locks","sort_lock"})state.Remove(key);state["selection_sentinel"]=new JsonObject{["untouched"]=new JsonArray(1,"value")};change?.Invoke(state);return(CharRow?)commit.Invoke(store,[row,state.ToJsonString()])??throw new InvalidDataException("Original archive failed");}
   using var sql=new MySqlConnection(connection);sql.Open();
   string Physical(){string[] Rows(string query){using var q=new MySqlCommand(query,sql);using var r=q.ExecuteReader();var rows=new List<string>();while(r.Read())rows.Add(r.GetString(0));return rows.ToArray();}return JsonSerializer.Serialize(new{Accounts=Rows("SELECT snapshot_json FROM cn100_accounts ORDER BY ordinal_value,account_id"),Characters=Rows("SELECT snapshot_json FROM cn100_characters ORDER BY ordinal_value,character_id"),World=Rows("SELECT CONCAT(revision,':',globals_json) FROM cn100_world"),Documents=Rows("SELECT CONCAT(document_key,':',revision,':',payload) FROM cn100_documents ORDER BY document_key")});}
   long Revision(){using var q=new MySqlCommand("SELECT revision FROM cn100_world",sql);return Convert.ToInt64(q.ExecuteScalar());}
   async Task<byte[][]> Frames(MemoryStream stream){using var input=new MemoryStream(stream.ToArray());var frames=new List<byte[]>();while(input.Position<input.Length)frames.Add(await Wire.ReadServerFrameAsync(input,CancellationToken.None));return frames.ToArray();}
   byte[] Body(uint count=1,int length=6){var body=new byte[length];BitConverter.GetBytes((ushort)65).CopyTo(body,0);BitConverter.GetBytes(count).CopyTo(body,2);return body;}
   checkpoint="archive";Archive(8111,1);string initial=Physical();long initialMillis=DateTimeOffset.UtcNow.ToUnixTimeMilliseconds();
   var pending=new AuthPending();var auth=new AuthHttpHost(store,log,pending);var login=(ValueTuple<int,object>)typeof(AuthHttpHost).GetMethod("Login",hidden)!.Invoke(auth,[JsonSerializer.SerializeToUtf8Bytes(new{account,password=secret,mac}),null])!;if(login.Item1!=200)throw new InvalidDataException("Original HTTP login");
   var game=new GameServer(config,store,log,pending);using var stream=new MemoryStream();var session=new GameSession{Stream=stream,IsLoopback=true,GamePort=10019,Perks=SoloPerks.Legacy};var dispatch=typeof(GameServer).GetMethod("DispatchTestSerializedAsync",hidden)!;
   async Task<byte[][]> Call(ushort opcode,byte[] body,RandomGiftPrefixStream? fault=null){stream.SetLength(0);stream.Position=0;Stream target=fault??(Stream)stream;session.Stream=target;var args=new object?[dispatch.GetParameters().Length];args[0]=target;args[1]=session;args[2]="ordinary-random-gift";args[3]=opcode;args[4]=body;await(Task)dispatch.Invoke(game,args)!;return await Frames(fault?.Captured??stream);}
   object[] Cache()=>session.Roster.Select(row=>new{Row=row,FixedRevision=fixedProperty.GetValue(row)}).Cast<object>().ToArray();
   await Call(585,new byte[8].Concat(Encoding.ASCII.GetBytes(mac)).ToArray());await Call(8,[]);await Call(637,[]);string afterRoster=Physical();await Call(4,[0,0]);await Call(637,[]);string afterEntry=Physical();
   if(session.Selected?.Id!=main.Id||session.Phase!="Town")throw new InvalidDataException("Original selected owner");
   var world=JsonSerializer.Deserialize<JsonElement>(afterEntry).GetProperty("World")[0].GetString()!;var campaign=JsonNode.Parse(JsonNode.Parse(world[(world.IndexOf(':')+1)..])!["AdventureAccounts"]![account]!["AradState"]!.GetValue<string>())!["Campaign"]!;var entropy=new{LimitRegion=campaign["LimitRegion"]!.GetValue<int>(),DailyAttributes=campaign["DailyAttributes"]!.DeepClone(),Formation=campaign["Formation"]!.DeepClone()};
   var cases=new List<object>();var setup=new List<object>();
   async Task Prepare(long box,int amount,Action<JsonObject>? change=null){string before=Physical();var archive=Archive(box,amount,change);string afterArchive=Physical();await Call(7,[]);await Call(8,[]);await Call(637,[]);await Call(4,[0,0]);await Call(637,[]);setup.Add(new{CaseIndex=cases.Count,Before=before,Archive=archive,AfterArchive=afterArchive,After=Physical()});}
   async Task<bool> Case(string name,byte[] body,bool? expectedSaved,ushort opcode=160,int? failAt=null,bool sqlDenied=false){
    checkpoint=name;int logStart=File.ReadAllText(log.Path).Length;string before=Physical();long revision=Revision(),now=DateTimeOffset.UtcNow.ToUnixTimeMilliseconds();var selected=session.Selected!;var cache=Cache();
    if(sqlDenied)new MySqlCommand("CREATE TRIGGER selection_deny BEFORE UPDATE ON cn100_characters FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='synthetic selection persistence boundary'",sql).ExecuteNonQuery();
    using var fault=failAt.HasValue?new RandomGiftPrefixStream(failAt.Value):null;byte[][] frames;string? error=null;
    try{frames=await Call(opcode,body,fault);}catch(Exception failure){error=failure.GetBaseException().GetType().Name;frames=await Frames(fault?.Captured??stream);}finally{if(sqlDenied)new MySqlCommand("DROP TRIGGER selection_deny",sql).ExecuteNonQuery();}
    long delta=Revision()-revision;bool saved=delta==1;
    if(delta is <0 or >1||expectedSaved.HasValue&&saved!=expectedSaved.Value||error!=(failAt.HasValue?"IOException":null)||!failAt.HasValue&&(frames.Length<1||frames[0][0]!=1||BitConverter.ToUInt16(frames[0],1)!=opcode||frames[0][16]!=(saved?1:0)))throw new InvalidDataException("Original selection save/ACK boundary changed");
    bool capacityRejected=File.ReadAllText(log.Path)[logStart..].Split('\n').Any(line=>line.Contains("DIAG gift-open-rejected op=160",StringComparison.Ordinal)&&line.TrimEnd().EndsWith("reason=Gift cannot fit in unlocked inventory slots",StringComparison.Ordinal));
    var outcomes=new List<long>();string evidence="rejected-outcome-unobserved";
    if(saved){
     var ack=frames.FirstOrDefault(frame=>frame[0]==1&&BitConverter.ToUInt16(frame,1)==160&&frame.Length>=34&&frame[16]==1);
     if(ack!=null){int rewards=BitConverter.ToUInt16(ack,32);if(ack.Length!=34+10*rewards)throw new InvalidDataException("Original opened layout changed");for(int index=0;index<rewards;index++){long item=BitConverter.ToUInt32(ack,34+10*index);if(item is not(8107 or 8108)||BitConverter.ToUInt32(ack,38+10*index)!=1)throw new InvalidDataException("Original outside finite pool");outcomes.Add(item);}evidence="actual-ack-outcomes";}
     else{var oldBag=CharStore.GetInventory(selected);foreach(long item in new long[]{8107,8108}){long addedCount=CharStore.GetInventory(session.Selected!).Where(entry=>entry.ItemId==item).Sum(entry=>entry.Count)-oldBag.Where(entry=>entry.ItemId==item).Sum(entry=>entry.Count);for(long index=0;index<addedCount;index++)outcomes.Add(item);}if(outcomes.Count!=1)throw new InvalidDataException("Single committed copy required after lost ACK");evidence="actual-single-new-copy";}
    }
    cases.Add(new{Name=name,LateCapacityRejection=lateBag&&capacityRejected,FailureClass=lateBag&&!saved?"one-free-cell-distinct-two-result":null,Outcomes=outcomes,OutcomeEvidence=evidence,Opcode=opcode,Body=body,Before=before,After=Physical(),SelectedBefore=selected,Selected=session.Selected,CacheBefore=cache,CacheAfter=Cache(),Phase=session.Phase,NowMillis=now,FixedRevision=fixedProperty.GetValue(selected),Saved=saved,FailAt=failAt,Error=error,SqlDenied=sqlDenied,Frames=frames});Console.WriteLine($"RANDOM_GIFT_HOST_CASE index={cases.Count-1} saved={saved} frames={frames.Length} io={failAt.HasValue}");return capacityRejected;
   }
   if(!lateBag){
   foreach(uint amount in new uint[]{1,2,3,100})foreach(int shape in new[]{6,8}){
    await Prepare(8111,(int)amount);await Case("batch-"+cases.Count,Body(amount,shape),true);await Case("spent-repeat-"+cases.Count,Body(amount,shape),false);
   }
   await Prepare(8111,2);await Case("zero-count",Body(0),false);await Case("over-count",Body(101),false);await Case("insufficient",Body(3),false);await Case("bad-length",Body(1,7),false);var trailing=Body(1,8);trailing[7]=1;await Case("chosen-random-rejected",trailing,false);await Case("c510-random-rejected",[65,0,0],false,510);
   await Prepare(8111,2,state=>state["sort_lock"]=new JsonObject{["65"]=8111});await Case("locked-parent",Body(),false);
   await Prepare(8111,2,state=>{var bag=new JsonArray();for(int slot=65;slot<=96;slot++)bag.Add(new JsonArray(slot,slot==65?8111:6002,slot==65?2:1));for(int slot=3;slot<=8;slot++)bag.Add(new JsonArray(slot,6002,1));bag.Add(new JsonArray(363,3033,23));state["inventory"]=bag;});await Case("full-batch-whole-plan",Body(2),false);
   await Prepare(8111,2);await Case("sql-failure",Body(),false,sqlDenied:true);await Case("sql-retry",Body(),true);
   for(int prefix=0;prefix<3;prefix++){
    if(prefix>0){var renewed=(ValueTuple<int,object>)typeof(AuthHttpHost).GetMethod("Login",hidden)!.Invoke(auth,[JsonSerializer.SerializeToUtf8Bytes(new{account,password=secret,mac}),null])!;if(renewed.Item1!=200)throw new InvalidDataException("Original reconnect failed");session=new GameSession{Stream=stream,IsLoopback=true,GamePort=10019,Perks=SoloPerks.Legacy};await Call(585,new byte[8].Concat(Encoding.ASCII.GetBytes(mac)).ToArray());}
    await Prepare(8111,2);await Case("send-prefix-"+prefix,Body(),true,failAt:prefix);typeof(GameServer).GetMethod("UnregisterOnline",hidden)!.Invoke(game,[session]);
   }
   }else{
    bool rejected=false;
    for(int attempt=0;attempt<32&&!rejected;attempt++){
     await Prepare(8111,3,state=>{var bag=new JsonArray();for(int slot=65;slot<=96;slot++){if(slot==66)continue;bag.Add(new JsonArray(slot,slot==65?8111:6002,slot==65?3:1));}for(int slot=3;slot<=8;slot++)bag.Add(new JsonArray(slot,6002,1));bag.Add(new JsonArray(363,3033,23));state["inventory"]=bag;});
     var before=Physical();long revision=Revision();var single=GiftCatalog.Build(session.Selected!,Body(),160,DateTimeOffset.UtcNow.ToUnixTimeSeconds(),0);if(single.Rewards.Count!=1||!single.Inventory.Any(item=>item.Slot==66&&item.ItemId==single.Rewards[0].Item)||Physical()!=before)throw new InvalidDataException("Original first independent draw must fit without persistence");
     bool capacityReason=await Case("one-free-cell-"+attempt,Body(2),null);rejected=Revision()==revision;if(rejected&&!capacityReason)throw new InvalidDataException("Original rejected for a different reason");
     if(rejected&&before!=Physical())throw new InvalidDataException("Original late batch rejection changed storage");
    }
    if(!rejected)throw new InvalidDataException("Original sample did not observe a distinct pair within bounded attempts");
   }
   File.WriteAllBytes(output,JsonSerializer.SerializeToUtf8Bytes(new{Schema=1,SourceCommit=pin,Host=true,LateBag=lateBag,Initial=initial,InitialMillis=initialMillis,AfterRoster=afterRoster,AfterEntry=afterEntry,EntryEntropy=entropy,Setup=setup,Cases=cases}));
   Console.WriteLine(lateBag?"CSHARP_FD72_RANDOM_GIFT_LATE_BAG_PASS firstFits=true lateRejected=true rollback=true":$"CSHARP_FD72_RANDOM_GIFT_HOST_PASS cases={cases.Count} source=8111 positivePool=true original-entry=true");
  }catch(Exception error){Console.Error.WriteLine($"RANDOM_GIFT_HOST_FAILURE checkpoint={checkpoint} type={error.GetBaseException().GetType().Name}");foreach(var frame in new System.Diagnostics.StackTrace(error.GetBaseException(),true).GetFrames().Take(6))Console.Error.WriteLine($"RANDOM_GIFT_HOST_STACK method={frame.GetMethod()?.Name} line={frame.GetFileLineNumber()}");Environment.ExitCode=1;}
 }
}

internal sealed class RandomGiftPrefixStream(int permitted):Stream
{
 public MemoryStream Captured{get;}=new();int writes;
 public override bool CanRead=>false;public override bool CanSeek=>false;public override bool CanWrite=>true;public override long Length=>Captured.Length;public override long Position{get=>Captured.Position;set=>throw new NotSupportedException();}
 public override void Flush(){}public override int Read(byte[] b,int o,int n)=>throw new NotSupportedException();public override long Seek(long o,SeekOrigin s)=>throw new NotSupportedException();public override void SetLength(long n)=>throw new NotSupportedException();
 public override void Write(byte[] b,int o,int n){if(writes++>=permitted)throw new IOException("synthetic selection send boundary");Captured.Write(b,o,n);}
 public override ValueTask WriteAsync(ReadOnlyMemory<byte> b,CancellationToken cancellationToken=default){Write(b.ToArray(),0,b.Length);return ValueTask.CompletedTask;}
 public override Task WriteAsync(byte[] b,int o,int n,CancellationToken cancellationToken){Write(b,o,n);return Task.CompletedTask;}
}
