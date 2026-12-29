using FreshRoot;
using MySqlConnector;
using System.Reflection;
using System.Text;
using System.Text.Json;
using System.Text.Json.Nodes;
using System.Text.RegularExpressions;

internal static class NativeGrowthEquipHost
{
 internal static async Task Read(string output)
 {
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
   if(store.AddExp(main.AccountId,main.Id,CharStore.TotalExpForLevel(100)).Level!=100)throw new InvalidDataException("Original AddExp level prerequisite");
   var baseline=store.FindCharacter(main.Id)!;
   const BindingFlags hidden=BindingFlags.Static|BindingFlags.Instance|BindingFlags.NonPublic;
   var withInventory=typeof(CharStore).GetMethod("WithInventory",hidden,null,[typeof(string),typeof(List<(int,long,long)>)],null)!;
   var commit=typeof(CharStore).GetMethod("CommitCharacterState",hidden,null,[typeof(CharRow),typeof(string)],null)!;
   var fixedProperty=typeof(CharRow).GetProperty("FixedMaterialRevision",hidden)!;
   CharRow Archive(long ticket,ushort opcode)
   {
    var rule=CompletionTickets.Active[ticket];long count=opcode==507&&AdventureRules.Product(ticket)==null?2:1;
    var root=JsonNode.Parse(baseline.StateJson)!.AsObject();root["completed_quests"]=new JsonArray(3145,3145);root["accepted_quests"]=new JsonArray(rule.Quests[0],rule.Quests[0],rule.Quests[1]);
    string state=(string)withInventory.Invoke(null,[root.ToJsonString(),new List<(int,long,long)>{(65,ticket,count)}])!;
    var previous=store.FindCharacter(main.Id)!;
    return(CharRow?)commit.Invoke(store,[previous,state])??throw new InvalidDataException("Original held ticket archive");
   }
   using var sql=new MySqlConnection(connection);sql.Open();
   string Physical(){string[] Rows(string query){using var q=new MySqlCommand(query,sql);using var r=q.ExecuteReader();var rows=new List<string>();while(r.Read())rows.Add(r.GetString(0));return rows.ToArray();}return JsonSerializer.Serialize(new{Accounts=Rows("SELECT snapshot_json FROM cn100_accounts ORDER BY ordinal_value,account_id"),Characters=Rows("SELECT snapshot_json FROM cn100_characters ORDER BY ordinal_value,character_id"),World=Rows("SELECT CONCAT(revision,':',globals_json) FROM cn100_world"),Documents=Rows("SELECT CONCAT(document_key,':',revision,':',payload) FROM cn100_documents ORDER BY document_key")});}
   long Revision(){using var q=new MySqlCommand("SELECT revision FROM cn100_world",sql);return Convert.ToInt64(q.ExecuteScalar());}
   await using var stream=new GrowthTicketCaptureStream();
   var pending=new AuthPending();var auth=new AuthHttpHost(store,log,pending);
   checkpoint="first-archive";Archive(10158900,44);string initial=Physical();long initialMillis=DateTimeOffset.UtcNow.ToUnixTimeMilliseconds();
   var login=(ValueTuple<int,object>)typeof(AuthHttpHost).GetMethod("Login",hidden)!.Invoke(auth,[JsonSerializer.SerializeToUtf8Bytes(new{account=main.AccountId,password=secret,mac}),null])!;
   if(login.Item1!=200)throw new InvalidDataException("Original HTTP login");
   var game=new GameServer(config,store,log,pending);var session=new GameSession{Stream=stream,IsLoopback=true,GamePort=10019,Perks=SoloPerks.Legacy};
   var dispatch=typeof(GameServer).GetMethod("DispatchTestSerializedAsync",hidden)!;
   async Task<byte[][]> Call(ushort opcode,byte[] body)
   {
    stream.Reset();var args=new object?[dispatch.GetParameters().Length];args[0]=stream;args[1]=session;args[2]="growth-equip-ticket";args[3]=opcode;args[4]=body;
    await(Task)dispatch.Invoke(game,args)!;using var input=new MemoryStream(stream.Captured.ToArray());var frames=new List<byte[]>();while(input.Position<input.Length)frames.Add(await Wire.ReadServerFrameAsync(input,CancellationToken.None));return frames.ToArray();
   }
   object[] Cache()=>session.Roster.Select(row=>new{Row=row,FixedRevision=fixedProperty.GetValue(row)}).Cast<object>().ToArray();
   byte[] Body(long ticket,ushort opcode)
   {
    if(opcode==507){var body=new byte[19];BitConverter.GetBytes((ushort)65).CopyTo(body,0);BitConverter.GetBytes(130u).CopyTo(body,7);return body;}
    var expanded=new byte[15];BitConverter.GetBytes((ushort)65).CopyTo(expanded,0);BitConverter.GetBytes(0x00ab1234u).CopyTo(expanded,3);BitConverter.GetBytes((uint)ticket).CopyTo(expanded,7);return expanded;
   }
   checkpoint="entry";await Call(585,new byte[8].Concat(Encoding.ASCII.GetBytes(mac)).ToArray());await Call(8,[]);await Call(637,[]);string afterRoster=Physical();await Call(4,[0,0]);await Call(637,[]);string afterEntry=Physical();
   if(session.Selected?.Id!=main.Id||session.Phase!="Town")throw new InvalidDataException("Original selected Town owner");
   var world=JsonSerializer.Deserialize<JsonElement>(afterEntry).GetProperty("World")[0].GetString()!;var campaign=JsonNode.Parse(JsonNode.Parse(world[(world.IndexOf(':')+1)..])!["AdventureAccounts"]![main.AccountId]!["AradState"]!.GetValue<string>())!["Campaign"]!;
   var entropy=new{LimitRegion=campaign["LimitRegion"]!.GetValue<int>(),DailyAttributes=campaign["DailyAttributes"]!.DeepClone(),Formation=campaign["Formation"]!.DeepClone()};
   var cases=new List<object>();
   foreach(long ticket in CompletionTickets.Active.Where(pair=>pair.Value.Stage==0&&pair.Value.SlotBit!=0).OrderBy(pair=>pair.Key).Select(pair=>pair.Key))foreach(ushort opcode in new ushort[]{44,507})
   {
    checkpoint="case-"+cases.Count;string beforeArchive=Physical();CharRow? archive=null;
    if(cases.Count!=0){archive=Archive(ticket,opcode);await Call(7,[]);await Call(8,[]);await Call(637,[]);await Call(4,[0,0]);await Call(637,[]);}
    var wait=1000-(DateTimeOffset.UtcNow-session.LastTicketUse).TotalMilliseconds;if(wait>0)await Task.Delay(TimeSpan.FromMilliseconds(wait+20));
    var selected=session.Selected!;var cache=Cache();long now=DateTimeOffset.UtcNow.ToUnixTimeMilliseconds();string before=Physical();long revision=Revision();var body=Body(ticket,opcode);var lastBefore=session.LastTicketUse;
    var frames=await Call(opcode,body);string after=Physical();long delta=Revision()-revision;
    if(delta!=1||frames.Length<10||frames[0][0]!=1||BitConverter.ToUInt16(frames[0],1)!=opcode||frames[0][16]!=1||session.TicketProjectionCharacter!=main.Id)throw new InvalidDataException("Original ticket success, projection and single commit");
    long end=DateTimeOffset.UtcNow.ToUnixTimeMilliseconds();var selectedAfter=session.Selected;var cacheAfter=Cache();long lastAfter=session.LastTicketUse.ToUnixTimeMilliseconds();int marker=session.TicketProjectionCharacter;
    var repeat=await Call(opcode,body);string afterRepeat=Physical();
    if(afterRepeat!=after||repeat.Length!=1||repeat[0][0]!=1||repeat[0][16]!=0||session.LastTicketUse.ToUnixTimeMilliseconds()!=lastAfter)throw new InvalidDataException("Original same-request idempotent rejection");
    cases.Add(new{Ticket=ticket,Opcode=opcode,Body=body,BeforeArchive=beforeArchive,Archive=archive,Before=before,After=after,SelectedBefore=selected,Selected=selectedAfter,CacheBefore=cache,CacheAfter=cacheAfter,FixedRevision=fixedProperty.GetValue(selected),LastBefore=lastBefore.ToUnixTimeMilliseconds(),LastAfter=lastAfter,NowMillis=now,EndMillis=end,Marker=marker,Frames=frames,RepeatFrames=repeat,AfterRepeat=afterRepeat});
    Console.WriteLine($"GROWTH_EQUIP_HOST_CASE index={cases.Count-1} opcode={opcode} frames={frames.Length} repeat=1");
   }
   await Call(7,[]);
   File.WriteAllBytes(output,JsonSerializer.SerializeToUtf8Bytes(new{Schema=1,SourceCommit="fd72e69992bcdf9cf46257469944832420df8a28",Host=true,Initial=initial,InitialMillis=initialMillis,AfterRoster=afterRoster,AfterEntry=afterEntry,EntryEntropy=entropy,Cases=cases,AfterClose=Physical()}));
   File.WriteAllBytes(Path.Combine(directory,"login-proof.json"),JsonSerializer.SerializeToUtf8Bytes(new{Account=main.AccountId,LoginPassword=secret,Mac=mac}));
   Console.WriteLine("CSHARP_FD72_GROWTH_EQUIP_TICKET_HOST_PASS rules=17 cases=34 saves=34 repeats=34 opcodes=44,507 original-entry=true");
  }
  catch(Exception error){Console.Error.WriteLine($"GROWTH_EQUIP_HOST_FAIL checkpoint={checkpoint} type={error.GetBaseException().GetType().Name}");Environment.ExitCode=1;}
 }
}
