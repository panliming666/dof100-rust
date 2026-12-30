using FreshRoot;
using MySqlConnector;
using System.Reflection;
using System.Text;
using System.Text.Json;
using System.Text.Json.Nodes;
using System.Text.RegularExpressions;

internal static class NativeGrowthEquipHost
{
 internal static async Task Read(string output,bool passFlow=false,bool edges=false,bool closedPass=false)
 {
  if(closedPass)passFlow=true;
  string checkpoint="preflight";
  try
  {
   string connection=Environment.GetEnvironmentVariable("CN100_MYSQL_CONNECTION")??"",secret=Environment.GetEnvironmentVariable("CN100_SYNTHETIC_LOGIN_SECRET")??"",mac=Environment.GetEnvironmentVariable("CN100_BAG_PROTECTION_MAC")??"";
   var options=new MySqlConnectionStringBuilder(connection);
   if(options.Server!="127.0.0.1"||options.Port!=33360||!Regex.IsMatch(options.UserID,"^cn100_audit_[a-f0-9]{12}$")||!Regex.IsMatch(options.Database,"^dnf100_growth_equip_source_[0-9]+$")||!Regex.IsMatch(secret,"^[a-f0-9]{32}$")||!Regex.IsMatch(mac,"^[a-f0-9]{12}$"))throw new InvalidDataException("Isolated original ticket host");
   string directory=Path.GetDirectoryName(Path.GetFullPath(output))!;Directory.CreateDirectory(directory);
   var config=new AppConfig();CharStore.InitializeMySql(config);var log=new FileLog(Path.Combine(directory,"growth-host-log"));var store=new CharStore(config,log,Path.Combine(directory,"growth-host-world"));
   if(store.Counts()!=(0,0)||!store.CreateAccount("growth_ticket",secret))throw new InvalidDataException("Original empty account");
   var main=store.CreateCharacter("growth_ticket","EquipTicket",0,0,0)??throw new InvalidDataException("Original main role");
   var peer=store.CreateCharacter("growth_ticket","EquipPeer",0,1,0)??throw new InvalidDataException("Original sibling");
   CharRow? low=null;
   if(edges){low=store.CreateCharacter("growth_ticket","TicketLow",0,2,0)??throw new InvalidDataException("Original low-level role");if(store.AddExp(low.AccountId,low.Id,CharStore.TotalExpForLevel(59)).Level!=59)throw new InvalidDataException("Original AddExp below ticket requirement");low=store.FindCharacter(low.Id)!;}
   if(store.AddExp(main.AccountId,main.Id,CharStore.TotalExpForLevel(100)).Level!=100)throw new InvalidDataException("Original AddExp level prerequisite");
   var baseline=store.FindCharacter(main.Id)!;
   const BindingFlags hidden=BindingFlags.Static|BindingFlags.Instance|BindingFlags.NonPublic;
   var withInventory=typeof(CharStore).GetMethod("WithInventory",hidden,null,[typeof(string),typeof(List<(int,long,long)>)],null)!;
   var commit=typeof(CharStore).GetMethod("CommitCharacterState",hidden,null,[typeof(CharRow),typeof(string)],null)!;
   var fixedProperty=typeof(CharRow).GetProperty("FixedMaterialRevision",hidden)!;
   CharRow Archive(long ticket,ushort opcode,int position=65,bool locked=false,bool completed=false,bool flagged=false,bool expired=false,bool useLow=false,bool pair=false)
   {
    var rule=CompletionTickets.Active[ticket];long count=opcode==507&&AdventureRules.Product(ticket)==null?2:1;
    var source=useLow?low!:baseline;var root=JsonNode.Parse(source.StateJson)!.AsObject();root["completed_quests"]=completed?new JsonArray(rule.Quests[1]):new JsonArray(3145,3145);root["accepted_quests"]=new JsonArray(rule.Quests[0],rule.Quests[0],rule.Quests[1]);
    if(flagged)root["ex_equip_slot_stat"]=rule.SlotBit;
    if(locked)root["sort_lock"]=new JsonObject{[position.ToString()]=ticket};
    var items=passFlow||pair?new List<(int,long,long)>{(65,10319001,1),(66,10319002,1)}:new List<(int,long,long)>{(position,ticket,count)};
    if(passFlow||pair)root["accepted_quests"]=new JsonArray(674,649,675,650);
    string state=(string)withInventory.Invoke(null,[root.ToJsonString(),items])!;
    if(expired){var timed=JsonNode.Parse(state)!.AsObject();timed["adventure_item_expiry"]=new JsonObject{[position.ToString()]=new JsonArray(ticket,DateTimeOffset.UtcNow.ToUnixTimeSeconds()-1)};state=timed.ToJsonString();}
    var previous=store.FindCharacter(source.Id)!;
    return(CharRow?)commit.Invoke(store,[previous,state])??throw new InvalidDataException("Original held ticket archive");
   }
   using var sql=new MySqlConnection(connection);sql.Open();
   string Physical(){string[] Rows(string query){using var q=new MySqlCommand(query,sql);using var r=q.ExecuteReader();var rows=new List<string>();while(r.Read())rows.Add(r.GetString(0));return rows.ToArray();}return JsonSerializer.Serialize(new{Accounts=Rows("SELECT snapshot_json FROM cn100_accounts ORDER BY ordinal_value,account_id"),Characters=Rows("SELECT snapshot_json FROM cn100_characters ORDER BY ordinal_value,character_id"),World=Rows("SELECT CONCAT(revision,':',globals_json) FROM cn100_world"),Documents=Rows("SELECT CONCAT(document_key,':',revision,':',payload) FROM cn100_documents ORDER BY document_key")});}
   long Revision(){using var q=new MySqlCommand("SELECT revision FROM cn100_world",sql);return Convert.ToInt64(q.ExecuteScalar());}
   var stream=new GrowthTicketCaptureStream();
   var pending=new AuthPending();var auth=new AuthHttpHost(store,log,pending);
   checkpoint="first-archive";Archive(edges?10319001:10158900,44);string initial=Physical();long initialMillis=DateTimeOffset.UtcNow.ToUnixTimeMilliseconds();
   var login=(ValueTuple<int,object>)typeof(AuthHttpHost).GetMethod("Login",hidden)!.Invoke(auth,[JsonSerializer.SerializeToUtf8Bytes(new{account=main.AccountId,password=secret,mac}),null])!;
   if(login.Item1!=200)throw new InvalidDataException("Original HTTP login");
   var game=new GameServer(config,store,log,pending);var session=new GameSession{Stream=stream,IsLoopback=true,GamePort=10019,Perks=SoloPerks.Legacy};
   if(edges)Console.WriteLine($"FIXTURE_ACTIVITY_PRECONDITION master={(game.Activities.Read().MasterEnabled?1:0)} pass={(game.Activities.Enabled(2520)?1:0)}");
   if(game.Activities.Read().MasterEnabled||game.Activities.Enabled(2520))throw new InvalidDataException("Original isolated managed activity prerequisite");
   var dispatch=typeof(GameServer).GetMethod("DispatchTestSerializedAsync",hidden)!;
   async Task<byte[][]> Captured(){using var input=new MemoryStream(stream.Captured.ToArray());var frames=new List<byte[]>();while(input.Position<input.Length)frames.Add(await Wire.ReadServerFrameAsync(input,CancellationToken.None));return frames.ToArray();}
   async Task<byte[][]> Call(ushort opcode,byte[] body,int? failAt=null)
   {
    stream.Reset();stream.FailAt=failAt;var args=new object?[dispatch.GetParameters().Length];args[0]=stream;args[1]=session;args[2]="growth-equip-ticket";args[3]=opcode;args[4]=body;
    await(Task)dispatch.Invoke(game,args)!;return await Captured();
   }
   object[] Cache()=>session.Roster.Select(row=>new{Row=row,FixedRevision=fixedProperty.GetValue(row)}).Cast<object>().ToArray();
   object? PassView()=>session.BattlePassView is {} shown?new{shown.Character,shown.Day,shown.Revision}:null;
   byte[] Body(long ticket,ushort opcode,ushort slot=65)
   {
    if(opcode==507){var body=new byte[19];BitConverter.GetBytes(slot).CopyTo(body,0);BitConverter.GetBytes(130u).CopyTo(body,7);return body;}
    var expanded=new byte[15];BitConverter.GetBytes(slot).CopyTo(expanded,0);BitConverter.GetBytes(0x00ab1234u).CopyTo(expanded,3);BitConverter.GetBytes((uint)ticket).CopyTo(expanded,7);return expanded;
   }
   checkpoint="entry";await Call(585,new byte[8].Concat(Encoding.ASCII.GetBytes(mac)).ToArray());await Call(8,[]);await Call(637,[]);string afterRoster=Physical();await Call(4,[0,0]);await Call(637,[]);string afterEntry=Physical();
   if(session.Selected?.Id!=main.Id||session.Phase!="Town")throw new InvalidDataException("Original selected Town owner");
   var world=JsonSerializer.Deserialize<JsonElement>(afterEntry).GetProperty("World")[0].GetString()!;var campaign=JsonNode.Parse(JsonNode.Parse(world[(world.IndexOf(':')+1)..])!["AdventureAccounts"]![main.AccountId]!["AradState"]!.GetValue<string>())!["Campaign"]!;
   var entropy=new{LimitRegion=campaign["LimitRegion"]!.GetValue<int>(),DailyAttributes=campaign["DailyAttributes"]!.DeepClone(),Formation=campaign["Formation"]!.DeepClone()};
   ActivityControl.Snapshot? activity=null;
   if(passFlow){var configured=game.Activities.Read();activity=game.Activities.Update(configured.Revision,true,configured.Events.Select(entry=>entry with{Enabled=entry.Id==2520}).ToArray());if(!game.Activities.Enabled(2520))throw new InvalidDataException("Original managed pass activation after entry");}
   var cases=new List<object>();var boundaries=new List<object>();
   var operations=edges?new[]{(Ticket:10319001L,Opcode:(ushort)44,Slot:(ushort)65)}:passFlow?new[]{(Ticket:10319001L,Opcode:(ushort)44,Slot:(ushort)65),(Ticket:10319002L,Opcode:(ushort)507,Slot:(ushort)66)}:
    CompletionTickets.Active.Where(pair=>pair.Value.Stage==0&&pair.Value.SlotBit!=0).OrderBy(pair=>pair.Key).SelectMany(pair=>new ushort[]{44,507}.Select(opcode=>(Ticket:pair.Key,Opcode:opcode,Slot:(ushort)65))).ToArray();
   foreach(var operation in operations)
   {
    long ticket=operation.Ticket;ushort opcode=operation.Opcode;
    checkpoint="case-"+cases.Count;string beforeArchive=Physical();CharRow? archive=null;
    if(cases.Count!=0&&!passFlow){archive=Archive(ticket,opcode);await Call(7,[]);await Call(8,[]);await Call(637,[]);await Call(4,[0,0]);await Call(637,[]);}
    var wait=1000-(DateTimeOffset.UtcNow-session.LastTicketUse).TotalMilliseconds;if(wait>0)await Task.Delay(TimeSpan.FromMilliseconds(wait+20));
    var selected=session.Selected!;var cache=Cache();var passBefore=PassView();long now=DateTimeOffset.UtcNow.ToUnixTimeMilliseconds();string before=Physical();long revision=Revision();var body=Body(ticket,opcode,operation.Slot);var lastBefore=session.LastTicketUse;
    var frames=await Call(opcode,body);string after=Physical();long delta=Revision()-revision;
    if(delta!=1||frames.Length<10||frames[0][0]!=1||BitConverter.ToUInt16(frames[0],1)!=opcode||frames[0][16]!=1||session.TicketProjectionCharacter!=main.Id)throw new InvalidDataException("Original ticket success, projection and single commit");
    long end=DateTimeOffset.UtcNow.ToUnixTimeMilliseconds();var selectedAfter=session.Selected;var cacheAfter=Cache();long lastAfter=session.LastTicketUse.ToUnixTimeMilliseconds();int marker=session.TicketProjectionCharacter;
    var repeat=await Call(opcode,body);string afterRepeat=Physical();
    if(afterRepeat!=after||repeat.Length!=1||repeat[0][0]!=1||repeat[0][16]!=0||session.LastTicketUse.ToUnixTimeMilliseconds()!=lastAfter)throw new InvalidDataException("Original same-request idempotent rejection");
    cases.Add(new{Ticket=ticket,Opcode=opcode,Body=body,BeforeArchive=beforeArchive,Archive=archive,Before=before,After=after,SelectedBefore=selected,Selected=selectedAfter,CacheBefore=cache,CacheAfter=cacheAfter,FixedRevision=fixedProperty.GetValue(selected),LastBefore=lastBefore.ToUnixTimeMilliseconds(),LastAfter=lastAfter,NowMillis=now,EndMillis=end,Marker=marker,Frames=frames,RepeatFrames=repeat,AfterRepeat=afterRepeat,PassViewBefore=passBefore,PassViewAfter=PassView()});
    Console.WriteLine($"GROWTH_EQUIP_HOST_CASE index={cases.Count-1} opcode={opcode} frames={frames.Length} repeat=1");
   }
   if(edges)
   {
    async Task Prepare(long ticket=10319001,ushort opcode=44,int position=65,bool locked=false,bool completed=false,bool flagged=false,bool expired=false,bool useLow=false,bool pair=false)
    {
     Archive(ticket,opcode,position,locked,completed,flagged,expired,useLow,pair);await Call(7,[]);await Call(8,[]);await Call(637,[]);await Call(4,[useLow?(byte)2:(byte)0,0]);await Call(637,[]);
     var wait=1000-(DateTimeOffset.UtcNow-session.LastTicketUse).TotalMilliseconds;if(wait>0)await Task.Delay(TimeSpan.FromMilliseconds(wait+20));
    }
    async Task Boundary(string name,ushort opcode,byte[] body,bool saved=false,int expectedFrames=1,int? failAt=null,bool denied=false,string? beforeExternal=null,object[]? externalSteps=null)
    {
     checkpoint=name;var selected=session.Selected;var cache=Cache();string phase=session.Phase;bool current=(bool)typeof(GameServer).GetMethod("CurrentPlayer",hidden)!.Invoke(game,[session])!;
     long now=DateTimeOffset.UtcNow.ToUnixTimeMilliseconds();long last=session.LastTicketUse.ToUnixTimeMilliseconds();int marker=session.TicketProjectionCharacter;string before=Physical();long revision=Revision();
     if(denied){using var command=new MySqlCommand("CREATE TRIGGER growth_ticket_deny BEFORE UPDATE ON cn100_characters FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='synthetic ticket host rollback'",sql);command.ExecuteNonQuery();}
     byte[][] frames;string? error=null;
     try{frames=await Call(opcode,body,failAt);}catch(Exception failure){error=failure.GetBaseException().GetType().Name;frames=await Captured();}finally{if(denied){using var command=new MySqlCommand("DROP TRIGGER growth_ticket_deny",sql);command.ExecuteNonQuery();}}
     string after=Physical();long delta=Revision()-revision;
     if(delta!=(saved?1:0)||frames.Length!=expectedFrames||error!=(failAt.HasValue?"IOException":null))throw new InvalidDataException("Original boundary commit and complete prefix");
     if(!saved&&(selected!=session.Selected||last!=session.LastTicketUse.ToUnixTimeMilliseconds()||marker!=session.TicketProjectionCharacter))throw new InvalidDataException("Original rejected ticket changed runtime");
     boundaries.Add(new{Name=name,Opcode=opcode,Body=body,BeforeExternal=beforeExternal??before,ExternalSteps=externalSteps??[],Before=before,After=after,SelectedBefore=selected,Selected=session.Selected,CacheBefore=cache,CacheAfter=Cache(),FixedRevision=selected==null?null:fixedProperty.GetValue(selected),Phase=phase,Current=current,NowMillis=now,LastBefore=last,LastAfter=session.LastTicketUse.ToUnixTimeMilliseconds(),MarkerBefore=marker,Marker=session.TicketProjectionCharacter,Saved=saved,Frames=frames,Error=error,FailAt=failAt,SqlDenied=denied});
     Console.WriteLine($"GROWTH_EQUIP_EDGE_CASE index={boundaries.Count-1} saved={saved} frames={frames.Length} io={failAt.HasValue}");
    }
    await Prepare(useLow:true);await Boundary("below-level44",44,Body(10319001,44));await Boundary("below-level507",507,Body(10319001,507));
    await Prepare(flagged:true);await Boundary("slot-open44",44,Body(10319001,44));await Boundary("slot-open507",507,Body(10319001,507));
    await Prepare(completed:true);await Boundary("terminal-done44",44,Body(10319001,44));await Boundary("terminal-done507",507,Body(10319001,507));
    await Prepare(locked:true);await Boundary("source-locked44",44,Body(10319001,44));await Boundary("source-locked507",507,Body(10319001,507));
    await Prepare(position:121);await Boundary("wrong-position44",44,Body(10319001,44,121));await Boundary("wrong-position507",507,Body(10319001,507,121));
    await Prepare(ticket:10303917,expired:true);await Boundary("expired-adventure44",44,Body(10303917,44));await Boundary("expired-adventure507",507,Body(10303917,507));
    await Prepare();var wrong=Body(10319002,44);await Boundary("wrong-code44",44,wrong);var bad=Body(10319001,507);bad[3]=1;await Boundary("bad-zero507",507,bad,expectedFrames:0);await Boundary("truncated507",507,Body(10319001,507)[..18],expectedFrames:0);
    await Boundary("store-denied44",44,Body(10319001,44),denied:true);await Boundary("store-denied507",507,Body(10319001,507),denied:true);
    await Prepare(opcode:507);string beforeExternal=Physical();var fresh=store.FindCharacter(main.Id)!;var root=JsonNode.Parse(fresh.StateJson)!.AsObject();root["gold"]=CharStore.GetGold(fresh)+1;var changed=(CharRow?)commit.Invoke(store,[fresh,root.ToJsonString()])??throw new InvalidDataException("Original raw change");
    await Boundary("stale-raw44",44,Body(10319001,44),beforeExternal:beforeExternal,externalSteps:[new{Row=changed}]);await Boundary("fresh-raw507",507,Body(10319001,507),true,10);
    await Prepare(opcode:507);beforeExternal=Physical();var steps=new List<object>();
    foreach(long count in new long[]{1,0}){fresh=store.FindCharacter(peer.Id)!;root=JsonNode.Parse(fresh.StateJson)!.AsObject();var items=CharStore.GetInventory(fresh).Where(item=>item.ItemId!=3033).ToList();if(count>0)items.Add((363,3033,count));root["inventory"]=new JsonArray(items.Select(item=>(JsonNode)new JsonArray(item.Slot,item.ItemId,item.Count)).ToArray());changed=(CharRow?)commit.Invoke(store,[fresh,root.ToJsonString()])??throw new InvalidDataException("Original shared hidden change");steps.Add(new{Row=changed});}
    await Boundary("stale-hidden44",44,Body(10319001,44),beforeExternal:beforeExternal,externalSteps:steps.ToArray());await Boundary("fresh-hidden507",507,Body(10319001,507),true,10);
    await Prepare();await Call(120,[]);if(session.Phase=="Town")throw new InvalidDataException("Original C120 non-Town prerequisite");await Boundary("non-town44",44,Body(10319001,44));await Boundary("non-town507",507,Body(10319001,507),expectedFrames:(bool)typeof(GameServer).GetMethod("CurrentPlayer",hidden)!.Invoke(game,[session])!?1:0);
    await Call(7,[]);await Boundary("unselected44",44,Body(10319001,44));await Boundary("unselected507",507,Body(10319001,507),expectedFrames:0);
    for(int fault=0;fault<10;fault++)
    {
     if(fault!=0){checkpoint="reconnect-"+fault;var renewed=(ValueTuple<int,object>)typeof(AuthHttpHost).GetMethod("Login",hidden)!.Invoke(auth,[JsonSerializer.SerializeToUtf8Bytes(new{account=main.AccountId,password=secret,mac}),null])!;if(renewed.Item1!=200)throw new InvalidDataException("Original IO reconnect");stream.Dispose();stream=new GrowthTicketCaptureStream();session=new GameSession{Stream=stream,IsLoopback=true,GamePort=10019,Perks=SoloPerks.Legacy};await Call(585,new byte[8].Concat(Encoding.ASCII.GetBytes(mac)).ToArray());}
     checkpoint="prepare-io-"+fault;await Prepare();await Boundary("send-failure-"+fault,44,Body(10319001,44),true,fault,fault);checkpoint="unregister-io-"+fault;typeof(GameServer).GetMethod("UnregisterOnline",hidden)!.Invoke(game,[session]);
    }
   }
   if(closedPass)
   {
    if(cases.Count!=2||!game.Activities.Enabled(2520))throw new InvalidDataException("Original live business ledger prerequisite");
    string book=JsonSerializer.Serialize(store.GetBattlePass(main.AccountId));
    var configured=game.Activities.Read();var closed=game.Activities.Update(configured.Revision,false,configured.Events.ToArray());
    if(game.Activities.Enabled(2520)||closed.MasterEnabled)throw new InvalidDataException("Original managed pass closure");
    var closedCases=new List<object>();
    foreach(byte index in new byte[]{0,1,0})
    {
     checkpoint="closed-roster-"+closedCases.Count;
     await Call(7,[]);typeof(GameServer).GetMethod("UnregisterOnline",hidden)!.Invoke(game,[session]);stream.Dispose();
     stream=new GrowthTicketCaptureStream();session=new GameSession{Stream=stream,IsLoopback=true,GamePort=10019,Perks=SoloPerks.Legacy};
     string before=Physical();long millis=DateTimeOffset.UtcNow.ToUnixTimeMilliseconds();
     var renewed=(ValueTuple<int,object>)typeof(AuthHttpHost).GetMethod("Login",hidden)!.Invoke(auth,[JsonSerializer.SerializeToUtf8Bytes(new{account=main.AccountId,password=secret,mac}),null])!;
     if(renewed.Item1!=200)throw new InvalidDataException("Original closed-pass HTTP login");
     var loginFrames=await Call(585,new byte[8].Concat(Encoding.ASCII.GetBytes(mac)).ToArray());var rosterFrames=await Call(8,[]);await Call(637,[]);string closedAfterRoster=Physical();
     checkpoint="closed-selection-"+closedCases.Count;long entryMillis=DateTimeOffset.UtcNow.ToUnixTimeMilliseconds();long rev=Revision();
     var entryFrames=await Call(4,[index,0]);await Call(637,[]);string after=Physical();
     if(session.Selected?.Id!=(index==0?main.Id:peer.Id)||session.Phase!="Town"||entryFrames[0][0]!=1||BitConverter.ToUInt16(entryFrames[0],1)!=4||entryFrames[0][16]!=1||session.BattlePassView!=null||book!=JsonSerializer.Serialize(store.GetBattlePass(main.AccountId)))throw new InvalidDataException("Original closed pass retained, no projection and selected Town");
     if(entryFrames.Any(frame=>frame[0]==0&&BitConverter.ToUInt16(frame,1) is 1850 or 1851 or 1852))throw new InvalidDataException("Original closed pass has no projection");
     closedCases.Add(JsonSerializer.SerializeToElement(new{Index=index,Before=before,NowMillis=millis,EntryMillis=entryMillis,AfterRoster=closedAfterRoster,After=after,Delta=Revision()-rev,LoginFrames=loginFrames,RosterFrames=rosterFrames,Frames=entryFrames,Selected=session.Selected,Cache=Cache(),BattlePass=store.GetBattlePass(main.AccountId)}));
     Console.WriteLine($"CLOSED_PASS_ENTRY_SOURCE_CASE index={closedCases.Count-1} frames={entryFrames.Length} ledger-retained=true");
    }
    await Call(7,[]);
    File.WriteAllBytes(output,JsonSerializer.SerializeToUtf8Bytes(new{Schema=1,SourceCommit="fd72e69992bcdf9cf46257469944832420df8a28",ClosedPass=true,Activity=closed,EntryEntropy=entropy,SetupCases=cases,Ledger=JsonSerializer.Deserialize<JsonElement>(book),Cases=closedCases,AfterClose=Physical()}));
    File.WriteAllBytes(Path.Combine(directory,"login-proof.json"),JsonSerializer.SerializeToUtf8Bytes(new{Account=main.AccountId,LoginPassword=secret,Mac=mac}));
    Console.WriteLine("CSHARP_FD72_CLOSED_PASS_ENTRY_PASS setup=2 sessions=3 retained=true original-http=true");stream.Dispose();return;
   }
   if(!edges)await Call(7,[]);
   File.WriteAllBytes(output,JsonSerializer.SerializeToUtf8Bytes(new{Schema=1,SourceCommit="fd72e69992bcdf9cf46257469944832420df8a28",Host=true,PassFlow=passFlow,Edges=edges,ActivityAfterEntry=activity,Initial=initial,InitialMillis=initialMillis,AfterRoster=afterRoster,AfterEntry=afterEntry,EntryEntropy=entropy,Cases=cases,BoundaryCases=boundaries,AfterClose=Physical()}));
   File.WriteAllBytes(Path.Combine(directory,"login-proof.json"),JsonSerializer.SerializeToUtf8Bytes(new{Account=main.AccountId,LoginPassword=secret,Mac=mac}));
   Console.WriteLine(edges?"CSHARP_FD72_GROWTH_EQUIP_EDGES_PASS positive=1 boundary=35 io=10 fresh507=2 original-entry=true":passFlow?"CSHARP_FD72_GROWTH_EQUIP_PASS_HOST_PASS cases=2 saves=2 repeats=2 opcodes=44,507 managed-after-entry=true":"CSHARP_FD72_GROWTH_EQUIP_TICKET_HOST_PASS rules=17 cases=34 saves=34 repeats=34 opcodes=44,507 original-entry=true");
   stream.Dispose();
  }
  catch(Exception error){Console.Error.WriteLine($"GROWTH_EQUIP_HOST_FAIL checkpoint={checkpoint} type={error.GetBaseException().GetType().Name}");foreach(var frame in new System.Diagnostics.StackTrace(error.GetBaseException(),true).GetFrames().Take(5)){var method=frame.GetMethod();Console.Error.WriteLine($"GROWTH_EQUIP_HOST_STACK method={method?.DeclaringType?.FullName}.{method?.Name} line={frame.GetFileLineNumber()}");}Environment.ExitCode=1;}
 }
}
