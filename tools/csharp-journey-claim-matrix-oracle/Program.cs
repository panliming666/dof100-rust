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
if(options.Server!="127.0.0.1"||options.Port!=33360||options.UserID!="cn100_audit"||string.IsNullOrEmpty(options.Password)||!Regex.IsMatch(options.Database,"^dnf100_journey_claim_matrix_source_[0-9]+$"))throw new InvalidDataException("Dedicated loopback fixture required");
string output=Path.GetFullPath(args[0]),dir=Path.GetDirectoryName(output)!;
Directory.CreateDirectory(dir);
var cfg=new AppConfig();CharStore.InitializeMySql(cfg);
var log=new FileLog(Path.Combine(dir,"matrix-source-log"));
var store=new CharStore(cfg,log,Path.Combine(dir,"matrix-source-world"));
if(store.Counts()!=(0,0))throw new InvalidDataException("Dedicated source fixture required");
var roles=new Dictionary<string,CharRow>();
string[] families=["low","high","short","rollover","overflow"];
foreach(string account in families.Concat(Enumerable.Range(0,10).Select(i=>$"fault{i}")))
{
    if(!store.CreateAccount(account,"tcp-test-only"))throw new InvalidDataException("Source account required");
    roles[account]=store.CreateCharacter(account,$"旅{account}",9,0,CharStore.NormalizeCareer(9,1))??throw new InvalidDataException("Source role required");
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
const BindingFlags Hidden=BindingFlags.NonPublic;
var auctionType=typeof(GameServer).GetNestedType("AuctionState",Hidden)!;
var festivalType=typeof(GameServer).GetNestedType("Festival",Hidden)!;
var auction=JsonSerializer.SerializeToNode(Activator.CreateInstance(auctionType,true),auctionType)!.AsObject();
int day=(int)typeof(GameServer).GetMethod("FestivalDay",BindingFlags.Static|Hidden)!.Invoke(null,[DateTimeOffset.UtcNow])!;
int week=(day-3)/7;
var adventureMethod=typeof(CharStore).GetMethod("AdventureData",BindingFlags.Instance|Hidden)!;
var saveAdventure=typeof(CharStore).GetMethod("SaveAdventureData",BindingFlags.Instance|Hidden)!;
foreach(var account in roles.Keys)
{
    var festival=JsonSerializer.SerializeToNode(Activator.CreateInstance(festivalType,true),festivalType)!.AsObject();
    var book=festival["Journey"]!.AsObject();book["Day"]=day;book["Week"]=week;book["LoginDay"]=day;book["Version"]=11;
    bool full=account is "low" or "high";
    if(full)
    {
        book["TodayProper"]=DanjinJourneyTable.PeriodTasks[1].Goal;
        book["TodayMonsters"]=DanjinJourneyTable.PeriodTasks[2].Goal;
        book["WeekLogins"]=DanjinJourneyTable.PeriodTasks[4].Goal;
        book["WeekProper"]=DanjinJourneyTable.PeriodTasks[5].Goal;
        book["WeekGrowth"]=DanjinJourneyTable.PeriodTasks[6].Goal;
        book["WeekRaids"]=DanjinJourneyTable.PeriodTasks[7].Goal;
        foreach(var rule in DanjinJourneyTable.Tasks)book["Progress"]![rule.Slot]=rule.Goals[^1];
        festival["ExploreTime"]!["TotalMs"]=(long)DanjinJourneyTable.Tasks[6].Goals[^1]*1000;
        festival["ExploreTime"]!["Day"]=day;
        book["DismantledApplied"]=(long)DanjinJourneyTable.Tasks[11].Goals[^1];
        var prior=adventureMethod.Invoke(store,[account])!;
        var next=JsonSerializer.SerializeToNode(prior)!.AsObject();
        next["JourneyDismantled"]=book["DismantledApplied"]!.GetValue<long>();
        saveAdventure.Invoke(store,[account,JsonSerializer.Deserialize(next.ToJsonString(),prior.GetType())]);
    }
    if(account=="high")
    {
        book["Power"]=4800;
        book["Gifts"]=DanjinJourneyTable.Gifts.Where(g=>g.Power<=4800).Aggregate(0u,(a,g)=>a|(1u<<g.Slot));
    }
    if(account=="short")book["LoginDay"]=day-1;
    if(account=="rollover")
    {
        book["Day"]=day-8;book["LoginDay"]=day-8;book["Week"]=(day-11)/7;
        book["WeekLogins"]=3;book["TodayProper"]=3;book["TodayMonsters"]=100;book["WeekProper"]=20;book["WeekGrowth"]=15;book["WeekRaids"]=2;
        book["PeriodClaims"]=new JsonArray($"D{day-8}/0",$"W{(day-11)/7}/4");
    }
    if(account=="overflow")
    {
        book["Power"]=int.MaxValue-19;book["Gifts"]=(1u<<27)-1;book["Progress"]![0]=1;
    }
    if(account.StartsWith("fault"))
    {
        int index=int.Parse(account.AsSpan(5));
        if(index<7){book["Power"]=390;book["Gifts"]=1;book["WeekRaids"]=2;}
        else book["Progress"]![0]=1;
    }
    auction["Festivals"]![account]=festival;
}
auction["Festivals"]!["opaque_foreign"]=JsonSerializer.SerializeToNode(Activator.CreateInstance(festivalType,true),festivalType);
store.ReadNativeDocument("auction-mailbox");
store.SaveNativeDocument("auction-mailbox",JsonSerializer.SerializeToUtf8Bytes(JsonSerializer.Deserialize(auction.ToJsonString(),auctionType),auctionType));
var initial=Capture();
var pending=new AuthPending();var auth=new AuthHttpHost(store,log,pending);
using var stop=new CancellationTokenSource();var authLoop=auth.RunAsync(stop.Token);
var listener=new TcpListener(IPAddress.Loopback,0);listener.Start();
var game=new GameServer(cfg,store,log,pending);
var defaults=game.Activities.Read();
var settings=game.Activities.Update(defaults.Revision,true,defaults.Events.Select(e=>e with{Enabled=e.Id==389}).ToArray());
var gameLoop=game.RunAsync(listener,stop.Token);
var sessions=new List<object>();var cases=new List<object>();var boundaries=new List<object>();
byte[] Claim(uint id,int slot)=>BitConverter.GetBytes(id).Concat(BitConverter.GetBytes(slot)).ToArray();
static ushort Opcode(byte[] f)=>BinaryPrimitives.ReadUInt16LittleEndian(f.AsSpan(1));
JsonNode Doc(Physical p)=>JsonNode.Parse(p.Documents.Single(d=>d.Key=="auction-mailbox").Raw)!;
JsonNode Book(Physical p,string account)=>Doc(p)["Festivals"]![account]!["Journey"]!;
void Sql(string statement){using var sql=new MySqlConnection(connection);sql.Open();using var cmd=new MySqlCommand(statement,sql);cmd.ExecuteNonQuery();}
async Task WaitOffline(string account)
{
    for(int i=0;i<200&&game.IsOnline(roles[account].Id);i++)await Task.Delay(10);
    if(game.IsOnline(roles[account].Id))throw new InvalidDataException("Source session remained online");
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
async Task Case(NativeClient c,string account,string title,ushort op,byte[] body,bool? ok=null)
{
    var before=Capture();var now=DateTimeOffset.UtcNow.ToUnixTimeMilliseconds();
    var frames=await c.Exchange(op,body);var end=DateTimeOffset.UtcNow.ToUnixTimeMilliseconds();var after=Capture();
    var selected=frames.Where(f=>Opcode(f) is 680 or 681 or 1292 or 1785 or 108 || (op==680 && Opcode(f) is 99 or 488)).ToArray();
    if(op==680)
    {
        var ack=selected.Single(f=>f[0]==1&&Opcode(f)==680);
        if(ack[16]!=(ok==true?1:0))throw new InvalidDataException("Original claim result "+title);
        if(selected.Count(f=>Opcode(f)==1292)!=1||selected.Count(f=>Opcode(f)==1785)!=1)throw new InvalidDataException("Original claim refresh missing "+title);
        var a=Book(before,account);var b=Book(after,account);
        if(ok==true&&b["Version"]!.GetValue<long>()!=a["Version"]!.GetValue<long>()+1)throw new InvalidDataException("Original reward not committed once");
        if(ok!=true&&!JsonNode.DeepEquals(a,b))throw new InvalidDataException("Rejected source claim mutated book "+title);
    }
    cases.Add(new{Name=title,Account=account,Label=account,Opcode=op,Body=body,Now=now,ClockAfter=end,Ok=ok,Frames=selected,Before=before,After=after});
}
try
{
    foreach(string account in families)
    {
        using var c=await Open(account,account);
        if(account=="short")
            Sql("CREATE TRIGGER matrix_login_fault BEFORE UPDATE ON cn100_documents FOR EACH ROW BEGIN IF NEW.document_key='auction-mailbox' AND JSON_EXTRACT(NEW.payload,'$.Festivals.short.Journey.Progress[0]')<>JSON_EXTRACT(OLD.payload,'$.Festivals.short.Journey.Progress[0]') THEN SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='original login save rejected'; END IF; END");
        await Case(c,account,account+"-entry",4,[0,0]);
        if(account is "low" or "high")
        {
            foreach(var period in DanjinJourneyTable.PeriodTasks)
            {
                await Case(c,account,$"regular-{period.Slot}",680,Claim(312,period.Slot),true);
                await Case(c,account,$"regular-repeat-{period.Slot}",680,Claim(312,period.Slot),false);
            }
            foreach(var task in DanjinJourneyTable.Tasks)
            {
                for(int tier=0;tier<task.Goals.Length;tier++)await Case(c,account,$"challenge-{task.Slot}-{tier}",680,Claim(389,task.Slot),true);
                await Case(c,account,$"challenge-exhausted-{task.Slot}",680,Claim(389,task.Slot),false);
            }
            var final=Book(Capture(),account);
            if(final["Taken"]!.AsArray().Any(v=>v!.GetValue<int>()!=9))throw new InvalidDataException("Source not all 108 tiers claimed");
            if(account=="high"&&final["Gifts"]!.GetValue<uint>()!=(1u<<27)-1)throw new InvalidDataException("Source high matrix not crossing remaining gifts");
        }
        else if(account=="short")
        {
            foreach(var period in DanjinJourneyTable.PeriodTasks)await Case(c,account,$"regular-not-met-{period.Slot}",680,Claim(312,period.Slot),false);
            foreach(var task in DanjinJourneyTable.Tasks)await Case(c,account,$"challenge-not-met-{task.Slot}",680,Claim(389,task.Slot),false);
            await Case(c,account,"regular-outside",680,Claim(312,9),false);
            await Case(c,account,"challenge-outside",680,Claim(389,12),false);
            Sql("DROP TRIGGER matrix_login_fault");
        }
        else if(account=="rollover")
        {
            await Case(c,account,"new-day-claim",680,Claim(312,0),true);
            await Case(c,account,"new-day-repeat",680,Claim(312,0),false);
            await Case(c,account,"new-week-not-met",680,Claim(312,4),false);
        }
        else if(account=="overflow")
        {
            await Case(c,account,"challenge-power-overflow",680,Claim(389,0),false);
            await Case(c,account,"regular-power-overflow",680,Claim(312,0),false);
        }
        await Case(c,account,account+"-exit",7,[]);
        c.Dispose();await WaitOffline(account);
    }
    var dispatch=typeof(GameServer).GetMethod("DispatchAsync",Hidden|BindingFlags.Instance)!;
    var unregister=typeof(GameServer).GetMethod("UnregisterOnline",Hidden|BindingFlags.Instance)!;
    for(int i=0;i<10;i++)
    {
        string account=$"fault{i}";
        using var stream=new FaultStream();
        var s=new GameSession{Authed=true,Account=account,Roster=store.ListCharacters(account),Phase="Roster",Stream=stream,GamePort=10019,Perks=SoloPerks.Legacy,IsLoopback=true};
        await(Task)dispatch.Invoke(game,[stream,s,"matrix-boundary-setup",(ushort)4,new byte[]{0,0}])!;
        if(s.JourneyShown==null)throw new InvalidDataException("Source shown missing");
        var prior=s.JourneyShown;
        // Isolate exact business/send boundary from an elapsed clock sample;
        // production TCP cases independently exercise actual time.
        s.FestivalSample=null;
        var before=Capture();var body=i<7?Claim(312,7):Claim(389,0);
        int fail=i<7?i:i-7;stream.Reset(fail);bool thrown=false;
        try{await(Task)dispatch.Invoke(game,[stream,s,"matrix-boundary",(ushort)680,body])!;}
        catch(IOException){thrown=true;}
        var after=Capture();
        if(!thrown||stream.Failed!=1||!s.TransportFailed||stream.Successful.Count!=fail)throw new InvalidDataException("Exact source failed prefix "+i);
        if(Book(after,account)["Version"]!.GetValue<long>()!=Book(before,account)["Version"]!.GetValue<long>()+1)throw new InvalidDataException("Source claim failed to retain committed reward "+i);
        var failed=stream.FailedFrame??throw new InvalidDataException();
        var logs=File.ReadAllText(Path.Combine(dir,"matrix-source-log","log","server.log"));
        if(i==0&&!logs.Contains($"native-send-disconnected opcode=680 account={account}"))throw new InvalidDataException("Source N99 catch did not attempt direct ACK after suppressing receipts");
        boundaries.Add(new{Account=account,Index=fail,Body=body,Now=DateTimeOffset.UtcNow.ToUnixTimeSeconds(),Before=before,After=after,PriorShown=prior,AfterShown=s.JourneyShown,Frames=stream.Successful,FailedFrame=failed,AlarmCaught=i==0});
        unregister.Invoke(game,[s]);
    }
}
finally{auth.Stop();stop.Cancel();listener.Stop();await authLoop;await gameLoop;}
if(cases.Count!=314||sessions.Count!=5||boundaries.Count!=10)throw new InvalidDataException($"Incomplete matrix: {cases.Count}");
File.WriteAllBytes(output,JsonSerializer.SerializeToUtf8Bytes(new{SourceCommit=Pin,RustCommit=rust,Initial=initial,Settings=settings,Sessions=sessions,Cases=cases,Boundaries=boundaries,Complete=true}));
Console.WriteLine($"CSHARP_JOURNEY_CLAIM_MATRIX_SOURCE_PASS cases={cases.Count} boundaries={boundaries.Count} SQL=actual TCP=actual source={Pin} rust={rust}");
sealed class FaultStream:MemoryStream
{
    int fail=-1,at;
    public int Failed{get;private set;}
    public byte[]? FailedFrame{get;private set;}
    public List<byte[]> Successful{get;}=new();
    public void Reset(int index){fail=index;at=0;Successful.Clear();SetLength(0);Position=0;}
    public override ValueTask WriteAsync(ReadOnlyMemory<byte> buffer,CancellationToken token=default)
    {
        var frame=buffer.ToArray();var op=BinaryPrimitives.ReadUInt16LittleEndian(frame.AsSpan(1));
        if(fail>=0 && op is 99 or 488 or 680 or 1292 or 1785)
        {
            if(at++==fail){Failed++;FailedFrame=frame;throw new IOException("exact original reward publication boundary");}
            Successful.Add(frame);
        }
        return base.WriteAsync(buffer,token);
    }
}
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
