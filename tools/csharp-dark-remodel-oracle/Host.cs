using FreshRoot;
using MySqlConnector;
using System.Reflection;
using System.Text;
using System.Text.Json;
using System.Text.Json.Nodes;
using System.Text.RegularExpressions;

internal static class NativeDarkRemodelHost
{
 public static async Task Read(string output,bool edges=false)
 {
  string checkpoint="preflight";
  try
  {
   Encoding.RegisterProvider(CodePagesEncodingProvider.Instance);
   const string pin="fd72e69992bcdf9cf46257469944832420df8a28";
   const BindingFlags hidden=BindingFlags.Instance|BindingFlags.NonPublic;
   string connection=Environment.GetEnvironmentVariable("CN100_MYSQL_CONNECTION")??"",secret=Environment.GetEnvironmentVariable("CN100_SYNTHETIC_LOGIN_SECRET")??"",mac=Environment.GetEnvironmentVariable("CN100_BAG_PROTECTION_MAC")??"";
   var options=new MySqlConnectionStringBuilder(connection);
   if(Environment.Version.Major!=10||Environment.GetEnvironmentVariable("SOURCE_COMMIT")!=pin||options.Server!="127.0.0.1"||options.Port!=33360||!Regex.IsMatch(options.UserID,"^cn100_audit_[a-f0-9]{12}$")||!Regex.IsMatch(options.Database,"^dnf100_dark_remodel_source_[0-9]+$")||!Regex.IsMatch(secret,"^[a-f0-9]{32}$")||!Regex.IsMatch(mac,"^[a-f0-9]{12}$"))throw new InvalidDataException("Isolated original host");
   string directory=Path.GetDirectoryName(Path.GetFullPath(output))!;Directory.CreateDirectory(directory);
   var config=new AppConfig();CharStore.InitializeMySql(config);var log=new FileLog(Path.Combine(directory,"dark-source-log"));var store=new CharStore(config,log,Path.Combine(directory,"dark-source-world"));
   if(store.Counts()!=(0,0)||!store.CreateAccount("dark_remodel",secret))throw new InvalidDataException("Original empty account creation");
   var main=store.CreateCharacter("dark_remodel","Remodel",0,0,0)??throw new InvalidDataException("Original character creation");
   var peer=store.CreateCharacter("dark_remodel","RemodelPeer",0,1,0)??throw new InvalidDataException("Original sibling creation");
   var commit=typeof(CharStore).GetMethod("CommitCharacterState",hidden,null,[typeof(CharRow),typeof(string)],null)!;
   var fixedProperty=typeof(CharRow).GetProperty("FixedMaterialRevision",hidden)!;
   CharRow Archive(long box,int profile,bool locked=false,bool full=false)
   {
    var row=store.FindCharacter(main.Id)!;var state=JsonNode.Parse(row.StateJson)!.AsObject();
    var inventory=new JsonArray();long item=DarkDimensionCN.RemodelItem(box);
    if(full)for(int slot=9;slot<=CharStore.BagRange(row,item).End;slot++)inventory.Add(new JsonArray(slot,item,1));
    else if(profile==1)inventory.Add(new JsonArray(9,item,1));inventory.Add(new JsonArray(65,box,profile+1));
    if(edges)inventory.Add(new JsonArray(363,3033,23));
    state["inventory"]=inventory;
    foreach(string key in new[]{"equipment_craft","unsealed","durability","change_ability","equipment_lock","inventory_locks","sort_lock"})state.Remove(key);
    if(profile==1)state["equipment_craft"]=JsonSerializer.SerializeToNode(new Dictionary<int,CharStore.CraftState>{{9,new(item,Upgrade:2)}});
    if(locked)state["sort_lock"]=new JsonObject{["65"]=box};
    return(CharRow?)commit.Invoke(store,[row,state.ToJsonString()])??throw new InvalidDataException("Original held-item archive");
   }
   using var sql=new MySqlConnection(connection);sql.Open();
   string Physical(){string[] Rows(string query){using var q=new MySqlCommand(query,sql);using var r=q.ExecuteReader();var rows=new List<string>();while(r.Read())rows.Add(r.GetString(0));return rows.ToArray();}return JsonSerializer.Serialize(new{Accounts=Rows("SELECT snapshot_json FROM cn100_accounts ORDER BY ordinal_value,account_id"),Characters=Rows("SELECT snapshot_json FROM cn100_characters ORDER BY ordinal_value,character_id"),World=Rows("SELECT CONCAT(revision,':',globals_json) FROM cn100_world"),Documents=Rows("SELECT CONCAT(document_key,':',revision,':',payload) FROM cn100_documents ORDER BY document_key")});}
   long Revision(){using var q=new MySqlCommand("SELECT revision FROM cn100_world",sql);return Convert.ToInt64(q.ExecuteScalar());}
   async Task<byte[][]> Frames(MemoryStream stream){using var input=new MemoryStream(stream.ToArray());var rows=new List<byte[]>();while(input.Position<input.Length)rows.Add(await Wire.ReadServerFrameAsync(input,CancellationToken.None));return rows.ToArray();}
   byte[] Body(long box){var body=new byte[14];BitConverter.GetBytes((ushort)65).CopyTo(body,0);BitConverter.GetBytes(1u).CopyTo(body,2);BitConverter.GetBytes((uint)DarkDimensionCN.RemodelItem(box)).CopyTo(body,8);return body;}
   checkpoint="first-archive";Archive(490017043,0);string initial=Physical();long initialMillis=DateTimeOffset.UtcNow.ToUnixTimeMilliseconds();
   var pending=new AuthPending();var auth=new AuthHttpHost(store,log,pending);var login=(ValueTuple<int,object>)typeof(AuthHttpHost).GetMethod("Login",hidden)!.Invoke(auth,[JsonSerializer.SerializeToUtf8Bytes(new{account=main.AccountId,password=secret,mac}),null])!;
   if(login.Item1!=200)throw new InvalidDataException("Original HTTP login");
   var game=new GameServer(config,store,log,pending);using var stream=new MemoryStream();var session=new GameSession{Stream=stream,IsLoopback=true,GamePort=10019,Perks=SoloPerks.Legacy};
   var dispatch=typeof(GameServer).GetMethod("DispatchTestSerializedAsync",hidden)!;
   async Task<byte[][]> Call(ushort op,byte[] body,DarkPrefixStream? fault=null){stream.SetLength(0);stream.Position=0;Stream target=fault??(Stream)stream;session.Stream=target;var args=new object?[dispatch.GetParameters().Length];args[0]=target;args[1]=session;args[2]="dark-remodel";args[3]=op;args[4]=body;await(Task)dispatch.Invoke(game,args)!;return await Frames(fault?.Captured??stream);}
   object[] Cache()=>session.Roster.Select(row=>new{Row=row,FixedRevision=fixedProperty.GetValue(row)}).Cast<object>().ToArray();
   await Call(585,new byte[8].Concat(Encoding.ASCII.GetBytes(mac)).ToArray());await Call(8,[]);await Call(637,[]);string afterRoster=Physical();await Call(4,[0,0]);await Call(637,[]);string afterEntry=Physical();
   if(session.Selected?.Id!=main.Id||session.Phase!="Town")throw new InvalidDataException("Actual current selected owner");
   var world=JsonSerializer.Deserialize<JsonElement>(afterEntry).GetProperty("World")[0].GetString()!;var campaign=JsonNode.Parse(JsonNode.Parse(world[(world.IndexOf(':')+1)..])!["AdventureAccounts"]![main.AccountId]!["AradState"]!.GetValue<string>())!["Campaign"]!;
   var entropy=new{LimitRegion=campaign["LimitRegion"]!.GetValue<int>(),DailyAttributes=campaign["DailyAttributes"]!.DeepClone(),Formation=campaign["Formation"]!.DeepClone()};
   var c44Before=Physical();var c44Selected=session.Selected;var c44Frames=await Call(44,Body(490017043));var c44After=Physical();
   if(c44Before!=c44After||c44Frames.Length!=1||c44Frames[0][16]!=0)throw new InvalidDataException("Actual C44 is not selection submission");
   var c44Probe=new{Before=c44Before,After=c44After,SelectedBefore=c44Selected,Selected=session.Selected,Body=Body(490017043),Frames=c44Frames};
   var cases=new List<object>();var boundaries=new List<object>();
   async Task Boundary(string name,byte[] body,bool saved=false,int? failAt=null,bool sqlDenied=false,bool offline=false,string? beforeExternal=null,object[]? externalSteps=null){
    checkpoint=name;var selected=session.Selected;var cache=Cache();string phase=session.Phase;long now=DateTimeOffset.UtcNow.ToUnixTimeMilliseconds();string before=Physical();long revision=Revision();
    if(sqlDenied)new MySqlCommand("CREATE TRIGGER dark_remodel_deny BEFORE UPDATE ON cn100_characters FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='synthetic dark persistence boundary'",sql).ExecuteNonQuery();
    if(offline)new MySqlCommand("RENAME TABLE cn100_world TO cn100_dark_offline_world",sql).ExecuteNonQuery();
    using var fault=failAt.HasValue?new DarkPrefixStream(failAt.Value):null;byte[][] frames;string? error=null;
    try{frames=await Call(160,body,fault);}catch(Exception failure){error=failure.GetBaseException().GetType().Name;frames=await Frames(fault?.Captured??stream);}finally{if(sqlDenied)new MySqlCommand("DROP TRIGGER dark_remodel_deny",sql).ExecuteNonQuery();if(offline)new MySqlCommand("RENAME TABLE cn100_dark_offline_world TO cn100_world",sql).ExecuteNonQuery();}
    string after=Physical();long delta=Revision()-revision;
    if(delta!=(saved?1:0)||error!=(failAt.HasValue?"IOException":null)||frames.Length!=(failAt??1)||!failAt.HasValue&&(frames[0][0]!=1||BitConverter.ToUInt16(frames[0],1)!=160||!frames[0].AsSpan(16).SequenceEqual(new byte[]{0,4,0})))throw new InvalidDataException("Original boundary prefix and commit outcome");
    boundaries.Add(new{Name=name,Opcode=160,Body=body,BeforeExternal=beforeExternal??before,ExternalSteps=externalSteps??[],Before=before,After=after,SelectedBefore=selected,Selected=session.Selected,CacheBefore=cache,CacheAfter=Cache(),Phase=phase,NowMillis=now,FixedRevision=selected==null?null:fixedProperty.GetValue(selected),Saved=saved,FailAt=failAt,Error=error,SqlDenied=sqlDenied,Offline=offline,Frames=frames});
    Console.WriteLine($"DARK_REMODEL_EDGE_CASE index={boundaries.Count-1} saved={saved} frames={frames.Length} io={failAt.HasValue}");
   }
   async Task Prepare(bool locked=false,bool full=false){Archive(490017043,1,locked,full);await Call(7,[]);await Call(8,[]);await Call(637,[]);await Call(4,[0,0]);await Call(637,[]);}
   foreach(long box in Enumerable.Range(0,edges?1:35).Select(index=>490017043L+index))foreach(int profile in new[]{0,1})
   {
    checkpoint=$"request-{cases.Count}";string beforeArchive=Physical();CharRow? archive=null;
    if(cases.Count!=0){archive=Archive(box,profile);await Call(7,[]);await Call(8,[]);await Call(637,[]);await Call(4,[0,0]);await Call(637,[]);}
    var selected=session.Selected!;var cache=Cache();var before=Physical();long revision=Revision();long now=DateTimeOffset.UtcNow.ToUnixTimeMilliseconds();var body=Body(box);
    var frames=await Call(160,body);var after=Physical();var updated=session.Selected!;
    if(Revision()-revision!=1||frames.Length!=3||frames[0][0]!=1||BitConverter.ToUInt16(frames[0],1)!=160||frames[0][16]!=1){Console.WriteLine($"DARK_REMODEL_HOST_PROBE index={cases.Count} delta={Revision()-revision} frames={frames.Length} level={selected.Level} held={CharStore.GetInventory(selected).Count(item=>item.Slot==65&&item.ItemId==box)}");foreach(var frame in frames)Console.WriteLine($"DARK_REMODEL_HOST_FRAME class={frame[0]} op={BitConverter.ToUInt16(frame,1)} bytes={frame.Length-16} first={(frame.Length>16?frame[16]:0)}");throw new InvalidDataException("Actual remodel save and ACK prefix");}
    int target=profile==0?9:10;var craft=CharStore.GetCraftState(updated);
    if(!craft.TryGetValue(target,out var current)||current.Item!=DarkDimensionCN.RemodelItem(box)||current.Upgrade!=DarkDimensionCN.RemodelStep(box)||profile==1&&craft[9].Upgrade!=2||CharStore.GetInventory(updated).Where(item=>item.Slot==65&&item.ItemId==box).Sum(item=>item.Count)!=profile)throw new InvalidDataException("Original independent new craft and one debit");
    cases.Add(new{Opcode=160,Box=box,Profile=profile,Body=body,BeforeArchive=beforeArchive,Archive=archive,Before=before,After=after,SelectedBefore=selected,Selected=updated,CacheBefore=cache,CacheAfter=Cache(),FixedRevision=fixedProperty.GetValue(selected),Frames=frames,NowMillis=now,Target=target});
    Console.WriteLine($"DARK_REMODEL_HOST_CASE index={cases.Count-1} saved=true frames={frames.Length}");
    if(edges&&profile==0)await Boundary("repeat-spent",Body(box));
   }
   if(edges){
    var bad=Body(490017043);BitConverter.GetBytes((uint)100060818).CopyTo(bad,8);await Boundary("wrong-product",bad);
    bad=Body(490017043);bad[6]=1;await Boundary("wrong-category",bad);
    bad=Body(490017043);Array.Clear(bad,2,4);await Boundary("zero-count",bad);
    await Prepare();bad=Body(490017043);BitConverter.GetBytes(2u).CopyTo(bad,2);await Boundary("batch-two",bad);
    await Prepare(true);await Boundary("locked-source",Body(490017043));
    await Prepare(false,true);await Boundary("closed-gear-capacity",Body(490017043));
    await Prepare();await Boundary("sql-rejected",Body(490017043),sqlDenied:true);
    string beforeHidden=Physical();var hiddenSteps=new List<object>();foreach(int delta in new[]{1,-1}){var row=store.FindCharacter(peer.Id)!;var state=JsonNode.Parse(row.StateJson)!.AsObject();var fixedRow=state["inventory"]!.AsArray().Single(value=>value![0]!.GetValue<int>()==363)!;fixedRow[2]=fixedRow[2]!.GetValue<long>()+delta;if(commit.Invoke(store,[row,state.ToJsonString()])==null)throw new InvalidDataException("Original sibling fixed-material update");hiddenSteps.Add(new{Kind="fixed",Character=peer.Id,Delta=delta,After=Physical()});}
    await Boundary("stale-hidden",Body(490017043),beforeExternal:beforeHidden,externalSteps:hiddenSteps.ToArray());
    await Prepare();string beforeRaw=Physical();var current=store.FindCharacter(main.Id)!;var rawState=JsonNode.Parse(current.StateJson)!.AsObject();rawState["gold"]=(rawState["gold"]?.GetValue<long>()??0)+1;if(commit.Invoke(store,[current,rawState.ToJsonString()])==null)throw new InvalidDataException("Original independent character write");await Boundary("stale-raw",Body(490017043),beforeExternal:beforeRaw,externalSteps:[new{Kind="gold",Character=main.Id,Delta=1,After=Physical()}]);
    await Prepare();bad=Body(490017043);bad[6]=1;await Boundary("offline-build-rejection",bad,offline:true);
    await Prepare();await Call(120,[]);if(session.Phase=="Town")throw new InvalidDataException("Actual C120 must leave Town for the weekly-box guard");await Boundary("non-town",Body(490017043));
    await Call(7,[]);await Boundary("unselected",Body(490017043));
    for(int failAt=0;failAt<3;failAt++){
     if(failAt>0){checkpoint="reconnect-"+failAt;var renewed=(ValueTuple<int,object>)typeof(AuthHttpHost).GetMethod("Login",hidden)!.Invoke(auth,[JsonSerializer.SerializeToUtf8Bytes(new{account=main.AccountId,password=secret,mac}),null])!;if(renewed.Item1!=200)throw new InvalidDataException("Original reconnect proof");session=new GameSession{Stream=stream,IsLoopback=true,GamePort=10019,Perks=SoloPerks.Legacy};await Call(585,new byte[8].Concat(Encoding.ASCII.GetBytes(mac)).ToArray());}
     checkpoint="prepare-io-"+failAt;await Prepare();await Boundary("send-failure-"+failAt,Body(490017043),true,failAt);typeof(GameServer).GetMethod("UnregisterOnline",hidden)!.Invoke(game,[session]);
    }
   }
   File.WriteAllBytes(output,JsonSerializer.SerializeToUtf8Bytes(new{Schema=1,SourceCommit=pin,Host=true,Edges=edges,Initial=initial,InitialMillis=initialMillis,AfterRoster=afterRoster,AfterEntry=afterEntry,EntryEntropy=entropy,C44Probe=c44Probe,Cases=cases,BoundaryCases=boundaries,AfterClose=Physical()}));
   File.WriteAllBytes(Path.Combine(directory,"login-proof.json"),JsonSerializer.SerializeToUtf8Bytes(new{Account=main.AccountId,LoginPassword=secret,Mac=mac}));
   Console.WriteLine(edges?"CSHARP_FD72_DARK_REMODEL_EDGES_PASS positive=2 rejected=13 io=3 boundary=16 opcode=160":"CSHARP_FD72_DARK_REMODEL_HOST_PASS templates=35 cases=70 saved=70 frames=210 opcode=160 c44-rejected=1 original-entry=true");
  }
  catch(Exception error){Console.Error.WriteLine($"DARK_REMODEL_HOST_FAIL checkpoint={checkpoint} type={error.GetBaseException().GetType().Name}");foreach(var frame in new System.Diagnostics.StackTrace(error.GetBaseException(),true).GetFrames().Take(6)){var method=frame.GetMethod();Console.Error.WriteLine($"DARK_REMODEL_HOST_STACK method={method?.DeclaringType?.FullName}.{method?.Name} line={frame.GetFileLineNumber()}");}Environment.ExitCode=1;}
 }
}
