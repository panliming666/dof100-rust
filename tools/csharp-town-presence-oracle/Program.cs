using System.Buffers.Binary;
using System.Net;
using System.Net.Sockets;
using System.Text;
using System.Text.Json;
using System.Text.Json.Nodes;
using System.Text.RegularExpressions;
using System.Reflection;
using FreshRoot;
using MySqlConnector;
const string Pin="68d38fbd5e2a26e6cbef6a500325a27299ddac1f";
string rust=Environment.GetEnvironmentVariable("RUST_COMMIT")??"";
if(args.Length!=1||Environment.GetEnvironmentVariable("SOURCE_COMMIT")!=Pin||!Regex.IsMatch(rust,"^[0-9a-f]{40}$"))throw new InvalidDataException("Source and native commit pins required");
string connection=Environment.GetEnvironmentVariable("CN100_MYSQL_CONNECTION")??throw new InvalidDataException("Dedicated database required");
var options=new MySqlConnectionStringBuilder(connection);
if(options.Server!="127.0.0.1"||options.Port!=33360||options.UserID!="cn100_audit"||string.IsNullOrEmpty(options.Password)||!Regex.IsMatch(options.Database,"^dnf100_town_presence_source_[0-9]+$"))throw new InvalidDataException("Dedicated loopback fixture required");
string output=Path.GetFullPath(args[0]),dir=Path.GetDirectoryName(output)!;
Directory.CreateDirectory(dir);
var cfg=new AppConfig();CharStore.InitializeMySql(cfg);
var log=new FileLog(Path.Combine(dir,"presence-source-log"));
var store=new CharStore(cfg,log,Path.Combine(dir,"presence-source-world"));
if(store.Counts()!=(0,0)||!store.CreateAccount("tcp_account","tcp-test-only")||!store.CreateAccount("foreign_account","tcp-test-only"))throw new InvalidDataException("Source accounts required");
var row=store.CreateCharacter("tcp_account","城镇甲",9,0,CharStore.NormalizeCareer(9,1))??throw new InvalidDataException("Source first role");
var sibling=store.CreateCharacter("tcp_account","城镇乙",9,1,CharStore.NormalizeCareer(9,1))??throw new InvalidDataException("Source sibling role");
var foreign=store.CreateCharacter("foreign_account","城镇丙",9,0,CharStore.NormalizeCareer(9,1))??throw new InvalidDataException("Source foreign role");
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
var initial=Capture();
var pending=new AuthPending();var auth=new AuthHttpHost(store,log,pending);
using var stop=new CancellationTokenSource();var authLoop=auth.RunAsync(stop.Token);
var listener=new TcpListener(IPAddress.Loopback,0);listener.Start();
var game=new GameServer(cfg,store,log,pending);
var defaults=game.Activities.Read();
var settings=game.Activities.Update(defaults.Revision,true,defaults.Events.Select(e=>e with{Enabled=false}).ToArray());
var gameLoop=game.RunAsync(listener,stop.Token);
var sessions=new List<object>();var cases=new List<object>();var partyCases=new List<object>();var membershipCases=new List<object>();var endpointCases=new List<object>();var scenePartyCases=new List<object>();
static ushort Opcode(byte[] f)=>BinaryPrimitives.ReadUInt16LittleEndian(f.AsSpan(1));
async Task<NativeClient> Open(string account,string label)
{
    byte[] loginBody=JsonSerializer.SerializeToUtf8Bytes(new{account,password="tcp-test-only",mac="aabbccddee10"});
    byte[] loginReply;
    using(var http=new TcpClient())
    {
        await http.ConnectAsync(IPAddress.Loopback,AuthHttpHost.Port);
        using var stream=http.GetStream();using var timeout=new CancellationTokenSource(TimeSpan.FromSeconds(20));
        byte[] head=Encoding.ASCII.GetBytes($"POST /auth/login HTTP/1.1\r\nHost: localhost\r\nContent-Length: {loginBody.Length}\r\nConnection: close\r\n\r\n");
        await stream.WriteAsync(head,timeout.Token);await stream.WriteAsync(loginBody,timeout.Token);
        using var memory=new MemoryStream();await stream.CopyToAsync(memory,timeout.Token);loginReply=memory.ToArray();
        if(!Encoding.UTF8.GetString(loginReply).StartsWith("HTTP/1.1 200 "))throw new InvalidDataException("Original HTTP login rejected");
    }
    var c=new NativeClient();await c.Client.ConnectAsync((IPEndPoint)listener.LocalEndpoint);
    using var welcomeTimeout=new CancellationTokenSource(TimeSpan.FromSeconds(20));
    var welcome=await c.Read(welcomeTimeout.Token);
    if(welcome[0]!=1||Opcode(welcome)!=1)throw new InvalidDataException("Source welcome missing");
    await c.Send(585,new byte[8].Concat(Encoding.ASCII.GetBytes("aabbccddee10")).ToArray(),welcomeTimeout.Token);
    var mid=new List<byte>();Wire.PutU32(mid,(uint)account.Length);mid.AddRange(Encoding.ASCII.GetBytes(account));mid.Add(0);Wire.PutU32(mid,0);mid.Add(0);Wire.PutU32(mid,0);Wire.PutU32(mid,512);mid.AddRange(new byte[512+12+2]);
    var login=await c.Exchange(1,mid.ToArray());if(!login.Any(f=>f[0]==1&&Opcode(f)==1&&f[16]==1))throw new InvalidDataException("Source TCP login rejected");
    var roster=await c.Exchange(8,[]);if(!roster.Any(f=>Opcode(f)==2))throw new InvalidDataException("Source roster missing");
    sessions.Add(new{Account=account,Label=label,Peer=BinaryPrimitives.ReadUInt32LittleEndian(welcome.AsSpan(21,4)),LoginBody=loginBody,LoginReply=loginReply,RosterFrames=roster.Where(f=>Opcode(f)==108).ToArray()});
    return c;
}
byte[] Area(uint town,byte area,ushort x,ushort y,byte dir=5){var b=new byte[20];BitConverter.GetBytes(town).CopyTo(b,0);b[4]=area;BitConverter.GetBytes(x).CopyTo(b,5);BitConverter.GetBytes(y).CopyTo(b,7);b[9]=dir;return b;}
byte[] Move(ushort x,ushort y,byte dir=5){var b=new byte[7];BitConverter.GetBytes(x).CopyTo(b,0);BitConverter.GetBytes(y).CopyTo(b,2);b[4]=dir;return b;}
async Task Case(NativeClient c,string label,string title,ushort op,byte[] body)
{
    var now=DateTimeOffset.UtcNow.ToUnixTimeMilliseconds();
    var before=Capture();var frames=op==637?await c.Probe():await c.Exchange(op,body);
    var after=Capture();
    // C4 and C7 have unrelated own actor/roster frames; use only the later
    // recipient barrier for peer deliveries; C36 own area is included.
    byte[][] scoped=op is 4 or 7 ? [] : frames.Where(f=>f[0]==0&&(Opcode(f) is 2 or 6 or 22 or 23 or 24)).ToArray();
    cases.Add(new{Name=title,Label=label,Opcode=op,Body=body,Now=now,Frames=scoped,Before=before,After=after});
}
byte[] PartyRequest(int target,byte kind=0,uint context=12){var b=new byte[13];BitConverter.GetBytes((ushort)target).CopyTo(b,0);b[2]=kind;BitConverter.GetBytes(kind==15?0u:context).CopyTo(b,3);return b;}
byte[] PartyRefuse(int owner,uint choice=1,ushort? longReason=null){var b=new byte[longReason.HasValue?9:7];BitConverter.GetBytes((ushort)owner).CopyTo(b,0);BitConverter.GetBytes(longReason.HasValue?0u:choice).CopyTo(b,3);if(longReason.HasValue)BitConverter.GetBytes(longReason.Value).CopyTo(b,7);return b;}
async Task PartyCase(NativeClient client,string label,string name,ushort opcode,byte[] body,params (byte Class,ushort Op)[] expected)
{
    var now=DateTimeOffset.UtcNow.ToUnixTimeMilliseconds();var before=Capture();
    var frames=opcode==637?await client.Probe():await client.Exchange(opcode,body);
    var after=Capture();
    var scoped=frames.Where(f=>f[0]==0&&Opcode(f) is 7 or 8 or 9 || f[0]==1&&Opcode(f) is 10 or 11).ToArray();
    if(!scoped.Select(f=>(f[0],Opcode(f))).SequenceEqual(expected))throw new InvalidDataException($"Party source {name}: {string.Join(",",scoped.Select(f=>$"{f[0]}:{Opcode(f)}:{Convert.ToHexString(f.AsSpan(16))}"))}");
    if(opcode is 10 or 11 or 637 && JsonSerializer.Serialize(before)!=JsonSerializer.Serialize(after))throw new InvalidDataException($"Party source {name}: unexpected SQL commit");
    partyCases.Add(new{Name=name,Label=label,Opcode=opcode,Body=body,Now=now,Frames=scoped,Before=before,After=after});
}
async Task MembershipCase(NativeClient client,string label,string name,ushort opcode,byte[] body,params (byte Class,ushort Op)[] expected)
{
    var now=DateTimeOffset.UtcNow.ToUnixTimeMilliseconds();var before=Capture();
    var frames=opcode==637?await client.Probe():await client.Exchange(opcode,body);
    var after=Capture();
    var scoped=frames.Where(f=>f[0]==0&&Opcode(f) is 7 or 8 or 9 or 11 or 26 || f[0]==1&&Opcode(f) is 10 or 11 or 12 or 13).ToArray();
    if(!scoped.Select(f=>(f[0],Opcode(f))).SequenceEqual(expected))throw new InvalidDataException($"Membership source {name}: {string.Join(",",scoped.Select(f=>$"{f[0]}:{Opcode(f)}:{Convert.ToHexString(f.AsSpan(16))}"))}");
    if(opcode is 10 or 11 or 12 or 13 or 637 && JsonSerializer.Serialize(before)!=JsonSerializer.Serialize(after))throw new InvalidDataException($"Membership source {name}: unexpected SQL commit");
    membershipCases.Add(new{Name=name,Label=label,Opcode=opcode,Body=body,Now=now,Frames=scoped,Before=before,After=after});
}
byte[] UdpReport(byte kind,byte addressTail0,byte addressTail1,ushort port,uint size,bool shortForm=false,bool invalidTail=false)
{
    byte[] body=new byte[shortForm?19:31];body[0]=kind;
    new byte[]{127,0,0,addressTail0}.CopyTo(body,1);new byte[]{127,0,0,addressTail1}.CopyTo(body,5);
    BitConverter.GetBytes(port).CopyTo(body,9);BitConverter.GetBytes(size).CopyTo(body,11);
    BitConverter.GetBytes(invalidTail?11:body.Length-19).CopyTo(body,15);
    if(!shortForm)Encoding.ASCII.GetBytes("aabbccddee10").CopyTo(body,19);
    return body;
}
async Task EndpointCase(NativeClient client,string label,string name,ushort opcode,byte[] body,params (byte Class,ushort Op)[] expected)
{
    var now=DateTimeOffset.UtcNow.ToUnixTimeMilliseconds();var before=Capture();
    var frames=opcode==637?await client.Probe():await client.Exchange(opcode,body);
    var after=Capture();
    var scoped=frames.Where(f=>f[0]==0&&Opcode(f) is 7 or 8 or 9 or 11 or 26 || f[0]==1&&Opcode(f) is 2 or 10 or 11 or 12 or 13).ToArray();
    if(!scoped.Select(f=>(f[0],Opcode(f))).SequenceEqual(expected))throw new InvalidDataException($"Endpoint source {name}: {string.Join(",",scoped.Select(f=>$"{f[0]}:{Opcode(f)}:{Convert.ToHexString(f.AsSpan(16))}"))}");
    if(opcode is 2 or 10 or 11 or 12 or 13 or 637 && JsonSerializer.Serialize(before)!=JsonSerializer.Serialize(after))throw new InvalidDataException($"Endpoint source {name}: unexpected SQL commit");
    endpointCases.Add(new{Name=name,Label=label,Opcode=opcode,Body=body,Now=now,Frames=scoped,Before=before,After=after});
}
async Task ScenePartyCase(NativeClient client,string label,string name,ushort opcode,byte[] body,params (byte Class,ushort Op)[] expected)
{
    var now=DateTimeOffset.UtcNow.ToUnixTimeMilliseconds();var before=Capture();
    var frames=opcode==637?await client.Probe():await client.Exchange(opcode,body);
    var after=Capture();
    var scoped=frames.Where(f=>f[0]==0&&Opcode(f) is 2 or 6 or 7 or 9 or 11 or 22 or 23 or 24 or 26 or 153 || f[0]==1&&Opcode(f) is 10 or 11 or 13).ToArray();
    if(!scoped.Select(f=>(f[0],Opcode(f))).SequenceEqual(expected))throw new InvalidDataException($"Scene party source {name}: {string.Join(",",scoped.Select(f=>$"{f[0]}:{Opcode(f)}:{Convert.ToHexString(f.AsSpan(16,Math.Min(64,f.Length-16)))}"))}");
    if(opcode!=36 && JsonSerializer.Serialize(before)!=JsonSerializer.Serialize(after))throw new InvalidDataException($"Scene party source {name}: unexpected SQL commit");
    scenePartyCases.Add(new{Name=name,Label=label,Opcode=opcode,Body=body,Now=now,Frames=scoped,Before=before,After=after});
}
try
{
    using var owner=await Open("tcp_account","owner");
    using var privatePeer=await Open("tcp_account","private");
    using var alien=await Open("foreign_account","alien");
    await Case(owner,"owner","owner-private-entry",4,[0,0]);
    await Case(privatePeer,"private","sibling-private-entry",4,[1,0]);
    await Case(alien,"alien","alien-private-entry",4,[0,0]);
    await Case(owner,"owner","private-no-other-actor",637,[]);
    await Case(privatePeer,"private","private-sibling-no-actor",637,[]);
    await Case(alien,"alien","private-alien-no-actor",637,[]);
    await Case(owner,"owner","owner-public",36,Area(38,0,622,196));
    await Case(alien,"alien","alien-public",36,Area(38,0,630,200));
    await Case(owner,"owner","owner-receives-alien",637,[]);
    await Case(privatePeer,"private","private-no-public-actor",637,[]);
    await Case(owner,"owner","owner-movement",35,Move(650,210,2));
    await Case(alien,"alien","alien-receives-movement",637,[]);
    await Case(privatePeer,"private","private-no-movement",637,[]);
    await Case(owner,"owner","owner-returns-private",36,Area(38,1,450,234));
    await Case(alien,"alien","alien-receives-leave",637,[]);
    await Case(owner,"owner","owner-rejoins-public",36,Area(38,0,622,196));
    await Case(alien,"alien","alien-receives-rejoin",637,[]);
    await Case(owner,"owner","owner-roster",7,[]);
    await Case(alien,"alien","alien-receives-roster-leave",637,[]);
    await Case(owner,"owner","owner-reselect",4,[0,0]);
    await Case(owner,"owner","owner-reselect-public",36,Area(38,0,622,196));
    await Case(alien,"alien","alien-receives-reselect",637,[]);
    owner.Dispose();
    for(int i=0;i<100&&game.IsOnline(row.Id);i++)await Task.Delay(20);
    if(game.IsOnline(row.Id))throw new InvalidDataException("Source disconnected owner still online");
    await Case(alien,"alien","alien-receives-disconnect",637,[]);
    using var reconnect=await Open("tcp_account","reconnect");
    await Case(reconnect,"reconnect","owner-reconnect-private",4,[0,0]);
    await Case(reconnect,"reconnect","owner-reconnect-public",36,Area(38,0,622,196));
    await Case(alien,"alien","alien-receives-reconnect",637,[]);
    await Case(privatePeer,"private","private-final-none",637,[]);

    await PartyCase(reconnect,"reconnect","menu-existing-public-peer",10,PartyRequest(foreign.Id,15),(0,7),(1,10));
    await PartyCase(alien,"alien","menu-does-not-invite",637,[]);
    await PartyCase(privatePeer,"private","private-origin-denied",10,PartyRequest(foreign.Id),(1,10));
    await PartyCase(reconnect,"reconnect","self-denied",10,PartyRequest(row.Id),(1,10));
    var malformed=PartyRequest(foreign.Id);malformed[9]=1;
    await PartyCase(reconnect,"reconnect","malformed-denied",10,malformed,(1,10));
    await PartyCase(reconnect,"reconnect","unknown-target-denied",10,PartyRequest(ushort.MaxValue),(1,10));
    await PartyCase(reconnect,"reconnect","public-invite",10,PartyRequest(foreign.Id),(1,10));
    await PartyCase(alien,"alien","public-invite-delivery",637,[],(0,7));
    await PartyCase(reconnect,"reconnect","same-origin-renews",10,PartyRequest(foreign.Id,0,18),(1,10));
    await PartyCase(alien,"alien","renewal-delivery",637,[],(0,7));
    await PartyCase(privatePeer,"private","sibling-public",36,Area(38,0,631,202));
    await PartyCase(privatePeer,"private","same-account-denied",10,PartyRequest(row.Id),(1,10));
    await PartyCase(privatePeer,"private","competing-inviter-denied",10,PartyRequest(foreign.Id),(1,10));
    await PartyCase(alien,"alien","wrong-inviter-does-not-consume",11,PartyRefuse(sibling.Id),(1,11));
    await PartyCase(alien,"alien","long-refusal133",11,PartyRefuse(row.Id,longReason:133),(1,11));
    await PartyCase(reconnect,"reconnect","long-refusal-delivery",637,[],(0,8));
    await PartyCase(privatePeer,"private","no-competing-invite-or-refusal",637,[]);
    await PartyCase(alien,"alien","duplicate-refusal-expired",11,PartyRefuse(row.Id),(1,11));
    await PartyCase(reconnect,"reconnect","new-invite",10,PartyRequest(foreign.Id),(1,10));
    await PartyCase(alien,"alien","new-invite-delivery",637,[],(0,7));
    await PartyCase(alien,"alien","compact-refusal1",11,PartyRefuse(row.Id),(1,11));
    await PartyCase(reconnect,"reconnect","compact-refusal-delivery",637,[],(0,8));
    await PartyCase(reconnect,"reconnect","invite-before-private",10,PartyRequest(foreign.Id),(1,10));
    await PartyCase(alien,"alien","invite-before-private-delivery",637,[],(0,7));
    await PartyCase(alien,"alien","target-moves-private",36,Area(38,1,450,234));
    await PartyCase(alien,"alien","different-area-refusal-consumes",11,PartyRefuse(row.Id),(1,11));
    await PartyCase(alien,"alien","target-moves-back",36,Area(38,0,630,200));
    await PartyCase(alien,"alien","late-refusal-no-pending",11,PartyRefuse(row.Id),(1,11));
    await PartyCase(reconnect,"reconnect","invite-before-timeout",10,PartyRequest(foreign.Id),(1,10));
    await PartyCase(alien,"alien","invite-before-timeout-delivery",637,[],(0,7));
    await Task.Delay(TimeSpan.FromSeconds(61));
    await PartyCase(alien,"alien","actual-60s-timeout",11,PartyRefuse(row.Id),(1,11));
    await PartyCase(reconnect,"reconnect","expired-no-refusal-delivery",637,[]);
    await PartyCase(privatePeer,"private","independent-invite-before-disconnect",10,PartyRequest(foreign.Id),(1,10));
    await PartyCase(alien,"alien","disconnect-invite-delivery",637,[],(0,7));
    privatePeer.Dispose();
    for(int i=0;i<100&&game.IsOnline(sibling.Id);i++)await Task.Delay(20);
    if(game.IsOnline(sibling.Id))throw new InvalidDataException("Source disconnected inviter still online");
    await PartyCase(alien,"alien","disconnected-inviter-expired",11,PartyRefuse(sibling.Id),(1,11));
    await PartyCase(reconnect,"reconnect","new-invite-after-disconnect",10,PartyRequest(foreign.Id),(1,10));
    await PartyCase(alien,"alien","new-invite-after-disconnect-delivery",637,[],(0,7));
    await PartyCase(alien,"alien","new-invite-refusal",11,PartyRefuse(row.Id),(1,11));
    await PartyCase(reconnect,"reconnect","new-invite-refusal-delivery",637,[],(0,8));

    var create=new byte[15];create[1]=1;create[2]=4;
    var invalidCreate=(byte[])create.Clone();invalidCreate[2]=3;
    await MembershipCase(reconnect,"reconnect","bad-capacity",12,invalidCreate,(1,12));
    await MembershipCase(reconnect,"reconnect","create-single",12,create,(1,12),(0,9));
    await MembershipCase(reconnect,"reconnect","create-duplicate",12,create,(1,12));
    await MembershipCase(alien,"alien","creation-not-broadcast-foreign",637,[]);
    await MembershipCase(reconnect,"reconnect","leader-invites",10,PartyRequest(foreign.Id),(1,10));
    await MembershipCase(alien,"alien","leader-invite-delivery",637,[],(0,7));
    await MembershipCase(alien,"alien","accept-leader-invite",11,PartyRefuse(row.Id,0),(1,11),(0,9),(0,26));
    await MembershipCase(reconnect,"reconnect","leader-receives-member",637,[],(0,9),(0,26));
    await MembershipCase(alien,"alien","duplicate-accept",11,PartyRefuse(row.Id,0),(1,11));
    await MembershipCase(alien,"alien","member-leaves-self-not-raw-target",13,BitConverter.GetBytes((uint)row.Id),(1,13),(0,9));
    await MembershipCase(reconnect,"reconnect","leader-remains",637,[],(0,9));
    await MembershipCase(alien,"alien","already-left",13,BitConverter.GetBytes((uint)row.Id),(1,13));
    await MembershipCase(alien,"alien","application-to-existing-leader",10,PartyRequest(row.Id),(1,10));
    await MembershipCase(reconnect,"reconnect","application-delivery",637,[],(0,7));
    await MembershipCase(reconnect,"reconnect","leader-accepts-application",11,PartyRefuse(foreign.Id,0),(1,11),(0,9));
    await MembershipCase(alien,"alien","applicant-receives-members",637,[],(0,9));
    await MembershipCase(reconnect,"reconnect","leader-leaves-self",13,BitConverter.GetBytes((uint)foreign.Id),(1,13),(0,9));
    await MembershipCase(alien,"alien","remaining-member-becomes-leader",637,[],(0,9));
    await MembershipCase(alien,"alien","last-member-leaves",13,new byte[4],(1,13),(0,9));
    await MembershipCase(reconnect,"reconnect","no-party-invite",10,PartyRequest(foreign.Id),(1,10));
    await MembershipCase(alien,"alien","no-party-invite-delivery",637,[],(0,7));
    await MembershipCase(alien,"alien","accept-creates-new-party",11,PartyRefuse(row.Id,0),(1,11),(0,9));
    await MembershipCase(reconnect,"reconnect","new-party-leader-publication",637,[],(0,9));
    await MembershipCase(reconnect,"reconnect","leader-returns-roster",7,[]);
    await MembershipCase(alien,"alien","roster-cleanup-remaining-member",637,[],(0,9));
    await MembershipCase(alien,"alien","final-leave",13,new byte[4],(1,13),(0,9));

    await EndpointCase(reconnect,"reconnect","owner-reselect-no-party",4,[0,0],(0,9));
    await EndpointCase(reconnect,"reconnect","owner-town-public",36,Area(38,0,622,196));
    await EndpointCase(alien,"alien","other-peer-no-early-endpoint",637,[]);
    await EndpointCase(reconnect,"reconnect","owner-first-report",2,UdpReport(1,1,2,21001,1200),(1,2));
    await EndpointCase(alien,"alien","no-peer-map-before-membership",637,[]);
    await EndpointCase(alien,"alien","alien-first-report",2,UdpReport(2,3,4,21002,1300),(1,2));
    await EndpointCase(reconnect,"reconnect","no-cross-peer-report",637,[]);
    await EndpointCase(reconnect,"reconnect","create-with-valid-report",12,create,(1,12),(0,9));
    await EndpointCase(reconnect,"reconnect","invite-with-valid-reports",10,PartyRequest(foreign.Id),(1,10));
    await EndpointCase(alien,"alien","reported-invite-delivery",637,[],(0,7));
    await EndpointCase(alien,"alien","accept-with-endpoints",11,PartyRefuse(row.Id,0),(1,11),(0,11),(0,9));
    await EndpointCase(reconnect,"reconnect","leader-endpoint-before-roster",637,[],(0,11),(0,9));
    await EndpointCase(reconnect,"reconnect","owner-update-report",2,UdpReport(3,5,6,21003,1400),(0,11),(1,2));
    await EndpointCase(alien,"alien","alien-receives-replaced-endpoint",637,[],(0,11));
    await EndpointCase(reconnect,"reconnect","owner-invalid-tail-no-replace",2,UdpReport(4,7,8,21004,1401,invalidTail:true),(1,2));
    await EndpointCase(alien,"alien","invalid-tail-no-notification",637,[]);
    await EndpointCase(reconnect,"reconnect","short-report-with-bound-mac-not-admitted",2,UdpReport(4,7,8,21004,1401,shortForm:true));
    await EndpointCase(alien,"alien","short-report-not-published",637,[]);
    await EndpointCase(alien,"alien","alien-refresh-keeps-last-owner-valid",2,UdpReport(4,9,10,21005,1500),(0,11),(1,2));
    await EndpointCase(reconnect,"reconnect","owner-receives-alien-refresh",637,[],(0,11));
    await EndpointCase(reconnect,"reconnect","valid-zero-port-report",2,UdpReport(5,5,6,0,1400),(0,11),(1,2));
    await EndpointCase(alien,"alien","zero-port-no-n11",637,[]);
    await EndpointCase(alien,"alien","alien-update-owner-zero",2,UdpReport(6,11,12,21006,1501),(1,2));
    await EndpointCase(reconnect,"reconnect","owner-still-receives-alien",637,[],(0,11));
    await EndpointCase(reconnect,"reconnect","owner-restores-report",2,UdpReport(7,13,14,21007,1402),(0,11),(1,2));
    await EndpointCase(alien,"alien","restored-owner-endpoint",637,[],(0,11));
    await EndpointCase(alien,"alien","endpoint-member-leaves",13,new byte[4],(1,13),(0,9));
    await EndpointCase(reconnect,"reconnect","endpoint-leader-remains",637,[],(0,9));
    await EndpointCase(alien,"alien","former-member-report",2,UdpReport(8,15,16,21008,1502),(1,2));
    await EndpointCase(reconnect,"reconnect","no-former-member-broadcast",637,[]);
    await EndpointCase(alien,"alien","endpoint-application",10,PartyRequest(row.Id),(1,10));
    await EndpointCase(reconnect,"reconnect","endpoint-application-delivery",637,[],(0,7));
    await EndpointCase(reconnect,"reconnect","endpoint-application-accept",11,PartyRefuse(foreign.Id,0),(1,11),(0,11),(0,9));
    await EndpointCase(alien,"alien","endpoint-application-accepted",637,[],(0,11),(0,9));
    alien.Dispose();for(int i=0;i<100&&game.IsOnline(foreign.Id);i++)await Task.Delay(20);
    if(game.IsOnline(foreign.Id))throw new InvalidDataException("Disconnected endpoint peer still online");
    await EndpointCase(reconnect,"reconnect","endpoint-disconnect-remaining",637,[],(0,9));
    using var freshAlien=await Open("foreign_account","fresh-alien");
    await EndpointCase(freshAlien,"fresh-alien","fresh-peer-same-character",4,[0,0],(0,9));
    await EndpointCase(freshAlien,"fresh-alien","fresh-peer-public",36,Area(38,0,630,200));
    await EndpointCase(reconnect,"reconnect","fresh-peer-no-stale-endpoint",637,[]);
    await EndpointCase(reconnect,"reconnect","invite-fresh-peer-without-report",10,PartyRequest(foreign.Id),(1,10));
    await EndpointCase(freshAlien,"fresh-alien","fresh-peer-invite",637,[],(0,7));
    await EndpointCase(freshAlien,"fresh-alien","fresh-accept-only-leader-endpoint",11,PartyRefuse(row.Id,0),(1,11),(0,11),(0,9),(0,26));
    await EndpointCase(reconnect,"reconnect","leader-no-replay-old-endpoint",637,[],(0,9));
    await EndpointCase(freshAlien,"fresh-alien","fresh-valid-report",2,UdpReport(9,17,18,21009,1600),(0,11),(1,2));
    await EndpointCase(reconnect,"reconnect","leader-receives-new-peer-identity",637,[],(0,11));
    await EndpointCase(freshAlien,"fresh-alien","fresh-leaves",13,new byte[4],(1,13),(0,9));
    await EndpointCase(reconnect,"reconnect","leader-after-fresh-leave",637,[],(0,9));
    await EndpointCase(reconnect,"reconnect","endpoint-final-leave",13,new byte[4],(1,13),(0,9));

    await ScenePartyCase(reconnect,"reconnect","ungrouped-realtime",166,[],(0,153));
    await ScenePartyCase(freshAlien,"fresh-alien","ungrouped-realtime-body-ignored",166,[1,2,3,4],(0,153));
    await ScenePartyCase(reconnect,"reconnect","scene-invite",10,PartyRequest(foreign.Id),(1,10));
    await ScenePartyCase(freshAlien,"fresh-alien","scene-invite-delivery",637,[],(0,7));
    await ScenePartyCase(freshAlien,"fresh-alien","scene-accept",11,PartyRefuse(row.Id,0),(1,11),(0,11),(0,9));
    await ScenePartyCase(reconnect,"reconnect","scene-accept-leader",637,[],(0,11),(0,9));
    await ScenePartyCase(reconnect,"reconnect","leader-current-position",166,[],(0,153));
    await ScenePartyCase(freshAlien,"fresh-alien","member-current-position",166,[255,0,3],(0,153));
    await ScenePartyCase(reconnect,"reconnect","leader-walks",35,Move(650,210,2));
    await ScenePartyCase(freshAlien,"fresh-alien","member-sees-leader-walk",637,[],(0,22));
    await ScenePartyCase(reconnect,"reconnect","leader-position-after-walk",166,[],(0,153));
    await ScenePartyCase(freshAlien,"fresh-alien","member-position-not-leader",166,[],(0,153));
    await ScenePartyCase(freshAlien,"fresh-alien","same-room-party-menu",10,PartyRequest(row.Id,15),(0,11),(0,9),(0,26),(0,7),(1,10));
    await ScenePartyCase(reconnect,"reconnect","same-room-menu-endpoint-refresh",637,[],(0,11));
    await ScenePartyCase(freshAlien,"fresh-alien","member-enters-private-room",36,Area(38,1,450,234),(0,23),(0,24),(0,11),(0,6),(0,2),(0,2),(0,11),(0,9),(0,26),(0,24));
    await ScenePartyCase(reconnect,"reconnect","leader-keeps-departed-party-actor",637,[],(0,6),(0,2),(0,2),(0,11),(0,9),(0,26),(0,24),(0,11));
    await ScenePartyCase(freshAlien,"fresh-alien","private-room-member-realtime",166,[],(0,153));
    await ScenePartyCase(reconnect,"reconnect","other-room-leader-realtime",166,[],(0,153));
    await ScenePartyCase(freshAlien,"fresh-alien","cross-room-party-menu",10,PartyRequest(row.Id,15),(0,11),(0,9),(0,26),(0,7),(1,10));
    await ScenePartyCase(reconnect,"reconnect","cross-room-menu-refresh",637,[],(0,11));
    await ScenePartyCase(freshAlien,"fresh-alien","existing-party-not-reinvitable",10,PartyRequest(row.Id),(1,10));
    await ScenePartyCase(freshAlien,"fresh-alien","member-returns-shared-room",36,Area(38,0,631,205),(0,23),(0,24),(0,2),(0,2),(0,24));
    await ScenePartyCase(reconnect,"reconnect","leader-sees-rejoined-actor",637,[],(0,2),(0,2),(0,24));
    await ScenePartyCase(freshAlien,"fresh-alien","same-room-reload-no-actor-duplicate",36,Area(38,0,632,206),(0,23),(0,24),(0,24));
    await ScenePartyCase(reconnect,"reconnect","same-room-reload-peer-stable",637,[]);
    await ScenePartyCase(freshAlien,"fresh-alien","member-realtime-after-return",166,[],(0,153));
    await ScenePartyCase(reconnect,"reconnect","leader-self-leave-scene",13,BitConverter.GetBytes((uint)foreign.Id),(1,13),(0,9));
    await ScenePartyCase(freshAlien,"fresh-alien","remaining-leader-scene",637,[],(0,9));
    await ScenePartyCase(reconnect,"reconnect","old-leader-realtime-empty",166,[],(0,153));
    await ScenePartyCase(freshAlien,"fresh-alien","remaining-leader-realtime-single",166,[],(0,153));
    await ScenePartyCase(freshAlien,"fresh-alien","scene-last-leave",13,new byte[4],(1,13),(0,9));
    await ScenePartyCase(freshAlien,"fresh-alien","scene-last-realtime-empty",166,[],(0,153));




}
finally{auth.Stop();stop.Cancel();listener.Stop();await authLoop;await gameLoop;}
if(cases.Count!=27||partyCases.Count!=39||membershipCases.Count!=26||endpointCases.Count!=47||scenePartyCases.Count!=32||sessions.Count!=5)throw new InvalidDataException("Source town fixture incomplete");
File.WriteAllBytes(output,JsonSerializer.SerializeToUtf8Bytes(new{SourceCommit=Pin,RustCommit=rust,Initial=initial,Settings=settings,Sessions=sessions,Cases=cases,PartyCases=partyCases,MembershipCases=membershipCases,EndpointCases=endpointCases,ScenePartyCases=scenePartyCases,Owner=row.Id,Sibling=sibling.Id,Foreign=foreign.Id,Complete=true}));
Console.WriteLine($"CSHARP_PARTY_SCENE_REALTIME_SOURCE_PASS cases={scenePartyCases.Count} SQL=actual TCP=actual");
Console.WriteLine($"CSHARP_PARTY_ENDPOINT_SOURCE_PASS cases={endpointCases.Count} actual-loopback-reports=true SQL=actual TCP=actual");
Console.WriteLine($"CSHARP_PARTY_MEMBERSHIP_SOURCE_PASS cases={membershipCases.Count} SQL=actual TCP=actual no-udp-reports=true");
Console.WriteLine($"CSHARP_PARTY_INVITATION_SOURCE_PASS cases={partyCases.Count} actual-expiry=true SQL=actual TCP=actual");
Console.WriteLine($"CSHARP_TOWN_PRESENCE_SOURCE_PASS cases={cases.Count} SQL=actual TCP=actual source={Pin} rust={rust}");
record PhysicalDocument(string Key,long Revision,string Raw);
record Physical(long Revision,string Globals,string[] Accounts,string[] Characters,PhysicalDocument[] Documents);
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
