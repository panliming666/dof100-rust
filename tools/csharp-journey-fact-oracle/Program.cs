using System.Buffers.Binary;
using System.Net;
using System.Net.Sockets;
using System.Text;
using System.Text.Json;
using System.Text.Json.Nodes;
using System.Text.RegularExpressions;
using System.Reflection;
using FreshRoot;
using MySqlConnector;
const string Pin="68d38fbd5e2a26e6cbef6a500325a27299ddac1f";
string rust=Environment.GetEnvironmentVariable("RUST_COMMIT")??"";
if(args.Length!=1||Environment.GetEnvironmentVariable("SOURCE_COMMIT")!=Pin||!Regex.IsMatch(rust,"^[0-9a-f]{40}$"))throw new InvalidDataException("Source and native commit pins required");
string connection=Environment.GetEnvironmentVariable("CN100_MYSQL_CONNECTION")??throw new InvalidDataException("Dedicated database required");
var options=new MySqlConnectionStringBuilder(connection);
if(options.Server!="127.0.0.1"||options.Port!=33360||options.UserID!="cn100_audit"||string.IsNullOrEmpty(options.Password)||!Regex.IsMatch(options.Database,"^dnf100_journey_fact_source_[0-9]+$"))throw new InvalidDataException("Dedicated loopback fixture required");
string output=Path.GetFullPath(args[0]),dir=Path.GetDirectoryName(output)!;
Directory.CreateDirectory(dir);
var cfg=new AppConfig();CharStore.InitializeMySql(cfg);
var log=new FileLog(Path.Combine(dir,"fact-source-log"));
var store=new CharStore(cfg,log,Path.Combine(dir,"fact-source-world"));
if(store.Counts()!=(0,0)||!store.CreateAccount("tcp_account","tcp-test-only"))throw new InvalidDataException("Source account required");
const BindingFlags Hidden=BindingFlags.NonPublic|BindingFlags.Instance;
var commit=typeof(CharStore).GetMethod("CommitCharacterState",Hidden,null,[typeof(CharRow),typeof(string),typeof(int)],null)!;
var roles=new List<CharRow>();
for(int slot=0;slot<13;slot++)
{
    var row=store.CreateCharacter("tcp_account",$"拾取{slot:D2}",0,slot,0)??throw new InvalidDataException("Source original role creation");
    var state=JsonNode.Parse(row.StateJson)!.AsObject();state["tutorial_finished"]=true;state["accepted_quests"]=new JsonArray();state["completed_quests"]=new JsonArray();state["gold"]=0;state["inventory"]=new JsonArray();
    state["level"]=1;state["exp"]=CharStore.TotalExpForLevel(1);state.Remove("dungeon_reward_receipts");
    roles.Add((CharRow?)commit.Invoke(store,[store.FindCharacter(row.Id),state.ToJsonString(),1])??throw new InvalidDataException("Source ordinary fixture save"));
}
Physical Capture()
{
    using var sql=new MySqlConnection(connection);sql.Open();
    string[] Rows(string query){using var cmd=new MySqlCommand(query,sql);using var reader=cmd.ExecuteReader();var values=new List<string>();while(reader.Read())values.Add(reader.GetString(0));return values.ToArray();}
    var accounts=Rows("SELECT snapshot_json FROM cn100_accounts ORDER BY ordinal_value,account_id");
    var characters=Rows("SELECT snapshot_json FROM cn100_characters ORDER BY ordinal_value,character_id");
    var documents=new List<PhysicalDocument>();
    using(var cmd=new MySqlCommand("SELECT document_key,revision,payload FROM cn100_documents ORDER BY document_key",sql))
    using(var reader=cmd.ExecuteReader())while(reader.Read())documents.Add(new(reader.GetString(0),reader.GetInt64(1),reader.GetString(2)));
    using var world=new MySqlCommand("SELECT revision,globals_json FROM cn100_world WHERE singleton=1",sql);using var w=world.ExecuteReader();
    if(!w.Read())throw new InvalidDataException("Source world fixture unavailable");
    return new(w.GetInt64(0),w.GetString(1),accounts,characters,documents.ToArray());
}
var auctionType=typeof(GameServer).GetNestedType("AuctionState",BindingFlags.NonPublic)!;
var festivalType=typeof(GameServer).GetNestedType("Festival",BindingFlags.NonPublic)!;
var auction=JsonSerializer.SerializeToNode(Activator.CreateInstance(auctionType,true),auctionType)!.AsObject();
var festival=JsonSerializer.SerializeToNode(Activator.CreateInstance(festivalType,true),festivalType)!.AsObject();
int day=(int)typeof(GameServer).GetMethod("FestivalDay",BindingFlags.Static|BindingFlags.NonPublic)!.Invoke(null,[DateTimeOffset.UtcNow])!;
festival["Journey"]!["Day"]=day;festival["Journey"]!["Week"]=(day-3)/7;festival["Journey"]!["LoginDay"]=day;festival["Journey"]!["Version"]=11;
auction["Festivals"]!["tcp_account"]=festival;
auction["Festivals"]!["foreign_book"]=JsonSerializer.SerializeToNode(Activator.CreateInstance(festivalType,true),festivalType);
store.ReadNativeDocument("auction-mailbox");store.SaveNativeDocument("auction-mailbox",JsonSerializer.SerializeToUtf8Bytes(JsonSerializer.Deserialize(auction.ToJsonString(),auctionType),auctionType));
var initial=Capture();
var pending=new AuthPending();var auth=new AuthHttpHost(store,log,pending);
using var stop=new CancellationTokenSource();var authLoop=auth.RunAsync(stop.Token);
var listener=new TcpListener(IPAddress.Loopback,0);listener.Start();
var game=new GameServer(cfg,store,log,pending);
var defaults=game.Activities.Read();
var settings=game.Activities.Update(defaults.Revision,true,defaults.Events.Select(e=>e with{Enabled=e.Id==389}).ToArray());
var gameLoop=game.RunAsync(listener,stop.Token);
var sessions=new List<object>();var entries=new List<object>();var picks=new List<object>();object? rst=null;
static ushort Opcode(byte[] f)=>BinaryPrimitives.ReadUInt16LittleEndian(f.AsSpan(1));
JsonNode Book(Physical p)=>JsonNode.Parse(p.Documents.Single(d=>d.Key=="auction-mailbox").Raw)!["Festivals"]!["tcp_account"]!["Journey"]!;
JsonNode State(Physical p,int id)=>JsonNode.Parse(JsonSerializer.Deserialize<CharRow>(p.Characters.Single(raw=>JsonSerializer.Deserialize<CharRow>(raw)!.Id==id))!.StateJson)!;
long Gold(Physical p,int id)=>State(p,id)["gold"]?.GetValue<long>()??0;
long Held(Physical p,int id,long item)=>State(p,id)["inventory"]!.AsArray().Where(r=>r![1]!.GetValue<long>()==item).Sum(r=>r![2]!.GetValue<long>());
int Fatigue(Physical p,int id)=>State(p,id)["fatigue"]!.GetValue<int>();
long Progress(Physical p,int slot)=>Book(p)["Progress"]![slot]!.GetValue<long>();
void Sql(string statement){using var conn=new MySqlConnection(connection);conn.Open();using var cmd=new MySqlCommand(statement,conn);cmd.ExecuteNonQuery();}
void Fault(int slot)
{
    Sql($"CREATE TRIGGER journey_fact_fault BEFORE UPDATE ON cn100_documents FOR EACH ROW BEGIN IF NEW.document_key='auction-mailbox' AND JSON_EXTRACT(NEW.payload,'$.Festivals.tcp_account.Journey.Progress[{slot}]')<>JSON_EXTRACT(OLD.payload,'$.Festivals.tcp_account.Journey.Progress[{slot}]') THEN SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='actual source Journey fact failure'; END IF; END");
}
async Task WaitBlocked(){using var conn=new MySqlConnection(connection);conn.Open();for(int i=0;i<150;i++){using var cmd=new MySqlCommand("SELECT COUNT(*) FROM information_schema.PROCESSLIST WHERE STATE='User sleep' AND DB=DATABASE()",conn);if(Convert.ToInt64(cmd.ExecuteScalar())>0)return;await Task.Delay(10);}throw new InvalidDataException("Actual source entry save delay not observed");}
async Task WaitOffline(int id){for(int i=0;i<300&&game.IsOnline(id);i++)await Task.Delay(20);if(game.IsOnline(id))throw new InvalidDataException("Source session still online");await Task.Delay(100);}
var maps=new List<Room>();
var all=Packets.DungeonRooms(3);
foreach(int index in new[]{0,1,3,4,2,4,5})
{
    uint map=all[index];byte[] body=[];
    if(index!=0){if(!Packets.TryOrdinaryRoomCoordinates(3,index,map,out var x,out var y))throw new InvalidDataException("Source room coordinates missing");body=[x,y];}
    maps.Add(new Room(map,body,Packets.BaseRoomMonsters(map).Select(m=>(uint)m.Item1).ToArray()));
}
async Task<NativeClient> Open(string account,string label)
{
    byte[] loginBody=JsonSerializer.SerializeToUtf8Bytes(new{account,password="tcp-test-only",mac="aabbccddee10"});
    byte[] loginReply;
    using(var http=new TcpClient())
    {
        await http.ConnectAsync(IPAddress.Loopback,AuthHttpHost.Port);
        using var stream=http.GetStream();using var timeout=new CancellationTokenSource(TimeSpan.FromSeconds(20));
        byte[] head=Encoding.ASCII.GetBytes($"POST /auth/login HTTP/1.1\r\nHost: localhost\r\nContent-Length: {loginBody.Length}\r\nConnection: close\r\n\r\n");
        await stream.WriteAsync(head,timeout.Token);await stream.WriteAsync(loginBody,timeout.Token);
        using var memory=new MemoryStream();await stream.CopyToAsync(memory,timeout.Token);loginReply=memory.ToArray();
        if(!Encoding.UTF8.GetString(loginReply).StartsWith("HTTP/1.1 200 "))throw new InvalidDataException("Original HTTP login rejected");
    }
    var c=new NativeClient();await c.Client.ConnectAsync((IPEndPoint)listener.LocalEndpoint);
    using var welcomeTimeout=new CancellationTokenSource(TimeSpan.FromSeconds(20));
    var welcome=await c.Read(welcomeTimeout.Token);
    if(welcome[0]!=1||Opcode(welcome)!=1)throw new InvalidDataException("Source welcome missing");
    await c.Send(585,new byte[8].Concat(Encoding.ASCII.GetBytes("aabbccddee10")).ToArray(),welcomeTimeout.Token);
    var mid=new List<byte>();Wire.PutU32(mid,(uint)account.Length);mid.AddRange(Encoding.ASCII.GetBytes(account));mid.Add(0);Wire.PutU32(mid,0);mid.Add(0);Wire.PutU32(mid,0);Wire.PutU32(mid,512);mid.AddRange(new byte[512+12+2]);
    var login=await c.Exchange(1,mid.ToArray());if(!login.Any(f=>f[0]==1&&Opcode(f)==1&&f[16]==1))throw new InvalidDataException("Source TCP login rejected");
    var roster=await c.Exchange(8,[]);if(!roster.Any(f=>Opcode(f)==2))throw new InvalidDataException("Source roster missing");
    sessions.Add(new{Account=account,Label=label,LoginBody=loginBody,LoginReply=loginReply,RosterFrames=roster.Where(f=>Opcode(f)==108).ToArray()});
    return c;
}
async Task TownGate(NativeClient c,int slot)
{
    var selected=await c.Exchange(4,BitConverter.GetBytes((ushort)slot));
    if(!selected.Any(f=>f[0]==1&&Opcode(f)==4&&f[16]==1))throw new InvalidDataException("Source role selection rejected "+slot);
    await c.Exchange(1715,[]);
    await c.Exchange(36,[38,0,0,0,1,194,1,234,0,5]);
    await c.Exchange(35,[194,1,74,1,2,0,0]);
    await c.Exchange(36,[38,0,0,0,2,44,1,250,0,5]);
}
async Task Enter(NativeClient c,int slot,bool fault)
{
    var id=roles[slot].Id;if(fault)Fault(5);
    var before=Capture();var frames=await c.Exchange(16,[3,0,0,0,0]);var after=Capture();
    if(fault)Sql("DROP TRIGGER journey_fact_fault");
    if(frames.Single(f=>f[0]==1&&Opcode(f)==16)[16]!=1||Fatigue(before,id)-Fatigue(after,id)!=1||Progress(after,5)-Progress(before,5)!=(fault?0:1))throw new InvalidDataException("Source ordinary C16 fatigue boundary");
    var repeated=await c.Exchange(16,[3,0,0,0,0]);var repeatAfter=Capture();
    if(repeated.Any(f=>Opcode(f)==16)||Fatigue(repeatAfter,id)!=Fatigue(after,id)||Progress(repeatAfter,5)!=Progress(after,5))throw new InvalidDataException("Source repeated entry consumed again");
    entries.Add(new{Slot=slot,Role=id,Fault=fault,Frames=frames.Where(f=>Opcode(f) is 16 or 28 or 29 or 36 or 120).ToArray(),Before=before,After=after,RepeatAfter=repeatAfter});
    var load=await c.Exchange(37,[]);if(!load.Any(f=>f[0]==1&&Opcode(f)==37&&f[16]==1))throw new InvalidDataException("Source first room not loaded");
}
async Task Pickup(NativeClient c,int slot,Drop drop,bool fault)
{
    int id=roles[slot].Id;int progressSlot=drop.Item==0?7:10; if(fault)Fault(progressSlot);
    var before=Capture();var frames=await c.Exchange(43,BitConverter.GetBytes(drop.Key));var after=Capture();
    if(fault)Sql("DROP TRIGGER journey_fact_fault");
    long delta=drop.Item==0?Gold(after,id)-Gold(before,id):Held(after,id,drop.Item)-Held(before,id,drop.Item);
    if(delta!=drop.Count||Progress(after,progressSlot)-Progress(before,progressSlot)!=(fault?0:1)||frames.Single(f=>f[0]==1&&Opcode(f)==43)[16]!=1)throw new InvalidDataException("Source real ground pickup/fact boundary");
    if(!State(after,id)["dungeon_reward_receipts"]!.AsObject().Any(e=>e.Key.StartsWith("pickup:")&&e.Key.EndsWith($":{drop.Key}")&&e.Value!.GetValue<bool>()))throw new InvalidDataException("Source real pickup receipt missing");
    var repeated=await c.Exchange(43,BitConverter.GetBytes(drop.Key));var retry=Capture();
    if(repeated.Single(f=>f[0]==1&&Opcode(f)==43)[16]!=1||Progress(retry,progressSlot)!=Progress(after,progressSlot)||!JsonNode.DeepEquals(State(after,id),State(retry,id)))throw new InvalidDataException("Source repeated pickup credited twice");
    picks.Add(new{Slot=slot,Role=id,Kind=drop.Item==0?"gold":"equipment",Fault=fault,drop.Key,drop.Item,drop.Count,drop.SourceFrame,Before=before,After=after,RetryAfter=retry,Frames=frames.Where(f=>Opcode(f) is 43 or 39 or 14 or 53 or 1292 or 1785).ToArray(),RetryFrames=repeated.Where(f=>Opcode(f) is 43 or 39 or 14 or 53 or 1292 or 1785).ToArray()});
}
try
{
    using var c=await Open("tcp_account","search");
    int gold=0,equip=0,kills=0;
    for(int slot=0;slot<12&&(gold<2||equip<2);slot++)
    {
        await TownGate(c,slot);await Enter(c,slot,slot==0);
        var seen=new HashSet<(uint,uint)>();uint map=maps[0].Map;
        foreach(var room in maps)
        {
            if(room.Map!=map){var move=await c.Exchange(45,room.Move);if(!move.Any(f=>f[0]==1&&Opcode(f)==45&&f[16]==1))throw new InvalidDataException("Source ordinary room move denied");await c.Exchange(37,[]);map=room.Map;}
            foreach(var actor in room.Actors)
            {
                if(!seen.Add((map,actor)))continue;
                var frames=await c.Exchange(39,BitConverter.GetBytes(actor));kills++;
                foreach(var frame in frames.Where(f=>f[0]==0&&Opcode(f)==38))
                {
                    ushort count=BitConverter.ToUInt16(frame,18);
                    if(frame.Length<20+161*count)throw new InvalidDataException("Source real ground frame length");
                    for(int i=0;i<count;i++)
                    {
                        int at=20+161*i;var drop=new Drop(BitConverter.ToUInt32(frame,at),BitConverter.ToUInt32(frame,at+6),BitConverter.ToUInt32(frame,at+10),frame);
                        if(drop.Item==0&&gold<2){await Pickup(c,slot,drop,gold==0);gold++;}
                        else if(drop.Item!=0&&EquipmentMetadata.WornSlot(drop.Item)>=0&&equip<2){await Pickup(c,slot,drop,equip==0);equip++;}
                    }
                }
                if(gold>=2&&equip>=2)break;
            }
            if(gold>=2&&equip>=2)break;
        }
        await c.Exchange(7,[]);
    }
    if(gold!=2||equip!=2)throw new InvalidDataException($"Bounded actual source ground search did not yield two of each, gold={gold} equip={equip} kills={kills}");
    // Separate actual C16 socket failure before its first send: physical
    // fatigue already committed but the outer EventFatigueAsync never runs.
    await TownGate(c,12);await Enter(c,12,false);await c.Exchange(7,[]);await TownGate(c,12);var id=roles[12].Id;var before=Capture();
    string old="CAST(JSON_EXTRACT(JSON_UNQUOTE(JSON_EXTRACT(OLD.snapshot_json,'$.StateJson')),'$.fatigue') AS CHAR)";
    string next="CAST(JSON_EXTRACT(JSON_UNQUOTE(JSON_EXTRACT(NEW.snapshot_json,'$.StateJson')),'$.fatigue') AS CHAR)";
    Sql($"CREATE TRIGGER journey_entry_delay BEFORE UPDATE ON cn100_characters FOR EACH ROW BEGIN IF NEW.character_id={id} AND {next}<>{old} THEN DO SLEEP(2); END IF; END");
    using(var token=new CancellationTokenSource(TimeSpan.FromSeconds(20))){await c.Send(16,[3,0,0,0,0],token.Token);await WaitBlocked();c.Client.Client.LingerState=new LingerOption(true,0);c.Dispose();await WaitOffline(id);}
    Sql("DROP TRIGGER journey_entry_delay");var after=Capture();
    if(Fatigue(before,id)-Fatigue(after,id)!=1||Progress(before,5)!=Progress(after,5))throw new InvalidDataException("Source failed C16 send lost debit or credited Journey");
    var logs=File.ReadAllText(Path.Combine(dir,"fact-source-log","log","server.log"));
    if(!logs.Contains("native-send-disconnected opcode=9 account=tcp_account"))throw new InvalidDataException("Real source first C16 core publication N9 socket failure not observed");
    using var retry=await Open("tcp_account","reconnect");await TownGate(retry,12);
    var reconnect=Capture();if(Fatigue(reconnect,id)!=Fatigue(after,id)||Progress(reconnect,5)!=Progress(after,5))throw new InvalidDataException("Source reconnect changed paid fatigue");
    rst=new{Before=before,After=after,Reconnect=reconnect,Role=id,Blocked=true,Kills=kills};
    await retry.Exchange(7,[]);
}
finally{auth.Stop();stop.Cancel();listener.Stop();await authLoop;await gameLoop;}
if(entries.Count<1||picks.Count!=4||rst==null||sessions.Count!=2)throw new InvalidDataException("Source fact fixture incomplete");
File.WriteAllBytes(output,JsonSerializer.SerializeToUtf8Bytes(new{SourceCommit=Pin,RustCommit=rust,Initial=initial,Settings=settings,Sessions=sessions,Maps=maps,Entries=entries,Pickups=picks,Reset=rst,Complete=true}));
Console.WriteLine($"CSHARP_JOURNEY_FACT_SOURCE_PASS entries={entries.Count} pickups={picks.Count} reset=1 SQL=actual TCP=actual source={Pin} rust={rust}");
record Room(uint Map,byte[] Move,uint[] Actors);
record Drop(uint Key,long Item,long Count,byte[] SourceFrame);
record PhysicalDocument(string Key,long Revision,string Raw);
record Physical(long Revision,string Globals,string[] Accounts,string[] Characters,PhysicalDocument[] Documents);
sealed class NativeClient:IDisposable
{
    public TcpClient Client{get;}=new();
    ushort sequence;
    public async Task<byte[]> Read(CancellationToken token)=>await Wire.ReadServerFrameAsync(Client.GetStream(),token);
    public async Task Send(ushort opcode,byte[] body,CancellationToken token)
    {
        byte[] frame=new byte[13+body.Length];frame[0]=1;BinaryPrimitives.WriteUInt16LittleEndian(frame.AsSpan(1),opcode);
        BinaryPrimitives.WriteInt32LittleEndian(frame.AsSpan(3),frame.Length);BinaryPrimitives.WriteUInt16LittleEndian(frame.AsSpan(11),sequence++);
        body.CopyTo(frame,13);BinaryPrimitives.WriteUInt32LittleEndian(frame.AsSpan(7),Wire.Checksum(frame.AsSpan(11)));
        await Client.GetStream().WriteAsync(frame,token);
    }
    public async Task<byte[][]> Exchange(ushort opcode,byte[] body)
    {
        using var timeout=new CancellationTokenSource(TimeSpan.FromSeconds(30));await Send(opcode,body,timeout.Token);await Send(637,[],timeout.Token);
        var frames=new List<byte[]>();for(int i=0;i<512;i++){var f=await Read(timeout.Token);if(f[0]==1&&BinaryPrimitives.ReadUInt16LittleEndian(f.AsSpan(1))==637)return frames.ToArray();frames.Add(f);}throw new InvalidDataException("Source C637 barrier missing");
    }
    public async Task<byte[][]> Probe()
    {
        using var timeout=new CancellationTokenSource(TimeSpan.FromSeconds(30));await Send(637,[],timeout.Token);
        var frames=new List<byte[]>();for(int i=0;i<512;i++){var f=await Read(timeout.Token);if(f[0]==1&&BinaryPrimitives.ReadUInt16LittleEndian(f.AsSpan(1))==637)return frames.ToArray();frames.Add(f);}throw new InvalidDataException("Source probe barrier missing");
    }
    public void Dispose(){Client.Dispose();}
}
