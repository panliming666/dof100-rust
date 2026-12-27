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
if(options.Server!="127.0.0.1"||options.Port!=33360||options.UserID!="cn100_audit"||string.IsNullOrEmpty(options.Password)||!Regex.IsMatch(options.Database,"^dnf100_cargo_resync_source_[0-9]+$"))throw new InvalidDataException("Dedicated mailbox state loopback fixture required");
string output=Path.GetFullPath(args[0]),dir=Path.GetDirectoryName(output)!;
Directory.CreateDirectory(dir);

var cfg=new AppConfig();CharStore.InitializeMySql(cfg);
var log=new FileLog(Path.Combine(dir,"cargo-resync-source-log"));
string root=Path.Combine(dir,"cargo-resync-source-world");var store=new CharStore(cfg,log,root);
const BindingFlags Hidden=BindingFlags.NonPublic|BindingFlags.Instance;
const string owner="resync_owner",foreignOwner="resync_foreign";
if(!store.CreateAccount(owner,"cargo-resync-only")||!store.CreateAccount(foreignOwner,"cargo-resync-only"))throw new InvalidDataException("Fresh accounts");
var role=store.CreateCharacter(owner,"仓库同步一",0,0,0)!;
var sibling=store.CreateCharacter(owner,"仓库同步二",0,1,0)!;
var foreign=store.CreateCharacter(foreignOwner,"独立仓库同步",0,0,0)!;
var commit=typeof(CharStore).GetMethod("CommitCharacterState",Hidden,null,[typeof(CharRow),typeof(string),typeof(int)],null)!;
const int prototype=10302653;long deadline=DateTimeOffset.UtcNow.ToUnixTimeSeconds()+36000;
foreach(var r in new[]{role,sibling,foreign}){
    var state=JsonNode.Parse(r.StateJson)!.AsObject();
    state["tutorial_finished"]=true;state["accepted_quests"]=new JsonArray();state["completed_quests"]=new JsonArray();
    state["level"]=60;state["exp"]=CharStore.TotalExpForLevel(60);state["gold"]=123456;state["cera"]=0;
    if(r.Id==role.Id){
        state["inventory"]=new JsonArray(new JsonArray(65,6002,6),new JsonArray(66,6004,2),new JsonArray(67,prototype,1),new JsonArray(68,6002,1),
            new JsonArray(121,3027,10),new JsonArray(122,3028,3),new JsonArray(123,3151,3),new JsonArray(125,3027,1),new JsonArray(128,3028,1),new JsonArray(233,3610,4));
        state["personal_cargo_items"]=new JsonArray(new JsonArray(0,3027,5),new JsonArray(1,3151,int.MaxValue-1),new JsonArray(2,6002,1),new JsonArray(3,3030,1));
        state["inventory_locks"]=new JsonObject{["68"]=true,["125"]=true,["131076"]=true};
        state["adventure_item_expiry"]=new JsonObject{["67"]=new JsonArray(prototype,deadline)};
        state["equipment_craft"]=new JsonObject{["128"]=new JsonObject{["Item"]=3028,["BoundByWear"]=true}};
    }else{
        state["inventory"]=new JsonArray(new JsonArray(121,3027,r.Id==sibling.Id?2:4));
        state["personal_cargo_items"]=new JsonArray(new JsonArray(0,3027,r.Id==sibling.Id?7:19));
    }
    if(commit.Invoke(store,[store.FindCharacter(r.Id),state.ToJsonString(),60])==null)throw new InvalidDataException("Source role setup");
}
if(store.AddInventoryItem(owner,role.Id,3037,10).Row==null)throw new InvalidDataException("Source positive fixed pool setup");
using(var sql=new MySqlConnection(connection)){
    sql.Open();using var q=new MySqlCommand("SELECT globals_json FROM cn100_world WHERE singleton=1",sql);
    var globals=JsonNode.Parse((string)q.ExecuteScalar()!)!.AsObject();
    globals["AccountCargoCapacity"]??=new JsonObject();globals["AccountCargoCapacity"]![owner]=8;globals["AccountCargoCapacity"]![foreignOwner]=8;
    globals["AccountCargoItems"]??=new JsonObject();
    globals["AccountCargoItems"]![owner]=new JsonObject{["Capacity"]=8,["Gold"]=12345,["Items"]=new JsonArray(new JsonArray(0,3027,5),new JsonArray(1,3151,int.MaxValue-1),new JsonArray(2,6002,1),new JsonArray(3,3030,1)),["Attributes"]=new JsonObject()}.ToJsonString();
    globals["AccountCargoItems"]![foreignOwner]=new JsonObject{["Capacity"]=8,["Gold"]=777,["Items"]=new JsonArray(new JsonArray(0,3027,100)),["Attributes"]=new JsonObject()}.ToJsonString();
    using var update=new MySqlCommand("UPDATE cn100_world SET globals_json=@g WHERE singleton=1",sql);update.Parameters.AddWithValue("g",globals.ToJsonString());update.ExecuteNonQuery();
}
store=new CharStore(cfg,log,root);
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
var pending=new AuthPending();var auth=new AuthHttpHost(store,log,pending);using var stop=new CancellationTokenSource();var authLoop=auth.RunAsync(stop.Token);
var listener=new TcpListener(IPAddress.Loopback,0);listener.Start();var game=new GameServer(cfg,store,log,pending);var gameLoop=game.RunAsync(listener,stop.Token);
var operations=new List<object>();int peerIndex=0,cases=0;
static ushort Opcode(byte[] f)=>BinaryPrimitives.ReadUInt16LittleEndian(f.AsSpan(1));
void Sql(string statement){using var conn=new MySqlConnection(connection);conn.Open();using var cmd=new MySqlCommand(statement,conn);cmd.ExecuteNonQuery();}
long Now()=>DateTimeOffset.UtcNow.ToUnixTimeMilliseconds();
byte[] Move(byte from,ushort slot,uint item,uint count,byte to,ushort target){
    var b=new byte[28];b[0]=from;BitConverter.GetBytes(slot).CopyTo(b,1);BitConverter.GetBytes(item).CopyTo(b,3);
    BitConverter.GetBytes(count).CopyTo(b,7);b[11]=to;BitConverter.GetBytes(target).CopyTo(b,12);return b;
}
async Task<NativeClient> Open(string account,string label){
    string mac="aabbccddee"+(++peerIndex+10).ToString("x2");
    byte[] loginBody=JsonSerializer.SerializeToUtf8Bytes(new{account,password="cargo-resync-only",mac});
    using(var http=new TcpClient()){
        await http.ConnectAsync(IPAddress.Loopback,AuthHttpHost.Port);using var stream=http.GetStream();using var timeout=new CancellationTokenSource(TimeSpan.FromSeconds(20));
        await stream.WriteAsync(Encoding.ASCII.GetBytes($"POST /auth/login HTTP/1.1\r\nHost: localhost\r\nContent-Length: {loginBody.Length}\r\nConnection: close\r\n\r\n"),timeout.Token);await stream.WriteAsync(loginBody,timeout.Token);
        using var memory=new MemoryStream();await stream.CopyToAsync(memory,timeout.Token);
        if(!Encoding.UTF8.GetString(memory.ToArray()).StartsWith("HTTP/1.1 200 "))throw new InvalidDataException("Source actual HTTP auth");
    }
    var c=new NativeClient();await c.Client.ConnectAsync((IPEndPoint)listener.LocalEndpoint);
    using var token=new CancellationTokenSource(TimeSpan.FromSeconds(20));var welcome=await c.Read(token.Token);
    if(welcome[0]!=1||Opcode(welcome)!=1)throw new InvalidDataException("Source welcome");
    operations.Add(new{Kind="connect",Peer=label,Now=Now()});
    var report=new byte[8].Concat(Encoding.ASCII.GetBytes(mac)).ToArray();await c.Send(585,report,token.Token);
    operations.Add(new{Kind="bind",Peer=label,Now=Now(),LoginBody=loginBody,Body=report});
    var mid=new List<byte>();Wire.PutU32(mid,(uint)account.Length);mid.AddRange(Encoding.ASCII.GetBytes(account));mid.Add(0);Wire.PutU32(mid,0);mid.Add(0);Wire.PutU32(mid,0);Wire.PutU32(mid,512);mid.AddRange(new byte[512+12+2]);
    var login=await c.Exchange(1,mid.ToArray());if(!login.Any(f=>f[0]==1&&Opcode(f)==1&&f[16]==1))throw new InvalidDataException("Source C1 login");
    operations.Add(new{Kind="prelude",Peer=label,Now=Now(),Opcode=(ushort)1,Body=mid.ToArray(),Frames=login});
    var roster=await c.Exchange(8,[]);if(!roster.Any(f=>Opcode(f)==2))throw new InvalidDataException("Source C8 roster");
    operations.Add(new{Kind="prelude",Peer=label,Now=Now(),Opcode=(ushort)8,Body=Array.Empty<byte>(),Frames=roster});
    return c;
}
async Task Select(NativeClient c,int slot,string label){
    var body=BitConverter.GetBytes((ushort)slot);var frames=await c.Exchange(4,body);
    if(!frames.Any(f=>f[0]==1&&Opcode(f)==4&&f[16]==1))throw new InvalidDataException("Source real C4");
    operations.Add(new{Kind="prelude",Peer=label,Now=Now(),Opcode=(ushort)4,Body=body,Frames=frames});
}
async Task Release(NativeClient c,string label){
    var frames=await c.Exchange(7,[]);
    operations.Add(new{Kind="prelude",Peer=label,Now=Now(),Opcode=(ushort)7,Body=Array.Empty<byte>(),Frames=frames});
}
async Task Prelude(NativeClient c,string label,ushort op,byte[] body,bool success=false){
    var frames=await c.Exchange(op,body);
    if(success&&!frames.Any(f=>f[0]==1&&Opcode(f)==op&&f[16]==1))throw new InvalidDataException("Source real phase prelude "+op);
    operations.Add(new{Kind="prelude",Peer=label,Now=Now(),Opcode=op,Body=body,Frames=frames});
}
Sql("CREATE TABLE resync_write_probe(n BIGINT NOT NULL) ENGINE=MyISAM");Sql("INSERT INTO resync_write_probe VALUES(0)");
int Attempts(){using var conn=new MySqlConnection(connection);conn.Open();using var cmd=new MySqlCommand("SELECT n FROM resync_write_probe",conn);return Convert.ToInt32(cmd.ExecuteScalar());}
async Task Check(NativeClient c,string label,int selected,string name,byte[] body,bool resync,bool actualGuard=false){
    var before=Capture();long now=Now();
    if(actualGuard){
        Sql("UPDATE resync_write_probe SET n=0");
        Sql("CREATE TRIGGER resync_no_world_write BEFORE UPDATE ON cn100_world FOR EACH ROW BEGIN UPDATE resync_write_probe SET n=n+1; SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='unexpected source resync world write'; END");
    }
    byte[][] frames;try{frames=await c.Exchange(19,body);}finally{if(actualGuard)Sql("DROP TRIGGER resync_no_world_write");}
    var after=Capture();
    if(actualGuard&&Attempts()!=0)throw new InvalidDataException("Original resync must not try storage write "+name);
    byte src=body[0],dst=body[11];uint item=BitConverter.ToUInt32(body,3);
    var expected=Packets.MoveItemspaceFail(2,src,dst,item);
    if(frames.Length!=(resync?3:1)||frames[0][0]!=1||Opcode(frames[0])!=19||!frames[0][16..].SequenceEqual(expected)||
        (resync&&(frames[1][0]!=0||Opcode(frames[1])!=13||frames[1][16]!=0||frames[2][0]!=0||Opcode(frames[2])!=13||frames[2][16]!=dst)))
        throw new InvalidDataException("Original exact resync vs regular fail "+name+" frames="+string.Join(",",frames.Select(f=>f[0]+":"+Opcode(f))));
    if(before.Revision!=after.Revision||before.Globals!=after.Globals||!before.Accounts.SequenceEqual(after.Accounts)||!before.Characters.SequenceEqual(after.Characters)||!before.Documents.SequenceEqual(after.Documents))
        throw new InvalidDataException("Source resync must not alter physical state "+name);
    operations.Add(new{Kind="resync",Peer=label,Selected=selected,Name=name,Body=body,Now=now,Before=before,After=after,Frames=frames,Resync=resync,Guard=actualGuard});
    cases++;
}
try{
    using(var c=await Open(owner,"owner")){
        await Check(c,"owner",0,"unselected-no-replay",Move(0,121,3027,99,2,0),false);
        await Select(c,0,"owner");int id=role.Id;
        await Check(c,"owner",id,"personal-legal-smaller-stack",Move(0,121,3027,99,2,0),true,true);
        await Check(c,"owner",id,"account-legal-smaller-stack",Move(0,121,3027,99,12,0),true,true);
        await Check(c,"owner",id,"personal-valid-quick-consumable",Move(0,65,6002,7,2,2),true);
        await Check(c,"owner",id,"account-valid-quick-consumable",Move(0,65,6002,7,12,2),true);
        await Check(c,"owner",id,"personal-locked-target",Move(0,121,3027,99,2,4),false);
        await Check(c,"owner",id,"account-locked-target",Move(0,121,3027,99,12,4),false);
        await Check(c,"owner",id,"personal-locked-source",Move(0,125,3027,99,2,0),false);
        await Check(c,"owner",id,"account-locked-source",Move(0,125,3027,99,12,0),false);
        await Check(c,"owner",id,"personal-wrong-target-template",Move(0,121,3027,99,2,3),false);
        await Check(c,"owner",id,"account-wrong-target-template",Move(0,121,3027,99,12,3),false);
        await Check(c,"owner",id,"personal-merge-would-overflow",Move(0,123,3151,99,2,1),false);
        await Check(c,"owner",id,"account-merge-would-overflow",Move(0,123,3151,99,12,1),false);
        await Check(c,"owner",id,"personal-wrong-template",Move(0,121,3028,99,2,0),false);
        await Check(c,"owner",id,"account-wrong-template",Move(0,121,3028,99,12,0),false);
        await Check(c,"owner",id,"personal-withdraw-over-count",Move(2,0,3027,99,0,121),false);
        await Check(c,"owner",id,"account-withdraw-over-count",Move(12,0,3027,99,0,121),false);
        await Check(c,"owner",id,"account-binding-denied",Move(0,233,3610,99,12,5),false);
        await Check(c,"owner",id,"personal-subprofession-valid",Move(0,233,3610,99,2,5),true);
        await Check(c,"owner",id,"account-craft-bound-denied",Move(0,128,3028,99,12,5),false);
        await Check(c,"owner",id,"personal-timed-voucher-not-stack-resync",Move(0,67,prototype,99,2,5),false);
        await Check(c,"owner",id,"account-timed-voucher-not-stack-resync",Move(0,67,prototype,99,12,5),false);
        await Check(c,"owner",id,"personal-fixed-slot-not-ordinary-stack",Move(0,367,3037,99,2,5),false);
        await Check(c,"owner",id,"account-fixed-slot-not-ordinary-stack",Move(0,367,3037,99,12,5),false);
        await Check(c,"owner",id,"zero-count-not-mismatch",Move(0,121,3027,0,2,0),false);
        await Check(c,"owner",id,"out-of-range-account-target",Move(0,121,3027,99,12,8),false);
        var prior=Capture();
        var changed=store.RemoveInventoryItem(owner,id,3027,3);
        if(!changed.Ok||changed.Removed!=3)throw new InvalidDataException("Actual source independent count reduction");
        var after=Capture();
        if(after.Revision!=prior.Revision+1||!prior.Accounts.SequenceEqual(after.Accounts)||!prior.Documents.SequenceEqual(after.Documents))throw new InvalidDataException("External count reduction boundary");
        operations.Add(new{Kind="external",Peer="owner",Selected=id,Now=Now(),Before=prior,After=after});
        await Check(c,"owner",id,"fresh-real-lower-count-personal",Move(0,121,3027,99,2,0),true,true);
        await Check(c,"owner",id,"repeat-after-resync-account",Move(0,121,3027,99,12,0),true,true);
        await Release(c,"owner");await Select(c,1,"owner");
        await Check(c,"owner",sibling.Id,"sibling-own-bag-and-shared-cargo-only",Move(0,121,3027,99,12,0),true);
        await Check(c,"owner",sibling.Id,"sibling-own-personal-only",Move(0,121,3027,99,2,0),true);
        await Release(c,"owner");
    }
    using(var c=await Open(foreignOwner,"foreign")){await Select(c,0,"foreign");
        await Check(c,"foreign",foreign.Id,"foreign-account-current-quantity-not-owner",Move(0,121,3027,99,12,0),true);
        await Check(c,"foreign",foreign.Id,"foreign-personal-current-quantity-not-owner",Move(0,121,3027,99,2,0),true);
        await Release(c,"foreign");
    }
    using(var c=await Open(owner,"reconnect")){
        await Select(c,0,"reconnect");int id=role.Id;
        await Check(c,"reconnect",id,"reconnect-fresh-count-personal",Move(0,121,3027,99,2,0),true,true);
        await Check(c,"reconnect",id,"reconnect-fresh-count-account",Move(0,121,3027,99,12,0),true);
        await Prelude(c,"reconnect",1715,[]);await Prelude(c,"reconnect",36,[38,0,0,0,1,194,1,234,0,5]);await Prelude(c,"reconnect",35,[194,1,74,1,2,0,0]);await Prelude(c,"reconnect",36,[38,0,0,0,2,44,1,250,0,5]);await Prelude(c,"reconnect",16,[3,0,0,0,0],true);
        await Check(c,"reconnect",id,"dungeon-select-ordinary-fail",Move(0,121,3027,99,2,0),false);
        await Check(c,"reconnect",id,"dungeon-select-account-fail",Move(0,121,3027,99,12,0),false);
        await Prelude(c,"reconnect",37,[],true);
        await Check(c,"reconnect",id,"dungeon-ordinary-fail",Move(0,121,3027,99,2,0),false);
        await Check(c,"reconnect",id,"dungeon-account-fail",Move(0,121,3027,99,12,0),false);
        await Prelude(c,"reconnect",42,[],true);
        await Check(c,"reconnect",id,"returned-town-original-resync",Move(0,121,3027,99,2,0),true);
        await Release(c,"reconnect");
    }
}finally{auth.Stop();stop.Cancel();listener.Stop();await authLoop;await gameLoop;}
File.WriteAllBytes(output,JsonSerializer.SerializeToUtf8Bytes(new{Initial=initial,Owner=owner,Role=role.Id,Sibling=sibling.Id,Foreign=foreign.Id,Operations=operations,Cases=cases,SourceCommit=Pin,RustCommit=rust,Complete=true}));
Console.WriteLine($"CSHARP_CARGO_RESYNC_SOURCE_PASS cases={cases} TCP=actual SQL=actual");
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
