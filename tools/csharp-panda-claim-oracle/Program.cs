using FreshRoot;
using MySqlConnector;
using System.Collections.Concurrent;
using System.Reflection;
using System.Buffers.Binary;
using System.Net;
using System.Net.Sockets;
using System.Text;
using System.Text.Json;
using System.Text.Json.Nodes;
using System.Text.RegularExpressions;

// Original source genuine earned own Panda and Bamboo mailbox receipts.
// Reuse one actual visible six-pair source chain and standard current-owner
// mailbox UI/claim only; no seeded letter, other assets, wallet or production.
const string Pin="fd72e69992bcdf9cf46257469944832420df8a28";
const BindingFlags Private=BindingFlags.Instance|BindingFlags.NonPublic;
string stage="preflight";
void Need(bool ok,string label){if(!ok){Console.Error.WriteLine("Source PCLAIM check: "+label);throw new InvalidDataException("Original earned Panda mailbox claim: "+label);}}
try
{
    Need(args.Length==1&&Environment.Version.Major==10&&Environment.GetEnvironmentVariable("SOURCE_COMMIT")==Pin,"fixed original source");
    string rust=Environment.GetEnvironmentVariable("RUST_COMMIT")??"";
    string owner=Environment.GetEnvironmentVariable("PCLAIM_OWNER")??"",password=Environment.GetEnvironmentVariable("PCLAIM_PASSWORD")??"",mac=Environment.GetEnvironmentVariable("PCLAIM_MAC")??"";
    Need(Regex.IsMatch(rust,"^[a-f0-9]{40}$")&&Regex.IsMatch(owner,"^pclaim_[a-f0-9]{12}$")&&Regex.IsMatch(password,"^[a-f0-9]{48}$")&&Regex.IsMatch(mac,"^[a-f0-9]{12}$"),"disposable identity");
    var connection=Environment.GetEnvironmentVariable("CN100_MYSQL_CONNECTION")??"";
    var options=new MySqlConnectionStringBuilder(connection);
    Need(options.Server=="127.0.0.1"&&options.Port==33360&&Regex.IsMatch(options.UserID,"^cn100_pclaim_[a-f0-9]{12}$")&&Regex.IsMatch(options.Database,"^dnf100_pclaim_panda_source_[0-9]{23}$"),"dedicated private schema");
    string output=Path.GetFullPath(args[0]),dir=Path.GetDirectoryName(output)!;
    Need(Path.GetFileName(output)=="source.json"&&!File.Exists(output),"exclusive private receipt");
    Encoding.RegisterProvider(CodePagesEncodingProvider.Instance);
    var config=new AppConfig();CharStore.InitializeMySql(config);
    var log=new FileLog(Path.Combine(dir,"source-log"));var store=new CharStore(config,log,Path.Combine(dir,"source-world"));
    Need(store.Counts()==(0,0),"empty isolated schema");
    Need(store.CreateAccount(owner,password),"actual original account");
    var created=store.CreateCharacter(owner,"PandaOwner",0,0,0)??throw new InvalidDataException("Original role creation");
    int id=created.Id;
    Need(created.Level==1&&created.AccountId==owner,"ordinary actual generated role");
    using var sql=new MySqlConnection(connection);sql.Open();
    string Scalar(string command){using var q=new MySqlCommand(command,sql);return Convert.ToString(q.ExecuteScalar())!;}
    JsonElement[] Rows(string command){using var q=new MySqlCommand(command,sql);using var r=q.ExecuteReader();var result=new List<JsonElement>();while(r.Read())result.Add(JsonSerializer.Deserialize<JsonElement>(r.GetString(0)));return result.ToArray();}
    JsonNode Snapshot()=>JsonSerializer.SerializeToNode(new{Accounts=Rows("SELECT snapshot_json FROM cn100_accounts ORDER BY ordinal_value,account_id"),Characters=Rows("SELECT snapshot_json FROM cn100_characters ORDER BY ordinal_value,character_id"),Revision=long.Parse(Scalar("SELECT revision FROM cn100_world WHERE singleton=1")),Globals=JsonSerializer.Deserialize<JsonElement>(Scalar("SELECT globals_json FROM cn100_world WHERE singleton=1")),Documents=Rows("SELECT JSON_OBJECT('Key',document_key,'Revision',revision,'Payload',CAST(payload AS JSON)) FROM cn100_documents ORDER BY document_key")})!;
    var beforeAuth=Snapshot();var entryViews=new List<byte[]>();
    AuthPending pending=new();var auth=new AuthHttpHost(store,log,pending);using var stop=new CancellationTokenSource();var authLoop=auth.RunAsync(stop.Token);
    var listener=new TcpListener(IPAddress.Loopback,0);listener.Start();var game=new GameServer(config,store,log,pending);var gameLoop=game.RunAsync(listener,stop.Token);
    ushort seq=0;
    byte[] Packet(ushort op,byte[] body){var f=new byte[13+body.Length];f[0]=1;BinaryPrimitives.WriteUInt16LittleEndian(f.AsSpan(1),op);BinaryPrimitives.WriteInt32LittleEndian(f.AsSpan(3),f.Length);BinaryPrimitives.WriteUInt16LittleEndian(f.AsSpan(11),seq++);body.CopyTo(f,13);BinaryPrimitives.WriteUInt32LittleEndian(f.AsSpan(7),Wire.Checksum(f.AsSpan(11)));return f;}
    bool Key(byte[] f,byte cls,ushort op)=>f[0]==cls&&BitConverter.ToUInt16(f,1)==op;
    async Task<byte[]> Frame(NetworkStream wire){using var timeout=new CancellationTokenSource(TimeSpan.FromSeconds(30));return await Wire.ReadServerFrameAsync(wire,timeout.Token);}
    async Task<byte[][]> Barrier(NetworkStream wire,ushort op,byte[] body,int notices=1)
    {
        // Before gameplay; original source entry barrier.
        await wire.WriteAsync(Packet(op,body).Concat(Packet(469,[])).ToArray());var frames=new List<byte[]>();int seen=0;
        for(int i=0;i<500;i++){var f=await Frame(wire);frames.Add(f);if(Key(f,0,402)&&++seen==notices)break;}
        Need(seen==notices&&Key(frames[^1],0,402),"actual original entry barrier");return frames.Take(frames.Count-1).ToArray();
    }
    async Task<byte[][]> TownBarrier(NetworkStream wire,ushort op,byte[] body)
    {
        // Existing source C637 empty current-Town rejection is read-only and
        // does not affect the activity. C1715 init completes before this later ACK.
        var packets=Packet(op,body).Concat(Packet(637,[])).ToArray();
        await wire.WriteAsync(packets);var frames=new List<byte[]>();
        for(int i=0;i<500;i++){var f=await Frame(wire);if(Key(f,1,637)){Need(f.AsSpan(16).SequenceEqual(Packets.Fail(1)),"original current-town rejection barrier");return frames.ToArray();}frames.Add(f);}
        throw new InvalidDataException("Missing original current-town rejection barrier");
    }

    var online=(ConcurrentDictionary<int,GameSession>)typeof(GameServer).GetField("_online",Private)!.GetValue(game)!;
    var currentPlayer=typeof(GameServer).GetMethod("CurrentPlayer",Private)!;
    GameSession Owner()
    {
        Need(online.TryGetValue(id,out var actor)&&online.Count==1&&actor.Account==owner&&actor.Selected?.AccountId==owner&&actor.Selected.Id==id&&actor.Phase=="Town"&&actor.Peer>0&&actor.PartyId==0&&actor.SpecialRunKind==0&&actor.SpecialRunPartyId==0&&(bool)currentPlayer.Invoke(game,[actor])!,"actual current authenticated source owner");
        Need(actor!.Town==38,"actual original ordinary town");return actor;
    }
    async Task<TcpClient> Join()
    {
        seq=0;
        byte[] loginBody=JsonSerializer.SerializeToUtf8Bytes(new{account=owner,password,mac});
        using(var http=new TcpClient()){await http.ConnectAsync(IPAddress.Loopback,AuthHttpHost.Port);using var wire=http.GetStream();await wire.WriteAsync(Encoding.ASCII.GetBytes($"POST /auth/login HTTP/1.1\r\nHost: localhost\r\nContent-Length: {loginBody.Length}\r\nConnection: close\r\n\r\n"));await wire.WriteAsync(loginBody);using var response=new MemoryStream();await wire.CopyToAsync(response);Need(Encoding.ASCII.GetString(response.ToArray()).StartsWith("HTTP/1.1 200"),"actual source authentication");}
        var client=new TcpClient();await client.ConnectAsync((IPEndPoint)listener.LocalEndpoint);var stream=client.GetStream();Need(Key(await Frame(stream),1,1),"source greeting");
        await stream.WriteAsync(Packet(585,new byte[8].Concat(Encoding.ASCII.GetBytes(mac)).ToArray()).Concat(Packet(8,[])).ToArray());
        var roster=new List<byte[]>();for(int i=0;i<30;i++){var f=await Frame(stream);roster.Add(f);if(Key(f,0,1767))break;}
        Need(roster.Any(f=>Key(f,0,2))&&Key(roster[^1],0,1767),"actual source roster");
        var login=new List<byte>();var name=Encoding.ASCII.GetBytes(owner);Wire.PutU32(login,(uint)name.Length);login.AddRange(name);login.Add(0);Wire.PutU32(login,0);login.Add(0);Wire.PutU32(login,0);Wire.PutU32(login,512);login.AddRange(new byte[512+12+2]);
        await stream.WriteAsync(Packet(1,login.ToArray()));var accepted=await Frame(stream);Need(Key(accepted,1,1)&&accepted[16]==1,"source C1");
        var selection=await Barrier(stream,4,[0,0],2);Need(selection.Any(f=>Key(f,1,4)&&f[16]==1)&&selection.Any(f=>Key(f,0,707))&&selection.Any(f=>Key(f,0,1763)),"actual source C4");
        var ready=await TownBarrier(stream,1715,new byte[16]);entryViews.AddRange(selection.Concat(ready).Where(f=>Key(f,0,108)||Key(f,0,2166)));Need(ready.Any(f=>Key(f,1,1715)&&f.AsSpan(16).SequenceEqual(new byte[]{1,0,0,0,0})),"actual source live heartbeat");Owner();return client;
    }
    async Task Exit(TcpClient client)
    {
        var stream=client.GetStream();await stream.WriteAsync(Packet(3,[0]));Need(Key(await Frame(stream),1,3),"source clean exit");
        using var timeout=new CancellationTokenSource(TimeSpan.FromSeconds(15));var closeBuffer=new byte[8192];int total=0,read;while((read=await stream.ReadAsync(closeBuffer,timeout.Token))!=0){total+=read;Need(total<=1048576,"bounded source disconnect notices");}
    }


    const ushort Event=2637;
    byte[] start=new byte[12];BitConverter.GetBytes((uint)Event).CopyTo(start,0);BitConverter.GetBytes(1).CopyTo(start,4);BitConverter.GetBytes(1).CopyTo(start,8);
    var cases=new List<object>();
    JsonNode? Doc(JsonNode snapshot)=>snapshot["Documents"]!.AsArray().SingleOrDefault(d=>d!["Key"]!.GetValue<string>()=="auction-mailbox");
    JsonNode? Panda(JsonNode snapshot)=>Doc(snapshot)?["Payload"]?["Festivals"]?[owner]?["Panda03"];
    void NoAssets(JsonNode before,JsonNode after)
    {
        foreach(var key in new[]{"Accounts","Characters","Revision","Globals"})Need(JsonNode.DeepEquals(before[key],after[key]),"unchanged physical account and role");
        var b=before["Documents"]!.AsArray().Where(d=>d!["Key"]!.GetValue<string>()!="auction-mailbox").ToArray();
        var a=after["Documents"]!.AsArray().Where(d=>d!["Key"]!.GetValue<string>()!="auction-mailbox").ToArray();
        Need(b.Length==a.Length&&b.Zip(a).All(pair=>JsonNode.DeepEquals(pair.First,pair.Second)),"no other document mutation");
    }
    void OnlyPanda(JsonNode before,JsonNode after)
    {
        var b=Doc(before)??throw new InvalidDataException("Missing source prior day document");var a=Doc(after)??throw new InvalidDataException("Missing source own document");
        Need(a["Revision"]!.GetValue<long>()==b["Revision"]!.GetValue<long>()+1,"one source document commit");
        var old=b["Payload"]!.DeepClone();var next=a["Payload"]!.DeepClone();
        Need(old["Festivals"]!.AsObject().Count==1&&next["Festivals"]!.AsObject().Count==1&&old["Festivals"]![owner] is JsonObject&&next["Festivals"]![owner] is JsonObject,"sole generated source account activity");
        old["Festivals"]![owner]!.AsObject().Remove("Panda03");next["Festivals"]![owner]!.AsObject().Remove("Panda03");
        Need(JsonNode.DeepEquals(old,next),"only own Panda progress document changed");
        Need(JsonNode.DeepEquals(b["Payload"]!["Mails"],a["Payload"]!["Mails"]),"no new mail");
    }
    void RewardOnly(JsonNode before,JsonNode after,long earliest,long latest)
    {
        var b=Doc(before)??throw new InvalidDataException("Missing source prior own document");var a=Doc(after)??throw new InvalidDataException("Missing source reward document");
        Need(a["Revision"]!.GetValue<long>()==b["Revision"]!.GetValue<long>()+1,"one source final-pair reward document commit");
        var old=b["Payload"]!.DeepClone();var next=a["Payload"]!.DeepClone();
        ulong nextId=old["NextId"]!.GetValue<ulong>();
        Need(next["NextId"]!.GetValue<ulong>()==nextId+2&&old["Mails"]!.AsArray().Count==0&&next["Mails"]!.AsArray().Count==2,"two source mail allocations once");
        for(int i=0;i<2;i++)
        {
            var mail=next["Mails"]![i]!;long at=mail["CreatedAt"]!.GetValue<long>(),expires=mail["ExpiresAt"]!.GetValue<long>();
            Need(at>=earliest/1000&&at<=latest/1000&&expires>=earliest/1000+30L*86400&&expires<=latest/1000+30L*86400&&expires>=at+30L*86400,"actual source mail creation and expiry");
            var exact=JsonSerializer.SerializeToNode(new{Id=nextId+(ulong)i,ToCharId=id,ToAccount=owner,Sender="胖萌熊猫侠",Title="萌萌熊猫对对胖",Body="[萌萌熊猫对对胖]活动奖励已送达， 请注意查收。",Gold=0,Cera=0,Items=new[]{new{RawItem=(string?)null,Transfer=(string?)null,ItemId=i==0?490026238:490026239,Count=3,Claimed=false}},CreatedAt=at,ExpiresAt=expires,Read=false,Claimed=false,GoldClaimed=false,Saved=false})!;
            Need(JsonNode.DeepEquals(mail,exact),"original exact own unclaimed full-completion mail");
        }
        Need(old["Festivals"]!.AsObject().Count==1&&next["Festivals"]!.AsObject().Count==1&&old["Festivals"]![owner] is JsonObject&&next["Festivals"]![owner] is JsonObject,"sole generated source account");
        old["Festivals"]![owner]!.AsObject().Remove("Panda03");next["Festivals"]![owner]!.AsObject().Remove("Panda03");
        next["NextId"]=old["NextId"]!.DeepClone();next["Mails"]=old["Mails"]!.DeepClone();
        Need(JsonNode.DeepEquals(old,next),"only own Panda progress and two source mails changed");
    }
    byte[] Feedback(byte mode,string detail){var bytes=Encoding.GetEncoding(54936).GetBytes(detail);return [mode,..BitConverter.GetBytes(bytes.Length),..bytes];}
    int Day(DateTimeOffset utc)=>DateOnly.FromDateTime(utc.ToOffset(TimeSpan.FromHours(8)).DateTime.AddHours(-6)).DayNumber;
    byte[] ExpectedAck(byte[] body,bool ok)
    {
        var a=new byte[ok?45:47];a[0]=(byte)(ok?1:0);if(!ok)BitConverter.GetBytes((ushort)19).CopyTo(a,1);int offset=ok?1:3;BitConverter.GetBytes((uint)Event).CopyTo(a,offset);Buffer.BlockCopy(body,4,a,offset+4,body.Length-8);return a;
    }
    byte[] View(JsonNode panda)
    {
        using var memory=new MemoryStream();using var w=new BinaryWriter(memory);
        var round=panda["Round"];w.Write(panda["Score"]!.GetValue<int>());w.Write(round!=null);w.Write(panda["Spent"]!.GetValue<bool>()?1:0);w.Write(panda["Proper"]!.GetValue<int>());w.Write(panda["Reset"]!.GetValue<bool>());
        for(int i=0;i<12;i++){w.Write(round?["Faces"]?[i]?.GetValue<int>()??0);w.Write(round?["Abilities"]?[i]?.GetValue<int>()??0);w.Write(round!=null&&(round["Matched"]!.GetValue<int>()&(1<<i))!=0?1:0);}
        return memory.ToArray();
    }
    void Board(JsonNode p,long earliest,long latest)
    {
        Need(p["Spent"]!.GetValue<bool>()&&p["Score"]!.GetValue<int>()==0&&p["Proper"]!.GetValue<int>()==0&&!p["Reset"]!.GetValue<bool>(),"original paid-free chance spent once");
        var round=p["Round"]??throw new InvalidDataException("Missing actual dealt board");
        Need(round["Owner"]!.GetValue<int>()==id&&Guid.TryParse(round["Token"]!.GetValue<string>(),out var token)&&token!=Guid.Empty,"original current connection owner token");
        long began=round["Began"]!.GetValue<long>();Need(began>=earliest&&began<=latest,"actual source server clock");
        Need(round["Matched"]!.GetValue<int>()==0&&round["Bonus"]!.GetValue<int>()==0&&round["CompletedPaid"]!.GetValue<bool>()==false,"no matched pairs or reward");
        var faces=round["Faces"]!.AsArray().Select(v=>v!.GetValue<int>()).ToArray();var abilities=round["Abilities"]!.AsArray().Select(v=>v!.GetValue<int>()).ToArray();
        Need(faces.Length==12&&abilities.Length==12&&faces.All(f=>f>=1&&f<=14)&&faces.Distinct().Count()==6&&faces.GroupBy(x=>x).All(g=>g.Count()==2),"source six random distinct pairs");
        var marked=Enumerable.Range(0,12).Where(i=>abilities[i]!=0).ToArray();
        Need(marked.Length==2&&faces[marked[0]]==faces[marked[1]]&&abilities[marked[0]]==abilities[marked[1]]&&abilities[marked[0]] is >=1 and <=5,"source one ability pair");
    }
    async Task<byte[][]> Observe(TcpClient client,string label,byte[] body,bool expected,int action)
    {
        stage=label;var actor=Owner();var before=Snapshot();long earliest=DateTimeOffset.UtcNow.ToUnixTimeMilliseconds();
        var frames=await TownBarrier(client.GetStream(),681,body);long latest=DateTimeOffset.UtcNow.ToUnixTimeMilliseconds();var after=Snapshot();
        Need(ReferenceEquals(actor,Owner()),"actual unchanged current actor");
        Need(frames.Where(f=>Key(f,1,681)).Single().AsSpan(16).SequenceEqual(ExpectedAck(body,expected)),label+" exact source ACK");
        Need(!frames.Any(f=>Key(f,0,14)),label+" no inventory publication");
        var notices=frames.Where(f=>Key(f,0,2166)).ToArray();
        var panda=Panda(after)??throw new InvalidDataException("Missing actual Panda progress");
        Need(notices.Length==1&&notices[0].AsSpan(16).SequenceEqual(View(panda)),"exact source own window");
        Need(Array.IndexOf(frames,notices[0])<Array.FindIndex(frames,f=>Key(f,1,681)),"source window before ACK");
        NoAssets(before,after);
        bool reward=false;
        if(expected)
        {
            if(action==1){OnlyPanda(before,after);Board(panda,earliest,latest);}
            else if(action==2)
            {
                var old=Panda(before)!;var round=old["Round"]??throw new InvalidDataException("Actual previous live source board missing");
                int count=old["Score"]!.GetValue<int>(),mask=round["Matched"]!.GetValue<int>();
                Need(count>=0&&count<6&&round["Pairs"]!.GetValue<int>()==count&&!round["CompletedPaid"]!.GetValue<bool>(),"actual original previous unpaid board");
                int at=BitConverter.ToInt32(body,12),other=BitConverter.ToInt32(body,20),pair=(1<<at)|(1<<other);
                Need((mask&pair)==0,"actual new visible pair positions");int nextMask=mask|pair;
                var wanted=old.DeepClone();wanted["Score"]=count+1;wanted["Round"]!["Matched"]=nextMask;wanted["Round"]!["Pairs"]=count+1;
                int priorBonus=round["Bonus"]!.GetValue<int>();wanted["Round"]!["Bonus"]=priorBonus+(round["Abilities"]![other]!.GetValue<int>()==3&&nextMask!=4095?5000:0);
                if(count+1==6){Need(nextMask==4095,"actual original six pairs complete");wanted["Round"]!["CompletedPaid"]=true;reward=true;}
                Need(JsonNode.DeepEquals(wanted,panda),"exact source pair and completion state");
                if(reward)RewardOnly(before,after,earliest,latest);else OnlyPanda(before,after);
            }
            else
            {
                var old=Panda(before)!;var round=old["Round"]??throw new InvalidDataException("Missing actual completed paid source board");
                Need(old["Score"]!.GetValue<int>()==6&&round["Pairs"]!.GetValue<int>()==6&&round["CompletedPaid"]!.GetValue<bool>(),"actual all pairs already paid");
                var wanted=old.DeepClone();wanted["Round"]=null;wanted["Score"]=6;
                Need(JsonNode.DeepEquals(wanted,panda)&&panda["Spent"]!.GetValue<bool>(),"source finish clears already-paid board only");OnlyPanda(before,after);
            }
        }
        else Need(JsonNode.DeepEquals(before,after),label+" zero physical writes");
        if(reward)
        {
            var alarms=frames.Where(f=>Key(f,0,99)).ToArray();var feedback=frames.Where(f=>Key(f,0,488)).ToArray();
            Need(alarms.Length==1&&alarms[0].AsSpan(16).SequenceEqual(new byte[]{2,0}),"source two own unread mail alarm");
            string detail=$"萌萌熊猫对对胖 · 已寄到「{created.Name}」邮箱  熊猫硬币 ×3、竹子硬币 ×3";
            string summary=$"萌萌熊猫对对胖 · 共 2 封奖励邮件已寄到「{created.Name}」邮箱，明细见消息栏";
            Need(feedback.Length==2&&feedback[0].AsSpan(16).SequenceEqual(Feedback(2,detail))&&feedback[1].AsSpan(16).SequenceEqual(Feedback(3,summary)),"source own two-mail reward receipt only");
            Need(Array.IndexOf(frames,alarms[0])<Array.IndexOf(frames,notices[0])&&Array.IndexOf(frames,feedback[1])<Array.IndexOf(frames,notices[0]),"source committed reward notices precede full view");
        }
        else Need(!frames.Any(f=>Key(f,0,99)),label+" no additional mail notice");
        cases.Add(new{Label=label,Opcode=681,Body=body,Frames=frames,Before=before,After=after,Success=expected});
        return frames;
    }
    byte[] OneVisiblePair(byte[] visible,int a,int b)
    {
        // Card identities are from the original current owner's emitted
        // reveal packet, NEVER from DB state, token, RNG introspection or seed.
        Need(visible.Length==158&&a is >=0 and <12&&b is >=0 and <12&&a!=b,"original displayed board shape");
        int faceA=BitConverter.ToInt32(visible,14+12*a),faceB=BitConverter.ToInt32(visible,14+12*b);
        var body=new byte[28];BitConverter.GetBytes((uint)Event).CopyTo(body,0);BitConverter.GetBytes(2).CopyTo(body,4);
        BitConverter.GetBytes(faceA).CopyTo(body,8);BitConverter.GetBytes(a).CopyTo(body,12);
        BitConverter.GetBytes(faceB).CopyTo(body,16);BitConverter.GetBytes(b).CopyTo(body,20);BitConverter.GetBytes(2).CopyTo(body,24);return body;
    }
    byte[] AckBody(byte[][] frames,ushort op)=>frames.Single(f=>Key(f,1,op))[16..];
    (ulong Claim,ulong Mail,uint Item,uint Count)[] VisibleMailbox(byte[][] frames,int expected)
    {
        // Existing actual source N97 attachment summaries, not hidden IDs.
        var f=frames.Single(x=>Key(x,0,97));using var m=new MemoryStream(f[16..]);using var r=new BinaryReader(m);
        int n=r.ReadByte();Need(n==expected&&r.ReadByte()==0,"actual source visible mailbox summary count");
        string Text(int max){int size=r.ReadInt32();Need(size>=0&&size<=max&&m.Position+size<=m.Length,"actual bounded source DSTR");return Encoding.GetEncoding(54936).GetString(r.ReadBytes(size));}
        var rows=new List<(ulong Claim,ulong Mail,uint Item,uint Count)>();
        for(int i=0;i<n;i++)
        {
            ulong claim=r.ReadUInt64();Need(r.ReadUInt32()==0&&Text(29)=="胖萌熊猫侠"&&r.ReadUInt32()==0,"actual own system attachment source row");
            uint item=r.ReadUInt32();var summary=r.ReadBytes(16);var row=r.ReadBytes(153);
            Need(summary.Length==16&&row.Length==153&&BitConverter.ToUInt16(row,0)==0&&BitConverter.ToUInt32(row,2)==item,"actual source attachment row");
            uint count=BitConverter.ToUInt32(row,6);Need(r.ReadUInt32()>0,"actual source unexpired attachment");
            ulong mail=r.ReadUInt64();Need(mail>0&&claim==mail*1000+1&&r.ReadByte()==0,"actual visible source attachment claim ID");
            rows.Add((claim,mail,item,count));
        }
        Need(r.ReadUInt16()==0&&r.ReadUInt16()==2,"two genuine own mail headers");
        var ids=new HashSet<ulong>();
        for(int i=0;i<2;i++)
        {
            ulong id=r.ReadUInt64();Need(id>0&&ids.Add(id)&&r.ReadUInt32()==0&&Text(29)=="胖萌熊猫侠","actual own source mail header");
            Need(Text(511).Length>0&&r.ReadUInt32()>0&&r.ReadUInt16()==(expected==0?2:1)&&r.ReadByte()==0,"source mail header flags");
        }
        Need(m.Position==m.Length&&rows.All(row=>ids.Contains(row.Mail)),"exact actual source mailbox envelope");
        return rows.ToArray();
    }
    byte[] ClaimRequest(IEnumerable<ulong> ids)
    {var a=ids.ToArray();using var m=new MemoryStream();using var w=new BinaryWriter(m);w.Write((uint)a.Length);foreach(ulong id in a)w.Write(id);return m.ToArray();}
    byte[] ClaimAck((ulong Claim,ulong Mail,uint Item,uint Count)[] rows)
    {using var m=new MemoryStream();using var w=new BinaryWriter(m);w.Write((byte)1);w.Write((uint)rows.Length);foreach(var row in rows){w.Write(row.Mail);w.Write(row.Claim);w.Write(0u);}return m.ToArray();}
    void Alarm(byte[][] frames,ushort n)=>Need(frames.Where(f=>Key(f,0,99)).Single().AsSpan(16).SequenceEqual(BitConverter.GetBytes(n)),"actual source unread count");
    void ClaimDelta(JsonNode before,JsonNode after,(ulong Claim,ulong Mail,uint Item,uint Count)[] rows)
    {
        Need(after["Revision"]!.GetValue<long>()==before["Revision"]!.GetValue<long>()+2,"actual two original attachment world commits");
        Need(JsonNode.DeepEquals(before["Accounts"],after["Accounts"]),"unchanged physical account");
        var b=before["Globals"]!.DeepClone();var a=after["Globals"]!.DeepClone();
        Need(b["AdventureAccounts"]![owner] is JsonObject&&a["AdventureAccounts"]![owner] is JsonObject,"actual existing owner original adventure account");
        var material=b["AdventureAccounts"]![owner]!["Materials"]!["Festival"]!;
        Need(material["PandaCoin"]!.GetValue<int>()==0&&material["BambooCoin"]!.GetValue<int>()==0,"actual source prior zero Panda currencies");
        material["PandaCoin"]=3;material["BambooCoin"]=3;
        Need(JsonNode.DeepEquals(a,b),"only actual own Panda and Bamboo shared material fields changed");
        var rb=before["Characters"]!.AsArray();var ra=after["Characters"]!.AsArray();
        Need(rb.Count==1&&ra.Count==1,"exact sole generated role");
        var old=rb[0]!.DeepClone();var next=ra[0]!.DeepClone();
        string prior=old["StateJson"]!.GetValue<string>(),saved=next["StateJson"]!.GetValue<string>();
        old["StateJson"]=saved;Need(JsonNode.DeepEquals(old,next),"unchanged physical role identity");
        var oldState=JsonNode.Parse(prior)!.AsObject();var savedState=JsonNode.Parse(saved)!.AsObject();
        Need(oldState["mail_receipts"]==null||oldState["mail_receipts"]!.AsObject().Count==0,"actual prior no attachment receipts");
        var receipt=new JsonObject();
        var oldDoc=Doc(before)??throw new InvalidDataException("Missing actual earned mailbox");var newDoc=Doc(after)??throw new InvalidDataException("Missing source claimed mailbox");
        Need(newDoc["Revision"]!.GetValue<long>()==oldDoc["Revision"]!.GetValue<long>()+1,"one original source header save");
        var oldPayload=oldDoc["Payload"]!.DeepClone();var newPayload=newDoc["Payload"]!.DeepClone();
        Need(oldPayload["Mails"]!.AsArray().Count==2&&newPayload["Mails"]!.AsArray().Count==2,"actual two source earned mail headers retained");
        foreach(var row in rows)
        {
            var mail=oldPayload["Mails"]!.AsArray().Single(v=>v!["Id"]!.GetValue<ulong>()==row.Mail)!;
            Need(mail["ToAccount"]!.GetValue<string>()==owner&&mail["ToCharId"]!.GetValue<int>()==id&&!mail["Claimed"]!.GetValue<bool>()&&!mail["Items"]![0]!["Claimed"]!.GetValue<bool>()&&mail["Items"]![0]!["ItemId"]!.GetValue<uint>()==row.Item&&mail["Items"]![0]!["Count"]!.GetValue<uint>()==row.Count,"actual visible attachment belongs to earned current owner");
            receipt[$"{row.Mail}/{mail["CreatedAt"]!.GetValue<long>()}/0"]=mail["ExpiresAt"]!.GetValue<long>();
            mail["Read"]=true;mail["Claimed"]=true;mail["Items"]![0]!["Claimed"]=true;
        }
        oldState["mail_receipts"]=receipt;Need(JsonNode.DeepEquals(oldState,savedState),"only actual source attachment receipts in role state");
        Need(JsonNode.DeepEquals(oldPayload,newPayload),"only actual original own mail header claimed/read flags changed");
        var bd=before["Documents"]!.AsArray().Where(d=>d!["Key"]!.GetValue<string>()!="auction-mailbox").ToArray();var ad=after["Documents"]!.AsArray().Where(d=>d!["Key"]!.GetValue<string>()!="auction-mailbox").ToArray();
        Need(bd.Length==ad.Length&&bd.Zip(ad).All(pair=>JsonNode.DeepEquals(pair.First,pair.Second)),"all other docs unchanged");
        Need(store.AdventureMaterials(owner).Festival.PandaCoin==3&&store.AdventureMaterials(owner).Festival.BambooCoin==3,"actual source account readback materials");
    }
    async Task<byte[][]> MailCommand(TcpClient client,string label,ushort op,byte[] body)
    {
        stage=label;var actor=Owner();var frames=await TownBarrier(client.GetStream(),op,body);Need(ReferenceEquals(actor,Owner()),"actual same source mailbox owner");return frames;
    }
    async Task Close(TcpClient client){await Exit(client);client.Dispose();for(int i=0;i<100&&online.Count!=0;i++)await Task.Delay(10);Need(online.Count==0,"actual source old owner removed");}
    try
    {
        stage="isolated-config";var current=game.Activities.Read();Need(!current.MasterEnabled,"source default master off");
        var changed=game.Activities.Update(current.Revision,true,current.Events.Select(e=>e with{Enabled=e.Id==Event}).ToArray());
        Need(changed.MasterEnabled&&changed.Events.Count(e=>e.Enabled)==1&&changed.Events.Single(e=>e.Enabled).Id==Event&&game.Activities.VisibleEventIds().Contains(Event),"existing source local config only Panda enabled");
        var enabled=changed.Events.Single(e=>e.Id==Event);Need(ActivityControl.MayPeriod(enabled,DateTimeOffset.UtcNow,out var period)&&period>=0,"actual source current activity period");
        stage="enabled-selection";var active=await Join();var pre=Snapshot();var prior=Panda(pre)??throw new InvalidDataException("Original entering day progress absent");
        int day=Day(DateTimeOffset.UtcNow);
        Need(prior["Day"]!.GetValue<int>()==day&&!prior["Spent"]!.GetValue<bool>()&&prior["Round"]==null&&prior["Score"]!.GetValue<int>()==0&&prior["Proper"]!.GetValue<int>()==0&&!prior["Reset"]!.GetValue<bool>(),"actual source fresh daily chance");
        stage="same-active-revision";var unchanged=Snapshot();var previousConfig=game.Activities.Read();
        var revised=game.Activities.Update(previousConfig.Revision,true,previousConfig.Events);
        Need(revised.Revision==previousConfig.Revision+1&&revised.MasterEnabled&&revised.Events.SequenceEqual(previousConfig.Events),"actual original same active revision only");
        var revisionFrames=await TownBarrier(active.GetStream(),1715,new byte[16]);
        Need(AckBody(revisionFrames,1715).SequenceEqual(new byte[]{1,0,0,0,0})&&!revisionFrames.Any(f=>Key(f,0,2166)||Key(f,0,108))&&JsonNode.DeepEquals(unchanged,Snapshot()),"original same active revision no repeat panel or physical save");
        var startFrames=await Observe(active,"actual-start",start,true,1);
        var reveal=startFrames.Single(f=>Key(f,0,2166))[16..];
        long began=Panda(Snapshot())!["Round"]!["Began"]!.GetValue<long>();
        stage="actual-reveal";var real=System.Diagnostics.Stopwatch.StartNew();await Task.Delay(5800);
        Need(real.ElapsedMilliseconds>=5640&&real.ElapsedMilliseconds<12000&&Day(DateTimeOffset.UtcNow)==day,"actual source reveal elapsed");
        // Only the actual N2166 original visible identities form these
        // normal pairs, in first displayed position order. Never consult
        // backend cards or abilities to choose, reorder or retry a board.
        var visible=Enumerable.Range(0,12).Select(i=>BitConverter.ToInt32(reveal,14+i*12)).ToArray();
        var pairs=Enumerable.Range(0,12).GroupBy(i=>visible[i]).Select(g=>g.ToArray()).ToArray();
        Need(pairs.Length==6&&pairs.All(g=>g.Length==2),"actually emitted original six visible pairs");
        byte[]? last=null;int bonus=0;
        for(int i=0;i<pairs.Length;i++)
        {
            // Allow the ordinary two visible flip intervals (source 440ms each).
            await Task.Delay(900);long elapsed=DateTimeOffset.UtcNow.ToUnixTimeMilliseconds()-began;
            Need(elapsed>=5640&&elapsed<5640+30000+bonus&&Day(DateTimeOffset.UtcNow)==day,"actual original pair within live source duration");
            var pair=pairs[i];last=OneVisiblePair(reveal,pair[0],pair[1]);await Observe(active,$"pair-{i+1}",last,true,2);
            // Actual displayed effect is checked only AFTER submitting the
            // chosen visible pair; source adds extra time except final pair.
            if(i<5&&BitConverter.ToInt32(reveal,18+12*pair[1])==3)bonus+=5000;
            Need(Panda(Snapshot())!["Round"]!["Bonus"]!.GetValue<int>()==bonus,"actual source time bonus progression");
        }
        Need(last!=null&&Panda(Snapshot())!["Round"]!["CompletedPaid"]!.GetValue<bool>(),"source all six actually committed and paid");
        await Observe(active,"duplicate-final",last!,false,2);
        var finish=new byte[12];BitConverter.GetBytes((uint)Event).CopyTo(finish,0);BitConverter.GetBytes(3).CopyTo(finish,4);BitConverter.GetBytes(3).CopyTo(finish,8);
        await Observe(active,"finish",finish,true,3);
        var earned=Snapshot();Need(store.AdventureMaterials(owner).Festival.PandaCoin==0&&store.AdventureMaterials(owner).Festival.BambooCoin==0,"actual earned letters unclaimed before original UI");
        var opened=await MailCommand(active,"mail-open",96,[]);
        Need(AckBody(opened,96).SequenceEqual(new byte[]{1,0,0})&&JsonNode.DeepEquals(earned,Snapshot()),"source ordinary mailbox opening read only");
        var visibleRows=VisibleMailbox(opened,2);Alarm(opened,2);
        Need(visibleRows.Select(v=>v.Item).OrderBy(x=>x).SequenceEqual(new uint[]{490026238,490026239})&&visibleRows.All(v=>v.Count==3),"actual emitted earned Panda and Bamboo attachments only");
        // Invalid index of a visibly own single-attachment letter, not any
        // other account/role or unknown hidden mail. Original stale result.
        ulong wrongId=visibleRows[0].Claim+1;Need(visibleRows.All(v=>v.Claim!=wrongId),"actual nonexistent own visible attachment index");
        var wrong=await MailCommand(active,"wrong-attachment",95,ClaimRequest([wrongId]));
        Need(AckBody(wrong,95).SequenceEqual(ClaimAck([]))&&JsonNode.DeepEquals(earned,Snapshot()),"source wrong attachment zero writes");VisibleMailbox(wrong,2);Alarm(wrong,2);
        var request=ClaimRequest(visibleRows.Select(v=>v.Claim));
        var granted=await MailCommand(active,"actual-claim",95,request);var claimed=Snapshot();
        Need(AckBody(granted,95).SequenceEqual(ClaimAck(visibleRows)),"exact actual source attachment claim ACK");VisibleMailbox(granted,0);Alarm(granted,0);
        Need(granted.Any(f=>Key(f,0,53)&&f.AsSpan(16).SequenceEqual(Packets.CeraWallet53(0))),"source unchanged wallet refresh");
        ClaimDelta(earned,claimed,visibleRows);
        var duplicate=await MailCommand(active,"duplicate-claim",95,request);
        Need(AckBody(duplicate,95).SequenceEqual(ClaimAck([]))&&JsonNode.DeepEquals(claimed,Snapshot())&&!duplicate.Any(f=>Key(f,0,53)),"source duplicate no additional material");VisibleMailbox(duplicate,0);Alarm(duplicate,0);
        await Close(active);stage="relogin";var fresh=await Join();var resumed=Snapshot();
        Need(JsonNode.DeepEquals(claimed,resumed),"source own material and receipt persist on reselect");
        var freshOpen=await MailCommand(fresh,"fresh-open",96,[]);
        Need(AckBody(freshOpen,96).SequenceEqual(new byte[]{1,0,0})&&JsonNode.DeepEquals(claimed,Snapshot()),"source fresh actual mailbox no added claim");VisibleMailbox(freshOpen,0);Alarm(freshOpen,0);
        var freshDuplicate=await MailCommand(fresh,"fresh-duplicate",95,request);
        Need(AckBody(freshDuplicate,95).SequenceEqual(ClaimAck([]))&&JsonNode.DeepEquals(claimed,Snapshot())&&!freshDuplicate.Any(f=>Key(f,0,53)),"source old attachments still cannot recredit");VisibleMailbox(freshDuplicate,0);Alarm(freshDuplicate,0);
        await Close(fresh);Need(cases.Count==9,"exact actual genuine earned prior chain");
        using var outputFile=new FileStream(output,FileMode.CreateNew,FileAccess.Write,FileShare.None);
        JsonSerializer.Serialize(outputFile,new{Schema=1,SourceCommit=Pin,RustCommit=rust,Scope="original-own-earned-panda-bamboo-mail-claim-only",Owner=owner,BeforeAuth=beforeAuth,EntryViews=entryViews,SameActiveRevision=revisionFrames,ActualSourceTcp=true,CurrentRealSourceDay=true,OriginalVisibleRevealOnly=true,ActualLiveMatching=true,GeneratedOwnRoleOnly=true,Cases=cases,Mailbox=new{Opened=opened,Wrong=wrong,Granted=granted,Duplicate=duplicate,FreshOpen=freshOpen,FreshDuplicate=freshDuplicate,Before=earned,After=claimed,Reentry=resumed,VisibleRows=visibleRows.Select(v=>new{v.Claim,v.Mail,v.Item,v.Count}).ToArray()},Complete=true});
        Console.WriteLine("CSHARP_FD72_PANDA_CLAIM_PASS genuine-start=1 visible-pairs=6 earned-mails=2 own-visible-claims=2 panda=3 bamboo=3 receipts=2 wrong=1 duplicate=1 fresh-duplicate=1 zero-wallet-bag=true");
    }
    finally{auth.Stop();stop.Cancel();listener.Stop();await authLoop;await gameLoop;}
}
catch(Exception failure){Console.Error.WriteLine("Source PCLAIM stage: "+stage);Console.Error.WriteLine("Source exception type: "+failure.GetBaseException().GetType().Name);Environment.ExitCode=1;}
