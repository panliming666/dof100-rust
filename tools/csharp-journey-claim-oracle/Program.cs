using System.Buffers.Binary;
using System.Net;
using System.Net.Sockets;
using System.Text;
using System.Text.Json;
using System.Text.Json.Nodes;
using System.Reflection;
using System.Text.RegularExpressions;
using FreshRoot;
using MySqlConnector;

const string Pin="68d38fbd5e2a26e6cbef6a500325a27299ddac1f";
if(args.Length!=1)throw new ArgumentException("Explicit output JSON path is required.");
string rust=Environment.GetEnvironmentVariable("RUST_COMMIT")??"";
if(Environment.GetEnvironmentVariable("SOURCE_COMMIT")!=Pin||!Regex.IsMatch(rust,"^[0-9a-f]{40}$"))throw new InvalidDataException("Checkout pins required");
string connection=Environment.GetEnvironmentVariable("CN100_MYSQL_CONNECTION")??throw new InvalidDataException("Dedicated source database required");
var options=new MySqlConnectionStringBuilder(connection);
if(options.Server!="127.0.0.1"||options.Port!=33360||options.UserID!="cn100_audit"||string.IsNullOrEmpty(options.Password)||!Regex.IsMatch(options.Database,"^dnf100_journey_claim_source_[0-9]+$"))
    throw new InvalidDataException("Dedicated loopback activity source fixture required");
string output=Path.GetFullPath(args[0]), dir=Path.GetDirectoryName(output)!;
Directory.CreateDirectory(dir);
var cfg=new AppConfig();
CharStore.InitializeMySql(cfg);
var log=new FileLog(Path.Combine(dir,"journey-claim-source-log"));
var store=new CharStore(cfg,log,Path.Combine(dir,"journey-claim-source-world"));
if(store.Counts()!=(0,0)||!store.CreateAccount("tcp_account","tcp-test-only"))
    throw new InvalidDataException("Original source fixture account unavailable");
var row=store.CreateCharacter("tcp_account","旅程窗口",9,0,CharStore.NormalizeCareer(9,1))??throw new InvalidDataException("Original source fixture role unavailable");
var peerRow=store.CreateCharacter("tcp_account","旅程二号",9,1,CharStore.NormalizeCareer(9,1))??throw new InvalidDataException("Original peer role unavailable");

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
static byte[] Body(uint id,int size)
{
    byte[] bytes=new byte[size];
    if(size>=4)BinaryPrimitives.WriteUInt32LittleEndian(bytes,id);
    for(int i=4;i<size;i++)bytes[i]=(byte)(i*7+19);
    return bytes;
}
static ushort Opcode(byte[] frame)=>BinaryPrimitives.ReadUInt16LittleEndian(frame.AsSpan(1));
static async Task<byte[]> Read(NetworkStream stream,CancellationToken token)=>await Wire.ReadServerFrameAsync(stream,token);

// Seed an old account Journey book via genuine source types and source CAS.
// The active C4 must roll day and week from this historical progress; the
// inactive pass must leave it untouched. No private packet builder is used.
const BindingFlags Hidden=BindingFlags.NonPublic|BindingFlags.Static;
var auctionType=typeof(GameServer).GetNestedType("AuctionState",BindingFlags.NonPublic)!;
var festivalType=typeof(GameServer).GetNestedType("Festival",BindingFlags.NonPublic)!;
var oldAuction=JsonSerializer.SerializeToNode(Activator.CreateInstance(auctionType,true),auctionType)!.AsObject();
var oldFestival=JsonSerializer.SerializeToNode(Activator.CreateInstance(festivalType,true),festivalType)!.AsObject();
int day=(int)typeof(GameServer).GetMethod("FestivalDay",Hidden)!.Invoke(null,[DateTimeOffset.UtcNow])!;
var oldBook=oldFestival["Journey"]!.AsObject();
oldBook["Day"]=day-8;oldBook["LoginDay"]=day-8;oldBook["Week"]=(day-11)/7;
oldBook["WeekLogins"]=4;oldBook["TodayProper"]=7;oldBook["TodayMonsters"]=81;oldBook["WeekProper"]=29;oldBook["WeekGrowth"]=11;oldBook["WeekRaids"]=3;
oldBook["Version"]=11;oldBook["Power"]=390;oldBook["Gifts"]=1;oldBook["Progress"]![0]=9;oldBook["Progress"]![1]=500;oldBook["PeriodClaims"]=new JsonArray($"D{day-8}/0",$"W{(day-11)/7}/8");
oldAuction["Festivals"]!["tcp_account"]=oldFestival;
oldAuction["Festivals"]!["journey_foreign_owner"]=JsonSerializer.SerializeToNode(Activator.CreateInstance(festivalType,true),festivalType);
var mailType=typeof(GameServer).GetNestedType("AuctionMail",BindingFlags.NonPublic)!;
var itemType=typeof(GameServer).GetNestedType("AuctionMailItem",BindingFlags.NonPublic)!;
var seededMail=JsonSerializer.SerializeToNode(Activator.CreateInstance(mailType,true),mailType)!.AsObject();
var seededItem=JsonSerializer.SerializeToNode(Activator.CreateInstance(itemType,true),itemType)!.AsObject();
long seededAt=DateTimeOffset.UtcNow.ToUnixTimeSeconds()-60;
seededMail["Id"]=1;seededMail["ToCharId"]=row.Id;seededMail["ToAccount"]=row.AccountId;seededMail["Sender"]="系统";seededMail["Title"]="共享缓存测试";seededMail["Body"]="真实普通附件与钱包";seededMail["Gold"]=12;seededMail["Cera"]=45;seededMail["CreatedAt"]=seededAt;seededMail["ExpiresAt"]=seededAt+30L*86400;
seededItem["ItemId"]=6002;seededItem["Count"]=3;
seededMail["Items"]=new JsonArray(seededItem);
var deferredMail=seededMail.DeepClone();deferredMail["Id"]=2;deferredMail["Title"]="邮箱表头故障测试";deferredMail["Gold"]=7;deferredMail["Cera"]=0;deferredMail["Items"]=new JsonArray();oldAuction["Mails"]=new JsonArray(seededMail,deferredMail);oldAuction["NextId"]=3;
store.ReadNativeDocument("auction-mailbox");
store.SaveNativeDocument("auction-mailbox",JsonSerializer.SerializeToUtf8Bytes(JsonSerializer.Deserialize(oldAuction.ToJsonString(),auctionType),auctionType));
var initial=Capture();
var pending=new AuthPending();
var auth=new AuthHttpHost(store,log,pending);
using var stop=new CancellationTokenSource();
var authLoop=auth.RunAsync(stop.Token);
var listener=new TcpListener(IPAddress.Loopback,0);listener.Start();
var game=new GameServer(cfg,store,log,pending);
var gameLoop=game.RunAsync(listener,stop.Token);
var cases=new List<object>();
var sessions=new List<object>();
object? disconnect=null;
try
{
    // Original real TCP path: same unsupported ID while master is off and
    // while an explicitly configured unknown ID is enabled. No recognized
    // activity is opened in this fixture.
    foreach(bool master in new[]{false,true})
    {
        var config=game.Activities.Read();
        var changes=config.Events.Select(entry=>entry with {Enabled=entry.Id==389}).ToArray();
        var settings=game.Activities.Update(config.Revision,master,changes);
        bool visible=ActivityControl.VisibleEventIds(settings).Contains((ushort)389);
        if(visible!=master)throw new InvalidDataException("Source Journey master fixture failed");

        byte[] loginBody=JsonSerializer.SerializeToUtf8Bytes(new{account="tcp_account",password="tcp-test-only",mac="aabbccddee10"});
        byte[] loginReply;
        using(var http=new TcpClient())
        {
            await http.ConnectAsync(IPAddress.Loopback,AuthHttpHost.Port);
            using var stream=http.GetStream();using var timeout=new CancellationTokenSource(TimeSpan.FromSeconds(20));
            byte[] head=Encoding.ASCII.GetBytes($"POST /auth/login HTTP/1.1\r\nHost: localhost\r\nContent-Length: {loginBody.Length}\r\nConnection: close\r\n\r\n");
            await stream.WriteAsync(head,timeout.Token);await stream.WriteAsync(loginBody,timeout.Token);
            using var memory=new MemoryStream();await stream.CopyToAsync(memory,timeout.Token);loginReply=memory.ToArray();
            if(!Encoding.UTF8.GetString(loginReply).StartsWith("HTTP/1.1 200 "))throw new InvalidDataException("Original source HTTP login rejected");
        }
        using var client=new TcpClient();
        await client.ConnectAsync((IPEndPoint)listener.LocalEndpoint);
        using var wire=client.GetStream();
        using var welcomeTimeout=new CancellationTokenSource(TimeSpan.FromSeconds(30));
        var welcome=await Read(wire,welcomeTimeout.Token);
        if(welcome[0]!=1||Opcode(welcome)!=1)throw new InvalidDataException("Source welcome missing");
        ushort sequence=0;
        async Task Send(ushort opcode,byte[] body,CancellationToken token)
        {
            byte[] frame=new byte[13+body.Length];frame[0]=1;
            BinaryPrimitives.WriteUInt16LittleEndian(frame.AsSpan(1),opcode);
            BinaryPrimitives.WriteInt32LittleEndian(frame.AsSpan(3),frame.Length);
            BinaryPrimitives.WriteUInt16LittleEndian(frame.AsSpan(11),sequence++);
            body.CopyTo(frame,13);BinaryPrimitives.WriteUInt32LittleEndian(frame.AsSpan(7),Wire.Checksum(frame.AsSpan(11)));
            await wire.WriteAsync(frame,token);
        }
        async Task<byte[][]> Exchange(ushort opcode,byte[] body)
        {
            using var timeout=new CancellationTokenSource(TimeSpan.FromSeconds(30));
            await Send(opcode,body,timeout.Token);await Send(637,[],timeout.Token);
            var frames=new List<byte[]>();
            for(int i=0;i<512;i++)
            {
                var frame=await Read(wire,timeout.Token);
                if(frame[0]==1&&Opcode(frame)==637)return frames.ToArray();
                frames.Add(frame);
            }
            throw new InvalidDataException("Source C637 dispatch barrier missing");
        }
        TcpClient? peerClient=null;
        NetworkStream? peerWire=null;
        ushort peerSequence=0;
        byte[]? peerLoginReply=null;
        byte[][]? peerRoster=null;
        async Task PeerSend(ushort opcode,byte[] body,CancellationToken token)
        {
            byte[] frame=new byte[13+body.Length];frame[0]=1;
            BinaryPrimitives.WriteUInt16LittleEndian(frame.AsSpan(1),opcode);
            BinaryPrimitives.WriteInt32LittleEndian(frame.AsSpan(3),frame.Length);
            BinaryPrimitives.WriteUInt16LittleEndian(frame.AsSpan(11),peerSequence++);
            body.CopyTo(frame,13);BinaryPrimitives.WriteUInt32LittleEndian(frame.AsSpan(7),Wire.Checksum(frame.AsSpan(11)));
            await peerWire!.WriteAsync(frame,token);
        }
        async Task<byte[][]> PeerExchange(ushort opcode,byte[] body)
        {
            using var timeout=new CancellationTokenSource(TimeSpan.FromSeconds(30));
            await PeerSend(opcode,body,timeout.Token);await PeerSend(637,[],timeout.Token);
            var frames=new List<byte[]>();
            for(int i=0;i<512;i++)
            {
                var frame=await Read(peerWire!,timeout.Token);
                if(frame[0]==1&&Opcode(frame)==637)return frames.ToArray();
                frames.Add(frame);
            }
            throw new InvalidDataException("Source peer barrier missing");
        }
        async Task OpenPeer()
        {
            using(var http=new TcpClient())
            {
                await http.ConnectAsync(IPAddress.Loopback,AuthHttpHost.Port);
                using var stream=http.GetStream();using var timeout=new CancellationTokenSource(TimeSpan.FromSeconds(20));
                byte[] head=Encoding.ASCII.GetBytes($"POST /auth/login HTTP/1.1\r\nHost: localhost\r\nContent-Length: {loginBody.Length}\r\nConnection: close\r\n\r\n");
                await stream.WriteAsync(head,timeout.Token);await stream.WriteAsync(loginBody,timeout.Token);
                using var memory=new MemoryStream();await stream.CopyToAsync(memory,timeout.Token);peerLoginReply=memory.ToArray();
                if(!Encoding.UTF8.GetString(peerLoginReply).StartsWith("HTTP/1.1 200 "))throw new InvalidDataException("Source peer HTTP rejected");
            }
            peerSequence=0;
            peerClient=new TcpClient();
            await peerClient.ConnectAsync((IPEndPoint)listener.LocalEndpoint);
            peerWire=peerClient.GetStream();
            using var welcomeTimeout=new CancellationTokenSource(TimeSpan.FromSeconds(20));
            var welcome=await Read(peerWire,welcomeTimeout.Token);
            if(welcome[0]!=1||Opcode(welcome)!=1)throw new InvalidDataException("Source peer welcome missing");
            await PeerSend(585,new byte[8].Concat(Encoding.ASCII.GetBytes("aabbccddee10")).ToArray(),welcomeTimeout.Token);
            var peerMid=new List<byte>();Wire.PutU32(peerMid,11);peerMid.AddRange("tcp_account"u8.ToArray());peerMid.Add(0);Wire.PutU32(peerMid,0);peerMid.Add(0);Wire.PutU32(peerMid,0);Wire.PutU32(peerMid,512);peerMid.AddRange(new byte[512+12+2]);
            var peerLogin=await PeerExchange(1,peerMid.ToArray());
            if(!peerLogin.Any(f=>f[0]==1&&Opcode(f)==1&&f[16]==1))throw new InvalidDataException("Source peer TCP login rejected");
            peerRoster=await PeerExchange(8,[]);
            if(!peerRoster.Any(f=>Opcode(f)==2))throw new InvalidDataException("Source peer roster missing");
        }
        // Reproduce the original TCP login and actual role-list interaction.
        using(var timeout=new CancellationTokenSource(TimeSpan.FromSeconds(20)))
            await Send(585,new byte[8].Concat(Encoding.ASCII.GetBytes("aabbccddee10")).ToArray(),timeout.Token);
        var mid=new List<byte>();Wire.PutU32(mid,11);mid.AddRange("tcp_account"u8.ToArray());mid.Add(0);Wire.PutU32(mid,0);mid.Add(0);Wire.PutU32(mid,0);Wire.PutU32(mid,512);mid.AddRange(new byte[512+12+2]);
        var login=await Exchange(1,mid.ToArray());
        if(!login.Any(frame=>frame[0]==1&&Opcode(frame)==1&&frame[16]==1))throw new InvalidDataException("Source TCP login rejected");
        var roster=await Exchange(8,[]);
        if(!roster.Any(frame=>frame[0]==0&&Opcode(frame)==2))throw new InvalidDataException("Source roster missing");

        static byte[] Claim(uint id,int slot)=>BitConverter.GetBytes(id).Concat(BitConverter.GetBytes(slot)).ToArray();
        void Fault(bool enable,bool header=false)
        {
            using var db=new MySqlConnection(connection);db.Open();using var cmd=new MySqlCommand(enable?
                header?"CREATE TRIGGER journey_claim_fault BEFORE UPDATE ON cn100_documents FOR EACH ROW BEGIN IF NEW.document_key='auction-mailbox' THEN SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='real mailbox header commit failure'; END IF; END":
                "CREATE TRIGGER journey_claim_fault BEFORE UPDATE ON cn100_documents FOR EACH ROW BEGIN IF NEW.document_key='auction-mailbox' AND JSON_EXTRACT(NEW.payload,'$.Festivals.tcp_account.Journey.Power')<>JSON_EXTRACT(OLD.payload,'$.Festivals.tcp_account.Journey.Power') THEN SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='real journey reward commit failure'; END IF; END":
                "DROP TRIGGER IF EXISTS journey_claim_fault",db);cmd.ExecuteNonQuery();
        }
        async Task Case(string phase,ushort op,byte[] body,string title,bool fault=false,bool peer=false,bool headerFault=false)
        {
            // Keep wall timestamps within the same whole second whenever possible.
            if(op==680 && master && phase=="Town")
            {
                int ms=DateTimeOffset.UtcNow.Millisecond;
                if(ms>600)await Task.Delay(1100-ms);
            }
            var before=Capture();long now=DateTimeOffset.UtcNow.ToUnixTimeMilliseconds();
            if(fault||headerFault)Fault(true,headerFault);
            byte[][] frames;
            try{frames=peer?await PeerExchange(op,body):await Exchange(op,body);}finally{if(fault||headerFault)Fault(false);}
            var after=Capture();
            var selected=frames.Where(f=>(Opcode(f) is 680 or 681 or 1292 or 1785 or 108) || (op==680 && (Opcode(f) is 99 or 488)) || ((op is 95 or 96 or 134) && (Opcode(f) is 95 or 96 or 97 or 99 or 134 or 488 or 13 or 53))).ToArray();
            if(op==680 && (!selected.Any(f=>f[0]==1&&Opcode(f)==680)|| selected.Count(f=>Opcode(f)==1292)!=(master&&phase=="Town"?1:0)|| selected.Count(f=>Opcode(f)==1785)!=(master&&phase=="Town"?1:0)))
                throw new InvalidDataException("Original Journey response missing: "+title);
            long clockAfter=DateTimeOffset.UtcNow.ToUnixTimeMilliseconds();
            if(op is 95 or 96 or 134)
            {
                var page=selected.FirstOrDefault(f=>f[0]==0&&Opcode(f)==97);
                if(page!=null&&page[16]>0)
                {
                    int offset=18+8+4;int len=checked((int)BitConverter.ToUInt32(page,offset));
                    offset+=4+len+4+4+16+153;
                    uint remaining=BitConverter.ToUInt32(page,offset);
                    ulong mailId=BitConverter.ToUInt64(page,offset+4);
                    var physical=JsonNode.Parse(after.Documents.Single(d=>d.Key=="auction-mailbox").Raw)!;
                    var mail=physical["Mails"]!.AsArray().Single(m=>m!["Id"]!.GetValue<ulong>()==mailId)!;
                    long observed=mail["ExpiresAt"]!.GetValue<long>()-remaining;
                    if(observed<now/1000||observed>clockAfter/1000)throw new InvalidDataException("Source mailbox clock outside actual dispatch interval");
                    now=Math.Max(now,observed*1000);
                }
            }
            cases.Add(new{Name=title,Master=master,Peer=peer,Phase=phase,Opcode=op,Body=body,Now=now,ClockAfter=clockAfter,Fault=fault,HeaderFault=headerFault,Frames=selected,Before=before,After=after});
        }
        await Case("Roster",680,Claim(312,0),"roster-claim");
        await Case("Roster",4,[0,0],"entry");
        if(master)
        {
            await OpenPeer();
            await Case("Roster",4,[1,0],"peer-entry",peer:true);
        }
        await Task.Delay(80);
        await Case("Town",680,Claim(312,0),"daily-commit-fault",master);
        await Case("Town",680,Claim(312,0),"daily-cross-threshold");
        if(master)
        {
            var firstMail=JsonNode.Parse(Capture().Documents.Single(d=>d.Key=="auction-mailbox").Raw)!["Mails"]!.AsArray().First(m=>m!["Sender"]!.GetValue<string>()=="土罐")!["Id"]!.GetValue<ulong>();
            var readBody=BitConverter.GetBytes(1u).Concat(BitConverter.GetBytes(firstMail)).Concat(BitConverter.GetBytes((ushort)2)).ToArray();
            await Case("Town",96,[],"reward-inbox");
            await Case("Town",134,readBody,"reward-mark-read");
            var claimBody=BitConverter.GetBytes(1u).Concat(BitConverter.GetBytes(1ul)).ToArray();
            await Case("Town",95,claimBody,"seeded-wallet-and-ordinary-attachment");
            await Case("Town",95,claimBody,"seeded-mail-replay");
            var deferredBody=BitConverter.GetBytes(1u).Concat(BitConverter.GetBytes(2ul)).ToArray();
            await Case("Town",95,deferredBody,"seeded-header-fault",headerFault:true);
            await Task.Delay(30);
        }
        if(master)
        {
            await Case("Town",680,Claim(389,0),"peer-stale",peer:true);
            await Case("Town",680,Claim(389,0),"peer-retry",peer:true);
            await Case("Town",7,[],"peer-exit",peer:true);
            await Case("Town",681,Body(389,4),"primary-refresh");
            var deferredBody=BitConverter.GetBytes(1u).Concat(BitConverter.GetBytes(2ul)).ToArray();
            await Case("Town",95,deferredBody,"seeded-header-fault-replay");
            peerClient!.Dispose();
        }
        await Case("Town",680,Claim(312,0),"daily-duplicate");
        if(!master)await Case("Town",680,Claim(389,0),"challenge-tier1");
        await Case("Town",680,Claim(389,0),"challenge-tier2");
        await Case("Town",680,Claim(389,0),"challenge-tier3");
        await Case("Town",680,Claim(389,0),"challenge-tier4-cross");
        await Case("Town",680,Claim(389,0),"challenge-tier5");
        await Case("Town",680,Claim(389,0),"challenge-tier6-not-met");
        await Case("Town",680,Claim(389,6),"online-not-met");
        await Case("Town",680,Claim(389,-1),"negative-slot");
        await Case("Town",680,Body(312,4),"malformed");
        await Case("Town",7,[],"exit");
        await Case("Roster",680,Claim(389,0),"after-exit");
        sessions.Add(new{Master=master,Settings=settings,Visible=visible,LoginBody=loginBody,LoginReply=loginReply,RosterFrames=roster.Where(f=>Opcode(f)==108).ToArray(),RoleId=row.Id,PeerLoginReply=peerLoginReply,PeerRosterFrames=peerRoster?.Where(f=>Opcode(f)==108).ToArray(),PeerRoleId=peerRow.Id});
        if(master)
        {
            await OpenPeer();
            var disconnectLogin=peerLoginReply!;
            var disconnectRoster=peerRoster!.Where(f=>Opcode(f)==108).ToArray();
            var entryFrames=await PeerExchange(4,[1,0]);
            if(!entryFrames.Any(f=>f[0]==1&&Opcode(f)==4&&f[16]==1))throw new InvalidDataException("Source disconnect fixture selection failed");
            var before=Capture();
            int BookPower(Physical p)=>JsonNode.Parse(p.Documents.Single(d=>d.Key=="auction-mailbox").Raw)!["Festivals"]!["tcp_account"]!["Journey"]!["Power"]!.GetValue<int>();
            using var db=new MySqlConnection(connection);db.Open();
            using(var cmd=new MySqlCommand("CREATE TRIGGER journey_claim_delay BEFORE UPDATE ON cn100_documents FOR EACH ROW BEGIN IF NEW.document_key='auction-mailbox' AND JSON_EXTRACT(NEW.payload,'$.Festivals.tcp_account.Journey.Power')<>JSON_EXTRACT(OLD.payload,'$.Festivals.tcp_account.Journey.Power') THEN DO SLEEP(2); END IF; END",db))cmd.ExecuteNonQuery();
            bool blocked=false;
            long requested=DateTimeOffset.UtcNow.ToUnixTimeMilliseconds();
            try
            {
                using var timeout=new CancellationTokenSource(TimeSpan.FromSeconds(20));
                await PeerSend(680,Claim(389,1),timeout.Token);
                for(int i=0;i<150;i++)
                {
                    using var cmd=new MySqlCommand("SELECT COUNT(*) FROM information_schema.PROCESSLIST WHERE STATE='User sleep' AND DB=DATABASE()",db);
                    if(Convert.ToInt64(cmd.ExecuteScalar())>0){blocked=true;break;}
                    await Task.Delay(10);
                }
                if(!blocked)throw new InvalidDataException("Source reward SQL delay not observed");
                // Force real TCP RST before SQL save completes, not a synthetic
                // publisher failure or an acknowledgement intentionally ignored.
                peerClient!.Client.LingerState=new LingerOption(true,0);
                peerClient.Dispose();
                for(int i=0;i<300 && BookPower(Capture())==BookPower(before);i++)await Task.Delay(10);
                if(BookPower(Capture())!=BookPower(before)+20)throw new InvalidDataException("Source committed reward missing after reset");
                await Task.Delay(300);
            }
            finally{using var cmd=new MySqlCommand("DROP TRIGGER IF EXISTS journey_claim_delay",db);cmd.ExecuteNonQuery();}
            var committed=Capture();
            await OpenPeer();
            var retryLogin=peerLoginReply!;
            var retryRoster=peerRoster!.Where(f=>Opcode(f)==108).ToArray();
            var reentry=await PeerExchange(4,[1,0]);
            if(!reentry.Any(f=>f[0]==1&&Opcode(f)==4&&f[16]==1))throw new InvalidDataException("Source reconnect fixture selection failed");
            var retryBefore=Capture();
            var retry=await PeerExchange(680,Claim(389,1));
            if(!retry.Any(f=>f[0]==1&&Opcode(f)==680&&f[16]==0)||BookPower(Capture())!=BookPower(committed))throw new InvalidDataException("Source committed tier replay unexpectedly granted");
            var retryAfter=Capture();
            await PeerExchange(7,[]);
            peerClient!.Dispose();
            disconnect=new{Blocked=blocked,Requested=requested,Before=before,Committed=committed,RetryBefore=retryBefore,RetryAfter=retryAfter,RetryFrames=retry.Where(f=>Opcode(f) is 680 or 488 or 1292 or 1785).ToArray(),LoginReply=disconnectLogin,RosterFrames=disconnectRoster,RetryLoginReply=retryLogin,RetryRosterFrames=retryRoster};
        }
        using(var finish=new CancellationTokenSource(TimeSpan.FromSeconds(10)))
        {
            await Send(3,[0],finish.Token);
            var ack=await Read(wire,finish.Token);
            if(ack[0]!=1||Opcode(ack)!=3||ack[16]!=1)throw new InvalidDataException("Source exit acknowledgment missing");
            if(await wire.ReadAsync(new byte[1],finish.Token)!=0)throw new InvalidDataException("Source exit did not close the original TCP session");
        }
    }
}
finally
{
    auth.Stop();stop.Cancel();listener.Stop();await authLoop;await gameLoop;
}
if(cases.Count!=42||sessions.Count!=2||disconnect==null)throw new InvalidDataException($"Incomplete original journey window: {cases.Count}");
File.WriteAllBytes(output,JsonSerializer.SerializeToUtf8Bytes(new{SourceCommit=Pin,RustCommit=rust,Complete=true,Initial=initial,Sessions=sessions,Cases=cases,Disconnect=disconnect}));
Console.WriteLine($"CSHARP_JOURNEY_CLAIM_SOURCE_PASS cases={cases.Count} sessions={sessions.Count} SQL=actual TCP=actual claim=actual source={Pin} rust={rust}");

record PhysicalDocument(string Key,long Revision,string Raw);
record Physical(long Revision,string Globals,string[] Accounts,string[] Characters,PhysicalDocument[] Documents);
