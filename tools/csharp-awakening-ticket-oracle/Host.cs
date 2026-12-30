using FreshRoot;
using MySqlConnector;
using System.Reflection;
using System.Text;
using System.Text.Json;
using System.Text.Json.Nodes;
using System.Text.RegularExpressions;

internal static class NativeAwakeningTicketHost
{
 internal static async Task Read(string output,bool legacy=true)
 {
  string checkpoint="preflight";
  try
  {
   string connection=Environment.GetEnvironmentVariable("CN100_MYSQL_CONNECTION")??"",secret=Environment.GetEnvironmentVariable("CN100_SYNTHETIC_LOGIN_SECRET")??"",mac=Environment.GetEnvironmentVariable("CN100_BAG_PROTECTION_MAC")??"";
   var options=new MySqlConnectionStringBuilder(connection);
   if(options.Server!="127.0.0.1"||options.Port!=33360||!Regex.IsMatch(options.UserID,"^cn100_audit_[a-f0-9]{12}$")||!Regex.IsMatch(options.Database,"^dnf100_awakening_ticket_source_[0-9]+$")||!Regex.IsMatch(secret,"^[a-f0-9]{32}$")||!Regex.IsMatch(mac,"^[a-f0-9]{12}$"))throw new InvalidDataException("Isolated original awakening ticket host");
   string directory=Path.GetDirectoryName(Path.GetFullPath(output))!;Directory.CreateDirectory(directory);
   var config=new AppConfig();CharStore.InitializeMySql(config);var log=new FileLog(Path.Combine(directory,"awakening-host-log"));var store=new CharStore(config,log,Path.Combine(directory,"awakening-host-world"));
   const string owner="awakening_ticket";
   if(store.Counts()!=(0,0)||!store.CreateAccount(owner,secret))throw new InvalidDataException("Original empty account");
   const BindingFlags hidden=BindingFlags.Static|BindingFlags.Instance|BindingFlags.NonPublic;
   var withInventory=typeof(CharStore).GetMethod("WithInventory",hidden,null,[typeof(string),typeof(List<(int,long,long)>)],null)!;
   var commit=typeof(CharStore).GetMethod("CommitCharacterState",hidden,null,[typeof(CharRow),typeof(string)],null)!;
   var fixedProperty=typeof(CharRow).GetProperty("FixedMaterialRevision",hidden)!;
   CharRow Hold(CharRow before,long item,long count,bool legacy)
   {
    var root=JsonNode.Parse(before.StateJson)!.AsObject();if(legacy){root["equipment_craft"]=new JsonObject{["65"]=null};root["unsealed"]=new JsonObject{["65"]=null};}
    string state=(string)withInventory.Invoke(null,[root.ToJsonString(),new List<(int,long,long)>{(65,item,count)}])!;
    return(CharRow?)commit.Invoke(store,[before,state])??throw new InvalidDataException("Original held awakening ticket");
   }
   var inputs=new List<(long Item,int Variant,CharRow Row,object? Prerequisite)>();int prerequisiteCount=0;
   foreach(var pair in CompletionTickets.Active.Where(pair=>pair.Value.Stage is 1 or 2).OrderBy(pair=>pair.Key))foreach(int variant in new[]{0,1})
   {
    int index=inputs.Count;checkpoint="create-"+index;
    var created=store.CreateCharacter(owner,$"Awake{index:D3}",0,index,1)??throw new InvalidDataException("Original creation branch");
    if(store.AddExp(owner,created.Id,CharStore.TotalExpForLevel(100)).Level!=100)throw new InvalidDataException("Original EXP prerequisite");
    var row=store.FindCharacter(created.Id)!;object? prerequisite=null;
    if(pair.Value.Stage==2)
    {
     var held=Hold(row,10318999,1,false);var first=AwakeningProfiles.Get(held.Job,CharStore.GetGrowType(held)&15,1);var route=AwakeningProfiles.TicketRoute(held,first);
     var used=store.CommitCompletionTicket(held,65,10318999,route,0,(byte)((CharStore.GetGrowType(held)&15)|16));
     if(used.Row==null||(CharStore.GetGrowType(used.Row)>>4)!=1)throw new InvalidDataException("Original consumed first-ticket prerequisite");
     prerequisite=new{Before=held,After=used.Row,Route=route};row=used.Row;prerequisiteCount++;
    }
    row=Hold(row,pair.Key,AdventureRules.Product(pair.Key)!=null?1:variant+1,legacy&&variant==1);inputs.Add((pair.Key,variant,row,prerequisite));
   }
   using var sql=new MySqlConnection(connection);sql.Open();
   string Physical(){string[] Rows(string query){using var q=new MySqlCommand(query,sql);using var r=q.ExecuteReader();var rows=new List<string>();while(r.Read())rows.Add(r.GetString(0));return rows.ToArray();}return JsonSerializer.Serialize(new{Accounts=Rows("SELECT snapshot_json FROM cn100_accounts ORDER BY ordinal_value,account_id"),Characters=Rows("SELECT snapshot_json FROM cn100_characters ORDER by ordinal_value,character_id"),World=Rows("SELECT CONCAT(revision,':',globals_json) FROM cn100_world"),Documents=Rows("SELECT CONCAT(document_key,':',revision,':',payload) FROM cn100_documents ORDER BY document_key")});}
   long Revision(){using var q=new MySqlCommand("SELECT revision FROM cn100_world",sql);return Convert.ToInt64(q.ExecuteScalar());}
   using var stream=new GrowthTicketCaptureStream();var pending=new AuthPending();var auth=new AuthHttpHost(store,log,pending);
   string initial=Physical();long initialMillis=DateTimeOffset.UtcNow.ToUnixTimeMilliseconds();
   var login=(ValueTuple<int,object>)typeof(AuthHttpHost).GetMethod("Login",hidden)!.Invoke(auth,[JsonSerializer.SerializeToUtf8Bytes(new{account=owner,password=secret,mac}),null])!;
   if(login.Item1!=200)throw new InvalidDataException("Original HTTP login");
   var game=new GameServer(config,store,log,pending);var session=new GameSession{Stream=stream,IsLoopback=true,GamePort=10019,Perks=SoloPerks.Legacy};
   var dispatch=typeof(GameServer).GetMethod("DispatchTestSerializedAsync",hidden)!;
   async Task<byte[][]> Call(ushort opcode,byte[] body)
   {
    stream.Reset();var args=new object?[dispatch.GetParameters().Length];args[0]=stream;args[1]=session;args[2]="awakening-ticket";args[3]=opcode;args[4]=body;await(Task)dispatch.Invoke(game,args)!;
    using var input=new MemoryStream(stream.Captured.ToArray());var frames=new List<byte[]>();while(input.Position<input.Length)frames.Add(await Wire.ReadServerFrameAsync(input,CancellationToken.None));return frames.ToArray();
   }
   object[] Cache()=>session.Roster.Select(row=>new{Row=row,FixedRevision=fixedProperty.GetValue(row)}).Cast<object>().ToArray();
   byte[] Body(uint action){var body=new byte[19];BitConverter.GetBytes((ushort)65).CopyTo(body,0);BitConverter.GetBytes(action).CopyTo(body,7);return body;}
   await Call(585,new byte[8].Concat(Encoding.ASCII.GetBytes(mac)).ToArray());await Call(8,[]);await Call(637,[]);string afterRoster=Physical();
   var cases=new List<object>();object? entropy=null;int total=0;
   foreach(var input in inputs)
   {
    int index=cases.Count;checkpoint="entry-"+index;string beforeEntry=Physical();
    if(index!=0){await Call(7,[]);await Call(8,[]);await Call(637,[]);}
    try {await Call(4,BitConverter.GetBytes((ushort)input.Row.Slot));await Call(637,[]);}
    catch(Exception error) when(legacy&&index==1&&error.GetBaseException() is NullReferenceException)
    {
     // Preserve the exact old null-craft input and its real failed C4 prefix.
     // It remains a distinct observation from the ordinary-craft host suite.
     using var captured=new MemoryStream(stream.Captured.ToArray());var frames=new List<byte[]>();while(captured.Position<captured.Length)frames.Add(await Wire.ReadServerFrameAsync(captured,CancellationToken.None));
     var method=new System.Diagnostics.StackTrace(error.GetBaseException(),true).GetFrames()[0].GetMethod();
     if(method?.Name!="ApplyCraftAttributes")throw;
     var failure=new{Input=input.Row,Before=beforeEntry,After=Physical(),Selected=session.Selected,Cache=Cache(),Frames=frames,Error="NullReferenceException",Method=method.Name};
     typeof(GameServer).GetMethod("UnregisterOnline",hidden)!.Invoke(game,[session]);
     File.WriteAllBytes(output,JsonSerializer.SerializeToUtf8Bytes(new{Schema=1,SourceCommit="fd72e69992bcdf9cf46257469944832420df8a28",Host=true,LegacyEntry=true,Initial=initial,InitialMillis=initialMillis,AfterRoster=afterRoster,EntryEntropy=entropy,PriorCases=cases,Failure=failure,AfterClose=Physical()}));
     Console.WriteLine("CSHARP_FD72_AWAKENING_LEGACY_ENTRY_PASS prior=1 refused=1 failure=NullReferenceException original-entry=true native=false");return;
    }
    if(session.Selected?.Id!=input.Row.Id||session.Phase!="Town")throw new InvalidDataException("Original selected Town role");
    string afterEntry=Physical();
    if(entropy==null){var world=JsonSerializer.Deserialize<JsonElement>(afterEntry).GetProperty("World")[0].GetString()!;var campaign=JsonNode.Parse(JsonNode.Parse(world[(world.IndexOf(':')+1)..])!["AdventureAccounts"]![owner]!["AradState"]!.GetValue<string>())!["Campaign"]!;entropy=new{LimitRegion=campaign["LimitRegion"]!.GetValue<int>(),DailyAttributes=campaign["DailyAttributes"]!.DeepClone(),Formation=campaign["Formation"]!.DeepClone()};}
    var wait=1000-(DateTimeOffset.UtcNow-session.LastTicketUse).TotalMilliseconds;if(wait>0)await Task.Delay(TimeSpan.FromMilliseconds(wait+20));
    var selected=session.Selected!;var rule=CompletionTickets.Active[input.Item];uint action=rule.Stage==1?119u:122u;var route=AwakeningProfiles.TicketRoute(selected,AwakeningProfiles.Get(selected.Job,CharStore.GetGrowType(selected)&15,rule.Stage));
    string before=Physical();var negatives=new List<object>();
    var c44=new byte[15];BitConverter.GetBytes((ushort)65).CopyTo(c44,0);BitConverter.GetBytes(0xab1234u).CopyTo(c44,3);BitConverter.GetBytes((uint)input.Item).CopyTo(c44,7);
    foreach(var denied in new[]{(Opcode:(ushort)44,Body:c44),(Opcode:(ushort)507,Body:Body(130)),(Opcode:(ushort)507,Body:Body(action==119?122u:119u))})
    {
     var frames=await Call(denied.Opcode,denied.Body);
     if(Physical()!=before||frames.Length!=1||frames[0][0]!=1||frames[0][16]!=0||session.Selected!=selected)throw new InvalidDataException("Original awakening wrong-entry refusal");
     negatives.Add(new{denied.Opcode,denied.Body,Frames=frames});
    }
    checkpoint="case-"+index;var body=Body(action);long now=DateTimeOffset.UtcNow.ToUnixTimeMilliseconds(),revision=Revision(),last=session.LastTicketUse.ToUnixTimeMilliseconds();var cache=Cache();
    var success=await Call(507,body);string after=Physical();long end=DateTimeOffset.UtcNow.ToUnixTimeMilliseconds();
    if(Revision()!=revision+1||success.Length<10||success[0][0]!=1||BitConverter.ToUInt16(success[0],1)!=507||success[0][16]!=1||session.TicketProjectionCharacter!=selected.Id||(CharStore.GetGrowType(session.Selected)>>4)!=rule.Stage)throw new InvalidDataException("Original awakening durable projection");
    var next=session.Selected;var cacheAfter=Cache();long lastAfter=session.LastTicketUse.ToUnixTimeMilliseconds();int marker=session.TicketProjectionCharacter;
    var repeat=await Call(507,body);if(Physical()!=after||repeat.Length!=1||repeat[0][16]!=0||session.LastTicketUse.ToUnixTimeMilliseconds()!=lastAfter)throw new InvalidDataException("Original awakening repeat");
    cases.Add(new{Item=input.Item,input.Variant,Input=input.Row,input.Prerequisite,BeforeEntry=beforeEntry,AfterEntry=afterEntry,Before=before,After=after,AfterRepeat=Physical(),SelectedBefore=selected,Selected=next,CacheBefore=cache,CacheAfter=cacheAfter,FixedRevision=fixedProperty.GetValue(selected),Body=body,Action=action,Route=route,NowMillis=now,EndMillis=end,LastBefore=last,LastAfter=lastAfter,Marker=marker,Frames=success,RepeatFrames=repeat,Negatives=negatives});total+=success.Length;
    Console.WriteLine($"AWAKENING_TICKET_HOST_CASE index={index} stage={rule.Stage} frames={success.Length}");
   }
   await Call(7,[]);
   File.WriteAllBytes(output,JsonSerializer.SerializeToUtf8Bytes(new{Schema=1,SourceCommit="fd72e69992bcdf9cf46257469944832420df8a28",Host=true,LegacyEntry=legacy,Initial=initial,InitialMillis=initialMillis,AfterRoster=afterRoster,EntryEntropy=entropy,Cases=cases,AfterClose=Physical(),PrerequisiteSaves=prerequisiteCount}));
   File.WriteAllBytes(Path.Combine(directory,"login-proof.json"),JsonSerializer.SerializeToUtf8Bytes(new{Account=owner,LoginPassword=secret,Mac=mac}));
   Console.WriteLine($"CSHARP_FD72_AWAKENING_TICKET_HOST_PASS rules=9 cases={cases.Count} saves={cases.Count} frames={total} negatives={cases.Count*3} repeats={cases.Count} first-prerequisites={prerequisiteCount} original-entry=true");
  }
  catch(Exception error){Console.Error.WriteLine($"AWAKENING_TICKET_HOST_FAIL checkpoint={checkpoint} type={error.GetBaseException().GetType().Name}");foreach(var frame in new System.Diagnostics.StackTrace(error.GetBaseException(),true).GetFrames().Take(5)){var method=frame.GetMethod();Console.Error.WriteLine($"AWAKENING_TICKET_HOST_STACK method={method?.DeclaringType?.FullName}.{method?.Name} line={frame.GetFileLineNumber()}");}Environment.ExitCode=1;}
 }
}
