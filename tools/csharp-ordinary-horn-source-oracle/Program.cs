using FreshRoot;
using MySqlConnector;
using System.Buffers.Binary;
using System.Collections.Concurrent;
using System.Net;
using System.Net.Sockets;
using System.Reflection;
using System.Text;
using System.Text.Json;
using System.Text.Json.Nodes;
using System.Text.RegularExpressions;

// Actual local original sessions only. One paid ordinary server horn, one
// harmless source echo to generated isolated peers. No real world recipients,
// external target, synthetic horn, speech standing or session authority.
const BindingFlags Hidden=BindingFlags.Instance|BindingFlags.NonPublic;
const uint item=490709218,product=105955,title=6598;
const int price=130;
const string text="fixture horn";
string phase="arguments";
try{
if(args.Length!=1)throw new ArgumentException("Private evidence path");
const string pin="fd72e69992bcdf9cf46257469944832420df8a28";
var rust=Environment.GetEnvironmentVariable("RUST_COMMIT")!;
if(Environment.GetEnvironmentVariable("SOURCE_COMMIT")!=pin||!Regex.IsMatch(rust,"^[a-f0-9]{40}$"))throw new InvalidDataException("Fixed source/native pin");
phase="fixture-config";
var connection=Environment.GetEnvironmentVariable("CN100_MYSQL_CONNECTION")!;
var dbUser=Environment.GetEnvironmentVariable("RUST_AUTH_TEST_USER")!;
var subjects=new[]{"SENDER","ALLOWED","BLOCKED","ROSTER"};
var owners=subjects.ToDictionary(s=>s,s=>Environment.GetEnvironmentVariable("CN100_HORN_"+s+"_OWNER")!);
var macs=subjects.ToDictionary(s=>s,s=>Environment.GetEnvironmentVariable("CN100_HORN_"+s+"_MAC")!);
var password=Environment.GetEnvironmentVariable("CN100_TEST_GAME_PASSWORD")!;
var options=new MySqlConnectionStringBuilder(connection);
if(options.Server!="127.0.0.1"||options.Port!=33360||options.UserID!=dbUser||!Regex.IsMatch(dbUser,"^cn100_audit_[0-9a-f]{12}$")||
    !Regex.IsMatch(options.Database,"^dnf100_ordinary_horn_source_[0-9]+$")||!Regex.IsMatch(options.Password,"^[0-9a-f]{48}$")||!Regex.IsMatch(password,"^[0-9a-f]{48}$")||
    owners.Values.Distinct().Count()!=4||owners.Values.Any(v=>!Regex.IsMatch(v,"^fixture_[0-9a-f]{12}$"))||macs.Values.Distinct().Count()!=4||macs.Values.Any(v=>!Regex.IsMatch(v,"^[0-9a-f]{12}$")))throw new InvalidDataException("Dedicated local generated fixture only");
void Need(bool ok){if(!ok)throw new InvalidDataException("Original ordinary horn observation");}
Encoding.RegisterProvider(CodePagesEncodingProvider.Instance);
phase="source-init";
var dir=Path.GetDirectoryName(Path.GetFullPath(args[0]))!;Directory.CreateDirectory(dir);
var config=new AppConfig();CharStore.InitializeMySql(config);var log=new FileLog(Path.Combine(dir,"source-log"));var worldDir=Path.Combine(dir,"source-world");var store=new CharStore(config,log,worldDir);
Need(store.Counts()==(0,0));
phase="source-definition";
var offer=CashShopCatalog.Offers[product];Need(offer.Item==item&&offer.Count==1&&offer.Cera==price&&CharStore.CategoryRange(item)==(65,120)&&FestivalSupplies.EventOf(item)==0&&!CharStore.SeparateCopies(item)&&CharStore.VoucherDays(item)==0);
phase="source-roles";
var roles=new Dictionary<string,int>();
foreach(var label in subjects){Need(store.CreateAccount(owners[label],password));var row=store.CreateCharacter(owners[label],"Horn"+label,0,0,0)!;roles[label]=row.Id;Need(row.Job==0&&row.Level==1&&CharStore.GetCera(row)==0&&!CharStore.GetInventory(row).Any(i=>i.ItemId==item));}
CharRow Row(string label)=>store.FindCharacter(roles[label])??throw new InvalidDataException("Original current fixture role");
JsonObject State(string label)=>JsonNode.Parse(Row(label).StateJson)!.AsObject();
long Held()=>CharStore.GetInventory(Row("SENDER")).Where(v=>v.ItemId==item).Sum(v=>v.Count);
int Title()=>State("SENDER")["title_actions"]?[title.ToString()]?.GetValue<int>()??0;
// Original legitimate group registration supports the peer's actual C118
// blacklisting; only the sender's level and prior wallet are controlled.
string group="HG"+owners["SENDER"][^10..];store.SetAdventureGroup(owners["SENDER"],group);Need(store.GetAdventureGroup(owners["SENDER"])==group);
var sender=store.SetLevel(owners["SENDER"],roles["SENDER"],50)!;Need(sender.Level==50&&Held()==0&&Title()==0&&store.SpeechStanding(sender)==0);
var wallet=JsonNode.Parse(sender.StateJson)!.AsObject();wallet["cera"]=price;
var commit=typeof(CharStore).GetMethod("CommitCharacterState",Hidden,null,[typeof(CharRow),typeof(string),typeof(int)],null)!;
sender=(CharRow?)commit.Invoke(store,[sender,wallet.ToJsonString(),sender.Level])??throw new InvalidDataException("Controlled source wallet save");
Need(sender.Level==50&&CharStore.GetCera(sender)==price&&Held()==0&&Title()==0&&!CharStore.GetCompletedQuests(sender).Contains(title));
phase="source-sql";
using var sql=new MySqlConnection(connection);sql.Open();
string Scalar(string command){using var q=new MySqlCommand(command,sql);return q.ExecuteScalar()?.ToString()??throw new InvalidDataException("Source scalar");}
string[] Rows(string command){using var q=new MySqlCommand(command,sql);using var r=q.ExecuteReader();var rows=new List<string>();while(r.Read())rows.Add(r.GetString(0));return rows.ToArray();}
object Capture(){var accounts=Rows("SELECT snapshot_json FROM cn100_accounts ORDER BY ordinal_value,account_id");var chars=Rows("SELECT snapshot_json FROM cn100_characters ORDER BY ordinal_value,character_id");var docs=new List<object>();using(var q=new MySqlCommand("SELECT document_key,revision,payload FROM cn100_documents ORDER BY document_key",sql))using(var r=q.ExecuteReader())while(r.Read())docs.Add(new{Key=r.GetString(0),Revision=r.GetInt64(1),Raw=r.GetString(2)});return new{Revision=long.Parse(Scalar("SELECT revision FROM cn100_world WHERE singleton=1")),Globals=Scalar("SELECT globals_json FROM cn100_world WHERE singleton=1"),Accounts=accounts,Characters=chars,Documents=docs};}
JsonNode Snap(object x)=>JsonSerializer.SerializeToNode(x)!;
string Physical()=>JsonSerializer.Serialize(Capture());long Revision()=>long.Parse(Scalar("SELECT revision FROM cn100_world WHERE singleton=1"));
void Sql(string command){using var q=new MySqlCommand(command,sql);q.ExecuteNonQuery();}
void OtherRowsUnchanged(JsonNode before,JsonNode after){
    Need(JsonNode.DeepEquals(before["Accounts"],after["Accounts"])&&JsonNode.DeepEquals(before["Documents"],after["Documents"]));
    var a=before["Characters"]!.AsArray();var b=after["Characters"]!.AsArray();Need(a.Count==4&&b.Count==4);
    for(int i=0;i<a.Count;i++){var row=JsonSerializer.Deserialize<CharRow>(a[i]!.GetValue<string>())!;if(row.Id!=roles["SENDER"])Need(JsonNode.DeepEquals(a[i],b[i]));}
}
phase="source-listeners";
var pending=new AuthPending();var stop=new CancellationTokenSource();var auth=new AuthHttpHost(store,log,pending,IPAddress.Loopback);var authLoop=auth.RunAsync(stop.Token);
var listener=new TcpListener(IPAddress.Loopback,0);listener.Start();var game=new GameServer(config,store,log,pending);var gameLoop=game.RunAsync(listener,stop.Token);
var peers=new Dictionary<string,HornClient>();var entries=new List<object>();var cases=new List<object>();
bool Key(byte[] frame,byte cls,ushort op)=>frame[0]==cls&&BitConverter.ToUInt16(frame,1)==op;
GameSession Current(string label){var online=(ConcurrentDictionary<int,GameSession>)typeof(GameServer).GetField("_online",Hidden)!.GetValue(game)!;Need(online.TryGetValue(roles[label],out var session)&&session.Account==owners[label]&&session.Selected?.Id==roles[label]);return session!;}
async Task<HornClient> Join(string label){
    var owner=owners[label];var mac=macs[label];var body=JsonSerializer.SerializeToUtf8Bytes(new{account=owner,password,mac});
    using(var tcp=new TcpClient()){await tcp.ConnectAsync(IPAddress.Loopback,AuthHttpHost.Port);using var stream=tcp.GetStream();var request=Encoding.ASCII.GetBytes($"POST /auth/login HTTP/1.1\r\nHost: localhost\r\nContent-Length: {body.Length}\r\nConnection: close\r\n\r\n");await stream.WriteAsync(request);await stream.WriteAsync(body);using var response=new MemoryStream();await stream.CopyToAsync(response);Need(Encoding.ASCII.GetString(response.ToArray()).StartsWith("HTTP/1.1 200"));}
    var peer=new HornClient();await peer.Client.ConnectAsync((IPEndPoint)listener.LocalEndpoint);using var timeout=new CancellationTokenSource(TimeSpan.FromSeconds(30));Need(Key(await peer.Read(timeout.Token),1,1));
    await peer.Send(585,new byte[8].Concat(Encoding.ASCII.GetBytes(mac)).ToArray(),timeout.Token);await peer.Send(8,[],timeout.Token);
    var roster=new List<byte[]>();for(int i=0;i<30;i++){var f=await peer.Read(timeout.Token);roster.Add(f);if(Key(f,0,1767))break;}Need(roster.Any(f=>Key(f,0,2))&&Key(roster[^1],0,1767));
    var mid=new List<byte>();var name=Encoding.ASCII.GetBytes(owner);Wire.PutU32(mid,(uint)name.Length);mid.AddRange(name);mid.Add(0);Wire.PutU32(mid,0);mid.Add(0);Wire.PutU32(mid,0);Wire.PutU32(mid,512);mid.AddRange(new byte[512+12+2]);await peer.Send(1,mid.ToArray(),timeout.Token);var login=await peer.Read(timeout.Token);Need(Key(login,1,1)&&login[16]==1);
    var selection=await peer.Exchange(4,[0,0]);Need(selection.Any(f=>Key(f,1,4)&&f[16]==1));var ready=await peer.Exchange(1715,new byte[16]);var current=Current(label);Need(current.Phase=="Town"&&current.BackpackInitSent&&!current.EntryQuestSyncPending);entries.Add(new{Label=label,Selection=selection,Ready=ready,After=Capture()});return peer;
}
async Task Drain(){foreach(var peer in peers.Values)await peer.Probe();}
async Task<Dictionary<string,byte[][]>> ReceiveAll(string sent,byte[][] frames){var result=new Dictionary<string,byte[][]>{[sent]=frames};foreach(var (label,peer) in peers)if(label!=sent)result[label]=await peer.Probe();return result;}
byte[] Buy(){var body=new byte[19];body[2]=1;BitConverter.GetBytes(product).CopyTo(body,7);return body;}
byte[] Horn(int slot,string message){using var ms=new MemoryStream();using var w=new BinaryWriter(ms);w.Write((byte)62);w.Write((ushort)0);w.Write(slot);Need(NativeSocialText.Write(w,message,511));return ms.ToArray();}
byte[] Block(){using var ms=new MemoryStream();using var w=new BinaryWriter(ms);Need(NativeSocialText.Write(w,Row("SENDER").Name,30));w.Write((byte)99);Need(NativeSocialText.Write(w,"",16));return ms.ToArray();}
bool Echo(byte[] f)=>Key(f,0,118);
string Feedback(byte[] f){if(!Key(f,0,488)||f.Length<21)return "";int at=17;return NativeSocialText.Read(f,ref at,1000,out var msg)&&at==f.Length?msg:"";}
async Task Reject(string label,ushort op,byte[] body,string expect){
    await Drain();var before=Capture();var frames=await peers["SENDER"].Exchange(op,body);var observed=await ReceiveAll("SENDER",frames);Need(Physical()==JsonSerializer.Serialize(before)&&observed.Values.SelectMany(v=>v).All(f=>!Echo(f))&&frames.Any(f=>Feedback(f)==expect));cases.Add(new{Label=label,Opcode=op,Body=body,Before=before,After=Capture(),Frames=observed});
}
try{
    phase="selection";var initial=Capture();foreach(var label in subjects)peers[label]=await Join(label);await Drain();
    phase="peer-block";long rev=Revision();var block=await peers["BLOCKED"].Exchange(118,Block());Need(block.Any(f=>Key(f,1,118)&&f[16]==1)&&Revision()==rev+1&&store.BlocksSpeaker(Row("BLOCKED"),Row("SENDER"))&&!store.BlocksSpeaker(Row("ALLOWED"),Row("SENDER")));
    Need((await peers["ROSTER"].Exchange(7,[])).Any(f=>Key(f,1,7)&&f[16]==1));await Drain();
    Need(!game.Activities.Read().MasterEnabled&&Current("SENDER").Selected!.Level==50&&Current("ALLOWED").Phase=="Town"&&Current("BLOCKED").Phase=="Town"&&store.SpeechStanding(Row("SENDER"))==0&&Held()==0&&Title()==0);
    phase="paid-horn";
    var beforePay=Snap(Capture());var oldState=State("SENDER");await Drain();rev=Revision();var paid=await peers["SENDER"].Exchange(64,Buy());var paidObserved=await ReceiveAll("SENDER",paid);Need(Revision()==rev+1&&paid.Any(f=>Key(f,1,64)&&f[16]==1)&&paid.Any(f=>Key(f,0,916))&&paid.Any(f=>Key(f,0,53))&&paidObserved.Values.SelectMany(v=>v).All(f=>!Echo(f))&&Held()==1&&Title()==0&&CharStore.GetCera(Row("SENDER"))==0);
    var held=CharStore.GetInventory(Row("SENDER")).Single(i=>i.ItemId==item);Need(held.Count==1&&CharStore.AllowedBagPosition(Row("SENDER"),item,held.Slot)&&!CharStore.LockedInBag(Row("SENDER"),held.Slot));var paidState=State("SENDER");var expected=(JsonObject)oldState.DeepClone();expected["cera"]=0;expected["inventory"]=paidState["inventory"]!.DeepClone();Need(JsonNode.DeepEquals(expected,paidState));var paidSnap=Snap(Capture());OtherRowsUnchanged(beforePay,paidSnap);var globals=JsonNode.Parse(beforePay["Globals"]!.GetValue<string>())!.AsObject();Need(globals["AccountCera"]?[owners["SENDER"]]?.GetValue<int>()==price);globals["AccountCera"]![owners["SENDER"]]=0;Need(JsonNode.DeepEquals(globals,JsonNode.Parse(paidSnap["Globals"]!.GetValue<string>())));
    cases.Add(new{Label="paid-horn",Opcode=64,Body=Buy(),Before=beforePay,After=paidSnap,Frames=paidObserved});
    phase="wrong-action";ushort slot=checked((ushort)held.Slot);byte[] use=[..BitConverter.GetBytes(slot),..BitConverter.GetBytes(123u),..BitConverter.GetBytes(item)];await Reject("wrong-action",44,use,"请在城镇打开喊话框发送消息，未扣喇叭。");
    phase="blank-text";await Reject("blank-text",17,Horn(held.Slot," "),"请输入喊话文字，未扣喇叭。");
    phase="wrong-slot";await Reject("wrong-slot",17,Horn(32767,text),"请检查喇叭的位置、数量和道具锁，未扣喇叭。");
    phase="rollback";Sql("CREATE TRIGGER ordinary_horn_fault BEFORE UPDATE ON cn100_world FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='synthetic ordinary horn failure'");try{await Reject("rollback",17,Horn(held.Slot,text),"这次喊话未保存，请稍后再试，未扣喇叭。");}finally{Sql("DROP TRIGGER ordinary_horn_fault");}
    phase="local-speech";await Drain();var beforeSend=Capture();var beforeSendState=State("SENDER");rev=Revision();var payload=Horn(held.Slot,text);using(var timeout=new CancellationTokenSource(TimeSpan.FromSeconds(30))){await peers["SENDER"].Send(17,payload,timeout.Token);await peers["SENDER"].Send(17,payload,timeout.Token);}var response=await peers["SENDER"].Probe();var observed=await ReceiveAll("SENDER",response);
    Need(Revision()==rev+1&&Held()==0&&Title()==1&&CharStore.GetCera(Row("SENDER"))==0);
    var echo=observed["SENDER"].Where(Echo).Single();var peer=observed["ALLOWED"].Where(Echo).Single();Need(echo.AsSpan(16).SequenceEqual(peer.AsSpan(16))&&observed["BLOCKED"].All(f=>!Echo(f))&&observed["ROSTER"].All(f=>!Echo(f))&&response.Any(f=>Key(f,0,14))&&response.Any(f=>Feedback(f)=="相同的喊话刚刚已经发出，未扣喇叭。"));
    byte[] speech=echo[16..];int at=6;Need(speech[0]==62&&speech[2]==0&&BitConverter.ToUInt16(speech,4)==roles["SENDER"]&&NativeSocialText.Read(speech,ref at,29,out var spokenName)&&spokenName==Row("SENDER").Name&&NativeSocialText.Read(speech,ref at,511,out var spoken)&&spoken==text&&NativeSocialText.Read(speech,ref at,16,out var adventure)&&adventure==""&&at==speech.Length);
    var afterSend=Snap(Capture());OtherRowsUnchanged(Snap(beforeSend),afterSend);Need(JsonNode.DeepEquals(Snap(beforeSend)["Globals"],afterSend["Globals"]));var expectedSend=(JsonObject)beforeSendState.DeepClone();expectedSend["inventory"]=State("SENDER")["inventory"]!.DeepClone();if(expectedSend["title_actions"]==null)expectedSend["title_actions"]=new JsonObject();expectedSend["title_actions"]![title.ToString()]=1;Need(JsonNode.DeepEquals(expectedSend,State("SENDER")));
    cases.Add(new{Label="local-speech-and-duplicate",Opcode=17,Body=payload,Before=beforeSend,After=afterSend,Frames=observed});
    phase="depleted";await Task.Delay(550);await Reject("depleted",17,payload,"请检查喇叭的位置、数量和道具锁，未扣喇叭。");
    phase="reselect";Need((await peers["SENDER"].Exchange(7,[])).Any(f=>Key(f,1,7)&&f[16]==1));Need((await peers["SENDER"].Exchange(4,[0,0])).Any(f=>Key(f,1,4)&&f[16]==1));await peers["SENDER"].Exchange(1715,new byte[16]);Need(Held()==0&&Title()==1);await Reject("reselect-depleted",17,payload,"请检查喇叭的位置、数量和道具锁，未扣喇叭。");
    phase="relogin";
    var oldSender=peers["SENDER"];using(var timeout=new CancellationTokenSource(TimeSpan.FromSeconds(30))){await oldSender.Send(3,[0],timeout.Token);Need(Key(await oldSender.Read(timeout.Token),1,3));Need(await oldSender.Client.GetStream().ReadAsync(new byte[1],timeout.Token)==0);}oldSender.Dispose();peers.Remove("SENDER");peers["SENDER"]=await Join("SENDER");Need(Held()==0&&Title()==1&&CharStore.GetCera(Row("SENDER"))==0);await Reject("relogin-depleted",17,payload,"请检查喇叭的位置、数量和道具锁，未扣喇叭。");
    phase="evidence";File.WriteAllBytes(args[0],JsonSerializer.SerializeToUtf8Bytes(new{SourceCommit=pin,RustCommit=rust,Owners=owners,Initial=initial,Entries=entries,Cases=cases,Final=Capture(),ControlledLevelBalanceOnly=true,ActualPaidHorn=true,LocalSyntheticPeersOnly=true,Complete=true}));
}
finally{foreach(var peer in peers.Values)peer.Dispose();auth.Stop();stop.Cancel();listener.Stop();await authLoop;await gameLoop;stop.Dispose();}
Console.WriteLine("CSHARP_ORDINARY_HORN_PASS controlled-level=50 controlled-balance=130 paid-C64=1 held-kind62=1 C17=1 local-echo=1 allowed-peer=1 blocked=0 roster=0 title-delta=1 rollback=1 duplicate-zero=1 depleted-zero=1 reselect=1 relogin=1");
}catch(Exception ex){var kind=ex.GetType().Name.ToLowerInvariant();if(kind is not ("invaliddataexception" or "argumentexception" or "targetinvocationexception" or "nullreferenceexception" or "invalidoperationexception" or "ioexception" or "mysqlexception" or "socketexception" or "operationcanceledexception" or "jsonexception" or "typeinitializationexception"))kind="other";Console.WriteLine($"CSHARP_ORDINARY_HORN_FAIL phase={phase} kind={kind}");Environment.ExitCode=1;}
sealed class HornClient:IDisposable{
    public TcpClient Client{get;}=new();ushort sequence;
    public async Task<byte[]> Read(CancellationToken token)=>await Wire.ReadServerFrameAsync(Client.GetStream(),token);
    public async Task Send(ushort opcode,byte[] body,CancellationToken token){byte[] frame=new byte[13+body.Length];frame[0]=1;BinaryPrimitives.WriteUInt16LittleEndian(frame.AsSpan(1),opcode);BinaryPrimitives.WriteInt32LittleEndian(frame.AsSpan(3),frame.Length);BinaryPrimitives.WriteUInt16LittleEndian(frame.AsSpan(11),sequence++);body.CopyTo(frame,13);BinaryPrimitives.WriteUInt32LittleEndian(frame.AsSpan(7),Wire.Checksum(frame.AsSpan(11)));await Client.GetStream().WriteAsync(frame,token);}
    public async Task<byte[][]> Exchange(ushort opcode,byte[] body){using var timeout=new CancellationTokenSource(TimeSpan.FromSeconds(30));await Send(opcode,body,timeout.Token);return await Probe();}
    public async Task<byte[][]> Probe(){using var timeout=new CancellationTokenSource(TimeSpan.FromSeconds(30));await Send(637,[],timeout.Token);var frames=new List<byte[]>();for(int i=0;i<512;i++){var f=await Read(timeout.Token);if(f[0]==1&&BinaryPrimitives.ReadUInt16LittleEndian(f.AsSpan(1))==637)return frames.ToArray();frames.Add(f);}throw new InvalidDataException("Source barrier");}
    public void Dispose()=>Client.Dispose();
}
