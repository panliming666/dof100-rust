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

// Original source only. A genuinely generated legal ordinary owner and real
// local source auth/selection/ready. Actual source operator configuration is
// changed only in this disposable fixture. Never request defense preparation, wave, research, reward or mail.
const BindingFlags Private=BindingFlags.Instance|BindingFlags.NonPublic;
const string Pin="fd72e69992bcdf9cf46257469944832420df8a28";
void Need(bool ok,string stage){if(!ok){Console.Error.WriteLine("CSHARP_ELF_SONG_PREVIEW_CHECK:"+stage);throw new InvalidOperationException("Original ElfSong preview invariant: "+stage);}}
bool receiptOnly=args.Length==2&&args[1]=="--native-receipt";
Need((args.Length==1||receiptOnly)&&Environment.GetEnvironmentVariable("SOURCE_COMMIT")==Pin,"exact source/private directory");
var actualDigests=new List<string>();
Need(Regex.IsMatch(Environment.GetEnvironmentVariable("RUST_COMMIT")??"","^[0-9a-f]{40}$"),"exact native reference");
string Env(string key)=>Environment.GetEnvironmentVariable(key)??throw new InvalidOperationException("Generated fixture required");
string connection=Env("CN100_MYSQL_CONNECTION"),dbUser=Env("RUST_AUTH_TEST_USER");
var options=new MySqlConnectionStringBuilder(connection);
Need(Regex.IsMatch(dbUser,"^audit_[0-9a-f]{12}$")&&options.Server=="127.0.0.1"&&options.Port==33360&&options.UserID==dbUser&&Regex.IsMatch(options.Database,"^dnf100_elf_song_preview_source_[0-9]+$"),"isolated original MySQL");
var owner=Env("CN100_TEST_GAME_OWNER");var password=Env("CN100_TEST_GAME_PASSWORD");var mac=Env("CN100_TEST_GAME_MAC");
Need(Regex.IsMatch(owner,"^fixture_[0-9a-f]{12}$")&&Regex.IsMatch(password,"^[0-9a-f]{48}$")&&Regex.IsMatch(mac,"^[0-9a-f]{12}$"),"generated original owner");
var dir=Path.GetFullPath(args[0]);
Need(Directory.Exists(dir)&&Path.GetFileName(dir).StartsWith("elf-song-preview-")&&!Directory.Exists(Path.Combine(dir,"world")),"private new fixture directory");
if(receiptOnly){
    string root=Env("RUNNER_TEMP");
    Need(OperatingSystem.IsLinux()&&Path.IsPathFullyQualified(root)&&Path.GetFullPath(root)==root&&Path.IsPathFullyQualified(args[0])&&args[0]==dir&&Path.GetDirectoryName(dir)==root&&Regex.IsMatch(Path.GetFileName(dir),"^elf-song-preview-[A-Za-z0-9]{6}$"),"exact private source receipt directory");
    Need(Directory.Exists(root)&&new DirectoryInfo(root).LinkTarget is null&&new DirectoryInfo(dir).LinkTarget is null,"private regular directories");
    if(!OperatingSystem.IsLinux())throw new InvalidOperationException("Optional receipt requires Linux mode");
    Need(File.GetUnixFileMode(dir)==(UnixFileMode.UserRead|UnixFileMode.UserWrite|UnixFileMode.UserExecute),"private source receipt mode");
}
var config=new AppConfig();CharStore.InitializeMySql(config);
var log=new FileLog(Path.Combine(dir,"log"));var store=new CharStore(config,log,Path.Combine(dir,"world"));
Need(store.Counts()==(0,0)&&store.CreateAccount(owner,password),"fresh original account");
byte grow=CharStore.NormalizeCareer(2,1);
Need(grow==1&&SkillBranches.HasBranch(2,grow),"ordinary original creation branch");
var role=store.CreateCharacter(owner,"战歌预览见证",2,0,grow)??throw new InvalidOperationException("Original ordinary creation denied");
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
const ushort SongEvent=4180;
Need(!initial.MasterEnabled&&!initial.Events.Single(e=>e.Id==SongEvent).Enabled,"original factory master and song closed");
Need(!game.Activities.VisibleEventIds().Contains(SongEvent),"source visibility closed");
var gameLoop=game.RunAsync(listener,stop.Token);
var online=(ConcurrentDictionary<int,GameSession>)typeof(GameServer).GetField("_online",Private)!.GetValue(game)!;
static ushort Op(byte[] f)=>BinaryPrimitives.ReadUInt16LittleEndian(f.AsSpan(1));
static bool Key(byte[] f,byte c,ushort op)=>f[0]==c&&Op(f)==op;
void Same(JsonNode before,JsonNode after)=>Need(JsonNode.DeepEquals(before,after),"read-only panel durable state");
GameSession Current(){
    Need(online.Count==1&&online.TryGetValue(role.Id,out _),"only one original generated online owner");
    var actor=online[role.Id];
    Need(actor.Account==owner&&actor.Selected?.Id==role.Id&&actor.Selected.AccountId==owner&&actor.Authed&&actor.Phase=="Town"&&actor.IsLoopback&&actor.PartyId==0&&actor.SpecialRunKind==0&&actor.SpecialRunPartyId==0&&actor.DungeonId==0&&actor.ActiveDungeonRoute==null&&!actor.PlayerDead&&actor.ElfDefensePlay==Guid.Empty&&(bool)typeof(GameServer).GetMethod("CurrentPlayer",Private)!.Invoke(game,[actor])!,"actual current same ordinary owner no active defense");
    return actor;
}
async Task<Peer> Connect(){var peer=new Peer();await peer.Client.ConnectAsync((IPEndPoint)listener.LocalEndpoint);using var timeout=new CancellationTokenSource(TimeSpan.FromSeconds(20));if(!Key(await peer.Read(timeout.Token),1,1))throw new InvalidOperationException("Original connection greeting required");return peer;}
async Task<Peer> Authenticate(string label){
    Console.WriteLine("CSHARP_ELF_SONG_PREVIEW_STAGE:"+label);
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

async Task SelectAndReady(Peer peer){
    Console.WriteLine("CSHARP_ELF_SONG_PREVIEW_STAGE:closed-entry");
    var select=await peer.Exchange(4,[0,0]);
    Need(select.Any(f=>Key(f,1,4)&&f[16]==1)&&select.Any(f=>Key(f,0,1)),"actual original own selection");
    var actor=Current();
    Need(actor.EntryQuestSyncPending&&!actor.ChannelReconnect&&!actor.ChannelEntryAreaPending,"actual Town entry before ready");
    var before=Capture();
    var ready=await peer.Exchange(1715,new byte[16]);
    actor=Current();
    Need(actor.BackpackInitSent&&!actor.EntryQuestSyncPending,"real Town ready completed");
    Need(!select.Concat(ready).Any(f=>Key(f,0,2149)),"closed source preview absent");
    Same(before,Capture());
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
void Configure(bool enabled){
    Console.WriteLine("CSHARP_ELF_SONG_PREVIEW_STAGE:"+(enabled?"operator-enable":"operator-close"));
    var before=Capture();var prior=game.Activities.Read();var old=prior.Events.Single(e=>e.Id==SongEvent);
    var next=game.Activities.Update(prior.Revision,enabled,prior.Events.Select(e=>e with{Enabled=enabled&&e.Id==SongEvent}).ToArray());
    var actual=next.Events.Single(e=>e.Id==SongEvent);
    Need(next.Revision==prior.Revision+1&&next.MasterEnabled==enabled&&actual.Enabled==enabled&&actual.StartUtc==old.StartUtc&&actual.EndUtc==old.EndUtc&&next.Events.Where(e=>e.Enabled).All(e=>e.Id==SongEvent),"actual original private operator only 4180");
    Need(game.Activities.VisibleEventIds().Contains(SongEvent)==enabled,"actual original song visibility");
    Same(before,Capture());
}
int ServiceDay()=>DateOnly.FromDateTime(DateTimeOffset.UtcNow.ToOffset(TimeSpan.FromHours(8)).DateTime.AddHours(-6)).DayNumber;
async Task RequireDefaultOwnSong(){
    var actor=Current();
    Need(actor.BackpackInitSent&&!actor.EntryQuestSyncPending&&actor.ElfDefensePlay==Guid.Empty,"actual already-ready original owner no live run");
    var before=Capture();
    // Read actual source's existing own Festival (or its in-memory default).
    // No SongState/recovery/prepare call, no private assignment, no asset
    // inspection beyond this one disposable owner's generated source book.
    var task=(Task)typeof(GameServer).GetMethod("EnsureAuctionStateAsync",Private)!.Invoke(game,null)!;
    await task;
    var state=task.GetType().GetProperty("Result")!.GetValue(task)??throw new InvalidOperationException("source auction state unavailable");
    var festival=typeof(GameServer).GetMethod("ReadFestival",BindingFlags.Static|BindingFlags.NonPublic)!.Invoke(null,[state,owner])??throw new InvalidOperationException("source own default missing");
    var actual=JsonSerializer.SerializeToElement(festival,festival.GetType());
    var song=actual.GetProperty("Song");
    Need(song.GetProperty("Play").GetGuid()==Guid.Empty&&song.GetProperty("Revision").GetInt64()==0&&song.GetProperty("Day").GetInt32()==-1&&
         song.GetProperty("Entries").GetInt32()==0&&song.GetProperty("BonusEntries").GetInt32()==0&&song.GetProperty("Research").GetInt32()==0&&
         song.GetProperty("Character").GetInt32()==0&&song.GetProperty("Cleared").GetInt32()==0&&song.GetProperty("Best").GetInt32()==0,"actual original default Song no run or spent entry");
    Need(actual.GetProperty("Defense").ValueKind==JsonValueKind.Null&&actual.GetProperty("LeafDay03").GetInt32()==-1&&actual.GetProperty("LeafThrough03").GetInt32()==0,"actual original no defense or reward receipt");
    Need(ReferenceEquals(Current(),actor)&&store.Counts()==(1,1),"same actual generated owner only");
    Same(before,Capture());
}
byte[] DefaultPreview(){
    // Independent source metadata projection of the legitimate empty lobby,
    // not a saved replay or a created Defense run.
    var research=FestivalRules.Research;
    var resources=ElfDefenseTable.Resources;
    Need(FestivalRules.SongDaily==5&&ElfDefenseTable.InitialPopulation==4&&ElfDefenseTable.MaxPopulation==99&&
         resources.SequenceEqual(new[]{0,25,1,25,2,25,3,25,4,25}),"pinned source default resource and attempt metadata");
    Need(research.Length<=100&&research.All(r=>r.Length>=7)&&research.Select(r=>r[0]).Distinct().Count()==research.Length,"pinned source research rows");
    var done=research.Where(r=>r[2]==0&&r[1]<0).Select(r=>r[0]).ToHashSet();
    int Variant(int kind,int tag)=>research.Where(r=>r[3]==kind&&r[4]==tag&&done.Contains(r[0])).Select(r=>r[5]).DefaultIfEmpty(0).Max();
    int ResearchState(int[] row){
        if(done.Contains(row[0]))return 4;
        if(row[1]>=0&&!done.Contains(row[1]))return 1;
        if(row[1]>=0&&research.Any(r=>r[0]!=row[0]&&r[1]==row[1]&&r[3]==row[3]&&r[4]==row[4]&&done.Contains(r[0])))return 1;
        return 2;
    }
    var bytes=new byte[981];
    void I(int offset,int value)=>BinaryPrimitives.WriteInt32LittleEndian(bytes.AsSpan(offset,4),value);
    void H(int offset,int value)=>BinaryPrimitives.WriteInt16LittleEndian(bytes.AsSpan(offset,2),checked((short)value));
    bytes[2]=4;bytes[4]=5; // Original default population/remaining attempts.
    for(int n=0;n<100;n++){
        int offset=7+n*7;
        if(n>=research.Length){H(offset,-1);I(offset+3,1);continue;}
        H(offset,research[n][0]);I(offset+3,ResearchState(research[n]));
    }
    for(int i=0;i<resources.Length;i+=2)I(707+resources[i]*4,resources[i+1]);
    for(int i=0;i<9;i++){int offset=727+i*12;I(offset,i);I(offset+8,Variant(1,i));}
    for(int i=0;i<11;i++){int offset=835+i*12;I(offset,i);I(offset+8,Variant(0,i));}
    for(int i=0;i<7;i++)H(967+i*2,-1);
    return bytes;
}
async Task Pulse(Peer peer,string stage,bool visible,bool changed,int day){
    Console.WriteLine("CSHARP_ELF_SONG_PREVIEW_STAGE:"+stage);
    var actor=Current();Need(ServiceDay()==day,"real same service day");
    await RequireDefaultOwnSong();
    var before=Capture();
    var frames=await peer.Exchange(1715,new byte[16]);
    Need(frames.Any(f=>Key(f,1,1715)&&f.AsSpan(16).SequenceEqual(new byte[]{1,0,0,0,0})),"actual source heartbeat ACK");
    Need(ReferenceEquals(Current(),actor)&&actor.BackpackInitSent&&!actor.EntryQuestSyncPending&&ServiceDay()==day,"same actual ready owner and real day");
    var panels=frames.Where(f=>Key(f,0,2149)).ToArray();
    Need(panels.Length==(visible?1:0)&&panels.All(f=>f.AsSpan(16).SequenceEqual(DefaultPreview())),"exact original N2149 empty default lobby or absence");
    // Cross-language receipt: fixed default synthetic payload digest only.
    Need(panels.All(f=>Convert.ToHexString(System.Security.Cryptography.SHA256.HashData(f.AsSpan(16))).Equals("27f6d81374ed8bc41fd805a34da1d0e8100a39e52f47492668e942f3fce03015",StringComparison.OrdinalIgnoreCase)),"source exact default N2149 fixed digest");
    if(receiptOnly)actualDigests.AddRange(panels.Select(f=>Convert.ToHexString(System.Security.Cryptography.SHA256.HashData(f.AsSpan(16))).ToLowerInvariant()));
    Need(frames.Any(f=>Key(f,0,108))==changed,"actual original visibility pulse");
    Need(!frames.Any(f=>f[0]==1&&Op(f) is 1953 or 1954 or 1955),"no gameplay command ACK");
    Same(before,Capture());await RequireDefaultOwnSong();Same(before,Capture());
}
try{
    using var peer=await Authenticate("closed-auth");
    await SelectAndReady(peer);
    int day=ServiceDay();
    Need(day>0,"actual original real service day");
    await Pulse(peer,"closed-pulse",false,false,day);
    Configure(true);
    await Pulse(peer,"enabled-preview",true,true,day);
    await Pulse(peer,"same-day-repeat",false,false,day);
    Configure(false);
    await Pulse(peer,"reclosed-pulse",false,true,day);
    Configure(true);
    await Pulse(peer,"reopened-preview",true,true,day);
    await Pulse(peer,"second-repeat",false,false,day);
    Configure(false);
    await Pulse(peer,"final-close",false,true,day);
    var before=Capture();await Exit(peer);Same(before,Capture());
    Need(online.Count==0,"all generated owner sockets retired");
    if(receiptOnly){
        Need(actualDigests.Count==2&&ServiceDay()==day,"all current-day actual source panel receipts");
        if(!OperatingSystem.IsLinux())throw new InvalidOperationException("Optional receipt requires Linux mode");
        using var output=new FileStream(Path.Combine(dir,"elf-song-preview-receipt.json"),new FileStreamOptions{Mode=FileMode.CreateNew,Access=FileAccess.Write,Share=FileShare.None,UnixCreateMode=UnixFileMode.UserRead|UnixFileMode.UserWrite});
        JsonSerializer.Serialize(output,new{SourceCommit=Pin,RustCommit=Env("RUST_COMMIT"),Day=day,Opcode=2149,Bytes=981,ActualDigests=actualDigests,Absent=5,NoPlayerWrite=true,NoActiveLoginOrGameplayOrClaim=true});output.Flush(true);
    }
    Console.WriteLine("CSHARP_ELF_SONG_PREVIEW_PASS real_auth=1 operator_updates=4 ready_pulses=7 n2149_exact981=2 n2149_absent=5 default_no_run=true no_player_doc_write=true no_entry_wave_research_reward=true");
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

