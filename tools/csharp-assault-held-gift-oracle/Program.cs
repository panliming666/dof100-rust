using FreshRoot;
using MySqlConnector;
using System.Collections.Concurrent;
using System.Reflection;
using System.Security.Cryptography;
using System.Buffers.Binary;
using System.Net;
using System.Net.Sockets;
using System.Text;
using System.Text.Json;
using System.Text.Json.Nodes;
using System.Text.RegularExpressions;

// Original source only: generated own ordinary non-Assault role, real source
// daily gift claim -> actual visible own mailbox attachment -> real held box.
// Direct-use and closed-gift refusal; only proper active source C160 may open.
// Actual source potion result if admitted, but no potion effect or other account.
Encoding.RegisterProvider(CodePagesEncodingProvider.Instance);
const BindingFlags Private=BindingFlags.Instance|BindingFlags.NonPublic;
const string Pin="fd72e69992bcdf9cf46257469944832420df8a28";
void Need(bool ok,string stage){if(!ok)throw new InvalidOperationException("Original Assault held gift routing invariant: "+stage);}
Need(args.Length==1&&Environment.GetEnvironmentVariable("SOURCE_COMMIT")==Pin,"exact source/private directory");
Need(Regex.IsMatch(Environment.GetEnvironmentVariable("RUST_COMMIT")??"","^[0-9a-f]{40}$"),"exact native reference");
string Env(string key)=>Environment.GetEnvironmentVariable(key)??throw new InvalidOperationException("Generated fixture required");
string connection=Env("CN100_MYSQL_CONNECTION"),dbUser=Env("RUST_AUTH_TEST_USER");
var options=new MySqlConnectionStringBuilder(connection);
Need(Regex.IsMatch(dbUser,"^audit_[0-9a-f]{12}$")&&options.Server=="127.0.0.1"&&options.Port==33360&&options.UserID==dbUser&&Regex.IsMatch(options.Database,"^dnf100_assault_held_gift_source_[0-9]+$"),"isolated original MySQL");
var owner=Env("CN100_TEST_GAME_OWNER");var password=Env("CN100_TEST_GAME_PASSWORD");var mac=Env("CN100_TEST_GAME_MAC");
Need(Regex.IsMatch(owner,"^fixture_[0-9a-f]{12}$")&&Regex.IsMatch(password,"^[0-9a-f]{48}$")&&Regex.IsMatch(mac,"^[0-9a-f]{12}$"),"generated original owner");
var dir=Path.GetFullPath(args[0]);
Need(Directory.Exists(dir)&&Path.GetFileName(dir).StartsWith("assault-held-gift-")&&!Directory.Exists(Path.Combine(dir,"world")),"private new fixture directory");
// Optional future same-run source comparison artifact: no packet body,
// owner/role identifier, account authentication or physical row is exported.
string? sourceReceipt=Environment.GetEnvironmentVariable("A026_SOURCE_MAIL_RECEIPT");
var sourceMailCases=new List<object>();
if(sourceReceipt!=null){
    if(!OperatingSystem.IsLinux())throw new InvalidOperationException("Private source receipt requires Linux");
    string receiptRoot=Path.GetFullPath(Env("RUNNER_TEMP"));
    string expected=Path.Combine(dir,"assault-attachment-source.json");
    Need(Path.IsPathFullyQualified(sourceReceipt)&&Path.IsPathFullyQualified(Env("RUNNER_TEMP"))&&
        Directory.Exists(receiptRoot)&&new DirectoryInfo(receiptRoot).LinkTarget==null&&
        Path.GetFullPath(sourceReceipt)==expected&&Path.GetDirectoryName(dir)==receiptRoot&&
        Regex.IsMatch(Path.GetFileName(dir),"^assault-held-gift-[A-Za-z0-9]{6}$")&&
        new DirectoryInfo(dir).LinkTarget==null&&!File.Exists(expected)&&!Directory.Exists(expected),
        "exact private generated source mail receipt destination");
    var privateMode=File.GetUnixFileMode(dir);
    Need((privateMode&(UnixFileMode.GroupRead|UnixFileMode.GroupWrite|UnixFileMode.GroupExecute|
        UnixFileMode.OtherRead|UnixFileMode.OtherWrite|UnixFileMode.OtherExecute))==0,
        "private generated source mail receipt directory");
}

var config=new AppConfig();CharStore.InitializeMySql(config);
var log=new FileLog(Path.Combine(dir,"log"));var store=new CharStore(config,log,Path.Combine(dir,"world"));
Need(store.Counts()==(0,0)&&store.CreateAccount(owner,password),"fresh original account");
byte grow=CharStore.NormalizeCareer(2,1);
Need(grow==1&&SkillBranches.HasBranch(2,grow),"ordinary original creation branch");
var role=store.CreateCharacter(owner,"合金道具见证",2,0,grow)??throw new InvalidOperationException("Original ordinary creation denied");
Need(role.AccountId==owner&&role.Job==2&&role.Level==1&&role.Slot==0&&CharStore.GetGrowType(role)==grow,"real original ordinary newborn");
Need(GiftCatalog.Contains(490024725),"original fixed daily gift catalog");
using var sql=new MySqlConnection(connection);sql.Open();
string Scalar(string command){using var q=new MySqlCommand(command,sql);return Convert.ToString(q.ExecuteScalar())!;}
string[] Rows(string command){using var q=new MySqlCommand(command,sql);using var r=q.ExecuteReader();var rows=new List<string>();while(r.Read())rows.Add(r.GetString(0));return rows.ToArray();}
JsonNode Capture(){
    object[] rawDocs;using(var q=new MySqlCommand("SELECT document_key,revision,payload FROM cn100_documents ORDER BY document_key",sql))using(var r=q.ExecuteReader()){var result=new List<object>();while(r.Read())result.Add(new{Key=r.GetString(0),Revision=r.GetInt64(1),Raw=r.GetString(2)});rawDocs=result.ToArray();}
    return JsonSerializer.SerializeToNode(new{Revision=long.Parse(Scalar("SELECT revision FROM cn100_world WHERE singleton=1")),Globals=Scalar("SELECT globals_json FROM cn100_world WHERE singleton=1"),Accounts=Rows("SELECT snapshot_json FROM cn100_accounts ORDER BY ordinal_value,account_id"),Characters=Rows("SELECT snapshot_json FROM cn100_characters ORDER BY ordinal_value,character_id"),Documents=rawDocs})!;
}

var pending=new AuthPending();var authHost=new AuthHttpHost(store,log,pending);using var stop=new CancellationTokenSource();var authLoop=authHost.RunAsync(stop.Token);
var listener=new TcpListener(IPAddress.Loopback,0);listener.Start();
var game=new GameServer(config,store,log,pending);
var initial=game.Activities.Read();
const ushort Event=320;
Need(!initial.MasterEnabled&&!initial.Events.Single(e=>e.Id==Event).Enabled&&!game.Activities.VisibleEventIds().Contains(Event),"original factory activity closed");
Need(role.Job==2&&CharStore.GetGrowType(role)==1,"original ordinary role display, no potion qualification");
var gameLoop=game.RunAsync(listener,stop.Token);
var online=(ConcurrentDictionary<int,GameSession>)typeof(GameServer).GetField("_online",Private)!.GetValue(game)!;
static ushort Op(byte[] f)=>BinaryPrimitives.ReadUInt16LittleEndian(f.AsSpan(1));
static bool Key(byte[] f,byte c,ushort op)=>f[0]==c&&Op(f)==op;
void Same(JsonNode before,JsonNode after)=>Need(JsonNode.DeepEquals(before,after),"read-only panel durable state");
GameSession Current(CharRow selected){
    Need(online.Count==1&&online.TryGetValue(selected.Id,out _),"only one original generated online own role");
    var actor=online[selected.Id];
    Need(actor.Account==owner&&actor.Selected?.Id==selected.Id&&actor.Authed&&actor.Phase=="Town"&&actor.Town==38&&actor.Area==1&&actor.IsLoopback,"actual current same owner in source Seria room");
    return actor;
}
async Task<Peer> Connect(){var peer=new Peer();await peer.Client.ConnectAsync((IPEndPoint)listener.LocalEndpoint);using var timeout=new CancellationTokenSource(TimeSpan.FromSeconds(20));if(!Key(await peer.Read(timeout.Token),1,1))throw new InvalidOperationException("Original connection greeting required");return peer;}
async Task<Peer> Authenticate(string label){
    Console.WriteLine("CSHARP_ASSAULT_HELD_GIFT_STAGE:"+label);
    byte[] body=JsonSerializer.SerializeToUtf8Bytes(new{account=owner,password,mac});byte[] reply;
    using(var http=new TcpClient()){
        await http.ConnectAsync(IPAddress.Loopback,AuthHttpHost.Port);using var wire=http.GetStream();using var timeout=new CancellationTokenSource(TimeSpan.FromSeconds(20));await wire.WriteAsync(Encoding.ASCII.GetBytes($"POST /auth/login HTTP/1.1\r\nHost: localhost\r\nContent-Length: {body.Length}\r\nConnection: close\r\n\r\n"),timeout.Token);await wire.WriteAsync(body,timeout.Token);using var memory=new MemoryStream();await wire.CopyToAsync(memory,timeout.Token);reply=memory.ToArray();if(!Encoding.ASCII.GetString(reply).StartsWith("HTTP/1.1 200 "))throw new InvalidOperationException("Original password authenticated login required");
    }
    var peer=await Connect();using var token=new CancellationTokenSource(TimeSpan.FromSeconds(20));await peer.Send(585,new byte[8].Concat(Encoding.ASCII.GetBytes(mac)).ToArray(),token.Token);
    var mid=new List<byte>();Wire.PutU32(mid,(uint)owner.Length);mid.AddRange(Encoding.ASCII.GetBytes(owner));mid.Add(0);Wire.PutU32(mid,0);mid.Add(0);Wire.PutU32(mid,0);Wire.PutU32(mid,512);mid.AddRange(new byte[512+12+2]);
    var login=await peer.Exchange(1,mid.ToArray());if(!login.Any(f=>Key(f,1,1)&&f[16]==1))throw new InvalidOperationException("Original authenticated own C1 required");
    var roster=await peer.Exchange(8,[]);if(!roster.Any(f=>Key(f,0,2)))throw new InvalidOperationException("Original authenticated own roster required");
    return peer;
}



int DayNow()=>DateOnly.FromDateTime(DateTimeOffset.UtcNow.ToOffset(TimeSpan.FromHours(8)).DateTime.AddHours(-6)).DayNumber;
JsonNode? OwnReceipt(){
    byte[]? raw=store.ReadNativeDocument("auction-mailbox");
    return raw==null?null:JsonNode.Parse(raw)?["AssaultGiftDays"]?[owner]?.DeepClone();
}
byte[] Body(byte[] frame){
    Need(frame[15] is 0 or 1,"original frame encoding");
    return frame[15]==1?Wire.ZlibDecompress(frame[16..]):frame[16..];
}
async Task SelectReady(Peer peer,CharRow selected,bool enabled){
    Console.WriteLine("CSHARP_ASSAULT_HELD_GIFT_STAGE:"+(selected.Id==role.Id?"first-entry":"second-entry"));
    Need(game.Activities.VisibleEventIds().Contains(Event)==enabled,"actual source visibility at login");
    byte[] slot=new byte[2];BinaryPrimitives.WriteUInt16LittleEndian(slot,(ushort)selected.Slot);
    var selection=await peer.Exchange(4,slot);
    Need(selection.Any(f=>Key(f,1,4)&&f[16]==1)&&selection.Any(f=>Key(f,0,1)),"actual original selection");
    var actor=Current(selected);
    Need(actor.EntryQuestSyncPending&&!actor.ChannelReconnect&&!actor.ChannelEntryAreaPending,"ordinary Town before ready");
    var ready=await peer.Exchange(1715,new byte[16]);actor=Current(selected);
    Need(actor.BackpackInitSent&&!actor.EntryQuestSyncPending,"real ordinary Town ready");
    var shown=selection.Concat(ready).Where(f=>Key(f,0,1340)).ToArray();
    if(enabled)Need(shown.Length>0&&shown.All(f=>Body(f).SequenceEqual(new byte[]{1})),"actual other own role sees already-claimed account status");
    else Need(shown.Length==0,"closed gift status absent");
}
void Configure(bool open,CharRow selected){
    Console.WriteLine("CSHARP_ASSAULT_HELD_GIFT_STAGE:"+(open?"operator-enable":"operator-close"));
    var actor=Current(selected);Need(actor.BackpackInitSent&&!actor.EntryQuestSyncPending,"actual existing ready owner before config");
    var before=Capture();var prior=game.Activities.Read();var gift=prior.Events.Single(e=>e.Id==Event);
    var changes=open?prior.Events.Select(e=>e with{Enabled=e.Id==Event}).ToArray():initial.Events;
    var next=game.Activities.Update(prior.Revision,open,changes);
    var actual=next.Events.Single(e=>e.Id==Event);
    Need(next.Revision==prior.Revision+1&&next.MasterEnabled==open&&actual.Enabled==open&&actual.StartUtc==gift.StartUtc&&actual.EndUtc==gift.EndUtc,"actual original operator update");
    if(open)Need(next.Events.Where(e=>e.Enabled).All(e=>e.Id==Event),"only original 320 enabled");
    Need(game.Activities.VisibleEventIds().Contains(Event)==open&&game.Activities.Enabled(Event)==open,"actual source visibility and enabled gate");
    Same(before,Capture());
}
void Reply(byte[][] frames,ushort opcode,bool success,int? status){
    var ack=frames.Where(f=>Key(f,1,opcode)).ToArray();
    byte[] expected;
    if(opcode==1405)expected=success?[1]:[0,20,0];
    else{
        Need(opcode==680&&!success,"older request only tested refusal after account receipt");
        expected=new byte[7];BinaryPrimitives.WriteUInt16LittleEndian(expected.AsSpan(1),19);BinaryPrimitives.WriteUInt32LittleEndian(expected.AsSpan(3),Event);
    }
    Need(ack.Length==1&&Body(ack[0]).SequenceEqual(expected),"exact original request ACK");
    var panel=frames.Where(f=>Key(f,0,1340)).ToArray();
    Need(panel.Length==(status.HasValue?1:0),"exact original status count");
    if(status.HasValue)Need(Body(panel[0]).SequenceEqual(new byte[]{(byte)status.Value}),"exact durable own account status");
    Need(!frames.Any(f=>Key(f,0,14)||Key(f,0,53)),"no inventory or wallet credit");
}
JsonNode? Auction(JsonNode image){
    var records=image["Documents"]!.AsArray().Where(v=>v!["Key"]!.GetValue<string>()=="auction-mailbox").ToArray();
    Need(records.Length<=1,"one source auction mailbox");
    return records.Length==0?null:JsonNode.Parse(records[0]!["Raw"]!.GetValue<string>());
}
long Number(JsonNode value,string name)=>value[name]!.GetValue<long>();
JsonNode SourceDefault()=>JsonSerializer.SerializeToNode(Activator.CreateInstance(typeof(GameServer).GetNestedType("AuctionState",BindingFlags.NonPublic)!,nonPublic:true)!)!;
void SamePhysical(JsonNode a,JsonNode b){
    foreach(string k in new[]{"Revision","Globals","Accounts","Characters"})Same(a[k]!,b[k]!);
    JsonArray Other(JsonNode image)=>new(image["Documents"]!.AsArray().Where(v=>v!["Key"]!.GetValue<string>()!="auction-mailbox").Select(v=>v!.DeepClone()).ToArray());
    Same(Other(a),Other(b));
}
void FirstMail(JsonNode image,DateTimeOffset start,DateTimeOffset end,int day){
    var auction=Auction(image)!;
    var days=auction["AssaultGiftDays"]!.AsObject();
    Need(days.Count==1&&days[owner]!.GetValue<int>()==day,"exact own account daily receipt");
    var mails=auction["Mails"]!.AsArray();Need(mails.Count==1,"one actual source unclaimed own mail");
    var m=mails[0]!;
    Need(m["ToAccount"]!.GetValue<string>()==owner&&Number(m,"ToCharId")==role.Id&&
        m["Sender"]!.GetValue<string>()=="AT-SO步行者"&&m["Title"]!.GetValue<string>()=="合金战士初上阵"&&
        m["Body"]!.GetValue<string>()=="合金战士初上阵活动奖励已送达， 请注意查收。"&&
        Number(m,"Gold")==0&&Number(m,"Cera")==0&&!m["Read"]!.GetValue<bool>()&&!m["Claimed"]!.GetValue<bool>()&&!m["GoldClaimed"]!.GetValue<bool>()&&!m["Saved"]!.GetValue<bool>(),"actual first role only original mail");
    long created=Number(m,"CreatedAt"),expiryBase=Number(m,"ExpiresAt")-30*86400;
    Need(created>=start.ToUnixTimeSeconds()&&created<=end.ToUnixTimeSeconds()&&expiryBase>=created&&expiryBase<=end.ToUnixTimeSeconds(),"original real mail time and expiry");
    Need(m["Items"]!.AsArray().Count==1&&Number(m["Items"]![0]!,"ItemId")==490024725&&Number(m["Items"]![0]!,"Count")==1&&
        !m["Items"]![0]!["Claimed"]!.GetValue<bool>(),"one exact original gift box, not opened");
}
void ExactClaim(JsonNode before,JsonNode after,int day,DateTimeOffset start,DateTimeOffset end){
    SamePhysical(before,after);FirstMail(after,start,end,day);
    var original=Auction(before)??SourceDefault(); // passive source constructor only, never persisted by test
    var expected=original.DeepClone();var actual=Auction(after)!;
    Need(original["AssaultGiftDays"]!.AsObject().Count==0&&original["Mails"]!.AsArray().Count==0,"fresh source daily receipt and mailbox");
    long next=Number(original,"NextId");Need(Number(actual,"NextId")==next+1&&Number(actual["Mails"]![0]!,"Id")==next,"exact one source mail allocation");
    expected["NextId"]=actual["NextId"]!.DeepClone();expected["AssaultGiftDays"]![owner]=day;
    expected["Mails"]=actual["Mails"]!.DeepClone();Same(expected,actual);
    long? DocRev(JsonNode image)=>image["Documents"]!.AsArray().FirstOrDefault(v=>v!["Key"]!.GetValue<string>()=="auction-mailbox")?["Revision"]?.GetValue<long>();
    Need(DocRev(after)==(DocRev(before)??0)+1,"one original durable claim document commit");
}
async Task Exit(Peer peer,CharRow selected){
    using var token=new CancellationTokenSource(TimeSpan.FromSeconds(20));
    await peer.Send(3,[0],token.Token);var ack=await peer.Read(token.Token);
    Need(Key(ack,1,3)&&ack.AsSpan(16).SequenceEqual(new byte[]{1,0,0,0,0}),"normal original exit");
    byte[] one=new byte[1];Need(await peer.Client.GetStream().ReadAsync(one,token.Token)==0,"normal socket closed");
    long retirement=Environment.TickCount64;
    while(online.ContainsKey(selected.Id)&&Environment.TickCount64-retirement<5000)await Task.Delay(20);
    Need(online.Count==0,"normal owner retired");
}
byte[] AckBody(byte[][] frames,ushort op){
    var rows=frames.Where(f=>Key(f,1,op)).ToArray();
    Need(rows.Length==1,"one actual source request ACK");
    return Body(rows[0]);
}
(ulong Claim,ulong Mail) VisibleBox(byte[][] frames){
    var frame=frames.Single(f=>Key(f,0,97));using var stream=new MemoryStream(Body(frame));using var reader=new BinaryReader(stream);
    Need(reader.ReadByte()==1&&reader.ReadByte()==0,"one actual visible own attachment");
    ulong claim=reader.ReadUInt64();Need(reader.ReadUInt32()==0,"ordinary source mailbox item");
    int length=reader.ReadInt32();Need(length is >=0 and <=29,"bounded actual visible sender");
    string sender=Encoding.GetEncoding(54936).GetString(reader.ReadBytes(length));
    Need(sender=="AT-SO步行者"&&reader.ReadUInt32()==0&&reader.ReadUInt32()==490024725,"actual earned original gift visible");
    var summary=reader.ReadBytes(16);var row=reader.ReadBytes(153);
    Need(summary.Length==16&&row.Length==153&&BitConverter.ToUInt32(row,2)==490024725&&BitConverter.ToUInt32(row,6)==1&&reader.ReadUInt32()>0,"actual original fresh box attachment");
    ulong mail=reader.ReadUInt64();Need(mail>0&&claim==mail*1000+1&&reader.ReadByte()==0,"actual visible attachment claim id");
    return (claim,mail);
}
byte[] MailRequest(ulong claim)=>[..BitConverter.GetBytes(1u),..BitConverter.GetBytes(claim)];
byte[] MailAck(ulong claim,ulong mail)=>[1,..BitConverter.GetBytes(1u),..BitConverter.GetBytes(mail),..BitConverter.GetBytes(claim),0,0,0,0];

// Fixed-source exact frame evidence for the same already tested original
// mail path. No new route, C160 action, eligibility, or physical fixture.
// Only actual validated timestamps and the actual current own display-name
// prefix are normalized; all remaining decoded bytes are hashed unchanged.
string Sha(byte[] bytes)=>Convert.ToHexString(SHA256.HashData(bytes)).ToLowerInvariant();
byte[] MailViewDigestBody(byte[] body,JsonNode mail,bool claimed,long started,long ended){
    var normalized=body.ToArray();
    using var stream=new MemoryStream(body,false);using var reader=new BinaryReader(stream);
    string ReadDStr(int max){
        int len=reader.ReadInt32();Need(len>=0&&len<=max,"bounded source mail view string");
        var bytes=reader.ReadBytes(len);Need(bytes.Length==len,"complete source mail view string");
        return Encoding.GetEncoding(54936).GetString(bytes);
    }
    ulong mailId=checked((ulong)Number(mail,"Id"));
    Need(mailId==1&&started<=ended&&Number(mail,"CreatedAt")<=ended&&
        Number(mail,"ExpiresAt")>ended,"actual own first unexpired source mail");
    Need(reader.ReadByte()==(claimed?0:1)&&reader.ReadByte()==0,"exact source visible or consumed summary");
    if(!claimed){
        Need(reader.ReadUInt64()==mailId*1000+1&&reader.ReadUInt32()==0&&
            ReadDStr(29)==mail["Sender"]!.GetValue<string>()&&
            reader.ReadUInt32()==0&&reader.ReadUInt32()==490024725,"exact source visible summary identity");
        var summary=reader.ReadBytes(16);var item=reader.ReadBytes(153);
        Need(summary.Length==16&&item.Length==153&&BitConverter.ToUInt32(item,2)==490024725&&
            BitConverter.ToUInt32(item,6)==1,"exact source earned visible row");
        int remainingOffset=checked((int)stream.Position);
        uint remaining=reader.ReadUInt32();
        long expires=Number(mail,"ExpiresAt");
        Need(remaining>0&&remaining>=expires-ended&&remaining<=expires-started,
            "actual source remaining time within exchange");
        normalized.AsSpan(remainingOffset,4).Clear();
        Need(reader.ReadUInt64()==mailId&&reader.ReadByte()==0,"exact visible own mail identifier");
    }
    Need(reader.ReadUInt16()==0&&reader.ReadUInt16()==1&&reader.ReadUInt64()==mailId&&
        reader.ReadUInt32()==0&&ReadDStr(29)==mail["Sender"]!.GetValue<string>()&&
        ReadDStr(511)==mail["Body"]!.GetValue<string>(),"exact own source mail header and body");
    int createdOffset=checked((int)stream.Position);
    Need(reader.ReadUInt32()==Number(mail,"CreatedAt")&&
        reader.ReadUInt16()==(claimed?2:1)&&reader.ReadByte()==0&&stream.Position==stream.Length,
        "exact source stored timestamp and read flag");
    normalized.AsSpan(createdOffset,4).Clear();
    return normalized;
}
byte[] FeedbackDigestBody(byte[] body,CharRow current,bool received,int kind,int slot){
    Need(body.Length>=5&&body[0]==kind,"exact source mail feedback kind");
    int len=BinaryPrimitives.ReadInt32LittleEndian(body.AsSpan(1));
    Need(len>0&&len<=1000&&len==body.Length-5,"complete bounded source mail feedback");
    var encoding=Encoding.GetEncoding(54936);
    string text=encoding.GetString(body.AsSpan(5));
    Need(encoding.GetBytes(text).SequenceEqual(body.AsSpan(5).ToArray()),"canonical source mail feedback encoding");
    if(received){
        string prefix=$"邮箱 · {current.Name} · ";
        string tab=slot is >=3 and <=8?"快捷栏":"消耗品栏";
        Need((slot is >=3 and <=8||slot is >=65 and <=120)&&
            text.StartsWith(prefix,StringComparison.Ordinal)&&
            text.EndsWith($" ×1 已放入{tab}",StringComparison.Ordinal)&&text.Length>prefix.Length,
            "actual own source bag receipt detail");
        // Remove only the independently known actual current own display
        // name, not the source label, count or actual target tab.
        text="邮箱 · <own> · "+text[prefix.Length..];
    }else{
        Need(text=="邮箱 · 本次成功 0 项。1 项已无可取内容，列表已刷新。","exact source stale feedback");
    }
    byte[] canonicalText=encoding.GetBytes(text);
    return [(byte)kind,..BitConverter.GetBytes(canonicalText.Length),..canonicalText];
}
void CaptureMailCase(string label,byte[][] frames,JsonNode mail,CharRow current,long started,long ended,int slot=0){
    if(sourceReceipt==null)return;
    bool isOpen=label=="visible",received=label=="claim",claimed=received||label=="repeat";
    Need(isOpen||received||label=="wrong"||label=="repeat","fixed source mail receipt case");
    (byte Class,ushort Opcode)[] expected=isOpen?[(1,96),(0,97),(0,99)]:
        received?[(1,95),(0,97),(0,99),(0,13),(0,13),(0,13),(0,13),(0,53),(0,488),(0,488)]:
        [(1,95),(0,97),(0,99),(0,488),(0,488)];
    Need(frames.Length==expected.Length&&frames.Select(f=>(f[0],Op(f))).SequenceEqual(expected),
        "exact original mail response sequence");
    var row=Current(current).Selected!;
    Need(row.Id==current.Id&&row.AccountId==owner,"actual current own source mail reply");
    var records=new List<object>();
    byte[]? firstFeedback=null;
    for(int i=0;i<frames.Length;i++){
        var frame=frames[i];Need(frame.Length is >=16 and <=262144,"bounded actual source mail frame");
        byte[] body=Body(frame);Need(body.Length is >0 and <=131072,"bounded decoded source mail frame");
        byte[] canonical=body;
        string normalization="none";
        if(i==0){
            byte[] ack=isOpen?[1,0,0]:received?MailAck(1001,1):[1,0,0,0,0];
            Need(body.SequenceEqual(ack),"exact source mail receipt ACK");
        }else if(i==1){
            canonical=MailViewDigestBody(body,mail,claimed,started,ended);
            normalization=claimed?"source-created":"source-created-remaining";
        }else if(i==2){
            Need(body.SequenceEqual(new byte[]{(byte)(claimed?0:1),0}),"actual own source unread count");
        }else if(received&&i==3){
            Need(body.SequenceEqual(Packets.ItemMain13Town(
                (uint)Math.Max(0,CharStore.GetGold(row)),CharStore.GetInventory(row),
                CharStore.GetExpansionExtraSlots(row),CharStore.GetUnsealed(row),CharStore.GetDurability(row))),
                "actual source main bag projection after own claim");
        }else if(received&&i is >=4 and <=6){
            Need(body.SequenceEqual(new byte[]{(byte)(i==4?47:i==5?48:38),0,0}),
                "actual source empty dedicated inventories");
        }else if(received&&i==7){
            Need(body.SequenceEqual(Packets.CeraWallet53(CharStore.GetCera(row))),
                "actual source unchanged wallet projection");
        }else{
            int kind=i==frames.Length-2?2:3;
            canonical=FeedbackDigestBody(body,row,received,kind,slot);
            normalization=received?"actual-own-display-name":"none";
            if(kind==2)firstFeedback=canonical;
            else Need(firstFeedback!=null&&firstFeedback.AsSpan(1).SequenceEqual(canonical.AsSpan(1)),
                "exact source detail and short text pair");
        }
        records.Add(new{Index=i,Class=expected[i].Class,Opcode=expected[i].Opcode,
            Compressed=frame[15]==1,DecodedLength=body.Length,CanonicalLength=canonical.Length,
            Normalization=normalization,BodySha256=Sha(canonical)});
    }
    sourceMailCases.Add(new{Label=label,ActualCurrentOwn=true,Frames=records});
}

byte[] Use(ushort slot,uint item)=>[..BitConverter.GetBytes(slot),..BitConverter.GetBytes(123u),..BitConverter.GetBytes(item)];
byte[] UseRejected(byte[] request){
    Need(request.Length==10,"exact original compact use request");
    return [0,20,0,0,..request.AsSpan(2)];
}
byte[] Open(ushort slot)=>[..BitConverter.GetBytes(slot),..BitConverter.GetBytes(1u)];
JsonNode RoleImage(JsonNode image){
    var rows=image["Characters"]!.AsArray();Need(rows.Count==1,"only one actual generated ordinary role");
    var row=JsonNode.Parse(rows[0]!.GetValue<string>())!;
    Need(row["Id"]!.GetValue<int>()==role.Id&&row["AccountId"]!.GetValue<string>()==owner,"physical exact current owner");
    return row;
}
JsonNode State(JsonNode image)=>JsonNode.Parse(RoleImage(image)["StateJson"]!.GetValue<string>())!;
void PhysicalRoleOnly(JsonNode before,JsonNode after){
    Need(after["Revision"]!.GetValue<long>()==before["Revision"]!.GetValue<long>()+1,"one actual source role/world commit");
    Same(before["Accounts"]!,after["Accounts"]!);Same(before["Globals"]!,after["Globals"]!);
    var old=RoleImage(before);var current=RoleImage(after);old["StateJson"]=current["StateJson"]!.DeepClone();Same(old,current);
}
void ExactBagDelta(CharRow before,CharRow after,uint removed,uint added){
    var old=CharStore.GetInventory(before).OrderBy(x=>x.Slot).ToArray();
    var next=CharStore.GetInventory(after).OrderBy(x=>x.Slot).ToArray();
    if(removed!=0)Need(old.Count(x=>x.ItemId==removed&&x.Count==1)==1&&!next.Any(x=>x.ItemId==removed),"exact one held source item debit");
    Need(!old.Any(x=>x.ItemId==added)&&next.Count(x=>x.ItemId==added&&x.Count==1)==1,"exact one actual source result");
    Need(old.Where(x=>x.ItemId!=removed).SequenceEqual(next.Where(x=>x.ItemId!=added)),"all other physical bag entries unchanged");
}
void NoBagFeedback(byte[][] frames)=>Need(!frames.Any(f=>Key(f,0,14)||Key(f,0,53)||Key(f,0,916)),"no rejected bag/wallet/avatar writes");
try{
    int day=DayNow();
    using var peer=await Authenticate("own-auth");
    await SelectReady(peer,role,false);
    Need(OwnReceipt()==null,"fresh original account daily receipt");
    Configure(true,role);
    var ready=await peer.Exchange(1715,new byte[16]);
    Need(ready.Any(f=>Key(f,0,1340)&&Body(f).SequenceEqual(new byte[]{0})),"actual available original event");
    var beforeGift=Capture();
    var giftStart=DateTimeOffset.UtcNow;
    Reply(await peer.Exchange(1405,[]),1405,true,1);
    var giftEnd=DateTimeOffset.UtcNow;
    var earned=Capture();ExactClaim(beforeGift,earned,day,giftStart,giftEnd);
    Console.WriteLine("CSHARP_ASSAULT_HELD_GIFT_STAGE:visible-mail");
    long visibleStart=DateTimeOffset.UtcNow.ToUnixTimeSeconds();
    var opened=await peer.Exchange(96,[]);
    long visibleEnd=DateTimeOffset.UtcNow.ToUnixTimeSeconds();
    Need(AckBody(opened,96).SequenceEqual(new byte[]{1,0,0})&&JsonNode.DeepEquals(earned,Capture()),"actual source mailbox read no write");
    var visible=VisibleBox(opened);
    var actualMail=Auction(earned)!["Mails"]![0]!;
    Need((ulong)Number(actualMail,"Id")==visible.Mail,"visible mailbox receipt is actual earned gift");
    CaptureMailCase("visible",opened,actualMail,Current(role).Selected!,visibleStart,visibleEnd);
    long wrongStart=DateTimeOffset.UtcNow.ToUnixTimeSeconds();
    var wrong=await peer.Exchange(95,MailRequest(visible.Claim+1));
    long wrongEnd=DateTimeOffset.UtcNow.ToUnixTimeSeconds();
    Need(AckBody(wrong,95).SequenceEqual(new byte[]{1,0,0,0,0})&&JsonNode.DeepEquals(earned,Capture()),"actual wrong attachment no write");
    var originalRole=Current(role).Selected!;
    CaptureMailCase("wrong",wrong,actualMail,originalRole,wrongStart,wrongEnd);
    Console.WriteLine("CSHARP_ASSAULT_HELD_GIFT_STAGE:actual-mail-claim");
    long claimStart=DateTimeOffset.UtcNow.ToUnixTimeSeconds();
    var actual=await peer.Exchange(95,MailRequest(visible.Claim));
    long claimEnd=DateTimeOffset.UtcNow.ToUnixTimeSeconds();
    Need(AckBody(actual,95).SequenceEqual(MailAck(visible.Claim,visible.Mail)),"actual original own box attachment claim");
    var heldRole=Current(role).Selected!;var held=Capture();
    PhysicalRoleOnly(earned,held);ExactBagDelta(originalRole,heldRole,0,490024725);
    var beforeState=State(earned);var afterState=State(held);
    Need(beforeState["mail_receipts"]==null||beforeState["mail_receipts"]!.AsObject().Count==0,"no prior own attachment receipt");
    beforeState["inventory"]=afterState["inventory"]!.DeepClone();
    beforeState["mail_receipts"]=new JsonObject{[$"{visible.Mail}/{Number(actualMail,"CreatedAt")}/0"]=Number(actualMail,"ExpiresAt")};
    Same(beforeState,afterState);
    var expectedMailbox=Auction(earned)!;var heldMailbox=Auction(held)!;
    expectedMailbox["Mails"]![0]!["Read"]=true;expectedMailbox["Mails"]![0]!["Claimed"]=true;expectedMailbox["Mails"]![0]!["Items"]![0]!["Claimed"]=true;
    Same(expectedMailbox,heldMailbox);
    long DocRev(JsonNode image)=>image["Documents"]!.AsArray().Single(v=>v!["Key"]!.GetValue<string>()=="auction-mailbox")!["Revision"]!.GetValue<long>();
    Need(DocRev(held)==DocRev(earned)+1,"exact one source header commit");
    var shown=CharStore.GetInventory(heldRole).Single(x=>x.ItemId==490024725&&x.Count==1);
    ushort slot=(ushort)shown.Slot;
    CaptureMailCase("claim",actual,heldMailbox["Mails"]![0]!,heldRole,claimStart,claimEnd,slot);
    long repeatStart=DateTimeOffset.UtcNow.ToUnixTimeSeconds();
    var repeatMail=await peer.Exchange(95,MailRequest(visible.Claim));
    long repeatEnd=DateTimeOffset.UtcNow.ToUnixTimeSeconds();
    Need(AckBody(repeatMail,95).SequenceEqual(new byte[]{1,0,0,0,0})&&JsonNode.DeepEquals(held,Capture()),"duplicate original attachment no new gift");
    CaptureMailCase("repeat",repeatMail,heldMailbox["Mails"]![0]!,Current(role).Selected!,repeatStart,repeatEnd);
    Console.WriteLine("CSHARP_ASSAULT_HELD_GIFT_STAGE:direct-use-refusal");
    var wrongRequest=Use(slot,490024725);
    var wrongUse=await peer.Exchange(44,wrongRequest);
    Need(AckBody(wrongUse,44).SequenceEqual(UseRejected(wrongRequest)),"actual source direct use refusal");
    NoBagFeedback(wrongUse);Same(held,Capture());
    Configure(false,role);await peer.Exchange(1715,new byte[16]);
    var closed=await peer.Exchange(160,Open(slot));
    Need(AckBody(closed,160).SequenceEqual(Packets.CeraPackageFailed510(4)),"actual closed original gift refuses held box");
    NoBagFeedback(closed);Same(held,Capture());
    Configure(true,role);await peer.Exchange(1715,new byte[16]);
    Same(held,Capture());
    Console.WriteLine("CSHARP_ASSAULT_HELD_GIFT_STAGE:open-rollback");
    void Sql(string command){using var q=new MySqlCommand(command,sql);q.ExecuteNonQuery();}
    Sql("CREATE TRIGGER assault_held_gift_role_fault AFTER UPDATE ON cn100_characters FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='isolated source gift open rollback'");
    try{
        var fault=await peer.Exchange(160,Open(slot));
        Need(AckBody(fault,160).SequenceEqual(Packets.CeraPackageFailed510(4)),"actual proper-open save failure retains source box");
        NoBagFeedback(fault);Same(held,Capture());
    }finally{Sql("DROP TRIGGER assault_held_gift_role_fault");}
    Console.WriteLine("CSHARP_ASSAULT_HELD_GIFT_STAGE:proper-open");
    // No fabricated potion definition: original active route alone decides
    // whether the held source descriptor and declared stackable result fit.
    var proper=await peer.Exchange(160,Open(slot));
    var ack=AckBody(proper,160);
    Need(ack.Length==28&&ack[0]==1&&ack[1]==0&&BitConverter.ToUInt32(ack,2)==490024725&&BitConverter.ToUInt16(ack,6)==slot&&
        BitConverter.ToUInt32(ack,8)==1&&BitConverter.ToUInt32(ack,12)==0&&BitConverter.ToUInt16(ack,16)==1&&
        BitConverter.ToUInt32(ack,18)==490024726&&BitConverter.ToUInt32(ack,22)==1&&ack[26]==0&&ack[27]==1,"one actual original fixed result, source decides positive");
    var potionRole=Current(role).Selected!;var potion=Capture();
    PhysicalRoleOnly(held,potion);Same(held["Documents"]!,potion["Documents"]!);ExactBagDelta(heldRole,potionRole,490024725,490024726);
    // Passive original projection of already observed actual bag result and
    // unchanged avatars/pets, no RNG call or source state write by the test.
    var expectedPlan=new GiftCatalog.Plan(slot,490024725,CharStore.GetInventory(potionRole),CharStore.GetAvatarInventory(heldRole),
        [new GiftCatalog.Reward(490024726,1,"stackable")],[]){Pets=PetInventory.Read(heldRole)};
    Need(CharStore.GetAvatarInventory(heldRole).SequenceEqual(CharStore.GetAvatarInventory(potionRole))&&PetInventory.Read(heldRole).SequenceEqual(PetInventory.Read(potionRole)),"no avatar or pet granted");
    var passive=CharStore.PreviewGift(heldRole,expectedPlan);
    Same(JsonNode.Parse(passive.StateJson)!,JsonNode.Parse(potionRole.StateJson)!);
    Need(Current(role).AssaultPotionClears==0,"no actual potion effect");
    var heldPotion=CharStore.GetInventory(potionRole).Single(i=>i.ItemId==490024726&&i.Count==1);
    var wrongClassRequest=Use((ushort)heldPotion.Slot,490024726);
    var wrongClass=await peer.Exchange(44,wrongClassRequest);
    Need(AckBody(wrongClass,44).SequenceEqual(UseRejected(wrongClassRequest))&&Current(role).AssaultPotionClears==0,"actual original non-Assault role denied potion use");
    NoBagFeedback(wrongClass);Same(potion,Capture());
    var repeatOpen=await peer.Exchange(160,Open(slot));
    Need(AckBody(repeatOpen,160).SequenceEqual(Packets.CeraPackageFailed510(4)),"actual old box request rejected");
    NoBagFeedback(repeatOpen);Same(potion,Capture());
    Need(DayNow()==day&&OwnReceipt()!.GetValue<int>()==day,"actual one daily source receipt survives gift open");
    await Exit(peer,role);
    Need(online.Count==0,"normal generated owner retired");
    if(sourceReceipt!=null){
        if(!OperatingSystem.IsLinux())throw new InvalidOperationException("Private source receipt requires Linux");
        Need(sourceMailCases.Count==4&&DayNow()==day,"complete actual same-day source mail cases");
        using var receipt=new FileStream(sourceReceipt,new FileStreamOptions{
            Mode=FileMode.CreateNew,Access=FileAccess.Write,Share=FileShare.None,
            UnixCreateMode=UnixFileMode.UserRead|UnixFileMode.UserWrite});
        JsonSerializer.Serialize(receipt,new{SourceCommit=Pin,RustCommit=Env("RUST_COMMIT"),
            Scope="original-own-earned-assault-attachment-response",ActualSourceTcp=true,
            GeneratedOwnAccount=true,SourceOwnRoles=1,WholePhysicalVerified=true,ServiceDay=day,
            CapturedC160=false,Cases=sourceMailCases});
    }
    Console.WriteLine("CSHARP_ASSAULT_HELD_GIFT_PASS real_auth=1 earned_mail=1 actual_attachment=1 direct_use_denied=1 closed_open_denied=1 open_rollback=1 actual_proper_open=1 potion=490024726 count=1 wrong_class_denied=1 duplicate=2 no_potion_effect_or_other_assets=true");
}finally{authHost.Stop();stop.Cancel();listener.Stop();await authLoop;await gameLoop;}
sealed class Peer:IDisposable
{
    public TcpClient Client{get;}=new();
    ushort sequence;
    public async Task<byte[]> Read(CancellationToken token)=>await Wire.ReadServerFrameAsync(Client.GetStream(),token);
    public async Task Send(ushort opcode,byte[] body,CancellationToken token){byte[] frame=new byte[13+body.Length];frame[0]=1;BinaryPrimitives.WriteUInt16LittleEndian(frame.AsSpan(1),opcode);BinaryPrimitives.WriteInt32LittleEndian(frame.AsSpan(3),frame.Length);BinaryPrimitives.WriteUInt16LittleEndian(frame.AsSpan(11),sequence++);body.CopyTo(frame,13);BinaryPrimitives.WriteUInt32LittleEndian(frame.AsSpan(7),Wire.Checksum(frame.AsSpan(11)));await Client.GetStream().WriteAsync(frame,token);}
    public async Task<byte[][]> Exchange(ushort opcode,byte[] body){using var token=new CancellationTokenSource(TimeSpan.FromSeconds(30));await Send(opcode,body,token.Token);await Send(637,[],token.Token);var frames=new List<byte[]>();for(int i=0;i<512;i++){var f=await Read(token.Token);if(f[0]==1&&BinaryPrimitives.ReadUInt16LittleEndian(f.AsSpan(1))==637)return frames.ToArray();frames.Add(f);}throw new InvalidOperationException("Source read-only barrier missing");}
    public void Dispose()=>Client.Dispose();
}
