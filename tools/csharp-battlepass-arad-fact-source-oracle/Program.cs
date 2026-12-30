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

// A013 source-only: exact actual current-owner first ordinary Arad start battlepass fact.
// No paid progression, gift, claim or fabricated state; actual source admission required.
// No preseeded progress, assets, time, source-state export or reward claim.
const BindingFlags Private=BindingFlags.Instance|BindingFlags.NonPublic;
const string Pin="fd72e69992bcdf9cf46257469944832420df8a28";
void Need(bool ok,string stage){if(!ok)throw new InvalidOperationException("Original first Arad battlepass fact invariant: "+stage);}
Need(args.Length==1&&Environment.GetEnvironmentVariable("SOURCE_COMMIT")==Pin,"exact source/private directory");
Need(Regex.IsMatch(Environment.GetEnvironmentVariable("RUST_COMMIT")??"","^[0-9a-f]{40}$"),"exact native reference");
string Env(string key)=>Environment.GetEnvironmentVariable(key)??throw new InvalidOperationException("Generated fixture required");
string connection=Env("CN100_MYSQL_CONNECTION"),dbUser=Env("RUST_AUTH_TEST_USER");
var options=new MySqlConnectionStringBuilder(connection);
Need(Regex.IsMatch(dbUser,"^audit_[0-9a-f]{12}$")&&options.Server=="127.0.0.1"&&options.Port==33360&&options.UserID==dbUser&&Regex.IsMatch(options.Database,"^dnf100_battlepass_arad_fact_source_[0-9]+$"),"isolated original MySQL");
var owner=Env("CN100_TEST_GAME_OWNER");var password=Env("CN100_TEST_GAME_PASSWORD");var mac=Env("CN100_TEST_GAME_MAC");
Need(Regex.IsMatch(owner,"^fixture_[0-9a-f]{12}$")&&Regex.IsMatch(password,"^[0-9a-f]{48}$")&&Regex.IsMatch(mac,"^[0-9a-f]{12}$"),"generated original owner");
var dir=Path.GetFullPath(args[0]);
Need(OperatingSystem.IsLinux()&&Path.IsPathFullyQualified(args[0])&&args[0]==dir&&Path.GetDirectoryName(dir)==Path.GetFullPath(Env("RUNNER_TEMP"))&&Regex.IsMatch(Path.GetFileName(dir),"^battlepass-arad-fact-[A-Za-z0-9]{6}$")&&Directory.Exists(dir)&&(File.GetAttributes(dir)&FileAttributes.ReparsePoint)==0&&File.GetUnixFileMode(dir)==(UnixFileMode.UserRead|UnixFileMode.UserWrite|UnixFileMode.UserExecute)&&!Directory.Exists(Path.Combine(dir,"world")),"private generated source directory");
var config=new AppConfig();CharStore.InitializeMySql(config);
var log=new FileLog(Path.Combine(dir,"log"));var store=new CharStore(config,log,Path.Combine(dir,"world"));
Need(store.Counts()==(0,0)&&store.CreateAccount(owner,password),"fresh original account");
byte grow=CharStore.NormalizeCareer(2,1);
Need(grow==1&&SkillBranches.HasBranch(2,grow),"ordinary original creation branch");
var role=store.CreateCharacter(owner,"战令页面验",2,0,grow)??throw new InvalidOperationException("Original ordinary creation denied");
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
const ushort Guide=2520;
Need(!initial.MasterEnabled&&initial.Events.Count(e=>e.Id==Guide)==1&&!game.Activities.VisibleEventIds().Contains(Guide),"source factory closed");
byte[] Visibility(bool active){
 ushort[] ids=new ushort[]{414,462,482,2449}.Concat(active?new ushort[]{Guide}:Array.Empty<ushort>()).OrderBy(x=>x).ToArray();
 int end=2+15*ids.Length;byte[] b=new byte[end+1+(active?50:0)];
 BinaryPrimitives.WriteUInt16LittleEndian(b,(ushort)ids.Length);
 for(int i=0;i<ids.Length;i++){BinaryPrimitives.WriteUInt16LittleEndian(b.AsSpan(2+15*i),ids[i]);b[4+15*i]=1;}
 if(active){b[end]=1;BinaryPrimitives.WriteUInt16LittleEndian(b.AsSpan(end+1),Guide);BinaryPrimitives.WriteInt32LittleEndian(b.AsSpan(end+3),int.MaxValue);}
 Need(game.Activities.VisibleEventIds().SequenceEqual(ids)&&game.Activities.VisibilityPacket().SequenceEqual(b),"fixed source pass visibility");return b;
}
var gameLoop=game.RunAsync(listener,stop.Token);
var online=(ConcurrentDictionary<int,GameSession>)typeof(GameServer).GetField("_online",Private)!.GetValue(game)!;
static ushort Op(byte[] f)=>BinaryPrimitives.ReadUInt16LittleEndian(f.AsSpan(1));
static bool Key(byte[] f,byte c,ushort op)=>f[0]==c&&Op(f)==op;
void Same(JsonNode before,JsonNode after)=>Need(JsonNode.DeepEquals(before,after),"unchanged physical state");
GameSession Current(){
    Need(online.Count==1&&online.TryGetValue(role.Id,out _),"only one original generated online owner");
    var actor=online[role.Id];
    Need(actor.Account==owner&&actor.Selected?.Id==role.Id&&actor.Authed&&actor.Phase=="Town"&&actor.IsLoopback,"actual current same owner");
    return actor;
}
async Task<Peer> Connect(){var peer=new Peer();await peer.Client.ConnectAsync((IPEndPoint)listener.LocalEndpoint);using var timeout=new CancellationTokenSource(TimeSpan.FromSeconds(20));if(!Key(await peer.Read(timeout.Token),1,1))throw new InvalidOperationException("Original connection greeting required");return peer;}
async Task<Peer> Authenticate(string label){
    Console.WriteLine("CSHARP_A013_ARAD_FACT_STAGE:"+label);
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
long ServiceDay()=>(DateTimeOffset.UtcNow.ToUnixTimeSeconds()+7200)/86400;
void Configure(bool active){
    var before=Capture();var prior=game.Activities.Read();
    var updated=game.Activities.Update(prior.Revision,active,prior.Events.Select(e=>e with{Enabled=active&&e.Id==Guide}).ToArray());
    Need(updated.Revision==prior.Revision+1&&updated.MasterEnabled==active&&updated.Events.Where(e=>e.Enabled).Select(e=>e.Id).SequenceEqual(active?new ushort[]{Guide}:Array.Empty<ushort>()),"isolated original actual event configuration");
    foreach(var e in prior.Events){var next=updated.Events.Single(x=>x.Id==e.Id);Need(next.StartUtc==e.StartUtc&&next.EndUtc==e.EndUtc,"original event dates unchanged");}
    _=Visibility(active);Same(before,Capture());
}
CharStore.BattlePassState Pass(long day,long rev,bool started=false){
 var c=BattlePassCatalog.Value;long week=day-day%7;
 Need(c.Daily.Length==127&&c.Weekly.Length==18&&c.Daily.All(x=>x.Length==6)&&c.Weekly.All(x=>x.Length==6)&&c.Seasonal.Length==32&&c.Missions.Where(x=>x.Type==30).Select(x=>x.Id).SequenceEqual(new[]{23}),"fixed table");
 List<CharStore.BattlePassMissionRow> RowsFor(int[] ids)=>ids.Select(id=>new CharStore.BattlePassMissionRow{Id=id}).ToList();
 var p=new CharStore.BattlePassState{AccountId=owner,Revision=rev,Day=day,Week=week,AnchorDay=week,WeeklyAnchor=week,LastLoginDay=day,Daily=RowsFor(c.Daily[(int)(day-week)]),Weekly=RowsFor(c.Weekly[0]),Seasonal=RowsFor(c.Seasonal)};
 var ids=p.Daily.Concat(p.Weekly).Concat(p.Seasonal).Select(x=>x.Id).ToArray();Need(ids.Length==44&&ids.Distinct().Count()==44&&!ids.Contains(23),"initial current rows, no eligible type30");Need(c.Missions.Single(m=>m.Id==3) is {Type:60,Required:1,Param:-1}&&p.Daily.Count(m=>m.Id==3)==1,"current exact first-week type60 row");if(started){var m=p.Daily.Single(m=>m.Id==3);m.Count=1;m.Ready=true;}return p;
}
void Typed(CharStore.BattlePassState p)=>Need(JsonNode.DeepEquals(JsonSerializer.SerializeToNode(store.GetBattlePass(owner)),JsonSerializer.SerializeToNode(p)),"whole own typed pass");
void SameExceptPass(JsonNode before,JsonNode after,long day,long rev,bool started=false){
 var expected=Pass(day,rev,started);var raw=JsonNode.Parse(before["Globals"]!.GetValue<string>())!;var own=raw["BattlePass"]!.AsObject();
 Need(own.Count==(rev==1?0:1)&&(!own.ContainsKey(owner)?rev==1:JsonNode.DeepEquals(own[owner],JsonSerializer.SerializeToNode(Pass(day,rev-1,started)))),"exact old own pass only");
 own[owner]=JsonSerializer.SerializeToNode(expected);
 Need(after["Revision"]!.GetValue<long>()==before["Revision"]!.GetValue<long>()+1&&JsonNode.DeepEquals(raw,JsonNode.Parse(after["Globals"]!.GetValue<string>())),"one exact world pass commit");
 foreach(string key in new[]{"Accounts","Characters","Documents"})Need(JsonNode.DeepEquals(before[key],after[key]),"other physical unchanged");Typed(expected);
}
void Panels(byte[][] frames,CharStore.BattlePassState? p){
 ushort[] ops=[1850,1851,1852];var found=frames.Where(f=>f[0]==0&&ops.Contains(Op(f))).ToArray();
 if(p==null){Need(found.Length==0,"closed/no repeat page");return;}
 byte[] info=new byte[21];BinaryPrimitives.WriteUInt32LittleEndian(info.AsSpan(4),1);byte[] rows=new byte[529];int off=0;
 foreach(var m in p.Daily.Concat(p.Weekly).Concat(p.Seasonal)){BinaryPrimitives.WriteUInt16LittleEndian(rows.AsSpan(off),(ushort)m.Id);BinaryPrimitives.WriteInt32LittleEndian(rows.AsSpan(off+4),m.Count);rows[off+8]=(byte)(m.Ready?1:0);rows[off+9]=(byte)(m.Claimed?1:0);off+=12;}
 Need(off==528&&found.Select(Op).SequenceEqual(ops)&&found.All(f=>f[15]==0)&&found[0].AsSpan(16).SequenceEqual(info)&&found[1].AsSpan(16).SequenceEqual(rows)&&found[2].AsSpan(16).SequenceEqual(new byte[28]),"exact source 21/529/28 page and order");
}
void CurrentOrdinary(long day){
    var actor=Current();
    Need(actor.BackpackInitSent&&!actor.EntryQuestSyncPending&&actor.Town==38&&actor.Area==1&&actor.InLoginRoom&&!actor.ChannelReconnect&&!actor.ChannelEntryAreaPending&&actor.ForestRun==null&&actor.SpecialRunKind==0&&actor.PartyId==0&&ServiceDay()==day,"actual authenticated own ordinary ready and same day");
}
async Task<byte[][]> SelectReady(Peer peer,bool active,long day,long rev,bool warm,bool started=false){
 var before=Capture();var select=await peer.Exchange(4,[0,0]);Need(select.Any(f=>Key(f,1,4)&&f[16]==1),"actual own C4");
 var after=Capture();Panels(select,active?Pass(day,rev,started):null);
 if(active)SameExceptPass(before,after,day,rev,started);else if(warm)Same(before,after);
 var ready=await peer.Exchange(1715,new byte[16]);Need(ready.Any(f=>Key(f,1,1715)&&f.AsSpan(16).SequenceEqual(new byte[]{1,0,0,0,0})),"actual ready ACK");
 CurrentOrdinary(day);Panels(ready,null);Same(after,Capture());
 var all=select.Concat(ready).ToArray();Need(all.Any(f=>Key(f,0,23)&&f.Length==29&&BinaryPrimitives.ReadUInt16LittleEndian(f.AsSpan(16))==role.Id&&BinaryPrimitives.ReadUInt32LittleEndian(f.AsSpan(18))==38&&f[22]==1),"actual same role Town38/1");
 var vis=Visibility(active);Need(select.Any(f=>Key(f,0,108))&&all.Where(f=>Key(f,0,108)).All(f=>Wire.ZlibDecompress(f.AsSpan(16).ToArray()).SequenceEqual(vis)),"actual source visibility");
 return all;
}
JsonNode Globals(JsonNode s)=>JsonNode.Parse(s["Globals"]!.GetValue<string>())!;
AradAccount Arad(JsonNode s)=>JsonSerializer.Deserialize<AradAccount>(Globals(s)["AdventureAccounts"]![owner]!["AradState"]!.GetValue<string>())??throw new InvalidDataException("own original Arad prior");
void ExactAradPass(JsonNode before,JsonNode after,AradAccount expected,long day,bool start){var raw=Globals(before);var own=raw["AdventureAccounts"]![owner]!;own["AradState"]=JsonSerializer.Serialize(expected);var pass=raw["BattlePass"]![owner];Need(JsonNode.DeepEquals(pass,JsonSerializer.SerializeToNode(Pass(day,start?1:2,!start))),"whole prior actual pass");if(start)raw["BattlePass"]![owner]=JsonSerializer.SerializeToNode(Pass(day,2,true));Need(after["Revision"]!.GetValue<long>()==before["Revision"]!.GetValue<long>()+1&&JsonNode.DeepEquals(raw,Globals(after)),"exact one source whole world mutation");foreach(string k in new[]{"Accounts","Characters","Documents"})Need(JsonNode.DeepEquals(before[k],after[k]),"other physical unchanged");Typed(Pass(day,2,true));}
byte[] BodyOf(byte[][] frames,ushort op){var f=frames.Single(x=>Key(x,0,op));Need(f.Length>=16&&f[15]==0,"exact original Arad frame");return f[16..];}
async Task StartAndStop(Peer peer,byte[][] initialFrames,long day){
 var before=Capture();var old=Arad(before);Need(!old.TutorialGift&&!old.Recruited&&old.ActivePlayer==0&&old.FirstAdventure==0&&old.Current==null&&old.Campaign.Runs.Count==0&&old.Campaign.RestUntil.Count==0&&old.Roster.Heroes.Count==1&&old.Roster.Mercenaries.Count==0,"own no-gift prior");var hero=old.Roster.Heroes.Single(h=>h.Id==role.Id&&h.Grade==5&&h.Job==2&&h.Grow==1);var member=BodyOf(initialFrames,1880);Need(member.Length==77&&BitConverter.ToInt32(member,4)==1&&member[8]==0&&BitConverter.ToUInt32(member,9)==(uint)role.Id&&BitConverter.ToUInt32(member,13)==0&&BitConverter.ToInt32(member,47)==4&&member[51]==2&&member[52]==1&&BitConverter.ToInt32(member,61)==hero.Power,"actual source observed owned seat");uint region=member[8];var seats=new AradSeat[]{new((uint)role.Id,0,region),default,default,default};var req=new byte[68];BitConverter.GetBytes(1).CopyTo(req,0);BitConverter.GetBytes(1).CopyTo(req,4);BitConverter.GetBytes(region).CopyTo(req,20);BitConverter.GetBytes((uint)role.Id).CopyTo(req,24);
 int[] traits=old.Campaign.DailyAttributes[1];int matches=traits.Count(t=>hero.Attributes.Contains(t));var preset=BodyOf(initialFrames,1879);var status=BodyOf(initialFrames,1883);Need(preset.Length==807&&status.Length==11&&status[8]==0,"actual source initial party/status");BitConverter.GetBytes(region).CopyTo(preset,33);BitConverter.GetBytes((uint)role.Id).CopyTo(preset,37);status[8]=1;
 long begin=DateTimeOffset.UtcNow.ToUnixTimeSeconds();var frames=await peer.Exchange(1793,req);long end=DateTimeOffset.UtcNow.ToUnixTimeSeconds();var after=Capture();var relevant=frames.Where(f=>Key(f,1,1793)||f[0]==0&&Op(f) is 1879 or 1883 or 1850 or 1851 or 1852).ToArray();Need(relevant.Select(Op).SequenceEqual(new ushort[]{1879,1883,1793,1850,1851,1852})&&relevant.All(f=>f[15]==0)&&relevant[0][16..].SequenceEqual(preset)&&relevant[1][16..].SequenceEqual(status)&&Key(relevant[2],1,1793)&&relevant[2][16..].SequenceEqual(new byte[]{1}),"actual no-gift direct source accepted and exact start order");Panels(frames,Pass(day,2,true));var observed=Arad(after).Campaign.Runs.Single();Need(begin<=observed.StartedAt&&observed.StartedAt<=end,"actual real run time");old.Campaign.Runs.Add(new AradRun{Dungeon=1,Day=old.Campaign.Day,Week=old.Campaign.Week,Power=hero.Power,Matches=matches,MatchedMembers=matches>0?1:0,Seats=seats,Attributes=traits.ToArray(),StartedAt=observed.StartedAt,LastAt=observed.StartedAt});old.Campaign.SessionCoins=0;old.Campaign.LastCleared=0;old.Current=new(0,"",seats);old.FirstAdventure=1;old.ActivePlayer=role.Id;ExactAradPass(before,after,old,day,true);
 var duplicate=await peer.Exchange(1793,req);var d=duplicate.Where(f=>Key(f,1,1793)||f[0]==0&&Op(f) is 1879 or 1883 or 1850 or 1851 or 1852).ToArray();Need(d.Length==1&&Key(d[0],1,1793)&&d[0][15]==0&&d[0][16..].SequenceEqual(new byte[]{0,1,0}),"original repeat rejected");Same(after,Capture());
 var running=Arad(after);long at=DateTimeOffset.UtcNow.ToUnixTimeSeconds();var stopped=await peer.Exchange(1794,BitConverter.GetBytes(2));long until=DateTimeOffset.UtcNow.ToUnixTimeSeconds();var stopFrames=stopped.Where(f=>Key(f,1,1794)||f[0]==0&&Op(f) is 1880 or 1882 or 1881 or 1850 or 1851 or 1852).ToArray();Need(stopFrames.Select(Op).SequenceEqual(new ushort[]{1880,1882,1881,1794})&&Key(stopFrames[3],1,1794)&&stopFrames.All(f=>f[15]==0)&&stopFrames[3].Length==35,"actual stop order");var ack=stopFrames[3][16..];int elapsed=BitConverter.ToInt32(ack,3);Need(ack[..3].SequenceEqual(new byte[]{1,0,0})&&elapsed>=Math.Max(0,at-observed.StartedAt)&&elapsed<=until-observed.StartedAt&&ack[7..].SequenceEqual(new byte[12]),"actual stop zero award");running.Campaign.Runs.Clear();running.ActivePlayer=0;ExactAradPass(after,Capture(),running,day,false);CurrentOrdinary(day);
}
try{long day=ServiceDay();Need(day>0,"actual day");var initialPass=new CharStore.BattlePassState{AccountId=owner};Typed(initialPass);JsonNode baseline,retained;
 using(var peer=await Authenticate("closed-auth")){await SelectReady(peer,false,day,0,false);Typed(initialPass);baseline=Capture();await Exit(peer);Same(baseline,Capture());}
 Configure(true);long start=Environment.TickCount64;
 using(var peer=await Authenticate("active-first-auth")){Same(baseline,Capture());var actual=await SelectReady(peer,true,day,1,true);await StartAndStop(peer,actual,day);retained=Capture();await Exit(peer);Same(retained,Capture());}
 using(var peer=await Authenticate("active-fresh-auth")){Same(retained,Capture());await SelectReady(peer,true,day,3,true,true);retained=Capture();Typed(Pass(day,3,true));await Exit(peer);Same(retained,Capture());}
 Configure(false);using(var peer=await Authenticate("fresh-closed-auth")){Same(retained,Capture());await SelectReady(peer,false,day,3,true,true);Typed(Pass(day,3,true));await Exit(peer);Same(retained,Capture());}
 Need(ServiceDay()==day&&online.Count==0&&Environment.TickCount64-start<45000,"real same-day lifecycle");Console.WriteLine("CSHARP_A013_ARAD_FACT_PASS real_auth=4 actual_source_start=1 type60_fact=1 duplicate_zero=1 actual_stop_no_reward=1 fresh_retained_fact=1 no_gift_paid_claim_or_assets=true");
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

