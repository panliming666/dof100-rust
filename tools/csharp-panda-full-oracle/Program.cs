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

// Fixed original source full six-pair path in one genuine visible board.
// Only original client reveal information, real source timing and one generated
// local owner; exact two source mails, unclaimed, no seed/redeal/clock override.
const string Pin="fd72e69992bcdf9cf46257469944832420df8a28";
const BindingFlags Private=BindingFlags.Instance|BindingFlags.NonPublic;
string stage="preflight";
void Need(bool ok,string label){if(!ok){Console.Error.WriteLine("Source A082A083 check: "+label);throw new InvalidDataException("Original panda full completion: "+label);}}
try
{
    Need(args.Length==1&&Environment.Version.Major==10&&Environment.GetEnvironmentVariable("SOURCE_COMMIT")==Pin,"fixed original source");
    string rust=Environment.GetEnvironmentVariable("RUST_COMMIT")??"";
    string owner=Environment.GetEnvironmentVariable("A082A083_OWNER")??"",password=Environment.GetEnvironmentVariable("A082A083_PASSWORD")??"",mac=Environment.GetEnvironmentVariable("A082A083_MAC")??"";
    Need(Regex.IsMatch(rust,"^[a-f0-9]{40}$")&&Regex.IsMatch(owner,"^a082a083_[a-f0-9]{12}$")&&Regex.IsMatch(password,"^[a-f0-9]{48}$")&&Regex.IsMatch(mac,"^[a-f0-9]{12}$"),"disposable identity");
    var connection=Environment.GetEnvironmentVariable("CN100_MYSQL_CONNECTION")??"";
    var options=new MySqlConnectionStringBuilder(connection);
    Need(options.Server=="127.0.0.1"&&options.Port==33360&&Regex.IsMatch(options.UserID,"^cn100_a082a083_[a-f0-9]{12}$")&&Regex.IsMatch(options.Database,"^dnf100_a082a083_panda_source_[0-9]{23}$"),"dedicated private schema");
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
        var ready=await TownBarrier(stream,1715,new byte[16]);Need(ready.Any(f=>Key(f,1,1715)&&f.AsSpan(16).SequenceEqual(new byte[]{1,0,0,0,0})),"actual source live heartbeat");Owner();return client;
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
        await Observe(active,"finish",finish,true,3);await Observe(active,"duplicate-finish",finish,false,3);
        var ended=Snapshot();Need(Panda(ended)!["Day"]!.GetValue<int>()==day&&Day(DateTimeOffset.UtcNow)==day,"same actual source day");await Close(active);
        stage="relogin";var fresh=await Join();var resumed=Snapshot();
        Need(JsonNode.DeepEquals(ended,resumed),"source two paid mails and completed round unchanged on reselect");
        await Observe(fresh,"fresh-repeat",finish,false,3);await Close(fresh);
        Need(cases.Count==11,"exact source action evidence");
        using var outputFile=new FileStream(output,FileMode.CreateNew,FileAccess.Write,FileShare.None);
        JsonSerializer.Serialize(outputFile,new{Schema=1,SourceCommit=Pin,RustCommit=rust,Scope="original-own-panda-six-visible-pairs-paid-once",ActualSourceTcp=true,CurrentRealSourceDay=true,OriginalVisibleRevealOnly=true,ActualLiveMatching=true,GeneratedOwnRoleOnly=true,Cases=cases,Reentry=resumed,Complete=true});
        Console.WriteLine("CSHARP_FD72_PANDA_FULL_PASS actual-start=1 visible-pairs=6 completed-paid=1 own-mails=2 panda-coins=3 bamboo-coins=3 unclaimed=true duplicate-final=1 finish=1 duplicate-finish=1 fresh-repeat=1 zero-wallet-bag=true");
    }
    finally{Sql("DROP TRIGGER a082a083_reward_fault");}
        await Observe(active,"reward-completion",finish,true,3);
        await Observe(active,"duplicate-completion",finish,false,3);
        var ended=Snapshot();Need(Panda(ended)!["Day"]!.GetValue<int>()==day&&Day(DateTimeOffset.UtcNow)==day,"same actual source day");await Close(active);
        stage="relogin";var fresh=await Join();var resumed=Snapshot();
        Need(JsonNode.DeepEquals(ended,resumed),"source paid mail and completed round unchanged on reselect");
        await Observe(fresh,"fresh-repeat",finish,false,3);await Close(fresh);
        Need(cases.Count==6,"exact source action evidence");
        using var outputFile=new FileStream(output,FileMode.CreateNew,FileAccess.Write,FileShare.None);
        JsonSerializer.Serialize(outputFile,new{Schema=1,SourceCommit=Pin,RustCommit=rust,Scope="original-own-panda-one-earned-unclaimed-mail-only",ActualSourceTcp=true,CurrentRealSourceDay=true,OriginalVisibleRevealOnly=true,ActualFullElapsedTimeout=true,GeneratedOwnRoleOnly=true,Cases=cases,Reentry=resumed,Complete=true});
        Console.WriteLine("CSHARP_FD72_PANDA_FULL_PASS actual-start=1 visible-pair=1 natural-timeout=1 rollback=1 own-mail=1 coin=1 unclaimed=true duplicate=1 fresh-repeat=1 zero-wallet-bag=true");
    }
    finally{auth.Stop();stop.Cancel();listener.Stop();await authLoop;await gameLoop;}
}
catch(Exception failure){Console.Error.WriteLine("Source A082A083 stage: "+stage);Console.Error.WriteLine("Source exception type: "+failure.GetBaseException().GetType().Name);Environment.ExitCode=1;}
