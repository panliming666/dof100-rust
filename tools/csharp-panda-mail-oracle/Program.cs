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

// Fixed original source one genuinely displayed pair and natural timeout.
// Exactly one source-earned unclaimed own mail in a generated private fixture;
// no mail claim, hidden card use, seed/redeal, clock mutation or production.
const string Pin="fd72e69992bcdf9cf46257469944832420df8a28";
const BindingFlags Private=BindingFlags.Instance|BindingFlags.NonPublic;
string stage="preflight";
void Need(bool ok,string label){if(!ok){Console.Error.WriteLine("Source A083 check: "+label);throw new InvalidDataException("Original panda reward mail: "+label);}}
try
{
    Need(args.Length==1&&Environment.Version.Major==10&&Environment.GetEnvironmentVariable("SOURCE_COMMIT")==Pin,"fixed original source");
    string rust=Environment.GetEnvironmentVariable("RUST_COMMIT")??"";
    string owner=Environment.GetEnvironmentVariable("A083_OWNER")??"",password=Environment.GetEnvironmentVariable("A083_PASSWORD")??"",mac=Environment.GetEnvironmentVariable("A083_MAC")??"";
    Need(Regex.IsMatch(rust,"^[a-f0-9]{40}$")&&Regex.IsMatch(owner,"^a083_[a-f0-9]{12}$")&&Regex.IsMatch(password,"^[a-f0-9]{48}$")&&Regex.IsMatch(mac,"^[a-f0-9]{12}$"),"disposable identity");
    var connection=Environment.GetEnvironmentVariable("CN100_MYSQL_CONNECTION")??"";
    var options=new MySqlConnectionStringBuilder(connection);
    Need(options.Server=="127.0.0.1"&&options.Port==33360&&Regex.IsMatch(options.UserID,"^cn100_a083_[a-f0-9]{12}$")&&Regex.IsMatch(options.Database,"^dnf100_a083_panda_source_[0-9]{23}$"),"dedicated private schema");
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
    void Sql(string command){using var q=new MySqlCommand(command,sql);q.ExecuteNonQuery();}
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
        Need(a["Payload"]!["Mails"]!.AsArray().Count==0,"no reward or mail");
    }
    void RewardOnly(JsonNode before,JsonNode after,long earliest,long latest)
    {
        var b=Doc(before)??throw new InvalidDataException("Missing source prior own document");var a=Doc(after)??throw new InvalidDataException("Missing source reward document");
        Need(a["Revision"]!.GetValue<long>()==b["Revision"]!.GetValue<long>()+1,"one source reward document commit");
        var old=b["Payload"]!.DeepClone();var next=a["Payload"]!.DeepClone();
        ulong nextId=old["NextId"]!.GetValue<ulong>();
        Need(next["NextId"]!.GetValue<ulong>()==nextId+1&&old["Mails"]!.AsArray().Count==0&&next["Mails"]!.AsArray().Count==1,"one source mail allocation");
        var mail=next["Mails"]![0]!;long at=mail["CreatedAt"]!.GetValue<long>(),expires=mail["ExpiresAt"]!.GetValue<long>();
        Need(at>=earliest/1000&&at<=latest/1000&&expires>=earliest/1000+30L*86400&&expires<=latest/1000+30L*86400&&expires>=at+30L*86400,"actual source mail creation and expiry");
        var exact=JsonSerializer.SerializeToNode(new{Id=nextId,ToCharId=id,ToAccount=owner,Sender="胖萌熊猫侠",Title="萌萌熊猫对对胖",Body="[萌萌熊猫对对胖]活动奖励已送达， 请注意查收。",Gold=0,Cera=0,Items=new[]{new{RawItem=(string?)null,Transfer=(string?)null,ItemId=490026238,Count=1,Claimed=false}},CreatedAt=at,ExpiresAt=expires,Read=false,Claimed=false,GoldClaimed=false,Saved=false})!;
        Need(JsonNode.DeepEquals(mail,exact),"original exact one unclaimed own Panda coin mail");
        Need(old["Festivals"]!.AsObject().Count==1&&next["Festivals"]!.AsObject().Count==1&&old["Festivals"]![owner] is JsonObject&&next["Festivals"]![owner] is JsonObject,"sole generated source account");
        old["Festivals"]![owner]!.AsObject().Remove("Panda03");next["Festivals"]![owner]!.AsObject().Remove("Panda03");
        next["NextId"]=old["NextId"]!.DeepClone();next["Mails"]=old["Mails"]!.DeepClone();
        Need(JsonNode.DeepEquals(old,next),"only own Panda progress and one mail changed");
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
        if(expected&&action==3)
        {
            var old=Panda(before)!;var round=old["Round"]??throw new InvalidDataException("Original paid mail requires actual live pair");
            Need(old["Score"]!.GetValue<int>()==1&&round["Pairs"]!.GetValue<int>()==1&&!round["CompletedPaid"]!.GetValue<bool>(),"actual one pair not previously delivered");
            var wanted=old.DeepClone();wanted["Round"]=null;wanted["Score"]=1;
            Need(JsonNode.DeepEquals(wanted,panda)&&panda["Spent"]!.GetValue<bool>(),"source final one-pair state");
            RewardOnly(before,after,earliest,latest);
            var alarms=frames.Where(f=>Key(f,0,99)).ToArray();var feedback=frames.Where(f=>Key(f,0,488)).ToArray();
            Need(alarms.Length==1&&alarms[0].AsSpan(16).SequenceEqual(new byte[]{1,0}),"source own unread mail alarm");
            string detail=$"萌萌熊猫对对胖 · 熊猫硬币 ×1 已寄到「{created.Name}」邮箱";
            Need(feedback.Length==2&&feedback[0].AsSpan(16).SequenceEqual(Feedback(2,detail))&&feedback[1].AsSpan(16).SequenceEqual(Feedback(3,detail)),"source own reward receipt only");
            Need(Array.IndexOf(frames,alarms[0])<Array.IndexOf(frames,notices[0])&&Array.IndexOf(frames,feedback[1])<Array.IndexOf(frames,notices[0]),"source committed reward notices precede final view");
        }
        else
        {
            Need(!frames.Any(f=>Key(f,0,99)),label+" no extra mail notice");
            if(expected)
            {
                OnlyPanda(before,after);
                if(action==1)Board(panda,earliest,latest);
                else
                {
                    var old=Panda(before)!;Need(old["Round"]!=null&&old["Score"]!.GetValue<int>()==0&&old["Round"]!["Matched"]!.GetValue<int>()==0,"actual same unplayed board");
                    int at=BitConverter.ToInt32(body,12),other=BitConverter.ToInt32(body,20);
                    var wanted=old.DeepClone();wanted["Score"]=1;wanted["Round"]!["Matched"]=(1<<at)|(1<<other);wanted["Round"]!["Pairs"]=1;
                    wanted["Round"]!["Bonus"]=old["Round"]!["Abilities"]![other]!.GetValue<int>()==3?5000:0;
                    Need(JsonNode.DeepEquals(wanted,panda)&&panda["Round"]!["CompletedPaid"]!.GetValue<bool>()==false,"exact source one pair only");
                }
            }
            else Need(JsonNode.DeepEquals(before,after),label+" zero physical writes");
        }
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
        stage="actual-reveal";var real=System.Diagnostics.Stopwatch.StartNew();await Task.Delay(5800);
        Need(real.ElapsedMilliseconds>=5640&&real.ElapsedMilliseconds<12000&&Day(DateTimeOffset.UtcNow)==day,"actual source reveal elapsed");
        var visible=Enumerable.Range(0,12).Select(i=>BitConverter.ToInt32(reveal,14+i*12)).ToArray();
        Need(visible.Length==12&&visible.Distinct().Count()==6&&visible.GroupBy(x=>x).All(g=>g.Count()==2),"actually emitted original reveal");
        int first=0,match=Array.FindIndex(visible,1,x=>x==visible[first]);Need(match>0,"original visible pair");
        var chosen=OneVisiblePair(reveal,first,match);await Observe(active,"one-pair",chosen,true,2);
        // The original displayed pair's ability is never consulted to
        // select the pair. After the actual match, account for actual
        // visible ability3 and verified resulting source time bonus only.
        int ability=BitConverter.ToInt32(reveal,18+12*match),bonus=ability==3?5000:0;
        var paired=Panda(Snapshot())??throw new InvalidDataException("Missing current source pair");
        Need(paired["Round"]!["Bonus"]!.GetValue<int>()==bonus&&paired["Round"]!["Pairs"]!.GetValue<int>()==1,"actual source displayed ability time bonus");
        stage="actual-timeout";long target=12L*440+360+30000+bonus;long remaining=target+360-real.ElapsedMilliseconds;
        if(remaining>0)await Task.Delay(TimeSpan.FromMilliseconds(remaining));
        Need(real.ElapsedMilliseconds>=target&&real.ElapsedMilliseconds<55000&&Day(DateTimeOffset.UtcNow)==day,"actual full source timeout including actual bonus");
        var finish=new byte[12];BitConverter.GetBytes((uint)Event).CopyTo(finish,0);BitConverter.GetBytes(3).CopyTo(finish,4);BitConverter.GetBytes(3).CopyTo(finish,8);
        stage="reward-rollback";
        Sql("CREATE TRIGGER a083_reward_fault AFTER UPDATE ON cn100_documents FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='isolated own Panda mail rollback'");
        try{await Observe(active,"reward-rollback",finish,false,3);}
        finally{Sql("DROP TRIGGER a083_reward_fault");}
        await Observe(active,"reward-completion",finish,true,3);
        await Observe(active,"duplicate-completion",finish,false,3);
        var ended=Snapshot();Need(Panda(ended)!["Day"]!.GetValue<int>()==day&&Day(DateTimeOffset.UtcNow)==day,"same actual source day");await Close(active);
        stage="relogin";var fresh=await Join();var resumed=Snapshot();
        Need(JsonNode.DeepEquals(ended,resumed),"source paid mail and completed round unchanged on reselect");
        await Observe(fresh,"fresh-repeat",finish,false,3);await Close(fresh);
        Need(cases.Count==6,"exact source action evidence");
        using var outputFile=new FileStream(output,FileMode.CreateNew,FileAccess.Write,FileShare.None);
        JsonSerializer.Serialize(outputFile,new{Schema=1,SourceCommit=Pin,RustCommit=rust,Scope="original-own-panda-one-earned-unclaimed-mail-only",ActualSourceTcp=true,CurrentRealSourceDay=true,OriginalVisibleRevealOnly=true,ActualFullElapsedTimeout=true,GeneratedOwnRoleOnly=true,Cases=cases,Reentry=resumed,Complete=true});
        Console.WriteLine("CSHARP_FD72_PANDA_MAIL_PASS actual-start=1 visible-pair=1 natural-timeout=1 rollback=1 own-mail=1 coin=1 unclaimed=true duplicate=1 fresh-repeat=1 zero-wallet-bag=true");
    }
    finally{auth.Stop();stop.Cancel();listener.Stop();await authLoop;await gameLoop;}
}
catch(Exception failure){Console.Error.WriteLine("Source A083 stage: "+stage);Console.Error.WriteLine("Source exception type: "+failure.GetBaseException().GetType().Name);Environment.ExitCode=1;}
