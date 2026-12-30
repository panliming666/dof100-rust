using System.Buffers.Binary;
using System.Net;
using System.Net.Sockets;
using System.Text;
using System.Text.Json;
using System.Text.Json.Nodes;
using System.Text.RegularExpressions;
using System.Security.Cryptography;
using FreshRoot;
using MySqlConnector;
const string RegionPin="68d38fbd5e2a26e6cbef6a500325a27299ddac1f";
const string FirstFloorPin="fd72e69992bcdf9cf46257469944832420df8a28";
string rust=Environment.GetEnvironmentVariable("RUST_COMMIT")??"";
bool firstFloor=args.Length==2&&args[1]=="--first-floor";
bool conquestNoRun=args.Length==2&&args[1]=="--conquest-no-team-run";
bool gabrielClosed=args.Length==2&&args[1]=="--gabriel-closed";
// The historical region proof remains pinned to 68. The opt-in lifecycle
// uses the complete current source so unrelated archive fields are not normalized.
string Pin=firstFloor||conquestNoRun||gabrielClosed?FirstFloorPin:RegionPin;
if((args.Length!=1&&!firstFloor&&!conquestNoRun&&!gabrielClosed)||Environment.GetEnvironmentVariable("SOURCE_COMMIT")!=Pin||!Regex.IsMatch(rust,"^[0-9a-f]{40}$"))throw new InvalidDataException("Pinned source and native commits required");
string connection=Environment.GetEnvironmentVariable("CN100_MYSQL_CONNECTION")??throw new InvalidDataException("Dedicated database required");
var options=new MySqlConnectionStringBuilder(connection);
string dbUser=Environment.GetEnvironmentVariable("RUST_AUTH_TEST_USER")??"";
if(!Regex.IsMatch(dbUser,"^audit_[0-9a-f]{12}$")||options.Server!="127.0.0.1"||options.Port!=33360||options.UserID!=dbUser||
    !Regex.IsMatch(options.Database,"^dnf100_arad_region_source_[0-9]+$"))throw new InvalidDataException("Dedicated local source DB");
string output=Path.GetFullPath(args[0]),dir=Path.GetDirectoryName(output)!;
if(conquestNoRun){
    if(!OperatingSystem.IsLinux())throw new InvalidDataException("Private conquest evidence requires Linux");
    string temp=Environment.GetEnvironmentVariable("RUNNER_TEMP")??throw new InvalidDataException("Private temporary root");
    if(!Path.IsPathFullyQualified(temp)||temp!=Path.GetFullPath(temp)||!Directory.Exists(temp)||
       File.GetAttributes(temp).HasFlag(FileAttributes.ReparsePoint)||
       args[0]!=output||Path.GetFileName(output)!="conquest-no-run-receipt.json"||
       Path.GetDirectoryName(dir)!=temp||!Regex.IsMatch(Path.GetFileName(dir),"^arad-conquest-no-run-[A-Za-z0-9]{6}$")||
       !Directory.Exists(dir)||File.GetAttributes(dir).HasFlag(FileAttributes.ReparsePoint)||
       File.GetUnixFileMode(dir)!=(UnixFileMode.UserRead|UnixFileMode.UserWrite|UnixFileMode.UserExecute)||
       File.Exists(output)||Directory.Exists(output))
        throw new InvalidDataException("Exact private conquest evidence directory");
}else if(gabrielClosed){
    if(!OperatingSystem.IsLinux())throw new InvalidDataException("Private Gabriel evidence requires Linux");
    string rawTemp=Environment.GetEnvironmentVariable("RUNNER_TEMP")??throw new InvalidDataException("Assigned private directory required");
    if(!Path.IsPathFullyQualified(rawTemp)||Path.GetFullPath(rawTemp)!=rawTemp)throw new InvalidDataException("Exact absolute runner temp required");
    string temp=rawTemp;
    if(args[0]!=output||Path.GetFileName(output)!="gabriel-closed-receipt.json"||
        Path.GetDirectoryName(dir)!=temp||!Regex.IsMatch(Path.GetFileName(dir),"^arad-gabriel-closed-[A-Za-z0-9]{6}$")||
        !Directory.Exists(temp)||!Directory.Exists(dir)||new DirectoryInfo(temp).LinkTarget!=null||new DirectoryInfo(dir).LinkTarget!=null||
        File.GetUnixFileMode(dir)!=(UnixFileMode.UserRead|UnixFileMode.UserWrite|UnixFileMode.UserExecute)||
        File.Exists(output)||Directory.Exists(Path.Combine(dir,"arad-region-source-world")))
        throw new InvalidDataException("Exact private source Gabriel evidence directory");
}
else Directory.CreateDirectory(dir);
string Env(string key)=>Environment.GetEnvironmentVariable(key)??throw new InvalidDataException("Generated synthetic identity required");
var viewer=Env("CN100_TEST_GAME_OWNER");
var owners=new[]{viewer};
var passwords=new[]{Env("CN100_TEST_GAME_PASSWORD")};
var identifiers=new[]{Env("CN100_TEST_GAME_MAC")};
if(!Regex.IsMatch(viewer,"^fixture_[0-9a-f]{12}$")||!Regex.IsMatch(passwords[0],"^[0-9a-f]{48}$")||!Regex.IsMatch(identifiers[0],"^[0-9a-f]{12}$"))
    throw new InvalidDataException("One generated source identity required");
var cfg=new AppConfig();CharStore.InitializeMySql(cfg);
var log=new FileLog(Path.Combine(dir,"arad-region-source-log"));
var store=new CharStore(cfg,log,Path.Combine(dir,"arad-region-source-world"));
if(store.Counts()!=(0,0))throw new InvalidDataException("Fresh isolated source");
for(int i=0;i<owners.Length;i++)if(!store.CreateAccount(owners[i],passwords[i]))throw new InvalidDataException("Original synthetic account creation");
var first=store.CreateCharacter(viewer,"冒险观者",9,0,CharStore.NormalizeCareer(9,1))??throw new InvalidDataException("Original own low-level role");
object Capture(){
    using var sql=new MySqlConnection(connection);sql.Open();
    string[] Rows(string query){using var cmd=new MySqlCommand(query,sql);using var reader=cmd.ExecuteReader();var values=new List<string>();while(reader.Read())values.Add(reader.GetString(0));return values.ToArray();}
    var accounts=Rows("SELECT snapshot_json FROM cn100_accounts ORDER BY ordinal_value,account_id");
    var characters=Rows("SELECT snapshot_json FROM cn100_characters ORDER BY ordinal_value,character_id");
    var documents=new List<object>();
    using(var cmd=new MySqlCommand("SELECT document_key,revision,payload FROM cn100_documents ORDER BY document_key",sql))
    using(var reader=cmd.ExecuteReader())while(reader.Read())documents.Add(new{Key=reader.GetString(0),Revision=reader.GetInt64(1),Raw=reader.GetString(2)});
    using var world=new MySqlCommand("SELECT revision,globals_json FROM cn100_world WHERE singleton=1",sql);using var w=world.ExecuteReader();
    if(!w.Read())throw new InvalidDataException("Original physical source snapshot");
    return new{Revision=w.GetInt64(0),Globals=w.GetString(1),Accounts=accounts,Characters=characters,Documents=documents.ToArray()};
}
var pending=new AuthPending();var auth=new AuthHttpHost(store,log,pending);
using var stop=new CancellationTokenSource();var authLoop=auth.RunAsync(stop.Token);
var listener=new TcpListener(IPAddress.Loopback,0);listener.Start();
var game=new GameServer(cfg,store,log,pending);
var defaults=game.Activities.Read();var settings=game.Activities.Update(defaults.Revision,true,defaults.Events.Select(e=>e with{Enabled=false}).ToArray());
var gameLoop=game.RunAsync(listener,stop.Token);
var entries=new List<object>();var steps=new List<object>();
static ushort Op(byte[] f)=>BinaryPrimitives.ReadUInt16LittleEndian(f.AsSpan(1));
static bool Key(byte[] f,byte c,ushort op)=>f[0]==c&&Op(f)==op;
long Now()=>DateTimeOffset.UtcNow.ToUnixTimeMilliseconds();
async Task<NativeClient> Open(int index,string label){
    var owner=owners[index];long at=Now();
    byte[] authBody=JsonSerializer.SerializeToUtf8Bytes(new{account=owner,password=passwords[index],mac=identifiers[index]});
    byte[] reply;
    using(var http=new TcpClient()){
        await http.ConnectAsync(IPAddress.Loopback,AuthHttpHost.Port);
        using var stream=http.GetStream();using var timeout=new CancellationTokenSource(TimeSpan.FromSeconds(20));
        await stream.WriteAsync(Encoding.ASCII.GetBytes($"POST /auth/login HTTP/1.1\r\nHost: localhost\r\nContent-Length: {authBody.Length}\r\nConnection: close\r\n\r\n"),timeout.Token);
        await stream.WriteAsync(authBody,timeout.Token);using var memory=new MemoryStream();await stream.CopyToAsync(memory,timeout.Token);reply=memory.ToArray();
        if(!Encoding.UTF8.GetString(reply).StartsWith("HTTP/1.1 200 "))throw new InvalidDataException("Original HTTP login rejected");
    }
    var c=new NativeClient();await c.Client.ConnectAsync((IPEndPoint)listener.LocalEndpoint);
    using var welcomeTimeout=new CancellationTokenSource(TimeSpan.FromSeconds(20));
    if(!Key(await c.Read(welcomeTimeout.Token),1,1))throw new InvalidDataException("Original welcome missing");
    await c.Send(585,new byte[8].Concat(Encoding.ASCII.GetBytes(identifiers[index])).ToArray(),welcomeTimeout.Token);
    var mid=new List<byte>();Wire.PutU32(mid,(uint)owner.Length);mid.AddRange(Encoding.ASCII.GetBytes(owner));mid.Add(0);Wire.PutU32(mid,0);mid.Add(0);Wire.PutU32(mid,0);Wire.PutU32(mid,512);mid.AddRange(new byte[512+12+2]);
    var login=await c.Exchange(1,mid.ToArray());if(!login.Any(f=>Key(f,1,1)&&f[16]==1))throw new InvalidDataException("Original actual TCP login");
    var roster=await c.Exchange(8,[]);if(!roster.Any(f=>Key(f,0,2)))throw new InvalidDataException("Original roster");
    entries.Add(new{Label=label,Account=owner,Index=index,Response=reply,Now=at});
    return c;
}


JsonNode Globals(object snapshot)=>JsonNode.Parse(JsonSerializer.SerializeToNode(snapshot)!["Globals"]!.GetValue<string>())!;
JsonNode Arad(JsonNode world)=>JsonNode.Parse(world["AdventureAccounts"]![viewer]!["AradState"]!.GetValue<string>())!;
void CheckHeroes(byte[] frame,byte region){
    if(!Key(frame,0,1880)||frame.Length<24)throw new InvalidDataException("Original owned hero region notification");
    int count=BitConverter.ToInt32(frame,20);
    if(count<=0||frame.Length!=24+69*count)throw new InvalidDataException("Original owned member list");
    for(int i=0;i<count;i++)if(frame[24+69*i]!=region)throw new InvalidDataException("Original owned member region not selected");
}
async Task Setup(NativeClient c,string label,ushort opcode,byte[] body){
    long at=Now();var frames=await c.Exchange(opcode,body);
    var selected=frames.Where(f=>Key(f,0,1880)).ToArray();
    if(opcode==4){
        if(!frames.Any(f=>Key(f,1,4)&&f[16]==1)||selected.Length!=1)throw new InvalidDataException("Original C4 hero display");
        CheckHeroes(selected[0],0);
    }
    steps.Add(new{Label=label,Opcode=opcode,Body=body,Now=at,Setup=true,Frames=selected});
}
async Task Exit(NativeClient client){
    using var timeout=new CancellationTokenSource(TimeSpan.FromSeconds(20));
    await client.Send(3,[0],timeout.Token);
    if(!Key(await client.Read(timeout.Token),1,3))throw new InvalidDataException("Original clean owner logout");
    client.Dispose();
    for(int i=0;i<100&&game.IsOnline(first.Id);i++)await Task.Delay(20);
    if(game.IsOnline(first.Id))throw new InvalidDataException("Original owner did not retire");
}
async Task AcquireOriginalGift(NativeClient c){
    await c.Exchange(4,[0,0]);await c.Exchange(1715,new byte[16]);
    var before=Globals(Capture());var state=Arad(before);
    var account=before["AdventureAccounts"]![viewer]!;
    if(state["TutorialGift"]!.GetValue<bool>()||account["Materials"]!["Ticket"]!.GetValue<int>()!=0)
        throw new InvalidDataException("Expected original unclaimed tutorial gift");
    var frames=await c.Exchange(1800,[0]);
    if(!frames.Any(f=>Key(f,1,1800)&&f[16]==1))throw new InvalidDataException("Actual original introduction gift failed");
    var after=Globals(Capture());var newState=Arad(after);
    var latest=after["AdventureAccounts"]![viewer]!;
    state["TutorialGift"]=true;
    if(!JsonNode.DeepEquals(state,newState)||latest["Materials"]!["Ticket"]!.GetValue<int>()!=10)
        throw new InvalidDataException("Actual original introduction receipt not exact");
    account["Materials"]!["Ticket"]=10;account["AradState"]=latest["AradState"]!.DeepClone();
    if(!JsonNode.DeepEquals(before,after))throw new InvalidDataException("Original gift changed unrelated account state");
}
async Task Case(NativeClient c,string label,string name,ushort opcode,byte[] body,byte region,bool success=true){
    var before=Capture();long now=Now();
    var frames=(await c.Exchange(opcode,body)).Where(f=>Key(f,1,opcode)||f[0]==0&&Op(f) is 707 or 708 or 13 or 1878 or 1879 or 1880 or 1882 or 1881 or 1883 or 1884 or 1970 or 1969 or 1763).ToArray();
    if(!success){
        if(frames.Length!=1||!Key(frames[0],1,opcode)||!frames[0].AsSpan(16).SequenceEqual(new byte[]{0,1,0}))
            throw new InvalidDataException("Original invalid region request "+name);
    }else{
        if(opcode==1800){
            if(frames.Length!=3||!Key(frames[0],0,1880)||!Key(frames[1],0,1883)||!Key(frames[2],1,1800)||frames[2][16]!=1)
                throw new InvalidDataException("Original warm region selection order "+name);
        }else if(frames.Length!=14||!Key(frames[^1],1,1395)||frames[^1][16]!=1)
            throw new InvalidDataException("Original warm owner overview "+name);
        CheckHeroes(frames.Single(f=>Key(f,0,1880)),region);
    }
    var after=Capture();
    if(JsonSerializer.Serialize(before)!=JsonSerializer.Serialize(after))throw new InvalidDataException("Original region view mutated physical state "+name);
    steps.Add(new{Label=label,Name=name,Opcode=opcode,Body=body,Now=now,Region=region,Success=success,Frames=frames,Before=before,After=after});
}
void Policy(string name,ushort opcode,byte[] body){
    // This is an explicitly narrower native defense, not a source replay.
    // The actual source session stays in its previously selected legal region.
    steps.Add(new{Label="viewer",Name=name,Opcode=opcode,Body=body,Now=Now(),NativeOnly=true,Success=false,Region=1});
}
// First-floor source lifecycle observation only. All commands go through
// the original loopback listener using the same actual source-created role
// and previously obtained introduction. No private store edits, clock shim,
// grant, fabricated active run, pass activation or successful clear report.
byte[] FirstFloorStart(){
    byte[] body=new byte[68];
    BitConverter.GetBytes(1).CopyTo(body,0); // region
    BitConverter.GetBytes(1).CopyTo(body,4); // original normal first floor
    BitConverter.GetBytes(1u).CopyTo(body,20); // original member server/region
    BitConverter.GetBytes((uint)first.Id).CopyTo(body,24);
    return body;
}
AradAccount ReadAradState(object snapshot)=>JsonSerializer.Deserialize<AradAccount>(
    Globals(snapshot)["AdventureAccounts"]![viewer]!["AradState"]!.GetValue<string>())??
    throw new InvalidDataException("Original Arad state");
void AssertOwnedRun(AradAccount account){
    if(account.ActivePlayer!=first.Id||account.FirstAdventure!=1||account.Campaign.Runs.Count!=1||
        account.Campaign.Runs[0] is not {Dungeon:1,EndsAt:0,Monster:0,Ready:false} run||
        run.Seats.Length!=4||run.Seats[0].Character!=(uint)first.Id||
        run.Seats[0].Mercenary!=0||run.Seats[0].Region!=1||run.Seats.Skip(1).Any(s=>!s.Empty)||
        account.Current is not {Index:0,Name:""} preset||!preset.Seats.SequenceEqual(run.Seats))
        throw new InvalidDataException("Original current owner and normal first-floor run");
}
void AssertNoRun(AradAccount account){
    if(account.ActivePlayer!=0||account.Campaign.Runs.Count!=0)
        throw new InvalidDataException("Original run remained after boundary");
}
void AssertAradOnly(object before,object after,bool changed){
    JsonNode a=JsonSerializer.SerializeToNode(before)!,b=JsonSerializer.SerializeToNode(after)!;
    var aw=Globals(before);var bw=Globals(after);
    aw["AdventureAccounts"]![viewer]!["AradState"]=bw["AdventureAccounts"]![viewer]!["AradState"]!.DeepClone();
    if(!JsonNode.DeepEquals(aw,bw)||!JsonNode.DeepEquals(a["Accounts"],b["Accounts"])||
        !JsonNode.DeepEquals(a["Characters"],b["Characters"])||!JsonNode.DeepEquals(a["Documents"],b["Documents"])||
        b["Revision"]!.GetValue<long>()-a["Revision"]!.GetValue<long>()!=(changed?1:0))
        throw new InvalidDataException("Original first-floor operation changed unrelated physical state");
}
void AssertBoundaryClear(object before,object after){
    var a=ReadAradState(before);AssertOwnedRun(a);
    // MarkAradConnection removes the ordinary run without resetting the
    // selected party, first-adventure flag or earned roster. This fixture
    // runs on the same original source day/week without expedition timers.
    a.Campaign.Runs.Clear();a.ActivePlayer=0;
    var expected=JsonSerializer.SerializeToNode(a);
    var actual=JsonSerializer.SerializeToNode(ReadAradState(after));
    if(!JsonNode.DeepEquals(expected,actual))
        throw new InvalidDataException("Original connection cleanup Arad state mismatch");
    var ba=Globals(before)["AdventureAccounts"]![viewer]!.DeepClone();
    var aa=Globals(after)["AdventureAccounts"]![viewer]!.DeepClone();
    ba["AradState"]=aa["AradState"]!.DeepClone();
    if(!JsonNode.DeepEquals(ba,aa))
        throw new InvalidDataException("Original connection cleanup changed account currency/reward");
}
async Task<object> WaitRetired(){
    for(int i=0;i<250;i++){
        if(!game.IsOnline(first.Id)){
            var after=Capture();var a=ReadAradState(after);
            if(a.ActivePlayer==0&&a.Campaign.Runs.Count==0)return after;
        }
        await Task.Delay(20);
    }
    throw new InvalidDataException("Original owner transport boundary did not clear run");
}
async Task<NativeClient> OpenFirstFloor(string label){
    var c=await Open(0,label);
    await Setup(c,label,4,[0,0]);await Setup(c,label,1715,new byte[16]);
    await Case(c,label,"first-floor-region",1800,[1],1);
    return c;
}
async Task BeginFirstFloor(NativeClient c,string label,string name){
    var before=Capture();var old=ReadAradState(before);AssertNoRun(old);
    if(!old.TutorialGift||old.Campaign.RestUntil.Count!=0)
        throw new InvalidDataException("Original warm introduction and no expedition");
    var hero=old.Roster.Heroes.Single(u=>u.Id==first.Id&&u.Grade==5);
    var actor=AradRoster.Template(hero)??throw new InvalidDataException("Original own hero actor");
    int[] traits=old.Campaign.DailyAttributes[1];
    byte[] body=FirstFloorStart();long at=Now();
    var frames=(await c.Exchange(1793,body)).Where(f=>Key(f,1,1793)||f[0]==0&&Op(f) is 1879 or 1883).ToArray();
    long end=Now();var after=Capture();var next=ReadAradState(after);AssertOwnedRun(next);
    if(frames.Length!=3||!Key(frames[0],0,1879)||!Key(frames[1],0,1883)||
        !Key(frames[2],1,1793)||!frames[2].AsSpan(16).SequenceEqual(new byte[]{1}))
        throw new InvalidDataException("Original first-floor start publication");
    var run=next.Campaign.Runs.Single();
    int matches=traits.Count(t=>actor.Attributes.Contains(t));
    if(run.StartedAt<at/1000||run.StartedAt>end/1000||run.LastAt!=run.StartedAt||
        run.Day!=old.Campaign.Day||run.Week!=old.Campaign.Week||
        run.Power!=hero.Power||run.Matches!=matches||run.MatchedMembers!=(matches>0?1:0)||
        !run.Attributes.SequenceEqual(traits)||run.Buffs.Count!=0||run.Score!=0||run.Rank!=0||run.OnlineSeconds!=0)
        throw new InvalidDataException("Original first-floor runtime fields");
    // Verify exact expected mutation rather than trusting source packet alone.
    old.Campaign.Runs.Add(run);old.Campaign.SessionCoins=0;old.Campaign.LastCleared=0;
    old.Current=new(0,"",run.Seats);old.FirstAdventure=1;old.ActivePlayer=first.Id;
    if(!JsonNode.DeepEquals(JsonSerializer.SerializeToNode(old),JsonSerializer.SerializeToNode(next)))
        throw new InvalidDataException("Original start changed other Arad state");
    AssertAradOnly(before,after,true);
    steps.Add(new{Label=label,Name=name,Opcode=1793,Body=body,Now=at,End=end,Frames=frames,Before=before,After=after,Success=true});
}
async Task RejectRepeatedStart(NativeClient c,string label){
    var before=Capture();AssertOwnedRun(ReadAradState(before));long at=Now();
    byte[] body=FirstFloorStart();
    var frames=(await c.Exchange(1793,body)).Where(f=>Key(f,1,1793)||f[0]==0&&Op(f) is 1879 or 1883).ToArray();
    var after=Capture();
    if(frames.Length!=1||!Key(frames[0],1,1793)||!frames[0].AsSpan(16).SequenceEqual(new byte[]{0,1,0})||
        JsonSerializer.Serialize(before)!=JsonSerializer.Serialize(after))
        throw new InvalidDataException("Original repeated active first-floor start");
    steps.Add(new{Label=label,Name="duplicate-start",Opcode=1793,Body=body,Now=at,Frames=frames,Before=before,After=after,Success=false});
}
async Task EndFirstFloor(NativeClient c,string label,string name,int result,bool success=true){
    var before=Capture();var old=ReadAradState(before);
    if(success)AssertOwnedRun(old);else AssertNoRun(old);
    byte[] body=BitConverter.GetBytes(result);long at=Now();
    var frames=(await c.Exchange(1794,body)).Where(f=>Key(f,1,1794)||f[0]==0&&Op(f) is 1880 or 1882 or 1881).ToArray();
    long end=Now();var after=Capture();
    if(success){
        if(frames.Length!=4||!Key(frames[0],0,1880)||!Key(frames[1],0,1882)||!Key(frames[2],0,1881)||
            !Key(frames[3],1,1794)||frames[3].Length!=35)
            throw new InvalidDataException("Original stop/defeat publication");
        var run=old.Campaign.Runs.Single();var ack=frames[3].AsSpan(16).ToArray();
        int elapsed=BitConverter.ToInt32(ack,3);
        if(!ack.AsSpan(0,3).SequenceEqual(new byte[]{1,0,0})||
            elapsed<Math.Max(0,at/1000-run.StartedAt)||elapsed>end/1000-run.StartedAt||
            !ack.AsSpan(7).SequenceEqual(new byte[12]))
            throw new InvalidDataException("Original non-winning zero reward ACK");
        AssertBoundaryClear(before,after);
        AssertAradOnly(before,after,true);
    }else{
        if(frames.Length!=1||!Key(frames[0],1,1794)||!frames[0].AsSpan(16).SequenceEqual(new byte[]{0,1,0}))
            throw new InvalidDataException("Original stopped run duplicate");
        AssertAradOnly(before,after,false);
        if(JsonSerializer.Serialize(before)!=JsonSerializer.Serialize(after))
            throw new InvalidDataException("Original rejected stop mutated state");
    }
    steps.Add(new{Label=label,Name=name,Opcode=1794,Body=body,Now=at,End=end,Frames=frames,Before=before,After=after,Success=success});
}
async Task RunFirstFloor(object initial){
    // Original real C3/C7/EOF transitions, then actual reconnects. No test
    // directly sets AradState or uses a source private storage action.
    using(var active=await OpenFirstFloor("play")){
        await BeginFirstFloor(active,"play","normal-start");
        await RejectRepeatedStart(active,"play");
        await EndFirstFloor(active,"play","normal-stop",2);
        await EndFirstFloor(active,"play","duplicate-stop",2,false);
        await BeginFirstFloor(active,"play","defeat-start");
        await EndFirstFloor(active,"play","normal-defeat",0);
        await BeginFirstFloor(active,"play","roster-start");
        var before=Capture();long at=Now();
        var roster=await active.Exchange(7,[]);
        if(!roster.Any(f=>Key(f,1,7)&&f[16]==1))throw new InvalidDataException("Original C7 return");
        var after=await WaitRetired();AssertBoundaryClear(before,after);
        steps.Add(new{Label="play",Name="roster-cancel",Opcode=7,Body=Array.Empty<byte>(),Now=at,Frames=roster.Where(f=>Key(f,1,7)).ToArray(),Before=before,After=after,Boundary=true});
        await Setup(active,"play",4,[0,0]);await Setup(active,"play",1715,new byte[16]);
        AssertNoRun(ReadAradState(Capture()));
        await Case(active,"play","first-floor-region",1800,[1],1);
        await BeginFirstFloor(active,"play","clean-exit-start");
        before=Capture();at=Now();await Exit(active);after=await WaitRetired();AssertBoundaryClear(before,after);
        steps.Add(new{Label="play",Name="clean-exit-cancel",Opcode=3,Body=new byte[]{0},Now=at,Before=before,After=after,Boundary=true});
    }
    using(var reconnect=await OpenFirstFloor("after-clean")){
        AssertNoRun(ReadAradState(Capture()));
        await BeginFirstFloor(reconnect,"after-clean","transport-exit-start");
        var before=Capture();long at=Now();reconnect.Dispose();
        var after=await WaitRetired();AssertBoundaryClear(before,after);
        steps.Add(new{Label="after-clean",Name="transport-exit-cancel",Opcode=0,Body=Array.Empty<byte>(),Now=at,Before=before,After=after,Boundary=true});
    }
    using(var fresh=await OpenFirstFloor("after-transport")){
        AssertNoRun(ReadAradState(Capture()));
        await BeginFirstFloor(fresh,"after-transport","reconnect-start");
        await EndFirstFloor(fresh,"after-transport","reconnect-stop",2);
        await Exit(fresh);
    }
    AssertNoRun(ReadAradState(Capture()));
    File.WriteAllBytes(output,JsonSerializer.SerializeToUtf8Bytes(new{
        SourceCommit=Pin,RustCommit=rust,Initial=initial,Settings=settings,Entries=entries,Steps=steps,
        GiftObtained=true,FirstFloor=true,Complete=true
    }));
    Console.WriteLine("CSHARP_ARAD_FIRST_FLOOR_PASS source-start-stop-defeat=true C7=true C3=true transport=true reconnect=true rewards=false");
}

// F189 optional original-only: no formed team, no active/ready conquest.
// The generated own role really obtained the existing ordinary C1800
// introduction; no simulated raid, no roster grant or seeded campaign.
void ConquestNoTeamRun(object snapshot,int day){
    var state=ReadAradState(snapshot);AssertNoRun(state);
    var accounts=Globals(snapshot)["AdventureAccounts"]!.AsObject();
    var account=accounts[viewer]!;
    var campaign=state.Campaign;
    if(accounts.Count!=1||!state.TutorialGift||state.Recruited||state.FirstAdventure!=0||
        state.Current!=null||state.Roster.Heroes.Count!=1||
        !state.Roster.Heroes.Any(u=>u.Id==first.Id&&u.Grade==5)||
        state.Roster.Mercenaries.Count!=0||state.Roster.Presets.Count!=0||
        campaign.ConquerArea!=0||campaign.Cleared.Count!=0||campaign.SettledConquests.Count!=0||
        campaign.Claims.Count!=0||campaign.RestUntil.Count!=0||campaign.RestCount.Count!=0||
        account["Materials"]!["Ticket"]!.GetValue<int>()!=10||account["Coins"]!.GetValue<int>()!=0||
        CharStore.AdventureServiceDay()!=day)
        throw new InvalidDataException("Original current introduction without team or conquest run required");
}
byte[] ConquestRefusalRequest(ushort op){
    // Fixed original ordinary first conquest directory, never mint a run.
    // Eight zero seats are genuinely empty (the source reads these as
    // AradSeat.Empty); an empty team cannot satisfy the source party size.
    var raid=AradCampaign.Resolve(30001)?.Raid;
    if(raid is not {Area:1,PartySize:4})throw new InvalidDataException("Original first conquest catalogue");
    byte[] body=op==1833?new byte[104]:op is 1834 or 1835?new byte[8]:
        throw new InvalidDataException("Fixed conquest refusal operation");
    BitConverter.GetBytes(raid.Area).CopyTo(body,0);
    BitConverter.GetBytes(raid.Id).CopyTo(body,4);
    if(op==1833)
        for(int i=0;i<8;i++)
            if(!Packets.ReadAradSeat(body.AsSpan(8+i*12,12)).Empty)
                throw new InvalidDataException("Original empty team wire");
    return body;
}
async Task ConquestRefusal(NativeClient c,string stage,ushort op,int day,object baseline,List<object> receipts){
    Console.WriteLine("CSHARP_ARAD_CONQUEST_NO_RUN_STAGE:"+stage);
    if(!game.IsOnline(first.Id)||CharStore.AdventureServiceDay()!=day)
        throw new InvalidDataException("Actual current source own role required");
    var before=Capture();ConquestNoTeamRun(before,day);
    if(JsonSerializer.Serialize(before)!=JsonSerializer.Serialize(baseline))
        throw new InvalidDataException("Current source no-team baseline changed");
    var frames=await c.Exchange(op,ConquestRefusalRequest(op));
    if(frames.Length!=1||!Key(frames[0],1,op)||frames[0][15]!=0||
        !frames[0].AsSpan(16).SequenceEqual(new byte[]{0,1,0}))
        throw new InvalidDataException("Original no-team/no-run exact Fail1 only");
    var after=Capture();ConquestNoTeamRun(after,day);
    if(JsonSerializer.Serialize(before)!=JsonSerializer.Serialize(after)||!game.IsOnline(first.Id))
        throw new InvalidDataException("Source refused conquest changed physical state or owner");
    receipts.Add(new{Stage=stage,Opcode=op,BodyLength=frames[0].Length-16,
        Sha256=Convert.ToHexString(System.Security.Cryptography.SHA256.HashData(frames[0].AsSpan(16))).ToLowerInvariant()});
}
async Task<NativeClient> ConquestReady(string label,int day,object baseline){
    var c=await Open(0,label);
    var selected=await c.Exchange(4,[0,0]);
    var heroes=selected.Where(f=>Key(f,0,1880)).ToArray();
    if(!selected.Any(f=>Key(f,1,4)&&f[16]==1)||heroes.Length!=1)
        throw new InvalidDataException("Original current own C4 hero display");
    CheckHeroes(heroes[0],0);
    var ready=await c.Exchange(1715,new byte[16]);
    if(!ready.Any(f=>Key(f,1,1715)&&f[16]==1)||!game.IsOnline(first.Id))
        throw new InvalidDataException("Original current own C4/C1715 readiness");
    var town=selected.Concat(ready).LastOrDefault(f=>Key(f,0,23));
    if(town==null||town.Length!=29||town[15]!=0||
        BinaryPrimitives.ReadUInt16LittleEndian(town.AsSpan(16))!=checked((ushort)first.Id)||
        BinaryPrimitives.ReadUInt32LittleEndian(town.AsSpan(18))!=38||town[22]!=1)
        throw new InvalidDataException("Original observed own Seria38/1 current N23");
    await Case(c,label,"current-no-team-overview",1395,BitConverter.GetBytes((ushort)first.Id),0);
    var after=Capture();ConquestNoTeamRun(after,day);
    if(JsonSerializer.Serialize(baseline)!=JsonSerializer.Serialize(after))
        throw new InvalidDataException("Original no-team owner view changed durable state");
    return c;
}
async Task RunConquestNoRun(object initial){
    int day=CharStore.AdventureServiceDay();ConquestNoTeamRun(initial,day);
    var receipts=new List<object>(9);
    using(var active=await ConquestReady("conquest-first",day,initial)){
        await ConquestRefusal(active,"no-team-start",1833,day,initial,receipts);
        await ConquestRefusal(active,"no-run-cancel",1834,day,initial,receipts);
        await ConquestRefusal(active,"no-run-settle",1835,day,initial,receipts);
        await ConquestRefusal(active,"repeat-no-team-start",1833,day,initial,receipts);
        await ConquestRefusal(active,"repeat-no-run-cancel",1834,day,initial,receipts);
        await ConquestRefusal(active,"repeat-no-run-settle",1835,day,initial,receipts);
        await Exit(active);
    }
    using(var fresh=await ConquestReady("conquest-fresh",day,initial)){
        await ConquestRefusal(fresh,"fresh-no-team-start",1833,day,initial,receipts);
        await ConquestRefusal(fresh,"fresh-no-run-cancel",1834,day,initial,receipts);
        await ConquestRefusal(fresh,"fresh-no-run-settle",1835,day,initial,receipts);
        await Exit(fresh);
    }
    var final=Capture();ConquestNoTeamRun(final,day);
    if(game.IsOnline(first.Id)||receipts.Count!=9||JsonSerializer.Serialize(initial)!=JsonSerializer.Serialize(final))
        throw new InvalidDataException("Original no-team refusal final physical equality");
    if(!OperatingSystem.IsLinux())throw new InvalidDataException("Private source receipt requires Linux");
    // Only fixed post-assert failure digests. No raw identity, state,
    // source roster snapshot, assets, auth or packet bytes leave the fixture.
    byte[] bytes=JsonSerializer.SerializeToUtf8Bytes(new{SourceCommit=Pin,RustCommit=rust,ServiceDay=day,
        Scope="F189 original no-team no-run conquest refusal only",Cases=receipts});
    if(bytes.Length>8192)throw new InvalidDataException("Bounded source refusal receipt");
    using var result=new FileStream(output,new FileStreamOptions{Mode=FileMode.CreateNew,Access=FileAccess.Write,
        Share=FileShare.None,UnixCreateMode=UnixFileMode.UserRead|UnixFileMode.UserWrite});
    result.Write(bytes);result.Flush(true);
    Console.WriteLine("CSHARP_ARAD_CONQUEST_NO_RUN_PASS real_intro=1 real_auth=3 source_C1833=3 source_C1834=3 source_C1835=3 exact_fail1=9 no_team_run_claim_reward=true no_player_write=true");
}

// Original source-only F187: current account really acquired its ordinary
// introduction via the existing actual C1800 preparation above. No Gabriel
// encounter was run: never invent, import or reroll an offer, no paid action.
// A known original catalogue item is submitted only as rejected input to the
// genuinely closed store. C1804 also fails when already closed. Not a claim
// of a previously open quote, real purchase, successful close or reopening.
void ClosedGabriel(object snapshot,int day){
    var state=ReadAradState(snapshot);
    AssertNoRun(state);
    var world=Globals(snapshot);
    var accounts=world["AdventureAccounts"]!.AsObject();
    var account=accounts[viewer]!;
    int campaignDay=checked((int)((DateTimeOffset.UtcNow.ToUnixTimeSeconds()+7200)/86400));
    var campaign=state.Campaign;
    if(state.Current!=null||state.Recruited||state.FirstAdventure!=0||
        state.Roster.Heroes.Count!=1||!state.Roster.Heroes.Any(u=>u.Id==first.Id&&u.Grade==5&&u.Job==9&&u.Grow==1)||
        state.Roster.Mercenaries.Count!=0||state.Roster.Presets.Count!=0||
        campaign.Day!=campaignDay||campaign.Week!=campaignDay/7||campaign.ConquerArea!=0||
        campaign.Cleared.Count!=0||campaign.SettledConquests.Count!=0||campaign.Claims.Count!=0||
        campaign.RestCount.Count!=0||campaign.RestUntil.Count!=0||account["LoginDay"]!.GetValue<int>()!=day)
        throw new InvalidDataException("Original retained ordinary no-team/no-run prior");
    if(accounts.Count!=1||!state.TutorialGift||state.Gabriel.Open||state.Gabriel.Item!=0||
        state.Gabriel.Sold||state.Gabriel.Opens!=0||state.Gabriel.Day!=day||
        account["Materials"]!["Ticket"]!.GetValue<int>()!=10||account["Coins"]!.GetValue<int>()!=0||
        CharStore.AdventureServiceDay()!=day)
        throw new InvalidDataException("Actual prior introduction, source default closed Gabriel and own no-coin state required");
}
byte[] GabrielNotice(byte mode){
    byte[] raw=Encoding.GetEncoding(54936).GetBytes("加百列的这件商品已不可购买，请重新查看商店。");
    return [mode,..BitConverter.GetBytes(raw.Length),..raw];
}
async Task GabrielRefusal(NativeClient c,string label,ushort opcode,int day,object baseline,List<object> receipts){
    Console.WriteLine("CSHARP_GABRIEL_CLOSED_STAGE:"+label);
    if(!game.IsOnline(first.Id)||CharStore.AdventureServiceDay()!=day)
        throw new InvalidDataException("Actual source current own role required");
    object before=Capture();ClosedGabriel(before,day);
    if(JsonSerializer.Serialize(before)!=JsonSerializer.Serialize(baseline))
        throw new InvalidDataException("Source closed Gabriel prior physical state changed");
    // Fixed original catalogue row 10319284 is never inserted or offered;
    // only the actual source closed rejection is requested.
    byte[] body=opcode==1803?BitConverter.GetBytes(10319284u):[];
    var frames=await c.Exchange(opcode,body);
    if(frames.Length!=(opcode==1803?3:1)||!Key(frames[0],1,opcode)||
        frames[0][15]!=0||!frames[0].AsSpan(16).SequenceEqual(new byte[]{0,1,0}))
        throw new InvalidDataException("Exact source Fail1 order");
    if(opcode==1803&&(!Key(frames[1],0,488)||!Key(frames[2],0,488)||
        frames[1][15]!=0||frames[2][15]!=0||
        !frames[1].AsSpan(16).SequenceEqual(GabrielNotice(2))||
        !frames[2].AsSpan(16).SequenceEqual(GabrielNotice(3))))
        throw new InvalidDataException("Exact original current own closed-shop feedback");
    object after=Capture();ClosedGabriel(after,day);
    if(JsonSerializer.Serialize(before)!=JsonSerializer.Serialize(after)||!game.IsOnline(first.Id))
        throw new InvalidDataException("Original closed Gabriel rejection mutated state");
    // Post-assert fixed deterministic refusal digest only. No role, wallet,
    // mailbox, original packet, auth response or source fixture export.
    receipts.Add(new{Stage=label,Opcode=opcode,Frames=frames.Select(f=>new{Category=f[0],Opcode=Op(f),
        BodyLength=f.Length-16,Sha256=Convert.ToHexString(SHA256.HashData(f.AsSpan(16))).ToLowerInvariant()}).ToArray()});
}
async Task<NativeClient> GabrielReady(string label,int day,object baseline){
    var c=await Open(0,label);
    var selected=await c.Exchange(4,[0,0]);
    var heroes=selected.Where(f=>Key(f,0,1880)).ToArray();
    if(!selected.Any(f=>Key(f,1,4)&&f[16]==1)||heroes.Length!=1)
        throw new InvalidDataException("Original current own C4 hero display");
    CheckHeroes(heroes[0],0);
    var ready=await c.Exchange(1715,new byte[16]);
    if(!ready.Any(f=>Key(f,1,1715)&&f[16]==1)||!game.IsOnline(first.Id))
        throw new InvalidDataException("Actual own ordinary C4/C1715 source ready");
    var town=selected.Concat(ready).LastOrDefault(f=>Key(f,0,23));
    if(town==null||town.Length!=29||town[15]!=0||
        BinaryPrimitives.ReadUInt16LittleEndian(town.AsSpan(16))!=checked((ushort)first.Id)||
        BinaryPrimitives.ReadUInt32LittleEndian(town.AsSpan(18))!=38||town[22]!=1)
        throw new InvalidDataException("Original observed own Seria38/1 current N23");
    await Case(c,label,"current-owner-overview",1395,BitConverter.GetBytes((ushort)first.Id),0);
    var image=Capture();ClosedGabriel(image,day);
    if(JsonSerializer.Serialize(baseline)!=JsonSerializer.Serialize(image))
        throw new InvalidDataException("Actual source reselect changed prior closed Gabriel state");
    return c;
}
async Task RunGabrielClosed(object initial){
    Encoding.RegisterProvider(CodePagesEncodingProvider.Instance);
    int day=CharStore.AdventureServiceDay();ClosedGabriel(initial,day);
    var receipts=new List<object>(6);
    using(var active=await GabrielReady("gabriel-first",day,initial)){
        await GabrielRefusal(active,"closed-buy",1803,day,initial,receipts);
        await GabrielRefusal(active,"closed-close",1804,day,initial,receipts);
        await GabrielRefusal(active,"closed-buy-repeat",1803,day,initial,receipts);
        await GabrielRefusal(active,"closed-close-repeat",1804,day,initial,receipts);
        await Exit(active);
    }
    using(var fresh=await GabrielReady("gabriel-fresh",day,initial)){
        await GabrielRefusal(fresh,"fresh-closed-buy",1803,day,initial,receipts);
        await GabrielRefusal(fresh,"fresh-closed-close",1804,day,initial,receipts);
        await Exit(fresh);
    }
    var final=Capture();ClosedGabriel(final,day);
    if(game.IsOnline(first.Id)||receipts.Count!=6||JsonSerializer.Serialize(initial)!=JsonSerializer.Serialize(final))
        throw new InvalidDataException("Final source actual closed owner has no changed durable state");
    if(!OperatingSystem.IsLinux())throw new InvalidDataException("Private source receipt requires Linux");
    byte[] bytes=JsonSerializer.SerializeToUtf8Bytes(new{SourceCommit=Pin,RustCommit=rust,ServiceDay=day,
        Scope="F187 source closed default shop refusal only",Cases=receipts});
    if(bytes.Length>8192)throw new InvalidDataException("Bounded fixed refusal receipt");
    using var result=new FileStream(output,new FileStreamOptions{Mode=FileMode.CreateNew,Access=FileAccess.Write,
        Share=FileShare.None,UnixCreateMode=UnixFileMode.UserRead|UnixFileMode.UserWrite});
    result.Write(bytes);result.Flush(true);
    Console.WriteLine("CSHARP_GABRIEL_CLOSED_PASS real_intro=1 real_auth=3 source_C1803=3 source_C1804=3 exact_fail1=6 private_feedback=6 no_shop_quote_encounter_payment_reward=true no_player_write=true");
}

try{
    using(var prepared=await Open(0,"prepare")){await AcquireOriginalGift(prepared);await Exit(prepared);}
    entries.Clear();var initial=Capture();
    if(firstFloor){await RunFirstFloor(initial);return;}
    if(conquestNoRun){await RunConquestNoRun(initial);return;}
    if(gabrielClosed){await RunGabrielClosed(initial);return;}
    using var v=await Open(0,"viewer");
    await Setup(v,"viewer",4,[0,0]);await Setup(v,"viewer",1715,new byte[16]);
    await Case(v,"viewer","initial-owner",1395,BitConverter.GetBytes((ushort)first.Id),0);
    await Case(v,"viewer","region-one",1800,[1],1);
    Policy("unknown-nine",1800,[9]);Policy("unknown-max",1800,[255]);
    Policy("nondefault-login-reward",1805,[]);
    Policy("nondefault-skill-write",1795,[4,0,0,0,0,0]);
    Policy("nondefault-weekly-write",783,[255,255,255,255,255]);
    await Case(v,"viewer","owner-one",1395,[0,0],1);
    await Case(v,"viewer","region-two",1800,[2],2);
    await Case(v,"viewer","repeat-two",1800,[2],2);
    await Case(v,"viewer","owner-two",1395,[255,255],2);
    await Case(v,"viewer","region-eight",1800,[8],8);
    await Case(v,"viewer","owner-eight",1395,BitConverter.GetBytes((ushort)first.Id),8);
    await Case(v,"viewer","malformed",1800,[],8,false);
    await Case(v,"viewer","owner-still-eight",1395,[0,0],8);
    await Case(v,"viewer","return-default",1800,[0],0);
    await Case(v,"viewer","owner-default",1395,[0,0],0);
    await Case(v,"viewer","region-before-roster",1800,[1],1);
    await Setup(v,"viewer",7,[]);await Setup(v,"viewer",4,[0,0]);await Setup(v,"viewer",1715,new byte[16]);
    await Case(v,"viewer","roster-reset",1395,[0,0],0);
    await Case(v,"viewer","region-before-exit",1800,[2],2);
    await Exit(v);
    steps.Add(new{Label="viewer",Opcode=0,Body=Array.Empty<byte>(),Now=Now(),Disconnect=true});
    using var fresh=await Open(0,"viewer-fresh");
    await Setup(fresh,"viewer-fresh",4,[0,0]);await Setup(fresh,"viewer-fresh",1715,new byte[16]);
    await Case(fresh,"viewer-fresh","fresh-reset",1395,[0,0],0);
    await Case(fresh,"viewer-fresh","fresh-default-repeat",1800,[0],0);
    int sourceCases=steps.Count(s=>JsonSerializer.SerializeToElement(s).TryGetProperty("Before",out _));
    if(sourceCases!=17)throw new InvalidDataException("Missing real source region cases");
    File.WriteAllBytes(output,JsonSerializer.SerializeToUtf8Bytes(new{SourceCommit=Pin,RustCommit=rust,Initial=initial,Settings=settings,Entries=entries,Steps=steps,GiftObtained=true,Cases=sourceCases,Complete=true}));
    Console.WriteLine("CSHARP_ARAD_REGION_PASS cases=17 gift-source=true no-writes=true region-view=true");
}finally{auth.Stop();stop.Cancel();listener.Stop();await authLoop;await gameLoop;}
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
