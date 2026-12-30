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

// Original source only: D097 ordinary current-owner Wuling read-only area preview.
// Source C745 explicit eligibility branch only; never C36, movement, actual
// entry, special channel, ticket, inventory or new authorization.
const BindingFlags Private=BindingFlags.Instance|BindingFlags.NonPublic;
const string Pin="fd72e69992bcdf9cf46257469944832420df8a28";
void Need(bool ok,string stage){if(!ok)throw new InvalidOperationException("Original Wuling area preview invariant: "+stage);}
Need(args.Length==1&&Environment.GetEnvironmentVariable("SOURCE_COMMIT")==Pin,"exact source/private directory");
Need(Regex.IsMatch(Environment.GetEnvironmentVariable("RUST_COMMIT")??"","^[0-9a-f]{40}$"),"exact native reference");
string Env(string key)=>Environment.GetEnvironmentVariable(key)??throw new InvalidOperationException("Generated fixture required");
string connection=Env("CN100_MYSQL_CONNECTION"),dbUser=Env("RUST_AUTH_TEST_USER");
var options=new MySqlConnectionStringBuilder(connection);
Need(Regex.IsMatch(dbUser,"^audit_[0-9a-f]{12}$")&&options.Server=="127.0.0.1"&&options.Port==33360&&options.UserID==dbUser&&Regex.IsMatch(options.Database,"^dnf100_wuling_preview_source_[0-9]+$"),"isolated original MySQL");
var owner=Env("CN100_TEST_GAME_OWNER");var password=Env("CN100_TEST_GAME_PASSWORD");var mac=Env("CN100_TEST_GAME_MAC");
Need(Regex.IsMatch(owner,"^fixture_[0-9a-f]{12}$")&&Regex.IsMatch(password,"^[0-9a-f]{48}$")&&Regex.IsMatch(mac,"^[0-9a-f]{12}$"),"generated original owner");
var dir=Path.GetFullPath(args[0]);
Need(OperatingSystem.IsLinux()&&Path.IsPathFullyQualified(args[0])&&args[0]==dir&&Path.GetDirectoryName(dir)==Path.GetFullPath(Env("RUNNER_TEMP"))&&Regex.IsMatch(Path.GetFileName(dir),"^wuling-preview-[A-Za-z0-9]{6}$")&&Directory.Exists(dir)&&(File.GetAttributes(dir)&FileAttributes.ReparsePoint)==0&&File.GetUnixFileMode(dir)==(UnixFileMode.UserRead|UnixFileMode.UserWrite|UnixFileMode.UserExecute)&&!Directory.Exists(Path.Combine(dir,"world")),"private generated source directory");
var config=new AppConfig();CharStore.InitializeMySql(config);
var log=new FileLog(Path.Combine(dir,"log"));var store=new CharStore(config,log,Path.Combine(dir,"world"));
Need(store.Counts()==(0,0)&&store.CreateAccount(owner,password),"fresh original account");
byte grow=CharStore.NormalizeCareer(2,1);
Need(grow==1&&SkillBranches.HasBranch(2,grow),"ordinary original creation branch");
var role=store.CreateCharacter(owner,"五陵预检验",2,0,grow)??throw new InvalidOperationException("Original ordinary creation denied");
Need(role.AccountId==owner&&role.Job==2&&role.Level==1&&role.Slot==0&&CharStore.GetGrowType(role)==grow,"real original ordinary newborn");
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
var gameLoop=game.RunAsync(listener,stop.Token);
var online=(ConcurrentDictionary<int,GameSession>)typeof(GameServer).GetField("_online",Private)!.GetValue(game)!;
static ushort Op(byte[] f)=>BinaryPrimitives.ReadUInt16LittleEndian(f.AsSpan(1));
static bool Key(byte[] f,byte c,ushort op)=>f[0]==c&&Op(f)==op;
void Same(JsonNode before,JsonNode after)=>Need(JsonNode.DeepEquals(before,after),"read-only area preview durable state");
GameSession Current(){
    Need(online.Count==1&&online.TryGetValue(role.Id,out _),"only one original generated online owner");
    var actor=online[role.Id];
    Need(actor.Account==owner&&actor.Selected?.Id==role.Id&&actor.Authed&&actor.Phase=="Town"&&actor.IsLoopback,"actual current same owner");
    return actor;
}
async Task<Peer> Connect(){var peer=new Peer();await peer.Client.ConnectAsync((IPEndPoint)listener.LocalEndpoint);using var timeout=new CancellationTokenSource(TimeSpan.FromSeconds(20));if(!Key(await peer.Read(timeout.Token),1,1))throw new InvalidOperationException("Original connection greeting required");return peer;}
async Task<Peer> Authenticate(string label){
    Console.WriteLine("CSHARP_D097_WULING_STAGE:"+label);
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

async Task Exit(Peer peer){
    using var token=new CancellationTokenSource(TimeSpan.FromSeconds(20));
    await peer.Send(3,[0],token.Token);
    var ack=await peer.Read(token.Token);
    Need(Key(ack,1,3)&&ack.AsSpan(16).SequenceEqual(new byte[]{1,0,0,0,0}),"normal original exit");
    byte[] one=new byte[1];Need(await peer.Client.GetStream().ReadAsync(one,token.Token)==0,"normal socket closed");
    long retirement=Environment.TickCount64;
    while(online.ContainsKey(role.Id)&&Environment.TickCount64-retirement<5000)await Task.Delay(20);
    Need(online.Count==0,"normal owner retired");
}

Encoding.RegisterProvider(CodePagesEncodingProvider.Instance);
Need(!initial.MasterEnabled&&!game.Activities.VisibleEventIds().Contains((ushort)2535),"no active unrelated activity or event eligibility");
int ServiceDay()=>DateOnly.FromDateTime(DateTimeOffset.UtcNow.ToOffset(TimeSpan.FromHours(8)).DateTime.AddHours(-6)).DayNumber;
GameSession Ordinary(int day){
    var actor=Current();
    Need(actor.BackpackInitSent&&!actor.EntryQuestSyncPending&&!actor.ChannelReconnect&&!actor.ChannelEntryAreaPending&&
         actor.Selected is {Level:1,Job:2} current&&CharStore.GetGrowType(current)==1&&
         actor.Town==38&&actor.Area==1&&actor.InLoginRoom&&actor.SpecialRunKind==0&&actor.PartyId==0&&
         actor.DungeonId==0&&actor.MapId==0&&ServiceDay()==day,"current real ordinary Lv1 owner, no run or move");
    return actor;
}
async Task SelectReady(Peer peer,int day){
    var selected=await peer.Exchange(4,[0,0]);Need(selected.Any(f=>Key(f,1,4)&&f[16]==1),"actual own C4");
    var before=Capture();var ready=await peer.Exchange(1715,new byte[16]);
    Need(ready.Any(f=>Key(f,1,1715)&&f.AsSpan(16).SequenceEqual(new byte[]{1,0,0,0,0})),"actual own ready");
    _=Ordinary(day);
    Need(selected.Concat(ready).Any(f=>Key(f,0,23)&&f[15]==0&&f.Length==29&&
         BinaryPrimitives.ReadUInt16LittleEndian(f.AsSpan(16))==role.Id&&
         BinaryPrimitives.ReadUInt32LittleEndian(f.AsSpan(18))==38&&f[22]==1),"actual own current source N23 ordinary Town");
    Same(before,Capture());
}
byte[] PreviewBody(uint town,byte area){
    // Only the fixed source precheck fields are consumed. No movement
    // coordinates or C36 are supplied; the remaining preview bytes are zero.
    byte[] body=new byte[17];BinaryPrimitives.WriteUInt32LittleEndian(body,town);body[4]=area;body[16]=3;return body;
}
const string Low="达到17级后可前往五陵街道、星罗馆和司天鉴。";
const string High="五陵的选图房间需要95级，子午街可从五陵街道进入。";
const string Invalid="五陵没有这个区域，请从原入口重新移动。";
async Task Preview(Peer peer,uint town,byte area,string? denial,int day){
    var actor=Ordinary(day);
    var location=(actor.Town,actor.Area,actor.X,actor.Y,actor.Dir,actor.InLoginRoom,actor.DungeonId,actor.MapId,actor.Phase);
    var before=Capture();
    var frames=await peer.Exchange(745,PreviewBody(town,area));
    Need(ReferenceEquals(actor,Ordinary(day))&&location==(actor.Town,actor.Area,actor.X,actor.Y,actor.Dir,actor.InLoginRoom,actor.DungeonId,actor.MapId,actor.Phase),"preview cannot enter or move");
    var acks=frames.Where(f=>Key(f,1,745)).ToArray();var info=frames.Where(f=>Key(f,0,488)).ToArray();
    Need(acks.Length==1&&acks[0][15]==0&&acks[0].AsSpan(16).SequenceEqual(denial==null?new byte[]{1}:new byte[]{0,19,0}),"exact real source gate preview ACK");
    Need(info.Length==(denial==null?0:2),"exact source eligibility feedback count");
    if(denial!=null){
        var note=Encoding.GetEncoding(54936).GetBytes(denial);
        Need(Array.IndexOf(frames,acks[0])<Array.IndexOf(frames,info[0])&&
             Array.IndexOf(frames,info[0])<Array.IndexOf(frames,info[1]),"original preview feedback order");
        foreach(var (frame,mode) in info.Zip(new byte[]{2,3})){
            byte[] body=[mode,..BitConverter.GetBytes(note.Length),..note];
            Need(frame[15]==0&&frame.AsSpan(16).SequenceEqual(body),"exact original private Wuling level/area feedback");
        }
    }
    Need(!frames.Any(f=>Key(f,0,23)||Key(f,0,24)||Key(f,0,28)||Key(f,0,29)||Key(f,0,14)||Key(f,0,99)||
                         Key(f,1,36)||Key(f,1,15)||Key(f,1,16)),"no movement, instance, grant or entry acknowledgement");
    Same(before,Capture());
}
try{
    int day=ServiceDay();Need(day>0,"actual natural service day");
    JsonNode baseline;
    using(var peer=await Authenticate("first-auth")){
        await SelectReady(peer,day);baseline=Capture();
        Console.WriteLine("CSHARP_D097_WULING_STAGE:gate-preview");
        await Preview(peer,117,0,null,day);Same(baseline,Capture());
        Console.WriteLine("CSHARP_D097_WULING_STAGE:level-area-refusals");
        await Preview(peer,117,1,Low,day);
        await Preview(peer,117,2,Low,day);
        await Preview(peer,117,4,Low,day);
        await Preview(peer,117,3,High,day);
        await Preview(peer,117,5,Invalid,day);
        await Preview(peer,121,0,Low,day);
        await Preview(peer,122,0,Low,day);
        await Preview(peer,117,0,null,day);Same(baseline,Capture());
        await Exit(peer);Same(baseline,Capture());
    }
    using(var peer=await Authenticate("fresh-auth")){
        await SelectReady(peer,day);Same(baseline,Capture());
        Console.WriteLine("CSHARP_D097_WULING_STAGE:fresh-preview");
        await Preview(peer,117,0,null,day);
        await Preview(peer,117,3,High,day);Same(baseline,Capture());
        await Exit(peer);Same(baseline,Capture());
    }
    Need(ServiceDay()==day&&online.Count==0,"actual same-day retirement");
    Console.WriteLine("CSHARP_D097_WULING_PREVIEW_PASS real_auth=2 current_gate_preview=3 exact_level_area_denials=8 fresh_same_owner=1 whole_physical_zero=true no_move_no_entry=true");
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

