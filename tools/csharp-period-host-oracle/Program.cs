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
if(options.Server!="127.0.0.1"||options.Port!=33360||options.UserID!="cn100_audit"||string.IsNullOrEmpty(options.Password)||!Regex.IsMatch(options.Database,"^dnf100_period_host_source_[0-9]+$"))throw new InvalidDataException("Dedicated loopback fixture required");
string output=Path.GetFullPath(args[0]),dir=Path.GetDirectoryName(output)!;
Directory.CreateDirectory(dir);

var cfg=new AppConfig();CharStore.InitializeMySql(cfg);
var log=new FileLog(Path.Combine(dir,"period-host-source-log"));
string root=Path.Combine(dir,"period-host-source-world"),stateDir=Path.Combine(root,"state");Directory.CreateDirectory(stateDir);
var defaults=new ActivityControl(stateDir).Read();
var settings=defaults with {Revision=7,MasterEnabled=false,Events=defaults.Events.Select(e=>e with {Enabled=false,StartUtc=null,EndUtc=null}).ToArray()};
File.WriteAllText(Path.Combine(stateDir,"activities.json"),JsonSerializer.Serialize(settings));
var store=new CharStore(cfg,log,root);
const BindingFlags Hidden=BindingFlags.NonPublic|BindingFlags.Instance;
var commit=typeof(CharStore).GetMethod("CommitCharacterState",Hidden,null,[typeof(CharRow),typeof(string),typeof(int)],null)!;
var roles=new Dictionary<string,List<CharRow>>();
var modes=new[]{"old","current","missing","malformed"};
foreach(string owner in modes){
    if(!store.CreateAccount(owner,"tcp-test-only"))throw new InvalidDataException("Source initial account");
    var rows=roles[owner]=[];
    for(int slot=0;slot<(owner=="old"?2:1);slot++){
        var row=store.CreateCharacter(owner,$"期限验证{roles.Count:D2}{slot:D2}",0,slot,0)!;
        var state=JsonNode.Parse(row.StateJson)!.AsObject();state["tutorial_finished"]=true;state["accepted_quests"]=new JsonArray();state["completed_quests"]=new JsonArray();state["gold"]=123456;state["level"]=60;state["exp"]=CharStore.TotalExpForLevel(60);
        state["inventory"]=new JsonArray();
        state["personal_cargo_expansion_stage"]=1;
        rows.Add((CharRow?)commit.Invoke(store,[store.FindCharacter(row.Id),state.ToJsonString(),60])??throw new InvalidDataException("Source role save"));
    }
}
if(store.AddInventoryItem("old",roles["old"][0].Id,3037,10).Row==null)throw new InvalidDataException("Source positive shared fixed material setup");
var samples=new long[]{490020105,10306760,490706432,10318088,490710156,490710134,10302653,490024545};
var slots=new Dictionary<long,int>();var used=new HashSet<int>{65,121};
foreach(long item in samples) {
    var range=CharStore.CategoryRange(item);
    int slot=Enumerable.Range(range.Start,Math.Min(32,range.End-range.Start+1)).FirstOrDefault(s=>!used.Contains(s),-1);
    if(slot<3||slot>288)throw new InvalidDataException("Source actual period SKU main bag range "+item);
    slots[item]=slot;used.Add(slot);
}
var clock=DateTimeOffset.UtcNow;var day=clock.ToOffset(TimeSpan.FromHours(8)).AddHours(-6).Date;
var thursday=day.AddDays(-((7+(int)day.DayOfWeek-4)%7));var saturday=day.AddDays(-((7+(int)day.DayOfWeek-6)%7));var monday=day.AddDays(-((7+(int)day.DayOfWeek-1)%7));
string Stamp(DateTime d)=>d.ToString("yyyyMMdd",System.Globalization.CultureInfo.InvariantCulture);
string Month(DateTime d)=>d.ToString("yyyyMM",System.Globalization.CultureInfo.InvariantCulture);
var stamps=new(string Bag,string Cargo,string Current,string Old,string Bad)[]{
    ("spirit_stone_inventory_week","spirit_stone_cargo_week",Stamp(thursday),Stamp(thursday.AddDays(-7)),"00000000"),
    ("raid_ticket_inventory_week","raid_ticket_cargo_week",Stamp(saturday),Stamp(saturday.AddDays(-7)),"00000000"),
    ("pc_room_inventory_day","pc_room_cargo_day",Stamp(day),Stamp(day.AddDays(-1)),"00000000"),
    ("special_item_inventory_week","special_item_cargo_week",Stamp(thursday),Stamp(thursday.AddDays(-7)),"00000000"),
    ("monday_shop_inventory_week","monday_shop_cargo_week",Stamp(monday),Stamp(monday.AddDays(-7)),"00000000"),
    ("cash_item_inventory_month","cash_item_cargo_month",Month(day),Month(day.AddMonths(-1)),"000000")
};
long now=clock.ToUnixTimeSeconds();
string? Receipt(string mode,(string Bag,string Cargo,string Current,string Old,string Bad) stamp)=>mode switch{"old"=>stamp.Old,"current"=>stamp.Current,"malformed"=>stamp.Bad,_=>null};
JsonObject PeriodDates(string mode,bool bag,bool cargo){
    var dates=new JsonObject();
    if(mode=="missing")return dates;
    long end=mode=="current"?now+86400:now-86400;
    foreach(int i in new[]{6,7}){
        long item=samples[i];long named=mode=="malformed"?item+1:item;
        if(bag)dates[slots[item].ToString()]=new JsonArray(named,end);
        if(cargo)dates[(131072+i).ToString()]=new JsonArray(named,end);
    }
    return dates;
}
JsonArray PeriodCargo(){var rows=new JsonArray();for(int i=0;i<samples.Length;i++)rows.Add(new JsonArray(i,samples[i],1));rows.Add(new JsonArray(8,6002,3));return rows;}
JsonArray PeriodBag(){var rows=new JsonArray(new JsonArray(65,6002,6),new JsonArray(121,3027,10));foreach(long item in samples)rows.Add(new JsonArray(slots[item],item,1));return rows;}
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

var pending=new AuthPending();var auth=new AuthHttpHost(store,log,pending);var stop=new CancellationTokenSource();var authLoop=auth.RunAsync(stop.Token);
var listener=new TcpListener(IPAddress.Loopback,0);listener.Start();var game=new GameServer(cfg,store,log,pending);var gameLoop=game.RunAsync(listener,stop.Token);
var operations=new List<object>();bool recording=false;int peerIndex=0,cases=0,selects=0;
static ushort Opcode(byte[] f)=>BinaryPrimitives.ReadUInt16LittleEndian(f.AsSpan(1));
long Now()=>DateTimeOffset.UtcNow.ToUnixTimeMilliseconds();
void Sql(string statement){using var conn=new MySqlConnection(connection);conn.Open();using var cmd=new MySqlCommand(statement,conn);cmd.ExecuteNonQuery();}
byte[] Move(byte from,ushort slot,uint item,uint count,byte to,ushort target){var b=new byte[28];b[0]=from;BitConverter.GetBytes(slot).CopyTo(b,1);BitConverter.GetBytes(item).CopyTo(b,3);BitConverter.GetBytes(count).CopyTo(b,7);b[11]=to;BitConverter.GetBytes(target).CopyTo(b,12);return b;}
JsonObject RoleState(Physical p,int id)=>JsonNode.Parse(JsonNode.Parse(p.Characters.Single(x=>JsonNode.Parse(x)!["Id"]!.GetValue<int>()==id))!["StateJson"]!.GetValue<string>())!.AsObject();
JsonNode Globals(Physical p)=>JsonNode.Parse(p.Globals)!;
JsonObject Shared(Physical p,string account)=>JsonNode.Parse(Globals(p)["AccountCargoItems"]![account]!.GetValue<string>())!.AsObject();
IEnumerable<string> AssetFields()=>new[]{"inventory","personal_cargo_items","adventure_item_expiry","gold","cera","inventory_locks","unsealed","durability","equipment_craft","change_ability","period_fixture_unrelated"}.Concat(stamps.SelectMany(s=>new[]{s.Bag,s.Cargo}));
void SameAsset(ReadOnlySpan<char> name,Physical before,Physical after){
    foreach(var rs in roles.Values)foreach(var r in rs){var old=RoleState(before,r.Id);var current=RoleState(after,r.Id);foreach(string key in AssetFields())if(!JsonNode.DeepEquals(old[key],current[key]))throw new InvalidDataException("Source unexpectedly rewrites period asset on "+name.ToString()+" "+r.Id+" "+key);}
    foreach(string key in new[]{"AccountCargoItems","AccountCargoCapacity","AccountFixedMaterials","AccountCera"})if(!JsonNode.DeepEquals(Globals(before)[key],Globals(after)[key]))throw new InvalidDataException("Source read changes shared " + key);
}
async Task<NativeClient> Open(string account,string label){
    string mac="aabbccddee"+(++peerIndex+10).ToString("x2");
    byte[] loginBody=JsonSerializer.SerializeToUtf8Bytes(new{account,password="tcp-test-only",mac});
    byte[] loginReply;
    using(var http=new TcpClient()){
        await http.ConnectAsync(IPAddress.Loopback,AuthHttpHost.Port);using var stream=http.GetStream();using var timeout=new CancellationTokenSource(TimeSpan.FromSeconds(20));
        await stream.WriteAsync(Encoding.ASCII.GetBytes($"POST /auth/login HTTP/1.1\r\nHost: localhost\r\nContent-Length: {loginBody.Length}\r\nConnection: close\r\n\r\n"),timeout.Token);await stream.WriteAsync(loginBody,timeout.Token);
        using var memory=new MemoryStream();await stream.CopyToAsync(memory,timeout.Token);loginReply=memory.ToArray();
        if(!Encoding.UTF8.GetString(loginReply).StartsWith("HTTP/1.1 200 "))throw new InvalidDataException("Original HTTP login rejected");
    }
    var c=new NativeClient();await c.Client.ConnectAsync((IPEndPoint)listener.LocalEndpoint);
    using var token=new CancellationTokenSource(TimeSpan.FromSeconds(20));var welcome=await c.Read(token.Token);
    if(welcome[0]!=1||Opcode(welcome)!=1)throw new InvalidDataException("Source welcome missing");
    if(recording)operations.Add(new{Kind="connect",Peer=label,Now=Now()});
    var report=new byte[8].Concat(Encoding.ASCII.GetBytes(mac)).ToArray();await c.Send(585,report,token.Token);
    if(recording)operations.Add(new{Kind="bind",Peer=label,Now=Now(),LoginBody=loginBody,Body=report});
    var mid=new List<byte>();Wire.PutU32(mid,(uint)account.Length);mid.AddRange(Encoding.ASCII.GetBytes(account));mid.Add(0);Wire.PutU32(mid,0);mid.Add(0);Wire.PutU32(mid,0);Wire.PutU32(mid,512);mid.AddRange(new byte[512+12+2]);
    var login=await c.Exchange(1,mid.ToArray());if(!login.Any(f=>f[0]==1&&Opcode(f)==1&&f[16]==1))throw new InvalidDataException("Source TCP login rejected");
    if(recording)operations.Add(new{Kind="prelude",Peer=label,Now=Now(),Opcode=(ushort)1,Body=mid.ToArray(),Frames=login});
    var roster=await c.Exchange(8,[]);if(!roster.Any(f=>Opcode(f)==2))throw new InvalidDataException("Source roster missing");
    if(recording)operations.Add(new{Kind="prelude",Peer=label,Now=Now(),Opcode=(ushort)8,Body=Array.Empty<byte>(),Frames=roster});
    return c;
}
async Task Select(NativeClient c,int slot,string label,string mode){
    var before=Capture();var body=BitConverter.GetBytes((ushort)slot);long call=Now();var frames=await c.Exchange(4,body);var after=Capture();
    if(!frames.Any(f=>f[0]==1&&Opcode(f)==4&&f[16]==1))throw new InvalidDataException("Source real C4 "+label);
    if(recording){
        var selected=frames.Where(f=>f[0]==0&&Opcode(f)==13&&f.Length>16&&f[16] is 0 or 2 or 12).ToArray();
        if(!selected.Select(f=>f[16]).SequenceEqual(new byte[]{0,2,12}))throw new InvalidDataException("Source exact real three inventory containers on C4 "+label);
        SameAsset(label,before,after);
        operations.Add(new{Kind="select",Peer=label,Now=call,Opcode=(ushort)4,Body=body,Frames=selected,Before=before,After=after,Mode=mode});selects++;
    }
}
async Task Release(NativeClient c,string label){
    var frames=await c.Exchange(7,[]);
    if(recording)operations.Add(new{Kind="prelude",Peer=label,Now=Now(),Opcode=(ushort)7,Body=Array.Empty<byte>(),Frames=frames});
}
async Task StopGame(){
    auth.Stop();stop.Cancel();listener.Stop();await authLoop;await gameLoop;stop.Dispose();
}
try{
    foreach(var owner in modes){
        using var c=await Open(owner,"warm-"+owner);
        for(int slot=0;slot<roles[owner].Count;slot++){await Select(c,slot,"warm-"+owner,owner);await Release(c,"warm-"+owner);}
    }
}finally{await StopGame();}
// Inject the historical physical asset shapes after an actual warm C4 and
// source clean exit. No source receipt, grant, or producer is fabricated.
using(var sql=new MySqlConnection(connection)){
    sql.Open();
    foreach(var owner in modes)foreach(var r in roles[owner]){
        using var read=new MySqlCommand("SELECT snapshot_json FROM cn100_characters WHERE character_id=@id",sql);read.Parameters.AddWithValue("id",r.Id);
        var physical=JsonNode.Parse((string)read.ExecuteScalar()!)!.AsObject();
        var state=JsonNode.Parse(physical["StateJson"]!.GetValue<string>())!.AsObject();
        string mode=owner=="old"&&r.Id==roles[owner][1].Id?"current":owner;
        state["inventory"]=PeriodBag();state["personal_cargo_items"]=PeriodCargo();
        state["period_fixture_unrelated"]=new JsonObject{["keep"]="原始无关",["number"]=17};
        foreach(var receipt in stamps){
            if(Receipt(mode,receipt) is {} stamp){state[receipt.Bag]=stamp;state[receipt.Cargo]=stamp;}
            else{state.Remove(receipt.Bag);state.Remove(receipt.Cargo);}
        }
        var dates=PeriodDates(mode,true,true);if(dates.Count>0)state["adventure_item_expiry"]=dates;else state.Remove("adventure_item_expiry");
        physical["StateJson"]=state.ToJsonString();
        using var update=new MySqlCommand("UPDATE cn100_characters SET snapshot_json=@raw WHERE character_id=@id",sql);update.Parameters.AddWithValue("raw",physical.ToJsonString());update.Parameters.AddWithValue("id",r.Id);update.ExecuteNonQuery();
    }
    using var readWorld=new MySqlCommand("SELECT globals_json FROM cn100_world WHERE singleton=1",sql);var globals=JsonNode.Parse((string)readWorld.ExecuteScalar()!)!.AsObject();
    globals["AccountCargoCapacity"]??=new JsonObject();globals["AccountCargoItems"]??=new JsonObject();
    foreach(var owner in modes){
        globals["AccountCargoCapacity"]![owner]=16;
        var cargo=new JsonObject{["Capacity"]=16,["Gold"]=100+Array.IndexOf(modes,owner),["Items"]=PeriodCargo(),["UnknownMetadata"]=new JsonObject{["keep"]="原共有仓库",["number"]=21},["Attributes"]=new JsonObject{["adventure_item_expiry"]=PeriodDates(owner,false,true)}};
        foreach(var receipt in stamps)if(Receipt(owner,receipt) is {} stamp)cargo[receipt.Cargo]=stamp;
        globals["AccountCargoItems"]![owner]=cargo.ToJsonString();
    }
    using var updateWorld=new MySqlCommand("UPDATE cn100_world SET globals_json=@raw WHERE singleton=1",sql);updateWorld.Parameters.AddWithValue("raw",globals.ToJsonString());updateWorld.ExecuteNonQuery();
}
store=new CharStore(cfg,log,root);
var initial=Capture();
pending=new AuthPending();auth=new AuthHttpHost(store,log,pending);stop=new CancellationTokenSource();authLoop=auth.RunAsync(stop.Token);
listener=new TcpListener(IPAddress.Loopback,0);listener.Start();game=new GameServer(cfg,store,log,pending);gameLoop=game.RunAsync(listener,stop.Token);
recording=true;peerIndex=0;
async Task Change(NativeClient c,string label,int id,string name,byte[] body,bool allowed,bool fault=false){
    var before=Capture();long call=Now();
    if(fault)Sql("CREATE TRIGGER period_actual_fault BEFORE UPDATE ON cn100_world FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='actual period move rollback'");
    byte[][] frames;try{frames=await c.Exchange(19,body);}finally{if(fault)Sql("DROP TRIGGER period_actual_fault");}
    var after=Capture();byte src=body[0],dst=body[11];ushort srcSlot=BitConverter.ToUInt16(body,1),target=BitConverter.ToUInt16(body,12);uint item=BitConverter.ToUInt32(body,3),count=BitConverter.ToUInt32(body,7);
    var ack=allowed?Packets.MoveItemspaceAck(src,srcSlot,count,dst,target):Packets.MoveItemspaceFail(2,src,dst,item);
    if(frames.Length!=(allowed?3:1)||frames[0][0]!=1||Opcode(frames[0])!=19||!frames[0][16..].SequenceEqual(ack)||(allowed&&(frames[1][0]!=0||Opcode(frames[1])!=13||frames[1][16]!=0||frames[2][0]!=0||Opcode(frames[2])!=13||frames[2][16]!=dst)))throw new InvalidDataException("Original period move frame contract "+name);
    if(after.Revision-before.Revision!=(allowed?1:0)||!before.Accounts.SequenceEqual(after.Accounts)||!before.Documents.SequenceEqual(after.Documents))throw new InvalidDataException("Original period write boundary "+name);
    if(!allowed){
        if(before.Globals!=after.Globals||!before.Characters.SequenceEqual(after.Characters))throw new InvalidDataException("Source fail cannot normalize expired rows");
    }else{
        foreach(var rs in roles.Values)foreach(var other in rs)if(other.Id!=id&&!JsonNode.DeepEquals(RoleState(before,other.Id),RoleState(after,other.Id)))throw new InvalidDataException("Original period move can't edit unrelated role");
        if(!JsonNode.DeepEquals(RoleState(before,id)["period_fixture_unrelated"],RoleState(after,id)["period_fixture_unrelated"]))throw new InvalidDataException("Source changed unrelated role metadata");
        if(dst==2&&Globals(before)["AccountCargoItems"]!.ToJsonString()!=Globals(after)["AccountCargoItems"]!.ToJsonString())throw new InvalidDataException("Personal move can't rewrite shared cargo");
        if(dst==12&&before.Characters.Length!=after.Characters.Length)throw new InvalidDataException("Account move physical role loss");
    }
    operations.Add(new{Kind="move",Peer=label,Selected=id,Name=name,Opcode=(ushort)19,Body=body,Now=call,Before=before,After=after,Frames=frames,Allowed=allowed,Fault=fault});
    cases++;
}
try{
    foreach(var owner in modes){
        using var c=await Open(owner,owner);
        for(int slot=0;slot<roles[owner].Count;slot++){await Select(c,slot,owner,owner);await Release(c,owner);}
    }
    using(var c=await Open("old","old-writes")){
        await Select(c,0,"old-writes","old");int id=roles["old"][0].Id;
        await Change(c,"old-writes",id,"expired-voucher-withdraw-reject-no-prune",Move(2,6,10302653,1,0,(ushort)slots[10302653]),false);
        await Change(c,"old-writes",id,"expired-account-voucher-withdraw-reject-no-prune",Move(12,6,10302653,1,0,(ushort)slots[10302653]),false);
        await Change(c,"old-writes",id,"valid-personal-world-fault-no-prune",Move(0,65,6002,1,2,9),false,true);
        await Change(c,"old-writes",id,"valid-personal-writes-only-source-prune",Move(0,65,6002,1,2,9),true);
        await Change(c,"old-writes",id,"valid-account-world-fault-no-prune",Move(0,121,3027,1,12,9),false,true);
        await Change(c,"old-writes",id,"valid-account-only-source-shared-prune",Move(0,121,3027,1,12,9),true);
        await Release(c,"old-writes");await Select(c,0,"old-writes","old");await Release(c,"old-writes");
        await Select(c,1,"old-writes","current");await Release(c,"old-writes");
    }
    using(var c=await Open("current","current-writes")){
        await Select(c,0,"current-writes","current");int id=roles["current"][0].Id;
        await Change(c,"current-writes",id,"valid-personal-preserves-current-period-and-expiry",Move(0,65,6002,1,2,9),true);
        await Change(c,"current-writes",id,"valid-account-preserves-current-period-and-expiry",Move(0,121,3027,1,12,9),true);
        await Release(c,"current-writes");await Select(c,0,"current-writes","current");await Release(c,"current-writes");
    }
}finally{await StopGame();}
if(cases!=8||selects!=10)throw new InvalidDataException("Source incomplete period host matrix");
File.WriteAllBytes(output,JsonSerializer.SerializeToUtf8Bytes(new{Initial=initial,Operations=operations,Samples=samples,Slots=slots,Cases=cases,Selects=selects,SourceCommit=Pin,RustCommit=rust,Complete=true}));
Console.WriteLine($"CSHARP_PERIOD_HOST_SOURCE_PASS cases={cases} selects={selects} families={samples.Length} TCP=actual SQL=actual");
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
